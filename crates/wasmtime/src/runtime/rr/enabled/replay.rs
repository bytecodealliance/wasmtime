//! The replay of a trace.
//!
//! A single loop consumes the trace and owns all guest activations: host calls
//! suspend an activation and yield to this loop, so no guest code ever runs
//! beneath a host function. Activations may complete in any order.

use super::*;
use crate::{AsContext, Extern, Instance, Module, StoreContext, Val};
use alloc::collections::BTreeMap;
use core::sync::atomic::AtomicBool;
use core::task::Poll;

mod activation;
mod checkpoint;
#[cfg(feature = "debug")]
mod count;
mod image;
mod init;
mod radix_tree;
#[cfg(feature = "debug")]
mod reverse;
mod stop;
mod track;

use activation::{Activation, Serial, Trampolines, Yield};
pub use checkpoint::Checkpoint;
#[cfg(feature = "debug")]
pub(super) use count::EventCounter;
pub(crate) use image::{History, Image};
use objects::{GlobalId, MemoryId, RecordedModule};
#[cfg(feature = "debug")]
pub use reverse::Position;
#[cfg(feature = "debug")]
use stop::RaiseEvent;
pub(super) use stop::{InterruptFlag, Stop};
pub(super) use track::Histories;

/// Replays a trace, one stop at a time, without calling the original host
/// functions.
///
/// A replay reconstructs everything in the trace in a store that it owns,
/// which can be inspected with [`Replay::store`]. The store has no host
/// data, as there are no host functions to use it. Replay checks everything
/// that the guest does that the host can observe: the functions that it calls,
/// their arguments, and its results and traps. Any divergence from the trace is
/// an error, while a guest trap that was recorded is not.
pub struct Replay {
    store: Store<()>,
    trampolines: Trampolines,
    bytecode: Bytecode,
    /// The next module to be instantiated. Those from here on in `Objects` were
    /// preloaded.
    next_module: RecordedModule,
    activations: TryVec<Activation>,
    /// The activation that stopped at a point that isn't in the trace, which
    /// continues before anything else.
    paused: Option<RecordedCall>,
    /// Whether `run` should yield to the async executor.
    yield_now: bool,
    /// What guest code did when it last ran, until the trace's next record is
    /// checked against it.
    observed: Option<Observed>,
    /// The instances, including those that have not been created at the
    /// current point of a replay that was rewound.
    instances: TryVec<Instance>,
    /// How many objects have been created at the current point.
    defined: Defined,
    next_serial: Serial,
    checkpoints: checkpoint::Checkpoints,
    /// The startup function of a newly created instance, which must run before
    /// anything else.
    pending_startup: Option<FuncId>,
    /// Why `run` should return, once the current step completes.
    stop: Option<ReplayStop>,
    /// Whether the count of debug events reached its target.
    at_target: bool,
    /// Whether the paused activation is at the check of a debug event.
    at_check: bool,
    /// Whether to leave single-stepping enabled after the interrupt that is
    /// being settled, if any.
    #[cfg(feature = "debug")]
    settling: Option<bool>,
    #[cfg(feature = "debug")]
    reverse: Option<reverse::Reverse>,
    /// Storage for encoding values to compare with the trace.
    scratch: TryVec<u8>,
    finished: bool,
    /// Whether a step failed, or unwound, so that replay cannot continue.
    failed: bool,
}

/// The context of an error in replaying a trace record: its offset. Formatted
/// only when displayed, so that it does not allocate when replay runs out of
/// memory.
struct AtRecord(usize);

impl core::fmt::Display for AtRecord {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "replaying the trace record at byte {}", self.0)
    }
}

/// Why [`Replay::run`] returned.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplayStop {
    /// The entire trace was replayed.
    Finished,
    /// Guest code reached a breakpoint or single-stepped, as set with
    /// [`Replay::edit_breakpoints`]. The stopped frames are available from
    /// [`Replay::debug_exit_frames`].
    Breakpoint,
    /// Guest code is about to write to memory that is being watched. The write
    /// happens when replay continues.
    #[cfg(feature = "debug")]
    Watchpoint(crate::WatchpointHit),
    /// Guest code trapped. The trap unwinds when replay continues.
    #[cfg(feature = "debug")]
    Trap(crate::Trap),
    /// Guest code threw an exception, which [`Replay::pending_exception`]
    /// shows. Handlers for it are searched for when replay continues.
    #[cfg(feature = "debug")]
    Exception,
    /// A host function that guest code called failed with an error, other
    /// than a trap or an exception, when it was recorded. The error unwinds
    /// when replay continues.
    #[cfg(feature = "debug")]
    HostcallError,
    /// Replay was interrupted through [`Replay::set_interrupt_flag`].
    Interrupted,
    /// Reverse execution reached the beginning of the replay.
    Beginning,
    /// Replay reached output that was recorded (see
    /// [`record_output`](crate::rr::record_output)): these `bytes`, on this
    /// `channel`. The output cannot affect the replay; it is up to the
    /// embedder what to do with it, such as printing a program's standard
    /// output again. Replay reaches it again if it is rewound to before it
    /// (see [`Replay::restore`]), but not while it moves backward.
    Output {
        /// The channel that the output was recorded on.
        channel: u32,
        /// The bytes of the output.
        bytes: Vec<u8>,
    },
}

/// How many of the objects in the store have been created at a point in the
/// replay. A replay that is rewound keeps the rest.
#[derive(Clone, Copy, Default)]
struct Defined {
    memories: usize,
    tables: usize,
    globals: usize,
    instances: usize,
}

enum Observed {
    /// An activation called a host function.
    Host {
        activation: RecordedCall,
        func: FuncId,
    },
    /// An activation finished.
    Complete {
        activation: RecordedCall,
        result: Result<()>,
    },
}

/// The bytecode that the embedder provided for the trace's modules.
#[derive(Default)]
struct Bytecode(BTreeMap<Checksum, Vec<u8>>);

impl Bytecode {
    fn get(&self, checksum: &Checksum) -> Result<&[u8]> {
        self.0.get(checksum).map(|b| &b[..]).ok_or_else(|| {
            format_err!(
                "the trace instantiates a module whose bytecode was not provided \
                 (SHA-256 {})",
                checksum_hex(checksum)
            )
        })
    }
}

impl Replay {
    /// Starts replaying `trace` in a new store. The trace's modules must be
    /// provided with [`Replay::add_bytecode`].
    ///
    /// # Errors
    ///
    /// Returns an error if `engine` is not configured with
    /// [`crate::RrConfig::Replaying`], if its configuration or the host is
    /// incompatible with replay, or on allocation failure.
    pub fn new(engine: &Engine, trace: impl Into<Arc<Trace>>) -> Result<Self> {
        ensure!(engine.is_replaying(), "replay requires RrConfig::Replaying");
        let trampolines = Trampolines::new(engine)?;
        let mut store = Store::try_new(engine, ())?;
        store.as_context_mut().0.rr.session = Some(try_new::<Box<_>>(Session {
            objects: Objects::default(),
            mode: Mode::Replaying(Replaying {
                trace: trace.into(),
                // `Trace` checks the header.
                offset: codec::HEADER_LEN,
                parked: TryVec::new(),
                stop: None,
                interrupt: None,
                histories: Histories::default(),
                created_instances: 0,
                #[cfg(feature = "debug")]
                counter: None,
            }),
            failure: None,
        })?);
        // Guest code yields at every epoch, as with
        // `Store::epoch_deadline_async_yield_and_update(1)`.
        #[cfg(target_has_atomic = "64")]
        if engine.tunables().epoch_interruption {
            store.as_context_mut().0.set_epoch_deadline(1);
        }
        Ok(Replay {
            store,
            trampolines,
            bytecode: Bytecode::default(),
            next_module: RecordedModule::from_u32(0),
            activations: TryVec::new(),
            paused: None,
            observed: None,
            instances: TryVec::new(),
            defined: Defined::default(),
            next_serial: 0,
            checkpoints: Default::default(),
            pending_startup: None,
            stop: None,
            yield_now: false,
            at_target: false,
            at_check: false,
            #[cfg(feature = "debug")]
            settling: None,
            #[cfg(feature = "debug")]
            reverse: None,
            scratch: TryVec::new(),
            finished: false,
            failed: false,
        })
    }

    fn replaying(&mut self) -> &mut Replaying {
        self.store.as_context_mut().0.rr_session().mode.replaying()
    }

    /// Provides the bytecode of modules that the trace instantiates, which
    /// traces identify only by checksum (see [`Trace::module_checksums`]).
    ///
    /// `wasm` is a core module or a component, in the binary or (with the `wat`
    /// feature) text format; a component provides the modules that
    /// [`core_modules`] finds in it. Modules that the trace does not instantiate
    /// are ignored. Replay fails if it reaches the first instantiation of a
    /// module whose bytecode has not been provided.
    pub fn add_bytecode(&mut self, wasm: &[u8]) -> Result<()> {
        self.bytecode
            .0
            .extend(core_modules_of(self.store.engine(), wasm)?);
        Ok(())
    }

    /// Makes replay stop with [`ReplayStop::Interrupted`] once `flag` is set,
    /// and clear it.
    ///
    /// This requires an engine that enables
    /// [`Config::epoch_interruption`](crate::Config::epoch_interruption). Guest
    /// code checks the flag when the engine's epoch advances, so call
    /// [`Engine::increment_epoch`] after setting it.
    pub fn set_interrupt_flag(&mut self, flag: Arc<AtomicBool>) {
        self.replaying().interrupt = Some(flag);
    }

    /// Compiles every module in the trace now, rather than when replay reaches
    /// it, and returns them in the order of the trace. Their bytecode must
    /// already have been provided.
    ///
    /// With guest debugging enabled, they are also registered for debugging, as
    /// with [`Store::debug_register_module`], so that a debugger can set
    /// breakpoints in them before replay starts.
    pub fn preload_modules(&mut self) -> Result<Vec<Module>> {
        let trace = self.replaying().trace.clone();
        let mut reader = Reader::at(&trace.bytes, codec::HEADER_LEN);
        loop {
            let (tag, mut body) = reader.record()?;
            match tag {
                Tag::End => break,
                Tag::Module => {
                    let id = body.decode()?;
                    self.compile(id, &mut body)?;
                }
                _ => {}
            }
        }
        let modules = &self.store.as_context().0.rr_objects().modules;
        let modules = modules.values().cloned().collect::<Vec<_>>();
        #[cfg(feature = "debug")]
        if self.store.engine().tunables().debug_guest {
            for module in &modules {
                self.store.debug_register_module(module)?;
            }
        }
        Ok(modules)
    }

    /// Replays until the next stop.
    ///
    /// If the engine enables
    /// [`Config::epoch_interruption`](crate::Config::epoch_interruption), then
    /// guest code yields to the async executor whenever the epoch advances
    /// (see [`Engine::increment_epoch`]), as with
    /// [`Store::epoch_deadline_async_yield_and_update(1)`](crate::Store::epoch_deadline_async_yield_and_update).
    /// Yielding does not affect what replay does: guest code never traps or
    /// runs callbacks, as the recording did not.
    ///
    /// Dropping the future cancels replay, which can then be resumed by
    /// calling this again. After an error, replay cannot be resumed.
    pub async fn run(&mut self) -> Result<ReplayStop> {
        loop {
            #[cfg(feature = "debug")]
            self.prepare_to_run_forward();
            let stop = self.run_to_stop().await?;
            #[cfg(feature = "debug")]
            let stop = match stop {
                Some(stop) => self.settle_interrupt(stop)?,
                // A snapshot is due.
                None => {
                    self.take_snapshot()?;
                    None
                }
            };
            let Some(stop) = stop else {
                continue;
            };
            #[cfg(feature = "debug")]
            if stop != ReplayStop::Finished {
                self.take_snapshot()?;
            }
            return Ok(stop);
        }
    }

    /// Interrupts stop at epoch checks, where frames cannot be inspected, so
    /// with guest debugging this single-steps to the next instruction. Returns
    /// `None` if replay should continue.
    #[cfg(feature = "debug")]
    fn settle_interrupt(&mut self, stop: ReplayStop) -> Result<Option<ReplayStop>> {
        if stop == ReplayStop::Interrupted && self.store.engine().tunables().debug_guest {
            if self.settling.is_none() {
                self.settling = Some(self.store().is_single_step());
                self.edit_breakpoints(|b| b.single_step(true))?;
            }
            return Ok(None);
        }
        let Some(single_step) = self.settling.take() else {
            return Ok(Some(stop));
        };
        self.edit_breakpoints(|b| b.single_step(single_step))?;
        Ok(Some(match stop {
            ReplayStop::Breakpoint => ReplayStop::Interrupted,
            stop => stop,
        }))
    }

    /// Replays until the next stop, or to the target for the count of debug
    /// events, for which this returns `None`.
    async fn run_to_stop(&mut self) -> Result<Option<ReplayStop>> {
        core::future::poll_fn(|cx| {
            loop {
                if self.finished && self.paused.is_none() {
                    return Poll::Ready(Ok(Some(ReplayStop::Finished)));
                }
                let offset = self.replaying().offset;
                if let Err(e) = self.step() {
                    let e = e.context(AtRecord(offset));
                    return Poll::Ready(Err(e));
                }
                if let Some(stop) = self.stop.take() {
                    return Poll::Ready(Ok(Some(stop)));
                }
                if core::mem::take(&mut self.at_target) {
                    return Poll::Ready(Ok(None));
                }
                if core::mem::take(&mut self.yield_now) {
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
            }
        })
        .await
    }

    /// The instances that have been created so far, in order. Components replay
    /// as the core instances that they instantiate.
    pub fn instances(&self) -> &[Instance] {
        &self.instances[..self.defined.instances]
    }

    /// The store being replayed into, for inspection.
    ///
    /// Only the replay may change the store's state, so this gives only shared
    /// access to it, but see [`Replay::edit_breakpoints`]. A `Replay` can
    /// also be used directly as an [`AsContext`]. GC objects are read as
    /// [`Unrooted`](crate::Unrooted)
    /// references, which are valid until replay continues.
    pub fn store(&self) -> StoreContext<'_, ()> {
        self.store.as_context()
    }

    /// The exception that guest code is throwing, when stopped at
    /// [`ReplayStop::Exception`], or otherwise that the most recent call into
    /// Wasm threw to the host, if guest code has not run since.
    pub fn pending_exception(&self) -> Option<crate::Unrooted<crate::ExnRef>> {
        self.store.as_context().0.peek_pending_exception()
    }

    /// Edits the store's breakpoints, single-stepping, and watchpoints, as
    /// [`Store::edit_breakpoints`] does. These are not part of the replay's
    /// state.
    #[cfg(feature = "debug")]
    pub fn edit_breakpoints<R>(
        &mut self,
        f: impl FnOnce(&mut crate::BreakpointState<'_>) -> Result<R>,
    ) -> Result<R> {
        self.store.edit_breakpoints(f)
    }

    /// The exit frames of the activation that stopped, as for
    /// [`Store::debug_exit_frames`], and then of those suspended in host calls,
    /// most recently started first. For nested calls, where a host function
    /// calls back into the guest, this is the order of the calls.
    ///
    /// This is empty unless [`Replay::run`] stopped within guest code. The
    /// frames can be inspected with [`Replay::store`] until replay continues.
    #[cfg(feature = "debug")]
    pub fn debug_exit_frames(&mut self) -> Vec<crate::FrameHandle> {
        let Some(paused) = self.paused else {
            return Vec::new();
        };
        let (paused, parked) = self
            .activations
            .iter()
            .rev()
            .filter(|a| a.call == paused || a.host_call().is_some())
            .partition::<Vec<_>, _>(|a| a.call == paused);
        // SAFETY: suspended activations' stacks are intact until replay
        // continues, which invalidates the frames.
        unsafe {
            let activations = paused
                .into_iter()
                .chain(parked)
                .map(|a| a.exit_state().activation());
            let store = self.store.as_context_mut().0;
            store.debug_exit_frames_of(activations).collect()
        }
    }

    /// Looks up a function in `instance`'s function index space, as
    /// [`Instance::debug_function`] does. See [`Replay::get_export`].
    #[cfg(feature = "debug")]
    pub fn debug_function(&mut self, instance: Instance, function_index: u32) -> Option<Func> {
        instance.debug_function(&mut self.store, function_index)
    }

    /// Looks up `instance`'s export `name`, as [`Instance::get_export`] does.
    ///
    /// Functions are initialized lazily, which [`Replay::store`]'s shared
    /// access does not allow. A replay's functions can be inspected, but not
    /// called.
    pub fn get_export(&mut self, instance: Instance, name: &str) -> Option<Extern> {
        instance.get_export(&mut self.store, name)
    }

    /// Checks that no guest code is running: every activation is parked at a
    /// host call that has been matched with the trace.
    fn require_idle(&self) -> Result<()> {
        ensure!(
            self.observed.is_none() && self.activations.iter().all(|a| a.host_call().is_some()),
            "the guest diverged from the trace: it should not have reached a host boundary"
        );
        Ok(())
    }

    /// Replays one record.
    fn step(&mut self) -> Result<()> {
        ensure!(!self.failed, "replay cannot continue after it failed");
        self.failed = true;
        if let Some(paused) = self.paused.take() {
            self.at_check = false;
            let index = self
                .activations
                .iter()
                .position(|a| a.call == paused)
                .ok_or_else(|| format_err!("unknown activation"))?;
            self.resume(index, None)?;
            self.failed = false;
            return Ok(());
        }
        self.step_record()?;
        self.failed = false;
        Ok(())
    }

    /// Replays the record at the current offset.
    fn step_record(&mut self) -> Result<()> {
        // Guest code that this record resumes reads its own records, such as
        // those of its growth, after this one.
        let trace = self.replaying().trace.clone();
        let mut reader = Reader::at(&trace.bytes, self.replaying().offset);
        let (tag, mut body) = reader.record()?;
        self.replaying().offset = reader.position();
        self.replay_record(tag, &mut body)?;
        if tag == Tag::End {
            reader.end()?;
        }
        Ok(())
    }

    /// The handler of records of object construction.
    fn init(&mut self) -> init::Init<'_> {
        init::Init {
            store: self.store.as_context_mut(),
            trampolines: &self.trampolines,
        }
    }

    fn replay_record(&mut self, tag: Tag, body: &mut Reader<'_>) -> Result<()> {
        ensure!(
            self.pending_startup.is_none()
                || matches!(tag, Tag::EnterWasm | Tag::MemoryWrite | Tag::GlobalWrite),
            "instance startup missing from trace"
        );
        // Guest code that ran last must be checked against the trace, by one of
        // these records, before anything else happens.
        if !matches!(tag, Tag::EnterHost | Tag::LeaveWasm) {
            self.require_idle()?;
        }
        match tag {
            Tag::EnterWasm => self.enter_wasm(body),
            Tag::EnterHost => self.enter_host(body),
            Tag::LeaveHost => self.leave_host(body),
            Tag::LeaveWasm => self.leave_wasm(body),
            Tag::Module => self.module(body),
            Tag::Host | Tag::Global | Tag::Memory | Tag::Table | Tag::Instance => {
                self.create(tag, body)
            }
            Tag::MemoryWrite => self.memory_write(body),
            Tag::MemoryResize => self.memory_resize(body),
            Tag::GlobalWrite => self.global_write(body),
            Tag::Output => self.output(body),
            // The guest code that grows reads these records itself (see
            // `StoreOpaque::rr_growth_begin`), so this growth did not happen.
            Tag::GuestGrowth => {
                bail!("the guest diverged from the trace: it should have grown a memory or table")
            }
            Tag::End => {
                // Activations may remain parked at host calls if the
                // recording ended while they were unfinished.
                body.end()?;
                self.finished = true;
                Ok(())
            }
        }
    }

    /// Replays a record that creates an object.
    fn create(&mut self, tag: Tag, body: &mut Reader<'_>) -> Result<()> {
        // If replay was rewound to before the object's creation, the object
        // already exists.
        if self.recreate(tag, body)? {
            return Ok(());
        }
        // Otherwise, this is the first time that replay reaches this point,
        // so every object created before it exists, and none after.
        let objects = self.store.as_context().0.rr_objects();
        ensure!(
            self.defined.memories == objects.memories.len()
                && self.defined.tables == objects.tables.len()
                && self.defined.globals == objects.globals.len()
                && self.defined.instances == self.instances.len(),
            "invalid object ID in trace"
        );
        let mut startup = None;
        match tag {
            Tag::Host => self.init().host(body)?,
            Tag::Global => self.init().global(body)?,
            Tag::Memory => self.init().memory(body)?,
            Tag::Table => self.init().table(body)?,
            Tag::Instance => {
                // Allocating the instance may collect garbage.
                self.publish_parked(None)?;
                let (instance, needs_startup) = self.init().instance(body)?;
                self.instances.push(instance)?;
                startup = needs_startup;
            }
            _ => unreachable!(),
        }
        self.pending_startup = startup;
        self.note_defined();
        self.save_initial_states(startup)
    }

    /// Notes the objects that were just created.
    fn note_defined(&mut self) {
        let objects = self.store.as_context().0.rr_objects();
        self.defined = Defined {
            memories: objects.memories.len(),
            tables: objects.tables.len(),
            globals: objects.globals.len(),
            instances: self.instances.len(),
        };
        self.publish_defined();
    }

    /// Publishes to the store how many instances have been created at this
    /// point, for debugging to hide the rest.
    fn publish_defined(&mut self) {
        self.replaying().created_instances = self.defined.instances;
    }

    /// Replays a module's first instantiation, which the instance's record
    /// follows.
    fn module(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let id: RecordedModule = body.decode()?;
        self.compile(id, body)?;
        ensure!(id == self.next_module, "invalid module ID in trace");
        self.next_module = RecordedModule::from_u32(id.as_u32() + 1);
        Ok(())
    }

    /// Compiles the trace's module with the given ID, if it has not been, from
    /// the rest of its `MODULE` record, `body`: the bytecode that it embeds,
    /// or that the embedder provided.
    fn compile(&mut self, id: RecordedModule, body: &mut Reader<'_>) -> Result<()> {
        let checksum: Checksum = body.decode()?;
        let embedded = match body.decode()? {
            codec::ModuleSource::Provided => None,
            codec::ModuleSource::Embedded => Some(body.blob()?.rest()),
        };
        body.end()?;
        let modules = &self.store.as_context().0.rr_objects().modules;
        if modules.is_valid(id) {
            return Ok(());
        }
        ensure!(id == modules.next_key(), "invalid module ID in trace");
        let bytecode = match embedded {
            Some(wasm) => {
                ensure!(
                    *wasmtime_environ::WasmChecksum::from_binary(wasm, true) == checksum,
                    "embedded module does not match its checksum in trace"
                );
                wasm
            }
            None => self.bytecode.get(&checksum)?,
        };
        let module = init::compile_module(self.store.engine(), bytecode)?;
        let store = self.store.as_context_mut().0;
        store.rr_session().objects.modules.push(module)?;
        Ok(())
    }

    /// Starts a recorded call into Wasm.
    fn enter_wasm(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let func: FuncId = body.decode()?;
        let call: RecordedCall = body.decode()?;
        ensure!(
            self.activations.iter().all(|a| a.call != call),
            "duplicate call ID in trace"
        );
        let store = self.store.as_context_mut().0;
        let objects = store.rr_objects();
        let info = objects
            .funcs
            .get(func)
            .filter(|_| !func.is_host())
            .ok_or_else(|| format_err!("invalid function ID in trace"))?;
        match self.pending_startup.take() {
            Some(startup) => ensure!(func == startup, "instance startup missing from trace"),
            None => ensure!(
                !matches!(func, FuncId::Startup(_)),
                "repeated instance startup in trace"
            ),
        }
        let args = body.values(&info.params, objects)?;
        body.end()?;
        self.activations.reserve(1)?;
        let serial = self.next_serial;
        self.next_serial += 1;
        let activation = Activation::new(store, &self.trampolines, serial, func, call, &args)?;
        self.activations.push(activation)?;
        self.drop_pending_exception();
        self.resume(self.activations.len() - 1, None)
    }

    /// Checks a guest's call to a host function.
    fn enter_host(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let func: FuncId = body.decode()?;
        let call: RecordedCall = body.decode()?;
        let Some(Observed::Host {
            activation,
            func: observed,
        }) = self.observed.take()
        else {
            bail!("the guest diverged from the trace: it should have called the host");
        };
        ensure!(
            func == observed,
            "the guest diverged from the trace: it should have called host function \
             {func:?}, but called {observed:?}",
        );
        ensure!(
            self.activations.iter().all(|a| a.host_call() != Some(call)),
            "duplicate call ID in trace"
        );
        let activation = self
            .activations
            .iter_mut()
            .find(|a| a.call == activation)
            .ok_or_else(|| format_err!("unknown activation"))?;
        let store = self.store.as_context_mut().0;
        let args = activation.host_args(store)?;
        self.scratch.clear();
        Writer::new(&mut self.scratch).values(&args, store, store.rr_objects())?;
        ensure!(
            body.rest() == &self.scratch[..],
            "the guest diverged from the trace: it called host function {func:?} with \
             different arguments",
        );
        activation.match_host_call(call);
        Ok(())
    }

    /// Returns from a host call with the recorded results.
    fn leave_host(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let call: RecordedCall = body.decode()?;
        let index = self
            .activations
            .iter()
            .position(|a| a.host_call() == Some(call))
            .ok_or_else(|| format_err!("invalid call ID in trace"))?;
        let activation = &mut self.activations[index];
        let store = self.store.as_context_mut().0;
        let objects = store.rr_objects();
        let func = activation
            .host_func()
            .ok_or_else(|| format_err!("activation is not at a host call"))?;
        let pending = match body.outcome(&objects.funcs[func].results, objects)? {
            Ok(results) => {
                activation.set_host_results(store, &results)?;
                None
            }
            Err(e) => Some(e),
        };
        self.drop_pending_exception();
        self.resume(index, pending)
    }

    /// Checks how a call into Wasm returned.
    fn leave_wasm(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let Some(Observed::Complete { activation, result }) = self.observed.take() else {
            bail!("the guest diverged from the trace: it should have returned");
        };
        let index = self
            .activations
            .iter()
            .position(|a| a.call == activation)
            .ok_or_else(|| format_err!("unknown activation"))?;
        let activation = &self.activations[index];
        let store = self.store.as_context_mut().0;
        let results = match &result {
            Ok(()) => Ok(activation.results(store)?),
            Err(e) => Err(Failure::new(e)?.returned_to_host()),
        };
        self.scratch.clear();
        let mut writer = Writer::new(&mut self.scratch);
        writer.encode(&activation.call)?;
        writer.outcome(results.as_deref().map_err(|f| f), store, store.rr_objects())?;
        ensure!(
            body.bytes() == &self.scratch[..],
            "the guest diverged from the trace: it returned different results{}",
            match &result {
                Ok(()) => String::new(),
                Err(e) => format!(" ({e:#})"),
            }
        );
        // Keep these in the order in which they started.
        let activation = self.activations.drain(index..=index).next().unwrap();
        self.retire(activation)
    }

    /// The memory that a trace refers to.
    fn memory(&self, id: MemoryId) -> Result<Memory> {
        self.store
            .as_context()
            .0
            .rr_objects()
            .memories
            .get_recorded(id)
    }

    /// Replays a write to a memory by the host.
    fn memory_write(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let memory = self.memory(body.decode()?)?;
        let offset = usize::try_from(body.u64()?)?;
        let bytes = body.rest();
        let range = offset
            .checked_add(bytes.len())
            .filter(|end| *end <= memory.data_size(&self.store))
            .map(|end| offset..end)
            .ok_or_else(|| format_err!("out-of-bounds memory write in trace"))?;
        // Checkpoints track the memory that the host writes.
        self.store
            .as_context_mut()
            .0
            .rr_memory_written(memory, range)?;
        memory
            .write(&mut self.store, offset, bytes)
            .map_err(|_| format_err!("out-of-bounds memory write in trace"))
    }

    /// Replays the host's write to a component instance flag.
    fn global_write(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let id: GlobalId = body.decode()?;
        let value = Val::I32(body.u32()?.cast_signed());
        body.end()?;
        let store = self.store.as_context_mut().0;
        let global = store.rr_objects().globals.get_recorded(id)?;
        ensure!(
            global._ty(store).mutability().is_var(),
            "write to an immutable global in trace"
        );
        global._set(store, value)
    }

    /// Replays a memory's growth by the host.
    fn memory_resize(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let memory = self.memory(body.decode()?)?;
        let new_size = body.u64()?;
        body.end()?;
        let old_size = u64::try_from(memory.data_size(&self.store))?;
        let page_size = memory.page_size(&self.store);
        let delta = new_size
            .checked_sub(old_size)
            .filter(|delta| delta % page_size == 0)
            .ok_or_else(|| format_err!("invalid memory size in trace"))?;
        memory.grow(&mut self.store, delta / page_size)?;
        Ok(())
    }

    /// Replays output, which stops the replay to report it.
    fn output(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let channel = body.u32()?;
        #[cfg(feature = "debug")]
        if self.store.as_context_mut().0.rr_moving_backward() {
            return Ok(());
        }
        let mut bytes = TryVec::new();
        bytes.extend_from_slice(body.rest())?;
        self.stop = Some(ReplayStop::Output {
            channel,
            bytes: bytes.into(),
        });
        Ok(())
    }

    /// Drops any exception that the most recent call into Wasm threw to the
    /// host, before guest code starts or returns from a host call, so that
    /// `Replay::pending_exception` only shows it until guest code runs
    /// again. Otherwise, we would present a stale pending exception upon the
    /// next return.
    ///
    /// An activation that stopped, by contrast, may be about to raise the
    /// pending exception, which it must still be there for.
    fn drop_pending_exception(&mut self) {
        self.store.as_context_mut().0.clear_pending_exception();
    }

    /// Runs the activation at `index`, which is new, parked at a host call, or
    /// stopped, until its next yield; see [`Activation::resume`].
    fn resume(&mut self, index: usize, pending: Option<Error>) -> Result<()> {
        self.publish_parked(Some(index))?;
        let store = self.store.as_context_mut().0;
        let activation = &mut self.activations[index];
        let yielded = activation.resume(store, pending)?;
        // Failures from code that ran on the activation and could not return
        // them.
        if let Some(e) = store.rr_session().failure.take() {
            return Err(e);
        }
        if let Yield::Stopped = yielded {
            self.paused = Some(activation.call);
            match store.rr_session().mode.replaying().stop.take() {
                Some(Stop::Yield) => self.yield_now = true,
                #[cfg(feature = "debug")]
                Some(Stop::Breakpoint) => {
                    self.at_check = true;
                    self.stop = Some(ReplayStop::Breakpoint);
                }
                #[cfg(feature = "debug")]
                Some(Stop::EventTarget) => {
                    self.at_check = true;
                    self.at_target = true;
                }
                #[cfg(feature = "debug")]
                Some(Stop::Watchpoint(hit)) => self.stop = Some(ReplayStop::Watchpoint(hit)),
                #[cfg(feature = "debug")]
                Some(Stop::Raise(event)) => {
                    self.stop = Some(match event {
                        RaiseEvent::Trap(trap) => ReplayStop::Trap(trap),
                        RaiseEvent::Exception => ReplayStop::Exception,
                        RaiseEvent::HostcallError => ReplayStop::HostcallError,
                    })
                }
                Some(Stop::Interrupt) => self.stop = Some(ReplayStop::Interrupted),
                None => bail!("replay activation stopped for no reason"),
            }
            return Ok(());
        }
        let activation = activation.call;
        self.observed = Some(match yielded {
            Yield::Host(func) => Observed::Host { activation, func },
            Yield::Complete(result) => Observed::Complete { activation, result },
            Yield::Stopped => unreachable!("handled above"),
        });
        Ok(())
    }

    /// Publishes the activations that are parked at host calls, other
    /// than the `running` one, whose frames the garbage collector
    /// must trace.
    ///
    /// This is necessary because the replay machinery owns its own
    /// activations -- they are not ordinary Wasm activations owned by
    /// the usual execution machinery (or e.g. stack-switching
    /// machinery). In the same way that GC tracing needs specific
    /// logic to find suspended continuations and trace their
    /// activations, it also needs specific logic to find parked
    /// replay activations during replay.
    ///
    /// This "publishes" exit state (FP/PC values) into `parked`,
    /// which is held within the RR state on the store and traced via
    /// GC. We publish before any point at which a GC could occur.
    fn publish_parked(&mut self, running: Option<usize>) -> Result<()> {
        let store = self.store.as_context_mut().0;
        let parked = &mut store.rr_session().mode.replaying().parked;
        parked.clear();
        for (i, activation) in self.activations.iter().enumerate() {
            if Some(i) != running && activation.host_call().is_some() {
                parked.push(activation.exit_state())?;
            }
        }
        Ok(())
    }
}

// Replays can run on any thread, for example as tasks of a multithreaded
// async executor.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<Replay>();
};

impl AsContext for Replay {
    type Data = ();

    fn as_context(&self) -> StoreContext<'_, ()> {
        self.store.as_context()
    }
}

impl Drop for Replay {
    fn drop(&mut self) {
        while let Some(activation) = self.activations.pop() {
            activation.dispose(self.store.as_context_mut().0);
        }
        for activation in self.checkpoints.take_retired() {
            activation.dispose(self.store.as_context_mut().0);
        }
    }
}

impl StoreOpaque {
    /// Traces the GC roots in the frames of suspended activations, which are on
    /// other fibers than the running one, as `Replay::publish_parked` last
    /// published them.
    pub(crate) fn rr_trace_parked_roots(
        &self,
        roots: &mut crate::vm::GcRootsList,
    ) -> Result<(), crate::OutOfMemory> {
        let Some(Mode::Replaying(replaying)) = self.rr.session.as_deref().map(|s| &s.mode) else {
            return Ok(());
        };
        for exit in &replaying.parked {
            // SAFETY: the stacks of suspended activations are intact, and their
            // exit state describes their Wasm frames.
            let result = unsafe {
                let fp =
                    crate::vm::VMStoreContext::wasm_exit_fp_from_trampoline_fp(exit.trampoline_fp);
                wasmtime_unwinder::visit_frames(
                    self.unwinder(),
                    exit.pc,
                    fp,
                    exit.entry_fp,
                    |frame| match StoreOpaque::trace_wasm_stack_frame(self.modules(), roots, frame)
                    {
                        Ok(()) => core::ops::ControlFlow::Continue(()),
                        Err(oom) => core::ops::ControlFlow::Break(oom),
                    },
                )
            };
            if let core::ops::ControlFlow::Break(oom) = result {
                return Err(oom);
            }
        }
        Ok(())
    }
}
