;;! target = "x86_64"
;;! test = "compile"
;;! flags = "-Wgc"

;; The bounds checks of bulk operations are hardened against speculative
;; execution like those of loads and stores: in addition to the conditional
;; traps, the addresses (and lengths, when not constant) handed to the
;; operation are forced to zero with a `cmov` if a bounds check fails. For
;; 64-bit indices that includes the `index + length` addition wrapping around.

(module
  (memory $m32 1)
  (memory $m64 i64 1)
  (data $d "0123456789abcdef")
  (type $a (array (mut i64)))

  ;; Constant-length copy, expanded inline.
  (func $copy64_const (param i64)
    (memory.copy $m64 $m64 (i64.const 0) (local.get 0) (i64.const 8))
  )

  ;; Dynamic-length copy, through a libcall.
  (func $copy64_dynamic (param i64 i64 i64)
    (memory.copy $m64 $m64 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $fill64 (param i64 i32 i64)
    (memory.fill $m64 (local.get 0) (local.get 1) (local.get 2))
  )

  (func $init32 (param i32)
    (memory.init $m32 $d (i32.const 0) (local.get 0) (i32.const 8))
  )

  (func $array_copy (param (ref $a) i32 (ref $a) i32)
    (array.copy $a $a (local.get 0) (local.get 1) (local.get 2) (local.get 3) (i32.const 1))
  )
)
;; wasm[0]::function[0]::copy64_const:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    0x58(%rdi), %rax
;;       cmpq    $8, %rax
;;       jb      0x5a
;;   12: movq    0x50(%rdi), %rsi
;;       movq    %rdx, %rdi
;;       addq    $8, %rdi
;;       jb      0x5c
;;   23: cmpq    %rax, %rdi
;;       seta    %cl
;;       cmpq    %rax, %rdi
;;       ja      0x5e
;;   32: cmpq    %rdx, %rdi
;;       setb    %dil
;;       orl     %edi, %ecx
;;       xorq    %rdi, %rdi
;;       addq    %rsi, %rdx
;;       testb   %cl, %cl
;;       cmovneq %rdi, %rdx
;;       movq    (%rdx), %rcx
;;       cmpq    $8, %rax
;;       cmovbq  %rdi, %rsi
;;       movq    %rcx, (%rsi)
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   5a: ud2
;;   5c: ud2
;;   5e: ud2
;;
;; wasm[0]::function[1]::copy64_dynamic:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x20, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x114
;;   79: subq    $0x10, %rsp
;;       movq    %rbx, (%rsp)
;;       movq    0x58(%rdi), %rbx
;;       movq    %rdx, %r10
;;       addq    %r8, %r10
;;       jb      0x116
;;   91: cmpq    %rbx, %r10
;;       seta    %al
;;       cmpq    %rbx, %r10
;;       ja      0x118
;;   a0: movq    0x50(%rdi), %r9
;;       movq    %rcx, %r11
;;       addq    %r8, %r11
;;       jb      0x11a
;;   b0: cmpq    %rbx, %r11
;;       seta    %sil
;;       cmpq    %rbx, %r11
;;       ja      0x11c
;;   c0: cmpq    %rdx, %r10
;;       setb    %r10b
;;       orl     %r10d, %eax
;;       xorq    %r10, %r10
;;       addq    %r9, %rdx
;;       movq    %rdx, %rbx
;;       testb   %al, %al
;;       cmovneq %r10, %rdx
;;       movq    %rdx, %rbx
;;       cmpq    %rcx, %r11
;;       setb    %dl
;;       orl     %edx, %esi
;;       leaq    (%r9, %rcx), %rdx
;;       testb   %sil, %sil
;;       cmovneq %r10, %rdx
;;       testb   %al, %al
;;       cmovneq %r10, %r8
;;       testb   %sil, %sil
;;       movq    %r8, %rcx
;;       cmovneq %r10, %rcx
;;       movq    %rbx, %rsi
;;       callq   0x54e
;;       movq    (%rsp), %rbx
;;       addq    $0x10, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  114: ud2
;;  116: ud2
;;  118: ud2
;;  11a: ud2
;;  11c: ud2
;;
;; wasm[0]::function[2]::fill64:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x10, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x18a
;;  139: movq    %rcx, %r10
;;       movq    0x58(%rdi), %r9
;;       movq    %rdx, %rsi
;;       addq    %r8, %rsi
;;       jb      0x18c
;;  14c: cmpq    %r9, %rsi
;;       seta    %al
;;       cmpq    %r9, %rsi
;;       ja      0x18e
;;  15b: cmpq    %rdx, %rsi
;;       setb    %sil
;;       orl     %esi, %eax
;;       xorq    %rsi, %rsi
;;       addq    0x50(%rdi), %rdx
;;       testb   %al, %al
;;       cmovneq %rsi, %rdx
;;       testb   %al, %al
;;       movq    %r8, %rcx
;;       cmovneq %rsi, %rcx
;;       movq    %rdx, %rsi
;;       movq    %r10, %rdx
;;       callq   0x577
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  18a: ud2
;;  18c: ud2
;;  18e: ud2
;;
;; wasm[0]::function[3]::init32:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    0x48(%rdi), %rax
;;       cmpq    $8, %rax
;;       jb      0x1ec
;;  1b2: movl    0x68(%rdi), %ecx
;;       movl    %edx, %r10d
;;       leaq    8(%r10), %rdx
;;       movl    %ecx, %esi
;;       cmpq    %rsi, %rdx
;;       ja      0x1ee
;;  1c7: xorq    %rcx, %rcx
;;       addq    0x60(%rdi), %r10
;;       cmpq    %rsi, %rdx
;;       cmovaq  %rcx, %r10
;;       movq    (%r10), %rdx
;;       movq    0x40(%rdi), %rsi
;;       cmpq    $8, %rax
;;       cmovbq  %rcx, %rsi
;;       movq    %rdx, (%rsi)
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  1ec: ud2
;;  1ee: ud2
;;
;; wasm[0]::function[4]::array_copy:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x30, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x315
;;  219: subq    $0x30, %rsp
;;       movq    %rbx, (%rsp)
;;       movq    %r12, 8(%rsp)
;;       movq    %r13, 0x10(%rsp)
;;       movq    %r14, 0x18(%rsp)
;;       movq    %r15, 0x20(%rsp)
;;       testl   %edx, %edx
;;       je      0x317
;;  23d: movq    8(%rdi), %rsi
;;       movq    0x18(%rsi), %r15
;;       movl    %edx, %eax
;;       leaq    (%r15, %rax), %rdi
;;       movl    0x10(%r15, %rax), %edx
;;       movl    %ecx, %ebx
;;       movl    $1, %eax
;;       leaq    1(%rbx), %r10
;;       movl    %edx, %r12d
;;       cmpq    %r12, %r10
;;       ja      0x319
;;  267: testl   %r8d, %r8d
;;       je      0x31b
;;  270: movl    %r8d, %ecx
;;       leaq    (%r15, %rcx), %rdx
;;       movl    0x10(%r15, %rcx), %ecx
;;       movl    %r9d, %r8d
;;       leaq    1(%r8), %r9
;;       movl    %ecx, %r11d
;;       cmpq    %r11, %r9
;;       ja      0x31d
;;  28f: movq    0x20(%rsi), %r14
;;       xorq    %r13, %r13
;;       leaq    0x18(%rdi, %rbx, 8), %rsi
;;       cmpq    %r12, %r10
;;       cmovaq  %r13, %rsi
;;       cmpq    %r12, %r10
;;       cmovaq  %r13, %rax
;;       cmpq    %r11, %r9
;;       cmovaq  %r13, %rax
;;       shlq    $3, %rax
;;       movq    %rsi, %rdi
;;       addq    %rax, %rdi
;;       jb      0x31f
;;  2c0: leaq    (%r15, %r14), %rcx
;;       cmpq    %rcx, %rdi
;;       ja      0x321
;;  2cd: leaq    0x18(%rdx, %r8, 8), %rdx
;;       cmpq    %r11, %r9
;;       cmovaq  %r13, %rdx
;;       movq    %rdx, %rdi
;;       addq    %rax, %rdi
;;       jb      0x323
;;  2e5: cmpq    %rcx, %rdi
;;       ja      0x325
;;  2ee: movq    (%rdx), %rax
;;       movq    %rax, (%rsi)
;;       movq    (%rsp), %rbx
;;       movq    8(%rsp), %r12
;;       movq    0x10(%rsp), %r13
;;       movq    0x18(%rsp), %r14
;;       movq    0x20(%rsp), %r15
;;       addq    $0x30, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  315: ud2
;;  317: ud2
;;  319: ud2
;;  31b: ud2
;;  31d: ud2
;;  31f: ud2
;;  321: ud2
;;  323: ud2
;;  325: ud2
