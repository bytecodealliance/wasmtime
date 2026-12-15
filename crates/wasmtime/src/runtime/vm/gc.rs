#[cfg(feature = "gc")]
mod enabled;
#[cfg(feature = "gc")]
pub use enabled::*;

#[cfg(not(feature = "gc"))]
mod disabled;
#[cfg(not(feature = "gc"))]
pub use disabled::*;

#[cfg(feature = "stack-switching")]
mod cont_ref;
mod data;
mod func_ref;
mod gc_ref;
mod gc_runtime;
mod host_data;
mod i31;

#[cfg(feature = "stack-switching")]
pub use cont_ref::*;
pub use data::*;
pub use func_ref::*;
pub use gc_ref::*;
pub use gc_runtime::*;
pub use host_data::*;
pub use i31::*;

use crate::bail_bug;
use crate::module::ModuleRegistry;
use crate::prelude::*;
use crate::runtime::epoch_state::EpochState;
use crate::runtime::vm::{GcHeapAllocationIndex, VMMemoryDefinition};
use crate::store::{Asyncness, StoreId};
use crate::type_registry::RegisteredType;
use core::any::Any;
use core::mem::MaybeUninit;
use core::{alloc::Layout, num::NonZeroU32};
use wasmtime_environ::{GcArrayLayout, GcLayout, GcStructLayout, VMGcKind, VMSharedTypeIndex};

/// GC-related data that is one-to-one with a `wasmtime::Store`.
///
/// Contains everything we need to do collections, invoke barriers, etc...
///
/// In general, exposes a very similar interface to `GcHeap`, but fills in some
/// of the context arguments for callers (such as the `ExternRefHostDataTable`)
/// since they are all stored together inside `GcStore`.
pub struct GcStore {
    /// This GC heap's allocation index (primarily used for integrating with the
    /// pooling allocator).
    pub allocation_index: GcHeapAllocationIndex,

    /// The actual GC heap.
    ///
    /// This is wrapped in an `EpochState` so that every mutation of
    /// the heap invalidates the `Unrooted` references into it (which
    /// hold `EpochStateHandle`s). Mutations from within host APIs
    /// that are implemented in Wasmtime runtime code do this
    /// automatically, via the `get_mut` method on this
    /// container. Compiled Wasm code accesses the GC heap directly,
    /// so we invoke `GcStore::invalidate_unrooted_refs` around every
    /// Wasm entry/exit.
    pub gc_heap: EpochState<Box<dyn GcHeap>>,

    /// The `externref` host data table for this GC heap.
    pub host_data_table: ExternRefHostDataTable,

    /// The function-references table for this GC heap.
    pub func_ref_table: FuncRefTable,

    /// The continuation references table for this GC heap.
    #[cfg(feature = "stack-switching")]
    pub cont_ref_table: ContRefTable,

    /// The total allocated bytes recorded after the last GC collection.
    /// `None` if no collection has been performed yet. Used by the
    /// grow-or-collect heuristic.
    pub last_post_gc_allocated_bytes: Option<usize>,

    /// An allocation counter that triggers GC when it reaches zero.
    ///
    /// Decremented on every allocation and when it hits zero, a GC is
    /// forced and the counter is reset.
    #[cfg(gc_zeal)]
    gc_zeal_alloc_counter: Option<NonZeroU32>,

    /// The initial value to reset the counter to after it triggers.
    #[cfg(gc_zeal)]
    gc_zeal_alloc_counter_init: Option<NonZeroU32>,
}

/// Convenience type definition for the storage, within a `Store`, of
/// host-allocated types that are one-off used for host allocation.
pub type StoreGcHostAllocTypes = TryHashMap<VMSharedTypeIndex, (RegisteredType, Option<TraceInfo>)>;

/// Contextual information used when performing a GC to trace GC references as
/// necesary.
pub struct GcStoreTraceState<'a> {
    /// The backing data of `externref`s, deleted from when a GC reference is
    /// reclaimed, for example.
    pub host_data_table: &'a mut ExternRefHostDataTable,
    /// All known modules in this store.
    pub modules: &'a ModuleRegistry,
    /// All known host-registered types in this store.
    pub gc_host_alloc_types: &'a StoreGcHostAllocTypes,
}

impl GcStore {
    /// Create a new `GcStore`.
    pub fn new(
        store_id: StoreId,
        allocation_index: GcHeapAllocationIndex,
        gc_heap: Box<dyn GcHeap>,
        gc_zeal_alloc_counter: Option<NonZeroU32>,
    ) -> Self {
        let host_data_table = ExternRefHostDataTable::default();
        let func_ref_table = FuncRefTable::default();
        #[cfg(feature = "stack-switching")]
        let cont_ref_table = ContRefTable::default();

        let _ = &gc_zeal_alloc_counter;

        Self {
            allocation_index,
            gc_heap: EpochState::new(store_id, gc_heap),
            host_data_table,
            func_ref_table,
            #[cfg(feature = "stack-switching")]
            cont_ref_table,
            last_post_gc_allocated_bytes: None,
            #[cfg(gc_zeal)]
            gc_zeal_alloc_counter,
            #[cfg(gc_zeal)]
            gc_zeal_alloc_counter_init: gc_zeal_alloc_counter,
        }
    }

    /// Get the `VMMemoryDefinition` for this GC heap.
    pub fn vmmemory_definition(&self) -> VMMemoryDefinition {
        self.gc_heap.get().vmmemory()
    }

    /// Get the current capacity (in bytes) of this GC heap.
    pub fn gc_heap_capacity(&self) -> usize {
        self.gc_heap.get().heap_slice().len()
    }

    /// Get the number of bytes that can be allocated into this GC heap before
    /// a collection is required.
    pub fn gc_heap_allocatable_bytes(&self) -> usize {
        self.gc_heap.get().allocatable_bytes()
    }

    /// Asynchronously perform garbage collection within this heap.
    pub async fn gc(
        &mut self,
        asyncness: Asyncness,
        roots: GcRootsIter<'_>,
        modules: &ModuleRegistry,
        gc_host_alloc_types: &StoreGcHostAllocTypes,
        yield_fn: impl AsyncFn(),
    ) -> Result<()> {
        let mut trace_state = GcStoreTraceState {
            host_data_table: &mut self.host_data_table,
            modules,
            gc_host_alloc_types,
        };
        let collection = self.gc_heap.get_mut().gc(roots, &mut trace_state)?;
        collect_async(collection, asyncness, yield_fn).await?;
        self.last_post_gc_allocated_bytes = Some({
            let size = self.gc_heap.get().allocated_bytes();
            log::trace!("After collection, GC heap's allocated bytes = {size:#x} bytes");
            size
        });
        Ok(())
    }

    /// Get the kind of the given GC reference.
    pub fn kind(&self, gc_ref: &VMGcRef) -> Result<VMGcKind> {
        debug_assert!(!gc_ref.is_i31());
        match self.header(gc_ref)?.kind() {
            Some(kind) => Ok(kind),
            None => bail_bug!("invalid `VMGcKind`"),
        }
    }

    /// Get the header of the given GC reference.
    pub fn header(&self, gc_ref: &VMGcRef) -> Result<&VMGcHeader> {
        debug_assert!(!gc_ref.is_i31());
        self.gc_heap.get().header(gc_ref)
    }

    /// Clone a GC reference, calling GC write barriers as necessary.
    pub fn clone_gc_ref(&mut self, gc_ref: &VMGcRef) -> VMGcRef {
        if gc_ref.is_i31() {
            gc_ref.copy_i31()
        } else {
            self.gc_heap.get_mut().clone_gc_ref(gc_ref)
        }
    }

    /// Write the `source` GC reference into the uninitialized `destination`
    /// slot, performing write barriers as necessary.
    pub fn init_gc_ref(
        &mut self,
        destination: &mut MaybeUninit<Option<VMGcRef>>,
        source: Option<&VMGcRef>,
    ) -> Result<()> {
        // Initialize the destination to `None`, at which point the regular GC
        // write barrier is safe to reuse.
        let destination = destination.write(None);
        self.write_gc_ref(destination, source)
    }

    /// Dynamically tests whether a `init_gc_ref` is needed to write `gc_ref`
    /// into an uninitialized destination.
    pub(crate) fn needs_init_barrier(gc_ref: Option<&VMGcRef>) -> bool {
        assert!(cfg!(feature = "gc") || gc_ref.is_none());
        gc_ref.is_some_and(|r| !r.is_i31())
    }

    /// Dynamically tests whether a `write_gc_ref` is needed to write `gc_ref`
    /// into `dest`.
    pub(crate) fn needs_write_barrier(
        dest: &mut Option<VMGcRef>,
        gc_ref: Option<&VMGcRef>,
    ) -> bool {
        assert!(cfg!(feature = "gc") || gc_ref.is_none());
        assert!(cfg!(feature = "gc") || dest.is_none());
        dest.as_ref().is_some_and(|r| !r.is_i31()) || gc_ref.is_some_and(|r| !r.is_i31())
    }

    /// Same as [`Self::write_gc_ref`] but doesn't require a `store` when
    /// possible.
    ///
    /// # Panics
    ///
    /// Panics if `store` is `None` and one of `dest` or `gc_ref` requires a
    /// write barrier.
    pub(crate) fn write_gc_ref_optional_store(
        store: Option<&mut Self>,
        dest: &mut Option<VMGcRef>,
        gc_ref: Option<&VMGcRef>,
    ) -> Result<()> {
        if Self::needs_write_barrier(dest, gc_ref) {
            store.unwrap().write_gc_ref(dest, gc_ref)
        } else {
            *dest = gc_ref.map(|r| r.copy_i31());
            Ok(())
        }
    }

    /// Write the `source` GC reference into the `destination` slot, performing
    /// write barriers as necessary.
    pub fn write_gc_ref(
        &mut self,
        destination: &mut Option<VMGcRef>,
        source: Option<&VMGcRef>,
    ) -> Result<()> {
        // If neither the source nor destination actually point to a GC object
        // (that is, they are both either null or `i31ref`s) then we can skip
        // the GC barrier.
        if Self::needs_write_barrier(destination, source) {
            self.gc_heap.get_mut().write_gc_ref(destination, source)?;
        } else {
            *destination = source.map(|s| s.copy_i31());
        }
        Ok(())
    }

    /// Drop the given GC reference, performing drop barriers as necessary.
    pub fn drop_gc_ref(&mut self, gc_ref: VMGcRef) {
        if !gc_ref.is_i31() {
            self.gc_heap.get_mut().drop_gc_ref(gc_ref);
        }
    }

    /// Hook to invalidate unrooted refs.
    ///
    /// Ordinarily this happens automatically via
    /// `EpochState::get_mut()`; but Wasm execution can write the GC
    /// heap directly, so we call this hook around Wasm entry/exit.
    ///
    /// (NOTE: technically we don't need to invalidate unrooted refs
    /// solely due to Wasm execution *as long as* collection happens
    /// in runtime code where `get_mut()` is invoked: currently no
    /// compiled Wasm code directly moves or frees an object, so every
    /// pointer should remain valid. But we probably don't want to be
    /// in the business of baking that in and minding a complex
    /// distributed invariant...)
    pub fn invalidate_unrooted_refs(&mut self) {
        self.gc_heap.invalidate_handles();
    }

    /// Hook to call whenever a GC reference is about to be exposed to Wasm.
    ///
    /// Returns the raw representation of this GC ref, ready to be passed to
    /// Wasm.
    #[must_use]
    pub fn expose_gc_ref_to_wasm(&mut self, gc_ref: VMGcRef) -> Result<NonZeroU32> {
        let raw = gc_ref.as_raw_non_zero_u32();
        if !gc_ref.is_i31() {
            log::trace!("exposing GC ref to Wasm: {gc_ref:p}");
            self.gc_heap.get_mut().expose_gc_ref_to_wasm(gc_ref)?;
        }
        Ok(raw)
    }

    /// Allocate a new `externref`.
    ///
    /// Returns:
    ///
    /// * `Ok(Ok(_))`: Successfully allocated the `externref`.
    ///
    /// * `Ok(Err((value, n)))`: Failed to allocate the `externref`, but doing a GC
    ///   and then trying again may succeed. Returns the given `value` as the
    ///   error payload, along with the size of the failed allocation.
    ///
    /// * `Err(_)`: Unrecoverable allocation failure.
    pub fn alloc_externref(
        &mut self,
        value: Box<dyn Any + Send + Sync>,
    ) -> Result<Result<VMExternRef, (Box<dyn Any + Send + Sync>, u64)>> {
        let host_data_id = match self.host_data_table.alloc(value) {
            Ok(id) => id,
            Err((_value, oom)) => return Err(oom.into()),
        };
        match self.gc_heap.get_mut().alloc_externref(host_data_id) {
            Ok(Ok(x)) => Ok(Ok(x)),
            Ok(Err(n)) => Ok(Err((self.host_data_table.dealloc(host_data_id)?, n))),
            Err(e) => {
                // Don't leak the host data.
                let _ = self.host_data_table.dealloc(host_data_id);
                Err(e)
            }
        }
    }

    /// Get a shared borrow of the given `externref`'s host data.
    ///
    /// Passing invalid `VMExternRef`s (eg garbage values or `externref`s
    /// associated with a different heap is memory safe but will lead to general
    /// incorrectness such as panics and wrong results.
    pub fn externref_host_data(&self, externref: &VMExternRef) -> Result<&(dyn Any + Send + Sync)> {
        let host_data_id = self.gc_heap.get().externref_host_data(externref)?;
        self.host_data_table.get(host_data_id)
    }

    /// Get a mutable borrow of the given `externref`'s host data.
    ///
    /// Passing invalid `VMExternRef`s (eg garbage values or `externref`s
    /// associated with a different heap is memory safe but will lead to general
    /// incorrectness such as panics and wrong results.
    pub fn externref_host_data_mut(
        &mut self,
        externref: &VMExternRef,
    ) -> Result<&mut (dyn Any + Send + Sync)> {
        let host_data_id = self.gc_heap.get().externref_host_data(externref)?;
        self.host_data_table.get_mut(host_data_id)
    }

    /// Allocate a raw object with the given header and layout.
    pub fn alloc_raw(
        &mut self,
        header: VMGcHeader,
        layout: Layout,
    ) -> Result<Result<VMGcRef, u64>> {
        // When gc_zeal is enabled with an allocation counter, decrement it and
        // force a GC cycle when it reaches zero by returning a fake OOM.
        #[cfg(gc_zeal)]
        if let Some(counter) = self.gc_zeal_alloc_counter.take() {
            match NonZeroU32::new(counter.get() - 1) {
                Some(c) => self.gc_zeal_alloc_counter = Some(c),
                None => {
                    log::trace!("gc_zeal: allocation counter reached zero, forcing GC");
                    self.gc_zeal_alloc_counter = self.gc_zeal_alloc_counter_init;
                    return Ok(Err(0));
                }
            }
        }

        self.gc_heap.get_mut().alloc_raw(header, layout)
    }

    /// Allocate an uninitialized struct with the given type index and layout.
    ///
    /// This does NOT check that the index is currently allocated in the types
    /// registry or that the layout matches the index's type. Failure to uphold
    /// those invariants is memory safe, but will lead to general incorrectness
    /// such as panics and wrong results.
    pub fn alloc_uninit_struct(
        &mut self,
        ty: VMSharedTypeIndex,
        layout: &GcStructLayout,
    ) -> Result<Result<VMStructRef, u64>> {
        self.gc_heap
            .get_mut()
            .alloc_uninit_struct_or_exn(ty, layout)
            .map(|r| r.map(|r| r.into_structref_unchecked()))
    }

    /// Deallocate an uninitialized struct.
    pub fn dealloc_uninit_struct(&mut self, structref: VMStructRef) -> Result<()> {
        self.gc_heap
            .get_mut()
            .dealloc_uninit_struct_or_exn(structref.into())
    }

    /// Get the data for the given object reference.
    ///
    /// Panics when the structref and its size is out of the GC heap bounds.
    pub fn gc_object_data(&self, gc_ref: &VMGcRef) -> Result<&VMGcObjectData> {
        self.gc_heap.get().gc_object_data(gc_ref)
    }

    /// Get the data for the given object reference, for mutating it.
    ///
    /// Panics when the structref and its size is out of the GC heap bounds.
    pub fn gc_object_data_mut(&mut self, gc_ref: &VMGcRef) -> Result<&mut VMGcObjectData> {
        self.gc_heap.get_mut().gc_object_data_mut(gc_ref)
    }

    /// Allocate an uninitialized array with the given type index.
    ///
    /// This does NOT check that the index is currently allocated in the types
    /// registry or that the layout matches the index's type. Failure to uphold
    /// those invariants is memory safe, but will lead to general incorrectness
    /// such as panics and wrong results.
    pub fn alloc_uninit_array(
        &mut self,
        ty: VMSharedTypeIndex,
        len: u32,
        layout: &GcArrayLayout,
    ) -> Result<Result<VMArrayRef, u64>> {
        self.gc_heap.get_mut().alloc_uninit_array(ty, len, layout)
    }

    /// Deallocate an uninitialized array.
    pub fn dealloc_uninit_array(&mut self, arrayref: VMArrayRef) -> Result<()> {
        self.gc_heap.get_mut().dealloc_uninit_array(arrayref)
    }

    /// Get the length of the given array.
    pub fn array_len(&self, arrayref: &VMArrayRef) -> Result<u32> {
        self.gc_heap.get().array_len(arrayref)
    }

    /// Allocate an uninitialized exception object with the given type
    /// index.
    ///
    /// This does NOT check that the index is currently allocated in the types
    /// registry or that the layout matches the index's type. Failure to uphold
    /// those invariants is memory safe, but will lead to general incorrectness
    /// such as panics and wrong results.
    pub fn alloc_uninit_exn(
        &mut self,
        ty: VMSharedTypeIndex,
        layout: &GcStructLayout,
    ) -> Result<Result<VMExnRef, u64>> {
        self.gc_heap
            .get_mut()
            .alloc_uninit_struct_or_exn(ty, layout)
            .map(|r| r.map(|r| r.into_exnref_unchecked()))
    }

    /// Deallocate an uninitialized exception object.
    pub fn dealloc_uninit_exn(&mut self, exnref: VMExnRef) -> Result<()> {
        self.gc_heap
            .get_mut()
            .dealloc_uninit_struct_or_exn(exnref.into())
    }

    #[cfg(feature = "gc")]
    pub(crate) fn replace_gc_zeal_alloc_counter(
        &mut self,
        new_value: Option<NonZeroU32>,
    ) -> Option<NonZeroU32> {
        #[cfg(gc_zeal)]
        return core::mem::replace(&mut self.gc_zeal_alloc_counter, new_value);

        #[cfg(not(gc_zeal))]
        {
            let _ = new_value;
            return None;
        }
    }
}

/// How to trace a GC object.
#[derive(Debug)]
pub enum TraceInfo {
    /// How to trace an array.
    Array {
        /// Whether this array type's elements are GC references, and need
        /// tracing.
        #[cfg_attr(
            not(feature = "gc-drc"),
            allow(dead_code, reason = "easier not to cfg on/off")
        )]
        gc_ref_elems: bool,
    },

    /// How to trace a struct.
    Struct {
        /// The offsets of each GC reference field that needs tracing in
        /// instances of this struct type.
        gc_ref_offsets: Box<[u32]>,
    },
}

impl TraceInfo {
    pub(crate) fn new(gc_layout: &GcLayout) -> Result<Self, OutOfMemory> {
        Ok(match gc_layout {
            GcLayout::Array(l) => TraceInfo::Array {
                gc_ref_elems: l.elems_are_gc_refs,
            },
            GcLayout::Struct(l) => TraceInfo::Struct {
                gc_ref_offsets: l
                    .fields
                    .iter()
                    .filter_map(|f| if f.is_gc_ref { Some(f.offset) } else { None })
                    .try_collect::<Box<[_]>, _>()?,
            },
        })
    }
}
