//! Integer division (mandatory from ARMv7VE, optional in ARMv7-A/-R; ARMv7-M).

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// `sdiv`/`udiv rd, rn, rm` -- SDIV/UDIV, encodings A1 and T1.
///
/// Divides `rn` by `rm` (signed or unsigned, rounding toward zero)
/// and writes the quotient to `rd`;
/// division by zero gives 0 (unless divide-by-zero trapping is enabled).
/// No flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct Div {
    /// Signed (`sdiv`) rather than unsigned (`udiv`).
    pub signed: bool,
    /// The destination register.
    pub rd: Gpr,
    /// The dividend.
    pub rn: Gpr,
    /// The divisor.
    pub rm: Gpr,
}

impl Div {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let base = if self.signed {
            0x0710_f010
        } else {
            0x0730_f010
        };
        COND_AL | base | (self.rd.bits() << 16) | (self.rm.bits() << 8) | self.rn.bits()
    }
}
impl Div {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let base = if self.signed { 0xfb90 } else { 0xfbb0 };
        wide(
            base | self.rn.bits(),
            0xf0f0 | (self.rd.bits() << 8) | self.rm.bits(),
        )
    }
}
impl_encode!(Div, a1, t1);
