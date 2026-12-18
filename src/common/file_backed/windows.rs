use std::fs::File;
use std::os::windows::fs::OpenOptionsExt as _;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_DELETE_ON_CLOSE, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
};

pub(super) fn tempfile() -> std::io::Result<File> {
    // An executable view on Windows needs execute access on the file handle.
    let file = tempfile::Builder::new()
        .disable_cleanup(true)
        .make(|path| {
            File::options()
                .create_new(true)
                .write(true)
                .access_mode(FILE_GENERIC_READ | FILE_GENERIC_WRITE | FILE_GENERIC_EXECUTE)
                .share_mode(0)
                .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                .open(path)
        })?;
    Ok(file.into_file())
}
