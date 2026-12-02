;;! target = "x86_64"
;;! test = "compile"
;;! flags = '-Wfuel=100'

;; Twelve values live across a loop header, more than there are callee-saved
;; registers. The fuel check's call into the host is out of line and preserves
;; all registers, so it adds no spills of its own.

(module
  (func (param i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i32) (result i64)
    (loop $l
      (local.set 0 (i64.add (local.get 0) (local.get 1)))
      (local.set 1 (i64.add (local.get 1) (local.get 2)))
      (local.set 2 (i64.add (local.get 2) (local.get 3)))
      (local.set 3 (i64.add (local.get 3) (local.get 4)))
      (local.set 4 (i64.add (local.get 4) (local.get 5)))
      (local.set 5 (i64.add (local.get 5) (local.get 6)))
      (local.set 6 (i64.add (local.get 6) (local.get 7)))
      (local.set 7 (i64.add (local.get 7) (local.get 8)))
      (local.set 8 (i64.add (local.get 8) (local.get 9)))
      (local.set 9 (i64.add (local.get 9) (local.get 10)))
      (local.set 10 (i64.add (local.get 10) (local.get 11)))
      (local.set 11 (i64.add (local.get 11) (local.get 0)))
      (br_if $l (local.tee 12 (i32.sub (local.get 12) (i32.const 1)))))
    (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (i64.add (local.get 0) (local.get 1)) (local.get 2)) (local.get 3)) (local.get 4)) (local.get 5)) (local.get 6)) (local.get 7)) (local.get 8)) (local.get 9)) (local.get 10)) (local.get 11))))
;; wasm[0]::function[0]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x80, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x19a
;;   1c: subq    $0x70, %rsp
;;       movq    %rbx, 0x40(%rsp)
;;       movq    %r12, 0x48(%rsp)
;;       movq    %r13, 0x50(%rsp)
;;       movq    %r14, 0x58(%rsp)
;;       movq    %r15, 0x60(%rsp)
;;       movq    %r9, 8(%rsp)
;;       movq    %rdi, (%rsp)
;;       movq    %rdx, %r13
;;       movq    %rcx, %rdx
;;       movq    %r8, %rcx
;;       movq    0x10(%rbp), %r11
;;       movq    %r11, 0x10(%rsp)
;;       movq    0x18(%rbp), %r10
;;       movq    0x20(%rbp), %rbx
;;       movq    0x28(%rbp), %r9
;;       movq    0x30(%rbp), %rdi
;;       movq    %rdi, 0x18(%rsp)
;;       movq    0x38(%rbp), %r8
;;       movq    0x40(%rbp), %r12
;;       movq    0x48(%rbp), %rsi
;;       movq    0x50(%rbp), %rax
;;       movq    (%rsp), %rdi
;;       movq    %rax, 0x20(%rsp)
;;       movq    8(%rdi), %r15
;;       movq    (%r15), %r14
;;       movq    %r15, 0x30(%rsp)
;;       leaq    1(%r14), %r15
;;       testq   %r15, %r15
;;       jge     0x15f
;;   9b: testq   %r15, %r15
;;       jge     0x17c
;;   a4: leaq    0x35(%r15), %rax
;;       movq    %rax, 0x28(%rsp)
;;       addq    %rdx, %r13
;;       addq    %rcx, %rdx
;;       movq    8(%rsp), %r14
;;       addq    %r14, %rcx
;;       movq    0x10(%rsp), %r11
;;       addq    %r11, %r14
;;       addq    %r10, %r11
;;       addq    %rbx, %r10
;;       addq    %r9, %rbx
;;       movq    0x18(%rsp), %rdi
;;       addq    %rdi, %r9
;;       addq    %r8, %rdi
;;       addq    %r12, %r8
;;       addq    %rsi, %r12
;;       addq    %r13, %rsi
;;       movq    0x20(%rsp), %rax
;;       subl    $1, %eax
;;       je      0x10c
;;   ee: movq    0x28(%rsp), %r15
;;       movq    %r14, 8(%rsp)
;;       movq    %r11, 0x10(%rsp)
;;       movq    %rdi, 0x18(%rsp)
;;       movq    %rax, 0x20(%rsp)
;;       jmp     0x9b
;;  10c: leaq    0x4c(%r15), %rax
;;       movq    0x30(%rsp), %r15
;;       movq    %rax, (%r15)
;;       leaq    (%r13, %rdx), %rax
;;       addq    %rcx, %rax
;;       addq    %r14, %rax
;;       addq    %r11, %rax
;;       addq    %r10, %rax
;;       addq    %rbx, %rax
;;       addq    %r9, %rax
;;       addq    %rdi, %rax
;;       addq    %r8, %rax
;;       addq    %r12, %rax
;;       addq    %rsi, %rax
;;       movq    0x40(%rsp), %rbx
;;       movq    0x48(%rsp), %r12
;;       movq    0x50(%rsp), %r13
;;       movq    0x58(%rsp), %r14
;;       movq    0x60(%rsp), %r15
;;       addq    $0x70, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq    $0x50
;;  15f: leaq    1(%r14), %r11
;;  163: movq    0x30(%rsp), %rax
;;  168: movq    %r11, (%rax)
;;  16b: movq    (%rsp), %rdi
;;  16f: callq   0x2fe
;;  174: movq    (%rax), %r15
;;  177: jmp     0x9b
;;  17c: movq    0x30(%rsp), %rax
;;  181: movq    %r15, (%rax)
;;  184: movq    (%rsp), %rdi
;;  188: callq   0x2fe
;;  18d: movq    0x30(%rsp), %r15
;;  192: movq    (%r15), %r15
;;  195: jmp     0xa4
;;  19a: ud2
