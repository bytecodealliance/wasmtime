//! Replay actual intrinsic observations without reproducing workload selection or drain policy.

use super::{Event, Execution, Outcome};
use crate::generators::OpKind;
use wasmtime::{Result, ensure, format_err};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThreadState {
    Unspawned,
    Suspended,
    Ready,
    Running,
    Finished,
}

#[derive(Clone, Copy)]
struct Call {
    kind: OpKind,
    operand: u32,
    context: u32,
}

#[derive(Clone, Copy)]
struct Thread {
    state: ThreadState,
    handle: Option<u32>,
    // The context this thread must be started with: recorded from its spawn,
    // then checked against the context observed at its start.
    expected_context: u32,
    started: bool,
    pending: Option<Call>,
}

/// Replay state for cooperative-threading execution validation.
struct Replay {
    threads: Vec<Thread>,
    running: Option<usize>,
    /// The next thread that is expected to run, if any.
    next: Option<usize>,
}

pub(super) fn validate(n_threads: usize, execution: &Execution) -> Result<()> {
    ensure!(n_threads > 0, "program has no root thread");
    let mut replay = Replay {
        threads: vec![
            Thread {
                state: ThreadState::Unspawned,
                handle: None,
                expected_context: 0,
                started: false,
                pending: None,
            };
            n_threads
        ],
        running: None,
        next: Some(0),
    };
    replay.threads[0].state = ThreadState::Ready;
    for (index, event) in execution.events.iter().enumerate() {
        replay
            .event(*event)
            .map_err(|error| error.context(format!("event {index}: {event:?}")))?;
    }
    if execution.outcome == Outcome::Completed {
        ensure!(
            replay
                .threads
                .iter()
                .all(|t| t.state == ThreadState::Finished),
            "execution completed with unfinished threads"
        );
    }
    Ok(())
}

impl Replay {
    fn event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Start {
                thread,
                handle,
                context,
            } => self.start(thread, handle, context),
            Event::Before {
                handle,
                kind,
                operand,
                context,
            } => self.before(handle, kind, operand, context),
            Event::After { handle, result } => self.after(handle, result),
            Event::Finish { handle } => self.finish(handle),
        }
    }

    fn thread_id(&self, handle: u32) -> Result<usize> {
        self.threads
            .iter()
            .position(|t| t.state != ThreadState::Finished && t.handle == Some(handle))
            .ok_or_else(|| format_err!("unknown thread handle {handle}"))
    }

    fn executing(&self, thread: usize) -> Result<()> {
        let slot = &self.threads[thread];
        ensure!(
            self.running == Some(thread) && slot.state == ThreadState::Running && slot.started,
            "thread is not executing"
        );
        ensure!(slot.pending.is_none(), "operation already pending");
        Ok(())
    }

    fn enter(&mut self, thread: usize) -> Result<()> {
        if let Some(required) = self.next {
            ensure!(
                thread == required,
                "expected an immediate switch to {required}"
            );
        }
        // If there is a currently running thread, 
        // it must yield or finish before another thread can enter.
        if let Some(running) = self.running {
            ensure!(
                thread == running,
                "thread {running} did not yield or finish"
            );
        }
        
        self.next = None;
        self.running = Some(thread);
        self.threads[thread].state = ThreadState::Running;
        Ok(())
    }

    fn set_handle(&mut self, thread: usize, handle: u32) -> Result<()> {
        ensure!(handle != 0, "null thread handle");
        ensure!(
            self.threads.iter().enumerate().all(|(id, t)| {
                id == thread || t.state == ThreadState::Finished || t.handle != Some(handle)
            }),
            "duplicate live thread handle {handle}"
        );

        self.threads[thread].handle = Some(handle);
        Ok(())
    }

    fn start(&mut self, thread: usize, handle: u32, context: u32) -> Result<()> {
        let slot = self
            .threads
            .get(thread)
            .ok_or_else(|| format_err!("invalid logical thread {thread}"))?;

        ensure!(!slot.started, "thread started twice");
        ensure!(
            slot.state == ThreadState::Ready,
            "thread started without being resumed"
        );
        ensure!(
            slot.expected_context == context,
            "thread started with the wrong context"
        );

        if thread == 0 {
            self.set_handle(thread, handle)?;
        } else {
            ensure!(
                slot.handle == Some(handle),
                "thread started with the wrong handle"
            );
        }
        self.enter(thread)?;
        self.threads[thread].started = true;
        Ok(())
    }

    fn finish(&mut self, handle: u32) -> Result<()> {
        let thread = self.thread_id(handle)?;
        self.executing(thread)?;
        self.threads[thread].state = ThreadState::Finished;
        self.running = None;
        Ok(())
    }

    fn target(&self, thread: usize, kind: OpKind, operand: u32) -> Result<Option<usize>> {
        match kind {
            OpKind::ResumeLater | OpKind::YieldThenResume | OpKind::SuspendThenResume => {
                let target = self.thread_id(operand)?;
                ensure!(
                    target != thread && self.threads[target].state == ThreadState::Suspended,
                    "target is not suspended"
                );
                Ok(Some(target))
            }
            OpKind::YieldThenPromote | OpKind::SuspendThenPromote => {
                let target = self.thread_id(operand)?;
                // Promotion falls back to yield/suspend if the target is not ready.
                Ok((self.threads[target].state == ThreadState::Ready).then_some(target))
            }
            OpKind::Spawn | OpKind::Yield | OpKind::Suspend | OpKind::Index => Ok(None),
        }
    }

    fn before(&mut self, handle: u32, kind: OpKind, operand: u32, context: u32) -> Result<()> {
        let thread = self.thread_id(handle)?;
        self.executing(thread)?;
        let target = self.target(thread, kind, operand)?;
        self.threads[thread].pending = Some(Call {
            kind,
            operand,
            context,
        });
        match kind {
            OpKind::Spawn => {
                ensure!(
                    self.threads
                        .get(operand as usize)
                        .is_some_and(|t| t.state == ThreadState::Unspawned),
                    "spawned an invalid or already-created thread"
                );
            }
            OpKind::ResumeLater | OpKind::YieldThenResume | OpKind::SuspendThenResume => {
                let target = target.expect("validated resume target");
                self.threads[target].state = ThreadState::Ready;
            }
            OpKind::Yield
            | OpKind::Suspend
            | OpKind::YieldThenPromote
            | OpKind::SuspendThenPromote
            | OpKind::Index => {}
        }
        // The state the caller parks in if this intrinsic relinquishes control,
        // or `None` if it returns without giving up control.
        let relinquished = match kind {
            OpKind::Suspend | OpKind::SuspendThenResume | OpKind::SuspendThenPromote => {
                Some(ThreadState::Suspended)
            }
            OpKind::Yield | OpKind::YieldThenResume | OpKind::YieldThenPromote => {
                Some(ThreadState::Ready)
            }
            OpKind::Spawn | OpKind::ResumeLater | OpKind::Index => None,
        };
        if let Some(state) = relinquished {
            self.threads[thread].state = state;
            self.running = None;
            self.next = target;
        }
        Ok(())
    }

    fn after(&mut self, handle: u32, result: Option<u32>) -> Result<()> {
        let thread = self.thread_id(handle)?;
        let slot = &self.threads[thread];
        let call = slot
            .pending
            .ok_or_else(|| format_err!("return without a pending operation"))?;
        ensure!(
            matches!(slot.state, ThreadState::Running | ThreadState::Ready),
            "thread returned without being resumed"
        );
        
        self.enter(thread)?;
        match call.kind {
            OpKind::Spawn => {
                let child = call.operand as usize;
                let handle = result.ok_or_else(|| format_err!("spawn has no result"))?;
                self.set_handle(child, handle)?;
                self.threads[child].state = ThreadState::Suspended;
                self.threads[child].expected_context = call.context;
            }
            OpKind::ResumeLater => ensure!(result.is_none(), "resume-later returned a value"),
            OpKind::Index => ensure!(
                result == Some(handle),
                "thread.index returned the wrong handle"
            ),
            OpKind::Yield
            | OpKind::Suspend
            | OpKind::YieldThenResume
            | OpKind::SuspendThenResume
            | OpKind::YieldThenPromote
            | OpKind::SuspendThenPromote => {
                ensure!(result == Some(0), "nonzero threading intrinsic result");
            }
        }
        self.threads[thread].pending = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(thread: usize, handle: u32, context: u32) -> Event {
        Event::Start {
            thread,
            handle,
            context,
        }
    }

    fn before(handle: u32, kind: OpKind, operand: u32, context: u32) -> Event {
        Event::Before {
            handle,
            kind,
            operand,
            context,
        }
    }

    fn after(handle: u32, result: Option<u32>) -> Event {
        Event::After { handle, result }
    }

    fn finish(handle: u32) -> Event {
        Event::Finish { handle }
    }

    fn check(events: &[Event], outcome: Outcome) -> Result<()> {
        validate(
            2,
            &Execution {
                events: events.to_vec(),
                outcome,
            },
        )
    }

    fn check_error(events: &[Event], message: &str) {
        let error = check(events, Outcome::FuelCutoff).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }

    #[test]
    fn accepts_a_complete_trace_and_its_cutoff_prefixes() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::YieldThenResume, 2, 0),
            start(1, 2, 1),
            before(2, OpKind::Yield, 0, 0),
            after(1, Some(0)),
            before(1, OpKind::Yield, 0, 0),
            after(2, Some(0)),
            finish(2),
            after(1, Some(0)),
            finish(1),
        ];
        check(&events, Outcome::Completed).unwrap();
        // A fuel cutoff may interrupt the trace anywhere, but a completed
        // execution must finish every thread.
        for end in 0..events.len() {
            check(&events[..end], Outcome::FuelCutoff).unwrap();
            assert!(check(&events[..end], Outcome::Completed).is_err());
        }
    }

    #[test]
    fn accepts_either_ready_thread_after_a_yield() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::YieldThenResume, 2, 0),
            start(1, 2, 1),
            before(2, OpKind::Yield, 0, 0),
            // The worker may be rescheduled immediately instead of the root.
            after(2, Some(0)),
            finish(2),
            after(1, Some(0)),
            finish(1),
        ];
        check(&events, Outcome::Completed).unwrap();
    }

    #[test]
    fn rejects_a_start_while_another_thread_is_running() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::ResumeLater, 2, 0),
            after(1, None),
            // The root never yielded.
            start(1, 2, 1),
        ];
        check_error(&events, "did not yield");
    }

    #[test]
    fn resuming_requires_an_immediate_switch() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::YieldThenResume, 2, 0),
            // The resumed worker must run before the root returns.
            after(1, Some(0)),
        ];
        check_error(&events, "immediate switch");
    }

    #[test]
    fn promotion_requires_an_immediate_switch() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::ResumeLater, 2, 0),
            after(1, None),
            before(1, OpKind::YieldThenPromote, 2, 0),
            // The promoted worker must run before the root returns.
            after(1, Some(0)),
        ];
        check_error(&events, "immediate switch");
    }

    #[test]
    fn suspension_requires_a_resume() {
        let events = [
            start(0, 1, 0),
            before(1, OpKind::Suspend, 0, 0),
            // Nothing resumed the root.
            after(1, Some(0)),
        ];
        check_error(&events, "without being resumed");
    }
}
