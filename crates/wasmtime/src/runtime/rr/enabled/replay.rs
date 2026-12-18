//! The replay of a trace.
//!
//! A single loop consumes the trace and owns all guest activations: host calls
//! suspend an activation and yield to this loop, so no guest code ever runs
//! beneath a host function. Activations may complete in any order.

use super::*;
use crate::runtime::vm::LibcallEffectsRef;
use crate::{AsContext, Extern, Instance, StoreContext, Val};
use alloc::collections::BTreeMap;
use core::task::Poll;

mod activation;
mod init;

use activation::{Activation, Trampolines, Yield};
use objects::{GlobalId, MemoryId};

/// Replays a trace, one stop at a time, without calling the original host
/// functions.
///
/// Replay reconstructs everything in the trace in a store that the replayer
/// owns, which can be inspected with [`Replayer::store`]. The store has no host
/// data, as there are no host functions to use it. Replay checks everything
/// that the guest does that the host can observe: the functions that it calls,
/// their arguments, and its results and traps. Any divergence from the trace is
/// an error, while a guest trap that was recorded is not.
pub struct Replayer {
    store: Store<()>,
    trampolines: Trampolines,
    bytecode: Bytecode,
    activations: TryVec<Activation>,
    /// The activation that stopped at a point that isn't in the trace, which
    /// continues before anything else.
    paused: Option<RecordedCall>,
    /// Whether `run` should yield to the async executor.
    yield_now: bool,
    /// What guest code did when it last ran, until the trace's next record is
    /// checked against it.
    observed: Option<Observed>,
    instances: TryVec<Instance>,
    /// The startup function of a newly created instance, which must run before
    /// anything else.
    pending_startup: Option<FuncId>,
    /// Why `run` should return, once the current step completes.
    stop: Option<ReplayStop>,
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

/// Why [`Replayer::run`] returned.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplayStop {
    /// The entire trace was replayed.
    Finished,
    /// Replay reached output that was recorded (see
    /// [`record_output`](crate::rr::record_output)): these `bytes`, on this
    /// `channel`. The output cannot affect the replay; it is up to the
    /// embedder what to do with it, such as printing a program's standard
    /// output again.
    Output {
        /// The channel that the output was recorded on.
        channel: u32,
        /// The bytes of the output.
        bytes: Vec<u8>,
    },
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

impl Replayer {
    /// Starts replaying `trace` in a new store. The trace's modules must be
    /// provided with [`Replayer::add_bytecode`].
    ///
    /// # Errors
    ///
    /// Returns an error if `engine` is not configured with
    /// [`crate::RrConfig::Replaying`], if its configuration or the host is
    /// incompatible with replay, or on allocation failure.
    pub fn new(engine: &Engine, trace: impl Into<Arc<Trace>>) -> Result<Self> {
        ensure!(engine.is_replaying(), "replay requires RrConfig::Replaying");
        let tunables = engine.tunables();
        ensure!(
            !tunables.debug_guest,
            "replay does not support guest debugging"
        );
        // Fuel would stop or suspend replay where the recording did not.
        // Recordings made with it replay without it.
        ensure!(!tunables.consume_fuel, "replay does not support fuel");
        let trampolines = Trampolines::new(engine)?;
        let mut store = Store::try_new_(LibcallEffectsRef::ALL, engine, ())?;
        store.as_context_mut().0.rr.session = Some(try_new::<Box<_>>(Session {
            objects: Objects::default(),
            mode: Mode::Replaying(Replaying {
                trace: trace.into(),
                // `Trace` checks the header.
                offset: codec::HEADER_LEN,
                parked: TryVec::new(),
            }),
            failure: None,
        })?);
        // Guest code yields at every epoch, as with
        // `Store::epoch_deadline_async_yield_and_update(1)`.
        #[cfg(target_has_atomic = "64")]
        if tunables.epoch_interruption {
            store
                .as_context_mut()
                .0
                .set_epoch_deadline(LibcallEffectsRef::ALL, 1);
        }
        Ok(Replayer {
            store,
            trampolines,
            bytecode: Bytecode::default(),
            activations: TryVec::new(),
            paused: None,
            yield_now: false,
            observed: None,
            instances: TryVec::new(),
            pending_startup: None,
            stop: None,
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

    /// Replays until the next stop.
    ///
    /// If the engine enables
    /// [`Config::epoch_interruption`](crate::Config::epoch_interruption), then
    /// guest code yields to the async executor whenever the epoch advances
    /// (see [`Engine::increment_epoch`]), as with
    /// [`Store::epoch_deadline_async_yield_and_update(1)`](crate::Store::epoch_deadline_async_yield_and_update).
    /// Yielding does not affect what replay does: guest code never traps or
    /// runs callbacks at an epoch deadline, as the recording did not.
    ///
    /// Dropping the future cancels replay, which can then be resumed by
    /// calling this again. After an error, replay cannot be resumed.
    pub async fn run(&mut self) -> Result<ReplayStop> {
        core::future::poll_fn(|cx| {
            loop {
                if self.finished && self.paused.is_none() {
                    return Poll::Ready(Ok(ReplayStop::Finished));
                }
                let offset = self.replaying().offset;
                if let Err(e) = self.step(LibcallEffectsRef::ALL) {
                    let e = e.context(AtRecord(offset));
                    return Poll::Ready(Err(e));
                }
                if let Some(stop) = self.stop.take() {
                    return Poll::Ready(Ok(stop));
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
        &self.instances
    }

    /// The store being replayed into, for inspection.
    ///
    /// Only the replay may change the store's state, so this gives only shared
    /// access to it. A `Replayer` can also be used directly as an
    /// [`AsContext`]. GC objects are read as [`Unrooted`](crate::Unrooted)
    /// references, which are valid until replay continues.
    pub fn store(&self) -> StoreContext<'_, ()> {
        self.store.as_context()
    }

    /// The exception that the most recent call into Wasm threw to the host, if
    /// guest code has not run since.
    pub fn pending_exception(&self) -> Option<crate::Unrooted<crate::ExnRef>> {
        self.store.as_context().0.peek_pending_exception()
    }

    /// Looks up `instance`'s export `name`, as [`Instance::get_export`] does.
    ///
    /// Functions are initialized lazily, which [`Replayer::store`]'s shared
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
    fn step(&mut self, effects: LibcallEffectsRef) -> Result<()> {
        ensure!(!self.failed, "replay cannot continue after it failed");
        self.failed = true;
        if let Some(paused) = self.paused.take() {
            let index = self
                .activations
                .iter()
                .position(|a| a.call == paused)
                .ok_or_else(|| format_err!("unknown activation"))?;
            self.resume(effects, index, None)?;
            self.failed = false;
            return Ok(());
        }
        // Guest code that this record resumes reads its own records, such as
        // those of its growth, after this one.
        let trace = self.replaying().trace.clone();
        let mut reader = Reader::at(&trace.bytes, self.replaying().offset);
        let (tag, mut body) = reader.record()?;
        self.replaying().offset = reader.position();
        self.replay_record(effects, tag, &mut body)?;
        if tag == Tag::End {
            reader.end()?;
        }
        self.failed = false;
        Ok(())
    }

    /// The handler of records of object construction.
    fn init(&mut self) -> init::Init<'_> {
        init::Init {
            store: self.store.as_context_mut(),
            trampolines: &self.trampolines,
            bytecode: &self.bytecode,
        }
    }

    fn replay_record(
        &mut self,
        effects: LibcallEffectsRef,
        tag: Tag,
        body: &mut Reader<'_>,
    ) -> Result<()> {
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
            Tag::EnterWasm => self.enter_wasm(effects, body),
            Tag::EnterHost => self.enter_host(body),
            Tag::LeaveHost => self.leave_host(effects, body),
            Tag::LeaveWasm => self.leave_wasm(effects, body),
            Tag::Host => self.init().host(body),
            Tag::Module => self.init().module(body),
            Tag::Global => self.init().global(body),
            Tag::Memory => self.init().memory(effects, body),
            Tag::Table => self.init().table(effects, body),
            Tag::Instance => {
                // Allocating the instance may collect garbage.
                self.publish_parked(None)?;
                let (instance, startup) = self.init().instance(effects, body)?;
                self.instances.push(instance)?;
                self.pending_startup = startup;
                Ok(())
            }
            Tag::MemoryWrite => self.memory_write(body),
            Tag::MemoryResize => self.memory_resize(effects, body),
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

    /// Starts a recorded call into Wasm.
    fn enter_wasm(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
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
        let activation = Activation::new(store, &self.trampolines, func, call, &args)?;
        self.activations.push(activation)?;
        self.resume(effects, self.activations.len() - 1, None)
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
    fn leave_host(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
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
        self.resume(effects, index, pending)
    }

    /// Checks how a call into Wasm returned.
    fn leave_wasm(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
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
        let activation = self.activations.swap_remove(index);
        activation.dispose(self.store.as_context_mut().0, effects);
        Ok(())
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
        memory
            .write(&mut self.store, offset, body.rest())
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
    fn memory_resize(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
        let memory = self.memory(body.decode()?)?;
        let new_size = body.u64()?;
        body.end()?;
        let old_size = u64::try_from(memory.data_size(&self.store))?;
        let page_size = memory.page_size(&self.store);
        let delta = new_size
            .checked_sub(old_size)
            .filter(|delta| delta % page_size == 0)
            .ok_or_else(|| format_err!("invalid memory size in trace"))?;
        memory.grow_(&mut self.store, effects, delta / page_size)?;
        Ok(())
    }

    /// Replays output, which stops the replay to report it.
    fn output(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let channel = body.u32()?;
        let mut bytes = TryVec::new();
        bytes.extend_from_slice(body.rest())?;
        self.stop = Some(ReplayStop::Output {
            channel,
            bytes: bytes.into(),
        });
        Ok(())
    }

    /// Runs the activation at `index`, which is new, parked at a host call, or
    /// stopped, until its next yield; see [`Activation::resume`].
    fn resume(
        &mut self,
        effects: LibcallEffectsRef,
        index: usize,
        pending: Option<Error>,
    ) -> Result<()> {
        self.publish_parked(Some(index))?;
        // Drop any exception that the most recent call into Wasm
        // threw to the host, so that `Replayer::pending_exception`
        // only shows it until guest code runs again. Otherwise, we
        // would present a stale pending exception upon the next
        // return.
        self.store.as_context_mut().0.clear_pending_exception();

        let store = self.store.as_context_mut().0;
        let activation = &mut self.activations[index];
        let yielded = activation.resume(store, effects, pending)?;
        // Failures from code that ran on the activation and could not return
        // them.
        if let Some(e) = store.rr_session().failure.take() {
            return Err(e);
        }
        let activation = activation.call;
        self.observed = Some(match yielded {
            Yield::Host(func) => Observed::Host { activation, func },
            Yield::Complete(result) => Observed::Complete { activation, result },
            // Only epoch checks stop activations, to yield.
            Yield::Stopped => {
                self.paused = Some(activation);
                self.yield_now = true;
                return Ok(());
            }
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

impl StoreOpaque {
    /// Handles an epoch deadline during replay, returning the new deadline, or
    /// `None` when not replaying. Replay never traps or runs callbacks at epoch
    /// deadlines, as the recording did not: it stops the running activation,
    /// so that `Replayer::run` yields to the async executor, and continues at
    /// the next epoch.
    #[cfg(target_has_atomic = "64")]
    pub(crate) fn rr_replay_epoch(&mut self, effects: LibcallEffectsRef) -> Option<u64> {
        if !self.rr.replaying() {
            return None;
        }
        activation::request_stop(self, effects);
        self.set_epoch_deadline(effects, 1);
        Some(self.get_epoch_deadline(effects))
    }
}

// Replays can run on any thread, for example as tasks of a multithreaded
// async executor.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<Replayer>();
};

impl AsContext for Replayer {
    type Data = ();

    fn as_context(&self) -> StoreContext<'_, ()> {
        self.store.as_context()
    }
}

impl Drop for Replayer {
    fn drop(&mut self) {
        while let Some(activation) = self.activations.pop() {
            activation.dispose(self.store.as_context_mut().0, LibcallEffectsRef::ALL);
        }
    }
}

impl StoreOpaque {
    /// Traces the GC roots in the frames of suspended activations, which are on
    /// other fibers than the running one, as `Replayer::publish_parked` last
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
