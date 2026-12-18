//! Replaying core object construction. Host functions become stubs, and
//! modules are compiled from the bytecode that the embedder provides.

use super::super::*;
use super::Trampolines;
use crate::runtime::vm::LibcallEffectsRef;
use crate::{
    Extern, FuncType, Global, GlobalType, HeapType, Instance, MemoryType, Module, Mutability, Ref,
    RefType, StoreContextMut, Table, TableType,
};
use objects::{EntityId, GlobalId, MemoryId, RecordedInstance, RecordedModule, TableId};
use wasmtime_environ::{EntityIndex, Initializer};

/// Replays records of object construction, each with the method for its tag.
pub(super) struct Init<'a> {
    pub store: StoreContextMut<'a, ()>,
    pub trampolines: &'a Trampolines,
    pub bytecode: &'a super::Bytecode,
}

impl Init<'_> {
    fn objects(&self) -> &Objects {
        self.store.0.rr_objects()
    }

    /// Replays a `HOST` record, creating a stub for the host function.
    pub fn host(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let n = body.u32()?;
        let codec::FuncTypeKind::Inline = body.decode()?;
        let params = body.kinds()?;
        let results = body.kinds()?;
        body.end()?;
        check_id(FuncId::Host(n), self.objects().next_host())?;
        let tys = |kinds: &[Kind]| kinds.iter().map(|k| k.ty()).collect::<Result<Vec<_>>>();
        let ty = FuncType::new(self.store.engine(), tys(&params)?, tys(&results)?);
        let func = self.trampolines.host_stub(self.store.0, ty)?;
        self.store
            .0
            .rr_with_session(|store, session| session.objects.add_host_func(store, func))?;
        Ok(())
    }

    /// Replays a `MODULE` record, compiling the module from its bytecode.
    pub fn module(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let id: RecordedModule = body.decode()?;
        let checksum: Checksum = body.decode()?;
        let wasm = match body.decode()? {
            codec::ModuleSource::Provided => self.bytecode.get(&checksum)?,
            codec::ModuleSource::Embedded => {
                let wasm = body.blob()?.rest();
                ensure!(
                    *wasmtime_environ::WasmChecksum::from_binary(wasm, true) == checksum,
                    "embedded module does not match its checksum in trace"
                );
                wasm
            }
        };
        body.end()?;
        check_id(id, self.objects().modules.next_key())?;
        let module = compile_module(self.store.engine(), wasm)?;
        self.store.0.rr_session().objects.modules.push(module)?;
        Ok(())
    }

    /// Replays a `GLOBAL` record.
    pub fn global(&mut self, body: &mut Reader<'_>) -> Result<()> {
        let n = body.u32()?;
        let kind = body.decode::<Kind>()?;
        let mutability = if body.bool()? {
            Mutability::Var
        } else {
            Mutability::Const
        };
        let value = body.value(kind, self.objects())?;
        body.end()?;
        check_id(EntityId::Host(n), self.objects().globals.next_host())?;
        // `Global::new` registers the global, as it did when recorded.
        Global::new(
            &mut self.store,
            GlobalType::new(kind.ty()?, mutability),
            value,
        )?;
        Ok(())
    }

    /// Replays a `MEMORY` record.
    pub fn memory(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
        let n = body.u32()?;
        let memory64 = body.bool()?;
        let page_size_log2 = body.u8()?;
        let (min, max) = body.limits()?;
        body.end()?;
        check_id(EntityId::Host(n), self.objects().memories.next_host())?;
        let ty = MemoryType::builder()
            .memory64(memory64)
            .min(min)
            .max(max)
            .page_size_log2(page_size_log2)
            .build()?;
        // `Memory::new` registers the memory, as it did when recorded.
        Memory::new_(&mut self.store, effects, ty)?;
        Ok(())
    }

    /// Replays a `TABLE` record.
    pub fn table(&mut self, effects: LibcallEffectsRef, body: &mut Reader<'_>) -> Result<()> {
        let n = body.u32()?;
        let Kind::FuncRef { nullable } = body.decode()? else {
            bail!("invalid table type in trace");
        };
        let table64 = body.bool()?;
        let (min, max) = body.limits()?;
        let init = Ref::Func(self.objects().decode_ref(body.decode()?)?);
        body.end()?;
        check_id(EntityId::Host(n), self.objects().tables.next_host())?;
        let element = RefType::new(nullable, HeapType::Func);
        let ty = if table64 {
            TableType::new64(element, min, max)?
        } else {
            TableType::new(
                element,
                u32::try_from(min)?,
                max.map(u32::try_from).transpose()?,
            )?
        };
        // `Table::new` registers the table, as it did when recorded.
        Table::new_(&mut self.store, effects, ty, init)?;
        Ok(())
    }

    /// Replays an `INSTANCE` record, returning the instance and the ID of its
    /// startup function, if it needs startup, which a separate activation
    /// runs.
    pub fn instance(
        &mut self,
        effects: LibcallEffectsRef,
        body: &mut Reader<'_>,
    ) -> Result<(Instance, Option<FuncId>)> {
        let id: RecordedInstance = body.decode()?;
        check_id(id, self.objects().instances.next_key())?;
        let objects = self.objects();
        let module = objects
            .modules
            .get(body.decode()?)
            .ok_or_else(|| format_err!("invalid module ID in trace"))?
            .clone();
        let mut imports = TryVec::new();
        for initializer in &module.env_module().initializers {
            let Initializer::Import { index, .. } = *initializer;
            imports.push(match index {
                EntityIndex::Function(_) => Extern::Func(objects.referable_func(body.decode()?)?),
                EntityIndex::Memory(_) => {
                    Extern::Memory(objects.memories.get_recorded(body.decode::<MemoryId>()?)?)
                }
                EntityIndex::Table(_) => {
                    Extern::Table(objects.tables.get_recorded(body.decode::<TableId>()?)?)
                }
                EntityIndex::Global(_) => {
                    Extern::Global(objects.globals.get_recorded(body.decode::<GlobalId>()?)?)
                }
                EntityIndex::Tag(_) => bail!("unsupported import in trace"),
            })?;
        }
        body.end()?;
        // This registers the instance, as when it was recorded. Its startup is
        // recorded as a call, which is replayed as any other.
        let (instance, needs_startup) =
            Instance::new_unstarted(&mut self.store, effects, &module, &imports)?;
        Ok((instance, needs_startup.then_some(FuncId::Startup(id))))
    }
}

fn check_id<T: PartialEq>(recorded: T, actual: T) -> Result<()> {
    ensure!(recorded == actual, "invalid object ID in trace");
    Ok(())
}

#[cfg(any(feature = "cranelift", feature = "winch"))]
pub(super) fn compile_module(engine: &Engine, wasm: &[u8]) -> Result<Module> {
    Module::from_binary(engine, wasm)
}

#[cfg(not(any(feature = "cranelift", feature = "winch")))]
pub(super) fn compile_module(_engine: &Engine, _wasm: &[u8]) -> Result<Module> {
    bail!("replay requires a compiler")
}
