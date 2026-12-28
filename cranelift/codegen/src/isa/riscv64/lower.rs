//! Lowering rules for Riscv64.
use crate::ir::types::{F16, F32, F128, I64, I128};
use crate::ir::{DataFlowGraph, Inst as IRInst, Opcode};
use crate::isa::riscv64::Riscv64Backend;
use crate::isa::riscv64::inst::*;
use crate::machinst::*;
pub mod isle;

impl Riscv64Backend {
    /// Check all operand and result types, as lowering rules may check only one.
    fn zve_supports_inst(&self, dfg: &DataFlowGraph, inst: IRInst) -> bool {
        let opcode = dfg.insts[inst].opcode();
        let mut types = dfg
            .inst_args(inst)
            .iter()
            .chain(dfg.inst_results(inst))
            .map(|&value| dfg.value_type(value));
        let is_vector_bitcast = opcode == Opcode::Bitcast && types.clone().any(|ty| ty.is_vector());
        // These only use a vector's bit representation, see `ty_supported_vec_repr`.
        let is_repr_only = opcode.is_call()
            || opcode.is_return()
            || matches!(
                opcode,
                Opcode::Vconst
                    | Opcode::Load
                    | Opcode::Store
                    | Opcode::Bitcast
                    | Opcode::Select
                    | Opcode::Band
                    | Opcode::Bor
                    | Opcode::Bxor
                    | Opcode::Bnot
            );
        types.all(|ty| {
            if ty.is_vector() {
                let ty = if is_repr_only { ty.as_int() } else { ty };
                self.isa_flags.supports_vector_type(ty)
            } else if is_vector_bitcast {
                // 128-bit types are moved as two `i64`s, and `f16` may need an `f32`.
                self.isa_flags.supports_vector_element_type(match ty {
                    I128 | F128 => I64,
                    F16 => F32,
                    _ => ty,
                })
            } else {
                true
            }
        })
    }
}

//=============================================================================
// Lowering-backend trait implementation.

impl LowerBackend for Riscv64Backend {
    type MInst = Inst;

    fn lower(&self, ctx: &mut Lower<Inst>, ir_inst: IRInst) -> Option<InstOutput> {
        if !self.isa_flags.has_v() && !self.zve_supports_inst(&ctx.f.dfg, ir_inst) {
            return None;
        }
        isle::lower(ctx, self, ir_inst)
    }

    fn lower_branch(
        &self,
        ctx: &mut Lower<Inst>,
        ir_inst: IRInst,
        targets: &[MachLabel],
    ) -> Option<()> {
        isle::lower_branch(ctx, self, ir_inst, targets)
    }

    fn maybe_pinned_reg(&self) -> Option<Reg> {
        // pinned register is a register that you want put anything in it.
        // right now riscv64 not support this feature.
        None
    }
}
