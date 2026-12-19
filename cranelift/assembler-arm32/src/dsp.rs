//! DSP (ARMv5TE / ARMv6) multiply instructions.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// DSP multiplies with a single result (`op rd, rn, rm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum Dsp3Op {
    Smulbb,
    Smulbt,
    Smultb,
    Smultt,
    Smulwb,
    Smulwt,
    Smmul,
    Smuad,
    Smusd,
}

/// `smulxy`/`smulwy`/`smmul`/`smuad`/`smusd rd, rn, rm` -- SMULxy,
/// SMULWy, SMMUL, SMUAD, SMUSD, encodings A1 and T1.
///
/// - `smulbb`/`smulbt`/`smultb`/`smultt`: multiply a 16-bit half of `rn` by a
///   16-bit half of `rm`, signed, giving a 32-bit result.
///   `b` = bottom, `t` = top; the first letter selects the half of `rn`, the
///   second that of `rm`.
/// - `smulwb`/`smulwt`: multiply `rn` by the selected half of `rm` and keep the
///   top 32 bits of the 48-bit product.
/// - `smmul`: the top 32 bits of the signed 64-bit product `rn * rm`.
/// - `smuad`: computes `rn.lo * rm.lo + rn.hi * rm.hi` (sets Q on overflow).
/// - `smusd`: computes `rn.lo * rm.lo - rn.hi * rm.hi`.
#[derive(Clone, Copy, Debug)]
pub struct Dsp3 {
    /// The operation.
    pub op: Dsp3Op,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
}

impl Dsp3 {
    /// encoding A1.
    fn a1(&self) -> u32 {
        // The half-select (M/N) and pre-select bits are baked into the template.
        let template = match self.op {
            Dsp3Op::Smulbb => 0x0160_0080,
            Dsp3Op::Smulbt => 0x0160_00c0,
            Dsp3Op::Smultb => 0x0160_00a0,
            Dsp3Op::Smultt => 0x0160_00e0,
            Dsp3Op::Smulwb => 0x0120_00a0,
            Dsp3Op::Smulwt => 0x0120_00e0,
            Dsp3Op::Smmul => 0x0750_f010,
            Dsp3Op::Smuad => 0x0700_f010,
            Dsp3Op::Smusd => 0x0700_f050,
        };
        COND_AL | template | (self.rd.bits() << 16) | (self.rm.bits() << 8) | self.rn.bits()
    }
}
impl Dsp3 {
    /// encoding T1 (SMULxy, SMULWy, SMMUL, SMUAD, SMUSD).
    fn t1(&self) -> Thumb {
        // (first halfword base, `N:M` or `M`/`R`/`X` bits of the second).
        let (hw1, low) = match self.op {
            Dsp3Op::Smulbb => (0xfb10, 0x00),
            Dsp3Op::Smulbt => (0xfb10, 0x10),
            Dsp3Op::Smultb => (0xfb10, 0x20),
            Dsp3Op::Smultt => (0xfb10, 0x30),
            Dsp3Op::Smulwb => (0xfb30, 0x00),
            Dsp3Op::Smulwt => (0xfb30, 0x10),
            Dsp3Op::Smmul => (0xfb50, 0x00),
            Dsp3Op::Smuad => (0xfb20, 0x00),
            Dsp3Op::Smusd => (0xfb40, 0x00),
        };
        wide(
            hw1 | self.rn.bits(),
            0xf000 | (self.rd.bits() << 8) | low | self.rm.bits(),
        )
    }
}
impl_encode!(Dsp3, a1, t1);

/// DSP multiply-accumulates (`op rd, rn, rm, ra`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum Dsp4Op {
    Smlabb,
    Smlabt,
    Smlatb,
    Smlatt,
    Smlawb,
    Smlawt,
    Smmla,
    Smmls,
    Smlad,
    Smlsd,
}

/// `smlaxy`/`smlawy`/`smmla`/`smmls`/`smlad`/`smlsd rd, rn, rm, ra` -- SMLAxy,
/// SMLAWy, SMMLA, SMMLS, SMLAD, SMLSD, encodings A1 and T1.
///
/// As [`Dsp3`] with an accumulator:
///
/// - `smlaxy`/`smlawy`: add `ra` to the product (setting Q on overflow).
/// - `smmla`/`smmls`: add `ra << 32` to / subtract `rn * rm` from `ra << 32`,
///   and keep the top 32 bits.
/// - `smlad`/`smlsd`: add `ra` to the sum / difference of the two halfword
///   products (Q on overflow).
#[derive(Clone, Copy, Debug)]
pub struct Dsp4 {
    /// The operation.
    pub op: Dsp4Op,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
    /// The accumulator.
    pub ra: Gpr,
}

impl Dsp4 {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            Dsp4Op::Smlabb => 0x0100_0080,
            Dsp4Op::Smlabt => 0x0100_00c0,
            Dsp4Op::Smlatb => 0x0100_00a0,
            Dsp4Op::Smlatt => 0x0100_00e0,
            Dsp4Op::Smlawb => 0x0120_0080,
            Dsp4Op::Smlawt => 0x0120_00c0,
            Dsp4Op::Smmla => 0x0750_0010,
            Dsp4Op::Smmls => 0x0750_00d0,
            Dsp4Op::Smlad => 0x0700_0010,
            Dsp4Op::Smlsd => 0x0700_0050,
        };
        COND_AL
            | template
            | (self.rd.bits() << 16)
            | (self.ra.bits() << 12)
            | (self.rm.bits() << 8)
            | self.rn.bits()
    }
}
impl Dsp4 {
    /// encoding T1 (SMLAxy, SMLAWy, SMMLA, SMMLS, SMLAD, SMLSD).
    fn t1(&self) -> Thumb {
        let (hw1, low) = match self.op {
            Dsp4Op::Smlabb => (0xfb10, 0x00),
            Dsp4Op::Smlabt => (0xfb10, 0x10),
            Dsp4Op::Smlatb => (0xfb10, 0x20),
            Dsp4Op::Smlatt => (0xfb10, 0x30),
            Dsp4Op::Smlawb => (0xfb30, 0x00),
            Dsp4Op::Smlawt => (0xfb30, 0x10),
            Dsp4Op::Smmla => (0xfb50, 0x00),
            Dsp4Op::Smmls => (0xfb60, 0x00),
            Dsp4Op::Smlad => (0xfb20, 0x00),
            Dsp4Op::Smlsd => (0xfb40, 0x00),
        };
        wide(
            hw1 | self.rn.bits(),
            (self.ra.bits() << 12) | (self.rd.bits() << 8) | low | self.rm.bits(),
        )
    }
}
impl_encode!(Dsp4, a1, t1);

/// DSP long multiply-accumulates (`op rd_lo, rd_hi, rn, rm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum DspLongOp {
    Smlalbb,
    Smlalbt,
    Smlaltb,
    Smlaltt,
    Smlald,
    Smlsld,
    Umaal,
}

/// `smlalxy`/`smlald`/`smlsld`/`umaal rd_lo, rd_hi, rn, rm` -- SMLALxy,
/// SMLALD, SMLSLD, UMAAL, encodings A1 and T1.
///
/// 64-bit accumulating multiplies on the register pair `rd_hi:rd_lo`:
///
/// - `smlalxy`: adds the signed 16x16 product to it.
/// - `smlald`/`smlsld`: add the sum / difference of the two signed halfword
///   products.
/// - `umaal`: sets it to the unsigned product `rn * rm` plus the old `rd_hi`
///   and old `rd_lo`.
///
/// No flags are affected.
#[derive(Clone, Copy, Debug)]
pub struct DspLong {
    /// The operation.
    pub op: DspLongOp,
    /// The low half of the accumulator/result.
    pub rd_lo: Gpr,
    /// The high half of the accumulator/result.
    pub rd_hi: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
}

impl DspLong {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let template = match self.op {
            DspLongOp::Smlalbb => 0x0140_0080,
            DspLongOp::Smlalbt => 0x0140_00c0,
            DspLongOp::Smlaltb => 0x0140_00a0,
            DspLongOp::Smlaltt => 0x0140_00e0,
            DspLongOp::Smlald => 0x0740_0010,
            DspLongOp::Smlsld => 0x0740_0050,
            DspLongOp::Umaal => 0x0040_0090,
        };
        COND_AL
            | template
            | (self.rd_hi.bits() << 16)
            | (self.rd_lo.bits() << 12)
            | (self.rm.bits() << 8)
            | self.rn.bits()
    }
}
impl DspLong {
    /// encoding T1 (SMLALxy, SMLALD, SMLSLD, UMAAL).
    fn t1(&self) -> Thumb {
        let (hw1, low) = match self.op {
            DspLongOp::Smlalbb => (0xfbc0, 0x80),
            DspLongOp::Smlalbt => (0xfbc0, 0x90),
            DspLongOp::Smlaltb => (0xfbc0, 0xa0),
            DspLongOp::Smlaltt => (0xfbc0, 0xb0),
            DspLongOp::Smlald => (0xfbc0, 0xc0),
            DspLongOp::Smlsld => (0xfbd0, 0xc0),
            DspLongOp::Umaal => (0xfbe0, 0x60),
        };
        wide(
            hw1 | self.rn.bits(),
            (self.rd_lo.bits() << 12) | (self.rd_hi.bits() << 8) | low | self.rm.bits(),
        )
    }
}
impl_encode!(DspLong, a1, t1);
