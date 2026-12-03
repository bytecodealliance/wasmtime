;;! target = "x86_64"
;;! test = "compile"
;;! flags = ["-Wepoch-interruption=y"]

(module (func (loop (br 0))))

;; wasm[0]::function[0]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x10, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x6b
;;   19: movq    0x18(%rdi), %rax
;;       movq    (%rax), %rdx
;;       movq    8(%rdi), %rcx
;;       movq    8(%rcx), %r8
;;       cmpq    %r8, %rdx
;;       jae     0x42
;;   31: movq    (%rax), %rdx
;;       cmpq    %r8, %rdx
;;       jae     0x50
;;       jmp     0x31
;;   42: callq   0xc7
;;       movq    8(%rcx), %r8
;;       jmp     0x31
;;   50: movq    8(%rcx), %r8
;;       cmpq    %r8, %rdx
;;       jb      0x31
;;   5d: callq   0xc7
;;       movq    8(%rcx), %r8
;;       jmp     0x31
;;   6b: ud2
