;;! target = "x86_64-unknown-linux-gnu"
;;! test = "compile"
;;! flags = "-Ccompiler=cranelift -Ccranelift-has_sse41=false  -Osignals-based-traps=n"

(module
  (func (export "i64.trunc_f64_u") (param f64) (result i64)
    (i64.trunc_f64_u (local.get 0))
  )
)
;; wasm[0]::function[0]:
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x40, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x2de
;;   15: pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x20, %rsp
;;       movq    %r13, 0x10(%rsp)
;;       movq    %rdi, %r13
;;       ucomisd %xmm0, %xmm0
;;       movdqu  %xmm0, (%rsp)
;;       jp      0xfe
;;       jne     0xfe
;;   3a: movq    %r13, %rdi
;;       movdqu  (%rsp), %xmm0
;;       callq   0x253
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xe7
;;   60: ucomisd 0xb8(%rip), %xmm0
;;       jae     0xd0
;;   6e: movdqu  (%rsp), %xmm2
;;       movabsq $0x43e0000000000000, %rcx
;;       movq    %rcx, %xmm1
;;       ucomisd %xmm1, %xmm2
;;       jae     0xa3
;;       jp      0x115
;;   92: cvttsd2si %xmm2, %rax
;;       cmpq    $0, %rax
;;       jge     0xc6
;;   a1: ud2
;;       movaps  %xmm2, %xmm0
;;       subsd   %xmm1, %xmm0
;;       cvttsd2si %xmm0, %rax
;;       cmpq    $0, %rax
;;       jl      0x117
;;   b9: movabsq $9223372036854775808, %rcx
;;       addq    %rcx, %rax
;;       movq    0x10(%rsp), %r13
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   d0: movl    $6, %esi
;;   d5: movq    %r13, %rdi
;;   d8: callq   0x280
;;   dd: movq    %r13, %rdi
;;   e0: callq   0x2b1
;;   e5: ud2
;;   e7: movl    $6, %esi
;;   ec: movq    %r13, %rdi
;;   ef: callq   0x280
;;   f4: movq    %r13, %rdi
;;   f7: callq   0x2b1
;;   fc: ud2
;;   fe: movl    $8, %esi
;;  103: movq    %r13, %rdi
;;  106: callq   0x280
;;  10b: movq    %r13, %rdi
;;  10e: callq   0x2b1
;;  113: ud2
;;  115: ud2
;;  117: ud2
;;  119: addb    %al, (%rax)
;;  11b: addb    %al, (%rax)
;;  11d: addb    %al, (%rax)
;;  11f: addb    %al, (%rax)
;;  121: addb    %al, (%rax)
;;  123: addb    %al, (%rax)
;;  125: addb    %dh, %al
;;  127: addb    %al, (%r8)
;;  12a: addb    %al, (%rax)
;;  12c: addb    %al, (%rax)
;;  12e: addb    %al, (%rax)
