//! Checkpoints of a replay, for rewinding it.
//!
//! A checkpoint captures the state of the replay itself, including each
//! activation's stack, and of everything that the guest can change.
//!
//! Linear memories and the GC heap are captured incrementally, sharing
//! unchanged pages with earlier checkpoints (see `image`): every write to them,
//! by compiled code or by the host, is tracked. Everything else (tables,
//! globals, segments, and the GC heap's own state, such as its free list) is
//! simply copied whole.
//!
//! Restoring puts all of this back in place, at the same addresses, so that the
//! restored stacks remain valid. Activations that have finished are therefore
//! kept while a checkpoint needs them.
//!
//! # Objects created after a checkpoint
//!
//! A store never frees objects (instances, and the memories, tables, and
//! globals that the host or instances define) individually, so restoring a
//! checkpoint cannot undo the creation of the objects that were created after
//! it. Instead, such objects stay in the store, still registered under their
//! IDs in the trace, and are reused when replay reaches their creation again.
//! Handles to objects thus stay valid, and rewinding repeatedly does not leak
//! them.
//!
//! The replay keeps, for each kind of object, a watermark of how many have
//! been created at the current point (`Defined`), which a checkpoint saves,
//! and the store holds every object that was ever created. The invariant is
//! that an object above the watermark exists and is in its *initial state*:
//! the state that it had just after it was first created. So:
//!
//! * The first time that an object is created once there has been a
//!   checkpoint, replay saves its initial state.
//! * Restoring a checkpoint returns each object above the checkpoint's
//!   watermark to its initial state.
//! * Replaying the creation of an object that already exists only raises the
//!   watermark, as the object is already in the state that creating it would
//!   produce.
//!
//! Objects above the watermark are out of reach of the guest, and the replay's
//! own accessors, such as [`Replay::instances`], hide them.
//!
//! The initial state of an object never refers into the GC heap, so restoring
//! it cannot leave references that dangle into a restored heap: creation
//! records do not carry GC references, and the GC values of an instance's
//! globals, tables, and segments are only computed by its startup function.

use super::activation::ActivationImage;
use super::image::Image;
use super::*;
use crate::runtime::vm::RrSegments;
use alloc::sync::Weak;
use objects::{
    Entities, EntityId, GlobalPosition, MemoryPosition, RecordedInstance, TablePosition,
};
use wasmtime_environ::EntityRef;
use wasmtime_environ::collections::TryPrimaryMap;

/// The checkpoints of a replay.
#[derive(Default)]
pub(super) struct Checkpoints {
    /// Which activations each live checkpoint can restore.
    live: TryVec<(Weak<()>, TryVec<Serial>)>,
    /// Finished activations that a live checkpoint can restore.
    retired: TryVec<Activation>,
    /// Whether there has ever been a checkpoint.
    started: bool,
    /// The initial state of each object (see the module docs).
    initial: Initial,
}

/// The initial state of each object of each kind, by its position in the order
/// in which objects of the kind were created (see `Entities::order`), or
/// `None` for objects that were created before the first checkpoint, which
/// replay can never be rewound to before. Objects are pushed as they are
/// created, so every object has an entry.
#[derive(Default)]
struct Initial {
    memories: TryPrimaryMap<MemoryPosition, Option<Image>>,
    /// The raw bytes of each table's elements.
    tables: TryPrimaryMap<TablePosition, Option<TryVec<u8>>>,
    /// The raw value of each global.
    globals: TryPrimaryMap<GlobalPosition, Option<[u8; 16]>>,
    instances: TryPrimaryMap<RecordedInstance, Option<InitialInstance>>,
}

/// The initial state of an instance, apart from that of the memories, tables,
/// and globals that it defines.
struct InitialInstance {
    segments: RrSegments,
    /// The instance's startup function, if it needs to run.
    startup: Option<FuncId>,
}

/// The initial state of the object at `index` in `states`.
fn initial_state<K: EntityRef, T>(
    states: &TryPrimaryMap<K, Option<T>>,
    index: usize,
) -> Result<&T> {
    match states.get(K::new(index)) {
        Some(Some(state)) => Ok(state),
        _ => crate::bail_bug!("object created after a checkpoint has no initial state"),
    }
}

impl Checkpoints {
    fn needs(&self, activation: &Activation) -> bool {
        let serial = activation.serial;
        self.live
            .iter()
            .any(|(live, serials)| live.strong_count() > 0 && serials.contains(&serial))
    }

    /// Takes the finished activations, for disposal.
    pub fn take_retired(&mut self) -> TryVec<Activation> {
        core::mem::take(&mut self.retired)
    }
}

/// A point in a replay that the [`Replay`] that created it can return to.
///
/// See [`Replay::checkpoint`] and [`Replay::restore`].
pub struct Checkpoint {
    /// The store of the replay that took this checkpoint.
    store: crate::store::StoreId,
    _live: Arc<()>,
    offset: usize,
    next_module: RecordedModule,
    pending_startup: Option<FuncId>,
    finished: bool,
    /// The number of debug events that were counted.
    #[cfg(feature = "debug")]
    events: usize,
    /// See `EventCounter::landed`.
    #[cfg(feature = "debug")]
    landed: Option<usize>,
    paused: Option<RecordedCall>,
    at_check: bool,
    activations: TryVec<ActivationImage>,
    memories: TryVec<Image>,
    /// The raw bytes of each table's elements.
    tables: TryVec<TryVec<u8>>,
    /// The raw value of each global.
    globals: TryVec<[u8; 16]>,
    segments: TryVec<RrSegments>,
    gc: Option<crate::store::RrGcImage>,
}

impl Replay {
    /// Captures the current point of the replay, which [`Replay::restore`] can
    /// return to.
    ///
    /// Checkpoints can be taken before replay starts, and whenever
    /// [`Replay::run`] has returned without an error.
    pub fn checkpoint(&mut self) -> Result<Checkpoint> {
        ensure!(
            self.observed.is_none() && !self.failed,
            "cannot checkpoint replay in the middle of a step, or after it failed"
        );
        self.prune_checkpoints()?;
        self.checkpoints.started = true;

        let mut activations = TryVec::new();
        let mut serials = TryVec::new();
        for activation in &self.activations {
            activations.push(activation.snapshot()?)?;
            serials.push(activation.serial)?;
        }

        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        let mut memories = TryVec::new();
        for i in 0..self.defined.memories {
            memories.push(store.rr_checkpoint_memory(i)?)?;
        }

        let mut tables = TryVec::new();
        for i in 0..self.defined.tables {
            let objects = &store.rr_objects().tables;
            let table = objects[objects.id_at(i)];
            let slots = table.rr_slots(store)?;
            let mut copy = TryVec::with_capacity(slots.len())?;
            copy.extend_from_slice(slots)?;
            tables.push(copy)?;
        }

        let mut globals = TryVec::with_capacity(self.defined.globals)?;
        let objects = &store.rr_objects().globals;
        for global in objects.values().take(self.defined.globals) {
            globals.push(global.rr_raw(store))?;
        }

        let mut segments = TryVec::new();
        for instance in &self.instances[..self.defined.instances] {
            segments.push(instance.id.get_mut(store).rr_save_segments()?)?;
        }

        let page_size = store.rr_session().mode.replaying().histories.page_size;
        let gc = store.rr_gc_checkpoint(page_size)?;

        let live = try_new::<Arc<_>>(())?;
        self.checkpoints
            .live
            .push((Arc::downgrade(&live), serials))?;
        Ok(Checkpoint {
            store: self.store.as_context().0.id(),
            _live: live,
            offset: self.replaying().offset,
            next_module: self.next_module,
            pending_startup: self.pending_startup,
            finished: self.finished,
            #[cfg(feature = "debug")]
            events: self.store.as_context_mut().0.rr_event_count(),
            #[cfg(feature = "debug")]
            landed: self.store.as_context_mut().0.rr_landed(),
            paused: self.paused,
            at_check: self.at_check,
            activations,
            memories,
            tables,
            globals,
            segments,
            gc,
        })
    }

    /// Returns this replay to a checkpoint that it took.
    ///
    /// Observers see events that were recorded after the checkpoint again as
    /// replay reaches them. Breakpoints, single-stepping, and watchpoints are
    /// left unchanged. Frame handles and unrooted references become invalid.
    pub fn restore(&mut self, checkpoint: &Checkpoint) -> Result<()> {
        ensure!(
            checkpoint.store == self.store.as_context().0.id(),
            "checkpoint belongs to a different replay"
        );
        self.failed = true;
        self.restore_activations(checkpoint)?;

        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        for (i, image) in checkpoint.memories.iter().enumerate() {
            store.rr_restore_memory(i, image)?;
        }
        for (i, slots) in checkpoint.tables.iter().enumerate() {
            let objects = &store.rr_objects().tables;
            let table = objects[objects.id_at(i)];
            table.rr_resize(store, slots.len())?;
            table.rr_slots(store)?.copy_from_slice(slots);
        }
        let globals = &store.rr_objects().globals;
        for (global, value) in globals.values().zip(&checkpoint.globals) {
            global.rr_set_raw(store, value);
        }
        for (instance, segments) in self.instances.iter().zip(&checkpoint.segments) {
            instance.id.get_mut(store).rr_restore_segments(segments)?;
        }
        if let Some(image) = &checkpoint.gc {
            store.rr_gc_restore(image)?;
        }
        store.on_wasm_to_host_transition();

        self.defined = Defined {
            memories: checkpoint.memories.len(),
            tables: checkpoint.tables.len(),
            globals: checkpoint.globals.len(),
            instances: checkpoint.segments.len(),
        };
        self.publish_defined();
        self.reset_undefined_objects()?;
        self.replaying().offset = checkpoint.offset;
        self.next_module = checkpoint.next_module;
        self.pending_startup = checkpoint.pending_startup;
        self.finished = checkpoint.finished;
        self.paused = checkpoint.paused;
        self.at_check = checkpoint.at_check;
        #[cfg(feature = "debug")]
        {
            let store = self.store.as_context_mut().0;
            store.rr_set_event_count(checkpoint.events);
            store.rr_set_landed(checkpoint.landed);
        }
        self.observed = None;
        self.stop = None;
        self.at_target = false;
        self.failed = false;
        Ok(())
    }

    fn restore_activations(&mut self, checkpoint: &Checkpoint) -> Result<()> {
        // Activations are moved between vectors only after reserving room for
        // them, and the checkpoint's are checked to be available before any
        // are moved, so that none is lost (and its stack leaked) on failure.
        self.activations.reserve(self.checkpoints.retired.len())?;
        for activation in self.checkpoints.take_retired() {
            self.activations.push(activation)?;
        }
        for image in &checkpoint.activations {
            ensure!(
                self.activations.iter().any(|a| a.serial == image.serial),
                "activation is no longer available"
            );
        }
        let mut restored = TryVec::new();
        restored.reserve(checkpoint.activations.len())?;
        let mut available = core::mem::replace(&mut self.activations, restored);
        let mut result = Ok(());
        for image in &checkpoint.activations {
            let index = available.iter().position(|a| a.serial == image.serial);
            let mut activation = available.swap_remove(index.unwrap());
            // SAFETY: everything that the stack refers to is at the same
            // address.
            let restored = unsafe { activation.restore(image) };
            self.activations.push(activation)?;
            result = result.and(restored);
        }
        // Another checkpoint may need the rest.
        result.and(self.retire_all(available))
    }

    /// Keeps a finished activation if a checkpoint can restore it, and frees it
    /// otherwise.
    pub(super) fn retire(&mut self, activation: Activation) -> Result<()> {
        if self.checkpoints.needs(&activation) {
            if let Err(oom) = self.checkpoints.retired.reserve(1) {
                // The checkpoints that need it can no longer be restored.
                activation.dispose(self.store.as_context_mut().0);
                return Err(oom.into());
            }
            self.checkpoints.retired.push(activation)?;
        } else {
            activation.dispose(self.store.as_context_mut().0);
        }
        Ok(())
    }

    /// Retires all of `activations`, even if retiring one fails.
    fn retire_all(&mut self, activations: TryVec<Activation>) -> Result<()> {
        let mut result = Ok(());
        for activation in activations {
            result = result.and(self.retire(activation));
        }
        result
    }

    /// Frees the activations that only dropped checkpoints needed.
    fn prune_checkpoints(&mut self) -> Result<()> {
        self.checkpoints
            .live
            .retain(|(live, _)| live.strong_count() > 0);
        let retired = self.checkpoints.take_retired();
        self.retire_all(retired)
    }

    /// Returns each object that has not been created at this point to its
    /// initial state (see the module docs).
    fn reset_undefined_objects(&mut self) -> Result<()> {
        let initial = &self.checkpoints.initial;
        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        for i in self.defined.memories..store.rr_objects().memories.len() {
            store.rr_restore_memory(i, initial_state(&initial.memories, i)?)?;
        }
        for i in self.defined.tables..store.rr_objects().tables.len() {
            let objects = &store.rr_objects().tables;
            let table = objects[objects.id_at(i)];
            let slots = initial_state(&initial.tables, i)?;
            table.rr_resize(store, slots.len())?;
            table.rr_slots(store)?.copy_from_slice(slots);
        }
        for i in self.defined.globals..store.rr_objects().globals.len() {
            let objects = &store.rr_objects().globals;
            let global = objects[objects.id_at(i)];
            global.rr_set_raw(store, initial_state(&initial.globals, i)?);
        }
        for i in self.defined.instances..self.instances.len() {
            let segments = &initial_state(&initial.instances, i)?.segments;
            self.instances[i]
                .id
                .get_mut(store)
                .rr_restore_segments(segments)?;
        }
        Ok(())
    }

    /// Saves the initial state of the objects that were just created, if
    /// there has been a checkpoint (see the module docs). `startup` is the
    /// startup function of a new instance.
    pub(super) fn save_initial_states(&mut self, startup: Option<FuncId>) -> Result<()> {
        let started = self.checkpoints.started;
        let initial = &mut self.checkpoints.initial;
        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        while initial.memories.len() < store.rr_objects().memories.len() {
            let position = initial.memories.len();
            let state = started.then(|| store.rr_checkpoint_memory(position));
            initial.memories.push(state.transpose()?)?;
        }
        while initial.tables.len() < store.rr_objects().tables.len() {
            let state = if started {
                let objects = &store.rr_objects().tables;
                let table = objects[objects.id_at(initial.tables.len())];
                let slots = table.rr_slots(store)?;
                let mut copy = TryVec::with_capacity(slots.len())?;
                copy.extend_from_slice(slots)?;
                Some(copy)
            } else {
                None
            };
            initial.tables.push(state)?;
        }
        while initial.globals.len() < store.rr_objects().globals.len() {
            let objects = &store.rr_objects().globals;
            let global = objects[objects.id_at(initial.globals.len())];
            initial
                .globals
                .push(started.then(|| global.rr_raw(store)))?;
        }
        while initial.instances.len() < self.instances.len() {
            let state = if started {
                let instance = self.instances[initial.instances.len()];
                Some(InitialInstance {
                    segments: instance.id.get_mut(store).rr_save_segments()?,
                    startup,
                })
            } else {
                None
            };
            initial.instances.push(state)?;
        }
        Ok(())
    }

    /// Replays a record that creates an object that already exists, as replay
    /// was rewound to before its creation, by raising the watermark past it
    /// (see the module docs). Returns whether the object existed.
    pub(super) fn recreate(&mut self, tag: Tag, body: &Reader<'_>) -> Result<bool> {
        // Every record of creation starts with the number of the object's ID.
        let n = Reader::at(body.bytes(), body.position()).u32()?;
        let store: &mut StoreOpaque = self.store.as_context_mut().0;
        let objects = store.rr_objects();
        let defined = &mut self.defined;
        match tag {
            // Host functions are stateless, and not part of the watermark.
            Tag::Host => Ok(objects.funcs.get(FuncId::Host(n)).is_some()),
            Tag::Memory => recreate_entity(&objects.memories, n, &mut defined.memories),
            Tag::Table => recreate_entity(&objects.tables, n, &mut defined.tables),
            Tag::Global => recreate_entity(&objects.globals, n, &mut defined.globals),
            Tag::Instance => {
                let id = RecordedInstance::from_u32(n);
                let Some(&instance) = objects.instances.get(id) else {
                    return Ok(false);
                };
                let index = usize::try_from(n)?;
                ensure!(index == defined.instances, "invalid object ID in trace");
                // The objects that the instance defines follow those created
                // before it, in the order in which `Objects::register_instance`
                // registered them.
                let module = store[instance.id].env_module();
                defined.memories += module.num_defined_memories();
                defined.tables += module.num_defined_tables();
                defined.globals += module.num_defined_globals();
                defined.instances += 1;
                let state = initial_state(&self.checkpoints.initial.instances, index)?;
                self.pending_startup = state.startup;
                self.publish_defined();
                Ok(true)
            }
            _ => unreachable!(),
        }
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

/// Replays the record of the creation of the host object `EntityId::Host(n)`
/// of a kind with watermark `defined`, if the object already exists, as
/// [`Replay::recreate`] does.
fn recreate_entity<I: Copy + Eq + core::hash::Hash, T: Copy, K: Eq + core::hash::Hash>(
    objects: &Entities<I, T, K>,
    n: u32,
    defined: &mut usize,
) -> Result<bool> {
    let id = EntityId::Host(n);
    if objects.get(id).is_none() {
        return Ok(false);
    }
    ensure!(
        *defined < objects.len() && objects.id_at(*defined) == id,
        "invalid object ID in trace"
    );
    *defined += 1;
    Ok(true)
}
