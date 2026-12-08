//! Guest `memory.grow` and `table.grow` instructions that failed.
//!
//! Whether growth fails depends on the host, for example on its resource
//! limiter, so replay must fail exactly the growth that failed when recorded.
//! Successful growth is not recorded.

use super::*;
use crate::rr::Growable;
use crate::store::StoreInstanceId;
use objects::TableId;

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
                // This should not fail: instantiating a module with shared
                // memories in a store that records or replays is rejected.
                let instance = StoreInstanceId::new(store.id(), instance);
                let module = store[instance].env_module();
                assert!(!module.memories[module.memory_index(index)].shared);
                // SAFETY: the memory is not shared, as asserted above.
                let memory = unsafe { Memory::from_raw(instance, index) };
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
}

/// A failure is encoded as `[kind, object ID, size, delta]`, where `kind` is
/// 0 for a memory and 1 for a table.
impl Codec for GrowthFailure {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        match &self.object {
            RecordedGrowable::Memory(id) => {
                writer.u8(0)?;
                writer.encode(id)?;
            }
            RecordedGrowable::Table(id) => {
                writer.u8(1)?;
                writer.encode(id)?;
            }
        }
        writer.u64(self.size)?;
        writer.u64(self.delta)
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        let object = match reader.u8()? {
            0 => RecordedGrowable::Memory(reader.decode()?),
            1 => RecordedGrowable::Table(reader.decode()?),
            _ => bail!("invalid kind of growth in trace"),
        };
        Ok(GrowthFailure {
            object,
            size: reader.u64()?,
            delta: reader.u64()?,
        })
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
        let result = GrowthFailure::new(self, object, delta).and_then(|failure| {
            self.rr_session()
                .record(codec::GROWTH_FAILED, |w, _| w.encode(&failure))
        });
        self.rr_poison_on_err(result)
    }
}
