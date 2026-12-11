;;! target = "x86_64"
;;! test = "compile"
;;! flags = ["-Ccranelift-sse41"]

(module
  (func $i8x16.all_true (param v128) (result i32)
    local.get 0
    i8x16.all_true
    if (result i32)
      i32.const 100
    else
      i32.const 200
    end
  )

  (func $i16x8.all_true (param v128) (result i32)
    local.get 0
    i16x8.all_true
    if (result i32)
      i32.const 100
    else
      i32.const 200
    end
  )

  (func $i32x4.all_true (param v128) (result i32)
    local.get 0
    i32x4.all_true
    if (result i32)
      i32.const 100
    else
      i32.const 200
    end
  )

  (func $i64x2.all_true (param v128) (result i32)
    local.get 0
    i64x2.all_true
    if (result i32)
      i32.const 100
    else
      i32.const 200
    end
  )

  (func $v128.any_true (param v128) (result i32)
    local.get 0
    v128.any_true
    if (result i32)
      i32.const 100
    else
      i32.const 200
    end
  )
)
;; wasm[0]::function[0]::i8x16.all_true:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       pxor    %xmm5, %xmm5
;;       pcmpeqb %xmm5, %xmm0
;;       ptest   %xmm0, %xmm0
;;       je      0x21
;;   17: movl    $0xc8, %eax
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   21: movl    $0x64, %eax
;;   26: movq    %rbp, %rsp
;;   29: popq    %rbp
;;   2a: retq
;;
;; wasm[0]::function[1]::i16x8.all_true:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       pxor    %xmm5, %xmm5
;;       pcmpeqw %xmm5, %xmm0
;;       ptest   %xmm0, %xmm0
;;       je      0x61
;;   57: movl    $0xc8, %eax
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   61: movl    $0x64, %eax
;;   66: movq    %rbp, %rsp
;;   69: popq    %rbp
;;   6a: retq
;;
;; wasm[0]::function[2]::i32x4.all_true:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       pxor    %xmm5, %xmm5
;;       pcmpeqd %xmm5, %xmm0
;;       ptest   %xmm0, %xmm0
;;       je      0xa1
;;   97: movl    $0xc8, %eax
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   a1: movl    $0x64, %eax
;;   a6: movq    %rbp, %rsp
;;   a9: popq    %rbp
;;   aa: retq
;;
;; wasm[0]::function[3]::i64x2.all_true:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       pxor    %xmm5, %xmm5
;;       pcmpeqq %xmm5, %xmm0
;;       ptest   %xmm0, %xmm0
;;       je      0xe2
;;   d8: movl    $0xc8, %eax
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   e2: movl    $0x64, %eax
;;   e7: movq    %rbp, %rsp
;;   ea: popq    %rbp
;;   eb: retq
;;
;; wasm[0]::function[4]::v128.any_true:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       ptest   %xmm0, %xmm0
;;       jne     0x119
;;  10f: movl    $0xc8, %eax
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  119: movl    $0x64, %eax
;;  11e: movq    %rbp, %rsp
;;  121: popq    %rbp
;;  122: retq
