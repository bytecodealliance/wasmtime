#![cfg(arc_try_new)]

use std::sync::Arc;
use wasmtime::rr::{OutputSink, ReplayStop, Replayer, Trace, record_output};
use wasmtime::{Caller, Config, Engine, Func, Instance, Module, Result, RrConfig, Store};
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

/// A module whose `run` calls the host, which records output.
const PRINTING: &str = r#"
    (module
        (import "" "print" (func $print))
        (func (export "run") (call $print))
    )
"#;

/// Records output both directly and through a sink, in a host call.
fn record_printing(engine: &Engine, module: &Module) -> Result<Trace> {
    let mut store = Store::<Option<OutputSink>>::new_recording(engine, None)?;
    let sink = store.rr_output_sink(1)?;
    *store.data_mut() = Some(sink);
    let print = Func::try_wrap(&mut store, |mut caller: Caller<'_, Option<OutputSink>>| {
        caller.data().as_ref().unwrap().record(b"sunk");
        record_output(&mut caller, 0, b"direct")
    })?;
    let instance = Instance::new(&mut store, module, &[print.into()])?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    run.call(&mut store, ())?;
    store.finish_recording()
}

#[test]
fn record_output_execution() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.rr(Some(RrConfig::Recording));
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, PRINTING)?;

    OomTest::new().allow_alloc_after_oom(true).test(|| {
        let _trace = record_printing(&engine, &module)?;
        Ok(())
    })
}

#[tokio::test]
async fn replay_output() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.rr(Some(RrConfig::Recording));
    // A trace of only output, as replaying modules compiles them, which is not
    // yet free of infallible allocation; for the same reason, the replayer,
    // which compiles trampolines, is created outside of the OOM test.
    let mut store = Store::new_recording(&Engine::new(&config)?, ())?;
    record_output(&mut store, 0, b"direct")?;
    store.rr_output_sink(1)?.record(b"sunk");
    let trace = Arc::new(store.finish_recording()?);
    config.rr(Some(RrConfig::Replaying));
    let engine = Engine::new(&config)?;

    OomTest::new()
        .test_with_reuse_async(
            async || Replayer::new(&engine, trace.clone()),
            async |replayer: &mut Replayer| {
                let mut outputs = 0;
                loop {
                    match replayer.run().await? {
                        ReplayStop::Finished => break,
                        ReplayStop::Output { .. } => outputs += 1,
                        stop => panic!("unexpected replay stop: {stop:?}"),
                    }
                }
                assert_eq!(outputs, 2);
                Ok(())
            },
            async |_| Ok(()),
        )
        .await
}
