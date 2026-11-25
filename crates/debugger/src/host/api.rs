//! Implementations of the host API traits.

use crate::host::opaque::OpaqueDebugger;
use crate::host::wit;
use crate::{DebugRunResult, host::bindings::wasm_type_to_val_type};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasmtime::{
    Engine, ExnRef, FrameHandle, Func, Global, Instance, Module, OwnedRooted, Result, Table, Tag,
    Unrooted, Val, component::Resource, component::ResourceTable,
};
use wasmtime_wasi::p2::{DynPollable, Pollable, subscribe};

/// A memory exposed through the debugger API.
///
/// The component-level resource is deliberately shared by both kinds of
/// Wasmtime linear memory. Shared memories use their own host API and do not
/// belong to a `Store`, unlike ordinary memories.
#[derive(Clone)]
pub enum Memory {
    Unshared(wasmtime::Memory),
    #[cfg(feature = "threads")]
    Shared(wasmtime::SharedMemory),
}

impl Memory {
    fn unique_id(&self) -> u64 {
        match self {
            Memory::Unshared(memory) => memory.debug_index_in_store(),
            #[cfg(feature = "threads")]
            Memory::Shared(memory) => memory.debug_index_in_store(),
        }
    }
}

/// Representation of one debuggee: a store with debugged code inside,
/// under the control of the debugger.
pub struct Debuggee {
    /// The type-erased debugger implementation. This field is `Some`
    /// when execution is paused, and `None`, with ownership of the
    /// debugger (hence debuggee's store) passed to the future when
    /// executing.
    pub(crate) inner: Option<Box<dyn OpaqueDebugger + Send + 'static>>,

    /// A separate handle to the Engine, allowing incrementing the
    /// epoch (hence interrupting a running debuggee) without taking
    /// the mutex.
    pub(crate) engine: Engine,

    /// Shared flag: set to `true` by `interrupt()` so the inner
    /// handler treats the next epoch yield as an `Interrupted` event.
    pub(crate) interrupt_pending: Arc<AtomicBool>,

    /// Handles a replay's output, which the debugger interface has no event
    /// for (see [`crate::add_debuggee`]).
    pub(crate) output: Option<OutputHandler>,
}

/// A handler for a replay's output (see [`DebugRunResult::Output`]): its
/// channel and bytes. An error from it ends the debugging session's execution
/// with that error.
pub type OutputHandler = Arc<dyn Fn(u32, &[u8]) -> Result<()> + Send + Sync>;

impl Debuggee {
    /// Finish execution of the debuggee before returning.
    pub async fn finish(&mut self) -> Result<()> {
        if let Some(inner) = self.inner.as_mut() {
            inner.finish(self.output.as_ref()).await?;
        }
        Ok(())
    }
}

/// Passes `result`, if it is a replay's output, to `output`, returning `None`
/// so that execution continues past it, since the debugger interface has no
/// event for output.
pub(crate) fn handle_output(
    output: Option<&OutputHandler>,
    result: DebugRunResult,
) -> Result<Option<DebugRunResult>> {
    match result {
        DebugRunResult::Output { channel, bytes } => {
            if let Some(output) = output {
                output(channel, &bytes)?;
            }
            Ok(None)
        }
        result => Ok(Some(result)),
    }
}

impl WasmValue {
    /// A value read from the paused debuggee.
    pub(crate) fn new(store: impl wasmtime::AsContext, val: Val) -> Result<WasmValue> {
        Ok(match val {
            Val::ExnRef(None) => WasmValue::Exn(None),
            Val::ExnRef(Some(e)) => {
                WasmValue::Exn(Some(WasmException::Unrooted(e.to_unrooted(store)?)))
            }
            Val::FuncRef(f) => WasmValue::Func(f),
            Val::I32(_) | Val::I64(_) | Val::F32(_) | Val::F64(_) | Val::V128(_) => {
                WasmValue::Primitive(val)
            }
            Val::ExternRef(_) | Val::AnyRef(_) | Val::ContRef(_) => {
                return Err(wit::Error::UnsupportedType.into());
            }
        })
    }

    /// This value as a `Val`, with any GC reference unrooted.
    ///
    /// Root the result (for several values, all at once, with
    /// `Val::ensure_all_rooted`) before passing it to an API that mutates the
    /// store.
    pub(crate) fn into_val(self, store: impl wasmtime::AsContext) -> Result<Val> {
        Ok(match self {
            WasmValue::Primitive(v) => v,
            WasmValue::Exn(Some(e)) => Val::from(e.to_unrooted(store)?),
            WasmValue::Exn(None) => Val::ExnRef(None),
            WasmValue::Func(f) => Val::FuncRef(f),
        })
    }
}

impl WasmException {
    /// An unrooted reference to this exception, for reading it.
    pub(crate) fn to_unrooted(&self, store: impl wasmtime::AsContext) -> Result<Unrooted<ExnRef>> {
        match self {
            WasmException::Unrooted(e) if e.is_valid(&store) => Ok(*e),
            WasmException::Unrooted(_) => Err(wit::Error::InvalidEntity.into()),
            WasmException::Owned(e) => e.to_unrooted(store),
        }
    }
}

/// Representation of an async debug event that the debugger is
/// waiting on.
///
/// Cancel-safety: the non-cancel-safe OpaqueDebugger async methods
/// are called inside an `async move` block that owns the debugger.
/// `ready()` merely polls this stored future, which is always safe to
/// re-poll after cancelation. The debugger is returned in the `Done`
/// state and extracted by `finish()`.
pub struct EventFuture {
    state: EventFutureState,
}

enum EventFutureState {
    /// The future is running; owns the debugger.
    Running(
        Pin<
            Box<
                dyn Future<
                        Output = (
                            Box<dyn OpaqueDebugger + Send + 'static>,
                            Result<DebugRunResult>,
                        ),
                    > + Send,
            >,
        >,
    ),
    /// The future has completed; debugger is ready to be returned.
    Done {
        inner: Box<dyn OpaqueDebugger + Send + 'static>,
        result: Option<Result<DebugRunResult>>,
    },
}

impl EventFuture {
    fn new_single_step(
        mut inner: Box<dyn OpaqueDebugger + Send + 'static>,
        resumption: wit::ResumptionValue,
        output: Option<OutputHandler>,
    ) -> Self {
        EventFuture {
            state: EventFutureState::Running(Box::pin(async move {
                if let Err(e) = inner.handle_resumption(&resumption).await {
                    return (inner, Err(e));
                }
                let result = loop {
                    match inner.single_step().await {
                        Ok(result) => match handle_output(output.as_ref(), result) {
                            Ok(Some(result)) => break Ok(result),
                            Ok(None) => continue,
                            Err(e) => break Err(e),
                        },
                        Err(e) => break Err(e),
                    }
                };
                (inner, result)
            })),
        }
    }

    fn new_reverse(mut inner: Box<dyn OpaqueDebugger + Send + 'static>, step: bool) -> Self {
        EventFuture {
            state: EventFutureState::Running(Box::pin(async move {
                let result = if step {
                    inner.reverse_step().await
                } else {
                    inner.reverse_continue().await
                };
                (inner, result)
            })),
        }
    }

    fn new_continue(
        mut inner: Box<dyn OpaqueDebugger + Send + 'static>,
        resumption: wit::ResumptionValue,
        output: Option<OutputHandler>,
    ) -> Self {
        EventFuture {
            state: EventFutureState::Running(Box::pin(async move {
                if let Err(e) = inner.handle_resumption(&resumption).await {
                    return (inner, Err(e));
                }
                let result = loop {
                    match inner.continue_().await {
                        Ok(result) => match handle_output(output.as_ref(), result) {
                            Ok(Some(result)) => break Ok(result),
                            Ok(None) => continue,
                            Err(e) => break Err(e),
                        },
                        Err(e) => break Err(e),
                    }
                };
                (inner, result)
            })),
        }
    }
}

#[async_trait::async_trait]
impl wasmtime_wasi_io::poll::Pollable for EventFuture {
    async fn ready(&mut self) {
        match &mut self.state {
            EventFutureState::Running(future) => {
                let (inner, result) = future.await;
                self.state = EventFutureState::Done {
                    inner,
                    result: Some(result),
                };
            }
            EventFutureState::Done { .. } => {}
        }
    }
}

/// Representation of a frame within a debuggee.
#[derive(Clone)]
pub struct Frame(FrameHandle);

/// Representation of a Wasm exception object.
#[derive(Clone)]
pub enum WasmException {
    /// An exception read from the debuggee, which can be used until it
    /// resumes.
    Unrooted(Unrooted<ExnRef>),
    /// An exception the debugger created, which it keeps alive.
    Owned(OwnedRooted<ExnRef>),
}

/// Representation of a Wasm value.
///
/// This is distinct from `wasmtime::Val` because GC references here must
/// outlive the store borrow they were read with.
#[derive(Clone)]
pub enum WasmValue {
    /// A primitive (non-GC) value.
    Primitive(Val),
    /// An exception object.
    Exn(Option<WasmException>),
    /// A funcref.
    Func(Option<Func>),
    // TODO: GC structs and arrays.
}

/// Get the `OpaqueDebugger` or raise an error.
fn debugger<'a>(
    table: &'a mut ResourceTable,
    debuggee: &Resource<Debuggee>,
) -> Result<&'a mut dyn OpaqueDebugger> {
    let d = table.get_mut(&debuggee)?.inner.as_mut().ok_or_else(|| {
        wasmtime::error::format_err!("Attempt to use debuggee API while a future is pending")
    })?;
    Ok(&mut **d)
}

impl wit::HostDebuggee for ResourceTable {
    async fn all_modules(&mut self, debuggee: Resource<Debuggee>) -> Result<Vec<Resource<Module>>> {
        let d = debugger(self, &debuggee)?;
        let modules = d.all_modules().await?;
        let mut resources = vec![];
        for module in modules {
            resources.push(self.push_child(module, &debuggee)?);
        }
        Ok(resources)
    }

    async fn all_instances(
        &mut self,
        debuggee: Resource<Debuggee>,
    ) -> Result<Vec<Resource<Instance>>> {
        let d = debugger(self, &debuggee)?;
        let instances = d.all_instances().await?;
        let mut resources = vec![];
        for instance in instances {
            resources.push(self.push_child(instance, &debuggee)?);
        }
        Ok(resources)
    }

    async fn interrupt(&mut self, debuggee: Resource<Debuggee>) -> Result<()> {
        let d = self.get_mut(&debuggee)?;
        d.interrupt_pending.store(true, Ordering::SeqCst);
        d.engine.increment_epoch();
        Ok(())
    }

    async fn single_step(
        &mut self,
        debuggee: Resource<Debuggee>,
        resumption: wit::ResumptionValue,
    ) -> Result<Resource<EventFuture>> {
        let debuggee_ = self.get_mut(&debuggee).unwrap();
        let d = debuggee_.inner.take().unwrap();
        let output = debuggee_.output.clone();
        Ok(self.push_child(
            EventFuture::new_single_step(d, resumption, output),
            &debuggee,
        )?)
    }

    async fn continue_(
        &mut self,
        debuggee: Resource<Debuggee>,
        resumption: wit::ResumptionValue,
    ) -> Result<Resource<EventFuture>> {
        let debuggee_ = self.get_mut(&debuggee).unwrap();
        let d = debuggee_.inner.take().unwrap();
        let output = debuggee_.output.clone();
        Ok(self.push_child(EventFuture::new_continue(d, resumption, output), &debuggee)?)
    }

    async fn reverse_step(
        &mut self,
        debuggee: Resource<Debuggee>,
    ) -> Result<Resource<EventFuture>> {
        self.reverse(debuggee, true)
    }

    async fn reverse_continue(
        &mut self,
        debuggee: Resource<Debuggee>,
    ) -> Result<Resource<EventFuture>> {
        self.reverse(debuggee, false)
    }

    async fn exit_frames(&mut self, debuggee: Resource<Debuggee>) -> Result<Vec<Resource<Frame>>> {
        let d = debugger(self, &debuggee)?;
        let frames = d.exit_frames().await?;
        let mut result = vec![];
        for frame in frames {
            result.push(self.push_child(Frame(frame), &debuggee)?);
        }
        Ok(result)
    }

    async fn drop(&mut self, debuggee: Resource<Debuggee>) -> Result<()> {
        self.delete(debuggee)?;
        Ok(())
    }
}

trait Reverse {
    fn reverse(
        &mut self,
        debuggee: Resource<Debuggee>,
        step: bool,
    ) -> Result<Resource<EventFuture>>;
}

impl Reverse for ResourceTable {
    fn reverse(
        &mut self,
        debuggee: Resource<Debuggee>,
        step: bool,
    ) -> Result<Resource<EventFuture>> {
        let d = self.get_mut(&debuggee)?;
        if !d.inner.as_ref().is_some_and(|inner| inner.is_reversible()) {
            return Err(wit::Error::NotReversible.into());
        }
        let inner = d.inner.take().unwrap();
        Ok(self.push_child(EventFuture::new_reverse(inner, step), &debuggee)?)
    }
}

fn result_to_event(table: &mut ResourceTable, value: DebugRunResult) -> Result<wit::Event> {
    Ok(match value {
        DebugRunResult::Finished => wit::Event::Complete,
        DebugRunResult::Output { .. } => unreachable!("execution continues past output"),
        DebugRunResult::HostcallError => wit::Event::Trap,
        DebugRunResult::Trap(_t) => wit::Event::Trap,
        DebugRunResult::Breakpoint => wit::Event::Breakpoint,
        DebugRunResult::Watchpoint(hit) => {
            let memory = table.push(Memory::Unshared(hit.memory))?;
            // Scalar and vector stores are at most 16 bytes, so the
            // value's low `len` little-endian bytes are the bytes
            // being written, in memory order.
            let value = hit.value.map(|value| {
                let len = usize::try_from(hit.len).unwrap().min(16);
                value.to_le_bytes()[..len].to_vec()
            });
            wit::Event::Watchpoint(wit::WatchpointHit {
                memory,
                address: hit.address,
                len: hit.len,
                value,
            })
        }
        DebugRunResult::EpochYield => wit::Event::Interrupted,
        DebugRunResult::ReplayBegin => wit::Event::ReplayBegin,
        DebugRunResult::ReplayEnd => wit::Event::ReplayEnd,
        DebugRunResult::Exception(e) => {
            let e = table.push(WasmException::Unrooted(e))?;
            wit::Event::Exception(e)
        }
    })
}

impl wit::HostEventFuture for ResourceTable {
    async fn finish(
        &mut self,
        self_: Resource<EventFuture>,
        debuggee: Resource<Debuggee>,
    ) -> Result<wit::Event> {
        let mut f = self.delete(self_)?;
        f.ready().await;
        match f.state {
            EventFutureState::Running(..) => {
                unreachable!("ready() cannot return until setting Done state")
            }
            EventFutureState::Done { inner, result } => {
                self.get_mut(&debuggee)?.inner = Some(inner);
                match result.unwrap() {
                    Ok(result) => Ok(result_to_event(self, result)?),
                    Err(e) => Err(e),
                }
            }
        }
    }

    async fn drop(&mut self, rep: Resource<EventFuture>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }

    async fn subscribe(&mut self, self_: Resource<EventFuture>) -> Result<Resource<DynPollable>> {
        subscribe(self, self_)
    }
}

impl wit::HostInstance for ResourceTable {
    async fn get_module(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
    ) -> Result<Resource<Module>> {
        let i = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let module = d.get_instance_module(i).await?;
        let module = self.push(module)?;
        Ok(module)
    }

    async fn get_memory(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
        memory_index: u32,
    ) -> Result<Resource<Memory>> {
        let instance = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let memory = d
            .instance_get_memory(instance, memory_index)
            .await?
            .ok_or(wit::Error::InvalidEntity)?;
        Ok(self.push(memory)?)
    }

    async fn get_global(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
        global_index: u32,
    ) -> Result<Resource<Global>> {
        let instance = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let global = d
            .instance_get_global(instance, global_index)
            .await?
            .ok_or(wit::Error::InvalidEntity)?;
        Ok(self.push(global)?)
    }

    async fn get_table(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
        table_index: u32,
    ) -> Result<Resource<Table>> {
        let instance = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let table = d
            .instance_get_table(instance, table_index)
            .await?
            .ok_or(wit::Error::InvalidEntity)?;
        Ok(self.push(table)?)
    }

    async fn get_func(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
        func_index: u32,
    ) -> Result<Resource<Func>> {
        let instance = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let func = d
            .instance_get_func(instance, func_index)
            .await?
            .ok_or(wit::Error::InvalidEntity)?;
        Ok(self.push(func)?)
    }

    async fn get_tag(
        &mut self,
        self_: Resource<Instance>,
        d: Resource<Debuggee>,
        tag_index: u32,
    ) -> Result<Resource<Tag>> {
        let instance = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let tag = d
            .instance_get_tag(instance, tag_index)
            .await?
            .ok_or(wit::Error::InvalidEntity)?;
        Ok(self.push(tag)?)
    }

    async fn clone(&mut self, self_: Resource<Instance>) -> Result<Resource<Instance>> {
        let instance = *self.get(&self_)?;
        Ok(self.push(instance)?)
    }

    async fn unique_id(&mut self, self_: Resource<Instance>) -> Result<u64> {
        let instance = self.get(&self_)?;
        Ok(u64::from(instance.debug_index_in_store()))
    }

    async fn drop(&mut self, rep: Resource<Instance>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostModule for ResourceTable {
    async fn add_breakpoint(
        &mut self,
        self_: Resource<Module>,
        d: Resource<Debuggee>,
        pc: u32,
    ) -> Result<()> {
        let module = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.module_add_breakpoint(module, pc).await
    }

    async fn remove_breakpoint(
        &mut self,
        self_: Resource<Module>,
        d: Resource<Debuggee>,
        pc: u32,
    ) -> Result<()> {
        let module = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.module_remove_breakpoint(module, pc).await
    }

    async fn bytecode(&mut self, self_: Resource<Module>) -> Result<Option<Vec<u8>>> {
        let module = self.get(&self_)?;
        Ok(module.debug_bytecode().map(|b| b.to_vec()))
    }

    async fn clone(&mut self, self_: Resource<Module>) -> Result<Resource<Module>> {
        let module = self.get(&self_)?.clone();
        Ok(self.push(module)?)
    }

    async fn unique_id(&mut self, self_: Resource<Module>) -> Result<u64> {
        let module = self.get(&self_)?;
        Ok(module.debug_index_in_engine())
    }

    async fn drop(&mut self, rep: Resource<Module>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostMemory for ResourceTable {
    async fn size_bytes(&mut self, self_: Resource<Memory>, d: Resource<Debuggee>) -> Result<u64> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_size_bytes(memory).await
    }

    async fn page_size_bytes(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
    ) -> Result<u64> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_page_size(memory).await
    }

    async fn grow_to_bytes(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        delta_bytes: u64,
    ) -> Result<u64> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_grow(memory, delta_bytes).await
    }

    async fn get_bytes(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        len: u64,
    ) -> Result<Vec<u8>> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        Ok(d.memory_read_bytes(memory, addr, len)
            .await?
            .ok_or(wit::Error::OutOfBounds)?)
    }

    async fn set_bytes(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        bytes: Vec<u8>,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_write_bytes(memory, addr, bytes)
            .await?
            .ok_or(wit::Error::OutOfBounds)?;
        Ok(())
    }

    async fn get_u8(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
    ) -> Result<u8> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        Ok(d.memory_read_u8(memory, addr)
            .await?
            .ok_or(wit::Error::OutOfBounds)?)
    }

    async fn get_u16(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
    ) -> Result<u16> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        Ok(d.memory_read_u16(memory, addr)
            .await?
            .ok_or(wit::Error::OutOfBounds)?)
    }

    async fn get_u32(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
    ) -> Result<u32> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        Ok(d.memory_read_u32(memory, addr)
            .await?
            .ok_or(wit::Error::OutOfBounds)?)
    }

    async fn get_u64(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
    ) -> Result<u64> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        Ok(d.memory_read_u64(memory, addr)
            .await?
            .ok_or(wit::Error::OutOfBounds)?)
    }

    async fn set_u8(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        value: u8,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_write_u8(memory, addr, value)
            .await?
            .ok_or(wit::Error::OutOfBounds)?;
        Ok(())
    }

    async fn set_u16(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        value: u16,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_write_u16(memory, addr, value)
            .await?
            .ok_or(wit::Error::OutOfBounds)?;
        Ok(())
    }

    async fn set_u32(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        value: u32,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_write_u32(memory, addr, value)
            .await?
            .ok_or(wit::Error::OutOfBounds)?;
        Ok(())
    }

    async fn set_u64(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        value: u64,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_write_u64(memory, addr, value)
            .await?
            .ok_or(wit::Error::OutOfBounds)?;
        Ok(())
    }

    async fn add_watchpoint(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        len: u64,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_watch(memory, addr, len, true).await
    }

    async fn remove_watchpoint(
        &mut self,
        self_: Resource<Memory>,
        d: Resource<Debuggee>,
        addr: u64,
        len: u64,
    ) -> Result<()> {
        let memory = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        d.memory_watch(memory, addr, len, false).await
    }

    async fn clone(&mut self, self_: Resource<Memory>) -> Result<Resource<Memory>> {
        let memory = self.get(&self_)?.clone();
        Ok(self.push(memory)?)
    }

    async fn unique_id(&mut self, self_: Resource<Memory>) -> Result<u64> {
        Ok(self.get(&self_)?.unique_id())
    }

    async fn drop(&mut self, rep: Resource<Memory>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostGlobal for ResourceTable {
    async fn get(
        &mut self,
        self_: Resource<Global>,
        d: Resource<Debuggee>,
    ) -> Result<Resource<WasmValue>> {
        // N.B.: we use UFCS here because `HostGlobal::get` conflicts
        // with `ResourceTable::get` and we're implementing the WIT
        // trait directly on the `ResourceTable`.
        let global = *ResourceTable::get(self, &self_)?;
        let d = debugger(self, &d)?;
        let value = d.global_get(global).await?;
        Ok(self.push(value)?)
    }

    async fn set(
        &mut self,
        self_: Resource<Global>,
        d: Resource<Debuggee>,
        val: Resource<WasmValue>,
    ) -> Result<()> {
        let global = *ResourceTable::get(self, &self_)?;
        let value = ResourceTable::get(self, &val)?.clone();
        let d = debugger(self, &d)?;
        d.global_set(global, value).await
    }

    async fn clone(&mut self, self_: Resource<Global>) -> Result<Resource<Global>> {
        let global = *ResourceTable::get(self, &self_)?;
        Ok(self.push(global)?)
    }

    async fn unique_id(&mut self, self_: Resource<Global>) -> Result<u64> {
        let global = *ResourceTable::get(self, &self_)?;
        Ok(global.debug_index_in_store())
    }

    async fn drop(&mut self, rep: Resource<Global>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostTable for ResourceTable {
    async fn len(&mut self, self_: Resource<Table>, d: Resource<Debuggee>) -> Result<u64> {
        let table = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        d.table_len(table).await
    }

    async fn get_element(
        &mut self,
        self_: Resource<Table>,
        d: Resource<Debuggee>,
        index: u64,
    ) -> Result<Resource<WasmValue>> {
        let table = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        let value = d.table_get_element(table, index).await?;
        Ok(self.push(value)?)
    }

    async fn set_element(
        &mut self,
        self_: Resource<Table>,
        d: Resource<Debuggee>,
        index: u64,
        val: Resource<WasmValue>,
    ) -> Result<()> {
        let table = *self.get(&self_)?;
        let value = self.get(&val)?.clone();
        let d = debugger(self, &d)?;
        d.table_set_element(table, index, value).await
    }

    async fn clone(&mut self, self_: Resource<Table>) -> Result<Resource<Table>> {
        let table = *self.get(&self_)?;
        Ok(self.push(table)?)
    }

    async fn unique_id(&mut self, self_: Resource<Table>) -> Result<u64> {
        Ok(self.get(&self_)?.debug_index_in_store())
    }

    async fn drop(&mut self, rep: Resource<Table>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostWasmFunc for ResourceTable {
    async fn params(
        &mut self,
        self_: Resource<Func>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<wit::WasmType>> {
        let func = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        d.func_params(func).await
    }

    async fn results(
        &mut self,
        self_: Resource<Func>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<wit::WasmType>> {
        let func = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        d.func_results(func).await
    }

    async fn clone(&mut self, self_: Resource<Func>) -> Result<Resource<Func>> {
        let func = *self.get(&self_)?;
        Ok(self.push(func)?)
    }

    async fn drop(&mut self, rep: Resource<Func>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostWasmException for ResourceTable {
    async fn get_tag(
        &mut self,
        self_: Resource<WasmException>,
        d: Resource<Debuggee>,
    ) -> Result<Resource<Tag>> {
        let exn = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        let tag = d.exnref_get_tag(exn).await?;
        Ok(self.push(tag)?)
    }

    async fn get_values(
        &mut self,
        self_: Resource<WasmException>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<Resource<WasmValue>>> {
        let exn = self.get(&self_)?.clone();
        let d = debugger(self, &d)?;
        let values = d.exnref_get_fields(exn).await?;
        let mut resources = vec![];
        for v in values {
            resources.push(self.push(v)?);
        }
        Ok(resources)
    }

    async fn clone(
        &mut self,
        self_: Resource<WasmException>,
        _d: Resource<Debuggee>,
    ) -> Result<Resource<WasmException>> {
        let exn = self.get(&self_)?.clone();
        Ok(self.push(exn)?)
    }

    async fn make(
        &mut self,
        d: Resource<Debuggee>,
        tag: Resource<Tag>,
        values: Vec<Resource<WasmValue>>,
    ) -> Result<Resource<WasmException>> {
        let tag_val = *self.get(&tag)?;
        let mut wasm_values = vec![];
        for v in &values {
            wasm_values.push(self.get(v)?.clone());
        }
        let d = debugger(self, &d)?;
        let owned = d.exnref_new(tag_val, wasm_values).await?;
        Ok(self.push(WasmException::Owned(owned))?)
    }

    async fn drop(&mut self, rep: Resource<WasmException>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostWasmTag for ResourceTable {
    async fn params(
        &mut self,
        self_: Resource<Tag>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<wit::WasmType>> {
        let tag = *self.get(&self_)?;
        let d = debugger(self, &d)?;
        d.tag_params(tag).await
    }

    async fn unique_id(&mut self, self_: Resource<Tag>) -> Result<u64> {
        Ok(self.get(&self_)?.debug_index_in_store())
    }

    async fn clone(&mut self, self_: Resource<Tag>) -> Result<Resource<Tag>> {
        let tag = *self.get(&self_)?;
        Ok(self.push(tag)?)
    }

    async fn make(
        &mut self,
        d: Resource<Debuggee>,
        params: Vec<wit::WasmType>,
    ) -> Result<Resource<Tag>> {
        let engine = self.get(&d)?.engine.clone();
        let val_types = params.into_iter().map(wasm_type_to_val_type).collect();
        let d = debugger(self, &d)?;
        let tag = d.tag_new(engine, val_types).await?;
        Ok(self.push(tag)?)
    }

    async fn drop(&mut self, rep: Resource<Tag>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostFrame for ResourceTable {
    async fn get_instance(
        &mut self,
        self_: Resource<Frame>,
        d: Resource<Debuggee>,
    ) -> Result<Resource<Instance>> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let instance = d.frame_instance(frame).await?;
        Ok(self.push(instance)?)
    }

    async fn get_func_index(
        &mut self,
        self_: Resource<Frame>,
        d: Resource<Debuggee>,
    ) -> Result<u32> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let (f, _) = d.frame_func_and_pc(frame).await?;
        Ok(f)
    }

    async fn get_pc(&mut self, self_: Resource<Frame>, d: Resource<Debuggee>) -> Result<u32> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let (_, pc) = d.frame_func_and_pc(frame).await?;
        Ok(pc)
    }

    async fn get_locals(
        &mut self,
        self_: Resource<Frame>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<Resource<WasmValue>>> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let locals = d.frame_locals(frame).await?;
        let mut resources = vec![];
        for local in locals {
            resources.push(self.push(local)?);
        }
        Ok(resources)
    }

    async fn get_stack(
        &mut self,
        self_: Resource<Frame>,
        d: Resource<Debuggee>,
    ) -> Result<Vec<Resource<WasmValue>>> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let stacks = d.frame_stack(frame).await?;
        let mut resources = vec![];
        for val in stacks {
            resources.push(self.push(val)?);
        }
        Ok(resources)
    }

    async fn parent_frame(
        &mut self,
        self_: Resource<Frame>,
        d: Resource<Debuggee>,
    ) -> Result<Option<Resource<Frame>>> {
        let frame = self.get(&self_)?.0.clone();
        let d = debugger(self, &d)?;
        let parent = d.frame_parent(frame).await?;
        match parent {
            Some(p) => Ok(Some(self.push(Frame(p))?)),
            None => Ok(None),
        }
    }

    async fn drop(&mut self, rep: Resource<Frame>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::HostWasmValue for ResourceTable {
    async fn get_type(&mut self, self_: Resource<WasmValue>) -> Result<wit::WasmType> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::I32(_)) => Ok(wit::WasmType::WasmI32),
            WasmValue::Primitive(Val::I64(_)) => Ok(wit::WasmType::WasmI64),
            WasmValue::Primitive(Val::F32(_)) => Ok(wit::WasmType::WasmF32),
            WasmValue::Primitive(Val::F64(_)) => Ok(wit::WasmType::WasmF64),
            WasmValue::Primitive(Val::V128(_)) => Ok(wit::WasmType::WasmV128),
            WasmValue::Func(_) => Ok(wit::WasmType::WasmFuncref),
            WasmValue::Exn(_) => Ok(wit::WasmType::WasmExnref),
            WasmValue::Primitive(_) => unreachable!(),
        }
    }

    async fn unwrap_i32(&mut self, self_: Resource<WasmValue>) -> Result<u32> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::I32(x)) => Ok(x.cast_unsigned()),
            _ => wasmtime::bail!("Wasm value is not an i32."),
        }
    }

    async fn unwrap_i64(&mut self, self_: Resource<WasmValue>) -> Result<u64> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::I64(x)) => Ok(x.cast_unsigned()),
            _ => wasmtime::bail!("Wasm value is not an i64."),
        }
    }

    async fn unwrap_f32(&mut self, self_: Resource<WasmValue>) -> Result<f32> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::F32(x)) => Ok(f32::from_bits(*x)),
            _ => wasmtime::bail!("Wasm value is not an f32."),
        }
    }

    async fn unwrap_f64(&mut self, self_: Resource<WasmValue>) -> Result<f64> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::F64(x)) => Ok(f64::from_bits(*x)),
            _ => wasmtime::bail!("Wasm value is not an f64."),
        }
    }

    async fn unwrap_v128(&mut self, self_: Resource<WasmValue>) -> Result<Vec<u8>> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Primitive(Val::V128(x)) => Ok(x.as_u128().to_le_bytes().to_vec()),
            _ => wasmtime::bail!("Wasm value is not a v128."),
        }
    }

    async fn unwrap_func(&mut self, self_: Resource<WasmValue>) -> Result<Option<Resource<Func>>> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Func(Some(f)) => {
                let f = *f;
                Ok(Some(self.push(f)?))
            }
            WasmValue::Func(None) => Ok(None),
            _ => wasmtime::bail!("Wasm value is not a funcref."),
        }
    }

    async fn unwrap_exception(
        &mut self,
        self_: Resource<WasmValue>,
    ) -> Result<Option<Resource<WasmException>>> {
        let value = self.get(&self_)?;
        match value {
            WasmValue::Exn(Some(e)) => {
                let e = e.clone();
                Ok(Some(self.push(e)?))
            }
            WasmValue::Exn(None) => Ok(None),
            _ => wasmtime::bail!("Wasm value is not an exnref."),
        }
    }

    async fn make_i32(&mut self, value: u32) -> Result<Resource<WasmValue>> {
        Ok(self.push(WasmValue::Primitive(Val::I32(value.cast_signed())))?)
    }

    async fn make_i64(&mut self, value: u64) -> Result<Resource<WasmValue>> {
        Ok(self.push(WasmValue::Primitive(Val::I64(value.cast_signed())))?)
    }

    async fn make_f32(&mut self, value: f32) -> Result<Resource<WasmValue>> {
        Ok(self.push(WasmValue::Primitive(Val::F32(value.to_bits())))?)
    }

    async fn make_f64(&mut self, value: f64) -> Result<Resource<WasmValue>> {
        Ok(self.push(WasmValue::Primitive(Val::F64(value.to_bits())))?)
    }

    async fn make_v128(&mut self, value: Vec<u8>) -> Result<Resource<WasmValue>> {
        let bytes: [u8; 16] = value
            .try_into()
            .map_err(|_| wasmtime::format_err!("v128 requires exactly 16 bytes"))?;
        Ok(self.push(WasmValue::Primitive(Val::V128(
            u128::from_le_bytes(bytes).into(),
        )))?)
    }

    async fn clone(&mut self, self_: Resource<WasmValue>) -> Result<Resource<WasmValue>> {
        let value = self.get(&self_)?.clone();
        Ok(self.push(value)?)
    }

    async fn drop(&mut self, rep: Resource<WasmValue>) -> Result<()> {
        self.delete(rep)?;
        Ok(())
    }
}

impl wit::Host for ResourceTable {
    fn convert_error(&mut self, err: wasmtime::Error) -> Result<wit::Error> {
        err.downcast()
    }
}
