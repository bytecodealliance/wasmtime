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

;; A component exported from an instance, meaning that its type has already
;; been converted by the time it's instantiated, still gets concrete tables for
;; the resources that it imports.
(component
  ;; Defines `r` and hands out handles to it.
  (component $Def
    (type $r (resource (rep i32)))
    (core func $new (canon resource.new $r))
    (core module $m
      (import "" "new" (func $new (param i32) (result i32)))
      (func (export "new") (result i32) (call $new (i32.const 42))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))))))
    (export $r' "r" (type $r))
    (func (export "new") (result (own $r')) (canon lift (core func $i "new"))))

  (component $X
    (component $D
      (import "r" (type $r (sub resource)))
      (core func $drop (canon resource.drop $r))
      (core module $m
        (import "" "drop" (func $drop (param i32)))
        (func (export "f") (param i32) (call $drop (local.get 0))))
      (core instance $i (instantiate $m (with "" (instance
        (export "drop" (func $drop))))))
      (func (export "f") (param "x" (own $r)) (canon lift (core func $i "f"))))
    (export "d" (component $D)))

  ;; Gets a handle from `$Def` and passes it to `$D`'s `f`.
  (component $U
    (import "r" (type $r (sub resource)))
    (import "new" (func $new (result (own $r))))
    (import "f" (func $f (param "x" (own $r))))
    (core func $new (canon lower (func $new)))
    (core func $f (canon lower (func $f)))
    (core module $m
      (import "" "new" (func $new (result i32)))
      (import "" "f" (func $f (param i32)))
      (func (export "run") (call $f (call $new))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))
      (export "f" (func $f))))))
    (func (export "run") (canon lift (core func $i "run"))))

  (instance $def (instantiate $Def))
  (instance $x (instantiate $X))
  (alias export $x "d" (component $d))
  (instance $d (instantiate $d (with "r" (type $def "r"))))
  (instance $u (instantiate $U
    (with "r" (type $def "r"))
    (with "new" (func $def "new"))
    (with "f" (func $d "f"))))
  (export "run" (func $u "run")))

(assert_return (invoke "run"))

;; Same as above, but without `resource.drop`. This historically panicked at
;; runtime in Wasmtime.
(component
  (component $Def
    (type $r (resource (rep i32)))
    (core func $new (canon resource.new $r))
    (core module $m
      (import "" "new" (func $new (param i32) (result i32)))
      (func (export "new") (result i32) (call $new (i32.const 42))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))))))
    (export $r' "r" (type $r))
    (func (export "new") (result (own $r')) (canon lift (core func $i "new"))))

  (component $X
    (component $D
      (import "r" (type $r (sub resource)))
      (core module $m (func (export "f") (param i32)))
      (core instance $i (instantiate $m))
      (func (export "f") (param "x" (own $r)) (canon lift (core func $i "f"))))
    (export "d" (component $D)))

  (component $U
    (import "r" (type $r (sub resource)))
    (import "new" (func $new (result (own $r))))
    (import "f" (func $f (param "x" (own $r))))
    (core func $new (canon lower (func $new)))
    (core func $f (canon lower (func $f)))
    (core module $m
      (import "" "new" (func $new (result i32)))
      (import "" "f" (func $f (param i32)))
      (func (export "run") (call $f (call $new))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))
      (export "f" (func $f))))))
    (func (export "run") (canon lift (core func $i "run"))))

  (instance $def (instantiate $Def))
  (instance $x (instantiate $X))
  (alias export $x "d" (component $d))
  (instance $d (instantiate $d (with "r" (type $def "r"))))
  (instance $u (instantiate $U
    (with "r" (type $def "r"))
    (with "new" (func $def "new"))
    (with "f" (func $d "f"))))
  (export "run" (func $u "run")))

(assert_return (invoke "run"))

;; Same as above, but with a resource that's defined in the exported component.
(component
  (component $X
    (component $D
      (type $r' (resource (rep i32)))
      (export $r "r" (type $r'))
      (core func $new (canon resource.new $r'))
      (core module $m
        (func (export "rep") (param i32) (result i32) (local.get 0)))
      (core instance $i (instantiate $m))
      (func (export "new") (param "rep" u32) (result (own $r))
        (canon lift (core func $new)))
      (func (export "rep") (param "x" (borrow $r)) (result u32)
        (canon lift (core func $i "rep"))))
    (export "d" (component $D)))

  ;; Creates a handle with `$D`'s `new` and reads it back with `rep`.
  (component $U
    (import "r" (type $r (sub resource)))
    (import "new" (func $new (param "rep" u32) (result (own $r))))
    (import "rep" (func $rep (param "x" (borrow $r)) (result u32)))
    (core func $new (canon lower (func $new)))
    (core func $rep (canon lower (func $rep)))
    (core module $m
      (import "" "new" (func $new (param i32) (result i32)))
      (import "" "rep" (func $rep (param i32) (result i32)))
      (func (export "run") (result i32)
        (call $rep (call $new (i32.const 42)))))
    (core instance $i (instantiate $m (with "" (instance
      (export "new" (func $new))
      (export "rep" (func $rep))))))
    (func (export "run") (result u32) (canon lift (core func $i "run"))))

  (instance $x (instantiate $X))
  (alias export $x "d" (component $d))
  (instance $d (instantiate $d))
  (instance $u (instantiate $U
    (with "r" (type $d "r"))
    (with "new" (func $d "new"))
    (with "rep" (func $d "rep"))))
  (export "run" (func $u "run")))

(assert_return (invoke "run") (u32.const 42))
