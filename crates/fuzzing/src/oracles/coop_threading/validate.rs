//! Replay actual intrinsic observations without reproducing workload selection or drain policy.

use super::{Event, LogicalFutureId, LogicalThreadId};
use crate::generators::OpKind;
use wasmtime::{Result, ensure, format_err};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThreadState {
    Unspawned,
    Suspended,
    Ready,
    Running,
    // Awaiting the resolution of an asynchronous host call or a future
    // rendezvous.
    Blocked,
    Finished,
}

#[derive(Clone, Copy)]
struct Call {
    kind: OpKind,
    operand: u32,
    context: u32,
}

/// The validator's view of one logical future.
#[derive(Clone, Copy)]
struct Future {
    reader: u32,
    writer: u32,
    // Whether each once-only end has been used.
    read: bool,
    written: bool,
    // The thread blocked on each end's rendezvous, if any.
    read_blocked: Option<LogicalThreadId>,
    write_blocked: Option<LogicalThreadId>,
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
    futures: Vec<Option<Future>>,
    running: Option<LogicalThreadId>,
    /// The next thread that is expected to run, if any.
    next: Option<LogicalThreadId>,
}

pub(super) fn validate(n_threads: usize, events: &[Event]) -> Result<()> {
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
        futures: Vec::new(),
        running: None,
        next: Some(0),
    };
    replay.threads[0].state = ThreadState::Ready;
    for (index, event) in events.iter().enumerate() {
        replay
            .event(*event)
            .map_err(|error| error.context(format!("event {index}: {event:?}")))?;
    }
    ensure!(
        replay
            .threads
            .iter()
            .all(|t| t.state == ThreadState::Finished),
        "execution completed with unfinished threads"
    );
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
            Event::Resolved { handle } => self.resolved(handle),
            Event::Finish { handle } => self.finish(handle),
        }
    }

    fn thread_id(&self, handle: u32) -> Result<LogicalThreadId> {
        self.threads
            .iter()
            .position(|t| t.state != ThreadState::Finished && t.handle == Some(handle))
            .ok_or_else(|| format_err!("unknown thread handle {handle}"))
    }

    fn executing(&self, thread: LogicalThreadId) -> Result<()> {
        let slot = &self.threads[thread];
        ensure!(
            self.running == Some(thread) && slot.state == ThreadState::Running && slot.started,
            "thread is not executing"
        );
        ensure!(slot.pending.is_none(), "operation already pending");
        Ok(())
    }

    fn enter(&mut self, thread: LogicalThreadId) -> Result<()> {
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

    fn set_handle(&mut self, thread: LogicalThreadId, handle: u32) -> Result<()> {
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

    fn start(&mut self, thread: LogicalThreadId, handle: u32, context: u32) -> Result<()> {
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

    /// The host resolved the asynchronous host call blocking a thread,
    /// allowing it to run again.
    fn resolved(&mut self, handle: u32) -> Result<()> {
        let thread = self.thread_id(handle)?;
        let slot = &self.threads[thread];
        ensure!(
            slot.state == ThreadState::Blocked
                && slot
                    .pending
                    .is_some_and(|call| call.kind == OpKind::HostCall),
            "resolved a thread that is not blocked on a host call"
        );
        self.threads[thread].state = ThreadState::Ready;
        Ok(())
    }

    /// The thread finishing a `future.new` call created the logical future
    /// `future` with the packed pair of end handles.
    fn created(&mut self, future: LogicalFutureId, reader: u32, writer: u32) -> Result<()> {
        ensure!(
            reader != 0 && writer != 0 && reader != writer,
            "invalid future end handles"
        );
        ensure!(
            self.futures.iter().flatten().all(|f| {
                reader != f.reader && reader != f.writer && writer != f.reader && writer != f.writer
            }),
            "duplicate future end handle"
        );
        if self.futures.len() <= future {
            self.futures.resize(future + 1, None);
        }
        ensure!(self.futures[future].is_none(), "future created twice");
        self.futures[future] = Some(Future {
            reader,
            writer,
            read: false,
            written: false,
            read_blocked: None,
            write_blocked: None,
        });
        Ok(())
    }

    /// Find the future with the given end handle.
    fn future_mut(&mut self, end: u32, write: bool) -> Result<&mut Future> {
        self.futures
            .iter_mut()
            .flatten()
            .find(|f| {
                if write {
                    f.writer == end
                } else {
                    f.reader == end
                }
            })
            .ok_or_else(|| format_err!("unknown future end handle {end}"))
    }

    fn target(
        &self,
        thread: LogicalThreadId,
        kind: OpKind,
        operand: u32,
    ) -> Result<Option<LogicalThreadId>> {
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
            OpKind::Spawn
            | OpKind::Yield
            | OpKind::Suspend
            | OpKind::Index
            | OpKind::HostCall
            | OpKind::FutureNew
            | OpKind::FutureRead
            | OpKind::FutureWrite => Ok(None),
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
        // Future reads and writes rendezvous: the first side to arrive blocks,
        // and the second side completes both without relinquishing control.
        let mut future_blocks = false;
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
            OpKind::FutureRead | OpKind::FutureWrite => {
                let write = kind == OpKind::FutureWrite;
                let future = self.future_mut(operand, write)?;
                let used = if write {
                    &mut future.written
                } else {
                    &mut future.read
                };
                ensure!(!*used, "future end used twice");
                *used = true;
                let counterpart = if write {
                    future.read_blocked.take()
                } else {
                    future.write_blocked.take()
                };
                if let Some(other) = counterpart {
                    // The other side was blocked on this rendezvous; it may
                    // run again while this side continues undisturbed.
                    self.threads[other].state = ThreadState::Ready;
                } else {
                    let future = self.future_mut(operand, write)?;
                    *if write {
                        &mut future.write_blocked
                    } else {
                        &mut future.read_blocked
                    } = Some(thread);
                    future_blocks = true;
                }
            }
            OpKind::Yield
            | OpKind::Suspend
            | OpKind::YieldThenPromote
            | OpKind::SuspendThenPromote
            | OpKind::Index
            | OpKind::HostCall
            | OpKind::FutureNew => {}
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
            OpKind::HostCall => Some(ThreadState::Blocked),
            OpKind::FutureRead | OpKind::FutureWrite => {
                future_blocks.then_some(ThreadState::Blocked)
            }
            OpKind::Spawn | OpKind::ResumeLater | OpKind::Index | OpKind::FutureNew => None,
        };
        if let Some(state) = relinquished {
            self.threads[thread].state = state;
            self.running = None;
            self.next = target;
        }
        Ok(())
    }

    fn after(&mut self, handle: u32, result: Option<u64>) -> Result<()> {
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
                let handle = u32::try_from(handle)
                    .map_err(|_| format_err!("spawn returned an oversized handle"))?;
                self.set_handle(child, handle)?;
                self.threads[child].state = ThreadState::Suspended;
                self.threads[child].expected_context = call.context;
            }
            OpKind::FutureNew => {
                let packed = result.ok_or_else(|| format_err!("future.new has no result"))?;
                self.created(call.operand as usize, packed as u32, (packed >> 32) as u32)?;
            }
            OpKind::ResumeLater => ensure!(result.is_none(), "resume-later returned a value"),
            OpKind::Index => ensure!(
                result == Some(u64::from(handle)),
                "thread.index returned the wrong handle"
            ),
            OpKind::HostCall => ensure!(
                result == Some(u64::from(call.operand)),
                "host call returned the wrong tag"
            ),
            OpKind::FutureRead | OpKind::FutureWrite => {
                // 0 encodes COMPLETED in the canonical ABI.
                ensure!(result == Some(0), "future transfer did not complete");
            }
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

    fn start(thread: LogicalThreadId, handle: u32, context: u32) -> Event {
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

    fn after(handle: u32, result: Option<u64>) -> Event {
        Event::After { handle, result }
    }

    fn finish(handle: u32) -> Event {
        Event::Finish { handle }
    }

    fn resolved(handle: u32) -> Event {
        Event::Resolved { handle }
    }

    fn check(events: &[Event]) -> Result<()> {
        validate(2, events)
    }

    fn check_error(events: &[Event], message: &str) {
        let error = check(events).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{error:#}");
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
        check(&events).unwrap();
    }

    #[test]
    fn host_calls() {
        // The root blocks on a host call with tag 3 until the host resolves
        // it, then returns the tag.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::HostCall, 3, 0),
            resolved(1),
            after(1, Some(3)),
            finish(1),
        ];
        validate(1, &events).unwrap();

        // The call may not return before it is resolved.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::HostCall, 3, 0),
            after(1, Some(3)),
        ];
        check_error(&events, "without being resumed");

        // The call must return the tag it was given.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::HostCall, 3, 0),
            resolved(1),
            after(1, Some(4)),
        ];
        check_error(&events, "wrong tag");
    }

    #[test]
    fn guest_futures() {
        // The root creates future 0 with ends 10 and 11 and spawns a worker,
        // which blocks reading the future until the root's write.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::FutureNew, 0, 0),
            after(1, Some((11 << 32) | 10)),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::YieldThenResume, 2, 0),
            start(1, 2, 1),
            before(2, OpKind::FutureRead, 10, 0),
            after(1, Some(0)),
            // The write completes both sides: the worker becomes ready while
            // the root keeps running.
            before(1, OpKind::FutureWrite, 11, 0),
            after(1, Some(0)),
            before(1, OpKind::Yield, 0, 0),
            after(2, Some(0)),
            finish(2),
            after(1, Some(0)),
            finish(1),
        ];
        check(&events).unwrap();

        // A read may not return before the future is written.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::FutureNew, 0, 0),
            after(1, Some((11 << 32) | 10)),
            before(1, OpKind::FutureRead, 10, 0),
            after(1, Some(0)),
        ];
        check_error(&events, "without being resumed");

        // Each future end may be used at most once.
        let events = [
            start(0, 1, 0),
            before(1, OpKind::FutureNew, 0, 0),
            after(1, Some((11 << 32) | 10)),
            before(1, OpKind::Spawn, 1, 1),
            after(1, Some(2)),
            before(1, OpKind::YieldThenResume, 2, 0),
            start(1, 2, 1),
            before(2, OpKind::FutureRead, 10, 0),
            after(1, Some(0)),
            before(1, OpKind::FutureRead, 10, 0),
        ];
        check_error(&events, "used twice");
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
