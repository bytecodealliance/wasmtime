//! Bit-field and bit-manipulation instructions.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// Single-source bit-manipulation operations (`op rd, rm`).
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
/// ARM ARM encoding A1.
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
    /// ARM ARM encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | self.op.template() | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl BitUnary {
    /// ARM ARM encoding T1 (CLZ) / T2 (REV, REV16, RBIT, REVSH); `rm` appears
    /// in both register fields.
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

/// `bfc rd, #lsb, #width` -- BFC, ARM ARM encoding A1.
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
    /// ARM ARM encoding A1.
    fn a1(&self) -> u32 {
        let (lsb, width) = (u32::from(self.lsb), u32::from(self.width));
        let msb = lsb + width - 1;
        COND_AL | 0x07c0_001f | (msb << 16) | (self.rd.bits() << 12) | (lsb << 7)
    }
}
impl Bfc {
    /// ARM ARM encoding T1.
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

/// `bfi rd, rn, #lsb, #width` -- BFI, ARM ARM encoding A1.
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
    /// ARM ARM encoding A1.
    fn a1(&self) -> u32 {
        let (lsb, width) = (u32::from(self.lsb), u32::from(self.width));
        let msb = lsb + width - 1;
        COND_AL | 0x07c0_0010 | (msb << 16) | (self.rd.bits() << 12) | (lsb << 7) | self.rn.bits()
    }
}
impl Bfi {
    /// ARM ARM encoding T1.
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

/// `sbfx`/`ubfx rd, rn, #lsb, #width` -- SBFX/UBFX, ARM ARM encoding A1.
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
    /// ARM ARM encoding A1.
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
    /// ARM ARM encoding T1.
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

/// `pkhbt`/`pkhtb rd, rn, rm` (no shift) -- PKH, ARM ARM encoding A1.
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
}

impl Pkh {
    /// ARM ARM encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            PkhOp::Pkhbt => 0x0680_0010,
            PkhOp::Pkhtb => 0x0680_0050,
        };
        COND_AL | template | (self.rn.bits() << 16) | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl Pkh {
    /// ARM ARM encoding T1 (no shift: `pkhtb` then means `asr #32`).
    fn t1(&self) -> Thumb {
        let tb = u32::from(self.op == PkhOp::Pkhtb);
        wide(
            0xeac0 | self.rn.bits(),
            (self.rd.bits() << 8) | (tb << 5) | self.rm.bits(),
        )
    }
}
impl_encode!(Pkh, a1, t1);

/// `sel rd, rn, rm` -- SEL, ARM ARM encoding A1.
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
    /// ARM ARM encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x0680_0fb0 | (self.rn.bits() << 16) | (self.rd.bits() << 12) | self.rm.bits()
    }
}
impl Sel {
    /// ARM ARM encoding T1.
    fn t1(&self) -> Thumb {
        wide(
            0xfaa0 | self.rn.bits(),
            0xf080 | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Sel, a1, t1);
