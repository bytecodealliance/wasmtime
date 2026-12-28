//! Guest activations: calls from the host into Wasm that replay runs.
//!
//! Each activation runs on a raw fiber whose only frames, whenever it is
//! suspended, are generated code and the fiber library's switch and start
//! routines:
//!
//! ```text
//! fiber start (asm) -> ReplayStart -> array-to-Wasm -> guest ...
//!     -> Wasm-to-array -> ReplayHostCall -> fiber switch (asm)
//! ```
//!
//! Its generated code communicates with the replay loop only through its
//! `VMReplayControl`. A guest return or trap is reported by a final yield from
//! `ReplayStart`, after which the fiber is freed without resuming it.
//!
//! Runtime state that an ordinary call keeps on the host stack, such as the
//! `CallThreadState` and the store's entry/exit registers, is installed around
//! each resumption instead.

use super::super::*;
use crate::Val;
use crate::runtime::func::{EntryStoreContext, HostFunc};
use crate::runtime::store::{Asyncness, AutoAssertNoGc};
use crate::runtime::vm::mpk::{self, ProtectionMask};
use crate::runtime::vm::{
    CallKind, PendingUnwind, SendSyncPtr, VMArrayCallHostFuncContext, VMArrayCallNative,
    VMCommonStackInformation, VMOpaqueContext, VMReplayControl, VmPtr,
};
use core::mem::MaybeUninit;
use wasmtime_environ::{FuncKey, RrYield};
use wasmtime_fiber::{RawFiber, RawFiberEntry, RawFiberSnapshot, RawFiberState};

/// The generated code that activations run.
pub(super) struct Trampolines {
    /// An otherwise empty module that contains the trampolines.
    module: crate::Module,
    start: SendSyncPtr<u8>,
    host_call: SendSyncPtr<u8>,
}

impl Trampolines {
    pub fn new(engine: &Engine) -> Result<Self> {
        ensure!(
            RawFiber::is_supported(),
            "replay is not supported on this platform"
        );
        let module = super::init::compile_module(engine, b"\0asm\x01\0\0\0")?;
        let get = |key| {
            module
                .compiled_module()
                .store_invariant_func(key)
                .map(|code| SendSyncPtr::new(NonNull::from(code).cast()))
                .ok_or_else(|| format_err!("engine is not configured for replay"))
        };
        Ok(Trampolines {
            start: get(FuncKey::ReplayStart)?,
            host_call: get(FuncKey::ReplayHostCall)?,
            module,
        })
    }

    /// Creates the function that stands in for a recorded host function.
    pub fn host_stub(&self, store: &mut StoreOpaque, ty: crate::FuncType) -> Result<Func> {
        let engine = store.engine().clone();
        // SAFETY: the host-call trampoline has the array calling convention
        // for every signature and does not use its host state, which keeps
        // the module that owns the trampoline alive.
        let ctx = unsafe {
            HostFunc::vmctx_array_call(
                &engine,
                ty,
                core::mem::transmute::<*mut u8, VMArrayCallNative>(self.host_call.as_ptr()),
                self.module.clone(),
            )?
        };
        let func = HostFunc::new_raw(&engine, ctx, Asyncness::No);
        // SAFETY: the stub never accesses the store's `T`.
        Ok(unsafe { func.into_func(store)? })
    }
}

/// Why an activation yielded.
pub(super) enum Yield {
    /// It called a host function.
    Host(FuncId),
    /// It finished.
    Complete(Result<()>),
    /// It stopped where a builtin asked it to (see [`request_stop`]), and
    /// continues from there when resumed.
    Stopped,
}

/// Asks the running activation, if any, to stop once the builtin that is
/// running returns to its trampoline, which then yields to the replay loop.
/// Returns whether there is a running activation.
pub(super) fn request_stop(store: &mut StoreOpaque) -> bool {
    let Some(control) = store.vm_store_context().replay_control else {
        return false;
    };
    // SAFETY: the running activation's control block is live while the
    // activation runs, which it is, as it is installed in the store. Its
    // generated code is suspended in a call to this builtin, so nothing else
    // accesses the control block.
    unsafe {
        (*control.as_ptr()).reason = RrYield::Stopped as u32;
    }
    true
}

/// The argument and result storage of a host call, on the stack of an
/// activation that is parked at it.
#[derive(Clone, Copy)]
struct HostValues(SendSyncPtr<[MaybeUninit<ValRaw>]>);

/// The host call that an activation is parked at.
#[derive(Clone, Copy)]
struct Parked {
    func: FuncId,
    values: HostValues,
    /// The recorded call that it has been matched with, if it has been.
    call: Option<RecordedCall>,
}

/// Identifies an activation across checkpoints.
pub(super) type Serial = u64;

/// A guest activation and everything its suspended fiber refers to, which has a
/// stable address until [`Activation::dispose`].
///
/// This owns all access to the values that the activation's generated code
/// passes through the array calling convention's storage.
pub(super) struct Activation {
    pub serial: Serial,
    fiber: RawFiber,
    /// An owned allocation (from `Box::into_raw`). The fiber's generated code
    /// writes to it while running, so it is only accessed through raw
    /// pointers, and no reference to it is live across a resumption.
    control: SendSyncPtr<VMReplayControl>,
    /// The activation's `VMStoreContext` state while it is not running, and
    /// the store's while it is.
    context: SendEntryStoreContext,
    /// The stack-switching information `context.stack_chain` points to.
    _stack: Box<VMCommonStackInformation>,
    mpk: Option<ProtectionMask>,
    /// The entry function.
    pub func: FuncId,
    /// The recorded call of the entry function.
    pub call: RecordedCall,
    /// The host call that this is parked at, if any.
    parked: Option<Parked>,
    /// Whether the entry function returned, rather than trapped.
    returned: bool,
    /// The error that the activation was about to raise when it stopped (see
    /// `StoreOpaque::rr_stop_at_raise`), which is pending again when it
    /// continues.
    raising: Option<PendingUnwind>,
    /// The arguments, and then results, of the entry function. The fiber
    /// refers to this, so it is never resized.
    values: TryVec<ValRaw>,
}

/// An activation's saved `VMStoreContext` state, which refers to its fiber's
/// stack and to the store's `VMStoreContext`.
struct SendEntryStoreContext(core::mem::ManuallyDrop<EntryStoreContext>);

// SAFETY: this is only used while the replay, which owns the store and the
// fiber that it refers to, is exclusively borrowed, on whichever thread that
// is: it is swapped into the store around each resumption, and no thread-local
// state refers to it while the activation is suspended.
unsafe impl Send for SendEntryStoreContext {}

impl Activation {
    /// Creates an activation that will call `func` with `args`.
    pub fn new(
        store: &mut StoreOpaque,
        trampolines: &Trampolines,
        serial: Serial,
        func: FuncId,
        call: RecordedCall,
        args: &[Val],
    ) -> Result<Self> {
        let info = &store.rr_objects().funcs[func];
        let (entry_func, len) = (info.func, info.params.len().max(info.results.len()));
        let mut values = TryVec::with_capacity(len)?;
        {
            let mut no_gc = AutoAssertNoGc::new(store);
            for arg in args {
                values.push(arg.to_raw_(&mut no_gc)?)?;
            }
        }
        values.resize_with(len, || ValRaw::v128(0))?;
        let entry = entry_func.vm_func_ref(store);
        let mut stack_info = try_new::<Box<_>>(VMCommonStackInformation::running_default())?;
        let control = try_new::<Box<_>>(VMReplayControl {
            switch: VmPtr::from(NonNull::new(RawFiber::switch_routine() as *mut u8).unwrap()),
            switch_arg: VmPtr::from(NonNull::<u8>::dangling()),
            entry: VmPtr::from(entry),
            entry_caller: VmPtr::from(VMOpaqueContext::from_vmcontext(store.default_caller())),
            entry_values: VmPtr::from(NonNull::from(&mut values[..]).cast()),
            entry_values_len: values.len(),
            reason: 0,
            host_succeeded: 0,
            host_callee: None,
            host_values: None,
            host_values_len: 0,
        })?;
        let control = SendSyncPtr::new(NonNull::new(Box::into_raw(control)).unwrap());
        let fiber = match Self::new_fiber(store, trampolines, control) {
            Ok(fiber) => fiber,
            Err(e) => {
                // SAFETY: no fiber refers to the control block.
                drop(unsafe { Box::from_raw(control.as_ptr()) });
                return Err(e);
            }
        };
        // SAFETY: the control block is not shared until the fiber runs.
        unsafe {
            (*control.as_ptr()).switch_arg = VmPtr::from(NonNull::new(fiber.switch_arg()).unwrap());
        }

        // Like an ordinary async call, Wasm may use `max_wasm_stack` bytes of
        // the fiber's stack and host libcalls the remainder.
        let range = fiber.stack().range().unwrap();
        let stack_limit = range
            .end
            .saturating_sub(store.engine().config().max_wasm_stack)
            .max(range.start);
        // The activation's state is exchanged with the store's around each
        // resumption (see `Activation::resume`) rather than restored on drop,
        // so it must never be dropped.
        //
        // SAFETY: it is never dropped, as above.
        let context = unsafe {
            EntryStoreContext::new(
                store.vm_store_context(),
                Some(stack_limit),
                Some(VmPtr::from(NonNull::from(&mut *stack_info))),
            )
        };
        let context = SendEntryStoreContext(core::mem::ManuallyDrop::new(context));
        Ok(Activation {
            serial,
            fiber,
            control,
            context,
            _stack: stack_info,
            mpk: store.has_pkey().then(ProtectionMask::all),
            func,
            call,
            parked: None,
            returned: false,
            raising: None,
            values,
        })
    }

    fn new_fiber(
        store: &mut StoreOpaque,
        trampolines: &Trampolines,
        control: SendSyncPtr<VMReplayControl>,
    ) -> Result<RawFiber> {
        let stack = store.allocate_fiber_stack()?;
        // SAFETY: the start trampoline follows the raw fiber entry contract,
        // and `control` outlives the fiber (see `Activation::dispose`).
        let fiber = unsafe {
            RawFiber::new(
                stack,
                core::mem::transmute::<*mut u8, RawFiberEntry>(trampolines.start.as_ptr()),
                control.as_ptr().cast(),
            )
        };
        fiber.map_err(|(e, stack)| {
            store.deallocate_fiber_stack(stack);
            e
        })
    }

    /// Frees an activation, which has finished or is parked at a host call.
    ///
    /// An unfinished activation is abandoned without running or unwinding
    /// anything on its fiber. That is sound because only generated code, which
    /// has nothing to clean up, is on its stack whenever it is suspended (see
    /// `assert_only_generated_code`), and because its runtime state is
    /// installed in the store only while it runs, so nothing else refers to
    /// its stack.
    pub fn dispose(self, store: &mut StoreOpaque) {
        assert!(matches!(
            self.fiber.state(),
            RawFiberState::Suspended | RawFiberState::Terminal
        ));
        assert_store_does_not_refer_to(store, &self.fiber);
        store.deallocate_fiber_stack(self.fiber.into_stack());
        // SAFETY: this came from `Box::into_raw`, and the fiber that referred
        // to it is gone.
        drop(unsafe { Box::from_raw(self.control.as_ptr()) });
    }

    /// The recorded host call that this is parked at, if it has been matched
    /// with one.
    pub fn host_call(&self) -> Option<RecordedCall> {
        self.parked.as_ref()?.call
    }

    /// The host function that this is parked at a call to, if any.
    pub fn host_func(&self) -> Option<FuncId> {
        Some(self.parked.as_ref()?.func)
    }

    /// Matches the host call that this is parked at with a recorded call.
    pub fn match_host_call(&mut self, call: RecordedCall) {
        self.parked.as_mut().unwrap().call = Some(call);
    }

    /// The arguments of the host call that this is parked at.
    pub fn host_args(&self, store: &mut StoreOpaque) -> Result<TryVec<Val>> {
        let parked = self
            .parked
            .as_ref()
            .ok_or_else(|| format_err!("activation is not at a host call"))?;
        // SAFETY: the activation is parked at a call to `parked.func`, whose
        // Wasm-to-array trampoline initialized the parameter slots of its
        // storage with this store's values, and it checked the storage's
        // length when the activation yielded.
        unsafe { store.rr_values_from_raw(parked.func, parked.values.0.as_ptr().cast(), false) }
    }

    /// Writes the results of the host call that this is parked at, which
    /// it then returns when resumed.
    pub fn set_host_results(&mut self, store: &mut StoreOpaque, results: &[Val]) -> Result<()> {
        let parked = self
            .parked
            .as_mut()
            .ok_or_else(|| format_err!("activation is not at a host call"))?;
        // SAFETY: the activation is parked at this host call, so nothing else
        // refers to its storage, which is on the fiber's stack, until it is
        // resumed.
        let slots = unsafe { parked.values.0.as_mut() };
        ensure!(slots.len() >= results.len(), "too many host results");
        let mut no_gc = AutoAssertNoGc::new(store);
        for (slot, result) in slots.iter_mut().zip(results) {
            slot.write(result.to_raw_(&mut no_gc)?);
        }
        Ok(())
    }

    /// The results of the entry function, once it has returned.
    pub fn results(&self, store: &mut StoreOpaque) -> Result<TryVec<Val>> {
        ensure!(self.returned, "activation has not returned");
        // SAFETY: the entry function returned, so its array-to-Wasm trampoline
        // wrote its results, which are this store's values, to the storage.
        unsafe { store.rr_values_from_raw(self.func, self.values.as_ptr(), true) }
    }

    /// Captures the state of this suspended activation.
    pub fn snapshot(&self) -> Result<ActivationImage> {
        let mut values = TryVec::with_capacity(self.values.len())?;
        for value in &self.values {
            values.push(*value)?;
        }
        Ok(ActivationImage {
            serial: self.serial,
            fiber: self.fiber.snapshot()?,
            // SAFETY: the activation is not running, and the control block is
            // plain data.
            control: unsafe { core::ptr::read(self.control.as_ptr()) },
            context: SendEntryStoreContext(self.context.0.rr_clone()),
            mpk: self.mpk,
            parked: self.parked,
            returned: self.returned,
            raising: self.raising.as_ref().map(RaisingImage::new).transpose()?,
            values,
        })
    }

    /// Restores this activation's state, whether or not it has finished since.
    ///
    /// # Safety
    ///
    /// Everything that the stack refers to must still be at the same address.
    pub unsafe fn restore(&mut self, image: &ActivationImage) -> Result<()> {
        // SAFETY: inherited from this function's contract. The control block
        // and value storage have not moved.
        unsafe {
            self.fiber.restore(&image.fiber)?;
            core::ptr::copy_nonoverlapping(&image.control, self.control.as_ptr(), 1);
        }
        self.context = SendEntryStoreContext(image.context.0.rr_clone());
        self.mpk = image.mpk;
        self.parked = image.parked;
        self.returned = image.returned;
        self.raising = image.raising.as_ref().map(RaisingImage::unwind);
        self.values.copy_from_slice(&image.values);
        Ok(())
    }

    /// The state with which this suspended activation exited Wasm.
    pub fn exit_state(&self) -> ExitState {
        ExitState {
            pc: self.context.0.last_wasm_exit_pc,
            trampoline_fp: self.context.0.last_wasm_exit_trampoline_fp,
            entry_fp: self.context.0.last_wasm_entry_fp,
        }
    }

    /// Runs this activation, which is new, stopped, or parked at a host call,
    /// until its next yield. If it is parked at a host call then a `pending`
    /// error makes the call fail; its results must otherwise have been
    /// written.
    pub fn resume(&mut self, store: &mut StoreOpaque, pending: Option<Error>) -> Result<Yield> {
        self.parked = None;
        let control = self.control.as_ptr();
        // SAFETY: the activation is not running.
        unsafe {
            (*control).reason = 0;
            (*control).host_succeeded = u8::from(pending.is_none());
        }

        // Install this activation's runtime state. The guard restores
        // everything installed here, even if this unwinds, so that nothing
        // refers to the fiber while it is suspended.
        let guard_range = self
            .fiber
            .stack()
            .guard_range()
            .unwrap_or(core::ptr::null_mut()..core::ptr::null_mut());
        let cx = store.vm_store_context_mut();
        cx.replay_control = Some(VmPtr::from(self.control.as_non_null()));
        let guard_range = core::mem::replace(&mut cx.async_guard_range, guard_range);
        let mpk = self.mpk.map(|mask| {
            let current = mpk::current_mask();
            mpk::allow(mask);
            current
        });
        // SAFETY: the store, which owns the `VMStoreContext`, is exclusively
        // borrowed and outlives the activation.
        unsafe { self.context.0.swap() };
        let installed = Installed {
            store,
            context: &mut self.context.0,
            mpk: &mut self.mpk,
            store_mpk: mpk,
            guard_range,
        };
        // Run the activation as an ordinary call into Wasm runs, except that
        // the entry trampoline is on the fiber rather than beneath this frame.
        // A trap unwinds to it, and the fiber's start trampoline then yields
        // for the last time, reporting that it trapped.
        let fiber = &mut self.fiber;
        let raising = &mut self.raising;
        let mut pending = pending;
        let result = crate::runtime::vm::catch_traps(
            installed.store,
            installed.context,
            CallKind::Core,
            |_caller, _interpreter| {
                // A replayed host call that failed records its error, as a
                // host function does, before the Wasm-to-array trampoline
                // that called it raises the error (see `host_succeeded`).
                if let Some(error) = pending.take() {
                    crate::runtime::vm::record_host_error(error);
                }
                // An activation that stopped before raising an error raises it
                // when it continues.
                if let Some(unwind) = raising.take() {
                    unwind.restore();
                }
                // SAFETY: the fiber's control block and buffers are live, and
                // its runtime state is installed. Finished activations are not
                // resumed.
                let resumed = unsafe { fiber.resume() };
                debug_assert!(resumed.is_ok());
                // SAFETY: the activation has yielded.
                let reason = unsafe { (*control).reason };
                // The error that an activation that stopped is about to raise
                // belongs to it, not to this resumption.
                if reason == RrYield::Stopped as u32 {
                    *raising = PendingUnwind::take();
                }
                reason != RrYield::Trapped as u32
            },
        );
        drop(installed);
        assert_store_does_not_refer_to(store, &self.fiber);
        if cfg!(debug_assertions) {
            assert_only_generated_code(&self.fiber);
        }

        // SAFETY: the activation has yielded, and this reference does not
        // outlive this function.
        let control = unsafe { &*control };
        match RrYield::from_u32(control.reason) {
            Some(RrYield::HostCall) => {
                let callee = control.host_callee.unwrap().as_non_null();
                let objects = store.rr_objects();
                // SAFETY: replay host calls are only reachable through stubs
                // whose context is a `VMArrayCallHostFuncContext`.
                let id = objects.find_func_ref(unsafe {
                    &VMArrayCallHostFuncContext::from_opaque(callee)
                        .as_ref()
                        .func_ref
                })?;
                let func = &objects.funcs[id];
                ensure!(
                    id.is_host()
                        && control.host_values_len >= func.params.len().max(func.results.len()),
                    "invalid replayed host call"
                );
                let values = NonNull::slice_from_raw_parts(
                    control.host_values.unwrap().as_non_null().cast(),
                    control.host_values_len,
                );
                self.parked = Some(Parked {
                    func: id,
                    values: HostValues(SendSyncPtr::from(values)),
                    call: None,
                });
                Ok(Yield::Host(id))
            }
            Some(RrYield::Stopped) => Ok(Yield::Stopped),
            Some(reason @ (RrYield::Returned | RrYield::Trapped)) => {
                self.fiber.finish()?;
                self.returned = reason == RrYield::Returned;
                Ok(Yield::Complete(result))
            }
            None => bail!(
                "replay activation yielded with unknown reason {}",
                control.reason
            ),
        }
    }
}

/// The runtime state of an activation that is running, which this restores
/// when dropped.
struct Installed<'a> {
    store: &'a mut StoreOpaque,
    /// The activation's saved state, which holds the store's while it runs.
    context: &'a mut EntryStoreContext,
    /// The activation's protection mask, which is updated when it yields.
    mpk: &'a mut Option<ProtectionMask>,
    /// The store's protection mask, if the activation has its own.
    store_mpk: Option<ProtectionMask>,
    /// The store's async guard range.
    guard_range: core::ops::Range<*mut u8>,
}

impl Drop for Installed<'_> {
    fn drop(&mut self) {
        // SAFETY: the store, which owns the `VMStoreContext`, is exclusively
        // borrowed, and the activation's state is installed in it.
        unsafe { self.context.swap() };
        if let Some(mask) = self.store_mpk {
            *self.mpk = Some(mpk::current_mask());
            mpk::allow(mask);
        }
        let cx = self.store.vm_store_context_mut();
        cx.async_guard_range = core::mem::replace(
            &mut self.guard_range,
            core::ptr::null_mut()..core::ptr::null_mut(),
        );
        cx.replay_control = None;
    }
}

/// Asserts that nothing in the store's runtime state refers to the stack of
/// an activation that is not running.
///
/// The thread-local state is always checked, as the async fiber path does,
/// since a pointer left in it would make moving the replay to another thread
/// unsound. The store's entry/exit registers are checked only in debug builds:
/// `EntryStoreContext::swap` restores them after every resumption by
/// construction.
fn assert_store_does_not_refer_to(store: &StoreOpaque, fiber: &RawFiber) {
    let range = fiber.stack().range().unwrap();
    #[cfg(feature = "std")]
    crate::runtime::vm::AsyncWasmCallState::assert_current_state_not_in_range(range.clone());
    if cfg!(debug_assertions) {
        let cx = store.vm_store_context();
        // SAFETY: the store is borrowed, so nothing writes to these.
        let registers = unsafe {
            [
                *cx.last_wasm_entry_fp.get(),
                *cx.last_wasm_entry_sp.get(),
                *cx.last_wasm_exit_trampoline_fp.get(),
            ]
        };
        debug_assert!(
            registers.iter().all(|r| !range.contains(r)),
            "the store refers to a suspended replay activation"
        );
    }
}

/// The state of a suspended activation at a checkpoint.
pub(super) struct ActivationImage {
    pub serial: Serial,
    fiber: RawFiberSnapshot,
    control: VMReplayControl,
    context: SendEntryStoreContext,
    mpk: Option<ProtectionMask>,
    parked: Option<Parked>,
    returned: bool,
    raising: Option<RaisingImage>,
    values: TryVec<ValRaw>,
}

/// The error that a stopped activation is about to raise, as an image keeps it:
/// as a trace does, which is all that replay compares. An exception itself is
/// pending in the store, which the checkpoint keeps.
struct RaisingImage(Failure);

impl RaisingImage {
    fn new(unwind: &PendingUnwind) -> Result<Self> {
        match unwind.failure() {
            Some(failure) => Ok(Self(failure?)),
            None => crate::bail_bug!("replay activation stopped while unwinding a panic"),
        }
    }

    fn unwind(&self) -> PendingUnwind {
        PendingUnwind::from_error(match &self.0 {
            Failure::Trap(trap) => Error::from(*trap),
            Failure::Exception => Error::from(crate::ThrownException),
            Failure::Error(message) => format_err!("{message}"),
        })
    }
}

/// Asserts that a suspended activation's stack contains only generated code,
/// beneath the switch routine and above the fiber's start routine, by walking
/// its frame-pointer chain. Code is looked up in the global code registry,
/// which only exists with native signals.
#[cfg(all(has_host_compiler_backend, has_native_signals))]
fn assert_only_generated_code(fiber: &RawFiber) {
    use crate::runtime::vm::{Unwind, UnwindHost};
    let Some((mut pc, mut fp)) = fiber.suspended_frame() else {
        return;
    };
    let range = fiber.stack().range().unwrap();
    loop {
        assert!(
            crate::module::lookup_code(pc).is_some(),
            "replay activation suspended with a host frame at {pc:#x}"
        );
        assert!(
            range.contains(&fp),
            "replay activation has an invalid frame chain"
        );
        // SAFETY: `fp` is a frame pointer of generated code on this stack.
        let (older_pc, older_fp) = unsafe {
            (
                UnwindHost.get_next_older_pc_from_fp(fp),
                *(fp as *const usize).byte_add(UnwindHost.next_older_fp_from_fp_offset()),
            )
        };
        // The start trampoline's caller is the fiber's start routine, whose
        // frame pointer is the initial one rather than a frame on the stack.
        if !range.contains(&older_fp) || older_fp <= fp {
            return;
        }
        (pc, fp) = (older_pc, older_fp);
    }
}

#[cfg(not(all(has_host_compiler_backend, has_native_signals)))]
fn assert_only_generated_code(_: &RawFiber) {}
