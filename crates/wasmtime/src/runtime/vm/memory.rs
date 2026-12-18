//! Memory management for linear memories.
//!
//! This module implements the runtime data structures that manage linear
//! memories for WebAssembly. There's a number of types here each with various
//! purposes, and this is the high level relationships between types where an
//! arrow here means "builds on top of".
//!
//! ```text
//! ┌─────────────────────┐
//! │                     │
//! │        Memory       ├─────────────┐
//! │                     │             │
//! └──────────┬──────────┘             │
//!            │                        │
//!            │                        │
//!            ▼                        ▼
//! ┌─────────────────────┐     ┌──────────────┐
//! │                     │     │              │
//! │     LocalMemory     │◄────┤ SharedMemory │
//! │                     │     │              │
//! └──────────┬──────────┘     └──────────────┘
//!            │
//!            │
//!            ▼
//! ┌─────────────────────┐
//! │                     │
//! │    LinearMemory     ├─────────────┬───────────────┐
//! │                     │             │               │
//! └──────────┬──────────┘             │               │
//!            │                        │               │
//!            │                        │               │
//!            ▼                        ▼               ▼
//! ┌─────────────────────┐     ┌──────────────┐     ┌─────┐
//! │                     │     │              │     │     │
//! │      MmapMemory     │     │ StaticMemory │     │ ... │
//! │                     │     │              │     │     │
//! └─────────────────────┘     └──────────────┘     └─────┘
//! ```
//!
//! In more detail:
//!
//! * `Memory` - the root of what's actually stored in a wasm instance. This
//!   implements the high-level embedder APIs one would expect from a wasm
//!   linear memory.
//!
//! * `SharedMemory` - this is one of the variants of a local memory. A shared
//!   memory contains `RwLock<LocalMemory>` where all the real bits happen
//!   within the lock.
//!
//! * `LocalMemory` - this is an owned allocation of a linear memory which
//!   maintains low-level state that's shared between `SharedMemory` and the
//!   instance-local state of `Memory`. One example is that `LocalMemory::grow`
//!   has most of the logic around memory growth.
//!
//! * `LinearMemory` - this is the public trait which
//!   `LocalMemory` delegates to. This is exposed all the
//!   way through `wasmtime::Config` so embedders can provide arbitrary
//!   implementations, and Wasmtime's own memories implement it as well.
//!
//! * `MmapMemory` - this is an implementation of `LinearMemory` in terms of
//!   the platform's mmap primitive.
//!
//! * `StaticMemory` - this is an implementation of `LinearMemory` for the
//!   pooling allocator where the base pointer is already allocated and
//!   contents are managed through `MemoryImageSlot`.
//!
//! Other important types for memories are `MemoryImage` and `MemoryImageSlot`
//! which manage CoW state for memories. Initializing a memory from a
//! `MemoryImage` is delegated to the `LinearMemory` itself through
//! `LinearMemory::init_from_image`, and the pooling allocator's
//! `StaticMemory` owns a `MemoryImageSlot` which is reused across instances.

use crate::prelude::*;
use crate::runtime::store::StoreResourceLimiter;
use crate::runtime::vm::MemoryImage;
use crate::runtime::vm::vmcontext::VMMemoryDefinition;
use crate::runtime::vm::{LibcallEffectsRef, libcall_effects};
#[cfg(feature = "pooling-allocator")]
use crate::runtime::vm::{MemoryImageSlot, MmapOffset};
use crate::{Engine, LinearMemory, MemoryCreator, MemoryRequest};
use alloc::sync::Arc;
use core::{ops::Range, ptr::NonNull};
use wasmtime_environ::{MemoryKind, MemoryTunables};

#[cfg(feature = "threads")]
use wasmtime_environ::Trap;

#[cfg(has_virtual_memory)]
mod mmap;
#[cfg(has_virtual_memory)]
pub use self::mmap::MmapMemory;

mod malloc;
pub use self::malloc::MallocMemory;

mod shadow;
pub use self::shadow::ShadowMemory;
pub use self::shadow::WATCH_CLEAN;
#[cfg(feature = "debug")]
pub use self::shadow::WATCH_DEBUG;

#[cfg(feature = "pooling-allocator")]
mod static_;
#[cfg(feature = "pooling-allocator")]
use self::static_::StaticMemory;

#[cfg(feature = "threads")]
mod shared_memory;
#[cfg(feature = "threads")]
pub use shared_memory::SharedMemory;

#[cfg(not(feature = "threads"))]
mod shared_memory_disabled;
#[cfg(not(feature = "threads"))]
pub use shared_memory_disabled::SharedMemory;

/// Default memory creator used by Wasmtime when no custom [`MemoryCreator`] implementation is
/// configured.
///
/// It chooses [`MmapMemory`] if available, falling back to [`MallocMemory`] otherwise.
pub struct DefaultMemoryCreator;

// SAFETY: `MmapMemory` and `MallocMemory` own their allocations and we do not hold any references
// to them. Memory is zeroed automatically for mmap, and during growth in MallocMemory implementation.
unsafe impl MemoryCreator for DefaultMemoryCreator {
    fn new_memory(&self, request: &MemoryRequest<'_>) -> Result<Box<dyn LinearMemory>> {
        let ty = request.wasmtime_memory();
        let memory_tunables = request.tunables();
        let minimum = request.minimum();
        let maximum = request.maximum();

        #[cfg(has_virtual_memory)]
        if memory_tunables.tunables().signals_based_traps
            || memory_tunables.guard_size() > 0
            || memory_tunables.reservation() > 0
            || memory_tunables.tunables().memory_init_cow
        {
            return Ok(
                try_new::<Box<_>>(MmapMemory::new(ty, memory_tunables, minimum, maximum)?)?
                    as Box<dyn LinearMemory>,
            );
        }

        // MallocMemory does not have a maximum. This path is only possible when no initial
        // reservation was requested, in which case memory cannot move, or if virtual memory is
        // unavailable, in which case none of the usual optimizations are possible and this value
        // can be ignored.
        let _ = maximum;
        Ok(
            try_new::<Box<_>>(MallocMemory::new(ty, memory_tunables, minimum)?)?
                as Box<dyn LinearMemory>,
        )
    }
}

/// Representation of a runtime wasm linear memory.
pub enum Memory {
    Local(LocalMemory),
    Shared(SharedMemory),
}

impl Memory {
    /// Create a new dynamic (movable) memory instance for the specified plan.
    pub async fn new_dynamic(
        ty: &wasmtime_environ::Memory,
        engine: &Engine,
        creator: &dyn MemoryCreator,
        memory_image: Option<&Arc<MemoryImage>>,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
        kind: MemoryKind,
    ) -> Result<Self> {
        let (minimum, maximum) = Self::limit_new(ty, limiter).await?;
        let tunables = engine.tunables();
        let memory_tunables = MemoryTunables::new(tunables, kind);
        let request = MemoryRequest::new(ty, &memory_tunables, minimum, maximum);
        let allocation = creator.new_memory(&request)?;

        let memory = LocalMemory::new(ty, &memory_tunables, allocation, memory_image)?;
        Ok(if ty.shared {
            Memory::Shared(SharedMemory::wrap(engine, ty, memory)?)
        } else {
            Memory::Local(memory)
        })
    }

    /// Create a new static (immovable) memory instance for the specified plan.
    ///
    /// The `memory_image_slot` must have been already instantiated by the pooling allocator.
    #[cfg(feature = "pooling-allocator")]
    pub async fn new_static(
        ty: &wasmtime_environ::Memory,
        memory_tunables: &MemoryTunables<'_>,
        base: MmapOffset,
        base_capacity: usize,
        memory_image_slot: MemoryImageSlot,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<Self> {
        let (minimum, maximum) = Self::limit_new(ty, limiter).await?;

        // Assert the memory image was instantiated.
        debug_assert!(memory_image_slot.is_dirty());
        // The pooling allocator has already instantiated the image, so it only needs
        // initialization if the slot holds no image.
        let needs_init = !memory_image_slot.has_image();
        let pooled_memory =
            StaticMemory::new(base, base_capacity, minimum, maximum, memory_image_slot)?;
        let allocation = try_new::<Box<_>>(pooled_memory)?;

        // Configure some defaults a bit differently for this memory within the
        // `LocalMemory` structure created:
        // - record whether the data segments still need to be copied in;
        // - regardless of configuration settings this memory can't move its base pointer since it's a fixed allocation.
        let mut memory = LocalMemory::new(ty, memory_tunables, allocation, None)?;
        memory.needs_init = needs_init;
        memory.memory_may_move = false;

        Ok(if ty.shared {
            // FIXME(#4244): not supported with the pooling allocator (which
            // `new_static` is always used with), see `MemoryPool::validate` as
            // well).
            todo!("using shared memory with the pooling allocator is a work in progress");
        } else {
            Memory::Local(memory)
        })
    }

    /// Calls the `store`'s limiter to optionally prevent a memory from being allocated.
    ///
    /// Returns a tuple of the minimum size, optional maximum size, and log(page
    /// size) of the memory, all in bytes.
    pub(crate) async fn limit_new(
        ty: &wasmtime_environ::Memory,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<(usize, Option<usize>)> {
        let page_size = usize::try_from(ty.page_size()).unwrap();

        // This is the absolute possible maximum that the module can try to
        // allocate, which is our entire address space minus a wasm page. That
        // shouldn't ever actually work in terms of an allocation because
        // presumably the kernel wants *something* for itself, but this is used
        // to pass to the `store`'s limiter for a requested size
        // to approximate the scale of the request that the wasm module is
        // making. This is necessary because the limiter works on `usize` bytes
        // whereas we're working with possibly-overflowing `u64` calculations
        // here. To actually faithfully represent the byte requests of modules
        // we'd have to represent things as `u128`, but that's kinda
        // overkill for this purpose.
        let absolute_max = 0usize.wrapping_sub(page_size);

        // If the minimum memory size overflows the size of our own address
        // space, then we can't satisfy this request, but defer the error to
        // later so the `store` can be informed that an effective oom is
        // happening.
        let minimum = ty
            .minimum_byte_size()
            .ok()
            .and_then(|m| usize::try_from(m).ok());

        // The plan stores the maximum size in units of wasm pages, but we
        // use units of bytes. Unlike for the `minimum` size we silently clamp
        // the effective maximum size to the limits of what we can track. If the
        // maximum size exceeds `usize` or `u64` then there's no need to further
        // keep track of it as some sort of runtime limit will kick in long
        // before we reach the statically declared maximum size.
        let maximum = ty
            .maximum_byte_size()
            .ok()
            .and_then(|m| usize::try_from(m).ok());

        // Inform the store's limiter what's about to happen. This will let the
        // limiter reject anything if necessary, and this also guarantees that
        // we should call the limiter for all requested memories, even if our
        // `minimum` calculation overflowed. This means that the `minimum` we're
        // informing the limiter is lossy and may not be 100% accurate, but for
        // now the expected uses of limiter means that's ok.
        if let Some(limiter) = limiter {
            if !limiter
                .memory_growing(0, minimum.unwrap_or(absolute_max), maximum)
                .await?
            {
                bail!(
                    "memory minimum size of {} pages exceeds memory limits",
                    ty.limits.min
                );
            }
        }

        // At this point we need to actually handle overflows, so bail out with
        // an error if we made it this far.
        let minimum = minimum.ok_or_else(|| {
            format_err!(
                "memory minimum size of {} pages exceeds memory limits",
                ty.limits.min
            )
        })?;

        if !ty.allow_growth_to(minimum) {
            bail!(
                "memory minimum size of {} pages exceeds memory limits",
                ty.limits.min
            );
        }

        Ok((minimum, maximum))
    }

    /// Returns this memory's page size, in bytes.
    pub fn page_size(&self) -> u64 {
        self.ty().page_size()
    }

    /// Returns the size of this memory, in bytes.
    pub fn byte_size(&self) -> usize {
        match self {
            Memory::Local(mem) => mem.byte_size(),
            Memory::Shared(mem) => mem.byte_size(),
        }
    }

    /// Resizes a non-shared memory, for record/replay checkpoints.
    #[cfg(feature = "rr")]
    pub(crate) fn rr_resize(&mut self, len: usize) -> Result<()> {
        match self {
            Memory::Local(mem) => mem.rr_resize(len),
            Memory::Shared(_) => bail!("shared memories cannot be restored"),
        }
    }

    /// This memory's watchpoint shadow, if compiled code checks it.
    pub fn shadow(&self) -> Option<&ShadowMemory> {
        match self {
            Memory::Local(mem) => mem.shadow(),
            Memory::Shared(_) => None,
        }
    }

    /// This memory's watchpoint shadow, if compiled code checks it.
    pub fn shadow_mut(&mut self) -> Option<&mut ShadowMemory> {
        match self {
            Memory::Local(mem) => mem.shadow_mut(),
            Memory::Shared(_) => None,
        }
    }

    /// Returns whether or not this memory needs initialization. It
    /// may not if it already has initial content thanks to a CoW
    /// mechanism.
    pub(crate) fn needs_init(&self) -> bool {
        match self {
            Memory::Local(mem) => mem.needs_init(),
            Memory::Shared(mem) => mem.needs_init(),
        }
    }

    /// Grow memory by the specified amount of wasm pages.
    ///
    /// Returns `None` if memory can't be grown by the specified amount
    /// of wasm pages. Returns `Some` with the old size of memory, in bytes, on
    /// successful growth.
    ///
    /// # Safety
    ///
    /// Resizing the memory can reallocate the memory buffer for dynamic memories.
    /// An instance's `VMContext` may have pointers to the memory's base and will
    /// need to be fixed up after growing the memory.
    ///
    /// Generally, prefer using `InstanceHandle::memory_grow`, which encapsulates
    /// this unsafety.
    ///
    /// Ensure that the provided Store is not used to get access any Memory
    /// which lives inside it.
    pub async unsafe fn grow(
        &mut self,
        effects: LibcallEffectsRef,
        delta_pages: u64,
        limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<Option<usize>, Error> {
        let result = match self {
            Memory::Local(mem) => mem.grow(Some(effects), delta_pages, limiter).await?,
            Memory::Shared(mem) => mem.grow(delta_pages)?,
        };
        match result {
            Some((old, _new)) => Ok(Some(old)),
            None => Ok(None),
        }
    }

    /// Return a `VMMemoryDefinition` for exposing the memory to compiled wasm code.
    pub fn vmmemory(&self) -> VMMemoryDefinition {
        match self {
            Memory::Local(mem) => mem.vmmemory(),
            // `vmmemory()` is used for writing the `VMMemoryDefinition` of a
            // memory into its `VMContext`; this should never be possible for a
            // shared memory because the only `VMMemoryDefinition` for it should
            // be stored in its own `def` field.
            Memory::Shared(_) => unreachable!(),
        }
    }

    /// Consume the memory, returning its [`MemoryImageSlot`] if any is present.
    /// The image should only be present for a subset of memories created with
    /// [`Memory::new_static()`].
    #[cfg(feature = "pooling-allocator")]
    pub fn unwrap_static_image(self) -> MemoryImageSlot {
        match self {
            Memory::Local(mem) => mem.unwrap_static_image(),
            Memory::Shared(_) => panic!("expected a local memory"),
        }
    }
    /// Returns the [`LinearMemory`] allocation backing this memory, or `None`
    /// for shared memories.
    pub fn as_linear_memory(&self) -> Option<&dyn LinearMemory> {
        match self {
            Memory::Local(mem) => Some(&*mem.alloc),
            Memory::Shared(_) => None,
        }
    }

    /// Is this a shared memory?
    pub fn is_shared_memory(&self) -> bool {
        matches!(self, Memory::Shared(_))
    }

    /// If the [Memory] is a [SharedMemory], unwrap it and return a clone to
    /// that shared memory.
    pub fn as_shared_memory(&self) -> Option<&SharedMemory> {
        match self {
            Memory::Local(_) => None,
            Memory::Shared(mem) => Some(mem),
        }
    }

    /// Implementation of `memory.atomic.notify` for all memories.
    #[cfg(feature = "threads")]
    pub fn atomic_notify(&mut self, addr: u64, count: u32) -> Result<u32, Trap> {
        match self.as_shared_memory() {
            Some(m) => m.atomic_notify(addr, count),
            None => {
                validate_atomic_addr(&self.vmmemory(), addr, 4, 4)?;
                Ok(0)
            }
        }
    }

    /// Implementation of `memory.atomic.wait32` for all memories.
    #[cfg(feature = "threads")]
    pub fn atomic_wait32(
        &mut self,
        addr: u64,
        expected: u32,
        timeout: Option<core::time::Duration>,
    ) -> Result<crate::WaitResult, Trap> {
        match self.as_shared_memory() {
            Some(m) => m.atomic_wait32(addr, expected, timeout),
            None => {
                validate_atomic_addr(&self.vmmemory(), addr, 4, 4)?;
                Err(Trap::AtomicWaitNonSharedMemory)
            }
        }
    }

    /// Implementation of `memory.atomic.wait64` for all memories.
    #[cfg(feature = "threads")]
    pub fn atomic_wait64(
        &mut self,
        addr: u64,
        expected: u64,
        timeout: Option<core::time::Duration>,
    ) -> Result<crate::WaitResult, Trap> {
        match self.as_shared_memory() {
            Some(m) => m.atomic_wait64(addr, expected, timeout),
            None => {
                validate_atomic_addr(&self.vmmemory(), addr, 8, 8)?;
                Err(Trap::AtomicWaitNonSharedMemory)
            }
        }
    }

    /// Returns the range of bytes that WebAssembly should be able to address in
    /// this linear memory. Note that this includes guard pages which wasm can
    /// hit.
    pub fn wasm_accessible(&self) -> Range<usize> {
        match self {
            Memory::Local(mem) => mem.wasm_accessible(),
            Memory::Shared(mem) => mem.wasm_accessible(),
        }
    }

    fn ty(&self) -> &wasmtime_environ::Memory {
        match self {
            Memory::Local(mem) => mem.ty(),
            Memory::Shared(mem) => mem.ty(),
        }
    }
}

/// An owned allocation of a wasm linear memory.
///
/// This might be part of a `Memory` via `Memory::Local` but it might also be
/// the implementation basis for a `SharedMemory` behind an `RwLock` for
/// example.
pub struct LocalMemory {
    alloc: Box<dyn LinearMemory>,
    ty: wasmtime_environ::Memory,
    /// True only if this memory may move its base pointer.
    memory_may_move: bool,
    memory_guard_size: usize,
    memory_reservation: usize,

    /// Whether the data segments of this memory still need to be copied into it.
    /// The memory might be already initialized from a pooled allocator or by the particular
    /// allocation's implementation, in which case this is false.
    needs_init: bool,

    /// The watchpoint shadow of this memory, when compiled code checks it.
    shadow: Option<ShadowMemory>,
}

impl LocalMemory {
    pub fn new(
        ty: &wasmtime_environ::Memory,
        memory_tunables: &MemoryTunables<'_>,
        mut alloc: Box<dyn LinearMemory>,
        memory_image: Option<&Arc<MemoryImage>>,
    ) -> Result<LocalMemory> {
        // If a memory image was specified, give the allocation a chance to
        // initialize itself from it. If it declines then the data segments
        // are copied in as usual.
        let initialized = match memory_image {
            Some(image) => alloc.init_from_image(&crate::MemoryImage::new(image.clone()))?,
            None => false,
        };
        // Shared memories have no shadow and cannot be watched.
        let shadow = if memory_tunables.watchpoints() && !ty.shared {
            Some(ShadowMemory::new(ty, memory_tunables, alloc.byte_size())?)
        } else {
            None
        };
        Ok(LocalMemory {
            ty: *ty,
            alloc,
            memory_may_move: ty.memory_may_move(memory_tunables),
            needs_init: !initialized,
            shadow,
            memory_guard_size: memory_tunables.guard_size().try_into().unwrap(),
            memory_reservation: memory_tunables.reservation().try_into().unwrap(),
        })
    }

    pub fn ty(&self) -> &wasmtime_environ::Memory {
        &self.ty
    }

    /// Grows a memory by `delta_pages`.
    ///
    /// This performs the necessary checks on the growth before delegating to
    /// the underlying `grow_to` implementation.
    ///
    /// `store` is the store that owns this memory, or `None` for a shared
    /// memory, which no store owns and so whose growth is never checked
    /// against a libcall's declared effects.
    pub async fn grow(
        &mut self,
        effects: Option<LibcallEffectsRef>,
        delta_pages: u64,
        mut limiter: Option<&mut StoreResourceLimiter<'_>>,
    ) -> Result<Option<(usize, usize)>, Error> {
        if let Some(effects) = effects {
            libcall_effects::deny(effects, "growing a memory");
        }
        let old_byte_size = self.alloc.byte_size();

        let page_size = usize::try_from(self.ty().page_size()).unwrap();

        // The largest wasm-page-aligned region of memory is possible to
        // represent in a `usize`. This will be impossible for the system to
        // actually allocate.
        let absolute_max = 0usize.wrapping_sub(page_size);

        // Calculate the byte size of the new allocation. Let it overflow up to
        // `usize::MAX`, then clamp it down to `absolute_max`.
        let new_byte_size = usize::try_from(delta_pages)
            .unwrap_or(usize::MAX)
            .saturating_mul(page_size)
            .saturating_add(old_byte_size)
            .min(absolute_max);

        let maximum = self
            .ty
            .maximum_byte_size()
            .ok()
            .and_then(|n| usize::try_from(n).ok());

        // Disallow growth to a value which this linear memory's type
        // cannot represent. For example 1-byte-page memories cannot be
        // 4GiB in size.
        if !self.ty().allow_growth_to(new_byte_size) {
            if let Some(limiter) = limiter {
                let err = crate::format_err!("memory growth exceeds memory type's limits");
                limiter.memory_grow_failed(err)?;
            }
            return Ok(None);
        }

        // Store limiter gets first chance to reject memory_growing.
        if let Some(limiter) = &mut limiter {
            if !limiter
                .memory_growing(old_byte_size, new_byte_size, maximum)
                .await?
            {
                return Ok(None);
            }
        }

        // Wasm spec: when growing by 0 pages, return the current size without
        // resizing. The limiter above has already had a chance to reject this.
        if delta_pages == 0 {
            return Ok(Some((old_byte_size, old_byte_size)));
        }

        // Save the original base pointer to assert the invariant that growth up
        // to the byte capacity never relocates the base pointer.
        let base_ptr_before = self.alloc.as_ptr();
        let required_to_not_move_memory = new_byte_size <= self.alloc.byte_capacity();

        let result = (|| -> Result<()> {
            // Never exceed maximum, even if limiter permitted it.
            if let Some(max) = maximum {
                if new_byte_size > max {
                    bail!("Memory maximum size exceeded");
                }
            }

            // If memory isn't allowed to move then check to see that it's valid
            // to grow within the current capacity.
            //
            // Note though that the capacity tested here may either be
            // `self.alloc.byte_capacity()` or `self.memory_reservation`.
            // Compiled code assumes if a memory's initial allocation fits
            // within the `memory_reservation` tunable then all addresses
            // outside of `memory_reservation` will trap (assuming
            // `!self.memory_may_move`). In this situation the byte capacity
            // might actually be a rounded up version of the memory-reservation
            // value. If this were to test `byte_capacity` then it would be
            // possible to grow memory beyond `self.memory_reservation` which
            // would violate this invariant of compiled code. Hence in this
            // situation, when the initial size of memory fits within the memory
            // reservation tunable, the capacity is capped at
            // `self.memory_reservation` which might be not-page-aligned and
            // smaller than the byte capacity.
            if !self.memory_may_move {
                let mut capacity = self.alloc.byte_capacity();
                let min = self.ty.minimum_byte_size().unwrap_or(u64::MAX);
                if min <= u64::try_from(self.memory_reservation).unwrap() {
                    capacity = capacity.min(self.memory_reservation);
                }
                if new_byte_size > capacity {
                    bail!("Memory maximum size exceeded");
                }
            }

            // Grow the shadow's allocation first, so that if it fails, the
            // memory hasn't grown either. Its size follows the memory's below.
            if let Some(shadow) = &mut self.shadow {
                shadow.reserve_to(new_byte_size)?;
            }

            self.alloc.grow_to(new_byte_size)
        })();

        match result {
            Ok(()) => {
                // On successful growth double-check that the base pointer
                // didn't move if it shouldn't have.
                if required_to_not_move_memory {
                    assert_eq!(
                        base_ptr_before,
                        self.alloc.as_ptr(),
                        "linear memory moved on grow when it must not have"
                    );
                }
                if let Some(shadow) = &mut self.shadow {
                    shadow.set_byte_size(new_byte_size);
                }

                Ok(Some((old_byte_size, new_byte_size)))
            }
            Err(e) => {
                // FIXME: shared memories may not have an associated effects to
                // report the growth failure to but the error should not be
                // dropped
                // (https://github.com/bytecodealliance/wasmtime/issues/4240).
                if let Some(limiter) = limiter {
                    limiter.memory_grow_failed(e)?;
                }
                Ok(None)
            }
        }
    }

    /// Return the bounds of the memory (base, byte_size) for consumption by WebAssembly code in a
    /// repr(C) struct.
    pub fn vmmemory(&self) -> VMMemoryDefinition {
        vmmemory(&*self.alloc)
    }

    /// Resizes this memory to `new` bytes, for record/replay checkpoints.
    /// Bytes beyond the old size read as zero.
    #[cfg(feature = "rr")]
    pub fn rr_resize(&mut self, new: usize) -> Result<()> {
        let old = self.alloc.byte_size();
        if new > old {
            // As in `grow`, reserve the shadow's allocation first, so that if
            // that fails, the memory hasn't grown either.
            if let Some(shadow) = &mut self.shadow {
                shadow.reserve_to(new)?;
            }
            self.alloc.grow_to(new)?;
        } else if new < old {
            rr_shrink(&mut *self.alloc, new)?;
        }
        if let Some(shadow) = &mut self.shadow {
            shadow.resize(new)?;
        }
        Ok(())
    }

    /// This memory's watchpoint shadow, if compiled code checks it.
    pub fn shadow(&self) -> Option<&ShadowMemory> {
        self.shadow.as_ref()
    }

    /// This memory's watchpoint shadow, if compiled code checks it.
    pub fn shadow_mut(&mut self) -> Option<&mut ShadowMemory> {
        self.shadow.as_mut()
    }

    pub fn byte_size(&self) -> usize {
        self.alloc.byte_size()
    }

    pub fn needs_init(&self) -> bool {
        self.needs_init
    }

    pub fn wasm_accessible(&self) -> Range<usize> {
        let base = self.alloc.as_ptr() as usize;
        // From the base add:
        //
        // * max(capacity, reservation) -- all memory is guaranteed to have at
        //   least `memory_reservation`, but capacity may go beyond that.
        // * memory_guard_size - wasm is allowed to hit the guard page for
        //   sigsegv for example.
        //
        // and this computes the range that wasm is allowed to load from and
        // deterministically trap or succeed.
        let end =
            base + self.alloc.byte_capacity().max(self.memory_reservation) + self.memory_guard_size;
        base..end
    }

    /// Assume the inner allocation is a [`StaticMemory`] created for a pooling allocator and unwrap
    /// the inner [`MemoryImageSlot`].
    /// This function panics if this memory was not created from a [`StaticMemory`] allocation.
    #[cfg(feature = "pooling-allocator")]
    pub fn unwrap_static_image(self) -> MemoryImageSlot {
        let alloc: Box<dyn core::any::Any> = self.alloc;
        alloc
            .downcast::<StaticMemory>()
            .unwrap_or_else(|_| panic!("expected a pooling allocator memory"))
            .into_image_slot()
    }
}

/// The bounds of `alloc` (base, byte_size) for consumption by WebAssembly code
/// in a repr(C) struct.
fn vmmemory(alloc: &dyn LinearMemory) -> VMMemoryDefinition {
    let base = NonNull::new(alloc.as_ptr()).expect("linear memory base is non-null");
    VMMemoryDefinition {
        base: base.into(),
        current_length: alloc.byte_size().into(),
    }
}

/// Shrinks `alloc` to `size` bytes, for record/replay checkpoints. Bytes
/// beyond `size` read as zero after growing again, and are not accessible
/// until then.
///
/// Only Wasmtime's own memories can shrink, not custom `LinearMemory`
/// implementations.
#[cfg(feature = "rr")]
fn rr_shrink(alloc: &mut dyn LinearMemory, size: usize) -> Result<()> {
    let alloc: &mut dyn core::any::Any = alloc;
    #[cfg(has_virtual_memory)]
    if let Some(memory) = alloc.downcast_mut::<MmapMemory>() {
        return memory.rr_shrink_to(size);
    }
    #[cfg(feature = "pooling-allocator")]
    if let Some(memory) = alloc.downcast_mut::<StaticMemory>() {
        return memory.rr_shrink_to(size);
    }
    if let Some(memory) = alloc.downcast_mut::<MallocMemory>() {
        return memory.rr_shrink_to(size);
    }
    bail!("this kind of linear memory cannot be restored to a smaller size")
}

/// In the configurations where bounds checks were elided in JIT code (because
/// we are using static memories with virtual memory guard pages) this manual
/// check is here so we don't segfault from Rust. For other configurations,
/// these checks are required anyways.
#[cfg(feature = "threads")]
pub fn validate_atomic_addr(
    def: &VMMemoryDefinition,
    addr: u64,
    access_size: u64,
    access_alignment: u64,
) -> Result<*mut u8, Trap> {
    debug_assert!(access_alignment.is_power_of_two());
    if !(addr % access_alignment == 0) {
        return Err(Trap::HeapMisaligned);
    }

    let length = u64::try_from(def.current_length()).unwrap();
    if !(addr.saturating_add(access_size) <= length) {
        return Err(Trap::MemoryOutOfBounds);
    }

    let addr = usize::try_from(addr).unwrap();
    Ok(def.base.as_ptr().wrapping_add(addr))
}
