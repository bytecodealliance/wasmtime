use crate::engine::serialization;
use crate::instantiate::module_functions;
use crate::prelude::*;
use crate::runtime::vm::MmapVec;
use crate::{CodeMemory, Engine, Module, ModuleFunction, Precompiled};
use alloc::sync::Arc;
#[cfg(feature = "component-model")]
use wasmtime_environ::component::ComponentArtifacts;
use wasmtime_environ::{CompiledFunctionsTable, CompiledModuleInfo, ModuleTypes, ObjectKind};

/// Precompiled Wasm code and metadata that can be inspected without making
/// code executable, including for targets other than the native host.
///
/// To load the artifact for execution, use [`Module::from_artifact`] or,
/// with component model support enabled, `Component::from_artifact`.
pub struct CodeArtifact {
    engine: Engine,
    code: CodeMemory,
    info: ArtifactInfo,
}

enum ArtifactInfo {
    Module((CompiledModuleInfo, CompiledFunctionsTable, ModuleTypes)),
    #[cfg(feature = "component-model")]
    Component(ComponentArtifacts),
}

impl CodeArtifact {
    /// Read a precompiled module or component without publishing its code.
    ///
    /// The engine's artifact version policy applies, but its target and
    /// compilation settings are only checked when preparing the artifact for
    /// execution.
    ///
    /// # Safety
    ///
    /// The bytes must be a trusted artifact produced by a compatible version of
    /// Wasmtime, as required by [`Module::deserialize`]. This method does not
    /// validate all of the artifact's contents.
    pub unsafe fn deserialize(engine: &Engine, bytes: impl AsRef<[u8]>) -> Result<Self> {
        let bytes = bytes.as_ref();
        let kind = match Engine::detect_precompiled(bytes) {
            Some(Precompiled::Module) => ObjectKind::Module,
            #[cfg(feature = "component-model")]
            Some(Precompiled::Component) => ObjectKind::Component,
            _ => bail!("unsupported precompiled artifact"),
        };
        serialization::check_format(engine, bytes, &kind)?;
        let mmap = MmapVec::from_slice_with_alignment(bytes, engine.required_code_alignment())?;
        let code = CodeMemory::new_for_inspection(engine, mmap)?;
        let info = match kind {
            ObjectKind::Module => ArtifactInfo::Module(postcard::from_bytes(code.wasmtime_info())?),
            #[cfg(feature = "component-model")]
            ObjectKind::Component => {
                ArtifactInfo::Component(postcard::from_bytes(code.wasmtime_info())?)
            }
            #[cfg(not(feature = "component-model"))]
            ObjectKind::Component => unreachable!(),
        };
        Ok(Self {
            engine: engine.clone(),
            code,
            info,
        })
    }

    /// Get the bytes of the compiled code, relative to the artifact's text section.
    pub fn text(&self) -> &[u8] {
        self.code.text()
    }

    /// Get the module and function indices, names, and ranges in [`Self::text`]
    /// for the artifact's defined Wasm functions.
    pub fn functions(&self) -> impl Iterator<Item = ModuleFunction> + '_ {
        let (module, table) = match &self.info {
            ArtifactInfo::Module((info, table, _)) => (Some(info), table),
            #[cfg(feature = "component-model")]
            ArtifactInfo::Component(artifacts) => (None, &artifacts.table),
        };
        let modules = module.into_iter();
        #[cfg(feature = "component-model")]
        let modules = modules.chain(
            match &self.info {
                ArtifactInfo::Module(_) => None,
                ArtifactInfo::Component(artifacts) => Some(artifacts.static_modules.values()),
            }
            .into_iter()
            .flatten(),
        );
        modules.flat_map(|info| {
            module_functions(
                &info.module,
                table,
                &info.func_names,
                self.code.func_name_data(),
            )
        })
    }

    /// Get the mapping from compiled code offsets to original Wasm byte offsets,
    /// if the artifact was compiled with address maps enabled.
    pub fn address_map(&self) -> Option<impl Iterator<Item = (usize, Option<u32>)> + '_> {
        Some(
            wasmtime_environ::iterate_address_map(self.code.address_map_data())?
                .map(|(offset, pos)| (offset as usize, pos.file_offset())),
        )
    }

    pub(crate) fn into_module(self) -> Result<Module> {
        let Self { engine, code, info } = self;
        let info = match info {
            ArtifactInfo::Module(info) => info,
            #[cfg(feature = "component-model")]
            ArtifactInfo::Component(_) => bail!("expected a precompiled module"),
        };
        let code = publish(&engine, code, ObjectKind::Module)?;
        Module::from_parts(&engine, code, Some(info))
    }

    #[cfg(feature = "component-model")]
    pub(crate) fn into_component(self) -> Result<crate::component::Component> {
        let Self { engine, code, info } = self;
        let ArtifactInfo::Component(info) = info else {
            bail!("expected a precompiled component");
        };
        let code = publish(&engine, code, ObjectKind::Component)?;
        crate::component::Component::from_parts(&engine, code, Some(info))
    }
}

fn publish(engine: &Engine, mut code: CodeMemory, kind: ObjectKind) -> Result<Arc<CodeMemory>> {
    engine.check_code_compatible(code.mmap(), kind)?;
    code.publish()?;
    Ok(try_new(code)?)
}

#[cfg(all(test, feature = "cranelift", feature = "wat", not(miri)))]
mod tests {
    use super::*;
    use crate::{Instance, Store};

    #[test]
    fn loads_module_for_execution() -> Result<()> {
        let engine = Engine::default();
        let bytes = engine
            .precompile_module(b"(module (func (export \"run\") (result i32) i32.const 42))")?;
        // SAFETY: Wasmtime produced these bytes immediately above.
        let artifact = unsafe { CodeArtifact::deserialize(&engine, &bytes)? };
        let module = Module::from_artifact(artifact)?;
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[])?;
        let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
        assert_eq!(run.call(&mut store, ())?, 42);
        Ok(())
    }

    #[test]
    #[cfg(feature = "component-model")]
    fn loads_component_for_instantiation() -> Result<()> {
        use crate::component::{Component, Linker};

        let engine = Engine::default();
        let bytes = engine.precompile_component(b"(component)")?;
        // SAFETY: Wasmtime produced these bytes immediately above.
        let artifact = unsafe { CodeArtifact::deserialize(&engine, &bytes)? };
        assert!(Module::from_artifact(artifact).is_err());
        // SAFETY: Wasmtime produced these bytes immediately above.
        let artifact = unsafe { CodeArtifact::deserialize(&engine, &bytes)? };
        let component = Component::from_artifact(artifact)?;
        let mut store = Store::new(&engine, ());
        Linker::new(&engine).instantiate(&mut store, &component)?;
        Ok(())
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn inspects_foreign_artifact_but_does_not_load_it_for_execution() -> Result<()> {
        let target = if cfg!(target_os = "windows") {
            "x86_64-unknown-linux-gnu"
        } else {
            "x86_64-pc-windows-msvc"
        };
        let engine = Engine::new(crate::Config::new().target(target)?)?;
        let bytes = engine.precompile_module(
            b"(module (func $test (export \"run\") (result i32) i32.const 42))",
        )?;
        // SAFETY: Wasmtime produced these bytes immediately above.
        let artifact = unsafe { CodeArtifact::deserialize(&engine, &bytes)? };
        assert_eq!(artifact.functions().count(), 1);
        assert!(Module::from_artifact(artifact).is_err());

        let host = Engine::default();
        // SAFETY: Wasmtime produced these bytes immediately above.
        let artifact = unsafe { CodeArtifact::deserialize(&host, &bytes)? };
        assert!(Module::from_artifact(artifact).is_err());
        Ok(())
    }
}
