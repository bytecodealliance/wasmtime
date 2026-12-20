//! Schedule independent address arithmetic in guarded pointer-chasing loops.
use crate::cursor::{Cursor, FuncCursor};
use crate::dominator_tree::DominatorTree;
use crate::entity::SecondaryMap;
use crate::flowgraph::ControlFlowGraph;
use crate::ir::{Block, BlockArg, Function, Inst, InstBuilder, Opcode, Value, ValueDef, types};
use crate::loop_analysis::{Loop, LoopAnalysis};
use alloc::{collections::BTreeSet, vec::Vec};

// Estimate integer pressure before lowering. Leave room for two new live
// ranges, fixed registers and temporaries. Bound analysis of large CFGs.
fn address_cost(
    f: &Function,
    cfg: &ControlFlowGraph,
    loops: &LoopAnalysis,
    lp: Loop,
) -> Option<bool> {
    let mut entry = SecondaryMap::<Block, BTreeSet<Value>>::new();
    let d = &f.dfg;
    let count = |v: Value| {
        d.value_type(v).is_int()
            && !matches!(d.value_def(v),ValueDef::Result(i,_) if d.insts[i].opcode()==Opcode::Iconst)
    };
    let blocks: Vec<_> = f.layout.blocks().collect();
    let mut peak = 0;
    for _ in 0..8 {
        let mut changed = false;
        for &b in blocks.iter().rev() {
            let mut live = BTreeSet::new();
            for s in cfg.succ_iter(b) {
                live.extend(entry[s].iter().copied());
            }
            for i in f.layout.block_insts(b).rev() {
                for v in d.inst_results(i) {
                    live.remove(v);
                }
                live.extend(d.inst_values(i).filter(|&v| count(v)));
                if loops.is_in_loop(b, lp) {
                    peak = peak.max(live.len());
                    if peak > 24 || d.insts[i].opcode().is_call() {
                        return None;
                    }
                }
            }
            for v in d.block_params(b) {
                live.remove(v);
            }
            if live != entry[b] {
                entry[b] = live;
                changed = true;
            }
        }
        if !changed {
            // AArch64 saves nonvolatile GPRs in pairs. Estimate the
            // additional save/restore traffic for two loop-carried values.
            let pairs = |n: usize| n.saturating_sub(16).div_ceil(2);
            let memory_ops = 2 * (pairs(peak + 2) - pairs(peak));
            return Some(memory_ops != 0);
        }
    }
    None
}

pub(crate) fn run(
    f: &mut Function,
    cfg: &ControlFlowGraph,
    dom: &DominatorTree,
    loops: &LoopAnalysis,
) {
    if f.dfg.num_values() > 2048 {
        return;
    }
    for lp in loops.loops() {
        if transform(f, cfg, dom, loops, lp).is_some() {
            break;
        }
    }
}

fn transform(
    f: &mut Function,
    cfg: &ControlFlowGraph,
    dom: &DominatorTree,
    loops: &LoopAnalysis,
    lp: Loop,
) -> Option<()> {
    let h = loops.loop_header(lp);
    let d = &f.dfg;
    let op = |i: Inst| d.insts[i].opcode();
    let next = |i| f.layout.next_inst(i);
    let first = f.layout.first_inst(h)?;
    let sum = next(first)?;
    if op(first) != Opcode::Iadd
        || op(sum) != Opcode::Iadd
        || op(f.layout.last_inst(h)?) != Opcode::Brif
    {
        return None;
    }
    let &[index, base] = d.inst_args(first) else {
        return None;
    };
    let &[partial, len] = d.inst_args(sum) else {
        return None;
    };
    if partial != d.first_result(first) || d.value_type(index) != types::I32 {
        return None;
    }
    let ValueDef::Param(b, ix) = d.value_def(index) else {
        return None;
    };
    let ValueDef::Param(c, lx) = d.value_def(len) else {
        return None;
    };
    if b != h || c != h {
        return None;
    }
    let invariant = |v| match d.value_def(v) {
        ValueDef::Param(b, _) => b != h && dom.dominates(b, h, &f.layout),
        ValueDef::Result(i, _) => dom.dominates(i, h, &f.layout),
        _ => false,
    };
    if !invariant(base) {
        return None;
    }
    let step = cfg.succ_iter(h).find(|&s| {
        f.layout
            .first_inst(s)
            .is_some_and(|i| op(i) == Opcode::Band)
    })?;
    if !loops.is_in_loop(step, lp) || step == h || cfg.pred_iter(step).count() < 2 {
        return None;
    }
    let mask = f.layout.first_inst(step)?;
    let scale = next(mask)?;
    let shift = next(scale)?;
    let addr = next(shift)?;
    if op(scale) != Opcode::Iconst || op(shift) != Opcode::Ishl || op(addr) != Opcode::Iadd {
        return None;
    }
    let &[idx, m] = d.inst_args(mask) else {
        return None;
    };
    let &[table, off] = d.inst_args(addr) else {
        return None;
    };
    if idx != index
        || !invariant(m)
        || !invariant(table)
        || off != d.first_result(shift)
        || d.inst_args(shift) != [d.first_result(mask), d.first_result(scale)]
    {
        return None;
    }
    // Require both address chains to feed loads, with the second load
    // supplying the next iteration's index.
    let load = |i| {
        let ext = next(i)?;
        let add = next(ext)?;
        let read = next(add)?;
        (op(ext) == Opcode::Uextend
            && d.inst_args(ext) == [d.first_result(i)]
            && op(add) == Opcode::Iadd
            && d.inst_args(add).contains(&d.first_result(ext))
            && matches!(op(read), Opcode::Uload8 | Opcode::Uload16 | Opcode::Load)
            && d.inst_args(read) == [d.first_result(add)])
        .then_some(read)
    };
    let head_load = load(sum)?;
    let link = load(addr)?;
    let mut edges = Vec::new();
    let mut back = None;
    let mut entering = false;
    for dest in [h, step] {
        for p in cfg.pred_iter(dest) {
            if !matches!(op(p.inst), Opcode::Jump | Opcode::Brif) {
                return None;
            }
            let calls = d.insts[p.inst].branch_destination(&d.jump_tables, &d.exception_tables);
            let mut hits = calls.iter().filter(|c| c.block(&d.value_lists) == dest);
            let call = hits.next()?;
            if hits.next().is_some() {
                return None;
            }
            let arg = |n| match call.args(&d.value_lists).nth(n)? {
                BlockArg::Value(v) => Some(v),
                _ => None,
            };
            if dest == h {
                if loops.is_in_loop(p.block, lp) {
                    let ValueDef::Param(s, k) = d.value_def(arg(lx)?) else {
                        return None;
                    };
                    if s != step || arg(ix)? != d.first_result(link) || back.is_some() {
                        return None;
                    }
                    back = Some((p.inst, k));
                } else {
                    if entering
                        || op(p.inst) != Opcode::Jump
                        || !dom.dominates(p.block, h, &f.layout)
                    {
                        return None;
                    }
                    entering = true;
                    edges.push((p.inst, h, arg(lx)?));
                }
            }
        }
    }
    let (latch, k) = back?;
    if !entering {
        return None;
    }
    for p in cfg.pred_iter(step) {
        let call = d.insts[p.inst]
            .branch_destination(&d.jump_tables, &d.exception_tables)
            .iter()
            .find(|c| c.block(&d.value_lists) == step)?;
        let BlockArg::Value(v) = call.args(&d.value_lists).nth(k)? else {
            return None;
        };
        if v != len && op(p.inst) != Opcode::Jump {
            return None;
        }
        edges.push((p.inst, step, v));
    }
    let remat = address_cost(f, cfg, loops, lp)?;

    // Limit code growth to five extra sequences, each consisting of
    // two additions and a mask with a folded shift on AArch64.
    if remat && edges.len() > 7 {
        return None;
    }
    let offset = d.first_result(addr);
    let extend = next(addr)?;
    let crate::ir::InstructionData::UnaryImm { imm, .. } = d.insts[scale] else {
        return None;
    };
    // The original partial sum is redundant on the bypass edge.
    // Sink it only if the other successor dominates every remaining use.
    let sink = cfg.succ_iter(h).find(|&s| {
        s != step
            && s != h
            && cfg.pred_iter(s).count() == 1
            && loops.innermost_loop(s) == Some(lp)
            && f.layout.blocks().all(|b| {
                dom.dominates(s, b, &f.layout)
                    || f.layout
                        .block_insts(b)
                        .all(|i| i == sum || !d.inst_values(i).any(|v| v == partial))
            })
    });
    let after_load = next(head_load)?;
    let cached = f.dfg.append_block_param(h, types::I32);
    let updated = f.dfg.append_block_param(step, types::I32);
    let append = |f: &mut Function, i: Inst, b: Block, v: Value| {
        let d = &mut f.dfg;
        let calls = d.insts[i].branch_destination_mut(&mut d.jump_tables, &mut d.exception_tables);
        calls
            .iter_mut()
            .find(|c| c.block(&d.value_lists) == b)
            .unwrap()
            .append_argument(v, &mut d.value_lists);
    };
    // Recompute on side paths instead of keeping both offsets live
    // through the body. Only arithmetic is duplicated, never a load.
    // Reuse offsets on the short chain of guards before the main body.
    // Keeping them across longer chains can force additional saves.
    let mut guards = Vec::new();
    let mut block = h;
    for _ in 0..3 {
        if !cfg.succ_iter(block).any(|s| s == step) {
            break;
        }
        let branch = f.layout.last_inst(block).unwrap();
        if f.dfg.insts[branch].opcode() != Opcode::Brif {
            break;
        }
        guards.push(branch);
        let Some(s) = cfg.succ_iter(block).find(|&s| s != step) else {
            break;
        };
        if cfg.pred_iter(s).count() != 1 {
            break;
        }
        block = s;
    }
    let merged = remat.then(|| f.dfg.append_block_param(step, types::I32));
    for (i, b, v) in edges {
        let reuse = guards.contains(&i);
        let val = if v == len && (!remat || reuse) {
            cached
        } else {
            // Define the incoming base at the edge to limit its live range.
            FuncCursor::new(f).at_inst(i).ins().iadd(base, v)
        };
        append(f, i, b, val);
        if merged.is_some() && b == step {
            let value = if reuse {
                offset
            } else {
                let mut pos = FuncCursor::new(f).at_inst(i);
                let masked = pos.ins().band(index, m);
                let amount = pos.ins().iconst(types::I32, imm);
                let shift = pos.ins().ishl(masked, amount);
                pos.ins().iadd(table, shift)
            };
            append(f, i, b, value);
        }
    }
    if let Some(v) = merged {
        f.dfg.inst_args_mut(extend)[0] = v;
    }
    append(f, latch, h, updated);
    f.dfg.inst_args_mut(sum).copy_from_slice(&[index, cached]);
    if let Some(s) = sink {
        let before = f.layout.first_inst(s).unwrap();
        f.layout.remove_inst(first);
        f.layout.insert_inst(first, before);
    }
    // Start the masked index before the independent byte address.
    // Only the integer operations move across the guard.
    for i in [mask, scale, shift, addr] {
        f.layout.remove_inst(i);
        f.layout
            .insert_inst(i, if i == mask { sum } else { after_load });
    }
    Some(())
}
