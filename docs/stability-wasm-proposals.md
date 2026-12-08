# Wasm Proposals

This document is intended to describe the current status of WebAssembly
proposals in Wasmtime. For information about implementing a proposal in Wasmtime
see the [associated
documentation](./contributing-implementing-wasm-proposals.md).

WebAssembly proposals that want to be [tier 1](./stability-tiers.md)
are required to check all boxes in this matrix. An explanation of each matrix
column is below.

The emoji legend is:

* ✅ - fully supported
* 🚧 - work-in-progress
* ❌ - not supported yet

## Tier 1 WebAssembly Proposals

|  Proposal                | Phase 4 | Tests | Finished | Fuzzed | API | C API |
|--------------------------|---------|-------|----------|--------|-----|-------|
| [`mutable-globals`]      | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`sign-extension-ops`]   | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`nontrapping-fptoint`]  | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`multi-value`]          | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`bulk-memory`]          | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`reference-types`]      | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`simd`]                 | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`component-model`]      | ❌[^1]  | ✅    | ✅       | 🚧[^2] | ✅  | 🚧[^3]|
| [`relaxed-simd`]         | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`multi-memory`]         | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`tail-call`]            | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`extended-const`]       | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`memory64`]             | ✅      | ✅    | ✅       | ✅     | ✅  | ✅    |
| [`function-references`]  | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`gc`]                   | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`exception-handling`]   | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |
| [`wide-arithmetic`]      | ✅      | ✅    | ✅[^4]   | ✅     | ✅  | ✅    |

[^1]: The `component-model` proposal is not at phase 4 in the standardization
    process but it is still enabled-by-default in Wasmtime.
[^2]: Various shapes of components are fuzzed but full-on fuzzing along the
    lines of `wasm-smith` are not implemented for components.
[^3]: The component model is mostly supported in the C API but [gaps
    remain][cm-capi-gaps].
[^4]: Winch does not yet support this proposal at Tier 1.

[cm-capi-gaps]: https://github.com/bytecodealliance/wasmtime/issues?q=is%3Aissue%20state%3Aopen%20label%3Awasm-proposal%3Acomponent-model%20label%3Awasmtime%3Ac-api

## Tier 2 WebAssembly Proposals

|  Proposal                | Phase 4 | Tests | Finished | Fuzzed | API | C API  |
|--------------------------|---------|-------|----------|--------|-----|--------|
| [`custom-page-sizes`]    | ❌      | ✅    | ✅       | ✅     | ✅  | ✅     |
| [`threads`]              | ✅      | ✅    | 🚧[^8]   | ❌[^4] | ✅  | ✅     |

[^8]: There are [known
    issues](https://github.com/bytecodealliance/wasmtime/issues/4245) with
    shared memories and the implementation/API in Wasmtime, for example they
    aren't well integrated with resource-limiting features in `Store`.
    Additionally `shared` memories aren't supported in the pooling allocator.
[^4]: Fuzzing with threads is an open implementation question that is expected
    to get fleshed out as the [`shared-everything-threads`] proposal advances.

[cm-capi-gaps]: https://github.com/bytecodealliance/wasmtime/issues?q=is%3Aissue%20state%3Aopen%20label%3Awasm-proposal%3Acomponent-model%20label%3Awasmtime%3Ac-api

## Tier 3 WebAssembly Proposals

|  Proposal                        | Phase 4 | Tests | Finished | Fuzzed | API | C API |
|----------------------------------|---------|-------|----------|--------|-----|-------|
| [`branch-hinting`] [^12]         | ✅      | ✅    | ✅       | ❌     | ✅  | ✅    |
| [`stack-switching`] [^11]        | ❌      | 🚧    | 🚧       | ❌     | ❌  | ❌    |
| [`compact-import-section`] [^13] | ✅      | ✅    | ✅       | ❌     | ✅  | ✅    |

[^12]: Disabled by default (`Config::wasm_branch_hinting`) pending fuzzing;
    tracked at [#9463](https://github.com/bytecodealliance/wasmtime/issues/9463).
[^11]: The stack-switching proposal is a work-in-progress being tracked
    at [#9465](https://github.com/bytecodealliance/wasmtime/issues/9465).
    Currently the implementation is only for x86\_64 Linux.
[^13]: Disabled by default (`Config::wasm_compact_imports`) pending fuzzing;
    tracked at [#14108](https://github.com/bytecodealliance/wasmtime/issues/14108).

## Unimplemented proposals

| Proposal                      | Tracking Issue |
|-------------------------------|----------------|
| [`flexible-vectors`]          | [#9464](https://github.com/bytecodealliance/wasmtime/issues/9464) |
| [`memory-control`]            | [#9467](https://github.com/bytecodealliance/wasmtime/issues/9467) |
| [`shared-everything-threads`] | [#9466](https://github.com/bytecodealliance/wasmtime/issues/9466) |

[`mutable-globals`]: https://github.com/WebAssembly/mutable-global/blob/master/proposals/mutable-global/Overview.md
[`sign-extension-ops`]: https://github.com/WebAssembly/spec/blob/master/proposals/sign-extension-ops/Overview.md
[`nontrapping-fptoint`]: https://github.com/WebAssembly/spec/blob/master/proposals/nontrapping-float-to-int-conversion/Overview.md
[`multi-value`]: https://github.com/WebAssembly/spec/blob/master/proposals/multi-value/Overview.md
[`bulk-memory`]: https://github.com/WebAssembly/bulk-memory-operations/blob/master/proposals/bulk-memory-operations/Overview.md
[`reference-types`]: https://github.com/WebAssembly/reference-types/blob/master/proposals/reference-types/Overview.md
[`simd`]: https://github.com/WebAssembly/simd/blob/master/proposals/simd/SIMD.md
[`tail-call`]: https://github.com/WebAssembly/tail-call/blob/main/proposals/tail-call/Overview.md
[`branch-hinting`]: https://github.com/WebAssembly/branch-hinting
[`exception-handling`]: https://github.com/WebAssembly/exception-handling
[`extended-const`]: https://github.com/WebAssembly/extended-const
[`flexible-vectors`]: https://github.com/WebAssembly/flexible-vectors
[`memory-control`]: https://github.com/WebAssembly/memory-control
[`stack-switching`]: https://github.com/WebAssembly/stack-switching
[`shared-everything-threads`]: https://github.com/WebAssembly/shared-everything-threads
[`memory64`]: https://github.com/WebAssembly/memory64/blob/master/proposals/memory64/Overview.md
[`multi-memory`]: https://github.com/WebAssembly/multi-memory/blob/master/proposals/multi-memory/Overview.md
[`threads`]: https://github.com/WebAssembly/threads
[`component-model`]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Explainer.md
[`relaxed-simd`]: https://github.com/WebAssembly/relaxed-simd/blob/main/proposals/relaxed-simd/Overview.md
[`function-references`]: https://github.com/WebAssembly/function-references/blob/main/proposals/function-references/Overview.md
[`wide-arithmetic`]: https://github.com/WebAssembly/wide-arithmetic/blob/main/proposals/wide-arithmetic/Overview.md
[`gc`]: https://github.com/WebAssembly/gc
[`custom-page-sizes`]: https://github.com/WebAssembly/custom-page-sizes
[`compact-import-section`]: https://github.com/WebAssembly/compact-import-section

## Component-Model Proposals

Changes to the component model aren't currently of the same shape as changes to
core WebAssembly itself. There are not proposal repositories at this time but
instead the main specification has "emoji gates" where parts of the
specification are considered gated when the descriptive text or binary form is
annotated with a specific emoji. This is the status of the emojis and
implementations within Wasmtime.

**On-by-default proposals**

|  Proposal                 | Emoji | Phase 4 | Tests | Finished | Fuzzed | API | C API  |
|---------------------------|-------|---------|-------|----------|--------|-----|--------|
| async                     | 🔀    | ✅      | ✅    | ✅       | ✅     | ✅  | 🚧[^c1]|
| map                       | 🗺️     | ✅      | ✅    | ✅       | ✅     | ✅  | ✅     |
| implements                | 🏷️     | ✅      | ✅    | ✅       | ❌[^c3]| ✅  | ✅     |

**Off-by-default proposals**

|  Proposal                 | Emoji | Phase 4 | Tests | Finished | Fuzzed | API | C API  |
|---------------------------|-------|---------|-------|----------|--------|-----|--------|
| more async options [^c2]  | 🚝    | ❌      | ✅    | ❌       | ❌     | ✅  | ✅     |
| stackful async [^c2]      | 🚟    | ❌      | ✅    | ❌       | ❌     | ✅  | ✅     |
| forward                   | ➡️    | ❌      | ✅    | ❌       | ❌     | ✅  | ✅     |
| threading                 | 🧵    | ❌      | ✅    | ✅       | ❌     | ✅  | ✅     |
| fixed-length-lists        | 🔧    | ❌      | ✅    | 🚧       | ❌     | ✅  | ❌     |
| memory64                  | 🐘    | ❌      | 🚧    | 🚧       | ❌     | 🚧  | ❌     |
| error-context [^c2]       | 📝    | ❌      | ❌    | ❌       | ❌     | 🚧  | ❌     |
| values                    | 🪙    | ❌      | ❌    | ❌       | ❌     | ❌  | ❌     |
| nested names              | 🪺    | ❌      | ❌    | ❌       | ❌     | ❌  | ❌     |
| canonical names           | 🔗    | ❌      | ❌    | ❌       | ❌     | ❌  | ❌     |
| shared-everything-threads | 🧵②   | ❌      | ❌    | ❌       | ❌     | ❌  | ❌     |

[^c1]: Tracked in [#13705](https://github.com/bytecodealliance/wasmtime/issues/13705)
[^c2]: These features were sliced out of the original async proposal for the
    component model but the implementation remains in Wasmtime.
[^c3]: The `implements` and `external-id` attributes are metadata that don't
    affect type checking, compilation or execution, so they're covered by
    tests rather than fuzzing.



## Feature requirements

For each column in the above tables, this is a further explanation of its meaning:

* **Phase 4** - The proposal must be in phase 4, or greater, of [the
  WebAssembly standardization process][phases]. For component model proposals
  this means that the WASI subgroup has voted to include this feature in a
  release of WASI

* **Tests** - All spec tests must be passing in Wasmtime and where appropriate
  Wasmtime-specific tests, for example for the API, should be passing. Tests
  must pass at least for Cranelift on all [tier 1](./stability-tiers.md)
  platforms, but missing other platforms is otherwise acceptable.

* **Finished** - No open questions, design concerns, or serious known bugs. The
  implementation should be complete to the extent that is possible. Support
  must be implemented for all [tier 1](./stability-tiers.md) targets and
  compiler backends.

* **Fuzzed** - Has been fuzzed for at least a week minimum. We are also
  confident that the fuzzers are fully exercising the proposal's functionality.
  The `module_generation_uses_expected_proposals` test in the `wasmtime-fuzzing`
  crate must be updated to include this proposal.

  > For example, it would *not* have been enough to simply enable reference
  > types in the `compile` fuzz target to enable that proposal by
  > default. Compiling a module that uses reference types but not instantiating
  > it nor running any of its functions doesn't exercise any of the GC
  > implementation and does not run the inline fast paths for `table` operations
  > emitted by the JIT. Exercising these things was the motivation for writing
  > the custom fuzz target for `table.{get,set}` instructions.

  One indication of the status of fuzzing is [this
  file](https://github.com/bytecodealliance/wasmtime/blob/main/crates/fuzzing/src/generators/module.rs#L16)
  which controls module configuration during fuzzing.

* **API** - The proposal's functionality is exposed in the `wasmtime` crate's
  API. At minimum this is `Config::wasm_the_proposal` but proposals such as
  [`gc`] also add new types to the API.

* **C API** - The proposal's functionality is exposed in the C API.

* **Enabled** - Whether or not this feature is on-by-default. Off-by-default
  features require an opt-in on the CLI or via the embedding API to use, but
  on-by-default features require no explicit action to use the feature.

[phases]: https://github.com/WebAssembly/meetings/blob/master/process/phases.md
