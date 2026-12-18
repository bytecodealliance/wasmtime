use super::RunTarget;
use std::fs::File;
use std::io::Write;
#[cfg(feature = "component-model")]
use wasmtime::component::Component;
use wasmtime::{Engine, Module, Result, error::Context as _};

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

pub(super) fn reload(engine: &Engine, target: RunTarget) -> Result<RunTarget> {
    //Drop the original before writing the file to avoid a third copy of the guest's data segments during the reload.
    match target {
        RunTarget::Core(module) => {
            let image = module.serialize()?;
            drop(module);

            load_image(&image, |file| {
                // SAFETY: This private file contains the module we just serialized, we won't write to it again.
                let module = unsafe { Module::deserialize_open_file(engine, file)? };
                Ok(RunTarget::Core(module))
            })
        }
        #[cfg(feature = "component-model")]
        RunTarget::Component(component) => {
            let image = component.serialize()?;
            drop(component);

            load_image(&image, |file| {
                // SAFETY: As above, we own the file and won't change the serialized component after mapping it.
                let component = unsafe { Component::deserialize_open_file(engine, file)? };
                Ok(RunTarget::Component(component))
            })
        }
    }
}

fn load_from_tempfile(
    image: &[u8],
    load: impl FnOnce(File) -> Result<RunTarget>,
) -> Result<RunTarget> {
    let mut file = tempfile().context("failed to create a temporary file for compiled Wasm")?;
    file.write_all(image)?;
    load(file).context("failed to map the temporary file for compiled Wasm")
}
