//! Stopping the running activation, at a debug event or to yield to the async
//! executor.
//!
//! Compiled code reaches these points through builtins, which ask the running
//! activation to stop (see `activation::request_stop`) and note why in the
//! store. The builtin's trampoline then yields to the replay loop.

use super::super::*;
use super::activation::request_stop;
use core::sync::atomic::{AtomicBool, Ordering};

/// Why the running activation stops.
pub(in super::super) enum Stop {
    #[cfg(feature = "debug")]
    Breakpoint,
    #[cfg(feature = "debug")]
    Watchpoint(crate::WatchpointHit),
    /// Guest code is about to raise an error.
    #[cfg(feature = "debug")]
    Raise(RaiseEvent),
    Interrupt,
    /// The count of debug events reached its target.
    #[cfg(feature = "debug")]
    EventTarget,
    /// To let the replay loop yield to the async executor, as an ordinary async
    /// call would.
    Yield,
}

/// The kind of debug event that raising an error is.
#[cfg(feature = "debug")]
#[derive(Clone, Copy, Debug)]
pub(in super::super) enum RaiseEvent {
    /// A host call's error, other than the below.
    HostcallError,
    /// A trap.
    Trap(crate::Trap),
    /// A thrown exception, which is pending in the store.
    Exception,
}

#[cfg(feature = "debug")]
impl RaiseEvent {
    /// The kind of debug event that raising `err` in `store` is: the event
    /// that a debug handler sees outside of replay (see
    /// `CallThreadState::unwind`).
    fn new(store: &StoreOpaque, err: &Error) -> Self {
        if let Some(trap) = err.downcast_ref() {
            Self::Trap(*trap)
        } else if err.is::<crate::ThrownException>() && store.has_pending_exception() {
            Self::Exception
        } else {
            Self::HostcallError
        }
    }
}

/// Set by the embedder to interrupt replay at the next epoch check.
pub(in super::super) type InterruptFlag = Option<Arc<AtomicBool>>;

impl StoreOpaque {
    /// Stops the running replay activation, if any. Returns whether there is
    /// one.
    pub(super) fn rr_stop(&mut self, stop: Stop) -> bool {
        if !request_stop(self) {
            return false;
        }
        self.rr_session().mode.replaying().stop = Some(stop);
        true
    }

    /// Handles a breakpoint during replay, returning whether replaying.
    #[cfg(feature = "debug")]
    pub(crate) fn rr_stop_at_breakpoint(&mut self) -> bool {
        if !self.rr.replaying() {
            return false;
        }
        if let Some(stop) = self.rr_breakpoint_stop() {
            self.rr_stop(stop);
        }
        true
    }

    /// Handles a watchpoint during replay, returning whether replaying.
    #[cfg(feature = "debug")]
    pub(crate) fn rr_stop_at_watchpoint(&mut self, hit: crate::WatchpointHit) -> bool {
        if !self.rr.replaying() {
            return false;
        }
        if self.rr_watchpoint_stops() {
            self.rr_stop(Stop::Watchpoint(hit));
        }
        true
    }

    /// Stops the running replay activation, if any, at the debug event that
    /// raising the pending error is, before it is raised. This is the event
    /// that a debug handler would see outside of replay (see
    /// `CallThreadState::unwind`). Replay that re-executes to move backward
    /// passes these, as they are not where it can stop.
    #[cfg(feature = "debug")]
    pub(crate) fn rr_stop_at_raise(&mut self) {
        if self.rr_moving_backward() {
            return;
        }
        // The error is only looked at here; it remains pending, and the
        // activation sets it aside if it stops (see `Activation::resume`).
        let Some(unwind) = crate::runtime::vm::PendingUnwind::take() else {
            return;
        };
        let event = unwind.error().map(|err| RaiseEvent::new(self, err));
        unwind.restore();
        if let Some(event) = event {
            self.rr_stop(Stop::Raise(event));
        }
    }

    /// Handles an epoch deadline during replay, returning the new deadline, or
    /// `None` when not replaying. Replay never traps or runs callbacks at epoch
    /// deadlines, as the recording did not: it stops the running activation,
    /// either because the embedder asked to interrupt replay, or so that
    /// `Replay::run` yields to the async executor, and continues at the next
    /// epoch.
    #[cfg(target_has_atomic = "64")]
    pub(crate) fn rr_replay_epoch(&mut self) -> Option<u64> {
        if !self.rr.replaying() {
            return None;
        }
        // Interrupts wait until replay moves forward.
        #[cfg(feature = "debug")]
        let moving_backward = self.rr_moving_backward();
        #[cfg(not(feature = "debug"))]
        let moving_backward = false;
        let interrupt = self
            .rr_session()
            .mode
            .replaying()
            .interrupt
            .as_ref()
            .filter(|_| !moving_backward)
            .is_some_and(|flag| flag.swap(false, Ordering::SeqCst));
        self.rr_stop(if interrupt {
            Stop::Interrupt
        } else {
            Stop::Yield
        });
        self.set_epoch_deadline(1);
        Some(self.get_epoch_deadline())
    }

    /// Handles running out of fuel during replay, returning whether replaying.
    /// Replay never runs out of fuel, which the recording did not: it refuels.
    pub(crate) fn rr_replay_fuel(&mut self) -> Result<bool> {
        if !self.rr.replaying() {
            return Ok(false);
        }
        self.set_fuel(u64::MAX)?;
        Ok(true)
    }
}
