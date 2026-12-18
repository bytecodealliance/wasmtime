use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};
use std::fs::File;
use std::io::Write;
use wasmtime::{Module, Result};

pub(super) fn load_image(image: &[u8], load: impl Fn(File) -> Result<Module>) -> Result<Module> {
    //some hosts allow memfd_create but forbid executable mappings of a memfd
    if let Ok(module) = sealed_memfd(image).and_then(&load) {
        return Ok(module);
    }
    super::load_from_tempfile(image, load)
}

fn sealed_memfd(image: &[u8]) -> Result<File> {
    let fd = memfd_create(
        c"wasmtime-module",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )?;
    let mut file = File::from(fd);
    file.write_all(image)?;
    fcntl_add_seals(
        &file,
        SealFlags::WRITE | SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL,
    )?;
    Ok(file)
}
