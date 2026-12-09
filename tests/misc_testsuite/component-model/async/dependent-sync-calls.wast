;;! component_model_async = true

;; `f1` and `f2` are sync-typed functions that block until the other one
;; unblocks them. `run` calls `f1`, and while `f1` is blocked a callback calls
;; `f2` (through the child component's `k`). `f2` unblocks `f1` and blocks;
;; `f1` unblocks `f2` and returns 42, and `run` returns that.
(component
  (core module $libc
    (memory (export "memory") 1)
    (table (export "table") 1 1 funcref))
  (core instance $libc (instantiate $libc))
  (type $f (future))
  (core func $future.new (canon future.new $f))
  (core func $future.read (canon future.read $f async (memory (core memory $libc "memory"))))
  (core func $future.write (canon future.write $f async (memory (core memory $libc "memory"))))
  (core func $waitable-set.new (canon waitable-set.new))
  (core func $waitable.join (canon waitable.join))
  (core func $waitable-set.wait (canon waitable-set.wait (memory (core memory $libc "memory"))))
  (core func $task.return (canon task.return))
  (core module $m
    (import "libc" "table" (table 1 1 funcref))
    (import "" "future.new" (func $future.new (result i64)))
    (import "" "future.read" (func $future.read (param i32 i32) (result i32)))
    (import "" "future.write" (func $future.write (param i32 i32) (result i32)))
    (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
    (import "" "waitable.join" (func $waitable.join (param i32 i32)))
    (import "" "waitable-set.wait" (func $waitable-set.wait (param i32 i32) (result i32)))
    (import "" "task.return" (func $task.return))

    (global $wake-f1 (mut i32) (i32.const 0))
    (global $wake-f2 (mut i32) (i32.const 0))

    ;; Starts reading a new future. Returns a waitable set containing the read
    ;; and the future's writable end.
    (func $new-read (result i32 i32)
      (local $new i64)
      (local $set i32)
      (local.set $new (call $future.new))
      (drop (call $future.read (i32.wrap_i64 (local.get $new)) (i32.const 0)))
      (local.set $set (call $waitable-set.new))
      (call $waitable.join (i32.wrap_i64 (local.get $new)) (local.get $set))
      (local.get $set)
      (i32.wrap_i64 (i64.shr_u (local.get $new) (i64.const 32))))

    (func (export "f1") (result i32)
      (local $set i32)
      (call $new-read)
      (global.set $wake-f1)
      (local.set $set)
      (drop (call $waitable-set.wait (local.get $set) (i32.const 0)))
      (drop (call $future.write (global.get $wake-f2) (i32.const 0)))
      (i32.const 42))

    (func (export "f2")
      (local $set i32)
      (call $new-read)
      (global.set $wake-f2)
      (local.set $set)
      (drop (call $future.write (global.get $wake-f1) (i32.const 0)))
      (drop (call $waitable-set.wait (local.get $set) (i32.const 0))))

    (func (export "call-k") (result i32)
      (call $task.return)
      (i32.const 1 (; YIELD ;)))
    (func (export "call-k-cb") (param i32 i32 i32) (result i32)
      (call_indirect (i32.const 0)) ;; `$Z.k`
      (i32.const 0 (; EXIT ;)))
  )
  (core instance $m (instantiate $m
    (with "libc" (instance $libc))
    (with "" (instance
      (export "future.new" (func $future.new))
      (export "future.read" (func $future.read))
      (export "future.write" (func $future.write))
      (export "waitable-set.new" (func $waitable-set.new))
      (export "waitable.join" (func $waitable.join))
      (export "waitable-set.wait" (func $waitable-set.wait))
      (export "task.return" (func $task.return))))))
  (func $call-k async
    (canon lift (core func $m "call-k") async (callback (core func $m "call-k-cb"))))
  (func $f1 (result u32) (canon lift (core func $m "f1")))
  (func $f2 (canon lift (core func $m "f2")))

  (component $Z
    (import "call-k" (func $call-k async))
    (import "f1" (func $f1 (result u32)))
    (import "f2" (func $f2))
    (core func $call-k (canon lower (func $call-k) async))
    (core func $f1 (canon lower (func $f1)))
    (core func $f2 (canon lower (func $f2)))
    (core func $task.return (canon task.return (result u32)))
    (core module $m
      (import "" "call-k" (func $call-k (result i32)))
      (import "" "f1" (func $f1 (result i32)))
      (import "" "f2" (func $f2))
      (import "" "task.return" (func $task.return (param i32)))
      (func (export "k") (call $f2))
      (func (export "run") (result i32)
        (drop (call $call-k))
        (call $task.return (call $f1))
        (i32.const 0 (; EXIT ;)))
      (func (export "run-cb") (param i32 i32 i32) (result i32) unreachable))
    (core instance $m (instantiate $m (with "" (instance
      (export "call-k" (func $call-k))
      (export "f1" (func $f1))
      (export "f2" (func $f2))
      (export "task.return" (func $task.return))))))
    (func (export "k") (canon lift (core func $m "k")))
    (func (export "run") async (result u32)
      (canon lift (core func $m "run") async (callback (core func $m "run-cb")))))

  (instance $z (instantiate $Z
    (with "call-k" (func $call-k))
    (with "f1" (func $f1))
    (with "f2" (func $f2))))

  ;; Put `$Z.k` in the table for `call-k-cb`.
  (core func $k (canon lower (func $z "k")))
  (core module $elem
    (import "libc" "table" (table 1 1 funcref))
    (import "" "k" (func $k))
    (elem (i32.const 0) func $k))
  (core instance (instantiate $elem
    (with "libc" (instance $libc))
    (with "" (instance (export "k" (func $k))))))

  (export "run" (func $z "run"))
)

(assert_return (invoke "run") (u32.const 42))
