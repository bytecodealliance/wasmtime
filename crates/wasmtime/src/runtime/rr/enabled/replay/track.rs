//! Tracking the guest's writes to memories for checkpoints.

use super::super::*;
use super::image::{History, Image, Tracked};

/// The histories of memories that have been checkpointed.
pub(crate) struct Histories {
    /// The history of each memory that has one, by the memory's position in
    /// the order in which memories were created (see `Entities::order`).
    ///
    /// A memory's history starts at its first checkpoint, and checkpoints
    /// capture memories in that order, so the memories that have histories
    /// are always the first ones in it. A history is taken out (`None`) while
    /// it is in use (see `StoreOpaque::rr_with_memory`).
    memories: TryVec<Option<History>>,
    /// The granularity at which writes to memories are tracked.
    pub page_size: usize,
}

impl Default for Histories {
    fn default() -> Self {
        Histories {
            memories: TryVec::new(),
            page_size: 4096,
        }
    }
}

impl Histories {
    pub fn is_empty(&self) -> bool {
        self.memories.is_empty()
    }
}

/// A GC heap's memory, which the heap tracks itself (see `GcHeap::rr_parts`).
impl Tracked for crate::runtime::vm::Memory {
    fn bytes_mut(&mut self) -> &mut [u8] {
        let definition = self.vmmemory();
        // SAFETY: the memory's first `current_length` bytes are accessible,
        // and are only borrowed through `self`.
        unsafe {
            core::slice::from_raw_parts_mut(definition.base.as_ptr(), definition.current_length())
        }
    }

    fn shadow_mut(&mut self) -> &mut [u8] {
        match crate::runtime::vm::Memory::shadow_mut(self) {
            Some(shadow) => shadow.bytes_mut(),
            None => &mut [],
        }
    }

    fn set_shadow_fill(&mut self, fill: u8) {
        if let Some(shadow) = crate::runtime::vm::Memory::shadow_mut(self) {
            shadow.set_fill(fill);
        }
    }

    fn resize(&mut self, len: usize) -> Result<()> {
        self.rr_resize(len)
    }
}

struct TrackedMemory<'a>(&'a mut StoreOpaque, Memory);

impl Tracked for TrackedMemory<'_> {
    fn bytes_mut(&mut self) -> &mut [u8] {
        self.1.data_mut_untracked(self.0)
    }

    fn shadow_mut(&mut self) -> &mut [u8] {
        match self.1.vm_shadow_mut(self.0) {
            Some(shadow) => shadow.bytes_mut(),
            None => &mut [],
        }
    }

    fn set_shadow_fill(&mut self, fill: u8) {
        if let Some(shadow) = self.1.vm_shadow_mut(self.0) {
            shadow.set_fill(fill);
        }
    }

    fn resize(&mut self, len: usize) -> Result<()> {
        self.1.rr_resize(self.0, len)
    }
}

impl StoreOpaque {
    fn rr_histories(&mut self) -> &mut Histories {
        &mut self.rr_session().mode.replaying().histories
    }

    /// Runs `f` on the history of the memory at `position` (see
    /// [`Histories`]), if it has one.
    fn rr_with_memory<R>(
        &mut self,
        position: usize,
        f: impl FnOnce(&mut History, &mut dyn Tracked) -> Result<R>,
    ) -> Result<Option<R>> {
        let Some(slot) = self.rr_histories().memories.get_mut(position) else {
            return Ok(None);
        };
        let mut history = slot.take().expect("history is in use");
        let objects = &self.rr_objects().memories;
        let memory = objects[objects.id_at(position)];
        let result = f(&mut history, &mut TrackedMemory(self, memory));
        self.rr_histories().memories[position] = Some(history);
        result.map(Some)
    }

    /// Notes during replay that `range` of `memory` is about to be written.
    pub(crate) fn rr_memory_written(&mut self, memory: Memory, range: Range<usize>) -> Result<()> {
        if !self.rr.replaying() {
            return Ok(());
        }
        let Some(position) = self.rr_objects().memory_position(self, memory) else {
            bail!("write to an unregistered memory");
        };
        self.rr_with_memory(position, |history, memory| history.write(memory, range))?;
        Ok(())
    }

    /// Captures the contents of the memory at `position` (see [`Histories`]),
    /// starting to track its writes if this is its first checkpoint, which
    /// must be after all of the memories before it have had theirs.
    pub(super) fn rr_checkpoint_memory(&mut self, position: usize) -> Result<Image> {
        let started = self.rr_histories().memories.len();
        if position == started {
            let objects = &self.rr_objects().memories;
            let memory = objects[objects.id_at(position)];
            ensure!(
                memory.vm_shadow(self).is_some(),
                "replay checkpoints do not support this memory"
            );
            self.rr_histories().memories.reserve(1)?;
            let page_size = self.rr_histories().page_size;
            let history = History::new(page_size, &mut TrackedMemory(self, memory))?;
            self.rr_histories().memories.push(Some(history))?;
        } else if position > started {
            crate::bail_bug!("memory checkpointed before an earlier memory");
        }
        let image = self.rr_with_memory(position, |history, memory| history.checkpoint(memory))?;
        Ok(image.unwrap())
    }

    /// Restores the memory at `position` (see [`Histories`]) to `image`, which
    /// its history captured.
    pub(super) fn rr_restore_memory(&mut self, position: usize, image: &Image) -> Result<()> {
        self.rr_with_memory(position, |history, memory| history.restore(memory, image))?;
        Ok(())
    }
}
