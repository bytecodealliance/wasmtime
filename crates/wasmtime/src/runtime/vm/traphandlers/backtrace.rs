//! Backtrace and stack walking functionality for Wasm.
//!
//! Walking the Wasm stack is comprised of
//!
//! 1. identifying sequences of contiguous Wasm frames on the stack
//!    (i.e. skipping over native host frames), and
//!
//! 2. walking the Wasm frames within such a sequence.
//!
//! To perform (1) we maintain the entry stack pointer (SP) and exit frame
//! pointer (FP) and program counter (PC) each time we call into Wasm and Wasm
//! calls into the host via trampolines (see
//! `crates/wasmtime/src/runtime/vm/trampolines`). The most recent entry is
//! stored in `VMStoreContext` and older entries are saved in
//! `CallThreadState`. This lets us identify ranges of contiguous Wasm frames on
//! the stack.
//!
//! To solve (2) and walk the Wasm frames within a region of contiguous Wasm
//! frames on the stack, we configure Cranelift's `preserve_frame_pointers =
//! true` setting. Then we can do simple frame pointer traversal starting at the
//! exit FP and stopping once we reach the entry SP (meaning that the next older
//! frame is a host frame).

use crate::prelude::*;
use crate::runtime::store::StoreOpaque;
use crate::runtime::vm::stack_switching::VMStackChain;
use crate::runtime::vm::{
    Unwind, VMStoreContext,
    traphandlers::{CallThreadState, tls},
};
#[cfg(all(feature = "gc", feature = "stack-switching"))]
use crate::vm::{VMContRef, stack_switching::VMStackState};
use core::ops::ControlFlow;
use wasmtime_unwinder::Frame;
#[cfg(feature = "debug")]
use wasmtime_unwinder::FrameCursor;

/// A WebAssembly stack trace.
#[derive(Debug)]
pub struct Backtrace(TryVec<Frame>);

/// Error returned from a stack walk when some of the store's activations are
/// not on the current thread's stack, so not all of the store's Wasm frames
/// could be walked.
///
/// This happens when Wasm is reentered on another thread, for example through
/// a `Caller` lent to another thread, and that thread or the original one then
/// walks the stack.
#[derive(Debug)]
pub struct ActivationsOnOtherThread;

/// One activation: information sufficient to trace an activation on a
/// frame as long as that frame remains alive.
pub(crate) struct Activation {
    exit_pc: usize,
    exit_fp: usize,
    entry_trampoline_fp: usize,
}

impl Activation {
    /// Create a frame cursor starting at the exit frame of this activation.
    ///
    /// # Safety
    ///
    /// This activation must currently be valid (i.e., execution must
    /// not have returned into the activation to unwind any frames,
    /// and the stack must not have been freed).
    #[cfg(feature = "debug")]
    pub(crate) unsafe fn cursor(&self) -> FrameCursor {
        // SAFETY: validity of this activation is ensured by our
        // safety condition.
        unsafe { FrameCursor::new(self.exit_pc, self.exit_fp, self.entry_trampoline_fp) }
    }
}

impl Backtrace {
    /// Returns an empty backtrace
    pub fn empty() -> Backtrace {
        Backtrace(TryVec::new())
    }

    /// Capture the current Wasm stack in a backtrace.
    pub fn new(store: &StoreOpaque) -> Backtrace {
        let vm_store_context = store.vm_store_context();
        let unwind = store.unwinder();
        tls::with(|state| unsafe {
            Self::new_with_trap_state(vm_store_context, unwind, state, None)
        })
    }

    /// Capture the current Wasm stack trace.
    ///
    /// If Wasm hit a trap, and we calling this from the trap handler, then the
    /// Wasm exit trampoline didn't run, and we use the provided PC and FP
    /// instead of looking them up in `VMStoreContext`.
    ///
    /// If some of the store's activations are on another thread's stack, then
    /// this only contains the frames on the current thread's stack.
    pub(crate) unsafe fn new_with_trap_state(
        vm_store_context: *const VMStoreContext,
        unwind: &dyn Unwind,
        state: Option<&CallThreadState>,
        trap_pc_and_fp: Option<(usize, usize)>,
    ) -> Backtrace {
        let mut frames = TryVec::new();
        let f = |activation: Activation| unsafe {
            wasmtime_unwinder::visit_frames(
                unwind,
                activation.exit_pc,
                activation.exit_fp,
                activation.entry_trampoline_fp,
                |frame| match frames.push(frame) {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(_) => ControlFlow::Break(()),
                },
            )
        };
        let _: Result<(), ActivationsOnOtherThread> =
            unsafe { Self::trace_with_trap_state(vm_store_context, state, trap_pc_and_fp, f) };
        Backtrace(frames)
    }

    /// Walk the current Wasm stack, calling `f` for each frame we walk.
    ///
    /// Returns `Err(ActivationsOnOtherThread)` if some of the store's
    /// activations are on another thread's stack, in which case only the
    /// frames on the current thread's stack were visited.
    #[cfg(feature = "gc")]
    pub fn trace(
        store: &StoreOpaque,
        mut f: impl FnMut(Frame) -> ControlFlow<()>,
    ) -> Result<(), ActivationsOnOtherThread> {
        let vm_store_context = store.vm_store_context();
        let unwind = store.unwinder();
        tls::with(|state| unsafe {
            let f = |activation: Activation| {
                wasmtime_unwinder::visit_frames(
                    unwind,
                    activation.exit_pc,
                    activation.exit_fp,
                    activation.entry_trampoline_fp,
                    &mut f,
                )
            };
            Self::trace_with_trap_state(vm_store_context, state, None, f)
        })
    }

    // Walk the stack of the given continuation, which must be suspended, and
    // all of its parent continuations (if any).
    #[cfg(all(feature = "gc", feature = "stack-switching"))]
    pub fn trace_suspended_continuation(
        store: &StoreOpaque,
        continuation: &VMContRef,
        mut f: impl FnMut(Frame) -> ControlFlow<()>,
    ) {
        log::trace!("====== Capturing Backtrace (suspended continuation) ======");

        assert_eq!(
            continuation.common_stack_information.state,
            VMStackState::Suspended
        );

        let unwind = store.unwinder();

        let pc = continuation.stack.control_context_instruction_pointer();
        let fp = continuation.stack.control_context_frame_pointer();
        let trampoline_fp = continuation
            .common_stack_information
            .limits
            .last_wasm_entry_fp;

        unsafe {
            let stack_chain = VMStackChain::Continuation(continuation.into());

            if let ControlFlow::Break(()) = Self::trace_through_continuations(
                stack_chain,
                pc,
                fp,
                trampoline_fp,
                |activation| {
                    wasmtime_unwinder::visit_frames(
                        unwind,
                        activation.exit_pc,
                        activation.exit_fp,
                        activation.entry_trampoline_fp,
                        &mut f,
                    )
                },
            ) {
                log::trace!("====== Done Capturing Backtrace (closure break) ======");
                return;
            }
        }

        log::trace!("====== Done Capturing Backtrace (reached end of stack chain) ======");
    }

    /// Walk the current Wasm stack, calling `f` for each frame we walk.
    ///
    /// If Wasm hit a trap and we are calling this from the trap handler, then the
    /// Wasm exit trampoline didn't run, and we use the provided PC and FP
    /// instead of looking them up in `VMStoreContext`.
    ///
    /// We define "current Wasm stack" here as "all activations
    /// associated with the given store". That is: if we have a stack like
    ///
    /// ```plain
    ///     host --> (Wasm functions in store A) --> host --> (Wasm functions in store B) --> host
    ///          --> (Wasm functions in store A) --> host --> call `trace_with_trap_state` with store A
    /// ```
    ///
    /// then we will see the first and third Wasm activations (those
    /// associated with store A), but not that with store B. In
    /// essence, activations from another store might as well be some
    /// other opaque host code; we don't know anything about it.
    ///
    /// Returns `Err(ActivationsOnOtherThread)` if some of the store's
    /// activations are not on the current thread's stack. In that case, `f` has
    /// only been called on the activations on the current thread's stack and
    /// the walk is incomplete.
    pub(crate) unsafe fn trace_with_trap_state(
        vm_store_context: *const VMStoreContext,
        state: Option<&CallThreadState>,
        trap_pc_and_fp: Option<(usize, usize)>,
        mut f: impl FnMut(Activation) -> ControlFlow<()>,
    ) -> Result<(), ActivationsOnOtherThread> {
        log::trace!("====== Capturing Backtrace ======");

        let (last_wasm_exit_pc, last_wasm_exit_fp) = match trap_pc_and_fp {
            // If we exited Wasm by catching a trap, then the Wasm-to-host
            // trampoline did not get a chance to save the last Wasm PC and FP,
            // and we need to use the plumbed-through values instead.
            Some((pc, fp)) => {
                // Since we trapped while running Wasm, it must be the case that
                // there is a `CallThreadState` and that it is for the current
                // `VMStoreContext`.
                assert!(core::ptr::eq(
                    vm_store_context,
                    state.unwrap().vm_store_context.get().as_ptr()
                ));
                (pc, fp)
            }
            // Either there is no Wasm currently on the stack, or we exited Wasm
            // through the Wasm-to-host trampoline.
            None => unsafe {
                let pc = *(*vm_store_context).last_wasm_exit_pc.get();
                let fp = (*vm_store_context).last_wasm_exit_fp();
                (pc, fp)
            },
        };

        // Each set of registers below belongs to one of this store's
        // activations, newest first. The first set comes from the store and
        // belongs to its most recent activation, and each subsequent set is
        // saved in the `CallThreadState` of the activation after it.
        //
        // The current thread holds the store, so its activations for this
        // store are the store's most recent ones, and the n-th of them in this
        // thread's TLS list owns the n-th set of registers. Once the list runs
        // out, the next registers belong to an activation that is on another
        // thread's stack, unless we've seen all of the store's activations
        // (in which case they're from before the oldest one entered Wasm).
        let (mut activation, activation_count) = unsafe {
            (
                (
                    (*(*vm_store_context).stack_chain.get()).clone(),
                    last_wasm_exit_pc,
                    last_wasm_exit_fp,
                    *(*vm_store_context).last_wasm_entry_fp.get(),
                ),
                *(*vm_store_context).activation_count.get(),
            )
        };
        let mut states = state
            .into_iter()
            .flat_map(|state| state.iter())
            .filter(|state| core::ptr::eq(vm_store_context, state.vm_store_context.get().as_ptr()));
        let mut seen = 0;

        loop {
            let state = states.next();
            if state.is_none() && seen != activation_count {
                log::trace!(
                    "====== Backtrace incomplete: store has activations on another thread ======"
                );
                return Err(ActivationsOnOtherThread);
            }

            // An activation with a zero PC entered no Wasm (e.g. `Func::call`
            // of a host function) and is skipped, but older activations may
            // still hold Wasm frames.
            //
            // Only the most recent activation may execute off the initial
            // stack (see comments in `wasmtime::invoke_wasm_and_catch_traps`
            // for details), so only its chain may contain continuations.
            let (chain, exit_pc, exit_fp, entry_trampoline_fp) = activation;
            if exit_pc == 0 {
                debug_assert_eq!(exit_fp, 0);
                debug_assert_eq!(entry_trampoline_fp, 0);
            } else {
                debug_assert_ne!(chain.clone(), VMStackChain::Absent);
                let res = unsafe {
                    Self::trace_through_continuations(
                        chain,
                        exit_pc,
                        exit_fp,
                        entry_trampoline_fp,
                        &mut f,
                    )
                };
                if let ControlFlow::Break(()) = res {
                    log::trace!("====== Done Capturing Backtrace (closure break) ======");
                    return Ok(());
                }
            }

            let Some(state) = state else {
                break;
            };
            seen += 1;
            activation = unsafe {
                (
                    state.old_stack_chain(),
                    state.old_last_wasm_exit_pc(),
                    state.old_last_wasm_exit_fp(),
                    state.old_last_wasm_entry_fp(),
                )
            };
        }

        log::trace!("====== Done Capturing Backtrace (reached end of activations) ======");
        Ok(())
    }

    /// Traces through a sequence of stacks, creating a backtrace for each one,
    /// beginning at the given `pc` and `fp`.
    ///
    /// If `chain` is `InitialStack`, we are tracing through the initial stack,
    /// and this function behaves like `trace_through_wasm`.
    /// Otherwise, we can interpret `chain` as a linked list of stacks, which
    /// ends with the initial stack. We then trace through each of these stacks
    /// individually, up to (and including) the initial stack.
    unsafe fn trace_through_continuations(
        chain: VMStackChain,
        exit_pc: usize,
        exit_fp: usize,
        entry_trampoline_fp: usize,
        mut f: impl FnMut(Activation) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        use crate::runtime::vm::VMStackLimits;

        // Handle the stack that is currently running (which may be a
        // continuation or the initial stack).
        f(Activation {
            exit_pc,
            exit_fp,
            entry_trampoline_fp,
        })?;

        // Note that the rest of this function has no effect if `chain` is
        // `Some(VMStackChain::InitialStack(_))` (i.e., there is only one stack to
        // trace through: the initial stack)

        assert_ne!(chain, VMStackChain::Absent);

        // Iterate through the continuation chain without collecting into Vecs,
        // avoiding allocation. The stack_limits iterator starts one ahead of
        // continuations (we skip the first entry, which belongs to the
        // currently running stack already handled above). Each continuation's
        // control context describes how to resume in its parent stack, so we
        // pair continuations[i] with stack_limits[i + 1].
        let mut stack_limits_iter = unsafe { chain.clone().into_stack_limits_iter() };
        // Skip the first stack limits (current running stack, handled above).
        let _current: Option<core::ptr::NonNull<VMStackLimits>> = stack_limits_iter.next();

        let mut continuations_iter = unsafe { chain.into_continuation_iter() }.peekable();

        while let Some(continuation_ptr) = continuations_iter.next() {
            let continuation = unsafe { continuation_ptr.as_ref() };
            let Some(parent_limits_ptr) = stack_limits_iter.next() else {
                // A detached suspended continuation chain ends in `Absent`,
                // unlike a running chain which ends in an initial stack. The
                // currently suspended stack was already traced above, and the
                // last continuation has no parent stack left to trace.
                debug_assert_eq!(continuation.parent_chain, VMStackChain::Absent);
                break;
            };
            let parent_limits = unsafe { parent_limits_ptr.as_ref() };

            // The parent of `continuation` if present and not the last in the chain.
            let parent_continuation = continuations_iter.peek().map(|c| unsafe { c.as_ref() });

            let fiber_stack = continuation.fiber_stack();
            let resume_pc = fiber_stack.control_context_instruction_pointer();
            let resume_fp = fiber_stack.control_context_frame_pointer();

            // If the parent is indeed a continuation, we know the
            // boundaries of its stack and can perform some extra debugging
            // checks.
            let parent_stack_range = parent_continuation.and_then(|p| p.fiber_stack().range());
            parent_stack_range.inspect(|parent_stack_range| {
                debug_assert!(parent_stack_range.contains(&resume_fp));
                debug_assert!(parent_stack_range.contains(&parent_limits.last_wasm_entry_fp));
                debug_assert!(parent_stack_range.contains(&parent_limits.stack_limit));
            });

            f(Activation {
                exit_pc: resume_pc,
                exit_fp: resume_fp,
                entry_trampoline_fp: parent_limits.last_wasm_entry_fp,
            })?;
        }
        ControlFlow::Continue(())
    }

    /// Capture all Activations reachable from the current point
    /// within a hostcall.
    ///
    /// This will not include activations that are on other threads.
    #[cfg(feature = "debug")]
    pub(crate) fn activations(store: &StoreOpaque) -> Vec<Activation> {
        let mut activations = vec![];
        let vm_store_context = store.vm_store_context();
        tls::with(|state| unsafe {
            let _ = Self::trace_with_trap_state(vm_store_context, state, None, |act| {
                activations.push(act);
                ControlFlow::Continue(())
            });
        });
        activations
    }

    /// Iterate over the frames inside this backtrace.
    pub fn frames<'a>(
        &'a self,
    ) -> impl ExactSizeIterator<Item = &'a Frame> + DoubleEndedIterator + 'a {
        self.0.iter()
    }
}
