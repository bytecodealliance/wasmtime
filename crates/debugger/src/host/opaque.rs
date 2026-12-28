//! A type-erased trait wrapping the `Debugger<T>` to permit its use
//! within a resource.

use crate::DebuggeeStore;
use crate::host::wit;
use crate::host::{
    api::{Memory, OutputHandler, WasmException, WasmValue, handle_output},
    bindings::val_type_to_wasm_type,
};
#[cfg(feature = "threads")]
use std::sync::atomic::{AtomicU8, Ordering};
use wasmtime::{
    AsContext, Engine, ExnRef, ExnRefPre, ExnType, FrameHandle, Func, FuncType, Global, Instance,
    Module, OwnedRooted, Result, Table, Tag, TagType, Val, ValType,
};

#[cfg(feature = "threads")]
fn shared_memory_read_bytes(
    memory: &wasmtime::SharedMemory,
    addr: u64,
    len: u64,
) -> Option<Vec<u8>> {
    let addr = usize::try_from(addr).ok()?;
    let len = usize::try_from(len).ok()?;
    let end = addr.checked_add(len)?;
    let data = memory.data().get(addr..end)?;
    Some(
        data.iter()
            .map(|byte| {
                // SAFETY: `byte` is a valid byte from `SharedMemory::data`,
                // and `AtomicU8` has the same alignment requirement as `u8`.
                unsafe { AtomicU8::from_ptr(byte.get()).load(Ordering::Relaxed) }
            })
            .collect(),
    )
}

#[cfg(feature = "threads")]
fn shared_memory_write_bytes(
    memory: &wasmtime::SharedMemory,
    addr: u64,
    bytes: &[u8],
) -> Option<()> {
    let addr = usize::try_from(addr).ok()?;
    let end = addr.checked_add(bytes.len())?;
    let data = memory.data().get(addr..end)?;
    for (byte, value) in data.iter().zip(bytes) {
        // SAFETY: `byte` is a valid byte from `SharedMemory::data`, and
        // `AtomicU8` has the same alignment requirement as `u8`.
        unsafe { AtomicU8::from_ptr(byte.get()).store(*value, Ordering::Relaxed) };
    }
    Some(())
}

/// Writes `bytes` at `addr` in `memory`, returning `None` if that is out of
/// bounds. Fails for a replay, whose memories are read-only.
fn write_bytes<T>(
    store: &mut DebuggeeStore<'_, T>,
    memory: Memory,
    addr: u64,
    bytes: &[u8],
) -> Result<Option<()>> {
    match memory {
        Memory::Unshared(memory) => {
            let store = store.store_mut().ok_or(wit::Error::ReadOnly)?;
            let data = memory.data_mut(store);
            let range = usize::try_from(addr)
                .ok()
                .and_then(|addr| Some(addr..addr.checked_add(bytes.len())?));
            let Some(dest) = range.and_then(|range| data.get_mut(range)) else {
                return Ok(None);
            };
            dest.copy_from_slice(bytes);
            Ok(Some(()))
        }
        #[cfg(feature = "threads")]
        Memory::Shared(memory) => Ok(shared_memory_write_bytes(&memory, addr, bytes)),
    }
}

/// Type-erased interface to the `Debugger<T>` implementing all
/// functionality necessary for the interfaces here. This needs to be
/// type-erased because the host-side resource APIs do not support
/// type-parameterized resource kinds -- e.g., we cannot have a
/// resource for a `Debugger<T>`, only a `Debugger`, so the debuggee
/// resource essentially needs to carry a vtable for the kind of store
/// the debuggee has.
///
/// Methods here return `wasmtime::Result<T>`, where `Err` may wrap
/// either a `wit::Error` (which `convert_error` will extract and
/// return as an in-band WIT-level error to the component) or any
/// other error (which becomes a trap).
///
/// These methods do not handle the "wrong state" errors (i.e.,
/// execution is continuing so we cannot query store state): those are
/// handled one level up, via moving ownership of the instance of this
/// trait between the execution future and the debuggee resource
/// itself.
#[async_trait::async_trait]
pub(crate) trait OpaqueDebugger {
    async fn all_instances(&mut self) -> Result<Vec<Instance>>;
    async fn all_modules(&mut self) -> Result<Vec<Module>>;
    async fn handle_resumption(&mut self, resumption: &wit::ResumptionValue) -> Result<()>;
    async fn single_step(&mut self) -> Result<crate::DebugRunResult>;
    async fn continue_(&mut self) -> Result<crate::DebugRunResult>;
    fn is_reversible(&self) -> bool;
    async fn reverse_step(&mut self) -> Result<crate::DebugRunResult>;
    async fn reverse_continue(&mut self) -> Result<crate::DebugRunResult>;
    async fn exit_frames(&mut self) -> Result<Vec<FrameHandle>>;
    async fn get_instance_module(&mut self, instance: Instance) -> Result<Module>;

    async fn instance_get_memory(&mut self, instance: Instance, idx: u32)
    -> Result<Option<Memory>>;
    async fn instance_get_global(&mut self, instance: Instance, idx: u32)
    -> Result<Option<Global>>;
    async fn instance_get_table(&mut self, instance: Instance, idx: u32) -> Result<Option<Table>>;
    async fn instance_get_func(&mut self, instance: Instance, idx: u32) -> Result<Option<Func>>;
    async fn instance_get_tag(&mut self, instance: Instance, idx: u32) -> Result<Option<Tag>>;

    async fn memory_size_bytes(&mut self, memory: Memory) -> Result<u64>;
    async fn memory_page_size(&mut self, memory: Memory) -> Result<u64>;
    async fn memory_grow(&mut self, memory: Memory, delta_bytes: u64) -> Result<u64>;
    async fn memory_read_bytes(
        &mut self,
        memory: Memory,
        addr: u64,
        len: u64,
    ) -> Result<Option<Vec<u8>>>;
    async fn memory_write_bytes(
        &mut self,
        memory: Memory,
        addr: u64,
        bytes: Vec<u8>,
    ) -> Result<Option<()>>;
    async fn memory_read_u8(&mut self, memory: Memory, addr: u64) -> Result<Option<u8>>;
    async fn memory_read_u16(&mut self, memory: Memory, addr: u64) -> Result<Option<u16>>;
    async fn memory_read_u32(&mut self, memory: Memory, addr: u64) -> Result<Option<u32>>;
    async fn memory_read_u64(&mut self, memory: Memory, addr: u64) -> Result<Option<u64>>;
    async fn memory_write_u8(&mut self, memory: Memory, addr: u64, data: u8) -> Result<Option<()>>;
    async fn memory_write_u16(
        &mut self,
        memory: Memory,
        addr: u64,
        data: u16,
    ) -> Result<Option<()>>;
    async fn memory_write_u32(
        &mut self,
        memory: Memory,
        addr: u64,
        data: u32,
    ) -> Result<Option<()>>;
    async fn memory_write_u64(
        &mut self,
        memory: Memory,
        addr: u64,
        data: u64,
    ) -> Result<Option<()>>;

    async fn memory_watch(
        &mut self,
        memory: Memory,
        addr: u64,
        len: u64,
        watch: bool,
    ) -> Result<()>;

    async fn global_get(&mut self, global: Global) -> Result<WasmValue>;
    async fn global_set(&mut self, global: Global, val: WasmValue) -> Result<()>;

    async fn table_len(&mut self, table: Table) -> Result<u64>;
    async fn table_get_element(&mut self, table: Table, index: u64) -> Result<WasmValue>;
    async fn table_set_element(&mut self, table: Table, index: u64, val: WasmValue) -> Result<()>;

    async fn func_params(&mut self, func: Func) -> Result<Vec<wit::WasmType>>;
    async fn func_results(&mut self, func: Func) -> Result<Vec<wit::WasmType>>;

    async fn tag_params(&mut self, tag: Tag) -> Result<Vec<wit::WasmType>>;
    async fn tag_new(&mut self, engine: Engine, params: Vec<ValType>) -> Result<Tag>;

    async fn exnref_get_tag(&mut self, exn: WasmException) -> Result<Tag>;
    async fn exnref_get_fields(&mut self, exn: WasmException) -> Result<Vec<WasmValue>>;
    async fn exnref_new(&mut self, tag: Tag, fields: Vec<WasmValue>)
    -> Result<OwnedRooted<ExnRef>>;

    async fn frame_instance(&mut self, frame: FrameHandle) -> Result<Instance>;
    async fn frame_func_and_pc(&mut self, frame: FrameHandle) -> Result<(u32, u32)>;
    async fn frame_locals(&mut self, frame: FrameHandle) -> Result<Vec<WasmValue>>;
    async fn frame_stack(&mut self, frame: FrameHandle) -> Result<Vec<WasmValue>>;
    async fn frame_parent(&mut self, frame: FrameHandle) -> Result<Option<FrameHandle>>;

    async fn module_add_breakpoint(&mut self, module: Module, pc: u32) -> Result<()>;
    async fn module_remove_breakpoint(&mut self, module: Module, pc: u32) -> Result<()>;

    /// Runs the debuggee to completion, passing a replay's output to
    /// `output`.
    async fn finish(&mut self, output: Option<&OutputHandler>) -> Result<()>;
}

#[async_trait::async_trait]
impl<T: Send + 'static> OpaqueDebugger for crate::Debuggee<T> {
    async fn all_instances(&mut self) -> Result<Vec<Instance>> {
        self.with_store(|store| store.as_context().debug_all_instances())
            .await
    }

    async fn all_modules(&mut self) -> Result<Vec<Module>> {
        self.with_store(|store| store.as_context().debug_all_modules())
            .await
    }

    async fn single_step(&mut self) -> Result<crate::DebugRunResult> {
        self.with_store(|mut store| store.edit_breakpoints(|edit| edit.single_step(true)))
            .await??;

        self.run().await
    }

    async fn continue_(&mut self) -> Result<crate::DebugRunResult> {
        self.with_store(|mut store| store.edit_breakpoints(|edit| edit.single_step(false)))
            .await??;

        self.run().await
    }

    fn is_reversible(&self) -> bool {
        crate::Debuggee::is_reversible(self)
    }

    async fn reverse_step(&mut self) -> Result<crate::DebugRunResult> {
        crate::Debuggee::reverse_step(self).await
    }

    async fn reverse_continue(&mut self) -> Result<crate::DebugRunResult> {
        // As for `continue`, stop only at breakpoints and watchpoints.
        self.with_store(|mut store| store.edit_breakpoints(|edit| edit.single_step(false)))
            .await??;
        crate::Debuggee::reverse_continue(self).await
    }

    async fn handle_resumption(&mut self, resumption: &wit::ResumptionValue) -> Result<()> {
        match resumption {
            wit::ResumptionValue::Normal => {}
            _ => {
                unimplemented!("Non-`Normal` resumption not yet supported");
            }
        }
        Ok(())
    }

    async fn exit_frames(&mut self) -> Result<Vec<FrameHandle>> {
        self.with_store(|mut store| store.debug_exit_frames()).await
    }

    async fn get_instance_module(&mut self, instance: Instance) -> Result<Module> {
        self.with_store(move |store| instance.module(&store).clone())
            .await
    }

    async fn instance_get_memory(
        &mut self,
        instance: Instance,
        idx: u32,
    ) -> Result<Option<Memory>> {
        self.with_store(move |store| {
            let memory = instance.debug_memory(&store, idx).map(Memory::Unshared);
            #[cfg(feature = "threads")]
            let memory = memory.or_else(|| {
                instance
                    .debug_shared_memory(&store, idx)
                    .map(Memory::Shared)
            });
            memory
        })
        .await
    }

    async fn instance_get_global(
        &mut self,
        instance: Instance,
        idx: u32,
    ) -> Result<Option<Global>> {
        self.with_store(move |store| instance.debug_global(&store, idx))
            .await
    }

    async fn instance_get_table(&mut self, instance: Instance, idx: u32) -> Result<Option<Table>> {
        self.with_store(move |store| instance.debug_table(&store, idx))
            .await
    }

    async fn instance_get_func(&mut self, instance: Instance, idx: u32) -> Result<Option<Func>> {
        self.with_store(move |mut store| store.debug_function(instance, idx))
            .await
    }

    async fn instance_get_tag(&mut self, instance: Instance, idx: u32) -> Result<Option<Tag>> {
        self.with_store(move |store| instance.debug_tag(&store, idx))
            .await
    }

    async fn memory_size_bytes(&mut self, memory: Memory) -> Result<u64> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => u64::try_from(memory.data_size(&store)).unwrap(),
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => u64::try_from(memory.data_size()).unwrap(),
        })
        .await
    }

    async fn memory_page_size(&mut self, memory: Memory) -> Result<u64> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => memory.page_size(&store),
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => memory.page_size(),
        })
        .await
    }

    async fn memory_grow(&mut self, memory: Memory, delta_bytes: u64) -> Result<u64> {
        self.with_store(move |mut store| -> Result<u64> {
            let page_size = match &memory {
                Memory::Unshared(memory) => memory.page_size(&store),
                #[cfg(feature = "threads")]
                Memory::Shared(memory) => memory.page_size(),
            };
            if delta_bytes & (page_size - 1) != 0 {
                return Err(wit::Error::MemoryGrowFailure.into());
            }
            let delta_pages = delta_bytes / page_size;
            let old_pages = match memory {
                Memory::Unshared(memory) => memory
                    .grow(store.store_mut().ok_or(wit::Error::ReadOnly)?, delta_pages)
                    .map_err(|_| wit::Error::MemoryGrowFailure)?,
                #[cfg(feature = "threads")]
                Memory::Shared(memory) => memory
                    .grow(delta_pages)
                    .map_err(|_| wit::Error::MemoryGrowFailure)?,
            };
            Ok(old_pages * page_size)
        })
        .await?
    }

    async fn memory_read_bytes(
        &mut self,
        memory: Memory,
        addr: u64,
        len: u64,
    ) -> Result<Option<Vec<u8>>> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => {
                let data = memory.data(&store);
                let addr = usize::try_from(addr).ok()?;
                let len = usize::try_from(len).ok()?;
                let end = addr.checked_add(len)?;
                data.get(addr..end).map(|s| s.to_vec())
            }
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => shared_memory_read_bytes(&memory, addr, len),
        })
        .await
    }

    async fn memory_write_bytes(
        &mut self,
        memory: Memory,
        addr: u64,
        bytes: Vec<u8>,
    ) -> Result<Option<()>> {
        self.with_store(move |mut store| write_bytes(&mut store, memory, addr, &bytes))
            .await?
    }

    async fn memory_read_u8(&mut self, memory: Memory, addr: u64) -> Result<Option<u8>> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => {
                let data = memory.data(&store);
                let addr = usize::try_from(addr).ok()?;
                Some(*data.get(addr)?)
            }
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => Some(shared_memory_read_bytes(&memory, addr, 1)?[0]),
        })
        .await
    }

    async fn memory_read_u16(&mut self, memory: Memory, addr: u64) -> Result<Option<u16>> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => {
                let data = memory.data(&store);
                let addr = usize::try_from(addr).ok()?;
                Some(u16::from_le_bytes([*data.get(addr)?, *data.get(addr + 1)?]))
            }
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => Some(u16::from_le_bytes(
                shared_memory_read_bytes(&memory, addr, 2)?
                    .try_into()
                    .unwrap(),
            )),
        })
        .await
    }

    async fn memory_read_u32(&mut self, memory: Memory, addr: u64) -> Result<Option<u32>> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => {
                let data = memory.data(&store);
                let addr = usize::try_from(addr).ok()?;
                Some(u32::from_le_bytes([
                    *data.get(addr)?,
                    *data.get(addr + 1)?,
                    *data.get(addr + 2)?,
                    *data.get(addr + 3)?,
                ]))
            }
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => Some(u32::from_le_bytes(
                shared_memory_read_bytes(&memory, addr, 4)?
                    .try_into()
                    .unwrap(),
            )),
        })
        .await
    }

    async fn memory_read_u64(&mut self, memory: Memory, addr: u64) -> Result<Option<u64>> {
        self.with_store(move |store| match memory {
            Memory::Unshared(memory) => {
                let data = memory.data(&store);
                let addr = usize::try_from(addr).ok()?;
                Some(u64::from_le_bytes([
                    *data.get(addr)?,
                    *data.get(addr + 1)?,
                    *data.get(addr + 2)?,
                    *data.get(addr + 3)?,
                    *data.get(addr + 4)?,
                    *data.get(addr + 5)?,
                    *data.get(addr + 6)?,
                    *data.get(addr + 7)?,
                ]))
            }
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => Some(u64::from_le_bytes(
                shared_memory_read_bytes(&memory, addr, 8)?
                    .try_into()
                    .unwrap(),
            )),
        })
        .await
    }

    async fn memory_write_u8(
        &mut self,
        memory: Memory,
        addr: u64,
        value: u8,
    ) -> Result<Option<()>> {
        self.with_store(move |mut store| write_bytes(&mut store, memory, addr, &[value]))
            .await?
    }

    async fn memory_write_u16(
        &mut self,
        memory: Memory,
        addr: u64,
        value: u16,
    ) -> Result<Option<()>> {
        self.with_store(move |mut store| {
            write_bytes(&mut store, memory, addr, &value.to_le_bytes())
        })
        .await?
    }

    async fn memory_write_u32(
        &mut self,
        memory: Memory,
        addr: u64,
        value: u32,
    ) -> Result<Option<()>> {
        self.with_store(move |mut store| {
            write_bytes(&mut store, memory, addr, &value.to_le_bytes())
        })
        .await?
    }

    async fn memory_write_u64(
        &mut self,
        memory: Memory,
        addr: u64,
        value: u64,
    ) -> Result<Option<()>> {
        self.with_store(move |mut store| {
            write_bytes(&mut store, memory, addr, &value.to_le_bytes())
        })
        .await?
    }

    async fn memory_watch(
        &mut self,
        memory: Memory,
        addr: u64,
        len: u64,
        watch: bool,
    ) -> Result<()> {
        let memory = match memory {
            Memory::Unshared(memory) => memory,
            // Shared memories have no shadow and cannot be watched.
            #[cfg(feature = "threads")]
            Memory::Shared(_) => return Err(wit::Error::UnsupportedType.into()),
        };
        self.with_store(move |mut store| -> Result<()> {
            let size = u64::try_from(memory.data_size(&store)).unwrap();
            let end = addr
                .checked_add(len)
                .filter(|&end| end <= size)
                .ok_or(wit::Error::OutOfBounds)?;
            if store.as_context().breakpoints().is_none() {
                return Err(wit::Error::UnsupportedType.into());
            }
            // The edit's own error, if any, is reported as
            // out-of-bounds; any error from applying it is returned
            // as-is.
            store
                .edit_breakpoints(|breakpoints| {
                    Ok(if watch {
                        breakpoints.watch(memory, addr..end)
                    } else {
                        breakpoints.unwatch(memory, addr..end)
                    })
                })?
                .map_err(|_| wit::Error::OutOfBounds.into())
        })
        .await?
    }

    async fn global_get(&mut self, global: Global) -> Result<WasmValue> {
        self.with_store(move |store| WasmValue::new(&store, global.get(&store)))
            .await?
    }

    async fn global_set(&mut self, global: Global, val: WasmValue) -> Result<()> {
        self.with_store(move |mut store| -> Result<()> {
            let mut store = store.store_mut().ok_or(wit::Error::ReadOnly)?;
            let mut v = val.into_val(&store)?;
            v.ensure_rooted(&mut store)?;
            global
                .set(store, v)
                .map_err(|_| wit::Error::MismatchedType)?;
            Ok(())
        })
        .await?
    }

    async fn table_len(&mut self, table: Table) -> Result<u64> {
        self.with_store(move |store| table.size(&store)).await
    }

    async fn table_get_element(&mut self, table: Table, index: u64) -> Result<WasmValue> {
        self.with_store(move |mut store| -> Result<WasmValue> {
            if index >= table.size(&store) {
                return Err(wit::Error::OutOfBounds.into());
            }
            let val = match store.store_mut() {
                Some(store) => table.get(store, index),
                None => table.get_if_initialized(&store, index),
            };
            WasmValue::new(&store, val.ok_or(wit::Error::OutOfBounds)?.into())
        })
        .await?
    }

    async fn table_set_element(&mut self, table: Table, index: u64, val: WasmValue) -> Result<()> {
        self.with_store(move |mut store| -> Result<()> {
            let mut store = store.store_mut().ok_or(wit::Error::ReadOnly)?;
            let mut r = val
                .into_val(&store)?
                .ref_()
                .ok_or(wit::Error::MismatchedType)?;
            r.ensure_rooted(&mut store)?;
            table
                .set(store, index, r)
                .map_err(|_| wit::Error::MismatchedType)?;
            Ok(())
        })
        .await?
    }

    async fn func_params(&mut self, func: Func) -> Result<Vec<wit::WasmType>> {
        self.with_store(move |store| {
            let ty = func.ty(&store);
            ty.params()
                .map(|ty| val_type_to_wasm_type(&ty))
                .collect::<Result<Vec<_>>>()
        })
        .await?
    }

    async fn func_results(&mut self, func: Func) -> Result<Vec<wit::WasmType>> {
        self.with_store(move |store| {
            let ty = func.ty(&store);
            ty.results()
                .map(|ty| val_type_to_wasm_type(&ty))
                .collect::<Result<Vec<_>>>()
        })
        .await?
    }

    async fn tag_params(&mut self, tag: Tag) -> Result<Vec<wit::WasmType>> {
        self.with_store(move |store| {
            let ty = tag.ty(&store);
            ty.ty()
                .params()
                .map(|ty| val_type_to_wasm_type(&ty))
                .collect::<Result<Vec<_>>>()
        })
        .await?
    }

    async fn tag_new(&mut self, engine: Engine, params: Vec<ValType>) -> Result<Tag> {
        self.with_store(move |mut store| {
            let store = store.store_mut().ok_or(wit::Error::ReadOnly)?;
            let func_ty = FuncType::new(&engine, params, []);
            let tag_ty = TagType::new(func_ty);
            Tag::new(store, &tag_ty)
        })
        .await?
    }

    async fn exnref_get_tag(&mut self, exn: WasmException) -> Result<Tag> {
        self.with_store(move |store| exn.to_unrooted(&store)?.tag(&store))
            .await?
    }

    async fn exnref_get_fields(&mut self, exn: WasmException) -> Result<Vec<WasmValue>> {
        self.with_store(move |store| {
            exn.to_unrooted(&store)?
                .fields(&store)?
                .map(|v| WasmValue::new(&store, v))
                .collect::<Result<Vec<_>>>()
        })
        .await?
    }

    async fn exnref_new(
        &mut self,
        tag: Tag,
        fields: Vec<WasmValue>,
    ) -> Result<OwnedRooted<ExnRef>> {
        self.with_store(move |mut store| -> Result<OwnedRooted<ExnRef>> {
            let mut store = store.store_mut().ok_or(wit::Error::ReadOnly)?;
            let exn_ty =
                ExnType::from_tag_type(&tag.ty(&store)).expect("tag type is already validated");
            let allocator =
                ExnRefPre::new(&mut store, exn_ty).map_err(|_| wit::Error::AllocFailure)?;
            let mut field_vals = fields
                .into_iter()
                .map(|v| v.into_val(&store))
                .collect::<Result<Vec<_>>>()?;
            Val::ensure_all_rooted(&mut store, &mut field_vals)?;
            let exn = ExnRef::new(&mut store, &allocator, &tag, &field_vals)
                .map_err(|_| wit::Error::AllocFailure)?;
            Ok(exn.to_owned_rooted(&mut store).unwrap())
        })
        .await?
    }

    async fn frame_instance(&mut self, frame: FrameHandle) -> Result<Instance> {
        self.with_store(move |store| -> Result<Instance> {
            Ok(frame
                .instance(&store)
                .map_err(|_| wit::Error::InvalidFrame)?)
        })
        .await?
    }

    async fn frame_func_and_pc(&mut self, frame: FrameHandle) -> Result<(u32, u32)> {
        self.with_store(move |store| -> Result<(u32, u32)> {
            let (func, pc) = frame
                .wasm_function_index_and_pc(&store)
                .map_err(|_| wit::Error::InvalidFrame)?
                .ok_or(wit::Error::NonWasmFrame)?;
            Ok((func.as_u32(), pc.raw()))
        })
        .await?
    }

    async fn frame_locals(&mut self, frame: FrameHandle) -> Result<Vec<WasmValue>> {
        self.with_store(move |store| -> Result<Vec<WasmValue>> {
            let n_locals = frame
                .num_locals(&store)
                .map_err(|_| wit::Error::InvalidFrame)?;
            let mut result = vec![];
            for i in 0..n_locals {
                let val = frame.local(&store, i).expect("checked for validity above");
                result.push(WasmValue::new(&store, val)?);
            }
            Ok(result)
        })
        .await?
    }

    async fn frame_stack(&mut self, frame: FrameHandle) -> Result<Vec<WasmValue>> {
        self.with_store(move |store| -> Result<Vec<WasmValue>> {
            let n_stacks = frame
                .num_stacks(&store)
                .map_err(|_| wit::Error::InvalidFrame)?;
            let mut result = vec![];
            for i in 0..n_stacks {
                let val = frame.stack(&store, i).expect("checked for validity above");
                result.push(WasmValue::new(&store, val)?);
            }
            Ok(result)
        })
        .await?
    }

    async fn frame_parent(&mut self, frame: FrameHandle) -> Result<Option<FrameHandle>> {
        self.with_store(move |store| -> Result<Option<FrameHandle>> {
            Ok(frame.parent(&store).map_err(|_| wit::Error::InvalidFrame)?)
        })
        .await?
    }

    async fn module_add_breakpoint(&mut self, module: Module, pc: u32) -> Result<()> {
        self.with_store(move |mut store| -> Result<()> {
            // The edit's own error, if any, is reported as an invalid
            // PC; any error from applying it is returned as-is.
            store
                .edit_breakpoints(|edit| {
                    Ok(edit.add_breakpoint(&module, wasmtime::ModulePC::new(pc)))
                })?
                .map_err(|_| wit::Error::InvalidPc.into())
        })
        .await?
    }

    async fn module_remove_breakpoint(&mut self, module: Module, pc: u32) -> Result<()> {
        self.with_store(move |mut store| -> Result<()> {
            // The edit's own error, if any, is reported as an invalid
            // PC; any error from applying it is returned as-is.
            store
                .edit_breakpoints(|edit| {
                    Ok(edit.remove_breakpoint(&module, wasmtime::ModulePC::new(pc)))
                })?
                .map_err(|_| wit::Error::InvalidPc.into())
        })
        .await?
    }

    async fn finish(&mut self, output: Option<&OutputHandler>) -> Result<()> {
        while !self.is_complete() {
            let result = self.run().await?;
            handle_output(output, result)?;
        }
        self.finish().await?;
        Ok(())
    }
}
