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
;;       addq    $0xf0, %r10
;;       cmpq    %rsp, %r10
;;       ja      0xa79
;;  2fc: subq    $0xe0, %rsp
;;       movq    %rbx, 0xb0(%rsp)
;;       movq    %r12, 0xb8(%rsp)
;;       movq    %r13, 0xc0(%rsp)
;;       movq    %r14, 0xc8(%rsp)
;;       movq    %r15, 0xd0(%rsp)
;;       movq    0x68(%rdi), %rbx
;;       movq    %rdi, 0x60(%rsp)
;;       movq    0x148(%rbx), %r8
;;       movl    (%r8), %eax
;;       movq    %r8, 0xa8(%rsp)
;;       testl   %eax, %eax
;;       je      0xa7b
;;  34e: movq    8(%rbx), %r13
;;       movq    0x80(%r13), %rax
;;       leaq    (%rsp), %r12
;;       movq    %rax, (%rsp)
;;       movl    $0, 8(%rsp)
;;       movl    $1, 0xc(%rsp)
;;       movl    0x78(%r13), %eax
;;       movl    %eax, 0x10(%rsp)
;;       movl    $0, 0x78(%r13)
;;       movl    0x7c(%r13), %eax
;;       movl    %eax, 0x14(%rsp)
;;       movl    $0, 0x7c(%r13)
;;       movq    0x90(%r13), %rcx
;;       movq    %rcx, 0x18(%rsp)
;;       movq    %r12, 0x80(%r13)
;;       cmpq    $8, %rcx
;;       jae     0x769
;;  3ae: movq    0x68(%rbx), %rsi
;;       movq    0x78(%rsi), %r8
;;       leal    -1(%rdx), %edi
;;       cmpq    %r8, %rdi
;;       jae     0x773
;;  3c2: movq    0x70(%rsi), %rsi
;;       imulq   $0x18, %rdi, %rdi
;;       movl    $0xffffffff, %r8d
;;       addl    (%rsi, %rdi), %r8d
;;       cmpl    $1, %r8d
;;       ja      0x77d
;;  3de: movl    4(%rsi, %rdi), %r8d
;;       cmpl    $2, %r8d
;;       jne     0x787
;;  3ed: movl    8(%rsi, %rdi), %eax
;;       movq    0x88(%r13), %r11
;;       movl    $2, (%r11, %rcx, 8)
;;       movl    %edx, 4(%r11, %rcx, 8)
;;       addq    $1, %rcx
;;       movq    %rcx, 0x90(%r13)
;;       movq    0x48(%rbx), %rcx
;;       movq    8(%rcx), %rcx
;;       movq    0x60(%rcx), %rsi
;;       movq    8(%rsi), %rcx
;;       movl    %eax, %eax
;;       cmpq    %rcx, %rax
;;       jae     0xa7d
;;  42e: movq    (%rsi), %rcx
;;       shlq    $4, %rax
;;       movq    8(%rcx, %rax), %rax
;;       movq    %rax, 0x98(%rsp)
;;       movq    0x80(%r13), %rax
;;       cmpq    %r12, %rax
;;       jne     0x7ac
;;  452: movq    (%rsp), %rax
;;       movq    %rax, 0x80(%r13)
;;       movq    0x18(%rsp), %rax
;;       movq    %rax, 0x90(%r13)
;;       movl    0x10(%rsp), %eax
;;       movl    %eax, 0x78(%r13)
;;       movl    0x14(%rsp), %eax
;;       movl    %eax, 0x7c(%r13)
;;       xorq    %r15, %r15
;;       leaq    0x20(%rsp), %r11
;;       movq    %r11, 0x90(%rsp)
;;       movq    0x68(%rbx), %rdi
;;       leal    -1(%rdx), %r9d
;;       imulq   $0x18, %r9, %r14
;;       movq    0x88(%r13), %r10
;;       leaq    0x40(%rsp), %r11
;;       movq    0x98(%rsp), %rax
;;       cmpq    %rax, %r15
;;       movq    %rax, 0x98(%rsp)
;;       jae     0x723
;;  4ba: movq    0xa8(%rsp), %r8
;;       movl    (%r8), %eax
;;       testl   %eax, %eax
;;       je      0xa7f
;;  4cd: movq    0x80(%r13), %rax
;;       movq    %rax, 0x20(%rsp)
;;       movl    $0, 0x28(%rsp)
;;       movl    $1, 0x2c(%rsp)
;;       movl    0x78(%r13), %eax
;;       movl    %eax, 0x30(%rsp)
;;       movl    $0, 0x78(%r13)
;;       movl    0x7c(%r13), %eax
;;       movl    %eax, 0x34(%rsp)
;;       movl    $0, 0x7c(%r13)
;;       movq    0x90(%r13), %r12
;;       movq    %r12, 0x38(%rsp)
;;       movq    0x90(%rsp), %rax
;;       movq    %rax, 0x80(%r13)
;;       cmpq    $8, %r12
;;       jae     0x7db
;;  52e: movq    0x78(%rdi), %rax
;;       cmpq    %rax, %r9
;;       jae     0x807
;;  53b: movq    0x70(%rdi), %rax
;;       movl    $0xffffffff, %ecx
;;       addl    (%rax, %r14), %ecx
;;       cmpl    $1, %ecx
;;       ja      0x833
;;  551: movl    4(%rax, %r14), %ecx
;;       cmpl    $2, %ecx
;;       jne     0x85f
;;  55f: movl    8(%rax, %r14), %eax
;;       movl    $2, (%r10, %r12, 8)
;;       movl    %edx, 4(%r10, %r12, 8)
;;       leaq    1(%r12), %r8
;;       movq    %r8, 0x90(%r13)
;;       movq    8(%rsi), %r12
;;       movl    %eax, %ecx
;;       cmpq    %r12, %rcx
;;       jae     0xa81
;;  58c: movq    (%rsi), %r12
;;       shlq    $4, %rcx
;;       movq    8(%r12, %rcx), %rax
;;       cmpq    %rax, %r15
;;       jae     0xa83
;;  5a1: movq    (%r12, %rcx), %rax
;;       movzbq  (%rax, %r15), %r12
;;       movq    0x80(%r13), %rax
;;       movq    0x90(%rsp), %rcx
;;       cmpq    %rcx, %rax
;;       jne     0x8cb
;;  5c2: movq    0x20(%rsp), %rax
;;       movq    %rax, 0x80(%r13)
;;       movq    0x38(%rsp), %rax
;;       movq    %rax, 0x90(%r13)
;;       movl    0x30(%rsp), %eax
;;       movl    %eax, 0x78(%r13)
;;       movl    0x34(%rsp), %eax
;;       movl    %eax, 0x7c(%r13)
;;       movq    0xa8(%rsp), %r8
;;       movl    (%r8), %eax
;;       testl   %eax, %eax
;;       je      0xa85
;;  5fd: movq    0x80(%r13), %rax
;;       movq    %rax, 0x40(%rsp)
;;       movl    $0, 0x48(%rsp)
;;       movl    $1, 0x4c(%rsp)
;;       movl    0x78(%r13), %eax
;;       movl    %eax, 0x50(%rsp)
;;       movl    $0, 0x78(%r13)
;;       movl    0x7c(%r13), %eax
;;       movl    %eax, 0x54(%rsp)
;;       movl    $0, 0x7c(%r13)
;;       movq    0x90(%r13), %rcx
;;       movq    %rcx, 0x58(%rsp)
;;       movq    %r11, 0x80(%r13)
;;       cmpq    $8, %rcx
;;       jae     0x92a
;;  656: movq    0x78(%rdi), %rax
;;       cmpq    %rax, %r9
;;       jae     0x956
;;  663: movq    0x70(%rdi), %rax
;;       movl    $0xffffffff, %r8d
;;       addl    (%rax, %r14), %r8d
;;       cmpl    $1, %r8d
;;       ja      0x982
;;  67b: movl    4(%rax, %r14), %r8d
;;       cmpl    $2, %r8d
;;       jne     0x9ae
;;  68a: movl    8(%rax, %r14), %eax
;;       movl    $2, (%r10, %rcx, 8)
;;       movl    %edx, 4(%r10, %rcx, 8)
;;       leaq    1(%rcx), %r8
;;       movq    %r8, 0x90(%r13)
;;       movq    8(%rsi), %r8
;;       movl    %eax, %ecx
;;       cmpq    %r8, %rcx
;;       jae     0xa87
;;  6b6: movq    (%rsi), %rax
;;       shlq    $4, %rcx
;;       movq    8(%rax, %rcx), %r8
;;       cmpq    %r8, %r15
;;       jae     0xa89
;;  6cb: movq    (%rax, %rcx), %rax
;;       addb    $1, %r12b
;;       movb    %r12b, (%rax, %r15)
;;       movq    0x80(%r13), %rax
;;       cmpq    %r11, %rax
;;       jne     0xa1a
;;  6e7: movq    0x40(%rsp), %rax
;;       movq    %rax, 0x80(%r13)
;;       movq    0x58(%rsp), %rax
;;       movq    %rax, 0x90(%r13)
;;       movl    0x50(%rsp), %eax
;;       movl    %eax, 0x78(%r13)
;;       movl    0x54(%rsp), %eax
;;       movl    %eax, 0x7c(%r13)
;;       addq    $1, %r15
;;       movq    0x98(%rsp), %rax
;;       jmp     0x4a9
;;  723: movq    0x60(%rsp), %rcx
;;       movq    0x38(%rcx), %rax
;;       movq    0x48(%rcx), %rdi
;;       movq    %rcx, %rsi
;;       callq   *%rax
;;       movq    0xb0(%rsp), %rbx
;;       movq    0xb8(%rsp), %r12
;;       movq    0xc0(%rsp), %r13
;;       movq    0xc8(%rsp), %r14
;;       movq    0xd0(%rsp), %r15
;;       addq    $0xe0, %rsp
;;       movq    %rbp, %rsp
;;       popq    %rbp
;;       retq
;;  769: movq    %rdx, 0x68(%rsp)
;;  76e: jmp     0x78c
;;  773: movq    %rdx, 0x68(%rsp)
;;  778: jmp     0x78c
;;  77d: movq    %rdx, 0x68(%rsp)
;;  782: jmp     0x78c
;;  787: movq    %rdx, 0x68(%rsp)
;;  78c: movq    0x98(%rbx), %r10
;;  793: movq    0x68(%rbx), %rdi
;;  797: movq    0x68(%rsp), %rdx
;;  79c: movq    %rbx, %rsi
;;  79f: callq   *%r10
;;  7a2: movq    0x68(%rsp), %rdx
;;  7a7: jmp     0x413
;;  7ac: movq    %rdx, 0x68(%rsp)
;;  7b1: movq    %rsi, 0xa0(%rsp)
;;  7b9: movq    0xb8(%rbx), %rax
;;  7c0: movq    0x68(%rbx), %rdi
;;  7c4: movq    %rbx, %rsi
;;  7c7: callq   *%rax
;;  7c9: movq    0x68(%rsp), %rdx
;;  7ce: movq    0xa0(%rsp), %rsi
;;  7d6: jmp     0x479
;;  7db: movq    %rdx, 0x68(%rsp)
;;  7e0: movq    %r11, 0x70(%rsp)
;;  7e5: movq    %r10, 0x78(%rsp)
;;  7ea: movq    %r9, 0x80(%rsp)
;;  7f2: movq    %rdi, 0x88(%rsp)
;;  7fa: movq    %rsi, 0xa0(%rsp)
;;  802: jmp     0x886
;;  807: movq    %rdx, 0x68(%rsp)
;;  80c: movq    %r11, 0x70(%rsp)
;;  811: movq    %r10, 0x78(%rsp)
;;  816: movq    %r9, 0x80(%rsp)
;;  81e: movq    %rdi, 0x88(%rsp)
;;  826: movq    %rsi, 0xa0(%rsp)
;;  82e: jmp     0x886
;;  833: movq    %rdx, 0x68(%rsp)
;;  838: movq    %r11, 0x70(%rsp)
;;  83d: movq    %r10, 0x78(%rsp)
;;  842: movq    %r9, 0x80(%rsp)
;;  84a: movq    %rdi, 0x88(%rsp)
;;  852: movq    %rsi, 0xa0(%rsp)
;;  85a: jmp     0x886
;;  85f: movq    %rdx, 0x68(%rsp)
;;  864: movq    %r11, 0x70(%rsp)
;;  869: movq    %r10, 0x78(%rsp)
;;  86e: movq    %r9, 0x80(%rsp)
;;  876: movq    %rdi, 0x88(%rsp)
;;  87e: movq    %rsi, 0xa0(%rsp)
;;  886: movq    0x98(%rbx), %rcx
;;  88d: movq    0x68(%rsp), %rdx
;;  892: movq    %rbx, %rsi
;;  895: movq    0x88(%rsp), %rdi
;;  89d: callq   *%rcx
;;  89f: movq    0x68(%rsp), %rdx
;;  8a4: movq    0xa0(%rsp), %rsi
;;  8ac: movq    0x88(%rsp), %rdi
;;  8b4: movq    0x80(%rsp), %r9
;;  8bc: movq    0x78(%rsp), %r10
;;  8c1: movq    0x70(%rsp), %r11
;;  8c6: jmp     0x57d
;;  8cb: movq    %rdx, 0x68(%rsp)
;;  8d0: movq    %r11, 0x70(%rsp)
;;  8d5: movq    %r10, 0x78(%rsp)
;;  8da: movq    %r9, 0x80(%rsp)
;;  8e2: movq    %rdi, 0x88(%rsp)
;;  8ea: movq    %rsi, 0xa0(%rsp)
;;  8f2: movq    0xb8(%rbx), %rax
;;  8f9: movq    %rbx, %rsi
;;  8fc: callq   *%rax
;;  8fe: movq    0x68(%rsp), %rdx
;;  903: movq    0xa0(%rsp), %rsi
;;  90b: movq    0x88(%rsp), %rdi
;;  913: movq    0x80(%rsp), %r9
;;  91b: movq    0x78(%rsp), %r10
;;  920: movq    0x70(%rsp), %r11
;;  925: jmp     0x5ea
;;  92a: movq    %rdx, 0x68(%rsp)
;;  92f: movq    %r11, 0x70(%rsp)
;;  934: movq    %r10, 0x78(%rsp)
;;  939: movq    %r9, 0x80(%rsp)
;;  941: movq    %rdi, 0x88(%rsp)
;;  949: movq    %rsi, 0xa0(%rsp)
;;  951: jmp     0x9d5
;;  956: movq    %rdx, 0x68(%rsp)
;;  95b: movq    %r11, 0x70(%rsp)
;;  960: movq    %r10, 0x78(%rsp)
;;  965: movq    %r9, 0x80(%rsp)
;;  96d: movq    %rdi, 0x88(%rsp)
;;  975: movq    %rsi, 0xa0(%rsp)
;;  97d: jmp     0x9d5
;;  982: movq    %rdx, 0x68(%rsp)
;;  987: movq    %r11, 0x70(%rsp)
;;  98c: movq    %r10, 0x78(%rsp)
;;  991: movq    %r9, 0x80(%rsp)
;;  999: movq    %rdi, 0x88(%rsp)
;;  9a1: movq    %rsi, 0xa0(%rsp)
;;  9a9: jmp     0x9d5
;;  9ae: movq    %rdx, 0x68(%rsp)
;;  9b3: movq    %r11, 0x70(%rsp)
;;  9b8: movq    %r10, 0x78(%rsp)
;;  9bd: movq    %r9, 0x80(%rsp)
;;  9c5: movq    %rdi, 0x88(%rsp)
;;  9cd: movq    %rsi, 0xa0(%rsp)
;;  9d5: movq    0x98(%rbx), %rax
;;  9dc: movq    0x68(%rsp), %rdx
;;  9e1: movq    %rbx, %rsi
;;  9e4: movq    0x88(%rsp), %rdi
;;  9ec: callq   *%rax
;;  9ee: movq    0x68(%rsp), %rdx
;;  9f3: movq    0xa0(%rsp), %rsi
;;  9fb: movq    0x88(%rsp), %rdi
;;  a03: movq    0x80(%rsp), %r9
;;  a0b: movq    0x78(%rsp), %r10
;;  a10: movq    0x70(%rsp), %r11
;;  a15: jmp     0x6a7
;;  a1a: movq    %rdx, 0x68(%rsp)
;;  a1f: movq    %r11, 0x70(%rsp)
;;  a24: movq    %r10, 0x78(%rsp)
;;  a29: movq    %r9, 0x80(%rsp)
;;  a31: movq    %rdi, 0x88(%rsp)
;;  a39: movq    %rsi, 0xa0(%rsp)
;;  a41: movq    0xb8(%rbx), %rax
;;  a48: movq    %rbx, %rsi
;;  a4b: callq   *%rax
;;  a4d: movq    0x68(%rsp), %rdx
;;  a52: movq    0xa0(%rsp), %rsi
;;  a5a: movq    0x88(%rsp), %rdi
;;  a62: movq    0x80(%rsp), %r9
;;  a6a: movq    0x78(%rsp), %r10
;;  a6f: movq    0x70(%rsp), %r11
;;  a74: jmp     0x70f
;;  a79: ud2
;;  a7b: ud2
;;  a7d: ud2
;;  a7f: ud2
;;  a81: ud2
;;  a83: ud2
;;  a85: ud2
;;  a87: ud2
;;  a89: ud2
