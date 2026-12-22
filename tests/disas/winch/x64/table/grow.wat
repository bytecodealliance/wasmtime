;;! target = "x86_64"
;;! test = "winch"

(module
  (table $t1 0 funcref)

  (func (export "grow-by-10") (param $r funcref) (result i32)
    (table.grow $t1 (local.get $r) (i32.const 10))
  )
)


;; wasm[0]::function[0]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x10(%r11), %r11
;;       addq    $0x3c, %r11
;;       cmpq    %rsp, %r11
;;       ja      0x120
;;   1c: movq    %rdi, %r14
;;       subq    $0x20, %rsp
;;       movq    %rdi, 0x18(%rsp)
;;       movq    %rsi, 0x10(%rsp)
;;       movq    %rdx, 8(%rsp)
;;       movl    $0xa, %eax
;;       movl    %eax, %ecx
;;       movq    8(%rsp), %r11
;;       pushq   %r11
;;       subq    $4, %rsp
;;       movl    %ecx, (%rsp)
;;       subq    $4, %rsp
;;       movl    %eax, (%rsp)
;;       movq    %r14, %rdi
;;       movl    $0, %esi
;;       movl    (%rsp), %edx
;;       callq   0x252
;;       addq    $4, %rsp
;;       movq    0x24(%rsp), %r14
;;       movl    (%rsp), %ecx
;;       addq    $4, %rsp
;;       popq    %rdx
;;       movq    %rax, %rbx
;;       pushq   %rbx
;;       cmpq    $-1, %rax
;;       je      0x114
;;   8c: pushq   %rax
;;       pushq   %rdx
;;       subq    $4, %rsp
;;       movl    %ecx, (%rsp)
;;       movl    (%rsp), %eax
;;       addq    $4, %rsp
;;       popq    %rcx
;;       popq    %rdx
;;       movq    %r14, %r11
;;       movq    0x38(%r11), %rbx
;;       movl    %edx, %esi
;;       addl    %eax, %esi
;;       jb      0x122
;;   b5: cmpl    %ebx, %esi
;;       ja      0x124
;;   bd: cmpq    $0, %rax
;;       je      0x114
;;   c7: movq    %rdx, %rbx
;;       movq    %rcx, %rsi
;;       movq    %r14, %rdi
;;       movq    0x38(%rdi), %r8
;;       cmpq    %r8, %rbx
;;       jae     0x126
;;   dd: movq    %rbx, %r11
;;       imulq   $8, %r11, %r11
;;       movq    0x30(%rdi), %rdi
;;       movq    %rdi, %r9
;;       addq    %r11, %rdi
;;       cmpq    %r8, %rbx
;;       cmovaeq %r9, %rdi
;;       orq     $1, %rsi
;;       movq    %rsi, (%rdi)
;;       addq    $1, %rdx
;;       subq    $1, %rax
;;       jmp     0xbd
;;  114: popq    %rax
;;       movl    %eax, %eax
;;       addq    $0x20, %rsp
;;       popq    %rbp
;;       retq
;;  120: ud2
;;  122: ud2
;;  124: ud2
;;  126: ud2
