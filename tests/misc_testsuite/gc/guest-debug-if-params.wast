;;! gc = true
;;! flags = "-D guest-debug"

;; Regression test: with guest debugging, the debug tags in the consequent of
;; an `if` with parameters described the `else` block's copy of the parameters
;; as live operands once the consequent had popped its own copy. Their debug
;; state slots may by then hold other values, which a GC would trace as roots.

(module
  (type $bytes (array (mut i8)))
  (type $a (array (mut i64)))
  (type $s (struct (field i32)))

  (global $a (ref $a) (array.new_default $a (i32.const 4)))

  (func $gc (local $n i32)
    (local.set $n (i32.const 40))
    (loop $l
      (drop (array.new_default $bytes (i32.const 8000)))
      (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1))))))

  ;; An integer is stored in the slot of the popped second parameter, which
  ;; must not be traced as a GC reference.
  (func (export "int-in-popped-param-slot")
    (ref.null any)
    (ref.null any)
    (if (param anyref anyref) (i32.const 1)
      (then
        (drop)
        (i32.const 32)
        (drop)
        (drop)
        (call $gc))
      (else (drop) (drop))))

  (func (export "len") (result i32)
    (array.len (global.get $a)))

  ;; A reference whose slot is not traced in the first call must not be
  ;; traced (as a stale reference) in the second either.
  (func (export "stale-ref-in-popped-param-slot") (result i64)
    (local $zeros (ref $a)) (local $i i32) (local $sum i64)
    (drop (array.new $a (i64.const 0) (i32.const 100)))
    (i32.const 7)
    (struct.new $s (i32.const 1))
    (local.set $zeros (array.new $a (i64.const 0) (i32.const 1000)))
    (i32.const 1)
    (if (param i32 (ref $s))
      (then
        (drop)
        (call $gc)
        (drop)
        (call $gc))
      (else (drop) (drop)))
    (loop $l
      (local.set $sum
        (i64.add
          (local.get $sum)
          (array.get $a (local.get $zeros) (local.get $i))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (i32.const 1000))))
    (local.get $sum))

  (func $sum2 (param (ref $s) (ref $s)) (result i32)
    (i32.add
      (i32.mul (struct.get $s 0 (local.get 0)) (i32.const 10))
      (struct.get $s 0 (local.get 1))))

  (func $sum3 (param (ref $s) (ref $s) (ref $s)) (result i32)
    (i32.add
      (i32.mul (struct.get $s 0 (local.get 0)) (i32.const 100))
      (call $sum2 (local.get 1) (local.get 2))))

  ;; The `else` block's parameters must still be traced (and updated) across
  ;; a GC, in both branches and in nested `if`s.
  (func (export "params-across-gc") (param i32 i32) (result i32)
    (struct.new $s (i32.const 1))
    (struct.new $s (i32.const 2))
    (if (param (ref $s) (ref $s)) (result i32) (local.get 0)
      (then
        (call $gc)
        (call $sum2))
      (else
        (call $gc)
        (struct.new $s (i32.const 3))
        (if (param (ref $s) (ref $s)) (result (ref $s) (ref $s)) (local.get 1)
          (then
            (drop)
            (call $gc)
            (struct.new $s (i32.const 4)))
          (else
            (call $gc)))
        (call $gc)
        (call $sum3)))))

(invoke "int-in-popped-param-slot")
(assert_return (invoke "len") (i32.const 4))
(assert_return (invoke "stale-ref-in-popped-param-slot") (i64.const 0))
(assert_return (invoke "params-across-gc" (i32.const 1) (i32.const 0)) (i32.const 12))
(assert_return (invoke "params-across-gc" (i32.const 0) (i32.const 1)) (i32.const 124))
(assert_return (invoke "params-across-gc" (i32.const 0) (i32.const 0)) (i32.const 123))
