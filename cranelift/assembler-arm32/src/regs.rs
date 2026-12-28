//! Register and condition-code operand types.

/// A general-purpose register `r0`-`r15` (`r13` = sp, `r14` = lr, `r15` = pc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gpr(pub u8);

impl Gpr {
    /// The stack pointer.
    pub const SP: Gpr = Gpr(13);
    /// The link register.
    pub const LR: Gpr = Gpr(14);
    /// The program counter.
    pub const PC: Gpr = Gpr(15);

    #[inline]
    pub(crate) fn bits(self) -> u32 {
        debug_assert!(self.0 < 16, "invalid GPR r{}", self.0);
        u32::from(self.0 & 0xf)
    }
}

/// A single-precision VFP register `s0`-`s31`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SReg(pub u8);

/// A double-precision VFP register `d0`-`d31`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DReg(pub u8);

impl SReg {
    /// The `(Vx, X)` split: a 4-bit field and the extra low bit.
    #[inline]
    pub(crate) fn split(self) -> (u32, u32) {
        debug_assert!(self.0 < 32);
        (u32::from(self.0 >> 1) & 0xf, u32::from(self.0 & 1))
    }
}

impl DReg {
    /// The `(Vx, X)` split: a 4-bit field and the extra high bit.
    #[inline]
    pub(crate) fn split(self) -> (u32, u32) {
        debug_assert!(self.0 < 32);
        (u32::from(self.0 & 0xf), u32::from(self.0 >> 4) & 1)
    }
}

/// A VFP register of either precision,
/// for instructions that exist in both an `.f32` and an `.f64` form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FReg {
    /// A single-precision register.
    S(SReg),
    /// A double-precision register.
    D(DReg),
}

impl FReg {
    /// True for a double-precision register (the `sz` bit).
    #[inline]
    pub(crate) fn is_double(self) -> bool {
        matches!(self, FReg::D(_))
    }

    /// `(Vx, X)` fields.
    #[inline]
    pub(crate) fn split(self) -> (u32, u32) {
        match self {
            FReg::S(s) => s.split(),
            FReg::D(d) => d.split(),
        }
    }

    /// The `sz` bit (bit 8) of a VFP data-processing instruction.
    #[inline]
    pub(crate) fn sz(self) -> u32 {
        if self.is_double() { 0x100 } else { 0 }
    }
}

/// An Arm condition code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm condition mnemonics")]
pub enum Cond {
    Eq,
    Ne,
    Hs,
    Lo,
    Mi,
    Pl,
    Vs,
    Vc,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
    /// Always (unconditional).
    Al,
}

impl Cond {
    /// The 4-bit condition field.
    pub fn bits(self) -> u32 {
        match self {
            Cond::Eq => 0b0000,
            Cond::Ne => 0b0001,
            Cond::Hs => 0b0010,
            Cond::Lo => 0b0011,
            Cond::Mi => 0b0100,
            Cond::Pl => 0b0101,
            Cond::Vs => 0b0110,
            Cond::Vc => 0b0111,
            Cond::Hi => 0b1000,
            Cond::Ls => 0b1001,
            Cond::Ge => 0b1010,
            Cond::Lt => 0b1011,
            Cond::Gt => 0b1100,
            Cond::Le => 0b1101,
            Cond::Al => 0b1110,
        }
    }

    /// The condition field positioned in bits 31:28 of an A32 word.
    #[inline]
    pub(crate) fn a32(self) -> u32 {
        self.bits() << 28
    }
}
