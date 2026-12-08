//! Regression test: running wasm from a `signals_based_traps(false)` engine
//! before any trap handler is installed must not prevent a later default
//! engine's traps from being caught on the same thread. Previously on macOS the
//! thread was never registered with the mach exception port and the process
//! crashed.
//!
//! This is its own binary since trap-handler state is process-global.

use wasmtime::Result;
use wasmtime::{Config, Engine, Instance, Module, Store, Trap};

const WAT: &str = r#"
    (module
        (memory 1)
        (func (export "load") (param i32) (result i32)
            (i32.load (local.get 0)))
    )
"#;

fn run_oob_load(engine: &Engine) -> Result<Trap> {
    let module = Module::new(engine, WAT)?;
    let mut store = Store::new(engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;
    let load = instance.get_typed_func::<i32, i32>(&mut store, "load")?;
    assert_eq!(load.call(&mut store, 0)?, 0);
    let trap = load
        .call(&mut store, 1 << 20)
        .unwrap_err()
        .downcast::<Trap>()?;
    Ok(trap)
}

#[test]
#[cfg_attr(miri, ignore)]
fn signals_based_traps_after_no_signals_engine() -> Result<()> {
    let mut config = Config::new();
    config.signals_based_traps(false);
    let no_signals = Engine::new(&config)?;
    assert_eq!(run_oob_load(&no_signals)?, Trap::MemoryOutOfBounds);

    let signals = Engine::new(&Config::new())?;
    assert_eq!(run_oob_load(&signals)?, Trap::MemoryOutOfBounds);

    Ok(())
}
