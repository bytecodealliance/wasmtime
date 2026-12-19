use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use target_lexicon::Triple;
use wasmtime::error::Context as _;
use wasmtime::*;
use wasmtime_environ::TripleExt;
use wasmtime_test_macros::wasmtime_test;

#[test]
fn checks_incompatible_target() -> Result<()> {
    // For platforms that Cranelift supports make sure a mismatch generates an
    // error
    if cfg!(target_arch = "x86_64")
        || cfg!(target_arch = "aarch64")
        || cfg!(target_arch = "s390x")
        || cfg!(target_arch = "riscv64")
    {
        let mut target = target_lexicon::Triple::host();
        target.operating_system = target_lexicon::OperatingSystem::Unknown;
        assert_invalid_target(&target.to_string())?;
    }

    // Otherwise make sure that the wrong pulley target is rejected on all
    // platforms.
    let wrong_pulley = if cfg!(target_pointer_width = "32") {
        "pulley64"
    } else {
        "pulley32"
    };
    assert_invalid_target(wrong_pulley)?;

    return Ok(());

    fn assert_invalid_target(target: &str) -> Result<()> {
        // A riscv64 target without `has_v` rejects SIMD, which would fail
        // engine creation before the mismatch is reported.
        let mut config = Config::new();
        config
            .target(target)?
            .wasm_simd(false)
            .wasm_relaxed_simd(false);
        match Module::new(&Engine::new(&config)?, "(module)") {
            Ok(_) => unreachable!(),
            Err(e) => assert!(
                format!("{e:?}").contains("configuration does not match the host"),
                "bad error: {e:?}"
            ),
        }

        Ok(())
    }
}

#[test]
fn caches_across_engines() {
    let c = Config::new();

    let bytes = Module::new(&Engine::new(&c).unwrap(), "(module)")
        .unwrap()
        .serialize()
        .unwrap();

    unsafe {
        let res = Module::deserialize(&Engine::default(), &bytes);
        assert!(res.is_ok());

        // differ in runtime settings
        let res = Module::deserialize(
            &Engine::new(Config::new().memory_reservation(0)).unwrap(),
            &bytes,
        );
        assert!(res.is_err());

        // differ in wasm features enabled (which can affect
        // runtime/compilation settings)
        let res = Module::deserialize(
            &Engine::new(Config::new().wasm_relaxed_simd(false)).unwrap(),
            &bytes,
        );
        assert!(res.is_err());
    }
}

#[test]
#[cfg_attr(miri, ignore)]
fn aot_compiles() -> Result<()> {
    let engine = Engine::default();
    let bytes = engine.precompile_module(
        "(module (func (export \"f\") (param i32) (result i32) local.get 0))".as_bytes(),
    )?;

    let module = unsafe { Module::deserialize(&engine, &bytes)? };

    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;

    let f = instance.get_typed_func::<i32, i32>(&mut store, "f")?;
    assert_eq!(f.call(&mut store, 101)?, 101);

    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn artifact_loads_module_for_execution() -> Result<()> {
    let engine = Engine::default();
    let bytes =
        engine.precompile_module(b"(module (func (export \"run\") (result i32) i32.const 42))")?;
    let artifact = CodeArtifact::deserialize(&engine, &bytes)?;
    // SAFETY: Wasmtime produced these bytes immediately above.
    let module = unsafe { Module::from_artifact(artifact)? };
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;
    let run = instance.get_typed_func::<(), i32>(&mut store, "run")?;
    assert_eq!(run.call(&mut store, ())?, 42);
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
#[cfg(feature = "component-model")]
fn artifact_loads_component_for_instantiation() -> Result<()> {
    use wasmtime::component::{Component, Linker};

    let engine = Engine::default();
    let bytes = engine.precompile_component(b"(component)")?;
    let artifact = CodeArtifact::deserialize(&engine, &bytes)?;
    // SAFETY: Wasmtime produced these bytes immediately above.
    assert!(unsafe { Module::from_artifact(artifact) }.is_err());
    let artifact = CodeArtifact::deserialize(&engine, &bytes)?;
    // SAFETY: Wasmtime produced these bytes immediately above.
    let component = unsafe { Component::from_artifact(artifact)? };
    let mut store = Store::new(&engine, ());
    Linker::new(&engine).instantiate(&mut store, &component)?;
    Ok(())
}

#[test]
#[cfg(target_arch = "x86_64")]
#[cfg_attr(miri, ignore)]
fn artifact_inspects_foreign_code_but_cannot_execute_it() -> Result<()> {
    let target = if cfg!(target_os = "windows") {
        "x86_64-unknown-linux-gnu"
    } else {
        "x86_64-pc-windows-msvc"
    };
    let engine = Engine::new(Config::new().target(target)?)?;
    let bytes = engine
        .precompile_module(b"(module (func $test (export \"run\") (result i32) i32.const 42))")?;
    let artifact = CodeArtifact::deserialize(&engine, &bytes)?;
    let functions: Vec<_> = artifact.functions().collect();
    assert_eq!(functions.len(), 1);
    let function = &functions[0];
    assert_eq!(function.name.as_deref(), Some("test"));
    assert!(!artifact.text()[function.offset..][..function.len].is_empty());
    // SAFETY: Wasmtime produced these bytes immediately above.
    let err = unsafe { Module::from_artifact(artifact) }.unwrap_err();
    assert!(format!("{err:#}").contains("does not match the host"));

    let host = Engine::default();
    let artifact = CodeArtifact::deserialize(&host, &bytes)?;
    // SAFETY: Wasmtime produced these bytes immediately above.
    let err = unsafe { Module::from_artifact(artifact) }.unwrap_err();
    assert!(format!("{err:#}").contains("compiled for operating system"));
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn artifact_rejects_malformed_function_names() -> Result<()> {
    use object::{Endianness, Object, ObjectSection, read::elf::ElfFile64};

    let engine = Engine::default();
    let mut bytes = engine.precompile_module(b"(module (func $test (export \"run\")))")?;
    let elf = ElfFile64::<Endianness>::parse(bytes.as_slice()).unwrap();
    let (offset, len) = elf
        .section_by_name(wasmtime_environ::obj::ELF_NAME_DATA)
        .unwrap()
        .file_range()
        .unwrap();
    assert!(len > 0);
    bytes[offset as usize] = 0xff;
    let err = CodeArtifact::deserialize(&engine, &bytes).err().unwrap();
    assert!(format!("{err:#}").contains("invalid compiled function metadata"));
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn memory_copy_without_riscv_v() -> Result<()> {
    let mut config = Config::new();
    config
        .strategy(Strategy::Cranelift)
        .target("riscv64")?
        .wasm_simd(false)
        .wasm_relaxed_simd(false);
    unsafe {
        config.cranelift_flag_set("has_v", "false");
    }
    let engine = Engine::new(&config)?;

    // Inline copies must not require vector instructions when SIMD is unavailable.
    engine.precompile_module(
        br#"
            (module
                (memory 1)
                (func (export "copy") (param i32 i32)
                    (memory.copy (local.get 0) (local.get 1) (i32.const 16)))
            )
        "#,
    )?;

    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn simd_without_riscv_v() -> Result<()> {
    let wat = br#"
        (module
            (func (export "add") (param v128 v128) (result v128)
                (i32x4.add (local.get 0) (local.get 1)))
        )
    "#;
    let new_config = |has_v: bool| -> Result<Config> {
        let mut config = Config::new();
        config.strategy(Strategy::Cranelift).target("riscv64")?;
        unsafe {
            config.cranelift_flag_set("has_v", if has_v { "true" } else { "false" });
        }
        Ok(config)
    };

    // SIMD is enabled by default, so without vector support creating an
    // engine is an error instead of a panic in the backend later on.
    let err = Engine::new(&new_config(false)?).unwrap_err();
    assert!(
        format!("{err:?}").contains("wasm_simd feature is not supported"),
        "bad error: {err:?}"
    );

    // Disabling only relaxed SIMD leaves SIMD enabled.
    let mut config = new_config(false)?;
    config.wasm_relaxed_simd(false);
    let err = Engine::new(&config).unwrap_err();
    assert!(
        format!("{err:?}").contains("wasm_simd feature is not supported"),
        "bad error: {err:?}"
    );

    // Disabling both works, and modules using SIMD then fail validation.
    let mut config = new_config(false)?;
    config.wasm_simd(false).wasm_relaxed_simd(false);
    let engine = Engine::new(&config)?;
    let err = engine.precompile_module(wat).unwrap_err();
    assert!(
        format!("{err:?}").contains("SIMD support is not enabled"),
        "bad error: {err:?}"
    );

    // With vector support the default configuration compiles SIMD.
    let engine = Engine::new(&new_config(true)?)?;
    engine.precompile_module(wat)?;

    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn serialize_deterministic() {
    let engine = Engine::default();

    let assert_deterministic = |wasm: &str| {
        let p1 = engine.precompile_module(wasm.as_bytes()).unwrap();
        let p2 = engine.precompile_module(wasm.as_bytes()).unwrap();
        if p1 != p2 {
            panic!("precompile_module not deterministic for:\n{wasm}");
        }

        let module1 = Module::new(&engine, wasm).unwrap();
        let a1 = module1.serialize().unwrap();
        let a2 = module1.serialize().unwrap();
        if a1 != a2 {
            panic!("Module::serialize not deterministic for:\n{wasm}");
        }

        let module2 = Module::new(&engine, wasm).unwrap();
        let b1 = module2.serialize().unwrap();
        let b2 = module2.serialize().unwrap();
        if b1 != b2 {
            panic!("Module::serialize not deterministic for:\n{wasm}");
        }

        if a1 != b2 {
            panic!("not matching across modules:\n{wasm}");
        }
        if b1 != p2 {
            panic!("not matching across engine/module:\n{wasm}");
        }
    };

    assert_deterministic("(module)");
    assert_deterministic("(module (func))");
    assert_deterministic("(module (func nop))");
    assert_deterministic("(module (func) (func (param i32)))");
    assert_deterministic("(module (func (export \"f\")) (func (export \"y\")))");
    assert_deterministic("(module (func $f) (func $g))");
    assert_deterministic("(module (data \"\") (data \"\"))");
    assert_deterministic("(module (elem func) (elem func))");
}

// This test asserts that the optimization to transform separate data segments
// into an initialization image doesn't unnecessarily create a massive module by
// accident with a very large initialization image in it.
#[test]
#[cfg_attr(miri, ignore)]
fn serialize_not_overly_massive() -> Result<()> {
    let mut config = Config::new();
    config.memory_guaranteed_dense_image_size(1 << 20);
    let engine = Engine::new(&config)?;

    let assert_smaller_than_1mb = |module: &str| -> Result<()> {
        println!("{module}");
        let bytes = Module::new(&engine, module)?.serialize()?;
        assert!(bytes.len() < (1 << 20));
        Ok(())
    };

    // Tons of space between data segments should use sparse initialization,
    // along with various permutations of empty and nonempty segments.
    assert_smaller_than_1mb(
        r#"(module
            (memory 20000)
            (data (i32.const 0) "a")
            (data (i32.const 0x200000) "b")
        )"#,
    )?;
    assert_smaller_than_1mb(
        r#"(module
            (memory 20000)
            (data (i32.const 0) "a")
            (data (i32.const 0x200000) "")
        )"#,
    )?;
    assert_smaller_than_1mb(
        r#"(module
            (memory 20000)
            (data (i32.const 0) "")
            (data (i32.const 0x200000) "b")
        )"#,
    )?;
    assert_smaller_than_1mb(
        r#"(module
            (memory 20000)
            (data (i32.const 0) "")
            (data (i32.const 0x200000) "")
        )"#,
    )?;

    // lone data segment
    assert_smaller_than_1mb(
        r#"(module
            (memory 20000)
            (data (i32.const 0x200000) "b")
        )"#,
    )?;

    Ok(())
}

// This test specifically disables SSE4.1 in Cranelift which force wasm
// instructions like `f32.ceil` to go through libcalls instead of using native
// instructions. Note that SIMD is also disabled here because SIMD otherwise
// requires SSE4.1 to be enabled.
//
// This test then also tests that loading modules through various means, e.g.
// through precompiled artifacts, all works.
#[test]
#[cfg_attr(any(not(target_arch = "x86_64"), miri), ignore)]
fn missing_sse_and_floats_still_works() -> Result<()> {
    let mut config = Config::new();
    config.wasm_simd(false).wasm_relaxed_simd(false);
    unsafe {
        config.cranelift_flag_set("has_sse41", "false");
    }
    let engine = Engine::new(&config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
                (func (export "f32.ceil") (param f32) (result f32)
                    local.get 0
                    f32.ceil)
            )
        "#,
    )?;
    let bytes = module.serialize()?;
    let module2 = unsafe { Module::deserialize(&engine, &bytes)? };
    let tmpdir = tempfile::TempDir::new()?;
    let path = tmpdir.path().join("module.cwasm");
    std::fs::write(&path, &bytes)?;
    let module3 = unsafe { Module::deserialize_file(&engine, &path)? };

    for module in [module, module2, module3] {
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[])?;
        let ceil = instance.get_typed_func::<f32, f32>(&mut store, "f32.ceil")?;

        for f in [1.0, 2.3, -1.3] {
            assert_eq!(ceil.call(&mut store, f)?, f.ceil());
        }
    }

    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn large_add_chain_no_stack_overflow() -> Result<()> {
    let mut config = Config::new();
    config.cranelift_opt_level(OptLevel::None);
    let engine = Engine::new(&config)?;
    let mut wat = String::from(
        "
        (module
            (func (result i64)
                (i64.const 1)
        ",
    );
    for _ in 0..20_000 {
        wat.push_str("(i64.add (i64.const 1))\n");
    }

    wat.push_str(")\n)");
    Module::new(&engine, &wat)?;

    Ok(())
}

#[test]
fn compile_a_component() -> Result<()> {
    let engine = Engine::default();
    let err = Module::new(&engine, "(component)").unwrap_err();
    let err = format!("{err:?}");
    assert!(
        err.contains("expected a WebAssembly module but was given a WebAssembly component"),
        "bad error: {err}"
    );
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn tail_call_defaults() -> Result<()> {
    let wasm_with_tail_calls = "(module (func $a return_call $a))";

    // on by default
    Module::new(&Engine::default(), wasm_with_tail_calls)?;

    // on by default for cranelift
    Module::new(
        &Engine::new(Config::new().strategy(Strategy::Cranelift))?,
        wasm_with_tail_calls,
    )?;

    // off by default for Winch for now
    if let Ok(engine) = Engine::new(Config::new().strategy(Strategy::Winch)) {
        assert!(Module::new(&engine, wasm_with_tail_calls,).is_err());
    }
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn cross_engine_module_exports() -> Result<()> {
    let a_engine = Engine::default();
    let b_engine = Engine::default();

    let a_module = Module::new(&a_engine, "(module)")?;
    let b_module = Module::new(
        &b_engine,
        r#"
            (module
                (func (export "x"))
            )
        "#,
    )?;

    let export = b_module.get_export_index("x").unwrap();

    let mut store = Store::new(&a_engine, ());
    let instance = Instance::new(&mut store, &a_module, &[])?;
    assert!(instance.get_module_export(&mut store, &export).is_none());
    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn caller_module_export_without_wasm_caller() -> Result<()> {
    let engine = Engine::default();
    let module = Module::new(
        &engine,
        r#"
            (module
                (import "host" "f" (func $f (result i32)))
                (func (export "call-f") (result i32) (call $f))
                (export "f" (func $f))
                (memory (export "memory") 1)
            )
        "#,
    )?;
    let export = module.get_export_index("memory").unwrap();

    let mut store = Store::new(&engine, ());
    let f = Func::wrap(&mut store, move |mut caller: Caller<'_, ()>| -> i32 {
        match caller.get_module_export(&export) {
            Some(Extern::Memory(_)) => 1,
            Some(_) => unreachable!(),
            None => 0,
        }
    });
    let instance = Instance::new(&mut store, &module, &[f.into()])?;

    let call_f = instance.get_typed_func::<(), i32>(&mut store, "call-f")?;
    assert_eq!(call_f.call(&mut store, ())?, 1);

    assert_eq!(f.typed::<(), i32>(&store)?.call(&mut store, ())?, 0);
    let reexport = instance.get_typed_func::<(), i32>(&mut store, "f")?;
    assert_eq!(reexport.call(&mut store, ())?, 0);
    Ok(())
}

/// Smoke test for registering and unregistering modules (and their rec group
/// entries) concurrently.
#[wasmtime_test(wasm_features(gc, function_references))]
#[cfg_attr(miri, ignore)]
fn concurrent_type_registry_modifications(config: &mut Config) -> Result<()> {
    let _ = env_logger::try_init();

    // The number of seconds to run the smoke test.
    const TEST_DURATION_SECONDS: u64 = 5;

    // The number of worker threads to spawn for this smoke test.
    const NUM_WORKER_THREADS: usize = 32;

    let engine = Engine::new(config)?;

    /// Tests of various kinds of modifications to the type registry.
    enum Test {
        /// Creating a module (from its text format) should register new entries
        /// in the type registry.
        Module(&'static str),
        /// Creating an individual func type registers a singleton entry in the
        /// registry which is managed slightly differently from modules.
        Func(fn(&Engine) -> FuncType),
        /// Create a single struct type like a single function type.
        Struct(fn(&Engine) -> StructType),
        /// Create a single array type like a single function type.
        Array(fn(&Engine) -> ArrayType),
    }
    const TESTS: &'static [Test] = &[
        Test::Func(|engine| FuncType::new(engine, [], [])),
        Test::Func(|engine| FuncType::new(engine, [], [ValType::I32])),
        Test::Func(|engine| FuncType::new(engine, [ValType::I32], [])),
        Test::Struct(|engine| StructType::new(engine, []).unwrap()),
        Test::Array(|engine| {
            ArrayType::new(engine, FieldType::new(Mutability::Const, StorageType::I8)).unwrap()
        }),
        Test::Array(|engine| {
            ArrayType::new(engine, FieldType::new(Mutability::Var, StorageType::I8)).unwrap()
        }),
        Test::Module(
            r#"
                (module
                    ;; A handful of function types.
                    (type (func))
                    (type (func (param i32)))
                    (type (func (result i32)))
                    (type (func (param i32) (result i32)))

                    ;; A handful of recursive types.
                    (rec)
                    (rec (type $s (struct (field (ref null $s)))))
                    (rec (type $a (struct (field (ref null $b))))
                         (type $b (struct (field (ref null $a)))))
                    (rec (type $c (struct (field (ref null $b))
                                          (field (ref null $d))))
                         (type $d (struct (field (ref null $a))
                                          (field (ref null $c)))))

                    ;; Some GC types
                    (type (struct))
                    (type (array i8))
                    (type (array (mut i8)))
                )
            "#,
        ),
        Test::Module(
            r#"
                (module
                    ;; Just the function types.
                    (type (func))
                    (type (func (param i32)))
                    (type (func (result i32)))
                    (type (func (param i32) (result i32)))
                )
            "#,
        ),
        Test::Module(
            r#"
                (module
                    ;; Just the recursive types.
                    (rec)
                    (rec (type $s (struct (field (ref null $s)))))
                    (rec (type $a (struct (field (ref null $b))))
                         (type $b (struct (field (ref null $a)))))
                    (rec (type $c (struct (field (ref null $b))
                                          (field (ref null $d))))
                         (type $d (struct (field (ref null $a))
                                          (field (ref null $c)))))
                )
            "#,
        ),
        Test::Module(
            r#"
                (module
                    ;; One of each kind of type.
                    (type (func (param i32) (result i32)))
                    (rec (type $a (struct (field (ref null $b))))
                         (type $b (struct (field (ref null $a)))))
                )
            "#,
        ),
    ];

    // Spawn the worker threads, each of them just registering and unregistering
    // modules (and their types) constantly for the duration of the smoke test.
    let handles = (0..NUM_WORKER_THREADS)
        .map(|_| {
            let engine = engine.clone();
            std::thread::spawn(move || -> Result<()> {
                let mut tests = TESTS.iter().cycle();
                let start = std::time::Instant::now();
                while start.elapsed().as_secs() < TEST_DURATION_SECONDS {
                    match tests.next() {
                        Some(Test::Module(wat)) => {
                            let _ = Module::new(&engine, wat)?;
                        }
                        Some(Test::Func(ctor)) => {
                            let _ = ctor(&engine);
                        }
                        Some(Test::Struct(ctor)) => {
                            let _ = ctor(&engine);
                        }
                        Some(Test::Array(ctor)) => {
                            let _ = ctor(&engine);
                        }
                        None => unreachable!(),
                    }
                }

                Ok(())
            })
        })
        .collect::<Vec<_>>();

    // Join all of the thread handles.
    for handle in handles {
        handle
            .join()
            .expect("should join thread handle")
            .context("error during thread execution")?;
    }

    Ok(())
}

#[wasmtime_test(wasm_features(function_references))]
#[cfg_attr(miri, ignore)]
fn concurrent_type_modifications_and_checks(config: &mut Config) -> Result<()> {
    const THREADS_CHECKING: usize = 4;

    let _ = env_logger::try_init();

    let engine = Engine::new(&config)?;

    let mut threads = Vec::new();
    let keep_going = Arc::new(AtomicBool::new(true));

    // Spawn a number of threads that are all working with a module and testing
    // various properties about type-checks in the module.
    for _ in 0..THREADS_CHECKING {
        threads.push(std::thread::spawn({
            let engine = engine.clone();
            let keep_going = keep_going.clone();
            move || -> Result<()> {
                while keep_going.load(Relaxed) {
                    let module = Module::new(
                        &engine,
                        r#"
                            (module
                                (func (export "f") (param funcref)
                                    i32.const 0
                                    local.get 0
                                    table.set
                                    i32.const 0
                                    call_indirect (result f64)
                                    drop
                                )

                                (table 1 funcref)
                            )
                        "#,
                    )?;
                    let ty = FuncType::new(&engine, [], [ValType::I32]);
                    let mut store = Store::new(&engine, ());
                    let func = Func::new(&mut store, ty, |_, _, results| {
                        results[0] = Val::I32(0);
                        Ok(())
                    });

                    let instance = Instance::new(&mut store, &module, &[])?;
                    assert!(instance.get_typed_func::<(), i32>(&mut store, "f").is_err());
                    assert!(instance.get_typed_func::<(), f64>(&mut store, "f").is_err());
                    let f = instance.get_typed_func::<Func, ()>(&mut store, "f")?;
                    let err = f.call(&mut store, func).unwrap_err();
                    assert_eq!(err.downcast::<Trap>()?, Trap::BadSignature);
                }
                Ok(())
            }
        }));
    }

    // Spawn threads in the background creating/destroying `FuncType`s related
    // to the module above.
    threads.push(std::thread::spawn({
        let engine = engine.clone();
        let keep_going = keep_going.clone();
        move || -> Result<()> {
            while keep_going.load(Relaxed) {
                FuncType::new(&engine, [], [ValType::F64]);
            }
            Ok(())
        }
    }));
    threads.push(std::thread::spawn({
        let engine = engine.clone();
        let keep_going = keep_going.clone();
        move || -> Result<()> {
            while keep_going.load(Relaxed) {
                FuncType::new(&engine, [], [ValType::I32]);
            }
            Ok(())
        }
    }));

    std::thread::sleep(std::time::Duration::new(2, 0));
    keep_going.store(false, Relaxed);

    for thread in threads {
        thread.join().unwrap()?;
    }

    Ok(())
}

#[test]
#[cfg_attr(miri, ignore)]
fn validate_deterministic() {
    let mut faulty_wat = "(module ".to_string();
    for i in 0..100 {
        faulty_wat.push_str(&format!(
            "(func (export \"foo_{i}\") (result i64) (i64.add (i32.const 0) (i64.const 1)))"
        ));
    }
    faulty_wat.push_str(")");
    let binary = wat::parse_str(faulty_wat).unwrap();

    let engine_parallel = Engine::new(&Config::new().parallel_compilation(true)).unwrap();
    let result_parallel = Module::validate(&engine_parallel, &binary)
        .unwrap_err()
        .to_string();

    let engine_sequential = Engine::new(&Config::new().parallel_compilation(false)).unwrap();
    let result_sequential = Module::validate(&engine_sequential, &binary)
        .unwrap_err()
        .to_string();
    assert_eq!(result_parallel, result_sequential);
}

#[test]
#[cfg_attr(miri, ignore)]
fn deserialize_raw_avoids_copy() {
    // target pulley; executing code directly requires virtual memory
    let mut config = Config::new();
    let target = format!("{}", Triple::pulley_host());
    config.target(&target).unwrap();
    let engine = Engine::new(&config).unwrap();
    let wat = String::from(
        r#"
        (module
            (func (export "add") (param $lhs i32) (param $rhs i32) (result i32)
                (i32.add (local.get $lhs) (local.get $rhs))
            )
        )
        "#,
    );
    let module = Module::new(&engine, &wat).unwrap();
    let mut serialized = module.serialize().expect("Serialize failed");
    let serialized_ptr = std::ptr::slice_from_raw_parts(serialized.as_mut_ptr(), serialized.len());
    let module_memory = std::ptr::NonNull::new(serialized_ptr.cast_mut()).unwrap();
    let deserialized_module =
        unsafe { Module::deserialize_raw(&engine, module_memory).expect("Deserialize Failed") };

    // assert that addresses haven't changed, no full copy
    // TODO: haven't been able to find a pub way of doing this

    // basic verification that the loaded module works
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &deserialized_module, &[]).unwrap();
    let f = instance
        .get_typed_func::<(i32, i32), i32>(&mut store, "add")
        .unwrap();
    assert_eq!(f.call(&mut store, (26, 50)).unwrap(), 76);
}

#[test]
#[cfg_attr(miri, ignore)]
fn deserialize_raw_fails_for_native() {
    // target pulley
    let engine = Engine::default();
    let wat = String::from(
        r#"
        (module
            (func (export "add") (param $lhs i32) (param $rhs i32) (result i32)
                (i32.add (local.get $lhs) (local.get $rhs))
            )
        )
        "#,
    );
    let module = Module::new(&engine, &wat).unwrap();
    let mut serialized = module.serialize().expect("Serialize failed");
    let serialized_ptr = std::ptr::slice_from_raw_parts(serialized.as_mut_ptr(), serialized.len());
    let module_memory = std::ptr::NonNull::new(serialized_ptr.cast_mut()).unwrap();
    let deserialize_res = unsafe { Module::deserialize_raw(&engine, module_memory) };

    if engine.is_pulley() {
        let _mod = deserialize_res.expect("Module should deserialize fine for pulley");
    } else {
        let err = deserialize_res.expect_err("Deserialization should fail for host target");
        assert_eq!(
            format!("{err}"),
            "this target requires virtual memory to be enabled"
        );
    }
}

/// `use_bti` and `use_csdb` only add instructions that every aarch64 CPU can
/// run, as a `NOP` if nothing else, so enabling either must leave modules
/// compilable and runnable on the host that compiled them.
#[test]
#[cfg_attr(miri, ignore)]
#[cfg(target_arch = "aarch64")]
fn aarch64_flags_without_host_detection_run_natively() -> Result<()> {
    // `call_indirect` goes through a Spectre-guarded table access and
    // `br_table` through a jump table, the two places `use_csdb` adds `csdb`.
    let wat = r#"
        (module
            (table 1 funcref)
            (elem (i32.const 0) $two)
            (type $t (func (result i32)))
            (func $two (type $t) (i32.const 2))
            (func (export "run") (param i32) (result i32)
                (block $default
                    (block $zero
                        (br_table $zero $default (local.get 0)))
                    (return (call_indirect (type $t) (i32.const 0))))
                (i32.const 3))
        )
    "#;
    for flag in ["use_bti", "use_csdb"] {
        let mut config = Config::new();
        unsafe {
            config.cranelift_flag_enable(flag);
        }
        let engine = Engine::new(&config)?;
        let module = Module::new(&engine, wat).with_context(|| format!("compiling with {flag}"))?;
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[])?;
        let run = instance.get_typed_func::<i32, i32>(&mut store, "run")?;
        assert_eq!(run.call(&mut store, 0)?, 2, "{flag}");
        assert_eq!(run.call(&mut store, 1)?, 3, "{flag}");

        let serialized = module.serialize()?;
        unsafe { Module::deserialize(&engine, &serialized) }
            .with_context(|| format!("loading a module serialized with {flag}"))?;
    }
    Ok(())
}
