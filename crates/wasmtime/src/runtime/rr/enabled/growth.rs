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

#[derive(Debug, PartialEq, Eq)]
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

/// A growth is encoded as `[kind, object ID, size, delta]`, where `kind` is 0
/// for a memory and 1 for a table.
impl Codec for Growth {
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
    /// growth must be finished with [`StoreOpaque::rr_growth_end`].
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
            tag == codec::GUEST_GROWTH && body.decode::<Growth>()? == *growth,
            "the guest diverged from the trace: it should not have grown {:?} here",
            growth.object
        );
        let succeeded = body.bool()?;
        body.end()?;
        Ok(succeeded)
    }

    /// Finishes a guest growth from [`StoreOpaque::rr_growth_begin`], which
    /// `succeeded` or not. When recording, this records it; when replaying, it
    /// checks that it had the outcome that was recorded.
    ///
    /// This only fails when replaying a growth that failed but succeeded when
    /// recorded, so it never fails after a growth that succeeded, which some
    /// callers rely on. A failure to record poisons the recording, which
    /// reports it when it finishes, rather than failing the growth.
    pub(crate) fn rr_growth_end(&mut self, growth: PendingGrowth, succeeded: bool) -> Result<()> {
        match growth.recorded {
            None => {
                let result = self.rr_session().record(codec::GUEST_GROWTH, |w, _| {
                    w.encode(&growth.growth)?;
                    w.bool(succeeded)
                });
                let _ = self.rr_poison_on_err(result);
                Ok(())
            }
            Some(recorded) => {
                let result = if recorded == succeeded {
                    Ok(())
                } else {
                    Err(format_err!(
                        "the guest diverged from the trace: growth of {:?} failed that \
                         succeeded when recorded",
                        growth.growth.object
                    ))
                };
                self.rr_fail_on_err(result)
            }
        }
    }
}
