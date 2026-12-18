//! Sign/zero extension, optionally with an add.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// Extend flavours (`op rd, rm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum ExtOp {
    Sxtb,
    Sxth,
    Uxtb,
    Uxth,
    Sxtb16,
    Uxtb16,
}

/// `sxtb`/`sxth`/`uxtb`/`uxth`/`sxtb16`/`uxtb16 rd, rm` (rotation 0) -- SXTB,
/// SXTH, UXTB, UXTH, SXTB16, UXTB16, encodings A1 and T2 (SXTB, SXTH, UXTB,
/// UXTH) / T1 (SXTB16, UXTB16).
///
/// Extends part of `rm` to 32 bits: `sxtb`/`uxtb` sign-/zero-extend the low
/// byte, `sxth`/`uxth` the low halfword; `sxtb16`/`uxtb16` extend bytes 0 and 2
/// to the two halfwords of the result.
#[derive(Clone, Copy, Debug)]
pub struct Extend {
    /// The operation.
    pub op: ExtOp,
    /// The destination register.
    pub rd: Gpr,
    /// The source register.
    pub rm: Gpr,
}

impl Extend {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            ExtOp::Sxtb => 0x06af_0070,
            ExtOp::Sxth => 0x06bf_0070,
            ExtOp::Uxtb => 0x06ef_0070,
            ExtOp::Uxth => 0x06ff_0070,
            ExtOp::Sxtb16 => 0x068f_0070,
            ExtOp::Uxtb16 => 0x06cf_0070,
        };
        COND_AL | template | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl Extend {
    /// encoding T2 (SXTB, SXTH, UXTB, UXTH) / T1 (SXTB16, UXTB16), rotation 0.
    fn t2(&self) -> Thumb {
        let hw1 = match self.op {
            ExtOp::Sxtb => 0xfa4f,
            ExtOp::Sxth => 0xfa0f,
            ExtOp::Uxtb => 0xfa5f,
            ExtOp::Uxth => 0xfa1f,
            ExtOp::Sxtb16 => 0xfa2f,
            ExtOp::Uxtb16 => 0xfa3f,
        };
        wide(hw1, 0xf080 | (self.rd.bits() << 8) | self.rm.bits())
    }
}
impl_encode!(Extend, a1, t2);

/// Extend-and-add flavours (`op rd, rn, rm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum ExtAddOp {
    Sxtab,
    Sxtah,
    Sxtab16,
    Uxtab,
    Uxtah,
    Uxtab16,
}

/// `sxtab`/`sxtah`/`sxtab16`/`uxtab`/`uxtah`/`uxtab16 rd, rn, rm` (rotation 0)
/// -- SXTAB, SXTAH, ..., UXTAB16, encodings A1 and T1.
///
/// As [`Extend`], but adds the extended value to `rn`: `sxtab`/`uxtab` add the
/// extended low byte, `sxtah`/`uxtah` the extended low halfword;
/// `sxtab16`/`uxtab16` add the extended bytes 0 and 2 of `rm` to the two
/// halfwords of `rn` (no carry between halves).
#[derive(Clone, Copy, Debug)]
pub struct ExtendAdd {
    /// The operation.
    pub op: ExtAddOp,
    /// The destination register.
    pub rd: Gpr,
    /// The addend.
    pub rn: Gpr,
    /// The value to extend.
    pub rm: Gpr,
}

impl ExtendAdd {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            ExtAddOp::Sxtab => 0x06a0_0070,
            ExtAddOp::Sxtah => 0x06b0_0070,
            ExtAddOp::Sxtab16 => 0x0680_0070,
            ExtAddOp::Uxtab => 0x06e0_0070,
            ExtAddOp::Uxtah => 0x06f0_0070,
            ExtAddOp::Uxtab16 => 0x06c0_0070,
        };
        COND_AL | template | (self.rn.bits() << 16) | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl ExtendAdd {
    /// encoding T1 (rotation 0).
    fn t1(&self) -> Thumb {
        let hw1 = match self.op {
            ExtAddOp::Sxtab => 0xfa40,
            ExtAddOp::Sxtah => 0xfa00,
            ExtAddOp::Sxtab16 => 0xfa20,
            ExtAddOp::Uxtab => 0xfa50,
            ExtAddOp::Uxtah => 0xfa10,
            ExtAddOp::Uxtab16 => 0xfa30,
        };
        wide(
            hw1 | self.rn.bits(),
            0xf080 | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(ExtendAdd, a1, t1);
