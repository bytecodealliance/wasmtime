//! Canonicalize the results of floating-point arithmetic. We can defer a
//! canonicalization through arithmetic that propagates NaNs lane by lane:
//! either the input is not a NaN (and canonicalization is the identity), or
//! the result is itself a NaN and will be canonicalized in turn. This does
//! not apply to arbitrary float inputs, whose sign and payload may matter.

use crate::cursor::{Cursor, FuncCursor};
use crate::entity::{EntitySet, SecondaryMap};
use crate::ir::condcodes::FloatCC;
use crate::ir::immediates::{Ieee16, Ieee32, Ieee64, Ieee128};
use crate::ir::{Function, Inst, InstBuilder, Opcode, Value, types};
use crate::opts::MemFlagsData;
use crate::timing;

// Only allow operations that both propagate NaNs and have their own
// canonicalization. In particular, never defer through a sign operation.
fn propagates_nan(op: Opcode) -> bool {
    matches!(
        op,
        Opcode::Fadd | Opcode::Fsub | Opcode::Fmul | Opcode::Fdiv | Opcode::Sqrt | Opcode::Fma
    )
}

fn needs_canonicalization(op: Opcode) -> bool {
    propagates_nan(op)
        || matches!(
            op,
            Opcode::Ceil
                | Opcode::Floor
                | Opcode::Nearest
                | Opcode::Trunc
                | Opcode::Fdemote
                | Opcode::Fpromote
                | Opcode::FvpromoteLow
                | Opcode::Fvdemote
                | Opcode::Fmax
                | Opcode::Fmin
        )
}

/// Where to canonicalize an arithmetic result, given all its uses.
#[derive(Clone, Copy, Default)]
enum Placement {
    /// All uses propagate NaNs, or the value is dead.
    #[default]
    Deferred,
    /// Canonicalize operand zero at these uses, keeping arithmetic edges raw.
    Before(Inst, Option<Inst>),
    /// Canonicalize once at the definition, as in the unoptimized pass.
    AtDef,
}

fn placements(func: &Function) -> SecondaryMap<Value, Placement> {
    let dfg = &func.dfg;
    let insts = || {
        func.layout
            .blocks()
            .flat_map(|b| func.layout.block_insts(b))
    };

    // A loop-carried accumulator can stay raw if every use of the block
    // parameter propagates NaNs. Count forwarding to another block as an
    // observation here, so we never depend on reasoning around a cycle.
    let mut observed = EntitySet::new();
    for inst in insts() {
        if !propagates_nan(dfg.insts[inst].opcode()) {
            for arg in dfg.inst_values(inst) {
                observed.insert(dfg.resolve_aliases(arg));
            }
        }
    }

    let mut plan = SecondaryMap::new();
    for inst in insts() {
        let data = &dfg.insts[inst];
        match data.opcode() {
            op if propagates_nan(op) => (),
            Opcode::Jump | Opcode::Brif => {
                // The only non-block operand is the integer brif condition.
                for dest in data.branch_destination(&dfg.jump_tables, &dfg.exception_tables) {
                    let params = dfg.block_params(dest.block(&dfg.value_lists));
                    for (arg, param) in dest.args(&dfg.value_lists).zip(params) {
                        if observed.contains(*param) {
                            let v = arg.as_value().expect("ordinary branch argument");
                            plan[dfg.resolve_aliases(v)] = Placement::AtDef;
                        }
                    }
                }
            }
            Opcode::Store | Opcode::Bitcast => {
                // A watched store in replay can have both a bitcast and a
                // store. Bound duplication even if there are more observers.
                let v = dfg.resolve_aliases(dfg.inst_args(inst)[0]);
                plan[v] = match plan[v] {
                    Placement::Deferred => Placement::Before(inst, None),
                    Placement::Before(first, None) => Placement::Before(first, Some(inst)),
                    _ => Placement::AtDef,
                };
            }
            _ => {
                for arg in dfg.inst_values(inst) {
                    plan[dfg.resolve_aliases(arg)] = Placement::AtDef;
                }
            }
        }
    }
    plan
}

/// Perform the NaN canonicalization pass.
pub fn do_nan_canonicalization(func: &mut Function, has_vector_support: bool, prefer_eq: bool) {
    let _tt = timing::canonicalize_nans();
    // Skip use analysis unless two arithmetic results might overlap.
    // Missing an opportunity here just keeps the original placement.
    let mut insts = func
        .layout
        .blocks()
        .flat_map(|b| func.layout.block_insts(b));
    let is_arith = |inst| needs_canonicalization(func.dfg.insts[inst].opcode());
    let Some(first) = insts.find(|&inst| is_arith(inst)) else {
        return;
    };
    let mut pending = Some(func.dfg.first_result(first));
    let mut plan = None;
    let mut multiple = false;
    for inst in insts {
        if is_arith(inst) {
            multiple = true;
            if pending.is_some() {
                plan = Some(placements(func));
                break;
            }
            pending = Some(func.dfg.first_result(inst));
        } else if let Some(v) = pending {
            if func.dfg.inst_args(inst).contains(&v) {
                pending = None;
            }
        }
    }

    let mut pos = FuncCursor::new(func);
    pos.goto_inst(first);
    pos.prev_inst();
    loop {
        while let Some(inst) = pos.next_inst() {
            let dfg = &pos.func.dfg;
            if !needs_canonicalization(dfg.insts[inst].opcode()) {
                continue;
            }
            let val = dfg.first_result(inst);
            let ty = dfg.value_type(val);
            // Keep the existing scalar lowering for multiple independent
            // results. Changing the mask can increase register pressure there.
            let use_eq = prefer_eq && (ty.is_vector() || !multiple || plan.is_some());
            let placement = match ty {
                types::F32 | types::F64 | types::F32X4 | types::F64X2 => {
                    plan.as_ref().map_or(Placement::AtDef, |p| p[val])
                }
                _ => Placement::AtDef,
            };
            match placement {
                Placement::Deferred => (),
                Placement::Before(first, second) => {
                    for user in [Some(first), second].into_iter().flatten() {
                        pos.goto_inst(user);
                        let clean = canonicalize(&mut pos, val, None, has_vector_support, use_eq);
                        pos.func.dfg.inst_args_mut(user)[0] = clean;
                    }
                    pos.goto_inst(inst);
                }
                Placement::AtDef => {
                    let raw = pos.func.dfg.replace_result(val, ty);
                    pos.next_inst().expect("block missing terminator!");
                    canonicalize(&mut pos, raw, Some(val), has_vector_support, use_eq);
                    pos.prev_inst();
                }
            }
            if !multiple {
                return;
            }
        }
        if pos.next_block().is_none() {
            break;
        }
    }
}

/// Insert a canonical copy before the cursor, optionally reusing an SSA name.
fn canonicalize(
    pos: &mut FuncCursor,
    raw: Value,
    reuse: Option<Value>,
    has_vector_support: bool,
    use_eq: bool,
) -> Value {
    let ty = pos.func.dfg.value_type(raw);
    let nan = match ty {
        types::F16 => pos.ins().f16const(Ieee16::NAN),
        types::F32 | types::F32X4 => pos.ins().f32const(Ieee32::NAN),
        types::F64 | types::F64X2 => pos.ins().f64const(Ieee64::NAN),
        types::F128 => {
            let bits = pos.func.dfg.constants.insert(Ieee128::NAN.into());
            pos.ins().f128const(bits)
        }
        _ => panic!("Could not canonicalize NaN: Unexpected result type found."),
    };
    let (vector_ty, nan, raw) = match ty {
        types::F32X4 | types::F64X2 => (ty, pos.ins().splat(ty, nan), raw),
        types::F32 | types::F64 if has_vector_support => {
            let vector_ty = if ty == types::F32 {
                types::F32X4
            } else {
                types::F64X2
            };
            let nan = pos.ins().scalar_to_vector(vector_ty, nan);
            let raw = pos.ins().scalar_to_vector(vector_ty, raw);
            (vector_ty, nan, raw)
        }
        _ => {
            let is_nan = pos.ins().fcmp(FloatCC::Unordered, raw, raw);
            return pos.ins().with_results([reuse]).select(is_nan, nan, raw);
        }
    };

    // AArch64 has a vector equality instruction but no vector unordered
    // compare. Invert the mask by swapping the operands of bitselect.
    let (cc, yes, no) = if use_eq {
        (FloatCC::Equal, raw, nan)
    } else {
        (FloatCC::Unordered, nan, raw)
    };
    let cmp = pos.ins().fcmp(cc, raw, raw);
    let mask = pos.ins().bitcast(vector_ty, MemFlagsData::new(), cmp);
    if ty.is_vector() {
        pos.ins().with_results([reuse]).bitselect(mask, yes, no)
    } else {
        let result = pos.ins().bitselect(mask, yes, no);
        pos.ins().with_results([reuse]).extractlane(result, 0)
    }
}
