;;! component_model_async = true
;;! component_model_threading = true

;; Negative coverage for component-model threading trap conditions:
;; - Each resume/promote built-in traps for an unknown thread handle and when
;;   targeting the current thread.
;; - Calling `thread.resume-later` twice on the same new thread traps on the
;;   second call: the first call made it ready, but it is not suspended.
;; - `thread.new-indirect` traps when its function-table index equals the
;;   table's size.
;; - A synchronous `thread.suspend` traps when there is no other ready thread
;;   to run.
(component definition $thread-target-traps
  (core module $libc
    (table (export "t") 1 funcref))
  (core instance $libc (instantiate $libc))
  (core type $start-ty (func (param i32)))
  (core func $thread.new-indirect
    (canon thread.new-indirect $start-ty (core table $libc "t")))
  (core func $thread.index (canon thread.index))
  (core func $thread.resume-later (canon thread.resume-later))
  (core func $thread.suspend-then-resume (canon thread.suspend-then-resume))
  (core func $thread.yield-then-resume (canon thread.yield-then-resume))
  (core func $thread.suspend-then-promote (canon thread.suspend-then-promote))
  (core func $thread.yield-then-promote (canon thread.yield-then-promote))
  (core func $thread.suspend (canon thread.suspend))

  (core module $m
    (import "" "thread.new-indirect"
      (func $thread.new-indirect (param i32 i32) (result i32)))
    (import "" "thread.index" (func $thread.index (result i32)))
    (import "" "thread.resume-later" (func $thread-resume-later (param i32)))
    (import "" "thread.suspend-then-resume"
      (func $thread-suspend-then-resume (param i32) (result i32)))
    (import "" "thread.yield-then-resume"
      (func $thread-yield-then-resume (param i32) (result i32)))
    (import "" "thread.suspend-then-promote"
      (func $thread-suspend-then-promote (param i32) (result i32)))
    (import "" "thread.yield-then-promote"
      (func $thread-yield-then-promote (param i32) (result i32)))
    (import "" "thread.suspend" (func $thread.suspend (result i32)))
    (import "libc" "t" (table $table 1 funcref))

    (func $start (param i32))
    (elem (table $table) (i32.const 0) func $start)

    (func (export "resume-later-invalid")
      (call $thread-resume-later (i32.const 1234567)))
    (func (export "resume-later-self")
      (call $thread-resume-later (call $thread.index)))
    (func (export "suspend-then-resume-invalid")
      (drop (call $thread-suspend-then-resume (i32.const 1234567))))
    (func (export "suspend-then-resume-self")
      (drop (call $thread-suspend-then-resume (call $thread.index))))
    (func (export "yield-then-resume-invalid")
      (drop (call $thread-yield-then-resume (i32.const 1234567))))
    (func (export "yield-then-resume-self")
      (drop (call $thread-yield-then-resume (call $thread.index))))
    (func (export "suspend-then-promote-invalid")
      (drop (call $thread-suspend-then-promote (i32.const 1234567))))
    (func (export "suspend-then-promote-self")
      (drop (call $thread-suspend-then-promote (call $thread.index))))
    (func (export "yield-then-promote-invalid")
      (drop (call $thread-yield-then-promote (i32.const 1234567))))
    (func (export "yield-then-promote-self")
      (drop (call $thread-yield-then-promote (call $thread.index))))

    (func (export "resume-later-not-suspended")
      (local $thread i32)
      (local.set $thread
        (call $thread.new-indirect (i32.const 0) (i32.const 0)))
      (call $thread-resume-later (local.get $thread))
      (call $thread-resume-later (local.get $thread)))
    (func (export "new-indirect-out-of-bounds")
      (drop (call $thread.new-indirect (i32.const 1) (i32.const 0))))
    (func (export "sync-suspend")
      (drop (call $thread.suspend))))

  (core instance $i (instantiate $m
    (with "" (instance
      (export "thread.new-indirect" (func $thread.new-indirect))
      (export "thread.index" (func $thread.index))
      (export "thread.resume-later" (func $thread.resume-later))
      (export "thread.suspend-then-resume" (func $thread.suspend-then-resume))
      (export "thread.yield-then-resume" (func $thread.yield-then-resume))
      (export "thread.suspend-then-promote" (func $thread.suspend-then-promote))
      (export "thread.yield-then-promote" (func $thread.yield-then-promote))
      (export "thread.suspend" (func $thread.suspend))))
    (with "libc" (instance $libc))))

  (func (export "resume-later-invalid") async
    (canon lift (core func $i "resume-later-invalid")))
  (func (export "resume-later-self") async
    (canon lift (core func $i "resume-later-self")))
  (func (export "suspend-then-resume-invalid") async
    (canon lift (core func $i "suspend-then-resume-invalid")))
  (func (export "suspend-then-resume-self") async
    (canon lift (core func $i "suspend-then-resume-self")))
  (func (export "yield-then-resume-invalid") async
    (canon lift (core func $i "yield-then-resume-invalid")))
  (func (export "yield-then-resume-self") async
    (canon lift (core func $i "yield-then-resume-self")))
  (func (export "suspend-then-promote-invalid") async
    (canon lift (core func $i "suspend-then-promote-invalid")))
  (func (export "suspend-then-promote-self") async
    (canon lift (core func $i "suspend-then-promote-self")))
  (func (export "yield-then-promote-invalid") async
    (canon lift (core func $i "yield-then-promote-invalid")))
  (func (export "yield-then-promote-self") async
    (canon lift (core func $i "yield-then-promote-self")))
  (func (export "resume-later-not-suspended") async
    (canon lift (core func $i "resume-later-not-suspended")))
  (func (export "new-indirect-out-of-bounds") async
    (canon lift (core func $i "new-indirect-out-of-bounds")))
  (func (export "sync-suspend")
    (canon lift (core func $i "sync-suspend"))))

(component instance $invalid-resume-later $thread-target-traps)
(assert_trap (invoke "resume-later-invalid") "unknown handle index")
(component instance $self-resume-later $thread-target-traps)
(assert_trap (invoke "resume-later-self") "cannot resume thread which is not suspended")

(component instance $invalid-suspend-then-resume $thread-target-traps)
(assert_trap (invoke "suspend-then-resume-invalid") "unknown handle index")
(component instance $self-suspend-then-resume $thread-target-traps)
(assert_trap (invoke "suspend-then-resume-self") "cannot resume thread which is not suspended")

(component instance $invalid-yield-then-resume $thread-target-traps)
(assert_trap (invoke "yield-then-resume-invalid") "unknown handle index")
(component instance $self-yield-then-resume $thread-target-traps)
(assert_trap (invoke "yield-then-resume-self") "cannot resume thread which is not suspended")

(component instance $invalid-suspend-then-promote $thread-target-traps)
(assert_trap (invoke "suspend-then-promote-invalid") "unknown handle index")
(component instance $self-suspend-then-promote $thread-target-traps)
(assert_trap (invoke "suspend-then-promote-self") "cannot resume thread which is not suspended")

(component instance $invalid-yield-then-promote $thread-target-traps)
(assert_trap (invoke "yield-then-promote-invalid") "unknown handle index")
(component instance $self-yield-then-promote $thread-target-traps)
(assert_trap (invoke "yield-then-promote-self") "cannot resume thread which is not suspended")

(component instance $not-suspended $thread-target-traps)
(assert_trap (invoke "resume-later-not-suspended") "cannot resume thread which is not suspended")

(component instance $out-of-bounds $thread-target-traps)
(assert_trap (invoke "new-indirect-out-of-bounds") "out of bounds")

(component instance $sync-suspend $thread-target-traps)
(assert_trap (invoke "sync-suspend") "cannot block a synchronous task")
