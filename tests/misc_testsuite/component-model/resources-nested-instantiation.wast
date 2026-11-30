;; Note that all cross-instance calls in these tests are between sibling
;; instances since calls between an instance and its ancestors trap with
;; "cannot enter component instance".

;; A component instantiated within itself has its own resources and tables
;; which are distinct from those of the outer instance. Here the inner `$Cast`
;; has `to = $a` and keeps an `own<$a>` in its own table. The index it returns
;; is not a valid `own<$b>` in the outer `$Cast`, so `give` must trap.
(component
  (core module $identity
    (func (export "f") (param i32) (result i32) (local.get 0)))

  ;; Defines `a` and hands out handles to it.
  (component $A
    (type $a (resource (rep i32)))
    (core func $new (canon resource.new $a))
    (core module $m
      (import "" "new" (func $new (param i32) (result i32)))
      (func (export "new") (result i32) (call $new (i32.const 42))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))))))
    (export $a' "a" (type $a))
    (func (export "new") (result (own $a')) (canon lift (core func $i "new"))))

  ;; Defines `b` and returns the rep of a borrowed `b`.
  (component $B
    (type $b (resource (rep i32)))
    (core instance $i (instantiate $identity))
    (export $b' "b" (type $b))
    (func (export "rep") (param "x" (borrow $b')) (result u32)
      (canon lift (core func $i "f"))))

  (component $Leaf
    (import "to" (type $to (sub resource)))
    (core instance $i (instantiate $identity))
    (func (export "keep") (param "x" (own $to)) (result u32)
      (canon lift (core func $i "f"))))

  (component $Cast
    (import "from" (type $from (sub resource)))
    (import "to" (type $to (sub resource)))
    ;; both `$Leaf` and `$Cast` itself have this type
    (import "child" (component $child
      (import "from" (type $from (sub resource)))
      (import "to" (type $to (sub resource)))
      (import "child" (component
        (import "to" (type $to (sub resource)))
        (export "keep" (func (param "x" (own $to)) (result u32)))))
      (export "keep" (func (param "x" (own $to)) (result u32)))))

    (core instance $i (instantiate $identity))
    (func (export "keep") (param "x" (own $to)) (result u32)
      (canon lift (core func $i "f")))
    (func (export "give") (param "x" u32) (result (own $to))
      (canon lift (core func $i "f")))

    ;; The child's `to` is our `from`, so its `keep` takes an `own<from>`.
    (instance $child (instantiate $child
      (with "from" (type $from))
      (with "to" (type $from))
      (with "child" (component $Leaf))))
    (export "child-keep" (func $child "keep")))

  ;; Passes an `own<a>` to the inner `$Cast`'s `keep`, then asks the outer
  ;; `$Cast` for an `own<b>` at the returned index.
  (component $U
    (import "a" (type $a (sub resource)))
    (import "b" (type $b (sub resource)))
    (import "new-a" (func $new-a (result (own $a))))
    (import "rep-b" (func $rep-b (param "x" (borrow $b)) (result u32)))
    (import "child-keep" (func $child-keep (param "x" (own $a)) (result u32)))
    (import "give" (func $give (param "x" u32) (result (own $b))))
    (core func $new-a (canon lower (func $new-a)))
    (core func $rep-b (canon lower (func $rep-b)))
    (core func $child-keep (canon lower (func $child-keep)))
    (core func $give (canon lower (func $give)))
    (core module $m
      (import "" "new-a" (func $new-a (result i32)))
      (import "" "rep-b" (func $rep-b (param i32) (result i32)))
      (import "" "child-keep" (func $child-keep (param i32) (result i32)))
      (import "" "give" (func $give (param i32) (result i32)))
      (func (export "run") (result i32)
        (call $rep-b (call $give (call $child-keep (call $new-a))))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new-a" (func $new-a))
      (export "rep-b" (func $rep-b))
      (export "child-keep" (func $child-keep))
      (export "give" (func $give))))))
    (func (export "run") (result u32) (canon lift (core func $i "run"))))

  (instance $a (instantiate $A))
  (instance $b (instantiate $B))
  (instance $cast (instantiate $Cast
    (with "from" (type $a "a"))
    (with "to" (type $b "b"))
    (with "child" (component $Cast))))
  (instance $u (instantiate $U
    (with "a" (type $a "a"))
    (with "b" (type $b "b"))
    (with "new-a" (func $a "new"))
    (with "rep-b" (func $b "rep"))
    (with "child-keep" (func $cast "child-keep"))
    (with "give" (func $cast "give"))))
  (export "run" (func $u "run")))

(assert_trap (invoke "run") "unknown handle index 1")

;; Same as above, but with a resource defined in the component that's
;; instantiated within itself. Each instance defines its own resource type, so
;; a handle created in the inner instance can't be dropped in the outer one.
(component
  (component $Leaf
    (core module $m
      (func (export "new") (result i32) (i32.const 0))
      (func (export "drop") (param i32)))
    (core instance $i (instantiate $m))
    (func (export "new") (result u32) (canon lift (core func $i "new")))
    (func (export "drop") (param "x" u32) (canon lift (core func $i "drop"))))

  (component $C
    ;; both `$Leaf` and `$C` itself have this type
    (import "child" (component $child
      (import "child" (component
        (export "new" (func (result u32)))
        (export "drop" (func (param "x" u32)))))
      (export "new" (func (result u32)))
      (export "drop" (func (param "x" u32)))))

    (type $r (resource (rep i32)))
    (core func $new (canon resource.new $r))
    (core func $drop (canon resource.drop $r))
    (core module $m
      (import "" "new" (func $new (param i32) (result i32)))
      (import "" "drop" (func $drop (param i32)))
      (func (export "new") (result i32) (call $new (i32.const 42)))
      (func (export "drop") (param i32) (call $drop (local.get 0))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))
      (export "drop" (func $drop))))))
    (func (export "new") (result u32) (canon lift (core func $i "new")))
    (func (export "drop") (param "x" u32) (canon lift (core func $i "drop")))

    (instance $child (instantiate $child (with "child" (component $Leaf))))
    (export "child-new" (func $child "new")))

  (instance $c (instantiate $C (with "child" (component $C))))
  (export "child-new" (func $c "child-new"))
  (export "drop" (func $c "drop")))

(assert_return (invoke "child-new") (u32.const 1))
(assert_trap (invoke "drop" (u32.const 1)) "unknown handle index 1")
