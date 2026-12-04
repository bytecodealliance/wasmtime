#![cfg(not(miri))]

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use wasmtime::*;
use wasmtime_test_macros::wasmtime_test;

#[test]
fn host_always_has_some_stack() -> Result<()> {
    static HITS: AtomicUsize = AtomicUsize::new(0);
    // assume hosts always have at least 128k of stack
    const HOST_STACK: usize = 128 * 1024;

    let mut store = if cfg!(target_arch = "x86_64") {
        let mut config = Config::new();
        // Force cranelift-based libcalls to show up by ensuring that platform
        // support is turned off.
        unsafe {
            config.cranelift_flag_set("has_avx", "false");
            config.cranelift_flag_set("has_sse42", "false");
            config.cranelift_flag_set("has_sse41", "false");
            config.cranelift_flag_set("has_ssse3", "false");
            config.cranelift_flag_set("has_sse3", "false");
        }
        Store::new(&Engine::new(&config)?, ())
    } else {
        Store::<()>::default()
    };

    // Create a module that's infinitely recursive, but calls the host on each
    // level of wasm stack to always test how much host stack we have left.
    //
    // Each of the function exports of this module calls out to the host in a
    // different way, and each one is tested below to make sure that the way of
    // exiting out to the host is tested thoroughly.
    let module = Module::new(
        store.engine(),
        r#"
            (module
                (import "" "" (func $host1))
                (import "" "" (func $host2))

                ;; exit via wasm-to-native trampoline
                (func $recursive1 (export "f1")
                    call $host1
                    call $recursive1)

                ;; exit via wasm-to-array trampoline
                (func $recursive2 (export "f2")
                    call $host2
                    call $recursive2)

                ;; exit via a wasmtime-based libcall
                (memory 1)
                (func $recursive3 (export "f3")
                    (drop (memory.grow (i32.const 0)))
                    call $recursive3)

                ;; exit via a cranelift-based libcall
                (func $recursive4 (export "f4")
                    (drop (call $f32_ceil (f32.const 0)))
                    call $recursive4)
                (func $f32_ceil (param f32) (result f32)
                    (f32.ceil (local.get 0)))
            )
        "#,
    )?;
    let host1 = Func::wrap(&mut store, test_host_stack);
    let ty = FuncType::new(store.engine(), [], []);
    let host2 = Func::new(&mut store, ty, |_, _, _| {
        test_host_stack();
        Ok(())
    });
    let instance = Instance::new(&mut store, &module, &[host1.into(), host2.into()])?;
    let f1 = instance.get_typed_func::<(), ()>(&mut store, "f1")?;
    let f2 = instance.get_typed_func::<(), ()>(&mut store, "f2")?;
    let f3 = instance.get_typed_func::<(), ()>(&mut store, "f3")?;
    let f4 = instance.get_typed_func::<(), ()>(&mut store, "f4")?;

    // Make sure that our function traps and the trap says that the call stack
    // has been exhausted.
    let hits1 = HITS.load(SeqCst);
    let trap = f1.call(&mut store, ()).unwrap_err().downcast::<Trap>()?;
    assert_eq!(trap, Trap::StackOverflow);
    let hits2 = HITS.load(SeqCst);
    let trap = f2.call(&mut store, ()).unwrap_err().downcast::<Trap>()?;
    assert_eq!(trap, Trap::StackOverflow);
    let hits3 = HITS.load(SeqCst);
    let trap = f3.call(&mut store, ()).unwrap_err().downcast::<Trap>()?;
    assert_eq!(trap, Trap::StackOverflow);
    let hits4 = HITS.load(SeqCst);
    let trap = f4.call(&mut store, ()).unwrap_err().downcast::<Trap>()?;
    assert_eq!(trap, Trap::StackOverflow);
    let hits5 = HITS.load(SeqCst);

    // Additionally, however, and this is the crucial test, make sure that the
    // host function actually completed. If HITS is 1 then we entered but didn't
    // exit meaning we segfaulted while executing the host, yet still tried to
    // recover from it with longjmp.
    assert_eq!(hits1, 0);
    assert_eq!(hits2, 0);
    assert_eq!(hits3, 0);
    assert_eq!(hits4, 0);
    assert_eq!(hits5, 0);

    return Ok(());

    fn test_host_stack() {
        HITS.fetch_add(1, SeqCst);
        assert!(consume_some_stack(0, HOST_STACK) > 0);
        HITS.fetch_sub(1, SeqCst);
    }

    #[inline(never)]
    fn consume_some_stack(ptr: usize, stack: usize) -> usize {
        if stack == 0 {
            return ptr;
        }
        let mut space = [0u8; 1024];
        consume_some_stack(space.as_mut_ptr() as usize, stack.saturating_sub(1024))
    }
}

#[wasmtime_test]
fn big_stack_works_ok(config: &mut Config) -> Result<()> {
    const N: usize = 10000;

    // Build a module with a function that uses a very large amount of stack space,
    // modeled here by calling an i64-returning-function many times followed by
    // adding them all into one i64.
    //
    // This should exercise the ability to consume multi-page stacks and
    // only touch a few internals of it at a time.
    let mut s = String::new();
    s.push_str("(module\n");
    s.push_str("(func (export \"\") (result i64)\n");
    s.push_str("i64.const 0\n");
    for _ in 0..N {
        s.push_str("call $get\n");
    }
    for _ in 0..N {
        s.push_str("i64.add\n");
    }
    s.push_str(")\n");
    s.push_str("(func $get (result i64) i64.const 0)\n");
    s.push_str(")\n");

    // Disable cranelift optimizations to ensure that this test doesn't take too
    // long in debug mode due to the large size of its code.
    config.cranelift_opt_level(OptLevel::None);
    let engine = Engine::new(config)?;

    let mut store = Store::new(&engine, ());
    let module = Module::new(store.engine(), &s)?;
    let instance = Instance::new(&mut store, &module, &[])?;
    let func = instance.get_typed_func::<(), i64>(&mut store, "")?;
    assert_eq!(func.call(&mut store, ())?, 0);
    Ok(())
}

// A synchronous host function may re-enter wasm on a different stack. This test
// ensures that if the new stack is above the old one, the `max_wasm_stack`
// limit is still enforced.
#[wasmtime_test]
fn reenter_on_higher_stack_gets_fresh_limit(config: &mut Config) -> Result<()> {
    const MAX_WASM_STACK: usize = 128 << 10;
    // Much larger than `MAX_WASM_STACK` so that if we reenter on the higher
    // stack, but use the old limit, the bounded recursion below completes.
    const THREAD_STACK: usize = 16 << 20;

    config.max_wasm_stack(MAX_WASM_STACK);
    let engine = Engine::new(config)?;
    let module = Module::new(
        &engine,
        r#"
            (module
                (import "" "reenter" (func $reenter))
                (global $depth (export "depth") (mut i32) (i32.const 0))
                (func $recurse (export "recurse") (param i32)
                    (global.set $depth (i32.add (global.get $depth) (i32.const 1)))
                    (if (local.get 0)
                        (then (call $recurse (i32.sub (local.get 0) (i32.const 1))))))
                (func (export "main") call $reenter))
        "#,
    )?;

    // Create two threads and determine which has the higher stack.
    let pool = || {
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .stack_size(THREAD_STACK)
            .build()
    };
    let (a, b) = (pool()?, pool()?);
    let stack_addr = || {
        let x = 0u8;
        std::hint::black_box(&x) as *const u8 as usize
    };
    let (low, high) = if a.install(stack_addr) < b.install(stack_addr) {
        (a, b)
    } else {
        (b, a)
    };
    let high = std::sync::Arc::new(high);

    // implement `reenter` to call `recurse` on the higher stack.
    let mut linker = Linker::new(&engine);
    let high2 = high.clone();
    linker.func_wrap("", "reenter", move |mut caller: Caller<'_, u32>| {
        let recurse = caller
            .get_export("recurse")
            .unwrap()
            .into_func()
            .unwrap()
            .typed::<u32, ()>(&caller)
            .unwrap();
        let n = *caller.data();

        // Re-enter on the higher stack: this must hit the stack limit.
        let err = high2.install(|| recurse.call(&mut caller, n)).unwrap_err();
        assert_eq!(err.downcast_ref::<Trap>(), Some(&Trap::StackOverflow));

        // And back on this stack the original limit must still be in place.
        let err = recurse.call(&mut caller, n).unwrap_err();
        assert_eq!(err.downcast_ref::<Trap>(), Some(&Trap::StackOverflow));
        Ok(())
    })?;

    let mut store = Store::new(&engine, 0u32);
    let instance = linker.instantiate(&mut store, &module)?;
    let recurse = instance.get_typed_func::<u32, ()>(&mut store, "recurse")?;
    let main = instance.get_typed_func::<(), ()>(&mut store, "main")?;
    let depth = instance.get_global(&mut store, "depth").unwrap();

    // Measure how deep wasm can recurse with `MAX_WASM_STACK` on a fresh
    // entry to the higher stack.
    let err = high
        .install(|| recurse.call(&mut store, u32::MAX))
        .unwrap_err();
    assert_eq!(err.downcast_ref::<Trap>(), Some(&Trap::StackOverflow));
    let max_depth = depth.get(&mut store).unwrap_i32() as u32;

    // Recurse a bit further than that, which should overflow with the correct
    // limit but easily fit within `THREAD_STACK` with a stale limit.
    *store.data_mut() = max_depth + max_depth / 4;
    low.install(|| main.call(&mut store, ()))?;
    Ok(())
}

#[tokio::test]
async fn realloc_reentry_on_same_fiber_keeps_limit() -> Result<()> {
    use wasmtime::component::{Component, Linker};

    let mut config = Config::new();
    config.async_support(true);
    // Note that 2x the `max_wasm_stack` exceeds the `async_stack_size` in
    // these tests, intentionally. This is specifically testing that on one
    // fiber `max_wasm_stack` is a one-time budget.
    config.async_stack_size(2048 << 10);
    config.max_wasm_stack(1536 << 10);
    let engine = Engine::new(&config)?;
    let component = Component::new(
        &engine,
        r#"
(component
  (import "host" (instance $host
    (export "return-hi" (func (result string)))))

  (core module $libc
    (memory (export "mem") 1)
    (func $deep (result i32) (call $deep))
    (func (export "realloc") (param i32 i32 i32 i32) (result i32)
      (call $deep))
  )
  (core instance $libc (instantiate $libc))

  (core func $get
    (canon lower (func $host "return-hi")
      (memory $libc "mem")
      (realloc (func $libc "realloc"))))

  (core module $main
    (import "" "get" (func $get (param i32)))
    (func $rec (param i32)
      (if (local.get 0)
        (then
          (call $rec (i32.sub (local.get 0) (i32.const 1)))
          return))
      (call $get (i32.const 0)))
    (func (export "run") (param i32)
      (call $rec (local.get 0))))
  (core instance $main (instantiate $main
    (with "" (instance (export "get" (func $get))))))

  (func (export "run") (param "n" u32)
    (canon lift (core func $main "run")))
)
        "#,
    )?;
    let mut linker = Linker::<()>::new(&engine);
    linker
        .instance("host")?
        .func_wrap("return-hi", |_, ()| Ok(("hi".to_string(),)))?;
    let mut store = Store::new(&engine, ());
    let instance = linker.instantiate_async(&mut store, &component).await?;
    let run = instance.get_typed_func::<(u32,), ()>(&mut store, "run")?;

    // ~60% of the `max_wasm_stack` budget, then unbounded recursion in
    // `realloc`.
    let err = run.call_async(&mut store, (60000,)).await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<Trap>(),
        Some(&Trap::StackOverflow),
        "{err:?}"
    );
    Ok(())
}
