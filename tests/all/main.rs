#![cfg_attr(miri, allow(dead_code, unused_imports))]

use wasmtime::Result;

mod arrays;
mod async_functions;
mod async_table_capacity;
mod br_table;
mod call_hook;
mod cli_tests;
mod compile_time_builtins;
mod component_model;
mod coredump;
mod cross_engine;
mod custom_code_memory;
mod debug;
mod debug_component;
mod defaults;
mod engine;
mod epoch_interruption;
mod eqref;
mod exceptions;
mod exnrefs;
mod externals;
mod fuel;
mod func;
mod funcref;
mod gc;
mod globals;
#[cfg(feature = "gdbstub")]
mod guest_debug;
mod host_funcs;
mod i31ref;
mod iloop;
mod import_calling_export;
mod import_indexes;
mod instance;
mod intrinsics;
mod invoke_func_via_table;
mod limits;
mod linker;
mod memory;
mod memory_creator;
mod missing_async;
mod mmu_interruption;
mod module;
mod module_serialize;
mod name;
mod native_backtrace;
mod native_debug;
mod noextern;
mod piped_tests;
mod pooling_allocator;
mod profiling;
mod pulley;
// Replay requires a native compiler backend for use of raw fibers, and
// also raw fibers don't support asan. Miri runs Wasm with Pulley, which is not
// native.
#[cfg(all(
    feature = "rr",
    not(asan),
    not(miri),
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "s390x"
    )
))]
mod record_replay;
mod relocs;
mod stack_creator;
mod stack_overflow;
#[cfg(all(
    feature = "stack-switching",
    target_os = "linux",
    target_arch = "x86_64"
))]
mod stack_switching;
mod store;
mod structs;
mod table;
mod tags;
mod threads;
mod traps;
mod types;
mod unrooted;
mod wait_notify;
mod winch_engine_features;
mod winch_tail_calls;

/// A helper to compile a module in a new store with reference types enabled.
pub(crate) fn ref_types_module(
    use_epochs: bool,
    source: &str,
) -> wasmtime::Result<(wasmtime::Store<()>, wasmtime::Module)> {
    use wasmtime::*;

    let _ = env_logger::try_init();

    let mut config = Config::new();
    config.wasm_reference_types(true);

    config.wasm_tail_call(true);

    if use_epochs {
        config.epoch_interruption(true);
    }

    let engine = Engine::new(&config)?;
    let mut store = Store::new(&engine, ());
    if use_epochs {
        store.set_epoch_deadline(1);
    }

    let module = Module::new(&engine, source)?;

    Ok((store, module))
}

/// A helper determining whether the pooling allocator tests should be skipped.
pub(crate) fn skip_pooling_allocator_tests() -> bool {
    // There are a couple of issues when running the pooling allocator tests under QEMU:
    // - high memory usage that may exceed the limits imposed by the environment (e.g. CI)
    // - https://github.com/bytecodealliance/wasmtime/pull/2518#issuecomment-747280133
    no_hog_memory()
}

/// Whether tests that hog memory should be skipped.
pub(crate) fn no_hog_memory() -> bool {
    std::env::var("WASMTIME_TEST_NO_HOG_MEMORY").is_ok()
}

/// Get the default pooling allocator configuration for tests, which is a
/// smaller pool than the normal default.
pub(crate) fn small_pool_config() -> wasmtime::PoolingAllocationConfig {
    let mut config = wasmtime::PoolingAllocationConfig::new();

    config.total_memories(1);
    config.max_memory_size(1 << 16);
    config.total_tables(1);
    config.table_elements(10);

    // When testing, we may choose to start with MPK force-enabled to ensure
    // we use that functionality.
    if std::env::var("WASMTIME_TEST_FORCE_MPK").is_ok() {
        config.memory_protection_keys(wasmtime::Enabled::No);
    }

    config.total_stacks(1);

    config
}

pub(crate) fn gc_store() -> Result<wasmtime::Store<()>> {
    Ok(wasmtime::Store::new(&gc_engine()?, ()))
}

/// A helper to create an engine with GC enabled.
pub(crate) fn gc_engine() -> Result<wasmtime::Engine> {
    let _ = env_logger::try_init();

    let mut config = wasmtime::Config::new();
    config.wasm_function_references(true);
    config.wasm_gc(true);

    wasmtime::Engine::new(&config)
}

trait ErrorExt {
    fn assert_contains(&self, msg: &str);
}

impl ErrorExt for wasmtime::Error {
    fn assert_contains(&self, msg: &str) {
        if self.chain().any(|e| e.to_string().contains(msg)) {
            return;
        }

        panic!("failed to find:\n{msg}\n\nwithin error message:\n{self:?}")
    }
}
