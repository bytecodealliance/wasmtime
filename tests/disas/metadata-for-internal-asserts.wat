;;! target = "x86_64"
;;! test = 'compile'
;;! flags = '-Ccranelift-wasmtime_debug_checks=on -Cmetadata-for-internal-asserts'
;;! objdump = '--funcs all'

(module (func))

;; wasm[0]::function[0]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;
;; signatures[0]::wasm_to_array_trampoline:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x10, %rsp
;;       movq    %rbx, (%rsp)
;;       movl    (%rsi), %eax
;;       cmpl    $0x65726f63, %eax
;;       jne     0x6c
;;   22: movq    %rbp, %rcx
;;       movq    8(%rsi), %rax
;;       movq    %rcx, 0x28(%rax)
;;       movq    %rbp, %rcx
;;       movq    8(%rcx), %rcx
;;       movq    %rcx, 0x30(%rax)
;;       movq    8(%rdi), %r8
;;       leaq    (%rsp), %rdx
;;       xorq    %rcx, %rcx
;;       movq    %rsi, %rbx
;;       callq   *%r8
;;       testb   %al, %al
;;       je      0x5a
;;   51: movq    (%rsp), %rbx
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;   5a: movq    0x10(%rbx), %rax
;;   5e: movq    0x140(%rax), %rax
;;   65: movq    %rbx, %rdi
;;   68: callq   *%rax
;;   6a: ud2
;;       ╰─╼ trap: InternalAssert
;;   6c: ud2
;;       ╰─╼ trap: InternalAssert
