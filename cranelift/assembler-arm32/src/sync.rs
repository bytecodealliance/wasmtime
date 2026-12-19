//! Synchronization primitives and barriers.

use crate::{COND_AL, Gpr, Thumb, impl_encode, wide};

/// The width of an exclusive access.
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
    /// The size field (bits 22:21) of an exclusive-access encoding.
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

/// `ldrex{b,h,d} rt, [rn]` -- LDREX, LDREXB, LDREXH, LDREXD, encodings A1 and
/// T1.
///
/// Load exclusive: loads from `[rn]` into `rt`
/// (zero-extended for byte and halfword) and marks the address
/// for exclusive access, so that a later [`StoreEx`] can succeed.
#[derive(Clone, Copy, Debug)]
pub struct LoadEx {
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
            "A32 ldrexd needs an even first register"
        );
        COND_AL | 0x0190_0f9f | self.size.bits() | (self.rn.bits() << 16) | (self.rt.bits() << 12)
    }
}
impl LoadEx {
    /// encoding T1 (`ldrex` word, offset 0) and T1 (`ldrex{b,h,d}`).
    /// `ldrexd` loads `rt` and `rt + 1` (the A32 register pairing);
    /// it does not exist on ARMv7-M.
    fn t1(&self) -> Thumb {
        let rt = self.rt.bits();
        match self.size {
            Size::Word => wide(0xe850 | self.rn.bits(), (rt << 12) | 0x0f00),
            Size::Byte => wide(0xe8d0 | self.rn.bits(), (rt << 12) | 0x0f4f),
            Size::Half => wide(0xe8d0 | self.rn.bits(), (rt << 12) | 0x0f5f),
            Size::DWord => wide(0xe8d0 | self.rn.bits(), (rt << 12) | ((rt + 1) << 8) | 0x7f),
        }
    }
}
impl_encode!(LoadEx, a1, t1);

/// `strex{b,h,d} rd, rt, [rn]` -- STREX, STREXB, STREXH, STREXD, encodings A1
/// and T1.
///
/// Store exclusive: stores `rt` to `[rn]` only if the address is still marked
/// exclusive; `rd` receives 0 on success and 1 if the store was not performed.
#[derive(Clone, Copy, Debug)]
pub struct StoreEx {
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
            "A32 strexd needs an even first register"
        );
        COND_AL
            | 0x0180_0f90
            | self.size.bits()
            | (self.rn.bits() << 16)
            | (self.rd.bits() << 12)
            | self.rt.bits()
    }
}
impl StoreEx {
    /// encoding T1 (`strex` word, offset 0) and T1 (`strex{b,h,d}`).
    /// `strexd` stores `rt` and `rt + 1`; it does not exist on ARMv7-M.
    fn t1(&self) -> Thumb {
        let (rt, rd) = (self.rt.bits(), self.rd.bits());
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
impl_encode!(StoreEx, a1, t1);

/// Barrier and monitor-clearing operations.
///
/// - `Dmb`: data memory barrier (orders memory accesses).
/// - `Dsb`: data synchronization barrier (waits for them to complete).
/// - `Isb`: instruction synchronization barrier (flushes the pipeline).
/// - `Clrex`: clears the local exclusive monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum BarrierOp {
    Dmb,
    Dsb,
    Isb,
    Clrex,
}

/// `dmb sy` / `dsb sy` / `isb sy` / `clrex` -- DMB, DSB, ISB, CLREX,
/// encodings A1 and T1 (full-system option).
///
/// Executes the barrier (`sy` = full system, all access types)
/// or clears the exclusive monitor.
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
