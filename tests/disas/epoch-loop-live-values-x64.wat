;;! target = "x86_64"
;;! test = "compile"
;;! flags = ["-Wepoch-interruption=y"]

;; Twelve values live across a loop header, more than there are callee-saved
;; registers. The epoch check's call into the host is out of line and preserves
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
;;       addq    $0x70, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x17e
;;   19: subq    $0x60, %rsp
;;       movq    %rbx, 0x30(%rsp)
;;       movq    %r12, 0x38(%rsp)
;;       movq    %r13, 0x40(%rsp)
;;       movq    %r14, 0x48(%rsp)
;;       movq    %r15, 0x50(%rsp)
;;       movq    %r9, 8(%rsp)
;;       movq    0x10(%rbp), %r10
;;       movq    0x18(%rbp), %r9
;;       movq    0x20(%rbp), %r11
;;       movq    0x28(%rbp), %rax
;;       movq    %rax, 0x10(%rsp)
;;       movq    0x30(%rbp), %rsi
;;       movq    0x38(%rbp), %r12
;;       movq    0x40(%rbp), %rbx
;;       movq    0x48(%rbp), %rax
;;       movq    0x50(%rbp), %r15
;;       movq    %r15, 0x18(%rsp)
;;       movq    0x18(%rdi), %r13
;;       movq    %r13, %r14
;;       movq    (%r14), %r13
;;       movq    %r14, 0x28(%rsp)
;;       movq    8(%rdi), %r15
;;       movq    8(%r15), %r14
;;       movq    %r15, 0x20(%rsp)
;;       cmpq    %r14, %r13
;;       jae     0x13e
;;   8e: movq    %rdi, (%rsp)
;;       movq    0x28(%rsp), %r13
;;       movq    (%r13), %r13
;;       cmpq    %r14, %r13
;;       jae     0x155
;;   a4: addq    %rcx, %rdx
;;       addq    %r8, %rcx
;;       movq    8(%rsp), %r13
;;       addq    %r13, %r8
;;       addq    %r10, %r13
;;       addq    %r9, %r10
;;       addq    %r11, %r9
;;       movq    0x10(%rsp), %r15
;;       addq    %r15, %r11
;;       addq    %rsi, %r15
;;       addq    %r12, %rsi
;;       addq    %rbx, %r12
;;       addq    %rax, %rbx
;;       addq    %rdx, %rax
;;       movq    0x18(%rsp), %rdi
;;       subl    $1, %edi
;;       je      0xf9
;;   e0: movq    %rdi, 0x18(%rsp)
;;       movq    %r15, 0x10(%rsp)
;;       movq    %r13, 8(%rsp)
;;       movq    0x28(%rsp), %r13
;;       jmp     0x97
;;   f9: addq    %rdx, %rcx
;;       addq    %r8, %rcx
;;       addq    %r13, %rcx
;;       addq    %r10, %rcx
;;       addq    %r9, %rcx
;;       addq    %r11, %rcx
;;       addq    %r15, %rcx
;;       addq    %rsi, %rcx
;;       addq    %r12, %rcx
;;       addq    %rbx, %rcx
;;       addq    %rcx, %rax
;;       movq    0x30(%rsp), %rbx
;;       movq    0x38(%rsp), %r12
;;       movq    0x40(%rsp), %r13
;;       movq    0x48(%rsp), %r14
;;       movq    0x50(%rsp), %r15
;;       addq    $0x60, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq    $0x50
;;  13e: movq    %rdi, (%rsp)
;;  142: callq   0x2e2
;;  147: movq    0x20(%rsp), %rdi
;;  14c: movq    8(%rdi), %r14
;;  150: jmp     0x92
;;  155: movq    0x20(%rsp), %rdi
;;  15a: movq    8(%rdi), %r14
;;  15e: cmpq    %r14, %r13
;;  161: jb      0xa4
;;  167: movq    (%rsp), %rdi
;;  16b: callq   0x2e2
;;  170: movq    0x20(%rsp), %rdi
;;  175: movq    8(%rdi), %r14
;;  179: jmp     0xa4
;;  17e: ud2
