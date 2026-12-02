;;! target = "aarch64"
;;! test = "compile"
;;! flags = ["-Wepoch-interruption=y"]

;; Twelve values live across a loop header, more than there are callee-saved
;; registers. The epoch check's call into the host is out of line and preserves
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
;;       b.lo    #0x128
;;   1c: str     x21, [sp, #-0x10]!
;;       stp     x19, x20, [sp, #-0x10]!
;;       mov     x21, x7
;;       ldur    x7, [sp, #0x30]
;;       ldur    x8, [sp, #0x38]
;;       ldur    x9, [sp, #0x40]
;;       ldur    x10, [sp, #0x48]
;;       ldur    x3, [sp, #0x50]
;;       ldur    x15, [sp, #0x58]
;;       ldur    x1, [sp, #0x60]
;;       ldur    x20, [sp, #0x68]
;;       ldur    w11, [sp, #0x70]
;;       ldr     x12, [x2, #0x18]
;;       ldr     x19, [x12]
;;       ldr     x13, [x2, #8]
;;       ldr     x14, [x13, #8]
;;       cmp     x19, x14
;;       b.hs    #0xf8
;;   64: mov     x19, x2
;;       ldr     x2, [x12]
;;       cmp     x2, x14
;;       b.hs    #0x10c
;;   74: sub     w11, w11, #1
;;       add     x4, x4, x5
;;       add     x5, x5, x6
;;       mov     x2, x21
;;       add     x6, x6, x2
;;       add     x2, x2, x7
;;       add     x7, x7, x8
;;       add     x8, x8, x9
;;       add     x9, x9, x10
;;       add     x10, x10, x3
;;       add     x3, x3, x15
;;       add     x15, x15, x1
;;       add     x1, x1, x20
;;       add     x20, x20, x4
;;       cbz     w11, #0xb8
;;   b0: mov     x21, x2
;;       b       #0x68
;;   b8: add     x4, x4, x5
;;       add     x4, x4, x6
;;       add     x2, x4, x2
;;       add     x2, x2, x7
;;       add     x2, x2, x8
;;       add     x2, x2, x9
;;       add     x2, x2, x10
;;       add     x2, x2, x3
;;       add     x2, x2, x15
;;       add     x1, x2, x1
;;       add     x2, x1, x20
;;       ldp     x19, x20, [sp], #0x10
;;       ldr     x21, [sp], #0x10
;;       ldp     x29, x30, [sp], #0x10
;;       add     sp, sp, #0x50
;;       ret
;;   f8: mov     x0, x2
;;   fc: mov     x19, x2
;;  100: bl      #0x20c
;;  104: ldr     x14, [x13, #8]
;;  108: b       #0x68
;;  10c: ldr     x14, [x13, #8]
;;  110: cmp     x2, x14
;;  114: b.lo    #0x74
;;  118: mov     x0, x19
;;  11c: bl      #0x20c
;;  120: ldr     x14, [x13, #8]
;;  124: b       #0x74
;;  128: udf     #0xc11f
