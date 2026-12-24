//! The shadow bytes of linear memories, for watchpoints.
//!
//! When `Tunables::memory_watchpoints` is enabled, compiled code checks a
//! memory's shadow before every store: a nonzero shadow byte calls a
//! watchpoint builtin before the corresponding memory byte is written. The
//! bits of a shadow byte say why it is watched.

use crate::prelude::*;
use crate::runtime::vm::memory::DefaultMemoryCreator;
use crate::runtime::vm::vmcontext::VMMemoryDefinition;
use crate::{LinearMemory, MemoryCreator, MemoryRequest};
use core::ptr::NonNull;
use wasmtime_environ::MemoryTunables;

/// A shadow bit set for each byte a debugger watches.
#[cfg(feature = "debug")]
pub const WATCH_DEBUG: u8 = 1 << 0;

/// A shadow bit set for each byte of a page that record/replay has not seen
/// written since its last checkpoint, in a linear memory or, during replay, in
/// the GC heap.
///
/// This marks *clean* pages, rather than dirty ones, so that the common case
/// costs nothing extra: compiled code calls the watchpoint builtin only when a
/// store's shadow bytes are nonzero. The first store to a clean page takes that
/// slow path, where the builtin's replay trampoline calls `rr_replay_memory_write`,
/// which reports the write to the memory's history and clears this bit for the
/// whole page. Later stores to the page, until the next checkpoint marks it
/// clean again, then see a zero shadow (unless a debugger also watches the
/// bytes) and stay in compiled code. Bulk writes such as `memory.fill` always
/// call their builtin, and so `rr_replay_memory_write`, which checks this bit.
///
/// Compiled code checks the GC heap's shadow in the same way before its writes
/// to the heap, calling `rr_replay_gc_heap_write`, and the host before its own
/// (see `GcHeap::rr_parts`).
pub const WATCH_CLEAN: u8 = 1 << 1;

/// The shadow of a linear memory: one byte per byte of the memory.
///
/// The shadow is itself a linear memory, of the same type and allocated with
/// the same tunables as the memory it shadows, and grows along with it. Its
/// allocation may be larger than the memory (see `reserve_to`), but its size, as
/// seen by compiled code and by `bytes`, is always the memory's.
/// Compiled code accesses the shadow just like any other linear memory, with
/// its own bounds check, at the same Wasm address as the memory access.
///
/// This is owned by the memory's `LocalMemory`, and so is freed along with the
/// memory itself, when the store deallocates the instance that defines the
/// memory. Instances that import the memory only hold pointers to it, just as
/// they do to the memory's `VMMemoryDefinition`, and are deallocated with the
/// same store.
pub struct ShadowMemory {
    alloc: Box<dyn LinearMemory>,
    // Compiled code reaches the shadow through this definition, which has a
    // stable address even when the shadow's base moves or its size changes.
    // Every instance that uses the memory, whether it defines or imports it,
    // points to this one definition.
    definition: Box<VMMemoryDefinition>,
    // Whether compiled code reloads the shadow's base, which otherwise must
    // never move.
    may_move: bool,
    // The size of the memory, and so of the shadow. At most
    // `alloc.byte_size()`.
    len: usize,
    // The value of the bytes added when the memory grows.
    fill: u8,
}

impl ShadowMemory {
    /// Creates an unwatched shadow for a memory of type `ty` and `len` bytes.
    pub fn new(
        ty: &wasmtime_environ::Memory,
        memory_tunables: &MemoryTunables<'_>,
        len: usize,
    ) -> Result<Self> {
        let maximum = ty
            .maximum_byte_size()
            .ok()
            .and_then(|n| usize::try_from(n).ok());
        let request = MemoryRequest::new(ty, memory_tunables, len, maximum);
        let alloc = DefaultMemoryCreator.new_memory(&request)?;
        let definition = try_new::<Box<_>>(super::vmmemory(&*alloc))?;
        Ok(ShadowMemory {
            len: alloc.byte_size(),
            alloc,
            definition,
            may_move: ty.memory_may_move(memory_tunables),
            fill: 0,
        })
    }

    /// The definition through which compiled code finds the shadow bytes.
    pub fn vmmemory_ptr(&self) -> NonNull<VMMemoryDefinition> {
        NonNull::from(&*self.definition)
    }

    /// The shadow bytes, one per byte of the memory.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: the allocation's first `byte_size` bytes are accessible,
        // and only borrowed through this shadow.
        unsafe { core::slice::from_raw_parts(self.alloc.as_ptr(), self.byte_size()) }
    }

    /// The shadow bytes, one per byte of the memory.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as for `bytes`.
        unsafe { core::slice::from_raw_parts_mut(self.alloc.as_ptr(), self.byte_size()) }
    }

    pub(super) fn byte_size(&self) -> usize {
        self.len
    }

    /// Grows the shadow's allocation to at least `len` bytes, leaving the
    /// actual wasm-reported size of memory unchanged.
    ///
    /// This method is used to perform shadow memory growth before linear memory
    /// growth, so in the event of the latter failing the shadow memory is at
    /// least ready to grow but the extra accessible bytes are harmless.
    pub(super) fn reserve_to(&mut self, len: usize) -> Result<()> {
        if !self.may_move && len > self.alloc.byte_capacity() {
            bail!("Memory maximum size exceeded");
        }
        if len > self.alloc.byte_size() {
            self.alloc.grow_to(len)?;
            *self.definition = self.vmmemory();
        }
        Ok(())
    }

    /// Sets the value of the bytes added when the memory grows.
    pub fn set_fill(&mut self, fill: u8) {
        self.fill = fill;
    }

    /// Follows the memory's resizing to `len` bytes, for record/replay
    /// checkpoints.
    #[cfg(feature = "rr")]
    pub(super) fn resize(&mut self, len: usize) -> Result<()> {
        if len >= self.byte_size() {
            self.reserve_to(len)?;
            self.set_byte_size(len);
            return Ok(());
        }
        super::rr_shrink(&mut *self.alloc, len)?;
        self.len = len;
        *self.definition = self.vmmemory();
        Ok(())
    }

    /// Follows the memory's growth to `len` bytes, after a `reserve_to(len)`.
    pub(super) fn set_byte_size(&mut self, len: usize) {
        assert!(self.len <= len && len <= self.alloc.byte_size());
        let old = self.len;
        self.len = len;
        *self.definition = self.vmmemory();
        let fill = self.fill;
        if fill != 0 {
            self.bytes_mut()[old..].fill(fill);
        }
    }

    /// The shadow's definition: its allocation's base, and the memory's size.
    fn vmmemory(&self) -> VMMemoryDefinition {
        let mut definition = super::vmmemory(&*self.alloc);
        definition.current_length = self.len.into();
        definition
    }
}
