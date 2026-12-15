(module
  (memory (export "memory") 1)
  (func $start (export "_start")
    (block $exit
      (loop $loop
        (br_if $exit (i32.load8_u (i32.const 0)))
        (br $loop)
      )
    )
  )
  (func (export "wasi:cli/run@0.2.12#run") (result i32)
    call $start
    i32.const 0)
)
