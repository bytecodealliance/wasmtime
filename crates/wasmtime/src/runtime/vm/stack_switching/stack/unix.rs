//! The stack layout is expected to look like so:
//!
//!
//! ```text
//! 0xB000 +-----------------------+   <- top of stack (TOS)
//!        | saved RIP             |
//! 0xAff8 +-----------------------+
//!        | saved RBP             |
//! 0xAff0 +-----------------------+
//!        | saved RSP             |
//! 0xAfe8 +-----------------------+   <- beginning of "control context",
//!        | args_capacity         |
//! 0xAfe0 +-----------------------+
//!        | args buffer, size:    |
//!        | (16 * args_capacity)  |
//! 0xAfc0 +-----------------------+   <- below: beginning of usable stack space
//!        |                       |      (16-byte aligned)
//!        |                       |
//!        ~        ...            ~   <- actual native stack space to use
//!        |                       |
//! 0x1000 +-----------------------+
//!        |  guard page           |   <- (not currently enabled)
//! 0x0000 +-----------------------+
//! ```
//!
//! The "control context" indicates how to resume a computation. The layout is
//! determined by Cranelift's stack_switch instruction, which reads and writes
//! these fields. The fields are used as follows, where we distinguish two
//! cases:
//!
//! 1.
//! If the continuation is currently active (i.e., running directly, or ancestor
//! of the running continuation), it stores the PC, RSP, and RBP of the *parent*
//! of the running continuation.
//!
//! 2.
//! If the picture shows a suspended computation, the fields store the PC, RSP,
//! and RBP at the time of the suspension.
//!
//! Note that this design ensures that external tools can construct backtraces
//! in the presence of stack switching by using frame pointers only: The
//! wasmtime_continuation_start trampoline uses the address of the RBP field in the
//! control context (0xAff0 above) as its frame pointer. This means that when
//! passing the wasmtime_continuation_start frame while doing frame pointer walking,
//! the parent of that frame is the last frame in the parent of this
//! continuation.
//!
//! Wasmtime's own mechanism for constructing backtraces also relies on frame
//! pointer chains. However, it understands continuations and does not rely on
//! the trickery outlined here to go from the frames in one continuation to the
//! parent.
//!
//! The args buffer is used as follows: It is used by the array calling
//! trampoline to read and store the arguments and return values of the function
//! running inside the continuation. If this function has m parameters and n
//! return values, then args_capacity is defined as max(m, n) and the size of
//! the args buffer is args_capacity * 16 bytes. The start address (0xAfc0 in
//! the example above, thus assuming args_capacity = 2) is saved as the `data`
//! field of the VMContRef's `args` object.

use core::ptr::NonNull;
use std::io;
use std::ops::Range;
use std::ptr;
#[cfg(asan)]
use std::sync::Mutex;

use crate::prelude::*;
use crate::runtime::vm::{
    VMContext, VMFuncRef, VMHostArray, VMPayloads, ValRaw, VmPtr, host_page_size,
};

#[derive(Debug, PartialEq, Eq)]
pub enum Allocator {
    Mmap,
    Custom,
}

// ASan retains metadata for addresses that have been used as
// stacks. We keep continuation mappings alive and reuse them instead
// to avoid false-positives to arise from the memory subsystem
// choosing to repurpose previous stack space.
#[cfg(asan)]
static ASAN_STACKS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

struct ContinuationStackLayout {
    args_capacity: u32,
    args_data_size: usize,
    dynamic_data_size: usize,
    total_control_size: usize,
    required_stack_size: usize,
}

impl ContinuationStackLayout {
    fn new(
        parameter_count: u32,
        return_value_count: u32,
        gc_refs: bool,
        runtime_headroom: usize,
    ) -> Result<Self> {
        let args_capacity = std::cmp::max(parameter_count, return_value_count);
        let args_data_size = usize::try_from(args_capacity)?
            .checked_mul(std::mem::size_of::<ValRaw>())
            .ok_or_else(|| {
                format_err!(
                    "continuation function type with {args_capacity} args \
                     overflows stack control data size calculation"
                )
            })?;
        // Keep the fixed startup data 16-byte aligned.
        let gc_refs_data_size = if cfg!(feature = "gc") && gc_refs {
            usize::try_from(args_capacity)?
                .checked_add(15)
                .map(|s| s & !15)
                .ok_or_else(|| {
                    format_err!(
                        "continuation function type with {args_capacity} args \
                         overflows stack control data size calculation"
                    )
                })?
        } else {
            0
        };
        let dynamic_data_size = args_data_size
            .checked_add(gc_refs_data_size)
            .ok_or_else(|| {
                format_err!(
                    "continuation function type with {args_capacity} args \
                     overflows stack control data size calculation"
                )
            })?;
        let total_control_size = dynamic_data_size.checked_add(0x40).ok_or_else(|| {
            format_err!(
                "continuation function type with {args_capacity} args \
                 overflows stack control data size calculation"
            )
        })?;
        let required_stack_size = total_control_size
            .checked_add(runtime_headroom)
            .ok_or_else(|| {
                format_err!(
                    "continuation function type with {args_capacity} args \
                     overflows required stack size calculation"
                )
            })?;

        Ok(Self {
            args_capacity,
            args_data_size,
            dynamic_data_size,
            total_control_size,
            required_stack_size,
        })
    }
}

#[derive(Debug)]
#[repr(C)]
pub struct VMContinuationStack {
    // The top of the stack. For stacks allocated by the fiber implementation
    // itself, the base address of the allocation will be `top.sub(len)`.
    // Zero-length, unallocated stacks use a non-null dangling pointer.
    top: VmPtr<u8>,
    // The length of the stack
    len: usize,
    // allocation strategy
    allocator: Allocator,
}

impl VMContinuationStack {
    pub fn new(size: usize) -> io::Result<Self> {
        // Round up our stack size request to the nearest multiple of the
        // page size.
        let page_size = host_page_size();
        let size = size
            .max(page_size)
            .checked_next_multiple_of(page_size)
            .ok_or(io::ErrorKind::OutOfMemory)?;

        unsafe {
            // Add in one page for a guard page and then ask for some memory.
            let mmap_len = size
                .checked_add(page_size)
                .ok_or(io::ErrorKind::OutOfMemory)?;

            #[cfg(asan)]
            if let Some((base, len)) = {
                let mut stacks = ASAN_STACKS.lock().unwrap();
                stacks
                    .iter()
                    .position(|(_, len)| *len == mmap_len)
                    .map(|index| stacks.swap_remove(index))
            } {
                return Ok(Self {
                    top: VmPtr::from(
                        NonNull::new((base as *mut u8).add(len))
                            .expect("a cached continuation stack must have a non-null top"),
                    ),
                    len,
                    allocator: Allocator::Mmap,
                });
            }

            let mmap = rustix::mm::mmap_anonymous(
                ptr::null_mut(),
                mmap_len,
                rustix::mm::ProtFlags::empty(),
                rustix::mm::MapFlags::PRIVATE,
            )?;
            let stack = Self {
                top: VmPtr::from(NonNull::new_unchecked(mmap.cast::<u8>().add(mmap_len))),
                len: mmap_len,
                allocator: Allocator::Mmap,
            };

            rustix::mm::mprotect(
                mmap.cast::<u8>().add(page_size).cast(),
                size,
                rustix::mm::MprotectFlags::READ | rustix::mm::MprotectFlags::WRITE,
            )?;

            Ok(stack)
        }
    }

    pub fn unallocated() -> Self {
        Self {
            top: VmPtr::dangling(),
            len: 0,
            allocator: Allocator::Custom,
        }
    }

    pub fn is_unallocated(&self) -> bool {
        self.len == 0
    }

    pub unsafe fn from_raw_parts(
        base: *mut u8,
        _guard_size: usize,
        len: usize,
    ) -> io::Result<Self> {
        Ok(Self {
            top: VmPtr::from(
                NonNull::new(unsafe { base.add(len) })
                    .expect("a continuation stack's top-of-stack pointer must be non-null"),
            ),
            len,
            allocator: Allocator::Custom,
        })
    }

    pub fn is_from_raw_parts(&self) -> bool {
        self.allocator == Allocator::Custom
    }

    pub fn top(&self) -> Option<*mut u8> {
        Some(self.top.as_ptr())
    }

    pub fn range(&self) -> Option<Range<usize>> {
        let top = self.top.as_ptr();
        let base = unsafe { top.sub(self.len).addr() };
        Some(base..base + self.len)
    }

    #[cfg(asan)]
    pub fn asan_range(&self) -> Option<Range<usize>> {
        let top = self.top.addr().get();
        let bottom = top - self.len;
        let usable_bottom = match self.allocator {
            Allocator::Mmap =>
            // The ASan fiber switch API requires the bounds of
            // the readable and writable stack region, therefore
            // we disregard the guard page here.
            {
                bottom + host_page_size()
            }
            Allocator::Custom => bottom,
        };
        Some(usable_bottom..top)
    }

    pub fn control_context_instruction_pointer(&self) -> usize {
        // See picture at top of this file:
        // RIP is stored 8 bytes below top of stack.
        unsafe {
            let ptr = self.top.as_ptr().sub(8).cast::<usize>();
            *ptr
        }
    }

    pub fn control_context_frame_pointer(&self) -> usize {
        // See picture at top of this file:
        // RBP is stored 16 bytes below top of stack.
        unsafe {
            let ptr = self.top.as_ptr().sub(16).cast::<usize>();
            *ptr
        }
    }

    pub fn control_context_stack_pointer(&self) -> usize {
        // See picture at top of this file:
        // RSP is stored 24 bytes below top of stack.
        unsafe {
            let ptr = self.top.as_ptr().sub(24).cast::<usize>();
            *ptr
        }
    }

    /// This function installs the launchpad for the computation to run on the
    /// fiber, such that executing a `stack_switch` instruction on the stack
    /// actually runs the desired computation.
    ///
    /// Concretely, switching to the stack prepared by this function
    /// causes that we enter `wasmtime_continuation_start`, which then in turn
    /// calls `fiber_start` with  the following arguments:
    /// TOS, func_ref, caller_vmctx, args_ptr, args_capacity
    ///
    /// Note that at this point we also allocate persistent launch storage for
    /// the args buffer and, when `gc_refs` is true, its parallel
    /// GC-reference-marker buffer (see picture at the top of this file).
    /// We define `args_capacity` as the max of parameter and return value count.
    /// Their combined, 16-byte-aligned size `s` is calculated as follows when
    /// `gc_refs` is true:
    /// s = size_of(ValRaw) * `args_capacity`
    ///   + align_up(`args_capacity`, 16),
    ///
    /// Note that this value is used below, and we may have s = 0.
    ///
    /// The layout of the VMContinuationStack near the top of stack (TOS)
    /// *after* running this function is as follows:
    ///
    ///
    ///  Offset from    |
    ///       TOS       | Contents
    ///  ---------------|-------------------------------------------------------
    ///       -0x08     | address of wasmtime_continuation_start function (future PC)
    ///       -0x10     | TOS - 0x10 (future RBP)
    ///       -0x18     | TOS - 0x40 - s (future RSP)
    ///       -0x20     | args_capacity
    ///
    ///
    /// The data stored behind the args buffer is as follows:
    ///
    ///  Offset from    |
    ///       TOS       | Contents
    ///  ---------------|-------------------------------------------------------
    ///       -0x28 - s | func_ref
    ///       -0x30 - s | caller_vmctx
    ///       -0x38 - s | args (of type *mut VMHostArray)
    ///       -0x40 - s | return_value_count
    ///
    /// The saved RSP points at `TOS - 0x40 - s`. On entry,
    /// `wasmtime_continuation_start` pops the four launch-record words, leaving
    /// RSP at `TOS - 0x20 - s`, immediately below the persistent buffers.
    /// Subsequent stack frames grow towards lower addresses and may reuse the
    /// consumed launch-record storage.
    pub fn initialize(
        &self,
        func_ref: *const VMFuncRef,
        caller_vmctx: *mut VMContext,
        args: *mut VMPayloads,
        parameter_count: u32,
        return_value_count: u32,
        gc_refs: bool,
        runtime_headroom: usize,
    ) -> Result<()> {
        let layout = ContinuationStackLayout::new(
            parameter_count,
            return_value_count,
            gc_refs,
            runtime_headroom,
        )?;

        // We must that ensure the control data (fixed header + args
        // buffer) fits within the usable stack space while leaving
        // enough room to enter and run the continuation.
        let usable_len = match self.allocator {
            Allocator::Mmap =>
            // A Mmap allocation includes a guard page, which is
            // not writable. Thus, we subtract the guard page to
            // calculate the effective usable stack space.
            {
                self.len.saturating_sub(host_page_size())
            }
            Allocator::Custom => self.len,
        };
        ensure!(
            layout.total_control_size <= usable_len,
            "continuation function type requires {} bytes of stack control data, \
             which exceeds the {usable_len}-byte usable stack allocation",
            layout.total_control_size,
        );
        ensure!(
            layout.required_stack_size <= usable_len,
            "continuation function type requires {} bytes of stack control data \
             and {runtime_headroom} bytes of runtime headroom, which \
             exceeds the {usable_len}-byte usable stack allocation",
            layout.total_control_size,
        );
        let tos = self.top.as_ptr();

        unsafe {
            let store = |tos_neg_offset, value| {
                let target = tos.sub(tos_neg_offset).cast::<usize>();
                target.write(value)
            };

            let payloads = &mut *args;
            let args_ref = &mut payloads.buffer;
            // The args object must currently be empty.
            debug_assert_eq!(args_ref.capacity, 0);
            debug_assert_eq!(args_ref.length, 0);

            let args_data_ptr = if layout.args_capacity == 0 {
                ptr::null_mut()
            } else {
                tos.sub(0x20 + layout.args_data_size)
            };

            args_ref.capacity = layout.args_capacity;
            args_ref.data = NonNull::new(args_data_ptr).map(VmPtr::from);
            if cfg!(feature = "gc") && gc_refs {
                let data = if layout.args_capacity == 0 {
                    ptr::null_mut()
                } else {
                    tos.sub(0x20 + layout.dynamic_data_size)
                };
                if layout.args_capacity > 0 {
                    data.write_bytes(0, usize::try_from(layout.args_capacity)?);
                }
                payloads.gc_ref_data = NonNull::new(data).map(VmPtr::from);
            }

            let to_store = [
                // Data near top of stack:
                (0x08, wasmtime_continuation_start_address().addr()),
                (0x10, tos.sub(0x10).addr()),
                (0x18, tos.sub(layout.total_control_size).addr()),
                (0x20, usize::try_from(layout.args_capacity)?),
                // Data after the args buffer:
                (0x28 + layout.dynamic_data_size, func_ref.addr()),
                (0x30 + layout.dynamic_data_size, caller_vmctx.addr()),
                (
                    0x38 + layout.dynamic_data_size,
                    (args_ref as *mut VMHostArray).addr(),
                ),
                (
                    0x40 + layout.dynamic_data_size,
                    usize::try_from(return_value_count)?,
                ),
            ];

            for (offset, data) in to_store {
                store(offset, data);
            }
        }

        Ok(())
    }
}

impl Drop for VMContinuationStack {
    #[cfg(asan)]
    fn drop(&mut self) {
        unsafe {
            match self.allocator {
                Allocator::Mmap => {
                    let bottom = self.top.as_ptr().sub(self.len);
                    ASAN_STACKS.lock().unwrap().push((bottom.addr(), self.len))
                }
                Allocator::Custom => {} // It's the creator's responsibility to reclaim the memory.
            }
        }
    }

    #[cfg(not(asan))]
    fn drop(&mut self) {
        unsafe {
            match self.allocator {
                Allocator::Mmap => {
                    let bottom = self.top.as_ptr().sub(self.len);
                    let ret = rustix::mm::munmap(bottom as _, self.len);
                    debug_assert!(ret.is_ok())
                }
                Allocator::Custom => {} // It's the creator's responsibility to reclaim the memory.
            }
        }
    }
}

/// This function is responsible for actually running a wasm function inside a
/// continuation. It is only ever called from `wasmtime_continuation_start`.
unsafe extern "C" fn fiber_start(
    func_ref: *mut VMFuncRef,
    caller_vmctx: *mut VMContext,
    args: *mut VMHostArray,
    return_value_count: u32,
) -> bool {
    unsafe {
        #[cfg(asan)]
        crate::vm::stack_switching::asan::fiber_start_complete(args);

        let func_ref = NonNull::new(func_ref).unwrap();
        let caller_vmxtx = NonNull::new_unchecked(caller_vmctx);
        let args = &mut *args;
        let params_and_returns: NonNull<[ValRaw]> = if args.capacity == 0 {
            NonNull::from(&[])
        } else {
            let data = args
                .data
                .expect("non-empty continuation arguments require an allocated buffer")
                .as_ptr();
            std::slice::from_raw_parts_mut(
                data.cast::<ValRaw>(),
                usize::try_from(args.capacity).unwrap(),
            )
            .into()
        };

        // NOTE(frank-emrich) The usage of the `caller_vmctx` is probably not
        // 100% correct here. Currently, we determine the "caller" vmctx when
        // initializing the fiber stack/continuation (i.e. as part of
        // `cont.new`). However, we may subsequenly `resume` the continuation
        // from a different Wasm instance. The way to fix this would be to make
        // the currently active `VMContext` an additional parameter of
        // `wasmtime_continuation_switch` and pipe it through to this point. However,
        // since the caller vmctx is only really used to access stuff in the
        // underlying `Store`, it's fine to be slightly sloppy about the exact
        // value we set.
        //
        let succeeded = VMFuncRef::array_call(func_ref, None, caller_vmxtx, params_and_returns);

        if succeeded {
            // The array call trampoline should have just written
            // `return_value_count` values to the `args` buffer. Let's reflect
            // that in its length field, to make various bounds checks happy.
            args.length = return_value_count;
        }

        // Note that after this function returns, wasmtime_continuation_start
        // will switch back to the parent stack.
        succeeded
    }
}

cfg_select! {
    target_arch = "x86_64" => {
        mod x86_64;
        use x86_64::*;
    }
    _ => {
        // Note that this should be unreachable: In stack.rs, we currently select
        // the module defined in the current file only if we are on unix AND
        // x86_64.
        compile_error!("the stack switching feature is not supported on this CPU architecture");
    }
}
