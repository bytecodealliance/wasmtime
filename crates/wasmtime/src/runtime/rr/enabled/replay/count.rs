//! Counting debug events, so that replay can return to a point in the guest's
//! execution.
//!
//! When replaying with guest debugging, compiled code counts debug events, the
//! Wasm sequence points where breakpoints can be, inline, before their
//! breakpoint checks: it increments `VMStoreContext::debug_event_count`, and
//! calls the `rr_debug_event` builtin if that wraps to zero. To stop at a
//! target, replay sets the count to the negated number of events until it,
//! and otherwise to the number of events so far. Breakpoints are patched in as
//! usual, and `HitMode` says what they do.

use super::super::*;
use super::reverse::Position;
use super::stop::Stop;

/// The state of counting debug events, when reverse execution is enabled.
pub(crate) struct EventCounter {
    /// The number of events when `VMStoreContext::debug_event_count` is zero:
    /// the target, while there is one, and otherwise zero.
    base: usize,
    mode: HitMode,
    /// The count of the check where replay stopped at a target, after moving
    /// backward. Its breakpoint, which replay reaches next, would stop it
    /// where it already is, so it does not.
    landed: Option<usize>,
}

/// What breakpoints and watchpoints do.
pub(crate) enum HitMode {
    /// They stop replay.
    Stop,
    /// They are ignored.
    Ignore,
    /// They are noted, without stopping replay.
    Search {
        /// Only those before this position are.
        before: Position,
        /// The last that was.
        last: Option<Position>,
    },
}

impl HitMode {
    /// Returns whether to stop at a breakpoint or watchpoint.
    fn hit(&mut self, position: Position) -> bool {
        match self {
            HitMode::Stop => true,
            HitMode::Ignore => false,
            HitMode::Search { before, last } => {
                if position < *before {
                    *last = Some(position);
                }
                false
            }
        }
    }
}

impl StoreOpaque {
    fn rr_counter(&mut self) -> Option<&mut EventCounter> {
        if !self.rr.replaying() {
            return None;
        }
        self.rr_session().mode.replaying().counter.as_mut()
    }

    /// Starts keeping the state of counting debug events.
    pub(super) fn rr_count_events(&mut self) {
        self.rr_session().mode.replaying().counter = Some(EventCounter {
            base: 0,
            mode: HitMode::Stop,
            landed: None,
        });
    }

    fn rr_event_base(&mut self) -> usize {
        self.rr_counter().map_or(0, |c| c.base)
    }

    /// Sets the number of events when the count wraps to zero, and the count.
    fn rr_set_event_base(&mut self, base: usize, events: usize) {
        if let Some(counter) = self.rr_counter() {
            counter.base = base;
        } else {
            debug_assert_eq!(base, 0);
        }
        *self.vm_store_context_mut().debug_event_count.get_mut() = events.wrapping_sub(base);
    }

    /// The number of debug events that have been counted.
    pub(super) fn rr_event_count(&mut self) -> usize {
        let count = *self.vm_store_context_mut().debug_event_count.get_mut();
        self.rr_event_base().wrapping_add(count)
    }

    /// Sets the number of debug events that have been counted, without a
    /// target.
    pub(super) fn rr_set_event_count(&mut self, events: usize) {
        self.rr_set_event_base(0, events);
    }

    /// Where replay stopped at a target after moving backward, if it is still
    /// there (see `EventCounter::landed`).
    pub(super) fn rr_landed(&mut self) -> Option<usize> {
        self.rr_counter()?.landed
    }

    pub(super) fn rr_set_landed(&mut self, landed: Option<usize>) {
        if let Some(counter) = self.rr_counter() {
            counter.landed = landed;
        }
    }

    /// Sets the count at which replay stops, if any, and what breakpoints and
    /// watchpoints do until then. Returns the previous mode.
    pub(super) fn rr_set_count_mode(
        &mut self,
        target: Option<usize>,
        mode: HitMode,
    ) -> Option<HitMode> {
        let events = self.rr_event_count();
        let counter = self.rr_counter()?;
        let previous = core::mem::replace(&mut counter.mode, mode);
        match target {
            Some(target) => {
                debug_assert!(target > events);
                self.rr_set_event_base(target.max(events + 1), events);
            }
            None => self.rr_set_event_count(events),
        }
        Some(previous)
    }

    /// Handles the `rr_debug_event` builtin, which compiled code calls when the
    /// count wraps to zero, at the target.
    pub(crate) fn rr_stop_at_debug_event(&mut self) {
        if !self.rr.replaying() {
            return;
        }
        let target = self.rr_event_count();
        self.rr_set_event_count(target);
        self.rr_stop(Stop::EventTarget);
    }

    /// Why a breakpoint stops, if it does.
    pub(super) fn rr_breakpoint_stop(&mut self) -> Option<Stop> {
        let events = self.rr_event_count();
        let Some(counter) = self.rr_counter() else {
            return Some(Stop::Breakpoint);
        };
        if counter.landed.take() == Some(events) {
            return None;
        }
        counter
            .mode
            .hit(Position::at_check(events))
            .then_some(Stop::Breakpoint)
    }

    /// Whether a watchpoint stops.
    pub(super) fn rr_watchpoint_stops(&mut self) -> bool {
        let events = self.rr_event_count();
        match self.rr_counter() {
            Some(counter) => counter.mode.hit(Position::after_check(events)),
            None => true,
        }
    }

    /// Whether replay is re-executing to move backward.
    pub(super) fn rr_moving_backward(&mut self) -> bool {
        self.rr_counter()
            .is_some_and(|c| !matches!(c.mode, HitMode::Stop))
    }
}
