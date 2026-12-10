//! Alias analysis, consisting of a "last store" pass and a "memory
//! values" pass. These two passes operate as one fused pass, and so
//! are implemented together here.
//!
//! We partition memory state into several *disjoint regions* of
//! "abstract state". These regions are defined by `ir::AliasRegion`
//! and may correspond to distinct linear memories in Wasm, different
//! types (or fields) that cannot alias each other (known as
//! type-based alias analysis, or TBAA), unique stack slots,
//! etc... Any given address in memory belongs to at most one region.
//!
//! We never track which piece a concrete address belongs to at
//! runtime; this is a purely static concept. Instead, all
//! memory-accessing instructions (loads and stores) are tagged with
//! one of these regions in their `ir::MemFlagsData`. It is forbidden
//! for one instruction tagged with region `R` to access a memory
//! location `L` and then for another instruction tagged with region
//! `S` to access the same memory location `L`. This invariant must be
//! provided by the CLIF-producing frontend.
//!
//! Accesses with no alias region use an implicit disjoint "other"
//! bucket (explicit no-region). That bucket is separate from every
//! named region for both loads and stores. True fences (atomics,
//! calls, `fence`, ...) still touch every bucket.
//!
//! Given that this non-aliasing property is provided by the CLIF
//! producer, we can compute a *may-alias* property: one load or store
//! may-alias another load or store if both access the same region
//! (including both being regionless / "other").
//!
//! The "last store" pass helps to compute this aliasing: it scans the
//! code, finding at each program point the last instruction that
//! *might have* written to a given region.
//!
//! We can't say for sure that the "last store" *did* actually write
//! that region, but we know for sure that no instruction *later* than
//! it (up to the current instruction) did. However, we can derive a
//! *must-alias* property from this: if at a given load or store, we
//! look backward to the "last store", *AND* we find that it has
//! exactly the same address expression and type, then we know that
//! the current instruction's access *must* be to the same memory
//! location.
//!
//! To get this must-alias property, we compute a sparse table of
//! "memory values": these are known equivalences between SSA `Value`s
//! and particular locations in memory. The memory-values table is a
//! mapping from a memory location (address, type, byte order, etc...)
//! to a known value. At a store, we can insert into this table
//! directly. At a load, we can also insert, if we don't already have a
//! value (from the store that produced the load's value).
//!
//! Then we do a few optimizations at once given this table:
//!
//! * If a load accesses a location identified by a (last store,
//!   address, type) key already in the table, we replace it with the
//!   SSA value for that memory location. This is usually known as
//!   "redundant load elimination" if the value came from an earlier
//!   load of the same location, or "store-to-load forwarding" if the
//!   value came from an earlier store to the same location.
//!
//! * If a store writes the same value that is already in the table
//!   for its memory location, then we can elide this store because it
//!   doesn't actually modify memory. We call this "idempotent-store
//!   elimination".
//!
//! * If a store overwrites a key in the table, *and* if this
//!   overwriting store always executes after the original store
//!   (i.e. this store post-dominates the original), *and* if no other
//!   instruction has "observed" the original store, then we can
//!   eliminate the original store. This is called "dead-store
//!   elimination". Note that observing a store is not just loading
//!   from the location it wrote, all potentially-trapping
//!   instructions must be treated as observing every store because we
//!   must preserve post-trap memory state. Similarly, loop back edges
//!   observe every store, because the loop might never terminate and
//!   reach the overwriting store.
//!
//! None of these apply to `volatile` accesses (see `MemFlagsData::volatile`),
//! which must happen exactly as written: a volatile load is never replaced by
//! a known value, a volatile store is never removed as idempotent or dead, and
//! neither one provides a known value for a later access. A volatile access
//! also never makes another store dead. Beyond that, every volatile access is
//! a fence here, so no known value is forwarded across it, and every store
//! before it is observed by it.
//!
//! Which store is the "last store" to a region is flow-sensitive, but
//! whether a store is ever observed is *not*: it is observed if there
//! is *any* path on which some instruction can observe it. We
//! therefore compute the set of observed stores for the whole function
//! up front, in `AliasAnalysis::observed_stores`, rather than tracking
//! it as part of the per-block `LastStores` state.

use crate::{FxHashMap, FxHashSet};
use crate::{
    cursor::{Cursor, CursorPosition, FuncCursor},
    dominator_tree::DominatorTree,
    flowgraph::ControlFlowGraph,
    inst_predicates::{
        inst_addr_offset_type, inst_store_data, is_volatile_access, visit_block_succs,
    },
    ir::{
        AliasRegion, Block, Endianness, Function, Inst, MemFlagsData, Opcode, Type, Value,
        immediates::Offset32,
    },
    post_dominator_tree::PostDominatorTree,
    trace,
};
use core::cmp::Ordering;
use cranelift_entity::{EntityRef, SecondaryMap};
use smallvec::SmallVec;

/// Determine whether this opcode behaves as a memory fence, i.e.,
/// prohibits any moving of memory accesses across it.
fn has_memory_fence_semantics(op: Opcode) -> bool {
    match op {
        Opcode::AtomicRmw
        | Opcode::AtomicCas
        | Opcode::AtomicLoad
        | Opcode::AtomicStore
        | Opcode::Fence
        | Opcode::StackSwitch
        | Opcode::Debugtrap
        | Opcode::SequencePoint
        // `interrupt_poll` is documented as a memory fence: the poll may
        // transfer control to a handler that stores, so loads must not merge
        // across it.
        | Opcode::InterruptPoll => true,
        Opcode::Call | Opcode::CallIndirect | Opcode::TryCall | Opcode::TryCallIndirect => true,
        _ => false,
    }
}

/// A description of which alias region(s) can an instruction observe.
enum AliasRegionsObserved {
    /// All alias regions.
    All,
    /// Just the given alias region.
    Just(AliasRegion),
    /// The implicit disjoint "other" region used by regionless accesses.
    Other,
    /// No alias regions observed.
    None,
}

/// Which alias region(s) can an instruction observe?
///
/// `memflags` must be the instruction's memflags, if it has any.
fn alias_regions_observed(
    func: &Function,
    inst: Inst,
    opcode: Opcode,
    memflags: Option<MemFlagsData>,
) -> AliasRegionsObserved {
    debug_assert_eq!(func.dfg.insts[inst].opcode(), opcode);
    debug_assert_eq!(func.dfg.insts[inst].memflags_data(&func.dfg), memflags);
    if opcode.is_return()
        || opcode.is_call()
        || opcode == Opcode::InterruptPoll
        || opcode.can_trap()
        // NB: the `opcode.can_trap()` check above only covers explicitly
        // trapping instructions (like `trap` and `trapz`), not loads/stores
        // that can implicitly trap; we check those via their memflags.
        || memflags.and_then(|flags| flags.trap_code()).is_some()
    {
        return AliasRegionsObserved::All;
    }

    if opcode.can_load() {
        if let Some(region) = memflags.and_then(|flags| flags.alias_region()) {
            AliasRegionsObserved::Just(region)
        } else {
            AliasRegionsObserved::Other
        }
    } else {
        AliasRegionsObserved::None
    }
}

/// Who was the observer of some store instruction?
///
/// `Option<Observer>` -- where `None` is logically represented by the absense
/// of an entry in `AliasAnalysis::observed_stores` -- forms the following
/// lattice:
///
/// ```ignore
///                    None
///                 /  |  \  \  \
///                /   |   \  \  \
///               /    |    \  \  \
///              /     |     \  \  \
///           inst0  inst1   instN...
///              \     |     /  /  /
///               \    |    /  /  /
///                \   |   /  /  /
///                 \  |  /  /  /
///                    Many
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Observer {
    /// There was exactly one observer: this instruction.
    One(Inst),
    /// There were many observers.
    Many,
}

impl Observer {
    fn meet(a: Self, b: Self) -> Self {
        match (a, b) {
            (Observer::Many, _) | (_, Observer::Many) => Observer::Many,
            (Observer::One(a), Observer::One(b)) => {
                if a == b {
                    Observer::One(a)
                } else {
                    Observer::Many
                }
            }
        }
    }
}

/// Mark the store, if any, named by the given slot value as observed.
fn observe(
    func: &Function,
    observed_stores: &mut FxHashMap<Inst, Observer>,
    slot: LastStore,
    observer: Inst,
) {
    let Some(last_store) = slot.inst() else {
        return;
    };

    // NB: the instruction is not necessarily a store: slots also hold calls,
    // fences, and atomics. Only actual stores can be DSE candidates, so don't
    // bother recording anything else as observed.
    if func.dfg.insts[last_store].opcode().can_store() {
        let entry = observed_stores
            .entry(last_store)
            .or_insert(Observer::One(observer));
        *entry = Observer::meet(*entry, Observer::One(observer));
        trace!("    observed_stores[{last_store:?}] = {entry:?}");
    }
}

/// Which instruction, if any, most recently wrote to a region.
///
/// This is a simple meet semi-lattice:
///
/// ```ignore
///      NoStore   Inst(i)
///          \       /
///           \     /
///           Unknown
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum LastStore {
    /// Nothing has written to this region since the last fence (if any).
    ///
    /// This is _not_ the same as `Unknown`! This is *positive* information that
    /// nothing has been written since the last fence; in contrast, `Unknown` is
    /// the *absence* of information. It is sound to fall back to the last fence
    /// from `NoStore`; it is unsound to do that from `Unknown`.
    #[default]
    NoStore,

    /// `Inst` was the last store (or fence-like) instruction to write to this
    /// region.
    Inst(Inst),

    /// We know nothing about the contents of this memory region: the paths
    /// flowing into this program point disagreed.
    ///
    /// This is the semi-lattice's bottom.
    Unknown,
}

impl From<Inst> for LastStore {
    #[inline]
    fn from(inst: Inst) -> Self {
        Self::Inst(inst)
    }
}

impl LastStore {
    /// Meet two last-store values.
    fn meet(a: Self, b: Self) -> Self {
        if a == b { a } else { LastStore::Unknown }
    }

    /// The last instruction to write to this slot's associated region, if
    /// known.
    fn inst(self) -> Option<Inst> {
        match self {
            LastStore::Inst(i) => Some(i),
            LastStore::NoStore | LastStore::Unknown => None,
        }
    }
}

/// For a given program point, the last store to each disjoint memory region.
///
/// ### Instructions In `LastStores` Might Not Be In The Function's `Layout`
///
/// The instructions named here (`regions[r]` and `last_fence`) are *not*
/// guaranteed to still be in the layout (unlike `mem_values`, this state does
/// not maintain that invariant). A slot can name a store we already removed
/// because `block_input` snapshots are computed once up front (in
/// `compute_block_input_states`) and can name a dead store that a later-visited
/// block eliminates.
///
/// Note that this is only a hazard when processing blocks that read their state
/// from the initial snapshot. A block with exactly one reachable predecessor
/// instead inherits its predecessor's live exit state (see
/// `AliasAnalysis::push_scope` and `AliasAnalysis::finish_scope`), which names
/// only stores that are still in the layout; joins are the remaining source of
/// stale instructions here.
///
/// We tolerate this, rather than enforce the invariant, because enforcing it
/// would mean repairing a precomputed fixpoint's references across
/// not-yet-visited blocks, which would result in more work and more complicated
/// code than simply checking whether an instruction is in the layout at a
/// couple sites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LastStores {
    /// The last store to each named alias region.
    regions: SecondaryMap<AliasRegion, LastStore>,

    /// The last store to the implicit disjoint "other" region (regionless
    /// accesses).
    other: LastStore,

    /// The last true fence (atomics, calls, explicit `fence`, ...).
    ///
    /// Applies to every named region and to `other`.
    last_fence: LastStore,
}

/// What effect does an instruction have on the last-store state?
///
/// This factors out the shared logic between `LastStores::update` and
/// `LastStores::observe_inst` so they can't drift apart from each other.
enum InstEffect {
    /// A memory fence: it observes every region and then clobbers all of them.
    Fence,

    /// An explicitly-trapping instruction: it observes every region, but
    /// clobbers none of them.
    Trap,

    /// A store to a particular named alias region.
    Store {
        /// The alias region this store writes.
        region: AliasRegion,
        /// Whether this store can trap.
        can_trap: bool,
    },

    /// A store with no alias region: writes only the implicit disjoint
    /// "other" bucket.
    StoreOther {
        /// Whether this store can trap.
        can_trap: bool,
    },

    /// An instruction that clobbers nothing and observes the given regions.
    Observes(AliasRegionsObserved),
}

/// Determine what effect the given instruction has on the last-store state.
fn classify(func: &Function, inst: Inst) -> InstEffect {
    let opcode = func.dfg.insts[inst].opcode();

    if has_memory_fence_semantics(opcode) {
        return InstEffect::Fence;
    }

    // Explicitly trapping instructions (`trap`, `trapz`, `udiv`,
    // `uadd_overflow_trap`, etc... but not loads/stores that can implicitly
    // trap): allow store-to-load forwarding across these instructions, but do
    // not eliminate dead stores across them, as that would change the state of
    // memory on trap. We do this by marking every last-store as observed, but
    // not clearing our last-store information.
    if opcode.can_trap() {
        return InstEffect::Trap;
    }

    // A volatile access must stay as written, in order with the accesses
    // around it: treat it as a fence, which observes every earlier store (so
    // that none of them is removed as dead across it) and forgets everything
    // known about memory (so that nothing is forwarded across it). Only loads
    // and stores can be volatile, so rather than looking up every
    // instruction's memflags up here, we check for it below, where we already
    // look them up.

    // Store instructions: update the last-store information for this
    // instruction's alias region, or the implicit "other" bucket when none is
    // set (explicit no-region).
    if opcode.can_store() {
        // A non-volatile store with no memflags / no alias region writes only
        // "other". Volatile accesses remain fences over every region.
        let Some(memflags) = func.dfg.insts[inst].memflags() else {
            return InstEffect::StoreOther { can_trap: false };
        };
        let memflags = func.dfg.mem_flags[memflags];
        if memflags.volatile() {
            return InstEffect::Fence;
        }
        let Some(region) = memflags.alias_region() else {
            return InstEffect::StoreOther {
                can_trap: memflags.trap_code().is_some(),
            };
        };

        return InstEffect::Store {
            region,
            can_trap: memflags.trap_code().is_some(),
        };
    }

    // Everything else, loads included. Look up the memflags once: a volatile
    // load is a fence too, and otherwise they tell us which, if any, alias
    // regions this instruction observes.
    let memflags = func.dfg.insts[inst].memflags_data(&func.dfg);
    if memflags.is_some_and(|flags| flags.volatile()) {
        return InstEffect::Fence;
    }
    InstEffect::Observes(alias_regions_observed(func, inst, opcode, memflags))
}

impl LastStores {
    /// Advance this state across the given instruction.
    fn update(&mut self, func: &Function, inst: Inst) {
        match classify(func, inst) {
            InstEffect::Fence => {
                self.regions.clear();
                self.other = LastStore::NoStore;

                // NB: unlike every region slot, `self.last_fence` is *not*
                // observed by a fence; see `observe_inst`.
                self.last_fence = inst.into();
            }

            // Trapping instructions and pure observers leave every slot alone.
            InstEffect::Trap | InstEffect::Observes(_) => {}

            InstEffect::Store {
                region,
                can_trap: _,
            } => {
                self.regions[region] = inst.into();
            }

            InstEffect::StoreOther { can_trap: _ } => {
                self.other = inst.into();
            }
        }
    }

    /// Record every store that the given instruction can observe into
    /// `observed`.
    ///
    /// This reads the state as of just before the instruction, so it must be
    /// called before `update` for the given instruction.
    fn observe_inst(&self, func: &Function, inst: Inst, observed: &mut FxHashMap<Inst, Observer>) {
        match classify(func, inst) {
            InstEffect::Fence => {
                // A fence can observe every region, so every store we are
                // currently tracking becomes observed.
                for (_region, slot) in self.regions.iter() {
                    observe(func, observed, *slot, inst);
                }
                observe(func, observed, self.other, inst);

                // NB: `self.last_fence` is *not* observed here.
            }

            InstEffect::Trap => self.observe_others(func, observed, None, inst),

            InstEffect::Store { region, can_trap } => {
                observe(func, observed, self.regions[region], inst);

                // If this store can trap, then we need to observe all other
                // alias regions, to ensure that their state is preserved in the
                // case that this store traps (similar to the `InstEffect::Trap`
                // handling above).
                //
                // This prevents removing the first store in the following
                // snippet, for example:
                //
                //     store notrap region0 v0, v3+8
                //     store user42 region1 v1, v4+16
                //     store notrap region0 v2, v3+8
                //
                //     ==/==>
                //
                //     store user42 region1 v1, v4+16
                //     store notrap region0 v2, v3+8
                //
                // Removing it would be invalid because it drops a memory store
                // to `v3+8` that would otherwise have been performed when
                // writing to `v4+16` traps.
                //
                // On the other hand, if it cannot trap, then we need to observe
                // all the regions whose last-store *can* trap so that we don't
                // allow a non-trapping store to effectively be moved ahead of a
                // trapping store:
                //
                //     store user42 region0 v0, v3+8
                //     store notrap region1 v1, v4+16
                //     store user42 region0 v2, v3+8
                //
                //     ==/==>
                //
                //     store notrap region1 v1, v4+16
                //     store user42 region0 v2, v3+8
                //
                // In this case, removing the first store would mean that when
                // writing to `v3+8` traps, we would incorrectly store to
                // `v4+16`, when we otherwise wouldn't have.
                if can_trap {
                    self.observe_others(func, observed, Some(region), inst);
                } else {
                    self.observe_trapping_others(func, observed, Some(region), inst);
                }
            }

            InstEffect::StoreOther { can_trap } => {
                observe(func, observed, self.other, inst);
                if can_trap {
                    self.observe_others(func, observed, None, inst);
                } else {
                    self.observe_trapping_others(func, observed, None, inst);
                }
            }

            InstEffect::Observes(AliasRegionsObserved::All) => {
                self.observe_others(func, observed, None, inst)
            }
            InstEffect::Observes(AliasRegionsObserved::Just(region)) => {
                observe(
                    func,
                    observed,
                    self.last_store_for_region(Some(region)),
                    inst,
                );
                observe(func, observed, self.last_fence, inst);
            }
            InstEffect::Observes(AliasRegionsObserved::Other) => {
                observe(func, observed, self.last_store_for_region(None), inst);
            }
            InstEffect::Observes(AliasRegionsObserved::None) => {}
        }
    }

    /// Mark the last store to every named region except for `excluding` (if
    /// given), as well as the "other" region and the last fence, as observed.
    ///
    /// `None` excludes nothing. [`Self::observe_trapping_others`] uses the
    /// other convention, where `None` means the "other" region.
    fn observe_others(
        &self,
        func: &Function,
        observed_stores: &mut FxHashMap<Inst, Observer>,
        excluding: Option<AliasRegion>,
        observer: Inst,
    ) {
        for (region, slot) in self.regions.iter() {
            if excluding.is_none_or(|r| r != region) {
                observe(func, observed_stores, *slot, observer);
            }
        }
        observe(func, observed_stores, self.other, observer);
        observe(func, observed_stores, self.last_fence, observer);
    }

    /// Mark the last store to every region whose last store can trap, except
    /// for `excluding`, as observed.
    ///
    /// `excluding == None` is the implicit "other" region: every named region
    /// is considered and `other` is not. A `Some` region is skipped, and
    /// `other` is still considered. The last fence is always considered.
    ///
    /// This is not the same convention as [`Self::observe_others`], where
    /// `None` excludes nothing.
    fn observe_trapping_others(
        &self,
        func: &Function,
        observed_stores: &mut FxHashMap<Inst, Observer>,
        excluding: Option<AliasRegion>,
        observer: Inst,
    ) {
        let can_trap = |slot: LastStore| {
            slot.inst()
                .is_some_and(|s| func.dfg.insts[s].memflags_trap_code(&func.dfg).is_some())
        };

        for (region, slot) in self.regions.iter() {
            if excluding.is_none_or(|r| r != region) && can_trap(*slot) {
                observe(func, observed_stores, *slot, observer);
            }
        }
        if excluding.is_some() && can_trap(self.other) {
            observe(func, observed_stores, self.other, observer);
        }
        if can_trap(self.last_fence) {
            observe(func, observed_stores, self.last_fence, observer);
        }
    }

    /// Get the last store to `region`.
    ///
    /// `None` selects the implicit disjoint "other" region used by regionless
    /// accesses. A slot that is still [`LastStore::NoStore`] falls back to the
    /// last fence, which is what last (may have) written it.
    fn last_store_for_region(&self, region: Option<AliasRegion>) -> LastStore {
        let last_store = match region {
            Some(r) => self.regions[r],
            None => self.other,
        };
        match last_store {
            // Nothing has written this region since the last fence, so the
            // fence is what last (may have) written it.
            LastStore::NoStore => self.last_fence,
            slot => slot,
        }
    }

    /// Get the contents of `inst`'s own alias region's slot, without falling
    /// back to the last fence.
    ///
    /// Regionless stores use the implicit `other` slot. Returns `None` for
    /// instructions with neither a named region nor a regionless store slot.
    fn raw_region_slot(&self, func: &Function, inst: Inst) -> Option<LastStore> {
        if let Some(region) = func.dfg.insts[inst].alias_region(&func.dfg) {
            return Some(self.regions[region]);
        }
        if func.dfg.insts[inst].opcode().can_store() {
            return Some(self.other);
        }
        None
    }

    /// Roll this state back to the last-store information from just before
    /// `dead`, which is a store being removed from the function by dead-store
    /// elimination.
    ///
    /// `prev_region_slot` must be what `dead`'s own alias-region slot held
    /// immediately before `dead` overwrote it, as recorded by
    /// `raw_region_slot` when `dead` itself was processed (that is, it must not
    /// be the last-fence fallback).
    ///
    /// Restores `dead`'s own slot (named region or disjoint `other`).
    fn undo_store(&mut self, func: &Function, dead: Inst, prev_region_slot: LastStore) {
        debug_assert!(func.dfg.insts[dead].opcode().can_store());

        if let Some(region) = func.dfg.insts[dead].alias_region(&func.dfg) {
            if self.regions[region] == dead.into() {
                self.regions[region] = prev_region_slot;
            }
            return;
        }

        if self.other == dead.into() {
            self.other = prev_region_slot;
        }
    }

    /// Get the last store to the given `inst`'s alias region.
    fn get_last_store(&self, func: &Function, inst: Inst) -> LastStore {
        if let Some(memflags) = func.dfg.insts[inst].memflags() {
            return self.last_store_for_region(func.dfg.mem_flags[memflags].alias_region());
        }

        let opcode = func.dfg.insts[inst].opcode();
        if opcode.can_load() || opcode.can_store() {
            inst.into()
        } else {
            LastStore::NoStore
        }
    }

    /// Meet `self` with `rhs`, placing the result in `self`.
    ///
    /// Returns `true` if `self` changed, `false` otherwise.
    fn meet_from(&mut self, rhs: &LastStores) -> bool {
        // NB: Destructure to make sure we don't accidentally forget a
        // field.
        let LastStores {
            regions,
            other,
            last_fence,
        } = self;

        let mut changed = false;

        let mut meet = |a: &mut LastStore, b: LastStore| {
            let new = LastStore::meet(*a, b);
            changed |= new != *a;
            *a = new;
        };

        let max_len = core::cmp::max(regions.keys().len(), rhs.regions.keys().len());
        for i in 0..max_len {
            let region = AliasRegion::new(i);
            meet(&mut regions[region], rhs.regions[region]);
        }

        meet(other, rhs.other);
        meet(last_fence, rhs.last_fence);

        changed
    }
}

/// The alias-analysis state as a walk over a single block advances it.
#[derive(Clone, Debug)]
pub struct MemoryState {
    /// The last store to each slot, as of the current program point.
    stores: LastStores,

    /// The token identifying this program point's extent.
    ///
    /// See `MemoryLoc::extent` for details.
    extent: u32,

    /// The current block we are walking.
    #[cfg(debug_assertions)]
    current_block: Block,
}

const NULL_EXTENT: u32 = 0;

/// A key identifying a unique memory location.
///
/// For the result of a load to be equivalent to the result of another load, or
/// the store data from a store, we need all of these fields to match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MemoryLoc {
    /// The last store to this location's alias region.
    last_store: LastStore,

    /// A token identifying the extent of our `LastStore`, since
    /// `LastStore::Unknown` is only valid relative to its last control-flow
    /// join point.
    ///
    /// For `LastStore::Unknown`, the token distinguishes unknown memory versions
    /// at different control-flow joins. Named regions can retain their token
    /// across a join when no path from the immediate dominator's exit writes
    /// the region and its effective last-store state agrees with the join's
    /// initial fixpoint snapshot. Otherwise, the region gets a fresh token.
    /// Different tokens do not imply different bytes, only that equivalence
    /// has not been established. Reusing a value still requires the full key
    /// to match and the known value's definition to dominate its use.
    ///
    /// This is necessary because on one hand, we need `LastStore::Unknown` to
    /// be a single bottom value so that `LastStore` and `LastStores` are proper
    /// lattices, but on the other hand we need identity to differentiate
    /// between instances of `LastStore::Unknown` to prevent, e.g., unsoundly
    /// store-to-load forwarding from a store in one control-flow join point to
    /// a load at a different control-flow join point.
    ///
    /// Extent is computed incrementally in `AliasAnalysis::push_scope`.
    extent: u32,

    /// The dynamic part of this memory location's address.
    address: Value,

    /// The static part of this memory location's address.
    offset: Offset32,

    /// The type being accessed at this memory location.
    ty: Type,

    /// We keep the *opcode* of the instruction that produced the
    /// value we record at this key if the opcode is anything other
    /// than an ordinary load or store. This is needed when we
    /// consider loads that extend the value: e.g., an 8-to-32
    /// sign-extending load will produce a 32-bit value from an 8-bit
    /// value in memory, so we can only reuse that (as part of RLE)
    /// for another load with the same extending opcode.
    ///
    /// We could improve the transform to insert explicit extend ops
    /// in place of extending loads when we know the memory value, but
    /// we haven't yet done this.
    extending_opcode: Option<Opcode>,

    /// The byte order of this access, as explicitly specified in its memory
    /// flags, or `None` when the access uses the target's native byte order.
    ///
    /// Without this, two accesses to the same address that disagree about byte
    /// order would share a key, and we would happily forward a value from one
    /// to the other, dropping the byte swap that the mismatch implies.
    ///
    /// We only record the *explicit* byte order here, rather than resolving
    /// `None` to the target's native byte order. This keeps the pass
    /// independent of the target, but does mean we never share a key between an
    /// access that spells out the native byte order and one that leaves it
    /// implicit. That scenario leads to missed optimizations, never
    /// miscompiles, and is exceedingly rare, so we deem the trade off worth it
    /// for simplicity.
    endianness: Option<Endianness>,
}

/// What is known to be in memory at an associated `MemoryLoc`.
#[derive(Clone, Copy, Debug)]
struct KnownValue {
    /// The value held at the associated `MemoryLoc`.
    value: Value,

    /// The instruction that produced `value`: either the load that read it out
    /// of memory or the store that wrote it there.
    ///
    /// Kept around for quick dominance checks.
    def_inst: Inst,

    /// When this entry was created by a store to a particular alias region,
    /// whatever that region's last-store slot held just *before* `def_inst`
    /// overwrote it, as given by `LastStores::raw_region_slot`.
    ///
    /// `None` means either the entry was created by a load or by a store with
    /// no alias region. Neither will ever undo `LastStores` state.
    ///
    /// `Some(slot)` contains the alias region slot's previous value, so that it
    /// can be restored if `def_inst` is a dead store that gets eliminated.
    prev_region_slot: Option<LastStore>,
}

/// The result of processing an instruction through alias analysis.
pub enum OptResult {
    /// No optimization applied.
    None,
    /// A redundant load; alias its result to this value.
    AliasedLoad(Value),
    /// An idempotent store; remove it.
    IdempotentStore,
    /// We determined that an instruction is a dead store and its memory write
    /// cannot be observed.
    DeadStore {
        /// The store instruction that is dead.
        dead: Inst,
        /// The other store instruction that makes the previous instruction
        /// dead.
        overwriter: Inst,
    },
}

/// An alias-analysis pass.
pub struct AliasAnalysis<'a> {
    /// The domtree for the function.
    domtree: &'a DominatorTree,

    /// The post-dominator tree for the function.
    ///
    /// This is computed lazily, on the first cross-block dead-store candidate,
    /// because it is only ever consulted by dead-store elimination and only for
    /// candidates whose two stores live in different blocks (because we can
    /// easily test post-domination without building a post-dominator tree when
    /// the two instructions are in the same block). The majority of functions
    /// have no such dead-store candidates, so building it eagerly for every
    /// function is a waste.
    post_dom_tree: Option<PostDominatorTree>,

    /// The set of store instructions that some other instruction can observe,
    /// and which therefore cannot be eliminated as dead stores.
    ///
    /// Unlike the last-store state in `block_input`, this is *not* flow
    /// sensitive: a store is either observable somewhere in the function or it
    /// is not.
    observed_stores: FxHashMap<Inst, Observer>,

    /// Input state to a basic block.
    block_input: FxHashMap<Block, LastStores>,

    /// Known memory-value equivalences.
    ///
    /// This is the result of the analysis: a mapping from a memory location to
    /// its known value.
    mem_values: FxHashMap<MemoryLoc, KnownValue>,

    /// The scopes currently on the dominator-tree path we are walking.
    scopes: SmallVec<[Scope; 8]>,

    /// Counter for minting fresh extent tokens.
    next_extent: u32,

    /// Regions written by each block before optimization, so eliminated stores
    /// remain conservatively accounted for. `None` means a fence can clobber
    /// every region.
    block_clobbers: SecondaryMap<Block, Option<FxHashSet<AliasRegion>>>,

    /// Reusable set of regions written along the paths being searched.
    clobbers_scratch: FxHashSet<AliasRegion>,
    pending_scratch: SmallVec<[Block; 8]>,
    visited_scratch: FxHashSet<Block>,
}

/// One block's scope on the dominator-tree path currently being walked.
struct Scope {
    /// The block whose scope this is.
    block: Block,

    /// The extent token for this scope.
    ///
    /// See `MemoryLoc::extent` for details.
    extent: u32,

    /// Per-region tokens inherited by children; see `MemoryLoc::extent`.
    region_extents: SecondaryMap<AliasRegion, u32>,

    /// This block's last-store state on exit, once we have finished walking its
    /// instructions.
    ///
    /// This is `None` between `push_scope` and `finish_scope`, and `Some` from
    /// `finish_scope` until this scope is popped. Therefore it is always `Some`
    /// for every scope strictly below the top of the stack, since we always
    /// finish a block before descending into any of its dominator-tree
    /// children.
    exit_state: Option<LastStores>,
}

impl<'a> AliasAnalysis<'a> {
    /// Perform an alias analysis pass.
    pub fn new(func: &Function, domtree: &'a DominatorTree) -> AliasAnalysis<'a> {
        trace!("alias analysis input is:\n{func:?}");
        assert!(domtree.is_valid());

        let block_clobbers = func
            .layout
            .blocks()
            .map(|block| {
                let mut regions = FxHashSet::default();
                for inst in func.layout.block_insts(block) {
                    match classify(func, inst) {
                        InstEffect::Fence => return (block, None),
                        InstEffect::Store { region, .. } => {
                            regions.insert(region);
                        }
                        _ => {}
                    }
                }
                (block, Some(regions))
            })
            .collect();

        let mut analysis = AliasAnalysis {
            domtree,
            post_dom_tree: None,
            observed_stores: FxHashMap::default(),
            block_input: FxHashMap::default(),
            mem_values: FxHashMap::default(),
            scopes: SmallVec::new(),
            next_extent: 0,
            block_clobbers,
            clobbers_scratch: FxHashSet::default(),
            pending_scratch: SmallVec::new(),
            visited_scratch: FxHashSet::default(),
        };

        analysis.compute_block_input_states(func);
        analysis.verify_fixpoint(func);
        analysis.compute_observed_stores(func);

        analysis
    }

    /// Does `overwriter` post-dominate `maybe_dead`?
    ///
    /// That is, does every path from `maybe_dead` out of the function pass
    /// through `overwriter`? Used as part of deciding whether `maybe_dead` is
    /// truly a dead store.
    fn post_dominates_maybe_dead_store(
        &mut self,
        func: &Function,
        cfg: &ControlFlowGraph,
        overwriter: Inst,
        maybe_dead: Inst,
    ) -> bool {
        let (Some(overwriter_block), Some(maybe_dead_block)) = (
            func.layout.inst_block(overwriter),
            func.layout.inst_block(maybe_dead),
        ) else {
            return false;
        };

        // When our instructions are in the same block, we do not need to
        // force computation of the whole post-dominator tree: `overwriter`
        // post-dominates `maybe_dead` iff `overwriter` is at or after
        // `maybe_dead`.
        if overwriter_block == maybe_dead_block {
            return func.layout.pp_cmp(overwriter, maybe_dead) != Ordering::Less;
        }

        self.post_dom_tree
            .get_or_insert_with(|| PostDominatorTree::with_cfg(cfg))
            .post_dominates(overwriter, maybe_dead, &func.layout)
    }

    fn compute_block_input_states(&mut self, func: &Function) {
        let entry = func.layout.entry_block().unwrap();
        self.block_input.insert(entry, LastStores::default());

        // Seed the worklist in reverse post-order (well, post order, but
        // visited in reverse due to popping). This visits a block's
        // predecessors before the block itself, which minimizes the number of
        // times we need to reprocess a block to reach the fixed point (ignoring
        // backedges).
        let mut queue = self.domtree.cfg_postorder().to_vec();
        let mut queue_set: FxHashSet<Block> = queue.iter().copied().collect();

        while let Some(block) = queue.pop() {
            queue_set.remove(&block);

            let Some(mut state) = self.block_input.get(&block).cloned() else {
                // Nothing has propagated into this block yet, so there is
                // nothing to propagate out of it. If/when some predecessor gets
                // state to propagate to this block, it will be re-enqueued.
                continue;
            };

            trace!("analyzing {block:?}");
            trace!("    initial block state = {state:?}");

            for inst in func.layout.block_insts(block) {
                trace!("    analyzing {inst:?}: {}", func.dfg.display_inst(inst));
                state.update(func, inst);
                trace!("    updated state = {state:?}");
            }

            visit_block_succs(func, block, |_inst, succ, _from_table| {
                let updated = match self.block_input.get_mut(&succ) {
                    Some(succ_state) => succ_state.meet_from(&state),
                    None => {
                        self.block_input.insert(succ, state.clone());
                        true
                    }
                };

                if updated && queue_set.insert(succ) {
                    queue.push(succ);
                }
            });
        }
    }

    /// Assert that `self.block_input` really is a fixed point.
    ///
    /// This should help catch regressions that don't result in miscompiles,
    /// only worse codegen and/or order-dependent results, both of which are
    /// otherwise hard to test against in filetests.
    fn verify_fixpoint(&self, func: &Function) {
        if !cfg!(debug_assertions) {
            return;
        }

        let entry = func.layout.entry_block().unwrap();

        let mut expected = FxHashMap::default();
        expected.insert(entry, LastStores::default());

        // Note that iterating through this hash map gives us ~nondeterministic
        // block ordering -- but that shouldn't matter if we _actually_ computed
        // an order-independent result! This is a convenient little foil to our
        // worklist's deterministic ordering.
        for (&block, input) in &self.block_input {
            // Compute the output state for this block.
            let mut state = input.clone();
            for inst in func.layout.block_insts(block) {
                state.update(func, inst);
            }

            // Meet that output state with the input state of each of this
            // block's successors.
            visit_block_succs(func, block, |_inst, succ, _from_table| {
                match expected.get_mut(&succ) {
                    Some(succ_state) => {
                        succ_state.meet_from(&state);
                    }
                    None => {
                        expected.insert(succ, state.clone());
                    }
                }
            });
        }

        // Our expected results should match our actual results.
        for (&block, input) in &self.block_input {
            assert_eq!(
                expected.get(&block),
                Some(input),
                "last-store analysis did not reach a fixpoint at {block}",
            );
        }
        assert_eq!(
            expected.len(),
            self.block_input.len(),
            "last-store analysis and its verifier disagree on which blocks are reachable",
        );
    }

    /// The single reachable predecessor of `block`, if it has exactly one.
    ///
    /// Returns `None` both when `block` has two or more distinct reachable
    /// predecessors and when it has none at all.
    fn single_reachable_pred(&self, cfg: &ControlFlowGraph, block: Block) -> Option<Block> {
        let mut preds = cfg
            .pred_iter(block)
            .map(|pred| pred.block)
            // Skip unreachable predecessors. Our fixpoint never propagates
            // state out of them.
            .filter(|pred| self.block_input.contains_key(pred));
        let first = preds.next()?;
        preds.all(|pred| pred == first).then_some(first)
    }

    /// Compute the set of stores that some instruction in this function can
    /// observe.
    ///
    /// This is deliberately not folded into the last-store fixpoint. While that
    /// fixpoint iterates, a slot can transiently name a store that the final
    /// solution does not, and observing it would make the resulting
    /// observed-stores set depend on the order in which the worklist visited
    /// blocks. Instead we walk the function once, in layout order, over the
    /// solved fixpoint.
    fn compute_observed_stores(&mut self, func: &Function) {
        let mut observed_stores = FxHashMap::default();

        for block in func.layout.blocks() {
            // Ignore unreachable blocks.
            if !self.block_input.contains_key(&block) {
                continue;
            }

            // Compute this block's final state.
            let mut state = self.block_input_stores(block);
            for inst in func.layout.block_insts(block) {
                state.observe_inst(func, inst, &mut observed_stores);
                state.update(func, inst);
            }

            visit_block_succs(func, block, |branch, succ, _from_table| {
                // A loop between a maybe-dead store and its overwriter might
                // never terminate, but if the maybe-dead store traps, then we
                // need to preserve that rather than rewrite the program to
                // infinite loop. Therefore, we observe every store in
                // `LastStores` on retreating edges.
                if self.domtree.is_retreating_edge(block, succ) {
                    state.observe_others(func, &mut observed_stores, None, branch);
                    return;
                }

                // When a predecessor and successor disagree on the last store
                // to a region, we need to mark the predecessor's last store as
                // observed, so that dead-store elimination cannot remove it.
                let succ_input = self
                    .block_input
                    .get(&succ)
                    .expect("successors of a reachable block are reachable");

                let observer = func.layout.block_insts(succ).next().unwrap();

                let max_len =
                    core::cmp::max(state.regions.keys().len(), succ_input.regions.keys().len());
                for i in 0..max_len {
                    let region = AliasRegion::new(i);
                    if succ_input.regions[region] == LastStore::Unknown {
                        observe(func, &mut observed_stores, state.regions[region], observer);
                    }
                }

                if succ_input.last_fence == LastStore::Unknown {
                    observe(func, &mut observed_stores, state.last_fence, observer);
                }
            });
        }

        trace!("final observed_stores = {observed_stores:#?}");
        self.observed_stores = observed_stores;
    }

    /// Get the extent token to key a `MemoryLoc` on for a memory-access instruction.
    fn extent_for(&self, state: &MemoryState, func: &Function, inst: Inst) -> u32 {
        match state.stores.get_last_store(func, inst) {
            // Each of these already names a version of memory all on its own,
            // function wide, and so doesn't need an additional extent token.
            LastStore::NoStore | LastStore::Inst(_) => NULL_EXTENT,

            // This one, on the other hand, only names a version of memory
            // relative to the control-flow join that lost track of it.
            LastStore::Unknown => {
                debug_assert_ne!(state.extent, NULL_EXTENT);
                let scope = self.scopes.last().expect("active alias-analysis scope");
                func.dfg.insts[inst]
                    .alias_region(&func.dfg)
                    .map_or(state.extent, |region| scope.region_extents[region])
            }
        }
    }

    /// Get the solved last-store state on entry to the given block.
    fn block_input_stores(&self, block: Block) -> LastStores {
        match self.block_input.get(&block) {
            Some(input) => input.clone(),
            None => LastStores::default(),
        }
    }

    /// Regions written on paths from `dominator`'s exit to `block`'s entry.
    /// Return `false` if a fence or missing effects prevent proving which regions
    /// are untouched. Also give up after 64 blocks to bound the analysis cost.
    fn clobbers_since(
        &self,
        cfg: &ControlFlowGraph,
        block: Block,
        dominator: Block,
        clobbers: &mut FxHashSet<AliasRegion>,
        pending: &mut SmallVec<[Block; 8]>,
        visited: &mut FxHashSet<Block>,
    ) -> bool {
        debug_assert!(clobbers.is_empty());
        debug_assert!(pending.is_empty());
        debug_assert!(visited.is_empty());
        pending.extend(cfg.pred_iter(block).map(|p| p.block));
        while let Some(pred) = pending.pop() {
            if pred == dominator || !self.block_input.contains_key(&pred) || !visited.insert(pred) {
                continue;
            }
            if visited.len() > 64 {
                return false;
            }
            let Some(Some(regions)) = self.block_clobbers.get(pred) else {
                return false;
            };
            clobbers.extend(regions.iter().copied());
            pending.extend(cfg.pred_iter(pred).map(|p| p.block));
        }
        true
    }

    /// Compute region tokens for a new extent, inheriting unchanged regions when safe.
    fn compute_region_extents(
        &mut self,
        cfg: &ControlFlowGraph,
        block: Block,
        stores: &LastStores,
        extent: u32,
    ) -> SecondaryMap<AliasRegion, u32> {
        let mut region_extents = SecondaryMap::with_default(extent);
        let mut clobbers = core::mem::take(&mut self.clobbers_scratch);
        let mut pending = core::mem::take(&mut self.pending_scratch);
        let mut visited = core::mem::take(&mut self.visited_scratch);
        clobbers.clear();
        pending.clear();
        visited.clear();
        if let Some(parent) = self.scopes.last() {
            let parent_stores = parent.exit_state.as_ref().expect("finished parent scope");
            // The parent's and join's fence states must match.
            // The parent must have an Unknown version.
            // The path search must identify the regions that may be written.
            if parent_stores.last_fence == stores.last_fence
                && (parent_stores.last_fence == LastStore::Unknown
                    || parent_stores
                        .regions
                        .iter()
                        .any(|(_, slot)| *slot == LastStore::Unknown))
                && self.clobbers_since(
                    cfg,
                    block,
                    parent.block,
                    &mut clobbers,
                    &mut pending,
                    &mut visited,
                )
            {
                region_extents = parent.region_extents.clone();
                for &region in &clobbers {
                    region_extents[region] = extent;
                }
                let len = parent_stores
                    .regions
                    .keys()
                    .len()
                    .max(stores.regions.keys().len());
                for i in 0..len {
                    let region = AliasRegion::new(i);
                    if parent_stores.last_store_for_region(Some(region))
                        != stores.last_store_for_region(Some(region))
                    {
                        region_extents[region] = extent;
                    }
                }
            }
        }
        self.clobbers_scratch = clobbers;
        self.pending_scratch = pending;
        self.visited_scratch = visited;
        region_extents
    }

    /// Enter the given block's scope, getting its initial memory state.
    ///
    /// Callers must walk the dominator tree in pre-order, entering each block's
    /// scope on the way down and calling `pop_scope` before moving on to any
    /// block that this one does not dominate.
    pub fn push_scope(&mut self, cfg: &ControlFlowGraph, block: Block) -> MemoryState {
        debug_assert!(cfg.is_valid());
        debug_assert_eq!(
            self.domtree.idom(block),
            self.scopes.last().map(|s| s.block),
            "`push_scope` must be called in dominator-tree pre-order",
        );

        // A block with exactly one reachable predecessor sees exactly the
        // memory that its predecessor left behind.
        let only_pred = self.single_reachable_pred(cfg, block);

        let (stores, extent, region_extents) = match (only_pred, self.scopes.last()) {
            // With exactly one reachable predecessor, this block's entry state
            // is exactly that predecessor's exit state, which we just finished
            // computing and is strictly more precise than the `block_input`
            // snapshot: that snapshot describes the pre-optimization function,
            // and so it can still name dead stores we have since eliminated.
            //
            // And, because it sees exactly the predecessor's memory state, it
            // also continues that predecessor's extent.
            (Some(only_pred), Some(parent)) if parent.block == only_pred => {
                // A sole predecessor must be this block's immediate dominator.
                // Since the scope stack is all of our ordered dominators, and
                // because no other dominator sits between a block and its
                // immediate dominator, the top of the scope stack is both this
                // block's sole predecessor and immediate dominator.
                debug_assert_eq!(self.domtree.idom(block), Some(parent.block));

                let stores = parent
                    .exit_state
                    .as_ref()
                    .expect("`finish_scope` is always called before descending into a child scope")
                    .clone();
                (stores, parent.extent, parent.region_extents.clone())
            }

            // Anything else (e.g. a control-flow join, the entry block) falls
            // back to the initial fixpoint's snapshot, and begins a new extent.
            _ => {
                self.next_extent += 1;
                let extent = self.next_extent;
                let stores = self.block_input_stores(block);
                let region_extents = self.compute_region_extents(cfg, block, &stores, extent);
                (stores, extent, region_extents)
            }
        };

        self.scopes.push(Scope {
            block,
            extent,
            region_extents,
            exit_state: None,
        });

        MemoryState {
            stores,
            extent,
            #[cfg(debug_assertions)]
            current_block: block,
        }
    }

    /// Record the given block's exit state, so that a successor for which it is
    /// the sole predecessor can inherit that state.
    ///
    /// Callers must call this exactly once per `push_scope`, after walking the
    /// block's instructions and before visiting any of its dominator-tree
    /// children.
    pub fn finish_scope(&mut self, block: Block, state: MemoryState) {
        let scope = self
            .scopes
            .last_mut()
            .expect("`finish_scope` without a matching `push_scope`");

        debug_assert_eq!(
            scope.block, block,
            "`finish_scope` must be called on the block most recently passed to `push_scope`",
        );

        #[cfg(debug_assertions)]
        debug_assert_eq!(state.current_block, block);

        debug_assert!(
            scope.exit_state.is_none(),
            "`finish_scope` must be called at most once per `push_scope`",
        );

        scope.exit_state = Some(state.stores);
    }

    /// Leave the scope of the block most recently passed to `push_scope`.
    pub fn pop_scope(&mut self) {
        self.scopes
            .pop()
            .expect("`pop_scope` without a matching `push_scope`");
    }

    /// Process one instruction.
    ///
    /// Must be invoked in program order within a block.
    pub fn process_inst(
        &mut self,
        func: &mut Function,
        cfg: &ControlFlowGraph,
        state: &mut MemoryState,
        inst: Inst,
    ) -> OptResult {
        trace!(
            "process_inst: {inst}: {}\n\twith last stores: {state:?}",
            func.dfg.display_inst(inst),
        );

        #[cfg(debug_assertions)]
        debug_assert_eq!(func.layout.inst_block(inst), Some(state.current_block));

        let result = if is_volatile_access(func, inst) {
            // A volatile access is never removed, never replaced by a known
            // value, and never the source of one: skip straight to updating the
            // last-store state, where it acts as a fence.
            trace!("  --> volatile access: leaving it alone");
            OptResult::None
        } else if let Some((address, offset, ty)) = inst_addr_offset_type(func, inst) {
            let address = func.dfg.resolve_aliases(address);
            let opcode = func.dfg.insts[inst].opcode();

            if opcode.can_store() {
                let store_data = inst_store_data(func, inst).unwrap();
                let store_data = func.dfg.resolve_aliases(store_data);

                let last_store = state.stores.get_last_store(func, inst);

                // Check whether this store makes the last store dead.
                if let LastStore::Inst(last_store) = last_store {
                    // A store can only be dead when unobserved or only observed
                    // by its overwriter.
                    if self.observed_stores.get(&last_store).is_none_or(|o| *o == Observer::One(inst))
                        // This instruction doesn't make the last
                        // store dead if it itself is the last store.
                        && inst != last_store
                        // The last store isn't dead if this
                        // instruction is a fetch-add or something
                        // like that, as these instructions first load
                        // from (and therefore observe) memory before
                        // storing to it.
                        && !func.dfg.insts[inst].opcode().can_load()
                        // A store with memory fence semantics (such as an
                        // atomic store) is observable by other threads, so it
                        // can never be eliminated.
                        && !has_memory_fence_semantics(func.dfg.insts[last_store].opcode())
                        // Nor can a volatile store, which must happen exactly as
                        // written.
                        && !is_volatile_access(func, last_store)
                        // `last_store` must really be a store that
                        // writes exactly the bytes this store
                        // overwrites (same region, address, offset,
                        // type, and width).
                        && fully_overwrites(func, last_store, inst, address, offset, ty)
                        // The last store is only dead if all paths out of the
                        // function from it go through this instruction.
                        && self.post_dominates_maybe_dead_store(func, cfg, inst, last_store)
                    {
                        trace!(
                            "  --> discovered dead store at {last_store}: {}",
                            func.dfg.display_inst(last_store)
                        );
                        // The dead store is about to be removed from the
                        // layout, so drop its entry from `mem_values`. This
                        // maintains the invariant that `mem_values` only ever
                        // references instructions that are still in the layout.
                        //
                        // NB: the entry we are looking for was keyed on the
                        // *dead* store's byte order, which `fully_overwrites`
                        // does not require to match this store's byte order.
                        // Everything else in the key does have to match, so we
                        // can take it from this store.
                        let dead_slot = LastStore::Inst(last_store);
                        let dead_loc = MemoryLoc {
                            last_store: dead_slot,
                            extent: NULL_EXTENT,
                            address,
                            offset,
                            ty,
                            extending_opcode: get_ext_opcode(opcode),
                            endianness: get_endianness(func, last_store),
                        };
                        let dead_entry = self.mem_values.remove(&dead_loc);

                        // Roll our last-store state back to just before the
                        // dead store, so that `state` describes memory as if
                        // the dead store had never happened.
                        //
                        // Our callers remove the dead store from the layout and
                        // then reprocess this overwriting store. Without the
                        // rollback, that reprocessing keys its `mem_values`
                        // lookup on the instruction we just removed, finds
                        // nothing, and so fails to notice that the overwriter
                        // has now become an idempotent store. Chains like
                        //
                        //     v1 = load.i32 region0 v0
                        //     store region0 v2, v0  ;; dead
                        //     store region0 v1, v0  ;; idempotent, once the
                        //                           ;; dead store is gone
                        //
                        // would then need a whole additional pass over the
                        // function to collapse each link.
                        //
                        // A missing entry means we have no previous version to
                        // roll back to, and simply don't: either we never
                        // processed the dead store as a store in this pass (it
                        // can come from a precomputed `block_input` snapshot,
                        // for a predecessor block we have not walked yet).
                        if let Some(prev) = dead_entry
                            .filter(|e| self.domtree.dominates(e.def_inst, inst, &func.layout))
                            .and_then(|e| e.prev_region_slot)
                        {
                            state.stores.undo_store(func, last_store, prev);
                        }

                        return OptResult::DeadStore {
                            dead: last_store,
                            overwriter: inst,
                        };
                    }
                }

                let check_loc = MemoryLoc {
                    last_store,
                    extent: self.extent_for(state, func, inst),
                    address,
                    offset,
                    ty,
                    extending_opcode: get_ext_opcode(opcode),
                    endianness: get_endianness(func, inst),
                };
                if let Some(KnownValue {
                    def_inst,
                    value: known_value,
                    ..
                }) = self.mem_values.get(&check_loc).cloned()
                {
                    // Check for idempotent stores, where we are
                    // storing the exact same value back to a location
                    // that already has that value.
                    if known_value == store_data
                        // We cannot remove this store unless all control-flow
                        // paths leading to it go through the original store
                        // instruction.
                        && self.domtree.dominates(def_inst, inst, &func.layout)
                        // An atomic store still publishes its value to other
                        // threads and orders the accesses around it, even when
                        // the bytes do not change.
                        && !has_memory_fence_semantics(opcode)
                    {
                        trace!("  --> idempotent store of {store_data} to loc {check_loc:?}");

                        if let LastStore::Inst(last_store) = last_store {
                            // We are removing this idempotent store in favor of
                            // the original, so if this idempotent store was
                            // observed, then the original must now be observed
                            // as well.
                            if let Some(observer) = self.observed_stores.get(&inst).copied() {
                                let entry =
                                    self.observed_stores.entry(last_store).or_insert(observer);
                                *entry = Observer::meet(*entry, observer);
                                trace!("    observed_stores[{last_store:?}] = {entry:?}");
                            }

                            // And if the `last_store` has a trap code but this
                            // one doesn't, then we need to additionally mark it
                            // as observed by many because a later non-trapping
                            // store can observe whether or not it trapped.
                            let trap_code =
                                |i: Inst| func.dfg.insts[i].memflags_trap_code(&func.dfg);
                            if trap_code(inst).is_none()
                                && trap_code(last_store).is_some()
                                && func.dfg.insts[last_store].opcode().can_store()
                            {
                                self.observed_stores.insert(last_store, Observer::Many);
                                trace!("    observed_stores[{last_store:?}] = Many");
                            }
                        }

                        return OptResult::IdempotentStore;
                    }
                }

                // Otherwise, update our state to reflect this store.
                let this_store = LastStore::Inst(inst);
                let mem_loc = MemoryLoc {
                    last_store: this_store,
                    extent: NULL_EXTENT,
                    address,
                    offset,
                    ty,
                    extending_opcode: get_ext_opcode(opcode),
                    endianness: get_endianness(func, inst),
                };
                trace!("  --> updating known values in memory: {mem_loc:?} = {store_data}");
                self.mem_values.insert(
                    mem_loc,
                    KnownValue {
                        def_inst: inst,
                        value: store_data,
                        // NB: we use the raw region slot, without the
                        // last-fence fallback, because we don't want to move an
                        // instruction without a region into a region slot on
                        // DSE rollback.
                        prev_region_slot: state.stores.raw_region_slot(func, inst),
                    },
                );

                OptResult::None
            } else if opcode.can_load() {
                let last_store = state.stores.get_last_store(func, inst);
                let load_result = func.dfg.inst_results(inst)[0];
                let mem_loc = MemoryLoc {
                    last_store,
                    extent: self.extent_for(state, func, inst),
                    address,
                    offset,
                    ty,
                    extending_opcode: get_ext_opcode(opcode),
                    endianness: get_endianness(func, inst),
                };
                trace!("  load with last_store at loc {mem_loc:?}");

                // Is there a Value already known to be stored
                // at this specific memory location?  If so,
                // we can alias the load result to this
                // already-known Value.
                //
                // Check if the definition dominates this
                // location; it might not, if it comes from a
                // load (stores will always dominate though if
                // their `last_store` survives through
                // meet-points to this use-site).
                let aliased = if let Some(KnownValue {
                    def_inst, value, ..
                }) = self.mem_values.get(&mem_loc).cloned()
                {
                    trace!("  see known value {value} from {def_inst}");
                    if self.domtree.dominates(def_inst, inst, &func.layout) {
                        trace!(
                            "  --> dominates; inserting value equivalence from {load_result} to {value}",
                        );
                        Some(value)
                    } else {
                        None
                    }
                } else {
                    None
                };

                // Otherwise, we can keep *this* load around
                // as a new equivalent value.
                if aliased.is_none() {
                    trace!("  --> inserting load result {load_result} at loc {mem_loc:?}");
                    self.mem_values.insert(
                        mem_loc,
                        KnownValue {
                            def_inst: inst,
                            value: load_result,
                            // A load does not advance the memory version, so
                            // there is no previous slot value to roll back to.
                            prev_region_slot: None,
                        },
                    );
                }

                match aliased {
                    Some(value) => {
                        // NB: Early return to skip the `state.update` below --
                        // store-to-load forwarding does not observe the store
                        // and its region and should not prevent the store from
                        // being dead-store eliminated.
                        return OptResult::AliasedLoad(value);
                    }
                    None => OptResult::None,
                }
            } else {
                OptResult::None
            }
        } else {
            OptResult::None
        };

        // `compute_observed_stores` walks the whole function up front, so
        // processing an instruction here must never turn up a store that it did
        // not already find.
        #[cfg(debug_assertions)]
        {
            let mut new_observations = FxHashMap::default();
            state.stores.observe_inst(func, inst, &mut new_observations);
            for observed in new_observations.keys() {
                debug_assert!(
                    self.observed_stores.contains_key(observed),
                    "`compute_observed_stores` should have already found all observed \
                     stores, but processing {inst} found that {observed} is observed",
                );
            }
        }

        state.stores.update(func, inst);

        result
    }

    /// Make a pass and update known-redundant loads to aliased
    /// values. We interleave the updates with the memory-location
    /// tracking because resolving some aliases may expose others
    /// (e.g. in cases of double-indirection with two separate chains
    /// of loads).
    pub fn compute_and_update_aliases(&mut self, func: &mut Function, cfg: &ControlFlowGraph) {
        let domtree = self.domtree;
        let mut pos = FuncCursor::new(func);

        let Some(entry) = pos.func.layout.entry_block() else {
            return;
        };

        // Marks a block we have not walked yet, or the point at which we are
        // done with everything a block dominates and must leave its scope.
        enum BlockStackEntry {
            Visit(Block),
            Pop,
        }

        // Walk the dominator tree in pre-order. Unreachable blocks are not in
        // the dominator tree, and are simply skipped.
        let mut stack = vec![BlockStackEntry::Visit(entry)];
        while let Some(top) = stack.pop() {
            let block = match top {
                BlockStackEntry::Pop => {
                    self.pop_scope();
                    continue;
                }
                BlockStackEntry::Visit(block) => block,
            };

            stack.push(BlockStackEntry::Pop);
            let mut state = self.push_scope(cfg, block);

            pos.goto_top(block);
            while let Some(inst) = pos.next_inst() {
                match self.process_inst(pos.func, cfg, &mut state, inst) {
                    OptResult::None => {}
                    OptResult::AliasedLoad(replaced_result) => {
                        let result = pos.func.dfg.inst_results(inst)[0];
                        pos.func.dfg.clear_results(inst);
                        pos.func.dfg.change_to_alias(result, replaced_result);
                        pos.remove_inst_and_step_back();
                    }
                    OptResult::IdempotentStore => {
                        pos.remove_inst_and_step_back();
                    }
                    OptResult::DeadStore {
                        dead,
                        overwriter: _,
                    } => {
                        assert!(
                            !matches!(pos.position(), CursorPosition::At(other) if dead == other)
                        );
                        pos.func.layout.remove_inst(dead);
                        // Step back so that we reprocess the overwriter. This
                        // lets us unwind chains of dead stores, one link at a
                        // time.
                        pos.prev_inst();
                    }
                }
            }

            self.finish_scope(block, state);

            let children = SmallVec::<[Block; 8]>::from_iter(domtree.children(block));
            stack.extend(children.into_iter().rev().map(BlockStackEntry::Visit));
        }
    }
}

/// Get the explicitly-specified byte order of the given memory access,
/// if any.
fn get_endianness(func: &Function, inst: Inst) -> Option<Endianness> {
    func.dfg.insts[inst]
        .memflags_data(&func.dfg)
        .and_then(|flags| flags.explicit_endianness())
}

fn get_ext_opcode(op: Opcode) -> Option<Opcode> {
    debug_assert!(op.can_load() || op.can_store());
    match op {
        Opcode::Load | Opcode::Store => None,
        _ => Some(op),
    }
}

/// Can `overwriter` make `maybe_dead` a dead store?
///
/// Only if `maybe_dead` is itself a store that writes exactly the
/// bytes `overwriter` overwrites: the same alias region, address,
/// offset, type, and store width (i.e. extending/truncating
/// opcode). Otherwise some (or all) of `maybe_dead`'s bytes may
/// remain observable after `overwriter` runs, and removing
/// `maybe_dead` would change the program's behavior.
///
/// `overwriter_addr` must already have had its value-aliases resolved
/// (as the caller does for the overwriter's address).
fn fully_overwrites(
    func: &Function,
    maybe_dead: Inst,
    overwriter: Inst,
    overwriter_addr: Value,
    overwriter_offset: Offset32,
    overwriter_ty: Type,
) -> bool {
    debug_assert!(!func.dfg.value_is_alias(overwriter_addr));

    let maybe_dead_opcode = func.dfg.insts[maybe_dead].opcode();

    // `maybe_dead` must really be a store (this rejects the `last_fence` and merge
    // fallbacks that point at calls/fences/atomics or unrelated instructions).
    if !maybe_dead_opcode.can_store() {
        return false;
    }

    // A volatile store is never dead, and a volatile store never makes another
    // store dead.
    if is_volatile_access(func, maybe_dead) || is_volatile_access(func, overwriter) {
        return false;
    }

    // Both must write the same number of bytes: e.g. `istore8` and `store`
    // write different widths even when their value types are equal.
    let overwriter_opcode = func.dfg.insts[overwriter].opcode();
    if get_ext_opcode(maybe_dead_opcode) != get_ext_opcode(overwriter_opcode) {
        return false;
    }

    // Both must target the same alias region; a store to one region cannot make
    // a store to a disjoint region dead.
    if func.dfg.insts[maybe_dead].alias_region(&func.dfg)
        != func.dfg.insts[overwriter].alias_region(&func.dfg)
    {
        return false;
    }

    // Both must have the same trap code, if any. Otherwise, removing
    // `maybe_dead` could change which code an execution traps with.
    if func.dfg.insts[maybe_dead]
        .memflags()
        .and_then(|f| func.dfg.mem_flags[f].trap_code())
        != func.dfg.insts[overwriter]
            .memflags()
            .and_then(|f| func.dfg.mem_flags[f].trap_code())
    {
        return false;
    }

    // NB: unlike store-to-load forwarding and redundant-load
    // elimination, our two stores' byte orders do *not* have to match
    // Both write the same range of bytes, just in a different order
    // within that range, and the overwriting store's bytes are the
    // ones that survive either way.

    // Both must write the same address, offset, and type.
    match inst_addr_offset_type(func, maybe_dead) {
        Some((addr, offset, ty)) => {
            func.dfg.resolve_aliases(addr) == overwriter_addr
                && offset == overwriter_offset
                && ty == overwriter_ty
        }
        None => false,
    }
}
