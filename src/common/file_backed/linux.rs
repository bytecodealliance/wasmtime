use super::RunTarget;
use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};
use std::fs::File;
use std::io::Write;
use wasmtime::Result;

pub(super) fn load_image(
    image: &[u8],
    load: impl Fn(File) -> Result<RunTarget>,
) -> Result<RunTarget> {
    // Even if memfd_create succeeds, the kernel may deny an executable mapping.
    if let Ok(target) = sealed_memfd(image).and_then(&load) {
        return Ok(target);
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

#[cfg(all(feature = "component-model", not(miri)))]
#[test]
fn file_backed_without_guest_debugging() -> Result<()> {
    use crate::common::RunCommon;
    use clap::Parser;
    use std::path::Path;
    use wasmtime::Engine;

    let mut cli = RunCommon::try_parse_from(["wasmtime", "-Ccache=n", "-Dfile-backed"])?;
    cli.common.ignore_env = true;
    let engine = Engine::new(&cli.common.config(None)?)?;

    for wat in ["(module (func))", "(component (core module (func)))"] {
        let wasm = wat::parse_str(wat)?;
        let target = cli.load_module(&engine, Path::new("guest.wasm"), Some(&wasm))?;
        let image = match &target {
            RunTarget::Core(module) => module.image_range(),
            RunTarget::Component(component) => component.image_range(),
        };

        // Check the inode so this works with both memfd and the tempfile fallback.
        let maps = std::fs::read_to_string("/proc/self/maps")?;
        let start = format!("{:x}-", image.start.addr());
        let inode = maps
            .lines()
            .find(|line| line.starts_with(&start))
            .and_then(|line| line.split_ascii_whitespace().nth(4))
            .expect("missing inode for the compiled image");
        assert_ne!(inode, "0", "expected a file-backed mapping for {wat}");
    }
    Ok(())
}
