//! Execute instrumented cooperative-threading components and independently replay their traces.

use crate::generators::{self, CoopThreading, OpKind};
use wasmtime::component::{Component, Linker};
use wasmtime::{Engine, Result, Store, StoreContextMut, format_err};

mod validate;

/// An observation made by an intrinsic shim or a thread entry/exit hook.
#[derive(Debug, Clone, Copy)]
#[expect(missing_docs, reason = "self-describing variants")]
pub enum Event {
    /// A thread started with its actual thread handle and context.
    Start {
        thread: usize,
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
    /// An intrinsic returned. A `None` result represents the unit result of `resume-later`.
    After { handle: u32, result: Option<u32> },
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
    Finished,
}

struct Thread {
    status: ThreadStatus,
    handle: Option<u32>,
    // Set while this thread has a spawn in flight (between its `before` and
    // `after` hooks) so that we can associate thread handles after the call.
    spawning: Option<usize>,
}

struct Host {
    threads: Vec<Thread>,
    events: Vec<Event>,
}

impl Host {
    fn new(n_threads: usize) -> Self {
        Self {
            threads: (0..n_threads)
                .map(|_| Thread {
                    status: ThreadStatus::Unspawned,
                    handle: None,
                    spawning: None,
                })
                .collect(),
            events: Vec::new(),
        }
    }

    fn thread(&self, thread: usize) -> Result<&Thread> {
        self.threads
            .get(thread)
            .ok_or_else(|| format_err!("invalid logical thread {thread}"))
    }

    fn thread_mut(&mut self, thread: usize) -> Result<&mut Thread> {
        self.threads
            .get_mut(thread)
            .ok_or_else(|| format_err!("invalid logical thread {thread}"))
    }

    fn thread_id(&self, handle: u32) -> Result<usize> {
        self.threads
            .iter()
            .position(|t| t.status != ThreadStatus::Finished && t.handle == Some(handle))
            .ok_or_else(|| format_err!("unknown thread handle {handle}"))
    }

    fn start(&mut self, thread: usize, handle: u32, context: u32) -> Result<()> {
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
        match kind {
            OpKind::Spawn => {
                self.thread_mut(thread)?.spawning = Some(operand as usize);
            }
            OpKind::ResumeLater | OpKind::YieldThenResume | OpKind::SuspendThenResume => {
                let target = self.thread_id(operand)?;
                self.thread_mut(target)?.status = ThreadStatus::Ready;
            }
            OpKind::Yield
            | OpKind::Suspend
            | OpKind::YieldThenPromote
            | OpKind::SuspendThenPromote
            | OpKind::Index => {}
        }
        let status = match kind {
            OpKind::Suspend | OpKind::SuspendThenResume | OpKind::SuspendThenPromote => {
                ThreadStatus::Suspended
            }
            OpKind::Yield | OpKind::YieldThenResume | OpKind::YieldThenPromote => {
                ThreadStatus::Ready
            }
            OpKind::Spawn | OpKind::ResumeLater | OpKind::Index => ThreadStatus::Running,
        };
        let slot = self.thread_mut(thread)?;
        slot.status = status;
        Ok(())
    }

    fn after(&mut self, handle: u32, result: Option<u32>) -> Result<()> {
        self.events.push(Event::After { handle, result });
        let thread = self.thread_id(handle)?;
        let slot = self.thread_mut(thread)?;
        slot.status = ThreadStatus::Running;

        // A new thread was spawned, so associate its handle with the child thread's slot.
        if let Some(child) = slot.spawning.take() {
            let handle = result.ok_or_else(|| format_err!("spawn has no result"))?;
            let child = self.thread_mut(child)?;
            child.handle = Some(handle);
            child.status = ThreadStatus::NotStarted;
        }
        Ok(())
    }

    fn finish(&mut self, handle: u32) -> Result<()> {
        self.events.push(Event::Finish { handle });
        let thread = self.thread_id(handle)?;
        self.thread_mut(thread)?.status = ThreadStatus::Finished;
        Ok(())
    }
}

/// Run a generated component and independently validate its intrinsic observations.
///
/// Traps and validation failures are returned as errors alongside the recorded events.
pub fn run(mut config: generators::Config, program: CoopThreading) -> Result<Vec<Event>> {
    crate::init_fuzzing();

    config.module_config.component_model_async = true;
    config.module_config.component_model_threading = true;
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
        |mut store: StoreContextMut<'_, Host>, (handle, result): (u32, Option<u32>)| {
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

    let mut store = Store::new(&engine, Host::new(program.threads.len()));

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
