use wasmtime::{
    rr::{Replay, ReplayStop, Trace},
    *,
};

/// The core modules of `wasm`, with their checksums.
fn core_modules(engine: &Engine, wasm: &str) -> Result<Vec<(rr::Checksum, Vec<u8>)>> {
    let mut code = CodeBuilder::new(engine);
    code.wasm_binary_or_text(wasm.as_bytes(), None)?;
    rr::core_modules(&code)
}

fn engine(mode: RrConfig) -> Result<Engine> {
    let mut config = Config::new();
    config.rr(Some(mode));
    Engine::new(&config)
}

/// The bytecode of the modules and components that a test compiles. Traces
/// refer to modules only by checksum, so replays are given all of it, as they
/// might be given a directory of a program's modules.
#[derive(Default)]
struct Modules(Vec<Vec<u8>>);

impl Modules {
    fn keep(&mut self, wasm: &str) {
        if !self.0.iter().any(|b| b == wasm.as_bytes()) {
            self.0.push(wasm.as_bytes().to_vec());
        }
    }

    /// Compiles a module, keeping its bytecode.
    fn compile(&mut self, engine: &Engine, wasm: &str) -> Result<Module> {
        self.keep(wasm);
        Module::new(engine, wasm)
    }

    /// Compiles a component, keeping its bytecode.
    fn component(&mut self, engine: &Engine, wasm: &str) -> Result<component::Component> {
        self.keep(wasm);
        component::Component::new(engine, wasm)
    }

    /// Starts a replay with the bytecode of every module and component compiled
    /// so far.
    fn new_replay(&self, trace: &Trace) -> Result<Replay> {
        self.new_replay_with(&engine(RrConfig::Replaying)?, trace)
    }

    /// Like `new_replay`, with a given replaying engine, skipping any bytecode
    /// that it rejects (such as components that need features that it does not
    /// enable).
    fn new_replay_with(&self, engine: &Engine, trace: &Trace) -> Result<Replay> {
        let mut replay = Replay::new(engine, trace.clone())?;
        for wasm in &self.0 {
            let _ = replay.add_bytecode(wasm);
        }
        Ok(replay)
    }

    /// Replays an entire trace.
    async fn replay_all(&self, trace: &Trace) -> Result<Replay> {
        let mut replay = self.new_replay(trace)?;
        assert_eq!(replay.run().await?, ReplayStop::Finished);
        Ok(replay)
    }

    /// Like `replay_all`, with a given replaying engine.
    async fn replay_with(&self, engine: &Engine, trace: &Trace) -> Result<Replay> {
        let mut replay = self.new_replay_with(engine, trace)?;
        assert_eq!(replay.run().await?, ReplayStop::Finished);
        Ok(replay)
    }
}

fn identity(modules: &mut Modules) -> Result<(Store<()>, Func, Memory)> {
    let engine = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&engine, ())?;
    let module = modules.compile(
        &engine,
        r#"(module
        (memory (export "memory") 1)
        (func (export "id") (param i32 i64 f32 f64 v128) (result i32 i64 f32 f64 v128)
            local.get 0 local.get 1 local.get 2 local.get 3 local.get 4))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let func = instance.get_func(&mut store, "id").unwrap();
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    Ok((store, func, memory))
}

#[test]
fn recording_and_replay_require_compatible_engines() -> Result<()> {
    let store = Store::new_recording(&engine(RrConfig::Recording)?, 123)?;
    assert_eq!(*store.data(), 123);

    for engine in [Engine::default(), engine(RrConfig::Replaying)?] {
        let err = Store::new_recording(&engine, ()).err().unwrap().to_string();
        assert!(err.contains("RrConfig::Recording"), "{err}");
    }

    let trace = Store::new_recording(&engine(RrConfig::Recording)?, ())?.finish_recording()?;
    for engine in [Engine::default(), engine(RrConfig::Recording)?] {
        let err = Replay::new(&engine, trace.clone()).err().unwrap();
        assert!(err.to_string().contains("RrConfig::Replaying"), "{err}");
    }
    Ok(())
}

#[test]
fn artifacts_are_specific_to_the_rr_config() -> Result<()> {
    let modes = [None, Some(RrConfig::Recording), Some(RrConfig::Replaying)];
    for compile in modes {
        let artifact =
            Engine::new(Config::new().rr(compile))?.precompile_module(b"\0asm\x01\0\0\0")?;
        for load in modes {
            let engine = Engine::new(Config::new().rr(load))?;
            // SAFETY: the artifact was just compiled by Wasmtime.
            let result = unsafe { Module::deserialize(&engine, &artifact) };
            assert_eq!(result.is_ok(), compile == load, "{compile:?} {load:?}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn non_nullable_function_references_cross_boundaries() -> Result<()> {
    const MODULE: &str = r#"
        (module
            (import "" "host" (func $host (param (ref func)) (result (ref func))))
            (elem declare func $run)
            (func $run (export "run") (result (ref func))
                (call $host (ref.func $run))))
    "#;
    let mut config = Config::new();
    config
        .wasm_function_references(true)
        .rr(Some(RrConfig::Recording));
    let engine = Engine::new(&config)?;
    let mut store = Store::new_recording(&engine, ())?;
    let ty = ValType::Ref(RefType::new(false, HeapType::Func));
    let host = Func::new(
        &mut store,
        FuncType::new(&engine, [ty.clone()], [ty]),
        |_, args, results| {
            results[0] = args[0];
            Ok(())
        },
    );
    let module = Module::new(&engine, MODULE)?;
    let instance = Instance::new(&mut store, &module, &[host.into()])?;
    let run = instance.get_func(&mut store, "run").unwrap();
    let mut results = [Val::I32(0)];
    run.call(&mut store, &[], &mut results)?;
    assert!(matches!(results[0], Val::FuncRef(Some(_))));
    let trace = store.finish_recording()?;

    config.rr(Some(RrConfig::Replaying));
    let mut replay = Replay::new(&Engine::new(&config)?, trace)?;
    replay.add_bytecode(MODULE.as_bytes())?;
    assert_eq!(replay.run().await?, ReplayStop::Finished);
    Ok(())
}

#[test]
fn forbidden_mutation_poisons_even_if_error_is_caught() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, _, _) = identity(&mut modules)?;
    let global = Global::new(
        &mut store,
        GlobalType::new(ValType::I32, Mutability::Var),
        Val::I32(0),
    )?;
    assert!(global.set(&mut store, Val::I32(1)).is_err());
    assert!(store.finish_recording().is_err());

    let (mut store, _, _) = identity(&mut modules)?;
    let table = Table::new(
        &mut store,
        TableType::new(RefType::FUNCREF, 1, None)?,
        Ref::Func(None),
    )?;
    assert!(table.set(&mut store, 0, Ref::Func(None)).is_err());
    assert!(store.finish_recording().is_err());
    Ok(())
}

#[test]
fn rr_config_enables_determinism_but_rejects_explicit_conflicts() -> Result<()> {
    engine(RrConfig::Recording)?;
    engine(RrConfig::Replaying)?;
    let mut config = Config::new();
    config
        .cranelift_nan_canonicalization(false)
        .rr(Some(RrConfig::Recording));
    assert!(Engine::new(&config).is_err());
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .relaxed_simd_deterministic(false);
    assert!(Engine::new(&config).is_err());
    Ok(())
}

/// The bits of `f32.add`'s and relaxed `madd`'s results for a non-canonical
/// NaN, `0x7fa00000`, under `config`.
fn nan_results(config: &Config) -> Result<[u32; 2]> {
    let engine = Engine::new(config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
                (func (export "add") (param i32) (result i32)
                    (i32.reinterpret_f32
                        (f32.add (f32.reinterpret_i32 (local.get 0)) (f32.const 0))))
                (func (export "madd") (param i32) (result i32)
                    (local v128)
                    (local.set 1 (f32x4.splat (f32.reinterpret_i32 (local.get 0))))
                    (i32.reinterpret_f32
                        (f32x4.extract_lane 0
                            (f32x4.relaxed_madd (local.get 1) (local.get 1) (local.get 1))))))
        "#,
    )?;
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;
    let mut results = [0; 2];
    for (result, name) in results.iter_mut().zip(["add", "madd"]) {
        let func = instance.get_typed_func::<u32, u32>(&mut store, name)?;
        *result = func.call(&mut store, 0x7fa0_0000)?;
    }
    Ok(results)
}

#[test]
fn rr_config_canonicalizes_nans_regardless_of_option_order() -> Result<()> {
    let mut config = Config::new();
    config.wasm_relaxed_simd(true).rr(Some(RrConfig::Recording));
    // Resetting the compiler configuration does not lose the setting.
    config.enable_compiler(false).enable_compiler(true);
    assert_eq!(nan_results(&config)?, [0x7fc0_0000; 2]);
    Ok(())
}

#[test]
#[cfg(target_arch = "x86_64")]
fn fma_builtin_results_match_native_fma() -> Result<()> {
    let mut config = Config::new();
    config.wasm_relaxed_simd(true).rr(Some(RrConfig::Recording));
    // SAFETY: disabling a CPU feature only makes code use fallbacks.
    unsafe {
        config.cranelift_flag_set("has_fma", "false");
    }
    assert_eq!(nan_results(&config)?, [0x7fc0_0000; 2]);
    Ok(())
}

#[cfg(feature = "gc")]
#[test]
fn gc_reference_boundaries_are_rejected() -> Result<()> {
    let mut modules = Modules::default();
    let engine = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&engine, ())?;
    let host = Func::new(
        &mut store,
        FuncType::new(&engine, [ValType::EXTERNREF], []),
        |_, _, _| Ok(()),
    );
    let module = modules.compile(
        &engine,
        r#"(module (import "" "host" (func (param externref))))"#,
    )?;
    assert!(Instance::new(&mut store, &module, &[host.into()]).is_err());
    assert!(store.finish_recording().is_err());
    Ok(())
}

/// A store recording with `config`, after `setup`, and a module whose export
/// `spin` loops as many times as its argument says.
///
/// Instantiation runs Wasm (record/replay engines give every module a startup
/// function), so `setup` provides fuel or an epoch deadline beforehand.
fn spinner(
    modules: &mut Modules,
    config: &mut Config,
    setup: impl FnOnce(&mut Store<()>) -> Result<()>,
) -> Result<(Store<()>, Module)> {
    config.rr(Some(RrConfig::Recording));
    let engine = Engine::new(config)?;
    let mut store = Store::new_recording(&engine, ())?;
    setup(&mut store)?;
    let module = modules.compile(
        &engine,
        r#"(module
        (func (export "spin") (param i32)
            (loop
                (local.set 0 (i32.sub (local.get 0) (i32.const 1)))
                (br_if 0 (local.get 0)))))"#,
    )?;
    Ok((store, module))
}

fn spin(store: &mut Store<()>, module: &Module) -> Result<TypedFunc<i32, ()>> {
    let instance = Instance::new(&mut *store, module, &[])?;
    instance.get_typed_func(store, "spin")
}

async fn spin_async(store: &mut Store<()>, module: &Module) -> Result<TypedFunc<i32, ()>> {
    let instance = Instance::new_async(&mut *store, module, &[]).await?;
    instance.get_typed_func(store, "spin")
}

/// Runs `future` to completion, returning its output and how many times it
/// yielded.
async fn count_yields<T>(future: impl Future<Output = T>) -> (T, usize) {
    let mut future = std::pin::pin!(future);
    let mut yields = 0;
    let output = std::future::poll_fn(|cx| {
        let poll = future.as_mut().poll(cx);
        if poll.is_pending() {
            yields += 1;
        }
        poll
    })
    .await;
    (output, yields)
}

#[test]
fn fuel_is_recorded_unless_it_runs_out() -> Result<()> {
    let mut modules = Modules::default();
    let fuel = |fuel| move |store: &mut Store<()>| store.set_fuel(fuel);
    let (mut store, module) =
        spinner(&mut modules, Config::new().consume_fuel(true), fuel(10_000))?;
    spin(&mut store, &module)?.call(&mut store, 10)?;
    store.finish_recording()?;

    let (mut store, module) = spinner(&mut modules, Config::new().consume_fuel(true), fuel(100))?;
    let err = spin(&mut store, &module)?
        .call(&mut store, 1000)
        .unwrap_err();
    assert_eq!(err.downcast::<Trap>()?, Trap::OutOfFuel);
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("fuel check"), "{err}");
    Ok(())
}

#[tokio::test]
async fn fuel_yields_are_recorded() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, module) = spinner(&mut modules, Config::new().consume_fuel(true), |store| {
        store.set_fuel(10_000)?;
        store.fuel_async_yield_interval(Some(10))
    })?;
    let spin = spin_async(&mut store, &module).await?;
    let (result, yields) = count_yields(spin.call_async(&mut store, 100)).await;
    result?;
    assert!(yields > 0);
    store.finish_recording()?;
    Ok(())
}

#[test]
fn epoch_traps_poison_the_recording() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, module) = spinner(
        &mut modules,
        Config::new().epoch_interruption(true),
        |store| {
            store.set_epoch_deadline(1);
            Ok(())
        },
    )?;
    let spin = spin(&mut store, &module)?;
    spin.call(&mut store, 10)?;
    store.engine().increment_epoch();
    let err = spin.call(&mut store, 10).unwrap_err();
    assert_eq!(err.downcast::<Trap>()?, Trap::Interrupt);
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("epoch check"), "{err}");
    Ok(())
}

#[tokio::test]
async fn epoch_yields_are_recorded() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, module) = spinner(
        &mut modules,
        Config::new().epoch_interruption(true),
        |store| {
            store.set_epoch_deadline(1);
            store.epoch_deadline_async_yield_and_update(1);
            Ok(())
        },
    )?;
    let spin = spin_async(&mut store, &module).await?;
    store.engine().increment_epoch();
    let (result, yields) = count_yields(spin.call_async(&mut store, 10)).await;
    result?;
    assert_eq!(yields, 1);
    store.finish_recording()?;
    Ok(())
}

#[test]
fn epoch_deadline_callbacks_are_rejected() -> Result<()> {
    let mut config = Config::new();
    config
        .epoch_interruption(true)
        .rr(Some(RrConfig::Recording));
    let engine = Engine::new(&config)?;
    let mut store = Store::new_recording(&engine, ())?;
    store.epoch_deadline_callback(|_| Ok(UpdateDeadline::Continue(1)));
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("epoch deadline callbacks"), "{err}");
    Ok(())
}

#[tokio::test]
async fn cancelling_at_a_yield_poisons_the_recording() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, module) = spinner(
        &mut modules,
        Config::new().epoch_interruption(true),
        |store| {
            store.set_epoch_deadline(1);
            store.epoch_deadline_async_yield_and_update(1);
            Ok(())
        },
    )?;
    let spin = spin_async(&mut store, &module).await?;
    store.engine().increment_epoch();
    {
        // Poll the call until it yields, then drop it.
        let mut call = std::pin::pin!(spin.call_async(&mut store, 10));
        std::future::poll_fn(|cx| {
            assert!(call.as_mut().poll(cx).is_pending());
            std::task::Poll::Ready(())
        })
        .await;
    }
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("epoch check"), "{err}");
    Ok(())
}

const NESTED: &str = r#"
(module
  (import "" "host" (func $host (result i32)))
  (import "" "notify" (func $notify (result i32)))
  (memory (export "memory") 1)
  (func (export "callback") (result i32)
    call $notify drop
    i32.const 0 i32.load)
  (func (export "fail") unreachable)
  (func (export "run") (result i32)
    i32.const 0 i32.const 1 i32.store
    call $host
    i32.const 0 i32.load i32.add))
"#;

fn nested(modules: &mut Modules) -> Result<(Store<usize>, Func, Memory)> {
    let engine = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&engine, 0)?;
    let host = Func::wrap(
        &mut store,
        move |mut caller: Caller<'_, usize>| -> Result<i32> {
            *caller.data_mut() += 1;
            let memory = caller.get_export("memory").unwrap().into_memory().unwrap();
            // A raw slice handed to the host is recorded at the next boundary.
            memory.data_mut(&mut caller)[..4].copy_from_slice(&10_i32.to_le_bytes());
            let callback = caller
                .get_export("callback")
                .unwrap()
                .into_func()
                .unwrap()
                .typed::<(), i32>(&caller)?;
            let value = callback.call(&mut caller, ())?;
            assert_eq!(value, 10);
            let fail = caller.get_export("fail").unwrap().into_func().unwrap();
            let error = fail.call(&mut caller, &[], &mut []).unwrap_err();
            assert_eq!(
                error.downcast_ref::<Trap>(),
                Some(&Trap::UnreachableCodeReached)
            );
            // The legacy slice API also participates in recording.
            memory.data_mut(&mut caller)[..4].copy_from_slice(&20_i32.to_le_bytes());
            Ok(value + 5)
        },
    );
    let notify = Func::wrap(&mut store, move |mut caller: Caller<'_, usize>| {
        *caller.data_mut() += 1;
        7_i32
    });
    let module = modules.compile(&engine, NESTED)?;
    let instance = Instance::new(&mut store, &module, &[host.into(), notify.into()])?;
    let run = instance.get_func(&mut store, "run").unwrap();
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    Ok((store, run, memory))
}

#[tokio::test]
async fn nested_callbacks_memory_and_caught_trap() -> Result<()> {
    let mut modules = Modules::default();
    let (mut record, run, memory) = nested(&mut modules)?;
    assert_eq!(run.typed::<(), i32>(&record)?.call(&mut record, ())?, 35);
    assert_eq!(*record.data(), 2);
    let trace = Trace::from_bytes(record.finish_recording()?.as_bytes().to_vec())?;
    let expected = memory.data(&record).to_vec();

    let replay = modules.replay_all(&trace).await?;
    let memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(memory.data(replay.store()), expected);
    Ok(())
}

#[tokio::test]
async fn scalar_bits_vectors_and_top_level_memory() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, func, memory) = identity(&mut modules)?;
    memory.write(&mut store, 5, b"before")?;
    let args = [
        Val::I32(-17),
        Val::I64(i64::MIN),
        Val::F32(0xffc0_1234),
        Val::F64(0x8000_0000_0000_0000),
        Val::V128(u128::MAX.into()),
    ];
    let mut results = [Val::I32(0); 5];
    func.call(&mut store, &args, &mut results)?;
    memory.data_and_store_mut(&mut store).0[11..16].copy_from_slice(b"after");
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(&memory.data(replay.store())[5..16], b"beforeafter");
    Ok(())
}

#[tokio::test]
async fn memory_growth_flushes_old_borrows_and_records_new_extent() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, _, memory) = identity(&mut modules)?;
    memory.data_mut(&mut store)[0] = 13;
    assert_eq!(memory.grow(&mut store, 1)?, 1);
    memory.write(&mut store, 65536, b"new page")?;
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let replay_memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(replay_memory.data(replay.store()), memory.data(&store));
    Ok(())
}

#[tokio::test]
async fn memory_ranges_record_only_what_they_borrow() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, _, memory) = identity(&mut modules)?;
    memory
        .data_range_mut(&mut store, 100..104)?
        .copy_from_slice(b"abcd");
    assert!(memory.data_range_mut(&mut store, 65530..65540).is_err());
    {
        let (mut ranges, ()) = memory.data_ranges_and_store_data_mut(&mut store);
        assert_eq!(ranges.len(), 65536);
        assert_eq!(ranges.data_range(100..104)?, b"abcd");
        ranges.data_range_mut(2000..2002)?.copy_from_slice(b"xy");
        ranges.data_range_mut(5000..5001)?[0] = 7;
        assert!(ranges.data_range_mut(65536..65537).is_err());
    }
    let trace = store.finish_recording()?;
    // Only the three borrowed ranges were recorded, not all of memory.
    assert!(trace.as_bytes().len() < 1000, "{}", trace.as_bytes().len());

    let replay = modules.replay_all(&trace).await?;
    let replay_memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(replay_memory.data(replay.store()), memory.data(&store));
    Ok(())
}

#[tokio::test]
async fn trapping_and_failing_activations_finish_by_yielding() -> Result<()> {
    trapping_and_failing_activations(engine(RrConfig::Recording)?).await
}

/// Pulley's trampolines record like native ones, and its recordings replay
/// natively.
#[cfg(feature = "pulley")]
#[tokio::test]
async fn pulley_recordings_replay_natively() -> Result<()> {
    let mut config = Config::new();
    config
        .target(
            &<target_lexicon::Triple as wasmtime_environ::TripleExt>::pulley_host().to_string(),
        )?
        .rr(Some(RrConfig::Recording));
    trapping_and_failing_activations(Engine::new(&config)?).await
}

async fn trapping_and_failing_activations(recording: Engine) -> Result<()> {
    let mut modules = Modules::default();
    let mut store = Store::new_recording(&recording, ())?;
    let host = Func::wrap(&mut store, |x: i32| -> Result<i32> {
        if x % 2 == 0 {
            wasmtime::bail!("even argument {x}")
        }
        Ok(x)
    });
    let module = modules.compile(
        &recording,
        r#"(module
        (import "" "host" (func $host (param i32) (result i32)))
        (func (export "run") (param i32) (result i32)
            (if (i32.eqz (i32.rem_u (local.get 0) (i32.const 3)))
                (then unreachable))
            (call $host (local.get 0))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[host.into()])?;
    let run = instance.get_typed_func::<i32, i32>(&mut store, "run")?;
    // Guest traps before and after host calls, host errors, and returns, each
    // in a fresh activation whose fiber finishes with its final yield.
    let outcomes = (0..6)
        .map(|i| run.call(&mut store, i).is_ok())
        .collect::<Vec<_>>();
    assert_eq!(outcomes, [false, true, false, false, false, true]);
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[test]
#[cfg(feature = "pulley")]
fn replay_requires_a_native_target() -> Result<()> {
    let mut config = Config::new();
    config
        .target(
            &<target_lexicon::Triple as wasmtime_environ::TripleExt>::pulley_host().to_string(),
        )?
        .rr(Some(RrConfig::Replaying));
    let error = Engine::new(&config).unwrap_err();
    assert!(error.to_string().contains("native"), "{error:?}");
    Ok(())
}

fn many_calls(modules: &mut Modules) -> Result<(Store<()>, Func, Func)> {
    let engine = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&engine, ())?;
    let host = Func::wrap(&mut store, || ());
    let module = modules.compile(
        &engine,
        r#"(module
        (import "" "host" (func $host))
        (func (export "run") (local $i i32)
            (loop $again
                call $host
                local.get $i i32.const 1 i32.add local.tee $i
                i32.const 300 i32.lt_u br_if $again)))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[host.into()])?;
    let run = instance.get_func(&mut store, "run").unwrap();
    Ok((store, run, host))
}

#[tokio::test]
async fn replay_can_be_cancelled_while_the_guest_is_suspended() -> Result<()> {
    let mut modules = Modules::default();
    use std::{
        future::Future,
        task::{Context, Waker},
    };
    let (mut store, run, _) = many_calls(&mut modules)?;
    run.call(&mut store, &[], &mut [])?;
    let trace = store.finish_recording()?;
    let engine = epoch_replay_engine()?;
    // Replays `trace` until it has yielded `polls` times, each time after the
    // epoch advances, which leaves the guest suspended in its loop of 300 host
    // calls: either at a host call or at an epoch check.
    let partly_replay = |polls| -> Result<Replay> {
        let mut replay = modules.new_replay_with(&engine, &trace)?;
        for _ in 0..polls {
            engine.increment_epoch();
            let mut future = Box::pin(replay.run());
            let poll = future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()));
            assert!(poll.is_pending());
        }
        Ok(replay)
    };
    // Replay can be dropped with the guest suspended, or resumed.
    drop(partly_replay(20)?);
    let mut replay = partly_replay(20)?;
    assert_eq!(replay.run().await?, ReplayStop::Finished);
    Ok(())
}

#[tokio::test]
async fn asynchronous_recording_and_host_errors() -> Result<()> {
    let mut modules = Modules::default();
    async fn setup(modules: &mut Modules) -> Result<(Store<()>, Func)> {
        let engine = engine(RrConfig::Recording)?;
        let mut store = Store::new_recording(&engine, ())?;
        let host = Func::wrap_async(&mut store, move |_: Caller<'_, ()>, (): ()| {
            Box::new(async move {
                tokio::task::yield_now().await;
                Err::<(), _>(wasmtime::format_err!("recorded host failure"))
            })
        });
        let module = modules.compile(
            &engine,
            r#"(module
            (import "" "host" (func $host))
            (func (export "run") call $host))"#,
        )?;
        let instance = Instance::new_async(&mut store, &module, &[host.into()]).await?;
        let run = instance.get_func(&mut store, "run").unwrap();
        Ok((store, run))
    }
    let (mut store, run) = setup(&mut modules).await?;
    assert!(run.call_async(&mut store, &[], &mut []).await.is_err());
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[tokio::test]
async fn host_panic_ends_the_trace_with_the_call_unfinished() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let host = Func::wrap(&mut store, || -> () {
        panic!("intentional recording test panic")
    });
    let module = modules.compile(
        &recording,
        r#"(module
        (import "" "host" (func $host))
        (func (export "run") call $host))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[host.into()])?;
    let run = instance.get_func(&mut store, "run").unwrap();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = run.call(&mut store, &[], &mut []);
        }))
        .is_err()
    );
    // The trace replays up to the panic, leaving the guest suspended in the
    // host call.
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[tokio::test]
async fn fuel_and_epoch_recordings_replay_without_them() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, module) = spinner(&mut modules, Config::new().consume_fuel(true), |store| {
        store.set_fuel(10_000)?;
        store.fuel_async_yield_interval(Some(10))
    })?;
    let spin = spin_async(&mut store, &module).await?;
    spin.call_async(&mut store, 100).await?;
    let fuel = store.finish_recording()?;

    let (mut store, module) = spinner(
        &mut modules,
        Config::new().epoch_interruption(true),
        |store| {
            store.set_epoch_deadline(1);
            store.epoch_deadline_async_yield_and_update(1);
            Ok(())
        },
    )?;
    let spin = spin_async(&mut store, &module).await?;
    store.engine().increment_epoch();
    spin.call_async(&mut store, 10).await?;
    let epochs = store.finish_recording()?;

    for trace in [&fuel, &epochs] {
        modules.replay_all(trace).await?;
    }
    let mut config = Config::new();
    config.rr(Some(RrConfig::Replaying)).consume_fuel(true);
    // Replay never runs out of fuel.
    modules.replay_with(&Engine::new(&config)?, &fuel).await?;
    Ok(())
}

/// Records a call of `spin` with `n` iterations, without fuel or epochs.
fn record_spin(modules: &mut Modules, n: i32) -> Result<Trace> {
    let (mut store, module) = spinner(modules, &mut Config::new(), |_| Ok(()))?;
    spin(&mut store, &module)?.call(&mut store, n)?;
    store.finish_recording()
}

/// Like `count_yields`, but advances `engine`'s epoch before each poll, as a
/// thread that ticks the epoch would while replay runs.
async fn count_yields_ticking<T>(engine: &Engine, future: impl Future<Output = T>) -> (T, usize) {
    let mut future = std::pin::pin!(future);
    count_yields(std::future::poll_fn(|cx| {
        engine.increment_epoch();
        future.as_mut().poll(cx)
    }))
    .await
}

/// A replaying engine with epoch interruption, with which replay yields to
/// the async executor whenever the epoch advances.
fn epoch_replay_engine() -> Result<Engine> {
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .epoch_interruption(true);
    Engine::new(&config)
}

#[tokio::test]
async fn replay_yields_as_the_epoch_advances() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_spin(&mut modules, 10)?;
    let engine = epoch_replay_engine()?;

    // Replay only yields when the epoch advances.
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    let (stop, yields) = count_yields(replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    assert_eq!(yields, 0);

    // An epoch that advances before replay runs makes guest code yield once,
    // at its next epoch check, and not again until the epoch advances.
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    engine.increment_epoch();
    let (stop, yields) = count_yields(replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    assert_eq!(yields, 1);

    // Guest code yields at each of its epoch checks, at the function's entry
    // and in each iteration of its loop, if the epoch has advanced.
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    let (stop, yields) = count_yields_ticking(&engine, replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    assert!(yields >= 10, "{yields}");

    // Without epoch interruption, which replaying engines don't enable by
    // default, replay never yields.
    let engine = self::engine(RrConfig::Replaying)?;
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    let (stop, yields) = count_yields_ticking(&engine, replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    assert_eq!(yields, 0);
    Ok(())
}

#[tokio::test]
async fn private_table_callback_linker_import_and_memory_alias() -> Result<()> {
    let mut modules = Modules::default();
    fn setup(modules: &mut Modules) -> Result<(Store<()>, Func, Memory)> {
        let engine = engine(RrConfig::Recording)?;
        let mut store = Store::new_recording(&engine, ())?;
        let memory = Memory::new(&mut store, MemoryType::new(1, Some(2))?)?;
        let mut linker = Linker::new(&engine);
        linker.define(&store, "", "memory", memory)?;
        linker.func_wrap(
            "",
            "host",
            move |mut caller: Caller<'_, ()>| -> Result<i32> {
                let memory = caller.get_export("alias").unwrap().into_memory().unwrap();
                memory.write(&mut caller, 0, &23_i32.to_le_bytes())?;
                let table = caller
                    .get_export("callbacks")
                    .unwrap()
                    .into_table()
                    .unwrap();
                let Ref::Func(Some(callback)) = table.get(&mut caller, 0).unwrap() else {
                    panic!()
                };
                callback.typed::<(), i32>(&caller)?.call(&mut caller, ())
            },
        )?;
        let module = modules.compile(
            &engine,
            r#"(module
            (import "" "memory" (memory 1 2))
            (import "" "host" (func $host (result i32)))
            (export "alias" (memory 0))
            (table (export "callbacks") 1 funcref)
            (elem (i32.const 0) $private)
            (func $private (result i32) i32.const 0 i32.load)
            (func (export "run") (result i32) call $host))"#,
        )?;
        let instance = linker.instantiate(&mut store, &module)?;
        let run = instance.get_func(&mut store, "run").unwrap();
        Ok((store, run, memory))
    }
    let (mut record, run, memory) = setup(&mut modules)?;
    assert_eq!(run.typed::<(), i32>(&record)?.call(&mut record, ())?, 23);
    let trace = record.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let replay_memory = replay.instances()[0]
        .get_memory(replay.store(), "alias")
        .unwrap();
    assert_eq!(memory.data(&record), replay_memory.data(replay.store()));
    Ok(())
}

#[tokio::test]
async fn object_ids_do_not_depend_on_export_lookup_order() -> Result<()> {
    let mut modules = Modules::default();
    fn setup(modules: &mut Modules, reverse: bool) -> Result<(Store<()>, Func)> {
        let engine = engine(RrConfig::Recording)?;
        let mut store = Store::new_recording(&engine, ())?;
        let module = modules.compile(
            &engine,
            r#"(module
            (func (export "a") (result i32) i32.const 1)
            (func (export "b") (result i32) i32.const 2))"#,
        )?;
        let instance = Instance::new(&mut store, &module, &[])?;
        if reverse {
            instance.get_func(&mut store, "b").unwrap();
        }
        let a = instance.get_func(&mut store, "a").unwrap();
        Ok((store, a))
    }
    let (mut record, a) = setup(&mut modules, false)?;
    a.typed::<(), i32>(&record)?.call(&mut record, ())?;
    let trace = record.finish_recording()?;
    let (mut other, a) = setup(&mut modules, true)?;
    a.typed::<(), i32>(&other)?.call(&mut other, ())?;
    assert_eq!(trace.as_bytes(), other.finish_recording()?.as_bytes());
    modules.replay_all(&trace).await?;
    Ok(())
}

#[tokio::test]
async fn segment_drops_are_replayed() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let module = modules.compile(
        &e,
        r#"(module
        (memory 1) (table 1 funcref)
        (data $data "initial") (elem $elem func $f) (func $f)
        (func (export "drop") data.drop $data elem.drop $elem)
        (func (export "data") i32.const 0 i32.const 0 i32.const 1 memory.init $data)
        (func (export "elem") i32.const 0 i32.const 0 i32.const 1 table.init $elem))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    for name in ["data", "elem", "drop"] {
        instance
            .get_typed_func::<(), ()>(&mut store, name)?
            .call(&mut store, ())?;
    }
    for name in ["data", "elem"] {
        assert!(
            instance
                .get_typed_func::<(), ()>(&mut store, name)?
                .call(&mut store, ())
                .is_err()
        );
    }
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[tokio::test]
async fn direct_host_calls_only_record_their_guest_effects() -> Result<()> {
    let mut modules = Modules::default();
    fn setup(modules: &mut Modules) -> Result<(Store<()>, Func, Memory)> {
        let engine = engine(RrConfig::Recording)?;
        let mut store = Store::new_recording(&engine, ())?;
        let module = modules.compile(
            &engine,
            r#"(module
            (memory (export "memory") 1)
            (func (export "run") (result i32) i32.const 0 i32.load))"#,
        )?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let memory = instance.get_memory(&mut store, "memory").unwrap();
        let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
        let host = Func::wrap(
            &mut store,
            move |mut caller: Caller<'_, ()>| -> Result<i32> {
                memory.write(&mut caller, 0, &42_i32.to_le_bytes())?;
                run.call(&mut caller, ())
            },
        );
        Ok((store, host, memory))
    }
    let (mut record, host, _) = setup(&mut modules)?;
    assert_eq!(host.typed::<(), i32>(&record)?.call(&mut record, ())?, 42);
    let trace = record.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(&memory.data(replay.store())[..4], &42_i32.to_le_bytes());
    Ok(())
}

#[tokio::test]
async fn initialization_replays_start_calls_and_retains_instance_exports() -> Result<()> {
    let mut modules = Modules::default();
    let record_engine = engine(RrConfig::Recording)?;
    let mut record = Store::new_recording(&record_engine, ())?;
    let host = Func::wrap(&mut record, |mut caller: Caller<'_, ()>| -> Result<i32> {
        let memory = caller.get_export("memory").unwrap().into_memory().unwrap();
        memory.write(&mut caller, 0, &71_i32.to_le_bytes())?;
        Ok(9)
    });
    let module = modules.compile(
        &record_engine,
        r#"(module
        (import "" "host" (func $host (result i32)))
        (memory (export "memory") 1)
        (global $g (export "global") (mut i32) (i32.const 0))
        (func $start call $host global.set $g)
        (start $start)
        (func (export "run") (result i32) global.get $g))"#,
    )?;
    let instance = Instance::new(&mut record, &module, &[host.into()])?;
    assert_eq!(
        instance
            .get_typed_func::<(), i32>(&mut record, "run")?
            .call(&mut record, ())?,
        9
    );
    let trace = Trace::from_bytes(record.finish_recording()?.as_bytes().to_vec())?;
    let replay = modules.replay_all(&trace).await?;
    let instance = replay.instances()[0];
    assert_eq!(
        &instance
            .get_memory(replay.store(), "memory")
            .unwrap()
            .data(replay.store())[..4],
        &71_i32.to_le_bytes()
    );
    assert_eq!(
        instance
            .get_global(replay.store(), "global")
            .unwrap()
            .get(replay.store())
            .unwrap_i32(),
        9
    );
    Ok(())
}

#[tokio::test]
async fn host_objects_created_during_initialization() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    // An explicit u64::MAX bound is distinct from an unbounded table.
    let wide = Table::new(
        &mut store,
        TableType::new64(RefType::FUNCREF, 0, Some(u64::MAX))?,
        Ref::Func(None),
    )?;
    let memory = Memory::new(&mut store, MemoryType::new(1, Some(2))?)?;
    memory.write(&mut store, 0, &3_i32.to_le_bytes())?;
    let global = Global::new(
        &mut store,
        GlobalType::new(ValType::I32, Mutability::Const),
        Val::I32(7),
    )?;
    let host = Func::wrap(&mut store, || 10_i32);
    let function_global = Global::new(
        &mut store,
        GlobalType::new(ValType::FUNCREF, Mutability::Const),
        Val::FuncRef(Some(host)),
    )?;
    let table = Table::new(
        &mut store,
        TableType::new(RefType::FUNCREF, 1, Some(1))?,
        Ref::Func(Some(host)),
    )?;
    let module = modules.compile(
        &e,
        r#"(module
      (import "" "m" (memory 1 2))
      (import "" "g" (global i32))
      (import "" "fg" (global $fg funcref))
      (import "" "t" (table 1 1 funcref))
      (import "" "wide" (table i64 0 18446744073709551615 funcref))
      (type $f (func (result i32)))
      (func (export "run") (result i32)
        i32.const 0 global.get $fg table.set 0
        i32.const 0 call_indirect (type $f)
        global.get 0 i32.add i32.const 0 i32.load i32.add))"#,
    )?;
    let instance = Instance::new(
        &mut store,
        &module,
        &[
            memory.into(),
            global.into(),
            function_global.into(),
            table.into(),
            wide.into(),
        ],
    )?;
    assert_eq!(
        instance
            .get_typed_func::<(), i32>(&mut store, "run")?
            .call(&mut store, ())?,
        20
    );
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[tokio::test]
async fn initialization_inside_host_callback() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let inner = modules.compile(
        &e,
        r#"(module
      (import "" "host" (func $host (result i32)))
      (global $g (export "g") (mut i32) (i32.const 0))
      (func $start call $host global.set $g) (start $start))"#,
    )?;
    let host = Func::wrap(
        &mut store,
        move |mut caller: Caller<'_, ()>| -> Result<i32> {
            let host = Func::wrap(&mut caller, || 42_i32);
            let instance = Instance::new(&mut caller, &inner, &[host.into()])?;
            Ok(instance
                .get_global(&mut caller, "g")
                .unwrap()
                .get(&mut caller)
                .unwrap_i32())
        },
    );
    let outer = modules.compile(
        &e,
        r#"(module
      (import "" "host" (func $host (result i32)))
      (func (export "run") (result i32) call $host))"#,
    )?;
    let instance = Instance::new(&mut store, &outer, &[host.into()])?;
    assert_eq!(
        instance
            .get_typed_func::<(), i32>(&mut store, "run")?
            .call(&mut store, ())?,
        42
    );
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    assert_eq!(replay.instances().len(), 2);
    assert_eq!(
        replay.instances()[1]
            .get_global(replay.store(), "g")
            .unwrap()
            .get(replay.store())
            .unwrap_i32(),
        42
    );
    Ok(())
}

#[tokio::test]
async fn function_references_cross_boundaries_by_id() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let exchange = Func::wrap(
        &mut store,
        |mut caller: Caller<'_, ()>, original: Option<Func>| -> Result<Option<Func>> {
            assert_eq!(
                original
                    .unwrap()
                    .typed::<(), i32>(&caller)?
                    .call(&mut caller, ())?,
                10
            );
            Ok(Some(Func::wrap(&mut caller, || 42_i32)))
        },
    );
    let module = modules.compile(
        &e,
        r#"(module
      (import "" "exchange" (func $exchange (param funcref) (result funcref)))
      (table 1 funcref)
      (type $f (func (result i32)))
      (global $result (export "result") (mut i32) (i32.const 0))
      (func (export "run") (param funcref) (result funcref) (local $f funcref)
        local.get 0 call $exchange local.set $f
        i32.const 0 local.get $f table.set 0
        i32.const 0 call_indirect (type $f) global.set $result
        local.get $f))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[exchange.into()])?;
    let original = Func::wrap(&mut store, || 10_i32);
    let run = instance.get_typed_func::<Option<Func>, Option<Func>>(&mut store, "run")?;
    assert!(run.call(&mut store, Some(original))?.is_some());
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    assert_eq!(
        replay.instances()[0]
            .get_global(replay.store(), "result")
            .unwrap()
            .get(replay.store())
            .unwrap_i32(),
        42
    );
    Ok(())
}

#[tokio::test]
async fn initialization_tracks_module_identity() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let wasm = "(module (func (export \"run\") (result i32) i32.const 1))";
    let module = modules.compile(&e, wasm)?;
    let serialized = modules.compile(&e, wasm)?.serialize()?;
    // SAFETY: these unchanged artifacts were just compiled by the same engine.
    let restored = unsafe { Module::deserialize(&e, &serialized)? };
    assert!(!Module::same(&module, &restored));
    let different_wasm = "(module (func (export \"run\") (result i32) i32.const 2))";
    let different = modules.compile(&e, different_wasm)?;
    let mut store = Store::new_recording(&e, ())?;
    for (module, expected) in [
        (module.clone(), 1),
        (module, 1),
        (restored, 1),
        (different, 2),
    ] {
        let instance = Instance::new(&mut store, &module, &[])?;
        assert_eq!(
            instance
                .get_typed_func::<(), i32>(&mut store, "run")?
                .call(&mut store, ())?,
            expected
        );
    }
    let trace = store.finish_recording()?;
    let checksums = [wasm, different_wasm]
        .iter()
        .map(|wasm| Ok(core_modules(&e, wasm)?[0].0))
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(trace.module_checksums()?, checksums);
    assert_eq!(modules.replay_all(&trace).await?.instances().len(), 4);
    Ok(())
}

#[tokio::test]
async fn replay_compiles_modules_from_provided_bytecode() -> Result<()> {
    let wasm = "(module (func (export \"run\") (result i32) i32.const 7))";
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let instance = Instance::new(&mut store, &wasmtime::Module::new(&e, wasm)?, &[])?;
    let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ())?, 7);
    let trace = store.finish_recording()?;
    let replaying = engine(RrConfig::Replaying)?;

    // Traces refer to modules by checksum only.
    let [(checksum, binary)] = &core_modules(&e, wasm)?[..] else {
        panic!("one core module")
    };
    assert_eq!(trace.module_checksums()?, [*checksum]);
    assert!(trace.as_bytes().len() < binary.len() + 128);

    // Without the module's bytecode, replay fails when it reaches the
    // module's instantiation; unrelated bytecode is ignored.
    let unrelated = "(module (func (export \"run\") (result i32) i32.const 8))";
    let mut replay = Replay::new(&replaying, trace.clone())?;
    replay.add_bytecode(unrelated.as_bytes())?;
    let error = replay.run().await.unwrap_err();
    assert!(
        format!("{error:#}").contains(&rr::checksum_hex(checksum)),
        "{error:#}"
    );

    // Bytecode can be provided in either format.
    for wasm in [wasm.as_bytes(), binary] {
        let mut replay = Replay::new(&replaying, trace.clone())?;
        replay.add_bytecode(unrelated.as_bytes())?;
        replay.add_bytecode(wasm)?;
        assert_eq!(replay.run().await?, ReplayStop::Finished);
        assert_eq!(replay.instances().len(), 1);
    }
    Ok(())
}

#[tokio::test]
async fn initialization_preserves_import_aliases_across_instances() -> Result<()> {
    let mut modules = Modules::default();
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let host = Func::wrap(&mut store, || 17_i32);
    let memory = Memory::new(&mut store, MemoryType::new(1, None)?)?;
    let global = Global::new(
        &mut store,
        GlobalType::new(ValType::I32, Mutability::Var),
        Val::I32(0),
    )?;
    let table = Table::new(
        &mut store,
        TableType::new(RefType::FUNCREF, 1, None)?,
        Ref::Func(None),
    )?;
    let module = modules.compile(
        &e,
        r#"(module
            (type $f (func (result i32)))
            (import "" "host" (func $host (type $f)))
            (import "" "memory" (memory 1))
            (import "" "global" (global $g (mut i32)))
            (import "" "table" (table 1 funcref))
            (elem declare func $host)
            (func (export "write")
                i32.const 0 i32.const 23 i32.store
                i32.const 5 global.set $g
                i32.const 0 ref.func $host table.set)
            (func (export "read") (result i32)
                i32.const 0 i32.load
                global.get $g i32.add
                i32.const 0 call_indirect (type $f) i32.add))"#,
    )?;
    let imports = [host.into(), memory.into(), global.into(), table.into()];
    let a = Instance::new(&mut store, &module, &imports)?;
    let b = Instance::new(&mut store, &module, &imports)?;
    a.get_typed_func::<(), ()>(&mut store, "write")?
        .call(&mut store, ())?;
    assert_eq!(
        b.get_typed_func::<(), i32>(&mut store, "read")?
            .call(&mut store, ())?,
        45
    );
    let trace = store.finish_recording()?;
    assert_eq!(modules.replay_all(&trace).await?.instances().len(), 2);
    Ok(())
}

#[tokio::test]
async fn failed_guest_growth_is_replayed() -> Result<()> {
    let mut modules = Modules::default();
    // Growth beyond a small, immovable reservation fails when recording but
    // would succeed with the replaying engine's default configuration.
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Recording))
        .memory_reservation(1 << 18)
        .memory_reservation_for_growth(0)
        .memory_may_move(false)
        .memory_guard_size(0)
        .signals_based_traps(false);
    let recording = Engine::new(&config)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(
        &recording,
        r#"(module
        (memory (export "memory") 1)
        (table 1 2 funcref)
        (func (export "run") (result i32 i32 i32)
            (memory.grow (i32.const 8))
            (memory.grow (i32.const 1))
            (table.grow (ref.null func) (i32.const 2))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let run = instance.get_typed_func::<(), (i32, i32, i32)>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ())?, (-1, 1, -1));
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let memory = replay.instances()[0]
        .get_memory(replay.store(), "memory")
        .unwrap();
    assert_eq!(memory.data_size(replay.store()), 2 << 16);
    Ok(())
}

#[tokio::test]
async fn successful_guest_growth_must_succeed_in_replay() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(
        &recording,
        r#"(module
        (memory (export "memory") 1)
        (func (export "run") (result i32)
            (memory.grow (i32.const 8))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ())?, 1);
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;

    // Growth beyond a small, immovable reservation fails, so a replaying
    // engine configured that way diverges from the recording.
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .memory_reservation(1 << 18)
        .memory_reservation_for_growth(0)
        .memory_may_move(false)
        .memory_guard_size(0)
        .signals_based_traps(false);
    let mut replay = modules.new_replay_with(&Engine::new(&config)?, &trace)?;
    let error = replay.run().await.unwrap_err();
    assert!(
        format!("{error:#}").contains("failed that succeeded when recorded"),
        "{error:#}"
    );
    Ok(())
}

#[tokio::test]
async fn replays_read_function_tables_and_look_up_functions() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(
        &recording,
        r#"(module
        (table (export "table") 2 funcref)
        (elem (i32.const 1) func $f)
        (func $f (export "f") (param i32) (result i32) local.get 0))"#,
    )?;
    Instance::new(&mut store, &module, &[])?;
    let trace = store.finish_recording()?;

    let mut replay = modules.replay_all(&trace).await?;
    let instance = replay.instances()[0];
    // Replays initialize tables eagerly, so reading them needs no more than
    // the replay's shared access to the store.
    let s = replay.store();
    let table = instance.get_table(&s, "table").unwrap();
    assert!(
        table
            .get_if_initialized(&s, 0)
            .unwrap()
            .unwrap_func()
            .is_none()
    );
    let element = *table
        .get_if_initialized(&s, 1)
        .unwrap()
        .unwrap_func()
        .unwrap();
    // Function exports are initialized lazily, so the replay looks them up.
    let f = replay
        .get_export(instance, "f")
        .unwrap()
        .into_func()
        .unwrap();
    let s = replay.store();
    assert_eq!(f.ty(&s).params().len(), 1);
    assert_eq!(f.to_raw(&s), element.to_raw(&s));
    assert!(replay.get_export(instance, "missing").is_none());
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_initialization_and_lowered_host_calls() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::{Component, Linker};
    let record_engine = engine(RrConfig::Recording)?;
    let mut record = Store::new_recording(&record_engine, 0_u32)?;
    let component = modules.component(
        &record_engine,
        r#"(component
        (import "host" (func $host (param "x" u32) (result u32)))
        (core func $host (canon lower (func $host)))
        (core module $m
            (import "" "host" (func $host (param i32) (result i32)))
            (global $g (export "g") (mut i32) (i32.const 0))
            (func $start i32.const 10 call $host global.set $g)
            (start $start)
            (func (export "run") (param i32) (result i32)
                local.get 0 call $host global.get $g i32.add))
        (core instance $i (instantiate $m
            (with "" (instance (export "host" (func $host))))))
        (func (export "run") (param "x" u32) (result u32)
            (canon lift (core func $i "run"))))"#,
    )?;
    let serialized = component.serialize()?;
    // SAFETY: these unchanged artifacts were just compiled by the same engine.
    let component = unsafe { Component::deserialize(&record_engine, &serialized)? };
    let mut linker = Linker::new(&record_engine);
    linker.root().func_wrap("host", |mut store, (x,): (u32,)| {
        *store.data_mut() += 1;
        Ok((x + 1,))
    })?;
    let instance = linker.instantiate(&mut record, &component)?;
    let run = instance.get_typed_func::<(u32,), (u32,)>(&mut record, "run")?;
    assert_eq!(run.call(&mut record, (30,))?, (42,));
    assert_eq!(*record.data(), 2);
    let trace = Trace::from_bytes(record.finish_recording()?.as_bytes().to_vec())?;
    let replay = modules.replay_all(&trace).await?;
    assert!(!replay.instances().is_empty());
    Ok(())
}

/// A lowered host function's error, a failing component intrinsic, and a trap
/// in a component trampoline are each recorded as the outcome of the
/// trampoline's host call.
#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_trampoline_failures() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let wat = r#"(component
        (import "host" (func $host (param "x" u32) (result u32)))
        (type $r (resource (rep i32)))
        (core func $host (canon lower (func $host)))
        (core func $rep (canon resource.rep $r))
        (core module $m
            (import "" "host" (func $host (param i32) (result i32)))
            (import "" "rep" (func $rep (param i32) (result i32)))
            (func (export "host") (param i32) (result i32) (call $host (local.get 0)))
            (func (export "rep") (param i32) (result i32) (call $rep (local.get 0)))
            (func (export "id") (param i32) (result i32) (local.get 0))
            (func (export "post") (param i32) (drop (call $host (local.get 0)))))
        (core instance $i (instantiate $m
            (with "" (instance (export "host" (func $host)) (export "rep" (func $rep))))))
        (func (export "host") (param "x" u32) (result u32) (canon lift (core func $i "host")))
        (func (export "rep") (param "x" u32) (result u32) (canon lift (core func $i "rep")))
        (func (export "leave") (param "x" u32) (result u32)
            (canon lift (core func $i "id") (post-return (core func $i "post")))))"#;
    for (export, expected) in [
        ("host", "host failure"),
        ("rep", "unknown handle index"),
        ("leave", "cannot leave component instance"),
    ] {
        let e = engine(RrConfig::Recording)?;
        let mut store = Store::new_recording(&e, ())?;
        let c = modules.component(&e, wat)?;
        let mut linker = Linker::new(&e);
        linker
            .root()
            .func_wrap("host", |_, (_,): (u32,)| -> Result<(u32,)> {
                wasmtime::bail!("host failure")
            })?;
        let instance = linker.instantiate(&mut store, &c)?;
        let f = instance.get_typed_func::<(u32,), (u32,)>(&mut store, export)?;
        let error = f.call(&mut store, (7,)).unwrap_err();
        assert!(
            format!("{error:?}").contains(expected),
            "{export}: {error:?}"
        );
        let trace = store.finish_recording()?;
        modules.replay_all(&trace).await?;
    }
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_strings_realloc_and_post_return() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (import "host" (func $host (param "s" string) (result string)))
      (core module $alloc
        (memory (export "memory") 1)
        (global $next (mut i32) (i32.const 64))
        (func (export "realloc") (param i32 i32 i32 i32) (result i32)
          global.get $next
          global.get $next local.get 3 i32.add global.set $next))
      (core instance $a (instantiate $alloc))
      (core func $host (canon lower (func $host) (memory (core memory $a "memory")) (realloc (core func $a "realloc"))))
      (core module $run
        (import "" "host" (func $host (param i32 i32 i32)))
        (import "" "memory" (memory 1))
        (func (export "run") (param i32 i32) (result i32)
          local.get 0 local.get 1 i32.const 16 call $host i32.const 16)
        (func (export "post") (param i32)
          i32.const 32 i32.const 1 i32.store))
      (core instance $r (instantiate $run
        (with "" (instance (export "host" (func $host)) (export "memory" (memory $a "memory"))))))
      (func (export "run") (param "s" string) (result string)
        (canon lift (core func $r "run") (memory (core memory $a "memory"))
          (realloc (core func $a "realloc")) (post-return (core func $r "post")))))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker
        .root()
        .func_wrap("host", |_, (s,): (String,)| Ok((format!("{s}!"),)))?;
    let instance = linker.instantiate(&mut store, &c)?;
    let run = instance.get_typed_func::<(&str,), (String,)>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ("héllo",))?, ("héllo!".to_owned(),));
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let memory = replay
        .instances()
        .iter()
        .find_map(|i| i.get_memory(replay.store(), "memory"))
        .unwrap();
    assert_eq!(&memory.data(replay.store())[32..36], &1_i32.to_le_bytes());
    assert!(
        memory
            .data(replay.store())
            .windows("héllo!".len())
            .any(|s| s == "héllo!".as_bytes())
    );
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_resources_and_guest_destructor_callback() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::{Linker, ResourceAny};
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, 0)?;
    let c = modules.component(
        &e,
        r#"(component
      (import "notify" (func $notify (param "x" u32)))
      (core func $notify (canon lower (func $notify)))
      (core module $d
        (import "" "notify" (func $notify (param i32)))
        (global $count (export "count") (mut i32) (i32.const 0))
        (func (export "dtor") (param i32)
          (if (i32.eq (local.get 0) (i32.const 13)) (then unreachable))
          local.get 0 call $notify
          global.get $count i32.const 1 i32.add global.set $count))
      (core instance $d (instantiate $d (with "" (instance (export "notify" (func $notify))))))
      (type $r (resource (rep i32) (dtor (core func $d "dtor"))))
      (export $exported-r "r" (type $r))
      (core func $new (canon resource.new $r))
      (core func $drop (canon resource.drop $r))
      (core module $run
        (import "" "new" (func $new (param i32) (result i32)))
        (import "" "drop" (func $drop (param i32)))
        (func (export "make") (result i32) i32.const 42 call $new)
        (func (export "run") i32.const 42 call $new call $drop)
        (func (export "trap") i32.const 13 call $new call $drop))
      (core instance $run (instantiate $run
        (with "" (instance (export "new" (func $new)) (export "drop" (func $drop))))))
      (func (export "make") (result (own $exported-r)) (canon lift (core func $run "make")))
      (func (export "run") (canon lift (core func $run "run")))
      (func (export "trap") (canon lift (core func $run "trap"))))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker
        .root()
        .func_wrap("notify", |mut store, (x,): (u32,)| {
            assert_eq!(x, 42);
            *store.data_mut() += 1;
            Ok(())
        })?;
    let instance = linker.instantiate(&mut store, &c)?;
    instance
        .get_typed_func::<(), ()>(&mut store, "run")?
        .call(&mut store, ())?;
    let (resource,) = instance
        .get_typed_func::<(), (ResourceAny,)>(&mut store, "make")?
        .call(&mut store, ())?;
    resource.resource_drop(&mut store)?;
    assert_eq!(*store.data(), 2);
    // A destructor's trap also unwinds the `resource.drop` that called it.
    let trap = instance.get_typed_func::<(), ()>(&mut store, "trap")?;
    assert!(trap.call(&mut store, ()).is_err());
    let trace = store.finish_recording()?;
    let replay = modules.replay_all(&trace).await?;
    let count = replay
        .instances()
        .iter()
        .find_map(|i| i.get_global(replay.store(), "count"))
        .unwrap();
    assert_eq!(count.get(replay.store()).unwrap_i32(), 2);
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_to_component_adapter_and_transcoding() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (component $a
        (core module $m
          (memory (export "memory") 1)
          (global $next (mut i32) (i32.const 64))
          (func (export "realloc") (param i32 i32 i32 i32) (result i32)
            local.get 0 if (result i32) local.get 0 else
              global.get $next
              global.get $next local.get 3 i32.add global.set $next
            end)
          (func (export "echo") (param i32 i32) (result i32)
            i32.const 16 local.get 0 i32.store
            i32.const 20 local.get 1 i32.store
            i32.const 16))
        (core instance $m (instantiate $m))
        (func (export "echo") (param "s" string) (result string)
          (canon lift (core func $m "echo") (memory (core memory $m "memory"))
            (realloc (core func $m "realloc")))))
      (component $b
        (import "echo" (func $echo (param "s" string) (result string)))
        (core module $alloc
          (memory (export "memory") 1)
          (global $next (mut i32) (i32.const 64))
          (func (export "realloc") (param i32 i32 i32 i32) (result i32)
            local.get 0 if (result i32) local.get 0 else
              global.get $next
              global.get $next local.get 3 i32.add global.set $next
            end))
        (core instance $alloc (instantiate $alloc))
        (core func $echo (canon lower (func $echo)
          (memory (core memory $alloc "memory")) (realloc (core func $alloc "realloc")) string-encoding=utf16))
        (core module $m
          (import "" "echo" (func $echo (param i32 i32 i32)))
          (func (export "run") (param i32 i32) (result i32)
            local.get 0 local.get 1 i32.const 16 call $echo i32.const 16))
        (core instance $m (instantiate $m (with "" (instance (export "echo" (func $echo))))))
        (func (export "run") (param "s" string) (result string)
          (canon lift (core func $m "run") (memory (core memory $alloc "memory"))
            (realloc (core func $alloc "realloc")) string-encoding=utf16)))
      (instance $a (instantiate $a))
      (instance $b (instantiate $b (with "echo" (func $a "echo"))))
      (export "run" (func $b "run")))"#,
    )?;
    let instance = Linker::new(&e).instantiate(&mut store, &c)?;
    let run = instance.get_typed_func::<(&str,), (String,)>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ("héllo 🌍",))?, ("héllo 🌍".into(),));
    let trace = Trace::from_bytes(store.finish_recording()?.as_bytes().to_vec())?;
    let replay = modules.replay_all(&trace).await?;
    assert!(replay.instances().len() >= 3);
    // The transcoders' writes are replayed: `a`'s memory holds the string in
    // UTF-8, and `b`'s in UTF-16.
    let utf8 = "héllo 🌍".as_bytes().to_vec();
    let utf16 = "héllo 🌍"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    let memories = replay
        .instances()
        .iter()
        .filter_map(|i| i.get_memory(replay.store(), "memory"))
        .map(|m| m.data(replay.store()).to_vec())
        .collect::<Vec<_>>();
    for bytes in [utf8, utf16] {
        assert!(
            memories
                .iter()
                .any(|m| m.windows(bytes.len()).any(|w| w == bytes))
        );
    }
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_async_host_and_trap_during_startup() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (import "host" (func $host))
      (core func $host (canon lower (func $host)))
      (core module $m
        (import "" "host" (func $host))
        (func $start call $host unreachable)
        (start $start))
      (core instance $m (instantiate $m (with "" (instance (export "host" (func $host)))))))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker.root().func_wrap_async("host", |_, (): ()| {
        Box::new(async {
            tokio::task::yield_now().await;
            Ok(())
        })
    })?;
    let error = linker.instantiate_async(&mut store, &c).await.unwrap_err();
    assert_eq!(
        error.downcast_ref::<Trap>(),
        Some(&Trap::UnreachableCodeReached)
    );
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[cfg(feature = "component-model-async")]
#[tokio::test]
async fn concurrent_component_activations_can_finish_out_of_order() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Recording))
        .wasm_component_model_async(true);
    let e = Engine::new(&config)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (type $t (func async (param "x" u32) (result u32)))
      (import "host" (func $host (type $t)))
      (core func $host (canon lower (func $host)))
      (core module $m
        (import "" "host" (func $host (param i32) (result i32)))
        (func (export "run") (param i32) (result i32) local.get 0 call $host))
      (core instance $m (instantiate $m (with "" (instance (export "host" (func $host))))))
      (func (export "run") (type $t) (canon lift (core func $m "run"))))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker
        .root()
        .func_wrap_concurrent("host", |_, (x,): (u32,)| {
            Box::pin(async move {
                tokio::task::yield_now().await;
                if x == 2 {
                    tokio::task::yield_now().await;
                }
                Ok((x + 10,))
            })
        })?;
    let a = linker.instantiate_async(&mut store, &c).await?;
    let b = linker.instantiate_async(&mut store, &c).await?;
    let a = a.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
    let b = b.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
    store
        .run_concurrent(async |accessor| -> Result<()> {
            let (a, b) = tokio::join!(
                a.call_concurrent(accessor, (1,)),
                b.call_concurrent(accessor, (2,))
            );
            assert_eq!(a?, (11,));
            assert_eq!(b?, (12,));
            Ok(())
        })
        .await??;
    let trace = store.finish_recording()?;
    #[cfg(feature = "debug")]
    check_rewinds(&modules, config.clone(), &trace).await?;
    config.rr(Some(RrConfig::Replaying));
    modules.replay_with(&Engine::new(&config)?, &trace).await?;
    Ok(())
}

#[cfg(feature = "component-model-async")]
#[tokio::test]
async fn component_async_adapter_callbacks() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Recording))
        .wasm_component_model_async(true);
    let e = Engine::new(&config)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (type $t (func async (param "x" u32) (result u32)))
      (import "host" (func $host (type $t)))
      (component $a
        (type $t (func async (param "x" u32) (result u32)))
        (import "host" (func $host (type $t)))
        (core func $host (canon lower (func $host)))
        (core module $m
          (import "" "host" (func $host (param i32) (result i32)))
          (func (export "run") (param i32) (result i32) local.get 0 call $host))
        (core instance $m (instantiate $m (with "" (instance (export "host" (func $host))))))
        (func (export "run") (type $t) (canon lift (core func $m "run"))))
      (instance $a (instantiate $a (with "host" (func $host))))
      (instance $b (instantiate $a (with "host" (func $a "run"))))
      (export "run" (func $b "run")))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker
        .root()
        .func_wrap_concurrent("host", |_, (x,): (u32,)| {
            Box::pin(async move {
                tokio::task::yield_now().await;
                Ok((x + 1,))
            })
        })?;
    let instance = linker.instantiate_async(&mut store, &c).await?;
    let run = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
    assert_eq!(run.call_async(&mut store, (41,)).await?, (42,));
    let trace = store.finish_recording()?;
    #[cfg(feature = "debug")]
    check_rewinds(&modules, config.clone(), &trace).await?;
    config.rr(Some(RrConfig::Replaying));
    modules.replay_with(&Engine::new(&config)?, &trace).await?;
    Ok(())
}

#[cfg(feature = "component-model-async")]
#[tokio::test]
async fn component_async_stream_wait() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::{Linker, StreamAny};
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .rr(Some(RrConfig::Recording));
    let engine = Engine::new(&config)?;
    let mut store = Store::new_recording(&engine, ())?;
    let component = modules.component(
        &engine,
        r#"
(component
    (type $s (stream u8))

    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))

    (core module $m
        (import "" "stream.new" (func $stream.new (result i64)))
        (import "" "task.return" (func $task.return))
        (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
        (import "" "waitable.join" (func $waitable.join (param i32 i32)))
        (import "" "waitable-set.wait" (func $waitable-set.wait (param i32 i32) (result i32)))
        (import "" "waitable-set.drop" (func $waitable-set.drop (param i32)))
        (import "" "mem" (memory 1))

        (global $w (mut i32) (i32.const 0))

        (func (export "mk") (result i32)
            (local $r i32) (local $tmp i64)
            (local.set $tmp (call $stream.new))
            (local.set $r (i32.wrap_i64 (local.get $tmp)))
            (global.set $w (i32.wrap_i64 (i64.shr_u (local.get $tmp) (i64.const 32))))
            local.get $r
        )

        (func (export "run") (result i32)
            (local $ws i32)
            (local.set $ws (call $waitable-set.new))
            (call $waitable.join (global.get $w) (local.get $ws))
            (call $waitable-set.wait (local.get $ws) (i32.const 0))
            i32.const 3 ;; EVENT_STREAM_WRITE
            i32.ne
            if unreachable end

            (if (i32.ne (i32.load (i32.const 0)) (global.get $w))
              (then unreachable))
            (if (i32.ne (i32.load (i32.const 4)) (i32.const 1)) ;; DROPPED | (0 << 4)
              (then unreachable))

            call $task.return

            i32.const 0 ;; CALLBACK_CODE_EXIT
        )

        (func (export "cb") (param i32 i32 i32) (result i32) unreachable)
    )
    (core func $stream.new (canon stream.new $s))
    (core func $task.return (canon task.return))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $waitable-set.wait (canon waitable-set.wait (memory (core memory $libc "mem"))))
    (core func $waitable-set.drop (canon waitable-set.drop))
    (core instance $i (instantiate $m
        (with "" (instance
            (export "stream.new" (func $stream.new))
            (export "task.return" (func $task.return))
            (export "waitable-set.new" (func $waitable-set.new))
            (export "waitable.join" (func $waitable.join))
            (export "waitable-set.wait" (func $waitable-set.wait))
            (export "waitable-set.drop" (func $waitable-set.drop))
            (export "mem" (memory $libc "mem"))
        ))
    ))
    (func (export "mk") (result (stream u8))
        (canon lift (core func $i "mk")))
    (func (export "run") async
        (canon lift (core func $i "run") async (callback (core func $i "cb"))))
)
        "#,
    )?;
    let instance = Linker::new(&engine).instantiate(&mut store, &component)?;
    let mk = instance.get_typed_func::<(), (StreamAny,)>(&mut store, "mk")?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    store
        .run_concurrent(async |store| {
            let (mut stream,) = mk.call_concurrent(store, ()).await?;
            tokio::try_join! {
                async {
                    run.call_concurrent(store, ()).await?;
                    wasmtime::error::Ok(())
                },
                async {
                    store.with(|store| stream.close(store))?;
                    wasmtime::error::Ok(())
                }
            }?;
            wasmtime::error::Ok(())
        })
        .await??;
    let trace = store.finish_recording()?;
    #[cfg(feature = "debug")]
    check_rewinds(&modules, config.clone(), &trace).await?;
    config.rr(Some(RrConfig::Replaying));
    modules.replay_with(&Engine::new(&config)?, &trace).await?;
    Ok(())
}

#[cfg(feature = "component-model-async")]
#[tokio::test]
async fn component_async_lift_callback() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Recording))
        .wasm_component_model_async(true);
    let e = Engine::new(&config)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (core func $return (canon task.return (result u32)))
      (core module $m
        (import "" "return" (func $return (param i32)))
        (global $calls (export "calls") (mut i32) (i32.const 0))
        (func (export "run") (result i32) i32.const 1)
        (func (export "cb") (param i32 i32 i32) (result i32)
          global.get $calls i32.const 1 i32.add global.set $calls
          i32.const 42 call $return i32.const 0))
      (core instance $m (instantiate $m (with "" (instance (export "return" (func $return))))))
      (func (export "run") async (result u32)
        (canon lift (core func $m "run") async (callback (core func $m "cb")))))"#,
    )?;
    let instance = Linker::new(&e).instantiate_async(&mut store, &c).await?;
    let run = instance.get_typed_func::<(), (u32,)>(&mut store, "run")?;
    assert_eq!(run.call_async(&mut store, ()).await?, (42,));
    let trace = store.finish_recording()?;
    #[cfg(feature = "debug")]
    check_rewinds(&modules, config.clone(), &trace).await?;
    config.rr(Some(RrConfig::Replaying));
    let replay = modules.replay_with(&Engine::new(&config)?, &trace).await?;
    let calls = replay.instances()[0]
        .get_global(replay.store(), "calls")
        .unwrap();
    assert_eq!(calls.get(replay.store()).unwrap_i32(), 1);
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_imported_core_module() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (import "host" (func $host (param "x" u32) (result u32)))
      (import "module" (core module $m
        (import "" "host" (func (param i32) (result i32)))
        (export "run" (func (param i32) (result i32)))))
      (core func $host (canon lower (func $host)))
      (core instance $m (instantiate $m (with "" (instance (export "host" (func $host))))))
      (func (export "run") (param "x" u32) (result u32) (canon lift (core func $m "run"))))"#,
    )?;
    let module = modules.compile(
        &e,
        r#"(module
      (import "" "host" (func $host (param i32) (result i32)))
      (func (export "run") (param i32) (result i32) local.get 0 call $host))"#,
    )?;
    let mut linker = Linker::new(&e);
    linker.root().module("module", &module)?;
    linker
        .root()
        .func_wrap("host", |_, (x,): (u32,)| Ok((x + 1,)))?;
    let instance = linker.instantiate(&mut store, &c)?;
    let run = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, (41,))?, (42,));
    let trace = store.finish_recording()?;
    modules.replay_all(&trace).await?;
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_without_core_instances() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::{Linker, ResourceAny};
    let e = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&e, ())?;
    let c = modules.component(
        &e,
        r#"(component
      (type $r (resource (rep i32)))
      (export $r-export "r" (type $r))
      (core func $new (canon resource.new $r))
      (func (export "make") (param "x" u32) (result (own $r-export)) (canon lift (core func $new))))"#,
    )?;
    let instance = Linker::new(&e).instantiate(&mut store, &c)?;
    let make = instance.get_typed_func::<(u32,), (ResourceAny,)>(&mut store, "make")?;
    let (resource,) = make.call(&mut store, (42,))?;
    resource.resource_drop(&mut store)?;
    let trace = store.finish_recording()?;
    assert!(modules.replay_all(&trace).await?.instances().is_empty());
    Ok(())
}

#[cfg(feature = "component-model-async")]
#[tokio::test]
async fn component_async_lower_futures_and_cancellation() -> Result<()> {
    let mut modules = Modules::default();
    use wasmtime::component::Linker;
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Recording))
        .wasm_component_model_async(true)
        .wasm_component_model_more_async_builtins(true);
    let e = Engine::new(&config)?;
    let mut store = Store::new_recording(&e, ())?;
    // The component-model suite's cancellation scenario exercises async
    // lowering, guest callbacks, future transfers, and subtask cancellation.
    let c = modules.component(&e, include_str!("rr_async_component.wat"))?;
    let instance = Linker::new(&e).instantiate_async(&mut store, &c).await?;
    let run = instance.get_typed_func::<(), (u32,)>(&mut store, "run")?;
    assert_eq!(run.call_async(&mut store, ()).await?, (42,));
    let trace = store.finish_recording()?;
    #[cfg(feature = "debug")]
    check_rewinds(&modules, config.clone(), &trace).await?;
    config.rr(Some(RrConfig::Replaying));
    modules.replay_with(&Engine::new(&config)?, &trace).await?;
    Ok(())
}

#[cfg(feature = "component-model")]
#[tokio::test]
async fn component_bytecode_provides_its_nested_modules() -> Result<()> {
    use wasmtime::component::Linker;
    let wasm = r#"(component
        (core module $a (func (export "f") (result i32) i32.const 1))
        (component $inner
            (core module $b (func (export "g") (result i32) i32.const 2))
            (core instance (instantiate $b)))
        (core instance (instantiate $a))
        (instance (instantiate $inner)))"#;
    let e = engine(RrConfig::Recording)?;
    let modules = core_modules(&e, wasm)?;
    assert_eq!(modules.len(), 2);
    let mut store = Store::new_recording(&e, ())?;
    Linker::new(&e).instantiate(&mut store, &component::Component::new(&e, wasm)?)?;
    let trace = store.finish_recording()?;
    assert_eq!(
        trace.module_checksums()?,
        modules.iter().map(|(c, _)| *c).collect::<Vec<_>>()
    );
    let mut replay = Replay::new(&engine(RrConfig::Replaying)?, trace)?;
    replay.add_bytecode(wasm.as_bytes())?;
    assert_eq!(replay.run().await?, ReplayStop::Finished);
    assert_eq!(replay.instances().len(), 2);
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn gc_during_callbacks_sees_parked_roots() -> Result<()> {
    let mut modules = Modules::default();
    const WAT: &str = r#"
    (module
      (type $s (struct (field (mut i32)) (field (mut (ref null $s)))))
      (import "" "host" (func $host))
      (func $build (param $n i32) (param $base i32) (result (ref null $s))
        (local $i i32) (local $x (ref null $s))
        loop
          (local.set $x (struct.new $s (i32.add (local.get $base) (local.get $i)) (local.get $x)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $i) (local.get $n)))
        end
        local.get $x)
      (func $sum (param $x (ref null $s)) (result i32) (local $sum i32)
        block
          loop
            (br_if 1 (ref.is_null (local.get $x)))
            (local.set $sum (i32.add (local.get $sum) (struct.get $s 0 (local.get $x))))
            (local.set $x (struct.get $s 1 (local.get $x)))
            br 0
          end
        end
        local.get $sum)
      (func (export "churn") (result i32)
        (local $k i32) (local $t i32)
        loop
          (local.set $t (i32.add (local.get $t)
            (call $sum (call $build (i32.const 1000) (local.get $k)))))
          (local.set $k (i32.add (local.get $k) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $k) (i32.const 200)))
        end
        local.get $t)
      (func (export "run") (result i32)
        (local $x (ref null $s))
        (local.set $x (call $build (i32.const 500) (i32.const 7)))
        call $host
        (call $sum (local.get $x))))
    "#;
    let mk = |mode, collector| -> Result<Engine> {
        let mut config = Config::new();
        config
            .rr(Some(mode))
            .wasm_gc(true)
            .wasm_function_references(true)
            .collector(collector);
        Engine::new(&config)
    };
    for collector in [
        Collector::DeferredReferenceCounting,
        Collector::Null,
        Collector::Copying,
    ] {
        let recording = mk(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let host = Func::wrap(&mut store, |mut caller: Caller<'_, ()>| -> Result<()> {
            let churn = caller.get_export("churn").unwrap().into_func().unwrap();
            let churn = churn.typed::<(), i32>(&caller)?;
            churn.call(&mut caller, ())?;
            Ok(())
        });
        let module = modules.compile(&recording, WAT)?;
        let instance = Instance::new(&mut store, &module, &[host.into()])?;
        let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
        // The callback allocates enough to collect while `run` holds a list.
        assert_eq!(run.call(&mut store, ())?, (7..507).sum::<i32>());
        let trace = store.finish_recording()?;
        // Replay checks the recorded result.
        modules
            .replay_with(&mk(RrConfig::Replaying, collector)?, &trace)
            .await?;
    }
    Ok(())
}

#[cfg(feature = "gc")]
const GC_LIST: &str = r#"
(module
  (type $s (struct (field (mut i32)) (field (ref null $s))))
  (import "" "report" (func $report (param i32)))
  (global $list (export "list") (mut (ref null $s)) (ref.null $s))
  (func $churn (param $n i32)
    (local $i i32)
    loop
      (drop (struct.new $s (local.get $i) (ref.null $s)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if 0 (i32.lt_u (local.get $i) (local.get $n)))
    end)
  (func (export "step") (param $k i32) (result i32)
    (local $x (ref null $s)) (local $sum i32)
    ;; Existing objects change too: the previous head gains 100.
    (if (i32.eqz (ref.is_null (global.get $list)))
      (then (struct.set $s 0 (global.get $list)
              (i32.add (struct.get $s 0 (global.get $list)) (i32.const 100)))))
    (global.set $list (struct.new $s (local.get $k) (global.get $list)))
    (call $churn (i32.const 20000))
    (call $report (local.get $k))
    (local.set $x (global.get $list))
    block
      loop
        (br_if 1 (ref.is_null (local.get $x)))
        (local.set $sum (i32.add (local.get $sum) (struct.get $s 0 (local.get $x))))
        (local.set $x (struct.get $s 1 (local.get $x)))
        br 0
      end
    end
    local.get $sum))
"#;

#[cfg(feature = "gc")]
fn gc_engine(mode: RrConfig, collector: Collector) -> Result<Engine> {
    let mut config = Config::new();
    config
        .rr(Some(mode))
        .wasm_gc(true)
        .wasm_function_references(true)
        .collector(collector);
    Engine::new(&config)
}

/// The non-null `anyref` in `val`, as an unrooted reference.
#[cfg(feature = "gc")]
fn unrooted_anyref(val: Val) -> Option<Unrooted<AnyRef>> {
    val.unwrap_anyref().map(|r| r.unwrap_unrooted())
}

/// The values in the list in the `list` global, read through unrooted
/// references, which leave the replay's GC roots alone.
#[cfg(feature = "gc")]
fn gc_list(replay: &Replay) -> Result<Vec<i32>> {
    let instance = replay.instances()[0];
    let store = replay.store();
    let list = instance.get_global(&store, "list").unwrap();
    let mut values = Vec::new();
    let mut next = unrooted_anyref(list.get(&store));
    while let Some(node) = next {
        let node = node.as_struct(&store)?.unwrap();
        values.push(node.field(&store, 0)?.unwrap_i32());
        next = unrooted_anyref(node.field(&store, 1)?);
    }
    Ok(values)
}

#[cfg(feature = "gc")]
const EXCEPTIONS: &str = r#"
(module
  (tag $e (param i32))
  (func $throw (param i32) (throw $e (local.get 0)))
  ;; Throws and catches within the activation.
  (func (export "catch") (param i32) (result i32)
    (block $h (result i32)
      (try_table (catch $e $h) (call $throw (local.get 0)))
      (i32.const -1))
    (i32.add (i32.const 1)))
  ;; Throws an exception that reaches the host.
  (func (export "throw") (param i32)
    (call $throw (local.get 0)))
  (func (export "nop")))
"#;

#[cfg(feature = "gc")]
fn exceptions_engine(mode: RrConfig, collector: Collector) -> Result<Engine> {
    let mut config = Config::new();
    config
        .rr(Some(mode))
        .wasm_exceptions(true)
        .collector(collector);
    Engine::new(&config)
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn guest_exceptions_are_replayed() -> Result<()> {
    let mut modules = Modules::default();
    for collector in [
        Collector::DeferredReferenceCounting,
        Collector::Null,
        Collector::Copying,
    ] {
        let recording = exceptions_engine(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let module = modules.compile(&recording, EXCEPTIONS)?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let catch = instance.get_typed_func::<i32, i32>(&mut store, "catch")?;
        let throw = instance.get_typed_func::<i32, ()>(&mut store, "throw")?;
        assert_eq!(catch.call(&mut store, 5)?, 6);
        // The host takes the first exception that reaches it and leaves the
        // second one pending.
        let err = throw.call(&mut store, 7).unwrap_err();
        assert!(err.is::<ThrownException>());
        let exn = store.take_pending_exception()?.unwrap();
        assert_eq!(exn.field(&store, 0)?.unwrap_i32(), 7);
        assert!(
            throw
                .call(&mut store, 8)
                .unwrap_err()
                .is::<ThrownException>()
        );
        assert!(store.has_pending_exception());
        let trace = store.finish_recording()?;

        // Replay computes the exceptions itself, and has the last one pending,
        // as the call that threw it is the last thing that it replayed.
        let engine = exceptions_engine(RrConfig::Replaying, collector)?;
        let replay = modules.replay_with(&engine, &trace).await?;
        let exn = replay.pending_exception().unwrap();
        assert_eq!(exn.field(replay.store(), 0)?.unwrap_i32(), 8);

        // An exception is no longer pending once guest code runs again, even if
        // the host left it in the store.
        let mut store = Store::new_recording(&recording, ())?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let throw = instance.get_typed_func::<i32, ()>(&mut store, "throw")?;
        let nop = instance.get_typed_func::<(), ()>(&mut store, "nop")?;
        assert!(throw.call(&mut store, 9).is_err());
        nop.call(&mut store, ())?;
        assert!(store.has_pending_exception());
        let trace = store.finish_recording()?;
        let replay = modules.replay_with(&engine, &trace).await?;
        assert!(replay.pending_exception().is_none());
    }
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn exceptions_that_escape_components_are_replayed() -> Result<()> {
    use wasmtime::component::Linker;
    let mut modules = Modules::default();
    let recording = exceptions_engine(RrConfig::Recording, Collector::DeferredReferenceCounting)?;
    let mut store = Store::new_recording(&recording, ())?;
    let component = modules.component(
        &recording,
        r#"(component
      (core module $m
        (tag $e)
        (func (export "throw") (throw $e)))
      (core instance $m (instantiate $m))
      (func (export "throw") (canon lift (core func $m "throw"))))"#,
    )?;
    let instance = Linker::new(&recording).instantiate(&mut store, &component)?;
    let throw = instance.get_typed_func::<(), ()>(&mut store, "throw")?;
    // An exception that escapes a component traps.
    let err = throw.call(&mut store, ()).unwrap_err();
    assert_eq!(err.downcast_ref(), Some(&Trap::UncaughtException));
    assert!(store.has_pending_exception());
    let trace = store.finish_recording()?;

    // At the level of core Wasm, which is all that traces record and replay
    // runs, the exception just propagates out of the call, as the trace
    // requires. It is left pending alike.
    let engine = exceptions_engine(RrConfig::Replaying, Collector::DeferredReferenceCounting)?;
    let replay = modules.replay_with(&engine, &trace).await?;
    assert!(replay.pending_exception().is_some());
    Ok(())
}

#[cfg(feature = "gc")]
#[test]
fn host_functions_throwing_exceptions_poison_the_recording() -> Result<()> {
    let mut modules = Modules::default();
    let recording = exceptions_engine(RrConfig::Recording, Collector::DeferredReferenceCounting)?;
    let mut store = Store::new_recording(&recording, ())?;
    // The host rethrows the exception that a nested guest call threw, and the
    // outer guest code catches it.
    let rethrow = Func::wrap(&mut store, |mut caller: Caller<'_, ()>| -> Result<()> {
        let throw = caller.get_export("throw").unwrap().into_func().unwrap();
        throw.typed::<(), ()>(&caller)?.call(&mut caller, ())
    });
    let module = modules.compile(
        &recording,
        r#"(module
        (tag $e)
        (import "" "rethrow" (func $rethrow))
        (func (export "throw") (throw $e))
        (func (export "run") (result i32)
          (block $h
            (try_table (catch $e $h) (call $rethrow))
            (return (i32.const 0)))
          (i32.const 1)))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[rethrow.into()])?;
    let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
    // Recording fails the rest of the call once the host throws.
    assert!(run.call(&mut store, ()).is_err());
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("host functions throwing exceptions"), "{err}");
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn gc_heaps_are_replayed() -> Result<()> {
    let mut modules = Modules::default();
    for collector in [
        Collector::DeferredReferenceCounting,
        Collector::Null,
        Collector::Copying,
    ] {
        let recording = gc_engine(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let report = Func::wrap(&mut store, |_: i32| ());
        let module = modules.compile(&recording, GC_LIST)?;
        let instance = Instance::new(&mut store, &module, &[report.into()])?;
        let step = instance.get_typed_func::<i32, i32>(&mut store, "step")?;
        for k in 0..6 {
            // Fails with the null collector once its heap is exhausted, which
            // replay reproduces.
            if step.call(&mut store, k).is_err() {
                break;
            }
        }
        let trace = store.finish_recording()?;
        let engine = gc_engine(RrConfig::Replaying, collector)?;
        let replay = modules.replay_with(&engine, &trace).await?;
        let list = gc_list(&replay)?;
        assert!(list.len() >= 2, "{collector:?}");
        assert!(list[1..].iter().rev().zip(100..).all(|(a, b)| *a == b));
    }
    Ok(())
}

#[cfg(feature = "gc")]
#[test]
fn host_mutation_of_gc_objects_poisons_the_recording() -> Result<()> {
    let mut modules = Modules::default();
    let recording = gc_engine(RrConfig::Recording, Collector::Auto)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(&mut store, |_: i32| ());
    let module = modules.compile(&recording, GC_LIST)?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    let step = instance.get_typed_func::<i32, i32>(&mut store, "step")?;
    step.call(&mut store, 1)?;
    let list = instance.get_global(&mut store, "list").unwrap();
    let head = unrooted_anyref(list.get(&store)).unwrap();
    let head = head.to_rooted(&mut store)?;
    let head = head.as_struct(&store)?.unwrap().to_rooted(&mut store)?;
    assert!(head.set_field(&mut store, 0, Val::I32(7)).is_err());
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("host mutation of GC objects"), "{err}");
    Ok(())
}

#[cfg(feature = "gc")]
#[test]
fn host_allocation_of_gc_objects_poisons_the_recording() -> Result<()> {
    let recording = gc_engine(RrConfig::Recording, Collector::Auto)?;

    let mut store = Store::new_recording(&recording, ())?;
    let ty = StructType::new(
        &recording,
        [FieldType::new(
            Mutability::Var,
            StorageType::ValType(ValType::I32),
        )],
    )?;
    let pre = StructRefPre::new(&mut store, ty)?;
    assert!(StructRef::new(&mut store, &pre, &[Val::I32(1)]).is_err());
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("host allocation of GC objects"), "{err}");

    let mut store = Store::new_recording(&recording, ())?;
    assert!(ExternRef::new(&mut store, 1_u32).is_err());
    let err = store.finish_recording().err().unwrap().to_string();
    assert!(err.contains("host allocation of GC objects"), "{err}");
    Ok(())
}

/// The output channels that tests record on: `TEST_CHANNEL + stream`, for
/// streams below 10.
const TEST_CHANNEL: u32 = 1000;

/// Records `text` as output of `stream`.
fn record_text(store: impl AsContextMut, stream: u32, text: &str) -> Result<()> {
    rr::record_output(store, TEST_CHANNEL + stream, text.as_bytes())
}

/// Replays the rest of a trace, returning the output that it reaches, as
/// `(channel, bytes)`.
async fn replay_output(replay: &mut Replay) -> Result<Vec<(u32, Vec<u8>)>> {
    let mut output = Vec::new();
    loop {
        match replay.run().await? {
            ReplayStop::Finished => return Ok(output),
            ReplayStop::Output { channel, bytes } => output.push((channel, bytes)),
            stop => bail!("unexpected replay stop: {stop:?}"),
        }
    }
}

/// Replays the rest of a trace, returning the output that it reaches on the
/// tests' channels, as `(stream, text)`.
async fn replay_text(replay: &mut Replay) -> Result<Vec<(u32, String)>> {
    Ok(replay_output(replay)
        .await?
        .into_iter()
        .map(|(channel, bytes)| (channel - TEST_CHANNEL, String::from_utf8(bytes).unwrap()))
        .collect())
}

/// A guest that prints through a host function which records its output.
fn printing(modules: &mut Modules) -> Result<(Store<()>, TypedFunc<i32, ()>)> {
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let print = Func::wrap(
        &mut store,
        |mut caller: Caller<'_, ()>, stream: i32, ptr: i32, len: i32| -> Result<()> {
            let memory = caller.get_export("memory").unwrap().into_memory().unwrap();
            let bytes = &memory.data(&caller)[ptr as usize..][..len as usize];
            let text = String::from_utf8(bytes.to_vec())?;
            record_text(&mut caller, stream as u32, &text)
        },
    );
    let module = modules.compile(
        &recording,
        r#"(module
        (import "" "print" (func $print (param i32 i32 i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "tick err")
        (func (export "run") (param $n i32)
            (loop $l
                (call $print (i32.const 1) (i32.const 0) (i32.const 4))
                (call $print (i32.const 2) (i32.const 5) (i32.const 3))
                (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[print.into()])?;
    let run = instance.get_typed_func::<i32, ()>(&mut store, "run")?;
    Ok((store, run))
}

#[tokio::test]
async fn output_is_replayed_in_order() -> Result<()> {
    let mut modules = Modules::default();
    let (mut store, run) = printing(&mut modules)?;
    record_text(&mut store, 0, "start")?;
    run.call(&mut store, 2)?;
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay(&trace)?;
    let seen = replay_text(&mut replay).await?;
    drop(replay);
    let text = |stream, text: &str| (stream, text.to_string());
    assert_eq!(
        seen,
        [
            text(0, "start"),
            text(1, "tick"),
            text(2, "err"),
            text(1, "tick"),
            text(2, "err"),
        ]
    );
    // Recording outside of a recording does nothing.
    record_text(&mut store, 0, "ignored")?;
    Ok(())
}

#[tokio::test]
async fn output_sinks_record_at_the_next_boundary() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    // One sink for each stream, kept in the store's data.
    let mut store = Store::new_recording(&recording, Vec::new())?;
    let sinks = (0..10)
        .map(|stream| store.rr_output_sink(TEST_CHANNEL + stream))
        .collect::<Result<Vec<_>>>()?;
    *store.data_mut() = sinks.clone();
    let record = |stream: u32, text: &str| sinks[stream as usize].record(text.as_bytes());
    // Output before the first boundary is buffered until it.
    record(9, "early");
    // A host function records through a sink, as code without access to
    // the store would, on another thread.
    let print = Func::wrap(
        &mut store,
        move |caller: Caller<'_, Vec<rr::OutputSink>>, stream: i32| {
            let sink = caller.data()[stream as usize].clone();
            std::thread::spawn(move || sink.record(b"sunk"))
                .join()
                .unwrap();
        },
    );
    let module = modules.compile(
        &recording,
        r#"(module (import "" "print" (func $print (param i32)))
             (func (export "run") (call $print (i32.const 1)) (call $print (i32.const 2))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[print.into()])?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    run.call(&mut store, ())?;
    record_text(&mut store, 0, "direct")?;
    record(3, "last");
    let trace = store.finish_recording()?;
    // Recording after the end does nothing.
    record(4, "ignored");

    let mut replay = modules.new_replay(&trace)?;
    let seen = replay_text(&mut replay).await?;
    // Direct output is recorded immediately; sunk output at the next boundary,
    // which for the last is the end of the recording.
    let streams = seen.iter().map(|(s, _)| *s).collect::<Vec<_>>();
    assert_eq!(streams, [9, 1, 2, 0, 3]);
    Ok(())
}

/// Recording WASI guests' output with `wasmtime_wasi::rr`, and replaying it.
mod wasi {
    use super::replay_output;
    use test_programs_artifacts::*;
    use wasmtime::component::{Component, ResourceTable};
    use wasmtime::rr::{Replay, ReplayStop, Trace};
    use wasmtime::{Engine, Result, RrConfig, Store, format_err};
    use wasmtime_wasi::cli::{IsTerminal, StdoutStream};
    use wasmtime_wasi::p2::pipe::MemoryOutputPipe;
    use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

    /// The output channels that these tests record stdout and stderr on.
    const STDOUT: u32 = 0;
    const STDERR: u32 = 1;

    fn engine(mode: RrConfig) -> Engine {
        test_programs_artifacts::engine(|config| {
            config.rr(Some(mode));
            config.wasm_component_model_async(true);
        })
    }

    /// Store data for recording.
    #[derive(Default)]
    struct Host {
        p1: Option<wasmtime_wasi::p1::WasiP1Ctx>,
        wasi: Option<WasiCtx>,
        table: ResourceTable,
    }

    impl WasiView for Host {
        fn ctx(&mut self) -> WasiCtxView<'_> {
            WasiCtxView {
                ctx: self.wasi.as_mut().unwrap(),
                table: &mut self.table,
            }
        }
    }

    /// What a recording wrote to stdout and stderr.
    struct Recorded {
        trace: Trace,
        /// The bytecode of the recorded program, which replay needs.
        wasm: Vec<u8>,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    }

    /// Starts recording in a new store, returning it with a WASI context
    /// builder whose output is recorded, and the pipes the output also goes to.
    fn start_recording(
        args: &[&str],
        async_only: bool,
    ) -> Result<(
        Store<Host>,
        WasiCtxBuilder,
        MemoryOutputPipe,
        MemoryOutputPipe,
    )> {
        let store = Store::new_recording(&engine(RrConfig::Recording), Host::default())?;
        let stdout = MemoryOutputPipe::new(1 << 20);
        let stderr = MemoryOutputPipe::new(1 << 20);
        let mut builder = WasiCtxBuilder::new();
        builder.args(args);
        if async_only {
            builder
                .stdout(AsyncOnly(stdout.clone()))
                .stderr(AsyncOnly(stderr.clone()));
        } else {
            builder.stdout(stdout.clone()).stderr(stderr.clone());
        }
        Ok((store, builder, stdout, stderr))
    }

    /// Records the output of `store`'s WASI context, once it is built.
    fn record_output(
        store: &mut Store<Host>,
        ctx: impl Fn(&mut Host) -> &mut WasiCtx,
    ) -> Result<()> {
        let stdout = store.rr_output_sink(STDOUT)?;
        let stderr = store.rr_output_sink(STDERR)?;
        let ctx = ctx(store.data_mut());
        ctx.rr_record_stdout(stdout);
        ctx.rr_record_stderr(stderr);
        Ok(())
    }

    /// An output stream with only an `AsyncWrite` implementation, whose
    /// WASIp2 stream is the default adapter around it.
    struct AsyncOnly(MemoryOutputPipe);

    impl IsTerminal for AsyncOnly {
        fn is_terminal(&self) -> bool {
            false
        }
    }

    impl StdoutStream for AsyncOnly {
        fn async_stream(&self) -> Box<dyn tokio::io::AsyncWrite + Send + Sync> {
            self.0.async_stream()
        }
    }

    fn finish(
        mut store: Store<Host>,
        path: &str,
        stdout: MemoryOutputPipe,
        stderr: MemoryOutputPipe,
    ) -> Result<Recorded> {
        let trace = store.finish_recording()?;
        Ok(Recorded {
            trace,
            wasm: std::fs::read(path)?,
            stdout: stdout.contents().to_vec(),
            stderr: stderr.contents().to_vec(),
        })
    }

    async fn record_p1(path: &str, args: &[&str]) -> Result<Recorded> {
        let (mut store, mut builder, stdout, stderr) = start_recording(args, false)?;
        store.data_mut().p1 = Some(builder.build_p1());
        record_output(&mut store, |h| h.p1.as_mut().unwrap().ctx().ctx)?;
        let engine = store.engine().clone();
        let mut linker = wasmtime::Linker::<Host>::new(&engine);
        wasmtime_wasi::p1::add_to_linker_async(&mut linker, |h| h.p1.as_mut().unwrap())?;
        let module = wasmtime::Module::from_file(&engine, path)?;
        let instance = linker.instantiate_async(&mut store, &module).await?;
        let start = instance.get_typed_func::<(), ()>(&mut store, "_start")?;
        start.call_async(&mut store, ()).await?;
        finish(store, path, stdout, stderr)
    }

    async fn record_p2(path: &str, args: &[&str], async_only: bool) -> Result<Recorded> {
        let (mut store, mut builder, stdout, stderr) = start_recording(args, async_only)?;
        store.data_mut().wasi = Some(builder.build());
        record_output(&mut store, |h| h.wasi.as_mut().unwrap())?;
        let engine = store.engine().clone();
        let mut linker = wasmtime::component::Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        let component = Component::from_file(&engine, path)?;
        let command = wasmtime_wasi::p2::bindings::Command::instantiate_async(
            &mut store, &component, &linker,
        )
        .await?;
        command
            .wasi_cli_run()
            .call_run(&mut store)
            .await?
            .map_err(|()| format_err!("run failed"))?;
        finish(store, path, stdout, stderr)
    }

    async fn record_p3(path: &str, args: &[&str]) -> Result<Recorded> {
        let (mut store, mut builder, stdout, stderr) = start_recording(args, false)?;
        store.data_mut().wasi = Some(builder.build());
        record_output(&mut store, |h| h.wasi.as_mut().unwrap())?;
        let engine = store.engine().clone();
        let mut linker = wasmtime::component::Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        wasmtime_wasi::p3::add_to_linker(&mut linker)?;
        let component = Component::from_file(&engine, path)?;
        let command = wasmtime_wasi::p3::bindings::Command::instantiate_async(
            &mut store, &component, &linker,
        )
        .await?;
        store
            .run_concurrent(async move |store| command.wasi_cli_run().call_run(store).await)
            .await??
            .map_err(|()| format_err!("run failed"))?;
        finish(store, path, stdout, stderr)
    }

    /// One write that a guest's output stream accepted, as recorded.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Output {
        channel: u32,
        bytes: Vec<u8>,
    }

    fn output(channel: u32, bytes: &str) -> Output {
        Output {
            channel,
            bytes: bytes.as_bytes().to_vec(),
        }
    }

    /// Replays `recorded`, checking that it reaches exactly the recorded output,
    /// and returns the writes that it does, in order.
    async fn check_replay(recorded: &Recorded) -> Result<Vec<Output>> {
        let mut replay = Replay::new(&engine(RrConfig::Replaying), recorded.trace.clone())?;
        replay.add_bytecode(&recorded.wasm)?;
        let writes = replay_output(&mut replay)
            .await?
            .into_iter()
            .map(|(channel, bytes)| {
                assert!(
                    channel == STDOUT || channel == STDERR,
                    "output on unexpected channel {channel}"
                );
                Output { channel, bytes }
            })
            .collect::<Vec<_>>();
        // The writes are the same output, split as the guest wrote it.
        let concat = |channel| {
            writes
                .iter()
                .filter(|w| w.channel == channel)
                .flat_map(|w| w.bytes.iter().copied())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            String::from_utf8_lossy(&concat(STDOUT)),
            String::from_utf8_lossy(&recorded.stdout)
        );
        assert_eq!(
            String::from_utf8_lossy(&concat(STDERR)),
            String::from_utf8_lossy(&recorded.stderr)
        );
        assert!(writes.iter().all(|w| !w.bytes.is_empty()));
        Ok(writes)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p1_stdout_and_stderr() -> Result<()> {
        let recorded = record_p1(P1_CLI_HELLO_STDOUT, &["hello"]).await?;
        assert_eq!(recorded.stdout, b"hello, world\n");
        assert_eq!(recorded.stderr, b"hello, world\n");
        let writes = check_replay(&recorded).await?;
        assert_eq!(
            writes,
            [
                output(STDOUT, "hello, world\n"),
                output(STDERR, "hello, world\n"),
            ]
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p1_many_writes() -> Result<()> {
        let recorded = record_p1(P1_CLI_MUCH_STDOUT, &["much", "abc", "50"]).await?;
        assert_eq!(recorded.stdout, "abc".repeat(50).as_bytes());
        let writes = check_replay(&recorded).await?;
        assert_eq!(writes, vec![output(STDOUT, "abc"); 50]);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p2_stdout_and_stderr() -> Result<()> {
        let recorded = record_p2(P2_CLI_HELLO_STDOUT_COMPONENT, &["hello"], false).await?;
        assert_eq!(recorded.stdout, b"hello, world\n");
        assert_eq!(recorded.stderr, b"hello, world\n");
        let writes = check_replay(&recorded).await?;
        assert_eq!(
            writes,
            [
                output(STDOUT, "hello, world\n"),
                output(STDERR, "hello, world\n"),
            ]
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p2_many_writes() -> Result<()> {
        let recorded = record_p2(
            P2ADAPTED_CLI_MUCH_STDOUT_COMPONENT,
            &["much", "abc", "50"],
            false,
        )
        .await?;
        assert_eq!(recorded.stdout, "abc".repeat(50).as_bytes());
        let writes = check_replay(&recorded).await?;
        assert_eq!(writes, vec![output(STDOUT, "abc"); 50]);
        Ok(())
    }

    // With an inner stream whose WASIp2 stream is the default adapter around
    // its `AsyncWrite`, each write is still recorded once.
    #[tokio::test(flavor = "multi_thread")]
    async fn p2_default_adapter_records_once() -> Result<()> {
        let recorded = record_p2(P2_CLI_HELLO_STDOUT_COMPONENT, &["hello"], true).await?;
        assert_eq!(recorded.stdout, b"hello, world\n");
        assert_eq!(recorded.stderr, b"hello, world\n");
        let writes = check_replay(&recorded).await?;
        assert_eq!(
            writes,
            [
                output(STDOUT, "hello, world\n"),
                output(STDERR, "hello, world\n"),
            ]
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p3_stdout() -> Result<()> {
        let recorded = record_p3(P3_CLI_HELLO_STDOUT_COMPONENT, &["hello"]).await?;
        assert_eq!(recorded.stdout, b"hello, world\n");
        check_replay(&recorded).await?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn p3_many_writes() -> Result<()> {
        let recorded = record_p3(P3_CLI_MUCH_STDOUT_COMPONENT, &["much", "abc", "50"]).await?;
        assert_eq!(recorded.stdout, "abc".repeat(50).as_bytes());
        check_replay(&recorded).await?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn checkpoints_redeliver_output() -> Result<()> {
        let recorded = record_p1(P1_CLI_MUCH_STDOUT, &["much", "abc", "10"]).await?;
        let mut replay = Replay::new(&engine(RrConfig::Replaying), recorded.trace)?;
        replay.add_bytecode(&recorded.wasm)?;
        let stdout = |output: Vec<(u32, Vec<u8>)>| {
            output
                .into_iter()
                .inspect(|(channel, _)| assert_eq!(*channel, STDOUT))
                .flat_map(|(_, bytes)| bytes)
                .collect::<Vec<_>>()
        };

        let initial = replay.checkpoint()?;
        let mut checkpoint = None;
        let mut writes = 0;
        loop {
            match replay.run().await? {
                ReplayStop::Output { channel, bytes } => {
                    assert_eq!(channel, STDOUT);
                    assert_eq!(bytes, b"abc");
                    writes += 1;
                    if writes == 4 {
                        checkpoint = Some(replay.checkpoint()?);
                    }
                }
                ReplayStop::Finished => break,
                stop => panic!("unexpected stop {stop:?}"),
            }
        }
        assert_eq!(writes, 10);

        // Rewinding to after the fourth write re-delivers the remaining six.
        replay.restore(&checkpoint.unwrap())?;
        let output = replay_output(&mut replay).await?;
        assert_eq!(stdout(output), "abc".repeat(6).as_bytes());

        // Rewinding to the start re-delivers all of them.
        replay.restore(&initial)?;
        let output = replay_output(&mut replay).await?;
        assert_eq!(stdout(output), "abc".repeat(10).as_bytes());
        Ok(())
    }
}

/// A guest that counts in a global and in memory, grows its memory and table
/// part-way, and reports each step through a host function that records an
/// event.
const COUNTER: &str = r#"(module
  (import "" "report" (func $report (param i32)))
  (memory (export "memory") 1)
  (table (export "table") 1 funcref)
  (global $count (export "count") (mut i32) (i32.const 0))
  (func (export "run") (param $n i32) (local $i i32)
    (loop $l
      (global.set $count (i32.add (global.get $count) (i32.const 1)))
      (i32.store (i32.mul (local.get $i) (i32.const 4)) (global.get $count))
      (if (i32.eq (local.get $i) (i32.const 2))
        (then
          (drop (memory.grow (i32.const 1)))
          (drop (table.grow (ref.null func) (i32.const 3)))))
      (call $report (local.get $i))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (local.get $n))))))"#;

fn record_counter(modules: &mut Modules, steps: i32) -> Result<rr::Trace> {
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(&mut store, |mut caller: Caller<'_, ()>, i: i32| {
        record_step(&mut caller, i)
    });
    let module = modules.compile(&recording, COUNTER)?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    let run = instance.get_typed_func::<i32, ()>(&mut store, "run")?;
    run.call(&mut store, steps)?;
    store.finish_recording()
}

const PAGES: &str = r#"
(module
  (import "" "report" (func $report (param i32)))
  (memory (export "memory") 4)
  (data (i32.const 0) "abc")
  (func (export "step") (param $k i32)
    (i32.store (i32.mul (local.get $k) (i32.const 8192))
               (i32.add (local.get $k) (i32.const 1)))
    (memory.fill (i32.add (i32.const 100000) (i32.mul (local.get $k) (i32.const 16)))
                 (local.get $k) (i32.const 16))
    (call $report (local.get $k))))
"#;

const PAGES_SEGMENT: &str = r#"
(module
  (import "" "memory" (memory 4))
  (data (i32.const 150000) "xyz"))
"#;

/// Guest stores and bulk writes, host writes, and another instance's data
/// segment, each writing a few bytes of memory at a time.
fn record_pages(modules: &mut Modules) -> Result<rr::Trace> {
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(
        &mut store,
        |mut caller: Caller<'_, ()>, k: i32| -> Result<()> {
            record_step(&mut caller, k)?;
            let memory = caller.get_export("memory").unwrap().into_memory().unwrap();
            memory.write(&mut caller, 200_000 + k as usize, &[k as u8 + 1; 3])?;
            Ok(())
        },
    );
    let module = modules.compile(&recording, PAGES)?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    let step = instance.get_typed_func::<i32, ()>(&mut store, "step")?;
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    for k in 0..6 {
        if k == 3 {
            let module = modules.compile(&recording, PAGES_SEGMENT)?;
            Instance::new(&mut store, &module, &[memory.into()])?;
        }
        step.call(&mut store, k)?;
    }
    store.finish_recording()
}

/// The output channel on which tests mark the steps of a guest.
const STEP: u32 = TEST_CHANNEL + 10;

/// Records that the guest reached step `i`.
fn record_step(store: impl AsContextMut, i: i32) -> Result<()> {
    rr::record_output(store, STEP, &i.to_le_bytes())
}

/// The step that a replay reached, if it stopped at one.
fn step(stop: &ReplayStop) -> Option<i32> {
    match stop {
        ReplayStop::Output {
            channel: STEP,
            bytes,
        } => Some(i32::from_le_bytes(bytes[..].try_into().unwrap())),
        _ => None,
    }
}

/// Replays to the next stop, which must be a step, returning it.
async fn run_to_step(replay: &mut Replay) -> Result<i32> {
    let stop = replay.run().await?;
    step(&stop).ok_or_else(|| format_err!("expected a step, but replay stopped: {stop:?}"))
}

/// Replays to the next stop other than output, adding the steps that it
/// passes to `steps`.
async fn run_past_output(replay: &mut Replay, steps: &mut Vec<i32>) -> Result<ReplayStop> {
    loop {
        let stop = replay.run().await?;
        match step(&stop) {
            Some(i) => steps.push(i),
            None if matches!(stop, ReplayStop::Output { .. }) => {}
            None => return Ok(stop),
        }
    }
}

#[cfg(feature = "debug")]
fn debug_engine() -> Result<Engine> {
    let mut config = Config::new();
    config.rr(Some(RrConfig::Replaying)).guest_debug(true);
    Engine::new(&config)
}

/// Where the counter guest is stopped: its function, PC, loop index, and the
/// replay's view of the counter.
#[cfg(feature = "debug")]
fn frame_state(replay: &mut Replay) -> Result<(u32, u32, i32, i32)> {
    let frames = replay.debug_exit_frames();
    assert_eq!(frames.len(), 1);
    let frame = &frames[0];
    let instance = replay.instances()[0];
    let store = replay.store();
    assert!(frame.parent(&store)?.is_none());
    let (func, pc) = frame.wasm_function_index_and_pc(&store)?.unwrap();
    let i = frame.local(&store, 1)?.unwrap_i32();
    let count = instance
        .get_global(&store, "count")
        .unwrap()
        .get(&store)
        .unwrap_i32();
    // The replay looks up functions, which are initialized lazily.
    let run = replay.debug_function(instance, func.as_u32()).unwrap();
    assert_eq!(run.ty(&replay.store()).params().len(), 1);
    Ok((func.as_u32(), pc.raw(), i, count))
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn single_stepping_and_breakpoints_on_replay() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 4)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;

    // Run until the guest first reports, then single-step it to the end,
    // recording every stop.
    let mut seen = vec![run_to_step(&mut replay).await?];
    replay.edit_breakpoints(|b| b.single_step(true))?;
    let mut trail = Vec::new();
    while run_past_output(&mut replay, &mut seen).await? == ReplayStop::Breakpoint {
        trail.push(frame_state(&mut replay)?);
    }
    assert!(trail.len() > 20, "{} steps", trail.len());
    assert_eq!(trail.last().unwrap().3, 4);
    assert!(trail.windows(2).all(|w| w[0].2 <= w[1].2));
    assert_eq!(seen, [0, 1, 2, 3]);

    // A breakpoint at a PC in the loop stops replay once per iteration.
    let pc = trail[0].1;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let module = replay.preload_modules()?.pop().unwrap();
    replay.edit_breakpoints(|b| b.add_breakpoint(&module, ModulePC::new(pc)))?;
    let mut hits = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        hits.push(frame_state(&mut replay)?);
    }
    assert!(hits.iter().all(|h| h.1 == pc));
    let iterations = hits.iter().map(|h| h.2).collect::<Vec<_>>();
    assert_eq!(iterations, [0, 1, 2, 3]);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn debugging_nested_activations_through_host_frames() -> Result<()> {
    let mut modules = Modules::default();
    let (mut record, run, _) = nested(&mut modules)?;
    run.typed::<(), i32>(&record)?.call(&mut record, ())?;
    let trace = record.finish_recording()?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.edit_breakpoints(|b| b.single_step(true))?;

    // Each stop's defined functions, innermost first: `callback` is 0, `fail`
    // is 1, and `run` is 2.
    fn stack(replay: &mut Replay) -> Result<Vec<u32>> {
        let frames = replay.debug_exit_frames();
        let store = replay.store();
        frames
            .iter()
            .map(|f| Ok(f.wasm_function_index_and_pc(&store)?.unwrap().0.as_u32()))
            .collect()
    }
    let mut stacks = Vec::new();
    while replay.run().await? == ReplayStop::Breakpoint {
        stacks.push(stack(&mut replay)?);
    }
    // Callbacks from the host function are separate activations, shown
    // beneath the stopped one.
    assert!(stacks.contains(&vec![2]));
    assert!(stacks.contains(&vec![0, 2]));
    assert!(stacks.contains(&vec![1, 2]));
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn watchpoints_stop_replay_before_writes() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_pages(&mut modules)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    assert_eq!(run_to_step(&mut replay).await?, 0);
    let instance = replay.instances()[0];
    let memory = instance.get_memory(replay.store(), "memory").unwrap();
    // Step 1's store, and the second instance's data segment.
    replay.edit_breakpoints(|b| b.watch(memory, 8192..8194))?;
    replay.edit_breakpoints(|b| b.watch(memory, 150_002..150_010))?;

    let mut hits = Vec::new();
    loop {
        match replay.run().await? {
            ReplayStop::Watchpoint(hit) => {
                assert_eq!(
                    hit.memory.debug_index_in_store(),
                    memory.debug_index_in_store()
                );
                // The write has not happened yet.
                let at = usize::try_from(hit.address)?;
                let data = memory.data(replay.store());
                assert!(data[at..at + 4].iter().all(|b| *b == 0));
                // A checkpoint taken here, before the write, does not disturb it.
                replay.checkpoint()?;
                hits.push((hit.address, hit.len, hit.value));
            }
            ReplayStop::Output { .. } => {}
            ReplayStop::Finished => break,
            stop => panic!("unexpected stop {stop:?}"),
        }
    }
    assert_eq!(hits, [(8192, 4, Some(2)), (150_000, 3, None)]);
    let data = memory.data(replay.store());
    assert_eq!(&data[8192..8196], &2_u32.to_le_bytes());
    assert_eq!(&data[150_000..150_003], b"xyz");
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn preloaded_modules_take_breakpoints_before_replay() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 4)?;
    // Find a PC in the loop by single-stepping into it.
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let preloaded = replay.preload_modules()?;
    assert_eq!(preloaded.len(), 1);
    assert_eq!(run_to_step(&mut replay).await?, 0);
    replay.edit_breakpoints(|b| b.single_step(true))?;
    assert_eq!(replay.run().await?, ReplayStop::Breakpoint);
    let (_, pc, _, _) = frame_state(&mut replay)?;
    // While stopped, the store's own debug API sees the stopped frames, in
    // the module that was preloaded.
    let frames = replay.debug_exit_frames();
    let s = replay.store();
    let instance = frames[0].instance(&s)?;
    assert!(Module::same(instance.module(&s), &preloaded[0]));
    drop(replay);

    // A breakpoint set in a preloaded module before replay starts is hit.
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let preloaded = replay.preload_modules()?;
    assert_eq!(replay.store().debug_all_modules().len(), 1);
    replay.edit_breakpoints(|b| b.add_breakpoint(&preloaded[0], ModulePC::new(pc)))?;
    assert_eq!(
        run_past_output(&mut replay, &mut vec![]).await?,
        ReplayStop::Breakpoint
    );
    assert_eq!(frame_state(&mut replay)?.1, pc);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn interrupting_replay_with_epochs() -> Result<()> {
    let mut modules = Modules::default();
    // A long loop with no recorded output, which only an epoch check can stop.
    const SPIN: &str = r#"
    (module
      (func (export "spin") (param $n i32) (result i32)
        (local $i i32) (local $acc i32)
        loop
          (local.set $acc (i32.add (local.get $acc) (i32.mul (local.get $i) (i32.const 3))))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $i) (local.get $n)))
        end
        local.get $acc))
    "#;
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(&recording, SPIN)?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let spin = instance.get_typed_func::<i32, i32>(&mut store, "spin")?;
    spin.call(&mut store, 10_000_000)?;
    let trace = store.finish_recording()?;

    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .guest_debug(true)
        .epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    replay.set_interrupt_flag(flag.clone());
    // An interrupt request stops replay at the next epoch check once the
    // epoch advances (in practice, from another thread while replay runs).
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    engine.increment_epoch();
    assert_eq!(replay.run().await?, ReplayStop::Interrupted);
    assert!(!flag.load(std::sync::atomic::Ordering::SeqCst));
    // Stopped in the function, whose frame can be inspected.
    let frames = replay.debug_exit_frames();
    assert_eq!(frames.len(), 1);
    frames[0].local(replay.store(), 1)?.unwrap_i32();
    // Epoch ticks without a request do not stop replay.
    engine.increment_epoch();
    assert_eq!(replay.run().await?, ReplayStop::Finished);
    Ok(())
}

/// An error that guest code raised, and where: the kind of debug event that it
/// is, and the function and PC that raised it.
#[cfg(feature = "debug")]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Raised {
    Trap(Trap, u32, u32),
    Exception(u32, u32),
    HostcallError(u32, u32),
}

/// A debug handler that collects the errors that guest code raises.
#[cfg(feature = "debug")]
#[derive(Clone, Default)]
struct CollectRaised(std::sync::Arc<std::sync::Mutex<Vec<Raised>>>);

#[cfg(feature = "debug")]
impl DebugHandler for CollectRaised {
    type Data = ();
    fn handle(
        &self,
        mut store: StoreContextMut<'_, ()>,
        event: DebugEvent<'_>,
    ) -> impl Future<Output = ()> + Send {
        let raised: Option<Box<dyn FnOnce(u32, u32) -> Raised>> = match event {
            DebugEvent::Trap(trap) => Some(Box::new(move |func, pc| Raised::Trap(trap, func, pc))),
            DebugEvent::Exception(_) => Some(Box::new(Raised::Exception)),
            DebugEvent::HostcallError(_) => Some(Box::new(Raised::HostcallError)),
            _ => None,
        };
        if let Some(raised) = raised {
            let frame = store.debug_exit_frames().next().unwrap();
            let (func, pc) = frame
                .wasm_function_index_and_pc(&mut store)
                .unwrap()
                .unwrap();
            self.0.lock().unwrap().push(raised(func.as_u32(), pc.raw()));
        }
        async {}
    }
}

/// Replays to the end, collecting the errors that guest code raises.
#[cfg(feature = "debug")]
async fn replay_raised(replay: &mut Replay) -> Result<Vec<Raised>> {
    let mut raised = Vec::new();
    loop {
        let stop = replay.run().await?;
        if stop == ReplayStop::Finished {
            return Ok(raised);
        }
        let frames = replay.debug_exit_frames();
        let (func, pc) = frames[0]
            .wasm_function_index_and_pc(&replay.store())?
            .unwrap();
        let (func, pc) = (func.as_u32(), pc.raw());
        raised.push(match stop {
            ReplayStop::Trap(trap) => Raised::Trap(trap, func, pc),
            ReplayStop::Exception => {
                assert!(replay.pending_exception().is_some());
                Raised::Exception(func, pc)
            }
            ReplayStop::HostcallError => Raised::HostcallError(func, pc),
            stop => panic!("unexpected stop {stop:?}"),
        });
    }
}

#[cfg(feature = "debug")]
const RAISING: &str = r#"
(module
  (import "" "fail" (func $fail))
  (import "" "trap" (func $trap))
  (tag $e (param i32))
  (func $throw (param i32) (throw $e (local.get 0)))
  (func (export "caught") (result i32)
    (block $h (result i32)
      (try_table (catch $e $h) (call $throw (i32.const 7)))
      (i32.const -1)))
  (func (export "uncaught") (call $throw (i32.const 8)))
  (func (export "div") (param i32) (result i32)
    (i32.div_u (i32.const 1) (local.get 0)))
  (func (export "fail") (call $fail))
  (func (export "trap") (call $trap)))
"#;

/// Runs `RAISING`'s exports in `store`, each of which but the first fails.
#[cfg(feature = "debug")]
async fn run_raising(store: &mut Store<()>, module: &Module) -> Result<()> {
    let fail = Func::wrap(&mut *store, || -> Result<()> { bail!("host failure") });
    let trap = Func::wrap(&mut *store, || -> Result<()> {
        Err(Trap::UnreachableCodeReached.into())
    });
    let instance = Instance::new_async(&mut *store, module, &[fail.into(), trap.into()]).await?;
    let caught = instance.get_typed_func::<(), i32>(&mut *store, "caught")?;
    assert_eq!(caught.call_async(&mut *store, ()).await?, 7);
    let uncaught = instance.get_typed_func::<(), ()>(&mut *store, "uncaught")?;
    assert!(uncaught.call_async(&mut *store, ()).await.is_err());
    let div = instance.get_typed_func::<i32, i32>(&mut *store, "div")?;
    let err = div.call_async(&mut *store, 0).await.unwrap_err();
    assert_eq!(err.downcast::<Trap>()?, Trap::IntegerDivisionByZero);
    for name in ["fail", "trap"] {
        let func = instance.get_typed_func::<(), ()>(&mut *store, name)?;
        assert!(func.call_async(&mut *store, ()).await.is_err());
    }
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn replay_stops_where_guest_code_raises_errors() -> Result<()> {
    // What a debug handler sees outside of replay.
    let mut config = Config::new();
    config.wasm_exceptions(true).guest_debug(true);
    let engine = Engine::new(&config)?;
    let mut store = Store::new(&engine, ());
    let live = CollectRaised::default();
    store.set_debug_handler(live.clone());
    run_raising(&mut store, &Module::new(&engine, RAISING)?).await?;
    let live = live.0.lock().unwrap().clone();
    assert!(matches!(
        live[..],
        [
            Raised::Exception(..),
            Raised::Exception(..),
            Raised::Trap(Trap::IntegerDivisionByZero, ..),
            Raised::HostcallError(..),
            Raised::Trap(Trap::UnreachableCodeReached, ..),
        ]
    ));

    let mut modules = Modules::default();
    let mut config = Config::new();
    config.rr(Some(RrConfig::Recording)).wasm_exceptions(true);
    let recording = Engine::new(&config)?;
    let mut store = Store::new_recording(&recording, ())?;
    run_raising(&mut store, &modules.compile(&recording, RAISING)?).await?;
    let trace = store.finish_recording()?;

    // Replay stops at the same events, at the same places.
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    assert_eq!(replay_raised(&mut replay).await?, live);

    // Without guest debugging, it doesn't stop.
    modules.replay_all(&trace).await?;
    Ok(())
}

/// A component whose export throws an exception that nothing catches, which
/// becomes a trap at the component's boundary.
#[cfg(all(feature = "debug", feature = "component-model"))]
const THROWING_COMPONENT: &str = r#"
(component
  (core module $m
    (tag $e (param i32))
    (func (export "run") (throw $e (i32.const 1))))
  (core instance $i (instantiate $m))
  (func (export "run") (canon lift (core func $i "run"))))
"#;

#[cfg(all(feature = "debug", feature = "component-model"))]
async fn run_throwing_component(
    store: &mut Store<()>,
    component: &component::Component,
) -> Result<()> {
    let linker = component::Linker::new(store.engine());
    let instance = linker.instantiate_async(&mut *store, component).await?;
    let run = instance.get_typed_func::<(), ()>(&mut *store, "run")?;
    let err = run.call_async(&mut *store, ()).await.unwrap_err();
    assert_eq!(err.downcast::<Trap>()?, Trap::UncaughtException);
    Ok(())
}

#[cfg(all(feature = "debug", feature = "component-model"))]
#[tokio::test]
async fn replay_stops_where_components_throw() -> Result<()> {
    // Outside of replay, the exception is an event where it is thrown, before
    // it becomes a trap at the component's boundary, which is not one.
    let mut config = Config::new();
    config.wasm_exceptions(true).guest_debug(true);
    let engine = Engine::new(&config)?;
    let mut store = Store::new(&engine, ());
    let live = CollectRaised::default();
    store.set_debug_handler(live.clone());
    let component = component::Component::new(&engine, THROWING_COMPONENT)?;
    run_throwing_component(&mut store, &component).await?;
    let live = live.0.lock().unwrap().clone();
    assert!(matches!(live[..], [Raised::Exception(..)]), "{live:?}");

    let mut modules = Modules::default();
    let mut config = Config::new();
    config.rr(Some(RrConfig::Recording)).wasm_exceptions(true);
    let recording = Engine::new(&config)?;
    let mut store = Store::new_recording(&recording, ())?;
    let component = modules.component(&recording, THROWING_COMPONENT)?;
    run_throwing_component(&mut store, &component).await?;
    let trace = store.finish_recording()?;

    // Replay calls the core function itself, which throws to the replay
    // rather than trapping, but stops at the same event.
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .wasm_exceptions(true)
        .guest_debug(true);
    let mut replay = modules.new_replay_with(&Engine::new(&config)?, &trace)?;
    assert_eq!(replay_raised(&mut replay).await?, live);
    Ok(())
}

/// A recording of a long loop with no recorded output.
fn record_long_spin(modules: &mut Modules) -> Result<Trace> {
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(
        &recording,
        r#"(module
        (func (export "spin") (param $n i32) (result i32)
          (local $acc i32)
          loop
            (local.set $acc (i32.add (local.get $acc) (local.get $n)))
            (local.tee $n (i32.sub (local.get $n) (i32.const 1)))
            br_if 0
          end
          local.get $acc))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let spin = instance.get_typed_func::<i32, i32>(&mut store, "spin")?;
    spin.call(&mut store, 1_000_000)?;
    store.finish_recording()
}

/// Replays to the end, returning how many times replay
/// yielded to the async executor.
async fn replay_yields(replay: &mut Replay) -> Result<usize> {
    let (stop, yields) = count_yields(replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    Ok(yields)
}

#[tokio::test]
async fn replay_yields_with_epochs() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_long_spin(&mut modules)?;
    // Without epochs, the loop runs to completion without yielding.
    assert_eq!(replay_yields(&mut modules.new_replay(&trace)?).await?, 0);

    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    // Once the epoch has advanced, the guest yields at its next epoch check,
    // and does not yield again until the epoch advances again.
    engine.increment_epoch();
    engine.increment_epoch();
    let (stop, yields) = count_yields(replay.run()).await;
    assert_eq!(stop?, ReplayStop::Finished);
    assert_eq!(yields, 1);
    Ok(())
}

#[tokio::test]
async fn replay_cancelled_at_a_yield_continues() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_long_spin(&mut modules)?;
    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    for _ in 0..10 {
        // Poll replay until it yields inside the loop, then drop it.
        engine.increment_epoch();
        let mut run = std::pin::pin!(replay.run());
        std::future::poll_fn(|cx| {
            assert!(run.as_mut().poll(cx).is_pending());
            std::task::Poll::Ready(())
        })
        .await;
    }
    // Replay continues where it yielded, reproducing the recorded result.
    assert_eq!(replay.run().await?, ReplayStop::Finished);
    Ok(())
}

/// The counter, memory size, and table size of the counter instance.
fn counter_state(replay: &mut Replay) -> (i32, usize, u64, Vec<u8>) {
    let instance = replay.instances()[0];
    let store = replay.store();
    let count = instance
        .get_global(&store, "count")
        .unwrap()
        .get(&store)
        .unwrap_i32();
    let memory = instance.get_memory(&store, "memory").unwrap();
    let table = instance.get_table(&store, "table").unwrap();
    (
        count,
        memory.data_size(&store),
        table.size(&store),
        memory.data(&store)[..32].to_vec(),
    )
}

#[tokio::test]
async fn checkpoints_rewind_guest_state_and_events() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 6)?;
    let mut replay = modules.new_replay(&trace)?;
    // The steps that replaying the rest of the trace reaches.
    async fn rest(replay: &mut Replay) -> Result<Vec<i32>> {
        let mut steps = Vec::new();
        assert_eq!(
            run_past_output(replay, &mut steps).await?,
            ReplayStop::Finished
        );
        Ok(steps)
    }

    let initial = replay.checkpoint()?;
    // Stop at the reports of steps 0 and 3: before and after growth, each
    // with the guest parked in the middle of a host call.
    let mut checkpoints = Vec::new();
    let mut states = Vec::new();
    let mut seen = Vec::new();
    loop {
        let stop = replay.run().await?;
        let Some(step) = step(&stop) else {
            assert_eq!(stop, ReplayStop::Finished);
            break;
        };
        seen.push(step);
        if step == 0 || step == 3 {
            checkpoints.push(replay.checkpoint()?);
            states.push(counter_state(&mut replay));
        }
    }
    let end = counter_state(&mut replay);
    assert_eq!(end.0, 6);
    assert_eq!((end.1, end.2), (2 << 16, 4));
    assert_eq!(states[0].0, 1);
    assert_eq!((states[0].1, states[0].2), (1 << 16, 1));
    assert_eq!(states[1].0, 4);
    assert_eq!(seen, [0, 1, 2, 3, 4, 5]);

    // Rewind after the end, to before growth; then jump forward past growth,
    // back again, and replay to the end from each.
    for &which in &[0, 1, 0, 1] {
        replay.restore(&checkpoints[which])?;
        assert_eq!(counter_state(&mut replay), states[which]);
        let expected: Vec<i32> = if which == 0 {
            (1..6).collect()
        } else {
            (4..6).collect()
        };
        assert_eq!(rest(&mut replay).await?, expected);
        assert_eq!(counter_state(&mut replay), end);
    }

    // Restart from before any object existed.
    replay.restore(&initial)?;
    assert!(replay.instances().is_empty());
    assert_eq!(rest(&mut replay).await?, [0, 1, 2, 3, 4, 5]);
    assert_eq!(counter_state(&mut replay), end);

    // Checkpoints only restore into their own replay.
    drop(replay);
    let mut other = modules.new_replay(&trace)?;
    assert!(other.restore(&checkpoints[0]).is_err());
    Ok(())
}

#[tokio::test]
async fn checkpoints_at_each_page_size() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_pages(&mut modules)?;
    let contents = |replay: &mut Replay| {
        let instance = replay.instances()[0];
        let mut store = replay.store();
        let memory = instance.get_memory(&mut store, "memory").unwrap();
        memory.data(&store).to_vec()
    };
    for page_size in [4096, 64, 1] {
        let mut replay = modules.new_replay(&trace)?;
        replay.set_checkpoint_page_size(page_size)?;
        let mut checkpoints = Vec::new();
        let mut images = Vec::new();
        while let ReplayStop::Output { .. } = replay.run().await? {
            checkpoints.push(replay.checkpoint()?);
            images.push(contents(&mut replay));
        }
        assert_eq!(checkpoints.len(), 6);
        assert!(set_checkpoint_page_size_fails(&mut replay));
        let end = contents(&mut replay);
        assert_eq!(&end[150_000..150_003], b"xyz");
        assert_eq!(&end[200_005..200_008], &[6; 3]);

        for &which in &[3, 0, 5, 1, 4, 2, 2, 0] {
            replay.restore(&checkpoints[which])?;
            assert!(contents(&mut replay) == images[which], "checkpoint {which}");
        }
        // Replaying forward from a restored checkpoint reproduces the rest.
        replay.restore(&checkpoints[1])?;
        replay_output(&mut replay).await?;
        assert!(contents(&mut replay) == end);
        replay.restore(&checkpoints[4])?;
        assert!(contents(&mut replay) == images[4]);
    }
    Ok(())
}

fn set_checkpoint_page_size_fails(replay: &mut Replay) -> bool {
    replay.set_checkpoint_page_size(128).is_err()
}

const TABLES: &str = r#"
(module
  (import "" "report" (func $report (param i32)))
  (type $t (func (result i32)))
  (table $t0 (export "table") 1000 funcref)
  (elem (table $t0) (i32.const 0) func $f0 $f1 $f2 $f3)
  (elem $passive func $f3 $f2 $f1)
  (func $f0 (result i32) i32.const 0)
  (func $f1 (result i32) i32.const 1)
  (func $f2 (result i32) i32.const 2)
  (func $f3 (result i32) i32.const 3)
  (func (export "step") (param $k i32) (result i32)
    (table.set $t0 (i32.add (i32.const 100) (local.get $k))
      (table.get $t0 (i32.rem_u (local.get $k) (i32.const 4))))
    (table.fill $t0 (i32.add (i32.const 500) (i32.mul (local.get $k) (i32.const 3)))
      (ref.func $f2) (i32.const 3))
    (table.copy $t0 $t0 (i32.add (i32.const 700) (local.get $k)) (i32.const 0) (i32.const 2))
    (table.init $t0 $passive (i32.add (i32.const 900) (local.get $k)) (i32.const 0) (i32.const 3))
    (if (i32.eq (local.get $k) (i32.const 2))
      (then (drop (table.grow $t0 (ref.func $f1) (i32.const 10)))))
    (call $report (local.get $k))
    (call_indirect $t0 (type $t) (i32.rem_u (local.get $k) (i32.const 4)))))
"#;

#[tokio::test]
async fn checkpoints_restore_tables() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(&mut store, |mut caller: Caller<'_, ()>, k: i32| {
        record_step(&mut caller, k)
    });
    let module = modules.compile(&recording, TABLES)?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    let step = instance.get_typed_func::<i32, i32>(&mut store, "step")?;
    for k in 0..6 {
        step.call(&mut store, k)?;
    }
    let trace = store.finish_recording()?;

    // The raw function references of every slot.
    let contents = |replay: &mut Replay| {
        let instance = replay.instances()[0];
        let store = replay.store();
        let table = instance.get_table(&store, "table").unwrap();
        (0..table.size(&store))
            .map(|i| match table.get_if_initialized(&store, i) {
                Some(Ref::Func(f)) => f.map(|f| f.to_raw(&store) as usize),
                _ => unreachable!(),
            })
            .collect::<Vec<_>>()
    };
    let mut replay = modules.new_replay(&trace)?;
    let mut checkpoints = Vec::new();
    let mut images = Vec::new();
    while let ReplayStop::Output { .. } = replay.run().await? {
        checkpoints.push(replay.checkpoint()?);
        images.push(contents(&mut replay));
    }
    let end = contents(&mut replay);
    assert_eq!(end.len(), 1010);
    for &which in &[4, 0, 5, 1, 3, 2, 0] {
        replay.restore(&checkpoints[which])?;
        assert!(contents(&mut replay) == images[which], "checkpoint {which}");
    }
    replay.restore(&checkpoints[1])?;
    replay_output(&mut replay).await?;
    assert_eq!(contents(&mut replay), end);
    Ok(())
}

/// The contents of every exported memory of the replayed instances.
fn exported_memories(replay: &Replay) -> Vec<Vec<u8>> {
    let store = replay.store();
    let mut memories = Vec::new();
    for instance in replay.instances() {
        for export in instance.module(&store).exports() {
            if let Some(memory) = instance.get_memory(&store, export.name()) {
                memories.push(memory.data(&store).to_vec());
            }
        }
    }
    memories
}

/// Replays `trace`, single-stepping all guest code and checkpointing every
/// few stops. Then rewinds to each checkpoint, in several orders, and replays
/// to the end again: every run must end in the same state.
#[cfg(feature = "debug")]
async fn check_rewinds(modules: &Modules, mut config: Config, trace: &Trace) -> Result<()> {
    config.rr(Some(RrConfig::Replaying)).guest_debug(true);
    let mut replay = modules.new_replay_with(&Engine::new(&config)?, trace)?;
    replay.edit_breakpoints(|b| b.single_step(true))?;
    let mut checkpoints = vec![replay.checkpoint()?];
    let mut stops = 0;
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        stops += 1;
        if stops % 7 == 0 {
            checkpoints.push(replay.checkpoint()?);
        }
    }
    assert!(stops > 0);
    let expected = exported_memories(&replay);
    replay.edit_breakpoints(|b| b.single_step(false))?;
    let n = checkpoints.len();
    let order = (0..n)
        .rev()
        .chain((0..n).step_by(2))
        .chain([n / 2, 0, n - 1]);
    for k in order {
        replay.restore(&checkpoints[k])?;
        replay_output(&mut replay).await?;
        assert_eq!(exported_memories(&replay), expected);
    }
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_while_debugging() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 4)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let initial = replay.checkpoint()?;

    // Run until the guest first reports, then single-step it to the end,
    // recording every stop.
    let mut seen = vec![run_to_step(&mut replay).await?];
    replay.edit_breakpoints(|b| b.single_step(true))?;
    let mut trail = Vec::new();
    let mut checkpoints = Vec::new();
    while run_past_output(&mut replay, &mut seen).await? == ReplayStop::Breakpoint {
        checkpoints.push(replay.checkpoint()?);
        trail.push(frame_state(&mut replay)?);
    }
    assert!(trail.len() > 20, "{} steps", trail.len());
    assert_eq!(trail.last().unwrap().3, 4);
    assert!(trail.windows(2).all(|w| w[0].2 <= w[1].2));
    assert_eq!(seen, [0, 1, 2, 3]);

    // Step backwards from the end, one stop at a time, by restoring the
    // previous stop's checkpoint: the guest is exactly where it was.
    for (k, checkpoint) in checkpoints.iter().enumerate().rev() {
        replay.restore(checkpoint)?;
        assert_eq!(frame_state(&mut replay)?, trail[k]);
    }

    // From the middle, stepping forward again retraces the same path and
    // re-delivers the same events.
    let middle = trail.len() / 2;
    replay.restore(&checkpoints[middle])?;
    let mut seen = Vec::new();
    let mut again = Vec::new();
    while run_past_output(&mut replay, &mut seen).await? == ReplayStop::Breakpoint {
        again.push(frame_state(&mut replay)?);
    }
    assert_eq!(again, trail[middle + 1..]);
    let reports = trail[middle + 1..]
        .windows(2)
        .filter(|w| w[0].2 != w[1].2)
        .count();
    assert_eq!(seen.len(), reports);

    // Breakpoints persist across a restore to the very beginning: with a
    // breakpoint at one PC in the loop, replay stops there once per
    // iteration.
    let (_, pc, _, _) = trail[0];
    replay.restore(&initial)?;
    assert!(replay.instances().is_empty());
    assert_eq!(
        run_past_output(&mut replay, &mut vec![]).await?,
        ReplayStop::Breakpoint
    );
    let instance = replay.instances()[0];
    let module = instance.module(replay.store()).clone();
    replay.edit_breakpoints(|breakpoints| {
        breakpoints.single_step(false)?;
        breakpoints.add_breakpoint(&module, ModulePC::new(pc))?;
        Ok(())
    })?;
    let mut hits = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        hits.push(frame_state(&mut replay)?);
    }
    assert!(hits.iter().all(|h| h.1 == pc));
    let iterations = hits.iter().map(|h| h.2).collect::<Vec<_>>();
    assert!(iterations.windows(2).all(|w| w[0] < w[1]));
    replay.restore(&initial)?;
    let mut from_start = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        from_start.push(frame_state(&mut replay)?);
    }
    assert_eq!(from_start.len(), 4);
    assert!(from_start.ends_with(&hits));
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_into_nested_activations() -> Result<()> {
    let mut modules = Modules::default();
    let (mut record, run, _) = nested(&mut modules)?;
    run.typed::<(), i32>(&record)?.call(&mut record, ())?;
    let trace = record.finish_recording()?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.edit_breakpoints(|b| b.single_step(true))?;

    // Each stop's defined functions, innermost first: `callback` is 0, `fail`
    // is 1, and `run` is 2.
    fn stack(replay: &mut Replay) -> Result<Vec<u32>> {
        let frames = replay.debug_exit_frames();
        let store = replay.store();
        frames
            .iter()
            .map(|f| Ok(f.wasm_function_index_and_pc(&store)?.unwrap().0.as_u32()))
            .collect()
    }
    let mut stacks = Vec::new();
    let mut checkpoints = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        stacks.push(stack(&mut replay)?);
        checkpoints.push(replay.checkpoint()?);
    }
    // Callbacks from the host function are separate activations, shown
    // beneath the stopped one.
    assert!(stacks.contains(&vec![2]));
    assert!(stacks.contains(&vec![0, 2]));
    assert!(stacks.contains(&vec![1, 2]));
    let end = exported_memories(&replay);

    // Rewind into the callback, with `run` parked in the host function, and
    // replay onwards from there, twice.
    let k = stacks.iter().position(|s| s == &[0, 2]).unwrap();
    for _ in 0..2 {
        replay.restore(&checkpoints[k])?;
        assert_eq!(stack(&mut replay)?, stacks[k]);
        let mut rest = Vec::new();
        while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
            rest.push(stack(&mut replay)?);
        }
        assert_eq!(rest, stacks[k + 1..]);
        assert_eq!(exported_memories(&replay), end);
    }
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_to_watchpoints() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_pages(&mut modules)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    run_to_step(&mut replay).await?;
    let instance = replay.instances()[0];
    let memory = instance.get_memory(replay.store(), "memory").unwrap();
    // Step 1's store, and the second instance's data segment.
    replay.edit_breakpoints(|b| b.watch(memory, 8192..8194))?;
    replay.edit_breakpoints(|b| b.watch(memory, 150_002..150_010))?;
    let first = replay.checkpoint()?;

    let mut hits = Vec::new();
    let mut at_hits = Vec::new();
    loop {
        match replay.run().await? {
            ReplayStop::Watchpoint(hit) => {
                assert_eq!(
                    hit.memory.debug_index_in_store(),
                    memory.debug_index_in_store()
                );
                // The write has not happened yet.
                let at = usize::try_from(hit.address)?;
                let data = memory.data(replay.store());
                assert!(data[at..at + 4].iter().all(|b| *b == 0));
                at_hits.push(replay.checkpoint()?);
                hits.push((hit.address, hit.len, hit.value));
            }
            ReplayStop::Output { .. } => {}
            ReplayStop::Finished => break,
            stop => panic!("unexpected stop {stop:?}"),
        }
    }
    assert_eq!(hits, [(8192, 4, Some(2)), (150_000, 3, None)]);
    let data = memory.data(replay.store());
    assert_eq!(&data[8192..8196], &2_u32.to_le_bytes());
    assert_eq!(&data[150_000..150_003], b"xyz");

    // A checkpoint taken at a watchpoint resumes into the write.
    replay.restore(&at_hits[0])?;
    assert_eq!(&memory.data(replay.store())[8192..8196], &[0; 4]);
    match run_past_output(&mut replay, &mut vec![]).await? {
        ReplayStop::Watchpoint(hit) => assert_eq!(hit.address, 150_000),
        stop => panic!("unexpected stop {stop:?}"),
    }
    assert_eq!(
        &memory.data(replay.store())[8192..8196],
        &2_u32.to_le_bytes()
    );

    // Watchpoints persist across restores, like breakpoints.
    replay.restore(&first)?;
    let mut again = Vec::new();
    while let ReplayStop::Watchpoint(hit) = run_past_output(&mut replay, &mut vec![]).await? {
        again.push((hit.address, hit.len, hit.value));
    }
    assert_eq!(again, hits);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_to_an_interrupt() -> Result<()> {
    let mut modules = Modules::default();
    // A long loop with no recorded output, which only an epoch check can stop.
    const SPIN: &str = r#"
    (module
      (func (export "spin") (param $n i32) (result i32)
        (local $i i32) (local $acc i32)
        loop
          (local.set $acc (i32.add (local.get $acc) (i32.mul (local.get $i) (i32.const 3))))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $i) (local.get $n)))
        end
        local.get $acc))
    "#;
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(&recording, SPIN)?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let spin = instance.get_typed_func::<i32, i32>(&mut store, "spin")?;
    spin.call(&mut store, 10_000_000)?;
    let trace = store.finish_recording()?;

    let mut config = Config::new();
    config
        .rr(Some(RrConfig::Replaying))
        .guest_debug(true)
        .epoch_interruption(true);
    let engine = Engine::new(&config)?;
    let mut replay = modules.new_replay_with(&engine, &trace)?;
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    replay.set_interrupt_flag(flag.clone());
    // An interrupt request stops replay at the next epoch check once the
    // epoch advances (in practice, from another thread while replay runs).
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    engine.increment_epoch();
    assert_eq!(replay.run().await?, ReplayStop::Interrupted);
    assert!(!flag.load(std::sync::atomic::Ordering::SeqCst));
    // Stopped in the loop, which can be inspected and checkpointed.
    let frames = replay.debug_exit_frames();
    assert_eq!(frames.len(), 1);
    frames[0].local(replay.store(), 1)?.unwrap_i32();
    let checkpoint = replay.checkpoint()?;
    // Epoch ticks without a request do not stop replay, which continues to
    // the end, reproducing the recorded result, and again from the
    // interrupted point.
    engine.increment_epoch();
    replay_output(&mut replay).await?;
    replay.restore(&checkpoint)?;
    replay_output(&mut replay).await?;
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn checkpoints_rewind_gc_heaps() -> Result<()> {
    let mut modules = Modules::default();
    for collector in [
        Collector::DeferredReferenceCounting,
        Collector::Null,
        Collector::Copying,
    ] {
        let recording = gc_engine(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let report = Func::wrap(&mut store, |mut caller: Caller<'_, ()>, k: i32| {
            record_step(&mut caller, k)
        });
        let module = modules.compile(&recording, GC_LIST)?;
        let instance = Instance::new(&mut store, &module, &[report.into()])?;
        let step = instance.get_typed_func::<i32, i32>(&mut store, "step")?;
        for k in 0..6 {
            // Fails with the null collector once its heap is exhausted;
            // replay reproduces that too.
            if step.call(&mut store, k).is_err() {
                break;
            }
        }
        let trace = store.finish_recording()?;

        let mut replay =
            modules.new_replay_with(&gc_engine(RrConfig::Replaying, collector)?, &trace)?;
        let mut checkpoints = Vec::new();
        let mut lists = Vec::new();
        while let ReplayStop::Output { .. } = replay.run().await? {
            checkpoints.push(replay.checkpoint()?);
            lists.push(gc_list(&replay)?);
        }
        assert!(lists.len() >= 2, "{collector:?}");
        assert_eq!(lists[1], [1, 100]);

        // Rewind in every direction: the heap, and the globals and stacks
        // referring into it, are as they were. Replaying on from each
        // checkpoint reproduces the recorded results, which replay checks.
        let order = (0..lists.len()).rev().chain([0, lists.len() - 1, 1]);
        for which in order {
            replay.restore(&checkpoints[which])?;
            assert_eq!(gc_list(&replay)?, lists[which], "{collector:?}");
            replay_output(&mut replay).await?;
        }
    }
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn unrooted_gc_refs_last_until_replay_moves() -> Result<()> {
    let mut modules = Modules::default();
    let collector = Collector::DeferredReferenceCounting;
    let recording = gc_engine(RrConfig::Recording, collector)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(&mut store, |mut caller: Caller<'_, ()>, k: i32| {
        record_step(&mut caller, k)
    });
    let module = modules.compile(&recording, GC_LIST)?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    let step = instance.get_typed_func::<i32, i32>(&mut store, "step")?;
    for k in 0..3 {
        step.call(&mut store, k)?;
    }
    let trace = store.finish_recording()?;

    let mut replay =
        modules.new_replay_with(&gc_engine(RrConfig::Replaying, collector)?, &trace)?;
    run_to_step(&mut replay).await?;
    let checkpoint = replay.checkpoint()?;
    let instance = replay.instances()[0];
    let head = |replay: &Replay| {
        let s = replay.store();
        unrooted_anyref(instance.get_global(&s, "list").unwrap().get(&s)).unwrap()
    };
    let unrooted = head(&replay);
    assert!(unrooted.as_struct(&replay.store())?.is_some());
    // Restoring a checkpoint replaces the heap.
    replay.restore(&checkpoint)?;
    assert!(!unrooted.is_valid(&replay.store()));
    let unrooted = head(&replay);
    assert!(unrooted.is_valid(&replay.store()));
    assert_eq!(gc_list(&replay)?, [0]);
    // So does replaying on.
    run_to_step(&mut replay).await?;
    assert!(!unrooted.is_valid(&replay.store()));
    assert_eq!(gc_list(&replay)?, [1, 100]);
    replay_output(&mut replay).await?;
    Ok(())
}

#[tokio::test]
async fn rewinding_restores_dropped_segments() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let report = Func::wrap(&mut store, |mut caller: Caller<'_, ()>| {
        record_step(&mut caller, 0)
    });
    let module = modules.compile(
        &recording,
        r#"(module
        (import "" "report" (func $report))
        (memory 1) (table 1 funcref)
        (data $data "x") (elem $elem func $f) (func $f)
        (func (export "run")
            (call $report)
            (memory.init $data (i32.const 0) (i32.const 0) (i32.const 1))
            (table.init $elem (i32.const 0) (i32.const 0) (i32.const 1))
            data.drop $data
            elem.drop $elem)
        (func (export "data")
            (memory.init $data (i32.const 0) (i32.const 0) (i32.const 1)))
        (func (export "elem")
            (table.init $elem (i32.const 0) (i32.const 0) (i32.const 1))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[report.into()])?;
    for (name, ok) in [("run", true), ("data", false), ("elem", false)] {
        let func = instance.get_typed_func::<(), ()>(&mut store, name)?;
        assert_eq!(func.call(&mut store, ()).is_ok(), ok);
    }
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay(&trace)?;
    run_to_step(&mut replay).await?;
    let checkpoint = replay.checkpoint()?;
    for _ in 0..2 {
        replay_output(&mut replay).await?;
        replay.restore(&checkpoint)?;
    }
    Ok(())
}

#[tokio::test]
async fn rewinding_reuses_objects() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    record_step(&mut store, 0)?;
    let module = modules.compile(
        &recording,
        r#"(module
        (global $g (export "g") (mut i32) (i32.const 1))
        (func (export "run") (global.set $g (i32.add (global.get $g) (i32.const 1)))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    record_step(&mut store, 1)?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    run.call(&mut store, ())?;
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay(&trace)?;
    run_to_step(&mut replay).await?;
    let checkpoint = replay.checkpoint()?;
    run_to_step(&mut replay).await?;
    let instance = replay.instances()[0];
    let g = instance.get_global(replay.store(), "g").unwrap();
    for _ in 0..20_000 {
        replay.restore(&checkpoint)?;
        assert!(replay.instances().is_empty());
        run_to_step(&mut replay).await?;
        assert_eq!(replay.instances().len(), 1);
        // Handles from the first time still work.
        assert_eq!(g.get(replay.store()).unwrap_i32(), 1);
    }
    replay_output(&mut replay).await?;
    assert_eq!(g.get(replay.store()).unwrap_i32(), 2);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_hides_objects_that_are_not_created_yet() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    record_step(&mut store, 0)?;
    let module = modules.compile(
        &recording,
        r#"(module
        (memory (export "m") 1)
        (func (export "run") (i32.store (i32.const 8) (i32.const 7))))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    record_step(&mut store, 1)?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    run.call(&mut store, ())?;
    record_step(&mut store, 2)?;
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    run_to_step(&mut replay).await?;
    let before = replay.checkpoint()?;
    assert!(replay.store().debug_all_instances().is_empty());
    run_to_step(&mut replay).await?;
    let instance = replay.instances()[0];
    assert_eq!(replay.store().debug_all_instances(), [instance]);
    let memory = instance.get_memory(replay.store(), "m").unwrap();
    run_to_step(&mut replay).await?;
    assert_eq!(memory.data(replay.store())[8], 7);

    // Rewound to before its creation, the instance is hidden, and its memory
    // is back in its initial state.
    replay.restore(&before)?;
    assert!(replay.instances().is_empty());
    assert!(replay.store().debug_all_instances().is_empty());
    assert_eq!(memory.data(replay.store())[8], 0);

    // Replaying its creation again reveals the same instance.
    run_to_step(&mut replay).await?;
    assert_eq!(replay.instances(), [instance]);
    assert_eq!(replay.store().debug_all_instances(), [instance]);
    assert_eq!(memory.data(replay.store())[8], 0);
    run_to_step(&mut replay).await?;
    assert_eq!(memory.data(replay.store())[8], 7);
    Ok(())
}

/// Every kind of write to the GC heap, by compiled code and by the collector,
/// is tracked for checkpoints. With tiny checkpoint pages, nearly every write
/// is alone in its page, so a write that went unreported would leave a page
/// that a checkpoint thinks is unchanged, which debug builds check (see
/// `History`), and restoring would not put back.
#[cfg(feature = "gc")]
#[tokio::test]
async fn checkpoints_track_every_write_to_the_gc_heap() -> Result<()> {
    let mut modules = Modules::default();
    const WAT: &str = r#"
    (module
      (type $s (struct (field (mut i32)) (field (mut (ref null $s)))))
      (type $a (array (mut i32)))
      (type $r (array (mut (ref null $s))))
      (global $keep (mut (ref null $s)) (ref.null $s))
      (global $keep_array (mut (ref null $r)) (ref.null $r))
      ;; Written by every call, as only arrays from earlier calls can be.
      (global $old (mut (ref null $a)) (ref.null $a))
      (data $d "\01\02\03\04\05\06\07\08\09\0a\0b\0c\0d\0e\0f\10")
      (elem $e (ref null $s) (item (ref.null $s)) (item (ref.null $s)))
      (func (export "run") (param $k i32) (result i32)
        (local $x (ref null $s)) (local $y (ref null $s))
        (local $a (ref null $a)) (local $b (ref null $a)) (local $r (ref null $r))
        (local $i i32)
        (if (ref.is_null (global.get $old))
          (then (global.set $old (array.new_default $a (i32.const 16)))))
        (local.set $x (struct.new $s (local.get $k) (global.get $keep)))
        (local.set $y (struct.new $s (i32.const 7) (local.get $x)))
        (struct.set $s 0 (local.get $x) (i32.add (local.get $k) (i32.const 1)))
        (struct.set $s 1 (local.get $y) (global.get $keep))
        (global.set $keep (local.get $y))
        (local.set $a (array.new $a (local.get $k) (i32.const 16)))
        (local.set $b (array.new_default $a (i32.const 16)))
        (array.set $a (local.get $a) (i32.const 3) (i32.const 99))
        (array.fill $a (local.get $b) (i32.const 2) (local.get $k) (i32.const 5))
        (array.copy $a $a (local.get $b) (i32.const 8) (local.get $a) (i32.const 0) (i32.const 6))
        (local.set $r (array.new_fixed $r 2 (local.get $x) (local.get $y)))
        (array.set $r (local.get $r) (i32.const 0) (local.get $y))
        (array.copy $r $r (local.get $r) (i32.const 1) (local.get $r) (i32.const 0) (i32.const 1))
        (global.set $keep_array (local.get $r))
        ;; Bulk writes, to new arrays and to one from an earlier call.
        (drop (array.new_data $a $d (i32.const 0) (i32.const 4)))
        (drop (array.new_elem $r $e (i32.const 0) (i32.const 2)))
        (array.copy $a $a (global.get $old) (i32.const 4) (local.get $a) (i32.const 0) (i32.const 3))
        (array.init_data $a $d (global.get $old) (i32.const 10) (i32.const 0) (i32.const 2))
        (array.set $a (global.get $old) (i32.and (local.get $k) (i32.const 15)) (local.get $k))
        ;; Garbage, to collect.
        loop
          (drop (array.new $a (i32.const -1) (i32.const 64)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $i) (i32.const 300)))
        end
        (i32.add
          (struct.get $s 0 (local.get $x))
          (array.get $a (local.get $b) (i32.const 10)))))
    "#;
    for collector in [
        Collector::DeferredReferenceCounting,
        Collector::Copying,
        Collector::Null,
    ] {
        let recording = gc_engine(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let module = modules.compile(&recording, WAT)?;
        let instance = Instance::new(&mut store, &module, &[])?;
        let run = instance.get_typed_func::<i32, i32>(&mut store, "run")?;
        let steps = if collector == Collector::Null { 3 } else { 20 };
        for k in 0..steps {
            run.call(&mut store, k)?;
            record_step(&mut store, k)?;
        }
        let trace = store.finish_recording()?;

        let engine = gc_engine(RrConfig::Replaying, collector)?;
        let mut replay = modules.new_replay_with(&engine, &trace)?;
        replay.set_checkpoint_page_size(8)?;
        let mut checkpoints = vec![replay.checkpoint()?];
        while let ReplayStop::Output { .. } = replay.run().await? {
            checkpoints.push(replay.checkpoint()?);
        }
        // Replay checks each call's result against the trace.
        let n = checkpoints.len();
        for k in [n / 2, 0, n - 2, 1, n / 2] {
            replay.restore(&checkpoints[k])?;
            replay_output(&mut replay).await?;
        }
    }
    Ok(())
}

#[cfg(feature = "gc")]
#[tokio::test]
async fn rewinding_past_objects_that_refer_to_the_gc_heap() -> Result<()> {
    let mut modules = Modules::default();
    const WAT: &str = r#"
    (module
      (type $s (struct (field (mut i32)) (field (ref null $s))))
      (type $a (array (mut i64)))
      (global (export "keep") (mut (ref null $s)) (struct.new $s (i32.const 7) (ref.null $s)))
      (table 4 (ref null $s))
      (elem $e (ref null $s) (item (struct.new $s (i32.const 1) (ref.null $s))))
      (func (export "run") (result i32) (local $i i32) (local $x (ref null $a))
        (table.init $e (i32.const 0) (i32.const 0) (i32.const 1))
        loop
          (local.set $x (array.new $a (i64.const -1) (i32.const 50)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if 0 (i32.lt_u (local.get $i) (i32.const 20000)))
        end
        (struct.get $s 0 (table.get 0 (i32.const 0)))))
    "#;
    for collector in [Collector::DeferredReferenceCounting, Collector::Copying] {
        let recording = gc_engine(RrConfig::Recording, collector)?;
        let mut store = Store::new_recording(&recording, ())?;
        let module = modules.compile(&recording, WAT)?;
        let run = |store: &mut Store<()>| -> Result<()> {
            let instance = Instance::new(&mut *store, &module, &[])?;
            let run = instance.get_typed_func::<(), i32>(&mut *store, "run")?;
            assert_eq!(run.call(&mut *store, ())?, 1);
            Ok(())
        };
        record_step(&mut store, 0)?;
        run(&mut store)?;
        record_step(&mut store, 1)?;
        run(&mut store)?;
        let trace = store.finish_recording()?;

        let mut replay =
            modules.new_replay_with(&gc_engine(RrConfig::Replaying, collector)?, &trace)?;
        run_to_step(&mut replay).await?;
        let first = replay.checkpoint()?;
        run_to_step(&mut replay).await?;
        let second = replay.checkpoint()?;
        replay_output(&mut replay).await?;
        // The second instance's references must not be traced while the first
        // one collects garbage.
        for checkpoint in [&first, &second, &first, &first] {
            replay.restore(checkpoint)?;
            while replay.run().await? != ReplayStop::Finished {}
        }
    }
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn rewinding_to_raised_errors() -> Result<()> {
    let mut modules = Modules::default();
    let mut config = Config::new();
    config.rr(Some(RrConfig::Recording)).wasm_exceptions(true);
    let recording = Engine::new(&config)?;
    let mut store = Store::new_recording(&recording, ())?;
    run_raising(&mut store, &modules.compile(&recording, RAISING)?).await?;
    let trace = store.finish_recording()?;

    // Take a checkpoint at each stop where guest code raises an error.
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let mut stops = Vec::new();
    let mut checkpoints = Vec::new();
    loop {
        let stop = replay.run().await?;
        if stop == ReplayStop::Finished {
            break;
        }
        stops.push(stop);
        checkpoints.push(replay.checkpoint()?);
    }
    assert_eq!(stops.len(), 5);

    // Replay continues from each, raising the error that it stopped at.
    for i in [4, 1, 3, 0, 2] {
        replay.restore(&checkpoints[i])?;
        for stop in &stops[i + 1..] {
            assert_eq!(replay.run().await?, *stop);
        }
        replay_output(&mut replay).await?;
    }
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_stepping_retraces_single_steps() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 5)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    // A small interval, so that snapshots are taken, thinned, and used.
    replay.enable_reverse_execution(7)?;

    // Single-step forward through the whole replay.
    replay.edit_breakpoints(|b| b.single_step(true))?;
    let mut trail = std::collections::BTreeMap::new();
    let mut last = None::<rr::Position>;
    let mut seen = Vec::new();
    loop {
        match run_past_output(&mut replay, &mut seen).await? {
            ReplayStop::Breakpoint => {
                let position = replay.position().unwrap();
                assert!(last.is_none_or(|last| position > last));
                last = Some(position);
                trail.insert(position.events(), frame_state(&mut replay)?);
            }
            ReplayStop::Finished => break,
            stop => panic!("unexpected stop {stop:?}"),
        }
    }
    assert!(replay.position().unwrap().is_end());
    assert_eq!(seen, [0, 1, 2, 3, 4]);
    // Every operator was a step.
    let steps = trail.keys().copied().collect::<Vec<_>>();
    assert_eq!(steps, (1..=steps.len()).collect::<Vec<_>>());

    // Step backward through every stop, from the end to the beginning,
    // passing the output, which moving backward does not stop at.
    for (&steps, state) in trail.iter().rev() {
        assert_eq!(replay.reverse_step().await?, ReplayStop::Breakpoint);
        assert_eq!(replay.position().unwrap().events(), steps);
        assert_eq!(&frame_state(&mut replay)?, state);
    }
    assert_eq!(replay.reverse_step().await?, ReplayStop::Beginning);
    assert!(replay.position().unwrap().is_beginning());

    // Running forward again reaches the output again, and moving back to the
    // beginning passes it.
    replay.edit_breakpoints(|b| b.single_step(false))?;
    let mut seen = Vec::new();
    assert_eq!(
        run_past_output(&mut replay, &mut seen).await?,
        ReplayStop::Finished
    );
    assert_eq!(seen, [0, 1, 2, 3, 4]);
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Beginning);
    replay.edit_breakpoints(|b| b.single_step(true))?;

    // Forward again, then back and forth around the middle.
    let middle = trail.len() / 2;
    for _ in 0..middle {
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
    }
    assert_eq!(replay.position().unwrap().events(), middle);
    for k in [middle - 1, middle - 2] {
        replay.reverse_step().await?;
        assert_eq!(replay.position().unwrap().events(), k);
        assert_eq!(frame_state(&mut replay)?, trail[&k]);
    }
    assert_eq!(
        run_past_output(&mut replay, &mut vec![]).await?,
        ReplayStop::Breakpoint
    );
    assert_eq!(frame_state(&mut replay)?, trail[&(middle - 1)]);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_continuing_visits_breakpoints_backward() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 6)?;
    // Find the PC of the loop's first instruction.
    let pc = {
        let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
        run_to_step(&mut replay).await?;
        replay.edit_breakpoints(|b| b.single_step(true))?;
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
        frame_state(&mut replay)?.1
    };

    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.enable_reverse_execution(5)?;
    let modules = replay.preload_modules()?;
    replay.edit_breakpoints(|b| b.add_breakpoint(&modules[0], ModulePC::new(pc)))?;
    let mut hits = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        hits.push((replay.position().unwrap(), frame_state(&mut replay)?));
    }
    assert!(hits.len() >= 6, "{}", hits.len());

    // From the end, back through every hit, then to the beginning.
    for (position, state) in hits.iter().rev() {
        assert_eq!(replay.reverse_continue().await?, ReplayStop::Breakpoint);
        assert_eq!(replay.position().unwrap(), *position);
        assert_eq!(&frame_state(&mut replay)?, state);
    }
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Beginning);

    // Forward and backward again from a hit in the middle.
    for _ in 0..3 {
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
    }
    assert_eq!(replay.position().unwrap(), hits[2].0);
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Breakpoint);
    assert_eq!(replay.position().unwrap(), hits[1].0);
    assert_eq!(
        run_past_output(&mut replay, &mut vec![]).await?,
        ReplayStop::Breakpoint
    );
    assert_eq!(replay.position().unwrap(), hits[2].0);

    // Reverse stepping from a hit stops just before the previous operator.
    replay.reverse_step().await?;
    assert_eq!(replay.position().unwrap().events(), hits[2].0.events() - 1);
    // And reverse continuing from there finds the hit before.
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Breakpoint);
    assert_eq!(replay.position().unwrap(), hits[1].0);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_continuing_visits_watchpoints_and_breakpoints() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 5)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.enable_reverse_execution(1000)?;
    let modules = replay.preload_modules()?;
    // Stop at the report of step 0, where the memory exists, to watch the
    // stores of steps 1 and 3; then also break at the next instruction.
    run_to_step(&mut replay).await?;
    let instance = replay.instances()[0];
    let memory = instance.get_memory(replay.store(), "memory").unwrap();
    replay.edit_breakpoints(|b| b.watch(memory, 4..8))?;
    replay.edit_breakpoints(|b| b.watch(memory, 12..16))?;
    replay.edit_breakpoints(|b| b.single_step(true))?;
    assert_eq!(
        run_past_output(&mut replay, &mut vec![]).await?,
        ReplayStop::Breakpoint
    );
    let (_, pc, _, _) = frame_state(&mut replay)?;
    replay.edit_breakpoints(|breakpoints| {
        breakpoints.single_step(false)?;
        breakpoints.add_breakpoint(&modules[0], ModulePC::new(pc))?;
        Ok(())
    })?;

    // Forward to the end, noting every stop.
    let mut stops = Vec::new();
    loop {
        let stop = run_past_output(&mut replay, &mut vec![]).await?;
        if stop == ReplayStop::Finished {
            break;
        }
        let watch = matches!(stop, ReplayStop::Watchpoint(_));
        stops.push((replay.position().unwrap(), watch, frame_state(&mut replay)?));
    }
    assert_eq!(stops.iter().filter(|s| s.1).count(), 2);
    assert!(stops.iter().filter(|s| !s.1).count() >= 4);

    // Backward through the same stops, of both kinds.
    for (position, watch, state) in stops.iter().rev() {
        let stop = replay.reverse_continue().await?;
        assert_eq!(
            matches!(stop, ReplayStop::Watchpoint(_)),
            *watch,
            "{stop:?}"
        );
        assert_eq!(replay.position().unwrap(), *position);
        assert_eq!(&frame_state(&mut replay)?, state);
    }
    // Breakpoints apply to the whole replay: before the first stop noted
    // above is the hit in the first loop iteration, before the breakpoint was
    // set.
    let first = replay.reverse_continue().await?;
    assert_eq!(first, ReplayStop::Breakpoint);
    assert!(replay.position().unwrap() < stops[0].0);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_execution_keeps_objects_and_memory() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 6)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    let modules = replay.preload_modules()?;
    // A large interval: moving backward replays from the beginning,
    // re-creating the instance.
    replay.enable_reverse_execution(1_000_000)?;
    run_to_step(&mut replay).await?;
    let instance = replay.instances()[0];
    let memory = instance.get_memory(replay.store(), "memory").unwrap();
    replay.edit_breakpoints(|b| b.single_step(true))?;
    run_past_output(&mut replay, &mut vec![]).await?;
    let pc = frame_state(&mut replay)?.1;
    replay.edit_breakpoints(|breakpoints| {
        breakpoints.single_step(false)?;
        breakpoints.add_breakpoint(&modules[0], ModulePC::new(pc))?;
        Ok(())
    })?;
    // Hit the breakpoint a few times, stepping over it first as debuggers
    // do, noting memory through the handle obtained at the start.
    let mut hits = Vec::new();
    for _ in 0..3 {
        replay.edit_breakpoints(|b| b.single_step(true))?;
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
        replay.edit_breakpoints(|b| b.single_step(false))?;
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
        hits.push((
            replay.position().unwrap(),
            memory.data(replay.store())[..32].to_vec(),
        ));
    }
    assert_ne!(hits[1].1, hits[2].1);

    // Back to the previous hit, whose memory the same handle shows.
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Breakpoint);
    assert_eq!(replay.position().unwrap(), hits[1].0);
    assert_eq!(memory.data(replay.store())[..32], hits[1].1);
    // All the way back, and forward again: the instance is the same object.
    while replay.reverse_continue().await? != ReplayStop::Beginning {}
    while replay.position().unwrap() < hits[2].0 {
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
    }
    assert_eq!(replay.position().unwrap(), hits[2].0);
    assert_eq!(memory.data(replay.store())[..32], hits[2].1);
    let live_instance = replay.instances()[0];
    let live = live_instance.get_memory(replay.store(), "memory").unwrap();
    assert_eq!(live.debug_index_in_store(), memory.debug_index_in_store());
    Ok(())
}

/// Breakpoints that are hit often are found without stopping at each.
#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_continuing_past_many_breakpoints() -> Result<()> {
    let mut modules = Modules::default();
    let recording = engine(RrConfig::Recording)?;
    let mut store = Store::new_recording(&recording, ())?;
    let module = modules.compile(
        &recording,
        r#"(module
        (global $g (export "g") (mut i32) (i32.const 0))
        (func (export "run") (local $i i32)
            loop
                (global.set $g (local.get $i))
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br_if 0 (i32.lt_u (local.get $i) (i32.const 1000)))
            end))"#,
    )?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let run = instance.get_typed_func::<(), ()>(&mut store, "run")?;
    run.call(&mut store, ())?;
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.enable_reverse_execution(100)?;
    let modules = replay.preload_modules()?;
    // Find the second instruction of the loop by stepping to it.
    replay.edit_breakpoints(|b| b.single_step(true))?;
    let mut pcs = std::collections::BTreeMap::new();
    let pc = loop {
        assert_eq!(
            run_past_output(&mut replay, &mut vec![]).await?,
            ReplayStop::Breakpoint
        );
        let frame = replay.debug_exit_frames().remove(0);
        let (_, pc) = frame.wasm_function_index_and_pc(replay.store())?.unwrap();
        *pcs.entry(pc).or_insert(0) += 1;
        if pcs[&pc] == 2 {
            break pc;
        }
    };
    replay.edit_breakpoints(|b| {
        b.single_step(false)?;
        b.add_breakpoint(&modules[0], pc)
    })?;
    let mut positions = Vec::new();
    while run_past_output(&mut replay, &mut vec![]).await? == ReplayStop::Breakpoint {
        positions.push(replay.position().unwrap());
    }
    assert_eq!(positions.len(), 998);
    let instance = replay.instances()[0];
    let g = instance.get_global(replay.store(), "g").unwrap();
    assert_eq!(g.get(replay.store()).unwrap_i32(), 999);
    for position in positions.iter().rev().take(50) {
        assert_eq!(replay.reverse_continue().await?, ReplayStop::Breakpoint);
        assert_eq!(replay.position().unwrap(), *position);
    }
    let expected = 998 - 49;
    assert!((expected - 2..=expected).contains(&g.get(replay.store()).unwrap_i32()));
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn cancelled_reverse_execution_can_continue() -> Result<()> {
    let mut modules = Modules::default();
    let trace = record_counter(&mut modules, 6)?;
    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.enable_reverse_execution(1_000_000)?;
    replay_output(&mut replay).await?;
    for _ in 0..3 {
        let mut step = std::pin::pin!(replay.reverse_step());
        std::future::poll_fn(|cx| {
            let _ = step.as_mut().poll(cx);
            std::task::Poll::Ready(())
        })
        .await;
    }
    replay_output(&mut replay).await?;
    assert_eq!(replay.reverse_step().await?, ReplayStop::Breakpoint);
    Ok(())
}

#[cfg(feature = "debug")]
#[tokio::test]
async fn reverse_execution_around_raised_errors() -> Result<()> {
    let mut modules = Modules::default();
    let mut config = Config::new();
    config.rr(Some(RrConfig::Recording)).wasm_exceptions(true);
    let recording = Engine::new(&config)?;
    let mut store = Store::new_recording(&recording, ())?;
    run_raising(&mut store, &modules.compile(&recording, RAISING)?).await?;
    let trace = store.finish_recording()?;

    let mut replay = modules.new_replay_with(&debug_engine()?, &trace)?;
    replay.enable_reverse_execution(3)?;
    let mut stops = Vec::new();
    loop {
        let stop = replay.run().await?;
        if stop == ReplayStop::Finished {
            break;
        }
        stops.push((stop, replay.position().unwrap()));
    }
    assert_eq!(stops.len(), 5);

    // Moving backward passes where errors are raised, which forward replay
    // then stops at in the same places again.
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Beginning);
    for (stop, position) in &stops {
        assert_eq!(replay.run().await?, *stop);
        assert_eq!(replay.position().unwrap(), *position);
    }
    assert_eq!(replay.run().await?, ReplayStop::Finished);

    // Stepping back from where an error is raised, and then forward again,
    // stops there again.
    assert_eq!(replay.reverse_continue().await?, ReplayStop::Beginning);
    for _ in 0..3 {
        replay.run().await?;
    }
    assert_eq!(replay.reverse_step().await?, ReplayStop::Breakpoint);
    assert!(replay.position().unwrap() < stops[2].1);
    assert_eq!(replay.run().await?, stops[2].0);
    assert_eq!(replay.position().unwrap(), stops[2].1);
    Ok(())
}
