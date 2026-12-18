//! A Cranelift-specific assembler for 32-bit Arm.
//!
//! Every instruction *form* (named after the instruction in the Arm
//! Architecture Reference Manual) is a struct whose `encode` method writes the
//! machine code for a given instruction set [`Mode`] to a [`CodeSink`]; `size`
//! gives the encoded size in bytes.
//!
//! # References
//!
//! Encodings follow the *Arm Architecture Reference Manual, ARMv7-A and
//! ARMv7-R edition* (Arm DDI 0406C.d) for A32 and T32, and the *ARMv7-M
//! Architecture Reference Manual* (Arm DDI 0403E) for the M-profile notes
//! (ARMv7-M / ARMv7-E-M support). The few ARMv8-only instructions (`LDA*`,
//! `STL*`, `LDAEX*`, `STLEX*`, `VMINNM`/`VMAXNM`) are specified by the *Arm
//! Architecture Reference Manual for A-profile architecture* (Arm DDI 0487,
//! AArch32 part) and are marked "ARMv8" in their documentation. The encoding
//! names used throughout (`A1`, `A2`, `T1`, `T2`, ...) are the manual's own
//! labels for the encodings of each instruction: `A` encodings are A32, `T`
//! encodings are T32 (Thumb).
//!
//! # Thumb-2 (T32)
//!
//! T32 targets ARMv7-M / ARMv7E-M (e.g. Cortex-M4F with FPv4-SP) as well as
//! ARMv7-A Thumb-2. Wide (32-bit) encodings are used everywhere, so that sizes are predictable; a narrow 16-bit encoding is used
//! only where it is the only sensible form (`IT`, `BX`, `BLX` register, `UDF
//! #imm8`, register `MOV` since the wide one is unpredictable with `sp`).
//!
//! A T32 instruction is emitted as halfwords, first (high) halfword first.
//!
//! **Conditions.** T32 has no condition field except in `B<cond>`
//! ([`branch::BCond`]). Forms that carry a `cond` in A32 panic in T32 if it is
//! not `Al`; the caller must wrap conditional instructions in an
//! [`branch::It`] block instead.
//!
//! **Immediates.** Data-processing immediates are given as values and encoded
//! per mode (A32 rotated imm8, T32 ThumbExpandImm); see [`encodable`].
//!
//! **No T32 encoding** exists for: `RSC` (all three forms), data-processing
//! with register-shifted register other than `MOV` (i.e. the register shifts
//! `LSL/LSR/ASR/ROR (register)`), `MVN`/`TST`/... with register-shifted
//! register. These panic with "no T32 encoding of ...". `IT`, `TBB`, `TBH`
//! have no A32 encoding.
//!
//! The crate performs no register allocation, label handling or relocation
//! bookkeeping: callers pass already-resolved registers and immediates.

#![no_std]

mod imm;
mod regs;

pub mod bits;
pub mod branch;
pub mod div;
pub mod dp;
pub mod dsp;
pub mod ext;
pub mod mem;
pub mod mov;
pub mod mul;
pub mod parallel;
pub mod sat;
pub mod sync;
pub mod vfp;

pub use imm::{
    decode_modified_imm, decode_thumb_modified_imm, encodable, encode_modified_imm,
    encode_thumb_modified_imm,
};
pub use regs::{Cond, DReg, FReg, Gpr, SReg};

/// The instruction set (encoding) to produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 32-bit Arm instructions (every instruction is one little-endian word).
    A32,
    /// Thumb-2 instructions (one or two little-endian halfwords).
    T32,
}

/// A destination for encoded instructions.
pub trait CodeSink {
    /// Append a 32-bit word (little-endian) -- an A32 instruction.
    fn put4(&mut self, word: u32);
    /// Append a 16-bit halfword (little-endian) -- a T32 instruction half.
    fn put2(&mut self, half: u16);
}

/// The result of encoding one instruction in Thumb-2 (T32): either a single
/// 16-bit halfword or a 32-bit "wide" instruction (two halfwords).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thumb {
    /// A 16-bit (narrow) instruction.
    Narrow(u16),
    /// A 32-bit (wide) instruction, `(first halfword << 16) | second halfword`.
    /// The first (high) halfword is emitted first.
    Wide(u32),
}

impl Thumb {
    /// The size of the encoding in bytes (2 or 4).
    pub fn size(self) -> u32 {
        match self {
            Thumb::Narrow(_) => 2,
            Thumb::Wide(_) => 4,
        }
    }

    /// Write the instruction to `sink`, first halfword first.
    pub fn emit(self, sink: &mut impl CodeSink) {
        match self {
            Thumb::Narrow(h) => sink.put2(h),
            Thumb::Wide(w) => {
                sink.put2((w >> 16) as u16);
                sink.put2(w as u16);
            }
        }
    }
}

/// Implemented by every instruction form, for callers that want to encode
/// generically (the inherent `encode` and `size` methods are equivalent).
pub trait Encode {
    /// Encode this instruction in the given instruction set mode.
    fn encode<S: CodeSink>(&self, mode: Mode, sink: &mut S);
    /// The size in bytes of this instruction in the given mode.
    fn size(&self, mode: Mode) -> u32;
}

// Define the `encode`/`size` plumbing for an instruction form. The form must
// provide `$a32(&self) -> u32` (or `none` if there is no A32 encoding) and
// `$t32(&self) -> Thumb`.
macro_rules! impl_encode {
    ($ty:ident, none, $t32:ident) => {
        impl $ty {
            fn a32_word(&self) -> u32 {
                panic!(concat!("no A32 encoding of ", stringify!($ty)))
            }
            fn thumb(&self) -> $crate::Thumb {
                self.$t32()
            }
        }
        impl_encode!(@common $ty);
    };
    ($ty:ident, $a32:ident, $t32:ident) => {
        impl $ty {
            fn a32_word(&self) -> u32 {
                self.$a32()
            }
            fn thumb(&self) -> $crate::Thumb {
                self.$t32()
            }
        }
        impl_encode!(@common $ty);
    };
    (@common $ty:ident) => {
        impl $crate::Encode for $ty {
            fn encode<S: $crate::CodeSink>(&self, mode: $crate::Mode, sink: &mut S) {
                <$ty>::encode(self, mode, sink)
            }
            fn size(&self, mode: $crate::Mode) -> u32 {
                <$ty>::size(self, mode)
            }
        }

        impl $ty {
            /// Encode this instruction in the given instruction set mode.
            ///
            /// In [`Mode::T32`](crate::Mode::T32) the instruction is emitted
            /// as one or two halfwords, first (high) halfword first; no
            /// condition field exists in T32 (see the crate docs).
            pub fn encode(&self, mode: $crate::Mode, sink: &mut impl $crate::CodeSink) {
                match mode {
                    $crate::Mode::A32 => sink.put4(self.a32_word()),
                    $crate::Mode::T32 => self.thumb().emit(sink),
                }
            }

            /// The size in bytes of this instruction in the given mode.
            pub fn size(&self, mode: $crate::Mode) -> u32 {
                match mode {
                    $crate::Mode::A32 => {
                        let _ = self.a32_word();
                        4
                    }
                    $crate::Mode::T32 => self.thumb().size(),
                }
            }
        }
    };
}
pub(crate) use impl_encode;

/// Assert that a condition is `Al` for a form that cannot carry a condition
/// in T32 (conditional execution there needs an enclosing `IT` block, which is
/// the caller's job).
#[inline]
pub(crate) fn t32_uncond(cond: Cond, what: &str) {
    assert!(
        cond == Cond::Al,
        "T32 {what} cannot be conditional: wrap it in an IT block"
    );
}

/// Pack two halfwords into a wide T32 encoding.
#[inline]
pub(crate) const fn wide(hw1: u32, hw2: u32) -> Thumb {
    Thumb::Wide((hw1 << 16) | (hw2 & 0xffff))
}

/// The "always" condition in the top nibble of an A32 instruction word.
pub(crate) const COND_AL: u32 = 0xe000_0000;

/// A `CodeSink` that records the most recent word; handy for tests and for
/// callers needing the raw encoding of a single A32 instruction.
#[derive(Default, Debug)]
pub struct WordSink {
    /// The last word written with [`CodeSink::put4`].
    pub word: u32,
}

impl CodeSink for WordSink {
    fn put4(&mut self, word: u32) {
        self.word = word;
    }
    fn put2(&mut self, _half: u16) {
        unimplemented!("WordSink only records A32 words")
    }
}

#[cfg(test)]
mod tests;
