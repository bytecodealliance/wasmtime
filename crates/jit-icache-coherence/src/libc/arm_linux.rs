use std::ffi::c_void;
use wasmtime_core::error::Result;

/// See docs on [crate::clear_cache] for a description of what this function is trying to do.
pub(crate) fn clear_cache(ptr: *const c_void, len: usize) -> Result<()> {
    // The kernel's ARM-private `cacheflush(start, end, flags)` system call
    // cleans the data cache and invalidates the instruction cache for the
    // range on all cores. Its number is `__ARM_NR_BASE + 2`, see
    // `arch/arm/include/uapi/asm/unistd.h` in the Linux kernel.
    const ARM_NR_CACHEFLUSH: libc::c_long = 0x0f_0002;
    let start = ptr as usize;
    let end = start + len;
    match unsafe { libc::syscall(ARM_NR_CACHEFLUSH, start, end, 0) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error().into()),
    }
}
