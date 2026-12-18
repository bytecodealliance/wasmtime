//! Branches.
//!
//! The branch offset of [`B`], [`BCond`] and [`Bl`] is a byte offset relative
//! to the *PC value* of the branch instruction, which depends on the mode:
//!
//! - A32: `target - (address + 8)`, a multiple of 4 within +/-32 MiB.
//! - T32: `target - (address + 4)`, even, within +/-16 MiB for `B`/`BL` and
//!   +/-1 MiB for `B<cond>`.

use crate::{COND_AL, Cond, Gpr, Thumb, impl_encode, wide};

/// The A32 `imm24` field for a byte offset.
fn a32_imm24(offset: i32) -> u32 {
    assert!(
        offset % 4 == 0 && (-(1 << 25)..(1 << 25)).contains(&offset),
        "A32 branch offset out of range or misaligned: {offset}"
    );
    ((offset >> 2) as u32) & 0x00ff_ffff
}

/// The shared 25-bit T32 `B`/`BL` offset layout: `S:I1:I2:imm10:imm11:0`,
/// returned as `(first halfword bits, second halfword bits)`
/// with `J1 = NOT(I1 EOR S)`, `J2 = NOT(I2 EOR S)`.
fn t32_b25(offset: i32) -> (u32, u32) {
    assert!(
        offset % 2 == 0 && (-(1 << 24)..(1 << 24)).contains(&offset),
        "T32 B/BL offset out of range or misaligned: {offset}"
    );
    let o = offset as u32;
    let s = (o >> 24) & 1;
    let i1 = (o >> 23) & 1;
    let i2 = (o >> 22) & 1;
    let imm10 = (o >> 12) & 0x3ff;
    let imm11 = (o >> 1) & 0x7ff;
    let j1 = (i1 ^ s) ^ 1;
    let j2 = (i2 ^ s) ^ 1;
    ((s << 10) | imm10, (j1 << 13) | (j2 << 11) | imm11)
}

/// `b <label>` -- B, encoding A1 / T4 (32-bit, +/-16 MiB).
/// `offset` is the byte offset from the PC value of the instruction
/// (see the module docs); usually zero and patched later through a relocation.
///
/// Branches unconditionally to the PC-relative target.
#[derive(Clone, Copy, Debug)]
pub struct B {
    /// The byte offset.
    pub offset: i32,
}

impl B {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x0a00_0000 | a32_imm24(self.offset)
    }

    /// encoding T4.
    fn t4(&self) -> Thumb {
        let (h1, h2) = t32_b25(self.offset);
        wide(0xf000 | h1, 0x9000 | h2)
    }
}
impl_encode!(B, a1, t4);

/// `b<cond> <label>` --
/// B (conditional), encoding A1 / T3 (32-bit, +/-1 MiB).
/// `cond` must not be `Al`.
/// In T32 this is the only form with an own condition field
/// (no `IT` block needed or allowed).
///
/// Branches to the PC-relative target if `cond` holds.
#[derive(Clone, Copy, Debug)]
pub struct BCond {
    /// The condition.
    pub cond: Cond,
    /// The byte offset (see the module docs).
    pub offset: i32,
}

impl BCond {
    /// encoding A1.
    fn a1(&self) -> u32 {
        self.cond.a32() | 0x0a00_0000 | a32_imm24(self.offset)
    }

    /// encoding T3.
    fn t3(&self) -> Thumb {
        assert!(self.cond != Cond::Al, "T32 B<cond> needs a real condition");
        assert!(
            self.offset % 2 == 0 && (-(1 << 20)..(1 << 20)).contains(&self.offset),
            "T32 B<cond> offset out of range or misaligned: {}",
            self.offset
        );
        let o = self.offset as u32;
        let s = (o >> 20) & 1;
        let j2 = (o >> 19) & 1;
        let j1 = (o >> 18) & 1;
        let imm6 = (o >> 12) & 0x3f;
        let imm11 = (o >> 1) & 0x7ff;
        wide(
            0xf000 | (s << 10) | (self.cond.bits() << 6) | imm6,
            0x8000 | (j1 << 13) | (j2 << 11) | imm11,
        )
    }
}
impl_encode!(BCond, a1, t3);

/// `bl <label>` --
/// BL (immediate), encoding A1 / T1 (32-bit, +/-16 MiB).
/// `offset` as for [`B`].
///
/// Branch with link: writes the return address to `lr`,
/// then branches to the PC-relative target.
#[derive(Clone, Copy, Debug)]
pub struct Bl {
    /// The byte offset.
    pub offset: i32,
}

impl Bl {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x0b00_0000 | a32_imm24(self.offset)
    }

    /// encoding T1.
    fn t1(&self) -> Thumb {
        let (h1, h2) = t32_b25(self.offset);
        wide(0xf000 | h1, 0xd000 | h2)
    }
}
impl_encode!(Bl, a1, t1);

/// `bx rm` -- BX, encoding A1 / T1 (16-bit).
///
/// Branches to the address in `rm`;
/// bit 0 selects the instruction set (1 = T32, 0 = A32) of the target.
#[derive(Clone, Copy, Debug)]
pub struct Bx {
    /// The target register.
    pub rm: Gpr,
}

impl Bx {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x012f_ff10 | self.rm.bits()
    }

    /// encoding T1.
    fn t1(&self) -> Thumb {
        Thumb::Narrow(0x4700 | (self.rm.bits() << 3) as u16)
    }
}
impl_encode!(Bx, a1, t1);

/// `blx rm` -- BLX (register), encoding A1 / T1 (16-bit).
/// `rm` must not be `pc`.
///
/// Branch with link and exchange:
/// writes the return address to `lr`, then branches to the address in `rm`;
/// bit 0 selects the instruction set (1 = T32, 0 = A32) of the target.
#[derive(Clone, Copy, Debug)]
pub struct Blx {
    /// The target register.
    pub rm: Gpr,
}

impl Blx {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x012f_ff30 | self.rm.bits()
    }

    /// encoding T1.
    fn t1(&self) -> Thumb {
        assert!(self.rm != Gpr::PC, "BLX pc is unpredictable");
        Thumb::Narrow(0x4780 | (self.rm.bits() << 3) as u16)
    }
}
impl_encode!(Blx, a1, t1);

/// `it{t|e...} <firstcond>` -- IT, encoding T1 (16-bit, T32 only).
///
/// Makes the following 1-4 instructions conditional.
/// The caller must emit exactly that many instructions after the `IT`
/// (none of which may be a branch other than the last one);
/// each uses the condition `firstcond` or its inverse as selected by `mask`.
#[derive(Clone, Copy, Debug)]
pub struct It {
    /// The condition of the first instruction (not `Al`).
    pub firstcond: Cond,
    /// The 4-bit `mask` field.
    /// The lowest set bit marks the end of the block; the bits above it say,
    /// for the 2nd to 4th instruction, whether the condition is the same
    /// as `firstcond[0]` (`T`) or opposite (`E`).
    pub mask: u8,
}

impl It {
    /// `it <cond>`: one conditional instruction.
    pub fn new(firstcond: Cond) -> It {
        It {
            firstcond,
            mask: 0b1000,
        }
    }

    /// `itt <cond>`: two instructions, both executed if `cond` holds.
    pub fn itt(firstcond: Cond) -> It {
        It {
            firstcond,
            mask: (((firstcond.bits() & 1) as u8) << 3) | 0b100,
        }
    }

    /// `ite <cond>`: two instructions,
    /// the second executed if `cond` does not hold.
    pub fn ite(firstcond: Cond) -> It {
        It {
            firstcond,
            mask: ((((firstcond.bits() & 1) ^ 1) as u8) << 3) | 0b100,
        }
    }

    /// encoding T1.
    fn t1(&self) -> Thumb {
        assert!(self.firstcond != Cond::Al, "IT needs a real condition");
        assert!(
            self.mask & 0xf != 0,
            "IT mask must not be zero (that is a hint encoding)"
        );
        Thumb::Narrow(0xbf00 | (self.firstcond.bits() << 4) as u16 | u16::from(self.mask & 0xf))
    }
}
impl_encode!(It, none, t1);

/// `tbb [rn, rm]` / `tbh [rn, rm, lsl #1]` -- TBB/TBH, encoding T1
/// (32-bit, T32 only):
/// a PC-relative forward branch through a table of byte (`tbb`)
/// or halfword (`tbh`) offsets,
/// each counting halfwords from the PC value (address + 4) of the instruction.
/// Must be the last instruction in an `IT` block, if in one.
/// `rn` may be `pc` (table directly after).
#[derive(Clone, Copy, Debug)]
pub struct TableBranch {
    /// Halfword table entries (`tbh`) rather than byte entries (`tbb`).
    pub half: bool,
    /// The table base register.
    pub rn: Gpr,
    /// The index register (not `sp`/`pc`).
    pub rm: Gpr,
}

/// A `tbb` (alias of [`TableBranch`] with byte entries).
pub type Tbb = TableBranch;
/// A `tbh` (alias of [`TableBranch`] with halfword entries).
pub type Tbh = TableBranch;

impl TableBranch {
    /// `tbb [rn, rm]`.
    pub fn tbb(rn: Gpr, rm: Gpr) -> TableBranch {
        TableBranch {
            half: false,
            rn,
            rm,
        }
    }

    /// `tbh [rn, rm, lsl #1]`.
    pub fn tbh(rn: Gpr, rm: Gpr) -> TableBranch {
        TableBranch { half: true, rn, rm }
    }

    /// encoding T1.
    fn t1(&self) -> Thumb {
        wide(
            0xe8d0 | self.rn.bits(),
            0xf000 | (u32::from(self.half) << 4) | self.rm.bits(),
        )
    }
}
impl_encode!(TableBranch, none, t1);
