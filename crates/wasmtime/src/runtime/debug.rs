//! Debugging API.

use super::store::AsStoreOpaque;
use crate::code::StoreCode;
use crate::module::RegisterBreakpointState;
use crate::runtime::epoch_state::EpochStateHandle;
use crate::runtime::vm::LibcallEffectsRef;
use crate::store::WasmState;
use crate::sync::RwLock;
use crate::vm::{Activation, Backtrace};
use crate::{
    AnyRef, AsContext, AsContextMut, CodeMemory, ExnRef, Extern, ExternRef, Func, Instance, Module,
    OwnedRooted, StoreContext, StoreContextMut, Unrooted, Val,
    code::StoreCodePC,
    module::ModuleRegistry,
    store::StoreOpaque,
    vm::{CompiledModuleId, VMContext},
};
use crate::{Caller, Result, Store};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;
use core::{ffi::c_void, ptr::NonNull};
use wasmtime_environ::FrameTable;
// Re-export ModulePC so downstream crates can use it.
pub use wasmtime_environ::ModulePC;
use wasmtime_environ::{
    DefinedFuncIndex, EntityIndex, FrameInstPos, FrameStackShape, FrameStateSlot,
    FrameStateSlotOffset, FrameTableBreakpointData, FrameTableDescriptorIndex, FrameValType,
    FuncIndex, FuncKey, GlobalIndex, MemoryIndex, TableIndex, TagIndex, Trap,
};
use wasmtime_unwinder::{Frame, FrameCursor};

impl<T> Store<T> {
    /// Provide a frame handle for all activations, in order from
    /// innermost (most recently called) to outermost on the stack.
    ///
    /// An activation is a contiguous sequence of Wasm frames (called
    /// functions) that were called from host code and called back out
    /// to host code. If there are activations from multiple stores on
    /// the stack, for example if Wasm code in one store calls out to
    /// host code which invokes another Wasm function in another
    /// store, then the other stores are "opaque" to our view here in
    /// the same way that host code is.
    ///
    /// Returns an empty list if debug instrumentation is not enabled
    /// for the engine containing this store.
    pub fn debug_exit_frames(&mut self) -> impl Iterator<Item = FrameHandle> {
        self.as_store_opaque()
            .debug_exit_frames(LibcallEffectsRef::ALL)
    }

    /// Edit this store's breakpoints, single-stepping, or
    /// watchpoints, with `f`.
    ///
    /// The edits that `f` makes with the given [`BreakpointState`]
    /// take effect together once it returns `Ok`, and that result is
    /// returned. If `f` instead returns `Err` (or panics), none of its
    /// edits take effect. See [`BreakpointState`].
    ///
    /// # Errors
    ///
    /// Returns an error, and makes no edits, if guest debugging is not
    /// enabled, if `f` returns an error (which is returned), or if the
    /// store's code cannot be made writable to patch it.
    pub fn edit_breakpoints<R>(
        &mut self,
        f: impl FnOnce(&mut BreakpointState<'_>) -> Result<R>,
    ) -> Result<R> {
        self.as_store_opaque().edit_breakpoints(f)
    }

    /// Get a vector of all Instances held in the Store, for debug
    /// purposes.
    ///
    /// Guest debugging must be enabled for this accessor to return
    /// any instances. If it is not, an empty vector is returned.
    pub fn debug_all_instances(&mut self) -> Vec<Instance> {
        self.as_store_opaque().debug_all_instances()
    }

    /// Get a vector of all Modules held in the Store, for debug
    /// purposes.
    ///
    /// Guest debugging must be enabled for this accessor to return
    /// any modules. If it is not, an empty vector is returned.
    pub fn debug_all_modules(&mut self) -> Vec<Module> {
        self.as_store_opaque().debug_all_modules()
    }
}

impl<'a, T> StoreContextMut<'a, T> {
    /// Provide a frame handle for all activations, in order from
    /// innermost (most recently called) to outermost on the stack.
    ///
    /// See [`Store::debug_exit_frames`] for more details.
    pub fn debug_exit_frames(&mut self) -> impl Iterator<Item = FrameHandle> {
        self.0
            .as_store_opaque()
            .debug_exit_frames(LibcallEffectsRef::ALL)
    }

    /// Edit this store's breakpoints, single-stepping, or
    /// watchpoints, with `f`.
    ///
    /// See [`Store::edit_breakpoints`] for more details.
    pub fn edit_breakpoints<R>(
        self,
        f: impl FnOnce(&mut BreakpointState<'_>) -> Result<R>,
    ) -> Result<R> {
        self.0.as_store_opaque().edit_breakpoints(f)
    }

    /// Get a vector of all Instances held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_instances`] for more details.
    pub fn debug_all_instances(self) -> Vec<Instance> {
        self.0.as_store_opaque().debug_all_instances()
    }

    /// Get a vector of all Modules held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_modules`] for more details.
    pub fn debug_all_modules(self) -> Vec<Module> {
        self.0.as_store_opaque().debug_all_modules()
    }
}

impl<'a, T> Caller<'a, T> {
    /// Provide a frame handle for all activations, in order from
    /// innermost (most recently called) to outermost on the stack.
    ///
    /// See [`Store::debug_exit_frames`] for more details.
    pub fn debug_exit_frames(&mut self) -> impl Iterator<Item = FrameHandle> {
        self.store
            .0
            .as_store_opaque()
            .debug_exit_frames(LibcallEffectsRef::ALL)
    }

    /// Edit this store's breakpoints, single-stepping, or
    /// watchpoints, with `f`.
    ///
    /// See [`Store::edit_breakpoints`] for more details.
    pub fn edit_breakpoints<R>(
        &mut self,
        f: impl FnOnce(&mut BreakpointState<'_>) -> Result<R>,
    ) -> Result<R> {
        self.store.0.as_store_opaque().edit_breakpoints(f)
    }

    /// Get a vector of all Instances held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_instances`] for more details.
    pub fn debug_all_instances(&mut self) -> Vec<Instance> {
        self.store.0.as_store_opaque().debug_all_instances()
    }

    /// Get a vector of all Modules held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_modules`] for more details.
    pub fn debug_all_modules(&mut self) -> Vec<Module> {
        self.store.0.as_store_opaque().debug_all_modules()
    }
}

impl StoreOpaque {
    /// Sets or clears the watch bits of the bytes in `range` of `memory`; see
    /// [`BreakpointState::watch`].
    /// Check that the bytes in `range` of `memory` can be watched (or
    /// unwatched), returning the range as indices into its shadow.
    fn debug_check_watch(&self, memory: crate::Memory, range: Range<u64>) -> Result<Range<usize>> {
        let Some(shadow) = memory.vm_shadow(self) else {
            crate::error::bail!("watchpoints require guest debugging");
        };
        let start = usize::try_from(range.start)?;
        let end = usize::try_from(range.end)?;
        if start > end || end > shadow.bytes().len() {
            crate::error::bail!("watchpoint range is out of bounds of the memory");
        }
        Ok(start..end)
    }

    /// Watch (or unwatch) the bytes in `range` of `memory`, which
    /// must have been checked with `debug_check_watch`.
    fn debug_set_watch(&mut self, memory: crate::Memory, range: Range<usize>, watch: bool) {
        let shadow = memory
            .vm_shadow_mut(self)
            .expect("watch range was checked when it was recorded");
        for byte in &mut shadow.bytes_mut()[range] {
            if watch {
                *byte |= crate::runtime::vm::WATCH_DEBUG;
            } else {
                *byte &= !crate::runtime::vm::WATCH_DEBUG;
            }
        }
    }

    fn debug_exit_frames(
        &mut self,
        effects: LibcallEffectsRef,
    ) -> impl Iterator<Item = FrameHandle> {
        let activations = if self.engine().tunables().debug_guest {
            Backtrace::activations(self, effects)
        } else {
            vec![]
        };
        // SAFETY: these activations are currently active.
        unsafe { self.debug_exit_frames_of(activations) }
    }

    /// The exit frames of `activations`.
    ///
    /// # Safety
    ///
    /// The activations must be of this store, with intact stacks until it next
    /// runs Wasm.
    pub(crate) unsafe fn debug_exit_frames_of(
        &mut self,
        activations: impl IntoIterator<Item = Activation>,
    ) -> impl Iterator<Item = FrameHandle> {
        activations
            .into_iter()
            // SAFETY: inherited from this function's contract; we have a
            // mutable borrow of the store.
            .filter_map(|act| unsafe { FrameHandle::exit_frame(self, act) })
    }

    pub(crate) fn edit_breakpoints<R>(
        &mut self,
        f: impl FnOnce(&mut BreakpointState<'_>) -> Result<R>,
    ) -> Result<R> {
        crate::ensure!(
            self.engine().tunables().debug_guest,
            "guest debugging is not enabled"
        );

        let (breakpoints, _, _) = self.breakpoints_and_registry_and_engine_mut();
        let edited = breakpoints.clone();
        let mut state = BreakpointState {
            store: self,
            edited,
            pending: BTreeMap::new(),
            watches: Vec::new(),
        };
        // If `f` fails (or panics), `state` is discarded, and its edits
        // with it: nothing has been applied to the store, and in
        // particular all code remains executable.
        let result = f(&mut state)?;
        state.commit()?;
        Ok(result)
    }

    fn debug_all_instances(&self) -> Vec<Instance> {
        if !self.engine().tunables().debug_guest {
            return vec![];
        }

        self.all_instances().collect()
    }

    fn debug_all_modules(&self) -> Vec<Module> {
        if !self.engine().tunables().debug_guest {
            return vec![];
        }

        self.modules()
            .all_modules()
            .map(|(_, m)| m.clone())
            .collect()
    }
}

impl Instance {
    /// Get access to a global within this instance's globals index
    /// space.
    ///
    /// This permits accessing globals whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any global index that is out-of-bounds.
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_global(&self, store: impl AsContext, global_index: u32) -> Option<crate::Global> {
        self.debug_export(
            store.as_context().0,
            GlobalIndex::from_bits(global_index).into(),
        )
        .and_then(|s| s.into_global())
    }

    /// Get access to a memory (unshared only) within this instance's
    /// memory index space.
    ///
    /// This permits accessing memories whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any memory index that is out-of-bounds.
    ///
    /// `None` is returned for any shared memory (use
    /// `debug_shared_memory` instead).
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_memory(&self, store: impl AsContext, memory_index: u32) -> Option<crate::Memory> {
        self.debug_export(
            store.as_context().0,
            MemoryIndex::from_bits(memory_index).into(),
        )
        .and_then(|s| s.into_memory())
    }

    /// Get access to a shared memory within this instance's memory
    /// index space.
    ///
    /// This permits accessing memories whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any memory index that is out-of-bounds.
    ///
    /// `None` is returned for any unshared memory (use `debug_memory`
    /// instead).
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_shared_memory(
        &self,
        store: impl AsContext,
        memory_index: u32,
    ) -> Option<crate::SharedMemory> {
        self.debug_export(
            store.as_context().0,
            MemoryIndex::from_bits(memory_index).into(),
        )
        .and_then(|s| s.into_shared_memory())
    }

    /// Get access to a table within this instance's table index
    /// space.
    ///
    /// This permits accessing tables whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any table index that is out-of-bounds.
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_table(&self, store: impl AsContext, table_index: u32) -> Option<crate::Table> {
        self.debug_export(
            store.as_context().0,
            TableIndex::from_bits(table_index).into(),
        )
        .and_then(|s| s.into_table())
    }

    /// Get access to a function within this instance's function index
    /// space.
    ///
    /// This permits accessing functions whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any function index that is
    /// out-of-bounds.
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_function(
        &self,
        mut store: impl AsContextMut,
        function_index: u32,
    ) -> Option<crate::Func> {
        self.debug_export_mut(
            store.as_context_mut().0,
            FuncIndex::from_bits(function_index).into(),
        )
        .and_then(|s| s.into_func())
    }

    /// Get access to a tag within this instance's tag index space.
    ///
    /// This permits accessing tags whether they are exported or
    /// not. However, it is only available for purposes of debugging,
    /// and so is only permitted when `guest_debug` is enabled in the
    /// Engine's configuration. The intent of the Wasmtime API is to
    /// enforce the Wasm type system's encapsulation even in the host
    /// API, except where necessary for developer tooling.
    ///
    /// `None` is returned for any tag index that is out-of-bounds.
    ///
    /// `None` is returned if guest-debugging is not enabled in the
    /// engine configuration for this Store.
    pub fn debug_tag(&self, store: impl AsContext, tag_index: u32) -> Option<crate::Tag> {
        self.debug_export(store.as_context().0, TagIndex::from_bits(tag_index).into())
            .and_then(|s| s.into_tag())
    }

    /// Looks up the entity at `index` in this instance's index
    /// spaces, for debugging. Returns `None` if guest debugging is
    /// disabled, if `index` is out of bounds, or if `index` refers to
    /// a function.
    ///
    /// This needs only shared access to the store, so it cannot
    /// return functions (because of lazy init); use
    /// `debug_export_mut` for those.
    fn debug_export(&self, store: &StoreOpaque, index: EntityIndex) -> Option<Extern> {
        if !store.engine().tunables().debug_guest {
            return None;
        }

        let env_module = self._module(store).env_module();
        if !env_module.is_valid(index) {
            return None;
        }
        let export = store[self.id].get_export_by_index(store.id(), index)?;
        Some(Extern::from_wasmtime_export(export, store.engine()))
    }

    /// Like `debug_export`, but also returns functions.
    ///
    /// Looking up a function needs mutable access to the store because an
    /// instance's defined functions' `VMFuncRef`s are initialized lazily, on
    /// first use, and looking one up may be that first use.
    fn debug_export_mut(&self, store: &mut StoreOpaque, index: EntityIndex) -> Option<Extern> {
        if !store.engine().tunables().debug_guest {
            return None;
        }

        let env_module = self._module(store).env_module();
        if !env_module.is_valid(index) {
            return None;
        }
        let store_id = store.id();
        let (instance, registry) = store.instance_and_module_registry_mut(self.id());
        // SAFETY: the `store` and `registry` are associated with
        // this instance as we fetched the instance directly from
        // the store above.
        let export = unsafe { instance.get_export_by_index_mut(registry, store_id, index) };
        Some(Extern::from_wasmtime_export(export, store.engine()))
    }
}

impl<'a, T> StoreContext<'a, T> {
    /// Get a vector of all Instances held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_instances`] for more details.
    pub fn debug_all_instances(self) -> Vec<Instance> {
        self.0.debug_all_instances()
    }

    /// Get a vector of all Modules held in the Store, for debug
    /// purposes.
    ///
    /// See [`Store::debug_all_modules`] for more details.
    pub fn debug_all_modules(self) -> Vec<Module> {
        self.0.debug_all_modules()
    }

    /// Return all breakpoints.
    pub fn breakpoints(self) -> Option<impl Iterator<Item = Breakpoint> + 'a> {
        if !self.engine().tunables().debug_guest {
            return None;
        }

        let (breakpoints, registry) = self.0.breakpoints_and_registry();
        Some(breakpoints.breakpoints(registry))
    }

    /// Indicate whether single-step mode is enabled.
    pub fn is_single_step(&self) -> bool {
        let (breakpoints, _) = self.0.breakpoints_and_registry();
        breakpoints.is_single_step()
    }
}

/// A handle to a stack frame, valid as long as execution is not
/// resumed in the associated `Store`.
///
/// This handle can be held and cloned and used to refer to a frame
/// within a paused store. It is cheap: it internally consists of a
/// pointer to the actual frame, together with some metadata to
/// determine when that pointer has gone stale.
///
/// At the API level, any usage of this frame handle requires a
/// mutable borrow of the `Store`, because the `Store` logically owns
/// the stack(s) for any execution within it. However, the existence
/// of the handle itself does not hold a borrow on the `Store`; hence,
/// the `Store` can continue to be used and queried, and some state
/// (e.g. memories, tables, GC objects) can even be mutated, as long
/// as execution is not resumed. The intent of this API is to allow a
/// wide variety of debugger implementation strategies that expose
/// stack frames and also allow other commands/actions at the same
/// time.
///
/// The user can use [`FrameHandle::is_valid`] to determine if the
/// handle is still valid and usable.
#[derive(Clone)]
pub struct FrameHandle {
    /// The unwinder cursor at this frame.
    cursor: FrameCursor,

    /// The index of the virtual frame within the physical frame.
    virtual_frame_idx: usize,

    /// Encapsulated proof/witness that Wasm has not executed in this
    /// store since this handle was created. Internally this holds a
    /// snapshot of the monotonically incrementing counter that is
    /// bumped whenever Wasm executes in the store.
    wasm_state: EpochStateHandle<WasmState>,
}

impl FrameHandle {
    /// Create a new FrameHandle at the exit frame of an activation.
    ///
    /// # Safety
    ///
    /// The provided activation must be valid currently.
    unsafe fn exit_frame(store: &StoreOpaque, activation: Activation) -> Option<FrameHandle> {
        // SAFETY: activation is valid as per our safety condition.
        let mut cursor = unsafe { activation.cursor() };

        // Find the first virtual frame. Each physical frame may have
        // zero or more virtual frames.
        while !cursor.done() {
            let frames = FrameDataCache::frames(store, cursor.frame());
            if frames.len() > 0 {
                return Some(FrameHandle {
                    cursor,
                    virtual_frame_idx: 0,
                    wasm_state: store.wasm_state().handle(),
                });
            }
            // SAFETY: activation is still valid (valid on entry per
            // our safety condition, and we have not returned control
            // since above).
            unsafe {
                cursor.advance(store.unwinder());
            }
        }

        None
    }

    /// Determine whether this handle can still be used to refer to a
    /// frame.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn is_valid(&self, store: impl AsContext) -> bool {
        self.is_valid_impl(store.as_context().0)
    }

    fn is_valid_impl(&self, store: &StoreOpaque) -> bool {
        self.wasm_state.is_valid(store.wasm_state())
    }

    /// Get a handle to the next frame up the activation (the one that
    /// called this frame), if any.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn parent(&self, store: impl AsContext) -> Result<Option<FrameHandle>> {
        let store = store.as_context().0;
        if !self.is_valid_impl(store) {
            crate::error::bail!("Frame handle is no longer valid.");
        }

        let mut parent = self.clone();
        parent.virtual_frame_idx += 1;

        while !parent.cursor.done() {
            let frames = FrameDataCache::frames(store, parent.cursor.frame());
            if parent.virtual_frame_idx < frames.len() {
                return Ok(Some(parent));
            }
            parent.virtual_frame_idx = 0;
            // SAFETY: activation is valid because we checked validity
            // wrt execution version at the top of this function, and
            // we have not returned since.
            unsafe {
                parent.cursor.advance(store.unwinder());
            }
        }

        Ok(None)
    }

    fn frame_data(&self, store: &StoreOpaque) -> Result<FrameDataRef> {
        if !self.is_valid_impl(store) {
            crate::error::bail!("Frame handle is no longer valid.");
        }
        let frames = FrameDataCache::frames(store, self.cursor.frame());
        // `virtual_frame_idx` counts up for ease of iteration
        // behavior, while the frames are stored in outer-to-inner
        // (i.e., caller to callee) order, so we need to reverse here.
        let index = frames.len() - 1 - self.virtual_frame_idx;
        Ok(FrameDataRef { frames, index })
    }

    fn raw_instance<'a>(&self, store: &StoreOpaque) -> Result<&'a crate::vm::Instance> {
        let frame_data = self.frame_data(store)?;

        // Read out the vmctx slot.

        // SAFETY: vmctx is always at offset 0 in the slot.  (See
        // crates/cranelift/src/func_environ.rs in
        // `update_stack_slot_vmctx()`.)  The frame/activation is
        // still valid because we verified this in `frame_data` above.
        let vmctx: usize =
            unsafe { *(frame_data.slot_addr(self.cursor.frame().fp()) as *mut usize) };
        let vmctx: *mut VMContext = core::ptr::with_exposed_provenance_mut(vmctx);
        let vmctx = NonNull::new(vmctx).expect("null vmctx in debug state slot");
        // SAFETY: the stored vmctx value is a valid instance in this
        // store; we only visit frames from this store in the
        // backtrace.
        let instance = unsafe { crate::vm::Instance::from_vmctx(vmctx) };
        // SAFETY: the instance pointer read above is valid.
        Ok(unsafe { instance.as_ref() })
    }

    /// Get the instance associated with the current frame.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn instance(&self, store: impl AsContext) -> Result<Instance> {
        let store = store.as_context().0;
        let instance = self.raw_instance(store)?;
        Ok(Instance::from_wasmtime(instance.id(), store))
    }

    /// Get the module associated with the current frame, if any
    /// (i.e., not a container instance for a host-created entity).
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn module<'a, T: 'static>(
        &self,
        store: impl Into<StoreContext<'a, T>>,
    ) -> Result<Option<&'a Module>> {
        let store = store.into();
        let instance = self.raw_instance(store.0)?;
        Ok(instance.runtime_module())
    }

    /// Get the raw function index associated with the current frame, and the
    /// module-relative PC as an offset within the module binary, if
    /// this is a Wasm function directly from the given `Module`
    /// (rather than a trampoline).
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn wasm_function_index_and_pc(
        &self,
        store: impl AsContext,
    ) -> Result<Option<(DefinedFuncIndex, ModulePC)>> {
        let store = store.as_context();
        let frame_data = self.frame_data(store.0)?;
        let FuncKey::DefinedWasmFunction(module, func) = frame_data.func_key else {
            return Ok(None);
        };
        let wasm_pc = frame_data.wasm_pc;
        debug_assert_eq!(
            module,
            self.module(&store)?
                .expect("module should be defined if this is a defined function")
                .env_module()
                .module_index
        );
        Ok(Some((func, wasm_pc)))
    }

    /// Get the number of locals in this frame.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn num_locals(&self, store: impl AsContext) -> Result<u32> {
        let frame_data = self.frame_data(store.as_context().0)?;
        Ok(u32::try_from(frame_data.locals.len()).unwrap())
    }

    /// Get the depth of the operand stack in this frame.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came from.
    pub fn num_stacks(&self, store: impl AsContext) -> Result<u32> {
        let frame_data = self.frame_data(store.as_context().0)?;
        Ok(u32::try_from(frame_data.stack.len()).unwrap())
    }

    /// Get the type and value of the given local in this frame.
    ///
    /// A GC reference is returned as an unrooted reference
    /// ([`MaybeRooted::Unrooted`](crate::MaybeRooted::Unrooted)), valid until
    /// the store's GC heap next changes, for example when execution resumes;
    /// root it with [`Val::ensure_rooted`] to keep it for longer.
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came
    /// from, or if the index is out-of-range (greater than
    /// `num_locals()`).
    pub fn local(&self, store: impl AsContext, index: u32) -> Result<Val> {
        let store = store.as_context().0;
        let frame_data = self.frame_data(store)?;
        let (offset, ty) = frame_data.locals[usize::try_from(index).unwrap()];
        let slot_addr = frame_data.slot_addr(self.cursor.frame().fp());
        // SAFETY: compiler produced metadata to describe this local
        // slot and stored a value of the correct type into it. Slot
        // address is valid because we checked liveness of the
        // activation/frame via `frame_data` above.
        Ok(unsafe { read_value(store, slot_addr, offset, ty) })
    }

    /// Get the type and value of the given operand-stack value in
    /// this frame.
    ///
    /// Index 0 corresponds to the bottom-of-stack, and higher indices
    /// from there are more recently pushed values.  In other words,
    /// index order reads the Wasm virtual machine's abstract stack
    /// state left-to-right.
    ///
    /// A GC reference is returned as an unrooted reference, as with
    /// [`FrameHandle::local`].
    ///
    /// # Panics
    ///
    /// Panics if `store` is not the store this frame handle came
    /// from, or if the index is out-of-range (greater than
    /// `num_stacks()`).
    pub fn stack(&self, store: impl AsContext, index: u32) -> Result<Val> {
        let store = store.as_context().0;
        let frame_data = self.frame_data(store)?;
        let (offset, ty) = frame_data.stack[usize::try_from(index).unwrap()];
        let slot_addr = frame_data.slot_addr(self.cursor.frame().fp());
        // SAFETY: compiler produced metadata to describe this
        // operand-stack slot and stored a value of the correct type
        // into it. Slot address is valid because we checked liveness
        // of the activation/frame via `frame_data` above.
        Ok(unsafe { read_value(store, slot_addr, offset, ty) })
    }
}

/// A cache from `StoreCodePC`s for modules' private code within a
/// store to pre-computed layout data for the virtual stack frame(s)
/// present at that physical PC.
pub(crate) struct FrameDataCache {
    /// For a given physical PC, the list of virtual frames, from
    /// outer (caller) to inner (most recently called/inlined).
    by_pc: RwLock<BTreeMap<StoreCodePC, Arc<[FrameData]>>>,
}

impl FrameDataCache {
    pub(crate) fn new() -> FrameDataCache {
        FrameDataCache {
            by_pc: RwLock::new(BTreeMap::new()),
        }
    }

    /// Look up (or compute and cache) the list of `FrameData`s for a
    /// physical `Frame`.
    fn frames(store: &StoreOpaque, frame: Frame) -> Arc<[FrameData]> {
        let pc = StoreCodePC::from_raw(frame.pc());
        let cache = &store.frame_data_cache().by_pc;
        if let Some(frames) = cache.read().get(&pc) {
            return frames.clone();
        }
        // Compute without holding the lock. If another thread fills
        // in the same PC meanwhile, keep whichever was inserted first;
        // both are equal.
        let frames: Arc<[FrameData]> = Self::compute(store.modules(), frame).into();
        cache.write().entry(pc).or_insert(frames).clone()
    }

    fn compute(registry: &ModuleRegistry, frame: Frame) -> Vec<FrameData> {
        // Although inlining can mix modules, `module` is the module that
        // actually contains the physical PC (i.e., the outermost function
        // that inlined the others).
        let (frame_table, frames) = VirtualFrame::decode(registry, frame.pc());
        frames
            .into_iter()
            .map(|frame| FrameData::compute(frame, &frame_table))
            .collect()
    }
}

/// A reference to one virtual frame's `FrameData` in a
/// `FrameDataCache` entry.
struct FrameDataRef {
    frames: Arc<[FrameData]>,
    index: usize,
}

impl core::ops::Deref for FrameDataRef {
    type Target = FrameData;
    fn deref(&self) -> &FrameData {
        &self.frames[self.index]
    }
}

/// Internal data pre-computed for one stack frame.
///
/// This represents one frame as produced by the progpoint lookup
/// (Wasm PC, frame descriptor index, stack shape).
struct VirtualFrame {
    /// The module-relative Wasm PC for this frame.
    wasm_pc: ModulePC,
    /// The frame descriptor for this frame.
    frame_descriptor: FrameTableDescriptorIndex,
    /// The stack shape for this frame.
    stack_shape: FrameStackShape,
}

impl VirtualFrame {
    /// Return virtual frames corresponding to a physical frame, from
    /// outermost to innermost.
    ///
    /// Also returns the frame table for the code containing `pc`.
    fn decode(registry: &ModuleRegistry, pc: usize) -> (FrameTable<'_>, Vec<VirtualFrame>) {
        // Note that this frame may be running out of the engine's copy of
        // code, rather than the store's, if it's a store-invariant function
        // such as a trampoline; see `code_memory_by_pc`.
        let (code, offset) = registry
            .code_memory_by_pc(pc)
            .expect("Wasm frame PC does not correspond to a module");
        let table = code.frame_table().unwrap();
        let pc = u32::try_from(offset).expect("PC offset too large");
        // Functions without any program points (e.g. the module
        // start function, or trampolines) have no virtual frames.
        let frames = table
            .find_program_point(pc, FrameInstPos::Post)
            .into_iter()
            .flatten()
            .map(|(wasm_pc, frame_descriptor, stack_shape)| VirtualFrame {
                wasm_pc,
                frame_descriptor,
                stack_shape,
            })
            .collect();

        (table, frames)
    }
}

/// Data computed when we visit a given frame.
#[derive(Clone)]
struct FrameData {
    slot_to_fp_offset: usize,
    func_key: FuncKey,
    wasm_pc: ModulePC,
    /// Shape of locals in this frame.
    ///
    /// We need to store this locally because `FrameView` cannot
    /// borrow the store: it needs a mut borrow, and an iterator
    /// cannot yield the same mut borrow multiple times because it
    /// cannot control the lifetime of the values it yields (the
    /// signature of `next()` does not bound the return value to the
    /// `&mut self` arg).
    locals: Vec<(FrameStateSlotOffset, FrameValType)>,
    /// Shape of the stack slots at this program point in this frame.
    ///
    /// In addition to the borrowing-related reason above, we also
    /// materialize this because we want to provide O(1) access to the
    /// stack by depth, and the frame slot descriptor stores info in a
    /// linked-list (actually DAG, with dedup'ing) way.
    stack: Vec<(FrameStateSlotOffset, FrameValType)>,
}

impl FrameData {
    fn compute(frame: VirtualFrame, frame_table: &FrameTable<'_>) -> Self {
        // Parse the frame descriptor.
        let (data, slot_to_fp_offset) = frame_table
            .frame_descriptor(frame.frame_descriptor)
            .unwrap();
        let frame_state_slot = FrameStateSlot::parse(data).unwrap();
        let slot_to_fp_offset = usize::try_from(slot_to_fp_offset).unwrap();

        // Materialize the stack shape so we have O(1) access to its
        // elements, and so we don't need to keep the borrow to the
        // module alive.
        let mut stack = frame_state_slot
            .stack(frame.stack_shape)
            .collect::<Vec<_>>();
        stack.reverse(); // Put top-of-stack last.

        // Materialize the local offsets/types so we don't need to
        // keep the borrow to the module alive.
        let locals = frame_state_slot.locals().collect::<Vec<_>>();

        FrameData {
            slot_to_fp_offset,
            func_key: frame_state_slot.func_key(),
            wasm_pc: frame.wasm_pc,
            stack,
            locals,
        }
    }

    fn slot_addr(&self, fp: usize) -> *mut u8 {
        let fp: *mut u8 = core::ptr::with_exposed_provenance_mut(fp);
        fp.wrapping_sub(self.slot_to_fp_offset)
    }
}

/// Read the value at the given offset.
///
/// # Safety
///
/// The `offset` and `ty` must correspond to a valid value written
/// to the frame by generated code of the correct type. This will
/// be the case if this information comes from the frame tables
/// (as long as the frontend that generates the tables and
/// instrumentation is correct, and as long as the tables are
/// preserved through serialization).
unsafe fn read_value(
    store: &StoreOpaque,
    slot_base: *const u8,
    offset: FrameStateSlotOffset,
    ty: FrameValType,
) -> Val {
    let address = unsafe { slot_base.offset(isize::try_from(offset.offset()).unwrap()) };

    // SAFETY: each case reads a value from memory that should be valid
    // according to our safety condition. State-slot values are packed without
    // alignment padding, so these loads must accept unaligned addresses.
    let raw = || unsafe { (address as *const u32).read_unaligned() };
    match ty {
        FrameValType::I32 => Val::I32(unsafe { (address as *const i32).read_unaligned() }),
        FrameValType::I64 => Val::I64(unsafe { (address as *const i64).read_unaligned() }),
        FrameValType::F32 => Val::F32(raw()),
        FrameValType::F64 => Val::F64(unsafe { (address as *const u64).read_unaligned() }),
        FrameValType::V128 => {
            // Vectors are always stored as little-endian.
            let value =
                unsafe { u128::from_le_bytes((address as *const [u8; 16]).read_unaligned()) };
            Val::V128(value.into())
        }
        FrameValType::AnyRef => Val::from(Unrooted::<AnyRef>::from_raw_u32(store, raw())),
        FrameValType::ExnRef => Val::from(Unrooted::<ExnRef>::from_raw_u32(store, raw())),
        FrameValType::ExternRef => Val::from(Unrooted::<ExternRef>::from_raw_u32(store, raw())),
        FrameValType::FuncRef => {
            let value = unsafe { (address as *const *mut c_void).read_unaligned() };
            // SAFETY: the slot holds a function reference of this store.
            let value = NonNull::new(value.cast())
                .map(|f| unsafe { Func::from_vm_func_ref(store.id(), f) });
            Val::FuncRef(value)
        }
        FrameValType::ContRef => {
            unimplemented!("contref values are not implemented in the host API yet")
        }
    }
}

/// Compute raw pointers to all GC refs in the given frame.
// Note: ideally this would be an impl Iterator, but this is quite
// awkward because of the locally computed data (FrameStateSlot::parse
// structured result) within the closure borrowed by a nested closure.
#[cfg(feature = "gc")]
pub(crate) fn gc_refs_in_frame<'a>(ft: FrameTable<'a>, pc: u32, fp: *mut usize) -> Vec<*mut u32> {
    let fp = fp.cast::<u8>();
    let mut ret = vec![];
    if let Some(frames) = ft.find_program_point(pc, FrameInstPos::Post) {
        for (_wasm_pc, frame_desc, stack_shape) in frames {
            let (frame_desc_data, slot_to_fp_offset) = ft.frame_descriptor(frame_desc).unwrap();
            let frame_base = unsafe { fp.offset(-isize::try_from(slot_to_fp_offset).unwrap()) };
            let frame_desc = FrameStateSlot::parse(frame_desc_data).unwrap();
            for (offset, ty) in frame_desc.stack_and_locals(stack_shape) {
                match ty {
                    FrameValType::AnyRef | FrameValType::ExnRef | FrameValType::ExternRef => {
                        let slot = unsafe {
                            frame_base
                                .offset(isize::try_from(offset.offset()).unwrap())
                                .cast::<u32>()
                        };
                        ret.push(slot);
                    }
                    FrameValType::ContRef | FrameValType::FuncRef => {}
                    FrameValType::I32
                    | FrameValType::I64
                    | FrameValType::F32
                    | FrameValType::F64
                    | FrameValType::V128 => {}
                }
            }
        }
    }
    ret
}

/// One debug event that occurs when running Wasm code on a store with
/// a debug handler attached.
#[derive(Debug)]
pub enum DebugEvent<'a> {
    /// A [`wasmtime::Error`](crate::Error) was raised by a hostcall.
    HostcallError(&'a crate::Error),
    /// An exception is thrown by wasm.
    ///
    /// Note that the exception may be caught by wasm if there's an appropriate
    /// handler on the stack, but the stack hasn't been searched yet. The
    /// debugger can inject its own exception or overwrite this exception if
    /// desired.
    Exception(OwnedRooted<ExnRef>),
    /// A Wasm trap occurred.
    Trap(Trap),
    /// A breakpoint was reached.
    Breakpoint,
    /// An epoch yield occurred.
    EpochYield,
    /// Guest code is about to write watched bytes of a linear memory; see
    /// [`BreakpointState::watch`]. The write happens
    /// once the handler returns.
    Watchpoint(WatchpointHit),
}

/// A guest write to watched bytes of a linear memory, reported before the
/// write happens.
#[derive(Clone, Copy, Debug)]
pub struct WatchpointHit {
    /// The memory being written.
    pub memory: crate::Memory,
    /// The address of the write's first byte.
    pub address: u64,
    /// The number of bytes written, of which at least one is watched.
    pub len: u64,
    /// For a store of up to 16 bytes, the bits being stored (in
    /// little-endian order, so the first byte is the least significant).
    /// `None` for bulk memory operations.
    pub value: Option<u128>,
}

impl PartialEq for WatchpointHit {
    fn eq(&self, other: &Self) -> bool {
        self.memory.same(&other.memory)
            && (self.address, self.len, self.value) == (other.address, other.len, other.value)
    }
}

impl Eq for WatchpointHit {}

/// A handler for debug events.
///
/// This is an async callback that is invoked directly within the
/// context of a debug event that occurs, i.e., with the Wasm code
/// still on the stack. The callback can thus observe that stack, up
/// to the most recent entry to Wasm.[^1]
///
/// Because this callback receives a `StoreContextMut`, it has full
/// access to any state that any other hostcall has, including the
/// `T`. In that way, it is like an epoch-deadline callback or a
/// call-hook callback. It also "freezes" the entire store for the
/// duration of the debugger callback future.
///
/// In the future, we expect to provide an "externally async" API on
/// the `Store` that allows receiving a stream of debug events and
/// accessing the store mutably while frozen; that will need to
/// integrate with [`Store::run_concurrent`] to properly timeslice and
/// scope the mutable access to the store, and has not been built
/// yet. In the meantime, it should be possible to build a fully
/// functional debugger with this async-callback API by channeling
/// debug events out, and requests to read the store back in, over
/// message-passing channels between the callback and an external
/// debugger main loop.
///
/// Note that the `handle` hook may use its mutable store access to
/// invoke another Wasm. Debug events will also be caught and will
/// cause further `handle` invocations during this recursive
/// invocation. It is up to the debugger to handle any implications of
/// this reentrancy (e.g., implications on a duplex channel protocol
/// with an event/continue handshake) if it does so.
///
/// Note also that this trait has `Clone` as a supertrait, and the
/// handler is cloned at every invocation as an artifact of the
/// internal ownership structure of Wasmtime: the handler itself is
/// owned by the store, but also receives a mutable borrow to the
/// whole store, so we need to clone it out to invoke it. It is
/// recommended that this trait be implemented by a type that is cheap
/// to clone: for example, a single `Arc` handle to debugger state.
///
/// [^1]: Providing visibility further than the most recent entry to
///       Wasm is not directly possible because it could see into
///       another async stack, and the stack that polls the future
///       running a particular Wasm invocation could change after each
///       suspend point in the handler.
///
/// [`Store::run_concurrent`]: crate::Store::run_concurrent
pub trait DebugHandler: Clone + Send + Sync + 'static {
    /// The data expected on the store that this handler is attached
    /// to.
    type Data;

    /// Handle a debug event.
    fn handle(
        &self,
        store: StoreContextMut<'_, Self::Data>,
        event: DebugEvent<'_>,
    ) -> impl Future<Output = ()> + Send;
}

/// Breakpoint state for modules within a store.
#[derive(Clone, Default)]
pub(crate) struct Breakpoints {
    /// Single-step mode.
    single_step: bool,
    /// Breakpoints added individually. Maps from the actual
    /// (possibly slipped-forward) breakpoint key to a reference
    /// count. Multiple requested PCs may map to the same actual
    /// breakpoint when they are slipped forward.
    ///
    /// Slipping is a pure function of the module and requested PC
    /// (see `BreakpointState::actual_key`), so `remove_breakpoint`
    /// recomputes it rather than recording it per request.
    breakpoints: BTreeMap<BreakpointKey, usize>,
}

/// A breakpoint.
pub struct Breakpoint {
    /// Reference to the module in which we are setting the breakpoint.
    pub module: Module,
    /// Module-relative Wasm PC offset.
    pub pc: ModulePC,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct BreakpointKey(CompiledModuleId, ModulePC);

impl BreakpointKey {
    fn from_raw(module: &Module, pc: ModulePC) -> BreakpointKey {
        BreakpointKey(module.id(), pc)
    }

    fn get(&self, registry: &ModuleRegistry) -> Breakpoint {
        let module = registry
            .module_by_compiled_id(self.0)
            .expect("Module should not have been removed from Store")
            .clone();
        Breakpoint { module, pc: self.1 }
    }
}

/// A store's breakpoint state: its breakpoints, single-stepping, and
/// watchpoints, borrowed for editing.
///
/// Available within [`Store::edit_breakpoints`] (or the same method on
/// [`StoreContextMut`] and [`Caller`]).
///
/// Edits made with a `BreakpointState` take effect together once the
/// closure passed to `edit_breakpoints` returns `Ok`. This batches the
/// code-patching that breakpoints and single-stepping require, which
/// has some overhead (e.g. syscalls to write-protect/re-publish code).
/// If the closure instead returns `Err` or panics, or applying the
/// edits fails, none of them take effect.
///
/// An edit method that returns an error makes no edit, so the closure
/// may handle the error and carry on to make (and keep) other edits.
pub struct BreakpointState<'a> {
    store: &'a mut StoreOpaque,
    /// The store's breakpoint state with the edits made so far, which
    /// replaces the store's on commit.
    edited: Breakpoints,
    /// Code that must be re-patched on commit, to match `edited`.
    ///
    /// Code is patched only on commit, rather than as edits are made,
    /// so that it is never left unpublished (non-executable) if the
    /// edits are not committed (e.g. on a panic).
    pending: BTreeMap<StoreCodePC, PendingPatches>,
    /// Watchpoint edits to apply on commit, in order: memory, range
    /// (already checked) within its shadow, and whether to watch or
    /// unwatch.
    watches: Vec<(crate::Memory, Range<usize>, bool)>,
}

/// Breakpoint sites within one `StoreCode` that must be re-patched.
#[derive(Default)]
struct PendingPatches {
    /// Modules all of whose breakpoint sites must be re-patched
    /// (because single-stepping is toggled).
    modules: BTreeSet<CompiledModuleId>,
    /// Individual breakpoint sites that must be re-patched.
    sites: BTreeSet<BreakpointKey>,
}

impl Breakpoints {
    pub(crate) fn breakpoints<'a>(
        &'a self,
        registry: &'a ModuleRegistry,
    ) -> impl Iterator<Item = Breakpoint> + 'a {
        self.breakpoints.keys().map(|key| key.get(registry))
    }

    pub(crate) fn is_single_step(&self) -> bool {
        self.single_step
    }

    /// Internal helper to patch a new module for
    /// single-stepping. When a module is newly registered in a
    /// `Store`, we need to patch all breakpoints into the copy for
    /// this `Store` if single-stepping is currently enabled.
    pub(crate) fn patch_new_module(&self, code: &mut StoreCode, module: &Module) -> Result<()> {
        // Apply single-step state if single-stepping is enabled. Note
        // that no other individual breakpoints will exist yet (as
        // this is a newly registered module).
        //
        // Note that this may run while a `BreakpointState` is editing
        // other modules that share this code (as the modules within a
        // component do). That is fine: the `BreakpointState` leaves
        // code published until its edits are committed.
        if self.single_step {
            let mem = code.code_memory_mut().unwrap();
            mem.unpublish()?;
            BreakpointState::apply_single_step(mem, module, true, |_key| false);
            mem.publish()?;
        }
        Ok(())
    }
}

impl<'a> BreakpointState<'a> {
    /// Errors if `module` does not belong to the same engine as the store
    /// being edited.
    ///
    /// The module registry rejects foreign modules on its own, but breakpoint
    /// bookkeeping is updated before a module reaches the registry, and
    /// removing a breakpoint that was never added does not touch the registry
    /// at all. So this editing session checks up front as well.
    fn check_engine(&self, module: &Module) -> Result<()> {
        crate::ensure!(
            crate::Engine::same(self.store.engine(), module.engine()),
            "cross-`Engine` breakpoint editing is not supported"
        );
        Ok(())
    }

    /// Register `module` with the store if it is not already, and get
    /// the base of its code, for which patches are pending.
    fn register(&mut self, module: &Module) -> Result<StoreCodePC> {
        let (committed, registry, _) = self.store.breakpoints_and_registry_and_engine_mut();
        let store_code_pc =
            registry.store_code_base_or_register(module, RegisterBreakpointState(committed))?;
        let pending = self.pending.entry(store_code_pc).or_default();
        // The module's code is patched for the committed
        // single-stepping state (including if it was just registered,
        // above), so if this transaction changes it, all of the
        // module's sites must be re-patched.
        if committed.single_step != self.edited.single_step {
            pending.modules.insert(module.id());
        }
        Ok(store_code_pc)
    }

    /// Get the `CodeMemory` for the code at `store_code_base`.
    fn code_memory(registry: &mut ModuleRegistry, store_code_base: StoreCodePC) -> &mut CodeMemory {
        registry
            .store_code_mut(store_code_base)
            .expect("code with pending patches must be registered")
            .code_memory_mut()
            .expect("Must have unique ownership of StoreCode in guest-debug mode")
    }

    fn patch<'b>(
        patches: impl Iterator<Item = FrameTableBreakpointData<'b>> + 'b,
        mem: &mut CodeMemory,
        enable: bool,
    ) {
        let mem = mem.text_mut();
        for patch in patches {
            let data = if enable { patch.enable } else { patch.disable };
            let mem = &mut mem[patch.offset..patch.offset + data.len()];
            log::trace!(
                "patch: offset 0x{:x} with enable={enable}: data {data:?} replacing {mem:?}",
                patch.offset
            );
            mem.copy_from_slice(data);
        }
    }

    /// The key for the breakpoint actually set for a request at `pc`
    /// in `module`: if `pc` does not fall exactly on an opcode
    /// boundary, it is "slipped" forward to the next available opcode
    /// PC.
    fn actual_key(module: &Module, pc: ModulePC) -> BreakpointKey {
        let frame_table = module
            .frame_table()
            .expect("Frame table must be present when guest-debug is enabled");
        let index = module.compiled_module().module_index();
        let actual_pc = frame_table.nearest_breakpoint(index, pc).unwrap_or(pc);
        if actual_pc != pc {
            log::trace!(
                "slipping breakpoint from {:?} to {actual_pc:?}",
                BreakpointKey::from_raw(module, pc)
            );
        }
        BreakpointKey::from_raw(module, actual_pc)
    }

    /// Add a breakpoint in the given module at the given PC in that
    /// module.
    ///
    /// If the requested PC does not fall exactly on an opcode
    /// boundary, the breakpoint is "slipped" forward to the next
    /// available opcode PC.
    ///
    /// No effect if the breakpoint is already set.
    ///
    /// # Errors
    ///
    /// Returns an error if `module` was not compiled by the same engine as
    /// the store being edited.
    pub fn add_breakpoint(&mut self, module: &Module, pc: ModulePC) -> Result<()> {
        self.check_engine(module)?;
        let actual_key = Self::actual_key(module, pc);

        // Register the module first, so that on failure no breakpoint
        // is recorded.
        let store_code_pc = self.register(module)?;
        let refcount = self.edited.breakpoints.entry(actual_key).or_insert(0);
        *refcount += 1;
        if *refcount == 1 {
            // First reference: the code must be patched.
            self.pending
                .entry(store_code_pc)
                .or_default()
                .sites
                .insert(actual_key);
        }
        Ok(())
    }

    /// Remove a breakpoint in the given module at the given PC in
    /// that module.
    ///
    /// No effect if the breakpoint was not set.
    ///
    /// # Errors
    ///
    /// Returns an error if `module` was not compiled by the same engine as
    /// the store being edited.
    pub fn remove_breakpoint(&mut self, module: &Module, pc: ModulePC) -> Result<()> {
        self.check_engine(module)?;
        let actual_key = Self::actual_key(module, pc);
        if !self.edited.breakpoints.contains_key(&actual_key) {
            return Ok(());
        }

        // Register the module (it already is, since it has a
        // breakpoint) before editing, so that on failure nothing
        // changes.
        let store_code_pc = self.register(module)?;
        let refcount = self.edited.breakpoints.get_mut(&actual_key).unwrap();
        *refcount -= 1;
        if *refcount == 0 {
            self.edited.breakpoints.remove(&actual_key);
            self.pending
                .entry(store_code_pc)
                .or_default()
                .sites
                .insert(actual_key);
        }
        Ok(())
    }

    fn apply_single_step<F: Fn(&BreakpointKey) -> bool>(
        mem: &mut CodeMemory,
        module: &Module,
        enabled: bool,
        key_enabled: F,
    ) {
        let table = module
            .frame_table()
            .expect("Frame table must be present when guest-debug is enabled");
        let index = module.compiled_module().module_index();
        for (wasm_pc, patch) in table.breakpoint_patches(index) {
            let key = BreakpointKey::from_raw(&module, wasm_pc);
            let this_enabled = enabled || key_enabled(&key);
            log::trace!(
                "single_step: enabled {enabled} key {key:?} -> this_enabled {this_enabled}"
            );
            Self::patch(core::iter::once(patch), mem, this_enabled);
        }
    }

    /// Turn on or off single-step mode.
    ///
    /// In single-step mode, a breakpoint event is emitted at every
    /// Wasm PC.
    pub fn single_step(&mut self, enabled: bool) -> Result<()> {
        log::trace!(
            "single_step({enabled}) with breakpoint set {:?}",
            self.edited.breakpoints
        );
        if self.edited.single_step == enabled {
            // No change to current state; don't go through the effort
            // of re-patching code.
            return Ok(());
        }
        self.edited.single_step = enabled;
        let modules = self
            .store
            .modules()
            .all_modules()
            .map(|(_, m)| m.clone())
            .collect::<Vec<_>>();
        for module in modules {
            // Already registered, so this cannot fail.
            let store_code_pc = self.register(&module)?;
            self.pending
                .entry(store_code_pc)
                .or_default()
                .modules
                .insert(module.id());
        }
        Ok(())
    }

    /// Watches guest writes to the bytes in `range` of `memory`. A guest
    /// store or bulk memory operation that writes a watched byte raises
    /// [`DebugEvent::Watchpoint`] before writing.
    ///
    /// Whether a byte is watched is a per-byte property: watching an
    /// already-watched byte has no further effect. See
    /// [`BreakpointState::unwatch`].
    ///
    /// # Errors
    ///
    /// Returns an error if `range` extends beyond the memory's current size.
    ///
    /// # Panics
    ///
    /// Panics if `memory` does not belong to this store.
    pub fn watch(&mut self, memory: crate::Memory, range: Range<u64>) -> Result<()> {
        let range = self.store.debug_check_watch(memory, range)?;
        self.watches.push((memory, range, true));
        Ok(())
    }

    /// Stops watching guest writes to the bytes in `range` of `memory`.
    ///
    /// Whether a byte is watched is a per-byte property, so this unwatches
    /// every byte in `range`, regardless of how many (possibly overlapping)
    /// calls to [`BreakpointState::watch`] watched it.
    ///
    /// # Errors
    ///
    /// Returns an error if `range` extends beyond the memory's current size.
    ///
    /// # Panics
    ///
    /// Panics if `memory` does not belong to this store.
    pub fn unwatch(&mut self, memory: crate::Memory, range: Range<u64>) -> Result<()> {
        let range = self.store.debug_check_watch(memory, range)?;
        self.watches.push((memory, range, false));
        Ok(())
    }

    /// Apply all edits made with this `BreakpointState`.
    ///
    /// Returns an error if the store's code cannot be made writable to
    /// patch it. In that case, none of the edits take effect.
    fn commit(self) -> Result<()> {
        let BreakpointState {
            store,
            edited,
            pending,
            watches,
        } = self;
        let (committed, registry, _) = store.breakpoints_and_registry_and_engine_mut();

        // Look up the modules to patch before borrowing their code
        // mutably.
        let module = |id: CompiledModuleId| {
            registry
                .module_by_compiled_id(id)
                .expect("Module with pending breakpoint patches must be registered")
                .clone()
        };
        let regions = pending
            .into_iter()
            .map(|(store_code_base, pending)| {
                let modules = pending
                    .modules
                    .iter()
                    .map(|&id| module(id))
                    .collect::<Vec<_>>();
                let sites = pending
                    .sites
                    .iter()
                    .map(|key| (*key, module(key.0)))
                    .collect::<Vec<_>>();
                (store_code_base, modules, sites)
            })
            .collect::<Vec<_>>();

        // Make all code to patch writable first, so that if that fails,
        // we can back out without having changed anything.
        for (i, (store_code_base, _, _)) in regions.iter().enumerate() {
            if let Err(e) = Self::code_memory(registry, *store_code_base).unpublish() {
                // The code that failed remains executable; re-publish
                // the rest.
                for (store_code_base, _, _) in &regions[..i] {
                    if let Err(e) = Self::code_memory(registry, *store_code_base).publish() {
                        abort_on_republish_error(e);
                    }
                }
                return Err(e);
            }
        }

        // Patch every pending site to match the edited breakpoint
        // state, regardless of the edits that led to it.
        let enabled =
            |key: &BreakpointKey| edited.single_step || edited.breakpoints.contains_key(key);
        for (store_code_base, modules, sites) in &regions {
            let mem = Self::code_memory(registry, *store_code_base);
            for module in modules {
                Self::apply_single_step(mem, module, false, enabled);
            }
            for (key, module) in sites {
                let frame_table = module
                    .frame_table()
                    .expect("Frame table must be present when guest-debug is enabled");
                let index = module.compiled_module().module_index();
                let patches = frame_table.lookup_breakpoint_patches_by_pc(index, key.1);
                Self::patch(patches, mem, enabled(key));
            }
            if let Err(e) = mem.publish() {
                abort_on_republish_error(e);
            }
        }

        *committed = edited;
        for (memory, range, watch) in watches {
            store.debug_set_watch(memory, range, watch);
        }
        Ok(())
    }
}

/// Abort when we cannot re-publish executable code.
///
/// Note that this puts us in quite a conundrum. Typically we will
/// have been editing breakpoints from within a hostcall context
/// (e.g. inside a debugger hook while execution is paused) with JIT
/// code on the stack. Wasmtime's usual path to return errors is back
/// through that JIT code: we do not panic-unwind across the JIT code,
/// we return into the exit trampoline and that then re-enters the
/// raise libcall to use a Cranelift exception-throw to cross most of
/// the JIT frames to the entry trampoline. When even trampolines are
/// no longer executable, we have no way out. Even an ordinary
/// `panic!` cannot work, because we catch panics and carry them
/// across JIT code using that trampoline-based error path. Our only
/// way out is to directly abort the whole process.
///
/// This is not without precedent: other engines have similar failure
/// paths. For example, SpiderMonkey directly aborts the process when
/// failing to re-apply executable permissions (see [1]).
///
/// Note that we don't really expect to ever hit this case in
/// practice: it's unlikely that `mprotect` applying `PROT_EXEC` would
/// fail due to, e.g., resource exhaustion in the kernel, because we
/// will have the same net number of virtual memory areas before and
/// after the permissions change. Nevertheless, we have to account for
/// the possibility of error.
///
/// [1]: https://searchfox.org/firefox-main/rev/7496c8515212669451d7e775a00c2be07da38ca5/js/src/jit/AutoWritableJitCode.h#26-56
#[cfg(feature = "std")]
fn abort_on_republish_error(e: crate::Error) -> ! {
    log::error!(
        "Failed to re-publish executable code: {e:?}. Wasmtime cannot return through JIT code on the stack and cannot even panic; aborting the process."
    );
    std::process::abort();
}

/// In the `no_std` case, we don't have a concept of a "process
/// abort", so rely on `panic!`. Typically an embedded scenario that
/// uses `no_std` will build with `panic=abort` so the effect is the
/// same. If it doesn't, there is truly nothing we can do here so
/// let's panic anyway; the panic propagation through the trampolines
/// will at least deterministically crash.
#[cfg(not(feature = "std"))]
fn abort_on_republish_error(e: crate::Error) -> ! {
    panic!("Failed to re-publish executable code: {e:?}");
}
