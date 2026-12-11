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
;;       ja      0x2e8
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
;;       jp      0xfb
;;       jne     0xfb
;;   47: movq    %rbx, %rdi
;;       callq   0x25d
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xe4
;;   68: ucomisd 0xb0(%rip), %xmm0
;;       jae     0xcd
;;   76: movdqu  (%rsp), %xmm2
;;       movl    $0x4f000000, %eax
;;       movd    %eax, %xmm1
;;       ucomiss %xmm1, %xmm2
;;       jae     0xa2
;;       jp      0x112
;;   93: cvttss2si %xmm2, %ecx
;;       cmpl    $0, %ecx
;;       jge     0xbc
;;   a0: ud2
;;       movaps  %xmm2, %xmm0
;;       subss   %xmm1, %xmm0
;;       cvttss2si %xmm0, %ecx
;;       cmpl    $0, %ecx
;;       jl      0x114
;;   b6: addl    $0x80000000, %ecx
;;       movq    %rcx, %rax
;;       movq    0x10(%rsp), %rbx
;;       addq    $0x20, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   cd: movl    $6, %esi
;;   d2: movq    %rbx, %rdi
;;   d5: callq   0x28a
;;   da: movq    %rbx, %rdi
;;   dd: callq   0x2bb
;;   e2: ud2
;;   e4: movl    $6, %esi
;;   e9: movq    %rbx, %rdi
;;   ec: callq   0x28a
;;   f1: movq    %rbx, %rdi
;;   f4: callq   0x2bb
;;   f9: ud2
;;   fb: movl    $8, %esi
;;  100: movq    %rbx, %rdi
;;  103: callq   0x28a
;;  108: movq    %rbx, %rdi
;;  10b: callq   0x2bb
;;  110: ud2
;;  112: ud2
;;  114: ud2
;;  116: addb    %al, (%rax)
;;  118: addb    %al, (%rax)
;;  11a: addb    %al, (%rax)
;;  11c: addb    %al, (%rax)
;;  11e: addb    %al, (%rax)
;;  120: addb    %al, (%rax)
;;  122: addb    %al, (%rax)
;;  124: addb    %al, (%rax)
;;  126: lock addb %al, (%r8)
;;  12a: addb    %al, (%rax)
;;  12c: addb    %al, (%rax)
;;  12e: addb    %al, (%rax)
