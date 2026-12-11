;;! target = "x86_64-unknown-linux-gnu"
;;! test = "compile"
;;! flags = "-Ccompiler=cranelift -Ccranelift-has_sse41=false  -Osignals-based-traps=n"

(module
  (func (export "i32.trunc_f32_u") (param f32) (result i32)
    (i32.trunc_f32_u (local.get 0))
  )
)
;; wasm[0]::function[0]:
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x40, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x2cc
;;   15: pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x20, %rsp
;;       movq    %rbx, 0x10(%rsp)
;;       movq    %rdi, %rbx
;;       movdqu  %xmm0, (%rsp)
;;       xorpd   %xmm0, %xmm0
;;       movdqu  (%rsp), %xmm1
;;       cvtss2sd %xmm1, %xmm0
;;       ucomisd %xmm0, %xmm0
;;       jp      0xf3
;;       jne     0xf3
;;   47: movq    %rbx, %rdi
;;       callq   0x241
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xdc
;;   68: ucomisd 0xa0(%rip), %xmm0
;;       jae     0xc5
;;   76: movdqu  (%rsp), %xmm2
;;       movl    $0x4f000000, %ecx
;;       movd    %ecx, %xmm1
;;       ucomiss %xmm1, %xmm2
;;       jae     0xa2
;;       jp      0x10a
;;   93: cvttss2si %xmm2, %eax
;;       cmpl    $0, %eax
;;       jge     0xbb
;;   a0: ud2
;;       movaps  %xmm2, %xmm0
;;       subss   %xmm1, %xmm0
;;       cvttss2si %xmm0, %eax
;;       cmpl    $0, %eax
;;       jl      0x10c
;;   b6: addl    $0x80000000, %eax
;;       movq    0x10(%rsp), %rbx
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   c5: movl    $6, %esi
;;   ca: movq    %rbx, %rdi
;;   cd: callq   0x26e
;;   d2: movq    %rbx, %rdi
;;   d5: callq   0x29f
;;   da: ud2
;;   dc: movl    $6, %esi
;;   e1: movq    %rbx, %rdi
;;   e4: callq   0x26e
;;   e9: movq    %rbx, %rdi
;;   ec: callq   0x29f
;;   f1: ud2
;;   f3: movl    $8, %esi
;;   f8: movq    %rbx, %rdi
;;   fb: callq   0x26e
;;  100: movq    %rbx, %rdi
;;  103: callq   0x29f
;;  108: ud2
;;  10a: ud2
;;  10c: ud2
;;  10e: addb    %al, (%rax)
;;  110: addb    %al, (%rax)
;;  112: addb    %al, (%rax)
;;  114: addb    %al, (%rax)
;;  116: lock addb %al, (%r8)
;;  11a: addb    %al, (%rax)
;;  11c: addb    %al, (%rax)
;;  11e: addb    %al, (%rax)
