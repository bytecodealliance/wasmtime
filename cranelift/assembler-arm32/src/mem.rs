//! Loads and stores.

use crate::{COND_AL, Gpr, Mode, Thumb, impl_encode, wide};

fn sign_and_magnitude(offset: i32) -> (u32, u32) {
    if offset < 0 {
        (0, offset.unsigned_abs())
    } else {
        (1, offset as u32)
    }
}

/// Whether a signed byte offset fits the immediate-offset
/// `ldr`/`str`/`ldrb`/`strb` forms in `mode`: A32 allows +/-4095,
/// T32 only -255..=4095 (the negative range is the 8-bit `T4` form).
pub fn ldr_offset_encodable(offset: i32, mode: Mode) -> bool {
    match mode {
        Mode::A32 => offset.unsigned_abs() < 4096,
        Mode::T32 => (-255..4096).contains(&offset),
    }
}

/// Whether a signed byte offset fits the `ldrh`/`strh`/`ldrsb`/`ldrsh`
/// immediate forms in `mode`: A32 allows +/-255, T32 -255..=4095.
pub fn half_offset_encodable(offset: i32, mode: Mode) -> bool {
    match mode {
        Mode::A32 => offset.unsigned_abs() < 256,
        Mode::T32 => (-255..4096).contains(&offset),
    }
}

/// T32 `LDR`/`STR`/`LDRB`/`STRB`/`LDRH`/... (immediate) wide encodings.
/// `base12` is the first halfword for the positive imm12 form (T3 or T2),
/// `base8` the first halfword of the negative/imm8 form (T4 or T3).
fn t32_mem_imm(base12: u32, base8: u32, rt: Gpr, rn: Gpr, offset: i32) -> Thumb {
    if offset >= 0 {
        assert!(
            offset < 4096,
            "T32 load/store offset out of range: {offset}"
        );
        wide(base12 | rn.bits(), (rt.bits() << 12) | offset as u32)
    } else {
        assert!(
            offset >= -255,
            "T32 load/store negative offset out of range: {offset}"
        );
        // 1 P U W imm8 with P = 1, U = 0, W = 0.
        wide(
            base8 | rn.bits(),
            (rt.bits() << 12) | 0xc00 | offset.unsigned_abs(),
        )
    }
}

/// `ldr{b} rt, [rn, #+/-imm12]` -- LDR/LDRB (immediate, offset),
/// encoding A1; T32 encodings T3/T2 (non-negative offset below 4096) and
/// T4/T3 (negative offset down to -255; see [`ldr_offset_encodable`]).
///
/// Loads a word (or a zero-extended byte) from address `rn + offset` into `rt`;
/// `rn` is not modified.
#[derive(Clone, Copy, Debug)]
pub struct LdrImm {
    /// Load a byte (`ldrb`) instead of a word.
    pub byte: bool,
    /// The destination register.
    pub rt: Gpr,
    /// The base register.
    pub rn: Gpr,
    /// The signed byte offset (magnitude below 4096).
    pub offset: i32,
}

impl LdrImm {
    /// encoding A1.
    fn a1(&self) -> u32 {
        ldr_str_imm(true, self.byte, self.rt, self.rn, self.offset)
    }
}
impl LdrImm {
    /// encodings T3 (`ldr`)/T2 (`ldrb`) and T4/T3 for negative offsets.
    fn t3(&self) -> Thumb {
        let (b12, b8) = if self.byte {
            (0xf890, 0xf810)
        } else {
            (0xf8d0, 0xf850)
        };
        t32_mem_imm(b12, b8, self.rt, self.rn, self.offset)
    }
}
impl_encode!(LdrImm, a1, t3);

/// `str{b} rt, [rn, #+/-imm12]` -- STR/STRB (immediate, offset),
/// encoding A1; T32 as for [`LdrImm`].
///
/// Stores the word (or the low byte) of `rt` to address `rn + offset`;
/// `rn` is not modified.
#[derive(Clone, Copy, Debug)]
pub struct StrImm {
    /// Store a byte (`strb`) instead of a word.
    pub byte: bool,
    /// The source register.
    pub rt: Gpr,
    /// The base register.
    pub rn: Gpr,
    /// The signed byte offset (magnitude below 4096).
    pub offset: i32,
}

impl StrImm {
    /// encoding A1.
    fn a1(&self) -> u32 {
        ldr_str_imm(false, self.byte, self.rt, self.rn, self.offset)
    }
}
impl StrImm {
    /// encodings T3 (`str`)/T2 (`strb`) and T4/T3 for negative offsets.
    fn t3(&self) -> Thumb {
        let (b12, b8) = if self.byte {
            (0xf880, 0xf800)
        } else {
            (0xf8c0, 0xf840)
        };
        t32_mem_imm(b12, b8, self.rt, self.rn, self.offset)
    }
}
impl_encode!(StrImm, a1, t3);

fn ldr_str_imm(load: bool, byte: bool, rt: Gpr, rn: Gpr, offset: i32) -> u32 {
    let (u_bit, mag) = sign_and_magnitude(offset);
    assert!(mag < 4096, "arm32 ldr/str offset out of range: {offset}");
    COND_AL
        | 0x0400_0000
        | (1 << 24) // P = 1 (offset addressing)
        | (u_bit << 23)
        | (u32::from(byte) << 22)
        | (u32::from(load) << 20)
        | (rn.bits() << 16)
        | (rt.bits() << 12)
        | mag
}

/// `ldr{b} rt, [rn, rm{, lsl #shift}]` -- LDR/LDRB (register), encodings A1
/// and T2.
///
/// Loads a word (or a zero-extended byte) from address `rn + (rm << shift)`
/// into `rt`.
#[derive(Clone, Copy, Debug)]
pub struct LdrReg {
    /// Load a byte (`ldrb`) instead of a word.
    pub byte: bool,
    /// The destination register.
    pub rt: Gpr,
    /// The base register.
    pub rn: Gpr,
    /// The (added) index register.
    pub rm: Gpr,
    /// The left shift of `rm`: 0 to 3 (the T32 range; A32 has more).
    pub shift: u8,
}

impl LdrReg {
    /// encoding A1.
    fn a1(&self) -> u32 {
        ldr_str_reg(true, self.byte, self.rt, self.rn, self.rm, self.shift)
    }
}
impl LdrReg {
    /// encoding T2 (`ldr`/`ldrb` register).
    fn t2(&self) -> Thumb {
        let base = if self.byte { 0xf810 } else { 0xf850 };
        debug_assert!(self.shift < 4);
        wide(
            base | self.rn.bits(),
            (self.rt.bits() << 12) | (u32::from(self.shift) << 4) | self.rm.bits(),
        )
    }
}
impl_encode!(LdrReg, a1, t2);

/// `str{b} rt, [rn, rm{, lsl #shift}]` -- STR/STRB (register), encodings A1
/// and T2.
///
/// Stores the word (or the low byte) of `rt` to address `rn + (rm << shift)`.
#[derive(Clone, Copy, Debug)]
pub struct StrReg {
    /// Store a byte (`strb`) instead of a word.
    pub byte: bool,
    /// The source register.
    pub rt: Gpr,
    /// The base register.
    pub rn: Gpr,
    /// The (added) index register.
    pub rm: Gpr,
    /// The left shift of `rm`: 0 to 3 (the T32 range; A32 has more).
    pub shift: u8,
}

impl StrReg {
    /// encoding A1.
    fn a1(&self) -> u32 {
        ldr_str_reg(false, self.byte, self.rt, self.rn, self.rm, self.shift)
    }
}
impl StrReg {
    /// encoding T2 (`str`/`strb` register).
    fn t2(&self) -> Thumb {
        let base = if self.byte { 0xf800 } else { 0xf840 };
        debug_assert!(self.shift < 4);
        wide(
            base | self.rn.bits(),
            (self.rt.bits() << 12) | (u32::from(self.shift) << 4) | self.rm.bits(),
        )
    }
}
impl_encode!(StrReg, a1, t2);

fn ldr_str_reg(load: bool, byte: bool, rt: Gpr, rn: Gpr, rm: Gpr, shift: u8) -> u32 {
    debug_assert!(shift < 4);
    COND_AL
        | 0x0600_0000
        | (1 << 24) // P = 1
        | (1 << 23) // U = 1 (add)
        | (u32::from(byte) << 22)
        | (u32::from(load) << 20)
        | (rn.bits() << 16)
        | (rt.bits() << 12)
        | (u32::from(shift) << 7) // imm5, type LSL
        | rm.bits()
}

/// The halfword / signed-byte load/store flavours of the "extra load/store"
/// instruction class.
///
/// - `Strh`: stores the low halfword of a register.
/// - `Ldrh`: loads a zero-extended halfword.
/// - `Ldrsb`/`Ldrsh`: load a sign-extended byte/halfword.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "standard Arm mnemonics")]
pub enum HalfOp {
    Strh,
    Ldrh,
    Ldrsb,
    Ldrsh,
}

/// `ldrh`/`strh`/`ldrsb`/`ldrsh rt, [rn, #+/-imm8]` -- LDRH/STRH/LDRSB/LDRSH
/// (immediate), encoding A1; T32 encodings T2 (`ldrh`/`strh`) / T1
/// (`ldrsb`/`ldrsh`), or T3/T2 for a negative offset.
///
/// Loads or stores a halfword or signed byte at address `rn + offset`
/// (see [`HalfOp`]); `rn` is not modified.
#[derive(Clone, Copy, Debug)]
pub struct HalfImm {
    /// The operation.
    pub op: HalfOp,
    /// The transfer register.
    pub rt: Gpr,
    /// The base register.
    pub rn: Gpr,
    /// The signed byte offset (magnitude below 256).
    pub offset: i32,
}

impl HalfImm {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (load, s, h) = match self.op {
            HalfOp::Strh => (false, 0, 1),
            HalfOp::Ldrh => (true, 0, 1),
            HalfOp::Ldrsb => (true, 1, 0),
            HalfOp::Ldrsh => (true, 1, 1),
        };
        let (u_bit, mag) = sign_and_magnitude(self.offset);
        assert!(
            mag < 256,
            "arm32 ldrh/strh offset out of range: {}",
            self.offset
        );
        let imm_h = (mag >> 4) & 0xf;
        let imm_l = mag & 0xf;
        COND_AL
            | (1 << 24) // P = 1
            | (u_bit << 23)
            | (1 << 22) // immediate form
            | (u32::from(load) << 20)
            | (self.rn.bits() << 16)
            | (self.rt.bits() << 12)
            | (imm_h << 8)
            | (1 << 7)
            | (s << 6)
            | (h << 5)
            | (1 << 4)
            | imm_l
    }
}
impl HalfImm {
    /// encodings T2 (`ldrh`/`strh`) / T1 (`ldrsb`/`ldrsh`) with a 12-bit
    /// offset, and T3/T2 with a negative 8-bit offset
    /// (see [`half_offset_encodable`]).
    fn t2(&self) -> Thumb {
        let (b12, b8) = match self.op {
            HalfOp::Strh => (0xf8a0, 0xf820),
            HalfOp::Ldrh => (0xf8b0, 0xf830),
            HalfOp::Ldrsb => (0xf990, 0xf910),
            HalfOp::Ldrsh => (0xf9b0, 0xf930),
        };
        t32_mem_imm(b12, b8, self.rt, self.rn, self.offset)
    }
}
impl_encode!(HalfImm, a1, t2);

/// `ldmia`/`stmia rn{!}, {reglist}` -- LDM/STM (increment after),
/// encodings A1 and T2.
///
/// Load/store multiple, increment after: the registers in `reg_list` are
/// transferred to/from consecutive words starting at `rn`, lowest register at
/// the lowest address; with `writeback`, `rn` is advanced past the block.
#[derive(Clone, Copy, Debug)]
pub struct LdmStm {
    /// Load (`ldm`) rather than store (`stm`).
    pub load: bool,
    /// The base register.
    pub rn: Gpr,
    /// Write the final address back to `rn`.
    pub writeback: bool,
    /// Bit `i` set means register `ri` is transferred.
    pub reg_list: u16,
}

impl LdmStm {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let base = if self.load { 0x0890_0000 } else { 0x0880_0000 };
        let wb = if self.writeback { 0x0020_0000 } else { 0 };
        COND_AL | base | wb | (self.rn.bits() << 16) | u32::from(self.reg_list)
    }
}
impl LdmStm {
    /// encoding T2 (`ldm.w`/`stm.w`, increment after).
    /// The register list must hold at least two registers, not `sp`,
    /// not both `lr` and `pc` (load), and not `pc` (store).
    fn t2(&self) -> Thumb {
        let l = self.reg_list;
        assert!(
            l.count_ones() >= 2,
            "T32 LDM/STM needs two or more registers"
        );
        assert!(
            l & (1 << 13) == 0,
            "T32 LDM/STM register list must not contain sp"
        );
        if self.load {
            assert!(l & 0xc000 != 0xc000, "T32 LDM must not load both lr and pc");
        } else {
            assert!(l & (1 << 15) == 0, "T32 STM must not store pc");
        }
        wide(
            0xe880
                | (u32::from(self.writeback) << 5)
                | (u32::from(self.load) << 4)
                | self.rn.bits(),
            u32::from(l),
        )
    }
}
impl_encode!(LdmStm, a1, t2);

/// `push {reglist}` (`stmdb sp!`) -- PUSH, encoding A1; T32 encoding T2, or T3
/// for a single register.
///
/// Stores the registers in `reg_list` to the stack:
/// `sp` is decremented by 4 per register and the registers are stored at
/// ascending addresses, lowest register at the lowest address.
#[derive(Clone, Copy, Debug)]
pub struct Push {
    /// Bit `i` set means register `ri` is pushed.
    pub reg_list: u16,
}

impl Push {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x092d_0000 | u32::from(self.reg_list)
    }
}
impl Push {
    /// encoding T2 (`stmdb sp!`) for two or more registers (not `sp` or `pc`),
    /// or T3 (`str rt, [sp, #-4]!`) for a single register.
    fn t2(&self) -> Thumb {
        let l = self.reg_list;
        assert!(l & 0xa000 == 0, "T32 PUSH must not contain sp or pc");
        match l.count_ones() {
            0 => panic!("T32 PUSH of an empty register list"),
            1 => wide(0xf84d, (u32::from(l.trailing_zeros() as u16) << 12) | 0xd04),
            _ => wide(0xe92d, u32::from(l)),
        }
    }
}
impl_encode!(Push, a1, t2);

/// `pop {reglist}` (`ldmia sp!`) -- POP, encoding A1; T32 encoding T2, or T3
/// for a single register.
///
/// Loads the registers in `reg_list` from the stack
/// and increments `sp` by 4 per register; loading `pc` branches.
#[derive(Clone, Copy, Debug)]
pub struct Pop {
    /// Bit `i` set means register `ri` is popped.
    pub reg_list: u16,
}

impl Pop {
    /// encoding A1.
    fn a1(&self) -> u32 {
        COND_AL | 0x08bd_0000 | u32::from(self.reg_list)
    }
}
impl Pop {
    /// encoding T2 (`ldmia sp!`) for two or more registers (not `sp`,
    /// not both `lr` and `pc`), or T3 (`ldr rt, [sp], #4`) for a single one.
    fn t2(&self) -> Thumb {
        let l = self.reg_list;
        assert!(l & (1 << 13) == 0, "T32 POP must not contain sp");
        assert!(
            l & 0xc000 != 0xc000,
            "T32 POP must not contain both lr and pc"
        );
        match l.count_ones() {
            0 => panic!("T32 POP of an empty register list"),
            1 => wide(0xf85d, (u32::from(l.trailing_zeros() as u16) << 12) | 0xb04),
            _ => wide(0xe8bd, u32::from(l)),
        }
    }
}
impl_encode!(Pop, a1, t2);

/// `ldr rt, [pc, #+/-imm12]` -- LDR (literal), encoding A1 / T2
/// (32-bit).
/// `offset` is the byte offset from the PC base: A32 `target - (address + 8)`,
/// T32 `target - Align(address + 4, 4)`; magnitude below 4096.
///
/// Loads a word from a PC-relative address
/// (the PC base is word-aligned) into `rt`.
#[derive(Clone, Copy, Debug)]
pub struct LdrLit {
    /// The destination register.
    pub rt: Gpr,
    /// The signed byte offset.
    pub offset: i32,
}

impl LdrLit {
    /// encoding A1.
    fn a1(&self) -> u32 {
        let (u, mag) = sign_and_magnitude(self.offset);
        assert!(
            mag < 4096,
            "LDR (literal) offset out of range: {}",
            self.offset
        );
        COND_AL | 0x051f_0000 | (u << 23) | (self.rt.bits() << 12) | mag
    }

    /// encoding T2.
    fn t2(&self) -> Thumb {
        let (u, mag) = sign_and_magnitude(self.offset);
        assert!(
            mag < 4096,
            "LDR (literal) offset out of range: {}",
            self.offset
        );
        wide(0xf85f | (u << 7), (self.rt.bits() << 12) | mag)
    }
}
impl_encode!(LdrLit, a1, t2);
