//! Checkpoints of a replay.
//!
//! A checkpoint captures the contents of the guest's linear memories at a
//! point in the replay. Checkpoints share the pages that have not been written
//! since an earlier one (see `image`).

use super::image::Image;
use super::*;

/// A point in a replay, captured by [`Replayer::checkpoint`].
pub struct Checkpoint {
    #[expect(dead_code, reason = "checkpoints cannot be restored yet")]
    memories: TryVec<Image>,
}

impl Replayer {
    /// Captures the current point of the replay.
    ///
    /// Checkpoints can be taken before replay starts, and whenever
    /// [`Replayer::run`] has returned without an error.
    pub fn checkpoint(&mut self) -> Result<Checkpoint> {
        ensure!(
            self.observed.is_none() && !self.failed,
            "cannot checkpoint replay in the middle of a step, or after it failed"
        );

        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        let mut memories = TryVec::new();
        for i in 0..store.rr_objects().memories.len() {
            let id = store.rr_objects().memories.id_at(i);
            let image = store.rr_checkpoint_memory(id)?;
            memories.push(image)?;
        }
        Ok(Checkpoint { memories })
    }

    /// Sets the granularity, in bytes, at which checkpoints track writes to
    /// guest memory. The default is 4096. This must be set before the first
    /// checkpoint.
    pub fn set_checkpoint_page_size(&mut self, size: usize) -> Result<()> {
        ensure!(size > 0, "checkpoint page size must be nonzero");
        let histories = &mut self.replaying().histories;
        ensure!(
            histories.is_empty(),
            "checkpoint page size set after a checkpoint"
        );
        histories.page_size = size;
        Ok(())
    }
}
