//! arm32 addressing modes and immediate/operand helpers.

use crate::isa::arm32::inst::*;
use crate::machinst::{OperandVisitor, Reg};
use cranelift_assembler_arm32 as asm;

pub use crate::isa::arm32::lower::isle::generated_code::{
    ALUOp, AMode, AtomicSize, BarrierOp, BitOp, CmpOp, Cond, ExtOp, LoadKind, ShiftOp, StoreKind,
};

impl AtomicSize {
    /// The instruction-mnemonic suffix for this access width (`ldrex`,
    /// `ldrexb`, `ldrexh`, `ldrexd`).
    pub(crate) fn suffix(self) -> &'static str {
        match self {
            AtomicSize::Byte => "b",
            AtomicSize::Half => "h",
            AtomicSize::Word => "",
            AtomicSize::DWord => "d",
        }
    }

    /// True for a sub-word (byte or halfword) access.
    pub(crate) fn is_subword(self) -> bool {
        matches!(self, AtomicSize::Byte | AtomicSize::Half)
    }

    /// The sign/zero-extend op that widens a sub-word value of this size to a
    /// full 32-bit register.
    pub(crate) fn extend_op(self, signed: bool) -> ExtOp {
        match (self, signed) {
            (AtomicSize::Byte, false) => ExtOp::Uxtb,
            (AtomicSize::Byte, true) => ExtOp::Sxtb,
            (AtomicSize::Half, false) => ExtOp::Uxth,
            (AtomicSize::Half, true) => ExtOp::Sxth,
            _ => unreachable!("extend_op is only valid for sub-word sizes"),
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::sync::Size {
        match self {
            AtomicSize::Byte => asm::sync::Size::Byte,
            AtomicSize::Half => asm::sync::Size::Half,
            AtomicSize::Word => asm::sync::Size::Word,
            AtomicSize::DWord => asm::sync::Size::DWord,
        }
    }
}

/// A memory address resolved to a concrete base register and either an
/// immediate or register offset, ready for encoding.
pub(crate) enum ResolvedAMode {
    /// `[base, #offset]`
    Imm { base: Reg, offset: i32 },
    /// `[base, index]`
    Reg { base: Reg, index: Reg },
}

impl AMode {
    /// Collect the register operands referenced by this addressing mode.
    pub(crate) fn get_operands(&mut self, collector: &mut impl OperandVisitor) {
        // Only virtual registers are tracked; sp is implicit for the
        // stack-relative modes.
        fn use_if_virtual(collector: &mut impl OperandVisitor, reg: &mut Reg) {
            if reg.to_real_reg().is_none() {
                collector.reg_use(reg);
            }
        }
        match self {
            AMode::RegOffset { rn, .. } => use_if_virtual(collector, rn),
            AMode::RegReg { rn, rm } => {
                use_if_virtual(collector, rn);
                use_if_virtual(collector, rm);
            }
            AMode::SPOffset { .. } | AMode::SlotOffset { .. } | AMode::IncomingArg { .. } => {}
        }
    }

    /// Resolve this addressing mode against the current frame layout.
    pub(crate) fn resolve(&self, state: &EmitState) -> ResolvedAMode {
        match self {
            &AMode::RegOffset { rn, offset } => ResolvedAMode::Imm { base: rn, offset },
            &AMode::RegReg { rn, rm } => ResolvedAMode::Reg {
                base: rn,
                index: rm,
            },
            &AMode::SPOffset { offset } => ResolvedAMode::Imm {
                base: stack_reg(),
                offset: offset as i32,
            },
            &AMode::SlotOffset { offset } => {
                let fl = state.frame_layout();
                ResolvedAMode::Imm {
                    base: stack_reg(),
                    offset: (offset + i64::from(fl.outgoing_args_size)) as i32,
                }
            }
            &AMode::IncomingArg { offset } => {
                let fl = state.frame_layout();
                let sp_off = i64::from(fl.tail_args_size)
                    + i64::from(fl.setup_area_size)
                    + i64::from(fl.clobber_size)
                    + i64::from(fl.fixed_frame_storage_size)
                    + i64::from(fl.outgoing_args_size)
                    - offset;
                ResolvedAMode::Imm {
                    base: stack_reg(),
                    offset: sp_off as i32,
                }
            }
        }
    }

    /// Pretty-print this addressing mode.
    pub(crate) fn pretty_print(&self) -> String {
        match self {
            AMode::RegOffset { rn, offset } => {
                alloc::format!("[{}, #{}]", reg_name(*rn), offset)
            }
            AMode::RegReg { rn, rm } => {
                alloc::format!("[{}, {}]", reg_name(*rn), reg_name(*rm))
            }
            AMode::SPOffset { offset } => alloc::format!("[sp, #{offset}]"),
            AMode::SlotOffset { offset } => alloc::format!("[slot, #{offset}]"),
            AMode::IncomingArg { offset } => alloc::format!("[incoming_arg, #{offset}]"),
        }
    }
}

impl ALUOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            ALUOp::And => "and",
            ALUOp::Eor => "eor",
            ALUOp::Sub => "sub",
            ALUOp::Rsb => "rsb",
            ALUOp::Add => "add",
            ALUOp::Adc => "adc",
            ALUOp::Sbc => "sbc",
            ALUOp::Orr => "orr",
            ALUOp::Bic => "bic",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::dp::DpOp {
        match self {
            ALUOp::And => asm::dp::DpOp::And,
            ALUOp::Eor => asm::dp::DpOp::Eor,
            ALUOp::Sub => asm::dp::DpOp::Sub,
            ALUOp::Rsb => asm::dp::DpOp::Rsb,
            ALUOp::Add => asm::dp::DpOp::Add,
            ALUOp::Adc => asm::dp::DpOp::Adc,
            ALUOp::Sbc => asm::dp::DpOp::Sbc,
            ALUOp::Orr => asm::dp::DpOp::Orr,
            ALUOp::Bic => asm::dp::DpOp::Bic,
        }
    }
}

impl CmpOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            CmpOp::Tst => "tst",
            CmpOp::Teq => "teq",
            CmpOp::Cmp => "cmp",
            CmpOp::Cmn => "cmn",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::dp::DpOp {
        match self {
            CmpOp::Tst => asm::dp::DpOp::Tst,
            CmpOp::Teq => asm::dp::DpOp::Teq,
            CmpOp::Cmp => asm::dp::DpOp::Cmp,
            CmpOp::Cmn => asm::dp::DpOp::Cmn,
        }
    }
}

impl BitOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            BitOp::Clz => "clz",
            BitOp::Rev => "rev",
            BitOp::Rev16 => "rev16",
            BitOp::Rbit => "rbit",
            BitOp::Revsh => "revsh",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::bits::BitOp {
        match self {
            BitOp::Clz => asm::bits::BitOp::Clz,
            BitOp::Rev => asm::bits::BitOp::Rev,
            BitOp::Rev16 => asm::bits::BitOp::Rev16,
            BitOp::Rbit => asm::bits::BitOp::Rbit,
            BitOp::Revsh => asm::bits::BitOp::Revsh,
        }
    }
}

impl ExtOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            ExtOp::Sxtb => "sxtb",
            ExtOp::Sxth => "sxth",
            ExtOp::Uxtb => "uxtb",
            ExtOp::Uxth => "uxth",
            ExtOp::Sxtb16 => "sxtb16",
            ExtOp::Uxtb16 => "uxtb16",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::ext::ExtOp {
        match self {
            ExtOp::Sxtb => asm::ext::ExtOp::Sxtb,
            ExtOp::Sxth => asm::ext::ExtOp::Sxth,
            ExtOp::Uxtb => asm::ext::ExtOp::Uxtb,
            ExtOp::Uxth => asm::ext::ExtOp::Uxth,
            ExtOp::Sxtb16 => asm::ext::ExtOp::Sxtb16,
            ExtOp::Uxtb16 => asm::ext::ExtOp::Uxtb16,
        }
    }
}

impl BarrierOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            BarrierOp::Dmb => "dmb sy",
            BarrierOp::Dsb => "dsb sy",
            BarrierOp::Isb => "isb sy",
            BarrierOp::Clrex => "clrex",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::sync::BarrierOp {
        match self {
            BarrierOp::Dmb => asm::sync::BarrierOp::Dmb,
            BarrierOp::Dsb => asm::sync::BarrierOp::Dsb,
            BarrierOp::Isb => asm::sync::BarrierOp::Isb,
            BarrierOp::Clrex => asm::sync::BarrierOp::Clrex,
        }
    }
}

impl ShiftOp {
    pub(crate) fn name(self) -> &'static str {
        match self {
            ShiftOp::Lsl => "lsl",
            ShiftOp::Lsr => "lsr",
            ShiftOp::Asr => "asr",
            ShiftOp::Ror => "ror",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::dp::ShiftKind {
        match self {
            ShiftOp::Lsl => asm::dp::ShiftKind::Lsl,
            ShiftOp::Lsr => asm::dp::ShiftKind::Lsr,
            ShiftOp::Asr => asm::dp::ShiftKind::Asr,
            ShiftOp::Ror => asm::dp::ShiftKind::Ror,
        }
    }
}

impl Cond {
    /// The condition that is true exactly when `self` is false.
    pub(crate) fn invert(self) -> Cond {
        match self {
            Cond::Eq => Cond::Ne,
            Cond::Ne => Cond::Eq,
            Cond::Hs => Cond::Lo,
            Cond::Lo => Cond::Hs,
            Cond::Mi => Cond::Pl,
            Cond::Pl => Cond::Mi,
            Cond::Vs => Cond::Vc,
            Cond::Vc => Cond::Vs,
            Cond::Hi => Cond::Ls,
            Cond::Ls => Cond::Hi,
            Cond::Ge => Cond::Lt,
            Cond::Lt => Cond::Ge,
            Cond::Gt => Cond::Le,
            Cond::Le => Cond::Gt,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Cond::Eq => "eq",
            Cond::Ne => "ne",
            Cond::Hs => "hs",
            Cond::Lo => "lo",
            Cond::Mi => "mi",
            Cond::Pl => "pl",
            Cond::Vs => "vs",
            Cond::Vc => "vc",
            Cond::Hi => "hi",
            Cond::Ls => "ls",
            Cond::Ge => "ge",
            Cond::Lt => "lt",
            Cond::Gt => "gt",
            Cond::Le => "le",
        }
    }

    /// The equivalent operand type of the `cranelift-assembler-arm32` crate.
    pub(crate) fn to_asm(self) -> asm::Cond {
        match self {
            Cond::Eq => asm::Cond::Eq,
            Cond::Ne => asm::Cond::Ne,
            Cond::Hs => asm::Cond::Hs,
            Cond::Lo => asm::Cond::Lo,
            Cond::Mi => asm::Cond::Mi,
            Cond::Pl => asm::Cond::Pl,
            Cond::Vs => asm::Cond::Vs,
            Cond::Vc => asm::Cond::Vc,
            Cond::Hi => asm::Cond::Hi,
            Cond::Ls => asm::Cond::Ls,
            Cond::Ge => asm::Cond::Ge,
            Cond::Lt => asm::Cond::Lt,
            Cond::Gt => asm::Cond::Gt,
            Cond::Le => asm::Cond::Le,
        }
    }
}

impl LoadKind {
    pub(crate) fn mnemonic(self) -> &'static str {
        match self {
            LoadKind::Word => "ldr",
            LoadKind::UByte => "ldrb",
            LoadKind::SByte => "ldrsb",
            LoadKind::UHalf => "ldrh",
            LoadKind::SHalf => "ldrsh",
        }
    }
}

impl StoreKind {
    pub(crate) fn mnemonic(self) -> &'static str {
        match self {
            StoreKind::Word => "str",
            StoreKind::Byte => "strb",
            StoreKind::Half => "strh",
        }
    }
}
