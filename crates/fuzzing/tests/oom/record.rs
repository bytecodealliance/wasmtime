#![cfg(arc_try_new)]

use wasmtime::{Config, Engine, Func, Instance, Module, Result, RrConfig, Store};
use wasmtime_fuzzing::oom::OomTest;

#[test]
fn record_execution() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.rr(Some(RrConfig::Recording));
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
                (import "" "f" (func $f (param i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "run") (param i32) (result i32)
                    (i32.store (i32.const 0) (local.get 0))
                    (drop (memory.grow (i32.const 1)))
                    (call $f (local.get 0))
                )
            )
        "#,
    )?;

    // Errors from libcalls, such as recording a call, allocate traps, which
    // they fall back from if that fails.
    OomTest::new().allow_alloc_after_oom(true).test(|| {
        let mut store = Store::new_recording(&engine, ())?;
        let f = Func::try_wrap(&mut store, |x: i32| x + 1)?;
        let instance = Instance::new(&mut store, &module, &[f.into()])?;
        let memory = instance.get_memory(&mut store, "memory").unwrap();
        memory.write(&mut store, 4, &[1, 2, 3])?;
        let run = instance.get_typed_func::<i32, i32>(&mut store, "run")?;
        assert_eq!(run.call(&mut store, 1)?, 2);
        let _trace = store.finish_recording()?;
        Ok(())
    })
}
