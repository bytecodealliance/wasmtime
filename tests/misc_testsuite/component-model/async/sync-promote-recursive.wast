;;! component_model_async = true
;;! component_model_threading = true

;; Check that recursive, sync-typed, suspending calls in successive instances
;; works.
(component
  (component $leaf
    (core module $m (func (export "f")))
    (core instance $i (instantiate $m))
    (func (export "f") (canon lift (core func $i "f"))))
  
  (component $inner
    (import "f" (func $f))
             
    (core module $table
      (table (export "t") 2 funcref))

    (core instance $table (instantiate $table))
    
    (core module $m
      (import "table" "t" (table 1 funcref))
      (import "" "thread.new-indirect" (func $thread.new-indirect (param i32 i32) (result i32)))
      (import "" "thread.resume-later" (func $thread.resume-later (param i32)))
      (import "" "thread.yield" (func $thread.yield (result i32)))
      (import "" "f" (func $f))
      (func $run (param i32) (call $f))
      (elem (i32.const 0) func $run)
      (func (export "f")
        (call $thread.resume-later (call $thread.new-indirect (i32.const 0) (i32.const 0)))
        (drop (call $thread.yield))))

    (core type $run-type (func (param i32)))
    (core func $thread.new-indirect (canon thread.new-indirect $run-type (core table $table "t")))
    (core func $thread.resume-later (canon thread.resume-later))
    (core func $thread.yield (canon thread.yield))
    (core func $f-lowered (canon lower (func $f)))

    (core instance $i (instantiate $m
      (with "table" (instance $table))
      (with "" (instance
        (export "thread.new-indirect" (func $thread.new-indirect))
        (export "thread.resume-later" (func $thread.resume-later))
        (export "thread.yield" (func $thread.yield))
        (export "f" (func $f-lowered))))))

    (func (export "f") (canon lift (core func $i "f"))))

  (instance $leaf (instantiate $leaf))
  (instance $inner-1 (instantiate $inner (with "f" (func $leaf "f"))))
  (instance $inner-2 (instantiate $inner (with "f" (func $inner-1 "f"))))
  (instance $inner-3 (instantiate $inner (with "f" (func $inner-2 "f"))))

  (func (export "f") (alias export $inner-3 "f")))

(assert_return (invoke "f"))
