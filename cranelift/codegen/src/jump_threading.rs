//! Jump threading.
//!
//! This pass removes control-flow edges into blocks that do nothing but
//! transfer control elsewhere:
//!
//! * A `jump` into a block whose only instruction is `return` is replaced with
//!   a copy of that `return`, with the block's parameters substituted by the
//!   jump's arguments, as long as all of the block's predecessors are such
//!   jumps and there are only a few of them.
//!
//! * A branch edge into a parameterless block whose only instruction is `jump`
//!   is redirected to that jump's destination, with the same arguments.
//!
//! Any value used by the forwarded block's terminator other than its own
//! parameters is defined in a block that strictly dominates it, and therefore
//! dominates all of its predecessors, so it is valid at the rewritten edge too.
//! Jump-only blocks with parameters are not threaded around: those parameters
//! may be used by blocks they dominate, and finding out would mean scanning
//! the whole function.
//!
//! Blocks left without predecessors are not removed here; the pass runs before
//! the CFG is computed so that unreachable code elimination removes them.

use crate::cursor::{Cursor, FuncCursor};
use crate::ir::{self, Block, BlockArg, BlockCall, Function, Inst, InstBuilder, Opcode, Value};
use crate::timing;
use crate::trace;
use alloc::vec::Vec;
use cranelift_entity::{EntitySet, SecondaryMap};

/// Upper bound on how many jump-only blocks a single edge is threaded through,
/// so that a cycle of jump-only blocks cannot loop forever.
const MAX_THREAD_STEPS: usize = 8;

/// A return-only block is duplicated into its `jump` predecessors only when it
/// has at most this many of them, to bound code growth.
const MAX_RETURN_DUPLICATES: u32 = 4;

/// Upper bound on the rounds of return duplication. A round can turn a block
/// that only jumped to a return-only block into a return-only block itself.
const MAX_RETURN_ROUNDS: usize = 4;

/// Perform jump threading. Returns `true` if the function was changed.
pub fn do_jump_threading(func: &mut Function) -> bool {
    let _tt = timing::jump_threading();
    // Returns are duplicated first: threading a branch through a block that
    // only jumps to a return-only block would otherwise leave a branch to the
    // shared return block instead of a block that returns directly.
    let duplicated = duplicate_returns(func);
    let threaded = thread_jumps(func);
    duplicated || threaded
}

/// The only instruction of `block`, if it has exactly one.
fn sole_inst(func: &Function, block: Block) -> Option<Inst> {
    let first = func.layout.first_inst(block)?;
    (func.layout.last_inst(block) == Some(first)).then_some(first)
}

/// Blocks that are branched to from themselves or a later block in the
/// layout. This over-approximates the targets of back edges without needing a
/// dominator tree; it only decides where threading is skipped.
fn loop_headers(func: &Function) -> EntitySet<Block> {
    let mut headers = EntitySet::with_capacity(func.dfg.num_blocks());
    let mut seen = EntitySet::with_capacity(func.dfg.num_blocks());
    for block in func.layout.blocks() {
        seen.insert(block);
        let Some(term) = func.layout.last_inst(block) else {
            continue;
        };
        let dfg = &func.dfg;
        for call in dfg.insts[term].branch_destination(&dfg.jump_tables, &dfg.exception_tables) {
            let target = call.block(&dfg.value_lists);
            if seen.contains(target) {
                headers.insert(target);
            }
        }
    }
    headers
}

/// Replace uses of `params` with the corresponding `args`.
fn substitute(func: &Function, value: Value, params: &[Value], args: &[Value]) -> Value {
    let value = func.dfg.resolve_aliases(value);
    match params.iter().position(|&p| p == value) {
        Some(i) => args[i],
        None => value,
    }
}

/// The edge's arguments, if they are all plain values.
fn edge_values(func: &Function, call: BlockCall) -> Option<Vec<Value>> {
    call.args(&func.dfg.value_lists)
        .map(|arg| arg.as_value())
        .collect()
}

fn num_destinations(func: &Function, term: Inst) -> usize {
    let dfg = &func.dfg;
    dfg.insts[term]
        .branch_destination(&dfg.jump_tables, &dfg.exception_tables)
        .len()
}

fn thread_jumps(func: &mut Function) -> bool {
    // Edges are not redirected to a loop header, so that a jump-only block in
    // front of a loop stays available as its preheader for LICM.
    let loop_headers = loop_headers(func);
    let mut changed = false;
    let mut pos = FuncCursor::new(func);
    while let Some(block) = pos.next_block() {
        let Some(term) = pos.func.layout.last_inst(block) else {
            continue;
        };
        // Leave `try_call` edges alone.
        if !matches!(
            pos.func.dfg.insts[term].opcode(),
            Opcode::Jump | Opcode::Brif | Opcode::BrTable
        ) {
            continue;
        }
        let mut i = 0;
        // A `brif` may turn into a `jump` while its edges are threaded, so the
        // number of destinations is re-read each time.
        while i < num_destinations(pos.func, term) {
            for _ in 0..MAX_THREAD_STEPS {
                if i >= num_destinations(pos.func, term)
                    || !thread_edge(pos.func, &loop_headers, term, i)
                {
                    break;
                }
                changed = true;
            }
            i += 1;
        }
    }
    changed
}

/// Thread the `i`th destination of `term` through its target if the target is
/// a parameterless jump-only block. Returns `true` if `term` was changed.
fn thread_edge(func: &mut Function, loop_headers: &EntitySet<Block>, term: Inst, i: usize) -> bool {
    let dfg = &func.dfg;
    let call = dfg.insts[term].branch_destination(&dfg.jump_tables, &dfg.exception_tables)[i];
    let target = call.block(&dfg.value_lists);
    if !dfg.block_params(target).is_empty() || func.layout.is_cold(target) {
        return false;
    }
    let Some(jump) = sole_inst(func, target) else {
        return false;
    };
    let ir::InstructionData::Jump {
        opcode: Opcode::Jump,
        destination,
    } = dfg.insts[jump]
    else {
        return false;
    };
    let next = destination.block(&dfg.value_lists);
    if next == target || loop_headers.contains(next) {
        return false;
    }

    // Two `brif` edges into the same block need distinct edge blocks when
    // lowered, unless they are identical and the `brif` can become a `jump`.
    if let ir::InstructionData::Brif { blocks, .. } = dfg.insts[term] {
        let other = blocks[1 - i];
        if other.block(&dfg.value_lists) == next {
            let pool = &dfg.value_lists;
            let resolve = |arg: BlockArg| arg.as_value().map(|v| dfg.resolve_aliases(v));
            if !other
                .args(pool)
                .map(resolve)
                .eq(destination.args(pool).map(resolve))
            {
                return false;
            }
            trace!("jump threading: {term} becomes a jump to {next}");
            let args: Vec<BlockArg> = destination.args(pool).collect();
            func.replace(term).jump(next, &args);
            return true;
        }
    }

    trace!("jump threading: {term} edge {i} {target} -> {next}");
    let dfg = &mut func.dfg;
    let new_call = destination.deep_clone(&mut dfg.value_lists);
    dfg.insts[term].branch_destination_mut(&mut dfg.jump_tables, &mut dfg.exception_tables)[i] =
        new_call;
    true
}

fn duplicate_returns(func: &mut Function) -> bool {
    let mut changed = false;
    for _ in 0..MAX_RETURN_ROUNDS {
        if !duplicate_returns_round(func) {
            break;
        }
        changed = true;
    }
    changed
}

/// The `jump` terminating `block` and its destination, if that destination is
/// a return-only block other than `block` itself.
fn jump_to_return_block(func: &Function, block: Block) -> Option<(Inst, BlockCall, Inst)> {
    let term = func.layout.last_inst(block)?;
    let ir::InstructionData::Jump {
        opcode: Opcode::Jump,
        destination,
    } = func.dfg.insts[term]
    else {
        return None;
    };
    let target = destination.block(&func.dfg.value_lists);
    if target == block {
        return None;
    }
    let ret = sole_inst(func, target)?;
    (func.dfg.insts[ret].opcode() == Opcode::Return).then_some((term, destination, ret))
}

fn duplicate_returns_round(func: &mut Function) -> bool {
    let mut jump_preds: SecondaryMap<Block, u32> = SecondaryMap::new();
    let mut all_preds: SecondaryMap<Block, u32> = SecondaryMap::new();
    let mut jumps = Vec::new();
    for block in func.layout.blocks() {
        if let Some((term, destination, ret)) = jump_to_return_block(func, block) {
            jump_preds[destination.block(&func.dfg.value_lists)] += 1;
            jumps.push((term, destination, ret));
        }
        if let Some(term) = func.layout.last_inst(block) {
            let dfg = &func.dfg;
            for call in dfg.insts[term].branch_destination(&dfg.jump_tables, &dfg.exception_tables)
            {
                all_preds[call.block(&dfg.value_lists)] += 1;
            }
        }
    }

    let mut changed = false;
    for (term, destination, ret) in jumps {
        let target = destination.block(&func.dfg.value_lists);
        // Only duplicate when every edge into the block is such a `jump`, so
        // that the block itself goes away instead of being kept next to the
        // copies.
        if jump_preds[target] > MAX_RETURN_DUPLICATES || jump_preds[target] != all_preds[target] {
            continue;
        }
        let Some(args) = edge_values(func, destination) else {
            continue;
        };
        let params = func.dfg.block_params(target);
        let values: Vec<Value> = func
            .dfg
            .inst_args(ret)
            .iter()
            .map(|&v| substitute(func, v, params, &args))
            .collect();
        trace!("jump threading: {term} duplicates the return of {target}");
        func.replace(term).return_(&values);
        changed = true;
    }
    changed
}
