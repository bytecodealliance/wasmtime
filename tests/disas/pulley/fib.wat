;;! target = "pulley64"
;;! test = "compile"

;; Test of a recursive fibonacci routine and its codegen
;;
;; FIXME(#9942) this test currently has an extraneous `xmov` after the second
;; call instruction.

(module
  (func $fib (export "fib") (param $n i32) (result i32)
    (if (result i32)
      (i32.eq
        (i32.const 0)
        (local.get $n)
      )
      (then
        (i32.const 1)
      )
      (else
        (if (result i32)
          (i32.eq
            (i32.const 1)
            (local.get $n)
          )
          (then
            (i32.const 1)
          )
          (else
            (i32.add
              ;; fib(n - 1)
              (call $fib
                (i32.add
                  (local.get $n)
                  (i32.const -1)
                )
              )
              ;; fib(n - 2)
              (call $fib
                (i32.add
                  (local.get $n)
                  (i32.const -2)
                )
              )
            )
          )
        )
      )
    )
  )
)
;; wasm[0]::function[0]::fib:
;;       push_frame_save 16, x16, x19
;;       br_if_xeq32_i8 x2, 0, 0x49    // target = 0x4e
;;       br_if_xeq32_i8 x2, 1, 0x3a    // target = 0x46
;;   13: xsub32_u8 x11, x2, 1
;;       xmov x16, x2
;;       xmov x19, x0
;;       call3 x19, x19, x11, -0x1d    // target = 0x0
;;       xmov x2, x16
;;       xmov x16, x0
;;       xmov x0, x19
;;       xsub32_u8 x11, x2, 2
;;       call3 x0, x0, x11, -0x32    // target = 0x0
;;       xmov x1, x16
;;       xadd32 x0, x1, x0
;;       pop_frame_restore 16, x16, x19
;;       ret
;;   46: xone x0
;;   48: pop_frame_restore 16, x16, x19
;;   4d: ret
;;   4e: xone x0
;;   50: pop_frame_restore 16, x16, x19
;;   55: ret
