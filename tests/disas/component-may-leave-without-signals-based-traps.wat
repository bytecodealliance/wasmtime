;;! target = "x86_64-unknown-linux-gnu"
;;! test = "compile"
;;! flags = "-Osignals-based-traps=n"
;;! objdump = "--funcs all --filter wasm-call-component-resource-new"

(component
  (type $r (resource (rep i32)))

  (core module $m (import "" "" (func (param i32) (result i32))))

  (core func $f (canon resource.new $r))
  (core instance $i (instantiate $m (with "" (instance (export "" (func $f))))))
)
;; component-trampolines[0]-wasm-call-component-resource-new[0]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       subq    $0x10, %rsp
;;       movq    %rbx, (%rsp)
;;       movq    %rdx, %r8
;;       movq    %rbp, %rcx
;;       movq    8(%rsi), %rax
;;       movq    %rsi, %rbx
;;       movq    %rcx, 0x28(%rax)
;;       movq    %rbp, %rcx
;;       movq    8(%rcx), %rcx
;;       movq    %rcx, 0x30(%rax)
;;       movl    0x20(%rdi), %eax
;;       testl   %eax, %eax
;;       je      0x133
;;   f7: movq    8(%rdi), %rax
;;       movq    (%rax), %rax
;;       xorl    %ecx, %ecx
;;       movl    %ecx, %esi
;;       movl    %ecx, %edx
;;       movq    %r8, %rcx
;;       movl    %ecx, %ecx
;;       callq   *%rax
;;       cmpq    $-1, %rax
;;       je      0x11e
;;  115: movq    (%rsp), %rbx
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  11e: movq    %rbx, %rsi
;;  121: movq    0x10(%rsi), %rax
;;  125: movq    0x140(%rax), %rax
;;  12c: movq    %rbx, %rdi
;;  12f: callq   *%rax
;;  131: ud2
;;  133: movl    $0x17, %esi
;;  138: movq    %rbx, %rdi
;;  13b: callq   0x66
;;  140: movq    %rbx, %rdi
;;  143: callq   0x97
;;  148: ud2
