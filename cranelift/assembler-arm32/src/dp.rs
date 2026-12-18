//! Data-processing instructions (Arm ARM section A8.8, "Data-processing").

use crate::{
    COND_AL, Gpr, Mode, Thumb, encode_modified_imm, encode_thumb_modified_imm, impl_encode,
    t32_uncond, wide,
};

/// The 4-bit data-processing opcode.
///
/// - `And`/`Eor`/`Orr`/`Bic` (and-not): bitwise operations.
/// - `Add`/`Adc` (with carry): add.
/// - `Sub`/`Sbc` (with carry): subtract `op2` from `rn`.
/// - `Rsb`/`Rsc` (reverse, with carry): subtract `rn` from `op2`.
/// - `Mov`: copies `op2`.
/// - `Mvn`: copies the bitwise complement of `op2`.
/// - `Tst` (and), `Teq` (xor), `Cmp` (subtract) and `Cmn` (add): only set the
///   flags and discard the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum DpOp {
    And,
    Eor,
    Sub,
    Rsb,
    Add,
    Adc,
    Sbc,
    Rsc,
    Tst,
    Teq,
    Cmp,
    Cmn,
    Orr,
    Mov,
    Bic,
    Mvn,
}

impl DpOp {
    /// The opcode field (bits 24:21).
    pub fn opcode(self) -> u32 {
        match self {
            DpOp::And => 0b0000,
            DpOp::Eor => 0b0001,
            DpOp::Sub => 0b0010,
            DpOp::Rsb => 0b0011,
            DpOp::Add => 0b0100,
            DpOp::Adc => 0b0101,
            DpOp::Sbc => 0b0110,
            DpOp::Rsc => 0b0111,
            DpOp::Tst => 0b1000,
            DpOp::Teq => 0b1001,
            DpOp::Cmp => 0b1010,
            DpOp::Cmn => 0b1011,
            DpOp::Orr => 0b1100,
            DpOp::Mov => 0b1101,
            DpOp::Bic => 0b1110,
            DpOp::Mvn => 0b1111,
        }
    }
}

impl DpOp {
    /// The T32 opcode field (bits 24:21) of the data-processing
    /// (modified immediate / shifted register) encodings,
    /// together with whether the instruction is a compare-like one
    /// (`rd = 1111`, `S = 1`) and whether it is a move (`rn = 1111`).
    ///
    /// - `MOV`: `ORR` with `rn = pc`.
    /// - `MVN`: `ORN` with `rn = pc`.
    /// - `TST`/`TEQ`/`CMN`/`CMP`: `AND`/`EOR`/`ADD`/`SUB` with `rd = pc` and
    ///   `S = 1`.
    fn t32(self) -> (u32, bool, bool) {
        match self {
            DpOp::And => (0b0000, false, false),
            DpOp::Tst => (0b0000, true, false),
            DpOp::Bic => (0b0001, false, false),
            DpOp::Orr => (0b0010, false, false),
            DpOp::Mov => (0b0010, false, true),
            DpOp::Mvn => (0b0011, false, true),
            DpOp::Eor => (0b0100, false, false),
            DpOp::Teq => (0b0100, true, false),
            DpOp::Add => (0b1000, false, false),
            DpOp::Cmn => (0b1000, true, false),
            DpOp::Adc => (0b1010, false, false),
            DpOp::Sbc => (0b1011, false, false),
            DpOp::Sub => (0b1101, false, false),
            DpOp::Cmp => (0b1101, true, false),
            DpOp::Rsb => (0b1110, false, false),
            DpOp::Rsc => panic!("no T32 encoding of RSC"),
        }
    }
}

/// The type of an immediate or register shift.
///
/// Logical shift left/right, arithmetic shift right (sign-filling),
/// rotate right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm shift mnemonics")]
pub enum ShiftKind {
    Lsl,
    Lsr,
    Asr,
    Ror,
}

impl ShiftKind {
    /// The 2-bit `type` field (bits 6:5).
    pub fn bits(self) -> u32 {
        match self {
            ShiftKind::Lsl => 0b00,
            ShiftKind::Lsr => 0b01,
            ShiftKind::Asr => 0b10,
            ShiftKind::Ror => 0b11,
        }
    }
}

/// A constant shift applied to a register operand (`imm5` and `type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    /// The shift type.
    pub kind: ShiftKind,
    /// The 5-bit shift amount field
    /// (an amount of 0 with `Lsr`/`Asr` means 32; with `Ror` it means `rrx`).
    pub amount: u8,
}

impl Shift {
    /// No shift (`lsl #0`).
    pub const NONE: Shift = Shift {
        kind: ShiftKind::Lsl,
        amount: 0,
    };
    /// Rotate right with extend (`ror #0`).
    pub const RRX: Shift = Shift {
        kind: ShiftKind::Ror,
        amount: 0,
    };
}

/// `<op>{s} rd, rn, #imm` -- data processing (immediate).
/// A32 encoding A1, T32 modified-immediate encodings
/// (T1: AND/BIC/ORR/MVN/EOR/TEQ/TST/CMN/ADC/SBC, T2: MOV/CMP/RSB, T3: ADD/SUB);
/// T32 `ADD`/`SUB` without `S` fall back to the 12-bit plain immediate encoding
/// T4 (`ADDW`/`SUBW`) when `imm` is not a modified immediate but is below 4096.
///
/// `imm` is the constant *value*; it must be encodable in the mode used
/// (see [`encodable`](crate::encodable) and [`DpImm::can_encode`]).
/// Unused register operands (`rn` of `mov`/`mvn`, `rd` of `cmp`/`tst`/...)
/// must be `r0`.
///
/// Computes `rd = rn <op> imm` (`rd = imm` for `mov`, `rd = !imm` for `mvn`;
/// `cmp`/`cmn`/`tst`/`teq` only set flags).
/// With `s` the N, Z, C and V flags are updated (for logical operations C comes
/// from the immediate's rotation and V is kept).
#[derive(Clone, Copy, Debug)]
pub struct DpImm {
    /// The operation (`Rsc` has no T32 encoding).
    pub op: DpOp,
    /// Set the condition flags.
    pub s: bool,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand register.
    pub rn: Gpr,
    /// The constant value.
    pub imm: u32,
}

impl DpImm {
    /// Whether `imm` can be encoded in `mode` for this operation.
    pub fn can_encode(&self, mode: Mode) -> bool {
        match mode {
            Mode::A32 => encode_modified_imm(self.imm).is_some(),
            Mode::T32 => encode_thumb_modified_imm(self.imm).is_some() || self.plain12().is_some(),
        }
    }

    /// The 12-bit plain immediate usable by T4 (`addw`/`subw`).
    fn plain12(&self) -> Option<u32> {
        (matches!(self.op, DpOp::Add | DpOp::Sub) && !self.s && self.imm < 0x1000)
            .then_some(self.imm)
    }

    /// encoding A1.
    fn a1(&self) -> u32 {
        let imm12 = encode_modified_imm(self.imm)
            .unwrap_or_else(|| panic!("{:#x} is not an A32 modified immediate", self.imm));
        COND_AL
            | (1 << 25)
            | (self.op.opcode() << 21)
            | (u32::from(self.s) << 20)
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | imm12
    }

    /// ARMv7-M / ARMv7-A modified-immediate encoding
    /// (T1, T2 or T3 depending on the operation, see above),
    /// or T4 (`ADDW`/`SUBW`, plain 12-bit immediate).
    fn t1(&self) -> Thumb {
        let split = |imm12: u32| ((imm12 >> 11) & 1, (imm12 >> 8) & 7, imm12 & 0xff);
        if let Some(imm12) = encode_thumb_modified_imm(self.imm) {
            let (opc, cmp, mov) = self.op.t32();
            let (i, imm3, imm8) = split(imm12);
            let s = u32::from(self.s || cmp);
            let rn = if mov { 15 } else { self.rn.bits() };
            let rd = if cmp { 15 } else { self.rd.bits() };
            wide(
                0xf000 | (i << 10) | (opc << 5) | (s << 4) | rn,
                (imm3 << 12) | (rd << 8) | imm8,
            )
        } else if let Some(imm) = self.plain12() {
            // ADDW: 11110 i 1 00000 Rn / SUBW: 11110 i 1 01010 Rn.
            let base = if self.op == DpOp::Add { 0xf200 } else { 0xf2a0 };
            let (i, imm3, imm8) = split(imm);
            wide(
                base | (i << 10) | self.rn.bits(),
                (imm3 << 12) | (self.rd.bits() << 8) | imm8,
            )
        } else {
            panic!("{:#x} is not a T32 modified immediate", self.imm)
        }
    }
}
impl_encode!(DpImm, a1, t1);

/// `<op>{s} rd, rn, rm{, <shift> #imm}` -- data processing (register), encoding
/// A1 (T32: the shifted-register encodings T1 to T3, or the 16-bit MOV
/// (register) T1) of ADD/SUB/AND/.../MOV/MVN/CMP (register) and the
/// immediate-shift forms `lsl`/`lsr`/`asr`/`ror`/`rrx` (which are `mov` with a
/// shift).
///
/// Computes `rd = rn <op> shift(rm)`:
/// `rm` is shifted by the constant `shift` before the operation
/// (`mov` with a shift is the `lsl`/`lsr`/`asr`/`ror`/`rrx` instruction).
/// With `s` the flags are updated; `cmp`/`cmn`/`tst`/`teq` only set flags.
#[derive(Clone, Copy, Debug)]
pub struct DpReg {
    /// The operation.
    pub op: DpOp,
    /// Set the condition flags.
    pub s: bool,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand register.
    pub rn: Gpr,
    /// The (shifted) second operand register.
    pub rm: Gpr,
    /// The constant shift applied to `rm`.
    pub shift: Shift,
}

impl DpReg {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL
            | (self.op.opcode() << 21)
            | (u32::from(self.s) << 20)
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | ((u32::from(self.shift.amount) & 0x1f) << 7)
            | (self.shift.kind.bits() << 5)
            | self.rm.bits()
    }
}
impl DpReg {
    /// Whether this is a plain `mov rd, rm` (no flags, no shift).
    fn is_plain_mov(&self) -> bool {
        self.op == DpOp::Mov && !self.s && self.shift == Shift::NONE
    }

    /// ARMv7-M / ARMv7-A shifted-register encoding
    /// (32-bit; T1, T2 or T3 depending on the operation);
    /// a plain `mov rd, rm` uses the 16-bit MOV (register) encoding T1 instead,
    /// as the wide form is unpredictable with `sp` operands.
    fn t2(&self) -> Thumb {
        if self.is_plain_mov() {
            let (rd, rm) = (self.rd.bits(), self.rm.bits());
            return Thumb::Narrow(
                0x4600 | ((rd >> 3) << 7) as u16 | (rm << 3) as u16 | (rd & 7) as u16,
            );
        }
        let (opc, cmp, mov) = self.op.t32();
        let s = u32::from(self.s || cmp);
        let rn = if mov { 15 } else { self.rn.bits() };
        let rd = if cmp { 15 } else { self.rd.bits() };
        let amount = u32::from(self.shift.amount) & 0x1f;
        wide(
            0xea00 | (opc << 5) | (s << 4) | rn,
            ((amount >> 2) << 12)
                | (rd << 8)
                | ((amount & 3) << 6)
                | (self.shift.kind.bits() << 4)
                | self.rm.bits(),
        )
    }
}
impl_encode!(DpReg, a1, t2);

/// `<op>{s} rd, rn, rm, <shift> rs` -- data processing (register-shifted
/// register), encoding A1; T32 has only encoding T2 of LSL/LSR/ASR/ROR
/// (register), i.e. `mov` with a register shift.
///
/// As [`DpReg`], but `rm` is shifted by the amount in the low byte of `rs`
/// (a register-controlled shift).
#[derive(Clone, Copy, Debug)]
pub struct DpRegShiftedReg {
    /// The operation.
    pub op: DpOp,
    /// Set the condition flags.
    pub s: bool,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand register.
    pub rn: Gpr,
    /// The shifted register.
    pub rm: Gpr,
    /// The shift type.
    pub kind: ShiftKind,
    /// The register holding the shift amount.
    pub rs: Gpr,
}

impl DpRegShiftedReg {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL
            | (self.op.opcode() << 21)
            | (u32::from(self.s) << 20)
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | (self.rs.bits() << 8)
            | (self.kind.bits() << 5)
            | (1 << 4)
            | self.rm.bits()
    }
}
impl DpRegShiftedReg {
    /// ARMv7-M / ARMv7-A encoding T2 of `LSL`/`LSR`/`ASR`/`ROR (register)`
    /// (`mov` with a register shift).
    /// T32 has no other register-shifted register data-processing form:
    /// any other operation panics.
    fn t2(&self) -> Thumb {
        assert!(
            self.op == DpOp::Mov,
            "no T32 encoding of DpRegShiftedReg with {:?} (only register shifts, i.e. Mov)",
            self.op
        );
        wide(
            0xfa00 | (self.kind.bits() << 5) | (u32::from(self.s) << 4) | self.rm.bits(),
            0xf000 | (self.rd.bits() << 8) | self.rs.bits(),
        )
    }
}
impl_encode!(DpRegShiftedReg, a1, t2);

/// `mov<cond> rd, rm` -- a conditional register move (MOV (register), encodings
/// A1 and T1).
#[derive(Clone, Copy, Debug)]
pub struct MovRegCond {
    /// The condition under which the move happens.
    pub cond: crate::Cond,
    /// The destination register.
    pub rd: Gpr,
    /// The source register.
    pub rm: Gpr,
}

impl MovRegCond {
    /// encoding A1.
    fn a1(&self) -> u32 {
        self.cond.a32() | 0x01a0_0000 | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl MovRegCond {
    /// ARMv6K+ / ARMv7-M encoding T1 (16-bit `mov rd, rm`, no flags).
    /// The condition must be `Al` in T32: use an `IT` block.
    fn t1(&self) -> Thumb {
        t32_uncond(self.cond, "MovRegCond");
        let (rd, rm) = (self.rd.bits(), self.rm.bits());
        Thumb::Narrow(0x4600 | ((rd >> 3) << 7) as u16 | (rm << 3) as u16 | (rd & 7) as u16)
    }
}
impl_encode!(MovRegCond, a1, t1);

/// `mov<cond> rd, #imm` -- a conditional immediate move (MOV (immediate),
/// encodings A1 and T2).
/// `imm` must be a modified immediate (A32 or Thumb, respectively).
#[derive(Clone, Copy, Debug)]
pub struct MovImmCond {
    /// The condition under which the move happens.
    pub cond: crate::Cond,
    /// The destination register.
    pub rd: Gpr,
    /// The constant.
    pub imm: u32,
}

impl MovImmCond {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let imm12 = encode_modified_imm(self.imm)
            .unwrap_or_else(|| panic!("{:#x} is not an A32 modified immediate", self.imm));
        self.cond.a32() | 0x03a0_0000 | (self.rd.bits() << 12) | imm12
    }

    /// ARMv6T2+ / ARMv7-M encoding T2 (32-bit, modified immediate, no flags).
    /// The condition must be `Al` in T32: use an `IT` block.
    fn t2(&self) -> Thumb {
        t32_uncond(self.cond, "MovImmCond");
        DpImm {
            op: DpOp::Mov,
            s: false,
            rd: self.rd,
            rn: Gpr(0),
            imm: self.imm,
        }
        .t1()
    }
}
impl_encode!(MovImmCond, a1, t2);

/// `nop` (NOP, encodings A1 and T2, ARMv6K and later).
#[derive(Clone, Copy, Debug)]
pub struct Nop;

impl Nop {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x0320_f000
    }
}
impl Nop {
    /// ARMv6T2+ / ARMv7-M encoding T2 (`nop.w`, 32-bit).
    fn t2(&self) -> Thumb {
        wide(0xf3af, 0x8000)
    }
}
impl_encode!(Nop, a1, t2);

/// `add rd, rd, pc` -- ADD (register) with the program counter as the second
/// operand.
/// In A32 this is encoding A1 (`pc` reads as this instruction's address + 8);
/// in T32 it is the 16-bit encoding T2 (`pc` reads as the address + 4),
/// as the 32-bit form is unpredictable with `pc` operands.
#[derive(Clone, Copy, Debug)]
pub struct AddPc {
    /// The destination (and first operand) register; not `pc`.
    pub rd: Gpr,
}

impl AddPc {
    /// encoding A1.
    fn a1(&self) -> u32 {
        DpReg {
            op: DpOp::Add,
            s: false,
            rd: self.rd,
            rn: self.rd,
            rm: Gpr::PC,
            shift: Shift::NONE,
        }
        .a1()
    }
}
impl AddPc {
    /// ARMv6T2+ / ARMv7-M encoding T2 (16-bit).
    fn t2(&self) -> Thumb {
        let rd = self.rd.bits();
        Thumb::Narrow(0x4400 | ((rd >> 3) << 7) as u16 | (15 << 3) | (rd & 7) as u16)
    }
}
impl_encode!(AddPc, a1, t2);

/// `udf #imm16` -- permanently undefined (UDF, encoding A1; T32 encoding T1 for
/// `imm16 < 256`, else T2).
#[derive(Clone, Copy, Debug)]
pub struct Udf {
    /// The 16-bit immediate.
    pub imm16: u16,
}

impl Udf {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let imm = u32::from(self.imm16);
        0xe7f0_00f0 | ((imm >> 4) << 8) | (imm & 0xf)
    }
}
impl Udf {
    /// Encoding T1 (16-bit `udf #imm8`, `0xDExx`) when `imm16 < 256`,
    /// else encoding T2 (32-bit, `imm4:imm12`).
    fn t1(&self) -> Thumb {
        let imm = u32::from(self.imm16);
        if imm < 0x100 {
            Thumb::Narrow(0xde00 | imm as u16)
        } else {
            wide(0xf7f0 | (imm >> 12), 0xa000 | (imm & 0xfff))
        }
    }
}
impl_encode!(Udf, a1, t1);
