use crate::TableType;
use crate::prelude::*;
use crate::runtime::vm::LibcallEffectsRef;
use crate::runtime::vm::{Imports, ModuleRuntimeInfo, OnDemandInstanceAllocator};
use crate::store::{AllocateInstanceKind, InstanceId, StoreOpaque, StoreResourceLimiter};
use alloc::sync::Arc;
use wasmtime_environ::StaticModuleIndex;
use wasmtime_environ::{EntityIndex, Module, TypeTrace};

pub async fn create_table(
    store: &mut StoreOpaque,
    effects: LibcallEffectsRef,
    limiter: Option<&mut StoreResourceLimiter<'_>>,
    table: &TableType,
) -> Result<InstanceId> {
    let mut module = Module::new(StaticModuleIndex::from_u32(0));

    let wasmtime_table = *table.wasmtime_table();

    debug_assert!(
        wasmtime_table.ref_type.is_canonicalized_for_runtime_usage(),
        "should be canonicalized for runtime usage: {:?}",
        wasmtime_table.ref_type
    );

    let table_id = module.tables.push(wasmtime_table)?;
    module.table_initialization.push(Default::default())?;

    // TODO: can this `exports.insert` get removed?
    let name = module.strings.insert("")?;
    module.exports.insert(name, EntityIndex::Table(table_id))?;

    let imports = Imports::default();

    let runtime_info = ModuleRuntimeInfo::bare_with_registered_types(
        try_new::<Arc<_>>(module)?,
        store.engine(),
        table.element().clone().into_registered_type(),
    )?;

    unsafe {
        let allocator =
            OnDemandInstanceAllocator::new(store.engine().config().mem_creator.clone(), 0, false);
        store
            .allocate_instance(
                effects,
                limiter,
                AllocateInstanceKind::Dummy {
                    allocator: &allocator,
                },
                &runtime_info,
                imports,
            )
            .await
    }
}
