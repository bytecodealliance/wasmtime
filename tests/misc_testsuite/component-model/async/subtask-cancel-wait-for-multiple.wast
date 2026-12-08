;;! component_model_async = true

;; Synchronously cancelling a host subtask must wait for that subtask, even if
;; a different host subtask completes first while the canceller is suspended.

;; `never-return` is started and cancelled in the same turn, so it hasn't been
;; polled by the event loop yet when `yield-twice` completes.
(component
  (import "host" (instance $host
    (export "never-return" (func async))
    (export "yield-twice" (func async))))

  (core func $never-return (canon lower (func $host "never-return") async))
  (core func $yield-twice (canon lower (func $host "yield-twice") async))
  (core func $subtask.cancel (canon subtask.cancel))
  (core func $task.return (canon task.return))
  (core module $m
    (import "" "never-return" (func $never-return (result i32)))
    (import "" "yield-twice" (func $yield-twice (result i32)))
    (import "" "subtask.cancel" (func $subtask.cancel (param i32) (result i32)))
    (import "" "task.return" (func $task.return))
    (func (export "run") (result i32)
      ;; STARTED
      (if (i32.ne (i32.and (call $yield-twice) (i32.const 0xf)) (i32.const 1))
        (then unreachable))
      ;; YIELD, letting the event loop poll `yield-twice` once
      (i32.const 1))
    (func (export "run-cb") (param i32 i32 i32) (result i32)
      ;; CANCELLED_BEFORE_RETURNED
      (if (i32.ne (call $subtask.cancel
                    (i32.shr_u (call $never-return) (i32.const 4)))
                  (i32.const 4))
        (then unreachable))
      (call $task.return)
      ;; EXIT
      (i32.const 0)))
  (core instance $i (instantiate $m
    (with "" (instance
      (export "never-return" (func $never-return))
      (export "yield-twice" (func $yield-twice))
      (export "subtask.cancel" (func $subtask.cancel))
      (export "task.return" (func $task.return))))))
  (func (export "run") async
    (canon lift (core func $i "run") async (callback (core func $i "run-cb"))))
)

(assert_return (invoke "run"))

;; Same as above, but `never-return` is started first, so the event loop has
;; already polled it by the time it's cancelled.
(component
  (import "host" (instance $host
    (export "never-return" (func async))
    (export "yield-twice" (func async))))

  (core func $never-return (canon lower (func $host "never-return") async))
  (core func $yield-twice (canon lower (func $host "yield-twice") async))
  (core func $subtask.cancel (canon subtask.cancel))
  (core func $task.return (canon task.return))
  (core module $m
    (import "" "never-return" (func $never-return (result i32)))
    (import "" "yield-twice" (func $yield-twice (result i32)))
    (import "" "subtask.cancel" (func $subtask.cancel (param i32) (result i32)))
    (import "" "task.return" (func $task.return))
    (global $never-return (mut i32) (i32.const 0))
    (func (export "run") (result i32)
      (global.set $never-return (i32.shr_u (call $never-return) (i32.const 4)))
      ;; STARTED
      (if (i32.ne (i32.and (call $yield-twice) (i32.const 0xf)) (i32.const 1))
        (then unreachable))
      ;; YIELD, letting the event loop poll both subtasks once
      (i32.const 1))
    (func (export "run-cb") (param i32 i32 i32) (result i32)
      ;; CANCELLED_BEFORE_RETURNED
      (if (i32.ne (call $subtask.cancel (global.get $never-return))
                  (i32.const 4))
        (then unreachable))
      (call $task.return)
      ;; EXIT
      (i32.const 0)))
  (core instance $i (instantiate $m
    (with "" (instance
      (export "never-return" (func $never-return))
      (export "yield-twice" (func $yield-twice))
      (export "subtask.cancel" (func $subtask.cancel))
      (export "task.return" (func $task.return))))))
  (func (export "run") async
    (canon lift (core func $i "run") async (callback (core func $i "run-cb"))))
)

(assert_return (invoke "run"))
