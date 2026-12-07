;;! reference_types = true
;;! flags = "-W max-memory-size=65536 -W max-table-elements=20"

;; The `-W` store limits must be installed on the stores that wast tests run
;; in, exactly like `wasmtime run` installs them. Growth beyond the configured
;; limit returns -1 instead of succeeding, while growth within the limit is
;; still allowed.

(module
  (memory 1)
  (func (export "grow") (param i32) (result i32)
    (memory.grow (local.get 0))))

;; The memory is already one page (64 KiB), which is the whole budget, so any
;; growth is refused.
(assert_return (invoke "grow" (i32.const 1)) (i32.const -1))

(module
  (table 1 funcref)
  (func (export "grow") (param i32) (result i32)
    (table.grow (ref.null func) (local.get 0))))

;; The table starts at one element and the limit is 20, so reaching exactly 20
;; is allowed...
(assert_return (invoke "grow" (i32.const 19)) (i32.const 1))
;; ...and the next element is refused.
(assert_return (invoke "grow" (i32.const 1)) (i32.const -1))
