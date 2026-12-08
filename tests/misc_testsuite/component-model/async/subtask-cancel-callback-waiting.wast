;;! component_model_async = true

;; `waiter` is a callback-lifted task in WAIT on `$set`. When `subtask.cancel`
;; is called, it is resumed with TASK_CANCELLED and returns 600, so a sync
;; `subtask.cancel` returns RETURNED without blocking. That should hold whether
;; or not `$set` already has an event ready (`poke`).

(component definition $Def
  (component $A
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (type $s (stream u8))
    (core func $stream.new (canon stream.new $s))
    (core func $stream.read (canon stream.read $s async (memory (core memory $libc "mem"))))
    (core func $stream.drop-writable (canon stream.drop-writable $s))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $task.return (canon task.return (result u32)))
    (core module $m
      (import "" "stream.new" (func $stream.new (result i64)))
      (import "" "stream.read" (func $stream.read (param i32 i32 i32) (result i32)))
      (import "" "stream.drop-writable" (func $stream.drop-writable (param i32)))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (import "" "task.return" (func $task.return (param i32)))
      (global $r (mut i32) (i32.const 0))
      (global $w (mut i32) (i32.const 0))
      (global $set (mut i32) (i32.const 0))

      ;; sync: a stream whose readable end has a pending read and is in $set
      (func (export "setup") (local $t i64)
        (local.set $t (call $stream.new))
        (global.set $r (i32.wrap_i64 (local.get $t)))
        (global.set $w (i32.wrap_i64 (i64.shr_u (local.get $t) (i64.const 32))))
        (global.set $set (call $waitable-set.new))
        (if (i32.ne (call $stream.read (global.get $r) (i32.const 0) (i32.const 1))
                    (i32.const -1 (; BLOCKED ;)))
          (then unreachable))
        (call $waitable.join (global.get $r) (global.get $set)))

      ;; sync: resolve the read, i.e. make an event ready in $set
      (func (export "poke") (call $stream.drop-writable (global.get $w)))

      ;; async, callback: WAIT on $set; return 100 * event code
      (func (export "waiter") (result i32)
        (i32.or (i32.const 2 (; WAIT ;)) (i32.shl (global.get $set) (i32.const 4))))
      (func (export "waiter-cb") (param $event i32) (param i32 i32) (result i32)
        (call $task.return (i32.mul (local.get $event) (i32.const 100)))
        (i32.const 0 (; EXIT ;))))
    (core instance $i (instantiate $m (with "" (instance
      (export "stream.new" (func $stream.new))
      (export "stream.read" (func $stream.read))
      (export "stream.drop-writable" (func $stream.drop-writable))
      (export "waitable-set.new" (func $waitable-set.new))
      (export "waitable.join" (func $waitable.join))
      (export "task.return" (func $task.return))))))
    (func (export "setup") (canon lift (core func $i "setup")))
    (func (export "poke") (canon lift (core func $i "poke")))
    (func (export "waiter") async (result u32)
      (canon lift (core func $i "waiter") async (callback (core func $i "waiter-cb")))))

  (component $B
    (import "setup" (func $setup))
    (import "poke" (func $poke))
    (import "waiter" (func $waiter async (result u32)))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $setup (canon lower (func $setup)))
    (core func $poke (canon lower (func $poke)))
    (core func $waiter (canon lower (func $waiter) async (memory (core memory $libc "mem"))))
    (core func $subtask.cancel (canon subtask.cancel))
    (core module $m
      (import "libc" "mem" (memory 1))
      (import "" "setup" (func $setup))
      (import "" "poke" (func $poke))
      (import "" "waiter" (func $waiter (param i32) (result i32)))
      (import "" "subtask.cancel" (func $subtask.cancel (param i32) (result i32)))
      ;; returns 1000 * (result of subtask.cancel) + (value `waiter` returned)
      (func (export "run") (param $poke i32) (result i32)
        (call $setup)
        ;; STARTED (1), subtask handle 1
        (if (i32.ne (call $waiter (i32.const 16)) (i32.const 0x11)) (then unreachable))
        (if (local.get $poke) (then (call $poke)))
        (i32.add
          (i32.mul (call $subtask.cancel (i32.const 1)) (i32.const 1000))
          (i32.load (i32.const 16)))))
    (core instance $i (instantiate $m (with "libc" (instance $libc)) (with "" (instance
      (export "setup" (func $setup))
      (export "poke" (func $poke))
      (export "waiter" (func $waiter))
      (export "subtask.cancel" (func $subtask.cancel))))))
    ;; a sync-typed function
    (func (export "run") (param "poke" bool) (result u32) (canon lift (core func $i "run"))))

  (instance $a (instantiate $A))
  (instance $b (instantiate $B
    (with "setup" (func $a "setup"))
    (with "poke" (func $a "poke"))
    (with "waiter" (func $a "waiter"))))
  (export "run" (func $b "run")))

;; Without an event in `$set`: RETURNED (2), value 600 (TASK_CANCELLED is 6).
(component instance $i1 $Def)
(assert_return (invoke "run" (bool.const false)) (u32.const 2600))

;; With a ready event in `$set`, cancellation still takes priority.
(component instance $i2 $Def)
(assert_return (invoke "run" (bool.const true)) (u32.const 2600))
