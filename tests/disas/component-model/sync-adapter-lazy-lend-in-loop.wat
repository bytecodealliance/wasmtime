;;! target = "x86_64"
;;! test = "compile"
;;! filter = "wasm[1]::function"
;;! flags = "-Cinlining=y -Wconcurrency-support=y"

;; Like `sync-adapter-lazy-lend.wat`, but does its work in a loop so we can
;; check what gets LICM'd.

(component
  (component $A
    (type $t' (resource (rep i32)))
    (export $t "t" (type $t'))

    (core func $ctor (canon resource.new $t))

    (core module $M
      (func (export "get'") (param i32) (result i32)
        (local.get 0)
      )
    )
    (core instance $m (instantiate $M))

    (func (export "[constructor]t") (param "x" u32) (result (own $t))
      (canon lift (core func $ctor))
    )
    (func (export "get") (param "self" (borrow $t)) (result u32)
      (canon lift (core func $m "get'"))
    )
  )
  (instance $a (instantiate $A))

  (component $B
    (import "a" (instance $i
      (export "t" (type $t (sub resource)))
      (export "get" (func (param "self" (borrow $t)) (result u32)))
    ))
    (alias export $i "t" (type $t))
    (alias export $i "get" (func $get))

    (core func $get' (canon lower (func $get)))

    (core module $M
      (import "" "get" (func $get (param i32) (result i32)))
      (func (export "run") (param i32 i32) (result i32)
        loop
          (call $get (local.get 0))

          local.get 1
          i32.const 0
          i32.ne
          if
            local.get 1
            i32.const 1
            i32.sub
            local.set 1
            br 1
          end

          return
        end
        unreachable
      )
    )
    (core instance $m (instantiate $M
      (with "" (instance (export "get" (func $get'))))))

    (func (export "run") (param "x" u32) (param "n" u32) (result u32)
      (canon lift (core func $m "run"))
    )
  )
  (instance $b (instantiate $B (with "a" (instance $a))))
  (export "run" (func $b "run"))
)

;; wasm[1]::function[1]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x90, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x28e
;;   3c: subq    $0x80, %rsp
;;       movq    %rbx, 0x50(%rsp)
;;       movq    %r12, 0x58(%rsp)
;;       movq    %r13, 0x60(%rsp)
;;       movq    %r14, 0x68(%rsp)
;;       movq    %r15, 0x70(%rsp)
;;       movq    0x48(%rdi), %rbx
;;       movq    0x108(%rbx), %r8
;;       movq    8(%rbx), %r13
;;       leaq    (%rsp), %rsi
;;       movq    0x68(%rbx), %r15
;;       leal    -1(%rdx), %edi
;;       imulq   $0x18, %rdi, %r12
;;       movq    0x80(%r13), %r14
;;       movl    (%r8), %eax
;;       testl   %eax, %eax
;;       je      0x290
;;   8c: movq    0x78(%r13), %rax
;;       movq    %rax, (%rsp)
;;       movl    $0, 8(%rsp)
;;       movl    $1, 0xc(%rsp)
;;       movl    0x70(%r13), %eax
;;       movl    %eax, 0x10(%rsp)
;;       movl    $0, 0x70(%r13)
;;       movl    0x74(%r13), %eax
;;       movl    %eax, 0x14(%rsp)
;;       movl    $0, 0x74(%r13)
;;       movq    0x88(%r13), %r9
;;       movq    %r9, 0x18(%rsp)
;;       movq    %rsi, 0x78(%r13)
;;       cmpq    $8, %r9
;;       jae     0x193
;;   de: movq    0x78(%r15), %rax
;;       cmpq    %rax, %rdi
;;       jae     0x1b1
;;   eb: movq    0x70(%r15), %rax
;;       movl    $0xffffffff, %r10d
;;       addl    (%rax, %r12), %r10d
;;       cmpl    $1, %r10d
;;       ja      0x1cf
;;  103: movl    4(%rax, %r12), %r10d
;;       cmpl    $2, %r10d
;;       jne     0x1ed
;;  112: movl    8(%rax, %r12), %eax
;;       movl    $2, (%r14, %r9, 8)
;;       movl    %edx, 4(%r14, %r9, 8)
;;       addq    $1, %r9
;;       movq    %r9, 0x88(%r13)
;;       movq    0x78(%r13), %r9
;;       cmpq    %rsi, %r9
;;       jne     0x23d
;;  13f: movq    (%rsp), %r9
;;       movq    %r9, 0x78(%r13)
;;       movq    0x18(%rsp), %r9
;;       movq    %r9, 0x88(%r13)
;;       movl    0x10(%rsp), %r9d
;;       movl    %r9d, 0x70(%r13)
;;       movl    0x14(%rsp), %r9d
;;       movl    %r9d, 0x74(%r13)
;;       testl   %ecx, %ecx
;;       je      0x175
;;  16d: subl    $1, %ecx
;;       jmp     0x81
;;  175: movq    0x50(%rsp), %rbx
;;       movq    0x58(%rsp), %r12
;;       movq    0x60(%rsp), %r13
;;       movq    0x68(%rsp), %r14
;;       movq    0x70(%rsp), %r15
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  193: movq    %rdx, 0x20(%rsp)
;;  198: movq    %rcx, 0x30(%rsp)
;;  19d: movq    %rdi, 0x38(%rsp)
;;  1a2: movq    %rsi, 0x40(%rsp)
;;  1a7: movq    %r8, 0x48(%rsp)
;;  1ac: jmp     0x206
;;  1b1: movq    %rdx, 0x20(%rsp)
;;  1b6: movq    %rcx, 0x30(%rsp)
;;  1bb: movq    %rdi, 0x38(%rsp)
;;  1c0: movq    %rsi, 0x40(%rsp)
;;  1c5: movq    %r8, 0x48(%rsp)
;;  1ca: jmp     0x206
;;  1cf: movq    %rdx, 0x20(%rsp)
;;  1d4: movq    %rcx, 0x30(%rsp)
;;  1d9: movq    %rdi, 0x38(%rsp)
;;  1de: movq    %rsi, 0x40(%rsp)
;;  1e3: movq    %r8, 0x48(%rsp)
;;  1e8: jmp     0x206
;;  1ed: movq    %rdx, 0x20(%rsp)
;;  1f2: movq    %rcx, 0x30(%rsp)
;;  1f7: movq    %rdi, 0x38(%rsp)
;;  1fc: movq    %rsi, 0x40(%rsp)
;;  201: movq    %r8, 0x48(%rsp)
;;  206: movq    0x98(%rbx), %rcx
;;  20d: movq    0x20(%rsp), %rdx
;;  212: movq    %rbx, %rsi
;;  215: movq    %r15, %rdi
;;  218: callq   *%rcx
;;  21a: movq    %rax, 0x28(%rsp)
;;  21f: movq    0x30(%rsp), %rcx
;;  224: movq    0x20(%rsp), %rdx
;;  229: movq    0x40(%rsp), %rsi
;;  22e: movq    0x38(%rsp), %rdi
;;  233: movq    0x48(%rsp), %r8
;;  238: jmp     0x132
;;  23d: movq    %rdx, 0x20(%rsp)
;;  242: movq    %rax, 0x28(%rsp)
;;  247: movq    %rcx, 0x30(%rsp)
;;  24c: movq    %rdi, 0x38(%rsp)
;;  251: movq    %rsi, 0x40(%rsp)
;;  256: movq    %r8, 0x48(%rsp)
;;  25b: movq    0xb8(%rbx), %r11
;;  262: movq    %rbx, %rsi
;;  265: movq    %r15, %rdi
;;  268: callq   *%r11
;;  26b: movq    0x28(%rsp), %rax
;;  270: movq    0x30(%rsp), %rcx
;;  275: movq    0x20(%rsp), %rdx
;;  27a: movq    0x40(%rsp), %rsi
;;  27f: movq    0x38(%rsp), %rdi
;;  284: movq    0x48(%rsp), %r8
;;  289: jmp     0x165
;;  28e: ud2
;;  290: ud2
