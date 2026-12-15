#![cfg(arc_try_new)]

use wasmtime::{
    AnyRef, ArrayRef, ArrayRefPre, ArrayType, Collector, Config, Engine, EqRef, ExternRef,
    FieldType, Func, Global, GlobalType, I31, Instance, Linker, Module, Mutability, OwnedRooted,
    Ref, RefType, Result, RootScope, Rooted, StorageType, Store, StructRef, StructRefPre,
    StructType, Table, TableType, Unrooted, Val, ValType,
};
use wasmtime_fuzzing::oom::OomTest;

collector_tests! {
    module_deserialize_with_gc_types,
    instantiate_gc_module,
    store_gc,
    store_gc_heap_grow,
    externref_new,
    externref_many,
    externref_raw_round_trip,
    anyref_from_i31,
    anyref_extern_conversions,
    structref_new,
    arrayref_new,
    arrayref_i8_slices,
    rooted_to_owned_rooted_and_back,
    many_owned_rooted,
    unrooted_round_trips,
    root_scope_reserve,
    global_with_gc_refs,
    table_with_gc_refs,
    typed_call_gc_results,
    untyped_call_gc_args_and_results,
    host_func_gc_params_and_results,
    guest_struct_alloc_and_drop,
    guest_arrays,
    guest_casts,
    guest_alloc_triggers_gc,
    store_reuse_after_gc_oom,
    guest_funcref_fields,
    host_funcref_fields,
    field_and_element_iterators,
    guest_array_init_elem,
}

/// The collectors that handle OOM, and that we therefore test. (The DRC
/// collector does not handle OOM.)
const COLLECTORS: &[Collector] = &[Collector::Null, Collector::Copying];

fn gc_config(collector: Collector) -> Config {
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

/// An engine that cannot compile, for tests that only exercise host APIs or
/// that deserialize precompiled modules.
fn runtime_only_engine(collector: Collector) -> Result<Engine> {
    let mut config = gc_config(collector);
    config.enable_compiler(false);
    Engine::new(&config)
}

fn precompile(collector: Collector, wat: &str) -> Result<Vec<u8>> {
    let engine = Engine::new(&gc_config(collector))?;
    Module::new(&engine, wat)?.serialize()
}

fn with_collector(
    collector: Collector,
    f: impl Fn(Collector, &Engine) -> Result<()>,
) -> Result<()> {
    let engine = Engine::new(&gc_config(collector))?;
    f(collector, &engine)
}

fn struct_ty(engine: &Engine) -> Result<StructType> {
    StructType::new(
        engine,
        [
            FieldType::new(Mutability::Var, StorageType::ValType(ValType::I32)),
            FieldType::new(Mutability::Var, StorageType::ValType(ValType::ANYREF)),
            FieldType::new(Mutability::Var, StorageType::ValType(ValType::EXTERNREF)),
        ],
    )
}

fn array_ty(engine: &Engine) -> Result<ArrayType> {
    ArrayType::new(
        engine,
        FieldType::new(Mutability::Var, StorageType::ValType(ValType::ANYREF)),
    )
}

// ---------------------------------------------------------------------------
// Types and modules.

#[test]
fn struct_type_new() -> Result<()> {
    let engine = runtime_only_engine(Collector::Copying)?;
    OomTest::new().allow_alloc_after_oom(true).test(|| {
        let _ty = struct_ty(&engine)?;
        Ok(())
    })
}

#[test]
fn array_type_new() -> Result<()> {
    let engine = runtime_only_engine(Collector::Copying)?;
    OomTest::new().allow_alloc_after_oom(true).test(|| {
        let _ty = array_ty(&engine)?;
        Ok(())
    })
}

fn module_deserialize_with_gc_types(collector: Collector) -> Result<()> {
    {
        let bytes = precompile(
            collector,
            r#"
                (module
                    (type $s (struct (field (mut anyref)) (field i32) (field (mut anyref))))
                    (type $a (array (mut anyref)))
                    (type $b (array (mut i8)))
                    (global (mut (ref null $s)) (ref.null $s))
                )
            "#,
        )?;
        let engine = runtime_only_engine(collector)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let _module = unsafe { Module::deserialize(&engine, &bytes)? };
            Ok(())
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Instantiation and the GC heap.

fn instantiate_gc_module(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (global (mut (ref null $s)) (struct.new $s (i32.const 42)))
                    (table 1 (ref null $s))
                )
            "#,
        )?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let _instance = instance_pre.instantiate(&mut store)?;
            Ok(())
        })
    })
}

#[tokio::test]
async fn instantiate_gc_module_async() -> Result<()> {
    for &collector in COLLECTORS {
        let engine = Engine::new(&gc_config(collector))?;
        let module = Module::new(
            &engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (global (mut (ref null $s)) (struct.new $s (i32.const 42)))
                )
            "#,
        )?;
        OomTest::new()
            .allow_alloc_after_oom(true)
            .test_async(|| async {
                let mut store = Store::try_new(&engine, ())?;
                let _instance = Instance::new_async(&mut store, &module, &[]).await?;
                Ok(())
            })
            .await?;
    }
    Ok(())
}

fn store_gc(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let a = ExternRef::new(&mut store, 1_u32)?;
            {
                let mut scope = RootScope::new(&mut store);
                let _b = ExternRef::new(&mut scope, 2_u32)?;
            }
            store.gc(None)?;
            assert_eq!(*a.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(), 1);
            Ok(())
        })
    })
}

#[tokio::test]
async fn store_gc_async() -> Result<()> {
    for &collector in COLLECTORS {
        let engine = Engine::new(&gc_config(collector))?;
        OomTest::new()
            .allow_alloc_after_oom(true)
            .test_async(|| async {
                let mut store = Store::try_new(&engine, ())?;
                let _a = ExternRef::new_async(&mut store, 1_u32).await?;
                store.gc_async(None).await?;
                Ok(())
            })
            .await?;
    }
    Ok(())
}

fn store_gc_heap_grow(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let _a = ExternRef::new(&mut store, 1_u32)?;
            store.gc_heap_grow(1 << 16)?;
            Ok(())
        })
    })
}

// ---------------------------------------------------------------------------
// Host APIs for GC references.

fn externref_new(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let r = ExternRef::new(&mut store, 42_u32)?;
            assert_eq!(*r.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(), 42);
            *r.data_mut(&mut store)?
                .unwrap()
                .downcast_mut::<u32>()
                .unwrap() = 36;
            assert_eq!(*r.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(), 36);
            Ok(())
        })
    })
}

#[tokio::test]
async fn externref_new_async() -> Result<()> {
    for &collector in COLLECTORS {
        let engine = Engine::new(&gc_config(collector))?;
        OomTest::new()
            .allow_alloc_after_oom(true)
            .test_async(|| async {
                let mut store = Store::try_new(&engine, ())?;
                let _r = ExternRef::new_async(&mut store, 42_u32).await?;
                Ok(())
            })
            .await?;
    }
    Ok(())
}

fn externref_many(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            for i in 0..3_u32 {
                let mut scope = RootScope::new(&mut store);
                for j in 0..4_u32 {
                    let _r = ExternRef::new(&mut scope, i * 4 + j)?;
                }
            }
            Ok(())
        })
    })
}

fn externref_raw_round_trip(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let r = ExternRef::new(&mut store, 42_u32)?;
            let raw = r.to_raw(&mut store)?;
            let r2 = ExternRef::from_raw(&mut store, raw).unwrap();
            assert_eq!(
                *r2.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(),
                42
            );
            Ok(())
        })
    })
}

fn anyref_from_i31(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let a = AnyRef::from_i31(&store, I31::wrapping_u32(42));
            assert_eq!(a.as_i31(&store)?.unwrap().get_u32(), 42);
            let a = a.to_rooted(&mut store)?;
            assert_eq!(a.unwrap_i31(&store)?.get_u32(), 42);
            let e = EqRef::from_i31(&store, I31::wrapping_u32(36));
            let e = e.to_owned_rooted(&mut store)?;
            assert_eq!(e.unwrap_i31(&store)?.get_u32(), 36);
            Ok(())
        })
    })
}

fn anyref_extern_conversions(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let e = ExternRef::new(&mut store, 42_u32)?;
            let a = AnyRef::convert_extern(&mut store, e)?;
            let e2 = ExternRef::convert_any(&mut store, a)?;
            assert_eq!(
                *e2.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(),
                42
            );
            let raw = a.to_raw(&mut store)?;
            let _a2 = AnyRef::from_raw(&mut store, raw).unwrap();
            Ok(())
        })
    })
}

fn structref_new(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let ty = struct_ty(engine)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let pre = StructRefPre::new(&mut store, ty.clone())?;
            let e = ExternRef::new(&mut store, 42_u32)?;
            let a = AnyRef::from_i31(&store, I31::wrapping_u32(7)).to_rooted(&mut store)?;
            let s = StructRef::new(
                &mut store,
                &pre,
                &[
                    Val::I32(1),
                    Val::AnyRef(Some(a.into())),
                    Val::ExternRef(Some(e.into())),
                ],
            )?;
            assert_eq!(s.field(&mut store, 0)?.unwrap_i32(), 1);
            s.set_field(&mut store, 0, Val::I32(2))?;
            s.set_field(&mut store, 1, Val::AnyRef(None))?;
            s.set_field(&mut store, 2, Val::ExternRef(None))?;
            assert_eq!(s.field(&mut store, 0)?.unwrap_i32(), 2);
            let _ty = s.ty(&store)?;
            Ok(())
        })
    })
}

fn arrayref_new(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let ty = array_ty(engine)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let pre = ArrayRefPre::new(&mut store, ty.clone())?;
            let elem = AnyRef::from_i31(&store, I31::wrapping_u32(7)).to_rooted(&mut store)?;
            let a = ArrayRef::new(&mut store, &pre, &Val::AnyRef(Some(elem.into())), 4)?;
            assert_eq!(a.len(&store)?, 4);
            let inner = ArrayRef::new_fixed(&mut store, &pre, &[Val::AnyRef(None)])?;
            a.set(&mut store, 1, Val::AnyRef(Some(inner.to_anyref().into())))?;
            let _v = a.get(&mut store, 1)?;
            a.set(&mut store, 1, Val::AnyRef(None))?;
            let _ty = a.ty(&store)?;
            Ok(())
        })
    })
}

fn arrayref_i8_slices(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let ty = ArrayType::new(engine, FieldType::new(Mutability::Var, StorageType::I8))?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let pre = ArrayRefPre::new(&mut store, ty.clone())?;
            let a = ArrayRef::new_from_i8_slice(&mut store, &pre, &[1, 2, 3, 4])?;
            let mut buf = [0; 4];
            a.copy_to_i8_slice(&mut store, &mut buf)?;
            assert_eq!(buf, [1, 2, 3, 4]);
            Ok(())
        })
    })
}

fn rooted_to_owned_rooted_and_back(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let owned: OwnedRooted<ExternRef> = {
                let mut scope = RootScope::new(&mut store);
                let r = ExternRef::new(&mut scope, 42_u32)?;
                r.to_owned_rooted(&mut scope)?
            };
            let clone = owned.clone();
            drop(owned);
            let rooted = clone.to_rooted(&mut store)?;
            assert_eq!(
                *rooted.data(&store)?.unwrap().downcast_ref::<u32>().unwrap(),
                42
            );
            Ok(())
        })
    })
}

fn many_owned_rooted(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let mut owned = Vec::new();
            for i in 0..10_u32 {
                let mut scope = RootScope::new(&mut store);
                let r = ExternRef::new(&mut scope, i)?;
                let r = r.to_owned_rooted(&mut scope)?;
                if i % 2 == 0 {
                    owned
                        .try_reserve(1)
                        .map_err(|_| wasmtime::OutOfMemory::new(1))?;
                    owned.push(r);
                }
            }
            store.gc(None)?;
            Ok(())
        })
    })
}

fn unrooted_round_trips(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let a = ExternRef::new(&mut store, 1_u32)?;
            let b = ExternRef::new(&mut store, 2_u32)?;
            let ua = a.to_unrooted(&store)?;
            let ub = b.to_unrooted(&store)?;
            let mut out = Vec::new();
            Rooted::to_all_rooted(&mut store, &[ua, ub], &mut out)?;
            let ua: Unrooted<ExternRef> = out[0].to_unrooted(&store)?;
            let _o = ua.to_owned_rooted(&mut store)?;
            let ub = out[1].to_unrooted(&store)?;
            let _r = ub.to_rooted(&mut store)?;
            Ok(())
        })
    })
}

fn root_scope_reserve(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let mut scope = RootScope::new(&mut store);
            scope.reserve(16)?;
            let _r = ExternRef::new(&mut scope, 1_u32)?;
            Ok(())
        })
    })
}

// ---------------------------------------------------------------------------
// Globals and tables holding GC references.

fn global_with_gc_refs(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let g = Global::new(
                &mut store,
                GlobalType::new(ValType::EXTERNREF, Mutability::Var),
                Val::ExternRef(Some(e.into())),
            )?;
            let _v = g.get(&mut store);
            let e2 = ExternRef::new(&mut store, 2_u32)?;
            g.set(&mut store, Val::ExternRef(Some(e2.into())))?;
            g.set(&mut store, Val::ExternRef(None))?;
            let a = AnyRef::from_i31(&store, I31::wrapping_u32(3)).to_rooted(&mut store)?;
            let g2 = Global::new(
                &mut store,
                GlobalType::new(ValType::ANYREF, Mutability::Var),
                Val::AnyRef(Some(a.into())),
            )?;
            let _v = g2.get(&mut store);
            Ok(())
        })
    })
}

fn table_with_gc_refs(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let t = Table::new(
                &mut store,
                TableType::new(RefType::EXTERNREF, 2, None)?,
                Ref::Extern(Some(e.into())),
            )?;
            let _v = t.get(&mut store, 0);
            let e2 = ExternRef::new(&mut store, 2_u32)?;
            t.set(&mut store, 0, Ref::Extern(Some(e2.into())))?;
            t.grow(&mut store, 2, Ref::Extern(Some(e2.into())))?;
            t.fill(&mut store, 1, Ref::Extern(None), 2)?;
            Table::copy(&mut store, &t, 0, &t, 2, 2)?;
            t.set(&mut store, 0, Ref::Extern(None))?;
            store.gc(None)?;
            Ok(())
        })
    })
}

// ---------------------------------------------------------------------------
// Calls passing GC references between the host and Wasm.

fn typed_call_gc_results(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (func (export "i31") (result externref)
                        (extern.convert_any (ref.i31 (i32.const 42))))
                    (func (export "struct") (result (ref null $s))
                        (struct.new $s (i32.const 42)))
                    (func (export "id") (param externref) (result externref)
                        local.get 0)
                )
            "#,
        )?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;

            let f =
                instance.get_typed_func::<(), Option<OwnedRooted<ExternRef>>>(&mut store, "i31")?;
            let _r = f.call(&mut store, ())?;
            let f = instance.get_typed_func::<(), Option<Rooted<ExternRef>>>(&mut store, "i31")?;
            let _r = f.call(&mut store, ())?;

            let f =
                instance.get_typed_func::<(), Option<Rooted<StructRef>>>(&mut store, "struct")?;
            let _r = f.call(&mut store, ())?;
            let f = instance
                .get_typed_func::<(), Option<OwnedRooted<StructRef>>>(&mut store, "struct")?;
            let _r = f.call(&mut store, ())?;

            let e = ExternRef::new(&mut store, 1_u32)?;
            let f = instance
                .get_typed_func::<Option<Rooted<ExternRef>>, Option<Rooted<ExternRef>>>(
                    &mut store, "id",
                )?;
            let _r = f.call(&mut store, Some(e))?;
            Ok(())
        })
    })
}

fn untyped_call_gc_args_and_results(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (func (export "f") (param externref anyref) (result externref anyref (ref null $s))
                        local.get 0
                        local.get 1
                        (struct.new $s (i32.const 42)))
                )
            "#,
        )?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let f = instance.get_func(&mut store, "f").unwrap();
            let e = ExternRef::new(&mut store, 1_u32)?;
            let a = AnyRef::from_i31(&store, I31::wrapping_u32(2)).to_rooted(&mut store)?;
            let mut results = [Val::I32(0), Val::I32(0), Val::I32(0)];
            f.call(
                &mut store,
                &[Val::ExternRef(Some(e.into())), Val::AnyRef(Some(a.into()))],
                &mut results,
            )?;
            Val::ensure_all_rooted(&mut store, &mut results)?;
            Ok(())
        })
    })
}

fn host_func_gc_params_and_results(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (import "" "typed" (func $typed (param externref anyref) (result externref)))
                    (import "" "untyped" (func $untyped (param externref anyref) (result externref)))
                    (func (export "run") (param externref) (result externref)
                        (call $typed (local.get 0) (struct.new $s (i32.const 1)))
                        (call $untyped (struct.new $s (i32.const 2)))
                    )
                )
            "#,
        )?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let typed = Func::try_wrap(
                &mut store,
                |_: wasmtime::Caller<'_, ()>,
                 e: Option<Rooted<ExternRef>>,
                 _a: Option<Rooted<AnyRef>>|
                 -> Option<Rooted<ExternRef>> { e },
            )?;
            let ty = wasmtime::FuncType::try_new(
                engine,
                [ValType::EXTERNREF, ValType::ANYREF],
                [ValType::EXTERNREF],
            )?;
            let untyped = Func::try_new(&mut store, ty, |_caller, params, results| {
                results[0] = params[0];
                Ok(())
            })?;
            let instance = Instance::new(&mut store, &module, &[typed.into(), untyped.into()])?;
            let run = instance
                .get_typed_func::<Option<Rooted<ExternRef>>, Option<Rooted<ExternRef>>>(
                    &mut store, "run",
                )?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let _r = run.call(&mut store, Some(e))?;
            Ok(())
        })
    })
}

// ---------------------------------------------------------------------------
// Wasm code that allocates and drops GC objects.

const GUEST_GC_WAT: &str = r#"
    (module
        (type $s (struct (field (mut i32)) (field (mut anyref))))
        (type $a (array (mut anyref)))
        (type $b (array (mut i8)))
        (type $f (array (mut funcref)))
        (data $d "hello, world")
        (elem $e func $nop $nop)
        (table $t 2 anyref)
        (global $g (mut anyref) (ref.null any))
        (func $nop)

        ;; Allocate a linked list of structs; drop old ones by overwriting a
        ;; table slot and a global, which runs DRC barriers.
        (func (export "structs") (param $n i32)
            (local $head anyref)
            (loop $l
                (local.set $head (struct.new $s (local.get $n) (local.get $head)))
                (table.set $t (i32.const 0) (local.get $head))
                (global.set $g (struct.new $s (local.get $n) (ref.null any)))
                (local.set $n (i32.sub (local.get $n) (i32.const 1)))
                (br_if $l (local.get $n)))
            (table.set $t (i32.const 0) (ref.null any))
            (global.set $g (ref.null any))
        )

        (func (export "arrays") (param $n i32)
            (local $a (ref null $a))
            (local $b (ref null $b))
            (local.set $a (array.new $a (ref.i31 (i32.const 1)) (local.get $n)))
            (array.set $a (local.get $a) (i32.const 0) (array.new_default $b (i32.const 8)))
            (array.fill $a (local.get $a) (i32.const 1) (ref.i31 (i32.const 3)) (i32.const 1))
            (array.copy $a $a (local.get $a) (i32.const 1) (local.get $a) (i32.const 0) (i32.const 1))
            (local.set $b (array.new_data $b $d (i32.const 0) (i32.const 5)))
            (array.init_data $b $d (local.get $b) (i32.const 0) (i32.const 1) (i32.const 4))
            (table.set $t (i32.const 1) (local.get $a))
            (drop (array.new_elem $f $e (i32.const 0) (i32.const 2)))
            (table.set $t (i32.const 1) (ref.null any))
        )

        (func (export "casts") (param anyref) (result i32)
            (if (ref.test (ref $s) (local.get 0))
                (then (return (struct.get $s 0 (ref.cast (ref $s) (local.get 0))))))
            (block $not_i31 (result anyref)
                (br_on_cast_fail $not_i31 anyref (ref i31) (local.get 0))
                (return (i31.get_s)))
            drop
            i32.const -1
        )

        (func (export "make") (param i32) (result anyref)
            (struct.new $s (local.get 0) (ref.null any))
        )

        (func (export "extern") (param externref) (result externref)
            (extern.convert_any (any.convert_extern (local.get 0)))
        )
    )
"#;

fn guest_struct_alloc_and_drop(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(engine, GUEST_GC_WAT)?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let f = instance.get_typed_func::<i32, ()>(&mut store, "structs")?;
            f.call(&mut store, 8)?;
            store.gc(None)?;
            f.call(&mut store, 8)?;
            Ok(())
        })
    })
}

fn guest_arrays(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(engine, GUEST_GC_WAT)?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let f = instance.get_typed_func::<i32, ()>(&mut store, "arrays")?;
            f.call(&mut store, 4)?;
            store.gc(None)?;
            Ok(())
        })
    })
}

fn guest_casts(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(engine, GUEST_GC_WAT)?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let make =
                instance.get_typed_func::<i32, Option<Rooted<AnyRef>>>(&mut store, "make")?;
            let casts =
                instance.get_typed_func::<Option<Rooted<AnyRef>>, i32>(&mut store, "casts")?;
            let s = make.call(&mut store, 5)?;
            assert_eq!(casts.call(&mut store, s)?, 5);
            let i = AnyRef::from_i31(&store, I31::wrapping_u32(6)).to_rooted(&mut store)?;
            assert_eq!(casts.call(&mut store, Some(i))?, 6);
            assert_eq!(casts.call(&mut store, None)?, -1);
            let ext = instance
                .get_typed_func::<Option<Rooted<ExternRef>>, Option<Rooted<ExternRef>>>(
                    &mut store, "extern",
                )?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let _ = ext.call(&mut store, Some(e))?;
            Ok(())
        })
    })
}

fn guest_alloc_triggers_gc(collector: Collector) -> Result<()> {
    with_collector(collector, |collector, engine| {
        if collector == Collector::Null {
            // The null collector never collects, so this would just trap.
            return Ok(());
        }
        let module = Module::new(engine, GUEST_GC_WAT)?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let f = instance.get_typed_func::<i32, ()>(&mut store, "structs")?;
            // Enough to fill the initial GC heap a few times over.
            f.call(&mut store, 10_000)?;
            Ok(())
        })
    })
}

fn store_reuse_after_gc_oom(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(engine, GUEST_GC_WAT)?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test_with_reuse(
            || {
                let mut store = Store::try_new(engine, ())?;
                let instance = instance_pre.instantiate(&mut store)?;
                Ok((store, instance))
            },
            |(store, instance)| {
                let structs = instance.get_typed_func::<i32, ()>(&mut *store, "structs")?;
                structs.call(&mut *store, 8)?;
                let arrays = instance.get_typed_func::<i32, ()>(&mut *store, "arrays")?;
                arrays.call(&mut *store, 4)?;
                let e = ExternRef::new(&mut *store, 1_u32)?;
                let _ = e.to_owned_rooted(&mut *store)?;
                store.gc(None)?;
                Ok(())
            },
            |(mut store, instance)| {
                store.gc(None)?;
                let structs = instance.get_typed_func::<i32, ()>(&mut store, "structs")?;
                structs.call(&mut store, 8)?;
                let arrays = instance.get_typed_func::<i32, ()>(&mut store, "arrays")?;
                arrays.call(&mut store, 4)?;
                store.gc(None)?;
                Ok(())
            },
        )
    })
}

// ---------------------------------------------------------------------------
// `funcref`s in GC objects, which are interned in a side table.

fn guest_funcref_fields(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $f (func))
                    (type $s (struct (field (mut funcref)) (field (mut anyref)) (field (ref null $f))))
                    (type $a (array (mut funcref)))
                    (elem $e func $f1 $f2)
                    (elem declare func $f1 $f2)
                    (func $f1)
                    (func $f2)
                    (func (export "run") (result i32)
                        (local $s (ref null $s))
                        (local $a (ref null $a))
                        (local.set $s (struct.new $s (ref.func $f1)
                                                     (struct.new_default $s)
                                                     (ref.func $f2)))
                        (struct.set $s 0 (local.get $s) (ref.func $f2))
                        (local.set $a (array.new_fixed $a 2 (ref.func $f1) (ref.func $f2)))
                        (local.set $a (array.new $a (ref.func $f2) (i32.const 3)))
                        (local.set $a (array.new_elem $a $e (i32.const 0) (i32.const 2)))
                        (array.set $a (local.get $a) (i32.const 0) (ref.null func))
                        (ref.is_null (struct.get $s 0 (local.get $s)))
                    )
                )
            "#,
        )?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
            assert_eq!(run.call(&mut store, ())?, 0);
            store.gc(None)?;
            Ok(())
        })
    })
}

fn host_funcref_fields(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let ty = StructType::new(
            engine,
            [
                FieldType::new(Mutability::Var, StorageType::ValType(ValType::EXTERNREF)),
                FieldType::new(Mutability::Var, StorageType::ValType(ValType::FUNCREF)),
            ],
        )?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let pre = StructRefPre::new(&mut store, ty.clone())?;
            let f = Func::try_wrap(&mut store, || {})?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let s = StructRef::new(
                &mut store,
                &pre,
                &[Val::ExternRef(Some(e.into())), Val::FuncRef(Some(f))],
            )?;
            let g = Func::try_wrap(&mut store, |x: i32| x)?;
            s.set_field(&mut store, 1, Val::FuncRef(Some(g)))?;
            let _ = s.field(&mut store, 1)?;
            store.gc(None)?;
            Ok(())
        })
    })
}

fn field_and_element_iterators(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let sty = struct_ty(engine)?;
        let aty = array_ty(engine)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let spre = StructRefPre::new(&mut store, sty.clone())?;
            let apre = ArrayRefPre::new(&mut store, aty.clone())?;
            let e = ExternRef::new(&mut store, 1_u32)?;
            let i = AnyRef::from_i31(&store, I31::wrapping_u32(2));
            let s = StructRef::new(
                &mut store,
                &spre,
                &[
                    Val::I32(1),
                    Val::AnyRef(Some(i.into())),
                    Val::ExternRef(Some(e.into())),
                ],
            )?;
            assert_eq!(s.fields(&mut store)?.count(), 3);
            let a = ArrayRef::new(
                &mut store,
                &apre,
                &Val::AnyRef(Some(s.to_anyref().into())),
                3,
            )?;
            assert_eq!(a.elems(&mut store)?.count(), 3);
            let ua = a.to_unrooted(&store)?;
            assert_eq!(ua.len(&store)?, 3);
            let _ = ua.get(&store, 0)?;
            let us = s.to_unrooted(&store)?;
            assert_eq!(us.fields(&store)?.count(), 3);
            let _ = us.field(&store, 1)?;
            Ok(())
        })
    })
}

fn guest_array_init_elem(collector: Collector) -> Result<()> {
    with_collector(collector, |_, engine| {
        let module = Module::new(
            engine,
            r#"
                (module
                    (type $s (struct (field i32)))
                    (type $a (array (mut (ref null $s))))
                    (elem $e (ref null $s)
                        (item (struct.new $s (i32.const 1)))
                        (item (ref.null $s))
                        (item (struct.new $s (i32.const 2))))
                    (func (export "run") (result i32)
                        (local $a (ref $a))
                        (local.set $a (array.new_default $a (i32.const 3)))
                        (array.init_elem $a $e (local.get $a) (i32.const 0) (i32.const 0) (i32.const 3))
                        (struct.get $s 0 (array.get $a (local.get $a) (i32.const 2)))
                    )
                )
            "#,
        )?;
        let linker = Linker::<()>::new(engine);
        let instance_pre = linker.instantiate_pre(&module)?;
        OomTest::new().allow_alloc_after_oom(true).test(|| {
            let mut store = Store::try_new(engine, ())?;
            let instance = instance_pre.instantiate(&mut store)?;
            let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
            assert_eq!(run.call(&mut store, ())?, 2);
            store.gc(None)?;
            Ok(())
        })
    })
}
