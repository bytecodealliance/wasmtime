;;! component_model_async = true
;;! component_model_threading = true

;; Regression tests for issue #15527: when a sync-to-sync call exits while a
;; `next_switch_item` is pending (because the sync callee suspended and was
;; resumed from a call chain that yielded to a subtask), `exit_guest_sync_call`
;; must yield its fiber so that the pending switch chain runs before the sync
;; call's caller resumes, rather than leaving `switch_item` set while guest code
;; continues running.

;; Case 1: `$D.run` sync-calls `$I.s`; `s` suspends to `e`; `e` sync-calls `w`;
;; `w` sync-calls `$I.x`; `x` resumes `s` via `thread.yield-then-resume`. After
;; `s` returns, `$D.run` resumes a suspended thread (`dt`) via
;; `thread.yield-then-resume`, which previously hit
;; `BUG: switch item already set` in `schedule_suspended_thread`.
(component
  (core module $shim
    (type $v (func))
    (table (export "t") 1 funcref)
    (func (export "w") (call_indirect (type $v) (i32.const 0))))
  (core instance $shim (instantiate $shim))
  (func $w async (canon lift (core func $shim "w")))

  (component $I
    (import "w" (func $w async))
    (core module $libc (table (export "table") 1 funcref))
    (core instance $libc (instantiate $libc))
    (core type $start (func (param i32)))
    (core func $new (canon thread.new-indirect $start (core table $libc "table")))
    (core func $index (canon thread.index))
    (core func $suspend-to (canon thread.suspend-then-resume))
    (core func $yield-to (canon thread.yield-then-resume))
    (core func $w (canon lower (func $w)))
    (core module $m
      (import "libc" "table" (table $table 1 funcref))
      (import "" "new" (func $new (param i32 i32) (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "suspend-to" (func $suspend-to (param i32) (result i32)))
      (import "" "yield-to" (func $yield-to (param i32) (result i32)))
      (import "" "w" (func $w))
      (global $s (mut i32) (i32.const 0))
      (func $e (param i32) (call $w))
      (elem (table $table) (i32.const 0) func $e)
      (func (export "s")
        (global.set $s (call $index))
        (drop (call $suspend-to (call $new (i32.const 0) (i32.const 0)))))
      (func (export "x")
        (drop (call $yield-to (global.get $s)))))
    (core instance $i (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "new" (func $new))
        (export "index" (func $index))
        (export "suspend-to" (func $suspend-to))
        (export "yield-to" (func $yield-to))
        (export "w" (func $w))))))
    (func (export "s") (canon lift (core func $i "s")))
    (func (export "x") async (canon lift (core func $i "x"))))
  (instance $i (instantiate $I (with "w" (func $w))))

  (core func $x (canon lower (func $i "x")))
  (core module $fill
    (import "" "t" (table 1 funcref))
    (import "" "x" (func $x))
    (elem (table 0) (i32.const 0) func $x))
  (core instance (instantiate $fill
    (with "" (instance (export "t" (table $shim "t")) (export "x" (func $x))))))

  (component $D
    (import "s" (func $s))
    (core module $libc (table (export "table") 1 funcref))
    (core instance $libc (instantiate $libc))
    (core type $start (func (param i32)))
    (core func $new (canon thread.new-indirect $start (core table $libc "table")))
    (core func $index (canon thread.index))
    (core func $suspend-to (canon thread.suspend-then-resume))
    (core func $yield-to (canon thread.yield-then-resume))
    (core func $s (canon lower (func $s)))
    (core module $m
      (import "libc" "table" (table $table 1 funcref))
      (import "" "new" (func $new (param i32 i32) (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "suspend-to" (func $suspend-to (param i32) (result i32)))
      (import "" "yield-to" (func $yield-to (param i32) (result i32)))
      (import "" "s" (func $s))
      (global $run (mut i32) (i32.const 0))
      (func $dt (param i32) (drop (call $suspend-to (global.get $run))))
      (elem (table $table) (i32.const 0) func $dt)
      (func (export "run")
        (local $dt i32)
        (global.set $run (call $index))
        (local.set $dt (call $new (i32.const 0) (i32.const 0)))
        (drop (call $suspend-to (local.get $dt)))
        (call $s)
        (drop (call $yield-to (local.get $dt)))))
    (core instance $m (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "new" (func $new))
        (export "index" (func $index))
        (export "suspend-to" (func $suspend-to))
        (export "yield-to" (func $yield-to))
        (export "s" (func $s))))))
    (func (export "run") (canon lift (core func $m "run"))))
  (instance $d (instantiate $D (with "s" (func $i "s"))))
  (export "run" (func $d "run")))

(assert_return (invoke "run"))

;; Case 2: Same sync-exit path, followed by an async-lowered call in `$D.run`,
;; which previously hit `BUG: switch item already set` in `set_switch_item`.
(component
  (core module $shim
    (type $v (func))
    (table (export "t") 1 funcref)
    (func (export "w") (call_indirect (type $v) (i32.const 0))))
  (core instance $shim (instantiate $shim))
  (func $w async (canon lift (core func $shim "w")))

  (component $I
    (import "w" (func $w async))
    (core module $libc (table (export "table") 1 funcref))
    (core instance $libc (instantiate $libc))
    (core type $start (func (param i32)))
    (core func $new (canon thread.new-indirect $start (core table $libc "table")))
    (core func $index (canon thread.index))
    (core func $suspend-to (canon thread.suspend-then-resume))
    (core func $yield-to (canon thread.yield-then-resume))
    (core func $w (canon lower (func $w)))
    (core module $m
      (import "libc" "table" (table $table 1 funcref))
      (import "" "new" (func $new (param i32 i32) (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "suspend-to" (func $suspend-to (param i32) (result i32)))
      (import "" "yield-to" (func $yield-to (param i32) (result i32)))
      (import "" "w" (func $w))
      (global $s (mut i32) (i32.const 0))
      (global $called (mut i32) (i32.const 0))
      (func $e (param i32) (call $w))
      (elem (table $table) (i32.const 0) func $e)
      (func (export "s")
        (global.set $s (call $index))
        (drop (call $suspend-to (call $new (i32.const 0) (i32.const 0)))))
      (func (export "x")
        (if (i32.eqz (global.get $called))
          (then
            (global.set $called (i32.const 1))
            (drop (call $yield-to (global.get $s)))))))
    (core instance $i (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "new" (func $new))
        (export "index" (func $index))
        (export "suspend-to" (func $suspend-to))
        (export "yield-to" (func $yield-to))
        (export "w" (func $w))))))
    (func (export "s") (canon lift (core func $i "s")))
    (func (export "x") async (canon lift (core func $i "x"))))
  (instance $i (instantiate $I (with "w" (func $w))))

  (core func $x (canon lower (func $i "x")))
  (core module $fill
    (import "" "t" (table 1 funcref))
    (import "" "x" (func $x))
    (elem (table 0) (i32.const 0) func $x))
  (core instance (instantiate $fill
    (with "" (instance (export "t" (table $shim "t")) (export "x" (func $x))))))

  (component $D
    (import "s" (func $s))
    (import "x" (func $x async))
    (core module $libc (memory (export "mem") 1))
    (core instance $libc (instantiate $libc))
    (core func $s (canon lower (func $s)))
    (core func $x (canon lower (func $x) async (memory (core memory $libc "mem"))))
    (core module $m
      (import "" "s" (func $s))
      (import "" "x" (func $x (result i32)))
      (func (export "run")
        (call $s)
        (drop (call $x))))
    (core instance $m (instantiate $m
      (with "" (instance (export "s" (func $s)) (export "x" (func $x))))))
    (func (export "run") (canon lift (core func $m "run"))))
  (instance $d (instantiate $D (with "s" (func $i "s")) (with "x" (func $i "x"))))
  (export "run" (func $d "run")))

(assert_return (invoke "run"))

;; Case 3: Execution ordering and preserving a non-empty caller
;; `next_switch_item`. `$Outer.main` async-calls `$D.run` (setting
;; `next_switch_item` to `$Outer`), `$D.run` sync-calls `$I.s`, and `w`
;; async-calls `$I.x`. When `s` exits, `w` must run (logging 1) and return to
;; `e` (logging 2) before `$D.run` resumes (logging 3) and returns `RETURNED`
;; to `$Outer`.
(component
  (component $Log
    (core module $log
      (global $v (mut i32) (i32.const 0))
      (func (export "push") (param $d i32)
        (global.set $v (i32.add (i32.mul (global.get $v) (i32.const 10)) (local.get $d))))
      (func (export "get") (result i32) (global.get $v)))
    (core instance $log (instantiate $log))
    (func (export "push") (param "d" u32) (canon lift (core func $log "push")))
    (func (export "get") (result u32) (canon lift (core func $log "get"))))
  (instance $log (instantiate $Log))
  (alias export $log "push" (func $push))
  (alias export $log "get" (func $get))

  (core module $shim
    (type $a (func (result i32)))
    (import "" "push" (func $push (param i32)))
    (table (export "t") 1 funcref)
    (func (export "w")
      (local $r i32)
      (local.set $r (call_indirect (type $a) (i32.const 0)))
      (if (i32.ne (i32.and (local.get $r) (i32.const 0xf)) (i32.const 1 (; STARTED ;)))
        (then unreachable))
      (call $push (i32.const 1))))
  (core func $shim_push (canon lower (func $push)))
  (core instance $shim (instantiate $shim (with "" (instance
    (export "push" (func $shim_push))))))
  (func $w async (canon lift (core func $shim "w")))

  (component $I
    (import "w" (func $w async))
    (import "push" (func $push (param "d" u32)))
    (core module $libc (table (export "table") 1 funcref))
    (core instance $libc (instantiate $libc))
    (core type $start (func (param i32)))
    (core func $new (canon thread.new-indirect $start (core table $libc "table")))
    (core func $index (canon thread.index))
    (core func $suspend-to (canon thread.suspend-then-resume))
    (core func $yield-to (canon thread.yield-then-resume))
    (core func $w (canon lower (func $w)))
    (core func $push (canon lower (func $push)))
    (core module $m
      (import "libc" "table" (table $table 1 funcref))
      (import "" "new" (func $new (param i32 i32) (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "suspend-to" (func $suspend-to (param i32) (result i32)))
      (import "" "yield-to" (func $yield-to (param i32) (result i32)))
      (import "" "w" (func $w))
      (import "" "push" (func $push (param i32)))
      (global $s (mut i32) (i32.const 0))
      (func $e (param i32)
        (call $w)
        (call $push (i32.const 2)))
      (elem (table $table) (i32.const 0) func $e)
      (func (export "s")
        (global.set $s (call $index))
        (drop (call $suspend-to (call $new (i32.const 0) (i32.const 0)))))
      (func (export "x")
        (drop (call $yield-to (global.get $s))))
      (func (export "noop")))
    (core instance $i (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "new" (func $new))
        (export "index" (func $index))
        (export "suspend-to" (func $suspend-to))
        (export "yield-to" (func $yield-to))
        (export "w" (func $w))
        (export "push" (func $push))))))
    (func (export "s") (canon lift (core func $i "s")))
    (func (export "x") async (canon lift (core func $i "x")))
    (func (export "noop") async (canon lift (core func $i "noop"))))
  (instance $i (instantiate $I (with "w" (func $w)) (with "push" (func $push))))

  (core func $x (canon lower (func $i "x") async))
  (core module $fill
    (import "" "t" (table 1 funcref))
    (import "" "x" (func $x (result i32)))
    (elem (table 0) (i32.const 0) func $x))
  (core instance (instantiate $fill
    (with "" (instance (export "t" (table $shim "t")) (export "x" (func $x))))))

  (component $D
    (import "s" (func $s))
    (import "noop" (func $noop async))
    (import "push" (func $push (param "d" u32)))
    (core func $s (canon lower (func $s)))
    (core func $noop (canon lower (func $noop) async))
    (core func $push (canon lower (func $push)))
    (core module $m
      (import "" "s" (func $s))
      (import "" "noop" (func $noop (result i32)))
      (import "" "push" (func $push (param i32)))
      (func (export "run")
        (call $s)
        (call $push (i32.const 3))
        (if (i32.ne (i32.and (call $noop) (i32.const 0xf)) (i32.const 0 (; STARTING ;)))
          (then unreachable))))
    (core instance $m (instantiate $m
      (with "" (instance
        (export "s" (func $s))
        (export "noop" (func $noop))
        (export "push" (func $push))))))
    (func (export "run") async (canon lift (core func $m "run"))))
  (instance $d (instantiate $D
    (with "s" (func $i "s"))
    (with "noop" (func $i "noop"))
    (with "push" (func $push))))

  (component $Outer
    (import "run" (func $run async))
    (import "get" (func $get (result u32)))
    (core func $run (canon lower (func $run) async))
    (core func $get (canon lower (func $get)))
    (core module $m
      (import "" "run" (func $run (result i32)))
      (import "" "get" (func $get (result i32)))
      (func (export "main") (result i32)
        (if (i32.ne (call $run) (i32.const 2 (; RETURNED ;)))
          (then unreachable))
        (call $get)))
    (core instance $m (instantiate $m
      (with "" (instance (export "run" (func $run)) (export "get" (func $get))))))
    (func (export "main") async (result u32) (canon lift (core func $m "main"))))
  (instance $outer (instantiate $Outer (with "run" (func $d "run")) (with "get" (func $get))))
  (export "main" (func $outer "main")))

(assert_return (invoke "main") (u32.const 123))

;; Case 4: Trapping while the sync caller fiber is parked in
;; `deferred_sync_returns` must cleanly dispose the parked fiber on store drop.
(component
  (core module $shim
    (type $a (func (result i32)))
    (table (export "t") 1 funcref)
    (func (export "w")
      (drop (call_indirect (type $a) (i32.const 0)))
      unreachable))
  (core instance $shim (instantiate $shim))
  (func $w async (canon lift (core func $shim "w")))

  (component $I
    (import "w" (func $w async))
    (core module $libc (table (export "table") 1 funcref))
    (core instance $libc (instantiate $libc))
    (core type $start (func (param i32)))
    (core func $new (canon thread.new-indirect $start (core table $libc "table")))
    (core func $index (canon thread.index))
    (core func $suspend-to (canon thread.suspend-then-resume))
    (core func $yield-to (canon thread.yield-then-resume))
    (core func $w (canon lower (func $w)))
    (core module $m
      (import "libc" "table" (table $table 1 funcref))
      (import "" "new" (func $new (param i32 i32) (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "suspend-to" (func $suspend-to (param i32) (result i32)))
      (import "" "yield-to" (func $yield-to (param i32) (result i32)))
      (import "" "w" (func $w))
      (global $s (mut i32) (i32.const 0))
      (func $e (param i32) (call $w))
      (elem (table $table) (i32.const 0) func $e)
      (func (export "s")
        (global.set $s (call $index))
        (drop (call $suspend-to (call $new (i32.const 0) (i32.const 0)))))
      (func (export "x")
        (drop (call $yield-to (global.get $s)))))
    (core instance $i (instantiate $m
      (with "libc" (instance $libc))
      (with "" (instance
        (export "new" (func $new))
        (export "index" (func $index))
        (export "suspend-to" (func $suspend-to))
        (export "yield-to" (func $yield-to))
        (export "w" (func $w))))))
    (func (export "s") (canon lift (core func $i "s")))
    (func (export "x") async (canon lift (core func $i "x"))))
  (instance $i (instantiate $I (with "w" (func $w))))

  (core func $x (canon lower (func $i "x") async))
  (core module $fill
    (import "" "t" (table 1 funcref))
    (import "" "x" (func $x (result i32)))
    (elem (table 0) (i32.const 0) func $x))
  (core instance (instantiate $fill
    (with "" (instance (export "t" (table $shim "t")) (export "x" (func $x))))))

  (component $D
    (import "s" (func $s))
    (core func $s (canon lower (func $s)))
    (core module $m
      (import "" "s" (func $s))
      (func (export "run") (call $s)))
    (core instance $m (instantiate $m
      (with "" (instance (export "s" (func $s))))))
    (func (export "run") (canon lift (core func $m "run"))))
  (instance $d (instantiate $D (with "s" (func $i "s"))))
  (export "run" (func $d "run")))

(assert_trap (invoke "run") "unreachable")
