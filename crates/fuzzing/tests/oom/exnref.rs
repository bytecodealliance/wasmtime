#![cfg(arc_try_new)]

use wasmtime::{
    AsContextMut, Caller, Collector, Config, Engine, ExnRef, ExnRefPre, ExnType, Func, FuncType,
    Instance, Module, OutOfMemory, Result, Store, Tag, TagType, ThrownException, Val, ValType,
};
use wasmtime_fuzzing::oom::OomTest;

collector_tests! {
    exnref_new,
    host_throw_and_take,
    guest_throw_escapes_to_host,
    guest_throw_catch,
    guest_throw_catch_loop,
    host_throw_caught_by_guest,
    host_throw_through_guest,
    store_reuse_after_exception_oom,
}

fn exn_config(collector: Collector) -> Config {
    let mut config = Config::new();
    config.concurrency_support(false);
    config.wasm_gc(true);
    config.wasm_function_references(true);
    config.wasm_exceptions(true);
    // Wasm backtrace capture is not OOM-safe; see the `OutOfMemory` docs.
    config.wasm_backtrace_max_frames(None);
    config.collector(collector);
    config
}

fn with_collector(collector: Collector, f: impl Fn(&Engine) -> Result<()>) -> Result<()> {
    let engine = Engine::new(&exn_config(collector))?;
    f(&engine)
}

fn expect_thrown(err: wasmtime::Error) -> Result<()> {
    if err.is::<OutOfMemory>() {
        return Err(err);
    }
    assert!(err.is::<ThrownException>(), "unexpected error: {err:?}");
    Ok(())
}

#[test]
fn exn_type_new() -> Result<()> {
    let mut config = exn_config(Collector::Copying);
    config.enable_compiler(false);
    let engine = Engine::new(&config)?;
    OomTest::new().allow_alloc_after_oom(true).test(|| {
        let _ty = ExnType::new(&engine, [ValType::I32, ValType::EXTERNREF])?;
        Ok(())
    })
}

fn exnref_new(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let func_ty = FuncType::try_new(engine, [ValType::I32, ValType::EXTERNREF], [])?;
            let tag = Tag::new(&mut store, &TagType::new(func_ty))?;
            let exn_ty = ExnType::from_tag_type(&tag.ty(&store))?;
            let pre = ExnRefPre::new(&mut store, exn_ty)?;
            let e = wasmtime::ExternRef::new(&mut store, 1_u32)?;
            let exn = ExnRef::new(
                &mut store,
                &pre,
                &tag,
                &[Val::I32(42), Val::ExternRef(Some(e.into()))],
            )?;
            assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 42);
            let _f = exn.field(&mut store, 1)?;
            assert!(Tag::eq(&exn.tag(&mut store)?, &tag, &store));
            let _ty = exn.ty(&store)?;
            let raw = exn.to_raw(&mut store)?;
            let _exn2 = ExnRef::from_raw(&mut store, raw).unwrap();
            Ok(())
        })
    })
}

fn host_throw_and_take(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let func_ty = FuncType::try_new(engine, [ValType::I32], [])?;
            let tag = Tag::new(&mut store, &TagType::new(func_ty))?;
            let exn_ty = ExnType::from_tag_type(&tag.ty(&store))?;
            let pre = ExnRefPre::new(&mut store, exn_ty)?;
            let exn = ExnRef::new(&mut store, &pre, &tag, &[Val::I32(42)])?;
            let err = store.throw::<()>(exn).unwrap_err();
            expect_thrown(err)?;
            assert!(store.has_pending_exception());
            let exn = store.take_pending_exception()?.unwrap();
            assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 42);
            Ok(())
        })
    })
}

const WAT: &str = r#"
    (module
        (import "" "tag" (tag $host_tag (param i32)))
        (import "" "host_throw" (func $host_throw (param i32)))
        (tag $e (param i32))
        (tag $e2 (param externref))

        ;; Throw an exception that escapes to the host.
        (func (export "throw") (param i32)
            (throw $e (local.get 0)))

        ;; Throw and catch within Wasm.
        (func (export "throw_catch") (param i32) (result i32)
            (block $h (result i32)
                (try_table (catch $e $h)
                    (throw $e (local.get 0)))
                unreachable))

        ;; Throw, catch with a reference, and rethrow, then catch again.
        (func (export "throw_ref") (param i32) (result i32)
            (block $outer (result i32)
                (try_table (catch $e $outer)
                    (block $h (result exnref)
                        (try_table (catch_all_ref $h)
                            (throw $e (local.get 0)))
                        unreachable)
                    throw_ref)
                unreachable))

        ;; Throw an exception carrying an `externref`.
        (func (export "throw_extern") (param externref) (result externref)
            (block $h (result externref)
                (try_table (catch $e2 $h)
                    (throw $e2 (local.get 0)))
                unreachable))

        ;; Call a host function that throws, and catch its exception.
        (func (export "catch_host") (param i32) (result i32)
            (block $h (result i32)
                (try_table (catch $host_tag $h)
                    (call $host_throw (local.get 0)))
                unreachable))

        ;; Call a host function that throws, and let it escape.
        (func (export "uncaught_host") (param i32)
            (call $host_throw (local.get 0)))

        ;; Throw and catch many times.
        (func (export "loop") (param $n i32)
            (loop $l
                (block $h (result i32)
                    (try_table (catch $e $h)
                        (throw $e (local.get $n)))
                    unreachable)
                drop
                (local.set $n (i32.sub (local.get $n) (i32.const 1)))
                (br_if $l (local.get $n))))
    )
"#;

fn instantiate(store: &mut Store<()>, module: &Module) -> Result<Instance> {
    let engine = store.engine().clone();
    let func_ty = FuncType::try_new(&engine, [ValType::I32], [])?;
    let tag = Tag::new(&mut *store, &TagType::new(func_ty))?;
    let host_throw = Func::try_wrap(
        &mut *store,
        move |mut caller: Caller<'_, ()>, x: i32| -> Result<()> {
            let exn_ty = ExnType::from_tag_type(&tag.ty(&caller))?;
            let pre = ExnRefPre::new(&mut caller, exn_ty)?;
            let exn = ExnRef::new(&mut caller, &pre, &tag, &[Val::I32(x)])?;
            caller.as_context_mut().throw(exn)
        },
    )?;
    Instance::new(&mut *store, module, &[tag.into(), host_throw.into()])
}

fn test_with_instance(
    engine: &Engine,
    module: &Module,
    f: impl Fn(&mut Store<()>, &Instance) -> Result<()>,
) -> Result<()> {
    OomTest::new().allow_alloc_after_oom(true).test_with_reuse(
        || {
            let mut store = Store::try_new(engine, ())?;
            let instance = instantiate(&mut store, module)?;
            Ok((store, instance))
        },
        |(store, instance)| f(store, instance),
        |_| Ok(()),
    )
}

fn guest_throw_escapes_to_host(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instantiate(&mut store, &module)?;
            let f = instance.get_typed_func::<i32, ()>(&mut store, "throw")?;
            expect_thrown(f.call(&mut store, 42).unwrap_err())?;
            let exn = store.take_pending_exception()?.unwrap();
            assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 42);
            Ok(())
        })
    })
}

fn guest_throw_catch(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        test_with_instance(engine, &module, |mut store, instance| {
            let f = instance.get_typed_func::<i32, i32>(&mut store, "throw_catch")?;
            assert_eq!(f.call(&mut store, 42)?, 42);
            let f = instance.get_typed_func::<i32, i32>(&mut store, "throw_ref")?;
            assert_eq!(f.call(&mut store, 36)?, 36);
            let f = instance.get_typed_func::<
                Option<wasmtime::Rooted<wasmtime::ExternRef>>,
                Option<wasmtime::Rooted<wasmtime::ExternRef>>,
            >(&mut store, "throw_extern")?;
            let e = wasmtime::ExternRef::new(&mut store, 1_u32)?;
            let _ = f.call(&mut store, Some(e))?;
            Ok(())
        })
    })
}

fn guest_throw_catch_loop(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        test_with_instance(engine, &module, |mut store, instance| {
            let f = instance.get_typed_func::<i32, ()>(&mut store, "loop")?;
            f.call(&mut store, 10)?;
            Ok(())
        })
    })
}

fn host_throw_caught_by_guest(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        test_with_instance(engine, &module, |mut store, instance| {
            let f = instance.get_typed_func::<i32, i32>(&mut store, "catch_host")?;
            assert_eq!(f.call(&mut store, 42)?, 42);
            Ok(())
        })
    })
}

fn host_throw_through_guest(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        test_with_instance(engine, &module, |mut store, instance| {
            let f = instance.get_typed_func::<i32, ()>(&mut store, "uncaught_host")?;
            expect_thrown(f.call(&mut store, 42).unwrap_err())?;
            let exn = store.take_pending_exception()?.unwrap();
            assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 42);
            Ok(())
        })
    })
}

fn store_reuse_after_exception_oom(collector: Collector) -> Result<()> {
    with_collector(collector, |engine| {
        let module = Module::new(engine, WAT)?;
        OomTest::new().allow_alloc_after_oom(true).test_with_reuse(
            || {
                let mut store = Store::try_new(engine, ())?;
                let instance = instantiate(&mut store, &module)?;
                Ok((store, instance))
            },
            |(store, instance)| {
                let f = instance.get_typed_func::<i32, i32>(&mut *store, "catch_host")?;
                f.call(&mut *store, 1)?;
                let f = instance.get_typed_func::<i32, ()>(&mut *store, "throw")?;
                expect_thrown(f.call(&mut *store, 2).unwrap_err())?;
                let _ = store.take_pending_exception();
                Ok(())
            },
            |(mut store, instance)| {
                // Clear any pending exception left by the OOM phase.
                let _ = store.take_pending_exception();
                let f = instance.get_typed_func::<i32, i32>(&mut store, "catch_host")?;
                assert_eq!(f.call(&mut store, 3)?, 3);
                let f = instance.get_typed_func::<i32, ()>(&mut store, "throw")?;
                expect_thrown(f.call(&mut store, 4).unwrap_err())?;
                let exn = store.take_pending_exception()?.unwrap();
                assert_eq!(exn.field(&mut store, 0)?.unwrap_i32(), 4);
                store.gc(None)?;
                Ok(())
            },
        )
    })
}
