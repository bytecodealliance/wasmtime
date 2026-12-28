//! Wasmtime debugger functionality.
//!
//! This crate builds on top of the core Wasmtime crate's
//! guest-debugger APIs to present an environment where a debugger
//! runs as a "co-running process" and sees the debuggee as a a
//! provider of a stream of events, on which actions can be taken
//! between each event.
//!
//! In the future, this crate will also provide a WIT-level API and
//! world in which to run debugger components.

use std::{
    any::Any,
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    sync::{Mutex, mpsc},
    task::JoinHandle,
};
#[cfg(feature = "rr")]
use wasmtime::rr::{Replay, ReplayStop};
use wasmtime::{
    AsContextMut, DebugEvent, DebugHandler, Engine, ExnRef, Result, Store, StoreContextMut, Trap,
    Unrooted, WatchpointHit,
};

mod host;
mod store;
pub use host::{DebuggerComponent, OutputHandler, add_debuggee, add_to_linker, wit};
pub use store::DebuggeeStore;
use store::Target;

/// A `Debuggee` wraps up state associated with debugging the code
/// running in a single `Store`.
///
/// It acts as a Future combinator, wrapping an inner async body that
/// performs some actions on a store. Those actions are subject to the
/// debugger, and debugger events will be raised as appropriate. From
/// the "outside" of this combinator, it is always in one of two
/// states: running or paused. When paused, it acts as a
/// `StoreContextMut` and can allow examining the paused execution's
/// state. One runs until the next event suspends execution by
/// invoking `Debuggee::run`.
pub struct Debuggee<T: Send + 'static> {
    /// A handle to the Engine that the debuggee store lives within.
    engine: Engine,
    /// State: either a task handle or the store when passed out of
    /// the complete task.
    state: DebuggeeState,
    /// What was debugged, once complete.
    target: Option<Target<T>>,
    in_tx: mpsc::Sender<Command<T>>,
    out_rx: mpsc::Receiver<Response<T>>,
    handle: Option<JoinHandle<Result<()>>>,
    /// Flag shared with the inner handler: set to `true` by
    /// `interrupt()` so the next epoch yield is surfaced as an
    /// `Interrupted` event rather than eaten by the handler. Epoch
    /// yields serve two purposes, namely ensuring regular yields to
    /// the event loop and enacting an explicit interrupt, and this
    /// flag distinguishes those cases.
    interrupt_pending: Arc<AtomicBool>,
    /// Whether this debuggee can run backward: whether it is a replay.
    reversible: bool,
}

/// State machine from the perspective of the outer logic.
///
/// The intermediate states here, and the separation of these states
/// from the `JoinHandle` above, are what allow us to implement a
/// cancel-safe version of `Debuggee::run` below.
///
/// The state diagram for the outer logic is:
///
/// ```plain
///              (start)
///                 v
///                 |
/// .--->---------. v
/// |     .----<  Paused  <-----------------------------------------------.
/// |     |         v                                                     |
/// |     |         | (async fn run() starts, sends Command::Resume)      |
/// |     |         |                                                     |
/// |     |         v                                                     ^
/// |     |      Running                                                  |
/// |     |       v v (async fn run() receives Response::Paused, returns) |
/// |     |       | |_____________________________________________________|
/// |     |       |
/// |     |       | (async fn run() receives Response::Finished, returns)
/// |     |       v
/// |     |     Complete
/// |     |
/// ^     | (async fn with_store() starts, sends Command::Query)
/// |     v
/// |   Queried
/// |     |
/// |     | (async fn with_store() receives Response::QueryResponse, returns)
/// `---<-'
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DebuggeeState {
    /// Inner body has just been started.
    Initial,
    /// Inner body is running in an async task and not in a debugger
    /// callback. Outer logic is waiting for a `Response::Paused` or
    /// `Response::Complete`.
    Running,
    /// Inner body is running in an async task and at a debugger
    /// callback (or in the initial trampoline waiting for the first
    /// `Continue`). `Response::Paused` has been received. Outer
    /// logic has not sent any commands.
    Paused,
    /// We have sent a command to the inner body and are waiting for a
    /// response.
    Queried,
    /// Inner body is complete (has sent `Response::Finished` and we
    /// have received it). We may or may not have joined yet; if so,
    /// the `Option<JoinHandle<...>>` will be `None`.
    Complete,
}

/// Message from "outside" to the debug hook.
///
/// The `Query` catch-all with a boxed closure is a little janky, but
/// is the way that we provide access
/// from outside to the Store (which is owned by `inner` above)
/// only during pauses. Note that the future cannot take full
/// ownership or a mutable borrow of the Store, because it cannot
/// hold this across async yield points.
///
/// Instead, the debugger body sends boxed closures which take the
/// Store as a parameter (lifetime-limited not to escape that
/// closure) out to this crate's implementation that runs inside of
/// debugger-instrumentation callbacks (which have access to the
/// Store during their duration). We send return values
/// back. Return values are boxed Any values.
///
/// If we wanted to make this a little more principled, we could
/// come up with a Command/Response pair of enums for all possible
/// closures and make everything more statically typed and less
/// Box'd, but that would severely restrict the flexibility of the
/// abstraction here and essentially require writing a full proxy
/// of the debugger API.
///
/// Furthermore, we expect to rip this out eventually when we move
/// the debugger over to an async implementation based on
/// `run_concurrent` and `Accessor`s (see #11896). Building things
/// this way now will actually allow a less painful transition at
/// that time, because we will have a bunch of closures accessing
/// the store already and we can run those "with an accessor"
/// instead.
enum Command<T: 'static> {
    Resume(Resume),
    Query(Box<dyn FnOnce(DebuggeeStore<'_, T>) -> Box<dyn Any + Send> + Send>),
}

enum Response<T: 'static> {
    Paused(DebugRunResult),
    QueryResponse(Box<dyn Any + Send>),
    Finished(Target<T>),
}

struct HandlerInner<T: Send + 'static> {
    in_rx: Mutex<mpsc::Receiver<Command<T>>>,
    out_tx: mpsc::Sender<Response<T>>,
    interrupt_pending: Arc<AtomicBool>,
}

struct Handler<T: Send + 'static>(Arc<HandlerInner<T>>);

impl<T: Send + 'static> std::clone::Clone for Handler<T> {
    fn clone(&self) -> Self {
        Handler(self.0.clone())
    }
}

impl<T: Send + 'static> DebugHandler for Handler<T> {
    type Data = T;
    async fn handle(&self, store: StoreContextMut<'_, T>, event: DebugEvent<'_>) {
        let result = match event {
            DebugEvent::HostcallError(_) => DebugRunResult::HostcallError,
            DebugEvent::Exception(exn) => DebugRunResult::Exception(
                exn.to_unrooted(&store)
                    .expect("the event's exception is rooted"),
            ),
            DebugEvent::Trap(trap) => DebugRunResult::Trap(trap),
            DebugEvent::Breakpoint => DebugRunResult::Breakpoint,
            DebugEvent::Watchpoint(hit) => DebugRunResult::Watchpoint(hit),
            DebugEvent::EpochYield => {
                // Only pause on epoch yields that were requested via
                // interrupt(). Other epoch ticks simply yield to the
                // event loop (functionality already implemented in
                // core Wasmtime; no need to do that yield here in the
                // debug handler).
                if !self.0.interrupt_pending.swap(false, Ordering::SeqCst) {
                    return;
                }
                DebugRunResult::EpochYield
            }
        };
        // Live debuggees only resume forward (see `Debuggee::reversible`).
        self.pause(DebuggeeStore::live(store), result).await;
    }
}

impl<T: Send + 'static> Handler<T> {
    /// Reports `result` to the outer `Debuggee` and serves its queries until
    /// it resumes execution, returning how.
    async fn pause(&self, mut store: DebuggeeStore<'_, T>, result: DebugRunResult) -> Resume {
        let mut in_rx = self.0.in_rx.lock().await;
        if self.0.out_tx.send(Response::Paused(result)).await.is_err() {
            // Outer Debuggee has been dropped: just continue
            // executing.
            return Resume::Forward;
        }

        while let Some(cmd) = in_rx.recv().await {
            match cmd {
                Command::Query(closure) => {
                    let result = closure(store.reborrow());
                    if self
                        .0
                        .out_tx
                        .send(Response::QueryResponse(result))
                        .await
                        .is_err()
                    {
                        // Outer Debuggee has been dropped: just
                        // continue executing.
                        return Resume::Forward;
                    }
                }
                Command::Resume(resume) => return resume,
            }
        }
        Resume::Forward
    }
}

/// How to resume a paused debuggee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resume {
    Forward,
    ReverseStep,
    ReverseContinue,
}

impl<T: Send + 'static> Debuggee<T> {
    /// Create a new Debugger that attaches to the given Store and
    /// runs the given inner body.
    ///
    /// The debugger is always in one of two states: running or
    /// paused.
    ///
    /// When paused, the holder of this object can invoke
    /// `Debuggee::run` to enter the running state. The inner body
    /// will run until paused by a debug event. While running, the
    /// future returned by either of these methods owns the `Debuggee`
    /// and hence no other methods can be invoked.
    ///
    /// When paused, the holder of this object can access the `Store`
    /// indirectly by providing a closure
    pub fn new<F>(mut store: Store<T>, inner: F) -> Debuggee<T>
    where
        F: for<'a> FnOnce(
                &'a mut Store<T>,
            ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>
            + Send
            + 'static,
    {
        let engine = store.engine().clone();
        Self::spawn(engine, move |handler| async move {
            // Emulate a breakpoint at startup.
            log::trace!("inner debuggee task: first breakpoint");
            handler
                .handle(store.as_context_mut(), DebugEvent::Breakpoint)
                .await;
            log::trace!("inner debuggee task: first breakpoint resumed");

            // Now invoke the actual inner body.
            store.set_debug_handler(handler);
            log::trace!("inner debuggee task: running `inner`");
            let result = inner(&mut store).await;
            log::trace!("inner debuggee task: done with `inner`");
            (Target::Live(store), result)
        })
    }

    /// Spawns the task that runs a debuggee's body, which receives the handler
    /// for its debug events and returns what was debugged.
    fn spawn<F, Fut>(engine: Engine, body: F) -> Debuggee<T>
    where
        F: FnOnce(Handler<T>) -> Fut + Send + 'static,
        Fut: Future<Output = (Target<T>, Result<()>)> + Send,
    {
        let (in_tx, in_rx) = mpsc::channel(1);
        let (out_tx, out_rx) = mpsc::channel(1);
        let interrupt_pending = Arc::new(AtomicBool::new(false));

        let handle = tokio::spawn({
            let interrupt_pending = interrupt_pending.clone();
            async move {
                let out_tx_clone = out_tx.clone();
                let handler = Handler(Arc::new(HandlerInner {
                    in_rx: Mutex::new(in_rx),
                    out_tx,
                    interrupt_pending,
                }));
                let (target, result) = body(handler).await;
                let _ = out_tx_clone.send(Response::Finished(target)).await;
                result
            }
        });

        Debuggee {
            engine,
            state: DebuggeeState::Initial,
            target: None,
            in_tx,
            out_rx,
            interrupt_pending,
            handle: Some(handle),
            reversible: false,
        }
    }

    /// Is the inner body done running?
    pub fn is_complete(&self) -> bool {
        match self.state {
            DebuggeeState::Complete => true,
            _ => false,
        }
    }

    /// Get the Engine associated with the debuggee.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Get the interrupt-pending flag. Setting this to `true` causes
    /// the next epoch yield to surface as an `Interrupted` event.
    pub fn interrupt_pending(&self) -> &Arc<AtomicBool> {
        &self.interrupt_pending
    }

    async fn wait_for_initial(&mut self) -> Result<()> {
        if let DebuggeeState::Initial = &self.state {
            // Need to receive and discard first `Paused`.
            let response = self
                .out_rx
                .recv()
                .await
                .ok_or_else(|| wasmtime::format_err!("Premature close of debugger channel"))?;
            assert!(matches!(response, Response::Paused(_)));
            self.state = DebuggeeState::Paused;
        }
        Ok(())
    }

    /// Run the inner body until the next debug event.
    ///
    /// This method is cancel-safe, and no events will be lost.
    pub async fn run(&mut self) -> Result<DebugRunResult> {
        self.resume(Resume::Forward).await
    }

    /// Whether this debuggee can run backward (see
    /// [`Debuggee::reverse_step`]): whether it is a replay.
    pub fn is_reversible(&self) -> bool {
        self.reversible
    }

    /// Run a replay backward to just before the previous instruction
    /// executed, as a forward single step would stop there. Returns
    /// [`DebugRunResult::Breakpoint`] there, or
    /// [`DebugRunResult::ReplayBegin`] at the beginning of the replay.
    ///
    /// Fails for debuggees that are not replays. This method is
    /// cancel-safe like [`Debuggee::run`].
    pub async fn reverse_step(&mut self) -> Result<DebugRunResult> {
        wasmtime::ensure!(self.reversible, "only replays can run backward");
        self.resume(Resume::ReverseStep).await
    }

    /// Run a replay backward to the last breakpoint or watchpoint stop
    /// before the present, returning its event, or
    /// [`DebugRunResult::ReplayBegin`] if there is none.
    ///
    /// Fails for debuggees that are not replays. This method is
    /// cancel-safe like [`Debuggee::run`].
    pub async fn reverse_continue(&mut self) -> Result<DebugRunResult> {
        wasmtime::ensure!(self.reversible, "only replays can run backward");
        self.resume(Resume::ReverseContinue).await
    }

    async fn resume(&mut self, resume: Resume) -> Result<DebugRunResult> {
        log::trace!("running: state is {:?}", self.state);

        self.wait_for_initial().await?;

        match self.state {
            DebuggeeState::Initial => unreachable!(),
            DebuggeeState::Paused => {
                log::trace!("sending Resume");
                self.in_tx
                    .send(Command::Resume(resume))
                    .await
                    .map_err(|_| wasmtime::format_err!("Failed to send over debug channel"))?;
                log::trace!("sent Continue");

                // If that `send` was canceled, the command was not
                // sent, so it's fine to remain in `Paused`. If it
                // succeeded and we reached here, transition to
                // `Running` so we don't re-send.
                self.state = DebuggeeState::Running;
            }
            DebuggeeState::Running => {
                // Previous `run()` must have been canceled; no action
                // to take here.
            }
            DebuggeeState::Queried => {
                // We expect to receive a `QueryResponse`; drop it if
                // the query was canceled, then transition back to
                // `Paused`.
                log::trace!("in Queried; receiving");
                let response =
                    self.out_rx.recv().await.ok_or_else(|| {
                        wasmtime::format_err!("Premature close of debugger channel")
                    })?;
                log::trace!("in Queried; received, dropping");
                assert!(matches!(response, Response::QueryResponse(_)));
                self.state = DebuggeeState::Paused;

                // Now send a `Continue`, as above.
                log::trace!("in Paused; sending Resume");
                self.in_tx
                    .send(Command::Resume(resume))
                    .await
                    .map_err(|_| wasmtime::format_err!("Failed to send over debug channel"))?;
                self.state = DebuggeeState::Running;
            }
            DebuggeeState::Complete => {
                panic!("Cannot `run()` an already-complete Debuggee");
            }
        }

        // At this point, the inner task is in Running state. We
        // expect to receive a message when it next pauses or
        // completes. If this `recv()` is canceled, no message is
        // lost, and the state above accurately reflects what must be
        // done on the next `run()`.
        log::trace!("waiting for response");
        let response = self
            .out_rx
            .recv()
            .await
            .ok_or_else(|| wasmtime::format_err!("Premature close of debugger channel"))?;

        match response {
            Response::Finished(target) => {
                log::trace!("got Finished");
                self.state = DebuggeeState::Complete;
                self.target = Some(target);
                Ok(DebugRunResult::Finished)
            }
            Response::Paused(result) => {
                log::trace!("got Paused");
                self.state = DebuggeeState::Paused;
                Ok(result)
            }
            Response::QueryResponse(_) => {
                panic!("Invalid debug response");
            }
        }
    }

    /// Run the debugger body until completion, with no further events.
    pub async fn finish(&mut self) -> Result<()> {
        if self.is_complete() {
            return Ok(());
        }
        loop {
            match self.run().await? {
                DebugRunResult::Finished => break,
                e => {
                    log::trace!("finish: event {e:?}");
                }
            }
        }
        if let Some(handle) = self.handle.take() {
            handle.await??;
        }
        assert!(self.is_complete());
        Ok(())
    }

    /// Perform some action on the contained `Store` while not running.
    ///
    /// This may only be invoked before the inner body finishes and
    /// when it is paused; that is, when the `Debuggee` is initially
    /// created and after any call to `run()` returns a result other
    /// than `DebugRunResult::Finished`. If an earlier `run()`
    /// invocation was canceled, it must be re-invoked and return
    /// successfully before a query is made.
    ///
    /// The store of a replay is read-only (see [`DebuggeeStore`]).
    ///
    /// This is cancel-safe; if canceled, the result of the query will
    /// be dropped.
    pub async fn with_store<
        F: FnOnce(DebuggeeStore<'_, T>) -> R + Send + 'static,
        R: Send + 'static,
    >(
        &mut self,
        f: F,
    ) -> Result<R> {
        if let Some(target) = self.target.as_mut() {
            return Ok(f(target.store()));
        }

        self.wait_for_initial().await?;

        match self.state {
            DebuggeeState::Initial => unreachable!(),
            DebuggeeState::Queried => {
                // Earlier query canceled; drop its response first.
                let response =
                    self.out_rx.recv().await.ok_or_else(|| {
                        wasmtime::format_err!("Premature close of debugger channel")
                    })?;
                assert!(matches!(response, Response::QueryResponse(_)));
                self.state = DebuggeeState::Paused;
            }
            DebuggeeState::Running => {
                // Results from a canceled `run()`; `run()` must
                // complete before this can be invoked.
                panic!("Cannot query in Running state");
            }
            DebuggeeState::Complete => {
                panic!("Cannot query when complete");
            }
            DebuggeeState::Paused => {
                // OK -- this is the state we want.
            }
        }

        log::trace!("sending query in with_store");
        self.in_tx
            .send(Command::Query(Box::new(|store| Box::new(f(store)))))
            .await
            .map_err(|_| wasmtime::format_err!("Premature close of debugger channel"))?;
        self.state = DebuggeeState::Queried;

        let response = self
            .out_rx
            .recv()
            .await
            .ok_or_else(|| wasmtime::format_err!("Premature close of debugger channel"))?;
        let Response::QueryResponse(resp) = response else {
            wasmtime::bail!("Incorrect response from debugger task");
        };
        self.state = DebuggeeState::Paused;

        Ok(*resp.downcast::<R>().expect("type mismatch"))
    }
}

#[cfg(feature = "rr")]
impl Debuggee<()> {
    /// Create a new Debugger that runs a replay.
    ///
    /// The replay is debugged like a live execution, but its store is read-only
    /// (see [`DebuggeeStore`]). Its modules are compiled and registered before
    /// the initial pause, so that breakpoints can be set in them.
    ///
    /// If the engine enables epoch interruption, an interrupt request (see
    /// [`Debuggee::interrupt_pending`]) pauses the replay once the engine's
    /// epoch next advances.
    ///
    /// The replay pauses at each output of the program that it reaches, such
    /// as its standard output, which [`Debuggee::run`] returns as
    /// [`DebugRunResult::Output`] for the embedder to show again.
    ///
    /// A replay can run backward, with [`Debuggee::reverse_step`] and
    /// [`Debuggee::reverse_continue`]. At its end it pauses with
    /// [`DebugRunResult::ReplayEnd`]; running forward again completes it.
    pub fn new_replay(mut replay: Replay) -> Debuggee<()> {
        let engine = replay.store().engine().clone();
        let mut debuggee = Self::spawn(engine, move |handler| async move {
            let result = Self::replay(&mut replay, handler).await;
            (Target::Replay(replay, Replay::store), result)
        });
        debuggee.reversible = true;
        debuggee
    }

    async fn replay(replay: &mut Replay, handler: Handler<()>) -> Result<()> {
        replay.preload_modules()?;
        replay.set_interrupt_flag(handler.0.interrupt_pending.clone());
        replay.enable_reverse_execution(REVERSE_SNAPSHOT_INTERVAL)?;
        let store = DebuggeeStore::replay(replay);
        let mut resume = handler.pause(store, DebugRunResult::Breakpoint).await;
        let mut at_end = false;
        loop {
            let stop = match resume {
                Resume::Forward if at_end => return Ok(()),
                Resume::Forward => replay.run().await?,
                Resume::ReverseStep => replay.reverse_step().await?,
                Resume::ReverseContinue => replay.reverse_continue().await?,
            };
            at_end = stop == ReplayStop::Finished;
            let result = match stop {
                ReplayStop::Finished => DebugRunResult::ReplayEnd,
                ReplayStop::Beginning => DebugRunResult::ReplayBegin,
                ReplayStop::Breakpoint => DebugRunResult::Breakpoint,
                ReplayStop::Interrupted => DebugRunResult::EpochYield,
                ReplayStop::Watchpoint(hit) => DebugRunResult::Watchpoint(hit),
                ReplayStop::Trap(trap) => DebugRunResult::Trap(trap),
                ReplayStop::HostcallError => DebugRunResult::HostcallError,
                ReplayStop::Exception => match replay.pending_exception() {
                    Some(exn) => DebugRunResult::Exception(exn),
                    None => {
                        resume = Resume::Forward;
                        continue;
                    }
                },
                // Only replaying forward reaches output.
                ReplayStop::Output { channel, bytes } => DebugRunResult::Output { channel, bytes },
                _ => {
                    resume = Resume::Forward;
                    continue;
                }
            };
            let store = DebuggeeStore::replay(replay);
            resume = handler.pause(store, result).await;
        }
    }
}

/// The result of one call to `Debuggee::run()`.
///
/// This is similar to `DebugEvent` but without the lifetime, so it
/// can be sent across async tasks, and incorporates the possibility
/// of completion (`Finished`) as well.
#[derive(Debug)]
pub enum DebugRunResult {
    /// Execution of the inner body finished.
    Finished,
    /// An error was raised by a hostcall.
    HostcallError,
    /// Wasm execution was interrupted by an epoch change.
    EpochYield,
    /// An exception is thrown by Wasm. The current state is at the
    /// throw-point. The exception can be read until execution resumes.
    Exception(Unrooted<ExnRef>),
    /// A Wasm trap occurred.
    Trap(Trap),
    /// A breakpoint was reached.
    Breakpoint,
    /// Wasm is about to write watched memory; the write happens when
    /// execution continues.
    Watchpoint(WatchpointHit),
    /// A replay reached the program's output on `channel` (see
    /// [`ReplayStop::Output`]), such as its standard output, for the
    /// embedder to show again. Only a replay produces this.
    Output {
        /// The output's channel, which the embedder that recorded it chose.
        channel: u32,
        /// The output.
        bytes: Vec<u8>,
    },
    /// Reverse execution reached the beginning of a replay.
    ReplayBegin,
    /// Forward execution reached the end of a replay. It can run backward
    /// from here; running forward completes it.
    ReplayEnd,
}

/// The interval, in debug events, at which replay debuggees take snapshots
/// for reverse execution.
#[cfg(feature = "rr")]
const REVERSE_SNAPSHOT_INTERVAL: usize = 1_000_000;

#[cfg(test)]
mod test {
    use super::*;
    use wasmtime::*;

    /// Whether this build and target can replay: replay requires a native
    /// compilation target (not Pulley).
    #[cfg(feature = "rr")]
    fn replay_supported() -> bool {
        let mut config = Config::new();
        config.rr(Some(RrConfig::Replaying));
        Engine::new(&config).is_ok()
    }

    #[cfg(feature = "rr")]
    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(miri, ignore)]
    async fn replay_debugging() -> wasmtime::Result<()> {
        if !replay_supported() {
            return Ok(());
        }
        let _ = env_logger::try_init();
        let wat = r#"
            (module
              (import "" "host" (func $host (result i32)))
              (memory (export "memory") 1)
              (func (export "main") (result i32)
                (i32.store (i32.const 0) (call $host))
                (i32.add (i32.load (i32.const 0)) (i32.const 1))))
        "#;
        let mut config = Config::new();
        config.rr(Some(RrConfig::Recording));
        let engine = Engine::new(&config)?;
        let mut store = Store::new_recording(&engine, ())?;
        let host = Func::wrap(&mut store, |mut caller: Caller<'_, ()>| {
            rr::record_output(&mut caller, 0, b"hello").unwrap();
            41
        });
        let module = Module::new(&engine, wat)?;
        let instance = Instance::new(&mut store, &module, &[host.into()])?;
        let main = instance.get_typed_func::<(), i32>(&mut store, "main")?;
        assert_eq!(main.call(&mut store, ())?, 42);
        let trace = store.finish_recording()?;

        let mut config = Config::new();
        config.rr(Some(RrConfig::Replaying)).guest_debug(true);
        let engine = Engine::new(&config)?;
        let mut replay = rr::Replay::new(&engine, trace)?;
        replay.add_bytecode(wat.as_bytes())?;
        let mut debuggee = Debuggee::new_replay(replay);
        // The trace's module is available at the initial pause.
        let modules = debuggee
            .with_store(|mut store| {
                store.edit_breakpoints(|b| b.single_step(true)).unwrap();
                store.as_context().debug_all_modules().len()
            })
            .await?;
        assert_eq!(modules, 1);
        let mut steps = 0;
        let mut output = vec![];
        loop {
            match debuggee.run().await? {
                DebugRunResult::Breakpoint => {
                    steps += 1;
                    let frames = debuggee
                        .with_store(|mut store| store.debug_exit_frames().len())
                        .await?;
                    assert!(frames >= 1);
                }
                // The replay pauses at the host call's output.
                DebugRunResult::Output { channel, bytes } => {
                    assert_eq!(channel, 0);
                    output.push(bytes);
                }
                DebugRunResult::ReplayEnd => break,
                e => panic!("unexpected event {e:?}"),
            }
        }
        assert!(steps > 3, "{steps} steps");
        assert_eq!(output, [b"hello"]);
        // Running past the end completes the replay.
        assert!(matches!(debuggee.run().await?, DebugRunResult::Finished));
        debuggee.finish().await?;
        Ok(())
    }

    #[cfg(feature = "rr")]
    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(miri, ignore)]
    async fn replay_interrupt() -> wasmtime::Result<()> {
        if !replay_supported() {
            return Ok(());
        }
        let wat = r#"
            (module
              (func (export "main") (result i32)
                (local $i i32)
                loop
                  (local.set $i (i32.add (local.get $i) (i32.const 1)))
                  (br_if 0 (i32.lt_u (local.get $i) (i32.const 1000000)))
                end
                local.get $i))
        "#;
        let mut config = Config::new();
        config.rr(Some(RrConfig::Recording));
        let engine = Engine::new(&config)?;
        let mut store = Store::new_recording(&engine, ())?;
        let module = Module::new(&engine, wat)?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let main = instance.get_typed_func::<(), i32>(&mut store, "main")?;
        main.call(&mut store, ())?;
        let trace = store.finish_recording()?;

        let mut config = Config::new();
        config
            .rr(Some(RrConfig::Replaying))
            .guest_debug(true)
            .epoch_interruption(true);
        let engine = Engine::new(&config)?;
        let mut replay = rr::Replay::new(&engine, trace)?;
        replay.add_bytecode(wat.as_bytes())?;
        let mut debuggee = Debuggee::new_replay(replay);
        // Wait for the initial pause, then interrupt, as the debugger API's
        // `interrupt` does.
        debuggee.with_store(|_| ()).await?;
        debuggee.interrupt_pending().store(true, Ordering::SeqCst);
        engine.increment_epoch();
        assert!(matches!(debuggee.run().await?, DebugRunResult::EpochYield));
        let frames = debuggee
            .with_store(|mut store| store.debug_exit_frames().len())
            .await?;
        assert_eq!(frames, 1);
        assert!(matches!(debuggee.run().await?, DebugRunResult::ReplayEnd));
        assert!(matches!(debuggee.run().await?, DebugRunResult::Finished));
        debuggee.finish().await?;
        Ok(())
    }

    #[cfg(feature = "rr")]
    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(miri, ignore)]
    async fn replay_reverse_debugging() -> wasmtime::Result<()> {
        if !replay_supported() {
            return Ok(());
        }
        let wat = r#"
            (module
              (import "" "host" (func $host (result i32)))
              (func (export "main") (result i32)
                (local $i i32) (local $acc i32)
                loop
                  (local.set $acc (i32.add (local.get $acc) (call $host)))
                  (local.set $i (i32.add (local.get $i) (i32.const 1)))
                  (br_if 0 (i32.lt_u (local.get $i) (i32.const 4)))
                end
                local.get $acc))
        "#;
        let mut config = Config::new();
        config.rr(Some(RrConfig::Recording));
        let engine = Engine::new(&config)?;
        let mut store = Store::new_recording(&engine, ())?;
        let host = Func::wrap(&mut store, || 10);
        let module = Module::new(&engine, wat)?;
        let instance = Instance::new(&mut store, &module, &[host.into()])?;
        let main = instance.get_typed_func::<(), i32>(&mut store, "main")?;
        assert_eq!(main.call(&mut store, ())?, 40);
        let trace = store.finish_recording()?;

        let mut config = Config::new();
        config.rr(Some(RrConfig::Replaying)).guest_debug(true);
        let engine = Engine::new(&config)?;
        let mut replay = rr::Replay::new(&engine, trace)?;
        replay.add_bytecode(wat.as_bytes())?;
        let mut debuggee = Debuggee::new_replay(replay);
        assert!(debuggee.is_reversible());
        // The PC and `$acc` of the stopped frame.
        async fn state(debuggee: &mut Debuggee<()>) -> wasmtime::Result<(u32, i32)> {
            debuggee
                .with_store(|mut store| {
                    let frame = store.debug_exit_frames().remove(0);
                    let (_, pc) = frame.wasm_function_index_and_pc(&mut store)?.unwrap();
                    let acc = frame.local(&store, 1)?.unwrap_i32();
                    wasmtime::Result::<_>::Ok((pc.raw(), acc))
                })
                .await?
        }
        debuggee
            .with_store(|mut store| store.edit_breakpoints(|b| b.single_step(true)).unwrap())
            .await?;
        let mut forward = Vec::new();
        for _ in 0..30 {
            assert!(matches!(debuggee.run().await?, DebugRunResult::Breakpoint));
            forward.push(state(&mut debuggee).await?);
        }
        // Stepping backward retraces the forward steps.
        for expected in forward.iter().rev().skip(1) {
            assert!(matches!(
                debuggee.reverse_step().await?,
                DebugRunResult::Breakpoint
            ));
            assert_eq!(state(&mut debuggee).await?, *expected);
        }

        // Run to the end, hitting a breakpoint in every loop iteration, and
        // find each hit again backward.
        // A PC in the loop body: one that the forward steps visited twice.
        let pc = forward
            .iter()
            .map(|(pc, _)| *pc)
            .find(|pc| forward.iter().filter(|(p, _)| p == pc).count() > 1)
            .unwrap();
        debuggee
            .with_store(move |mut store| {
                let module = store.as_context().debug_all_modules()[0].clone();
                let pc = wasmtime::ModulePC::new(pc);
                store
                    .edit_breakpoints(|breakpoints| {
                        breakpoints.single_step(false)?;
                        breakpoints.add_breakpoint(&module, pc)
                    })
                    .unwrap();
            })
            .await?;
        let mut hits = 0;
        loop {
            match debuggee.run().await? {
                DebugRunResult::Breakpoint => hits += 1,
                DebugRunResult::ReplayEnd => break,
                e => panic!("unexpected event {e:?}"),
            }
        }
        // Breakpoints apply to the whole replay, so there are also hits from
        // before the breakpoint was set: one per loop iteration in all.
        let mut reverse_hits = 0;
        loop {
            match debuggee.reverse_continue().await? {
                DebugRunResult::Breakpoint => {
                    reverse_hits += 1;
                    assert_eq!(state(&mut debuggee).await?.0, pc);
                }
                DebugRunResult::ReplayBegin => break,
                e => panic!("unexpected event {e:?}"),
            }
        }
        assert_eq!((hits, reverse_hits), (4, 4));
        // Forward to the end again, and past it to completion.
        while !matches!(debuggee.run().await?, DebugRunResult::ReplayEnd) {}
        assert!(matches!(debuggee.run().await?, DebugRunResult::Finished));
        debuggee.finish().await?;

        // Live debuggees cannot run backward.
        let mut config = Config::new();
        config.guest_debug(true);
        let engine = Engine::new(&config)?;
        let mut live = Debuggee::new(Store::new(&engine, ()), |_| Box::pin(async { Ok(()) }));
        assert!(!live.is_reversible());
        assert!(live.reverse_step().await.is_err());
        live.finish().await?;
        Ok(())
    }

    #[tokio::test]
    #[cfg_attr(miri, ignore)]
    async fn basic_debugger() -> wasmtime::Result<()> {
        let _ = env_logger::try_init();

        let mut config = Config::new();
        config.guest_debug(true);
        let engine = Engine::new(&config)?;
        let module = Module::new(
            &engine,
            r#"
                (module
                  (func (export "main") (param i32 i32) (result i32)
                    local.get 0
                    local.get 1
                    i32.add))
            "#,
        )?;

        let mut store = Store::new(&engine, ());
        let instance = Instance::new_async(&mut store, &module, &[]).await?;
        let main = instance.get_func(&mut store, "main").unwrap();

        let mut debuggee = Debuggee::new(store, move |store| {
            Box::pin(async move {
                let mut results = [Val::I32(0)];
                store
                    .edit_breakpoints(|edit| edit.single_step(true))
                    .unwrap();
                main.call_async(&mut *store, &[Val::I32(1), Val::I32(2)], &mut results[..])
                    .await?;
                assert_eq!(results[0].unwrap_i32(), 3);
                main.call_async(&mut *store, &[Val::I32(3), Val::I32(4)], &mut results[..])
                    .await?;
                assert_eq!(results[0].unwrap_i32(), 7);
                Ok(())
            })
        });

        let event = debuggee.run().await?;
        assert!(matches!(event, DebugRunResult::Breakpoint));
        // At (before executing) first `local.get`.
        debuggee
            .with_store(|mut store| {
                let frame = store.debug_exit_frames().remove(0);
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .0
                        .as_u32(),
                    0
                );
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .1
                        .raw(),
                    36
                );
                assert_eq!(frame.num_locals(&mut store).unwrap(), 2);
                assert_eq!(frame.num_stacks(&mut store).unwrap(), 0);
                assert_eq!(frame.local(&store, 0).unwrap().unwrap_i32(), 1);
                assert_eq!(frame.local(&store, 1).unwrap().unwrap_i32(), 2);
                let frame = frame.parent(&mut store).unwrap();
                assert!(frame.is_none());
            })
            .await?;

        let event = debuggee.run().await?;
        // At second `local.get`.
        assert!(matches!(event, DebugRunResult::Breakpoint));
        debuggee
            .with_store(|mut store| {
                let frame = store.debug_exit_frames().remove(0);
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .0
                        .as_u32(),
                    0
                );
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .1
                        .raw(),
                    38
                );
                assert_eq!(frame.num_locals(&mut store).unwrap(), 2);
                assert_eq!(frame.num_stacks(&mut store).unwrap(), 1);
                assert_eq!(frame.local(&store, 0).unwrap().unwrap_i32(), 1);
                assert_eq!(frame.local(&store, 1).unwrap().unwrap_i32(), 2);
                assert_eq!(frame.stack(&store, 0).unwrap().unwrap_i32(), 1);
                let frame = frame.parent(&mut store).unwrap();
                assert!(frame.is_none());
            })
            .await?;

        let event = debuggee.run().await?;
        // At `i32.add`.
        assert!(matches!(event, DebugRunResult::Breakpoint));
        debuggee
            .with_store(|mut store| {
                let frame = store.debug_exit_frames().remove(0);
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .0
                        .as_u32(),
                    0
                );
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .1
                        .raw(),
                    40
                );
                assert_eq!(frame.num_locals(&mut store).unwrap(), 2);
                assert_eq!(frame.num_stacks(&mut store).unwrap(), 2);
                assert_eq!(frame.local(&store, 0).unwrap().unwrap_i32(), 1);
                assert_eq!(frame.local(&store, 1).unwrap().unwrap_i32(), 2);
                assert_eq!(frame.stack(&store, 0).unwrap().unwrap_i32(), 1);
                assert_eq!(frame.stack(&store, 1).unwrap().unwrap_i32(), 2);
                let frame = frame.parent(&mut store).unwrap();
                assert!(frame.is_none());
            })
            .await?;

        let event = debuggee.run().await?;
        // At return point.
        assert!(matches!(event, DebugRunResult::Breakpoint));
        debuggee
            .with_store(|mut store| {
                let frame = store.debug_exit_frames().remove(0);
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .0
                        .as_u32(),
                    0
                );
                assert_eq!(
                    frame
                        .wasm_function_index_and_pc(&mut store)
                        .unwrap()
                        .unwrap()
                        .1
                        .raw(),
                    41
                );
                assert_eq!(frame.num_locals(&mut store).unwrap(), 2);
                assert_eq!(frame.num_stacks(&mut store).unwrap(), 1);
                assert_eq!(frame.local(&store, 0).unwrap().unwrap_i32(), 1);
                assert_eq!(frame.local(&store, 1).unwrap().unwrap_i32(), 2);
                assert_eq!(frame.stack(&store, 0).unwrap().unwrap_i32(), 3);
                let frame = frame.parent(&mut store).unwrap();
                assert!(frame.is_none());
            })
            .await?;

        // Now disable breakpoints before continuing. Second call should proceed with no more events.
        debuggee
            .with_store(|mut store| {
                store
                    .edit_breakpoints(|edit| edit.single_step(false))
                    .unwrap();
            })
            .await?;

        let event = debuggee.run().await?;
        assert!(matches!(event, DebugRunResult::Finished));

        assert!(debuggee.is_complete());

        Ok(())
    }

    #[tokio::test]
    #[cfg_attr(miri, ignore)]
    async fn watchpoints() -> wasmtime::Result<()> {
        let _ = env_logger::try_init();

        let mut config = Config::new();
        config.guest_debug(true);
        let engine = Engine::new(&config)?;
        let module = Module::new(
            &engine,
            r#"
                (module
                  (memory (export "memory") 1)
                  (func (export "main")
                    (i32.store8 (i32.const 7) (i32.const 1))
                    (i32.store offset=6 (i32.const 0) (i32.const 0x11223344))
                    (i32.store8 (i32.const 12) (i32.const 2))
                    (memory.fill (i32.const 0) (i32.const 0xaa) (i32.const 16))))
            "#,
        )?;

        let mut store = Store::new(&engine, ());
        let instance = Instance::new_async(&mut store, &module, &[]).await?;
        let memory = instance.get_memory(&mut store, "memory").unwrap();
        let main = instance.get_typed_func::<(), ()>(&mut store, "main")?;

        // Watch bytes [8, 12): the first store is just below the
        // range, the second overlaps it partially, the third is just
        // above it, and the fill covers all of it.
        store.edit_breakpoints(|edit| edit.watch(memory, 8..12))?;

        let mut debuggee = Debuggee::new(store, move |store| {
            Box::pin(async move {
                main.call_async(&mut *store, ()).await?;
                Ok(())
            })
        });

        let event = debuggee.run().await?;
        let DebugRunResult::Watchpoint(hit) = event else {
            panic!("expected a watchpoint, got {event:?}");
        };
        assert_eq!(
            hit,
            WatchpointHit {
                memory,
                address: 6,
                len: 4,
                value: Some(0x11223344),
            }
        );
        // The event is raised before the write happens.
        debuggee
            .with_store(move |store| {
                assert_eq!(&memory.data(&store)[6..10], &[0, 1, 0, 0]);
            })
            .await?;

        let event = debuggee.run().await?;
        let DebugRunResult::Watchpoint(hit) = event else {
            panic!("expected a watchpoint, got {event:?}");
        };
        assert_eq!(
            hit,
            WatchpointHit {
                memory,
                address: 0,
                len: 16,
                value: None,
            }
        );
        debuggee
            .with_store(move |mut store| {
                // The previous write has now happened, but not the
                // fill.
                assert_eq!(&memory.data(&store)[6..10], &0x11223344_u32.to_le_bytes());
                assert_eq!(memory.data(&store)[12], 2);
                // Stop watching; the rest of execution runs freely.
                store
                    .edit_breakpoints(|edit| edit.unwatch(memory, 0..16))
                    .unwrap();
            })
            .await?;

        let event = debuggee.run().await?;
        assert!(matches!(event, DebugRunResult::Finished));
        debuggee
            .with_store(move |store| {
                assert_eq!(&memory.data(&store)[..16], &[0xaa; 16]);
            })
            .await?;

        Ok(())
    }

    #[tokio::test]
    #[cfg_attr(miri, ignore)]
    async fn early_finish() -> Result<()> {
        let _ = env_logger::try_init();

        let mut config = Config::new();
        config.guest_debug(true);
        let engine = Engine::new(&config)?;
        let module = Module::new(
            &engine,
            r#"
                (module
                  (func (export "main") (param i32 i32) (result i32)
                    local.get 0
                    local.get 1
                    i32.add))
            "#,
        )?;

        let mut store = Store::new(&engine, ());
        let instance = Instance::new_async(&mut store, &module, &[]).await?;
        let main = instance.get_func(&mut store, "main").unwrap();

        let mut debuggee = Debuggee::new(store, move |store| {
            Box::pin(async move {
                let mut results = [Val::I32(0)];
                store
                    .edit_breakpoints(|edit| edit.single_step(true))
                    .unwrap();
                main.call_async(&mut *store, &[Val::I32(1), Val::I32(2)], &mut results[..])
                    .await?;
                assert_eq!(results[0].unwrap_i32(), 3);
                Ok(())
            })
        });

        debuggee.finish().await?;
        assert!(debuggee.is_complete());

        Ok(())
    }

    #[tokio::test]
    #[cfg_attr(miri, ignore)]
    async fn drop_debuggee_and_store() -> Result<()> {
        let _ = env_logger::try_init();

        let mut config = Config::new();
        config.guest_debug(true);
        let engine = Engine::new(&config)?;
        let module = Module::new(
            &engine,
            r#"
                (module
                  (func (export "main") (param i32 i32) (result i32)
                    local.get 0
                    local.get 1
                    i32.add))
            "#,
        )?;

        let mut store = Store::new(&engine, ());
        let instance = Instance::new_async(&mut store, &module, &[]).await?;
        let main = instance.get_func(&mut store, "main").unwrap();

        let mut debuggee = Debuggee::new(store, move |store| {
            Box::pin(async move {
                let mut results = [Val::I32(0)];
                store
                    .edit_breakpoints(|edit| edit.single_step(true))
                    .unwrap();
                main.call_async(&mut *store, &[Val::I32(1), Val::I32(2)], &mut results[..])
                    .await?;
                assert_eq!(results[0].unwrap_i32(), 3);
                Ok(())
            })
        });

        // Step once, then drop everything at the end of this
        // function. Wasmtime's fiber cleanup should safely happen
        // without attempting to raise debug async handler calls with
        // missing async context.
        let _ = debuggee.run().await?;

        Ok(())
    }
}
