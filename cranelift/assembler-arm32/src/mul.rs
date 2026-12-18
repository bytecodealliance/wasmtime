//! Multiplies.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// `mul rd, rn, rm` -- MUL, encodings A1 and T2.
///
/// `rd = (rn * rm)[31:0]`; no flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Mul {
    /// The destination register.
    pub rd: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
}

impl Mul {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | (self.rd.bits() << 16) | (self.rm.bits() << 8) | 0x90 | self.rn.bits()
    }
}
impl Mul {
    /// encoding T2.
    fn t2(&self) -> Thumb {
        wide(
            0xfb00 | self.rn.bits(),
            0xf000 | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Mul, a1, t2);

/// `mla rd, rn, rm, ra` (`rd = rn * rm + ra`) -- MLA, encodings A1 and T1.
///
/// Multiply-accumulate: `rd = (rn * rm + ra)[31:0]`; no flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Mla {
    /// The destination register.
    pub rd: Gpr,
    /// The first factor.
    pub rn: Gpr,
    /// The second factor.
    pub rm: Gpr,
    /// The addend.
    pub ra: Gpr,
}

impl Mla {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL
            | 0x0020_0000
            | (self.rd.bits() << 16)
            | (self.ra.bits() << 12)
            | (self.rm.bits() << 8)
            | 0x90
            | self.rn.bits()
    }
}
impl Mla {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        wide(
            0xfb00 | self.rn.bits(),
            (self.ra.bits() << 12) | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Mla, a1, t1);

/// `mls rd, rn, rm, ra` (`rd = ra - rn * rm`) -- MLS, encodings A1 and T1.
///
/// Multiply-subtract: `rd = (ra - rn * rm)[31:0]`; no flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Mls {
    /// The destination register.
    pub rd: Gpr,
    /// The first factor.
    pub rn: Gpr,
    /// The second factor.
    pub rm: Gpr,
    /// The minuend.
    pub ra: Gpr,
}

impl Mls {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL
            | 0x0060_0090
            | (self.rd.bits() << 16)
            | (self.ra.bits() << 12)
            | (self.rm.bits() << 8)
            | self.rn.bits()
    }
}
impl Mls {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        wide(
            0xfb00 | self.rn.bits(),
            (self.ra.bits() << 12) | (self.rd.bits() << 8) | 0x10 | self.rm.bits(),
        )
    }
}
impl_encode!(Mls, a1, t1);

/// `umull`/`smull rd_lo, rd_hi, rn, rm` -- UMULL/SMULL, encodings A1 and T1.
///
/// Long multiply: the 64-bit product of `rn` and `rm` (signed or unsigned) is
/// written to `rd_hi:rd_lo`; no flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Mull {
    /// Signed (`smull`) rather than unsigned (`umull`).
    pub signed: bool,
    /// The low half of the result.
    pub rd_lo: Gpr,
    /// The high half of the result.
    pub rd_hi: Gpr,
    /// The first factor.
    pub rn: Gpr,
    /// The second factor.
    pub rm: Gpr,
}

impl Mull {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let base = if self.signed {
            0x00c0_0000
        } else {
            0x0080_0000
        };
        COND_AL
            | base
            | (self.rd_hi.bits() << 16)
            | (self.rd_lo.bits() << 12)
            | (self.rm.bits() << 8)
            | 0x90
            | self.rn.bits()
    }
}
impl Mull {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let base = if self.signed { 0xfb80 } else { 0xfba0 };
        wide(
            base | self.rn.bits(),
            (self.rd_lo.bits() << 12) | (self.rd_hi.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Mull, a1, t1);

/// `umlal`/`smlal rd_lo, rd_hi, rn, rm` -- UMLAL/SMLAL, encodings A1 and T1.
///
/// Long multiply-accumulate: the 64-bit product of `rn` and `rm` (signed or
/// unsigned) is added to `rd_hi:rd_lo`; no flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Mlal {
    /// Signed (`smlal`) rather than unsigned (`umlal`).
    pub signed: bool,
    /// The low half of the accumulator/result.
    pub rd_lo: Gpr,
    /// The high half of the accumulator/result.
    pub rd_hi: Gpr,
    /// The first factor.
    pub rn: Gpr,
    /// The second factor.
    pub rm: Gpr,
}

impl Mlal {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let base = if self.signed {
            0x00e0_0000
        } else {
            0x00a0_0000
        };
        COND_AL
            | base
            | (self.rd_hi.bits() << 16)
            | (self.rd_lo.bits() << 12)
            | (self.rm.bits() << 8)
            | 0x90
            | self.rn.bits()
    }
}
impl Mlal {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let base = if self.signed { 0xfbc0 } else { 0xfbe0 };
        wide(
            base | self.rn.bits(),
            (self.rd_lo.bits() << 12) | (self.rd_hi.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Mlal, a1, t1);
