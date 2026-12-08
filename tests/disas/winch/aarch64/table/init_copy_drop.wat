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
;;       ldur    x16, [x16, #0x10]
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
;;       ldur    x16, [x16, #0x10]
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
;;       ldur    x16, [x16, #0x10]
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
;;       ldur    x16, [x16, #0x10]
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
;;       ldur    x16, [x16, #0x10]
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
;;       ldur    x16, [x16, #0x10]
;;       mov     x17, #0
;;       movk    x17, #0x40
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0xd14
;;  20c: mov     x9, x0
;;       sub     x28, x28, #0x10
;;       mov     sp, x28
;;       stur    x0, [x28, #8]
;;       stur    x1, [x28]
;;       mov     x0, x9
;;       mov     x1, #0
;;       bl      #0x16e0
;;  22c: ldur    x9, [x28, #8]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       bl      #0x1710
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
;;       b.hs    #0xd18
;;  28c: cmp     w6, w2, uxtx
;;       b.hi    #0xd1c
;;  294: mov     w6, w5
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd20
;;  2a0: cmp     w6, w1, uxtx
;;       b.hi    #0xd24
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
;;       b.hs    #0xd28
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
;;       bl      #0x1740
;;  320: ldur    x9, [x28, #8]
;;       mov     x0, x9
;;       mov     x1, #1
;;       bl      #0x16e0
;;  330: ldur    x9, [x28, #8]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x0, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #1
;;       bl      #0x1710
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
;;       b.hs    #0xd2c
;;  390: cmp     w6, w2, uxtx
;;       b.hi    #0xd30
;;  398: mov     w6, w5
;;       adds    w6, w6, w3, uxtx
;;       b.hs    #0xd34
;;  3a4: cmp     w6, w1, uxtx
;;       b.hi    #0xd38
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
;;       b.hs    #0xd3c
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
;;       bl      #0x1740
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
;;       b.hs    #0xd40
;;  454: cmp     x4, x3, uxtx
;;       b.hi    #0xd44
;;  45c: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd48
;;  470: cmp     x4, x3, uxtx
;;       b.hi    #0xd4c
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
;;       b.eq    #0x5ec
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
;;       b.hs    #0xd50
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
;;       b.ne    #0x56c
;;       b       #0x538
;;  538: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1794
;;  55c: add     x28, x28, #0x10
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x570
;;  56c: and     x0, x0, #0xfffffffffffffffe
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
;;       b.hs    #0xd54
;;  59c: mov     x16, x3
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
;;  5ec: mov     x0, #1
;;       mov     x1, #0x1d
;;       mov     x2, #0x15
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd58
;;  618: cmp     x4, x3, uxtx
;;       b.hi    #0xd5c
;;  620: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd60
;;  634: cmp     x4, x3, uxtx
;;       b.hi    #0xd64
;;  63c: cmp     x2, x1, uxtx
;;       b.ls    #0x660
;;       b       #0x648
;;  648: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x664
;;  660: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0x7b0
;;       b       #0x670
;;  670: mov     x4, x1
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
;;       b.hs    #0xd68
;;  6cc: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0x730
;;       b       #0x6fc
;;  6fc: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1794
;;  720: add     x28, x28, #0x10
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x734
;;  730: and     x0, x0, #0xfffffffffffffffe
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
;;       b.hs    #0xd6c
;;  760: mov     x16, x3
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
;;       b       #0x664
;;  7b0: mov     x0, #1
;;       mov     x1, #0xa
;;       mov     x2, #0x18
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd70
;;  7dc: cmp     x4, x3, uxtx
;;       b.hi    #0xd74
;;  7e4: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd78
;;  7f8: cmp     x4, x3, uxtx
;;       b.hi    #0xd7c
;;  800: cmp     x2, x1, uxtx
;;       b.ls    #0x824
;;       b       #0x80c
;;  80c: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x828
;;  824: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0x974
;;       b       #0x834
;;  834: mov     x4, x1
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
;;       b.hs    #0xd80
;;  890: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0x8f4
;;       b       #0x8c0
;;  8c0: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1794
;;  8e4: add     x28, x28, #0x10
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0x8f8
;;  8f4: and     x0, x0, #0xfffffffffffffffe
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
;;       b.hs    #0xd84
;;  924: mov     x16, x3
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
;;       b       #0x828
;;  974: mov     x0, #4
;;       mov     x1, #0xb
;;       mov     x2, #0xd
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd88
;;  9a0: cmp     x4, x3, uxtx
;;       b.hi    #0xd8c
;;  9a8: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xd90
;;  9bc: cmp     x4, x3, uxtx
;;       b.hi    #0xd94
;;  9c4: cmp     x2, x1, uxtx
;;       b.ls    #0x9e8
;;       b       #0x9d0
;;  9d0: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0x9ec
;;  9e8: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0xb38
;;       b       #0x9f8
;;  9f8: mov     x4, x1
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
;;       b.hs    #0xd98
;;  a54: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0xab8
;;       b       #0xa84
;;  a84: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1794
;;  aa8: add     x28, x28, #0x10
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0xabc
;;  ab8: and     x0, x0, #0xfffffffffffffffe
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
;;       b.hs    #0xd9c
;;  ae8: mov     x16, x3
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
;;       b       #0x9ec
;;  b38: mov     x0, #5
;;       mov     x1, #0x14
;;       mov     x2, #0x13
;;       mov     w0, w0
;;       mov     w1, w1
;;       mov     w2, w2
;;       mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x1
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xda0
;;  b64: cmp     x4, x3, uxtx
;;       b.hi    #0xda4
;;  b6c: mov     x16, x9
;;       ldur    x3, [x16, #0xd8]
;;       mov     x4, x2
;;       adds    x4, x4, x0, uxtx
;;       b.hs    #0xda8
;;  b80: cmp     x4, x3, uxtx
;;       b.hi    #0xdac
;;  b88: cmp     x2, x1, uxtx
;;       b.ls    #0xbac
;;       b       #0xb94
;;  b94: mov     x3, #-1
;;       add     x1, x1, x0, uxtx
;;       sub     x1, x1, #1
;;       add     x2, x2, x0, uxtx
;;       sub     x2, x2, #1
;;       b       #0xbb0
;;  bac: mov     x3, #1
;;       cmp     x0, #0
;;       b.eq    #0xcfc
;;       b       #0xbbc
;;  bbc: mov     x4, x1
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
;;       b.hs    #0xdb0
;;  c18: mov     x16, x1
;;       mov     x17, #8
;;       mul     x16, x16, x17
;;       ldur    x2, [x2, #0xd0]
;;       mov     x4, x2
;;       add     x2, x2, x16, uxtx
;;       cmp     x1, x3, uxtx
;;       csel    x2, x4, x2, hs
;;       ldur    x0, [x2]
;;       tst     x0, x0
;;       b.ne    #0xc7c
;;       b       #0xc48
;;  c48: sub     x28, x28, #8
;;       mov     sp, x28
;;       stur    x1, [x28]
;;       sub     x28, x28, #8
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    x2, [x28, #8]
;;       bl      #0x1794
;;  c6c: add     x28, x28, #0x10
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x28]
;;       b       #0xc80
;;  c7c: and     x0, x0, #0xfffffffffffffffe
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
;;       b.hs    #0xdb4
;;  cac: mov     x16, x3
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
;;       b       #0xbb0
;;  cfc: add     x28, x28, #0x10
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  d14: udf     #0xc11f
;;  d18: udf     #0xc11f
;;  d1c: udf     #0xc11f
;;  d20: udf     #0xc11f
;;  d24: udf     #0xc11f
;;  d28: udf     #0xc11f
;;  d2c: udf     #0xc11f
;;  d30: udf     #0xc11f
;;  d34: udf     #0xc11f
;;  d38: udf     #0xc11f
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
;;
;; wasm[0]::function[11]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       str     x28, [sp, #-0x10]!
;;       mov     x28, sp
;;       ldur    x16, [x0, #8]
;;       ldur    x16, [x16, #0x10]
;;       mov     x17, #0
;;       movk    x17, #0x20
;;       add     x16, x16, x17
;;       cmp     sp, x16
;;       b.lo    #0xf20
;;  dec: mov     x9, x0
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
;;       b.hs    #0xf24
;;  e34: mov     sp, x28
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
;;       b.ne    #0xe9c
;;       b       #0xe68
;;  e68: sub     x28, x28, #4
;;       mov     sp, x28
;;       stur    w1, [x28]
;;       sub     x28, x28, #4
;;       mov     sp, x28
;;       mov     x0, x9
;;       mov     x1, #0
;;       ldur    w2, [x28, #4]
;;       bl      #0x1794
;;  e8c: add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       b       #0xea0
;;  e9c: and     x0, x0, #0xfffffffffffffffe
;;       sub     sp, x28, #8
;;       cbz     x0, #0xf28
;;  ea8: mov     sp, x28
;;       ldur    x16, [x9, #0x28]
;;       ldur    w1, [x16]
;;       ldur    w2, [x0, #0x10]
;;       cmp     w1, w2, uxtx
;;       sub     sp, x28, #8
;;       b.ne    #0xf2c
;;  ec4: mov     sp, x28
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
;;  efc: add     x28, x28, #8
;;       mov     sp, x28
;;       ldur    x9, [x28, #0x10]
;;       add     x28, x28, #0x18
;;       mov     sp, x28
;;       mov     sp, x28
;;       ldr     x28, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;  f20: udf     #0xc11f
;;  f24: udf     #0xc11f
;;  f28: udf     #0xc11f
;;  f2c: udf     #0xc11f
