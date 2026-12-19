use crate::engine::serialization;
use crate::instantiate::{module_functions, validate_module_functions};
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
    /// execution using [`Module::from_artifact`] or `Component::from_artifact`.
    ///
    /// This validates the format and function metadata needed for inspection,
    /// but does not establish whether the artifact is safe to execute.
    pub fn deserialize(engine: &Engine, bytes: impl AsRef<[u8]>) -> Result<Self> {
        let bytes = bytes.as_ref();
        let kind = match Engine::detect_precompiled(bytes) {
            Some(Precompiled::Module) => ObjectKind::Module,
            #[cfg(feature = "component-model")]
            Some(Precompiled::Component) => ObjectKind::Component,
            _ => bail!("unsupported precompiled artifact"),
        };
        serialization::check_format(&engine.config().module_version, bytes, &kind)?;
        let mmap = MmapVec::from_slice_with_alignment(bytes, engine.required_code_alignment())?;
        let code = CodeMemory::new(engine, mmap)?;
        let info = match kind {
            ObjectKind::Module => {
                let (info, table, types) = postcard::from_bytes(code.wasmtime_info())?;
                validate_module_functions(&info, &table, &code)?;
                ArtifactInfo::Module((info, table, types))
            }
            #[cfg(feature = "component-model")]
            ObjectKind::Component => {
                let artifacts: ComponentArtifacts = postcard::from_bytes(code.wasmtime_info())?;
                for info in artifacts.static_modules.values() {
                    validate_module_functions(info, &artifacts.table, &code)?;
                }
                ArtifactInfo::Component(artifacts)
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

    pub(crate) unsafe fn into_module(self) -> Result<Module> {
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
    pub(crate) unsafe fn into_component(self) -> Result<crate::component::Component> {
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
