;;! target = "x86_64"
;;! test = "winch"
;;! flags = "-W exceptions,gc-support -C collector=null"

;; A call with tagged and default handlers records both landing pads.
(module
  (tag $e (param i32))
  (import "m" "may_throw" (func $may_throw (param i32)))

  (func (param i32) (result i32)
    (block $catch_all
      (block $tagged (result i32)
        (try_table (catch $e $tagged) (catch_all $catch_all)
          (call $may_throw (local.get 0)))
        (return (i32.const 0)))
      (return))
    (i32.const -1))

  ;; Frame offset exceeds the signed 8-bit LEA displacement range.
  (func (result i32)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    (block $catch_all
      (try_table (catch_all $catch_all)
        (call $may_throw (i32.const 0)))
      (return (i32.const 0)))
    (i32.const -1)))
;; wasm[0]::function[1]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x10(%r11), %r11
;;       addq    $0x30, %r11
;;       cmpq    %rsp, %r11
;;       ja      0xce
;;   1c: movq    %rdi, %r14
;;       subq    $0x20, %rsp
;;       movq    %rdi, 0x18(%rsp)
;;       movq    %rsi, 0x10(%rsp)
;;       movl    %edx, 0xc(%rsp)
;;       movq    0x48(%r14), %rcx
;;       movq    0x38(%r14), %rax
;;       movl    0xc(%rsp), %r11d
;;       subq    $4, %rsp
;;       movl    %r11d, (%rsp)
;;       subq    $0xc, %rsp
;;       movq    %rcx, %rdi
;;       movq    %r14, %rsi
;;       movl    0xc(%rsp), %edx
;;       callq   *%rax
;;       ├─╼ exception frame offset: SP = FP - 0x30
;;       ├─╼ exception handler: tag=0, context at [SP+0x28], handler=0x7e
;;       ╰─╼ exception handler: default handler, context at [SP+0x28], handler=0x70
;;       addq    $0x10, %rsp
;;       movq    0x18(%rsp), %r14
;;       jmp     0xb6
;;   70: leaq    -0x20(%rbp), %rsp
;;       movq    0x18(%rsp), %r14
;;       jmp     0xc0
;;   7e: leaq    -0x20(%rbp), %rsp
;;       movq    0x18(%rsp), %r14
;;       movq    8(%r14), %rcx
;;       movq    0x20(%rcx), %rdx
;;       movq    0x18(%rcx), %rcx
;;       movq    %rax, %r11
;;       addq    $0x18, %r11
;;       cmpq    %rdx, %r11
;;       ja      0xd0
;;   a6: movq    %rcx, %rdx
;;       addq    %rax, %rdx
;;       movl    0x10(%rdx), %ecx
;;       movl    %ecx, %eax
;;       jmp     0xc5
;;   b6: movl    $0, %eax
;;       jmp     0xc5
;;   c0: movl    $0xffffffff, %eax
;;       addq    $0x20, %rsp
;;       popq    %rbp
;;       retq
;;   ce: ud2
;;   d0: ud2
;;
;; wasm[0]::function[2]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r11
;;       movq    0x10(%r11), %r11
;;       addq    $0x90, %r11
;;       cmpq    %rsp, %r11
;;       ja      0x1b6
;;   fc: movq    %rdi, %r14
;;       subq    $0x90, %rsp
;;       movq    %rdi, 0x88(%rsp)
;;       movq    %rsi, 0x80(%rsp)
;;       xorq    %r11, %r11
;;       movq    %r11, 0x78(%rsp)
;;       movq    %r11, 0x70(%rsp)
;;       movq    %r11, 0x68(%rsp)
;;       movq    %r11, 0x60(%rsp)
;;       movq    %r11, 0x58(%rsp)
;;       movq    %r11, 0x50(%rsp)
;;       movq    %r11, 0x48(%rsp)
;;       movq    %r11, 0x40(%rsp)
;;       movq    %r11, 0x38(%rsp)
;;       movq    %r11, 0x30(%rsp)
;;       movq    %r11, 0x28(%rsp)
;;       movq    %r11, 0x20(%rsp)
;;       movq    %r11, 0x18(%rsp)
;;       movq    %r11, 0x10(%rsp)
;;       movq    %r11, 8(%rsp)
;;       movq    %r11, (%rsp)
;;       movq    0x48(%r14), %rcx
;;       movq    0x38(%r14), %rax
;;       movq    %rcx, %rdi
;;       movq    %r14, %rsi
;;       movl    $0, %edx
;;       callq   *%rax
;;       ├─╼ exception frame offset: SP = FP - 0x90
;;       ╰─╼ exception handler: default handler, context at [SP+0x88], handler=0x18a
;;       movq    0x88(%rsp), %r14
;;       jmp     0x19e
;;  18a: leaq    -0x90(%rbp), %rsp
;;       movq    0x88(%rsp), %r14
;;       jmp     0x1a8
;;  19e: movl    $0, %eax
;;       jmp     0x1ad
;;  1a8: movl    $0xffffffff, %eax
;;       addq    $0x90, %rsp
;;       popq    %rbp
;;       retq
;;  1b6: ud2
