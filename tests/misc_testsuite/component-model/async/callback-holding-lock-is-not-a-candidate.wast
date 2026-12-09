;;! component_model_async = true

;; While a sync-typed task is blocked, per the spec's `canon_lift` only ready
;; threads of its own instance may run, and a callback-lifted task's thread
;; isn't ready while another task holds the instance's exclusive lock
;; (`wait_until(lock_available)` in the callback loop).
;;
;; Here sync-typed `$C.s` sync-calls async-typed `$D.y`, which yields, so
;; `$C.s` blocks. The candidates in `$C` are `$C.g` and `$C.h`, both yielding.
;; `$C.h` keeps yielding for a while, but `$C.g`'s callback, which holds `$C`'s
;; exclusive lock while it runs, sync-calls `$D.y` too and blocks. Now `$C.h`
;; isn't ready since it needs the lock, and `$C.s` and `$C.g` are waiting on
;; `$D`, which isn't a candidate, so there are no candidates and this traps.
;;
;; Wasmtime instead runs `$D.y` (another instance) from the event loop, which
;; unblocks both calls, so `run` succeeds.
(component
  (component $D
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "task.return" (func $task.return))
      (func (export "y") (result i32)
        (i32.const 1 (; YIELD ;)))
      (func (export "y-cb") (param i32 i32 i32) (result i32)
        (call $task.return)
        (i32.const 0 (; EXIT ;))))
    (core instance $i (instantiate $m
      (with "" (instance (export "task.return" (func $task.return))))))
    (func (export "y") async
      (canon lift (core func $i "y") async (callback (core func $i "y-cb"))))
  )
  (instance $d (instantiate $D))

  (component $C
    (import "y" (func $y async))
    (core func $y (canon lower (func $y)))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "y" (func $y))
      (import "" "task.return" (func $task.return))
      (global $n (mut i32) (i32.const 0))
      (func (export "g") (result i32)
        (call $task.return)
        (i32.const 1 (; YIELD ;)))
      (func (export "g-cb") (param i32 i32 i32) (result i32)
        (call $y)
        (i32.const 0 (; EXIT ;)))
      (func (export "h") (result i32)
        (call $task.return)
        (i32.const 1 (; YIELD ;)))
      (func (export "h-cb") (param i32 i32 i32) (result i32)
        (global.set $n (i32.add (global.get $n) (i32.const 1)))
        (if (result i32) (i32.lt_u (global.get $n) (i32.const 100))
          (then (i32.const 1 (; YIELD ;)))
          (else (i32.const 0 (; EXIT ;)))))
      (func (export "s") (call $y)))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "y" (func $y))
        (export "task.return" (func $task.return))))))
    (func (export "g") async
      (canon lift (core func $i "g") async (callback (core func $i "g-cb"))))
    (func (export "h") async
      (canon lift (core func $i "h") async (callback (core func $i "h-cb"))))
    (func (export "s") (canon lift (core func $i "s")))
  )
  (instance $c (instantiate $C (with "y" (func $d "y"))))

  (component $A
    (import "g" (func $g async))
    (import "h" (func $h async))
    (import "s" (func $s))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $g
      (canon lower (func $g) async (memory (core memory $libc "mem"))))
    (core func $h
      (canon lower (func $h) async (memory (core memory $libc "mem"))))
    (core func $s (canon lower (func $s)))
    (core module $m
      (import "" "g" (func $g (result i32)))
      (import "" "h" (func $h (result i32)))
      (import "" "s" (func $s))
      (func (export "run")
        (if (i32.ne (call $g) (i32.const 2 (; RETURNED ;)))
          (then unreachable))
        (if (i32.ne (call $h) (i32.const 2 (; RETURNED ;)))
          (then unreachable))
        (call $s)))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "g" (func $g))
        (export "h" (func $h))
        (export "s" (func $s))))))
    (func (export "run") async (canon lift (core func $i "run")))
  )
  (instance $a (instantiate $A
    (with "g" (func $c "g"))
    (with "h" (func $c "h"))
    (with "s" (func $c "s"))))
  (export "run" (func $a "run"))
)

(assert_trap (invoke "run") "cannot block a synchronous task before returning")
