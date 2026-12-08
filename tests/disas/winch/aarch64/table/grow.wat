;;! target = "aarch64"
;;! test = "winch"

(module
  (table $t1 0 funcref)

  (func (export "grow-by-10") (param $r funcref) (result i32)
    (table.grow $t1 (local.get $r) (i32.const 10))
  )
)
;; wasm[0]::function[0]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x34
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x1bc
;;   2c: mov     x9, x0
;;       sub     x28, x28, #0x18
;;       mov     sp, x28
;;       stur    x0, [x28, #0x10]
;;       stur    x1, [x28, #8]
;;       stur    x2, [x28]
;;       mov     x0, #0xa
;;       mov     w1, w0
;;       ldur    x16, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x16, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w1, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    w2, [x28, #8]
;;       bl      #0x32c
;;   8c: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #4
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x1c]
;;       ldur    w1, [x28]
;;       add     x28, x28, #4
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x0
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       mov     x16, #-1
;;       cmp     x0, x16, uxtx
;;       b.eq    #0x194
;;       b       #0xd8
;;   d8: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w1, [x28]
;;       ldur    w0, [x28]
;;       add     x28, x28, #4
;;       mov     sp, x28
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x16, x9
;;       ldur    x3, [x16, #0x38]
;;       mov     w4, w2
;;       adds    w4, w4, w0, uxtx
;;       b.hs    #0x1c0
;;  134: cmp     w4, w3, uxtx
;;       b.hi    #0x1c4
;;  13c: cmp     x0, #0
;;       b.eq    #0x194
;;       b       #0x148
;;  148: mov     x3, x2
;;       mov     x4, x1
;;       mov     x5, x9
;;       ldur    x6, [x5, #0x38]
;;       cmp     x3, x6, uxtx
;;       b.hs    #0x1c8
;;  160: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x5, [x5, #0x30]
;;       mov     x7, x5
;;       add     x5, x5, x16, uxtx
;;       cmp     x3, x6, uxtx
;;       csel    x5, x7, x5, hs
;;       orr     x4, x4, #1
;;       stur    x4, [x5]
;;       add     x2, x2, #1
;;       sub     x0, x0, #1
;;       b       #0x13c
;;  194: ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     w0, w0
;;       add     x28, x28, #0x18
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  1bc: udf     #0xc11f
;;  1c0: udf     #0xc11f
;;  1c4: udf     #0xc11f
;;  1c8: udf     #0xc11f
