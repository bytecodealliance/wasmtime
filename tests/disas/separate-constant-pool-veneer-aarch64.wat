;;! target = "aarch64"
;;! test = "compile"
;;! flags = "-Ccranelift-separate-constant-pool -Ccranelift-wasmtime-linkopt-padding-between-functions=31457280"

(module
  (func $f0 (result i32) (i32.const 42))
  (func (param v128) (result v128)
    (i8x16.add
      (local.get 0)
      (v128.const i64x2 0x0123456789abcdef 0xfedcba9876543210)))
  (func (result i32) (i32.const 2))
  (func (result i32) (i32.const 3))
  (func (result i32) (i32.const 4))
  (func (result i32) (call $f0))
)
;; wasm[0]::function[0]::f0:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       mov     w2, #0x2a
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;
;; wasm[0]::function[1]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       adrp    x3, #0xf010000
;;       ldr     q5, [x3]
;;       add     v0.16b, v0.16b, v5.16b
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;
;; wasm[0]::function[2]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       mov     w2, #2
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;
;; wasm[0]::function[3]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       mov     w2, #3
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;
;; wasm[0]::function[4]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       mov     w2, #4
;;       ldp     x29, x30, [sp], #0x10
;;       ret
;;
;; wasm[0]::function[5]:
;;       stp     x29, x30, [sp, #-0x10]!
;;       mov     x29, sp
;;       ldur    x16, [x2, #8]
;;       ldur    x16, [x16, #0x10]
;;       add     x16, x16, #0x10
;;       cmp     sp, x16
;;       b.lo    #0x96000cc
;; 96000bc: mov     x3, x2
;;       bl      #0xf0001bc
;; 96000c4: ldp     x29, x30, [sp], #0x10
;;       ret
;; 96000cc: udf     #0xc11f
;;
;; .wasmtime.constants:
;; f010000: ef cd ab 89 67 45 23 01 10 32 54 76 98 ba dc fe
