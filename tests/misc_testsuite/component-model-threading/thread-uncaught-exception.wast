;;! component_model_async = true
;;! component_model_threading = true
;;! exceptions = true

;; An exception escaping a thread start function traps, like one escaping an
;; exported function.
(component definition $C
  (core module $libc (table (export "t") 1 funcref))
  (core instance $libc (instantiate $libc))
  (core type $start-ty (func (param i32)))
  (core func $new (canon thread.new-indirect $start-ty (core table $libc "t")))
  (core func $yield-then-resume (canon thread.yield-then-resume))
  (core func $resume-later (canon thread.resume-later))
  (core func $yield (canon thread.yield))
  (core module $m
    (import "" "new" (func $new (param i32 i32) (result i32)))
    (import "" "yield-then-resume" (func $yield-then-resume (param i32) (result i32)))
    (import "" "resume-later" (func $resume-later (param i32)))
    (import "" "yield" (func $yield (result i32)))
    (import "libc" "t" (table $t 1 funcref))
    (tag $e)
    (func $child (param i32) (throw $e))
    (elem (table $t) (i32.const 0) func $child)

    (func (export "implicit") (throw $e))
    (func (export "explicit-switch")
      (drop (call $yield-then-resume (call $new (i32.const 0) (i32.const 0)))))
    (func (export "explicit-later")
      (call $resume-later (call $new (i32.const 0) (i32.const 0)))
      (drop (call $yield)))
  )
  (core instance $i (instantiate $m
    (with "" (instance
      (export "new" (func $new))
      (export "yield-then-resume" (func $yield-then-resume))
      (export "resume-later" (func $resume-later))
      (export "yield" (func $yield))))
    (with "libc" (instance $libc))))
  (func (export "implicit") async (canon lift (core func $i "implicit")))
  (func (export "explicit-switch") async (canon lift (core func $i "explicit-switch")))
  (func (export "explicit-later") async (canon lift (core func $i "explicit-later")))
)

(component instance $A $C)
(assert_trap (invoke "implicit") "uncaught exception propagated out of component")
(component instance $A $C)
(assert_trap (invoke "explicit-switch") "uncaught exception propagated out of component")
(component instance $A $C)
(assert_trap (invoke "explicit-later") "uncaught exception propagated out of component")
