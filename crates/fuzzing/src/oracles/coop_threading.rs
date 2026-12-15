//! Execute instrumented cooperative-threading components and independently replay their traces.

use crate::generators::{self, CoopThreading, OpKind};
use wasmtime::component::{Accessor, Component, Linker};
use wasmtime::{Engine, Result, Store, StoreContextMut, format_err};

mod validate;

type LogicalThreadId = usize;
type LogicalFutureId = usize;

/// An observation made by an intrinsic shim or a thread entry/exit hook.
#[derive(Debug, Clone, Copy)]
#[expect(missing_docs, reason = "self-describing variants")]
pub enum Event {
    /// A thread started with its actual thread handle and context.
    Start {
        thread: LogicalThreadId,
        handle: u32,
        context: u32,
    },
    /// An intrinsic is about to execute. The operand is its first argument;
    /// context is the second argument in the case of `thread.new-indirect`.
    Before {
        handle: u32,
        kind: OpKind,
        operand: u32,
        context: u32,
    },
    /// An intrinsic returned. A `None` result represents the unit result of
    /// `resume-later`, `future.new` results pack the readable (low) and
    /// writable (high) end handles.
    After { handle: u32, result: Option<u64> },
    /// A pending asynchronous host call made by the thread `handle` completed.
    Resolved { handle: u32 },
    /// A thread's entry function returned.
    Finish { handle: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThreadStatus {
    Unspawned,
    NotStarted,
    Ready,
    Running,
    Suspended,
    // Awaiting the resolution of an asynchronous host call or a future
    // rendezvous. Blocked threads are not eligible targets: the engine may not
    // consider them runnable until it notices they were unblocked.
    Blocked,
    Finished,
}

struct Thread {
    status: ThreadStatus,
    handle: Option<u32>,
    // Set while this thread has a spawn in flight (between its `before` and
    // `after` hooks) so that we can associate thread handles after the call.
    spawning: Option<LogicalThreadId>,
    // Likewise for a future creation in flight
    creating_future: Option<LogicalFutureId>,
}

/// An asynchronous host call awaiting resolution.
struct PendingHostCall {
    handle: u32,
    // The operation count at which this call resolves.
    due: u64,
    resolved: bool,
    waker: Option<std::task::Waker>,
}

/// The host's view of one logical future.
#[derive(Default)]
struct FutureSlot {
    // The readable and writable end handles, present once created.
    ends: Option<(u32, u32)>,
    // The generator guarantees each end is requested exactly once.
    reader_claimed: bool,
    writer_claimed: bool,
}

struct Host {
    threads: Vec<Thread>,
    events: Vec<Event>,
    // The number of operations started, used as a clock for resolving
    // asynchronous host calls.
    ticks: u64,
    pending: Vec<PendingHostCall>,
    futures: Vec<FutureSlot>,
}

impl Host {
    fn new(n_threads: usize, n_futures: usize) -> Self {
        Self {
            threads: (0..n_threads)
                .map(|_| Thread {
                    status: ThreadStatus::Unspawned,
                    handle: None,
                    spawning: None,
                    creating_future: None,
                })
                .collect(),
            events: Vec::new(),
            ticks: 0,
            pending: Vec::new(),
            futures: (0..n_futures).map(|_| FutureSlot::default()).collect(),
        }
    }

    fn thread(&self, thread: LogicalThreadId) -> Result<&Thread> {
        self.threads
            .get(thread)
            .ok_or_else(|| format_err!("invalid logical thread {thread}"))
    }

    fn thread_mut(&mut self, thread: LogicalThreadId) -> Result<&mut Thread> {
        self.threads
            .get_mut(thread)
            .ok_or_else(|| format_err!("invalid logical thread {thread}"))
    }

    fn thread_id(&self, handle: u32) -> Result<LogicalThreadId> {
        self.threads
            .iter()
            .position(|t| t.status != ThreadStatus::Finished && t.handle == Some(handle))
            .ok_or_else(|| format_err!("unknown thread handle {handle}"))
    }

    fn start(&mut self, thread: LogicalThreadId, handle: u32, context: u32) -> Result<()> {
        self.events.push(Event::Start {
            thread,
            handle,
            context,
        });
        let slot = self.thread_mut(thread)?;
        slot.status = ThreadStatus::Running;
        slot.handle = Some(handle);
        Ok(())
    }

    /// Select a target thread based on the selector and promotion flag.
    fn select(&self, handle: u32, selector: u32, promote: bool) -> Result<u32> {
        let thread = self.thread_id(handle)?;
        let candidates = self.threads.iter().enumerate().filter(|(id, t)| {
            *id != thread
                && if promote {
                    t.status == ThreadStatus::Ready
                } else {
                    matches!(t.status, ThreadStatus::NotStarted | ThreadStatus::Suspended)
                }
        });
        let count = candidates.clone().count();
        if count == 0 {
            return Ok(0);
        }
        let target = candidates
            .map(|(id, _)| id)
            .nth(selector as usize % count)
            .expect("counted an eligible target");
        self.thread(target)?
            .handle
            .ok_or_else(|| format_err!("target has no thread handle"))
    }

    fn done(&self) -> bool {
        self.threads
            .iter()
            .skip(1)
            .all(|t| t.status == ThreadStatus::Finished)
    }

    fn before(&mut self, handle: u32, kind: u32, operand: u32, context: u32) -> Result<()> {
        let kind =
            OpKind::from_u32(kind).ok_or_else(|| format_err!("unknown intrinsic kind {kind}"))?;
        self.events.push(Event::Before {
            handle,
            kind,
            operand,
            context,
        });
        let thread = self.thread_id(handle)?;
        // Advance the operation clock and resolve any asynchronous host calls
        // that have come due. The root thread never blocks, so its drain loop
        // keeps the clock moving and every pending call eventually resolves.
        self.ticks += 1;
        for index in 0..self.pending.len() {
            let pending = &mut self.pending[index];
            if !pending.resolved && pending.due < self.ticks {
                pending.resolved = true;
                let resolved = pending.handle;
                if let Some(waker) = pending.waker.take() {
                    waker.wake();
                }
                self.events.push(Event::Resolved { handle: resolved });
            }
        }
        match kind {
            OpKind::Spawn => {
                self.thread_mut(thread)?.spawning = Some(operand as usize);
            }
            OpKind::FutureNew => {
                self.thread_mut(thread)?.creating_future = Some(operand as usize);
            }
            OpKind::ResumeLater | OpKind::YieldThenResume | OpKind::SuspendThenResume => {
                let target = self.thread_id(operand)?;
                self.thread_mut(target)?.status = ThreadStatus::Ready;
            }
            OpKind::FutureRead | OpKind::FutureWrite => {}
            OpKind::Yield
            | OpKind::Suspend
            | OpKind::YieldThenPromote
            | OpKind::SuspendThenPromote
            | OpKind::Index
            | OpKind::HostCall => {}
        }
        let status = match kind {
            OpKind::Suspend | OpKind::SuspendThenResume | OpKind::SuspendThenPromote => {
                ThreadStatus::Suspended
            }
            OpKind::Yield | OpKind::YieldThenResume | OpKind::YieldThenPromote => {
                ThreadStatus::Ready
            }
            OpKind::HostCall | OpKind::FutureRead | OpKind::FutureWrite => ThreadStatus::Blocked,
            OpKind::Spawn | OpKind::ResumeLater | OpKind::Index | OpKind::FutureNew => {
                ThreadStatus::Running
            }
        };
        let slot = self.thread_mut(thread)?;
        slot.status = status;
        Ok(())
    }

    fn after(&mut self, handle: u32, result: Option<u64>) -> Result<()> {
        self.events.push(Event::After { handle, result });
        let thread = self.thread_id(handle)?;
        let slot = self.thread_mut(thread)?;
        slot.status = ThreadStatus::Running;

        // A new thread was spawned, so associate its handle with the child thread's slot.
        if let Some(child) = slot.spawning.take() {
            let handle = result.ok_or_else(|| format_err!("spawn has no result"))?;
            let child = self.thread_mut(child)?;
            child.handle = Some(handle as u32);
            child.status = ThreadStatus::NotStarted;
        }
        // A future was created, so record its end handles.
        if let Some(future) = self.thread_mut(thread)?.creating_future.take() {
            let packed = result.ok_or_else(|| format_err!("future.new has no result"))?;
            let slot = self
                .futures
                .get_mut(future)
                .ok_or_else(|| format_err!("invalid logical future {future}"))?;
            if slot.ends.is_some() {
                return Err(format_err!("logical future {future} created twice"));
            }
            slot.ends = Some((packed as u32, (packed >> 32) as u32));
        }
        Ok(())
    }

    fn finish(&mut self, handle: u32) -> Result<()> {
        self.events.push(Event::Finish { handle });
        let thread = self.thread_id(handle)?;
        self.thread_mut(thread)?.status = ThreadStatus::Finished;
        Ok(())
    }

    /// Register an asynchronous host call by the thread `handle`, resolved
    /// `delay` operations from now. Returns a key for use with `poll_block`.
    fn block(&mut self, handle: u32, delay: u32) -> usize {
        self.pending.push(PendingHostCall {
            handle,
            due: self.ticks + u64::from(delay),
            resolved: false,
            waker: None,
        });
        self.pending.len() - 1
    }

    /// Check whether the asynchronous host call `key` has resolved, parking
    /// the waker if not.
    fn poll_block(&mut self, key: usize, waker: &std::task::Waker) -> bool {
        let pending = &mut self.pending[key];
        if !pending.resolved {
            pending.waker = Some(waker.clone());
        }
        pending.resolved
    }

    fn future_end(&mut self, future: u32, write: bool) -> Result<u32> {
        let slot = self
            .futures
            .get_mut(future as usize)
            .ok_or_else(|| format_err!("invalid logical future {future}"))?;
        let (reader, writer) = slot
            .ends
            .ok_or_else(|| format_err!("future {future} requested before its creation"))?;
        let claimed = if write {
            &mut slot.writer_claimed
        } else {
            &mut slot.reader_claimed
        };
        if *claimed {
            return Err(format_err!("end of future {future} requested twice"));
        }
        *claimed = true;
        Ok(if write { writer } else { reader })
    }
}

/// Run a generated component and independently validate its intrinsic observations.
///
/// Traps and validation failures are returned as errors alongside the recorded events.
pub fn run(mut config: generators::Config, program: CoopThreading) -> Result<Vec<Event>> {
    crate::init_fuzzing();

    config.module_config.component_model_async = true;
    config.module_config.component_model_threading = true;
    config.module_config.component_model_more_async_builtins = true;
    config.module_config.config.bulk_memory_enabled = true;
    config.module_config.config.reference_types_enabled = true;
    // Programs run to completion without interruption
    config.wasmtime.consume_fuel = false;
    config.wasmtime.epoch_interruption = false;
    if config.wasmtime.compiler_strategy == generators::CompilerStrategy::Winch {
        config.wasmtime.compiler_strategy = generators::CompilerStrategy::CraneliftNative;
    }
    // Arbitrary pooling configs would reject programs with many threads
    config.wasmtime.strategy = generators::InstanceAllocationStrategy::OnDemand;

    let engine = Engine::new(&config.to_wasmtime())?;
    let wasm = program.wasm();
    crate::oracles::log_wasm(&wasm);

    let component = Component::new(&engine, wasm)?;
    let mut linker = Linker::<Host>::new(&engine);
    linker.root().func_wrap(
        "start",
        |mut store: StoreContextMut<'_, Host>, (thread, handle, context): (u32, u32, u32)| {
            store.data_mut().start(thread as usize, handle, context)
        },
    )?;
    linker.root().func_wrap(
        "finish",
        |mut store: StoreContextMut<'_, Host>, (handle,): (u32,)| store.data_mut().finish(handle),
    )?;
    linker.root().func_wrap(
        "before",
        |mut store: StoreContextMut<'_, Host>,
         (handle, kind, operand, context): (u32, u32, u32, u32)| {
            store.data_mut().before(handle, kind, operand, context)
        },
    )?;
    linker.root().func_wrap(
        "after",
        |mut store: StoreContextMut<'_, Host>, (handle, result): (u32, Option<u64>)| {
            store.data_mut().after(handle, result)
        },
    )?;
    linker.root().func_wrap(
        "select",
        |store: StoreContextMut<'_, Host>, (handle, selector, promote): (u32, u32, bool)| {
            Ok((store.data().select(handle, selector, promote)?,))
        },
    )?;
    linker
        .root()
        .func_wrap("done", |store: StoreContextMut<'_, Host>, (): ()| {
            Ok((store.data().done(),))
        })?;
    linker.root().func_wrap_concurrent(
        "block",
        |accessor: &Accessor<Host>, (caller, tag): (u32, u32)| {
            Box::pin(async move {
                let key = accessor.with(|mut access| access.get().block(caller, tag));
                std::future::poll_fn(|cx| {
                    accessor.with(|mut access| {
                        if access.get().poll_block(key, cx.waker()) {
                            std::task::Poll::Ready(())
                        } else {
                            std::task::Poll::Pending
                        }
                    })
                })
                .await;
                Ok((tag,))
            })
        },
    )?;
    linker.root().func_wrap(
        "claim-future-end",
        |mut store: StoreContextMut<'_, Host>, (future, write): (u32, bool)| {
            Ok((store.data_mut().future_end(future, write)?,))
        },
    )?;

    let mut store = Store::new(
        &engine,
        Host::new(program.threads.len(), program.n_futures()),
    );
    // Leave some headroom in addition to the maximum threads.
    store.set_max_fibers(u32::try_from(program.threads.len()).unwrap() + 8);

    let instance = crate::block_on(linker.instantiate_async(&mut store, &component))?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    let result = crate::block_on(run.call_async(&mut store, ()));

    let events = store.into_data().events;
    if let Err(error) = result {
        return Err(error.context(format!("cooperative threading trace:\n{events:#?}")));
    }
    log::debug!("cooperative threading trace:\n{events:#?}");

    validate::validate(program.threads.len(), &events).map_err(|error| {
        error.context(format!("invalid cooperative threading trace:\n{events:#?}"))
    })?;

    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::test_n_times;

    #[test]
    fn smoke_test() {
        test_n_times(50, |config: generators::Config, u| {
            run(config, u.arbitrary()?).unwrap();
            Ok(())
        });
    }
}
