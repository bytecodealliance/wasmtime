;;! target = "aarch64"
;;! test = "compile"
;;! flags = '-Wfuel=100'

;; Twelve values live across a loop header, more than there are callee-saved
;; registers. The fuel check's call into the host is out of line and preserves
;; all registers, so it adds no spills of its own.

(module
  (func (param i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i32) (result i64)
    (loop $l
      (local.set 0 (i64.add (local.get 0) (local.get 1)))
      (local.set 1 (i64.add (local.get 1) (local.get 2)))
      (local.set 2 (i64.add (local.get 2) (local.get 3)))
      (local.set 3 (i64.add (local.get 3) (local.get 4)))
      (local.set 4 (i64.add (local.get 4) (local.get 5)))
      (local.set 5 (i64.add (local.get 5) (local.get 6)))
      (local.set 6 (i64.add (local.get 6) (local.get 7)))
      (local.set 7 (i64.add (local.get 7) (local.get 8)))
      (local.set 8 (i64.add (local.get 8) (local.get 9)))
      (local.set 9 (i64.add (local.get 9) (local.get 10)))
      (local.set 10 (i64.add (local.get 10) (local.get 11)))
      (local.set 11 (i64.add (local.get 11) (local.get 0)))
      (br_if $l (local.tee 12 (i32.sub (local.get 12) (i32.const 1)))))
    (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (local.get 0) (local.get 1)) (local.get 2)) (local.get 3)) (local.get 4)) (local.get 5)) (local.get 6)) (local.get 7)) (local.get 8)) (local.get 9)) (local.get 10)) (local.get 11))))
;; wasm[0]::function[0]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       ldur    x16, [x2, #8]
;;       ldur    x16, [x16, #0x10]
;;       add     x16, x16, #0x30
;;       cmp     sp, x16
;;       b.lo    #0x130
;;   1c: str     x21, [sp, #-0x10]!
;;       stp     x19, x20, [sp, #-0x10]!
;;       mov     x20, x7
;;       mov     x21, x2
;;       ldur    x7, [sp, #0x30]
;;       ldur    x8, [sp, #0x38]
;;       ldur    x9, [sp, #0x40]
;;       ldur    x10, [sp, #0x48]
;;       ldur    x3, [sp, #0x50]
;;       ldur    x2, [sp, #0x58]
;;       ldur    x1, [sp, #0x60]
;;       ldur    x19, [sp, #0x68]
;;       ldur    w12, [sp, #0x70]
;;       mov     x0, x21
;;       ldr     x11, [x0, #8]
;;       ldr     x14, [x11]
;;       add     x13, x14, #1
;;       cmp     x13, #0
;;       b.ge    #0x104
;;   68: cmp     x13, #0
;;       b.ge    #0x11c
;;   70: sub     w12, w12, #1
;;       add     x15, x13, #0x35
;;       add     x4, x4, x5
;;       add     x5, x5, x6
;;       mov     x14, x20
;;       add     x6, x6, x14
;;       add     x14, x14, x7
;;       add     x7, x7, x8
;;       add     x8, x8, x9
;;       add     x9, x9, x10
;;       add     x10, x10, x3
;;       add     x3, x3, x2
;;       add     x2, x2, x1
;;       add     x1, x1, x19
;;       add     x19, x19, x4
;;       cbz     w12, #0xbc
;;   b0: mov     x13, x15
;;       mov     x20, x14
;;       b       #0x68
;;   bc: add     x12, x13, #0x4c
;;       str     x12, [x11]
;;       add     x4, x4, x5
;;       add     x4, x4, x6
;;       add     x4, x4, x14
;;       add     x4, x4, x7
;;       add     x4, x4, x8
;;       add     x4, x4, x9
;;       add     x4, x4, x10
;;       add     x3, x4, x3
;;       add     x2, x3, x2
;;       add     x1, x2, x1
;;       add     x2, x1, x19
;;       ldp     x19, x20, [sp], #0x10
;;       ldr     x21, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       add     sp, sp, #0x50
;;       ret
;;  104: add     x13, x14, #1
;;  108: str     x13, [x11]
;;  10c: mov     x0, x21
;;  110: bl      #0x214
;;  114: ldr     x13, [x11]
;;  118: b       #0x68
;;  11c: str     x13, [x11]
;;  120: mov     x0, x21
;;  124: bl      #0x214
;;  128: ldr     x13, [x11]
;;  12c: b       #0x70
;;  130: udf     #0xc11f
