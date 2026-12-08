;;! component_model_async = true

;; `return-hi-slowly` has completed, but its result, which needs `realloc`,
;; hasn't been lowered yet when a waiter synchronously cancels it. The cancel
;; must wait for the lowering even though another waiter, which can't enter the
;; instance yet, is queued ahead of it.
(component
  (import "host" (instance $host
    (export "return-hi-slowly" (func async (result string)))))

  (component $Inner
    (import "return-hi-slowly" (func $return-hi-slowly async (result string)))
    (type $future (future))
    (core module $libc
      (memory (export "memory") 1)
      (func (export "realloc") (param i32 i32 i32 i32) (result i32)
        (i32.const 100)))
    (core instance $libc (instantiate $libc))
    (core func $return-hi-slowly
      (canon lower (func $return-hi-slowly) async
        (memory (core memory $libc "memory"))
        (realloc (core func $libc "realloc"))))
    (core func $subtask.cancel (canon subtask.cancel))
    (core func $task.return (canon task.return))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $future.new (canon future.new $future))
    (core func $future.read (canon future.read $future async))
    (core func $future.write (canon future.write $future async))
    (core module $m
      (import "" "return-hi-slowly"
        (func $return-hi-slowly (param i32) (result i32)))
      (import "" "subtask.cancel"
        (func $subtask.cancel (param i32) (result i32)))
      (import "" "task.return" (func $task.return))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (import "" "future.new" (func $future.new (result i64)))
      (import "" "future.read" (func $future.read (param i32 i32) (result i32)))
      (import "" "future.write"
        (func $future.write (param i32 i32) (result i32)))
      (global $set (mut i32) (i32.const 0))
      (global $subtask (mut i32) (i32.const 0))
      (global $writer1 (mut i32) (i32.const 0))
      (global $writer2 (mut i32) (i32.const 0))
      (global $cancelled (mut i32) (i32.const 0))

      ;; Creates a future, starts a read of it which is added to `$set`, and
      ;; returns the writable end.
      (func $new-pending-read (result i32)
        (local $future i64)
        (local.set $future (call $future.new))
        ;; BLOCKED
        (if (i32.ne (call $future.read (i32.wrap_i64 (local.get $future))
                                       (i32.const 0))
                    (i32.const -1))
          (then unreachable))
        (call $waitable.join (i32.wrap_i64 (local.get $future))
                             (global.get $set))
        (i32.wrap_i64 (i64.shr_u (local.get $future) (i64.const 32))))

      (func (export "init")
        (global.set $set (call $waitable-set.new))
        (global.set $writer1 (call $new-pending-read))
        (global.set $writer2 (call $new-pending-read)))

      ;; Each `waiter` waits for one of the two futures.
      (func (export "waiter") (result i32)
        ;; WAIT on $set
        (i32.or (i32.const 2) (i32.shl (global.get $set) (i32.const 4))))
      (func (export "waiter-cb") (param i32 i32 i32) (result i32)
        ;; The first waiter to run cancels `return-hi-slowly`.
        (if (i32.eqz (global.get $cancelled))
          (then
            (global.set $cancelled (i32.const 1))
            ;; RETURNED
            (if (i32.ne (call $subtask.cancel (global.get $subtask))
                        (i32.const 2))
              (then unreachable))))
        (call $task.return)
        ;; EXIT
        (i32.const 0))

      ;; Starts `return-hi-slowly` and then wakes up both waiters.
      (func (export "kick")
        (global.set $subtask
          (i32.shr_u (call $return-hi-slowly (i32.const 16)) (i32.const 4)))
        (drop (call $future.write (global.get $writer1) (i32.const 0)))
        (drop (call $future.write (global.get $writer2) (i32.const 0)))))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "return-hi-slowly" (func $return-hi-slowly))
        (export "subtask.cancel" (func $subtask.cancel))
        (export "task.return" (func $task.return))
        (export "waitable-set.new" (func $waitable-set.new))
        (export "waitable.join" (func $waitable.join))
        (export "future.new" (func $future.new))
        (export "future.read" (func $future.read))
        (export "future.write" (func $future.write))))))
    (func (export "init") (canon lift (core func $i "init")))
    (func (export "kick") (canon lift (core func $i "kick")))
    (func (export "waiter") async
      (canon lift (core func $i "waiter") async
        (callback (core func $i "waiter-cb")))))

  ;; `run` starts two `waiter`s, calls `kick`, and waits for both waiters.
  (component $Outer
    (import "init" (func $init))
    (import "kick" (func $kick))
    (import "waiter" (func $waiter async))
    (core func $init (canon lower (func $init)))
    (core func $kick (canon lower (func $kick)))
    (core func $waiter (canon lower (func $waiter) async))
    (core func $subtask.drop (canon subtask.drop))
    (core func $task.return (canon task.return))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core module $m
      (import "" "init" (func $init))
      (import "" "kick" (func $kick))
      (import "" "waiter" (func $waiter (result i32)))
      (import "" "subtask.drop" (func $subtask.drop (param i32)))
      (import "" "task.return" (func $task.return))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (global $set (mut i32) (i32.const 0))
      (global $remaining (mut i32) (i32.const 2))
      (func (export "run") (result i32)
        (call $init)
        (global.set $set (call $waitable-set.new))
        (call $waitable.join (i32.shr_u (call $waiter) (i32.const 4))
                             (global.get $set))
        (call $waitable.join (i32.shr_u (call $waiter) (i32.const 4))
                             (global.get $set))
        (call $kick)
        ;; WAIT on $set
        (i32.or (i32.const 2) (i32.shl (global.get $set) (i32.const 4))))
      (func (export "run-cb") (param $event i32) (param $subtask i32)
        (param $status i32) (result i32)
        ;; RETURNED
        (if (i32.ne (local.get $status) (i32.const 2)) (then unreachable))
        (call $subtask.drop (local.get $subtask))
        (global.set $remaining (i32.sub (global.get $remaining) (i32.const 1)))
        (if (global.get $remaining)
          (then
            ;; WAIT on $set
            (return
              (i32.or (i32.const 2) (i32.shl (global.get $set) (i32.const 4))))))
        (call $task.return)
        ;; EXIT
        (i32.const 0)))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "init" (func $init))
        (export "kick" (func $kick))
        (export "waiter" (func $waiter))
        (export "subtask.drop" (func $subtask.drop))
        (export "task.return" (func $task.return))
        (export "waitable-set.new" (func $waitable-set.new))
        (export "waitable.join" (func $waitable.join))))))
    (func (export "run") async
      (canon lift (core func $i "run") async
        (callback (core func $i "run-cb")))))

  (instance $inner (instantiate $Inner
    (with "return-hi-slowly" (func $host "return-hi-slowly"))))
  (instance $outer (instantiate $Outer
    (with "init" (func $inner "init"))
    (with "kick" (func $inner "kick"))
    (with "waiter" (func $inner "waiter"))))
  (export "run" (func $outer "run"))
)

(assert_return (invoke "run"))
