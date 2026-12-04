;;! component_model_async = true
;;! multi_memory = true
;;! flags = "-W max-wasm-stack=1572864 -W async-stack-size=2097152"

;; Note that 2x the `max-wasm-stack` exceeds the async-stack-size in this test,
;; intentionally. This is specifically testing that on one fiber max-wasm-stack
;; is a one-time budget.

;; Host import results: a component recurses deep, calls a host import
;; returning a `string`, and its `realloc` recurses without bound while the
;; host lowers the result.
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
      (memory (core memory $libc "mem"))
      (realloc (core func $libc "realloc"))))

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

;; ~60% of the `max-wasm-stack` budget, then unbounded recursion in `realloc`.
(assert_trap (invoke "run" (u32.const 60000)) "call stack exhausted")

;; `task.return`: an async-lifted callee recurses `n` frames deep and calls
;; `task.return`. Its fused adapter runs on the same fiber and calls the
;; caller's `realloc`, which recurses `m` frames.
(component
  (component $callee
    (core module $mem
      (memory (export "mem") 1)
      (data (i32.const 16) "hello"))
    (core instance $mem (instantiate $mem))
    (core func $task.return (canon task.return (result string)
      (memory (core memory $mem "mem"))))
    (core module $m
      (import "" "task.return" (func $task.return (param i32 i32)))
      (func $rec (param i32)
        (if (local.get 0)
          (then
            (call $rec (i32.sub (local.get 0) (i32.const 1)))
            return))
        (call $task.return (i32.const 16) (i32.const 5)))
      (func (export "get") (param i32) (result i32)
        (call $rec (local.get 0))
        (i32.const 0 (; EXIT ;)))
      (func (export "cb") (param i32 i32 i32) (result i32) unreachable))
    (core instance $i (instantiate $m (with "" (instance
      (export "task.return" (func $task.return))))))
    (func (export "get") async (param "n" u32) (result string)
      (canon lift (core func $i "get") async (callback (core func $i "cb"))
        (memory (core memory $mem "mem")))))

  (component $caller
    (import "get" (func $get async (param "n" u32) (result string)))
    (core module $libc
      (memory (export "mem") 1)
      (global $depth (export "depth") (mut i32) (i32.const 0))
      (func $deep (param i32)
        (if (local.get 0)
          (then (call $deep (i32.sub (local.get 0) (i32.const 1))))))
      (func (export "realloc") (param i32 i32 i32 i32) (result i32)
        (call $deep (global.get $depth))
        (i32.const 1024)))
    (core instance $libc (instantiate $libc))
    (core func $get (canon lower (func $get)
      (memory (core memory $libc "mem"))
      (realloc (core func $libc "realloc"))))
    (core module $main
      (import "libc" "depth" (global $depth (mut i32)))
      (import "" "get" (func $get (param i32 i32)))
      (func (export "run") (param i32 i32) (result i32)
        (global.set $depth (local.get 1))
        (call $get (local.get 0) (i32.const 64))
        (i32.const 2)))
    (core instance $main (instantiate $main
      (with "" (instance (export "get" (func $get))))
      (with "libc" (instance $libc))))
    (func (export "run") (param "n" u32) (param "m" u32) (result u32)
      (canon lift (core func $main "run"))))

  (instance $a (instantiate $callee))
  (instance $b (instantiate $caller (with "get" (func $a "get"))))
  (export "run" (func $b "run")))

;; Each side alone fits within the limit.
(assert_return (invoke "run" (u32.const 20000) (u32.const 10)) (u32.const 2))
(assert_return (invoke "run" (u32.const 10) (u32.const 20000)) (u32.const 2))
;; Use about half of `max-wasm-stack` in the callee, then recurse without bound
;; in `realloc`. This must trap.
(assert_trap (invoke "run" (u32.const 50000) (u32.const 10000000))
  "call stack exhausted")
