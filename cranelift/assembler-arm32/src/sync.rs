//! Synchronization primitives and barriers.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// The width of an exclusive or acquire/release access.
///
/// Byte, halfword, word or doubleword (a register pair `rt`, `rt + 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "self-explanatory sizes")]
pub enum Size {
    Byte,
    Half,
    Word,
    DWord,
}

impl Size {
    /// The size field (bits 22:21) of an exclusive/acquire-release encoding.
    fn bits(self) -> u32 {
        let sz = match self {
            Size::Word => 0b00,
            Size::DWord => 0b01,
            Size::Byte => 0b10,
            Size::Half => 0b11,
        };
        sz << 21
    }
}

/// `ldrex{b,h,d}` / `ldaex{b,h,d} rt, [rn]` -- LDREX, LDREXB, LDREXH, LDREXD,
/// LDAEX, LDAEXB, LDAEXH, LDAEXD, encoding A1 (acquire forms: ARMv8).
///
/// Load exclusive: loads from `[rn]` into `rt` (zero-extended for byte and halfword) and marks
/// the address for exclusive access, so that a later [`StoreEx`] can succeed. The `acquire`
/// form (`ldaex`, ARMv8) additionally has load-acquire ordering.
#[derive(Clone, Copy, Debug)]
pub struct LoadEx {
    /// Use the load-acquire exclusive (`ldaex`) form.
    pub acquire: bool,
    /// The access size.
    pub size: Size,
    /// The destination register.
    pub rt: Gpr,
    /// The address register.
    pub rn: Gpr,
}

impl LoadEx {
    /// encoding A1.
    fn a1(&self) -> u32 {
        assert!(
            self.size != Size::DWord || self.rt.bits() % 2 == 0,
            "A32 ldrexd/ldaexd needs an even first register"
        );
        let base = if self.acquire {
            0x0190_0e9f
        } else {
            0x0190_0f9f
        };
        COND_AL | base | self.size.bits() | (self.rn.bits() << 16) | (self.rt.bits() << 12)
    }
}
impl LoadEx {
    /// encoding T1 (`ldrex` word, offset 0), T1 (`ldrex{b,h,d}`) and
    /// the ARMv8 `ldaex*` forms. `ldrexd`/`ldaexd` load `rt` and `rt + 1`
    /// (the A32 register pairing); they do not exist on ARMv7-M.
    fn t1(&self) -> Thumb {
        let rt = self.rt.bits();
        match (self.acquire, self.size) {
            (false, Size::Word) => wide(0xe850 | self.rn.bits(), (rt << 12) | 0x0f00),
            (false, Size::Byte) => wide(0xe8d0 | self.rn.bits(), (rt << 12) | 0x0f4f),
            (false, Size::Half) => wide(0xe8d0 | self.rn.bits(), (rt << 12) | 0x0f5f),
            (false, Size::DWord) => {
                wide(0xe8d0 | self.rn.bits(), (rt << 12) | ((rt + 1) << 8) | 0x7f)
            }
            (true, size) => {
                let low = match size {
                    Size::Byte => 0xfcf,
                    Size::Half => 0xfdf,
                    Size::Word => 0xfef,
                    Size::DWord => 0xfff,
                };
                let rt2 = if size == Size::DWord {
                    (rt + 1) << 8
                } else {
                    0xf00
                };
                wide(0xe8d0 | self.rn.bits(), (rt << 12) | rt2 | (low & 0xff))
            }
        }
    }
}
impl_encode!(LoadEx, a1, t1);

/// `strex{b,h,d}` / `stlex{b,h,d} rd, rt, [rn]` -- STREX, STREXB, STREXH,
/// STREXD, STLEX, STLEXB, STLEXH, STLEXD, encoding A1 (release forms:
/// ARMv8).
///
/// Store exclusive: stores `rt` to `[rn]` only if the address is still marked exclusive; `rd`
/// receives 0 on success and 1 if the store was not performed. The `release` form (`stlex`,
/// ARMv8) additionally has store-release ordering.
#[derive(Clone, Copy, Debug)]
pub struct StoreEx {
    /// Use the store-release exclusive (`stlex`) form.
    pub release: bool,
    /// The access size.
    pub size: Size,
    /// The status result register.
    pub rd: Gpr,
    /// The value register.
    pub rt: Gpr,
    /// The address register.
    pub rn: Gpr,
}

impl StoreEx {
    /// encoding A1.
    fn a1(&self) -> u32 {
        assert!(
            self.size != Size::DWord || self.rt.bits() % 2 == 0,
            "A32 strexd/stlexd needs an even first register"
        );
        let base = if self.release {
            0x0180_0e90
        } else {
            0x0180_0f90
        };
        COND_AL
            | base
            | self.size.bits()
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | self.rt.bits()
    }
}
impl StoreEx {
    /// encoding T1 (`strex` word, offset 0), T1 (`strex{b,h,d}`) and
    /// the ARMv8 `stlex*` forms. `strexd`/`stlexd` store `rt` and `rt + 1`;
    /// they do not exist on ARMv7-M.
    fn t1(&self) -> Thumb {
        let (rt, rd) = (self.rt.bits(), self.rd.bits());
        if self.release {
            let (mid, op) = match self.size {
                Size::Byte => (0xf00, 0xc0),
                Size::Half => (0xf00, 0xd0),
                Size::Word => (0xf00, 0xe0),
                Size::DWord => ((rt + 1) << 8, 0xf0),
            };
            wide(0xe8c0 | self.rn.bits(), (rt << 12) | mid | op | rd)
        } else {
            match self.size {
                Size::Word => wide(0xe840 | self.rn.bits(), (rt << 12) | (rd << 8)),
                Size::Byte => wide(0xe8c0 | self.rn.bits(), (rt << 12) | 0xf40 | rd),
                Size::Half => wide(0xe8c0 | self.rn.bits(), (rt << 12) | 0xf50 | rd),
                Size::DWord => wide(
                    0xe8c0 | self.rn.bits(),
                    (rt << 12) | ((rt + 1) << 8) | 0x70 | rd,
                ),
            }
        }
    }
}
impl_encode!(StoreEx, a1, t1);

/// `lda{b,h} rt, [rn]` -- LDA, LDAB, LDAH (ARMv8), encoding A1.
///
/// Load-acquire: loads from `[rn]` into `rt` (zero-extended for byte and halfword); later
/// memory accesses cannot be observed before it. ARMv8 only (not ARMv7).
#[derive(Clone, Copy, Debug)]
pub struct Lda {
    /// The access size (byte, half or word).
    pub size: Size,
    /// The destination register.
    pub rt: Gpr,
    /// The address register.
    pub rn: Gpr,
}

impl Lda {
    /// encoding A1.
    fn a1(&self) -> u32 {
        assert!(self.size != Size::DWord, "no LDA of doublewords");
        COND_AL | 0x0190_0c9f | self.size.bits() | (self.rn.bits() << 16) | (self.rt.bits() << 12)
    }
}
impl Lda {
    /// encoding T1 (ARMv8).
    fn t1(&self) -> Thumb {
        wide(
            0xe8d0 | self.rn.bits(),
            (self.rt.bits() << 12) | 0xf8f | self.acq_rel_size(),
        )
    }

    fn acq_rel_size(&self) -> u32 {
        match self.size {
            Size::Byte => 0x00,
            Size::Half => 0x10,
            Size::Word => 0x20,
            Size::DWord => panic!("no LDA of doublewords"),
        }
    }
}
impl_encode!(Lda, a1, t1);

/// `stl{b,h} rt, [rn]` -- STL, STLB, STLH (ARMv8), encoding A1.
///
/// Store-release: stores `rt` to `[rn]`; earlier memory accesses cannot be observed after it.
/// ARMv8 only (not ARMv7).
#[derive(Clone, Copy, Debug)]
pub struct Stl {
    /// The access size (byte, half or word).
    pub size: Size,
    /// The source register.
    pub rt: Gpr,
    /// The address register.
    pub rn: Gpr,
}

impl Stl {
    /// encoding A1.
    fn a1(&self) -> u32 {
        assert!(self.size != Size::DWord, "no STL of doublewords");
        COND_AL | 0x0180_fc90 | self.size.bits() | (self.rn.bits() << 16) | self.rt.bits()
    }
}
impl Stl {
    /// encoding T1 (ARMv8).
    fn t1(&self) -> Thumb {
        let size = match self.size {
            Size::Byte => 0x00,
            Size::Half => 0x10,
            Size::Word => 0x20,
            Size::DWord => panic!("no STL of doublewords"),
        };
        wide(
            0xe8c0 | self.rn.bits(),
            (self.rt.bits() << 12) | 0xf8f | size,
        )
    }
}
impl_encode!(Stl, a1, t1);

/// Barrier and monitor-clearing operations.
///
/// `Dmb` data memory barrier (orders memory accesses), `Dsb` data synchronization barrier
/// (waits for them to complete), `Isb` instruction synchronization barrier (flushes the
/// pipeline), `Clrex` clears the local exclusive monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum BarrierOp {
    Dmb,
    Dsb,
    Isb,
    Clrex,
}

/// `dmb sy` / `dsb sy` / `isb sy` / `clrex` -- DMB, DSB, ISB, CLREX,
/// encoding A1 (full-system option).
///
/// Executes the barrier (`sy` = full system, all access types) or clears the exclusive monitor.
#[derive(Clone, Copy, Debug)]
pub struct Barrier {
    /// The operation.
    pub op: BarrierOp,
}

impl Barrier {
    /// encoding A1.
    fn a1(&self) -> u32 {
        match self.op {
            BarrierOp::Dmb => 0xf57f_f05f,
            BarrierOp::Dsb => 0xf57f_f04f,
            BarrierOp::Isb => 0xf57f_f06f,
            BarrierOp::Clrex => 0xf57f_f01f,
        }
    }
}
impl Barrier {
    /// encoding T1 (`sy` option).
    fn t1(&self) -> Thumb {
        match self.op {
            BarrierOp::Dmb => wide(0xf3bf, 0x8f5f),
            BarrierOp::Dsb => wide(0xf3bf, 0x8f4f),
            BarrierOp::Isb => wide(0xf3bf, 0x8f6f),
            BarrierOp::Clrex => wide(0xf3bf, 0x8f2f),
        }
    }
}
impl_encode!(Barrier, a1, t1);
