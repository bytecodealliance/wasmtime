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
;;       ja      0x2ea
;;   15: pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x20, %rsp
;;       movq    %r13, 0x10(%rsp)
;;       movq    %rdi, %r13
;;       ucomisd %xmm0, %xmm0
;;       movdqu  %xmm0, (%rsp)
;;       jp      0x105
;;       jne     0x105
;;   3a: movq    %r13, %rdi
;;       movdqu  (%rsp), %xmm0
;;       callq   0x25f
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xee
;;   60: ucomisd 0xb8(%rip), %xmm0
;;       jae     0xd7
;;   6e: movdqu  (%rsp), %xmm2
;;       movabsq $0x43e0000000000000, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm1, %xmm2
;;       jae     0xa3
;;       jp      0x11c
;;   92: cvttsd2si %xmm2, %rcx
;;       cmpq    $0, %rcx
;;       jge     0xc6
;;   a1: ud2
;;       movaps  %xmm2, %xmm0
;;       subsd   %xmm1, %xmm0
;;       cvttsd2si %xmm0, %rcx
;;       cmpq    $0, %rcx
;;       jl      0x11e
;;   b9: movabsq $9223372036854775808, %rax
;;       addq    %rax, %rcx
;;       movq    %rcx, %rax
;;       movq    0x10(%rsp), %r13
;;       addq    $0x20, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   d7: movl    $6, %esi
;;   dc: movq    %r13, %rdi
;;   df: callq   0x28c
;;   e4: movq    %r13, %rdi
;;   e7: callq   0x2bd
;;   ec: ud2
;;   ee: movl    $6, %esi
;;   f3: movq    %r13, %rdi
;;   f6: callq   0x28c
;;   fb: movq    %r13, %rdi
;;   fe: callq   0x2bd
;;  103: ud2
;;  105: movl    $8, %esi
;;  10a: movq    %r13, %rdi
;;  10d: callq   0x28c
;;  112: movq    %r13, %rdi
;;  115: callq   0x2bd
;;  11a: ud2
;;  11c: ud2
;;  11e: ud2
;;  120: addb    %al, (%rax)
;;  122: addb    %al, (%rax)
;;  124: addb    %al, (%rax)
;;  126: lock addb %al, (%r8)
;;  12a: addb    %al, (%rax)
;;  12c: addb    %al, (%rax)
;;  12e: addb    %al, (%rax)
