## 36.0.25

Released 2026-12-17.

### Fixed

* GC on another thread misses Wasm stack roots and corrupts GC heap leading to
  host panic
  [GHSA-2fwf-9c8x-wc25](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2fwf-9c8x-wc25)

* Nested Wasm entry on an async fiber gets a fresh stack limit, guest can abort
  host
  [GHSA-gcf4-4grr-pjg8](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-gcf4-4grr-pjg8)

--------------------------------------------------------------------------------

## 36.0.24

Released 2026-12-04.

### Fixed

* Component self-instantiation with resources may lead to runtime panics
  [GHSA-6gh3-x826-qmwh](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-6gh3-x826-qmwh)

* Cranelift: various jump offsets could overflow at extreme ends of ranges
  [GHSA-wpp4-fx5c-2pjv](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-wpp4-fx5c-2pjv)

* Cranelift spillslot offsets wrap for very large function frames
  [GHSA-grwg-pjfq-cww7](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-grwg-pjfq-cww7)

* Invalid roots returned from struct/array downcasts on
  `OwnedRooted`/`ManuallyRooted`
  [GHSA-5465-gf7f-ghgp](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-5465-gf7f-ghgp)

* Memory corruption when a non-exported module from a component is instantiated
  [GHSA-m52w-cccm-qw7c](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-m52w-cccm-qw7c)

* Fuel amplification: Cranelift LICM can cause execution time superlinear in
  fuel use
  [GHSA-pv4f-cfmc-gph7](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-pv4f-cfmc-gph7)

* wasi-http p2: body writes past Content-Length fail but are still sent
  [GHSA-w2v8-7333-jx5p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-w2v8-7333-jx5p)

* wasmtime-wasi-http: Guest setting many header names can result in host panic
  in hyper
  [GHSA-gwgc-gc57-mv5f](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-gwgc-gc57-mv5f)

* Lists of zero-sized types consume no hostcall fuel; guest can stall host
  [GHSA-fc7q-w4mv-833p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-fc7q-w4mv-833p)

* Wasm bulk memory operations (`memory.copy`, `memory.fill`) lack Spectre guards
  [GHSA-2w65-gj86-pqc2](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2w65-gj86-pqc2)

* Stale stack limit on cross-thread re-entry allows guest to overflow stack
  [GHSA-6f38-8qp3-g7gf](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-6f38-8qp3-g7gf)

--------------------------------------------------------------------------------

## 36.0.23

Released 2026-11-19

### Fixed

* Fixed a CI issue preventing release artifacts from being published.

--------------------------------------------------------------------------------

## 36.0.22

Fixed 2026-11-19.

### Fixed

* WASI filesystem sandbox escape on Windows through a drive-prefixed path component
  [GHSA-f2pq-268w-886c](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-f2pq-268w-886c)

--------------------------------------------------------------------------------

## 36.0.21

Released 2026-11-16.

### Fixed

* Unbounded host memory growth via empty writes to `AsyncWriteStream` in
  `wasmtime-wasi` has been fixed.
  [GHSA-5m8g-xhq4-4h93](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-5m8g-xhq4-4h93)

* Panic in `Caller::get_module_export` when a host function isn't called from
  WebAssembly as been fixed.
  [GHSA-hj27-mpw9-ff4c](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-hj27-mpw9-ff4c)

* Empty Body Writes can result in unbound heap usage with HTTP/2 has been fixed.
  [GHSA-f8mm-ggr3-89wh](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-f8mm-ggr3-89wh)

--------------------------------------------------------------------------------

## 36.0.20

Released 2026-10-29.

### Fixed

* Unchecked memory usage in transferring borrowed resources between components
  has been fixed.
  [GHSA-6fr9-xmw9-5352](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-6fr9-xmw9-5352)

* Fixed a possibility of content-length being invalid or not matching body
  length in wasi-http p2.
  [GHSA-h4wp-g4x3-7398](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-h4wp-g4x3-7398)

--------------------------------------------------------------------------------

## 36.0.19

Released 2026-10-19.

### Fixed

* wasi-http: Guests can add conflicting content lengths to messages
  [GHSA-r8xh-cgf7-392j](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-r8xh-cgf7-392j)
* Cranelift backend on aarch64 can jump to incorrect target on large Wasm `br_table` instruction
  [GHSA-mghf-wjfp-p5xm](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-mghf-wjfp-p5xm)
* Bit-packing in Cranelift compiler causes silent overflow and miscompilation
  [GHSA-897f-g5gm-fmxm](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-897f-g5gm-fmxm)

--------------------------------------------------------------------------------

## 36.0.18

Released 2026-10-14.

### Fixed

* Component-model handle tables are capped only per instance and charged to no limit.
  [GHSA-q554-3cjc-rx7p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-q554-3cjc-rx7p)

* Filesystem sandbox escape when renaming symlinks with trailing slashes.
  [GHSA-m9f7-9w4p-gv38](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-m9f7-9w4p-gv38)

* Guests can send absolute-form HTTP requests to different hosts.
  [GHSA-5qpp-g3j2-8frx](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-5qpp-g3j2-8frx)

--------------------------------------------------------------------------------

## 36.0.17

Released 2026-10-02.

### Fixed

* WASI preview 0 implementation of `poll_oneoff` circumvents fuel consumption.
  [GHSA-j366-h8gg-77pm](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-j366-h8gg-77pm)

* Excessive allocated memory on the host when guests don't have stdio.
  [GHSA-gqmc-89g8-p25r](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-gqmc-89g8-p25r)

* `fd_readdir` copies uninitialized struct padding into guest memory.
  [GHSA-96f6-r43r-8c24](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-96f6-r43r-8c24)

--------------------------------------------------------------------------------

## 36.0.16

Released 2026-09-24.

### Fixed

* Fix fuel spend for dynamic record lifting.
  [GHSA-jqpg-j7w6-42pr](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-jqpg-j7w6-42pr)

* Fix host memory exhaustion on outgoing HTTP body write.
  [GHSA-c9gc-w9vx-w86p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-c9gc-w9vx-w86p)

* wasmtime-wasi: Fix panic on out-of-range datetimes in WASI filesystem set-times, set-times-at.
  [GHSA-j2g9-4prp-pf6h](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-j2g9-4prp-pf6h)

--------------------------------------------------------------------------------

## 36.0.15

Released 2026-09-10

### Changed

* Wasmtime's internal implementation of `wasmtime-wasi` no longer depends on
  `cap-std` crates for the underlying implementation. Instead the cap-std
  implementation was vendored into `wasmtime-wasi`. This is intended to have no
  visible side effects or result in any behavior changes.
  [#14219](https://github.com/bytecodealliance/wasmtime/pull/14219)

### Fixed

* Code generated by `bindgen!` is now compatible with the latest Rust nightly by
  default.
  [#14308](https://github.com/bytecodealliance/wasmtime/pull/14308)

--------------------------------------------------------------------------------

## 36.0.14

Released 2026-08-20

### Fixed

* Filesystem sandbox escape when paths or symlinks contain trailing slashes.
  [GHSA-vqjp-4c8c-hfgg](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-vqjp-4c8c-hfgg)

--------------------------------------------------------------------------------

## 36.0.13

Released 2026-07-31.

### Fixed

* Stores can mix up type indices between engines.
  [GHSA-hgjw-h833-99q9](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-hgjw-h833-99q9)

--------------------------------------------------------------------------------

## 36.0.12

Released 2026-06-24.

### Fixed

* WASI hard links and renames check wasmtime-wasi's FilePerms for destination
  [GHSA-4ch3-9j33-3pmj](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-4ch3-9j33-3pmj)

--------------------------------------------------------------------------------

## 36.0.11

Released 2026-06-15.

### Fixed

* Leak in WASIp1 `fd_renumber` implementation.
  [GHSA-3p27-qvp9-27qf](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-3p27-qvp9-27qf)

--------------------------------------------------------------------------------

## 36.0.10

Released 2026-05-21.

### Fixed

* WASI path_open(TRUNCATE) bypasses `FilePerms::WRITE` host restriction.
  [GHSA-2r75-cxrj-cmph](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2r75-cxrj-cmph)

--------------------------------------------------------------------------------

## 36.0.9

Released 2026-05-05.

### Fixed

* Cranelift's timing infrastructure is now more robust in the face of buggy system clocks.
  [#12709](https://github.com/bytecodealliance/wasmtime/pull/12709)
  [#13253](https://github.com/bytecodealliance/wasmtime/pull/13253)

--------------------------------------------------------------------------------

## 36.0.8

Released 2026-04-30.

### Fixed

* Panic when allocating a table exceeding the size of the host's address space.
  [GHSA-p8xm-42r7-89xg](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-p8xm-42r7-89xg)

--------------------------------------------------------------------------------

## 36.0.7

Released 2026-04-09.

### Fixed

* Miscompiled guest heap access enables sandbox escape on aarch64 Cranelift.
  [GHSA-jhxm-h53p-jm7w](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-jhxm-h53p-jm7w)

* Wasmtime with Winch compiler backend may allow a sandbox-escaping memory
  access.
  [GHSA-xx5w-cvp6-jv83](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-xx5w-cvp6-jv83)

* Out-of-bounds write or crash when transcoding component model strings.
  [GHSA-394w-hwhg-8vgm](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-394w-hwhg-8vgm)

* Host panic when Winch compiler executes `table.fill`.
  [GHSA-q49f-xg75-m9xw](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-q49f-xg75-m9xw)

* Wasmtime segfault or unused out-of-sandbox load with `f64x2.splat` operator
  on x86-64.
  [GHSA-qqfj-4vcm-26hv](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-qqfj-4vcm-26hv)

* Improperly masked return value from `table.grow` with Winch compiler backend.
  [GHSA-f984-pcp8-v2p7](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-f984-pcp8-v2p7)

* Panic when transcoding misaligned utf-16 strings.
  [GHSA-jxhv-7h78-9775](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-jxhv-7h78-9775)

* Panic when lifting `flags` component value.
  [GHSA-m758-wjhj-p3jq](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-m758-wjhj-p3jq)

* Heap OOB read in component model UTF-16 to latin1+utf16 string transcoding.
  [GHSA-hx6p-xpx3-jvvv](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-hx6p-xpx3-jvvv)

* Data leakage between pooling allocator instances.
  [GHSA-6wgr-89rj-399p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-6wgr-89rj-399p)

* Host data leakage with 64-bit tables and Winch.
  [GHSA-m9w2-8782-2946](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-m9w2-8782-2946)

--------------------------------------------------------------------------------

## 36.0.6

Released 2026-02-24.

### Changed

* Wasmtime's implementation of WASI now has the ability to limit resource
  consumption on behalf of the guest, such as host-allocated memory. This means
  that some behaviors previously allowed by Wasmtime can now disallowed, such as
  transferring excessive data from the guest to the host. Additionally calls to
  `wasi:random/random.get-random-bytes`, for example, can have limits in place
  to avoid allocating too much memory on the host. To preserve
  backwards-compatible behavior these limits are NOT set by default. Embedders
  must opt-in to configuring these knobs as appropriate for their embeddings.
  For more information on this see the related security advisory with further
  details on knobs added and what behaviors can be restricted.
  [GHSA-852m-cvvp-9p4w](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-852m-cvvp-9p4w)

### Fixed

* Panics when adding too many headers to a `wasi:http/types.fields` has been
  resolved
  [GHSA-243v-98vx-264h](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-243v-98vx-264h)

--------------------------------------------------------------------------------

## 36.0.5

Released 2026-01-26.

### Fixed

* Fixed a bug in lowering of `f64.copysign` on x86-64 whereby when combined
  with an `f64.load`, the resulting machine code could read 16 bytes rather
  than 8 bytes. This could result in a segfault when Wasmtime is configured
  without signals-based traps.

--------------------------------------------------------------------------------

## 36.0.4

Released 2026-01-14.

### Fixed

* A possible stack overflow in the x64 backend with `cmp` emission has been
  fixed.
  [#12333](https://github.com/bytecodealliance/wasmtime/pull/12333)

--------------------------------------------------------------------------------

## 36.0.3

Released 2025-11-11.

### Fixed

* Prevent using shared memories with `Memory`.
  [CVE-2025-64345](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-hc7m-r6v8-hg9q)

--------------------------------------------------------------------------------

## 36.0.2

Released 2025-08-26.

### Fixed

* Wasmtime will no longer panic in the pooling allocator when in near-OOM
  conditions related to resetting the linear memory of a slot.
  [#11510](https://github.com/bytecodealliance/wasmtime/pull/11510)

--------------------------------------------------------------------------------

## 36.0.1

Released 2025-08-21.

### Added

* Accessors for internal WASI-related contexts are added to
  `wasmtime_wasi::WasiCtx` to account for refactorings that happened in this
  release.
  [#11473](https://github.com/bytecodealliance/wasmtime/pull/11473)

### Changed

* Release artifacts for the C API are now smaller than the previous release to
  assist with redistribution as-is.
  [#11483](https://github.com/bytecodealliance/wasmtime/pull/11483)

--------------------------------------------------------------------------------

## 36.0.0

Released 2025-08-20.

### Added

* Cranelift's has initial support for inlining between functions. Wasmtime
  additionally now has support for inlining as well, for example between modules
  in a component.
  [#11210](https://github.com/bytecodealliance/wasmtime/pull/11210)
  [#11239](https://github.com/bytecodealliance/wasmtime/pull/11239)
  [#11228](https://github.com/bytecodealliance/wasmtime/pull/11228)
  [#11269](https://github.com/bytecodealliance/wasmtime/pull/11269)
  [#11283](https://github.com/bytecodealliance/wasmtime/pull/11283)

* The async proposal for the Component Model is now fully implemented in
  Wasmtime with a number of WASIp3 interfaces implemented. The implementation
  is still off-by-default and the implementation of WASIp3 is not fully
  complete, but is remains suitable for testing.
  [#11127](https://github.com/bytecodealliance/wasmtime/pull/11127)
  [#11136](https://github.com/bytecodealliance/wasmtime/pull/11136)
  [#11137](https://github.com/bytecodealliance/wasmtime/pull/11137)
  [#11238](https://github.com/bytecodealliance/wasmtime/pull/11238)
  [#11221](https://github.com/bytecodealliance/wasmtime/pull/11221)
  [#11250](https://github.com/bytecodealliance/wasmtime/pull/11250)
  [#11257](https://github.com/bytecodealliance/wasmtime/pull/11257)
  [#11291](https://github.com/bytecodealliance/wasmtime/pull/11291)
  [#11325](https://github.com/bytecodealliance/wasmtime/pull/11325)

### Changed

* Users who implemented `WasiHttpView::is_forbidden_header` from
  `wasmtime-wasi-http` now need to include `DEFAULT_FORBIDDEN_HEADERS`, e.g.
  `DEFAULT_FORBIDDEN_HEADERS.contains(name) || name.as_str() ==
  "custom-forbidden-header"`
  [#11292](https://github.com/bytecodealliance/wasmtime/pull/11292)

* Cranelift's incremental cache has received some optimizations.
  [#11186](https://github.com/bytecodealliance/wasmtime/pull/11186)

* Wasmtime's internal implementations of WebAssembly primitives has been
  refactored to be modeled with safer internal primitives.
  [#11211](https://github.com/bytecodealliance/wasmtime/pull/11211)
  [#11212](https://github.com/bytecodealliance/wasmtime/pull/11212)
  [#11216](https://github.com/bytecodealliance/wasmtime/pull/11216)
  [#11229](https://github.com/bytecodealliance/wasmtime/pull/11229)
  [#11215](https://github.com/bytecodealliance/wasmtime/pull/11215)
  [#11254](https://github.com/bytecodealliance/wasmtime/pull/11254)
  [#11255](https://github.com/bytecodealliance/wasmtime/pull/11255)
  [#11319](https://github.com/bytecodealliance/wasmtime/pull/11319)
  [#11320](https://github.com/bytecodealliance/wasmtime/pull/11320)

* Detection of native hardware features has been refactored on s390x.
  [#11220](https://github.com/bytecodealliance/wasmtime/pull/11220)

* Further progress has been made towards an implementation of the WebAssembly
  exceptions proposal, although it is not yet complete.
  [#11230](https://github.com/bytecodealliance/wasmtime/pull/11230)
  [#11321](https://github.com/bytecodealliance/wasmtime/pull/11321)

* Cranelift's assembler for x64 now supports EVEX encoding.
  [#11153](https://github.com/bytecodealliance/wasmtime/pull/11153)
  [#11270](https://github.com/bytecodealliance/wasmtime/pull/11270)
  [#11303](https://github.com/bytecodealliance/wasmtime/pull/11303)

* The default implementation of `send_request` in the `wasmtime-wasi-http` crate
  is now behind an on-by-default feature gate.
  [#11323](https://github.com/bytecodealliance/wasmtime/pull/11323)

* Configuration of the `bindgen!` macro has been redesigned to more consistently
  configure per-function options such as whether or not it's async.
  [#11328](https://github.com/bytecodealliance/wasmtime/pull/11328)

* Initial support fo `mutatis` has been added to Wasmtime's fuzzers.
  [#11290](https://github.com/bytecodealliance/wasmtime/pull/11290)

* The `debug-builtins` crate feature of `wasmtime` no compiles on `no_std`
  targets.
  [#11304](https://github.com/bytecodealliance/wasmtime/pull/11304)

### Fixed

* Deserializing external modules no long unnecessarily requires the allocation
  to be aligned.
  [#11306](https://github.com/bytecodealliance/wasmtime/pull/11306)

* A CMake linker error and warning when using the C API on macOS has been fixed.
  [#11293](https://github.com/bytecodealliance/wasmtime/pull/11293)
  [#11315](https://github.com/bytecodealliance/wasmtime/pull/11315)

* The C API declaration of `wasmtime_component_linker_instance_add_func` has
  been fixed.
  [#11327](https://github.com/bytecodealliance/wasmtime/pull/11327)

* The calculation of reachable DWARF has been fixed.
  [#11338](https://github.com/bytecodealliance/wasmtime/pull/11338)

--------------------------------------------------------------------------------

Release notes for previous releases of Wasmtime can be found on the respective
release branches of the Wasmtime repository.

<!-- ARCHIVE_START -->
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
