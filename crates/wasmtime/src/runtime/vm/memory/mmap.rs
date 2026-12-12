//! Support for implementing the [`LinearMemory`] trait in terms of a
//! platform mmap primitive.

use crate::prelude::*;
use crate::runtime::vm::sys::{DecommitBehavior, vm};
use crate::runtime::vm::{HostAlignedByteCount, Mmap, mmap::AlignedLength};
use crate::{LinearMemory, MemoryImage};
use alloc::sync::Arc;
use wasmtime_environ::MemoryTunables;

/// A linear memory instance.
///
/// The layout of a single Mmap is:
///
/// ```text
/// [ pre_guard ][ accessible = len rounded up | PROT_NONE up to capacity ][ offset_guard ]
///               ^ as_ptr()
///               |<------------------ current_capacity() --------------->|
/// ```
///
/// The amount of reserved memory depends on tunables (see the [`new`](MmapMemory::new) function).
#[derive(Debug)]
pub struct MmapMemory {
    // The underlying allocation.
    mmap: Arc<Mmap<AlignedLength>>,

    // The current length of this Wasm memory, in bytes.
    //
    // This region starts at `pre_guard_size` offset from the base of `mmap`. It
    // is always accessible, which means that if the Wasm page size is smaller
    // than the host page size, there may be some trailing region in the `mmap`
    // that is accessible but should not be accessed. (We rely on explicit
    // bounds checks in the compiled code to protect this region.)
    len: usize,

    // The optional maximum accessible size, in bytes, for this linear memory.
    //
    // Note that this maximum does not factor in guard pages, so this isn't the
    // maximum size of the linear address space reservation for this memory.
    //
    // This is *not* always a multiple of the host page size, and
    // `self.accessible()` may go past `self.maximum` when Wasm is using a small
    // custom page size due to `self.accessible()`'s rounding up to the host
    // page size.
    maximum: Option<usize>,

    // The amount of extra bytes to reserve whenever memory grows. This is
    // specified so that the cost of repeated growth is amortized.
    extra_to_reserve_on_growth: HostAlignedByteCount,

    // Size in bytes of extra guard pages before the start and after the end to
    // optimize loads and stores with constant offsets.
    pre_guard_size: HostAlignedByteCount,
    offset_guard_size: HostAlignedByteCount,

    // The copy-on-write image mapped into this memory by `init_from_image`, if
    // any. This is cleared when growth moves the memory to a new mapping,
    // which holds a copy of the contents instead.
    image: Option<MemoryImage>,
}

impl MmapMemory {
    /// Create a new linear memory instance with specified minimum and maximum
    /// number of wasm pages.
    pub fn new(
        ty: &wasmtime_environ::Memory,
        memory_tunables: &MemoryTunables<'_>,
        minimum: usize,
        maximum: Option<usize>,
    ) -> Result<Self> {
        // It's a programmer error for these two configuration values to exceed
        // the host available address space, so panic if such a configuration is
        // found (mostly an issue for hypothetical 32-bit hosts).
        //
        // Also be sure to round up to the host page size for this value.
        let offset_guard_bytes =
            HostAlignedByteCount::new_rounded_up_u64(memory_tunables.guard_size())
                .context("tunable.memory_guard_size overflows")?;
        let pre_guard_bytes = if memory_tunables.tunables().guard_before_linear_memory {
            offset_guard_bytes
        } else {
            HostAlignedByteCount::ZERO
        };

        // Calculate how much is going to be allocated for this linear memory in
        // addition to how much extra space we're reserving to grow into.
        //
        // If the minimum size of this linear memory fits within the initial
        // allocation (tunables.memory_reservation) then that's how many bytes
        // are going to be allocated. If the maximum size of linear memory
        // additionally fits within the entire allocation then there's no need
        // to reserve any extra for growth.
        //
        // If the minimum size doesn't fit within this linear memory.
        let mut alloc_bytes = memory_tunables.reservation();
        let mut extra_to_reserve_on_growth = memory_tunables.reservation_for_growth();
        let minimum_u64 = u64::try_from(minimum).unwrap();
        if minimum_u64 <= alloc_bytes {
            if let Ok(max) = ty.maximum_byte_size() {
                if max <= alloc_bytes {
                    extra_to_reserve_on_growth = 0;
                }
            }
        } else {
            alloc_bytes = minimum_u64.saturating_add(extra_to_reserve_on_growth);
        }

        // Convert `alloc_bytes` and `extra_to_reserve_on_growth` to
        // page-aligned `usize` values.
        let alloc_bytes = HostAlignedByteCount::new_rounded_up_u64(alloc_bytes)
            .context("tunables.memory_reservation overflows")?;
        let extra_to_reserve_on_growth =
            HostAlignedByteCount::new_rounded_up_u64(extra_to_reserve_on_growth)
                .context("tunables.memory_reservation_for_growth overflows")?;

        let request_bytes = pre_guard_bytes
            .checked_add(alloc_bytes)
            .and_then(|i| i.checked_add(offset_guard_bytes))
            .with_context(|| format!("cannot allocate {minimum} with guard regions"))?;

        let mmap = Mmap::accessible_reserved(HostAlignedByteCount::ZERO, request_bytes)?;

        if minimum > 0 {
            let accessible = HostAlignedByteCount::new_rounded_up(minimum)?;
            // SAFETY: mmap is not in use right now so it's safe to make it accessible.
            unsafe {
                mmap.make_accessible(pre_guard_bytes, accessible)?;
            }
        }

        Ok(Self {
            mmap: try_new::<Arc<_>>(mmap)?,
            len: minimum,
            maximum,
            pre_guard_size: pre_guard_bytes,
            offset_guard_size: offset_guard_bytes,
            extra_to_reserve_on_growth,
            image: None,
        })
    }

    /// Get the length of the accessible portion of the underlying `mmap`. This
    /// is the same region as `self.len` but rounded up to a multiple of the
    /// host page size.
    fn accessible(&self) -> HostAlignedByteCount {
        let accessible = HostAlignedByteCount::new_rounded_up(self.len)
            .expect("accessible region always fits in usize");
        debug_assert!(accessible <= self.current_capacity());
        accessible
    }

    /// Get the amount to which this memory can grow.
    fn current_capacity(&self) -> HostAlignedByteCount {
        let mmap_len = self.mmap.len_aligned();
        mmap_len
            .checked_sub(self.offset_guard_size)
            .and_then(|i| i.checked_sub(self.pre_guard_size))
            .expect("guard regions fit in mmap.len")
    }
}

/// SAFETY:
///
/// - **Valid region.** The memory map is always kept valid for self.len bytes.
/// - **Size.** [`MmapMemory::new`] maps at least `minimum` bytes.
/// - **Base pointer stability.** `grow_to` does not modify the mapping while the request is within
/// capacity.
/// - **Base pointer alignment.** The mmap call always returns a page-aligned pointer, and guard
/// bytes are ensured to be a multiple of page-size.
/// - **Inaccessible region.** Inaccessible memory is protected (implementation delegated to the
/// `sys` submodule).
unsafe impl LinearMemory for MmapMemory {
    fn byte_size(&self) -> usize {
        self.len
    }

    fn byte_capacity(&self) -> usize {
        self.current_capacity().byte_count()
    }

    fn grow_to(&mut self, new_size: usize) -> Result<()> {
        let new_accessible = HostAlignedByteCount::new_rounded_up(new_size)?;
        let current_capacity = self.current_capacity();
        if new_accessible > current_capacity {
            // If the new size of this heap exceeds the current size of the
            // allocation we have, then this must be a dynamic heap. Use
            // `new_size` to calculate a new size of an allocation, allocate it,
            // and then copy over the memory from before.
            let request_bytes = self
                .pre_guard_size
                .checked_add(new_accessible)
                .and_then(|s| s.checked_add(self.extra_to_reserve_on_growth))
                .and_then(|s| s.checked_add(self.offset_guard_size))
                .context("overflow calculating size of memory allocation")?;

            let mut new_mmap =
                Mmap::accessible_reserved(HostAlignedByteCount::ZERO, request_bytes)?;
            // SAFETY: new_mmap is not in use right now so it's safe to make it
            // accessible.
            unsafe {
                new_mmap.make_accessible(self.pre_guard_size, new_accessible)?;
            }

            // This method has an exclusive reference to `self.mmap` and just
            // created `new_mmap` so it should be safe to acquire references
            // into both of them and copy between them.
            unsafe {
                let range =
                    self.pre_guard_size.byte_count()..(self.pre_guard_size.byte_count() + self.len);
                let src = self.mmap.slice(range.clone());
                let dst = new_mmap.slice_mut(range);
                dst.copy_from_slice(src);
            }

            self.mmap = try_new::<Arc<_>>(new_mmap)?;
            self.image = None;
        } else {
            // If the new size of this heap fits within the existing allocation
            // then all we need to do is to make the new pages accessible. This
            // can happen either for "static" heaps which always hit this case,
            // or "dynamic" heaps which have some space reserved after the
            // initial allocation to grow into before the heap is moved in
            // memory.
            assert!(new_size <= current_capacity.byte_count());
            assert!(self.maximum.map_or(true, |max| new_size <= max));

            // If the Wasm memory's page size is smaller than the host's page
            // size, then we might not need to actually change permissions,
            // since we are forced to round our accessible range up to the
            // host's page size.
            if let Ok(difference) = new_accessible.checked_sub(self.accessible()) {
                // SAFETY: the difference was previously inaccessible so we
                // never handed out any references to within it.
                unsafe {
                    self.mmap.make_accessible(
                        self.pre_guard_size
                            .checked_add(self.accessible())
                            .context("overflow calculating new accessible region")?,
                        difference,
                    )?;
                }
            }
        }

        self.len = new_size;

        Ok(())
    }

    fn as_ptr(&self) -> *mut u8 {
        // SAFETY: `pre_guard_size` is within the mmap allocation.
        unsafe {
            self.mmap
                .as_non_null()
                .byte_add(self.pre_guard_size.byte_count())
                .as_ptr()
        }
    }

    fn init_from_image(&mut self, image: &MemoryImage) -> Result<bool> {
        // Images always fit within the minimum size of a memory, which is
        // accessible from creation. If this ever changes our assumptions are incorrect for CoW, so
        // explode loudly.
        let image_end = image.linear_memory_offset().checked_add(image.len());
        assert!(
            image_end.is_some_and(|end| end <= self.len),
            "MemoryImage does not fit into the MmapMemory"
        );
        let base = self.mmap.offset(self.pre_guard_size)?;
        // SAFETY: this memory was just created and no one else has a reference
        // to it yet. The image's range lies within this memory's accessible
        // region of the mmap, which this memory exclusively owns.
        unsafe {
            image.vm().map_at(&base)?;
        }
        self.image = Some(image.clone());
        Ok(true)
    }

    /// Discards `len` bytes at `offset`, which must be multiples of the host
    /// page size.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds of this memory. Callers check
    /// bounds first, as `Memory::discard` does.
    ///
    /// # Errors
    ///
    /// If the operating system fails to discard the pages then the range is
    /// left in an unspecified state. Nothing else maps this memory, and it is
    /// unmapped rather than reused when it is dropped.
    fn discard(&mut self, offset: usize, len: usize) -> Result<()> {
        // The Wasm page size is a multiple of the host page size, so a range
        // aligned to the former is aligned to the latter.
        let start = HostAlignedByteCount::new(offset)?;
        let len = HostAlignedByteCount::new(len)?;
        let end = start.checked_add(len)?;
        assert!(end <= self.accessible());
        let base = self.as_ptr();
        // SAFETY: the range is within the accessible part of this mmap, and
        // `&mut self` means nothing else is accessing it.
        unsafe {
            match (vm::decommit_behavior(), &self.image) {
                (DecommitBehavior::RestoreOriginalMapping, Some(image)) => {
                    image.vm().discard_at(base, start..end)?;
                }
                _ => vm::decommit_pages(&[vm::iovec {
                    iov_base: base.add(start.byte_count()).cast(),
                    iov_len: len.byte_count(),
                }])?,
            }

            // Decommitting may leave the range inaccessible, as it does on
            // Windows, while this memory is still in use, so make it
            // read/write again.
            vm::expose_existing_mapping(base.add(start.byte_count()), len.byte_count())?;
        }
        Ok(())
    }
}
