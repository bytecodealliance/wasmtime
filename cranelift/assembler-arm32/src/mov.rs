//! 16-bit immediate moves.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// `movw rd, #imm16` -- MOV (immediate), encodings A2 and T3 (ARMv6T2+).
///
/// Writes the zero-extended 16-bit immediate to `rd`.
#[derive(Clone, Copy, Debug)]
pub struct Movw {
    /// The destination register.
    pub rd: Gpr,
    /// The 16-bit immediate (zero-extended into `rd`).
    pub imm16: u32,
}

impl Movw {
    /// encoding A2.
    fn a2(&self) -> u32 {
        let imm4 = (self.imm16 >> 12) & 0xf;
        let imm12 = self.imm16 & 0xfff;
        COND_AL | 0x0300_0000 | (imm4 << 16) | (self.rd.bits() << 12) | imm12
    }
}
impl Movw {
    /// ARMv6T2+ / ARMv7-M encoding T3.
    fn t3(&self) -> Thumb {
        let (imm4, i, imm3, imm8) = split16(self.imm16);
        wide(
            0xf240 | (i << 10) | imm4,
            (imm3 << 12) | (self.rd.bits() << 8) | imm8,
        )
    }
}
impl_encode!(Movw, a2, t3);

/// Split a 16-bit immediate into `imm4:i:imm3:imm8`.
fn split16(imm16: u32) -> (u32, u32, u32, u32) {
    (
        (imm16 >> 12) & 0xf,
        (imm16 >> 11) & 1,
        (imm16 >> 8) & 7,
        imm16 & 0xff,
    )
}

/// `movt rd, #imm16` -- MOVT, encodings A1 and T1 (ARMv6T2+).
///
/// Writes `imm16` to the top halfword of `rd`; the bottom halfword is kept.
#[derive(Clone, Copy, Debug)]
pub struct Movt {
    /// The destination register.
    pub rd: Gpr,
    /// The 16-bit immediate placed in the top half of `rd`.
    pub imm16: u32,
}

impl Movt {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let imm4 = (self.imm16 >> 12) & 0xf;
        let imm12 = self.imm16 & 0xfff;
        COND_AL | 0x0340_0000 | (imm4 << 16) | (self.rd.bits() << 12) | imm12
    }
}
impl Movt {
    /// ARMv6T2+ / ARMv7-M encoding T1.
    fn t1(&self) -> Thumb {
        let (imm4, i, imm3, imm8) = split16(self.imm16);
        wide(
            0xf2c0 | (i << 10) | imm4,
            (imm3 << 12) | (self.rd.bits() << 8) | imm8,
        )
    }
}
impl_encode!(Movt, a1, t1);
