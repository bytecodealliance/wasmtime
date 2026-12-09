use super::Protection;
use std::io;
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::OnceLock;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::SystemInformation::GetSystemInfo;

pub(crate) fn page_size() -> usize {
    static PAGE_SIZE: OnceLock<usize> = OnceLock::new();
    *PAGE_SIZE.get_or_init(|| unsafe {
        let mut info = MaybeUninit::uninit();
        GetSystemInfo(info.as_mut_ptr());
        info.assume_init().dwPageSize as usize
    })
}

pub(crate) fn reserve(size: usize) -> io::Result<*mut u8> {
    let ptr = unsafe { VirtualAlloc(ptr::null(), size, MEM_RESERVE, PAGE_NOACCESS) };
    if ptr.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(ptr.cast())
}

pub(crate) unsafe fn release(ptr: *mut u8, _size: usize) -> io::Result<()> {
    if unsafe { VirtualFree(ptr.cast(), 0, MEM_RELEASE) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) unsafe fn commit(ptr: *mut u8, len: usize) -> io::Result<()> {
    if unsafe { VirtualAlloc(ptr.cast(), len, MEM_COMMIT, PAGE_READWRITE) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) unsafe fn protect(ptr: *mut u8, len: usize, prot: Protection) -> io::Result<()> {
    let prot = match prot {
        Protection::Read => PAGE_READONLY,
        Protection::ReadWrite => PAGE_READWRITE,
        Protection::ReadExecute => PAGE_EXECUTE_READ,
    };
    let mut old = 0;
    if unsafe { VirtualProtect(ptr.cast(), len, prot, &mut old) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
