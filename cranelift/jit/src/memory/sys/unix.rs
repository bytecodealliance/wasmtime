use super::Protection;
use std::io;
use std::ptr;
use std::sync::OnceLock;

pub(crate) fn page_size() -> usize {
    static PAGE_SIZE: OnceLock<usize> = OnceLock::new();
    *PAGE_SIZE.get_or_init(|| unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize })
}

pub(crate) fn reserve(size: usize) -> io::Result<*mut u8> {
    let ptr = unsafe {
        libc::mmap(
            ptr::null_mut(),
            size,
            libc::PROT_NONE,
            libc::MAP_PRIVATE | libc::MAP_ANON,
            -1,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(ptr.cast())
}

pub(crate) unsafe fn release(ptr: *mut u8, size: usize) -> io::Result<()> {
    if unsafe { libc::munmap(ptr.cast(), size) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) unsafe fn commit(ptr: *mut u8, len: usize) -> io::Result<()> {
    unsafe { protect(ptr, len, Protection::ReadWrite) }
}

pub(crate) unsafe fn protect(ptr: *mut u8, len: usize, prot: Protection) -> io::Result<()> {
    let prot = match prot {
        Protection::Read => libc::PROT_READ,
        Protection::ReadWrite => libc::PROT_READ | libc::PROT_WRITE,
        Protection::ReadExecute => libc::PROT_READ | libc::PROT_EXEC,
    };
    if unsafe { libc::mprotect(ptr.cast(), len, prot) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
