//! Parallel (SIMD-within-a-register) add and subtract, ARMv6.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// A parallel add/subtract operation.
///
/// The prefix gives the arithmetic:
///
/// - `S`/`U`: signed/unsigned (sets the APSR.GE flags).
/// - `Q`/`UQ`: signed/unsigned saturating.
/// - `SH`/`UH`: signed/unsigned halving (the result is shifted right by one).
///
/// The suffix gives the lanes:
///
/// - `add16`/`sub16`: operate on both halfwords.
/// - `add8`/`sub8`: operate on all four bytes.
/// - `asx`: computes `rd.hi = rn.hi + rm.lo` and `rd.lo = rn.lo - rm.hi`.
/// - `sax`: computes `rd.hi = rn.hi - rm.lo` and `rd.lo = rn.lo + rm.hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum ParOp {
    Sadd16,
    Sasx,
    Ssax,
    Ssub16,
    Sadd8,
    Ssub8,
    Qadd16,
    Qasx,
    Qsax,
    Qsub16,
    Qadd8,
    Qsub8,
    Shadd16,
    Shasx,
    Shsax,
    Shsub16,
    Shadd8,
    Shsub8,
    Uadd16,
    Uasx,
    Usax,
    Usub16,
    Uadd8,
    Usub8,
    Uqadd16,
    Uqasx,
    Uqsax,
    Uqsub16,
    Uqadd8,
    Uqsub8,
    Uhadd16,
    Uhasx,
    Uhsax,
    Uhsub16,
    Uhadd8,
    Uhsub8,
}

impl ParOp {
    /// The `(op1, op2)` fields: `op1` (bits 22:20) selects the prefix
    /// (signedness/saturation) and `op2` (bits 7:5) selects the operation.
    fn parts(self) -> (u32, u32) {
        // Prefixes: S=1, Q=2, SH=3, U=5, UQ=6, UH=7.
        // Ops: ADD16=0, ASX=1, SAX=2, SUB16=3, ADD8=4, SUB8=7.
        match self {
            ParOp::Sadd16 => (1, 0),
            ParOp::Sasx => (1, 1),
            ParOp::Ssax => (1, 2),
            ParOp::Ssub16 => (1, 3),
            ParOp::Sadd8 => (1, 4),
            ParOp::Ssub8 => (1, 7),
            ParOp::Qadd16 => (2, 0),
            ParOp::Qasx => (2, 1),
            ParOp::Qsax => (2, 2),
            ParOp::Qsub16 => (2, 3),
            ParOp::Qadd8 => (2, 4),
            ParOp::Qsub8 => (2, 7),
            ParOp::Shadd16 => (3, 0),
            ParOp::Shasx => (3, 1),
            ParOp::Shsax => (3, 2),
            ParOp::Shsub16 => (3, 3),
            ParOp::Shadd8 => (3, 4),
            ParOp::Shsub8 => (3, 7),
            ParOp::Uadd16 => (5, 0),
            ParOp::Uasx => (5, 1),
            ParOp::Usax => (5, 2),
            ParOp::Usub16 => (5, 3),
            ParOp::Uadd8 => (5, 4),
            ParOp::Usub8 => (5, 7),
            ParOp::Uqadd16 => (6, 0),
            ParOp::Uqasx => (6, 1),
            ParOp::Uqsax => (6, 2),
            ParOp::Uqsub16 => (6, 3),
            ParOp::Uqadd8 => (6, 4),
            ParOp::Uqsub8 => (6, 7),
            ParOp::Uhadd16 => (7, 0),
            ParOp::Uhasx => (7, 1),
            ParOp::Uhsax => (7, 2),
            ParOp::Uhsub16 => (7, 3),
            ParOp::Uhadd8 => (7, 4),
            ParOp::Uhsub8 => (7, 7),
        }
    }
}

/// `<op> rd, rn, rm` for the parallel add/subtract family -- SADD16, SASX,
/// ..., UHSUB8, encodings A1 and T1.
///
/// Applies the [`ParOp`] lane-wise to `rn` and `rm`
/// and writes the result to `rd`.
#[derive(Clone, Copy, Debug)]
pub struct ParallelAddSub {
    /// The operation.
    pub op: ParOp,
    /// The destination register.
    pub rd: Gpr,
    /// The first operand.
    pub rn: Gpr,
    /// The second operand.
    pub rm: Gpr,
}

impl ParallelAddSub {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (op1, op2) = self.op.parts();
        COND_AL
            | 0x0600_0000
            | (op1 << 20)
            | 0x0000_0f00
            | (op2 << 5)
            | 0x10
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | self.rm.bits()
    }
}
impl ParallelAddSub {
    /// encoding T1.
    fn t1(&self) -> Thumb {
        let (prefix, kind) = self.op.parts();
        // A32 prefixes S,Q,SH,U,UQ,UH = 1,2,3,5,6,7 are T32 0,1,2,4,5,6.
        let prefix = prefix - 1;
        // A32 ops ADD16,ASX,SAX,SUB16,ADD8,SUB8 = 0,1,2,3,4,7 are T32
        // op1 = 001,010,110,101,000,100.
        let op1 = match kind {
            0 => 0b001,
            1 => 0b010,
            2 => 0b110,
            3 => 0b101,
            4 => 0b000,
            _ => 0b100,
        };
        wide(
            0xfa80 | (op1 << 4) | self.rn.bits(),
            0xf000 | (self.rd.bits() << 8) | (prefix << 4) | self.rm.bits(),
        )
    }
}
impl_encode!(ParallelAddSub, a1, t1);
