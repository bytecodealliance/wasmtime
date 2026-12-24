//! GC-related methods for stores.

use crate::RootSet;
use crate::bail_bug;
use crate::error::{Context, ensure};
use crate::module::ModuleRegistry;
use crate::store::{
    Asyncness, AutoAssertNoGc, InstanceId, StoreOpaque, StoreResourceLimiter, yield_now,
};
use crate::type_registry::RegisteredType;
use crate::vm::{
    self, Backtrace, Frame, GcRootsList, GcStore, InstanceAllocationRequest, SendSyncPtr,
    StoreGcHostAllocTypes, TraceInfo, VMGcRef,
};
use crate::{
    Engine, ExnRef, GcHeapOutOfMemory, OutOfMemory, Result, Rooted, Store, StoreContextMut, Tag,
    ThrownException, bail,
};
use core::fmt;
use core::mem::ManuallyDrop;
use core::num::NonZeroU32;
use core::ops::{Deref, DerefMut};
use core::ptr::NonNull;
use wasmtime_environ::DefinedTagIndex;
use wasmtime_environ::packed_option::ReservedValue;

#[derive(Default)]
pub(crate) struct StoreGcData {
    gc_roots: RootSet,
    gc_roots_list: GcRootsList,
    // Types for which the embedder has created an allocator for.
    gc_host_alloc_types: StoreGcHostAllocTypes,
    /// Pending exception, if any. This is also a GC root, because it
    /// needs to be rooted somewhere between the time that a pending
    /// exception is set and the time that the handling code takes the
    /// exception object. We use this rooting strategy rather than a
    /// root in an `Err` branch of a `Result` on the host side because
    /// it is less error-prone with respect to rooting behavior. See
    /// `throw()`, `take_pending_exception()`,
    /// `peek_pending_exception()`, `has_pending_exception()`, and
    /// `catch()`.
    ///
    /// Also note that the underlying reference here is a `VMExnRef`, a
    /// refinement of `VMGcRef`, but rooting APIs right now make it difficult to
    /// work with that directly so this is stored as `VMGcRef` instead.
    pending_exception: Option<VMGcRef>,
}

impl<T> Store<T> {
    /// Perform garbage collection.
    ///
    /// Note that it is not required to actively call this function. GC will
    /// automatically happen according to various internal heuristics. This is
    /// provided if fine-grained control over the GC is desired.
    ///
    /// If you are calling this method after an attempted allocation failed, you
    /// may pass in the [`GcHeapOutOfMemory`][crate::GcHeapOutOfMemory] error.
    /// When you do so, this method will attempt to create enough space in the
    /// GC heap for that allocation, so that it will succeed on the next
    /// attempt.
    ///
    /// # Errors
    ///
    /// This method will fail if an [async limiter is
    /// configured](Store::limiter_async) in which case [`Store::gc_async`] must
    /// be used instead.
    pub fn gc(&mut self, why: Option<&crate::GcHeapOutOfMemory<()>>) -> Result<()> {
        StoreContextMut(&mut self.inner).gc(why)
    }

    /// Returns the current capacity of the GC heap in bytes, or 0 if the GC
    /// heap has not been initialized yet.
    pub fn gc_heap_capacity(&self) -> usize {
        self.inner.gc_heap_capacity()
    }

    /// Manually grow the GC heap by at least `bytes` bytes.
    ///
    /// This method will attempt to increase the size of the GC heap used for GC
    /// objects by at least `bytes` bytes. The current capacity of the GC heap
    /// can be determined by looking at [`Store::gc_heap_capacity`].
    ///
    /// This method can be useful, for example, to pre-allocate space in the GC
    /// heap for guests that are known to have GC-heavy workloads. This can help
    /// amortize startup costs in some situations.
    ///
    /// Note that GC heap capacity does not mean that an `(array i8)` of size
    /// equal to the heap's capacity will succeed. Wasmtime's GC implementations
    /// are responsible for how the heap is used and divvy'd up. As a result
    /// the growth here does not have a precise semantic meaning and instead
    /// it's recommended to primarily use this for performance tuning.
    ///
    /// # Errors
    ///
    /// GC heap growth is a resource-consuming operation that can fail for a
    /// number of reasons:
    ///
    /// * The OS might reject growth of the GC heap.
    /// * The GC heap's configuration may not allow it to grow further.
    /// * The store's resource limiter might reject the growth.
    /// * This method was used when the [`Store::gc_heap_grow_async`] method
    ///   must be used instead.
    pub fn gc_heap_grow(&mut self, bytes: u64) -> Result<()> {
        StoreContextMut(&mut self.inner).gc_heap_grow(bytes)
    }

    /// Set an exception as the currently pending exception, and
    /// return an error that propagates the throw.
    ///
    /// This method takes an exception object and stores it in the
    /// `Store` as the currently pending exception. This is a special
    /// rooted slot that holds the exception as long as it is
    /// propagating. This method then returns a `ThrownException`
    /// error, which is a special type that indicates a pending
    /// exception exists. When this type propagates as an error
    /// returned from a Wasm-to-host call, the pending exception is
    /// thrown within the Wasm context, and either caught or
    /// propagated further to the host-to-Wasm call boundary. If an
    /// exception is thrown out of Wasm (or across Wasm from a
    /// hostcall) back to the host-to-Wasm call boundary, *that*
    /// invocation returns a `ThrownException`, and the pending
    /// exception slot is again set. In other words, the
    /// `ThrownException` error type should propagate upward exactly
    /// and only when a pending exception is set.
    ///
    /// To take the pending exception, use [`Self::take_pending_exception`].
    ///
    /// This method is parameterized over `R` for convenience, but
    /// will always return an `Err`.
    ///
    /// If there is already a pending exception in the store then the previous
    /// one will be overwritten.
    ///
    /// # Errors
    ///
    /// This method will return an error if `exception` is unrooted. Otherwise
    /// this method will always return `ThrownException`.
    pub fn throw<R>(&mut self, exception: Rooted<ExnRef>) -> Result<R> {
        self.inner.throw_impl(exception)
    }

    /// Take the currently pending exception, if any, and return it,
    /// removing it from the "pending exception" slot.
    ///
    /// If there is no pending exception, returns `None`.
    ///
    /// Note: the returned exception is a LIFO root (see
    /// [`crate::Rooted`]), rooted in the current handle scope. Take
    /// care to ensure that it is re-rooted or otherwise does not
    /// escape this scope! It is usually best to allow an exception
    /// object to be rooted in the store's "pending exception" slot
    /// until the final consumer has taken it, rather than root it and
    /// pass it up the callstack in some other way.
    ///
    /// This method is useful to implement ad-hoc exception plumbing
    /// in various ways, but for the most idiomatic handling, see
    /// [`StoreContextMut::throw`].
    ///
    /// # Errors
    ///
    /// This function will return an [`OutOfMemory`](crate::OutOfMemory)
    /// error when memory allocation fails, in which case the exception
    /// remains pending. See the `OutOfMemory` type's documentation for
    /// details on Wasmtime's out-of-memory handling.
    pub fn take_pending_exception(&mut self) -> Result<Option<Rooted<ExnRef>>> {
        self.inner.take_pending_exception_rooted()
    }
}

impl<'a, T> StoreContextMut<'a, T> {
    /// Perform garbage collection.
    ///
    /// Same as [`Store::gc`].
    pub fn gc(&mut self, why: Option<&GcHeapOutOfMemory<()>>) -> Result<()> {
        let (mut limiter, store) = self.0.validate_sync_resource_limiter_and_store_opaque()?;
        vm::assert_ready(store.gc(
            limiter.as_mut(),
            None,
            why.map(|e| e.bytes_needed()),
            Asyncness::No,
        ))?;
        Ok(())
    }

    /// Manually grow the GC heap by at least `bytes` bytes.
    ///
    /// For more information, see the documentation of [`Store::gc_heap_grow`].
    pub fn gc_heap_grow(&mut self, bytes: u64) -> Result<()> {
        let (mut limiter, store) = self.0.validate_sync_resource_limiter_and_store_opaque()?;
        vm::assert_ready(store.grow_gc_heap(limiter.as_mut(), bytes, crate::store::Asyncness::No))
    }

    /// Set an exception as the currently pending exception, and
    /// return an error that propagates the throw.
    ///
    /// See [`Store::throw`] for more details.
    #[cfg(feature = "gc")]
    pub fn throw<R>(&mut self, exception: Rooted<ExnRef>) -> Result<R> {
        self.0.inner.throw_impl(exception)
    }

    /// Take the currently pending exception, if any, and return it,
    /// removing it from the "pending exception" slot.
    ///
    /// See [`Store::take_pending_exception`] for more details.
    #[cfg(feature = "gc")]
    pub fn take_pending_exception(&mut self) -> Result<Option<Rooted<ExnRef>>> {
        self.0.inner.take_pending_exception_rooted()
    }
}

#[derive(Debug)]
struct GcHeapGrowthFailed;

impl fmt::Display for GcHeapGrowthFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GC heap growth failed")
    }
}

impl core::error::Error for GcHeapGrowthFailed {}

impl StoreOpaque {
    /// Perform any growth or GC needed to allocate `bytes_needed` bytes.
    ///
    /// Note that even when this function returns it is not guaranteed
    /// that a GC allocation of size `bytes_needed` will succeed. Growing the GC
    /// heap could fail, and then performing a collection could succeed but
    /// might not free up enough space. Therefore, callers should not assume
    /// that a retried allocation will always succeed.
    ///
    /// The `root` argument passed in is considered a root for this GC operation
    /// and its new value is returned as well.
    pub(crate) async fn gc(
        &mut self,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
        root: Option<VMGcRef>,
        bytes_needed: Option<u64>,
        asyncness: Asyncness,
    ) -> Result<Option<VMGcRef>> {
        let mut scope = crate::OpaqueRootScope::new(self);
        scope.trim_gc_liveness_flags(true);
        let store_id = scope.id();
        let root = match root {
            None => None,
            Some(r) => match scope.gc_roots_mut().push_lifo_root(store_id, r) {
                Ok(index) => Some(index),
                Err((r, oom)) => {
                    if let Some(gc_store) = scope.optional_gc_store_mut() {
                        gc_store.drop_gc_ref(r);
                    }
                    return Err(oom.into());
                }
            },
        };

        scope
            .collect_and_maybe_grow_gc_heap(limiter, bytes_needed, asyncness)
            .await?;

        Ok(root.map(|r| {
            let r = r
                .get_gc_ref(&scope)
                .expect("still in scope")
                .unchecked_copy();
            scope.clone_gc_ref(&r)
        }))
    }

    // This lives on the Store because it must simultaneously borrow
    // `gc_store` and `gc_roots`, and is invoked from other modules to
    // which we do not want to expose the raw fields for piecewise
    // borrows.
    pub(crate) fn trim_gc_liveness_flags(&mut self, eager: bool) {
        if let Some(gc_store) = self.gc_store.as_mut() {
            self.gc_data.gc_roots.trim_liveness_flags(gc_store, eager);
        }
    }

    /// Helper invoked as part of `gc`, whose purpose is to GC and
    /// maybe grow for a pending allocation of a given size.
    async fn collect_and_maybe_grow_gc_heap(
        &mut self,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
        bytes_needed: Option<u64>,
        asyncness: Asyncness,
    ) -> Result<()> {
        log::trace!("collect_and_maybe_grow_gc_heap(bytes_needed = {bytes_needed:#x?})");
        // Ignore a failed collection because of activations on other threads.
        // This just means we might try growing when it isn't needed.
        let _: Result<(), vm::ActivationsOnOtherThread> = self.do_gc(asyncness).await?;
        let (allocatable_bytes, last_gc_heap_usage) = self.gc_store.as_ref().map_or((0, 0), |gc| {
            (
                gc.gc_heap_allocatable_bytes(),
                gc.last_post_gc_allocated_bytes.unwrap_or(0),
            )
        });
        if let Some(n) = bytes_needed
            && n > u64::try_from(allocatable_bytes)?
                .saturating_sub(u64::try_from(last_gc_heap_usage).unwrap())
        {
            if let Err(e) = self.grow_gc_heap(limiter, n, asyncness).await {
                if e.is::<GcHeapGrowthFailed>() {
                    log::trace!("ignoring GC heap growth failure: {e}");
                } else {
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Attempt to grow the GC heap by `bytes_needed` bytes.
    ///
    /// Returns an error if growing the GC heap fails.
    pub(crate) async fn grow_gc_heap(
        &mut self,
        mut limiter: Option<&mut StoreResourceLimiter<'_>>,
        bytes_needed: u64,
        asyncness: Asyncness,
    ) -> Result<()> {
        log::trace!("Attempting to grow the GC heap by at least {bytes_needed:#x} bytes");

        if bytes_needed == 0 {
            return Ok(());
        }

        // If the GC heap needs a collection before growth (e.g. the copying
        // collector's active space is the second half), do a GC first.
        if self
            .gc_store
            .as_ref()
            .map_or(false, |gc| gc.gc_heap.get().needs_gc_before_next_growth())
        {
            if let Err(vm::ActivationsOnOtherThread) = self.do_gc(asyncness).await? {
                // We can't do the collection, so the heap can't be grown yet.
                return Err(GcHeapGrowthFailed.into());
            }
            debug_assert!(
                !self
                    .gc_store
                    .as_ref()
                    .map_or(false, |gc| gc.gc_heap.get().needs_gc_before_next_growth()),
                "needs_gc_before_next_growth should return false after a GC"
            );
        }

        // Make sure the GC heap is actually allocated to get grown.
        self.ensure_gc_store(limiter.as_deref_mut()).await?;

        let page_size = self.engine().tunables().gc_heap_memory_type().page_size();

        // Take the GC heap's underlying memory out of the GC heap, attempt to
        // grow it, then replace it.
        let mut heap = TakenGcHeap::new(self);

        let current_size_in_bytes = u64::try_from(heap.memory.byte_size())?;
        let current_size_in_pages = current_size_in_bytes / page_size;

        // Aim to double the heap size, amortizing the cost of growth.
        let doubled_size_in_pages = current_size_in_pages.saturating_mul(2);
        assert!(doubled_size_in_pages >= current_size_in_pages);
        let delta_pages_for_doubling = doubled_size_in_pages - current_size_in_pages;

        // When doubling our size, saturate at the maximum memory size in pages.
        //
        // TODO: we should consult the instance allocator for its configured
        // maximum memory size, if any, rather than assuming the index
        // type's maximum size.
        let max_size_in_bytes = 1 << 32;
        let max_size_in_pages = max_size_in_bytes / page_size;
        let delta_to_max_size_in_pages = max_size_in_pages - current_size_in_pages;
        let delta_pages_for_alloc = delta_pages_for_doubling.min(delta_to_max_size_in_pages);

        // But always make sure we are attempting to grow at least as many pages
        // as needed by the requested allocation. This must happen *after* the
        // max-size saturation, so that if we are at the max already, we do not
        // succeed in growing by zero delta pages, and then return successfully
        // to our caller, who would be assuming that there is now capacity for
        // their allocation.
        let pages_needed = bytes_needed.div_ceil(page_size);
        assert!(pages_needed > 0);
        let delta_pages_for_alloc = delta_pages_for_alloc.max(pages_needed);
        assert!(delta_pages_for_alloc > 0);

        // Safety: we pair growing the GC heap with updating its associated
        // `VMMemoryDefinition` in the `VMStoreContext` immediately
        // afterwards.
        unsafe {
            heap.memory
                .grow(delta_pages_for_alloc, limiter)
                .await
                .context(GcHeapGrowthFailed)?
                .ok_or(GcHeapGrowthFailed)?;
        }
        *heap.store.vm_store_context.gc_heap.get_mut() = heap.memory.vmmemory();

        let new_size_in_bytes = u64::try_from(heap.memory.byte_size())?;
        assert!(new_size_in_bytes > current_size_in_bytes);
        heap.delta_bytes_grown = new_size_in_bytes - current_size_in_bytes;
        let delta_bytes_for_alloc = delta_pages_for_alloc.checked_mul(page_size).unwrap();
        assert!(
            heap.delta_bytes_grown >= delta_bytes_for_alloc,
            "{} should be greater than or equal to {delta_bytes_for_alloc}",
            heap.delta_bytes_grown,
        );
        log::trace!(
            "  -> grew GC heap by {:#x} bytes: new size is {new_size_in_bytes:#x} bytes",
            heap.delta_bytes_grown
        );
        return Ok(());

        struct TakenGcHeap<'a> {
            store: &'a mut StoreOpaque,
            memory: ManuallyDrop<vm::Memory>,
            delta_bytes_grown: u64,
        }

        impl<'a> TakenGcHeap<'a> {
            fn new(store: &'a mut StoreOpaque) -> TakenGcHeap<'a> {
                TakenGcHeap {
                    memory: ManuallyDrop::new(
                        store.unwrap_gc_store_mut().gc_heap.get_mut().take_memory(),
                    ),
                    store,
                    delta_bytes_grown: 0,
                }
            }
        }

        impl Drop for TakenGcHeap<'_> {
            fn drop(&mut self) {
                // SAFETY: this `Drop` guard ensures that this has exclusive
                // ownership of fields and is thus safe to take `self.memory`.
                // Additionally for `replace_memory` the memory was previously
                // taken when this was created so it should be safe to place
                // back inside the GC heap.
                unsafe {
                    self.store
                        .unwrap_gc_store_mut()
                        .gc_heap
                        .get_mut()
                        .replace_memory(
                            ManuallyDrop::take(&mut self.memory),
                            self.delta_bytes_grown,
                        );
                }
            }
        }
    }

    fn replace_gc_zeal_alloc_counter(
        &mut self,
        new_value: Option<NonZeroU32>,
    ) -> Option<NonZeroU32> {
        if let Some(gc_store) = &mut self.gc_store {
            gc_store.replace_gc_zeal_alloc_counter(new_value)
        } else {
            None
        }
    }

    /// Attempt an allocation, if it fails due to GC OOM, apply the
    /// grow-or-collect heuristic and retry.
    ///
    /// See [`GcAlloc`] for more information.
    pub(crate) async fn retry_after_gc_async<T, U>(
        &mut self,
        mut limiter: Option<&mut StoreResourceLimiter<'_>>,
        value: T,
        asyncness: Asyncness,
        alloc_func: impl Fn(&mut Self, T) -> Result<U>,
    ) -> Result<U>
    where
        T: Send + Sync + 'static,
    {
        let mut alloc = GcAlloc::new(value, alloc_func);
        loop {
            if let Some(x) = alloc.try_alloc(self)? {
                return Ok(x);
            }
            alloc
                .make_room(self, limiter.as_deref_mut(), asyncness)
                .await?;
        }
    }

    /// Set a pending exception.
    ///
    /// The `exnref` is cloned internally and held on this store to be fetched
    /// later by an unwind. This method does *not* set up an unwind request on
    /// the TLS call state; that must be done separately.
    ///
    /// GC barriers are not required by the caller of this function.
    pub(crate) fn set_pending_exception(&mut self, exnref: &VMGcRef) -> crate::Error {
        debug_assert!(exnref.is_exnref(&**self.unwrap_gc_store_mut().gc_heap.get()));
        let gc_store = self.gc_store.as_mut().unwrap();
        match gc_store.write_gc_ref(&mut self.gc_data.pending_exception, Some(exnref)) {
            Ok(()) => ThrownException.into(),
            Err(e) => e,
        }
    }

    /// Takes the pending exception from this store, if any, and exposes it to
    /// WebAssembly, returning the raw representation.
    pub(crate) fn expose_pending_exception_to_wasm(&mut self) -> Option<NonZeroU32> {
        let exnref = self.gc_data.pending_exception.take()?;
        let gc_store = self.unwrap_gc_store_mut();
        debug_assert!(exnref.is_exnref(&**gc_store.gc_heap.get()));
        Some(gc_store.expose_gc_ref_to_wasm(exnref).unwrap())
    }

    /// Takes the pending exception of the store, yielding ownership of its
    /// reference to the `Rooted` that's returned.
    ///
    /// On allocation failure, the exception remains pending.
    fn take_pending_exception_rooted(&mut self) -> Result<Option<Rooted<ExnRef>>> {
        if self.gc_data.pending_exception.is_none() {
            return Ok(None);
        }
        // Reserve space for the new root before taking the exception, so that
        // rooting it can't fail after we've taken it.
        self.gc_data.gc_roots.reserve_lifo_roots(1)?;
        let vmexnref = self.gc_data.pending_exception.take().unwrap();
        debug_assert!(vmexnref.is_exnref(&**self.unwrap_gc_store().gc_heap.get()));
        let mut nogc = AutoAssertNoGc::new(self);
        Ok(Some(Rooted::new(&mut nogc, vmexnref)?))
    }

    /// Drops the pending exception, if any.
    #[cfg(feature = "rr")]
    pub(crate) fn clear_pending_exception(&mut self) {
        if let Some(exn) = self.gc_data.pending_exception.take() {
            self.unwrap_gc_store_mut().drop_gc_ref(exn);
        }
    }

    /// Returns the (instance,tag) pair that the pending exception in this
    /// store, if any, references.
    pub(crate) fn pending_exception_tag_and_instance(
        &mut self,
    ) -> Option<(InstanceId, DefinedTagIndex)> {
        let pending_exnref = self.gc_data.pending_exception.as_ref()?.unchecked_copy();
        debug_assert!(pending_exnref.is_exnref(&**self.unwrap_gc_store_mut().gc_heap.get()));
        let store = AutoAssertNoGc::new(self);

        // Note that if the GC heap is corrupt this will return an error, and in
        // such as situation we return `None` here pretending that there's no
        // pending exception. This defers the GC heap corruption to get detected
        // later. This method is primarily called right now to determine if
        // there's a handler for an exception, and by returning `None` here this
        // turns into just any old embedder error.
        let (instance, index) = pending_exnref.into_exnref_unchecked().tag(&store).ok()?;

        // Validate the heap-derived indices: handler lookup only compares them
        // against live tags, so an unvalidated pair can match the wrong
        // handler, which then decodes the payload at the wrong types.
        Some(Tag::from_raw_indices(&store, instance, index)?.to_raw_indices())
    }

    /// Get an owned rooted reference to the pending exception,
    /// without taking it off the store.
    #[cfg(feature = "debug")]
    pub(crate) fn pending_exception_owned_rooted(
        &mut self,
    ) -> Result<Option<crate::OwnedRooted<ExnRef>>, crate::OutOfMemory> {
        let pending = match &self.gc_data.pending_exception {
            Some(r) => r,
            None => return Ok(None),
        };
        let cloned = self.gc_store.as_mut().unwrap().clone_gc_ref(pending);
        let mut nogc = AutoAssertNoGc::new(self);
        Ok(Some(crate::OwnedRooted::new(&mut nogc, cloned)?))
    }

    /// Stores `exception` within the store to later get thrown.
    ///
    /// Delegates to `self.set_pending_exception` after accessing the internal
    /// exception pointer.
    fn throw_impl<R>(&mut self, exception: Rooted<ExnRef>) -> Result<R> {
        let exception = exception.try_gc_ref(self)?.unchecked_copy();
        Err(self.set_pending_exception(&exception))
    }

    /// Helper method to require that a `GcStore` was previously allocated for
    /// this store, failing if it has not yet been allocated.
    ///
    /// Note that this should only be used in a context where allocation of a
    /// `GcStore` is sure to have already happened prior, otherwise this may
    /// return a confusing error to embedders which is a bug in Wasmtime.
    ///
    /// Some situations where it's safe to call this method:
    ///
    /// * There's already a non-null and non-i31 `VMGcRef` in scope. By existing
    ///   this shows proof that the `GcStore` was previously allocated.
    /// * During instantiation and instance's `needs_gc_heap` flag will be
    ///   handled and instantiation will automatically create a GC store.
    #[inline]
    pub(crate) fn require_gc_store(&self) -> Result<&GcStore> {
        match &self.gc_store {
            Some(gc_store) => Ok(gc_store),
            None => bail!("GC heap not initialized yet"),
        }
    }

    /// Same as [`Self::require_gc_store`], but mutable.
    #[inline]
    pub(crate) fn require_gc_store_mut(&mut self) -> Result<&mut GcStore> {
        match &mut self.gc_store {
            Some(gc_store) => Ok(gc_store),
            None => bail!("GC heap not initialized yet"),
        }
    }

    /// Returns the current capacity of the GC heap in bytes, or 0 if the GC
    /// heap has not been initialized yet.
    pub(crate) fn gc_heap_capacity(&self) -> usize {
        match self.gc_store.as_ref() {
            Some(gc_store) => gc_store.gc_heap_capacity(),
            None => 0,
        }
    }

    /// Performs a garbage collection.
    ///
    /// Returns `Ok(Err(ActivationsOnOtherThread))` if the collection was
    /// skipped because some of this store's Wasm frames are on another thread's
    /// stack.
    async fn do_gc(
        &mut self,
        asyncness: Asyncness,
    ) -> Result<Result<(), vm::ActivationsOnOtherThread>> {
        // If the GC heap hasn't been initialized, there is nothing to collect.
        if self.gc_store.is_none() {
            return Ok(Ok(()));
        }

        if log::log_enabled!(log::Level::Trace) {
            let gc_store = self.gc_store.as_ref().unwrap();
            let capacity = gc_store.gc_heap_capacity();
            let live_set_size = gc_store.last_post_gc_allocated_bytes.unwrap_or(0);
            let utilization = live_set_size as f64 / capacity as f64 * 100.0;
            log::trace!(
                "============ Begin GC ===========\n\
                 \t          GC heap capacity = {capacity:#010x} bytes\n\
                 \tlast post-GC live-set size = {live_set_size:#010x} bytes\n\
                 \t       GC heap utilization = {utilization:.02}%",
            );
        }

        // Take the GC roots out of `self` so we can borrow it mutably but still
        // call mutable methods on `self`.
        let mut roots = core::mem::take(&mut self.gc_data.gc_roots_list);

        let result = async {
            if let Err(vm::ActivationsOnOtherThread) =
                self.trace_roots(&mut roots, asyncness).await?
            {
                // Can't collect now. The roots are reset below for a later GC
                // which will hopefully be run on the original thread and
                // succeed.
                log::trace!("============ Skipping GC: Wasm stack roots incomplete ===========");
                return Ok(Err(vm::ActivationsOnOtherThread));
            }
            self.gc_store
                .as_mut()
                .unwrap()
                .gc(
                    asyncness,
                    unsafe { roots.iter() },
                    &self.modules,
                    &self.gc_data.gc_host_alloc_types,
                    // TODO: Once `Config` has an optional `AsyncFn` field for
                    // yielding to the current async runtime
                    // (e.g. `tokio::task::yield_now`), use that if set;
                    // otherwise fall back to the runtime-agnostic code.
                    yield_now,
                )
                .await?;
            Ok::<_, crate::Error>(Ok(()))
        }
        .await;

        // Restore the GC roots for the next GC.
        roots.clear();
        self.gc_data.gc_roots_list = roots;
        if let Err(e) = result? {
            return Ok(Err(e));
        }

        if log::log_enabled!(log::Level::Trace) {
            let gc_store = self.gc_store.as_ref().unwrap();
            let capacity = gc_store.gc_heap_capacity();
            let live_set_size = gc_store.last_post_gc_allocated_bytes.unwrap_or(0);
            let utilization = live_set_size as f64 / capacity as f64 * 100.0;
            log::trace!(
                "============ End GC ===========\n\
                 \t     GC heap capacity = {capacity:#010x} bytes\n\
                 \tpost-GC live-set size = {live_set_size:#010x} bytes\n\
                 \t  GC heap utilization = {utilization:.02}%",
            );
        }
        Ok(Ok(()))
    }

    async fn trace_roots(
        &mut self,
        gc_roots_list: &mut GcRootsList,
        asyncness: Asyncness,
    ) -> Result<Result<(), vm::ActivationsOnOtherThread>, OutOfMemory> {
        log::trace!("Begin trace GC roots");

        // We shouldn't have any leftover, stale GC roots.
        assert!(gc_roots_list.is_empty());

        if let Err(e) = self.trace_wasm_stack_roots(gc_roots_list)? {
            return Ok(Err(e));
        }
        if asyncness != Asyncness::No {
            self.yield_now().await;
        }

        #[cfg(feature = "stack-switching")]
        {
            self.trace_wasm_continuation_roots(gc_roots_list)?;
            if asyncness != Asyncness::No {
                self.yield_now().await;
            }
        }

        self.trace_vmctx_roots(gc_roots_list)?;
        if asyncness != Asyncness::No {
            self.yield_now().await;
        }

        self.trace_instance_roots(gc_roots_list)?;
        if asyncness != Asyncness::No {
            self.yield_now().await;
        }

        self.trace_user_roots(gc_roots_list)?;
        if asyncness != Asyncness::No {
            self.yield_now().await;
        }

        self.trace_pending_exception_roots(gc_roots_list)?;

        log::trace!("End trace GC roots");
        Ok(Ok(()))
    }

    pub(crate) fn trace_wasm_stack_frame(
        modules: &ModuleRegistry,
        gc_roots_list: &mut GcRootsList,
        frame: Frame,
    ) -> Result<(), OutOfMemory> {
        let pc = frame.pc();
        debug_assert!(pc != 0, "we should always get a valid PC for Wasm frames");

        let fp = frame.fp() as *mut usize;
        debug_assert!(
            !fp.is_null(),
            "we should always get a valid frame pointer for Wasm frames"
        );

        // Note that this frame may be running out of the engine's copy of
        // code, rather than the store's, if it's a store-invariant function
        // such as a trampoline; see `code_memory_by_pc`.
        let (code, offset) = modules
            .code_memory_by_pc(pc)
            .expect("should have code for Wasm frame");
        let offset = u32::try_from(offset).unwrap();

        let stack_map = wasmtime_environ::StackMap::lookup(offset, code.stack_map_data());

        if let Some(stack_map) = stack_map {
            log::trace!(
                "We have a stack map that maps {} bytes in this Wasm frame",
                stack_map.frame_size()
            );

            let sp = unsafe { stack_map.sp(fp) };
            for stack_slot in unsafe { stack_map.live_gc_refs(sp) } {
                unsafe {
                    Self::trace_wasm_stack_slot(gc_roots_list, stack_slot)?;
                }
            }
        }

        #[cfg(feature = "debug")]
        if let Some(frame_table) = code.frame_table() {
            for stack_slot in crate::debug::gc_refs_in_frame(frame_table, offset, fp) {
                unsafe {
                    Self::trace_wasm_stack_slot(gc_roots_list, stack_slot)?;
                }
            }
        }

        Ok(())
    }

    unsafe fn trace_wasm_stack_slot(
        gc_roots_list: &mut GcRootsList,
        stack_slot: *mut u32,
    ) -> Result<(), OutOfMemory> {
        let raw: u32 = unsafe { core::ptr::read(stack_slot) };
        log::trace!("Stack slot @ {stack_slot:p} = {raw:#x}");

        let gc_ref = vm::VMGcRef::from_raw_u32(raw);
        if gc_ref.is_some() {
            unsafe {
                gc_roots_list
                    .add_wasm_stack_root(SendSyncPtr::new(NonNull::new(stack_slot).unwrap()))?;
            }
        }
        Ok(())
    }

    fn trace_wasm_stack_roots(
        &mut self,
        gc_roots_list: &mut GcRootsList,
    ) -> Result<Result<(), vm::ActivationsOnOtherThread>, OutOfMemory> {
        log::trace!("Begin trace GC roots :: Wasm stack");

        let mut result = Ok(());
        let trace = Backtrace::trace(self, |frame| {
            match Self::trace_wasm_stack_frame(self.modules(), gc_roots_list, frame) {
                Ok(()) => core::ops::ControlFlow::Continue(()),
                Err(oom) => {
                    result = Err(oom);
                    core::ops::ControlFlow::Break(())
                }
            }
        });
        result?;
        if let Err(e) = trace {
            return Ok(Err(e));
        }

        #[cfg(feature = "component-model-async")]
        if self.concurrency_support() {
            let unwind = self.unwinder();
            let StoreOpaque {
                modules,
                store_data,
                ..
            } = self;
            store_data
                .components
                .task_state_mut()
                .concurrent_state_mut()
                .trace_fiber_roots(modules, unwind, gc_roots_list)?;
        }

        self.rr_trace_parked_roots(gc_roots_list)?;

        log::trace!("End trace GC roots :: Wasm stack");
        Ok(Ok(()))
    }

    #[cfg(feature = "stack-switching")]
    fn trace_wasm_continuation_roots(
        &mut self,
        gc_roots_list: &mut GcRootsList,
    ) -> Result<(), OutOfMemory> {
        use crate::vm::{VMPayloads, VMStackState, ValRaw};

        unsafe fn trace_payload_roots(
            gc_roots_list: &mut GcRootsList,
            payloads: &VMPayloads,
        ) -> Result<(), OutOfMemory> {
            let gc_ref_data = payloads.gc_ref_data;
            let payloads = &payloads.buffer;
            assert!(payloads.length <= payloads.capacity);
            let Some(gc_ref_data) = gc_ref_data else {
                return Ok(());
            };
            let gc_ref_data = gc_ref_data.as_ptr();
            let data = payloads
                .data
                .expect("payload GC metadata requires an allocated payload buffer")
                .as_ptr();

            for index in 0..usize::try_from(payloads.length).unwrap() {
                let marker = unsafe { gc_ref_data.add(index).read() };
                if marker == wasmtime_environ::CONTINUATION_PAYLOAD_GC_REF {
                    let slot = unsafe { data.cast::<ValRaw>().add(index).cast::<u32>() };
                    unsafe {
                        StoreOpaque::trace_wasm_stack_slot(gc_roots_list, slot)?;
                    }
                }
            }
            Ok(())
        }

        log::trace!("Begin trace GC roots :: continuations");

        for continuation in &self.continuations {
            let state = continuation.common_stack_information.state;

            match state {
                VMStackState::Suspended => {
                    unsafe {
                        trace_payload_roots(gc_roots_list, &continuation.values)?;
                    }
                    let mut result = Ok(());
                    Backtrace::trace_suspended_continuation(self, continuation.deref(), |frame| {
                        match Self::trace_wasm_stack_frame(self.modules(), gc_roots_list, frame) {
                            Ok(()) => core::ops::ControlFlow::Continue(()),
                            Err(oom) => {
                                result = Err(oom);
                                core::ops::ControlFlow::Break(())
                            }
                        }
                    });
                    result?;
                }
                VMStackState::Running => {
                    // Handled by `trace_wasm_stack_roots`.
                }
                VMStackState::Parent => {
                    // We don't know whether our child is suspended or running, but in
                    // either case things should be handled correctly when traversing
                    // further along in the chain, nothing required at this point.
                }
                VMStackState::Fresh => unsafe {
                    trace_payload_roots(gc_roots_list, &continuation.args)?;
                },
                VMStackState::Returned | VMStackState::Trapped => {
                    // Terminal continuations have no live GC values.
                }
            }
        }

        log::trace!("End trace GC roots :: continuations");
        Ok(())
    }

    fn trace_vmctx_roots(&mut self, gc_roots_list: &mut GcRootsList) -> Result<(), OutOfMemory> {
        log::trace!("Begin trace GC roots :: vmctx");
        self.try_for_each_global(|store, global| global.trace_root(store, gc_roots_list))?;
        self.try_for_each_table(|store, table| table.trace_roots(store, gc_roots_list))?;
        log::trace!("End trace GC roots :: vmctx");
        Ok(())
    }

    fn trace_instance_roots(&mut self, gc_roots_list: &mut GcRootsList) -> Result<(), OutOfMemory> {
        log::trace!("Begin trace GC roots :: instance");
        for (_id, instance) in &mut self.instances {
            // SAFETY: the instance's GC roots will remain valid for the
            // duration of this GC cycle.
            unsafe {
                instance
                    .handle
                    .get_mut()
                    .trace_element_segment_roots(gc_roots_list)?;
            }
        }
        log::trace!("End trace GC roots :: instance");
        Ok(())
    }

    fn trace_user_roots(&mut self, gc_roots_list: &mut GcRootsList) -> Result<(), OutOfMemory> {
        log::trace!("Begin trace GC roots :: user");
        self.gc_data.gc_roots.trace_roots(gc_roots_list)?;
        log::trace!("End trace GC roots :: user");
        Ok(())
    }

    fn trace_pending_exception_roots(
        &mut self,
        gc_roots_list: &mut GcRootsList,
    ) -> Result<(), OutOfMemory> {
        log::trace!("Begin trace GC roots :: pending exception");
        if let Some(pending_exception) = self.gc_data.pending_exception.as_mut() {
            unsafe {
                gc_roots_list.add_vmgcref_root(pending_exception.into(), "Pending exception")?;
            }
        }
        log::trace!("End trace GC roots :: pending exception");
        Ok(())
    }

    /// Insert a host-allocated GC type into this store.
    ///
    /// This makes it suitable for the embedder to allocate instances of this
    /// type in this store, and we don't have to worry about the type being
    /// reclaimed (since it is possible that none of the Wasm modules in this
    /// store are holding it alive).
    ///
    /// # Panics
    ///
    /// Panics if `ty` was not registered with this store's engine. The types
    /// here are keyed by their `VMSharedTypeIndex`, which only means anything
    /// within the engine that assigned it.
    pub(crate) fn insert_gc_host_alloc_type(
        &mut self,
        ty: RegisteredType,
    ) -> Result<(), crate::OutOfMemory> {
        assert!(
            Engine::same(self.engine(), ty.engine()),
            "type used with wrong engine"
        );
        if self.gc_data.gc_host_alloc_types.contains_key(&ty.index()) {
            return Ok(());
        }
        let trace_info = ty.layout().map(TraceInfo::new).transpose()?;
        self.gc_data
            .gc_host_alloc_types
            .insert(ty.index(), (ty, trace_info))?;
        Ok(())
    }

    /// Performs a lazy allocation of the `GcStore` within this store, returning
    /// the previous allocation if it's already present.
    ///
    /// This method will, if necessary, allocate a new `GcStore` -- linear
    /// memory and all. This is a blocking operation due to
    /// `ResourceLimiterAsync` which means that this should only be executed
    /// in a fiber context at this time.
    #[inline]
    pub(crate) async fn ensure_gc_store(
        &mut self,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<&mut GcStore> {
        if self.gc_store.is_some() {
            return Ok(self.gc_store.as_mut().unwrap());
        }
        self.allocate_gc_store(limiter).await
    }

    #[inline(never)]
    async fn allocate_gc_store(
        &mut self,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<&mut GcStore> {
        log::trace!("allocating GC heap for store {:?}", self.id());

        assert!(self.gc_store.is_none());
        assert_eq!(
            self.vm_store_context.gc_heap.get_mut().base.as_non_null(),
            NonNull::dangling(),
        );
        assert_eq!(self.vm_store_context.gc_heap.get_mut().current_length(), 0);

        let engine = self.engine();
        let mem_ty = engine.tunables().gc_heap_memory_type();
        ensure!(
            engine.features().gc_types(),
            "cannot allocate a GC store when GC is disabled at configuration time"
        );
        let gc_runtime = engine
            .gc_runtime()
            .context("no GC runtime: GC disabled at compile time or configuration time")?;

        // First, allocate the memory that will be our GC heap's storage.
        let mut request = InstanceAllocationRequest {
            id: InstanceId::reserved_value(),
            runtime_info: engine.empty_module_runtime_info(),
            imports: vm::Imports::default(),
            store: self,
            limiter,
        };

        let (mem_alloc_index, mem) = engine
            .allocator()
            .allocate_memory(
                &mut request,
                &mem_ty,
                None,
                wasmtime_environ::MemoryKind::GcHeap,
            )
            .await?;

        // Then, allocate the actual GC heap, passing in that memory
        // storage.
        let (index, mut heap) =
            match engine
                .allocator()
                .allocate_gc_heap(engine, &**gc_runtime, mem_alloc_index)
            {
                Ok(pair) => pair,
                Err(e) => unsafe {
                    engine
                        .allocator()
                        .deallocate_memory(None, mem_alloc_index, mem);
                    return Err(e);
                },
            };
        let shadow = mem.shadow().map(|s| s.vmmemory_ptr().into());
        heap.attach(mem);

        let gc_store = GcStore::new(
            self.id(),
            index,
            heap,
            engine.tunables().gc_zeal_alloc_counter,
        );
        *self.vm_store_context.gc_heap.get_mut() = gc_store.vmmemory_definition();
        // The shadow's definition does not move, even as the memory grows.
        self.vm_store_context.gc_heap_shadow = shadow;
        Ok(self.gc_store.insert(gc_store))
    }

    /// The pending exception, without taking it.
    #[cfg(feature = "rr")]
    pub(crate) fn peek_pending_exception(&self) -> Option<crate::Unrooted<ExnRef>> {
        let exn = self.gc_data.pending_exception.as_ref()?;
        Some(crate::Unrooted::new(self, exn))
    }

    /// Tests whether there is a pending exception.
    pub fn has_pending_exception(&self) -> bool {
        self.gc_data.pending_exception.is_some()
    }

    #[inline]
    pub(crate) fn gc_roots(&self) -> &RootSet {
        &self.gc_data.gc_roots
    }

    #[inline]
    pub(crate) fn gc_roots_mut(&mut self) -> &mut RootSet {
        &mut self.gc_data.gc_roots
    }

    /// Reserve capacity for `additional` more LIFO GC roots.
    pub(crate) fn reserve_gc_lifo_roots(
        &mut self,
        additional: usize,
    ) -> Result<(), crate::OutOfMemory> {
        self.gc_data.gc_roots.reserve_lifo_roots(additional)
    }

    #[inline]
    pub(crate) fn enter_gc_lifo_scope(&self) -> usize {
        self.gc_data.gc_roots.enter_lifo_scope()
    }

    #[inline]
    pub(crate) fn exit_gc_lifo_scope(&mut self, scope: usize) {
        self.gc_data
            .gc_roots
            .exit_lifo_scope(self.gc_store.as_mut(), scope);
    }
}

/// RAII type to temporarily disable the GC zeal allocation counter.
struct WithoutGcZealAllocCounter<'a> {
    store: &'a mut StoreOpaque,
    counter: Option<NonZeroU32>,
}

impl Deref for WithoutGcZealAllocCounter<'_> {
    type Target = StoreOpaque;

    fn deref(&self) -> &Self::Target {
        &self.store
    }
}

impl DerefMut for WithoutGcZealAllocCounter<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.store
    }
}

impl Drop for WithoutGcZealAllocCounter<'_> {
    fn drop(&mut self) {
        self.store.replace_gc_zeal_alloc_counter(self.counter);
    }
}

impl<'a> WithoutGcZealAllocCounter<'a> {
    pub fn new(store: &'a mut StoreOpaque) -> Self {
        let counter = store.replace_gc_zeal_alloc_counter(None);
        WithoutGcZealAllocCounter { store, counter }
    }
}

/// State machine for a GC allocation which applies various heuristics around
/// collection and growing the heap on failure.
///
/// This structure is intended to be a low-level source of truth of how to
/// manage GC allocations on the heap from both the host and core wasm. This is
/// called from manual host-side allocations as well as the `gc_alloc_raw`
/// libcall for example.
///
/// The `F` type parameter is the actual allocation closure itself which
/// receives both the store and `T`, and `T` is arbitrary user-provided state as
/// needed. The `F` closure should fail with `GcHeapOutOfMemory<T>` if the
/// allocation did not fail in a fatal manner.
///
/// The general structure of this type is to, in a loop, call `try_alloc` and on
/// failure call `make_room`. Any error returned from these functions is fatal
/// so `?` can be used to propagate errors.
pub(crate) struct GcAlloc<T, F> {
    value: Option<T>,
    alloc: F,
    bytes_needed: u64,
    step: GcAllocStep,
}

/// Possible states in a [`GcAlloc`].
///
/// Note that the state machine here is intertwined with the expected protocol
/// of `GcAlloc` itself which is a loop around `try_alloc` then `make_room` on
/// failure. Consequently invocation of `make_room` implies an allocation
/// failure, and success from `try_alloc` terminates the state machine
/// because the `GcAlloc` is going to be thrown away. On allocation success
/// the internal state isn't updated to say so, it's just assumed callers won't
/// keep going.
#[derive(Clone, Copy)]
enum GcAllocStep {
    /// Initial state: no allocation attempt has failed yet.
    ///
    /// On `try_alloc` failure, transitions to `Failed`.
    ///
    /// When following protocol `make_room` will never see this state, but for
    /// completeness it works the same as `Failed` when `make_room` is called.
    Initial,

    /// An allocation attempt failed.
    ///
    /// On `try_alloc` failure, nothing state change.
    ///
    /// On `make_room` the heap has not been collected or grown yet, so a
    /// heuristic is applied and the state transitions to either `Collected` or
    /// `Done`. If the GC zeal allocation counter injected the failure, the
    /// heap is collected instead and the state transitions to `Collected`.
    Failed,

    /// The GC heap has been collected.
    ///
    /// On `try_alloc` failure, nothing state change.
    ///
    /// On `make_room` this represents that the GC heap has already been
    /// collected, so a growth is attempted and if so transitions to the `Done`
    /// state.
    Collected,

    /// All steps to make room have been taken.
    ///
    /// On `try_alloc` failure, nothing state change.
    ///
    /// On `make_room` this represents that the GC heap has both been collected
    /// and a growth was attempted, so there's no further possibility of
    /// progress and a fatal error is unconditionally returned.
    Done,
}

impl<T, U, F> GcAlloc<T, F>
where
    T: Send + Sync + 'static,
    F: Fn(&mut StoreOpaque, T) -> Result<U>,
{
    /// Creates the state machine for allocating with `alloc`.
    pub(crate) fn new(value: T, alloc: F) -> Self {
        GcAlloc {
            value: Some(value),
            alloc,
            bytes_needed: 0,
            step: GcAllocStep::Initial,
        }
    }

    /// Attempts the allocation, returning `None` if room must be made for it
    /// with `make_room` first.
    pub(crate) fn try_alloc(&mut self, store: &mut StoreOpaque) -> Result<Option<U>> {
        if store.gc_store.is_none() {
            return Ok(None);
        }
        let Some(value) = self.value.take() else {
            bail_bug!("GC allocation retried after it finished");
        };

        // Don't let the GC zeal allocation counter force retries to fail.
        let result = match self.step {
            GcAllocStep::Initial => (self.alloc)(store, value),
            _ => (self.alloc)(&mut WithoutGcZealAllocCounter::new(store), value),
        };

        match result {
            Ok(x) => Ok(Some(x)),
            Err(e) => match e.downcast::<GcHeapOutOfMemory<T>>() {
                Ok(oom) => {
                    log::trace!("Got GC heap OOM: {oom}");
                    let (value, oom) = oom.take_inner();
                    self.value = Some(value);
                    self.bytes_needed = oom.bytes_needed();
                    if let GcAllocStep::Initial = self.step {
                        self.step = GcAllocStep::Failed;
                    }
                    Ok(None)
                }
                Err(e) => Err(e),
            },
        }
    }

    /// Takes the next step to make room for the allocation, failing with
    /// `GcHeapOutOfMemory<T>` once all steps have been taken.
    ///
    /// Upon successful return from this function `try_alloc` should be called
    /// again.
    pub(crate) async fn make_room(
        &mut self,
        store: &mut StoreOpaque,
        mut limiter: Option<&mut StoreResourceLimiter<'_>>,
        asyncness: Asyncness,
    ) -> Result<()> {
        if store.gc_store.is_none() {
            return store.ensure_gc_store(limiter).await.map(drop);
        }

        let bytes_needed = self.bytes_needed;
        match self.step {
            // The GC zeal allocation counter injected this failure, reporting
            // `bytes_needed = 0`, to force a collection. Collect (when there
            // is anything to collect) and move to `Collected`. The retry runs
            // without the counter, so a failure there reports the real
            // `bytes_needed`, which the `Collected` step grows the heap by.
            GcAllocStep::Initial | GcAllocStep::Failed if bytes_needed == 0 => {
                if store.unwrap_gc_store().gc_heap_allocatable_bytes() > 0 {
                    log::trace!("GC zeal: collecting, then retrying");
                    store.gc(limiter, None, None, asyncness).await?;
                }
                self.step = GcAllocStep::Collected;
                Ok(())
            }

            // If the heap hasn't been grown or collected yet then apply the
            // `should_collect_first` first heuristic to figure out what should
            // happen.
            GcAllocStep::Initial | GcAllocStep::Failed => {
                let gc_store = store.unwrap_gc_store();
                let allocatable_bytes = gc_store.gc_heap_allocatable_bytes();
                let last_gc_heap_usage = gc_store.last_post_gc_allocated_bytes.unwrap_or(0);

                if should_collect_first(bytes_needed, allocatable_bytes, last_gc_heap_usage) {
                    log::trace!(
                        "Collecting first, then retrying; growing GC heap if collecting didn't \
                         free up enough space, then retrying again"
                    );
                    store.gc(limiter, None, None, asyncness).await?;
                    self.step = GcAllocStep::Collected;
                } else {
                    log::trace!("Grow GC heap first, collecting if growth failed, then retrying");
                    if let Err(e) = store
                        .grow_gc_heap(limiter.as_deref_mut(), bytes_needed.max(1), asyncness)
                        .await
                    {
                        log::trace!("growing GC heap failed: {e}");
                        store.gc(limiter, None, None, asyncness).await?;
                    }
                    self.step = GcAllocStep::Done;
                }
                Ok(())
            }

            // In this case the GC heap was previously collected, but allocation
            // still failed, so grow the heap.
            //
            // Note that errors are ignored here because the final allocation
            // attempt will fail if growth failed and failure to grow was
            // fatal.
            GcAllocStep::Collected => {
                let _ = store.grow_gc_heap(limiter, bytes_needed, asyncness).await;
                self.step = GcAllocStep::Done;
                Ok(())
            }

            // Nothing further can be done for this allocation, so just return
            // an error.
            GcAllocStep::Done => {
                let Some(value) = self.value.take() else {
                    bail_bug!("GC allocation retried after it finished");
                };
                Err(GcHeapOutOfMemory::new(value, bytes_needed).into())
            }
        }
    }
}

/// Given that we've hit a `GcHeapOutOfMemory` error, should we try freeing up
/// space by collecting first or by growing the GC heap first?
///
/// * `bytes_needed`: the number of bytes the mutator wants to allocate
///
/// * `allocatable_bytes`: The number of bytes that can be allocated into the GC
///   heap before a collection is required.
///
/// * `last_gc_heap_usage`: The precise GC heap usage after the last collection.
#[track_caller]
fn should_collect_first(
    bytes_needed: u64,
    allocatable_bytes: usize,
    last_gc_heap_usage: usize,
) -> bool {
    debug_assert!(last_gc_heap_usage <= allocatable_bytes);

    // If we haven't allocated the GC heap yet, there's nothing to collect.
    if allocatable_bytes == 0 {
        return false;
    }

    let Ok(bytes_needed) = usize::try_from(bytes_needed) else {
        // No point wasting time on collection if we will never be able to
        // satisfy the allocation.
        return false;
    };

    if bytes_needed > isize::MAX.cast_unsigned() {
        // Similarly, no allocation can be larger than `isize::MAX` in Rust (or
        // LLVM), so don't bother wasting time on collection if we will never be
        // able to satisfy the allocation.
        return false;
    }

    let Some(predicted_usage) = last_gc_heap_usage.checked_add(bytes_needed) else {
        // If we can't represent our predicted usage as a `usize`, we won't be
        // able to grow the GC heap to that size, so try collecting first to
        // free up space.
        return true;
    };

    // Common case: to balance collection frequency (and its time overhead) with
    // GC heap growth (and its space overhead), only prefer growing first if the
    // predicted GC heap utilization is greater than half of the bytes that can
    // be allocated into the heap before a collection is required.
    predicted_usage < allocatable_bytes / 2
}

/// The state of a store's GC heap at a record/replay checkpoint.
#[cfg(feature = "rr")]
pub(crate) struct RrGcImage {
    /// The contents of the heap's memory, which share the pages that were not
    /// written since an earlier checkpoint with it, as a linear memory's do.
    memory: crate::rr::Image,
    heap: alloc::boxed::Box<dyn core::any::Any + Send + Sync>,
    last_post_gc_allocated_bytes: Option<usize>,
    /// The store's pending exception, a root into the heap: an exception that
    /// the guest threw and that reached the host.
    pending_exception: Option<u32>,
}

#[cfg(feature = "rr")]
impl StoreOpaque {
    /// Captures the GC heap for a record/replay checkpoint, tracking writes to
    /// its memory with pages of `page_size` bytes. With GC enabled, this
    /// allocates the GC heap if needed, so that every checkpoint has one to
    /// restore.
    pub(crate) fn rr_gc_checkpoint(&mut self, page_size: usize) -> Result<Option<RrGcImage>> {
        if !self.engine().features().gc_types() {
            return Ok(None);
        }
        vm::assert_ready(self.ensure_gc_store(None))?;
        let gc = self.gc_store.as_mut().unwrap();
        let memory = gc.gc_heap.get_mut().rr_checkpoint_memory(page_size)?;
        Ok(Some(RrGcImage {
            memory,
            heap: gc.gc_heap.get().rr_save()?,
            last_post_gc_allocated_bytes: gc.last_post_gc_allocated_bytes,
            pending_exception: self
                .gc_data
                .pending_exception
                .as_ref()
                .map(|r| r.as_raw_u32()),
        }))
    }

    /// Restores the GC heap from a record/replay checkpoint, invalidating
    /// `Unrooted` references (as any mutation of the heap does).
    pub(crate) fn rr_gc_restore(&mut self, image: &RrGcImage) -> Result<()> {
        self.gc_roots().debug_assert_no_heap_roots();
        let gc = self.gc_store.as_mut().unwrap();
        let heap = gc.gc_heap.get_mut();
        heap.rr_restore_memory(&image.memory)?;
        heap.rr_restore(&*image.heap)?;
        *self.vm_store_context.gc_heap.get_mut() = heap.vmmemory();
        gc.last_post_gc_allocated_bytes = image.last_post_gc_allocated_bytes;
        // The restored heap accounts for the root as it was at the checkpoint
        // (e.g. in reference counts), so replace it without barriers.
        self.gc_data.pending_exception = image.pending_exception.and_then(VMGcRef::from_raw_u32);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::should_collect_first;
    use crate::{AsContextMut, Config, Engine, ExternRef, Result, Store};

    #[test]
    fn test_should_collect_first() {
        // No GC heap yet special case.
        for bytes_needed in 0..256 {
            assert_eq!(should_collect_first(bytes_needed, 0, 0), false);
        }

        let max_alloc_usize = isize::MAX.cast_unsigned();
        let max_alloc_u64 = u64::try_from(max_alloc_usize).unwrap();

        // Allocation size larger than `isize::MAX` --> will never succeed, do
        // not bother collecting.
        assert_eq!(
            should_collect_first(max_alloc_u64 + 1, max_alloc_usize, 0),
            false,
        );

        // Predicted usage overflow --> growth will likely fail, collect first.
        assert_eq!(should_collect_first(1, usize::MAX, usize::MAX), true);

        // Common case: predicted usage is low --> we likely have more than
        // enough space already, so collect first.
        assert_eq!(should_collect_first(16, 1024, 64), true);

        // Common case: predicted usage is high --> plausible we may not have
        // enough space, and we want to amortize the cost of collections, so
        // grow first.
        assert_eq!(should_collect_first(16, 1024, 512), false);
    }

    #[test]
    fn gc_heap_initial_size() -> Result<()> {
        let mut config = Config::new();
        config.gc_heap_initial_size(1 << 20);
        let engine = Engine::new(&config)?;
        let mut store = Store::new(&engine, ());
        ExternRef::new(&mut store, 1)?;

        let gc_store = store.as_context_mut().0.unwrap_gc_store();
        assert_eq!(gc_store.gc_heap_capacity(), 1 << 20);
        Ok(())
    }
}
