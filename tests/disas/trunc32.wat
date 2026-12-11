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
;;       jp      0xf1
;;       jne     0xf1
;;   47: movq    %rbx, %rdi
;;       callq   0x241
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xda
;;   68: ucomisd 0xa0(%rip), %xmm0
;;       jae     0xc3
;;   76: movdqu  (%rsp), %xmm2
;;       movl    $0x4f000000, %ecx
;;       movd    %ecx, %xmm1
;;       ucomiss %xmm1, %xmm2
;;       jae     0xa1
;;       jp      0x108
;;   93: cvttss2si %xmm2, %eax
;;       testl   %eax, %eax
;;       jge     0xb9
;;   9f: ud2
;;       movaps  %xmm2, %xmm0
;;       subss   %xmm1, %xmm0
;;       cvttss2si %xmm0, %eax
;;       testl   %eax, %eax
;;       jl      0x10a
;;   b4: addl    $0x80000000, %eax
;;       movq    0x10(%rsp), %rbx
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   c3: movl    $6, %esi
;;   c8: movq    %rbx, %rdi
;;   cb: callq   0x26e
;;   d0: movq    %rbx, %rdi
;;   d3: callq   0x29f
;;   d8: ud2
;;   da: movl    $6, %esi
;;   df: movq    %rbx, %rdi
;;   e2: callq   0x26e
;;   e7: movq    %rbx, %rdi
;;   ea: callq   0x29f
;;   ef: ud2
;;   f1: movl    $8, %esi
;;   f6: movq    %rbx, %rdi
;;   f9: callq   0x26e
;;   fe: movq    %rbx, %rdi
;;  101: callq   0x29f
;;  106: ud2
;;  108: ud2
;;  10a: ud2
;;  10c: addb    %al, (%rax)
;;  10e: addb    %al, (%rax)
;;  110: addb    %al, (%rax)
;;  112: addb    %al, (%rax)
;;  114: addb    %al, (%rax)
;;  116: lock addb %al, (%r8)
;;  11a: addb    %al, (%rax)
;;  11c: addb    %al, (%rax)
;;  11e: addb    %al, (%rax)
