;;! target = "x86_64"
;;! test = "winch"

;; The bounds checks of bulk memory operations are hardened against
;; speculative execution: in addition to the conditional traps, the addresses
;; and length handed to the libcall are forced to zero with a `cmov` if a
;; bounds check fails.

(module
  (memory $m32 1)
  (memory $m64 i64 1)
  (data $d "0123456789abcdef")

  (func $copy64 (param i64 i64 i64)
    (memory.copy $m64 $m64 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $fill32 (param i32 i32 i32)
    (memory.fill $m32 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $init32 (param i32 i32 i32)
    (memory.init $m32 $d (local.get 0) (local.get 1) (local.get 2))
  )
)
;; wasm[0]::function[0]::copy64:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x18(%r11), %r11
;;       addq    $0x50, %r11
;;       cmpq    %rsp, %r11
;;       ja      0x103
;;   1c: movq    %rdi, %r14
;;       subq    $0x30, %rsp
;;       movq    %rdi, 0x28(%rsp)
;;       movq    %rsi, 0x20(%rsp)
;;       movq    %rdx, 0x18(%rsp)
;;       movq    %rcx, 0x10(%rsp)
;;       movq    %r8, 8(%rsp)
;;       movq    8(%rsp), %rax
;;       movq    0x10(%rsp), %rcx
;;       movq    0x18(%rsp), %rdx
;;       movq    %rdx, %rsi
;;       addq    %rax, %rsi
;;       jb      0x105
;;   5a: movq    0x58(%r14), %rdi
;;       cmpq    %rdi, %rsi
;;       ja      0x107
;;   67: movq    0x50(%r14), %rbx
;;       addq    %rdx, %rbx
;;       movl    $0, %r8d
;;       cmpq    %rdi, %rsi
;;       cmovaq  %r8, %rbx
;;       cmovaq  %r8, %rax
;;       cmpq    %rdx, %rsi
;;       cmovbq  %r8, %rbx
;;       cmovbq  %r8, %rax
;;       movq    %rcx, %rsi
;;       addq    %rax, %rsi
;;       jb      0x109
;;   96: movq    0x58(%r14), %rdi
;;       cmpq    %rdi, %rsi
;;       ja      0x10b
;;   a3: movq    0x50(%r14), %rdx
;;       addq    %rcx, %rdx
;;       movl    $0, %r8d
;;       cmpq    %rdi, %rsi
;;       cmovaq  %r8, %rdx
;;       cmovaq  %r8, %rax
;;       cmpq    %rcx, %rsi
;;       cmovbq  %r8, %rdx
;;       cmovbq  %r8, %rax
;;       pushq   %rbx
;;       pushq   %rdx
;;       pushq   %rax
;;       subq    $8, %rsp
;;       movq    %r14, %rdi
;;       movq    0x18(%rsp), %rsi
;;       movq    0x10(%rsp), %rdx
;;       movq    8(%rsp), %rcx
;;       callq   0x3ad
;;       addq    $8, %rsp
;;       addq    $0x18, %rsp
;;       movq    0x28(%rsp), %r14
;;       addq    $0x30, %rsp
;;       popq    %rbp
;;       retq
;;  103: ud2
;;  105: ud2
;;  107: ud2
;;  109: ud2
;;  10b: ud2
;;
;; wasm[0]::function[1]::fill32:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x18(%r11), %r11
;;       addq    $0x40, %r11
;;       cmpq    %rsp, %r11
;;       ja      0x1ce
;;  12c: movq    %rdi, %r14
;;       subq    $0x20, %rsp
;;       movq    %rdi, 0x18(%rsp)
;;       movq    %rsi, 0x10(%rsp)
;;       movl    %edx, 0xc(%rsp)
;;       movl    %ecx, 8(%rsp)
;;       movl    %r8d, 4(%rsp)
;;       movl    4(%rsp), %eax
;;       movl    8(%rsp), %ecx
;;       movl    0xc(%rsp), %edx
;;       movl    %edx, %esi
;;       movl    %eax, %eax
;;       addq    %rax, %rsi
;;       movq    0x48(%r14), %rdi
;;       cmpq    %rdi, %rsi
;;       ja      0x1d0
;;  16d: movq    0x40(%r14), %rbx
;;       movl    %edx, %edx
;;       addq    %rdx, %rbx
;;       movl    $0, %r8d
;;       cmpq    %rdi, %rsi
;;       cmovaq  %r8, %rbx
;;       cmovaq  %r8, %rax
;;       movl    %eax, %eax
;;       pushq   %rbx
;;       subq    $4, %rsp
;;       movl    %ecx, (%rsp)
;;       pushq   %rax
;;       subq    $0xc, %rsp
;;       movq    %r14, %rdi
;;       movq    0x18(%rsp), %rsi
;;       movl    0x14(%rsp), %edx
;;       movq    0xc(%rsp), %rcx
;;       callq   0x3d6
;;       addq    $0xc, %rsp
;;       addq    $0x14, %rsp
;;       movq    0x18(%rsp), %r14
;;       addq    $0x20, %rsp
;;       popq    %rbp
;;       retq
;;  1ce: ud2
;;  1d0: ud2
;;
;; wasm[0]::function[2]::init32:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x18(%r11), %r11
;;       addq    $0x40, %r11
;;       cmpq    %rsp, %r11
;;       ja      0x2d7
;;  1fc: movq    %rdi, %r14
;;       subq    $0x20, %rsp
;;       movq    %rdi, 0x18(%rsp)
;;       movq    %rsi, 0x10(%rsp)
;;       movl    %edx, 0xc(%rsp)
;;       movl    %ecx, 8(%rsp)
;;       movl    %r8d, 4(%rsp)
;;       movl    4(%rsp), %eax
;;       movl    8(%rsp), %ecx
;;       movl    0xc(%rsp), %edx
;;       movl    %eax, %eax
;;       movl    %edx, %esi
;;       movl    %eax, %eax
;;       addq    %rax, %rsi
;;       movq    0x48(%r14), %rdi
;;       cmpq    %rdi, %rsi
;;       ja      0x2d9
;;  23f: movq    0x40(%r14), %rbx
;;       movl    %edx, %edx
;;       addq    %rdx, %rbx
;;       movl    $0, %r8d
;;       cmpq    %rdi, %rsi
;;       cmovaq  %r8, %rbx
;;       cmovaq  %r8, %rax
;;       movl    0x68(%r14), %edx
;;       movl    %ecx, %esi
;;       addl    %eax, %esi
;;       jb      0x2db
;;  267: cmpl    %edx, %esi
;;       ja      0x2dd
;;  26f: movq    0x60(%r14), %rdi
;;       movl    %ecx, %ecx
;;       addq    %rcx, %rdi
;;       movl    $0, %r8d
;;       cmpl    %edx, %esi
;;       cmovaq  %r8, %rdi
;;       cmovaq  %r8, %rax
;;       cmpl    %ecx, %esi
;;       cmovbq  %r8, %rdi
;;       cmovbq  %r8, %rax
;;       pushq   %rbx
;;       pushq   %rdi
;;       subq    $4, %rsp
;;       movl    %eax, (%rsp)
;;       subq    $0xc, %rsp
;;       movq    %r14, %rdi
;;       movq    0x18(%rsp), %rsi
;;       movq    0x10(%rsp), %rdx
;;       movl    0xc(%rsp), %ecx
;;       callq   0x3ad
;;       addq    $0xc, %rsp
;;       addq    $0x14, %rsp
;;       movq    0x18(%rsp), %r14
;;       addq    $0x20, %rsp
;;       popq    %rbp
;;       retq
;;  2d7: ud2
;;  2d9: ud2
;;  2db: ud2
;;  2dd: ud2
