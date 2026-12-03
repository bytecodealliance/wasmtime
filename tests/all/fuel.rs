use wasmtime::*;
use wasmtime_test_macros::wasmtime_test;

#[wasmtime_test]
fn manual_fuel(config: &mut Config) -> Result<()> {
    config.consume_fuel(true);
    let engine = Engine::new(&config)?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(10_000).unwrap();
    assert_eq!(store.get_fuel().ok(), Some(10_000));
    assert_eq!(store.set_fuel(1).ok(), Some(()));
    assert_eq!(store.get_fuel().ok(), Some(1));
    Ok(())
}

#[wasmtime_test]
fn manual_edge_cases(config: &mut Config) -> Result<()> {
    config.consume_fuel(true);
    let engine = Engine::new(&config)?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(u64::MAX).unwrap();
    assert_eq!(store.get_fuel().unwrap(), u64::MAX);
    Ok(())
}

#[wasmtime_test]
#[cfg_attr(miri, ignore)]
fn custom_operator_cost(config: &mut Config) -> Result<()> {
    config.consume_fuel(true);
    let op_cost = OperatorCost {
        I32Const: 12,
        I32Add: 23,
        I64Const: 64,
        I64Add: 128,
        Drop: 5,
        ..Default::default()
    };
    config.operator_cost(op_cost.clone());
    let engine = Engine::new(config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
              (func (export "main")
                ;; i32: 1 + 2
                (drop (i32.add (i32.const 1) (i32.const 2)))

                ;; i64: 3 + 4
                (drop (i64.add (i64.const 3) (i64.const 4)))
              )
            )
        "#,
    )?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(10_000)?;

    let instance = Instance::new(&mut store, &module, &[])?;
    let main = instance.get_typed_func::<(), ()>(&mut store, "main")?;

    let initial_fuel = store.get_fuel()?;
    main.call(&mut store, ())?;
    let cost_of_execution = u64::from(op_cost.I32Add)
        + u64::from(op_cost.I64Add)
        + u64::from(op_cost.I32Const) * 2
        + u64::from(op_cost.I64Const) * 2
        + u64::from(op_cost.Drop) * 2
        + 1;
    assert_eq!(store.get_fuel()?, initial_fuel - cost_of_execution);

    Ok(())
}

#[wasmtime_test(wasm_features(tail_call))]
#[cfg_attr(miri, ignore)]
fn unreachable_control_operator_cost(config: &mut Config) -> Result<()> {
    // Use nonzero costs so charging unreachable control operators is observable.
    config.consume_fuel(true).operator_cost(OperatorCost {
        Block: 1,
        Loop: 1,
        If: 1,
        Else: 1,
        End: 1,
        ..Default::default()
    });
    let engine = Engine::new(config)?;
    for terminator in [
        "return",
        "unreachable",
        "return_call $leaf",
        "i32.const 0 return_call_indirect (type $t)",
        "br $exit",
    ] {
        let body = |dead: &str| {
            format!(
                r#"(param i32)
                    block $exit
                        local.get 0
                        if
                            {terminator}
                            {dead}
                        else
                            i32.const 3 drop
                        end
                        i32.const 5 drop
                    end
                    i32.const 7 drop"#
            )
        };
        let module = Module::new(
            &engine,
            format!(
                r#"(module
                    (type $t (func))
                    (func $leaf (type $t))
                    (table funcref (elem $leaf))
                    (func (export "with_dead") {})
                    (func (export "without_dead") {}))"#,
                body("block loop end i32.const 0 if else end end"),
                body(""),
            ),
        )?;
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[])?;
        // Exercise both the terminating path and the reachable else/end joins.
        for condition in [0, 1] {
            let mut consumed = Vec::new();
            for export in ["with_dead", "without_dead"] {
                store.set_fuel(1_000)?;
                let run = instance.get_typed_func::<i32, ()>(&mut store, export)?;
                let result = run.call(&mut store, condition);
                if terminator == "unreachable" && condition == 1 {
                    assert_eq!(
                        result.unwrap_err().downcast::<Trap>()?,
                        Trap::UnreachableCodeReached
                    );
                } else {
                    result?;
                }
                consumed.push(1_000 - store.get_fuel()?);
            }
            assert_eq!(consumed[0], consumed[1], "{terminator}, {condition}");
        }
    }
    Ok(())
}

#[wasmtime_test(wasm_features(bulk_memory, reference_types, gc, function_references))]
#[cfg_attr(miri, ignore)]
fn custom_variable_operator_cost(config: &mut Config) -> Result<()> {
    config.consume_fuel(true);

    let mut op_cost = OperatorCost {
        I32Const: 0,
        I64Const: 0,
        RefNull: 0,
        LocalGet: 0,
        LocalSet: 0,
        MemoryCopy: 59,
        MemoryFill: 0,
        MemoryInit: 0,
        MemoryGrow: 61,
        TableCopy: 0,
        TableFill: 67,
        TableInit: 0,
        TableGrow: 0,
        ArrayCopy: 73,
        ArrayFill: 0,
        ArrayNewData: 71,
        ArrayInitData: 0,
        ArrayNewElem: 0,
        ArrayInitElem: 0,
        ArrayNewDefault: 0,
        ArrayNew: 0,
        ..Default::default()
    };
    op_cost.variable = VariableOperatorCost {
        memory_copy_per_byte: 2,
        memory_fill_per_byte: 3,
        memory_init_per_byte: 5,
        memory_grow_per_page: 7,
        table_copy_per_element: 11,
        table_fill_per_element: 13,
        table_init_per_element: 17,
        table_grow_per_element: 19,
        array_copy_per_element: 23,
        array_fill_per_element: 29,
        array_new_data_per_element: 31,
        array_init_data_per_element: 37,
        array_new_elem_per_element: 41,
        array_init_elem_per_element: 43,
        array_new_default_per_element: 47,
        array_new_per_element: 53,
    };
    config.operator_cost(op_cost.clone());

    let wasm = wat::parse_str(
        r#"(module
            (type $i64_array (array (mut i64)))
            (type $i32_array (array (mut i32)))
            (type $ref_array (array (mut funcref)))
            (memory 1 6)
            (table 5 10 funcref)
            (data $data "abcdefghijklmnopqrstuvwxyz")
            (func $f)
            (elem $elem func $f $f $f $f $f)

            (func (export "main")
                (local $i64_values (ref null $i64_array))
                (local $i32_values (ref null $i32_array))
                (local $ref_values (ref null $ref_array))

                i32.const 0 i32.const 0 i32.const 5 memory.copy
                i32.const 0 i32.const 0 i32.const 5 memory.fill
                i32.const 0 i32.const 0 i32.const 5 memory.init $data
                i32.const 5 memory.grow drop

                i32.const 0 i32.const 0 i32.const 5 table.copy
                i32.const 0 ref.null func i32.const 5 table.fill
                i32.const 0 i32.const 0 i32.const 5 table.init $elem
                ref.null func i32.const 5 table.grow drop

                i64.const 0 i32.const 5 array.new $i64_array
                local.set $i64_values
                i32.const 5 array.new_default $i64_array drop
                i32.const 0 i32.const 5 array.new_data $i32_array $data
                local.set $i32_values
                i32.const 0 i32.const 5 array.new_elem $ref_array $elem
                local.set $ref_values

                local.get $i64_values i32.const 0
                local.get $i64_values i32.const 0
                i32.const 5 array.copy $i64_array $i64_array
                local.get $i64_values i32.const 0 i64.const 0 i32.const 5
                array.fill $i64_array
                local.get $i32_values i32.const 0 i32.const 0 i32.const 5
                array.init_data $i32_array $data
                local.get $ref_values i32.const 0 i32.const 0 i32.const 5
                array.init_elem $ref_array $elem)
        )"#,
    )?;
    let engine = Engine::new(config)?;
    let module = Module::new(&engine, wasm)?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(10_000)?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let main = instance.get_typed_func::<(), ()>(&mut store, "main")?;
    let initial_fuel = store.get_fuel()?;
    main.call(&mut store, ())?;
    let consumed = initial_fuel - store.get_fuel()?;

    const UNITS: u64 = 5;
    let variable = &op_cost.variable;
    let base_cost = u64::from(op_cost.MemoryCopy)
        + u64::from(op_cost.MemoryGrow)
        + u64::from(op_cost.TableFill)
        + u64::from(op_cost.ArrayCopy)
        + u64::from(op_cost.ArrayNewData);
    let cost_of_execution = base_cost
        + UNITS
            * (u64::from(variable.memory_copy_per_byte)
                + u64::from(variable.memory_fill_per_byte)
                + u64::from(variable.memory_init_per_byte)
                + u64::from(variable.memory_grow_per_page)
                + u64::from(variable.table_copy_per_element)
                + u64::from(variable.table_fill_per_element)
                + u64::from(variable.table_init_per_element)
                + u64::from(variable.table_grow_per_element)
                + u64::from(variable.array_copy_per_element)
                + u64::from(variable.array_fill_per_element)
                + u64::from(variable.array_new_data_per_element)
                + u64::from(variable.array_init_data_per_element)
                + u64::from(variable.array_new_elem_per_element)
                + u64::from(variable.array_init_elem_per_element)
                + u64::from(variable.array_new_default_per_element)
                + u64::from(variable.array_new_per_element))
        + 1;
    assert_eq!(consumed, cost_of_execution);

    Ok(())
}

#[wasmtime_test(wasm_features(bulk_memory), strategies(not(Winch)))]
#[cfg_attr(miri, ignore)]
fn variable_operator_cost_follows_bounds_check(config: &mut Config) -> Result<()> {
    config.consume_fuel(true);
    let op_cost = OperatorCost {
        I32Const: 0,
        MemoryFill: 0,
        variable: VariableOperatorCost {
            memory_fill_per_byte: 7,
            ..Default::default()
        },
        ..Default::default()
    };
    config.operator_cost(op_cost);

    let engine = Engine::new(config)?;
    let module = Module::new(
        &engine,
        r#"(module
            (memory 1)
            (func (export "main")
                ;; out of bounds fill
                i32.const 65535 i32.const 0 i32.const 5 memory.fill)
        )"#,
    )?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(1_000)?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let main = instance.get_typed_func::<(), ()>(&mut store, "main")?;

    let initial_fuel = store.get_fuel()?;
    let error = main.call(&mut store, ()).unwrap_err();
    assert_eq!(error.downcast::<Trap>().unwrap(), Trap::MemoryOutOfBounds);
    // The operation traps during bounds validation, before its five-byte
    // variable charge or the pending function-entry unit is flushed.
    assert_eq!(store.get_fuel()?, initial_fuel);

    Ok(())
}

#[wasmtime_test(wasm_features(extended_const))]
#[cfg_attr(miri, ignore)]
fn const_expr_honors_operator_cost(config: &mut Config) -> Result<()> {
    const WAT: &str = r#"
        (module
          (global $g i32 (i32.add (i32.const 1) (i32.const 2)))
          (export "g" (global $g))
          (func $start)
          (start $start))
    "#;

    fn instantiation_fuel(config: &mut Config, op_cost: OperatorCost) -> Result<u64> {
        config.consume_fuel(true).operator_cost(op_cost);
        let engine = Engine::new(config)?;
        let module = Module::new(&engine, WAT)?;

        let mut store = Store::new(&engine, ());
        store.set_fuel(10_000)?;
        let instance = Instance::new(&mut store, &module, &[])?;

        let g = instance
            .get_global(&mut store, "g")
            .unwrap()
            .get(&mut store);
        assert_eq!(g.i32(), Some(3), "global initializer did not run");

        Ok(10_000 - store.get_fuel()?)
    }

    assert_eq!(instantiation_fuel(config, OperatorCost::default())?, 6);

    let custom = OperatorCost {
        I32Const: 7,
        I32Add: 100,
        ..Default::default()
    };
    assert_eq!(instantiation_fuel(config, custom)?, 117);

    Ok(())
}

#[wasmtime_test]
#[cfg_attr(miri, ignore)]
fn module_start_call_honors_operator_cost(config: &mut Config) -> Result<()> {
    const WAT: &str = r#"
        (module
          (func $start)
          (start $start))
    "#;

    fn instantiation_fuel(config: &mut Config, op_cost: OperatorCost) -> Result<u64> {
        config.consume_fuel(true).operator_cost(op_cost);
        let engine = Engine::new(config)?;
        let module = Module::new(&engine, WAT)?;

        let mut store = Store::new(&engine, ());
        store.set_fuel(10_000)?;
        Instance::new(&mut store, &module, &[])?;

        Ok(10_000 - store.get_fuel()?)
    }

    assert_eq!(instantiation_fuel(config, OperatorCost::default())?, 3);

    let custom = OperatorCost {
        Call: 50,
        ..Default::default()
    };
    assert_eq!(instantiation_fuel(config, custom)?, 52);

    Ok(())
}

#[wasmtime_test(strategies(not(Winch)))]
#[cfg_attr(miri, ignore)]
fn else_and_end_operator_cost_on_taken_paths(config: &mut Config) -> Result<()> {
    config.consume_fuel(true).operator_cost(OperatorCost {
        If: 0,
        Else: 10,
        End: 100,
        Nop: 0,
        Return: 0,
        LocalGet: 0,
        ..Default::default()
    });
    let engine = Engine::new(config)?;
    let module = Module::new(
        &engine,
        r#"
        (module
          (func (export "if_else") (param i32)
            (if (local.get 0)
              (then nop)
              (else nop)))
          (func (export "if_then_returns") (param i32)
            (if (local.get 0)
              (then return)
              (else nop)))
          (func (export "if_else_returns") (param i32)
            (if (local.get 0)
              (then nop)
              (else return)))
        )
        "#,
    )?;

    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;

    let call_and_measure = |store: &mut Store<()>, name: &str, cond: i32| -> Result<u64> {
        store.set_fuel(10_000)?;
        let f = instance.get_typed_func::<i32, ()>(&mut *store, name)?;
        f.call(&mut *store, cond)?;
        Ok(10_000 - store.get_fuel()?)
    };

    // `then` taken: 1 (func entry) + 100 (`if` end) + 100 (`func` end) = 201.
    // `Else` (10) must NOT be charged when the `then` branch is taken.
    assert_eq!(call_and_measure(&mut store, "if_else", 1)?, 201);

    // `else` taken: 1 (func entry) + 10 (`else`) + 100 (`if` end) + 100 (`func` end) = 211.
    assert_eq!(call_and_measure(&mut store, "if_else", 0)?, 211);

    // `then` taken when `then` ends in `return`: only function entry (1) is charged;
    // neither `Else` (10) nor either `End` (100) is reached.
    assert_eq!(call_and_measure(&mut store, "if_then_returns", 1)?, 1);

    // `else` taken when `then` ends in `return`: still charges `Else` (10) + both `End`s (200) + entry (1) = 211.
    assert_eq!(call_and_measure(&mut store, "if_then_returns", 0)?, 211);

    // `then` taken when `else` ends in `return`: still charges both `End`s (200) + entry (1) = 201.
    assert_eq!(call_and_measure(&mut store, "if_else_returns", 1)?, 201);

    // `else` taken when `else` ends in `return`: charges entry (1) + `Else` (10) = 11;
    // neither `End` (100) is reached.
    assert_eq!(call_and_measure(&mut store, "if_else_returns", 0)?, 11);

    Ok(())
}

/// A module whose `run` function keeps 16 `i64`, 16 `v128` and 8 `f64`
/// values live across the header of a loop that runs `n` times, and returns
/// a checksum over all of them.
///
/// The fuel and epoch checks in that loop header call into the host when
/// fuel or the epoch deadline runs out. The values are live across that
/// call, so a call that does not preserve them changes the checksum. Each
/// value depends on the previous iteration, and every lane of every vector
/// feeds the checksum, so a lost or half-restored register shows up.
pub(crate) fn live_values_across_loop_header_wat() -> String {
    const INTS: usize = 16;
    const VECS: usize = 16;
    const FLOATS: usize = 8;

    let mut locals = String::new();
    let mut init = String::new();
    let mut body = String::new();
    let mut sum = String::from("(local.set $sum (i64.const 0))\n");
    for i in 0..INTS {
        locals.push_str(&format!("(local $x{i} i64)\n"));
        init.push_str(&format!(
            "(local.set $x{i} (i64.const {}))\n",
            0x0123_4567_89ab_cdefu64.wrapping_mul(i as u64 + 1) as i64
        ));
        body.push_str(&format!(
            "(local.set $x{i} (i64.add (i64.rotl (local.get $x{i}) (i64.const {})) (i64.xor (local.get $x{j}) (i64.const {}))))\n",
            i + 1,
            i as i64 * 7 + 3,
            j = (i + 1) % INTS,
        ));
        sum.push_str(&format!(
            "(local.set $sum (i64.add (i64.rotl (local.get $sum) (i64.const 5)) (local.get $x{i})))\n"
        ));
    }
    for i in 0..VECS {
        locals.push_str(&format!("(local $v{i} v128)\n"));
        init.push_str(&format!(
            "(local.set $v{i} (v128.const i32x4 {} {} {} {}))\n",
            i * 4 + 1,
            i * 4 + 2,
            i * 4 + 3,
            i * 4 + 4,
        ));
        body.push_str(&format!(
            "(local.set $v{i} (v128.xor (i32x4.add (i32x4.mul (local.get $v{i}) (v128.const i32x4 3 5 7 11)) (local.get $v{j})) (v128.const i32x4 {i} 0x5a5a5a5a {i} 0x3c3c3c3c)))\n",
            j = (i + 1) % VECS,
        ));
        for lane in 0..2 {
            sum.push_str(&format!(
                "(local.set $sum (i64.add (i64.rotl (local.get $sum) (i64.const 5)) (i64x2.extract_lane {lane} (local.get $v{i}))))\n"
            ));
        }
    }
    for i in 0..FLOATS {
        locals.push_str(&format!("(local $f{i} f64)\n"));
        init.push_str(&format!("(local.set $f{i} (f64.const {}.25))\n", i + 1));
        body.push_str(&format!(
            "(local.set $f{i} (f64.add (f64.mul (local.get $f{i}) (f64.const 0.5)) (local.get $f{j})))\n",
            j = (i + 1) % FLOATS,
        ));
        sum.push_str(&format!(
            "(local.set $sum (i64.add (i64.rotl (local.get $sum) (i64.const 5)) (i64.reinterpret_f64 (local.get $f{i}))))\n"
        ));
    }

    format!(
        r#"
        (module
          (func (export "run") (param $n i32) (result i64)
            (local $sum i64)
            {locals}
            {init}
            (loop $l
              {body}
              (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
            {sum}
            (local.get $sum)))
        "#
    )
}

/// Runs `live_values_across_loop_header_wat` without any instrumentation,
/// for the checksum the instrumented runs must reproduce.
pub(crate) fn live_values_across_loop_header_expected(config: &Config, n: i32) -> Result<i64> {
    let mut config = config.clone();
    config.consume_fuel(false);
    config.epoch_interruption(false);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, live_values_across_loop_header_wat())?;
    let mut store = Store::new(&engine, ());
    let instance = Instance::new(&mut store, &module, &[])?;
    let run = instance.get_typed_func::<i32, i64>(&mut store, "run")?;
    run.call(&mut store, n)
}

#[wasmtime_test(wasm_features(simd))]
#[cfg_attr(miri, ignore)]
async fn fuel_yield_preserves_values_live_across_loop_header(config: &mut Config) -> Result<()> {
    const ITERATIONS: i32 = 200;
    let expected = live_values_across_loop_header_expected(config, ITERATIONS)?;

    config.consume_fuel(true);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, live_values_across_loop_header_wat())?;
    let mut store = Store::new(&engine, ());
    store.set_fuel(u64::MAX)?;
    // Fuel for the interval runs out within every iteration, so the loop
    // header's check calls `out_of_gas`, which refuels, yields and returns
    // into the loop with all the live values. The registers are overwritten
    // before every resume.
    store.fuel_async_yield_interval(Some(1))?;
    let instance = Instance::new_async(&mut store, &module, &[]).await?;
    let run = instance.get_typed_func::<i32, i64>(&mut store, "run")?;
    let (result, yields) = clobbering_between_polls(run.call_async(&mut store, ITERATIONS)).await;
    assert_eq!(result?, expected);
    assert!(
        yields >= ITERATIONS as usize,
        "expected a yield per iteration, got {yields}"
    );
    Ok(())
}

/// Overwrites every register the native calling convention lets a callee
/// clobber, including all vector registers in full.
///
/// Host code between a builtin call and the return into Wasm usually leaves
/// most registers alone. Tests that check that Wasm values survive such a call
/// run this on the host side, so a missing save fails reliably instead of
/// depending on what the host happened to do.
#[inline(never)]
pub(crate) fn clobber_caller_saved_registers() {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!(
            "mov rax, -1", "mov rcx, -1", "mov rdx, -1", "mov rsi, -1", "mov rdi, -1",
            "mov r8, -1", "mov r9, -1", "mov r10, -1", "mov r11, -1",
            "pcmpeqd xmm0, xmm0", "pcmpeqd xmm1, xmm1", "pcmpeqd xmm2, xmm2", "pcmpeqd xmm3, xmm3",
            "pcmpeqd xmm4, xmm4", "pcmpeqd xmm5, xmm5", "pcmpeqd xmm6, xmm6", "pcmpeqd xmm7, xmm7",
            "pcmpeqd xmm8, xmm8", "pcmpeqd xmm9, xmm9", "pcmpeqd xmm10, xmm10", "pcmpeqd xmm11, xmm11",
            "pcmpeqd xmm12, xmm12", "pcmpeqd xmm13, xmm13", "pcmpeqd xmm14, xmm14", "pcmpeqd xmm15, xmm15",
            out("rax") _, out("rcx") _, out("rdx") _, out("rsi") _, out("rdi") _,
            out("r8") _, out("r9") _, out("r10") _, out("r11") _,
            out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _,
            out("xmm4") _, out("xmm5") _, out("xmm6") _, out("xmm7") _,
            out("xmm8") _, out("xmm9") _, out("xmm10") _, out("xmm11") _,
            out("xmm12") _, out("xmm13") _, out("xmm14") _, out("xmm15") _,
        );
    }
    // On aarch64 only the low 64 bits of v8-v15 are callee-saved, so all 32
    // vector registers are overwritten; Rust saves and restores the low
    // halves of v8-v15 around this block, which leaves their high halves
    // overwritten.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!(
            "mov x0, #-1", "mov x1, #-1", "mov x2, #-1", "mov x3, #-1", "mov x4, #-1",
            "mov x5, #-1", "mov x6, #-1", "mov x7, #-1", "mov x8, #-1", "mov x9, #-1",
            "mov x10, #-1", "mov x11, #-1", "mov x12, #-1", "mov x13, #-1", "mov x14, #-1",
            "mov x15, #-1", "mov x16, #-1", "mov x17, #-1",
            "movi v0.16b, #0xff", "movi v1.16b, #0xff", "movi v2.16b, #0xff", "movi v3.16b, #0xff",
            "movi v4.16b, #0xff", "movi v5.16b, #0xff", "movi v6.16b, #0xff", "movi v7.16b, #0xff",
            "movi v8.16b, #0xff", "movi v9.16b, #0xff", "movi v10.16b, #0xff", "movi v11.16b, #0xff",
            "movi v12.16b, #0xff", "movi v13.16b, #0xff", "movi v14.16b, #0xff", "movi v15.16b, #0xff",
            "movi v16.16b, #0xff", "movi v17.16b, #0xff", "movi v18.16b, #0xff", "movi v19.16b, #0xff",
            "movi v20.16b, #0xff", "movi v21.16b, #0xff", "movi v22.16b, #0xff", "movi v23.16b, #0xff",
            "movi v24.16b, #0xff", "movi v25.16b, #0xff", "movi v26.16b, #0xff", "movi v27.16b, #0xff",
            "movi v28.16b, #0xff", "movi v29.16b, #0xff", "movi v30.16b, #0xff", "movi v31.16b, #0xff",
            out("x0") _, out("x1") _, out("x2") _, out("x3") _, out("x4") _,
            out("x5") _, out("x6") _, out("x7") _, out("x8") _, out("x9") _,
            out("x10") _, out("x11") _, out("x12") _, out("x13") _, out("x14") _,
            out("x15") _, out("x16") _, out("x17") _,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            out("v8") _, out("v9") _, out("v10") _, out("v11") _,
            out("v12") _, out("v13") _, out("v14") _, out("v15") _,
            out("v16") _, out("v17") _, out("v18") _, out("v19") _,
            out("v20") _, out("v21") _, out("v22") _, out("v23") _,
            out("v24") _, out("v25") _, out("v26") _, out("v27") _,
            out("v28") _, out("v29") _, out("v30") _, out("v31") _,
        );
    }
}

/// Polls `future` to completion like `CountPending`, overwriting the
/// caller-saved registers before every poll, i.e. before every resume of a
/// suspended Wasm fiber.
pub(crate) async fn clobbering_between_polls<F: std::future::Future>(
    future: F,
) -> (F::Output, usize) {
    let mut future = std::pin::pin!(future);
    let mut pending = 0;
    let output = std::future::poll_fn(|cx| {
        clobber_caller_saved_registers();
        match future.as_mut().poll(cx) {
            std::task::Poll::Ready(output) => std::task::Poll::Ready(output),
            std::task::Poll::Pending => {
                pending += 1;
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            }
        }
    })
    .await;
    (output, pending)
}
