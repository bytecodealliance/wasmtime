;;! reference_types = true
;;! function_references = true
;;! gc = true
;;! exceptions = true

;; A function type with a supertype.
(component definition
  (import "m" (core module
    (type $super (sub (func)))
    (type $sub (sub $super (func)))
    (import "" "f" (func (type $sub))))))

;; A function type referring to a struct type in another rec group.
(component definition
  (import "m" (core module
    (type $s (struct))
    (type $f (func (param (ref $s))))
    (import "" "f" (func (type $f))))))

;; A rec group whose members refer to types in two other rec groups, one of
;; which itself depends on another rec group.
(component definition
  (import "m" (core module
    (type $a (struct))
    (type $b (sub (struct (field (ref $a)))))
    (rec
      (type $f (func (param (ref $b))))
      (type (sub $b (struct (field (ref $a))))))
    (import "" "f" (func (type $f))))))

;; A core type declared in an instance type, whose supertype is declared in the
;; same instance type, aliased into a module type.
(component definition
  (import "i" (instance
    (core type $super (sub (func)))
    (core type $sub (sub $super (func)))
    (export "m" (core module
      (alias outer 1 $sub (type $s))
      (export "f" (func (type $s))))))))

;; A core type declared in an instance type, referring to a struct type
;; declared in the same instance type, aliased into a module type and used
;; by a function, a global, a table, and a tag.
(component definition
  (import "i" (instance
    (core type $a (struct))
    (core type $b (struct (field (ref null $a))))
    (core type $f (func (param (ref null $a))))
    (export "m" (core module
      (alias outer 1 $b (type $b))
      (alias outer 1 $f (type $f))
      (import "" "f" (func (type $f)))
      (import "" "t" (table 1 (ref null $b)))
      (export "g" (global (ref null $b)))
      (export "e" (tag (type $f))))))))

;; The same through a component type, with a rec group that depends on
;; another rec group.
(component definition
  (import "i" (instance
    (export "c" (component
      (core type $a (array (mut i8)))
      (core rec
        (type $s (struct (field (ref null $a)) (field (ref null $f))))
        (type $f (func (param (ref null $s)))))
      (import "m" (core module
        (alias outer 1 $f (type $t))
        (import "" "f" (func (type $t))))))))))
