;;! reference_types = true
;;! bulk_memory = true

(module
  (table $t 10 funcref)
  (elem func $f $f $f)
  (func $f)

  (func (export "copy") (param i32 i32) (result i32)
    (local.get 0)
    (table.copy (i32.const 0) (i32.const 0) (local.get 1)))

  (func (export "fill") (param i32 i32 i32 i32 i32 i32) (result i32)
    (local.get 0)
    (local.get 1)
    (local.get 2)
    (local.get 3)
    (local.get 4)
    (table.fill (i32.const 0) (ref.null func) (local.get 5))
    (i32.add)
    (i32.add)
    (i32.add)
    (i32.add))

  (func (export "init") (param i32 i32 i32 i32 i32 i32) (result i32)
    (local.get 0)
    (local.get 1)
    (local.get 2)
    (local.get 3)
    (local.get 4)
    (table.init 0 (i32.const 0) (i32.const 0) (local.get 5))
    (i32.add)
    (i32.add)
    (i32.add)
    (i32.add)))

(assert_return (invoke "copy" (i32.const 42) (i32.const 0)) (i32.const 42))
(assert_return (invoke "copy" (i32.const 42) (i32.const 1)) (i32.const 42))
(assert_return (invoke "copy" (i32.const 42) (i32.const 2)) (i32.const 42))
(assert_return (invoke "copy" (i32.const 42) (i32.const 3)) (i32.const 42))

(assert_return
  (invoke "fill" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 0))
  (i32.const 5))
(assert_return
  (invoke "fill" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1))
  (i32.const 5))
(assert_return
  (invoke "fill" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 2))
  (i32.const 5))
(assert_return
  (invoke "fill" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 3))
  (i32.const 5))

(assert_return
  (invoke "init" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 0))
  (i32.const 5))
(assert_return
  (invoke "init" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1))
  (i32.const 5))
(assert_return
  (invoke "init" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 2))
  (i32.const 5))
(assert_return
  (invoke "init" (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 3))
  (i32.const 5))
