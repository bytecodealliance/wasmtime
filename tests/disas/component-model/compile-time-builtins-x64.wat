;;! target = "x86_64"
;;! test = "compile"
;;! filter = "wasm[1]::function"
;;! flags = "-C inlining=y -Wconcurrency-support=y"
;;! unsafe_intrinsics = "unsafe-intrinsics"

(component
    (import "unsafe-intrinsics"
         (instance $intrinsics
             (export "store-data-address" (func (result u64)))
             (export "u64-native-load" (func (param "pointer" u64) (result u64)))
             (export "u8-native-load" (func (param "pointer" u64) (result u8)))
             (export "u8-native-store" (func (param "pointer" u64) (param "value" u8)))
         )
    )

    (component $HostBuf
    (import "unsafe-intrinsics"
        (instance $intrinsics
            (export "store-data-address" (func (result u64)))
            (export "u64-native-load" (func (param "pointer" u64) (result u64)))
            (export "u8-native-load" (func (param "pointer" u64) (result u8)))
            (export "u8-native-store" (func (param "pointer" u64) (param "value" u8)))
        )
    )

    ;; A host buffer. Its rep is an index into the store data's
    ;; `ExposedVec<ExposedBuf>`.
    (type $host-buf (resource (rep i32)))
    (core func $host-buf-new (canon resource.new $host-buf))

    ;; The core Wasm module that implements the safe API.
    ;;
    ;; This component defines the `host-buf` resource, so lifted `borrow`s
    ;; of it arrive as reps rather than handles.
    (core module $host-buf-impl
        (import "" "store-data-address" (func $store-data-address (result i64)))
        (import "" "u64-native-load" (func $u64-native-load (param i64) (result i64)))
        (import "" "u8-native-load" (func $u8-native-load (param i64) (result i32)))
        (import "" "u8-native-store" (func $u8-native-store (param i64 i32)))
        (import "" "host-buf-new" (func $host-buf-new (param i32) (result i32)))

        ;; Load the `ExposedVec::ptr` field
        (func $get-vec-ptr (result i64)
            (call $u64-native-load (i64.add (call $store-data-address) (i64.const 0)))
        )

        ;; Load the `ExposedVec::len` field
        (func $get-vec-len (result i64)
            (call $u64-native-load (i64.add (call $store-data-address) (i64.const 8)))
        )

        ;; Check that `$index` is within the `ExposedVec`'s bounds, raising
        ;; a trap otherwise.
        (func $vec-bounds-check (param $index i32)
            (if (i64.lt_u (i64.extend_i32_u (local.get $index)) (call $get-vec-len))
                (then (return))
                (else (unreachable))
            )
        )

        ;; Get the address of the `$buf`th `ExposedBuf` in the
        ;; `ExposedVec`, raising a trap on out-of-bounds accesses.
        (func $get-buf-addr (param $buf i32) (result i64)
            (call $vec-bounds-check (local.get $buf))
            (i64.add (call $get-vec-ptr)
                     ;; `size_of::<ExposedBuf>() == 16`
                     (i64.mul (i64.extend_i32_u (local.get $buf)) (i64.const 16)))
        )

        ;; Load the `$buf`th `ExposedBuf::buf_ptr` field
        (func $get-buf-ptr (param $buf i32) (result i64)
            (call $u64-native-load (i64.add (call $get-buf-addr (local.get $buf))
                                            (i64.const 0)))
        )

        ;; Load the `$buf`th `ExposedBuf::buf_len` field
        (func $get-buf-len (param $buf i32) (result i64)
            (call $u64-native-load (i64.add (call $get-buf-addr (local.get $buf))
                                            (i64.const 8)))
        )

        ;; Check that `$i` is within the `$buf`th `ExposedBuf` buffer's
        ;; bounds, raising a trap otherwise.
        (func $buf-bounds-check (param $buf i32) (param $i i64)
            (if (i64.lt_u (local.get $i) (call $get-buf-len (local.get $buf)))
                (then (return))
                (else (unreachable))
            )
        )

        ;; A safe function to create a `host-buf` resource for the
        ;; `$index`th `ExposedBuf`, raising a trap on out-of-bounds
        ;; indices.
        (func (export "new") (param $index i32) (result i32)
            (call $vec-bounds-check (local.get $index))
            (call $host-buf-new (local.get $index))
        )

        ;; A safe function to get the `i`th byte from an `ExposedBuf`'s
        ;; buffer, raising a trap on out-of-bounds accesses.
        (func (export "get") (param $buf i32) (param $i i64) (result i32)
            (call $buf-bounds-check (local.get $buf) (local.get $i))
            (call $u8-native-load (i64.add (call $get-buf-ptr (local.get $buf))
                                           (local.get $i)))
        )

        ;; A safe function to set the `i`th byte in an `ExposedBuf`'s
        ;; buffer, raising a trap on out-of-bounds accesses.
        (func (export "set") (param $buf i32) (param $i i64) (param $value i32)
            (call $buf-bounds-check (local.get $buf) (local.get $i))
            (call $u8-native-store (i64.add (call $get-buf-ptr (local.get $buf))
                                            (local.get $i))
                                   (local.get $value))
        )

        ;; A safe function to get the length of an `ExposedBuf`'s buffer.
        (func (export "len") (param $buf i32) (result i64)
            (call $get-buf-len (local.get $buf))
        )
    )

    ;; Lower the imported intrinsics from component functions to core functions.
    (core func $store-data-address' (canon lower (func $intrinsics "store-data-address")))
    (core func $u64-native-load' (canon lower (func $intrinsics "u64-native-load")))
    (core func $u8-native-load' (canon lower (func $intrinsics "u8-native-load")))
    (core func $u8-native-store' (canon lower (func $intrinsics "u8-native-store")))

    ;; Instantiate our safe API implementation, passing in the lowered unsafe
    ;; intrinsics as its imports.
    (core instance $instance
        (instantiate $host-buf-impl
            (with "" (instance
                (export "store-data-address" (func $store-data-address'))
                (export "u64-native-load" (func $u64-native-load'))
                (export "u8-native-load" (func $u8-native-load'))
                (export "u8-native-store" (func $u8-native-store'))
                (export "host-buf-new" (func $host-buf-new))
            ))
        )
    )

    ;; Export the resource type and lift the safe API's exports from core
    ;; functions to component functions and export them.
    (export $host-buf' "host-buf" (type $host-buf))
    (func (export "new") (param "index" u32) (result (own $host-buf'))
        (canon lift (core func $instance "new"))
    )
    (func (export "get") (param "buf" (borrow $host-buf')) (param "i" u64) (result u8)
        (canon lift (core func $instance "get"))
    )
    (func (export "set") (param "buf" (borrow $host-buf')) (param "i" u64) (param "value" u8)
        (canon lift (core func $instance "set"))
    )
    (func (export "len") (param "buf" (borrow $host-buf')) (result u64)
        (canon lift (core func $instance "len"))
    )
)
    (instance $host-buf (instantiate $HostBuf (with "unsafe-intrinsics" (instance $intrinsics))))

    (component $Guest
        ;; Import the safe API.
        (import "host-buf"
            (instance $host-buf
                (export "host-buf" (type $host-buf (sub resource)))
                (export "get" (func (param "buf" (borrow $host-buf)) (param "i" u64) (result u8)))
                (export "set" (func (param "buf" (borrow $host-buf)) (param "i" u64) (param "value" u8)))
                (export "len" (func (param "buf" (borrow $host-buf)) (result u64)))
            )
        )
        (alias export $host-buf "host-buf" (type $host-buf))

        ;; Define this component's core module implementation.
        (core module $main-impl
            (import "" "drop" (func $drop (param i32)))
            (import "" "get" (func $get (param i32 i64) (result i32)))
            (import "" "set" (func $set (param i32 i64 i32)))
            (import "" "len" (func $len (param i32) (result i64)))

            (func (export "main") (param $buf i32)
                (local $i i64)
                (local $n i64)

                (local.set $i (i64.const 0))
                (local.set $n (call $len (local.get $buf)))

                (loop $loop
                    ;; When we have iterated over every byte in the
                    ;; buffer, exit.
                    (if (i64.ge_u (local.get $i) (local.get $n))
                        (then
                            ;; Borrows must be dropped before returning.
                            (call $drop (local.get $buf))
                            (return)))

                    ;; Increment the `i`th byte in the buffer.
                    (call $set (local.get $buf)
                               (local.get $i)
                               (i32.add (call $get (local.get $buf) (local.get $i))
                                        (i32.const 1)))

                    ;; Increment `i` and continue to the next iteration
                    ;; of the loop.
                    (local.set $i (i64.add (local.get $i) (i64.const 1)))
                    (br $loop)
                )
            )
        )

        ;; Lower the imported safe APIs from component functions to core functions.
        (core func $drop (canon resource.drop $host-buf))
        (core func $get' (canon lower (func $host-buf "get")))
        (core func $set' (canon lower (func $host-buf "set")))
        (core func $len' (canon lower (func $host-buf "len")))

        ;; Instantiate our module, providing the lowered safe APIs as imports.
        (core instance $instance
            (instantiate $main-impl
                (with "" (instance
                    (export "drop" (func $drop))
                    (export "get" (func $get'))
                    (export "set" (func $set'))
                    (export "len" (func $len'))
                ))
            )
        )

        ;; Export the host buffer resource type, so that the host can name
        ;; it, along with a lifted version of the implementation's `main` core
        ;; function.
        (export $host-buf' "host-buf" (type $host-buf))
        (func (export "main") (param "buf" (borrow $host-buf'))
            (canon lift (core func $instance "main"))
        )
    )
    (instance $guest (instantiate $Guest (with "host-buf" (instance $host-buf))))

    (export $host-buf "host-buf" (type $guest "host-buf"))
    (export "main" (func $guest "main") (func (param "buf" (borrow $host-buf))))
)

;; wasm[1]::function[4]:
;;       pushq   %rbp
;;       movq    %rsp, %rbp
;;       movq    8(%rdi), %r10
;;       movq    0x10(%r10), %r10
;;       addq    $0x110, %r10
;;       cmpq    %rsp, %r10
;;       ja      0xb7d
;;  2fc: subq    $0x100, %rsp
;;       movq    %rbx, 0xd0(%rsp)
;;       movq    %r12, 0xd8(%rsp)
;;       movq    %r13, 0xe0(%rsp)
;;       movq    %r14, 0xe8(%rsp)
;;       movq    %r15, 0xf0(%rsp)
;;       movq    0x68(%rdi), %rcx
;;       movq    %rdi, 0x60(%rsp)
;;       movq    0x148(%rcx), %rax
;;       movl    (%rax), %eax
;;       testl   %eax, %eax
;;       je      0xb7f
;;  345: movq    8(%rcx), %r12
;;       movq    0x78(%r12), %rdi
;;       leaq    (%rsp), %r8
;;       movq    %rdi, (%rsp)
;;       movl    $0, 8(%rsp)
;;       movl    $1, 0xc(%rsp)
;;       movl    0x70(%r12), %r13d
;;       movl    %r13d, 0x10(%rsp)
;;       movl    $0, 0x70(%r12)
;;       movl    0x74(%r12), %r14d
;;       movl    %r14d, 0x14(%rsp)
;;       movl    $0, 0x74(%r12)
;;       movq    0x88(%r12), %r15
;;       movq    %r15, 0x18(%rsp)
;;       movq    %r8, 0x78(%r12)
;;       cmpq    $8, %r15
;;       jae     0x75c
;;  3a8: movq    0x68(%rcx), %rax
;;       movq    0x78(%rax), %r9
;;       leal    -1(%rdx), %esi
;;       cmpq    %r9, %rsi
;;       jae     0x773
;;  3bc: movq    0x70(%rax), %rax
;;       imulq   $0x18, %rsi, %rsi
;;       movl    $0xffffffff, %r9d
;;       addl    (%rax, %rsi), %r9d
;;       cmpl    $1, %r9d
;;       ja      0x78a
;;  3d8: movl    4(%rax, %rsi), %r9d
;;       cmpl    $2, %r9d
;;       jne     0x7a1
;;  3e7: movl    8(%rax, %rsi), %eax
;;       movq    0x80(%r12), %rsi
;;       movl    $2, (%rsi, %r15, 8)
;;       movl    %edx, 4(%rsi, %r15, 8)
;;       leaq    1(%r15), %rsi
;;       movq    %rsi, 0x88(%r12)
;;       movq    0x48(%rcx), %rsi
;;       movq    %rcx, 0xc8(%rsp)
;;       movq    8(%rsi), %rsi
;;       movq    0x58(%rsi), %rsi
;;       movq    8(%rsi), %r10
;;       movl    %eax, %r9d
;;       cmpq    %r10, %r9
;;       jae     0xb81
;;  430: movq    (%rsi), %rax
;;       shlq    $4, %r9
;;       movq    8(%rax, %r9), %rax
;;       movq    %rax, 0xb8(%rsp)
;;       movq    0x78(%r12), %rax
;;       cmpq    %r8, %rax
;;       jne     0x7df
;;  452: movq    %rdi, 0x78(%r12)
;;       movq    %r15, 0x88(%r12)
;;       movl    %r13d, 0x70(%r12)
;;       movl    %r14d, 0x74(%r12)
;;       xorl    %r15d, %r15d
;;       leaq    0x20(%rsp), %r10
;;       movq    0xc8(%rsp), %rcx
;;       movq    %r10, 0xb0(%rsp)
;;       movq    0x68(%rcx), %r11
;;       leal    -1(%rdx), %eax
;;       movq    %rdx, 0x68(%rsp)
;;       imulq   $0x18, %rax, %rdi
;;       movq    %rax, 0xa0(%rsp)
;;       movq    0x80(%r12), %r9
;;       leaq    0x40(%rsp), %rdx
;;       movq    %rdx, 0x88(%rsp)
;;       movq    0xb8(%rsp), %rax
;;       cmpq    %rax, %r15
;;       movq    %rax, 0xb8(%rsp)
;;       jae     0x718
;;  4c7: movq    0x78(%r12), %rcx
;;       movq    %rcx, 0x20(%rsp)
;;       movl    $0, 0x28(%rsp)
;;       movl    $1, 0x2c(%rsp)
;;       movl    0x70(%r12), %ebx
;;       movl    %ebx, 0x30(%rsp)
;;       movl    $0, 0x70(%r12)
;;       movl    0x74(%r12), %r8d
;;       movl    %r8d, 0x34(%rsp)
;;       movl    $0, 0x74(%r12)
;;       movq    0x88(%r12), %r13
;;       movq    %r13, 0x38(%rsp)
;;       movq    0xb0(%rsp), %r10
;;       movq    %r10, 0x78(%r12)
;;       cmpq    $8, %r13
;;       jae     0x816
;;  52a: movq    0x78(%r11), %rax
;;       movq    0xa0(%rsp), %rdx
;;       cmpq    %rax, %rdx
;;       jae     0x853
;;  53f: movq    0x70(%r11), %rax
;;       movl    $0xffffffff, %edx
;;       addl    (%rax, %rdi), %edx
;;       cmpl    $1, %edx
;;       ja      0x890
;;  554: movl    4(%rax, %rdi), %edx
;;       cmpl    $2, %edx
;;       jne     0x8cd
;;  561: movl    8(%rax, %rdi), %eax
;;       movl    $2, (%r9, %r13, 8)
;;       movq    0x68(%rsp), %rdx
;;       movl    %edx, 4(%r9, %r13, 8)
;;       leaq    1(%r13), %rdx
;;       movq    %rdx, 0x88(%r12)
;;       movq    8(%rsi), %r10
;;       movl    %eax, %r14d
;;       cmpq    %r10, %r14
;;       jae     0xb83
;;  593: movq    (%rsi), %rdx
;;       shlq    $4, %r14
;;       movq    8(%rdx, %r14), %rax
;;       cmpq    %rax, %r15
;;       jae     0xb85
;;  5a8: movq    (%rdx, %r14), %rax
;;       movzbq  (%rax, %r15), %r14
;;       movq    0x78(%r12), %rax
;;       movq    0xb0(%rsp), %r10
;;       cmpq    %r10, %rax
;;       jne     0x95b
;;  5c7: movq    %rcx, 0x78(%r12)
;;       movq    %r13, 0x88(%r12)
;;       movl    %ebx, 0x70(%r12)
;;       movl    %r8d, 0x74(%r12)
;;       movq    0x78(%r12), %rcx
;;       movq    %rcx, 0x40(%rsp)
;;       movl    $0, 0x48(%rsp)
;;       movl    $1, 0x4c(%rsp)
;;       movl    0x70(%r12), %ebx
;;       movl    %ebx, 0x50(%rsp)
;;       movl    $0, 0x70(%r12)
;;       movl    0x74(%r12), %edx
;;       movl    %edx, 0x54(%rsp)
;;       movl    $0, 0x74(%r12)
;;       movq    0x88(%r12), %r13
;;       movq    %r13, 0x58(%rsp)
;;       movq    0x88(%rsp), %rax
;;       movq    %rax, 0x78(%r12)
;;       cmpq    $8, %r13
;;       jae     0x9bc
;;  640: movq    0x78(%r11), %r10
;;       movq    0xa0(%rsp), %rax
;;       cmpq    %r10, %rax
;;       jae     0x9fb
;;  655: movq    0x70(%r11), %rax
;;       movl    $0xffffffff, %r8d
;;       addl    (%rax, %rdi), %r8d
;;       cmpl    $1, %r8d
;;       ja      0xa3a
;;  66d: movl    4(%rax, %rdi), %r8d
;;       cmpl    $2, %r8d
;;       jne     0xa79
;;  67c: movl    8(%rax, %rdi), %eax
;;       movl    $2, (%r9, %r13, 8)
;;       movq    0x68(%rsp), %r8
;;       movl    %r8d, 4(%r9, %r13, 8)
;;       leaq    1(%r13), %r8
;;       movq    %r8, 0x88(%r12)
;;       movq    8(%rsi), %r8
;;       movl    %eax, %r10d
;;       cmpq    %r8, %r10
;;       jae     0xb87
;;  6ae: movq    (%rsi), %r8
;;       shlq    $4, %r10
;;       movq    8(%r8, %r10), %rax
;;       cmpq    %rax, %r15
;;       jae     0xb89
;;  6c3: movq    (%r8, %r10), %rax
;;       addb    $1, %r14b
;;       movb    %r14b, (%rax, %r15)
;;       movq    0x78(%r12), %r10
;;       movq    0x88(%rsp), %r8
;;       cmpq    %r8, %r10
;;       jne     0xb0b
;;  6e5: movq    %rcx, 0x78(%r12)
;;       movq    %r13, 0x88(%r12)
;;       movl    %ebx, 0x70(%r12)
;;       movl    %edx, 0x74(%r12)
;;       addq    $1, %r15
;;       movq    0xb8(%rsp), %rax
;;       movq    %r8, 0x88(%rsp)
;;       jmp     0x4b6
;;  718: movq    0x60(%rsp), %rcx
;;       movq    0x38(%rcx), %rax
;;       movq    0x48(%rcx), %rdi
;;       movq    0x68(%rsp), %rdx
;;       movq    %rcx, %rsi
;;       callq   *%rax
;;       movq    0xd0(%rsp), %rbx
;;       movq    0xd8(%rsp), %r12
;;       movq    0xe0(%rsp), %r13
;;       movq    0xe8(%rsp), %r14
;;       movq    0xf0(%rsp), %r15
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  75c: movq    %rcx, %rbx
;;  75f: movq    %rdx, 0x68(%rsp)
;;  764: movq    %r8, 0x70(%rsp)
;;  769: movq    %rdi, 0x78(%rsp)
;;  76e: jmp     0x7b3
;;  773: movq    %rcx, %rbx
;;  776: movq    %rdx, 0x68(%rsp)
;;  77b: movq    %r8, 0x70(%rsp)
;;  780: movq    %rdi, 0x78(%rsp)
;;  785: jmp     0x7b3
;;  78a: movq    %rcx, %rbx
;;  78d: movq    %rdx, 0x68(%rsp)
;;  792: movq    %r8, 0x70(%rsp)
;;  797: movq    %rdi, 0x78(%rsp)
;;  79c: jmp     0x7b3
;;  7a1: movq    %rcx, %rbx
;;  7a4: movq    %rdx, 0x68(%rsp)
;;  7a9: movq    %r8, 0x70(%rsp)
;;  7ae: movq    %rdi, 0x78(%rsp)
;;  7b3: movq    0x98(%rbx), %rax
;;  7ba: movq    0x68(%rbx), %rdi
;;  7be: movq    0x68(%rsp), %rdx
;;  7c3: movq    %rbx, %rsi
;;  7c6: callq   *%rax
;;  7c8: movq    %rbx, %rcx
;;  7cb: movq    0x68(%rsp), %rdx
;;  7d0: movq    0x78(%rsp), %rdi
;;  7d5: movq    0x70(%rsp), %r8
;;  7da: jmp     0x40c
;;  7df: movq    0xc8(%rsp), %rbx
;;  7e7: movq    %rdx, 0x68(%rsp)
;;  7ec: movq    %rsi, 0xc0(%rsp)
;;  7f4: movq    0xb8(%rbx), %rax
;;  7fb: movq    0x68(%rbx), %rdi
;;  7ff: movq    %rbx, %rsi
;;  802: callq   *%rax
;;  804: movq    0x68(%rsp), %rdx
;;  809: movq    0xc0(%rsp), %rsi
;;  811: jmp     0x469
;;  816: movq    %rsi, 0xc0(%rsp)
;;  81e: movq    %r11, 0xa8(%rsp)
;;  826: movq    %rdi, 0x98(%rsp)
;;  82e: movq    %r9, 0x90(%rsp)
;;  836: movq    %rbx, 0x80(%rsp)
;;  83e: movq    %rcx, 0x70(%rsp)
;;  843: movq    %r8, %r14
;;  846: movq    0xc8(%rsp), %rbx
;;  84e: jmp     0x905
;;  853: movq    %rsi, 0xc0(%rsp)
;;  85b: movq    %r11, 0xa8(%rsp)
;;  863: movq    %rdi, 0x98(%rsp)
;;  86b: movq    %r9, 0x90(%rsp)
;;  873: movq    %rbx, 0x80(%rsp)
;;  87b: movq    %rcx, 0x70(%rsp)
;;  880: movq    %r8, %r14
;;  883: movq    0xc8(%rsp), %rbx
;;  88b: jmp     0x905
;;  890: movq    %rsi, 0xc0(%rsp)
;;  898: movq    %r11, 0xa8(%rsp)
;;  8a0: movq    %rdi, 0x98(%rsp)
;;  8a8: movq    %r9, 0x90(%rsp)
;;  8b0: movq    %rbx, 0x80(%rsp)
;;  8b8: movq    %rcx, 0x70(%rsp)
;;  8bd: movq    %r8, %r14
;;  8c0: movq    0xc8(%rsp), %rbx
;;  8c8: jmp     0x905
;;  8cd: movq    %rsi, 0xc0(%rsp)
;;  8d5: movq    %r11, 0xa8(%rsp)
;;  8dd: movq    %rdi, 0x98(%rsp)
;;  8e5: movq    %r9, 0x90(%rsp)
;;  8ed: movq    %rbx, 0x80(%rsp)
;;  8f5: movq    %rcx, 0x70(%rsp)
;;  8fa: movq    %r8, %r14
;;  8fd: movq    0xc8(%rsp), %rbx
;;  905: movq    0x98(%rbx), %rax
;;  90c: movq    0x68(%rsp), %rdx
;;  911: movq    %rbx, %rsi
;;  914: movq    0xa8(%rsp), %rdi
;;  91c: callq   *%rax
;;  91e: movq    %rbx, 0xc8(%rsp)
;;  926: movq    0xa8(%rsp), %r11
;;  92e: movq    0x90(%rsp), %r9
;;  936: movq    %r14, %r8
;;  939: movq    0x98(%rsp), %rdi
;;  941: movq    0xc0(%rsp), %rsi
;;  949: movq    0x80(%rsp), %rbx
;;  951: movq    0x70(%rsp), %rcx
;;  956: jmp     0x583
;;  95b: movq    0xc8(%rsp), %rbx
;;  963: movq    %r9, 0x90(%rsp)
;;  96b: movq    %rdi, 0x98(%rsp)
;;  973: movq    %r11, 0xa8(%rsp)
;;  97b: movq    %rsi, 0xc0(%rsp)
;;  983: movq    0xb8(%rbx), %rax
;;  98a: movq    %rbx, %rsi
;;  98d: movq    0xa8(%rsp), %rdi
;;  995: callq   *%rax
;;  997: movq    0xc0(%rsp), %rsi
;;  99f: movq    0x98(%rsp), %rdi
;;  9a7: movq    0x90(%rsp), %r9
;;  9af: movq    0xa8(%rsp), %r11
;;  9b7: jmp     0x5de
;;  9bc: movq    %rsi, 0xc0(%rsp)
;;  9c4: movq    %r11, 0xa8(%rsp)
;;  9cc: movq    %rdi, 0x98(%rsp)
;;  9d4: movq    %r9, 0x90(%rsp)
;;  9dc: movq    %rcx, 0x80(%rsp)
;;  9e4: movq    %rbx, 0x78(%rsp)
;;  9e9: movq    %rdx, 0x70(%rsp)
;;  9ee: movq    0xc8(%rsp), %rbx
;;  9f6: jmp     0xab3
;;  9fb: movq    %rsi, 0xc0(%rsp)
;;  a03: movq    %r11, 0xa8(%rsp)
;;  a0b: movq    %rdi, 0x98(%rsp)
;;  a13: movq    %r9, 0x90(%rsp)
;;  a1b: movq    %rcx, 0x80(%rsp)
;;  a23: movq    %rbx, 0x78(%rsp)
;;  a28: movq    %rdx, 0x70(%rsp)
;;  a2d: movq    0xc8(%rsp), %rbx
;;  a35: jmp     0xab3
;;  a3a: movq    %rsi, 0xc0(%rsp)
;;  a42: movq    %r11, 0xa8(%rsp)
;;  a4a: movq    %rdi, 0x98(%rsp)
;;  a52: movq    %r9, 0x90(%rsp)
;;  a5a: movq    %rcx, 0x80(%rsp)
;;  a62: movq    %rbx, 0x78(%rsp)
;;  a67: movq    %rdx, 0x70(%rsp)
;;  a6c: movq    0xc8(%rsp), %rbx
;;  a74: jmp     0xab3
;;  a79: movq    %rsi, 0xc0(%rsp)
;;  a81: movq    %r11, 0xa8(%rsp)
;;  a89: movq    %rdi, 0x98(%rsp)
;;  a91: movq    %r9, 0x90(%rsp)
;;  a99: movq    %rcx, 0x80(%rsp)
;;  aa1: movq    %rbx, 0x78(%rsp)
;;  aa6: movq    %rdx, 0x70(%rsp)
;;  aab: movq    0xc8(%rsp), %rbx
;;  ab3: movq    0x98(%rbx), %rax
;;  aba: movq    0x68(%rsp), %rdx
;;  abf: movq    %rbx, %rsi
;;  ac2: movq    0xa8(%rsp), %rdi
;;  aca: callq   *%rax
;;  acc: movq    %rbx, 0xc8(%rsp)
;;  ad4: movq    0xa8(%rsp), %r11
;;  adc: movq    0x90(%rsp), %r9
;;  ae4: movq    0x98(%rsp), %rdi
;;  aec: movq    0xc0(%rsp), %rsi
;;  af4: movq    0x78(%rsp), %rbx
;;  af9: movq    0x70(%rsp), %rdx
;;  afe: movq    0x80(%rsp), %rcx
;;  b06: jmp     0x69e
;;  b0b: movq    0xc8(%rsp), %rbx
;;  b13: movq    %r8, 0x88(%rsp)
;;  b1b: movq    %r9, 0x90(%rsp)
;;  b23: movq    %rdi, 0x98(%rsp)
;;  b2b: movq    %r11, 0xa8(%rsp)
;;  b33: movq    %rsi, 0xc0(%rsp)
;;  b3b: movq    0xb8(%rbx), %r8
;;  b42: movq    %rbx, %rsi
;;  b45: movq    0xa8(%rsp), %rdi
;;  b4d: callq   *%r8
;;  b50: movq    0xc0(%rsp), %rsi
;;  b58: movq    0x98(%rsp), %rdi
;;  b60: movq    0x88(%rsp), %r8
;;  b68: movq    0x90(%rsp), %r9
;;  b70: movq    0xa8(%rsp), %r11
;;  b78: jmp     0x6fc
;;  b7d: ud2
;;  b7f: ud2
;;  b81: ud2
;;  b83: ud2
;;  b85: ud2
;;  b87: ud2
;;  b89: ud2
