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
;;       ja      0x2ac
;;   15: pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x20, %rsp
;;       movq    %r14, 0x10(%rsp)
;;       movq    %rdi, %r14
;;       movdqu  %xmm0, (%rsp)
;;       xorpd   %xmm0, %xmm0
;;       movdqu  (%rsp), %xmm1
;;       cvtss2sd %xmm1, %xmm0
;;       ucomisd %xmm0, %xmm0
;;       jp      0xcf
;;       jne     0xcf
;;   47: movq    %r14, %rdi
;;       callq   0x221
;;       movabsq $13830554455654793216, %rax
;;       movq    %rax, %xmm1
;;       ucomisd %xmm0, %xmm1
;;       jae     0xb8
;;   68: ucomisd 0x80(%rip), %xmm0
;;       jae     0xa1
;;   76: movl    $0xffffffff, %ecx
;;       movdqu  (%rsp), %xmm1
;;       ucomiss %xmm1, %xmm1
;;       jp      0xe6
;;   89: cvttss2si %xmm1, %rax
;;       cmpq    %rcx, %rax
;;       ja      0xe8
;;   97: movq    0x10(%rsp), %r14
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   a1: movl    $6, %esi
;;   a6: movq    %r14, %rdi
;;   a9: callq   0x24e
;;   ae: movq    %r14, %rdi
;;   b1: callq   0x27f
;;   b6: ud2
;;   b8: movl    $6, %esi
;;   bd: movq    %r14, %rdi
;;   c0: callq   0x24e
;;   c5: movq    %r14, %rdi
;;   c8: callq   0x27f
;;   cd: ud2
;;   cf: movl    $8, %esi
;;   d4: movq    %r14, %rdi
;;   d7: callq   0x24e
;;   dc: movq    %r14, %rdi
;;   df: callq   0x27f
;;   e4: ud2
;;   e6: ud2
;;   e8: ud2
;;   ea: addb    %al, (%rax)
;;   ec: addb    %al, (%rax)
;;   ee: addb    %al, (%rax)
;;   f0: addb    %al, (%rax)
;;   f2: addb    %al, (%rax)
;;   f4: addb    %al, (%rax)
;;   f6: lock addb %al, (%r8)
;;   fa: addb    %al, (%rax)
;;   fc: addb    %al, (%rax)
;;   fe: addb    %al, (%rax)
