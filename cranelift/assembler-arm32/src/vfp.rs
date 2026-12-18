//! VFPv3/VFPv4 floating-point instructions.
//!
//! Operands of instructions that exist in both precisions are given as
//! [`FReg`]s; all operands of one instruction must use the same precision.

use crate::{COND_AL, Cond, DReg, FReg, Gpr, SReg, Thumb, impl_encode, t32_uncond};

fn same_precision(regs: &[FReg]) {
    debug_assert!(
        regs.iter().all(|r| r.is_double() == regs[0].is_double()),
        "mixed-precision VFP operands: {regs:?}"
    );
}

/// Three-register VFP arithmetic.
///
/// Add, subtract, multiply, divide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum Vfp3Op {
    Vadd,
    Vsub,
    Vmul,
    Vdiv,
}

/// `vadd`/`vsub`/`vmul`/`vdiv.f32/.f64 vd, vn, vm` -- VADD, VSUB, VMUL, VDIV,
/// encoding A2 (VFP).
///
/// Computes `d = n <op> m` in single or double precision (`vsub` is `n - m`, `vdiv` is `n /
/// m`), rounding per FPSCR.
#[derive(Clone, Copy, Debug)]
pub struct Vfp3 {
    /// The operation.
    pub op: Vfp3Op,
    /// The destination register.
    pub d: FReg,
    /// The first operand.
    pub n: FReg,
    /// The second operand.
    pub m: FReg,
}

impl Vfp3 {
    /// encoding A2.
    fn a2(&self) -> u32 {
        same_precision(&[self.d, self.n, self.m]);
        // The F32 base word; the double-precision form adds the `sz` bit.
        let base = match self.op {
            Vfp3Op::Vadd => 0xee30_0a00,
            Vfp3Op::Vsub => 0xee30_0a40,
            Vfp3Op::Vmul => 0xee20_0a00,
            Vfp3Op::Vdiv => 0xee80_0a00,
        };
        let (vd, d) = self.d.split();
        let (vn, n) = self.n.split();
        let (vm, m) = self.m.split();
        base | self.d.sz() | (vn << 16) | (vd << 12) | (d << 22) | (n << 7) | (m << 5) | vm
    }
}
impl Vfp3 {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a2())
    }
}
impl_encode!(Vfp3, a2, t_same);

/// Two-register VFP operations.
///
/// Copy, negate, absolute value, square root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum Vfp2Op {
    Vmov,
    Vneg,
    Vabs,
    Vsqrt,
}

/// `vmov`/`vneg`/`vabs`/`vsqrt.f32/.f64 vd, vm` -- VMOV (register), VNEG, VABS,
/// VSQRT, encoding A2 (VFP).
///
/// Computes `d = <op>(m)`: `vmov` copies, `vneg` flips the sign, `vabs` clears the sign,
/// `vsqrt` takes the square root (rounded per FPSCR).
#[derive(Clone, Copy, Debug)]
pub struct Vfp2 {
    /// The operation.
    pub op: Vfp2Op,
    /// The destination register.
    pub d: FReg,
    /// The source register.
    pub m: FReg,
}

impl Vfp2 {
    /// encoding A2.
    fn a2(&self) -> u32 {
        same_precision(&[self.d, self.m]);
        let base = match self.op {
            Vfp2Op::Vmov => 0xeeb0_0a40,
            Vfp2Op::Vneg => 0xeeb1_0a40,
            Vfp2Op::Vabs => 0xeeb0_0ac0,
            Vfp2Op::Vsqrt => 0xeeb1_0ac0,
        };
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        base | self.d.sz() | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl Vfp2 {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a2())
    }
}
impl_encode!(Vfp2, a2, t_same);

/// `vldr vd, [rn, #+/-imm]` -- VLDR, encoding A1 (double) / A2
/// (single). The offset must be a multiple of 4 with magnitude below 1024.
///
/// Loads a floating-point register from address `rn + offset`.
#[derive(Clone, Copy, Debug)]
pub struct Vldr {
    /// The destination register.
    pub d: FReg,
    /// The base register.
    pub rn: Gpr,
    /// The signed byte offset.
    pub offset: i32,
}

impl Vldr {
    /// encodings A1 (double) and A2 (single).
    fn a2(&self) -> u32 {
        vldr_vstr(true, self.d, self.rn, self.offset)
    }
}
impl Vldr {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a2())
    }
}
impl_encode!(Vldr, a2, t_same);

/// `vstr vd, [rn, #+/-imm]` -- VSTR, encoding A1 (double) / A2
/// (single). The offset must be a multiple of 4 with magnitude below 1024.
///
/// Stores a floating-point register to address `rn + offset`.
#[derive(Clone, Copy, Debug)]
pub struct Vstr {
    /// The source register.
    pub d: FReg,
    /// The base register.
    pub rn: Gpr,
    /// The signed byte offset.
    pub offset: i32,
}

impl Vstr {
    /// encodings A1 (double) and A2 (single).
    fn a2(&self) -> u32 {
        vldr_vstr(false, self.d, self.rn, self.offset)
    }
}
impl Vstr {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a2())
    }
}
impl_encode!(Vstr, a2, t_same);

/// `vpush {d<first>-d<first+count-1>}` -- VPUSH (`vstmdb sp!`),
/// encoding A1 / T1 (doubleword registers).
///
/// Stores `count` consecutive double registers starting at `first` to the stack, decrementing
/// `sp` by 8 per register.
#[derive(Clone, Copy, Debug)]
pub struct Vpush {
    /// The first register of the list.
    pub first: DReg,
    /// How many consecutive registers (1 to 16).
    pub count: u8,
}

impl Vpush {
    /// encoding A1.
    fn a1(&self) -> u32 {
        vpush_vpop(0xed2d_0b00, self.first, self.count)
    }
    /// T32 encoding T1: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(Vpush, a1, t_same);

/// `vpop {d<first>-d<first+count-1>}` -- VPOP (`vldmia sp!`), encoding
/// A1 / T1 (doubleword registers).
///
/// Loads `count` consecutive double registers starting at `first` from the stack, incrementing
/// `sp` by 8 per register.
#[derive(Clone, Copy, Debug)]
pub struct Vpop {
    /// The first register of the list.
    pub first: DReg,
    /// How many consecutive registers (1 to 16).
    pub count: u8,
}

impl Vpop {
    /// encoding A1.
    fn a1(&self) -> u32 {
        vpush_vpop(0xecbd_0b00, self.first, self.count)
    }
    /// T32 encoding T1: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(Vpop, a1, t_same);

fn vpush_vpop(base: u32, first: DReg, count: u8) -> u32 {
    assert!(
        (1..=16).contains(&count) && u32::from(first.0) + u32::from(count) <= 32,
        "invalid VPUSH/VPOP register list d{}+{}",
        first.0,
        count
    );
    let (vd, d) = first.split();
    base | (d << 22) | (vd << 12) | (2 * u32::from(count))
}

fn vldr_vstr(load: bool, vd: FReg, rn: Gpr, offset: i32) -> u32 {
    let base = (if load { 0xed90_0a00 } else { 0xed80_0a00 }) | vd.sz();
    assert!(offset % 4 == 0, "arm32 vldr/vstr offset must be 4-aligned");
    let (base, mag) = if offset < 0 {
        (base & !0x0080_0000, offset.unsigned_abs() / 4)
    } else {
        (base, (offset as u32) / 4)
    };
    assert!(mag < 256, "arm32 vldr/vstr offset out of range");
    let (vd, d) = vd.split();
    base | (rn.bits() << 16) | (vd << 12) | (d << 22) | mag
}

/// `vmov sn, rt` -- VMOV (between Arm core register and single-precision
/// register), encoding A1, core-to-VFP direction.
///
/// Copies the core register `rt` into the single-precision register `sn`.
#[derive(Clone, Copy, Debug)]
pub struct VmovToS {
    /// The destination single-precision register.
    pub sn: SReg,
    /// The source core register.
    pub rt: Gpr,
}

impl VmovToS {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vn, n) = self.sn.split();
        COND_AL | 0x0e00_0a10 | (vn << 16) | (self.rt.bits() << 12) | (n << 7)
    }
}
impl VmovToS {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VmovToS, a1, t_same);

/// `vmov rt, sn` -- VMOV (between Arm core register and single-precision
/// register), encoding A1, VFP-to-core direction.
///
/// Copies the single-precision register `sn` into the core register `rt`.
#[derive(Clone, Copy, Debug)]
pub struct VmovFromS {
    /// The destination core register.
    pub rt: Gpr,
    /// The source single-precision register.
    pub sn: SReg,
}

impl VmovFromS {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vn, n) = self.sn.split();
        COND_AL | 0x0e10_0a10 | (vn << 16) | (self.rt.bits() << 12) | (n << 7)
    }
}
impl VmovFromS {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VmovFromS, a1, t_same);

/// `vmov dm, rt, rt2` -- VMOV (between two Arm core registers and a
/// doubleword register), encoding A1, core-to-VFP direction.
///
/// Writes `rt` to the low word and `rt2` to the high word of `dm`.
#[derive(Clone, Copy, Debug)]
pub struct VmovToD {
    /// The destination double-precision register.
    pub dm: DReg,
    /// The core register holding the low word.
    pub rt: Gpr,
    /// The core register holding the high word.
    pub rt2: Gpr,
}

impl VmovToD {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vm, m) = self.dm.split();
        COND_AL | 0x0c40_0b10 | (self.rt2.bits() << 16) | (self.rt.bits() << 12) | (m << 5) | vm
    }
}
impl VmovToD {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VmovToD, a1, t_same);

/// `vmov rt, rt2, dm` -- VMOV (between two Arm core registers and a
/// doubleword register), encoding A1, VFP-to-core direction.
///
/// Reads the low word of `dm` into `rt` and the high word into `rt2`.
#[derive(Clone, Copy, Debug)]
pub struct VmovFromD {
    /// The core register receiving the low word.
    pub rt: Gpr,
    /// The core register receiving the high word.
    pub rt2: Gpr,
    /// The source double-precision register.
    pub dm: DReg,
}

impl VmovFromD {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vm, m) = self.dm.split();
        COND_AL | 0x0c50_0b10 | (self.rt2.bits() << 16) | (self.rt.bits() << 12) | (m << 5) | vm
    }
}
impl VmovFromD {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VmovFromD, a1, t_same);

/// `vmrs APSR_nzcv, fpscr` -- VMRS, encoding A1 (moves the VFP flags to
/// the APSR).
///
/// Copies the FPSCR condition flags N, Z, C, V into the APSR (so that the result of a [`Vcmp`]
/// can drive conditional execution).
#[derive(Clone, Copy, Debug)]
pub struct VmrsApsr;

impl VmrsApsr {
    /// encoding A1.
    fn a1(&self) -> u32 {
        0xeef1_fa10
    }
}
impl VmrsApsr {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VmrsApsr, a1, t_same);

/// `vcmp.f32/.f64 vd, vm` -- VCMP (non-signaling), encoding A1/A2.
///
/// Compares `d` with `m` and sets the FPSCR condition flags (transfer them with [`VmrsApsr`]);
/// non-signaling, i.e. quiet NaNs do not raise Invalid Operation (unordered is reported as N=0
/// Z=0 C=1 V=1).
#[derive(Clone, Copy, Debug)]
pub struct Vcmp {
    /// The first operand.
    pub d: FReg,
    /// The second operand.
    pub m: FReg,
}

impl Vcmp {
    /// encoding A1 (double) / A2 (single).
    fn a1(&self) -> u32 {
        same_precision(&[self.d, self.m]);
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        (0xeeb4_0a40 | self.d.sz()) | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl Vcmp {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(Vcmp, a1, t_same);

/// `vcvt.f64.f32 dd, sm` -- VCVT (between double-precision and single-precision),
/// encoding A1 (promote).
///
/// Converts a single-precision value to double precision (exact).
#[derive(Clone, Copy, Debug)]
pub struct VcvtF32ToF64 {
    /// The destination.
    pub d: DReg,
    /// The source.
    pub m: SReg,
}

impl VcvtF32ToF64 {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        0xeeb7_0ac0 | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl VcvtF32ToF64 {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VcvtF32ToF64, a1, t_same);

/// `vcvt.f32.f64 sd, dm` -- VCVT (between double-precision and single-precision),
/// encoding A1 (demote).
///
/// Converts a double-precision value to single precision, rounding per FPSCR.
#[derive(Clone, Copy, Debug)]
pub struct VcvtF64ToF32 {
    /// The destination.
    pub d: SReg,
    /// The source.
    pub m: DReg,
}

impl VcvtF64ToF32 {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        0xeeb7_0bc0 | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl VcvtF64ToF32 {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VcvtF64ToF32, a1, t_same);

/// `vcvt.s32/.u32.f32/.f64 sd, vm` (round toward zero) -- VCVT (between
/// floating-point and integer), encoding A1.
///
/// Converts a floating-point value to a signed or unsigned 32-bit integer, rounding toward zero
/// and saturating (NaN gives 0); the result is held in the single-precision register `d`.
#[derive(Clone, Copy, Debug)]
pub struct VcvtToInt {
    /// Signed (`s32`) rather than unsigned (`u32`) result.
    pub signed: bool,
    /// The destination (an integer held in a single-precision register).
    pub d: SReg,
    /// The floating-point source.
    pub m: FReg,
}

impl VcvtToInt {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let sign = if self.signed { 0x1_0000 } else { 0 };
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        (0xeebc_0ac0 | sign | self.m.sz()) | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl VcvtToInt {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VcvtToInt, a1, t_same);

/// `vcvt.f32/.f64.s32/.u32 vd, sm` -- VCVT (between floating-point and
/// integer), encoding A1.
///
/// Converts the signed or unsigned 32-bit integer held in the single-precision register `m` to
/// floating point, rounding per FPSCR.
#[derive(Clone, Copy, Debug)]
pub struct VcvtFromInt {
    /// Signed (`s32`) rather than unsigned (`u32`) source.
    pub signed: bool,
    /// The floating-point destination.
    pub d: FReg,
    /// The source (an integer held in a single-precision register).
    pub m: SReg,
}

impl VcvtFromInt {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let sign = if self.signed { 0x80 } else { 0 };
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        (0xeeb8_0a40 | sign | self.d.sz()) | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl VcvtFromInt {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VcvtFromInt, a1, t_same);

/// `vmov<cond>.f64 dd, dm` -- a conditional double-register move, VMOV
/// (register), encoding A2.
///
/// Copies `m` to `d` if `cond` holds.
#[derive(Clone, Copy, Debug)]
pub struct VmovF64Cond {
    /// The condition under which the move happens.
    pub cond: Cond,
    /// The destination.
    pub d: DReg,
    /// The source.
    pub m: DReg,
}

impl VmovF64Cond {
    /// encoding A2.
    fn a2(&self) -> u32 {
        let (vd, d) = self.d.split();
        let (vm, m) = self.m.split();
        self.cond.a32() | 0x0eb0_0b40 | (vd << 12) | (d << 22) | (m << 5) | vm
    }
}
impl VmovF64Cond {
    /// T32 encoding T2 of VMOV (register): the A32 word with cond `1110`. The
    /// condition must be `Al`: use an `IT` block.
    fn t_same(&self) -> Thumb {
        t32_uncond(self.cond, "VmovF64Cond");
        Thumb::Wide((self.a2() & 0x0fff_ffff) | COND_AL)
    }
}
impl_encode!(VmovF64Cond, a2, t_same);

/// `vminnm`/`vmaxnm.f32/.f64 vd, vn, vm` -- VMINNM/VMAXNM (ARMv8, always
/// unconditional), encoding A1 (documented in the ARMv8-A manual, DDI 0487).
///
/// Minimum/maximum number: if exactly one operand is a quiet NaN the result is the other
/// operand (IEEE 754-2008 minNum/maxNum), otherwise the smaller/larger operand. ARMv8 only (not
/// ARMv7 VFP).
#[derive(Clone, Copy, Debug)]
pub struct VminmaxNm {
    /// `vmaxnm` rather than `vminnm`.
    pub max: bool,
    /// The destination register.
    pub d: FReg,
    /// The first operand.
    pub n: FReg,
    /// The second operand.
    pub m: FReg,
}

impl VminmaxNm {
    /// Encoding A1 (VFP, ARMv8).
    fn a1(&self) -> u32 {
        same_precision(&[self.d, self.n, self.m]);
        let op = if self.max { 0 } else { 0x40 };
        let (vd, d) = self.d.split();
        let (vn, n) = self.n.split();
        let (vm, m) = self.m.split();
        (0xfe80_0a00 | op | self.d.sz())
            | (vn << 16)
            | (vd << 12)
            | (d << 22)
            | (n << 7)
            | (m << 5)
            | vm
    }
}
impl VminmaxNm {
    /// T32 encoding: the A32 word with the condition field `1110`.
    fn t_same(&self) -> Thumb {
        Thumb::Wide(self.a1())
    }
}
impl_encode!(VminmaxNm, a1, t_same);
