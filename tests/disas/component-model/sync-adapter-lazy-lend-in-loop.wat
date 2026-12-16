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
;;       addq    $0xc0, %r10
;;       cmpq    %rsp, %r10
;;       ja      0x32f
;;   3c: subq    $0xb0, %rsp
;;       movq    %rbx, 0x80(%rsp)
;;       movq    %r12, 0x88(%rsp)
;;       movq    %r13, 0x90(%rsp)
;;       movq    %r14, 0x98(%rsp)
;;       movq    %r15, 0xa0(%rsp)
;;       movq    0x48(%rdi), %rdi
;;       movq    0x108(%rdi), %rax
;;       movq    %rax, 0x68(%rsp)
;;       movq    8(%rdi), %r13
;;       leaq    (%rsp), %rsi
;;       movq    0x68(%rdi), %r10
;;       movq    %rdi, 0x70(%rsp)
;;       leal    -1(%rdx), %edi
;;       movq    %rdx, %r11
;;       imulq   $0x18, %rdi, %r8
;;       movq    0x80(%r13), %r9
;;       movq    0x68(%rsp), %rdx
;;       movl    (%rdx), %eax
;;       testl   %eax, %eax
;;       je      0x331
;;   ac: movq    0x78(%r13), %r12
;;       movq    %r12, (%rsp)
;;       movl    $0, 8(%rsp)
;;       movl    $1, 0xc(%rsp)
;;       movl    0x70(%r13), %r14d
;;       movl    %r14d, 0x10(%rsp)
;;       movl    $0, 0x70(%r13)
;;       movl    0x74(%r13), %r15d
;;       movl    %r15d, 0x14(%rsp)
;;       movl    $0, 0x74(%r13)
;;       movq    0x88(%r13), %rbx
;;       movq    %rbx, 0x18(%rsp)
;;       movq    %rsi, 0x78(%r13)
;;       cmpq    $8, %rbx
;;       jae     0x1b1
;;  100: movq    0x78(%r10), %rax
;;       cmpq    %rax, %rdi
;;       jae     0x1e3
;;  10d: movq    0x70(%r10), %rax
;;       movl    $0xffffffff, %edx
;;       addl    (%rax, %r8), %edx
;;       cmpl    $1, %edx
;;       ja      0x215
;;  123: movl    4(%rax, %r8), %edx
;;       cmpl    $2, %edx
;;       jne     0x247
;;  131: movl    8(%rax, %r8), %eax
;;       movl    $2, (%r9, %rbx, 8)
;;       movq    %r11, %rdx
;;       movl    %edx, 4(%r9, %rbx, 8)
;;       leaq    1(%rbx), %r11
;;       movq    %r11, 0x88(%r13)
;;       movq    0x78(%r13), %r11
;;       cmpq    %rsi, %r11
;;       jne     0x2c2
;;  15e: movq    %r12, 0x78(%r13)
;;       movq    %rbx, 0x88(%r13)
;;       movl    %r14d, 0x70(%r13)
;;       movl    %r15d, 0x74(%r13)
;;       testl   %ecx, %ecx
;;       je      0x184
;;  179: subl    $1, %ecx
;;       movq    %rdx, %r11
;;       jmp     0x9d
;;  184: movq    0x80(%rsp), %rbx
;;       movq    0x88(%rsp), %r12
;;       movq    0x90(%rsp), %r13
;;       movq    0x98(%rsp), %r14
;;       movq    0xa0(%rsp), %r15
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  1b1: movq    %rsi, 0x60(%rsp)
;;  1b6: movq    %r10, 0x58(%rsp)
;;  1bb: movq    %rdi, 0x50(%rsp)
;;  1c0: movq    %r8, 0x48(%rsp)
;;  1c5: movq    %r9, 0x40(%rsp)
;;  1ca: movq    %r12, 0x38(%rsp)
;;  1cf: movq    %rcx, 0x30(%rsp)
;;  1d4: movq    %r11, 0x20(%rsp)
;;  1d9: movq    0x70(%rsp), %r12
;;  1de: jmp     0x274
;;  1e3: movq    %rsi, 0x60(%rsp)
;;  1e8: movq    %r10, 0x58(%rsp)
;;  1ed: movq    %rdi, 0x50(%rsp)
;;  1f2: movq    %r8, 0x48(%rsp)
;;  1f7: movq    %r9, 0x40(%rsp)
;;  1fc: movq    %r12, 0x38(%rsp)
;;  201: movq    %rcx, 0x30(%rsp)
;;  206: movq    %r11, 0x20(%rsp)
;;  20b: movq    0x70(%rsp), %r12
;;  210: jmp     0x274
;;  215: movq    %rsi, 0x60(%rsp)
;;  21a: movq    %r10, 0x58(%rsp)
;;  21f: movq    %rdi, 0x50(%rsp)
;;  224: movq    %r8, 0x48(%rsp)
;;  229: movq    %r9, 0x40(%rsp)
;;  22e: movq    %r12, 0x38(%rsp)
;;  233: movq    %rcx, 0x30(%rsp)
;;  238: movq    %r11, 0x20(%rsp)
;;  23d: movq    0x70(%rsp), %r12
;;  242: jmp     0x274
;;  247: movq    %rsi, 0x60(%rsp)
;;  24c: movq    %r10, 0x58(%rsp)
;;  251: movq    %rdi, 0x50(%rsp)
;;  256: movq    %r8, 0x48(%rsp)
;;  25b: movq    %r9, 0x40(%rsp)
;;  260: movq    %r12, 0x38(%rsp)
;;  265: movq    %rcx, 0x30(%rsp)
;;  26a: movq    %r11, 0x20(%rsp)
;;  26f: movq    0x70(%rsp), %r12
;;  274: movq    0x98(%r12), %rax
;;  27c: movq    0x20(%rsp), %rdx
;;  281: movq    %r12, %rsi
;;  284: movq    0x58(%rsp), %rdi
;;  289: callq   *%rax
;;  28b: movq    %rax, 0x28(%rsp)
;;  290: movq    %r12, 0x70(%rsp)
;;  295: movq    0x38(%rsp), %r12
;;  29a: movq    0x58(%rsp), %r10
;;  29f: movq    0x40(%rsp), %r9
;;  2a4: movq    0x48(%rsp), %r8
;;  2a9: movq    0x50(%rsp), %rdi
;;  2ae: movq    0x60(%rsp), %rsi
;;  2b3: movq    0x20(%rsp), %rdx
;;  2b8: movq    0x30(%rsp), %rcx
;;  2bd: jmp     0x151
;;  2c2: movq    0x70(%rsp), %r12
;;  2c7: movq    %rdx, 0x20(%rsp)
;;  2cc: movq    %rax, 0x28(%rsp)
;;  2d1: movq    %rcx, 0x30(%rsp)
;;  2d6: movq    %r9, 0x40(%rsp)
;;  2db: movq    %r8, 0x48(%rsp)
;;  2e0: movq    %rdi, 0x50(%rsp)
;;  2e5: movq    %r10, 0x58(%rsp)
;;  2ea: movq    %rsi, 0x60(%rsp)
;;  2ef: movq    0xb8(%r12), %r8
;;  2f7: movq    %r12, %rsi
;;  2fa: movq    0x58(%rsp), %rdi
;;  2ff: callq   *%r8
;;  302: movq    0x28(%rsp), %rax
;;  307: movq    0x30(%rsp), %rcx
;;  30c: movq    0x20(%rsp), %rdx
;;  311: movq    0x60(%rsp), %rsi
;;  316: movq    0x50(%rsp), %rdi
;;  31b: movq    0x48(%rsp), %r8
;;  320: movq    0x40(%rsp), %r9
;;  325: movq    0x58(%rsp), %r10
;;  32a: jmp     0x171
;;  32f: ud2
;;  331: ud2
