//! Runtime library calls.
//!
//! Note that Wasm compilers may sometimes perform these inline rather than
//! calling them, particularly when CPUs have special instructions which compute
//! them directly.
//!
//! These functions are called by compiled Wasm code, and therefore must take
//! certain care about some things:
//!
//! * They must only contain basic, raw i32/i64/f32/f64/pointer parameters that
//!   are safe to pass across the system ABI.
//!
//! * If any nested function propagates an `Err(trap)` out to the library
//!   function frame, we need to raise it. This involves some nasty and quite
//!   unsafe code under the covers! Notably, after raising the trap, drops
//!   **will not** be run for local variables! This can lead to things like
//!   leaking `InstanceHandle`s which leads to never deallocating JIT code,
//!   instances, and modules if we are not careful!
//!
//! * The libcall must be entered via a Wasm-to-libcall trampoline that saves
//!   the last Wasm FP and PC for stack walking purposes. (For more details, see
//!   `crates/wasmtime/src/runtime/vm/backtrace.rs`.)
//!
//! To make it easier to correctly handle all these things, **all** libcalls
//! must be defined via the `libcall!` helper macro! See its doc comments below
//! for an example, or just look at the rest of the file.
//!
//! ## Dealing with `externref`s
//!
//! When receiving a raw `*mut u8` that is actually a `VMExternRef` reference,
//! convert it into a proper `VMExternRef` with `VMExternRef::clone_from_raw` as
//! soon as apossible. Any GC before raw pointer is converted into a reference
//! can potentially collect the referenced object, which could lead to use after
//! free.
//!
//! Avoid this by eagerly converting into a proper `VMExternRef`! (Unfortunately
//! there is no macro to help us automatically get this correct, so stay
//! vigilant!)
//!
//! ```ignore
//! pub unsafe extern "C" my_libcall_takes_ref(raw_extern_ref: *mut u8) {
//!     // Before `clone_from_raw`, `raw_extern_ref` is potentially unrooted,
//!     // and doing GC here could lead to use after free!
//!
//!     let my_extern_ref = if raw_extern_ref.is_null() {
//!         None
//!     } else {
//!         Some(VMExternRef::clone_from_raw(raw_extern_ref))
//!     };
//!
//!     // Now that we did `clone_from_raw`, it is safe to do a GC (or do
//!     // anything else that might transitively GC, like call back into
//!     // Wasm!)
//! }
//! ```

use crate::bail_bug;
use crate::prelude::*;
use crate::rr::{self, Growable};
use crate::runtime::store::{Asyncness, InstanceId, StoreOpaque};
#[cfg(feature = "gc")]
use crate::runtime::vm::VMGcRef;
use crate::runtime::vm::WithoutCallHooks;
#[cfg(all(feature = "gc", feature = "stack-switching"))]
use crate::runtime::vm::provenance::VmPtr;
use crate::runtime::vm::{
    self, HostResultHasUnwindSentinel, LibcallEffectsRef, VMStore, f32x4, f64x2, i8x16,
    with_call_hooks,
};
#[cfg(all(feature = "gc", feature = "stack-switching"))]
use crate::vm::vmcontext::VMRawContObj;
use core::convert::Infallible;
#[cfg(feature = "threads")]
use core::time::Duration;
use wasmtime_core::math::WasmFloat;
use wasmtime_environ::{
    CompiledTrap, DefinedMemoryIndex, DefinedTableIndex, PassiveElemIndex, RrCallKind, TableIndex,
    Trap,
};
#[cfg(feature = "wmemcheck")]
use wasmtime_wmemcheck::AccessError::{
    DoubleMalloc, InvalidFree, InvalidRead, InvalidWrite, OutOfBounds,
};

/// Raw functions which are actually called from compiled code.
///
/// Invocation of a builtin currently looks like:
///
/// * A wasm function calls a cranelift-compiled trampoline that's generated
///   once-per-builtin.
/// * The cranelift-compiled trampoline performs any necessary actions to exit
///   wasm, such as dealing with fp/pc/etc.
/// * The cranelift-compiled trampoline loads a function pointer from an array
///   stored in `VMContext` That function pointer is defined in this module.
/// * This module runs, handling things like `catch_unwind` and `Result` and
///   such.
/// * This module delegates to the outer module (this file) which has the actual
///   implementation.
///
/// For more information on converting from host-defined values to Cranelift ABI
/// values see the `catch_unwind_and_record_trap` function.
pub mod raw {
    use crate::runtime::vm::{Instance, VMContext, f32x4, f64x2, i8x16};
    use core::ptr::NonNull;

    macro_rules! libcall {
        (
            $(
                $( #[cfg($attr:meta)] )?
                $name:ident( vmctx: vmctx $(, $pname:ident: $param:ident )* ) $(-> $result:ident)?;
            )*
        ) => {
            $(
                // This is the direct entrypoint from the compiled module which
                // still has the raw signature.
                //
                // This will delegate to the outer module to the actual
                // implementation and automatically perform `catch_unwind` along
                // with conversion of the return value in the face of traps.
                #[allow(improper_ctypes_definitions, reason = "__m128i known not FFI-safe")]
                #[allow(unused_variables, reason = "macro-generated")]
                #[allow(unreachable_code, reason = "some types uninhabited on some platforms")]
                pub unsafe extern "C" fn $name(
                    vmctx: NonNull<VMContext>,
                    $( $pname : libcall!(@ty $param), )*
                ) $(-> libcall!(@ty $result))? {
                    $(#[cfg($attr)])?
                    unsafe {
                        let effects = wasmtime_environ::BuiltinFunctionIndex::$name().effects().into();
                        Instance::enter_host_from_wasm(effects, vmctx, |store, instance| {
                            super::$name(store, effects, instance, $($pname),*)
                        })
                    }
                    $(
                        #[cfg(not($attr))]
                        {
                            let _ = vmctx;
                            unreachable!();
                        }
                    )?
                }

                // This works around a `rustc` bug where compiling with LTO
                // will sometimes strip out some of these symbols resulting
                // in a linking failure.
                #[allow(improper_ctypes_definitions, reason = "__m128i known not FFI-safe")]
                const _: () = {
                    #[used]
                    static I_AM_USED: unsafe extern "C" fn(
                        NonNull<VMContext>,
                        $( $pname : libcall!(@ty $param), )*
                    ) $( -> libcall!(@ty $result))? = $name;
                };
            )*
        };

        (@ty u32) => (u32);
        (@ty u64) => (u64);
        (@ty f32) => (f32);
        (@ty f64) => (f64);
        (@ty u8) => (u8);
        (@ty i8x16) => (i8x16);
        (@ty f32x4) => (f32x4);
        (@ty f64x2) => (f64x2);
        (@ty bool) => (bool);
        (@ty pointer) => (*mut u8);
        (@ty size) => (usize);
    }

    wasmtime_environ::foreach_builtin_function!(libcall);
}

/// Uses the `$store` provided to invoke the async closure `$f` and block on the
/// result.
///
/// This will internally multiplex on `$store.with_blocking(...)` vs simply
/// asserting the closure is ready depending on whether a store's
/// `can_block` flag is set or not.
///
/// FIXME: ideally this would be a function, not a macro. If this is a function
/// though it would require placing a bound on the async closure $f where the
/// returned future is itself `Send`. That's not possible in Rust right now,
/// unfortunately.
///
/// As a workaround this takes advantage of the fact that we can assume that the
/// compiler can infer that the future returned by `$f` is indeed `Send` so long
/// as we don't try to name the type or place it behind a generic. In the future
/// when we can bound the return future of async functions with `Send` this
/// macro should be replaced with an equivalent function.
macro_rules! block_on {
    ($store:expr, $effects:expr, $f:expr) => {{
        let store: &mut StoreOpaque = $store;
        let effects: LibcallEffectsRef = $effects;
        let closure = assert_async_fn_closure($f);

        if store.can_block() {
            // If the store can block then that means it's on a fiber. We can
            // forward to `block_on` and everything should be fine and dandy.
            #[cfg(feature = "async")]
            {
                store.with_blocking(effects, |store, cx| {
                    cx.block_on(closure(store, Asyncness::Yes))
                })
            }
            #[cfg(not(feature = "async"))]
            {
                let _ = effects;
                unreachable!()
            }
        } else {
            // If the store cannot block it's not on a fiber. That means that we get
            // at most one poll of `closure(store)` here. In the typical case
            // what this means is that nothing async is configured in the store
            // and one poll should be all we need. There are niche cases where
            // one poll is not sufficient though, for example:
            //
            // * Store is created.
            // * Wasm is called.
            // * Wasm calls host.
            // * Host configures an async resource limiter, returns back to
            //   wasm.
            // * Wasm grows memory.
            // * Limiter wants to block asynchronously.
            //
            // Technically there's nothing wrong with this, but it means that
            // we're in wasm and one poll is not enough here. Given the niche
            // nature of this scenario and how it's not really expected to work
            // this translates failures in `closure` to a trap. This trap is
            // only expected to show up in niche-ish scenarios, not for actual
            // blocking work, as that would otherwise be too surprising.
            vm::one_poll(closure(store, Asyncness::No)).ok_or_else(|| {
                crate::format_err!(
                    "

A synchronously called wasm function invoked an async-defined libcall which
failed to complete synchronously and is thus raising a trap. It's expected
that this indicates that the store was configured to do async things after the
original synchronous entrypoint to wasm was called. That's generally not
supported in Wasmtime and async entrypoint should be used instead. If you're
seeing this message in error please file an issue on Wasmtime.

"
                )
            })
        }
    }};
}

fn assert_async_fn_closure<F, R>(f: F) -> F
where
    F: AsyncFnOnce(&mut StoreOpaque, Asyncness) -> R,
{
    f
}

fn memory_grow(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    instance: InstanceId,
    delta: u64,
    memory_index: u32,
) -> Result<Option<AllocationSize>> {
    let memory_index = DefinedMemoryIndex::from_u32(memory_index);
    let object = Growable::Memory(instance, memory_index);
    let (mut limiter, store) = store.resource_limiter_and_store_opaque(effects);
    let limiter = limiter.as_mut();
    let growth = match store.rr_growth_begin(object, delta)? {
        // Replay fails the growth without attempting it, as it failed when
        // recorded.
        Some(growth) if growth.replays_failure() => {
            store.rr_growth_failed(growth)?;
            return Ok(None);
        }
        growth => growth,
    };
    let result = block_on!(store, effects, async |store, _| {
        let instance = store.instance_mut(instance);
        let module = instance.env_module();
        let page_size_log2 = module.memories[module.memory_index(memory_index)].page_size_log2;

        let result = instance
            .memory_grow(effects, limiter, memory_index, delta)
            .await?
            .map(|size_in_bytes| AllocationSize(size_in_bytes >> page_size_log2));

        Ok(result)
    });
    finish_growth(store, growth, result.and_then(|r| r))
}

/// Finishes a guest growth for record/replay; see
/// `StoreOpaque::rr_growth_succeeded` and `StoreOpaque::rr_growth_failed`.
///
/// This fails only if `result` is an error, or the growth failed; never after
/// a growth that succeeded.
fn finish_growth<T>(
    store: &mut StoreOpaque,
    growth: Option<rr::PendingGrowth>,
    result: Result<Option<T>>,
) -> Result<Option<T>> {
    let Some(growth) = growth else {
        return result;
    };
    match &result {
        Ok(Some(_)) => store.rr_growth_succeeded(growth),
        Ok(None) => store.rr_growth_failed(growth)?,
        // The host stops the guest, by trapping or by being cancelled, at a
        // point between two of its calls to or returns from the host, which
        // the trace cannot represent.
        Err(_) => store.rr.poison("guest execution stopping at growth"),
    }
    result
}

/// A helper structure to represent the return value of a memory or table growth
/// call.
///
/// This represents a byte or element-based count of the size of an item on the
/// host. For example a memory is how many bytes large the memory is, or a table
/// is how many elements large it is. It's assumed that the value here is never
/// -1 or -2 as that would mean the entire host address space is allocated which
/// is not possible.
struct AllocationSize(usize);

/// Special implementation for growth-related libcalls.
///
/// Here the optional return value means:
///
/// * `Some(val)` - the growth succeeded and the previous size of the item was
///   `val`.
/// * `None` - the growth failed.
///
/// The failure case returns -1 (or `usize::MAX` as an unsigned integer) and the
/// successful case returns the `val` itself. Note that -2 (`usize::MAX - 1`
/// when unsigned) is unwind as a sentinel to indicate an unwind as no valid
/// allocation can be that large.
unsafe impl HostResultHasUnwindSentinel for Option<AllocationSize> {
    type Abi = *mut u8;
    const SENTINEL: *mut u8 = (usize::MAX - 1) as *mut u8;

    fn into_abi(self) -> *mut u8 {
        match self {
            Some(size) => {
                debug_assert!(size.0 < (usize::MAX - 1));
                size.0 as *mut u8
            }
            None => usize::MAX as *mut u8,
        }
    }
}

/// Implementation of `table.grow`.
unsafe fn table_grow(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    instance: InstanceId,
    defined_table_index: u32,
    delta: u64,
) -> Result<WithoutCallHooks<Option<AllocationSize>>> {
    let defined_table_index = DefinedTableIndex::from_u32(defined_table_index);
    let object = Growable::Table(instance, defined_table_index);
    let growth = match store.rr_growth_begin(object, delta)? {
        // Replay fails the growth without attempting it, as it failed when
        // recorded.
        Some(growth) if growth.replays_failure() => {
            store.rr_growth_failed(growth)?;
            return Ok(WithoutCallHooks(None));
        }
        growth => growth,
    };

    let result = (|| {
        // Note that call hooks are manually managed here as the
        // `TableGrowResult` return value disables auto management. This is
        // done because after growth succeeds below it's required that wasm
        // executes to actually fill in tables (e.g. in the case of non-nullable
        // tables). Note that call hooks are required here because an async
        // resource limiter might `await` here and the `block_on!` will yield
        // back to the host meaning hooks need running for hosts to have a
        // consistent view.
        //
        // Here this just checks that table growth is allowed to happen an
        // proceed before actually performing it below.
        //
        // SAFETY: all local variables are `Send` and this function as a
        // libcall is prepared to be suspended here (see the `block_on!` macro
        // and usage in this file too).
        let new_size = unsafe {
            with_call_hooks(store, effects, |store| {
                let (mut limiter, store) = store.resource_limiter_and_store_opaque(effects);
                let limiter = limiter.as_mut();
                block_on!(store, effects, async |store, _| {
                    store
                        .instance_mut(instance)
                        .defined_table_grow_check(defined_table_index, limiter, delta)
                        .await
                })?
            })?
        };

        // Next actually resize the table.
        Ok(match new_size {
            Some(new_size) => {
                let (mut limiter, store) = store.resource_limiter_and_store_opaque(effects);
                // SAFETY: compiled code fills in the new elements after this
                // libcall returns.
                unsafe {
                    store.instance_mut(instance).defined_table_grow_unchecked(
                        effects,
                        defined_table_index,
                        limiter.as_mut(),
                        new_size,
                    )?
                }
            }
            None => None,
        })
    })();

    // This only fails if the growth itself failed, before the table grew: see
    // `finish_growth`.
    let result = finish_growth(store, growth, result)?;

    // NB: from this point onwards this function must return successfully and
    // cannot fail. Call hooks being explicitly disabled as part of
    // `TableGrowResult` is part of that.
    Ok(WithoutCallHooks(result.map(AllocationSize)))
}

fn passive_elem_segment_len(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    elem_index: u32,
) -> usize {
    let elem_index = PassiveElemIndex::from_u32(elem_index);
    store
        .instance_mut(instance)
        .passive_element_segment(elem_index)
        .len()
}

fn passive_elem_segment_base(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    elem_index: u32,
) -> *mut u8 {
    let elem_index = PassiveElemIndex::from_u32(elem_index);
    store
        .instance_mut(instance)
        .passive_element_segment(elem_index)
        .as_mut_ptr()
        .cast()
}

// Implementation of `elem.drop`.
fn passive_elem_segment_drop(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    elem_index: u32,
) -> Result<()> {
    let elem_index = PassiveElemIndex::from_u32(elem_index);
    let (gc_store, instance) = store.optional_gc_store_and_instance_mut(instance);
    instance.passive_elem_drop(gc_store, elem_index)?;
    Ok(())
}

// Implementation of `memory.copy`.
#[inline]
unsafe fn memory_copy(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    dst: *mut u8,
    src: *mut u8,
    len: usize,
) {
    let src = src.cast_const();
    // FIXME(#4203): this is known to not be sound in the presence of shared
    // memories.
    unsafe { src.copy_to(dst, len) }
}

#[inline]
unsafe fn memory_fill(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    dst: *mut u8,
    val: u32,
    len: usize,
) {
    // FIXME(#4203): this is known to not be sound in the presence of shared
    // memories.
    unsafe {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the libcall intentionally takes the raw 32-bit value, \
                      and semantically that's intentionally truncated"
        )]
        dst.write_bytes(val as u8, len);
    }
}

// Returns a table entry after lazily initializing it.
fn table_get_lazy_init_func_ref(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    table_index: u32,
    index: u64,
) -> *mut u8 {
    let table_index = TableIndex::from_u32(table_index);
    let (instance, registry) = store.instance_and_module_registry_mut(instance);
    let table = instance.get_table_with_lazy_init(registry, table_index, core::iter::once(index));
    let elem = table
        .get_func(index)
        .expect("table access already bounds-checked")
        .expect("table element should have been initialized");

    match elem {
        Some(ptr) => ptr.as_ptr().cast(),
        None => core::ptr::null_mut(),
    }
}

/// Drop a GC reference.
#[cfg(feature = "gc-drc")]
#[inline]
fn drop_gc_ref(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    gc_ref: u32,
) {
    log::trace!("libcalls::drop_gc_ref({gc_ref:#x})");
    let gc_ref = VMGcRef::from_raw_u32(gc_ref).expect("non-null VMGcRef");
    store.unwrap_gc_store_mut().drop_gc_ref(gc_ref);
}

/// Force a DRC GC cycle.
#[cfg(feature = "gc-drc")]
#[inline]
fn force_gc(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
) -> Result<()> {
    let store = &mut **store;
    block_on!(store, effects, async |store, asyncness| {
        store.gc(effects, None, None, None, asyncness).await?;
        Ok::<(), Error>(())
    })??;
    Ok(())
}

/// Grow the GC heap.
#[cfg(feature = "gc-null")]
#[inline]
fn grow_gc_heap(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
    bytes_needed: u64,
) -> Result<()> {
    let orig_len = u64::try_from(
        store
            .require_gc_store()?
            .gc_heap
            .get()
            .vmmemory()
            .current_length(),
    )
    .unwrap();

    let (mut limiter, store) = store.resource_limiter_and_store_opaque(effects);
    block_on!(store, effects, async |store, asyncness| {
        // We error below if there's still not enough space; swallow
        // any growth failures here.
        let _ = store
            .grow_gc_heap(effects, limiter.as_mut(), bytes_needed, asyncness)
            .await;
    })?;

    // JIT code relies on the memory having grown by `bytes_needed` bytes if
    // this libcall returns successfully, so trap if we didn't grow that much.
    let new_len = u64::try_from(
        store
            .require_gc_store()?
            .gc_heap
            .get()
            .vmmemory()
            .current_length(),
    )
    .unwrap();
    if orig_len
        .checked_add(bytes_needed)
        .is_none_or(|expected_len| new_len < expected_len)
    {
        return Err(crate::Trap::AllocationTooLarge.into());
    }

    Ok(())
}

/// Allocate a raw, unininitialized GC object for Wasm code.
///
/// The Wasm code is responsible for initializing the object.
#[cfg(any(feature = "gc-drc", feature = "gc-copying"))]
#[inline]
fn gc_alloc_raw(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
    kind_and_reserved: u32,
    shared_type_index: u32,
    size: u32,
    align: u32,
) -> Result<WithoutCallHooks<core::num::NonZeroU32>> {
    use crate::store::GcAlloc;
    use crate::vm::VMGcHeader;
    use core::alloc::Layout;
    use wasmtime_environ::{VMGcKind, VMSharedTypeIndex};
    fn assert_send<T: Send>(_: &T) {}

    // NB: unlike most `VMGcKind`s, this one is a constant baked into compiled
    // code by our own code generator, not a value out of the GC heap.
    let Some(kind) = VMGcKind::from_high_bits_of_u32(kind_and_reserved) else {
        bail_bug!("compiler emitted an invalid `VMGcKind`")
    };
    log::trace!("gc_alloc_raw(kind={kind:?}, size={size}, align={align})");

    let shared_type_index = VMSharedTypeIndex::from_u32(shared_type_index);
    let mut header = VMGcHeader::from_kind_and_index(kind, shared_type_index);
    header.set_reserved_u26(kind_and_reserved & VMGcKind::UNUSED_MASK);

    let size = usize::try_from(size).unwrap();
    let align = usize::try_from(align).unwrap();
    assert!(align.is_power_of_two());
    let layout = Layout::from_size_align(size, align).map_err(|e| {
        let err = Error::from(crate::Trap::AllocationTooLarge);
        err.context(e)
    })?;

    // Call hooks are not invoked around this whole libcall (see
    // `WithoutCallHooks`) because the new object is uninitialized, yet visible
    // to the collector, until compiled code initializes it after this returns.
    // Instead they're invoked around only making room for the allocation,
    // which may collect garbage, grow the GC heap, run embedder code and
    // yield. Note that the first allocation attempt here doesn't use any
    // async/fiber machinery.
    let mut alloc = GcAlloc::new((), |store, ()| {
        let gc_store = store.unwrap_gc_store_mut();
        match gc_store.alloc_raw(header, layout)? {
            Ok(gc_ref) => gc_store.expose_gc_ref_to_wasm(gc_ref),
            Err(bytes_needed) => Err(crate::GcHeapOutOfMemory::new((), bytes_needed).into()),
        }
    });
    let raw = loop {
        if let Some(raw) = alloc.try_alloc(store)? {
            break raw;
        }
        // SAFETY: all local variables are `Send` and this function as a
        // libcall is prepared to be suspended here (see the `block_on!` macro
        // and usage in this file too).
        assert_send(&alloc);
        unsafe {
            with_call_hooks(store, effects, |store| {
                let (mut limiter, store) = store.resource_limiter_and_store_opaque(effects);
                block_on!(store, effects, async |store, asyncness| {
                    alloc
                        .make_room(store, effects, limiter.as_mut(), asyncness)
                        .await
                })?
            })?;
        }
    };
    Ok(WithoutCallHooks(raw))
}

// Intern a `funcref` into the GC heap, returning its `FuncRefTableId`.
//
// This libcall may fail due to allocation failure. Compiled code never calls
// it while a new object is only partially initialized: when initializing a new
// object, it interns any `funcref` field values before allocating the object
// (see `prepare_init_value` in `wasmtime-cranelift`).
//
// This libcall does not GC or reenter arbitrary host code, so call hooks are
// not invoked around it.
#[cfg(feature = "gc")]
#[inline]
unsafe fn intern_func_ref_for_gc_heap(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    func_ref: *mut u8,
) -> Result<WithoutCallHooks<u32>> {
    use crate::runtime::vm::vmcontext::VMFuncRef;
    use crate::{store::AutoAssertNoGc, vm::SendSyncPtr};
    use core::ptr::NonNull;

    let mut store = AutoAssertNoGc::new(&mut **store);

    let func_ref = func_ref.cast::<VMFuncRef>();
    let func_ref = NonNull::new(func_ref).map(SendSyncPtr::new);

    let func_ref_id = unsafe {
        store
            .require_gc_store_mut()?
            .func_ref_table
            .intern(func_ref)?
    };
    Ok(WithoutCallHooks(func_ref_id.into_raw()))
}

// Get the raw `VMFuncRef` pointer associated with a `FuncRefTableId` from an
// earlier `intern_func_ref_for_gc_heap` call.
//
// This libcall may not GC.
#[cfg(feature = "gc")]
#[inline]
fn get_interned_func_ref(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    func_ref_id: u32,
    module_interned_type_index: u32,
) -> Result<*mut u8> {
    use super::FuncRefTableId;
    use crate::store::AutoAssertNoGc;
    use wasmtime_environ::{ModuleInternedTypeIndex, packed_option::ReservedValue};

    let store = AutoAssertNoGc::new(&mut **store);

    let func_ref_id = match FuncRefTableId::from_raw(func_ref_id) {
        Some(id) => id,
        None => bail_bug!("bad FuncRefTableId"),
    };
    let module_interned_type_index = ModuleInternedTypeIndex::from_bits(module_interned_type_index);

    let func_ref = if module_interned_type_index.is_reserved_value() {
        store
            .unwrap_gc_store()
            .func_ref_table
            .get_untyped(func_ref_id)?
    } else {
        let types = store.engine().signatures();
        let engine_ty = store
            .instance(instance)
            .engine_type_index(module_interned_type_index);
        store
            .unwrap_gc_store()
            .func_ref_table
            .get_typed(types, func_ref_id, engine_ty)?
    };

    Ok(func_ref.map_or(core::ptr::null_mut(), |f| f.as_ptr().cast()))
}

// Intern a continuation reference into the GC heap's side table.
//
// This libcall may not GC and has similar restrictions as
// `intern_func_ref_for_gc_heap`.
#[cfg(all(feature = "gc", feature = "stack-switching"))]
unsafe fn intern_contref_for_gc_heap(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    contref: *mut u8,
    revision: *mut u8,
) -> Result<WithoutCallHooks<u32>> {
    use crate::store::AutoAssertNoGc;

    let mut store = AutoAssertNoGc::new(&mut **store);
    let contobj = unsafe { crate::vm::VMContObj::from_raw_parts(contref, revision.addr()) };
    let id = unsafe { store.require_gc_store_mut()?.cont_ref_table.intern(contobj) };
    Ok(WithoutCallHooks(id))
}

// Resolve a continuation reference ID loaded from the GC heap and
// write its 16 bytes value into caller provided storage `out_result`.
//
// This libcall may not GC.
#[cfg(all(feature = "gc", feature = "stack-switching"))]
unsafe fn get_interned_contref(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    contref_id: u32,
    out_result: *mut u8,
) -> Result<()> {
    use crate::store::AutoAssertNoGc;
    use core::ptr::NonNull;

    let store = AutoAssertNoGc::new(&mut **store);
    let contobj = store.unwrap_gc_store().cont_ref_table.get(contref_id)?;
    let raw = match contobj {
        Some(contobj) => VMRawContObj {
            contref: NonNull::new(contobj.contref.as_ptr().cast::<u8>()).map(VmPtr::from),
            revision: contobj.revision,
        },
        None => VMRawContObj {
            contref: None,
            revision: 0,
        },
    };
    unsafe { out_result.cast::<VMRawContObj>().write(raw) };
    Ok(())
}

#[inline]
fn is_subtype(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    actual_engine_type: u32,
    expected_engine_type: u32,
) -> u32 {
    use wasmtime_environ::VMSharedTypeIndex;

    let actual = VMSharedTypeIndex::from_u32(actual_engine_type);
    let expected = VMSharedTypeIndex::from_u32(expected_engine_type);
    let is_subtype = store.is_subtype_cached(actual, expected);

    log::trace!("is_subtype(actual={actual:?}, expected={expected:?}) -> {is_subtype}",);
    u32::from(is_subtype)
}

// Implementation of `memory.atomic.notify` for locally defined memories.
#[cfg(feature = "threads")]
fn memory_atomic_notify(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    memory_index: u32,
    addr_index: u64,
    count: u32,
) -> Result<u32, Trap> {
    let memory = DefinedMemoryIndex::from_u32(memory_index);
    store
        .instance_mut(instance)
        .get_defined_memory_mut(memory)
        .atomic_notify(addr_index, count)
}

// Implementation of `memory.atomic.wait32` for locally defined memories.
#[cfg(feature = "threads")]
fn memory_atomic_wait32(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    memory_index: u32,
    addr_index: u64,
    expected: u32,
    timeout: u64,
) -> Result<u32, Trap> {
    let timeout = (timeout as i64 >= 0).then(|| Duration::from_nanos(timeout));
    let memory = DefinedMemoryIndex::from_u32(memory_index);
    Ok(store
        .instance_mut(instance)
        .get_defined_memory_mut(memory)
        .atomic_wait32(addr_index, expected, timeout)? as u32)
}

// Implementation of `memory.atomic.wait64` for locally defined memories.
#[cfg(feature = "threads")]
fn memory_atomic_wait64(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    memory_index: u32,
    addr_index: u64,
    expected: u64,
    timeout: u64,
) -> Result<u32, Trap> {
    let timeout = (timeout as i64 >= 0).then(|| Duration::from_nanos(timeout));
    let memory = DefinedMemoryIndex::from_u32(memory_index);
    Ok(store
        .instance_mut(instance)
        .get_defined_memory_mut(memory)
        .atomic_wait64(addr_index, expected, timeout)? as u32)
}

// Hook for when an instance runs out of fuel.
fn out_of_gas(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
) -> Result<()> {
    if store.rr_replay_fuel(effects)? {
        return Ok(());
    }

    let result = block_on!(store, effects, async |store, _| {
        if !store.refuel(effects) {
            return Err(Trap::OutOfFuel.into());
        }
        #[cfg(feature = "async")]
        if store.fuel_yield_interval.is_some() {
            store.yield_now().await;
        }
        Ok(())
    })
    .and_then(|r| r);
    // Running out of fuel, or being cancelled while yielding, stops the guest
    // at a point between two of its calls to or returns from the host, which
    // the trace cannot represent.
    if result.is_err() {
        store.rr.poison("guest execution stopping at a fuel check");
    }
    result
}

// Hook for when an instance observes that the epoch has changed.
#[cfg(target_has_atomic = "64")]
fn new_epoch(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
) -> Result<NextEpoch> {
    use crate::UpdateDeadline;

    // Replay handles epoch deadlines itself; see `rr_replay_epoch`.
    if let Some(deadline) = store.rr_replay_epoch(effects) {
        return Ok(NextEpoch(deadline));
    }

    #[cfg(feature = "debug")]
    {
        store.block_on_debug_handler(effects, crate::DebugEvent::EpochYield)?;
    }

    let update_deadline = store.new_epoch_updated_deadline()?;
    let result = block_on!(store, effects, async move |store, asyncness| {
        #[cfg(not(feature = "async"))]
        let _ = asyncness;

        let delta = match update_deadline {
            UpdateDeadline::Interrupt => return Err(Trap::Interrupt.into()),
            UpdateDeadline::Continue(delta) => delta,

            // Note that custom errors are used here to avoid tripping up on the
            // `block_on!` message that otherwise assumes
            // async-configuration-after-the-fact.
            #[cfg(feature = "async")]
            UpdateDeadline::Yield(delta) => {
                if asyncness != Asyncness::Yes {
                    bail!(
                        "cannot use `UpdateDeadline::Yield` without using \
                         an async wasm entrypoint",
                    );
                }
                store.yield_now().await;
                delta
            }
            #[cfg(feature = "async")]
            UpdateDeadline::YieldCustom(delta, future) => {
                if asyncness != Asyncness::Yes {
                    bail!(
                        "cannot use `UpdateDeadline::YieldCustom` without using \
                         an async wasm entrypoint",
                    );
                }
                future.await;
                delta
            }
        };

        // Set a new deadline and return the new epoch deadline so
        // the Wasm code doesn't have to reload it.
        store.set_epoch_deadline(effects, delta);
        Ok(NextEpoch(store.get_epoch_deadline(effects)))
    })
    .and_then(|r| r);
    // An epoch interruption trap, or cancellation while yielding, stops the
    // guest at a point between two of its calls to or returns from the host,
    // which the trace cannot represent.
    if result.is_err() {
        store
            .rr
            .poison("guest execution stopping at an epoch check");
    }
    result
}

struct NextEpoch(u64);

unsafe impl HostResultHasUnwindSentinel for NextEpoch {
    type Abi = u64;
    const SENTINEL: u64 = u64::MAX;
    fn into_abi(self) -> u64 {
        self.0
    }
}

// Hook for validating malloc using wmemcheck_state.
#[cfg(feature = "wmemcheck")]
fn check_malloc(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    addr: u32,
    len: u32,
) -> Result<()> {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        let result = wmemcheck_state.malloc(addr as usize, len as usize);
        wmemcheck_state.memcheck_on();
        match result {
            Ok(()) => {}
            Err(DoubleMalloc { addr, len }) => {
                bail!("Double malloc at addr {:#x} of size {}", addr, len)
            }
            Err(OutOfBounds { addr, len }) => {
                bail!("Malloc out of bounds at addr {:#x} of size {}", addr, len);
            }
            _ => {
                panic!("unreachable")
            }
        }
    }
    Ok(())
}

// Hook for validating free using wmemcheck_state.
#[cfg(feature = "wmemcheck")]
fn check_free(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    addr: u32,
) -> Result<()> {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        let result = wmemcheck_state.free(addr as usize);
        wmemcheck_state.memcheck_on();
        match result {
            Ok(()) => {}
            Err(InvalidFree { addr }) => {
                bail!("Invalid free at addr {:#x}", addr)
            }
            _ => {
                panic!("unreachable")
            }
        }
    }
    Ok(())
}

// Hook for validating load using wmemcheck_state.
#[cfg(feature = "wmemcheck")]
fn check_load(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    num_bytes: u32,
    addr: u32,
    offset: u32,
) -> Result<()> {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        let result = wmemcheck_state.read(addr as usize + offset as usize, num_bytes as usize);
        match result {
            Ok(()) => {}
            Err(InvalidRead { addr, len }) => {
                bail!("Invalid load at addr {:#x} of size {}", addr, len);
            }
            Err(OutOfBounds { addr, len }) => {
                bail!("Load out of bounds at addr {:#x} of size {}", addr, len);
            }
            _ => {
                panic!("unreachable")
            }
        }
    }
    Ok(())
}

// Hook for validating store using wmemcheck_state.
#[cfg(feature = "wmemcheck")]
fn check_store(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    num_bytes: u32,
    addr: u32,
    offset: u32,
) -> Result<()> {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        let result = wmemcheck_state.write(addr as usize + offset as usize, num_bytes as usize);
        match result {
            Ok(()) => {}
            Err(InvalidWrite { addr, len }) => {
                bail!("Invalid store at addr {:#x} of size {}", addr, len)
            }
            Err(OutOfBounds { addr, len }) => {
                bail!("Store out of bounds at addr {:#x} of size {}", addr, len)
            }
            _ => {
                panic!("unreachable")
            }
        }
    }
    Ok(())
}

// Hook for turning wmemcheck load/store validation off when entering a malloc function.
#[cfg(feature = "wmemcheck")]
fn malloc_start(store: &mut dyn VMStore, _effects: LibcallEffectsRef, instance: InstanceId) {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        wmemcheck_state.memcheck_off();
    }
}

// Hook for turning wmemcheck load/store validation off when entering a free function.
#[cfg(feature = "wmemcheck")]
fn free_start(store: &mut dyn VMStore, _effects: LibcallEffectsRef, instance: InstanceId) {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        wmemcheck_state.memcheck_off();
    }
}

// Hook for tracking wasm stack updates using wmemcheck_state.
#[cfg(feature = "wmemcheck")]
fn update_stack_pointer(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    _value: u32,
) {
    // TODO: stack-tracing has yet to be finalized. All memory below
    // the address of the top of the stack is marked as valid for
    // loads and stores.
    // if let Some(wmemcheck_state) = &mut instance.wmemcheck_state {
    //     instance.wmemcheck_state.update_stack_pointer(value as usize);
    // }
}

// Hook updating wmemcheck_state memory state vector every time memory.grow is called.
#[cfg(feature = "wmemcheck")]
fn update_mem_size(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    num_pages: u32,
) {
    let instance = store.instance_mut(instance);
    if let Some(wmemcheck_state) = instance.wmemcheck_state_mut() {
        const KIB: usize = 1024;
        let num_bytes = num_pages as usize * 64 * KIB;
        wmemcheck_state.update_mem_size(num_bytes);
    }
}

fn floor_f32(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f32,
) -> f32 {
    val.wasm_floor()
}

fn floor_f64(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f64,
) -> f64 {
    val.wasm_floor()
}

fn ceil_f32(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f32,
) -> f32 {
    val.wasm_ceil()
}

fn ceil_f64(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f64,
) -> f64 {
    val.wasm_ceil()
}

fn trunc_f32(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f32,
) -> f32 {
    val.wasm_trunc()
}

fn trunc_f64(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f64,
) -> f64 {
    val.wasm_trunc()
}

fn nearest_f32(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f32,
) -> f32 {
    val.wasm_nearest()
}

fn nearest_f64(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    val: f64,
) -> f64 {
    val.wasm_nearest()
}

// This intrinsic is only used on x86_64 platforms as an implementation of
// the `i8x16.swizzle` instruction when `pshufb` in SSSE3 is not available.
#[cfg(all(target_arch = "x86_64", target_feature = "sse"))]
fn i8x16_swizzle(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    a: i8x16,
    b: i8x16,
) -> i8x16 {
    union U {
        reg: i8x16,
        mem: [u8; 16],
    }

    unsafe {
        let a = U { reg: a }.mem;
        let b = U { reg: b }.mem;

        // Use the `swizzle` semantics of returning 0 on any out-of-bounds
        // index, rather than the x86 pshufb semantics, since Wasmtime uses
        // this to implement `i8x16.swizzle`.
        let select = |arr: &[u8; 16], byte: u8| {
            // Safety: arr is known to have a size of 16,
            //         and (byte & 0xf) = (byte % 16) < 16
            let index = byte & 0xf;
            core::hint::select_unpredictable(
                byte != index,
                0x00,
                *arr.get_unchecked(index as usize),
            )
        };

        U {
            mem: core::array::from_fn(move |i| select(&a, b[i])),
        }
        .reg
    }
}

#[cfg(not(all(target_arch = "x86_64", target_feature = "sse")))]
fn i8x16_swizzle(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    _a: i8x16,
    _b: i8x16,
) -> i8x16 {
    unreachable!()
}

// This intrinsic is only used on x86_64 platforms as an implementation of
// the `i8x16.shuffle` instruction when `pshufb` in SSSE3 is not available.
#[cfg(all(target_arch = "x86_64", target_feature = "sse"))]
fn i8x16_shuffle(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    a: i8x16,
    b: i8x16,
    c: i8x16,
) -> i8x16 {
    union U {
        reg: i8x16,
        mem: [u8; 16],
    }

    unsafe {
        let ab = [U { reg: a }.mem, U { reg: b }.mem];
        let c = U { reg: c }.mem;

        // Use the `shuffle` semantics of returning 0 on any out-of-bounds
        // index, rather than the x86 pshufb semantics, since Wasmtime uses
        // this to implement `i8x16.shuffle`.
        let select = |arr: &[[u8; 16]; 2], byte: u8| {
            // Safety: arr is known to have a byte count of 32,
            //         and (byte & 0x1f) = (byte % 32) < 32
            let index = byte & 0x1f;
            core::hint::select_unpredictable(
                byte != index,
                0x00,
                // [[u8; 16]; 2] will be laid out as arr[0] then arr[1] directly in memory
                // so index directly into arr at the index, index >= 16 indexes into arr[1]
                // and index < 16 index into arr[0]
                *arr.as_ptr().cast::<u8>().add(index as usize),
            )
        };

        U {
            mem: core::array::from_fn(move |i| select(&ab, c[i])),
        }
        .reg
    }
}

#[cfg(not(all(target_arch = "x86_64", target_feature = "sse")))]
fn i8x16_shuffle(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    _a: i8x16,
    _b: i8x16,
    _c: i8x16,
) -> i8x16 {
    unreachable!()
}

#[inline(always)]
fn canonical_f32(val: f32) -> f32 {
    core::hint::select_unpredictable(val.is_nan(), f32::NAN, val)
}

#[inline(always)]
fn canonical_f64(val: f64) -> f64 {
    core::hint::select_unpredictable(val.is_nan(), f64::NAN, val)
}

// The FMA intrinsics are used when the target has no native FMA, to provide
// the deterministic semantics of relaxed SIMD's `madd`/`nmadd`. NaN results
// are canonical, like those of the rounding intrinsics above, so that they
// match the native lowering's under NaN canonicalization, as record/replay
// requires.
fn fma_f32x4(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    x: f32x4,
    y: f32x4,
    z: f32x4,
) -> f32x4 {
    union U {
        reg: f32x4,
        mem: [f32; 4],
    }

    unsafe {
        let x = U { reg: x }.mem;
        let y = U { reg: y }.mem;
        let z = U { reg: z }.mem;

        U {
            mem: core::array::from_fn(move |i| canonical_f32(x[i].wasm_mul_add(y[i], z[i]))),
        }
        .reg
    }
}

fn fma_f64x2(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    x: f64x2,
    y: f64x2,
    z: f64x2,
) -> f64x2 {
    union U {
        reg: f64x2,
        mem: [f64; 2],
    }

    unsafe {
        let x = U { reg: x }.mem;
        let y = U { reg: y }.mem;
        let z = U { reg: z }.mem;

        U {
            mem: core::array::from_fn(move |i| canonical_f64(x[i].wasm_mul_add(y[i], z[i]))),
        }
        .reg
    }
}

/// This intrinsic is just used to record trap information.
///
/// The `Infallible` "ok" type here means that this never returns success, it
/// only ever returns an error, and this hooks into the machinery to handle
/// `Result` values to record such trap information.
fn trap(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    code: u8,
) -> Result<Infallible> {
    match CompiledTrap::from_u8(code).unwrap() {
        CompiledTrap::Normal(trap) => Err(trap.into()),
        CompiledTrap::InternalAssert => bail_bug!("internal assert hit in wasm"),
        CompiledTrap::GcHeapCorrupt => bail_bug!("GC heap corruption detected"),
    }
}

fn raise(store: &mut dyn VMStore, effects: LibcallEffectsRef, _instance: InstanceId) {
    // SAFETY: this is only called from compiled wasm so we know that wasm has
    // already been entered. It's a dynamic safety precondition that the trap
    // information has already been arranged to be present.
    unsafe { crate::runtime::vm::traphandlers::raise_preexisting_trap(store, effects) }
}

/// Records a stack-overflow trap, which the trampoline then raises.
///
/// See the `stack_overflow` builtin's documentation for how this is reached.
fn stack_overflow(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
) -> Result<()> {
    Err(Trap::StackOverflow.into())
}

// Builtins for continuations. These are thin wrappers around the
// respective definitions in stack_switching.rs.
#[cfg(feature = "stack-switching")]
fn cont_new(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    func: *mut u8,
    param_count: u32,
    result_count: u32,
    gc_refs: u32,
) -> Result<Option<AllocationSize>> {
    let ans = crate::vm::stack_switching::cont_new(
        store,
        instance,
        func,
        param_count,
        result_count,
        gc_refs != 0,
    )?;
    Ok(Some(AllocationSize(ans.cast::<u8>() as usize)))
}

#[cfg(feature = "stack-switching")]
unsafe fn asan_start_switch_fiber(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    fake_stack_save: *mut u8,
    source_csi: *mut u8,
    target_csi: *mut u8,
) {
    unsafe {
        crate::vm::stack_switching::asan::start_switch_fiber(
            fake_stack_save,
            source_csi,
            target_csi,
        )
    }
}

#[cfg(feature = "stack-switching")]
unsafe fn asan_finish_switch_fiber(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    fake_stack: *mut u8,
    current_csi: *mut u8,
) {
    unsafe { crate::vm::stack_switching::asan::finish_switch_fiber(fake_stack, current_csi) }
}

#[cfg(feature = "gc")]
fn get_instance_id(
    _store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
) -> u32 {
    instance.as_u32()
}

#[cfg(feature = "gc")]
fn throw_ref(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    exnref: u32,
) -> Result<()> {
    let exnref = VMGcRef::from_raw_u32(exnref).ok_or_else(|| Trap::NullReference)?;
    Err(store.set_pending_exception(&exnref))
}

/// Handles a guest store of `len` bytes (with bits `hi:lo`) to watched bytes
/// of a linear memory, before it happens.
fn memory_watch_store(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    instance: InstanceId,
    memory: u32,
    addr: u64,
    len: u32,
    lo: u64,
    hi: u64,
) -> Result<()> {
    let bits = (u128::from(hi) << 64) | u128::from(lo);
    let mask = u128::MAX >> (128 - 8 * len.min(16));
    watched_write(
        store,
        effects,
        instance,
        memory,
        addr,
        u64::from(len),
        Some(bits & mask),
    )
}

/// Handles a guest bulk write of `len` bytes to a linear memory, before it
/// happens, if any of the bytes are watched.
fn memory_watch_range(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    instance: InstanceId,
    memory: u32,
    addr: u64,
    len: u64,
) -> Result<()> {
    watched_write(store, effects, instance, memory, addr, len, None)
}

fn watched_write(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    instance: InstanceId,
    memory: u32,
    addr: u64,
    len: u64,
    value: Option<u128>,
) -> Result<()> {
    let opaque = &mut **store;
    let store_id = opaque.id();
    let memory = match opaque
        .instance_mut(instance)
        .get_exported_memory(store_id, wasmtime_environ::MemoryIndex::from_u32(memory))
    {
        crate::runtime::vm::ExportMemory::Unshared(memory) => memory,
        crate::runtime::vm::ExportMemory::Shared(..) => return Ok(()),
    };
    // An out-of-bounds bulk write traps after this returns.
    let Some(shadow) = memory.vm_shadow(opaque) else {
        return Ok(());
    };
    let start = usize::try_from(addr)
        .unwrap_or(usize::MAX)
        .min(shadow.bytes().len());
    let end = usize::try_from(addr.saturating_add(len))
        .unwrap_or(usize::MAX)
        .min(shadow.bytes().len());
    let bits = shadow.bytes()[start..end]
        .iter()
        .fold(0, |bits, byte| bits | *byte);
    #[cfg(feature = "debug")]
    if bits & crate::runtime::vm::WATCH_DEBUG != 0 {
        let hit = crate::WatchpointHit {
            memory,
            address: addr,
            len,
            value,
        };
        if store.rr_stop_at_watchpoint(effects, hit) {
            return Ok(());
        }
        store.block_on_debug_handler(effects, crate::DebugEvent::Watchpoint(hit))?;
    }
    let _ = (bits, value, effects);
    Ok(())
}

/// Notes during replay, for checkpoints, a write of `len` bytes to a
/// linear memory, if any of the bytes are clean (see `WATCH_CLEAN`).
fn rr_replay_memory_write(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    memory: u32,
    addr: u64,
    len: u64,
) -> Result<()> {
    let opaque = &mut **store;
    let store_id = opaque.id();
    let memory = match opaque
        .instance_mut(instance)
        .get_exported_memory(store_id, wasmtime_environ::MemoryIndex::from_u32(memory))
    {
        crate::runtime::vm::ExportMemory::Unshared(memory) => memory,
        crate::runtime::vm::ExportMemory::Shared(..) => return Ok(()),
    };
    let Some(shadow) = memory.vm_shadow(opaque) else {
        return Ok(());
    };
    // An out-of-bounds bulk write traps after this returns.
    let start = usize::try_from(addr)
        .unwrap_or(usize::MAX)
        .min(shadow.bytes().len());
    let end = usize::try_from(addr.saturating_add(len))
        .unwrap_or(usize::MAX)
        .min(shadow.bytes().len());
    let clean = shadow.bytes()[start..end]
        .iter()
        .any(|byte| byte & crate::runtime::vm::WATCH_CLEAN != 0);
    if clean {
        opaque.rr_memory_written(memory, start..end)?;
    }
    Ok(())
}

/// Records a call across the guest boundary, for the trampolines of
/// record/replay engines while their store records.
fn rr_enter(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    instance: InstanceId,
    func: *mut u8,
    values: *mut u8,
    kind: u8,
) -> Result<u32> {
    let func = core::ptr::NonNull::new(func.cast()).unwrap();
    let Some(kind) = RrCallKind::from_u8(kind) else {
        bail_bug!("invalid record/replay call kind");
    };
    // SAFETY: trampolines pass the callee's live function reference, which the
    // store owns, and its initialized arguments.
    unsafe { store.rr_enter(instance, func, values.cast(), kind) }
}

/// Records the return of a call from `rr_enter`.
fn rr_leave(
    store: &mut dyn VMStore,
    _effects: LibcallEffectsRef,
    _instance: InstanceId,
    call: u32,
    values: *mut u8,
    kind: u8,
    succeeded: u8,
) -> Result<()> {
    let Some(kind) = RrCallKind::from_u8(kind) else {
        bail_bug!("invalid record/replay call kind");
    };
    // SAFETY: trampolines pass the ID that `rr_enter` returned for this call
    // and the initialized results of successful calls, and the error of failed
    // calls is pending in TLS.
    unsafe { store.rr_leave(call, values.cast(), kind, succeeded != 0) }
}

/// Asks a replay activation to stop at the debug event that raising the
/// pending error is, for the trampolines of replaying engines with guest
/// debugging.
fn rr_raise_event(store: &mut dyn VMStore, effects: LibcallEffectsRef, _instance: InstanceId) {
    #[cfg(feature = "debug")]
    store.rr_stop_at_raise(effects);
    let _ = (store, effects);
}

fn breakpoint(
    store: &mut dyn VMStore,
    effects: LibcallEffectsRef,
    _instance: InstanceId,
) -> Result<()> {
    if store.rr_stop_at_breakpoint(effects) {
        return Ok(());
    }
    #[cfg(feature = "debug")]
    {
        store.block_on_debug_handler(effects, crate::DebugEvent::Breakpoint)?;
    }
    // Avoid unused-argument warning in no-debugger builds.
    let _ = (store, effects);
    Ok(())
}
