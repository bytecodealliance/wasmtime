//! The replay of a trace.
//!
//! A single loop consumes the trace and owns all guest activations: host calls
//! suspend an activation and yield to this loop, so no guest code ever runs
//! beneath a host function. Activations may complete in any order.

use super::*;
use crate::{AsContext, Extern, Instance, StoreContext};
use alloc::collections::BTreeMap;
use core::task::Poll;

mod activation;
mod init;

use activation::{Activation, Trampolines, Yield};
use objects::MemoryId;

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
    trace: Arc<Trace>,
    /// The offset of the next record in the trace.
    offset: usize,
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
    /// Storage for encoding values to compare with the trace.
    scratch: TryVec<u8>,
    finished: bool,
    /// Whether a step failed, or unwound, so that replay cannot continue.
    failed: bool,
}

/// Why [`Replayer::run`] returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplayStop {
    /// The entire trace was replayed.
    Finished,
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
        let mut store = Store::try_new(engine, ())?;
        store.as_context_mut().0.rr.session = Some(try_new::<Box<_>>(Session {
            objects: Objects::default(),
            mode: Mode::Replaying(Replaying::default()),
            failure: None,
        })?);
        // Guest code yields at every epoch, as with
        // `Store::epoch_deadline_async_yield_and_update(1)`.
        #[cfg(target_has_atomic = "64")]
        if tunables.epoch_interruption {
            store.as_context_mut().0.set_epoch_deadline(1);
        }
        Ok(Replayer {
            store,
            trampolines,
            bytecode: Bytecode::default(),
            trace: trace.into(),
            // `Trace` checks the magic.
            offset: codec::MAGIC.len(),
            activations: TryVec::new(),
            paused: None,
            yield_now: false,
            observed: None,
            instances: TryVec::new(),
            pending_startup: None,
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
    /// `wasm` is a core module in the binary or (with the `wat` feature) text
    /// format. Modules that the trace does not instantiate are ignored. Replay
    /// fails if it reaches the first instantiation of a module whose bytecode
    /// has not been provided.
    pub fn add_bytecode(&mut self, wasm: &[u8]) -> Result<()> {
        self.bytecode
            .0
            .extend(core_modules(self.store.engine(), wasm)?);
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
                let offset = self.offset;
                if let Err(e) = self.step() {
                    let e = e.context(format!("replaying the trace record at byte {offset}"));
                    return Poll::Ready(Err(e));
                }
                if core::mem::take(&mut self.yield_now) {
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
            }
        })
        .await
    }

    /// The instances that have been created so far, in order.
    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }

    /// The store being replayed into, for inspection.
    ///
    /// Only the replay may change the store's state, so this gives only shared
    /// access to it. A `Replayer` can also be used directly as an
    /// [`AsContext`].
    pub fn store(&self) -> StoreContext<'_, ()> {
        self.store.as_context()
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
    fn step(&mut self) -> Result<()> {
        ensure!(!self.failed, "replay cannot continue after it failed");
        self.failed = true;
        if let Some(paused) = self.paused.take() {
            let index = self
                .activations
                .iter()
                .position(|a| a.call == paused)
                .ok_or_else(|| format_err!("unknown activation"))?;
            self.resume_running(index, None)?;
            self.failed = false;
            return Ok(());
        }
        let trace = self.trace.clone();
        let mut reader = Reader::at(&trace.bytes, self.offset);
        let (tag, mut body) = reader.record()?;
        self.offset = reader.position();
        self.replay_record(tag, &mut body)?;
        if tag == codec::END {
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

    fn replay_record(&mut self, tag: u8, body: &mut Reader<'_>) -> Result<()> {
        ensure!(
            self.pending_startup.is_none()
                || matches!(tag, codec::ENTER_WASM | codec::MEMORY_WRITE),
            "instance startup missing from trace"
        );
        // Guest code that ran last must be checked against the trace, by one of
        // these records, before anything else happens.
        if !matches!(tag, codec::ENTER_HOST | codec::LEAVE_WASM) {
            self.require_idle()?;
        }
        match tag {
            codec::ENTER_WASM => self.enter_wasm(body),
            codec::ENTER_HOST => self.enter_host(body),
            codec::LEAVE_HOST => self.leave_host(body),
            codec::LEAVE_WASM => self.leave_wasm(body),
            codec::HOST => self.init().host(body),
            codec::MODULE => self.init().module(body),
            codec::GLOBAL => self.init().global(body),
            codec::MEMORY => self.init().memory(body),
            codec::TABLE => self.init().table(body),
            codec::INSTANCE => {
                let (instance, startup) = self.init().instance(body)?;
                self.instances.push(instance)?;
                self.pending_startup = startup;
                Ok(())
            }
            codec::MEMORY_WRITE => self.memory_write(body),
            codec::MEMORY_RESIZE => self.memory_resize(body),
            // Growth failures follow the record that resumes the guest code
            // that grows, which reads them (see `read_growth_failures`), so
            // one anywhere else is out of place.
            codec::GROWTH_FAILED => bail!("growth failure outside of guest execution in trace"),
            codec::END => {
                // Activations may remain parked at host calls if the
                // recording ended while they were unfinished.
                body.end()?;
                self.finished = true;
                Ok(())
            }
            _ => bail!("unknown trace record {tag}"),
        }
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
        let activation = Activation::new(store, &self.trampolines, func, call, &args)?;
        self.activations.push(activation)?;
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
            Err(e) => Err(e),
        };
        self.scratch.clear();
        let mut writer = Writer::new(&mut self.scratch);
        writer.encode(&activation.call)?;
        writer.outcome(
            results.as_deref().map_err(|e| *e),
            store,
            store.rr_objects(),
        )?;
        ensure!(
            body.bytes() == &self.scratch[..],
            "the guest diverged from the trace: it returned different results{}",
            match &result {
                Ok(()) => String::new(),
                Err(e) => format!(" ({e:#})"),
            }
        );
        let activation = self.activations.swap_remove(index);
        activation.dispose(self.store.as_context_mut().0);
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

    /// Runs the activation at `index`, which is new or parked at a host call,
    /// until its next yield; see [`Activation::resume`].
    fn resume(&mut self, index: usize, pending: Option<Error>) -> Result<()> {
        let mut growth_failures = self.read_growth_failures()?;
        growth_failures.reverse();
        self.replaying().growth_failures = growth_failures;
        self.resume_running(index, pending)
    }

    /// Like `resume`, but the activation may also have stopped, in which case
    /// it still has to reproduce the growth failures of the record that
    /// resumed it before it stopped.
    fn resume_running(&mut self, index: usize, pending: Option<Error>) -> Result<()> {
        let store = self.store.as_context_mut().0;
        let activation = &mut self.activations[index];
        let yielded = activation.resume(store, pending)?;
        // Failures from code that ran on the activation and could not return
        // them.
        if let Some(e) = store.rr_session().failure.take() {
            return Err(e);
        }
        let activation = activation.call;
        let observed = match yielded {
            Yield::Host(func) => Observed::Host { activation, func },
            Yield::Complete(result) => Observed::Complete { activation, result },
            // Only epoch checks stop activations, to yield.
            Yield::Stopped => {
                self.paused = Some(activation);
                self.yield_now = true;
                return Ok(());
            }
        };
        ensure!(
            self.replaying().growth_failures.is_empty(),
            "the guest diverged from the trace: its memory or table growth should have failed"
        );
        self.observed = Some(observed);
        Ok(())
    }

    /// Reads the records of growth that fails while guest code runs, which
    /// follow the record that resumes it.
    fn read_growth_failures(&mut self) -> Result<TryVec<GrowthFailure>> {
        let mut reader = Reader::at(&self.trace.bytes, self.offset);
        let mut failures = TryVec::new();
        while reader.peek_tag() == Some(codec::GROWTH_FAILED) {
            let (_, mut body) = reader.record()?;
            failures.push(body.decode()?)?;
            body.end()?;
        }
        self.offset = reader.position();
        Ok(failures)
    }
}

impl StoreOpaque {
    /// Handles an epoch deadline during replay, returning the new deadline, or
    /// `None` when not replaying. Replay never traps or runs callbacks at epoch
    /// deadlines, as the recording did not: it stops the running activation,
    /// so that `Replayer::run` yields to the async executor, and continues at
    /// the next epoch.
    #[cfg(target_has_atomic = "64")]
    pub(crate) fn rr_replay_epoch(&mut self) -> Option<u64> {
        if !self.rr.replaying() {
            return None;
        }
        activation::request_stop(self);
        self.set_epoch_deadline(1);
        Some(self.get_epoch_deadline())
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
            activation.dispose(self.store.as_context_mut().0);
        }
    }
}
