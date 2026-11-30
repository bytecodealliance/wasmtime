(module
  (func (export "boom") unreachable))
(assert_trap (invoke "boom") "unreachable")
(invoke "boom")
