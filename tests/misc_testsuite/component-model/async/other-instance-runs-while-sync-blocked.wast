;;! component_model_async = true

;; While a sync-typed task is blocked, per the spec's `canon_lift` only threads
;; already registered in its instance may run:
;;
;;   while task.state != Task.State.RESOLVED:
;;     candidates = { t for t in inst.threads if t.ready() }
;;     trap_if(not candidates)
;;     random.choice(list(candidates)).resume()
;;
;; Here `$R.run` starts `$C.g` (a callback task which yields a few times) and
;; then synchronously calls sync-typed `$C.s`, which synchronously calls
;; `$D.x`, which waits on a future. `$C.s` is now blocked, and the only
;; candidate in `$C` is `$C.g`. On its second run `$C.g` writes the future,
;; making `$D.x` ready, but `$D.x` is in `$D`, so it's not a candidate. On its
;; third run `$C.g` exits, leaving no candidates, so this traps.
;;
;; Wasmtime instead sends a callback's `YIELD` back to the general event loop,
;; which runs `$D.x`, unblocking `$C.s` before `$C.g` exits.
(component
  (component $D
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (type $fut (future u32))
    (core func $future.read
      (canon future.read $fut async (memory (core memory $libc "mem"))))
    (core func $waitable-set.new (canon waitable-set.new))
    (core func $waitable.join (canon waitable.join))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "future.read"
        (func $future.read (param i32 i32) (result i32)))
      (import "" "waitable-set.new" (func $waitable-set.new (result i32)))
      (import "" "waitable.join" (func $waitable.join (param i32 i32)))
      (import "" "task.return" (func $task.return))
      (func (export "x") (param $f i32) (result i32)
        (local $s i32)
        (if (i32.ne (call $future.read (local.get $f) (i32.const 0))
              (i32.const -1 (; BLOCKED ;)))
          (then unreachable))
        (local.set $s (call $waitable-set.new))
        (call $waitable.join (local.get $f) (local.get $s))
        ;; WAIT
        (i32.or (i32.shl (local.get $s) (i32.const 4)) (i32.const 2)))
      (func (export "x-cb") (param i32 i32 i32) (result i32)
        (call $task.return)
        (i32.const 0 (; EXIT ;))))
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
    (core func $future.write
      (canon future.write $fut async (memory (core memory $libc "mem"))))
    (core func $task.return (canon task.return))
    (core module $m
      (import "" "x" (func $x (param i32)))
      (import "" "future.new" (func $future.new (result i64)))
      (import "" "future.write"
        (func $future.write (param i32 i32) (result i32)))
      (import "" "task.return" (func $task.return))
      (global $w (mut i32) (i32.const 0))
      (global $round (mut i32) (i32.const 0))
      (func (export "g") (result i32)
        (call $task.return)
        (i32.const 1 (; YIELD ;)))
      (func (export "g-cb") (param i32 i32 i32) (result i32)
        (global.set $round (i32.add (global.get $round) (i32.const 1)))
        ;; round 1: just yield; round 2: unblock `$D.x`; round 3: exit
        (if (i32.eq (global.get $round) (i32.const 2))
          (then (drop (call $future.write (global.get $w) (i32.const 0)))))
        (if (result i32) (i32.lt_u (global.get $round) (i32.const 3))
          (then (i32.const 1 (; YIELD ;)))
          (else (i32.const 0 (; EXIT ;)))))
      (func (export "s")
        (local $tmp i64)
        (local.set $tmp (call $future.new))
        (global.set $w
          (i32.wrap_i64 (i64.shr_u (local.get $tmp) (i64.const 32))))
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

  (component $R
    (import "g" (func $g async))
    (import "s" (func $s))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $g
      (canon lower (func $g) async (memory (core memory $libc "mem"))))
    (core func $s (canon lower (func $s)))
    (core module $m
      (import "" "g" (func $g (result i32)))
      (import "" "s" (func $s))
      (func (export "run")
        (if (i32.ne (call $g) (i32.const 2 (; RETURNED ;)))
          (then unreachable))
        (call $s)))
    (core instance $i (instantiate $m
      (with "" (instance
        (export "g" (func $g))
        (export "s" (func $s))))))
    (func (export "run") async (canon lift (core func $i "run")))
  )
  (instance $r (instantiate $R
    (with "g" (func $c "g"))
    (with "s" (func $c "s"))))
  (export "run" (func $r "run"))
)

(assert_trap (invoke "run") "cannot block a synchronous task before returning")
