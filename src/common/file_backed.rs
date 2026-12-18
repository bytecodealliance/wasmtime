use std::fs::File;
use std::io::Write;
use wasmtime::{CodeBuilder, Engine, Module, Result, error::Context as _};

cfg_select! {
    target_os = "linux" => {
        mod linux;
        use linux::load_image;
        use tempfile::tempfile;
    }
    windows => {
        mod windows;
        use windows::tempfile;
        use load_from_tempfile as load_image;
    }
    _ => {
        use tempfile::tempfile;
        use load_from_tempfile as load_image;
    }
}

pub(super) fn compile(engine: &Engine, code: &CodeBuilder<'_>) -> Result<Module> {
    // compile_module uses the compilation cache when enabled
    let image = code.compile_module()?.serialize()?;
    load_image(&image, |file| {
        // SAFETY: the file is private and contains only this engine's compiled image. Nothing writes to it once we hand it to Wasmtime.
        unsafe { Module::deserialize_open_file(engine, file) }
    })
}

fn load_from_tempfile(image: &[u8], load: impl FnOnce(File) -> Result<Module>) -> Result<Module> {
    let mut file = tempfile().context("failed to create a temporary module file")?;
    file.write_all(image)?;
    load(file).context("failed to map the temporary module file")
}
