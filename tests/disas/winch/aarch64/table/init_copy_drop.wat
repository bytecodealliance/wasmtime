;;! target = "aarch64"
;;! test = "winch"

(module
  (type (func (result i32)))  ;; type #0
  (import "a" "ef0" (func (result i32)))    ;; index 0
  (import "a" "ef1" (func (result i32)))
  (import "a" "ef2" (func (result i32)))
  (import "a" "ef3" (func (result i32)))
  (import "a" "ef4" (func (result i32)))    ;; index 4
  (table $t0 30 30 funcref)
  (table $t1 30 30 funcref)
  (elem (table $t0) (i32.const 2) func 3 1 4 1)
  (elem funcref
    (ref.func 2) (ref.func 7) (ref.func 1) (ref.func 8))
  (elem (table $t0) (i32.const 12) func 7 5 2 3 6)
  (elem funcref
    (ref.func 5) (ref.func 9) (ref.func 2) (ref.func 7) (ref.func 6))
  (func (result i32) (i32.const 5))  ;; index 5
  (func (result i32) (i32.const 6))
  (func (result i32) (i32.const 7))
  (func (result i32) (i32.const 8))
  (func (result i32) (i32.const 9))  ;; index 9
  (func (export "test")
    (table.init $t0 1 (i32.const 7) (i32.const 0) (i32.const 4))
         (elem.drop 1)
         (table.init $t0 3 (i32.const 15) (i32.const 1) (i32.const 3))
         (elem.drop 3)
         (table.copy $t0 0 (i32.const 20) (i32.const 15) (i32.const 5))
         (table.copy $t0 0 (i32.const 21) (i32.const 29) (i32.const 1))
         (table.copy $t0 0 (i32.const 24) (i32.const 10) (i32.const 1))
         (table.copy $t0 0 (i32.const 13) (i32.const 11) (i32.const 4))
         (table.copy $t0 0 (i32.const 19) (i32.const 20) (i32.const 5)))
  (func (export "check") (param i32) (result i32)
    (call_indirect $t0 (type 0) (local.get 0)))
)
;; wasm[0]::function[5]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x10
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x5c
;;   2c: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, #5
;;       add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;   5c: udf     #0xc11f
;;
;; wasm[0]::function[6]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x10
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0xbc
;;   8c: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, #6
;;       add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;   bc: udf     #0xc11f
;;
;; wasm[0]::function[7]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x10
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x11c
;;   ec: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, #7
;;       add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  11c: udf     #0xc11f
;;
;; wasm[0]::function[8]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x10
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x17c
;;  14c: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, #8
;;       add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  17c: udf     #0xc11f
;;
;; wasm[0]::function[9]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x10
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0x1dc
;;  1ac: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, #9
;;       add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  1dc: udf     #0xc11f
;;
;; wasm[0]::function[10]:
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
;;       b.lo    #0xd3c
;;  20c: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, x9
;;       mov     x1, #0
;;       bl      #0x16a0
;;  22c: ldur    x9, [x28, #8]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       bl      #0x16d0
;;  250: add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       mov     x16, x9
;;       ldur    x1, [x16, #0xd8]
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, #4
;;       mov     x4, #0
;;       mov     x5, #7
;;       mov     w3, w3
;;       mov     w6, w4
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd40
;;  28c: cmp     w6, w2, uxtx
;;       b.hi    #0xd44
;;  294: mov     w6, w5
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd48
;;  2a0: cmp     w6, w1, uxtx
;;       b.hi    #0xd4c
;;  2a8: mov     w4, w4
;;       mov     x16, #0x10
;;       mul     x4, x4, x16
;;       add     x0, x0, x4, uxtx
;;       cmp     x3, #0
;;       b.eq    #0x314
;;       b       #0x2c4
;;  2c4: ldur    x1, [x0]
;;       add     x0, x0, #0x10
;;       mov     w2, w5
;;       mov     x4, x9
;;       ldur    x6, [x4, #0xd8]
;;       cmp     x2, x6, uxtx
;;       b.hs    #0xd50
;;  2e0: mov     x16, x2
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x7, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x2, x6, uxtx
;;       csel    x4, x7, x4, hs
;;       orr     x1, x1, #1
;;       stur    x1, [x4]
;;       add     w5, w5, #1
;;       sub     x3, x3, #1
;;       b       #0x2b8
;;  314: mov     x0, x9
;;       mov     x1, #0
;;       bl      #0x1700
;;  320: ldur    x9, [x28, #8]
;;       mov     x0, x9
;;       mov     x1, #1
;;       bl      #0x16a0
;;  330: ldur    x9, [x28, #8]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #1
;;       bl      #0x16d0
;;  354: add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       mov     x16, x9
;;       ldur    x1, [x16, #0xd8]
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, #3
;;       mov     x4, #1
;;       mov     x5, #0xf
;;       mov     w3, w3
;;       mov     w6, w4
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd54
;;  390: cmp     w6, w2, uxtx
;;       b.hi    #0xd58
;;  398: mov     w6, w5
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd5c
;;  3a4: cmp     w6, w1, uxtx
;;       b.hi    #0xd60
;;  3ac: mov     w4, w4
;;       mov     x16, #0x10
;;       mul     x4, x4, x16
;;       add     x0, x0, x4, uxtx
;;       cmp     x3, #0
;;       b.eq    #0x418
;;       b       #0x3c8
;;  3c8: ldur    x1, [x0]
;;       add     x0, x0, #0x10
;;       mov     w2, w5
;;       mov     x4, x9
;;       ldur    x6, [x4, #0xd8]
;;       cmp     x2, x6, uxtx
;;       b.hs    #0xd64
;;  3e4: mov     x16, x2
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x7, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x2, x6, uxtx
;;       csel    x4, x7, x4, hs
;;       orr     x1, x1, #1
;;       stur    x1, [x4]
;;       add     w5, w5, #1
;;       sub     x3, x3, #1
;;       b       #0x3bc
;;  418: mov     x0, x9
;;       mov     x1, #1
;;       bl      #0x1700
;;  424: ldur    x9, [x28, #8]
;;       mov     x0, #5
;;       mov     x1, #0xf
;;       mov     x2, #0x14
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd68
;;  454: cmp     x4, x3, uxtx
;;       b.hi    #0xd6c
;;  45c: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd70
;;  470: cmp     x4, x3, uxtx
;;       b.hi    #0xd74
;;  478: cmp     x2, x1, uxtx
;;       b.ls    #0x49c
;;       b       #0x484
;;  484: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x4a0
;;  49c: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0x5f4
;;       b       #0x4ac
;;  4ac: mov     x4, x1
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x4, [x28]
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       b.hs    #0xd78
;;  508: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0x574
;;       b       #0x538
;;  538: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1784
;;  55c: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x578
;;  574: and     x0, x0, #0xfffffffffffffffe
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x2
;;       mov     x4, x9
;;       ldur    x5, [x4, #0xd8]
;;       cmp     x3, x5, uxtx
;;       b.hs    #0xd7c
;;  5a4: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x6, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x3, x5, uxtx
;;       csel    x4, x6, x4, hs
;;       orr     x0, x0, #1
;;       stur    x0, [x4]
;;       ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x3, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       add     x2, x2, x3, uxtx
;;       add     x1, x1, x3, uxtx
;;       sub     x0, x0, #1
;;       b       #0x4a0
;;  5f4: mov     x0, #1
;;       mov     x1, #0x1d
;;       mov     x2, #0x15
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd80
;;  620: cmp     x4, x3, uxtx
;;       b.hi    #0xd84
;;  628: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd88
;;  63c: cmp     x4, x3, uxtx
;;       b.hi    #0xd8c
;;  644: cmp     x2, x1, uxtx
;;       b.ls    #0x668
;;       b       #0x650
;;  650: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x66c
;;  668: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0x7c0
;;       b       #0x678
;;  678: mov     x4, x1
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x4, [x28]
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       b.hs    #0xd90
;;  6d4: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0x740
;;       b       #0x704
;;  704: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1784
;;  728: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x744
;;  740: and     x0, x0, #0xfffffffffffffffe
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x2
;;       mov     x4, x9
;;       ldur    x5, [x4, #0xd8]
;;       cmp     x3, x5, uxtx
;;       b.hs    #0xd94
;;  770: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x6, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x3, x5, uxtx
;;       csel    x4, x6, x4, hs
;;       orr     x0, x0, #1
;;       stur    x0, [x4]
;;       ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x3, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       add     x2, x2, x3, uxtx
;;       add     x1, x1, x3, uxtx
;;       sub     x0, x0, #1
;;       b       #0x66c
;;  7c0: mov     x0, #1
;;       mov     x1, #0xa
;;       mov     x2, #0x18
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd98
;;  7ec: cmp     x4, x3, uxtx
;;       b.hi    #0xd9c
;;  7f4: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xda0
;;  808: cmp     x4, x3, uxtx
;;       b.hi    #0xda4
;;  810: cmp     x2, x1, uxtx
;;       b.ls    #0x834
;;       b       #0x81c
;;  81c: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x838
;;  834: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0x98c
;;       b       #0x844
;;  844: mov     x4, x1
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x4, [x28]
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       b.hs    #0xda8
;;  8a0: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0x90c
;;       b       #0x8d0
;;  8d0: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1784
;;  8f4: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x910
;;  90c: and     x0, x0, #0xfffffffffffffffe
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x2
;;       mov     x4, x9
;;       ldur    x5, [x4, #0xd8]
;;       cmp     x3, x5, uxtx
;;       b.hs    #0xdac
;;  93c: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x6, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x3, x5, uxtx
;;       csel    x4, x6, x4, hs
;;       orr     x0, x0, #1
;;       stur    x0, [x4]
;;       ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x3, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       add     x2, x2, x3, uxtx
;;       add     x1, x1, x3, uxtx
;;       sub     x0, x0, #1
;;       b       #0x838
;;  98c: mov     x0, #4
;;       mov     x1, #0xb
;;       mov     x2, #0xd
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xdb0
;;  9b8: cmp     x4, x3, uxtx
;;       b.hi    #0xdb4
;;  9c0: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xdb8
;;  9d4: cmp     x4, x3, uxtx
;;       b.hi    #0xdbc
;;  9dc: cmp     x2, x1, uxtx
;;       b.ls    #0xa00
;;       b       #0x9e8
;;  9e8: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0xa04
;;  a00: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0xb58
;;       b       #0xa10
;;  a10: mov     x4, x1
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x4, [x28]
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       b.hs    #0xdc0
;;  a6c: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0xad8
;;       b       #0xa9c
;;  a9c: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1784
;;  ac0: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0xadc
;;  ad8: and     x0, x0, #0xfffffffffffffffe
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x2
;;       mov     x4, x9
;;       ldur    x5, [x4, #0xd8]
;;       cmp     x3, x5, uxtx
;;       b.hs    #0xdc4
;;  b08: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x6, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x3, x5, uxtx
;;       csel    x4, x6, x4, hs
;;       orr     x0, x0, #1
;;       stur    x0, [x4]
;;       ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x3, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       add     x2, x2, x3, uxtx
;;       add     x1, x1, x3, uxtx
;;       sub     x0, x0, #1
;;       b       #0xa04
;;  b58: mov     x0, #5
;;       mov     x1, #0x14
;;       mov     x2, #0x13
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xdc8
;;  b84: cmp     x4, x3, uxtx
;;       b.hi    #0xdcc
;;  b8c: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xdd0
;;  ba0: cmp     x4, x3, uxtx
;;       b.hi    #0xdd4
;;  ba8: cmp     x2, x1, uxtx
;;       b.ls    #0xbcc
;;       b       #0xbb4
;;  bb4: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0xbd0
;;  bcc: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0xd24
;;       b       #0xbdc
;;  bdc: mov     x4, x1
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x3, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x2, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x4, [x28]
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       b.hs    #0xdd8
;;  c38: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0xca4
;;       b       #0xc68
;;  c68: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1784
;;  c8c: add     x28, x28, #8
;;       mov     sp, x28
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0xca8
;;  ca4: and     x0, x0, #0xfffffffffffffffe
;;       ldur    x1, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       mov     x3, x2
;;       mov     x4, x9
;;       ldur    x5, [x4, #0xd8]
;;       cmp     x3, x5, uxtx
;;       b.hs    #0xddc
;;  cd4: mov     x16, x3
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x4, [x4, #0xd0]
;;       mov     x6, x4
;;       add     x4, x4, x16, uxtx
;;       cmp     x3, x5, uxtx
;;       csel    x4, x6, x4, hs
;;       orr     x0, x0, #1
;;       stur    x0, [x4]
;;       ldur    x0, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x3, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       add     x2, x2, x3, uxtx
;;       add     x1, x1, x3, uxtx
;;       sub     x0, x0, #1
;;       b       #0xbd0
;;  d24: add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  d3c: udf     #0xc11f
;;  d40: udf     #0xc11f
;;  d44: udf     #0xc11f
;;  d48: udf     #0xc11f
;;  d4c: udf     #0xc11f
;;  d50: udf     #0xc11f
;;  d54: udf     #0xc11f
;;  d58: udf     #0xc11f
;;  d5c: udf     #0xc11f
;;  d60: udf     #0xc11f
;;  d64: udf     #0xc11f
;;  d68: udf     #0xc11f
;;  d6c: udf     #0xc11f
;;  d70: udf     #0xc11f
;;  d74: udf     #0xc11f
;;  d78: udf     #0xc11f
;;  d7c: udf     #0xc11f
;;  d80: udf     #0xc11f
;;  d84: udf     #0xc11f
;;  d88: udf     #0xc11f
;;  d8c: udf     #0xc11f
;;  d90: udf     #0xc11f
;;  d94: udf     #0xc11f
;;  d98: udf     #0xc11f
;;  d9c: udf     #0xc11f
;;  da0: udf     #0xc11f
;;  da4: udf     #0xc11f
;;  da8: udf     #0xc11f
;;  dac: udf     #0xc11f
;;  db0: udf     #0xc11f
;;  db4: udf     #0xc11f
;;  db8: udf     #0xc11f
;;  dbc: udf     #0xc11f
;;  dc0: udf     #0xc11f
;;  dc4: udf     #0xc11f
;;  dc8: udf     #0xc11f
;;  dcc: udf     #0xc11f
;;  dd0: udf     #0xc11f
;;  dd4: udf     #0xc11f
;;  dd8: udf     #0xc11f
;;  ddc: udf     #0xc11f
;;
;; wasm[0]::function[11]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x18]
;;       mov     x17, #0
;;       movk    x17, #0x20
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0xf48
;;  e0c: mov     x9, x0
;;       sub     x28, x28, #0x18
;;       mov     sp, x28
;;       stur    x0, [x28, #0x10]
;;       stur    x1, [x28, #8]
;;       stur    w2, [x28, #4]
;;       ldur    w16, [x28, #4]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w16, [x28]
;;       ldur    w1, [x28]
;;       add     x28, x28, #4
;;       mov     sp, x28
;;       mov     x2, x9
;;       ldur    x3, [x2, #0xd8]
;;       cmp     x1, x3, uxtx
;;       sub     sp, x28, #8
;;       b.hs    #0xf4c
;;  e54: mov     sp, x28
;;       mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0xec4
;;       b       #0xe88
;;  e88: sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w1, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    w2, [x28, #4]
;;       bl      #0x1784
;;  eac: add     x28, x28, #4
;;       mov     sp, x28
;;       add     x28, x28, #4
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       b       #0xec8
;;  ec4: and     x0, x0, #0xfffffffffffffffe
;;       sub     sp, x28, #8
;;       cbz     x0, #0xf50
;;  ed0: mov     sp, x28
;;       ldur    x16, [x9, #0x28]
;;       ldur    w1, [x16]
;;       ldur    w2, [x0, #0x10]
;;       cmp     w1, w2, uxtx
;;       sub     sp, x28, #8
;;       b.ne    #0xf54
;;  eec: mov     sp, x28
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       ldur    x2, [x28]
;;       add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x4, [x2, #0x18]
;;       ldur    x3, [x2, #8]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x4
;;       mov     x1, x9
;;       blr     x3
;;  f24: add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       add     x28, x28, #0x18
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  f48: udf     #0xc11f
;;  f4c: udf     #0xc11f
;;  f50: udf     #0xc11f
;;  f54: udf     #0xc11f
