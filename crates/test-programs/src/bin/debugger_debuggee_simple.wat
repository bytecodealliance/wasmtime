(module
  (memory (export "memory") 1)
  (func $start (export "_start")
    (local $x i32)
    (local.set $x (i32.const 1))
    (local.set $x (i32.const 2))
    (local.set $x (i32.const 3))
  )
  (func (export "wasi:cli/run@0.2.12#run") (result i32)
    call $start
    i32.const 0)
)
