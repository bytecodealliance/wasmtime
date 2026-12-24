//! A checker for the safepoint spiller.
//!
//! The checker abstractly interprets a CLIF function after safepoint spilling
//! and checks
//!
//! 1. that it computes the same dataflow as the original, pre-safepoint
//!    spilling CLIF function, and
//!
//! 2. that no `needs_stack_map` value is used after a safepoint unless it was
//!    reloaded from a stack slot named by a stack map attached to that
//!    safepoint.
//!
//! This is not dissimilar to regalloc2's register allocation checker, and we
//! use it for translation validation, to verify that a particular run of the
//! safepoint spiller is correct for the above properties.
//!
//! The dataflow property is checked by having each abstract value interpreted
//! in the spilled function name the original value it corresponds to in the
//! pre-spilled function. Each original instruction's results are their own
//! abstract values, a reload's result is the abstract value held by the stack
//! slot it loads from, and block parameters take the abstract value of their
//! incoming arguments (or are their own abstract value when those
//! disagree). Then we check that every spilled instruction receives the same
//! operands, in the same order, that its associated pre-spilled instruction
//! got.
//!
//! Additionally, interpreting a safepoint invalidates every `needs_stack_map`
//! SSA value, as well as every stack slot that is not listed in the safepoint's
//! stack map, and using an invalidated value (or reloading from an invalidated
//! slot) is an error. This is how the second property is enforced.
//!
//! Stack slot contents are tracked per `(slot, offset)`, through addresses
//! derived from `stack_addr` at statically known offsets. Memory not derived
//! from a stack slot is assumed not to alias any stack slot. Slots that the
//! spiller created or accessed must only be accessed in bounds at known
//! offsets, and their addresses must not escape, so nothing else can write
//! them.

use crate::entity::packed_option::ReservedValue;
use crate::entity::{EntityRef, EntitySet, SecondaryMap};
use crate::ir::instructions::InstructionMapper;
use crate::ir::{
    self, Block, BlockArg, ExceptionTableItem, Function, Inst, InstructionData, Opcode, StackSlot,
    Type, Value,
};
use crate::traversals::Dfs;
use crate::verifier::{VerifierError, VerifierErrors};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

/// The identity of a value in the original function, in a flat lattice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum AbstractValue {
    /// Not yet computed.
    #[default]
    Bottom,

    /// An original-function value that stands for every value that carries
    /// the same data.
    ///
    /// Instruction results and entry block parameters stand for themselves,
    /// and aliases resolve to their targets. A non-entry block parameter
    /// whose incoming arguments all have the same abstract value takes that
    /// value; if they disagree, it stands for itself. See
    /// `original_abstract_values`.
    Value(Value),

    /// The `n`th return value of a `try_call`.
    ///
    /// This is not an SSA value: it exists only as a `BlockArg::TryCallRet`
    /// on the `try_call`'s edges. The spiller may route it through a landing
    /// block's parameter, so it needs an identity that both functions share.
    TryCallRet(Inst, u32),

    /// The `n`th exception payload of a `try_call`.
    ///
    /// Like `TryCallRet`, this gives a `BlockArg::TryCallExn` an identity that
    /// both functions share.
    TryCallExn(Inst, u32),

    /// Conflicting abstract values.
    Top,
}

impl AbstractValue {
    /// Join `a` and `b`, returning their least upper bound.
    fn join(a: Self, b: Self) -> Self {
        match (a, b) {
            (AbstractValue::Bottom, x) | (x, AbstractValue::Bottom) => x,
            (x, y) if x == y => x,
            _ => AbstractValue::Top,
        }
    }

    /// Is `self` less than or equal to `other`?
    fn le(self, other: Self) -> bool {
        AbstractValue::join(self, other) == other
    }

    /// Is this a known value?
    fn is_known(self) -> bool {
        !matches!(self, AbstractValue::Bottom | AbstractValue::Top)
    }

    /// Does `expected` match `actual`?
    fn matches(expected: Self, actual: Self) -> bool {
        expected.is_known() && expected == actual
    }
}

impl fmt::Display for AbstractValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AbstractValue::Value(v) => write!(f, "{v}"),
            AbstractValue::TryCallRet(inst, i) => write!(f, "ret{i} of {inst}"),
            AbstractValue::TryCallExn(inst, i) => write!(f, "exn{i} of {inst}"),
            AbstractValue::Bottom => write!(f, "undefined"),
            AbstractValue::Top => write!(f, "unknown"),
        }
    }
}

/// The abstract value of each value in a function.
#[derive(Default)]
struct AbstractValues(SecondaryMap<Value, AbstractValue>);

impl AbstractValues {
    fn get(&self, func: &Function, v: Value) -> AbstractValue {
        self.0[func.dfg.resolve_aliases(v)]
    }

    fn get_block_arg(&self, func: &Function, inst: Inst, arg: BlockArg) -> AbstractValue {
        match arg {
            BlockArg::Value(v) => self.get(func, v),
            BlockArg::TryCallRet(i) => AbstractValue::TryCallRet(inst, i),
            BlockArg::TryCallExn(i) => AbstractValue::TryCallExn(inst, i),
        }
    }
}

/// Compute the abstract values of the original function.
///
/// Instruction results and entry block parameters are their own abstract
/// values. Other block parameters whose incoming arguments all have the same
/// abstract value takes that value; otherwise, the parameter is its own
/// abstract value.
///
/// Only reachable blocks, and values defined within them, are considered.
fn original_abstract_values(func: &Function) -> Result<AbstractValues, VerifierError> {
    let mut vals = AbstractValues::default();
    vals.0.resize(func.dfg.num_values());

    // First pass.
    //
    // For (non-entry) block params, gather their associated block-call
    // arguments. For everything else, record their abstract value now.
    let mut params = Vec::new();
    let mut incoming: SecondaryMap<Value, Vec<(Inst, BlockArg)>> = SecondaryMap::new();
    let mut rpo: Vec<Block> = Dfs::new().post_order_iter(func).collect();
    rpo.reverse();
    for block in &rpo {
        for param in func.dfg.block_params(*block) {
            if Some(*block) == func.layout.entry_block() {
                // Entry block parameters are their own abstract value.
                vals.0[*param] = AbstractValue::Value(*param);
            } else {
                // Other block parameters get handled below.
                params.push(*param);
            }
        }
        for inst in func.layout.block_insts(*block) {
            // Instruction results are their own abstract value.
            for result in func.dfg.inst_results(inst) {
                vals.0[*result] = AbstractValue::Value(*result);
            }
            // Remember block-call arguments associated with each block
            // parameter.
            for dest in func.dfg.insts[inst]
                .branch_destination(&func.dfg.jump_tables, &func.dfg.exception_tables)
            {
                let target = dest.block(&func.dfg.value_lists);
                for (arg, param) in dest
                    .args(&func.dfg.value_lists)
                    .zip(func.dfg.block_params(target))
                {
                    incoming[*param].push((inst, arg));
                }
            }
        }
    }

    // Solving block parameters.
    //
    // Conflicted parameters stay `Top`, rather than becoming their own abstract
    // values, until the fixed point is reached, which keeps the transfer
    // monotone and guarantees we will reach that fixed point.
    //
    // After the fixed point is reached, conflicted `Top` parameters that
    // represent a real dataflow merge become their own abstract value. Other
    // `Top` parameters may simply be copies of those, so they are
    // re-solved. Known parameters' inputs are all known, so they never change.
    while !params.is_empty() {
        // Inner fixpoint loop to join a block parameters' associated block-call
        // arguments.
        loop {
            let mut changed = false;
            for param in &params {
                let val = incoming[*param]
                    .iter()
                    .map(|(inst, arg)| vals.get_block_arg(func, *inst, *arg))
                    .fold(AbstractValue::Bottom, AbstractValue::join);
                debug_assert!(vals.0[*param].le(val));
                if vals.0[*param] != val {
                    vals.0[*param] = val;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        // Remove any param that is known from our worklist. These are
        // finished.
        params.retain(|param| !vals.0[*param].is_known());

        // The remaining top params can happen for one of two reasons:
        //
        // 1. It has at least one known input, in which case it represents a
        //    real dataflow merge (phi).
        //
        // 2. It only has other top inputs, in which case it might be a copy of
        //    some other parameter that was a dataflow merge, rather than a
        //    dataflow merge itself, and we need to finalize its arguments
        //    before finalizing this parameter.
        //
        // `conflicted` is group (1).
        let conflicted: Vec<Value> = params
            .iter()
            .copied()
            .filter(|param| {
                incoming[*param]
                    .iter()
                    .any(|(inst, arg)| vals.get_block_arg(func, *inst, *arg).is_known())
            })
            .collect();

        // Invalid CLIF can make `conflicted` empty, which in turns could make
        // this iteration of the fixpoint loop fail to reduce `params`, which
        // means the loop would never terminate. Guard against that
        // non-termination here, but don't try to diagnose the underlying CLIF
        // invalidity: let the regular CLIF verifier handle that and treat it as
        // garbage-in, garbage-out here.
        if conflicted.is_empty() && !params.is_empty() {
            let param = params[0];
            let error = (
                param,
                format!(
                    "cannot solve block parameter {param}'s abstract value: none of its \
                     incoming arguments has a known abstract value: invalid CLIF"
                ),
            );
            return Err(error.into());
        }

        // Real dataflow merges become their own abstract value.
        for param in conflicted {
            vals.0[param] = AbstractValue::Value(param);
        }

        // Reset everything that isn't finalized yet for the next iteration.
        params.retain(|param| {
            let unsolved = !vals.0[*param].is_known();
            if unsolved {
                vals.0[*param] = AbstractValue::Bottom;
            }
            unsolved
        });
    }
    Ok(vals)
}

/// The abstract contents of a stack slot.
///
/// There is no explicit lattice bottom element. That is represented by the
/// absense of an entry in `State::slots`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AbstractStackSlot {
    /// Incoming contents disagree, or the slot was clobbered.
    ///
    /// This is the lattice's top element.
    Conflict,

    /// The stack slot holds a known value.
    Holds {
        /// The value held in this stack slot.
        val: AbstractValue,
        /// The type of the value in this stack slot.
        ty: Type,
        /// Whether the value held is in `Checker::stack_map_vals`. Only such
        /// slots may be listed in a stack map, safepoints invalidate them
        /// unless listed, and a reload from the slot must have the
        /// `needs_stack_map` attribute exactly when this is set.
        stack_map_val: bool,
        /// Whether a safepoint has invalidated this slot's contents.
        valid: bool,
    },
}

impl AbstractStackSlot {
    /// Join `a` and `b`, returning their least upper bound.
    fn join(a: Self, b: Self) -> Self {
        match (a, b) {
            (
                AbstractStackSlot::Holds {
                    val: val1,
                    ty: ty1,
                    stack_map_val: sm1,
                    valid: valid1,
                },
                AbstractStackSlot::Holds {
                    val: val2,
                    ty: ty2,
                    stack_map_val: sm2,
                    valid: valid2,
                },
            ) if ty1 == ty2 && sm1 == sm2 => AbstractStackSlot::Holds {
                val: AbstractValue::join(val1, val2),
                ty: ty1,
                stack_map_val: sm1,
                valid: valid1 && valid2,
            },
            _ => AbstractStackSlot::Conflict,
        }
    }
}

/// Where a value may point into the stack frame.
///
/// We don't need to explicitly model lattice top here, but it is
/// `Within(universe of stack slots)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum AbstractAddr {
    /// Not derived from a stack slot.
    #[default]
    Bottom,

    /// Exactly in the given slot and with the given offset.
    Exact(StackSlot, i64),

    /// Somewhere in one of these stack slots.
    Within(BTreeSet<StackSlot>),
}

impl AbstractAddr {
    /// Iterate over all the stack slots that this address may point into.
    fn slots(&self) -> impl Iterator<Item = StackSlot> + '_ {
        let (exact, within) = match self {
            AbstractAddr::Bottom => (None, None),
            AbstractAddr::Exact(slot, _) => (Some(*slot), None),
            AbstractAddr::Within(slots) => (None, Some(slots.iter().copied())),
        };
        exact.into_iter().chain(within.into_iter().flatten())
    }

    /// Join `a` and `b`, returning their least upper bound.
    fn join(a: &Self, b: &Self) -> Self {
        match (a, b) {
            (AbstractAddr::Bottom, x) | (x, AbstractAddr::Bottom) => x.clone(),
            _ if a == b => a.clone(),
            _ => AbstractAddr::Within(a.slots().chain(b.slots()).collect()),
        }
    }

    /// Add an offset delta to `self`, returning the new abstract address.
    fn offset(&self, delta: i64) -> AbstractAddr {
        match self {
            AbstractAddr::Exact(slot, offset) => match offset.checked_add(delta) {
                Some(offset) => AbstractAddr::Exact(*slot, offset),
                None => AbstractAddr::Within([*slot].into_iter().collect()),
            },
            _ => self.clone(),
        }
    }
}

/// The number of bytes that a load or store accesses.
fn access_size(opcode: Opcode, ty: Type) -> u32 {
    match opcode {
        Opcode::Istore8 | Opcode::Uload8 | Opcode::Sload8 => 1,
        Opcode::Istore16 | Opcode::Uload16 | Opcode::Sload16 => 2,
        Opcode::Istore32 | Opcode::Uload32 | Opcode::Sload32 => 4,
        Opcode::Uload8x8
        | Opcode::Sload8x8
        | Opcode::Uload16x4
        | Opcode::Sload16x4
        | Opcode::Uload32x2
        | Opcode::Sload32x2 => 8,
        _ => ty.bytes(),
    }
}

/// An `InstructionMapper` that replaces everything that is checked separately
/// (operands, branch destinations, exception tables, and memory flags, which
/// are DFG handles) with placeholders.
struct MaskChecked {
    /// A placeholder `BlockCall` in the pool used to compare masked
    /// instructions.
    block_call: ir::BlockCall,
}

impl InstructionMapper for MaskChecked {
    fn map_value(&mut self, _: Value) -> Value {
        Value::reserved_value()
    }

    fn map_value_list(&mut self, _: ir::ValueList) -> ir::ValueList {
        ir::ValueList::new()
    }

    fn map_global_value(&mut self, global_value: ir::GlobalValue) -> ir::GlobalValue {
        global_value
    }

    fn map_jump_table(&mut self, _: ir::JumpTable) -> ir::JumpTable {
        ir::JumpTable::reserved_value()
    }

    fn map_exception_table(&mut self, _: ir::ExceptionTable) -> ir::ExceptionTable {
        ir::ExceptionTable::reserved_value()
    }

    fn map_block_call(&mut self, _: ir::BlockCall) -> ir::BlockCall {
        self.block_call
    }

    fn map_block(&mut self, block: Block) -> Block {
        block
    }

    fn map_func_ref(&mut self, func_ref: ir::FuncRef) -> ir::FuncRef {
        func_ref
    }

    fn map_sig_ref(&mut self, sig_ref: ir::SigRef) -> ir::SigRef {
        sig_ref
    }

    fn map_stack_slot(&mut self, stack_slot: StackSlot) -> StackSlot {
        stack_slot
    }

    fn map_dynamic_stack_slot(
        &mut self,
        dynamic_stack_slot: ir::DynamicStackSlot,
    ) -> ir::DynamicStackSlot {
        dynamic_stack_slot
    }

    fn map_constant(&mut self, constant: ir::Constant) -> ir::Constant {
        constant
    }

    fn map_immediate(&mut self, immediate: ir::Immediate) -> ir::Immediate {
        immediate
    }

    fn map_mem_flags(&mut self, _: ir::MemFlags) -> ir::MemFlags {
        ir::MemFlags::new(0)
    }
}

/// The abstract machine state at a program point in the spilled function.
#[derive(Clone, Default)]
struct State {
    /// `needs_stack_map` values invalidated by a safepoint.
    invalid: EntitySet<Value>,
    /// The contents of each `(stack slot, offset)`. Absent entries are
    /// uninitialized.
    slots: BTreeMap<(StackSlot, i64), AbstractStackSlot>,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        // Compare `invalid`'s elements, not its capacity.
        self.invalid.iter().eq(other.invalid.iter()) && self.slots == other.slots
    }
}

impl State {
    /// Join `other` into `self`, so that `self` becomes the least upper bound
    /// of the two states.
    fn join(&mut self, other: &State) {
        self.invalid.extend(other.invalid.iter());
        for (key, slot) in self.slots.iter_mut() {
            *slot = match other.slots.get(key) {
                Some(other) => AbstractStackSlot::join(*slot, *other),
                None => AbstractStackSlot::Conflict,
            };
        }
        for (key, _) in other.slots.iter() {
            self.slots
                .entry(*key)
                .or_insert(AbstractStackSlot::Conflict);
        }
    }

    /// Is `self` less than or equal to `other`?
    fn le(&self, other: &State) -> bool {
        let mut join = self.clone();
        join.join(other);
        join == *other
    }

    /// Write `contents` to `size` bytes at `addr`.
    fn write(&mut self, addr: &AbstractAddr, size: u32, contents: AbstractStackSlot) {
        match addr {
            AbstractAddr::Bottom => {}
            AbstractAddr::Exact(slot, offset) => {
                // Invalidate any `(slot, offset)` records that this write
                // clobbers.
                let end = offset.saturating_add(i64::from(size));
                for ((_, other_offset), other) in
                    self.slots.range_mut((*slot, i64::MIN)..=(*slot, i64::MAX))
                {
                    if let AbstractStackSlot::Holds { ty, .. } = other {
                        let other_end = other_offset.saturating_add(i64::from(ty.bytes()));
                        if other_offset != offset && *other_offset < end && *offset < other_end {
                            *other = AbstractStackSlot::Conflict;
                        }
                    }
                }
                // Record this `(slot, offset)` write itself.
                self.slots.insert((*slot, *offset), contents);
            }
            AbstractAddr::Within(slots) => {
                // Invalidate all the records for slots that this write could
                // have clobbered.
                for slot in slots {
                    for (_, other) in self.slots.range_mut((*slot, i64::MIN)..=(*slot, i64::MAX)) {
                        *other = AbstractStackSlot::Conflict;
                    }
                }
            }
        }
    }
}

struct Checker<'a> {
    /// The original, pre-safepoint-spilling function.
    original: &'a Function,
    /// The same function after inserting safepoint spills.
    spilled: &'a Function,

    /// Abstract values in the original function.
    original_vals: AbstractValues,
    /// Abstract values in the spilled function.
    spilled_vals: AbstractValues,

    /// The original function's `needs_stack_map` values, plus reloads and
    /// landing block parameters with the `needs_stack_map` attribute. Each
    /// reload's attribute is checked against the slot it reads, and each
    /// landing block parameter's against the parameter it is passed to.
    stack_map_vals: EntitySet<Value>,

    /// Where each value of the spilled function may point into the stack.
    addrs: SecondaryMap<Value, AbstractAddr>,

    /// Stack slots that the spiller created or accessed. These may only be
    /// accessed in bounds, at known offsets, and their addresses must not
    /// escape.
    spill_slots: BTreeSet<StackSlot>,

    /// For each landing block the spiller inserted on a `try_call` edge, the
    /// `try_call` and the index of the edge's original destination.
    landing_blocks: SecondaryMap<Block, Option<(Inst, usize)>>,

    /// Reachable blocks of the spilled function in reverse post-order.
    spilled_rpo: Vec<Block>,

    /// Predecessors of each block in the CFG.
    preds: SecondaryMap<Block, Vec<Block>>,

    /// The `State` at the end of each block.
    out_states: SecondaryMap<Block, Option<State>>,
}

/// Check that `spilled` is a correct spilling of `original`.
pub(crate) fn check(original: &Function, spilled: &Function) -> Result<(), VerifierErrors> {
    let mut errors = VerifierErrors::default();

    let mut checker = match Checker::new(original, spilled) {
        Ok(checker) => checker,
        Err(e) => {
            errors.report(e);
            return Err(errors);
        }
    };

    checker.pre_check_structure(&mut errors);
    if errors.has_error() {
        return Err(errors);
    }

    checker.init();
    checker.check_stack_accesses(&mut errors);
    checker.run_to_fixed_point();
    checker.check_final(&mut errors);
    if errors.has_error() {
        log::debug!(
            "safepoint checker errors:\n{}",
            crate::print_errors::pretty_verifier_error(spilled, None, errors.clone())
        );
        Err(errors)
    } else {
        Ok(())
    }
}

impl<'a> Checker<'a> {
    /// Construct a safepoint-spill checker.
    fn new(original: &'a Function, spilled: &'a Function) -> Result<Self, VerifierError> {
        let mut spilled_rpo: Vec<Block> = Dfs::new().post_order_iter(spilled).collect();
        spilled_rpo.reverse();

        let mut preds: SecondaryMap<Block, Vec<Block>> = SecondaryMap::new();
        for block in &spilled_rpo {
            for succ in spilled.block_successors(*block) {
                if !preds[succ].contains(block) {
                    preds[succ].push(*block);
                }
            }
        }

        Ok(Checker {
            original,
            spilled,
            original_vals: original_abstract_values(original)?,
            spilled_vals: AbstractValues::default(),
            stack_map_vals: EntitySet::new(),
            addrs: SecondaryMap::new(),
            spill_slots: BTreeSet::new(),
            landing_blocks: SecondaryMap::new(),
            spilled_rpo,
            preds,
            out_states: SecondaryMap::new(),
        })
    }

    /// Check that every original instruction, block, and `needs_stack_map`
    /// attribute is still in place, and compute `self.landing_blocks`.
    ///
    /// These initial properties must hold for the rest of the checker's checks
    /// to be valid.
    fn pre_check_structure(&mut self, errors: &mut VerifierErrors) {
        let (orig, spilled) = (self.original, self.spilled);
        let mut pool = ir::ValueListPool::new();
        let mut mask = MaskChecked {
            block_call: ir::BlockCall::new(Block::new(0), [], &mut pool),
        };

        // Check instructions and blocks.
        for block in orig.layout.blocks() {
            if !spilled.layout.is_block_inserted(block) {
                errors.report((block, format!("{block} was removed")));
                continue;
            }
            if orig.dfg.block_params(block) != spilled.dfg.block_params(block) {
                errors.report((block, format!("{block}'s parameters changed")));
            }
            let mut moved = false;
            for inst in orig.layout.block_insts(block) {
                if spilled.layout.inst_block(inst) != Some(block) {
                    errors.report((inst, format!("{inst} was moved or removed")));
                    moved = true;
                } else if orig.dfg.insts[inst].opcode() != spilled.dfg.insts[inst].opcode() {
                    errors.report((inst, format!("{inst}'s opcode changed")));
                } else if !self.same_unchecked_data(inst, &mut mask, &pool) {
                    errors.report((inst, format!("{inst} changed other than its operands")));
                }
            }
            let spilled_insts = spilled
                .layout
                .block_insts(block)
                .filter(|inst| self.is_original_inst(*inst));
            if !moved && !orig.layout.block_insts(block).eq(spilled_insts) {
                errors.report((
                    block,
                    format!("{block}'s original instructions changed order"),
                ));
            }
        }

        // Check `needs_stack_map`.
        for v in orig.dfg.stack_map_values().iter() {
            if !spilled.dfg.needs_stack_map(v) {
                errors.report((
                    v,
                    format!("{v} no longer has the `needs_stack_map` attribute"),
                ));
            }
        }

        // Check branch targets and `try_call` landing blocks.
        for block in &self.spilled_rpo {
            for inst in spilled.layout.block_insts(*block) {
                if !self.is_original_inst(inst) {
                    continue;
                }
                for (i, dest) in spilled.dfg.insts[inst]
                    .branch_destination(&spilled.dfg.jump_tables, &spilled.dfg.exception_tables)
                    .iter()
                    .enumerate()
                {
                    let target = dest.block(&spilled.dfg.value_lists);
                    if self.is_original_block(target) {
                        continue;
                    }
                    if self.landing_blocks[target].is_some() {
                        errors.report((
                            inst,
                            format!("landing block {target} is the target of more than one edge"),
                        ));
                    }
                    self.landing_blocks[target] = Some((inst, i));
                }
            }
        }
        for block in &self.spilled_rpo {
            if self.landing_blocks[*block].is_some() && self.preds[*block].len() != 1 {
                errors.report((
                    *block,
                    format!("landing block {block} has more than one predecessor"),
                ));
            }
        }
    }

    /// Initialize the checker.
    fn init(&mut self) {
        self.init_stack_map_values();
        self.init_abstract_values();
        self.init_addrs();
        self.init_spill_slots();
    }

    /// Compute `self.stack_map_vals`.
    fn init_stack_map_values(&mut self) {
        let func = self.spilled;
        self.stack_map_vals = self.original.dfg.stack_map_values().clone();
        for block in &self.spilled_rpo {
            if self.landing_blocks[*block].is_some() {
                for param in func.dfg.block_params(*block) {
                    if func.dfg.needs_stack_map(*param) {
                        self.stack_map_vals.insert(*param);
                    }
                }
            }
            for inst in func.layout.block_insts(*block) {
                if self.is_reload(inst) {
                    let result = func.dfg.first_result(inst);
                    if func.dfg.needs_stack_map(result) {
                        self.stack_map_vals.insert(result);
                    }
                }
            }
        }
    }

    /// Initialize the spilled function's abstract values, except for reloads,
    /// which depend on the abstract machine state and start at `Bottom`.
    ///
    /// Original block parameters take their abstract values from the original
    /// function, which is sound because every edge's arguments are checked
    /// against the original function's.
    fn init_abstract_values(&mut self) {
        let func = self.spilled;
        self.spilled_vals.0.resize(func.dfg.num_values());
        for block in &self.spilled_rpo {
            let params = func.dfg.block_params(*block);
            if let Some((try_call, i)) = self.landing_blocks[*block] {
                // Landing block parameters get the block-call's
                // `TryCall{Ret,Exn}` value.
                let dest = &func.dfg.insts[try_call]
                    .branch_destination(&func.dfg.jump_tables, &func.dfg.exception_tables)[i];
                for (arg, param) in dest.args(&func.dfg.value_lists).zip(params) {
                    self.spilled_vals.0[*param] =
                        self.spilled_vals.get_block_arg(func, try_call, arg);
                }
            } else {
                // Other block params get the original's abstract value.
                for param in params {
                    self.spilled_vals.0[*param] = self.original_vals.0[*param];
                }
            }
            for inst in func.layout.block_insts(*block) {
                // Reloads are left at bottom, other instruction results are
                // represented by themselves.
                if !self.is_reload(inst) {
                    for result in func.dfg.inst_results(inst) {
                        self.spilled_vals.0[*result] = AbstractValue::Value(*result);
                    }
                }
            }
        }
    }

    /// Compute the `AbstractAddr` for each value in the spilled function,
    /// placing them in `self.addrs`.
    fn init_addrs(&mut self) {
        // Fixpoint until everything finishes flowing from block-call arguments
        // to block params.
        let dfg = &self.spilled.dfg;
        loop {
            let mut changed = false;
            for block in &self.spilled_rpo {
                for inst in self.spilled.layout.block_insts(*block) {
                    // Instruction results depend only on the instruction's
                    // operands and are simply recomputed each fixpoint
                    // iteration.
                    let addr = self.addr_of_results(inst);
                    for result in dfg.inst_results(inst) {
                        debug_assert!(AbstractAddr::join(&self.addrs[*result], &addr) == addr);
                        if self.addrs[*result] != addr {
                            self.addrs[*result] = addr.clone();
                            changed = true;
                        }
                    }

                    // Join block-call arguments into their assoiciated block
                    // params.
                    for dest in
                        dfg.insts[inst].branch_destination(&dfg.jump_tables, &dfg.exception_tables)
                    {
                        let target = dest.block(&dfg.value_lists);
                        for (arg, param) in
                            dest.args(&dfg.value_lists).zip(dfg.block_params(target))
                        {
                            if let Some(arg) = arg.as_value() {
                                let addr = AbstractAddr::join(&self.addrs[*param], &self.addr(arg));
                                if self.addrs[*param] != addr {
                                    self.addrs[*param] = addr;
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// Get the abstract address for the given value.
    fn addr(&self, v: Value) -> AbstractAddr {
        self.addrs[self.spilled.dfg.resolve_aliases(v)].clone()
    }

    /// The constant value of `v`, if it is defined by an `iconst`.
    fn iconst(&self, v: Value) -> Option<i64> {
        let dfg = &self.spilled.dfg;
        let v = dfg.resolve_aliases(v);
        let InstructionData::UnaryImm {
            opcode: Opcode::Iconst,
            imm,
        } = dfg.insts[dfg.value_def(v).inst()?]
        else {
            return None;
        };
        let shift = 64 - dfg.value_type(v).bits();
        Some((imm.bits() << shift) >> shift)
    }

    /// Where the results of `inst` may point into the stack.
    fn addr_of_results(&self, inst: Inst) -> AbstractAddr {
        let data = &self.spilled.dfg.insts[inst];
        let opcode = data.opcode();

        // If this instruction names a stack slot directly, then return it.
        if let Some(slot) = data.stack_slot() {
            return match *data {
                InstructionData::StackAddr { offset, .. } => {
                    AbstractAddr::Exact(slot, i64::from(offset))
                }
                _ => unreachable!("only `StackAddr` names a stack slot; got {data:?}"),
            };
        }

        match *data {
            // Loads produce addresses that are assumed to be disjoint from our
            // stack slots.
            _ if opcode.can_load() || opcode.is_call() => return AbstractAddr::Bottom,

            // Adding a constant to an address offsets the address.
            InstructionData::Binary {
                opcode: Opcode::Iadd,
                args: [x, y],
            } => {
                if let Some(c) = self.iconst(y) {
                    return self.addr(x).offset(c);
                }
                if let Some(c) = self.iconst(x) {
                    return self.addr(y).offset(c);
                }
            }

            // Subtracting a constant from an address also offsets the address.
            InstructionData::Binary {
                opcode: Opcode::Isub,
                args: [x, y],
            } => {
                if let Some(c) = self.iconst(y).and_then(i64::checked_neg) {
                    return self.addr(x).offset(c);
                }
            }

            _ => {}
        }

        // Everything else is the union of the stack slots of its operands.
        let slots: BTreeSet<StackSlot> = self
            .spilled
            .dfg
            .inst_args(inst)
            .iter()
            .flat_map(|v| self.addr(*v).slots().collect::<Vec<_>>())
            .collect();
        if slots.is_empty() {
            AbstractAddr::Bottom
        } else {
            AbstractAddr::Within(slots)
        }
    }

    /// Compute `self.spill_slots`, the set of slots that are named by stack
    /// maps and into which `needs_stack_map` values are spilled.
    ///
    /// We don't need to track the values inside other kinds of stack slots
    /// during abstract interpretation.
    fn init_spill_slots(&mut self) {
        let func = self.spilled;

        // Gather the stack slots that didn't exist in the original
        // function. These are the safepoint spill slots, added by the spiller.
        for (slot, _) in func.sized_stack_slots.iter() {
            if !self.original.sized_stack_slots.is_valid(slot) {
                self.spill_slots.insert(slot);
            }
        }

        for block in &self.spilled_rpo {
            for inst in func.layout.block_insts(*block) {
                // Add slots named in a stack map.
                if let Some(entries) = func.dfg.user_stack_map_entries(inst) {
                    self.spill_slots.extend(entries.iter().map(|e| e.slot));
                }

                // And add any slots touched by an instruction that was inserted
                // by the safepoint spiller.
                if !self.is_original_inst(inst) {
                    let data = &func.dfg.insts[inst];
                    let touched = match *data {
                        InstructionData::Load { arg, .. } => self.addr(arg),
                        InstructionData::Store { args: [_, p], .. } => self.addr(p),
                        _ => AbstractAddr::Bottom,
                    };
                    self.spill_slots
                        .extend(touched.slots().chain(data.stack_slot()));
                }
            }
        }
    }

    /// Is the given instruction present in the original, pre-spilled function?
    fn is_original_inst(&self, inst: Inst) -> bool {
        inst.index() < self.original.dfg.num_insts()
            && self.original.layout.inst_block(inst).is_some()
    }

    /// Is the given block present in the original, pre-spilled function?
    fn is_original_block(&self, block: Block) -> bool {
        block.index() < self.original.dfg.num_blocks()
            && self.original.layout.is_block_inserted(block)
    }

    /// Is the given instruction a spiller-inserted reload?
    fn is_reload(&self, inst: Inst) -> bool {
        !self.is_original_inst(inst) && self.spilled.dfg.insts[inst].opcode() == Opcode::Load
    }

    /// Ignoring the parts of an instruction that are explicitly checked
    /// elsewhere, such as the abstract value of each operand, is the given
    /// instruction unchanged between the pre- and post-spilled functions?
    fn same_unchecked_data(
        &self,
        inst: Inst,
        mask: &mut MaskChecked,
        pool: &ir::ValueListPool,
    ) -> bool {
        let orig = &self.original.dfg.insts[inst];
        let spilled = &self.spilled.dfg.insts[inst];

        // Mask off the explicitly-checked parts of the instruction data; if the
        // remaining parts are not equal, then the instruction changed.
        let orig_masked = orig.map(&mut *mask);
        let spilled_masked = spilled.map(&mut *mask);
        if !orig_masked.eq(&spilled_masked, pool) {
            return false;
        }

        // If the memflags' actual contents (rather than index) don't match,
        // then the instruction changed.
        if orig.memflags_data(&self.original.dfg) != spilled.memflags_data(&self.spilled.dfg) {
            return false;
        }

        // Similarly, check whether the contents of the exception tables match,
        // if any.
        match (orig.exception_table(), spilled.exception_table()) {
            (None, None) => true,
            (Some(o), Some(s)) => {
                #[derive(PartialEq)]
                enum Item {
                    Tag(ir::ExceptionTag),
                    Default,
                    Context,
                }
                let item = |item| match item {
                    ExceptionTableItem::Tag(tag, _) => Item::Tag(tag),
                    ExceptionTableItem::Default(_) => Item::Default,
                    ExceptionTableItem::Context(_) => Item::Context,
                };
                let o = &self.original.dfg.exception_tables[o];
                let s = &self.spilled.dfg.exception_tables[s];
                o.signature() == s.signature() && o.items().map(item).eq(s.items().map(item))
            }
            _ => false,
        }
    }

    /// Check that spill slots are only accessed in bounds and at known offsets,
    /// that their addresses do not escape, and that the spiller's own loads and
    /// stores are at known stack slot offsets.
    ///
    /// The main dataflow analysis in `run_to_fixed_point` relies on these
    /// invariants.
    fn check_stack_accesses(&self, errors: &mut VerifierErrors) {
        let func = self.spilled;
        let dfg = &func.dfg;
        for block in &self.spilled_rpo {
            for inst in func.layout.block_insts(*block) {
                let mut report = |message: String| {
                    errors.report(VerifierError {
                        location: inst.into(),
                        context: Some(dfg.display_inst(inst).to_string()),
                        message,
                    });
                };

                let data = &dfg.insts[inst];
                let opcode = data.opcode();
                let mut escapes: Vec<Value> = Vec::new();
                match *data {
                    // Check loads' accesses.
                    InstructionData::Load { arg, offset, .. } => {
                        let size = access_size(opcode, dfg.ctrl_typevar(inst));
                        let addr = self.addr(arg).offset(i64::from(offset));
                        self.check_access(inst, &addr, size, &mut report);
                    }
                    InstructionData::LoadNoOffset { arg, .. } => {
                        let size = access_size(opcode, dfg.ctrl_typevar(inst));
                        self.check_access(inst, &self.addr(arg), size, &mut report);
                    }

                    // Check stores' accesses and mark their stored values as
                    // escaping.
                    InstructionData::Store {
                        args: [x, p],
                        offset,
                        ..
                    } => {
                        let size = access_size(opcode, dfg.value_type(x));
                        let addr = self.addr(p).offset(i64::from(offset));
                        self.check_access(inst, &addr, size, &mut report);
                        escapes.push(x);
                    }
                    InstructionData::StoreNoOffset { args: [x, p], .. } => {
                        let size = dfg.value_type(x).bytes();
                        self.check_access(inst, &self.addr(p), size, &mut report);
                        escapes.push(x);
                    }
                    InstructionData::AtomicRmw { args: [p, x], .. } => {
                        let size = dfg.value_type(x).bytes();
                        self.check_access(inst, &self.addr(p), size, &mut report);
                        escapes.push(x);
                    }
                    InstructionData::AtomicCas {
                        args: [p, e, r], ..
                    } => {
                        let size = dfg.value_type(e).bytes();
                        self.check_access(inst, &self.addr(p), size, &mut report);
                        escapes.extend([e, r]);
                    }

                    // Mark call arguments, return values, instructions that can
                    // store in other ways (like `interrupt_poll`), and operands
                    // to instructions with unknown side effects as escaping.
                    _ if opcode.is_call()
                        || opcode.is_return()
                        || opcode.can_store()
                        || opcode.other_side_effects() =>
                    {
                        escapes.extend(dfg.inst_args(inst));
                        if let Some(et) = data.exception_table() {
                            escapes.extend(dfg.exception_tables[et].contexts());
                        }
                    }

                    _ => {}
                }

                // Other instructions would access the slot without going
                // through a tracked address.
                if let Some(slot) = data.stack_slot()
                    && opcode != Opcode::StackAddr
                    && self.spill_slots.contains(&slot)
                {
                    report(format!("unexpected `{opcode}` of spill slot {slot}"));
                }

                // Report any escaping spill-slot address.
                for v in escapes {
                    if self.addr(v).slots().any(|s| self.spill_slots.contains(&s)) {
                        report(format!("the address of a spill slot escapes via {v}"));
                    }
                }

                // Check that the implied runtime accesses described by stack
                // map entries are valid.
                for entry in dfg.user_stack_map_entries(inst).unwrap_or_default() {
                    let addr = AbstractAddr::Exact(entry.slot, i64::from(entry.offset));
                    self.check_access(inst, &addr, entry.ty.bytes(), &mut report);
                }
            }
        }
    }

    /// Check an access of `size` bytes at `addr`.
    ///
    /// Accesses by spiller-inserted instructions must be at known stack slot
    /// offsets.
    fn check_access(
        &self,
        inst: Inst,
        addr: &AbstractAddr,
        size: u32,
        report: &mut impl FnMut(String),
    ) {
        match addr {
            AbstractAddr::Exact(slot, offset) => {
                if self.spill_slots.contains(slot) {
                    let slot_size = i64::from(self.spilled.sized_stack_slots[*slot].size);
                    let end = offset.checked_add(i64::from(size));
                    if *offset < 0 || end.is_none_or(|end| end > slot_size) {
                        report(format!(
                            "{size}-byte access at {slot}+{offset} is out of bounds of the spill slot"
                        ));
                    }
                }
            }

            AbstractAddr::Within(slots) => {
                if !self.is_original_inst(inst)
                    || slots.iter().any(|s| self.spill_slots.contains(s))
                {
                    report(String::from(
                        "access to a spill slot at an offset that is not statically known",
                    ));
                }
            }

            AbstractAddr::Bottom => {
                if !self.is_original_inst(inst) {
                    report(String::from(
                        "spiller-inserted access is not through a stack slot address",
                    ));
                }
            }
        }
    }

    /// Get the in-state of the given block by joining its predecessors'
    /// out-states.
    fn in_state(&self, block: Block) -> State {
        let mut state: Option<State> = None;
        for pred in &self.preds[block] {
            if let Some(out) = &self.out_states[*pred] {
                match &mut state {
                    None => state = Some(out.clone()),
                    Some(state) => state.join(out),
                }
            }
        }
        state.unwrap_or_default()
    }

    /// Run the main abstract interpretation to a fixed point.
    fn run_to_fixed_point(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;

            // Forwards dataflow analysis, so interpret each block in reverse
            // post order.
            for i in 0..self.spilled_rpo.len() {
                let block = self.spilled_rpo[i];

                let mut state = self.in_state(block);
                changed |= self.interpret_block(block, &mut state, None);

                // Update the block's out-state, if necessary.
                if self.out_states[block].as_ref() != Some(&state) {
                    debug_assert!(
                        self.out_states[block]
                            .as_ref()
                            .is_none_or(|old| old.le(&state))
                    );
                    self.out_states[block] = Some(state);
                    changed = true;
                }
            }
        }
    }

    /// After the main fixed point has converged, run the final checks and
    /// report any errors.
    ///
    /// Doing this as a separate pass, rather than as part of the fixed point
    /// iteration, avoids seeing intermediate analysis state and makes the error
    /// reporting deterministic.
    fn check_final(&mut self, errors: &mut VerifierErrors) {
        for i in 0..self.spilled_rpo.len() {
            let block = self.spilled_rpo[i];
            let mut state = self.in_state(block);
            let changed = self.interpret_block(block, &mut state, Some(errors));
            debug_assert!(!changed, "should have reached a fixed point");
        }
    }

    /// Abstractly interpret `block`, starting from `state`.
    ///
    /// Errors are only reported when `errors` is given.
    ///
    /// Returns whether any abstract value changed.
    fn interpret_block(
        &mut self,
        block: Block,
        state: &mut State,
        mut errors: Option<&mut VerifierErrors>,
    ) -> bool {
        // Defining a parameter makes it valid (clearing any invalidity during a
        // previous loop iteration).
        for param in self.spilled.dfg.block_params(block) {
            state.invalid.remove(*param);
        }

        // Interpret each instruction in the block.
        let mut changed = false;
        for inst in self.spilled.layout.block_insts(block) {
            changed |= self.interpret_inst(inst, state, errors.as_deref_mut());
        }
        changed
    }

    /// Abstractly interpret the given instruction.
    ///
    /// Errors are only reported when `errors` is given.
    ///
    /// Returns whether any abstract value changed.
    fn interpret_inst(
        &mut self,
        inst: Inst,
        state: &mut State,
        mut errors: Option<&mut VerifierErrors>,
    ) -> bool {
        let func = self.spilled;
        let dfg = &func.dfg;
        let data = &dfg.insts[inst];
        let opcode = data.opcode();
        let is_original = self.is_original_inst(inst);
        let mut changed = false;

        let mut report = |message: String| {
            if let Some(errors) = errors.as_deref_mut() {
                errors.report(VerifierError {
                    location: inst.into(),
                    context: Some(dfg.display_inst(inst).to_string()),
                    message,
                });
            }
        };

        // Check the validity of the instruction's uses before it executes.
        let contexts = data
            .exception_table()
            .into_iter()
            .flat_map(|et| dfg.exception_tables[et].contexts());
        for v in dfg.inst_args(inst).iter().copied().chain(contexts) {
            self.check_use(state, v, &mut report);
        }

        if is_original {
            // Check that the instruction uses the same abstract values as it
            // did in the original, pre-spilled function.
            self.check_original_operands(inst, &mut report);
        } else {
            let allowed = match opcode {
                // The safepoint spiller may add loads and stores to stack slot
                // addresses.
                Opcode::StackAddr | Opcode::Load | Opcode::Store => true,
                // And it may add `jump`s to `try_call` landing blocks.
                Opcode::Jump => {
                    let inst_block = func.layout.inst_block(inst).unwrap();
                    self.landing_blocks[inst_block].is_some()
                }
                // Anything else is unexpected.
                _ => false,
            };
            if !allowed {
                report(format!(
                    "unexpected `{opcode}` inserted by the safepoint spiller"
                ));
            }
        }

        // "Execute" memory instructions by checking memory accesses to stack
        // slots and updating stack slot contents.
        let holds = |x: Value| {
            let x = dfg.resolve_aliases(x);
            AbstractStackSlot::Holds {
                val: self.spilled_vals.get(func, x),
                ty: dfg.value_type(x),
                stack_map_val: self.stack_map_vals.contains(x),
                valid: !state.invalid.contains(x),
            }
        };
        match *data {
            // Stores update the address's stack slot.
            InstructionData::Store {
                args: [x, p],
                offset,
                ..
            } => {
                let addr = self.addr(p).offset(i64::from(offset));
                let size = access_size(opcode, dfg.value_type(x));
                let contents = if opcode == Opcode::Store {
                    holds(x)
                } else {
                    // Partial writes, e.g. writing truncated values via
                    // `store8`, result in `AbstractStackSlot::Conflict` slot
                    // contents.
                    AbstractStackSlot::Conflict
                };
                state.write(&addr, size, contents);
            }

            // Other kinds of stores result in `AbstractStackSlot::Conflict` as
            // well.
            InstructionData::StoreNoOffset { args: [x, p], .. }
            | InstructionData::AtomicRmw { args: [p, x], .. }
            | InstructionData::AtomicCas {
                args: [p, x, _], ..
            } => {
                state.write(
                    &self.addr(p),
                    dfg.value_type(x).bytes(),
                    AbstractStackSlot::Conflict,
                );
            }

            // Spiller-inserted loads read the value out of the address's stack
            // slot and report an error if it isn't the expected value.
            InstructionData::Load { arg: p, offset, .. } if !is_original => {
                let result = dfg.first_result(inst);
                let ty = dfg.value_type(result);
                let key = match self.addr(p).offset(i64::from(offset)) {
                    AbstractAddr::Exact(slot, offset) => Some((slot, offset)),
                    _ => None,
                };
                let key_and_slot = key.and_then(|key| state.slots.get(&key).map(|s| (key, s)));
                let val = match key_and_slot {
                    // Loading from a slot that contains a known value.
                    Some((
                        (slot, offset),
                        AbstractStackSlot::Holds {
                            val,
                            ty: slot_ty,
                            stack_map_val,
                            valid,
                        },
                    )) => {
                        if !valid {
                            report(format!(
                                "reload from {slot}+{offset} after a safepoint whose stack map \
                                 did not include it"
                            ));
                        }
                        if *slot_ty != ty {
                            report(format!(
                                "reload of type {ty} from a stack slot holding a {slot_ty}"
                            ));
                        }
                        if *stack_map_val != dfg.needs_stack_map(result) {
                            report(if *stack_map_val {
                                format!(
                                    "reload {result} of a `needs_stack_map` value does not have \
                                     the `needs_stack_map` attribute"
                                )
                            } else {
                                format!(
                                    "reload {result} of a non-`needs_stack_map` value has the \
                                     `needs_stack_map` attribute"
                                )
                            });
                        }
                        *val
                    }

                    // Loading from a slot with conflicting contents.
                    Some(((slot, offset), AbstractStackSlot::Conflict)) => {
                        report(format!(
                            "reload from {slot}+{offset}, whose contents are unknown"
                        ));
                        AbstractValue::Top
                    }

                    // Loading from an unknown location.
                    None => {
                        report(String::from(
                            "reload from an empty or untracked stack location",
                        ));
                        AbstractValue::Top
                    }
                };
                debug_assert!(self.spilled_vals.0[result].le(val));
                changed |= self.spilled_vals.0[result] != val;
                self.spilled_vals.0[result] = val;
            }
            _ => {}
        }

        // "Execute" safepoint instructions.
        if opcode.is_safepoint() {
            self.interpret_safepoint(inst, state, &mut report);
        }

        // Results are defined after the instruction executes. Definitions make
        // their values valid.
        for result in dfg.inst_results(inst) {
            state.invalid.remove(*result);
        }

        // Block-call arguments are used after the instruction executes, which
        // matters for `try_call`.
        for dest in data.branch_destination(&dfg.jump_tables, &dfg.exception_tables) {
            for arg in dest.args(&dfg.value_lists) {
                if let Some(v) = arg.as_value() {
                    self.check_use(state, v, &mut report);
                }
            }
        }
        if is_original {
            self.check_original_block_calls(inst, &mut report);
        } else if opcode == Opcode::Jump {
            self.check_landing_jump(inst, &mut report);
        }
        changed
    }

    /// Check that `v`, which is a value being used as an operand to some
    /// instruction, is not an invalidated `needs_stack_map` value.
    fn check_use(&self, state: &State, v: Value, report: &mut impl FnMut(String)) {
        let v = self.spilled.dfg.resolve_aliases(v);
        if self.stack_map_vals.contains(v) && state.invalid.contains(v) {
            report(format!(
                "use of `needs_stack_map` value {v} after a safepoint without reloading it"
            ));
        }
    }

    /// Check that an original instruction's non-block-call operands have the
    /// same abstract values as in the original function.
    fn check_original_operands(&self, inst: Inst, report: &mut impl FnMut(String)) {
        let (orig, spilled) = (self.original, self.spilled);
        let operands = |func: &'a Function| -> Vec<Value> {
            let data = &func.dfg.insts[inst];
            func.dfg
                .inst_args(inst)
                .iter()
                .copied()
                .chain(
                    data.exception_table()
                        .into_iter()
                        .flat_map(|et| func.dfg.exception_tables[et].contexts()),
                )
                .collect()
        };
        let orig_operands = operands(orig);
        let spilled_operands = operands(spilled);
        if orig_operands.len() != spilled_operands.len() {
            report(format!("{inst}'s number of operands changed"));
            return;
        }
        for (i, (o, s)) in orig_operands.iter().zip(&spilled_operands).enumerate() {
            let expected = self.original_vals.get(orig, *o);
            let actual = self.spilled_vals.get(spilled, *s);
            if !AbstractValue::matches(expected, actual) {
                report(format!(
                    "operand {i} ({s}) has abstract value {actual}, expected {expected}"
                ));
            }
        }
    }

    /// Check that an original instruction's block calls pass the same abstract
    /// values to the same blocks as in the original function, possibly via a
    /// landing block.
    fn check_original_block_calls(&self, inst: Inst, report: &mut impl FnMut(String)) {
        let (orig, spilled) = (self.original, self.spilled);
        let orig_dests = orig.dfg.insts[inst]
            .branch_destination(&orig.dfg.jump_tables, &orig.dfg.exception_tables);
        let spilled_dests = spilled.dfg.insts[inst]
            .branch_destination(&spilled.dfg.jump_tables, &spilled.dfg.exception_tables);
        if orig_dests.len() != spilled_dests.len() {
            report(format!("{inst}'s number of branch destinations changed"));
            return;
        }
        for (orig_dest, spilled_dest) in orig_dests.iter().zip(spilled_dests) {
            let orig_target = orig_dest.block(&orig.dfg.value_lists);
            let spilled_target = spilled_dest.block(&spilled.dfg.value_lists);
            if spilled_target == orig_target {
                self.check_block_call_args(inst, inst, orig_dest, spilled_dest, report);
            } else if self.landing_blocks[spilled_target].is_none() {
                report(format!(
                    "branch to {spilled_target}, expected a branch to {orig_target}"
                ));
            }
            // Otherwise, `check_landing_jump` checks the landing block's
            // `jump` to the original target.
        }
    }

    /// Check a landing block's `jump` against the original `try_call` edge.
    fn check_landing_jump(&self, inst: Inst, report: &mut impl FnMut(String)) {
        let block = self.spilled.layout.inst_block(inst).unwrap();

        // Check that the block is a landing block, and get its associated
        // `try_call` instruction and index within the `try_call`'s outgoing
        // edges.
        let Some((try_call, edge_index)) = self.landing_blocks[block] else {
            report(String::from("`jump` inserted outside of a landing block"));
            return;
        };

        if self.spilled.layout.last_inst(block) != Some(inst) {
            report(format!("landing block {block} has more than one `jump`"));
            return;
        }

        // Check that the landing block targets the original destination.
        let orig_dest = &self.original.dfg.insts[try_call].branch_destination(
            &self.original.dfg.jump_tables,
            &self.original.dfg.exception_tables,
        )[edge_index];
        let spilled_dest = &self.spilled.dfg.insts[inst].branch_destination(
            &self.spilled.dfg.jump_tables,
            &self.spilled.dfg.exception_tables,
        )[0];
        let orig_target = orig_dest.block(&self.original.dfg.value_lists);
        let spilled_target = spilled_dest.block(&self.spilled.dfg.value_lists);
        if orig_target != spilled_target {
            report(format!(
                "landing block jumps to {spilled_target}, expected {orig_target}"
            ));
            return;
        }

        // Check that the `needs_stack_map` attributes for the block-call
        // arguments match up with those of the destination block's parameters.
        for (arg, target_param) in spilled_dest
            .args(&self.spilled.dfg.value_lists)
            .zip(self.original.dfg.block_params(orig_target))
        {
            let Some(v) = arg.as_value() else { continue };
            let v = self.spilled.dfg.resolve_aliases(v);
            let is_landing_param =
                matches!(self.spilled.dfg.value_def(v), ir::ValueDef::Param(b, _) if b == block);
            if is_landing_param
                && self.spilled.dfg.needs_stack_map(v)
                    != self.original.dfg.needs_stack_map(*target_param)
            {
                report(format!(
                    "landing block parameter {v}'s `needs_stack_map` attribute differs from \
                     {target_param}'s"
                ));
            }
        }

        // Finally, check the block-call arguments themselves.
        self.check_block_call_args(try_call, inst, orig_dest, spilled_dest, report);
    }

    /// Check that block-call arguments have the correct arity and expected
    /// abstract values.
    fn check_block_call_args(
        &self,
        orig_inst: Inst,
        spilled_inst: Inst,
        orig_dest: &ir::BlockCall,
        spilled_dest: &ir::BlockCall,
        report: &mut impl FnMut(String),
    ) {
        let (orig, spilled) = (self.original, self.spilled);
        let orig_args: Vec<_> = orig_dest.args(&orig.dfg.value_lists).collect();
        let spilled_args: Vec<_> = spilled_dest.args(&spilled.dfg.value_lists).collect();
        if orig_args.len() != spilled_args.len() {
            report(String::from("number of block-call arguments changed"));
            return;
        }
        for (i, (o, s)) in orig_args.iter().zip(&spilled_args).enumerate() {
            let expected = self.original_vals.get_block_arg(orig, orig_inst, *o);
            let actual = self.spilled_vals.get_block_arg(spilled, spilled_inst, *s);
            if !AbstractValue::matches(expected, actual) {
                report(format!(
                    "block-call argument {i} ({s}) has abstract value {actual}, expected \
                     {expected}"
                ));
            }
        }
    }

    /// Abstractly interpret a safepoint instruction.
    ///
    /// Checks that only `needs_stack_map` values are named by stack map entries.
    ///
    /// Invalidates all `needs_stack_map` values that are not named by a stack
    /// map entry (as the collector could have moved or reclaimed them).
    fn interpret_safepoint(&self, inst: Inst, state: &mut State, report: &mut impl FnMut(String)) {
        // Check stack map entries.
        let entries = self
            .spilled
            .dfg
            .user_stack_map_entries(inst)
            .unwrap_or_default();
        let mut listed = BTreeSet::new();
        for entry in entries {
            let key = (entry.slot, i64::from(entry.offset));
            match state.slots.get(&key) {
                Some(AbstractStackSlot::Holds {
                    ty,
                    stack_map_val: true,
                    valid: true,
                    ..
                }) if *ty == entry.ty => {}
                _ => report(format!(
                    "stack map entry `{} @ {}+{}` does not hold a valid `needs_stack_map` value \
                     of that type",
                    entry.ty, entry.slot, entry.offset
                )),
            }
            listed.insert(key);
        }

        // Invalidate unlisted `needs_stack_map` values.
        for (key, slot) in state.slots.iter_mut() {
            if let AbstractStackSlot::Holds {
                stack_map_val: true,
                valid,
                ..
            } = slot
            {
                if !listed.contains(key) {
                    *valid = false;
                }
            }
        }
        state.invalid.extend(self.stack_map_vals.iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor::{Cursor, FuncCursor};
    use crate::ir::{
        AbiParam, ExtFuncData, ExternalName, FuncRef, InstBuilder, Signature, UserExternalName,
        UserFuncName, types::I64,
    };
    use crate::isa::CallConv;
    use crate::safepoints::SafepointSpiller;

    struct Sample {
        func: Function,
        alloc: FuncRef,
        consume: FuncRef,
        v0: Value,
    }

    fn import(func: &mut Function, params: &[ir::Type], returns: &[ir::Type]) -> FuncRef {
        let mut sig = Signature::new(CallConv::SystemV);
        sig.params
            .extend(params.iter().map(|ty| AbiParam::new(*ty)));
        sig.returns
            .extend(returns.iter().map(|ty| AbiParam::new(*ty)));
        let signature = func.import_signature(sig);
        let index = u32::try_from(func.dfg.ext_funcs.len()).unwrap();
        let name = func.declare_imported_user_function(UserExternalName {
            namespace: 0,
            index,
        });
        func.import_function(ExtFuncData {
            name: ExternalName::user(name),
            signature,
            colocated: true,
            patchable: false,
        })
    }

    /// Build:
    ///
    /// ```text
    /// block0:
    ///     v0 needs_stack_map = call alloc()
    ///     v1 needs_stack_map = call alloc()
    ///     call consume(v0)
    ///     jump block1(v0, v1)
    ///
    /// block1(v2 needs_stack_map: i64, v3 needs_stack_map: i64):
    ///     call consume(v3)
    ///     call consume2(v2, v3)
    ///     return
    /// ```
    fn sample() -> Sample {
        let mut func = Function::with_name_signature(
            UserFuncName::testcase("sample"),
            Signature::new(CallConv::SystemV),
        );
        let alloc = import(&mut func, &[], &[I64]);
        let consume = import(&mut func, &[I64], &[]);
        let consume2 = import(&mut func, &[I64, I64], &[]);

        let block0 = func.dfg.make_block();
        let block1 = func.dfg.make_block();
        let v2 = func.dfg.append_block_param(block1, I64);
        let v3 = func.dfg.append_block_param(block1, I64);
        func.dfg.set_needs_stack_map(v2);
        func.dfg.set_needs_stack_map(v3);

        let mut pos = FuncCursor::new(&mut func);
        pos.insert_block(block0);
        let call = pos.ins().call(alloc, &[]);
        let v0 = pos.func.dfg.first_result(call);
        let call = pos.ins().call(alloc, &[]);
        let v1 = pos.func.dfg.first_result(call);
        pos.ins().call(consume, &[v0]);
        pos.ins().jump(block1, &[v0.into(), v1.into()]);

        pos.insert_block(block1);
        pos.ins().call(consume, &[v3]);
        pos.ins().call(consume2, &[v2, v3]);
        pos.ins().return_(&[]);

        func.dfg.set_needs_stack_map(v0);
        func.dfg.set_needs_stack_map(v1);

        Sample {
            func,
            alloc,
            consume,
            v0,
        }
    }

    /// Spill `sample`, returning the original and spilled functions.
    fn spill(sample: &Sample) -> (Function, Function) {
        let original = sample.func.clone();
        let mut spilled = sample.func.clone();
        SafepointSpiller::default().run(&mut spilled, ir::types::I64);
        check(&original, &spilled).expect("the unmodified spilling should check");
        (original, spilled)
    }

    fn insts(func: &Function) -> Vec<Inst> {
        func.layout
            .blocks()
            .flat_map(|b| func.layout.block_insts(b))
            .collect()
    }

    fn calls_to(func: &Function, callee: FuncRef) -> Vec<Inst> {
        insts(func)
            .into_iter()
            .filter(|inst| {
                matches!(
                    func.dfg.insts[*inst],
                    InstructionData::Call { func_ref, .. } if func_ref == callee
                )
            })
            .collect()
    }

    fn insts_with_opcode(func: &Function, opcode: Opcode) -> Vec<Inst> {
        insts(func)
            .into_iter()
            .filter(|inst| func.dfg.insts[*inst].opcode() == opcode)
            .collect()
    }

    fn assert_check_fails(original: &Function, spilled: &Function, msg: &str) {
        let errors = check(original, spilled).expect_err("checker should reject this");
        assert!(
            errors.0.iter().any(|e| e.message.contains(msg)),
            "expected an error containing {msg:?}, got: {errors}\n{}",
            spilled.display()
        );
    }

    #[test]
    fn unmodified() {
        spill(&sample());
    }

    #[test]
    fn remove_stack_map_entry() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let second_alloc = calls_to(&spilled, sample.alloc)[1];
        assert!(spilled.dfg.user_stack_map_entries(second_alloc).is_some());
        spilled.dfg.take_user_stack_map_entries(second_alloc);
        assert_check_fails(
            &original,
            &spilled,
            "after a safepoint whose stack map did not include it",
        );
    }

    #[test]
    fn reload_from_wrong_slot() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let slots: Vec<StackSlot> = spilled.sized_stack_slots.keys().collect();
        assert_eq!(slots.len(), 2);
        let load = insts_with_opcode(&spilled, Opcode::Load)[0];
        let addr = spilled.dfg.inst_args(load)[0];
        let addr_inst = spilled.dfg.value_def(addr).unwrap_inst();
        let InstructionData::StackAddr { stack_slot, .. } = &mut spilled.dfg.insts[addr_inst]
        else {
            panic!("reloads should load from a `stack_addr`");
        };
        *stack_slot = if *stack_slot == slots[0] {
            slots[1]
        } else {
            slots[0]
        };
        assert_check_fails(&original, &spilled, "has abstract value");
    }

    #[test]
    fn drop_spill_store() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let store = insts_with_opcode(&spilled, Opcode::Store)[0];
        spilled.layout.remove_inst(store);
        assert_check_fails(
            &original,
            &spilled,
            "does not hold a valid `needs_stack_map` value",
        );
    }

    #[test]
    fn use_stale_value_instead_of_reload() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let consume = calls_to(&spilled, sample.consume)[0];
        spilled.dfg.inst_args_mut(consume)[0] = sample.v0;
        assert_check_fails(
            &original,
            &spilled,
            "after a safepoint without reloading it",
        );
    }

    #[test]
    fn swap_block_call_args() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let jump = insts_with_opcode(&spilled, Opcode::Jump)[0];
        let mut args: Vec<Value> = spilled.dfg.inst_values(jump).collect();
        assert_eq!(args.len(), 2);
        args.reverse();
        spilled.dfg.overwrite_inst_values(jump, args.into_iter());
        assert_check_fails(&original, &spilled, "block-call argument 0");
    }

    #[test]
    fn reload_before_safepoint() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        // Hoist `consume(v0)`'s reload above the preceding safepoint.
        let consume = calls_to(&spilled, sample.consume)[0];
        let reload = spilled
            .dfg
            .value_def(spilled.dfg.inst_args(consume)[0])
            .unwrap_inst();
        let addr = spilled
            .dfg
            .value_def(spilled.dfg.inst_args(reload)[0])
            .unwrap_inst();
        let second_alloc = calls_to(&spilled, sample.alloc)[1];
        for inst in [addr, reload] {
            spilled.layout.remove_inst(inst);
            spilled.layout.insert_inst(inst, second_alloc);
        }
        assert_check_fails(
            &original,
            &spilled,
            "after a safepoint without reloading it",
        );
    }

    #[test]
    fn reload_without_attr() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        // Redirect `consume(v0)` to an equivalent reload without the attribute.
        let consume = calls_to(&spilled, sample.consume)[0];
        let reload = spilled
            .dfg
            .value_def(spilled.dfg.inst_args(consume)[0])
            .unwrap_inst();
        let addr = spilled.dfg.inst_args(reload)[0];
        let mut pos = FuncCursor::new(&mut spilled).at_inst(consume);
        let without_attr = pos.ins().load(I64, ir::MemFlagsData::trusted(), addr, 0);
        spilled.dfg.inst_args_mut(consume)[0] = without_attr;
        assert_check_fails(
            &original,
            &spilled,
            "does not have the `needs_stack_map` attribute",
        );
    }

    #[test]
    fn inexact_store_into_spill_slot() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let store = insts_with_opcode(&spilled, Opcode::Store)[0];
        let [x, p] = spilled.dfg.inst_args(store) else {
            panic!("`store` has two operands");
        };
        let (x, p) = (*x, *p);
        let mut pos = FuncCursor::new(&mut spilled).after_inst(store);
        let unknown = pos.ins().iadd(p, x);
        pos.ins().store(ir::MemFlagsData::trusted(), x, unknown, 0);
        assert_check_fails(&original, &spilled, "not statically known");
    }

    #[test]
    fn overlapping_store() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        // Overwrite the upper half of a spilled `i64`.
        let store = insts_with_opcode(&spilled, Opcode::Store)[0];
        let [x, p] = spilled.dfg.inst_args(store) else {
            panic!("`store` has two operands");
        };
        let (x, p) = (*x, *p);
        let mut pos = FuncCursor::new(&mut spilled).after_inst(store);
        pos.ins().istore32(ir::MemFlagsData::trusted(), x, p, 4);
        assert_check_fails(&original, &spilled, "whose contents are unknown");
    }

    #[test]
    fn spill_slot_address_escapes() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let store = insts_with_opcode(&spilled, Opcode::Store)[0];
        let p = spilled.dfg.inst_args(store)[1];
        let mut pos = FuncCursor::new(&mut spilled).after_inst(store);
        pos.ins().call(sample.consume, &[p]);
        assert_check_fails(&original, &spilled, "the address of a spill slot escapes");
    }

    /// Build:
    ///
    /// ```text
    /// block0:
    ///     v0 needs_stack_map = call alloc()
    ///     try_call alloc(), block1(ret0, v0), [ default: block2(exn0, v0) ]
    ///
    /// block1(v1: i64, v2 needs_stack_map: i64):
    ///     return
    ///
    /// block2(v3: i64, v4 needs_stack_map: i64):
    ///     return
    /// ```
    fn try_call_sample() -> (Function, Inst) {
        let mut func = Function::with_name_signature(
            UserFuncName::testcase("try_call"),
            Signature::new(CallConv::SystemV),
        );
        let alloc = import(&mut func, &[], &[I64]);
        let sig = func.dfg.ext_funcs[alloc].signature;
        let block0 = func.dfg.make_block();
        let block1 = func.dfg.make_block();
        let block2 = func.dfg.make_block();
        for block in [block1, block2] {
            func.dfg.append_block_param(block, I64);
            let v = func.dfg.append_block_param(block, I64);
            func.dfg.set_needs_stack_map(v);
        }

        let mut pos = FuncCursor::new(&mut func);
        pos.insert_block(block0);
        let call = pos.ins().call(alloc, &[]);
        let v0 = pos.func.dfg.first_result(call);
        pos.func.dfg.set_needs_stack_map(v0);
        let pool = &mut pos.func.dfg.value_lists;
        let normal = ir::BlockCall::new(block1, [BlockArg::TryCallRet(0), v0.into()], pool);
        let exn = ir::BlockCall::new(block2, [BlockArg::TryCallExn(0), v0.into()], pool);
        let table = pos
            .func
            .dfg
            .exception_tables
            .push(ir::ExceptionTableData::new(
                sig,
                normal,
                [ir::ExceptionTableItem::Default(exn)],
            ));
        let try_call = pos.ins().try_call(alloc, &[], table);
        for block in [block1, block2] {
            pos.insert_block(block);
            pos.ins().return_(&[]);
        }
        (func, try_call)
    }

    /// Spill `try_call_sample`, returning the original and spilled functions
    /// and the `try_call`.
    fn spill_try_call() -> (Function, Function, Inst) {
        let (func, try_call) = try_call_sample();
        let original = func.clone();
        let mut spilled = func;
        SafepointSpiller::default().run(&mut spilled, I64);
        check(&original, &spilled).expect("the unmodified spilling should check");
        (original, spilled, try_call)
    }

    #[test]
    fn landing_block_shared_by_two_edges() {
        let (original, mut spilled, try_call) = spill_try_call();

        // Send normal returns to the exception edge's landing block.
        let dests = spilled.dfg.insts[try_call]
            .branch_destination(&spilled.dfg.jump_tables, &spilled.dfg.exception_tables);
        let exn_landing = dests[1].block(&spilled.dfg.value_lists);
        assert!(!original.layout.is_block_inserted(exn_landing));
        let pool = &mut spilled.dfg.value_lists;
        let merged = ir::BlockCall::new(exn_landing, [BlockArg::TryCallRet(0)], pool);
        let dfg = &mut spilled.dfg;
        dfg.insts[try_call]
            .branch_destination_mut(&mut dfg.jump_tables, &mut dfg.exception_tables)[0] = merged;
        assert_check_fails(&original, &spilled, "target of more than one edge");
    }

    #[test]
    fn landing_param_with_wrong_attr() {
        let (original, mut spilled, try_call) = spill_try_call();
        let dests = spilled.dfg.insts[try_call]
            .branch_destination(&spilled.dfg.jump_tables, &spilled.dfg.exception_tables);
        let normal_landing = dests[0].block(&spilled.dfg.value_lists);
        assert!(!original.layout.is_block_inserted(normal_landing));
        // The landing parameter is passed to `v1`, which isn't `needs_stack_map`.
        let param = spilled.dfg.block_params(normal_landing)[0];
        spilled.dfg.set_needs_stack_map(param);
        assert_check_fails(&original, &spilled, "`needs_stack_map` attribute differs");
    }

    #[test]
    fn change_callee() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        let consume = calls_to(&spilled, sample.consume)[0];
        let InstructionData::Call { func_ref, .. } = &mut spilled.dfg.insts[consume] else {
            unreachable!()
        };
        *func_ref = sample.alloc;
        assert_check_fails(&original, &spilled, "changed other than its operands");
    }

    #[test]
    fn reorder_original_insts() {
        let sample = sample();
        let (original, mut spilled) = spill(&sample);
        // Move `call consume(v3)` after `call consume2(v2, v3)`.
        let consume = calls_to(&spilled, sample.consume)[1];
        let block = spilled.layout.inst_block(consume).unwrap();
        let ret = spilled.layout.last_inst(block).unwrap();
        spilled.layout.remove_inst(consume);
        spilled.layout.insert_inst(consume, ret);
        assert_check_fails(&original, &spilled, "original instructions changed order");
    }

    /// Build:
    ///
    /// ```text
    /// block0(v0 needs_stack_map: i64, v1 needs_stack_map: i64, v2: i8):
    ///     brif v2, block1(v0), block1(v1)
    ///
    /// block1(v3 needs_stack_map: i64):
    ///     jump block2(v3)
    ///
    /// block2(v4 needs_stack_map: i64):
    ///     call safepoint()
    ///     call consume(v4)
    ///     return
    /// ```
    ///
    /// Returns the function, `block1`, `v3`, and `v4`.
    fn copy_of_merge() -> (Function, Block, Value, Value) {
        let mut sig = Signature::new(CallConv::SystemV);
        sig.params
            .extend([I64, I64, ir::types::I8].map(AbiParam::new));
        let mut func = Function::with_name_signature(UserFuncName::testcase("copy"), sig);
        let safepoint = import(&mut func, &[], &[]);
        let consume = import(&mut func, &[I64], &[]);

        let block0 = func.dfg.make_block();
        let block1 = func.dfg.make_block();
        let block2 = func.dfg.make_block();
        let v0 = func.dfg.append_block_param(block0, I64);
        let v1 = func.dfg.append_block_param(block0, I64);
        let v2 = func.dfg.append_block_param(block0, ir::types::I8);
        let v3 = func.dfg.append_block_param(block1, I64);
        let v4 = func.dfg.append_block_param(block2, I64);
        for v in [v0, v1, v3, v4] {
            func.dfg.set_needs_stack_map(v);
        }

        let mut pos = FuncCursor::new(&mut func);
        pos.insert_block(block0);
        pos.ins()
            .brif(v2, block1, &[v0.into()], block1, &[v1.into()]);
        pos.insert_block(block1);
        pos.ins().jump(block2, &[v3.into()]);
        pos.insert_block(block2);
        pos.ins().call(safepoint, &[]);
        pos.ins().call(consume, &[v4]);
        pos.ins().return_(&[]);
        (func, block1, v3, v4)
    }

    #[test]
    fn copy_of_merged_param_is_equated() {
        let (func, _, v3, v4) = copy_of_merge();
        let vals = original_abstract_values(&func).unwrap();
        assert_eq!(vals.get(&func, v3), AbstractValue::Value(v3));
        assert_eq!(vals.get(&func, v4), AbstractValue::Value(v3));
    }

    #[test]
    fn reload_copy_from_merged_params_slot() {
        let (func, block1, v3, _) = copy_of_merge();
        let original = func.clone();
        let mut spilled = func;
        SafepointSpiller::default().run(&mut spilled, I64);
        check(&original, &spilled).expect("the unmodified spilling should check");

        // Spill `v3` in `block1` instead of its copy `v4` in `block2`. This is
        // correct because `v4 == v3` on every path.
        let [store] = insts_with_opcode(&spilled, Opcode::Store)[..] else {
            panic!("only `v4` should be spilled");
        };
        let addr = spilled
            .dfg
            .value_def(spilled.dfg.inst_args(store)[1])
            .unwrap_inst();
        let jump = spilled.layout.last_inst(block1).unwrap();
        for inst in [addr, store] {
            spilled.layout.remove_inst(inst);
            spilled.layout.insert_inst(inst, jump);
        }
        spilled.dfg.inst_args_mut(store)[0] = v3;
        check(&original, &spilled).expect("reloading `v4` from `v3`'s slot should check");
    }

    #[test]
    fn loop_params() {
        // block0(v0: i64, v1: i64, v2: i8):
        //     jump block1(v0)
        //
        // block1(v3: i64):
        //     brif v2, block2(v3), block2(v1)
        //
        // block2(v4: i64):
        //     brif v2, block1(v4), block3(v4)
        //
        // block3(v5: i64):
        //     return
        let mut sig = Signature::new(CallConv::SystemV);
        sig.params
            .extend([I64, I64, ir::types::I8].map(AbiParam::new));
        let mut func = Function::with_name_signature(UserFuncName::testcase("loop"), sig);
        let blocks = [(); 4].map(|_| func.dfg.make_block());
        let v0 = func.dfg.append_block_param(blocks[0], I64);
        let v1 = func.dfg.append_block_param(blocks[0], I64);
        let v2 = func.dfg.append_block_param(blocks[0], ir::types::I8);
        let v3 = func.dfg.append_block_param(blocks[1], I64);
        let v4 = func.dfg.append_block_param(blocks[2], I64);
        let v5 = func.dfg.append_block_param(blocks[3], I64);

        let mut pos = FuncCursor::new(&mut func);
        pos.insert_block(blocks[0]);
        pos.ins().jump(blocks[1], &[v0.into()]);
        pos.insert_block(blocks[1]);
        pos.ins()
            .brif(v2, blocks[2], &[v3.into()], blocks[2], &[v1.into()]);
        pos.insert_block(blocks[2]);
        pos.ins()
            .brif(v2, blocks[1], &[v4.into()], blocks[3], &[v4.into()]);
        pos.insert_block(blocks[3]);
        pos.ins().return_(&[]);

        let vals = original_abstract_values(&func).unwrap();
        assert_eq!(vals.get(&func, v3), AbstractValue::Value(v3));
        assert_eq!(vals.get(&func, v4), AbstractValue::Value(v4));
        assert_eq!(vals.get(&func, v5), AbstractValue::Value(v4));
    }

    #[test]
    fn unsolvable_param() {
        // Invalid CLIF: `v0` is defined in an unreachable block.
        //
        // block0:
        //     jump block1(v0)
        //
        // block1(v1: i64):
        //     return
        //
        // block2:
        //     v0 = iconst.i64 0
        //     return
        let mut func = Function::with_name_signature(
            UserFuncName::testcase("unsolvable"),
            Signature::new(CallConv::SystemV),
        );
        let blocks = [(); 3].map(|_| func.dfg.make_block());
        let v1 = func.dfg.append_block_param(blocks[1], I64);
        for block in blocks {
            func.layout.append_block(block);
        }
        let mut pos = FuncCursor::new(&mut func).at_bottom(blocks[2]);
        let v0 = pos.ins().iconst(I64, 0);
        pos.ins().return_(&[]);
        pos.goto_bottom(blocks[0]);
        pos.ins().jump(blocks[1], &[v0.into()]);
        pos.goto_bottom(blocks[1]);
        pos.ins().return_(&[]);

        let errors = check(&func, &func).expect_err("the checker should reject this");
        assert!(
            errors
                .0
                .iter()
                .any(|e| e.location == v1.into()
                    && e.message.contains("cannot solve block parameter")),
            "unexpected errors: {errors}"
        );
    }
}
