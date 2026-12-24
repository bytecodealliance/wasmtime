//! Guest `memory.grow` and `table.grow` instructions.
//!
//! Whether growth succeeds depends on the host, for example on its resource
//! limiter, so every guest growth is recorded with its outcome, and replay
//! reproduces that outcome. Replay reads a growth's record from the trace when
//! the guest grows, so the guest diverges from the trace if it grows anything
//! differently.

use super::*;
use crate::rr::Growable;
use crate::store::StoreInstanceId;
use objects::TableId;

/// A guest growth: what grows, from what size, by how much.
#[derive(Debug, PartialEq, Eq)]
struct Growth {
    object: RecordedGrowable,
    /// The object's size before growing, in bytes or elements.
    size: u64,
    /// The amount that the guest requested, in pages or elements.
    delta: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecordedGrowable {
    Memory(MemoryId),
    Table(TableId),
}

impl Growth {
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
        Ok(Growth {
            object: id.ok_or_else(|| format_err!("guest grew an unregistered object"))?,
            size,
            delta,
        })
    }
}

codec::byte_enum! {
    /// What a [`Growth`] grew.
    pub(super) enum GrowthKind("kind of growth") {
        Memory = 0,
        Table = 1,
    }
}

/// A growth is encoded as `[kind, object ID, size, delta]`.
impl Codec for Growth {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        match &self.object {
            RecordedGrowable::Memory(id) => {
                writer.encode(&GrowthKind::Memory)?;
                writer.encode(id)?;
            }
            RecordedGrowable::Table(id) => {
                writer.encode(&GrowthKind::Table)?;
                writer.encode(id)?;
            }
        }
        writer.u64(self.size)?;
        writer.u64(self.delta)
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        let object = match reader.decode()? {
            GrowthKind::Memory => RecordedGrowable::Memory(reader.decode()?),
            GrowthKind::Table => RecordedGrowable::Table(reader.decode()?),
        };
        Ok(Growth {
            object,
            size: reader.u64()?,
            delta: reader.u64()?,
        })
    }
}

/// A guest growth that a store that records or replays is carrying out; see
/// [`StoreOpaque::rr_growth_begin`].
pub(crate) struct PendingGrowth {
    growth: Growth,
    /// Whether the growth succeeded when it was recorded, when replaying.
    recorded: Option<bool>,
}

impl PendingGrowth {
    /// Whether this replays a growth that failed when it was recorded, which
    /// must then fail without growing anything.
    pub(crate) fn replays_failure(&self) -> bool {
        self.recorded == Some(false)
    }
}

impl StoreOpaque {
    /// Called when the guest is about to grow `object` by `delta`. When
    /// replaying, this reads the growth's record, which says whether it must
    /// succeed or fail.
    ///
    /// Returns `None` if the store neither records nor replays. Otherwise the
    /// growth must be finished with [`StoreOpaque::rr_growth_succeeded`] or
    /// [`StoreOpaque::rr_growth_failed`].
    pub(crate) fn rr_growth_begin(
        &mut self,
        object: Growable,
        delta: u64,
    ) -> Result<Option<PendingGrowth>> {
        if !self.rr.active() {
            return Ok(None);
        }
        let growth = Growth::new(self, object, delta)?;
        if self.rr.recording() {
            return Ok(Some(PendingGrowth {
                growth,
                recorded: None,
            }));
        }
        let recorded = self.rr_replay_growth(&growth);
        let recorded = self.rr_fail_on_err(recorded)?;
        Ok(Some(PendingGrowth {
            growth,
            recorded: Some(recorded),
        }))
    }

    /// Reads the record of `growth` from the trace, returning whether it
    /// succeeded when recorded.
    fn rr_replay_growth(&mut self, growth: &Growth) -> Result<bool> {
        let (tag, mut body) = self.rr_session().mode.replaying().next_record()?;
        ensure!(
            tag == Tag::GuestGrowth && body.decode::<Growth>()? == *growth,
            "the guest diverged from the trace: it should not have grown {:?} here",
            growth.object
        );
        let succeeded = body.bool()?;
        body.end()?;
        Ok(succeeded)
    }

    /// Finishes a guest growth from [`StoreOpaque::rr_growth_begin`] that
    /// succeeded, recording it when recording.
    ///
    /// This cannot fail, because the guest relies on a growth that succeeded
    /// returning, for example to fill in the new elements of a non-nullable
    /// table. A failure to record poisons the recording, which reports it
    /// when it finishes. When replaying, the growth succeeded when recorded,
    /// as replay fails one that failed then without attempting it (see
    /// [`PendingGrowth::replays_failure`]).
    pub(crate) fn rr_growth_succeeded(&mut self, growth: PendingGrowth) {
        match growth.recorded {
            None => self.rr_record_growth(&growth.growth, true),
            Some(true) => {}
            // Callers check `replays_failure` first, but if one did not then
            // replay fails later rather than failing this growth.
            Some(false) => self.rr_session().fail(format_err!(
                "the guest diverged from the trace: growth of {:?} succeeded that \
                 failed when recorded",
                growth.growth.object
            )),
        }
    }

    /// Finishes a guest growth from [`StoreOpaque::rr_growth_begin`] that
    /// failed, without growing anything, recording it when recording.
    ///
    /// When replaying, this fails if the growth succeeded when recorded.
    pub(crate) fn rr_growth_failed(&mut self, growth: PendingGrowth) -> Result<()> {
        match growth.recorded {
            None => {
                self.rr_record_growth(&growth.growth, false);
                Ok(())
            }
            Some(true) => {
                let result = Err(format_err!(
                    "the guest diverged from the trace: growth of {:?} failed that \
                     succeeded when recorded",
                    growth.growth.object
                ));
                self.rr_fail_on_err(result)
            }
            Some(false) => Ok(()),
        }
    }

    /// Records the outcome of a guest growth, poisoning the recording if that
    /// fails.
    fn rr_record_growth(&mut self, growth: &Growth, succeeded: bool) {
        let result = self.rr_session().record(Tag::GuestGrowth, |w, _| {
            w.encode(growth)?;
            w.bool(succeeded)
        });
        let _ = self.rr_poison_on_err(result);
    }
}
