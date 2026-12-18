//! Bit-field and bit-manipulation instructions.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// Single-source bit-manipulation operations (`op rd, rm`).
///
/// Meaning:
///
/// - `Clz`: counts leading zero bits.
/// - `Rev`: reverses the byte order of the word.
/// - `Rev16`: reverses the bytes within each halfword.
/// - `Rbit`: reverses the bit order.
/// - `Revsh`: reverses the bytes of the low halfword and sign-extends the
///   result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum BitOp {
    Clz,
    Rev,
    Rev16,
    Rbit,
    Revsh,
}

impl BitOp {
    /// The instruction word for `op rd, rm` with `rd`/`rm` zeroed.
    fn template(self) -> u32 {
        match self {
            BitOp::Clz => 0x016f_0f10,
            BitOp::Rev => 0x06bf_0f30,
            BitOp::Rev16 => 0x06bf_0fb0,
            BitOp::Rbit => 0x06ff_0f30,
            BitOp::Revsh => 0x06ff_0fb0,
        }
    }
}

/// `clz`/`rev`/`rev16`/`rbit`/`revsh rd, rm` -- CLZ, REV, REV16, RBIT, REVSH,
/// encodings A1 and T1 (CLZ, RBIT) / T2 (REV, REV16, REVSH).
///
/// Applies the [`BitOp`] to `rm` and writes the result to `rd`.
/// No flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct BitUnary {
    /// The operation.
    pub op: BitOp,
    /// The destination register.
    pub rd: Gpr,
    /// The source register.
    pub rm: Gpr,
}

impl BitUnary {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | self.op.template() | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl BitUnary {
    /// encoding T1 (CLZ, RBIT) / T2 (REV, REV16, REVSH);
    /// `rm` appears in both register fields.
    fn t1(&self) -> Thumb {
        let (hw1, op2) = match self.op {
            BitOp::Clz => (0xfab0, 0x80),
            BitOp::Rev => (0xfa90, 0x80),
            BitOp::Rev16 => (0xfa90, 0x90),
            BitOp::Rbit => (0xfa90, 0xa0),
            BitOp::Revsh => (0xfa90, 0xb0),
        };
        wide(
            hw1 | self.rm.bits(),
            0xf000 | (self.rd.bits() << 8) | op2 | self.rm.bits(),
        )
    }
}
impl_encode!(BitUnary, a1, t1);

/// The `imm3:imm2` split of a bit position.
fn lsb_split(lsb: u8) -> (u32, u32) {
    let lsb = u32::from(lsb);
    ((lsb >> 2) & 7, lsb & 3)
}

/// `bfc rd, #lsb, #width` -- BFC, encodings A1 and T1.
///
/// Bit field clear: clears `width` bits of `rd` starting at bit `lsb`;
/// the other bits of `rd` are kept.
#[derive(Clone, Copy, Debug)]
pub struct Bfc {
    /// The destination register.
    pub rd: Gpr,
    /// The least significant bit of the field.
    pub lsb: u8,
    /// The width of the field (at least 1).
    pub width: u8,
}

impl Bfc {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (lsb, width) = (u32::from(self.lsb), u32::from(self.width));
        let msb = lsb + width - 1;
        COND_AL | 0x07c0_001f | (msb << 16) | (self.rd.bits() << 12) | (lsb << 7)
    }
}
impl Bfc {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let (imm3, imm2) = lsb_split(self.lsb);
        let msb = u32::from(self.lsb) + u32::from(self.width) - 1;
        wide(
            0xf36f,
            (imm3 << 12) | (self.rd.bits() << 8) | (imm2 << 6) | msb,
        )
    }
}
impl_encode!(Bfc, a1, t1);

/// `bfi rd, rn, #lsb, #width` -- BFI, encodings A1 and T1.
///
/// Bit field insert: copies the low `width` bits of `rn` into `rd` at bit
/// `lsb`; the other bits of `rd` are kept.
#[derive(Clone, Copy, Debug)]
pub struct Bfi {
    /// The destination register.
    pub rd: Gpr,
    /// The source register.
    pub rn: Gpr,
    /// The least significant bit of the field.
    pub lsb: u8,
    /// The width of the field (at least 1).
    pub width: u8,
}

impl Bfi {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (lsb, width) = (u32::from(self.lsb), u32::from(self.width));
        let msb = lsb + width - 1;
        COND_AL | 0x07c0_0010 | (msb << 16) | (self.rd.bits() << 12) | (lsb << 7) | self.rn.bits()
    }
}
impl Bfi {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let (imm3, imm2) = lsb_split(self.lsb);
        let msb = u32::from(self.lsb) + u32::from(self.width) - 1;
        wide(
            0xf360 | self.rn.bits(),
            (imm3 << 12) | (self.rd.bits() << 8) | (imm2 << 6) | msb,
        )
    }
}
impl_encode!(Bfi, a1, t1);

/// Bit-field extract flavours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum BfxOp {
    Sbfx,
    Ubfx,
}

/// `sbfx`/`ubfx rd, rn, #lsb, #width` -- SBFX/UBFX, encodings A1 and T1.
///
/// Bit field extract: takes `width` bits of `rn` starting at bit `lsb`
/// and writes them to the low bits of `rd`,
/// sign-extended (`sbfx`) or zero-extended (`ubfx`).
#[derive(Clone, Copy, Debug)]
pub struct Bfx {
    /// The operation.
    pub op: BfxOp,
    /// The destination register.
    pub rd: Gpr,
    /// The source register.
    pub rn: Gpr,
    /// The least significant bit of the field.
    pub lsb: u8,
    /// The width of the field (at least 1).
    pub width: u8,
}

impl Bfx {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            BfxOp::Sbfx => 0x07a0_0050,
            BfxOp::Ubfx => 0x07e0_0050,
        };
        COND_AL
            | template
            | ((u32::from(self.width) - 1) << 16)
            | (self.rd.bits() << 12)
            | (u32::from(self.lsb) << 7)
            | self.rn.bits()
    }
}
impl Bfx {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let (imm3, imm2) = lsb_split(self.lsb);
        let base = match self.op {
            BfxOp::Sbfx => 0xf340,
            BfxOp::Ubfx => 0xf3c0,
        };
        wide(
            base | self.rn.bits(),
            (imm3 << 12) | (self.rd.bits() << 8) | (imm2 << 6) | (u32::from(self.width) - 1),
        )
    }
}
impl_encode!(Bfx, a1, t1);

/// The pack-halfword flavours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum PkhOp {
    Pkhbt,
    Pkhtb,
}

/// `pkhbt rd, rn, rm, lsl #shift` / `pkhtb rd, rn, rm, asr #shift` --
/// PKHBT/PKHTB, encodings A1 and T1.
///
/// Pack halfword:
///
/// - `pkhbt`: takes the bottom halfword from `rn` and the top halfword from
///   `rm` shifted left by `shift`.
/// - `pkhtb`: takes the top halfword from `rn` and the bottom halfword from
///   `rm` shifted right arithmetically by `shift`.
///
/// `shift` is the 5-bit shift amount field: 0 to 31 for `pkhbt`, and 1 to 31
/// for `pkhtb`, where 0 means `asr #32` (the sign of `rm` replicated).
#[derive(Clone, Copy, Debug)]
pub struct Pkh {
    /// The operation.
    pub op: PkhOp,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
    /// The shift amount field for `rm` (`lsl` for `pkhbt`, `asr` for `pkhtb`).
    pub shift: u8,
}

impl Pkh {
    /// encoding A1.
    fn a1(&self) -> u32 {
        debug_assert!(self.shift < 32);
        let template = match self.op {
            PkhOp::Pkhbt => 0x0680_0010,
            PkhOp::Pkhtb => 0x0680_0050,
        };
        COND_AL
            | template
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | (u32::from(self.shift) << 7)
            | self.rm.bits()
    }
}
impl Pkh {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        debug_assert!(self.shift < 32);
        let tb = u32::from(self.op == PkhOp::Pkhtb);
        let shift = u32::from(self.shift);
        wide(
            0xeac0 | self.rn.bits(),
            ((shift >> 2) << 12)
                | (self.rd.bits() << 8)
                | ((shift & 3) << 6)
                | (tb << 5)
                | self.rm.bits(),
        )
    }
}
impl_encode!(Pkh, a1, t1);

/// `sel rd, rn, rm` -- SEL, encodings A1 and T1.
///
/// Select bytes: each result byte comes from `rn`
/// where the corresponding APSR.GE bit is set,
/// otherwise from `rm` (GE is set by the parallel add/subtract instructions).
#[derive(Clone, Copy, Debug)]
pub struct Sel {
    /// The destination register.
    pub rd: Gpr,
    /// The first operand (selected where GE is set).
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
}

impl Sel {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x0680_0fb0 | (self.rn.bits() << 16) | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl Sel {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        wide(
            0xfaa0 | self.rn.bits(),
            0xf080 | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Sel, a1, t1);
