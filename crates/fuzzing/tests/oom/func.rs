#![cfg(arc_try_new)]

use wasmtime::{
    Caller, Config, Engine, Func, FuncType, HeapType, Instance, Linker, Module, OutOfMemory,
    RefType, Result, Store, ThrownException, Trap, Val, ValType,
};
use wasmtime_fuzzing::oom::OomTest;

#[test]
fn func_new() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let _func = Func::try_wrap(&mut store, |x: i32| x * 2)?;
        Ok(())
    })
}

#[test]
fn func_wrap_with_type() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let ty = FuncType::try_new(&engine, [ValType::I32], [ValType::I32])?;
        let _func = Func::wrap_with_type(&mut store, ty, |x: i32| x * 2)?;
        Ok(())
    })
}

#[test]
fn func_wrap_with_type_concrete_result() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let inner = FuncType::try_new(&engine, [], [])?;
        let result = ValType::Ref(RefType::new(true, HeapType::ConcreteFunc(inner)));
        let ty = FuncType::try_new(&engine, [], [result])?;
        let _func = Func::wrap_with_type(&mut store, ty, || -> Option<Func> { None })?;
        Ok(())
    })
}

#[test]
fn func_wrap_async_with_type() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let ty = FuncType::try_new(&engine, [ValType::I32], [ValType::I32])?;
        let _func =
            Func::wrap_async_with_type(&mut store, ty, |_: Caller<'_, ()>, (x,): (i32,)| {
                Box::new(async move { x * 2 })
            })?;
        Ok(())
    })
}

#[test]
fn func_new_with_type() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let ty = FuncType::try_new(&engine, [ValType::I32], [ValType::I32])?;
        let _func = Func::try_new(&mut store, ty, |_caller, params, results| {
            results[0] = params[0].clone();
            Ok(())
        })?;
        Ok(())
    })
}

#[test]
fn func_new_with_type_then_instantiate() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, "(module)")?;

    OomTest::new()
        .allow_alloc_after_oom(true)
        .alloc_succeeds_after_oom(true)
        .test(|| {
            let mut store = Store::try_new(&engine, ())?;
            let ty = FuncType::try_new(&engine, [ValType::I32], [ValType::I32])?;
            let func = Func::try_new(&mut store, ty, |_caller, params, results| {
                results[0] = params[0].clone();
                Ok(())
            });
            // Whether or not creating the function hit OOM, the store must
            // still be usable afterwards.
            Instance::new(&mut store, &module, &[])?;
            func?;
            Ok(())
        })
}

#[test]
fn func_call() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"(module (func (export "id") (param i32) (result i32) (local.get 0)))"#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let instance = instance_pre.instantiate(&mut store)?;
        let id = instance.get_func(&mut store, "id").unwrap();
        let mut results = [Val::I32(0)];
        id.call(&mut store, &[Val::I32(42)], &mut results)?;
        assert_eq!(results[0].unwrap_i32(), 42);
        Ok(())
    })
}

#[tokio::test]
async fn func_call_async() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"(module (func (export "id") (param i32) (result i32) (local.get 0)))"#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new()
        .test_async(|| async {
            let mut store = Store::try_new(&engine, ())?;
            let instance = instance_pre.instantiate_async(&mut store).await?;
            let id = instance.get_func(&mut store, "id").unwrap();
            let mut results = [Val::I32(0)];
            id.call_async(&mut store, &[Val::I32(42)], &mut results)
                .await?;
            assert_eq!(results[0].unwrap_i32(), 42);
            Ok(())
        })
        .await
}

#[tokio::test]
async fn typed_func_call_async() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"(module (func (export "id") (param i32) (result i32) (local.get 0)))"#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new()
        .test_async(|| async {
            let mut store = Store::try_new(&engine, ())?;
            let instance = instance_pre.instantiate_async(&mut store).await?;
            let id = instance.get_typed_func::<i32, i32>(&mut store, "id")?;
            let result = id.call_async(&mut store, 42).await?;
            assert_eq!(result, 42);
            Ok(())
        })
        .await
}

#[test]
fn func_typed() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"(module (func (export "id") (param i32) (result i32) (local.get 0)))"#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let instance = instance_pre.instantiate(&mut store)?;
        let id = instance.get_typed_func::<i32, i32>(&mut store, "id")?;
        let result = id.call(&mut store, 42)?;
        assert_eq!(result, 42);
        Ok(())
    })
}

#[test]
fn func_ty() -> Result<()> {
    let mut config = Config::new();
    config.enable_compiler(false);
    config.concurrency_support(false);
    let engine = Engine::new(&config)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let func = Func::try_wrap(&mut store, |x: i32| x * 2)?;
        let ty = func.ty(&store);
        assert_eq!(ty.params().len(), 1);
        assert_eq!(ty.results().len(), 1);
        Ok(())
    })
}

#[test]
fn func_call_exception_escapes_to_host() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.wasm_exceptions(true);
    // Wasm backtrace capture is not yet OOM-safe.
    config.wasm_backtrace_max_frames(None);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
                (tag $e (param i32))
                (func (export "throw") (throw $e (i32.const 42)))
            )
        "#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new()
        // Propagating an OOM out of a GC-allocation libcall boxes the trap
        // reason (fallibly).
        .allow_alloc_after_oom(true)
        .test_with_reuse(
            || {
                let store = Store::try_new(&engine, ())?;
                Ok(store)
            },
            |store| {
                let instance = instance_pre.instantiate(&mut *store)?;
                let throw = instance.get_typed_func::<(), ()>(&mut *store, "throw")?;
                let err = throw.call(&mut *store, ()).unwrap_err();
                if err.is::<OutOfMemory>() {
                    return Err(err);
                }
                assert!(err.is::<ThrownException>(), "unexpected error: {err:?}");
                let exn = store.take_pending_exception()?.unwrap();
                assert_eq!(exn.field(&*store, 0)?.unwrap_i32(), 42);
                Ok(())
            },
            |mut store| {
                // Clear any pending exception from the OOM phase, then check
                // that the store is still usable.
                let _ = store.take_pending_exception();
                let instance = instance_pre.instantiate(&mut store)?;
                let throw = instance.get_typed_func::<(), ()>(&mut store, "throw")?;
                let err = throw.call(&mut store, ()).unwrap_err();
                assert!(err.is::<ThrownException>(), "unexpected error: {err:?}");
                let exn = store.take_pending_exception()?.unwrap();
                assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 42);
                Ok(())
            },
        )
}

#[test]
fn func_call_trap_with_name_section() -> Result<()> {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.wasm_backtrace_max_frames(None);
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"
            (module $m
                (func $boom (export "boom") unreachable)
            )
        "#,
    )?;
    let linker = Linker::<()>::new(&engine);
    let instance_pre = linker.instantiate_pre(&module)?;

    OomTest::new().test(|| {
        let mut store = Store::try_new(&engine, ())?;
        let instance = instance_pre.instantiate(&mut store)?;
        let boom = instance.get_typed_func::<(), ()>(&mut store, "boom")?;
        let err = boom.call(&mut store, ()).unwrap_err();
        if err.is::<OutOfMemory>() {
            return Err(err);
        }
        assert_eq!(
            err.downcast_ref::<Trap>(),
            Some(&Trap::UnreachableCodeReached)
        );
        Ok(())
    })
}
