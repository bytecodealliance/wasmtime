//! Saturating arithmetic.

use crate::dp::{Shift, ShiftKind};
use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// Saturating add/subtract flavours (`op rd, rm, rn`).
///
/// - `Qadd`/`Qsub`: add/subtract with signed saturation.
/// - `Qdadd`/`Qdsub`: first double the second operand `rn` (with saturation).
///
/// The Q flag is set if saturation occurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum QOp {
    Qadd,
    Qsub,
    Qdadd,
    Qdsub,
}

/// `qadd`/`qsub`/`qdadd`/`qdsub rd, rm, rn` -- QADD, QSUB, QDADD, QDSUB,
/// encodings A1 and T1.
///
/// Computes `rd`, saturating to the signed 32-bit range:
///
/// - `qadd`: `rm + rn`.
/// - `qsub`: `rm - rn`.
/// - `qdadd`: `rm + sat(2 * rn)`.
/// - `qdsub`: `rm - sat(2 * rn)`.
///
/// Sets the Q flag if saturated.
#[derive(Clone, Copy, Debug)]
pub struct Qarith {
    /// The operation.
    pub op: QOp,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand (`rm` in the manual's syntax).
    pub rm: Gpr,
    /// The second operand.
    pub rn: Gpr,
}

impl Qarith {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            QOp::Qadd => 0x0100_0050,
            QOp::Qsub => 0x0120_0050,
            QOp::Qdadd => 0x0140_0050,
            QOp::Qdsub => 0x0160_0050,
        };
        COND_AL | template | (self.rn.bits() << 16) | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl Qarith {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let op2 = match self.op {
            QOp::Qadd => 0x80,
            QOp::Qdadd => 0x90,
            QOp::Qsub => 0xa0,
            QOp::Qdsub => 0xb0,
        };
        wide(
            0xfa80 | self.rn.bits(),
            0xf000 | (self.rd.bits() << 8) | op2 | self.rm.bits(),
        )
    }
}
impl_encode!(Qarith, a1, t1);

/// Saturate flavours.
///
/// - `Ssat`/`Usat`: saturate a 32-bit value to a signed/unsigned range.
/// - `Ssat16`/`Usat16`: do so for each of the two halfwords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum SatOp {
    Ssat,
    Usat,
    Ssat16,
    Usat16,
}

/// `ssat`/`usat rd, #sat_bits, rm{, <shift>}` / `ssat16`/`usat16 rd,
/// #sat_bits, rm` -- SSAT, USAT, SSAT16, USAT16, encodings A1 and T1.
///
/// Saturates `rm` to a signed (`ssat`, 1..=32 bits) or unsigned
/// (`usat`, 0..=31 bits) value of `sat_bits` bits and writes it to `rd`;
/// the `16` forms saturate each halfword independently (1..=16 or 0..=15 bits).
/// Sets the Q flag if saturation occurred.
///
/// `ssat`/`usat` first shift `rm` by `shift`: `lsl` by 0 to 31
/// or `asr` by 1 to 31 (`asr #32`, an amount of 0, exists only in A32).
/// The `16` forms have no shift: it must be [`Shift::NONE`].
#[derive(Clone, Copy, Debug)]
pub struct Sat {
    /// The operation.
    pub op: SatOp,
    /// The destination register.
    pub rd: Gpr,
    /// The saturation bit position as written in assembly syntax.
    pub sat_bits: u8,
    /// The source register.
    pub rm: Gpr,
    /// The shift of `rm` (`lsl` or `asr`) for `ssat`/`usat`.
    pub shift: Shift,
}

impl Sat {
    /// The `sh` bit and the 5-bit shift amount.
    fn shift_fields(&self) -> (u32, u32) {
        let sixteen = matches!(self.op, SatOp::Ssat16 | SatOp::Usat16);
        debug_assert!(!sixteen || self.shift == Shift::NONE);
        debug_assert!(self.shift.amount < 32);
        let sh = match self.shift.kind {
            ShiftKind::Lsl => 0,
            ShiftKind::Asr => 1,
            kind => panic!("ssat/usat cannot shift by {kind:?}"),
        };
        (sh, u32::from(self.shift.amount))
    }
}

impl Sat {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (template, signed) = match self.op {
            SatOp::Ssat => (0x06a0_0010, true),
            SatOp::Usat => (0x06e0_0010, false),
            SatOp::Ssat16 => (0x06a0_0f30, true),
            SatOp::Usat16 => (0x06e0_0f30, false),
        };
        // Signed operations encode `sat_bits - 1`; unsigned encode `sat_bits`.
        let sat = u32::from(self.sat_bits);
        let field = if signed { sat - 1 } else { sat };
        let (sh, imm5) = self.shift_fields();
        COND_AL
            | template
            | (field << 16)
            | (self.rd.bits() << 12)
            | (imm5 << 7)
            | (sh << 6)
            | self.rm.bits()
    }
}
impl Sat {
    /// encoding T1 (SSAT, USAT) / T1 (SSAT16, USAT16);
    /// the source register is in the first halfword.
    fn t1(&self) -> Thumb {
        let (hw1, signed, sixteen) = match self.op {
            SatOp::Ssat => (0xf300, true, false),
            SatOp::Usat => (0xf380, false, false),
            SatOp::Ssat16 => (0xf320, true, true),
            SatOp::Usat16 => (0xf3a0, false, true),
        };
        let sat = u32::from(self.sat_bits);
        let field = if signed { sat - 1 } else { sat };
        debug_assert!(!sixteen || field < 16);
        let (sh, imm5) = self.shift_fields();
        // With `sh` set, an amount of 0 is the encoding of the `16` forms.
        debug_assert!(sixteen || sh == 0 || imm5 != 0);
        wide(
            hw1 | (sh << 5) | self.rm.bits(),
            ((imm5 >> 2) << 12) | (self.rd.bits() << 8) | ((imm5 & 3) << 6) | field,
        )
    }
}
impl_encode!(Sat, a1, t1);
