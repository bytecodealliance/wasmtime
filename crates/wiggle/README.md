# wiggle

Runtime support for the host side of `witx` interfaces, used by the WASIp0 and
WASIp1 implementations in
[wasmtime-wasi](https://github.com/bytecodealliance/wasmtime/tree/main/crates/wasi).

Wiggle used to include a code generator, the `wiggle::from_witx!` and
`wiggle::wasmtime_integration!` macros (the `wiggle-macro` and
`wiggle-generate` crates). The code they generated for wasmtime-wasi is now
checked in as ordinary source, and the generator was removed. Wasmtime 52 is
the last release that includes it.
