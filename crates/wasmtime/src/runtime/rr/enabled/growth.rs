//! Guest `memory.grow` and `table.grow` instructions that failed.
//!
//! Whether growth fails depends on the host, for example on its resource
//! limiter, so replay must fail exactly the growth that failed when recorded.
//! Successful growth is not recorded.

use super::*;
use crate::rr::Growable;
use crate::store::StoreInstanceId;
use objects::{ENCODED_ID_SIZE, TableId};

/// A failed guest growth.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct GrowthFailure {
    object: RecordedGrowable,
    /// The object's size, in bytes or elements, which tells this apart from
    /// growth by the same amount that succeeded.
    size: u64,
    /// The amount that the guest requested, in pages or elements.
    delta: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum RecordedGrowable {
    Memory(MemoryId),
    Table(TableId),
}

impl GrowthFailure {
    fn new(store: &StoreOpaque, object: Growable, delta: u64) -> Result<Self> {
        let objects = store.rr_objects();
        let (id, size) = match object {
            Growable::Memory(instance, index) => {
                // SAFETY: guest code grows memories through `memory.grow`,
                // which shared memories do not use in a recording as they are
                // rejected.
                let memory =
                    unsafe { Memory::from_raw(StoreInstanceId::new(store.id(), instance), index) };
                (
                    objects
                        .find_memory(store, memory)
                        .map(RecordedGrowable::Memory),
                    u64::try_from(memory.internal_data_size(store))?,
                )
            }
            Growable::Table(instance, index) => {
                let table =
                    crate::Table::from_raw(StoreInstanceId::new(store.id(), instance), index);
                (
                    objects
                        .find_table(store, table)
                        .map(RecordedGrowable::Table),
                    table.size_(store),
                )
            }
        };
        Ok(GrowthFailure {
            object: id.ok_or_else(|| format_err!("guest grew an unregistered object"))?,
            size,
            delta,
        })
    }

    /// Encodes a failure as `[kind, object ID, size, delta]`, where `kind` is
    /// 0 for a memory and 1 for a table.
    fn encode(&self) -> [u8; 1 + ENCODED_ID_SIZE + 16] {
        let (kind, id) = match self.object {
            RecordedGrowable::Memory(id) => (0, id.encode()),
            RecordedGrowable::Table(id) => (1, id.encode()),
        };
        let mut body = [0; 1 + ENCODED_ID_SIZE + 16];
        body[0] = kind;
        body[1..][..ENCODED_ID_SIZE].copy_from_slice(&id);
        body[1 + ENCODED_ID_SIZE..][..8].copy_from_slice(&self.size.to_le_bytes());
        body[1 + ENCODED_ID_SIZE + 8..].copy_from_slice(&self.delta.to_le_bytes());
        body
    }

    pub fn decode(body: &mut Reader<'_>) -> Result<Self> {
        let failure = GrowthFailure {
            object: match body.u8()? {
                0 => RecordedGrowable::Memory(MemoryId::decode(body)?),
                1 => RecordedGrowable::Table(TableId::decode(body)?),
                _ => bail!("invalid kind of growth in trace"),
            },
            size: body.u64()?,
            delta: body.u64()?,
        };
        body.end()?;
        Ok(failure)
    }
}

impl StoreOpaque {
    /// Whether replay must fail this guest growth, because it failed when it
    /// was recorded. Called before attempting the growth.
    pub(crate) fn rr_replay_growth_fails(&mut self, object: Growable, delta: u64) -> Result<bool> {
        if !self.rr.replaying() {
            return Ok(false);
        }
        let failure = GrowthFailure::new(self, object, delta)?;
        let failures = &mut self.rr_session().mode.replaying().growth_failures;
        let fails = failures.last() == Some(&failure);
        if fails {
            failures.pop();
        }
        Ok(fails)
    }

    /// Records a failed guest growth, or reports a divergence if it succeeded
    /// when recorded.
    pub(crate) fn rr_growth_failed(&mut self, object: Growable, delta: u64) -> Result<()> {
        if self.rr.replaying() {
            let error = || format_err!("guest growth failed that succeeded when recorded");
            self.rr_session().fail(error());
            return Err(error());
        }
        if !self.rr.recording() {
            return Ok(());
        }
        let result = GrowthFailure::new(self, object, delta)
            .and_then(|f| self.rr_session().append(codec::GROWTH_FAILED, &f.encode()));
        self.rr_poison_on_err(result)
    }
}
