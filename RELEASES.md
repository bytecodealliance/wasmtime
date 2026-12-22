## 52.0.1

Released 2026-12-22

### Fixed

* GC on another thread misses Wasm stack roots and corrupts GC heap leading to
  host panic
  [GHSA-2fwf-9c8x-wc25](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2fwf-9c8x-wc25)

* Winch: `table.copy`, `table.fill` and `table.init` desynchronise the native
  stack pointer, which can let a guest corrupt host memory
  [GHSA-pjcp-54pf-p75p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-pjcp-54pf-p75p)

* Nested Wasm entry on an async fiber gets a fresh stack limit, guest can abort
  host
  [GHSA-gcf4-4grr-pjg8](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-gcf4-4grr-pjg8)

--------------------------------------------------------------------------------

## 52.0.0

Released 2026-12-20.

### Added

* Guest debugging now has support for memory watchpoints.
  [#14775](https://github.com/bytecodealliance/wasmtime/pull/14775)

* Initial work to implement record/replay for Wasmtime has started to land.
  While not complete yet a good amount of infrastructure is landing.
  [#15183](https://github.com/bytecodealliance/wasmtime/pull/15183)
  [#15187](https://github.com/bytecodealliance/wasmtime/pull/15187)
  [#15412](https://github.com/bytecodealliance/wasmtime/pull/15412)

* Wasmtime's compilation of component-to-component adapters with `borrow<T>`
  resources has been optimized.
  [#15208](https://github.com/bytecodealliance/wasmtime/pull/15208)
  [#15217](https://github.com/bytecodealliance/wasmtime/pull/15217)
  [#15224](https://github.com/bytecodealliance/wasmtime/pull/15224)
  [#15241](https://github.com/bytecodealliance/wasmtime/pull/15241)

* The `http::Extensions` type is now exposed on wasip3 `Request` and `Response`
  types.
  [#15225](https://github.com/bytecodealliance/wasmtime/pull/15225)

* The `wasmtime-wasi-io` crate now supports a `Pollable::type_name` API for
  assistance when debugging.
  [#15286](https://github.com/bytecodealliance/wasmtime/pull/15286)

* Wasmtime now has an `Unrooted<T>` type for working with GC references on a
  read-only `Store`.
  [#15191](https://github.com/bytecodealliance/wasmtime/pull/15191)

* Wasmtime now supports the component model and WIT `map<K, V>` type by default.
  [#14801](https://github.com/bytecodealliance/wasmtime/pull/14801)

* Cranelift now has an option to place constant pools in data sections instead
  of next to functions.
  [#15344](https://github.com/bytecodealliance/wasmtime/pull/15344)

* Wasmtime has initial support for `async` and fibers on PowerPC (ELFv2).
  [#15465](https://github.com/bytecodealliance/wasmtime/pull/15465)

* Cranelift now allows tail calls with matching signatures in non-`tail` calling
  conventions.
  [#15470](https://github.com/bytecodealliance/wasmtime/pull/15470)

* The `wasmtime-wasi-http` crate now has a
  `default_send_request_with_tls_config` function to configure TLS parameters
  per-embedding.
  [#15524](https://github.com/bytecodealliance/wasmtime/pull/15524)

### Changed

* Cranelift now groups basic blocks belonging to the same loop during lowering
  to assist with live range splits.
  [#15161](https://github.com/bytecodealliance/wasmtime/pull/15161)

* Breakpoints are now managed through an adjusted API to assist with upcoming
  work related to record/replay of wasm.
  [#15185](https://github.com/bytecodealliance/wasmtime/pull/15185)

* The Pulley compilation backend is no longer implicitly enabled on all
  platforms and must be explicitly enabled on platforms that have a native
  backend in Cranelift.
  [#15226](https://github.com/bytecodealliance/wasmtime/pull/15226)

* Wasmtime now requires Rust 1.98.0 to compile.
  [#15252](https://github.com/bytecodealliance/wasmtime/pull/15252)

* Cranelift code generation on x64 for branching on the results whether an
  arithmetic operation is nonzero has been improved.
  [#15220](https://github.com/bytecodealliance/wasmtime/pull/15220)

* Wasmtime's `Val` and `Ref` representations of core wasm values now uses
  `MaybeRooted<T>` for GC references.
  [#15228](https://github.com/bytecodealliance/wasmtime/pull/15228)

* Wasmtime no longer promises `*.cwasm` compatibility across patch releases.
  [#15390](https://github.com/bytecodealliance/wasmtime/pull/15390)

* The `Linker::resource_concurrent` API has been removed.
  [#15399](https://github.com/bytecodealliance/wasmtime/pull/15399)

* Wasmtime's stack limit check for `signals-based-traps=n` mode has improved.
  [#15392](https://github.com/bytecodealliance/wasmtime/pull/15392)

* Support for wasi-nn is deprecated and will be removed in the next release.
  [#15448](https://github.com/bytecodealliance/wasmtime/pull/15448)

* The out-of-gas block, used when fuel is enabled, is now marked as `cold` which
  helps improve register allocation and performance of fuel.
  [#15537](https://github.com/bytecodealliance/wasmtime/pull/15537)

### Fixed

* Trapping active element segments are now evaluated before tables are written
  to ensure that table initialization atomically succeeds or fails.
  [#15130](https://github.com/bytecodealliance/wasmtime/pull/15130)

* Components now retain breakpoints when single-stepping ends with guest
  debugging.
  [#15182](https://github.com/bytecodealliance/wasmtime/pull/15182)

* Subtype checking now uses an improved hashing algorithm which avoids pitfalls
  of the previous implementation commonly having hash collisions.
  [#15255](https://github.com/bytecodealliance/wasmtime/pull/15255)

--------------------------------------------------------------------------------

Release notes for previous releases of Wasmtime can be found on the respective
release branches of the Wasmtime repository.

<!-- ARCHIVE_START -->
* [51.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-51.0.0/RELEASES.md)
* [50.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-50.0.0/RELEASES.md)
* [49.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-49.0.0/RELEASES.md)
* [48.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-48.0.0/RELEASES.md)
* [47.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-47.0.0/RELEASES.md)
* [46.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-46.0.0/RELEASES.md)
* [45.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-45.0.0/RELEASES.md)
* [44.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-44.0.0/RELEASES.md)
* [43.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-43.0.0/RELEASES.md)
* [42.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-42.0.0/RELEASES.md)
* [41.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-41.0.0/RELEASES.md)
* [40.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-40.0.0/RELEASES.md)
* [39.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-39.0.0/RELEASES.md)
* [38.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-38.0.0/RELEASES.md)
* [37.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-37.0.0/RELEASES.md)
* [36.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-36.0.0/RELEASES.md)
* [35.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-35.0.0/RELEASES.md)
* [34.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-34.0.0/RELEASES.md)
* [33.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-33.0.0/RELEASES.md)
* [32.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-32.0.0/RELEASES.md)
* [31.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-31.0.0/RELEASES.md)
* [30.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-30.0.0/RELEASES.md)
* [29.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-29.0.0/RELEASES.md)
* [28.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-28.0.0/RELEASES.md)
* [27.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-27.0.0/RELEASES.md)
* [26.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-26.0.0/RELEASES.md)
* [25.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-25.0.0/RELEASES.md)
* [24.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-24.0.0/RELEASES.md)
* [23.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-23.0.0/RELEASES.md)
* [22.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-22.0.0/RELEASES.md)
* [21.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-21.0.0/RELEASES.md)
* [20.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-20.0.0/RELEASES.md)
* [19.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-19.0.0/RELEASES.md)
* [18.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-18.0.0/RELEASES.md)
* [17.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-17.0.0/RELEASES.md)
* [16.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-16.0.0/RELEASES.md)
* [15.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-15.0.0/RELEASES.md)
* [14.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-14.0.0/RELEASES.md)
* [13.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-13.0.0/RELEASES.md)
* [12.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-12.0.0/RELEASES.md)
* [11.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-11.0.0/RELEASES.md)
* [10.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-10.0.0/RELEASES.md)
* [9.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-9.0.0/RELEASES.md)
* [8.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-8.0.0/RELEASES.md)
* [7.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-7.0.0/RELEASES.md)
* [6.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-6.0.0/RELEASES.md)
* [5.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-5.0.0/RELEASES.md)
* [4.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-4.0.0/RELEASES.md)
* [3.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-3.0.0/RELEASES.md)
* [2.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-2.0.0/RELEASES.md)
* [1.0.x](https://github.com/bytecodealliance/wasmtime/blob/release-1.0.0/RELEASES.md)
* [0.40.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.40.0/RELEASES.md)
* [0.39.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.39.0/RELEASES.md)
* [0.38.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.38.0/RELEASES.md)
* [0.37.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.37.0/RELEASES.md)
* [0.36.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.36.0/RELEASES.md)
* [0.35.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.35.0/RELEASES.md)
* [0.34.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.34.0/RELEASES.md)
* [0.33.x](https://github.com/bytecodealliance/wasmtime/blob/release-0.33.0/RELEASES.md)
* [0.32.x (and prior)](https://github.com/bytecodealliance/wasmtime/blob/release-0.32.0/RELEASES.md)
