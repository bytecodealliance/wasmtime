use crate::{RunResult, RuntimeFiberStack};
use alloc::boxed::Box;
use std::cell::Cell;
use std::ffi::c_void;
use std::io;
use std::mem::needs_drop;
use std::ops::Range;
use std::ptr;
use wasmtime_environ::prelude::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::*;

/// Raw fibers on top of Windows fibers.
pub(crate) mod raw;

pub type Error = io::Error;

#[derive(Debug)]
pub struct FiberStack {
    pub(crate) size: usize,
    // Windows allocates a fiber's stack when creating the fiber, so its
    // location is only known while a raw fiber owns it. See `windows/raw.rs`.
    pub(crate) raw_range: Option<Range<usize>>,
}

impl FiberStack {
    pub fn new(size: usize, zeroed: bool) -> io::Result<Self> {
        // We don't support fiber stack zeroing on windows.
        let _ = zeroed;

        Ok(Self {
            size,
            raw_range: None,
        })
    }

    pub unsafe fn from_raw_parts(
        _base: *mut u8,
        _guard_size: usize,
        _len: usize,
    ) -> io::Result<Self> {
        Err(io::Error::from_raw_os_error(ERROR_NOT_SUPPORTED as i32))
    }

    pub fn is_from_raw_parts(&self) -> bool {
        false
    }

    pub fn from_custom(_custom: Box<dyn RuntimeFiberStack>) -> io::Result<Self> {
        Err(io::Error::from_raw_os_error(ERROR_NOT_SUPPORTED as i32))
    }

    pub fn top(&self) -> Option<*mut u8> {
        Some(self.raw_range.as_ref()?.end as *mut u8)
    }

    pub fn range(&self) -> Option<Range<usize>> {
        self.raw_range.clone()
    }

    pub fn guard_range(&self) -> Option<Range<*mut u8>> {
        None
    }
}

pub struct Fiber {
    fiber: *mut c_void,
    state: Box<StartState>,
}

pub struct Suspend {
    state: *const StartState,
}

struct StartState {
    parent: Cell<*mut c_void>,
    initial_closure: Cell<*mut u8>,
    result_location: Cell<*const u8>,
}

pub(crate) const FIBER_FLAG_FLOAT_SWITCH: u32 = 1;

unsafe extern "C" {
    #[wasmtime_versioned_export_macros::versioned_link]
    fn wasmtime_fiber_get_current() -> *mut c_void;
}

/// Sets the current fiber's stack guarantee.
pub(crate) unsafe fn set_stack_guarantee() {
    unsafe {
        // Set the stack guarantee to be consistent with what Rust expects for threads
        // This value is taken from:
        // https://github.com/rust-lang/rust/blob/0d97f7a96877a96015d70ece41ad08bb7af12377/library/std/src/sys/windows/stack_overflow.rs
        if SetThreadStackGuarantee(&mut 0x5000) == 0 {
            panic!("failed to set fiber stack guarantee");
        }
    }
}

/// Calls `f` with the current fiber, first converting the current thread into
/// a fiber, and back again afterwards, if it is not one already.
pub(crate) unsafe fn with_current_fiber(f: impl FnOnce(*mut c_void)) {
    unsafe {
        let is_fiber = IsThreadAFiber() != 0;
        let parent_fiber = if is_fiber {
            wasmtime_fiber_get_current()
        } else {
            // Newer Rust versions use fiber local storage to register an internal hook that
            // calls thread locals' destructors on thread exit.
            // This has a limitation: the hook only runs in a regular thread (not in a fiber).
            // We convert back into a thread once execution returns to this function,
            // but we must also ensure that the hook is registered before converting into a fiber.
            // Otherwise, a different fiber could be the first to register the hook,
            // causing the hook to be called (and skipped) prematurely when that fiber is deleted.
            struct Guard;

            impl Drop for Guard {
                fn drop(&mut self) {}
            }
            assert!(needs_drop::<Guard>());
            thread_local!(static GUARD: Guard = Guard);
            GUARD.with(|_g| {});
            ConvertThreadToFiber(ptr::null_mut())
        };
        assert!(
            !parent_fiber.is_null(),
            "failed to make current thread a fiber"
        );
        f(parent_fiber);
        if !is_fiber {
            let res = ConvertFiberToThread();
            assert!(res != 0, "failed to convert main thread back");
        }
    }
}

/// Deletes a fiber which is not running.
pub(crate) unsafe fn delete_fiber(fiber: *mut c_void) {
    unsafe {
        let is_fiber = IsThreadAFiber() != 0;
        if !is_fiber {
            // DeleteFiber runs FLS destructors. Make those destructors
            // observe a fiber so Rust does not run thread-local cleanup
            // for the live thread.
            let fiber = ConvertThreadToFiber(ptr::null_mut());
            assert!(!fiber.is_null(), "failed to make current thread a fiber");
        }
        DeleteFiber(fiber);
        if !is_fiber {
            let res = ConvertFiberToThread();
            assert!(res != 0, "failed to convert main thread back");
        }
    }
}

unsafe extern "system" fn fiber_start<F, A, B, C>(data: *mut c_void)
where
    F: FnOnce(A, &mut super::Suspend<A, B, C>) -> C,
{
    unsafe {
        set_stack_guarantee();

        let state = data.cast::<StartState>();
        // Move the closure out of its box right away so the box is freed
        // here: this function never returns (it ends by switching back to
        // the parent fiber), so a box still alive at its end would leak.
        let func = *Box::from_raw((*state).initial_closure.get().cast::<F>());
        (*state).initial_closure.set(ptr::null_mut());
        let suspend = Suspend { state };
        let initial = suspend.take_resume::<A, B, C>();
        let suspend = super::Suspend::<A, B, C>::execute(suspend, initial, func);

        let parent = (*suspend.state).parent.get();
        debug_assert!(!parent.is_null());

        // Technically this means that this function `fiber_start` never
        // returns, but that's how the fibers API works on Windows it seems.
        SwitchToFiber(parent);
    }
}

impl Fiber {
    pub fn new<F, A, B, C>(stack: &FiberStack, func: F) -> Result<Self>
    where
        F: FnOnce(A, &mut super::Suspend<A, B, C>) -> C,
    {
        unsafe {
            let state = Box::new(StartState {
                initial_closure: Cell::new(Box::into_raw(try_new(func)?).cast()),
                parent: Cell::new(ptr::null_mut()),
                result_location: Cell::new(ptr::null()),
            });

            let fiber = CreateFiberEx(
                0,
                stack.size,
                FIBER_FLAG_FLOAT_SWITCH,
                Some(fiber_start::<F, A, B, C>),
                &*state as *const StartState as *mut _,
            );

            if fiber.is_null() {
                drop(Box::from_raw(state.initial_closure.get().cast::<F>()));
                return Err(io::Error::last_os_error().into());
            }

            Ok(Self { fiber, state })
        }
    }

    pub(crate) fn resume<A, B, C>(&self, _stack: &FiberStack, result: &Cell<RunResult<A, B, C>>) {
        unsafe {
            with_current_fiber(|parent_fiber| {
                self.state
                    .result_location
                    .set(result as *const _ as *const _);
                self.state.parent.set(parent_fiber);
                SwitchToFiber(self.fiber);
                self.state.parent.set(ptr::null_mut());
                self.state.result_location.set(ptr::null());
            });
        }
    }

    pub(crate) unsafe fn drop<A, B, C>(&mut self) {}
}

impl Drop for Fiber {
    fn drop(&mut self) {
        unsafe {
            delete_fiber(self.fiber);
        }
    }
}

impl Suspend {
    pub(crate) fn switch<A, B, C>(&self, result: RunResult<A, B, C>) -> A {
        unsafe {
            (*self.result_location::<A, B, C>()).set(result);
            debug_assert!(IsThreadAFiber() != 0);
            let parent = (*self.state).parent.get();
            debug_assert!(!parent.is_null());
            SwitchToFiber(parent);
            self.take_resume::<A, B, C>()
        }
    }

    pub(crate) fn start_exit<A, B, C>(&mut self, result: RunResult<A, B, C>) {
        unsafe {
            (*self.result_location::<A, B, C>()).set(result);
        }
    }

    unsafe fn take_resume<A, B, C>(&self) -> A {
        unsafe {
            match (*self.result_location::<A, B, C>()).replace(RunResult::Executing) {
                RunResult::Resuming(val) => val,
                _ => panic!("not in resuming state"),
            }
        }
    }

    unsafe fn result_location<A, B, C>(&self) -> *const Cell<RunResult<A, B, C>> {
        unsafe {
            let ret = (*self.state)
                .result_location
                .get()
                .cast::<Cell<RunResult<A, B, C>>>();
            assert!(!ret.is_null());
            return ret;
        }
    }
}
