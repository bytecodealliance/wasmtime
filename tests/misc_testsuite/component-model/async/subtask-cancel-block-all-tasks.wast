;;! component_model_async = true

;; `inner` synchronously cancels a host subtask that never returns, without
;; blocking. Nothing else may run during the cancel, including `waiter`, whose
;; host subtask can complete in the meantime.
(component
  (import "host" (instance $host
    (export "never-return" (func async))
    (export "return-two-slowly" (func async (result s32)))))

  ;; `waiter` waits for `return-two-slowly`, and `ran` says whether it's done.
  (component $Waiter
    (import "return-two-slowly" (func $return-two-slowly async (result s32)))
    (core module $libc (memory (export "memory") 1))
    (core instance $libc (instantiate $libc))
    (core func $return-two-slowly (canon lower (func $return-two-slowly) async (memory (core memory $libc "memory"))))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "return-two-slowly" (func $return-two-slowly (param i32) (result i32)))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (import "" "task.return" (func $task.return))
      (global $ran (mut i32) (i32.const 0))
      (func (export "waiter") (result i32)
        (local $set i32)
        (local.set $set (call $waitable-set.new))
        (call $waitable.join
          (i32.shr_u (call $return-two-slowly (i32.const 0)) (i32.const 4))
          (local.get $set))
        ;; WAIT on $set
        (i32.or (i32.const 2) (i32.shl (local.get $set) (i32.const 4))))
      (func (export "waiter-cb") (param i32 i32 i32) (result i32)
        (global.set $ran (i32.const 1))
        (call $task.return)
        ;; EXIT
        (i32.const 0))
      (func (export "ran") (result i32) (global.get $ran)))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "return-two-slowly" (func $return-two-slowly))
        (export "waitable-set.new" (func $waitable-set.new))
        (export "waitable.join" (func $waitable.join))
        (export "task.return" (func $task.return))))))
    (func (export "waiter") async
      (canon lift (core func $i "waiter") async (callback (core func $i "waiter-cb"))))
    (func (export "ran") (result u32) (canon lift (core func $i "ran"))))

  ;; `inner` cancels `never-return` and returns whether `waiter` has run.
  (component $Inner
    (import "never-return" (func $never-return async))
    (import "ran" (func $ran (result u32)))
    (core func $never-return (canon lower (func $never-return) async))
    (core func $ran (canon lower (func $ran)))
    (core func $subtask.cancel (canon subtask.cancel))
    (core func $task.return (canon task.return (result u32)))
    (core module $m
      (import "" "never-return" (func $never-return (result i32)))
      (import "" "ran" (func $ran (result i32)))
      (import "" "subtask.cancel" (func $subtask.cancel (param i32) (result i32)))
      (import "" "task.return" (func $task.return (param i32)))
      (func (export "inner") (result i32)
        ;; CANCELLED_BEFORE_RETURNED
        (if (i32.ne (call $subtask.cancel (i32.shr_u (call $never-return) (i32.const 4)))
                    (i32.const 4))
          (then unreachable))
        (call $task.return (call $ran))
        ;; EXIT
        (i32.const 0))
      (func (export "inner-cb") (param i32 i32 i32) (result i32) unreachable))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "never-return" (func $never-return))
        (export "ran" (func $ran))
        (export "subtask.cancel" (func $subtask.cancel))
        (export "task.return" (func $task.return))))))
    (func (export "inner") async (result u32)
      (canon lift (core func $i "inner") async (callback (core func $i "inner-cb")))))

  ;; `run` starts `waiter`, then calls `inner`, which returns without blocking.
  (component $Outer
    (import "waiter" (func $waiter async))
    (import "inner" (func $inner async (result u32)))
    (core module $libc (memory (export "memory") 1))
    (core instance $libc (instantiate $libc))
    (core func $waiter (canon lower (func $waiter) async))
    (core func $inner (canon lower (func $inner) async (memory (core memory $libc "memory"))))
    (core func $task.return (canon task.return (result u32)))
    (core module $m
      (import "libc" "memory" (memory 1))
      (import "" "waiter" (func $waiter (result i32)))
      (import "" "inner" (func $inner (param i32) (result i32)))
      (import "" "task.return" (func $task.return (param i32)))
      (func (export "run") (result i32)
        (drop (call $waiter))
        ;; RETURNED
        (if (i32.ne (call $inner (i32.const 0)) (i32.const 2))
          (then unreachable))
        (call $task.return (i32.load (i32.const 0)))
        ;; EXIT
        (i32.const 0))
      (func (export "run-cb") (param i32 i32 i32) (result i32) unreachable))
    (core instance $i (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "waiter" (func $waiter))
        (export "inner" (func $inner))
        (export "task.return" (func $task.return))))))
    (func (export "run") async (result u32)
      (canon lift (core func $i "run") async (callback (core func $i "run-cb")))))

  (instance $waiter (instantiate $Waiter
    (with "return-two-slowly" (func $host "return-two-slowly"))))
  (instance $inner (instantiate $Inner
    (with "never-return" (func $host "never-return"))
    (with "ran" (func $waiter "ran"))))
  (instance $outer (instantiate $Outer
    (with "waiter" (func $waiter "waiter"))
    (with "inner" (func $inner "inner"))))
  (export "run" (func $outer "run"))
)

(assert_return (invoke "run") (u32.const 0))
