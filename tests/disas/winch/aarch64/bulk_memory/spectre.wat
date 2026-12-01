;;! target = "aarch64"
;;! test = "winch"

;; The bounds checks of bulk memory operations are hardened against
;; speculative execution: in addition to the conditional traps, the addresses
;; and length handed to the libcall are forced to zero with a `csel` if a
;; bounds check fails.

(module
  (memory $m32 1)
  (memory $m64 i64 1)
  (data $d "0123456789abcdef")

  (func $copy64 (param i64 i64 i64)
    (memory.copy $m64 $m64 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $fill32 (param i32 i32 i32)
    (memory.fill $m32 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $init32 (param i32 i32 i32)
    (memory.init $m32 $d (local.get 0) (local.get 1) (local.get 2))
  )
)
;; wasm[0]::function[0]::copy64:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x40
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x14c
;;   2c: mov     x9, x0
;;       sub     x28, x28, #0x28
;;       mov     sp, x28
;;       stur    x0, [x28, #0x20]
;;       stur    x1, [x28, #0x18]
;;       stur    x2, [x28, #0x10]
;;       stur    x3, [x28, #8]
;;       stur    x4, [x28]
;;       ldur    x0, [x28]
;;       ldur    x1, [x28, #8]
;;       ldur    x2, [x28, #0x10]
;;       mov     x4, x2
;;       sub     sp, x28, #8
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0x150
;;   68: mov     sp, x28
;;       ldur    x5, [x9, #0x58]
;;       cmp     x4, x5, uxtx
;;       sub     sp, x28, #8
;;       b.hi    #0x154
;;   7c: mov     sp, x28
;;       ldur    x3, [x9, #0x50]
;;       add     x3, x3, x2, uxtx
;;       mov     x6, #0
;;       cmp     x4, x5, uxtx
;;       csel    x3, x6, x3, hi
;;       csel    x0, x6, x0, hi
;;       cmp     x4, x2, uxtx
;;       csel    x3, x6, x3, lo
;;       csel    x0, x6, x0, lo
;;       mov     x4, x1
;;       sub     sp, x28, #8
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0x158
;;   b4: mov     sp, x28
;;       ldur    x5, [x9, #0x58]
;;       cmp     x4, x5, uxtx
;;       sub     sp, x28, #8
;;       b.hi    #0x15c
;;   c8: mov     sp, x28
;;       ldur    x2, [x9, #0x50]
;;       add     x2, x2, x1, uxtx
;;       mov     x6, #0
;;       cmp     x4, x5, uxtx
;;       csel    x2, x6, x2, hi
;;       csel    x0, x6, x0, hi
;;       cmp     x4, x1, uxtx
;;       csel    x2, x6, x2, lo
;;       csel    x0, x6, x0, lo
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       mov     x0, x9
;;       ldur    x1, [x28, #0x10]
;;       ldur    x2, [x28, #8]
;;       ldur    x3, [x28]
;;       bl      #0x4a0
;;  128: add     x28, x28, #0x18
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x20]
;;       add     x28, x28, #0x28
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  14c: udf     #0xc11f
;;  150: udf     #0xc11f
;;  154: udf     #0xc11f
;;  158: udf     #0xc11f
;;  15c: udf     #0xc11f
;;
;; wasm[0]::function[1]::fill32:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x40
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x254
;;  18c: mov     x9, x0
;;       sub     x28, x28, #0x20
;;       mov     sp, x28
;;       stur    x0, [x28, #0x18]
;;       stur    x1, [x28, #0x10]
;;       stur    w2, [x28, #0xc]
;;       stur    w3, [x28, #8]
;;       stur    w4, [x28, #4]
;;       ldur    w0, [x28, #4]
;;       ldur    w1, [x28, #8]
;;       ldur    w2, [x28, #0xc]
;;       mov     w4, w2
;;       add     x4, x4, w0, uxtw
;;       ldur    x5, [x9, #0x48]
;;       cmp     x4, x5, uxtx
;;       b.hi    #0x258
;;  1cc: ldur    x3, [x9, #0x40]
;;       add     x3, x3, w2, uxtw
;;       mov     x6, #0
;;       cmp     x4, x5, uxtx
;;       csel    x3, x6, x3, hi
;;       csel    x0, x6, x0, hi
;;       mov     w0, w0
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #0xc
;;       mov     sp, x28
;;       mov     x0, x9
;;       ldur    x1, [x28, #0x18]
;;       ldur    w2, [x28, #0x14]
;;       ldur    x3, [x28, #0xc]
;;       bl      #0x4d0
;;  228: add     x28, x28, #0xc
;;       mov     sp, x28
;;       add     x28, x28, #0x14
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x18]
;;       add     x28, x28, #0x20
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  254: udf     #0xc11f
;;  258: udf     #0xc11f
;;
;; wasm[0]::function[2]::init32:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x40
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x390
;;  28c: mov     x9, x0
;;       sub     x28, x28, #0x20
;;       mov     sp, x28
;;       stur    x0, [x28, #0x18]
;;       stur    x1, [x28, #0x10]
;;       stur    w2, [x28, #0xc]
;;       stur    w3, [x28, #8]
;;       stur    w4, [x28, #4]
;;       ldur    w0, [x28, #4]
;;       ldur    w1, [x28, #8]
;;       ldur    w2, [x28, #0xc]
;;       mov     w0, w0
;;       mov     w4, w2
;;       add     x4, x4, w0, uxtw
;;       ldur    x5, [x9, #0x48]
;;       cmp     x4, x5, uxtx
;;       b.hi    #0x394
;;  2d0: ldur    x3, [x9, #0x40]
;;       add     x3, x3, w2, uxtw
;;       mov     x6, #0
;;       cmp     x4, x5, uxtx
;;       csel    x3, x6, x3, hi
;;       csel    x0, x6, x0, hi
;;       ldur    w2, [x9, #0x68]
;;       mov     w4, w1
;;       adds    w4, w4, w0, uxtx
;;       b.hs    #0x398
;;  2f8: cmp     w4, w2, uxtx
;;       b.hi    #0x39c
;;  300: ldur    x5, [x9, #0x60]
;;       add     x5, x5, w1, uxtw
;;       mov     x6, #0
;;       cmp     w4, w2, uxtx
;;       csel    x5, x6, x5, hi
;;       csel    x0, x6, x0, hi
;;       cmp     w4, w1, uxtx
;;       csel    x5, x6, x5, lo
;;       csel    x0, x6, x0, lo
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x5, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w0, [x28]
;;       sub     x28, x28, #0xc
;;       mov     sp, x28
;;       mov     x0, x9
;;       ldur    x1, [x28, #0x18]
;;       ldur    x2, [x28, #0x10]
;;       ldur    w3, [x28, #0xc]
;;       bl      #0x4a0
;;  364: add     x28, x28, #0xc
;;       mov     sp, x28
;;       add     x28, x28, #0x14
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x18]
;;       add     x28, x28, #0x20
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  390: udf     #0xc11f
;;  394: udf     #0xc11f
;;  398: udf     #0xc11f
;;  39c: udf     #0xc11f
