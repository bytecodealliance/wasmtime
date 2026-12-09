;;! component_model_async = true

;; Per the spec (`canon_lift` for a non-`async` function type), while a
;; sync-typed export call is blocked, only ready threads of *that call's own
;; component instance* may run, and the call traps if there are none (see also
;; the upstream test `during-sync-call-no-sibling-resume.wast`). Threads of
;; other component instances only run once control returns to the top-level
;; event loop.

;; Here the sync-typed `$C.s` creates a future, and sync-calls the
;; async-typed, callback-lifted `$D.x`, passing it the readable end. `$D.x`
;; starts reading the future and returns WAIT, so `$C.s` blocks. The only
;; ready thread in `$C` is `$C.g`, which is yielding; its callback writes the
;; future (making `$D.x` ready), yields once more and then exits. Since `$D.x`
;; is not a thread of `$C`, it may not run while `$C.s` is blocked: once `$C.g`
;; exits there are no candidates and the call traps.
(component
  (component $D
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (type $fut (future u32))
    (core func $future.read (canon future.read $fut async (memory (core memory $libc "mem"))))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "future.read" (func $future.read (param i32 i32) (result i32)))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (import "" "task.return" (func $task.return))
      (func (export "x") (param $f i32) (result i32)
        (local $s i32)
        (if (i32.ne (call $future.read (local.get $f) (i32.const 0)) (i32.const -1))
          (then unreachable))
        (local.set $s (call $waitable-set.new))
        (call $waitable.join (local.get $f) (local.get $s))
        (i32.or (i32.shl (local.get $s) (i32.const 4)) (i32.const 2))) ;; WAIT
      (func (export "x-cb") (param i32 i32 i32) (result i32)
        (call $task.return)
        (i32.const 0)) ;; EXIT
    )
    (core instance $i (instantiate $m
      (with "" (instance
        (export "future.read" (func $future.read))
        (export "waitable-set.new" (func $waitable-set.new))
        (export "waitable.join" (func $waitable.join))
        (export "task.return" (func $task.return))))))
    (func (export "x") async (param "f" $fut)
      (canon lift (core func $i "x") async (callback (core func $i "x-cb"))))
  )
  (instance $d (instantiate $D))

  (component $C
    (type $fut (future u32))
    (import "x" (func $x async (param "f" $fut)))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $x (canon lower (func $x)))
    (core func $future.new (canon future.new $fut))
    (core func $future.write (canon future.write $fut async (memory (core memory $libc "mem"))))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "x" (func $x (param i32)))
      (import "" "future.new" (func $future.new (result i64)))
      (import "" "future.write" (func $future.write (param i32 i32) (result i32)))
      (import "" "task.return" (func $task.return))
      (global $w (mut i32) (i32.const 0))
      (global $state (mut i32) (i32.const 0))
      (func (export "g") (result i32)
        (call $task.return)
        (i32.const 1)) ;; YIELD
      (func (export "g-cb") (param i32 i32 i32) (result i32)
        ;; keep yielding until `s` has created the future
        (if (i32.eqz (global.get $w)) (then (return (i32.const 1))))
        (if (i32.eqz (global.get $state))
          (then
            ;; make `$D.x` ready, then yield once more
            (drop (call $future.write (global.get $w) (i32.const 0)))
            (global.set $state (i32.const 1))
            (return (i32.const 1))))
        (i32.const 0)) ;; EXIT
      (func (export "s")
        (local $tmp i64)
        (local.set $tmp (call $future.new))
        (global.set $w (i32.wrap_i64 (i64.shr_u (local.get $tmp) (i64.const 32))))
        (call $x (i32.wrap_i64 (local.get $tmp))))
    )
    (core instance $i (instantiate $m
      (with "" (instance
        (export "x" (func $x))
        (export "future.new" (func $future.new))
        (export "future.write" (func $future.write))
        (export "task.return" (func $task.return))))))
    (func (export "g") async
      (canon lift (core func $i "g") async (callback (core func $i "g-cb"))))
    (func (export "s") (canon lift (core func $i "s")))
  )
  (instance $c (instantiate $C (with "x" (func $d "x"))))

  (component $A
    (import "g" (func $g async))
    (import "s" (func $s))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $g (canon lower (func $g) async (memory (core memory $libc "mem"))))
    (core func $s (canon lower (func $s)))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "g" (func $g (result i32)))
      (import "" "s" (func $s))
      (import "" "task.return" (func $task.return))
      (func (export "run") (result i32)
        ;; start g: it returns its value and then keeps yielding
        (if (i32.ne (call $g) (i32.const 2)) (then unreachable)) ;; RETURNED
        (call $s)
        (call $task.return)
        (i32.const 0))
      (func (export "cb") (param i32 i32 i32) (result i32) unreachable)
    )
    (core instance $i (instantiate $m
      (with "" (instance
        (export "g" (func $g))
        (export "s" (func $s))
        (export "task.return" (func $task.return))))))
    (func (export "run") async
      (canon lift (core func $i "run") async (callback (core func $i "cb"))))
  )
  (instance $a (instantiate $A (with "g" (func $c "g")) (with "s" (func $c "s"))))
  (export "run" (func $a "run"))
)

(assert_trap (invoke "run") "cannot block a synchronous task before returning")

;; Similarly, while a sync-typed call is blocked, a callback-lifted task in the
;; same instance can't run while another task holds the instance's exclusive
;; lock, so it isn't a candidate either.
;;
;; Here the sync-typed `$C.s` sync-calls the async-typed `$D.y`, which yields
;; during its initial run, so `$C.s` blocks. The candidates in `$C` are `$C.g`
;; and `$C.h`, both of which are yielding. `$C.h` keeps yielding for a while,
;; but `$C.g`'s callback, which holds `$C`'s exclusive lock, sync-calls `$D.y`
;; too, and blocks. At that point `$C.h` can't run since it needs the lock,
;; and `$C.s` and `$C.g` are waiting for `$D`, which may not run, so there are
;; no candidates and the call traps.
(component
  (component $D
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "task.return" (func $task.return))
      (func (export "y") (result i32) (i32.const 1)) ;; YIELD
      (func (export "y-cb") (param i32 i32 i32) (result i32)
        (call $task.return)
        (i32.const 0))) ;; EXIT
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
        (i32.const 1)) ;; YIELD
      (func (export "g-cb") (param i32 i32 i32) (result i32)
        (call $y)
        (i32.const 0)) ;; EXIT
      (func (export "h") (result i32)
        (call $task.return)
        (i32.const 1)) ;; YIELD
      (func (export "h-cb") (param i32 i32 i32) (result i32)
        (global.set $n (i32.add (global.get $n) (i32.const 1)))
        (if (result i32) (i32.lt_u (global.get $n) (i32.const 100))
          (then (i32.const 1)) ;; YIELD
          (else (i32.const 0)))) ;; EXIT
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
    (core func $g (canon lower (func $g) async (memory (core memory $libc "mem"))))
    (core func $h (canon lower (func $h) async (memory (core memory $libc "mem"))))
    (core func $s (canon lower (func $s)))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "g" (func $g (result i32)))
      (import "" "h" (func $h (result i32)))
      (import "" "s" (func $s))
      (import "" "task.return" (func $task.return))
      (func (export "run") (result i32)
        (if (i32.ne (call $g) (i32.const 2)) (then unreachable)) ;; RETURNED
        (if (i32.ne (call $h) (i32.const 2)) (then unreachable)) ;; RETURNED
        (call $s)
        (call $task.return)
        (i32.const 0)) ;; EXIT
      (func (export "cb") (param i32 i32 i32) (result i32) unreachable)
    )
    (core instance $i (instantiate $m
      (with "" (instance
        (export "g" (func $g))
        (export "h" (func $h))
        (export "s" (func $s))
        (export "task.return" (func $task.return))))))
    (func (export "run") async
      (canon lift (core func $i "run") async (callback (core func $i "cb"))))
  )
  (instance $a (instantiate $A
    (with "g" (func $c "g"))
    (with "h" (func $c "h"))
    (with "s" (func $c "s"))))
  (export "run" (func $a "run"))
)

(assert_trap (invoke "run") "cannot block a synchronous task before returning")
