//! Encoding tests: each form is assembled and then disassembled with capstone
//! (in ARM mode); the disassembly must match the expected text.

extern crate std;

use crate::bits::*;
use crate::branch::*;
use crate::div::*;
use crate::dp::*;
use crate::dsp::*;
use crate::ext::*;
use crate::mem::*;
use crate::mov::*;
use crate::mul::*;
use crate::parallel::*;
use crate::sat::*;
use crate::sync::*;
use crate::vfp::*;
use crate::*;
use capstone::arch::{self, BuildsCapstone, BuildsCapstoneEndian, BuildsCapstoneExtraMode};
use capstone::{Capstone, Endian};
use std::string::{String, ToString};
use std::vec::Vec;
use std::{format, vec};

/// A sink collecting words.
#[derive(Default)]
struct Words(Vec<u32>, Vec<u16>);

impl CodeSink for Words {
    fn put4(&mut self, word: u32) {
        self.0.push(word);
    }
    fn put2(&mut self, half: u16) {
        self.1.push(half);
    }
}

fn capstone() -> Capstone {
    Capstone::new()
        .arm()
        .mode(arch::arm::ArchMode::Arm)
        .extra_mode([arch::arm::ArchExtraMode::V8].iter().copied())
        .endian(Endian::Little)
        .build()
        .unwrap()
}

macro_rules! define_check {
    ($name:ident) => {
        fn $name(inst: impl Into<Encodable>, expected: &str) {
            let mut sink = Words::default();
            inst.into().encode(&mut sink);
            assert_eq!(sink.0.len(), 1);
            let word = sink.0[0];
            let cs = capstone();
            let insns = cs.disasm_all(&word.to_le_bytes(), 0x1000).unwrap();
            assert_eq!(insns.len(), 1, "{word:#010x} did not disassemble");
            let insn = insns.iter().next().unwrap();
            let text = format!(
                "{} {}",
                insn.mnemonic().unwrap(),
                insn.op_str().unwrap_or("")
            );
            assert_eq!(
                text.trim(),
                expected,
                "encoding {word:#010x} disassembled unexpectedly"
            );
        }
    };
}

/// Type-erased A32 encoding via the public `encode`.
struct Encodable(
    std::boxed::Box<dyn Fn(Mode, &mut Words)>,
    std::boxed::Box<dyn Fn(Mode) -> u32>,
);

impl Encodable {
    fn encode(&self, sink: &mut Words) {
        (self.0)(Mode::A32, sink)
    }
    fn encode_t32(&self, sink: &mut Words) {
        (self.0)(Mode::T32, sink)
    }
    fn size(&self, mode: Mode) -> u32 {
        (self.1)(mode)
    }
}

macro_rules! encodable {
    ($($ty:ident),* $(,)?) => {$(
        impl From<$ty> for Encodable {
            fn from(i: $ty) -> Encodable {
                Encodable(
                    std::boxed::Box::new(move |m, s| i.encode(m, s)),
                    std::boxed::Box::new(move |m| i.size(m)),
                )
            }
        }
    )*};
}
encodable!(
    DpImm,
    DpReg,
    DpRegShiftedReg,
    MovRegCond,
    MovImmCond,
    Nop,
    AddPc,
    Udf,
    Movw,
    Movt,
    B,
    BCond,
    It,
    TableBranch,
    LdrLit,
    Bl,
    Bx,
    Blx,
    LdrImm,
    StrImm,
    LdrReg,
    StrReg,
    HalfImm,
    LdmStm,
    Push,
    Pop,
    Mul,
    Mla,
    Mls,
    Mull,
    Mlal,
    Div,
    BitUnary,
    Bfc,
    Bfi,
    Bfx,
    Pkh,
    Sel,
    Qarith,
    Sat,
    ParallelAddSub,
    Extend,
    ExtendAdd,
    Dsp3,
    Dsp4,
    DspLong,
    LoadEx,
    StoreEx,
    Barrier,
    Vfp3,
    Vfp2,
    Vldr,
    Vstr,
    Vpush,
    Vpop,
    VmovToS,
    VmovFromS,
    VmovToD,
    VmovFromD,
    VmrsApsr,
    Vcmp,
    VcvtF32ToF64,
    VcvtF64ToF32,
    VcvtToInt,
    VcvtFromInt,
    VmovF64Cond,
);

define_check!(check);

fn capstone_t32() -> Capstone {
    Capstone::new()
        .arm()
        .mode(arch::arm::ArchMode::Thumb)
        .extra_mode([arch::arm::ArchExtraMode::V8].iter().copied())
        .endian(Endian::Little)
        .build()
        .unwrap()
}

/// Encode in T32, check the reported size, and compare the Thumb disassembly
/// (halfwords in memory order, first halfword first).
fn ct(inst: impl Into<Encodable>, expected: &str) {
    let inst = inst.into();
    let mut sink = Words::default();
    inst.encode_t32(&mut sink);
    let bytes: Vec<u8> = sink.1.iter().flat_map(|h| h.to_le_bytes()).collect();
    assert_eq!(
        bytes.len() as u32,
        inst.size(Mode::T32),
        "size() disagrees with the emitted bytes for {expected}"
    );
    let cs = capstone_t32();
    let insns = cs.disasm_all(&bytes, 0x1000).unwrap();
    assert_eq!(
        insns.len(),
        1,
        "{:04x?} did not disassemble as one instruction",
        sink.1
    );
    let insn = insns.iter().next().unwrap();
    let text = format!(
        "{} {}",
        insn.mnemonic().unwrap(),
        insn.op_str().unwrap_or("")
    );
    assert_eq!(
        text.trim(),
        expected,
        "encoding {:04x?} disassembled unexpectedly",
        sink.1
    );
}

/// Both-mode size check for a form that exists in A32 too.
fn a32_size_is_4(inst: impl Into<Encodable>) {
    assert_eq!(inst.into().size(Mode::A32), 4);
}

const fn r(n: u8) -> Gpr {
    Gpr(n)
}
const fn s(n: u8) -> FReg {
    FReg::S(SReg(n))
}
const fn d(n: u8) -> FReg {
    FReg::D(DReg(n))
}

#[test]
fn data_processing() {
    for (op, name) in [
        (DpOp::And, "and"),
        (DpOp::Eor, "eor"),
        (DpOp::Sub, "sub"),
        (DpOp::Rsb, "rsb"),
        (DpOp::Add, "add"),
        (DpOp::Adc, "adc"),
        (DpOp::Sbc, "sbc"),
        (DpOp::Rsc, "rsc"),
        (DpOp::Orr, "orr"),
        (DpOp::Bic, "bic"),
    ] {
        check(
            DpReg {
                op,
                s: false,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                shift: Shift::NONE,
            },
            &format!("{name} r1, r2, r3"),
        );
        check(
            DpImm {
                op,
                s: true,
                rd: r(4),
                rn: r(5),
                imm: 0xc000_003f,
            },
            &format!("{name}s r4, r5, #0xc000003f"),
        );
    }
    for (op, name) in [
        (DpOp::Tst, "tst"),
        (DpOp::Teq, "teq"),
        (DpOp::Cmp, "cmp"),
        (DpOp::Cmn, "cmn"),
    ] {
        check(
            DpReg {
                op,
                s: true,
                rd: r(0),
                rn: r(6),
                rm: r(7),
                shift: Shift::NONE,
            },
            &format!("{name} r6, r7"),
        );
        check(
            DpImm {
                op,
                s: true,
                rd: r(0),
                rn: r(6),
                imm: 0,
            },
            &format!("{name} r6, #0"),
        );
    }
    check(
        DpReg {
            op: DpOp::Mov,
            s: false,
            rd: r(8),
            rn: r(0),
            rm: r(9),
            shift: Shift::NONE,
        },
        "mov r8, sb",
    );
    check(
        DpReg {
            op: DpOp::Mvn,
            s: false,
            rd: r(8),
            rn: r(0),
            rm: r(9),
            shift: Shift::NONE,
        },
        "mvn r8, sb",
    );
    check(
        DpImm {
            op: DpOp::Mov,
            s: false,
            rd: r(0),
            rn: r(0),
            imm: 0xff00_0000,
        },
        "mov r0, #0xff000000",
    );
    // `add pc, pc, r2, lsl #2` (jump-table dispatch).
    check(
        DpReg {
            op: DpOp::Add,
            s: false,
            rd: Gpr::PC,
            rn: Gpr::PC,
            rm: r(2),
            shift: Shift {
                kind: ShiftKind::Lsl,
                amount: 2,
            },
        },
        "add pc, pc, r2, lsl #2",
    );
    // Shifts and rrx are `mov` with a shifted operand.
    for (kind, name) in [
        (ShiftKind::Lsl, "lsl"),
        (ShiftKind::Lsr, "lsr"),
        (ShiftKind::Asr, "asr"),
        (ShiftKind::Ror, "ror"),
    ] {
        check(
            DpReg {
                op: DpOp::Mov,
                s: false,
                rd: r(1),
                rn: r(0),
                rm: r(2),
                shift: Shift { kind, amount: 5 },
            },
            &format!("{name} r1, r2, #5"),
        );
        check(
            DpRegShiftedReg {
                op: DpOp::Mov,
                s: false,
                rd: r(1),
                rn: r(0),
                rm: r(2),
                kind,
                rs: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    check(
        DpReg {
            op: DpOp::Mov,
            s: false,
            rd: r(1),
            rn: r(0),
            rm: r(2),
            shift: Shift::RRX,
        },
        "rrx r1, r2",
    );
    check(
        MovRegCond {
            cond: Cond::Lt,
            rd: r(1),
            rm: r(2),
        },
        "movlt r1, r2",
    );
    check(
        MovImmCond {
            cond: Cond::Lt,
            rd: r(1),
            imm: 1,
        },
        "movlt r1, #1",
    );
    check(
        MovImmCond {
            cond: Cond::Al,
            rd: r(1),
            imm: 0,
        },
        "mov r1, #0",
    );
    check(Nop, "nop");
    check(Udf { imm16: 0 }, "udf #0");
    check(Udf { imm16: 0x1234 }, "udf #0x1234");
}

#[test]
fn moves() {
    check(
        Movw {
            rd: r(3),
            imm16: 0xabcd,
        },
        "movw r3, #0xabcd",
    );
    check(
        Movt {
            rd: r(3),
            imm16: 0x1234,
        },
        "movt r3, #0x1234",
    );
}

#[test]
fn branches() {
    check(B { offset: 16 }, "b #0x1018");
    check(Bl { offset: 0 }, "bl #0x1008");
    check(
        BCond {
            cond: Cond::Ne,
            offset: 4,
        },
        "bne #0x100c",
    );
    check(
        BCond {
            cond: Cond::Hs,
            offset: 0,
        },
        "bhs #0x1008",
    );
    check(Bx { rm: Gpr::LR }, "bx lr");
    check(AddPc { rd: r(12) }, "add ip, ip, pc");
    check(AddPc { rd: r(0) }, "add r0, r0, pc");
    check(Blx { rm: r(4) }, "blx r4");
}

#[test]
fn loads_and_stores() {
    for (byte, ldr, str) in [(false, "ldr", "str"), (true, "ldrb", "strb")] {
        check(
            LdrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: 8,
            },
            &format!("{ldr} r1, [r2, #8]"),
        );
        check(
            LdrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: -4,
            },
            &format!("{ldr} r1, [r2, #-4]"),
        );
        check(
            StrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: 4095,
            },
            &format!("{str} r1, [r2, #0xfff]"),
        );
        check(
            LdrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift: 0,
            },
            &format!("{ldr} r1, [r2, r3]"),
        );
        check(
            StrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift: 0,
            },
            &format!("{str} r1, [r2, r3]"),
        );
    }
    check(
        LdrImm {
            byte: false,
            rt: r(0),
            rn: Gpr::PC,
            offset: 0,
        },
        "ldr r0, [pc]",
    );
    for (op, text) in [
        (HalfOp::Strh, "strh r1, [r2, #6]"),
        (HalfOp::Ldrh, "ldrh r1, [r2, #6]"),
        (HalfOp::Ldrsb, "ldrsb r1, [r2, #6]"),
        (HalfOp::Ldrsh, "ldrsh r1, [r2, #6]"),
    ] {
        check(
            HalfImm {
                op,
                rt: r(1),
                rn: r(2),
                offset: 6,
            },
            text,
        );
    }
    check(
        HalfImm {
            op: HalfOp::Ldrh,
            rt: r(1),
            rn: r(2),
            offset: -255,
        },
        "ldrh r1, [r2, #-0xff]",
    );
    check(
        LdmStm {
            load: true,
            rn: r(0),
            writeback: true,
            reg_list: 0b110,
        },
        "ldm r0!, {r1, r2}",
    );
    check(
        LdmStm {
            load: false,
            rn: r(0),
            writeback: false,
            reg_list: 0b110,
        },
        "stm r0, {r1, r2}",
    );
    check(
        Push { reg_list: 0x4ff0 },
        "push {r4, r5, r6, r7, r8, sb, sl, fp, lr}",
    );
    check(Pop { reg_list: 0x8010 }, "pop {r4, pc}");
}

#[test]
fn multiplies() {
    check(
        Mul {
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "mul r1, r2, r3",
    );
    check(
        Mla {
            rd: r(1),
            rn: r(2),
            rm: r(3),
            ra: r(4),
        },
        "mla r1, r2, r3, r4",
    );
    check(
        Mls {
            rd: r(1),
            rn: r(2),
            rm: r(3),
            ra: r(4),
        },
        "mls r1, r2, r3, r4",
    );
    for (signed, name) in [(false, "umull"), (true, "smull")] {
        check(
            Mull {
                signed,
                rd_lo: r(1),
                rd_hi: r(2),
                rn: r(3),
                rm: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
    for (signed, name) in [(false, "umlal"), (true, "smlal")] {
        check(
            Mlal {
                signed,
                rd_lo: r(1),
                rd_hi: r(2),
                rn: r(3),
                rm: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
    check(
        Div {
            signed: true,
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "sdiv r1, r2, r3",
    );
    check(
        Div {
            signed: false,
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "udiv r1, r2, r3",
    );
}

#[test]
fn bit_manipulation() {
    for (op, name) in [
        (BitOp::Clz, "clz"),
        (BitOp::Rev, "rev"),
        (BitOp::Rev16, "rev16"),
        (BitOp::Rbit, "rbit"),
        (BitOp::Revsh, "revsh"),
    ] {
        check(
            BitUnary {
                op,
                rd: r(1),
                rm: r(2),
            },
            &format!("{name} r1, r2"),
        );
    }
    check(
        Bfc {
            rd: r(1),
            lsb: 4,
            width: 8,
        },
        "bfc r1, #4, #8",
    );
    check(
        Bfi {
            rd: r(1),
            rn: r(2),
            lsb: 4,
            width: 8,
        },
        "bfi r1, r2, #4, #8",
    );
    check(
        Bfx {
            op: BfxOp::Sbfx,
            rd: r(1),
            rn: r(2),
            lsb: 3,
            width: 5,
        },
        "sbfx r1, r2, #3, #5",
    );
    check(
        Bfx {
            op: BfxOp::Ubfx,
            rd: r(1),
            rn: r(2),
            lsb: 3,
            width: 5,
        },
        "ubfx r1, r2, #3, #5",
    );
    check(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 0,
        },
        "pkhbt r1, r2, r3",
    );
    check(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 16,
        },
        "pkhbt r1, r2, r3, lsl #0x10",
    );
    check(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 31,
        },
        "pkhbt r1, r2, r3, lsl #0x1f",
    );
    check(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 0,
        },
        "pkhtb r1, r2, r3, asr #0x20",
    );
    check(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 16,
        },
        "pkhtb r1, r2, r3, asr #0x10",
    );
    check(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 1,
        },
        "pkhtb r1, r2, r3, asr #1",
    );
    check(
        Sel {
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "sel r1, r2, r3",
    );
}

#[test]
fn saturating() {
    for (op, name) in [
        (QOp::Qadd, "qadd"),
        (QOp::Qsub, "qsub"),
        (QOp::Qdadd, "qdadd"),
        (QOp::Qdsub, "qdsub"),
    ] {
        check(
            Qarith {
                op,
                rd: r(1),
                rm: r(2),
                rn: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    check(
        Sat {
            op: SatOp::Ssat,
            rd: r(1),
            sat_bits: 8,
            rm: r(2),
            shift: Shift::NONE,
        },
        "ssat r1, #8, r2",
    );
    check(
        Sat {
            op: SatOp::Usat,
            rd: r(1),
            sat_bits: 8,
            rm: r(2),
            shift: Shift::NONE,
        },
        "usat r1, #8, r2",
    );
    check(
        Sat {
            op: SatOp::Ssat16,
            rd: r(1),
            sat_bits: 8,
            rm: r(2),
            shift: Shift::NONE,
        },
        "ssat16 r1, #8, r2",
    );
    check(
        Sat {
            op: SatOp::Usat16,
            rd: r(1),
            sat_bits: 8,
            rm: r(2),
            shift: Shift::NONE,
        },
        "usat16 r1, #8, r2",
    );
}

#[test]
fn parallel() {
    use ParOp::*;
    let all = [
        (Sadd16, "sadd16"),
        (Sasx, "sasx"),
        (Ssax, "ssax"),
        (Ssub16, "ssub16"),
        (Sadd8, "sadd8"),
        (Ssub8, "ssub8"),
        (Qadd16, "qadd16"),
        (Qasx, "qasx"),
        (Qsax, "qsax"),
        (Qsub16, "qsub16"),
        (Qadd8, "qadd8"),
        (Qsub8, "qsub8"),
        (Shadd16, "shadd16"),
        (Shasx, "shasx"),
        (Shsax, "shsax"),
        (Shsub16, "shsub16"),
        (Shadd8, "shadd8"),
        (Shsub8, "shsub8"),
        (Uadd16, "uadd16"),
        (Uasx, "uasx"),
        (Usax, "usax"),
        (Usub16, "usub16"),
        (Uadd8, "uadd8"),
        (Usub8, "usub8"),
        (Uqadd16, "uqadd16"),
        (Uqasx, "uqasx"),
        (Uqsax, "uqsax"),
        (Uqsub16, "uqsub16"),
        (Uqadd8, "uqadd8"),
        (Uqsub8, "uqsub8"),
        (Uhadd16, "uhadd16"),
        (Uhasx, "uhasx"),
        (Uhsax, "uhsax"),
        (Uhsub16, "uhsub16"),
        (Uhadd8, "uhadd8"),
        (Uhsub8, "uhsub8"),
    ];
    assert_eq!(all.len(), 36);
    for (op, name) in all {
        check(
            ParallelAddSub {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
}

#[test]
fn extends() {
    for (op, name) in [
        (ExtOp::Sxtb, "sxtb"),
        (ExtOp::Sxth, "sxth"),
        (ExtOp::Uxtb, "uxtb"),
        (ExtOp::Uxth, "uxth"),
        (ExtOp::Sxtb16, "sxtb16"),
        (ExtOp::Uxtb16, "uxtb16"),
    ] {
        check(
            Extend {
                op,
                rd: r(1),
                rm: r(2),
                rotation: 0,
            },
            &format!("{name} r1, r2"),
        );
    }
    for (op, name) in [
        (ExtAddOp::Sxtab, "sxtab"),
        (ExtAddOp::Sxtah, "sxtah"),
        (ExtAddOp::Sxtab16, "sxtab16"),
        (ExtAddOp::Uxtab, "uxtab"),
        (ExtAddOp::Uxtah, "uxtah"),
        (ExtAddOp::Uxtab16, "uxtab16"),
    ] {
        check(
            ExtendAdd {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                rotation: 0,
            },
            &format!("{name} r1, r2, r3"),
        );
    }
}

#[test]
fn dsp() {
    for (op, name) in [
        (Dsp3Op::Smulbb, "smulbb"),
        (Dsp3Op::Smulbt, "smulbt"),
        (Dsp3Op::Smultb, "smultb"),
        (Dsp3Op::Smultt, "smultt"),
        (Dsp3Op::Smulwb, "smulwb"),
        (Dsp3Op::Smulwt, "smulwt"),
        (Dsp3Op::Smmul, "smmul"),
        (Dsp3Op::Smuad, "smuad"),
        (Dsp3Op::Smusd, "smusd"),
    ] {
        check(
            Dsp3 {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    for (op, name) in [
        (Dsp4Op::Smlabb, "smlabb"),
        (Dsp4Op::Smlabt, "smlabt"),
        (Dsp4Op::Smlatb, "smlatb"),
        (Dsp4Op::Smlatt, "smlatt"),
        (Dsp4Op::Smlawb, "smlawb"),
        (Dsp4Op::Smlawt, "smlawt"),
        (Dsp4Op::Smmla, "smmla"),
        (Dsp4Op::Smmls, "smmls"),
        (Dsp4Op::Smlad, "smlad"),
        (Dsp4Op::Smlsd, "smlsd"),
    ] {
        check(
            Dsp4 {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                ra: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
    for (op, name) in [
        (DspLongOp::Smlalbb, "smlalbb"),
        (DspLongOp::Smlalbt, "smlalbt"),
        (DspLongOp::Smlaltb, "smlaltb"),
        (DspLongOp::Smlaltt, "smlaltt"),
        (DspLongOp::Smlald, "smlald"),
        (DspLongOp::Smlsld, "smlsld"),
        (DspLongOp::Umaal, "umaal"),
    ] {
        check(
            DspLong {
                op,
                rd_lo: r(1),
                rd_hi: r(2),
                rn: r(3),
                rm: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
}

#[test]
fn synchronization() {
    for (size, sfx) in [
        (Size::Byte, "b"),
        (Size::Half, "h"),
        (Size::Word, ""),
        (Size::DWord, "d"),
    ] {
        let (t, t2) = if size == Size::DWord {
            (r(2), ", r3")
        } else {
            (r(2), "")
        };
        check(
            LoadEx {
                size,
                rt: t,
                rn: r(1),
            },
            &format!("ldrex{sfx} r2{t2}, [r1]"),
        );
        check(
            StoreEx {
                size,
                rd: r(4),
                rt: t,
                rn: r(1),
            },
            &format!("strex{sfx} r4, r2{t2}, [r1]"),
        );
    }
    check(Barrier { op: BarrierOp::Dmb }, "dmb sy");
    check(Barrier { op: BarrierOp::Dsb }, "dsb sy");
    check(Barrier { op: BarrierOp::Isb }, "isb sy");
    check(
        Barrier {
            op: BarrierOp::Clrex,
        },
        "clrex",
    );
}

#[test]
fn vfp() {
    for (op, name) in [
        (Vfp3Op::Vadd, "vadd"),
        (Vfp3Op::Vsub, "vsub"),
        (Vfp3Op::Vmul, "vmul"),
        (Vfp3Op::Vdiv, "vdiv"),
    ] {
        check(
            Vfp3 {
                op,
                d: s(1),
                n: s(2),
                m: s(31),
            },
            &format!("{name}.f32 s1, s2, s31"),
        );
        check(
            Vfp3 {
                op,
                d: d(1),
                n: d(2),
                m: d(31),
            },
            &format!("{name}.f64 d1, d2, d31"),
        );
    }
    for (op, name) in [
        (Vfp2Op::Vmov, "vmov"),
        (Vfp2Op::Vneg, "vneg"),
        (Vfp2Op::Vabs, "vabs"),
        (Vfp2Op::Vsqrt, "vsqrt"),
    ] {
        check(
            Vfp2 {
                op,
                d: s(3),
                m: s(4),
            },
            &format!("{name}.f32 s3, s4"),
        );
        check(
            Vfp2 {
                op,
                d: d(3),
                m: d(20),
            },
            &format!("{name}.f64 d3, d20"),
        );
    }
    check(
        Vldr {
            d: s(5),
            rn: r(1),
            offset: 8,
        },
        "vldr s5, [r1, #8]",
    );
    check(
        Vldr {
            d: d(5),
            rn: r(1),
            offset: -8,
        },
        "vldr d5, [r1, #-8]",
    );
    check(
        Vstr {
            d: s(5),
            rn: r(1),
            offset: 1020,
        },
        "vstr s5, [r1, #0x3fc]",
    );
    check(
        Vstr {
            d: d(5),
            rn: r(1),
            offset: 0,
        },
        "vstr d5, [r1]",
    );
    check(
        Vpush {
            first: DReg(8),
            count: 8,
        },
        "vpush {d8, d9, d10, d11, d12, d13, d14, d15}",
    );
    check(
        Vpop {
            first: DReg(8),
            count: 1,
        },
        "vpop {d8}",
    );
    check(
        Vpush {
            first: DReg(0),
            count: 16,
        },
        "vpush {d0, d1, d2, d3, d4, d5, d6, d7, d8, d9, d10, d11, d12, d13, d14, d15}",
    );
    check(
        VmovToS {
            sn: SReg(3),
            rt: r(2),
        },
        "vmov s3, r2",
    );
    check(
        VmovFromS {
            rt: r(2),
            sn: SReg(3),
        },
        "vmov r2, s3",
    );
    check(
        VmovToD {
            dm: DReg(3),
            rt: r(1),
            rt2: r(2),
        },
        "vmov d3, r1, r2",
    );
    check(
        VmovFromD {
            rt: r(1),
            rt2: r(2),
            dm: DReg(3),
        },
        "vmov r1, r2, d3",
    );
    check(VmrsApsr, "vmrs apsr_nzcv, fpscr");
    check(Vcmp { d: s(1), m: s(2) }, "vcmp.f32 s1, s2");
    check(Vcmp { d: d(1), m: d(2) }, "vcmp.f64 d1, d2");
    check(
        VcvtF32ToF64 {
            d: DReg(1),
            m: SReg(3),
        },
        "vcvt.f64.f32 d1, s3",
    );
    check(
        VcvtF64ToF32 {
            d: SReg(1),
            m: DReg(3),
        },
        "vcvt.f32.f64 s1, d3",
    );
    for (signed, sfx) in [(true, "s32"), (false, "u32")] {
        check(
            VcvtToInt {
                signed,
                d: SReg(1),
                m: s(2),
            },
            &format!("vcvt.{sfx}.f32 s1, s2"),
        );
        check(
            VcvtToInt {
                signed,
                d: SReg(1),
                m: d(2),
            },
            &format!("vcvt.{sfx}.f64 s1, d2"),
        );
        check(
            VcvtFromInt {
                signed,
                d: s(1),
                m: SReg(2),
            },
            &format!("vcvt.f32.{sfx} s1, s2"),
        );
        check(
            VcvtFromInt {
                signed,
                d: d(1),
                m: SReg(2),
            },
            &format!("vcvt.f64.{sfx} d1, s2"),
        );
    }
    check(
        VmovF64Cond {
            cond: Cond::Eq,
            d: DReg(1),
            m: DReg(2),
        },
        "vmoveq.f64 d1, d2",
    );
}

#[test]
fn modified_immediates() {
    assert_eq!(encode_modified_imm(0xff), Some(0xff));
    assert_eq!(encode_modified_imm(0xff00_0000), Some(0x4ff));
    assert_eq!(encode_modified_imm(0x101), None);
    for v in [0u32, 1, 0xff, 0x3fc, 0xf000_000f, 0x8000_0000] {
        let enc = encode_modified_imm(v).unwrap();
        assert_eq!(decode_modified_imm(enc), v);
    }
}

#[test]
fn word_sink() {
    let mut sink = WordSink::default();
    Bx { rm: Gpr::LR }.encode(Mode::A32, &mut sink);
    assert_eq!(sink.word, 0xe12f_ff1e);
    let _ = (String::new(), vec![0u8], 0.to_string());
}

// ---------------------------------------------------------------------------
// T32 (Thumb-2) tests.
// ---------------------------------------------------------------------------

fn dpimm(op: DpOp, s: bool, rd: u8, rn: u8, imm: u32) -> DpImm {
    DpImm {
        op,
        s,
        rd: r(rd),
        rn: r(rn),
        imm,
    }
}

fn dpreg(op: DpOp, s: bool, rd: u8, rn: u8, rm: u8, shift: Shift) -> DpReg {
    DpReg {
        op,
        s,
        rd: r(rd),
        rn: r(rn),
        rm: r(rm),
        shift,
    }
}

#[test]
fn t32_data_processing() {
    for (op, name) in [
        (DpOp::And, "and"),
        (DpOp::Eor, "eor"),
        (DpOp::Sub, "sub"),
        (DpOp::Rsb, "rsb"),
        (DpOp::Add, "add"),
        (DpOp::Adc, "adc"),
        (DpOp::Sbc, "sbc"),
        (DpOp::Orr, "orr"),
        (DpOp::Bic, "bic"),
    ] {
        // Capstone prints `.w` only where a narrow form would also exist.
        let w = if op == DpOp::Rsb { "" } else { ".w" };
        let logical = matches!(op, DpOp::And | DpOp::Bic | DpOp::Orr | DpOp::Eor);
        let big = if logical {
            "#0xff000000"
        } else {
            "#-0x1000000"
        };
        let wi = if matches!(op, DpOp::Add | DpOp::Sub | DpOp::Rsb) {
            ".w"
        } else {
            ""
        };
        ct(
            dpreg(op, false, 1, 2, 3, Shift::NONE),
            &format!("{name}{w} r1, r2, r3"),
        );
        ct(
            dpreg(op, true, 8, 9, 12, Shift::NONE),
            &format!("{name}s{w} r8, sb, ip"),
        );
        ct(
            dpreg(
                op,
                false,
                1,
                2,
                3,
                Shift {
                    kind: ShiftKind::Lsr,
                    amount: 5,
                },
            ),
            &format!("{name}{w} r1, r2, r3, lsr #5"),
        );
        ct(
            dpimm(op, true, 4, 5, 0x00ab_00ab),
            &format!("{name}s{wi} r4, r5, #0xab00ab"),
        );
        ct(
            dpimm(op, false, 10, 12, 0xff00_0000),
            &format!("{name}{wi} sl, ip, {big}"),
        );
    }
    for (op, name) in [
        (DpOp::Tst, "tst"),
        (DpOp::Teq, "teq"),
        (DpOp::Cmp, "cmp"),
        (DpOp::Cmn, "cmn"),
    ] {
        ct(
            dpreg(op, true, 0, 6, 7, Shift::NONE),
            &format!("{name}.w r6, r7"),
        );
        ct(
            dpreg(
                op,
                true,
                0,
                6,
                7,
                Shift {
                    kind: ShiftKind::Asr,
                    amount: 31,
                },
            ),
            &format!("{name}.w r6, r7, asr #31"),
        );
        ct(
            dpimm(op, true, 0, 6, 0x4400_0000),
            &format!("{name}.w r6, #0x44000000"),
        );
        ct(
            dpimm(op, true, 0, 14, 0xabab_abab),
            &format!("{name}.w lr, #-0x54545455"),
        );
    }
    ct(dpreg(DpOp::Mov, false, 8, 0, 9, Shift::NONE), "mov r8, sb");
    ct(dpreg(DpOp::Mov, false, 13, 0, 3, Shift::NONE), "mov sp, r3");
    ct(
        dpreg(DpOp::Mov, true, 1, 0, 3, Shift::NONE),
        "movs.w r1, r3",
    );
    ct(
        dpreg(DpOp::Mvn, false, 8, 0, 9, Shift::NONE),
        "mvn.w r8, sb",
    );
    ct(
        dpreg(
            DpOp::Mvn,
            true,
            1,
            0,
            2,
            Shift {
                kind: ShiftKind::Ror,
                amount: 7,
            },
        ),
        "mvns.w r1, r2, ror #7",
    );
    ct(
        dpimm(DpOp::Mov, false, 0, 0, 0xff00_0000),
        "mov.w r0, #-0x1000000",
    );
    ct(
        dpimm(DpOp::Mov, true, 11, 0, 0x0101_0101),
        "movs.w fp, #0x1010101",
    );
    ct(
        dpimm(DpOp::Mvn, false, 3, 0, 0xab00_ab00),
        "mvn r3, #0xab00ab00",
    );
    ct(dpimm(DpOp::Mov, false, 3, 0, 0), "mov.w r3, #0");
    // Shifts and rrx are `mov` with a shifted operand.
    for (kind, name) in [
        (ShiftKind::Lsl, "lsl"),
        (ShiftKind::Lsr, "lsr"),
        (ShiftKind::Asr, "asr"),
        (ShiftKind::Ror, "ror"),
    ] {
        ct(
            dpreg(DpOp::Mov, false, 1, 0, 2, Shift { kind, amount: 3 }),
            &format!("{name}.w r1, r2, #3"),
        );
        ct(
            DpRegShiftedReg {
                op: DpOp::Mov,
                s: false,
                rd: r(8),
                rn: r(0),
                rm: r(9),
                kind,
                rs: r(10),
            },
            &format!("{name}.w r8, sb, sl"),
        );
        ct(
            DpRegShiftedReg {
                op: DpOp::Mov,
                s: true,
                rd: r(1),
                rn: r(0),
                rm: r(2),
                kind,
                rs: r(3),
            },
            &format!("{name}s.w r1, r2, r3"),
        );
    }
    ct(dpreg(DpOp::Mov, false, 1, 0, 2, Shift::RRX), "rrx r1, r2");
    ct(
        dpreg(
            DpOp::Mov,
            true,
            1,
            0,
            2,
            Shift {
                kind: ShiftKind::Lsr,
                amount: 0,
            },
        ),
        "lsrs.w r1, r2, #0x20",
    );
    // ADDW/SUBW fall back for plain 12-bit immediates.
    ct(dpimm(DpOp::Add, false, 1, 2, 0xfff), "addw r1, r2, #0xfff");
    ct(
        dpimm(DpOp::Sub, false, 13, 13, 0x101),
        "subw sp, sp, #0x101",
    );
    ct(
        dpimm(DpOp::Add, false, 13, 13, 0x100),
        "add.w sp, sp, #0x100",
    );
    assert!(dpimm(DpOp::Add, false, 1, 2, 0xfff).can_encode(Mode::T32));
    assert!(!dpimm(DpOp::Add, true, 1, 2, 0xfff).can_encode(Mode::T32));
    assert!(!dpimm(DpOp::Add, false, 1, 2, 0x1001).can_encode(Mode::T32));
    ct(Nop, "nop.w");
    ct(Udf { imm16: 0 }, "udf #0");
    ct(Udf { imm16: 0xff }, "udf #0xff");
    ct(Udf { imm16: 0x1234 }, "udf.w #0x1234");
    ct(
        MovRegCond {
            cond: Cond::Al,
            rd: r(4),
            rm: r(12),
        },
        "mov r4, ip",
    );
    let movi = |rd, imm| MovImmCond {
        cond: Cond::Al,
        rd: r(rd),
        imm,
    };
    ct(movi(1, 1), "mov.w r1, #1");
    ct(movi(9, 0xff), "mov.w sb, #0xff");
}

#[test]
#[should_panic(expected = "no T32 encoding of RSC")]
fn t32_rsc_reg_panics() {
    ct(dpreg(DpOp::Rsc, false, 1, 2, 3, Shift::NONE), "");
}

#[test]
#[should_panic(expected = "no T32 encoding of RSC")]
fn t32_rsc_imm_panics() {
    ct(dpimm(DpOp::Rsc, false, 1, 2, 3), "");
}

#[test]
#[should_panic(expected = "no T32 encoding of DpRegShiftedReg")]
fn t32_reg_shifted_reg_add_panics() {
    ct(
        DpRegShiftedReg {
            op: DpOp::Add,
            s: false,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            kind: ShiftKind::Lsl,
            rs: r(4),
        },
        "",
    );
}

#[test]
#[should_panic(expected = "cannot be conditional")]
fn t32_conditional_mov_panics() {
    ct(
        MovRegCond {
            cond: Cond::Eq,
            rd: r(4),
            rm: r(5),
        },
        "",
    );
}

#[test]
fn t32_moves() {
    ct(
        Movw {
            rd: r(3),
            imm16: 0xabcd,
        },
        "movw r3, #0xabcd",
    );
    ct(
        Movw {
            rd: r(12),
            imm16: 0xffff,
        },
        "movw ip, #0xffff",
    );
    ct(Movw { rd: r(0), imm16: 0 }, "movw r0, #0");
    ct(
        Movt {
            rd: r(3),
            imm16: 0x1234,
        },
        "movt r3, #0x1234",
    );
    ct(
        Movt {
            rd: r(11),
            imm16: 0xf8f8,
        },
        "movt fp, #0xf8f8",
    );
}

#[test]
fn t32_branches() {
    // Offsets are relative to address + 4; capstone prints absolute targets
    // for a base address of 0x1000.
    ct(B { offset: 0 }, "b.w #0x1004");
    ct(B { offset: 0x100 }, "b.w #0x1104");
    ct(B { offset: -4 }, "b.w #0x1000");
    ct(B { offset: -2 }, "b.w #0x1002");
    ct(
        B {
            offset: (1 << 24) - 2,
        },
        &format!("b.w #{:#x}", 0x1004 + (1 << 24) - 2),
    );
    ct(
        B { offset: -(1 << 24) },
        &format!("b.w #{:#x}", 0x1004 - (1 << 24)),
    );
    // Exercise all of S, I1, I2 combinations.
    for off in [
        0x40_0000, -0x40_0000, 0x80_0000, -0x80_0000, 0xc0_0000, -0xc0_0000, 0x12_3456, -0x12_3456,
    ] {
        ct(B { offset: off }, &format!("b.w #{:#x}", 0x1004 + off));
        ct(Bl { offset: off }, &format!("bl #{:#x}", 0x1004 + off));
    }
    ct(Bl { offset: 0 }, "bl #0x1004");
    ct(
        Bl {
            offset: (1 << 24) - 2,
        },
        &format!("bl #{:#x}", 0x1004 + (1 << 24) - 2),
    );
    ct(
        Bl { offset: -(1 << 24) },
        &format!("bl #{:#x}", 0x1004 - (1 << 24)),
    );
    for (cond, name) in [
        (Cond::Eq, "beq.w"),
        (Cond::Ne, "bne.w"),
        (Cond::Hs, "bhs.w"),
        (Cond::Lo, "blo.w"),
        (Cond::Mi, "bmi.w"),
        (Cond::Pl, "bpl.w"),
        (Cond::Vs, "bvs.w"),
        (Cond::Vc, "bvc.w"),
        (Cond::Hi, "bhi.w"),
        (Cond::Ls, "bls.w"),
        (Cond::Ge, "bge.w"),
        (Cond::Lt, "blt.w"),
        (Cond::Gt, "bgt.w"),
        (Cond::Le, "ble.w"),
    ] {
        ct(BCond { cond, offset: 0x20 }, &format!("{name} #0x1024"));
    }
    for off in [
        0, 2, -2, 0x7_fffe, -0x8_0000, 0xf_fffe, -0x10_0000, 0x5_5554, -0x5_5554, 0x8_0000,
        -0x8_0002,
    ] {
        ct(
            BCond {
                cond: Cond::Ne,
                offset: off,
            },
            &format!("bne.w #{:#x}", 0x1004 + off),
        );
    }
    ct(Bx { rm: Gpr::LR }, "bx lr");
    ct(Bx { rm: r(12) }, "bx ip");
    ct(AddPc { rd: r(12) }, "add ip, pc");
    ct(AddPc { rd: r(0) }, "add r0, pc");
    ct(AddPc { rd: r(9) }, "add sb, pc");
    ct(Blx { rm: r(4) }, "blx r4");
    ct(Blx { rm: r(12) }, "blx ip");
    for (it, name) in [
        (It::new(Cond::Eq), "it eq"),
        (It::new(Cond::Ne), "it ne"),
        (It::new(Cond::Le), "it le"),
        (It::itt(Cond::Eq), "itt eq"),
        (It::itt(Cond::Ne), "itt ne"),
        (It::ite(Cond::Eq), "ite eq"),
        (It::ite(Cond::Ne), "ite ne"),
        (It::ite(Cond::Ge), "ite ge"),
        (It::ite(Cond::Gt), "ite gt"),
        (It::itt(Cond::Gt), "itt gt"),
    ] {
        ct(it, name);
    }
    assert_eq!(It::ite(Cond::Eq).mask, 0b1100);
    ct(TableBranch::tbb(r(0), r(1)), "tbb [r0, r1]");
    ct(TableBranch::tbb(Gpr::PC, r(12)), "tbb [pc, ip]");
    ct(TableBranch::tbh(r(3), r(4)), "tbh [r3, r4, lsl #1]");
    ct(TableBranch::tbh(Gpr::PC, r(9)), "tbh [pc, sb, lsl #1]");
}

#[test]
#[should_panic(expected = "out of range")]
fn t32_b_range() {
    ct(B { offset: 1 << 24 }, "");
}

#[test]
#[should_panic(expected = "out of range")]
fn t32_bcond_range() {
    ct(
        BCond {
            cond: Cond::Eq,
            offset: 1 << 20,
        },
        "",
    );
}

#[test]
#[should_panic(expected = "no A32 encoding of It")]
fn a32_it_panics() {
    let mut sink = Words::default();
    It::new(Cond::Eq).encode(Mode::A32, &mut sink);
}

#[test]
fn t32_loads_and_stores() {
    for (byte, name) in [(false, "ldr"), (true, "ldrb")] {
        ct(
            LdrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: 0,
            },
            &format!("{name}.w r1, [r2]"),
        );
        ct(
            LdrImm {
                byte,
                rt: r(12),
                rn: r(11),
                offset: 4095,
            },
            &format!("{name}.w ip, [fp, #0xfff]"),
        );
        ct(
            LdrImm {
                byte,
                rt: r(1),
                rn: Gpr::SP,
                offset: -255,
            },
            &format!("{name} r1, [sp, #-0xff]"),
        );
        ct(
            LdrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: -1,
            },
            &format!("{name} r1, [r2, #-0x1]"),
        );
        ct(
            LdrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift: 0,
            },
            &format!("{name}.w r1, [r2, r3]"),
        );
    }
    for (byte, name) in [(false, "str"), (true, "strb")] {
        ct(
            StrImm {
                byte,
                rt: r(1),
                rn: r(2),
                offset: 0,
            },
            &format!("{name}.w r1, [r2]"),
        );
        ct(
            StrImm {
                byte,
                rt: r(12),
                rn: r(11),
                offset: 4095,
            },
            &format!("{name}.w ip, [fp, #0xfff]"),
        );
        ct(
            StrImm {
                byte,
                rt: r(1),
                rn: Gpr::SP,
                offset: -255,
            },
            &format!("{name} r1, [sp, #-0xff]"),
        );
        ct(
            StrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift: 0,
            },
            &format!("{name}.w r1, [r2, r3]"),
        );
    }
    for (op, name) in [
        (HalfOp::Strh, "strh"),
        (HalfOp::Ldrh, "ldrh"),
        (HalfOp::Ldrsb, "ldrsb"),
        (HalfOp::Ldrsh, "ldrsh"),
    ] {
        ct(
            HalfImm {
                op,
                rt: r(1),
                rn: r(2),
                offset: 0,
            },
            &format!("{name}.w r1, [r2]"),
        );
        ct(
            HalfImm {
                op,
                rt: r(9),
                rn: r(10),
                offset: 4095,
            },
            &format!("{name}.w sb, [sl, #0xfff]"),
        );
        ct(
            HalfImm {
                op,
                rt: r(1),
                rn: r(2),
                offset: -255,
            },
            &format!("{name} r1, [r2, #-0xff]"),
        );
    }
    ct(
        LdmStm {
            load: true,
            rn: r(1),
            writeback: false,
            reg_list: 0x0f00,
        },
        "ldm.w r1, {r8, sb, sl, fp}",
    );
    ct(
        LdmStm {
            load: true,
            rn: r(2),
            writeback: true,
            reg_list: 0x8003,
        },
        "ldm.w r2!, {r0, r1, pc}",
    );
    ct(
        LdmStm {
            load: false,
            rn: r(12),
            writeback: true,
            reg_list: 0x4010,
        },
        "stm.w ip!, {r4, lr}",
    );
    ct(
        LdmStm {
            load: false,
            rn: r(1),
            writeback: false,
            reg_list: 0x0006,
        },
        "stm.w r1, {r1, r2}",
    );
    ct(
        Push { reg_list: 0x4ff0 },
        "push.w {r4, r5, r6, r7, r8, sb, sl, fp, lr}",
    );
    ct(Push { reg_list: 0x0030 }, "push.w {r4, r5}");
    ct(Push { reg_list: 1 << 7 }, "str r7, [sp, #-0x4]!");
    ct(
        Pop { reg_list: 0x8ff0 },
        "pop.w {r4, r5, r6, r7, r8, sb, sl, fp, pc}",
    );
    ct(Pop { reg_list: 0x0030 }, "pop.w {r4, r5}");
    ct(Pop { reg_list: 1 << 12 }, "ldr ip, [sp], #4");
    ct(
        LdrLit {
            rt: r(1),
            offset: 0,
        },
        "ldr.w r1, [pc, #0]",
    );
    ct(
        LdrLit {
            rt: r(12),
            offset: 4095,
        },
        "ldr.w ip, [pc, #0xfff]",
    );
    ct(
        LdrLit {
            rt: r(2),
            offset: -4095,
        },
        "ldr.w r2, [pc, #-0xfff]",
    );
    ct(
        LdrLit {
            rt: r(2),
            offset: -8,
        },
        "ldr.w r2, [pc, #-0x8]",
    );
    check(
        LdrLit {
            rt: r(1),
            offset: 8,
        },
        "ldr r1, [pc, #8]",
    );
    check(
        LdrLit {
            rt: r(1),
            offset: -4,
        },
        "ldr r1, [pc, #-4]",
    );
    assert!(ldr_offset_encodable(-255, Mode::T32));
    assert!(!ldr_offset_encodable(-256, Mode::T32));
    assert!(ldr_offset_encodable(-256, Mode::A32));
    assert!(half_offset_encodable(4095, Mode::T32));
    assert!(!half_offset_encodable(4095, Mode::A32));
}

#[test]
#[should_panic(expected = "out of range")]
fn t32_ldr_negative_range() {
    ct(
        LdrImm {
            byte: false,
            rt: r(1),
            rn: r(2),
            offset: -256,
        },
        "",
    );
}

#[test]
#[should_panic(expected = "must not contain sp")]
fn t32_stm_sp() {
    ct(
        LdmStm {
            load: false,
            rn: r(1),
            writeback: false,
            reg_list: 0x2003,
        },
        "",
    );
}

#[test]
fn t32_multiplies_and_div() {
    ct(
        Mul {
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "mul r1, r2, r3",
    );
    ct(
        Mul {
            rd: r(12),
            rn: r(11),
            rm: r(10),
        },
        "mul ip, fp, sl",
    );
    ct(
        Mla {
            rd: r(1),
            rn: r(2),
            rm: r(3),
            ra: r(4),
        },
        "mla r1, r2, r3, r4",
    );
    ct(
        Mls {
            rd: r(1),
            rn: r(2),
            rm: r(3),
            ra: r(4),
        },
        "mls r1, r2, r3, r4",
    );
    ct(
        Mull {
            signed: false,
            rd_lo: r(1),
            rd_hi: r(2),
            rn: r(3),
            rm: r(4),
        },
        "umull r1, r2, r3, r4",
    );
    ct(
        Mull {
            signed: true,
            rd_lo: r(1),
            rd_hi: r(2),
            rn: r(3),
            rm: r(4),
        },
        "smull r1, r2, r3, r4",
    );
    ct(
        Mlal {
            signed: false,
            rd_lo: r(1),
            rd_hi: r(2),
            rn: r(3),
            rm: r(4),
        },
        "umlal r1, r2, r3, r4",
    );
    ct(
        Mlal {
            signed: true,
            rd_lo: r(1),
            rd_hi: r(2),
            rn: r(3),
            rm: r(4),
        },
        "smlal r1, r2, r3, r4",
    );
    ct(
        Div {
            signed: true,
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "sdiv r1, r2, r3",
    );
    ct(
        Div {
            signed: false,
            rd: r(12),
            rn: r(11),
            rm: r(10),
        },
        "udiv ip, fp, sl",
    );
}

#[test]
fn t32_bits() {
    for (op, name) in [
        (BitOp::Clz, "clz"),
        (BitOp::Rev, "rev.w"),
        (BitOp::Rev16, "rev16.w"),
        (BitOp::Rbit, "rbit"),
        (BitOp::Revsh, "revsh.w"),
    ] {
        ct(
            BitUnary {
                op,
                rd: r(1),
                rm: r(2),
            },
            &format!("{name} r1, r2"),
        );
        ct(
            BitUnary {
                op,
                rd: r(12),
                rm: r(9),
            },
            &format!("{name} ip, sb"),
        );
    }
    ct(
        Bfc {
            rd: r(1),
            lsb: 3,
            width: 5,
        },
        "bfc r1, #3, #5",
    );
    ct(
        Bfc {
            rd: r(1),
            lsb: 0,
            width: 32,
        },
        "bfc r1, #0, #0x20",
    );
    ct(
        Bfc {
            rd: r(1),
            lsb: 31,
            width: 1,
        },
        "bfc r1, #0x1f, #1",
    );
    ct(
        Bfi {
            rd: r(1),
            rn: r(2),
            lsb: 3,
            width: 5,
        },
        "bfi r1, r2, #3, #5",
    );
    ct(
        Bfi {
            rd: r(12),
            rn: r(9),
            lsb: 16,
            width: 16,
        },
        "bfi ip, sb, #0x10, #0x10",
    );
    for (op, name) in [(BfxOp::Sbfx, "sbfx"), (BfxOp::Ubfx, "ubfx")] {
        ct(
            Bfx {
                op,
                rd: r(1),
                rn: r(2),
                lsb: 3,
                width: 5,
            },
            &format!("{name} r1, r2, #3, #5"),
        );
        ct(
            Bfx {
                op,
                rd: r(1),
                rn: r(2),
                lsb: 31,
                width: 1,
            },
            &format!("{name} r1, r2, #0x1f, #1"),
        );
        ct(
            Bfx {
                op,
                rd: r(1),
                rn: r(2),
                lsb: 0,
                width: 32,
            },
            &format!("{name} r1, r2, #0, #0x20"),
        );
    }
    ct(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 0,
        },
        "pkhbt r1, r2, r3",
    );
    ct(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 16,
        },
        "pkhbt r1, r2, r3, lsl #0x10",
    );
    ct(
        Pkh {
            op: PkhOp::Pkhbt,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 31,
        },
        "pkhbt r1, r2, r3, lsl #0x1f",
    );
    ct(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 0,
        },
        "pkhtb r1, r2, r3, asr #0x20",
    );
    ct(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 16,
        },
        "pkhtb r1, r2, r3, asr #0x10",
    );
    ct(
        Pkh {
            op: PkhOp::Pkhtb,
            rd: r(1),
            rn: r(2),
            rm: r(3),
            shift: 1,
        },
        "pkhtb r1, r2, r3, asr #1",
    );
    ct(
        Sel {
            rd: r(1),
            rn: r(2),
            rm: r(3),
        },
        "sel r1, r2, r3",
    );
}

#[test]
fn t32_saturating_extend_parallel() {
    for (op, name) in [
        (QOp::Qadd, "qadd"),
        (QOp::Qsub, "qsub"),
        (QOp::Qdadd, "qdadd"),
        (QOp::Qdsub, "qdsub"),
    ] {
        ct(
            Qarith {
                op,
                rd: r(1),
                rm: r(2),
                rn: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    ct(
        Sat {
            op: SatOp::Ssat,
            rd: r(1),
            sat_bits: 8,
            rm: r(2),
            shift: Shift::NONE,
        },
        "ssat r1, #8, r2",
    );
    ct(
        Sat {
            op: SatOp::Ssat,
            rd: r(1),
            sat_bits: 32,
            rm: r(2),
            shift: Shift::NONE,
        },
        "ssat r1, #0x20, r2",
    );
    ct(
        Sat {
            op: SatOp::Usat,
            rd: r(1),
            sat_bits: 0,
            rm: r(2),
            shift: Shift::NONE,
        },
        "usat r1, #0, r2",
    );
    ct(
        Sat {
            op: SatOp::Usat,
            rd: r(1),
            sat_bits: 31,
            rm: r(2),
            shift: Shift::NONE,
        },
        "usat r1, #0x1f, r2",
    );
    ct(
        Sat {
            op: SatOp::Ssat16,
            rd: r(1),
            sat_bits: 16,
            rm: r(2),
            shift: Shift::NONE,
        },
        "ssat16 r1, #0x10, r2",
    );
    ct(
        Sat {
            op: SatOp::Usat16,
            rd: r(1),
            sat_bits: 15,
            rm: r(2),
            shift: Shift::NONE,
        },
        "usat16 r1, #0xf, r2",
    );
    for (op, name) in [
        (ExtOp::Sxtb, "sxtb.w"),
        (ExtOp::Sxth, "sxth.w"),
        (ExtOp::Uxtb, "uxtb.w"),
        (ExtOp::Uxth, "uxth.w"),
        (ExtOp::Sxtb16, "sxtb16"),
        (ExtOp::Uxtb16, "uxtb16"),
    ] {
        ct(
            Extend {
                op,
                rd: r(1),
                rm: r(2),
                rotation: 0,
            },
            &format!("{name} r1, r2"),
        );
        ct(
            Extend {
                op,
                rd: r(12),
                rm: r(9),
                rotation: 0,
            },
            &format!("{name} ip, sb"),
        );
    }
    for (op, name) in [
        (ExtAddOp::Sxtab, "sxtab"),
        (ExtAddOp::Sxtah, "sxtah"),
        (ExtAddOp::Sxtab16, "sxtab16"),
        (ExtAddOp::Uxtab, "uxtab"),
        (ExtAddOp::Uxtah, "uxtah"),
        (ExtAddOp::Uxtab16, "uxtab16"),
    ] {
        ct(
            ExtendAdd {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                rotation: 0,
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    let ops = [
        (ParOp::Sadd16, "sadd16"),
        (ParOp::Sasx, "sasx"),
        (ParOp::Ssax, "ssax"),
        (ParOp::Ssub16, "ssub16"),
        (ParOp::Sadd8, "sadd8"),
        (ParOp::Ssub8, "ssub8"),
        (ParOp::Qadd16, "qadd16"),
        (ParOp::Qasx, "qasx"),
        (ParOp::Qsax, "qsax"),
        (ParOp::Qsub16, "qsub16"),
        (ParOp::Qadd8, "qadd8"),
        (ParOp::Qsub8, "qsub8"),
        (ParOp::Shadd16, "shadd16"),
        (ParOp::Shasx, "shasx"),
        (ParOp::Shsax, "shsax"),
        (ParOp::Shsub16, "shsub16"),
        (ParOp::Shadd8, "shadd8"),
        (ParOp::Shsub8, "shsub8"),
        (ParOp::Uadd16, "uadd16"),
        (ParOp::Uasx, "uasx"),
        (ParOp::Usax, "usax"),
        (ParOp::Usub16, "usub16"),
        (ParOp::Uadd8, "uadd8"),
        (ParOp::Usub8, "usub8"),
        (ParOp::Uqadd16, "uqadd16"),
        (ParOp::Uqasx, "uqasx"),
        (ParOp::Uqsax, "uqsax"),
        (ParOp::Uqsub16, "uqsub16"),
        (ParOp::Uqadd8, "uqadd8"),
        (ParOp::Uqsub8, "uqsub8"),
        (ParOp::Uhadd16, "uhadd16"),
        (ParOp::Uhasx, "uhasx"),
        (ParOp::Uhsax, "uhsax"),
        (ParOp::Uhsub16, "uhsub16"),
        (ParOp::Uhadd8, "uhadd8"),
        (ParOp::Uhsub8, "uhsub8"),
    ];
    for (op, name) in ops {
        ct(
            ParallelAddSub {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
}

#[test]
fn t32_dsp() {
    for (op, name) in [
        (Dsp3Op::Smulbb, "smulbb"),
        (Dsp3Op::Smulbt, "smulbt"),
        (Dsp3Op::Smultb, "smultb"),
        (Dsp3Op::Smultt, "smultt"),
        (Dsp3Op::Smulwb, "smulwb"),
        (Dsp3Op::Smulwt, "smulwt"),
        (Dsp3Op::Smmul, "smmul"),
        (Dsp3Op::Smuad, "smuad"),
        (Dsp3Op::Smusd, "smusd"),
    ] {
        ct(
            Dsp3 {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
            },
            &format!("{name} r1, r2, r3"),
        );
    }
    for (op, name) in [
        (Dsp4Op::Smlabb, "smlabb"),
        (Dsp4Op::Smlabt, "smlabt"),
        (Dsp4Op::Smlatb, "smlatb"),
        (Dsp4Op::Smlatt, "smlatt"),
        (Dsp4Op::Smlawb, "smlawb"),
        (Dsp4Op::Smlawt, "smlawt"),
        (Dsp4Op::Smmla, "smmla"),
        (Dsp4Op::Smmls, "smmls"),
        (Dsp4Op::Smlad, "smlad"),
        (Dsp4Op::Smlsd, "smlsd"),
    ] {
        ct(
            Dsp4 {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                ra: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
    for (op, name) in [
        (DspLongOp::Smlalbb, "smlalbb"),
        (DspLongOp::Smlalbt, "smlalbt"),
        (DspLongOp::Smlaltb, "smlaltb"),
        (DspLongOp::Smlaltt, "smlaltt"),
        (DspLongOp::Smlald, "smlald"),
        (DspLongOp::Smlsld, "smlsld"),
        (DspLongOp::Umaal, "umaal"),
    ] {
        ct(
            DspLong {
                op,
                rd_lo: r(1),
                rd_hi: r(2),
                rn: r(3),
                rm: r(4),
            },
            &format!("{name} r1, r2, r3, r4"),
        );
    }
}

#[test]
fn t32_synchronization() {
    for (size, suffix) in [(Size::Word, ""), (Size::Byte, "b"), (Size::Half, "h")] {
        ct(
            LoadEx {
                size,
                rt: r(1),
                rn: r(2),
            },
            &format!("ldrex{suffix} r1, [r2]"),
        );
        ct(
            StoreEx {
                size,
                rd: r(3),
                rt: r(1),
                rn: r(2),
            },
            &format!("strex{suffix} r3, r1, [r2]"),
        );
    }
    ct(
        LoadEx {
            size: Size::DWord,
            rt: r(2),
            rn: r(1),
        },
        "ldrexd r2, r3, [r1]",
    );
    ct(
        StoreEx {
            size: Size::DWord,
            rd: r(5),
            rt: r(2),
            rn: r(1),
        },
        "strexd r5, r2, r3, [r1]",
    );
    ct(Barrier { op: BarrierOp::Dmb }, "dmb sy");
    ct(Barrier { op: BarrierOp::Dsb }, "dsb sy");
    ct(Barrier { op: BarrierOp::Isb }, "isb sy");
    ct(
        Barrier {
            op: BarrierOp::Clrex,
        },
        "clrex",
    );
}

#[test]
fn t32_vfp() {
    for (op, name) in [
        (Vfp3Op::Vadd, "vadd"),
        (Vfp3Op::Vsub, "vsub"),
        (Vfp3Op::Vmul, "vmul"),
        (Vfp3Op::Vdiv, "vdiv"),
    ] {
        ct(
            Vfp3 {
                op,
                d: s(1),
                n: s(2),
                m: s(31),
            },
            &format!("{name}.f32 s1, s2, s31"),
        );
        ct(
            Vfp3 {
                op,
                d: d(1),
                n: d(2),
                m: d(3),
            },
            &format!("{name}.f64 d1, d2, d3"),
        );
    }
    for (op, name) in [
        (Vfp2Op::Vmov, "vmov"),
        (Vfp2Op::Vneg, "vneg"),
        (Vfp2Op::Vabs, "vabs"),
        (Vfp2Op::Vsqrt, "vsqrt"),
    ] {
        ct(
            Vfp2 {
                op,
                d: s(1),
                m: s(30),
            },
            &format!("{name}.f32 s1, s30"),
        );
        ct(
            Vfp2 {
                op,
                d: d(1),
                m: d(2),
            },
            &format!("{name}.f64 d1, d2"),
        );
    }
    ct(
        Vldr {
            d: s(3),
            rn: r(4),
            offset: 1020,
        },
        "vldr s3, [r4, #0x3fc]",
    );
    ct(
        Vldr {
            d: d(3),
            rn: Gpr::SP,
            offset: -8,
        },
        "vldr d3, [sp, #-8]",
    );
    ct(
        Vstr {
            d: s(3),
            rn: r(4),
            offset: 4,
        },
        "vstr s3, [r4, #4]",
    );
    ct(
        Vstr {
            d: d(15),
            rn: r(12),
            offset: -1020,
        },
        "vstr d15, [ip, #-0x3fc]",
    );
    ct(
        Vpush {
            first: DReg(12),
            count: 4,
        },
        "vpush {d12, d13, d14, d15}",
    );
    ct(
        Vpop {
            first: DReg(8),
            count: 2,
        },
        "vpop {d8, d9}",
    );
    ct(
        VmovToS {
            sn: SReg(5),
            rt: r(1),
        },
        "vmov s5, r1",
    );
    ct(
        VmovFromS {
            rt: r(1),
            sn: SReg(5),
        },
        "vmov r1, s5",
    );
    ct(
        VmovToD {
            dm: DReg(5),
            rt: r(1),
            rt2: r(2),
        },
        "vmov d5, r1, r2",
    );
    ct(
        VmovFromD {
            rt: r(1),
            rt2: r(2),
            dm: DReg(5),
        },
        "vmov r1, r2, d5",
    );
    ct(VmrsApsr, "vmrs apsr_nzcv, fpscr");
    ct(Vcmp { d: s(1), m: s(2) }, "vcmp.f32 s1, s2");
    ct(Vcmp { d: d(1), m: d(2) }, "vcmp.f64 d1, d2");
    ct(
        VcvtF32ToF64 {
            d: DReg(1),
            m: SReg(3),
        },
        "vcvt.f64.f32 d1, s3",
    );
    ct(
        VcvtF64ToF32 {
            d: SReg(1),
            m: DReg(3),
        },
        "vcvt.f32.f64 s1, d3",
    );
    ct(
        VcvtToInt {
            signed: true,
            d: SReg(1),
            m: s(3),
        },
        "vcvt.s32.f32 s1, s3",
    );
    ct(
        VcvtToInt {
            signed: false,
            d: SReg(1),
            m: d(3),
        },
        "vcvt.u32.f64 s1, d3",
    );
    ct(
        VcvtFromInt {
            signed: true,
            d: s(1),
            m: SReg(3),
        },
        "vcvt.f32.s32 s1, s3",
    );
    ct(
        VcvtFromInt {
            signed: false,
            d: d(1),
            m: SReg(3),
        },
        "vcvt.f64.u32 d1, s3",
    );
    ct(
        VmovF64Cond {
            cond: Cond::Al,
            d: DReg(1),
            m: DReg(2),
        },
        "vmov.f64 d1, d2",
    );
}

#[test]
#[should_panic(expected = "cannot be conditional")]
fn t32_vmov_cond_panics() {
    ct(
        VmovF64Cond {
            cond: Cond::Ne,
            d: DReg(1),
            m: DReg(2),
        },
        "",
    );
}

#[test]
fn t32_sizes() {
    assert_eq!(Nop.size(Mode::A32), 4);
    assert_eq!(Nop.size(Mode::T32), 4);
    assert_eq!(Bx { rm: Gpr::LR }.size(Mode::T32), 2);
    assert_eq!(Bx { rm: Gpr::LR }.size(Mode::A32), 4);
    assert_eq!(It::new(Cond::Eq).size(Mode::T32), 2);
    assert_eq!(Udf { imm16: 1 }.size(Mode::T32), 2);
    assert_eq!(Udf { imm16: 0x100 }.size(Mode::T32), 4);
    a32_size_is_4(B { offset: 0 });
}

#[test]
fn thumb_modified_immediates() {
    assert!(encodable(0x00ab_00ab, Mode::T32));
    assert!(!encodable(0x00ab_00ab, Mode::A32));
    assert!(encodable(0xff00_0000, Mode::T32));
    assert!(encodable(0xff00_0000, Mode::A32));
    assert!(!encodable(0x101, Mode::T32));
    assert!(!encodable(0x101, Mode::A32));
    assert!(encodable(0xabab_abab, Mode::T32));
    assert!(!encodable(0xabab_abab, Mode::A32));
    assert!(encodable(0xab00_ab00, Mode::T32));
    assert!(!encodable(0xab00_00ab, Mode::T32));
    // Rotations below 8 only exist in A32.
    assert!(encodable(0xf000_000f, Mode::A32));
    assert!(!encodable(0xf000_000f, Mode::T32));
    assert!(encodable(0x0003_fc00, Mode::T32));
    assert!(encodable(0x0003_fc00, Mode::A32));
    assert!(encodable(0, Mode::T32));
    assert!(encodable(0xffff_ffff, Mode::T32));
    assert!(!encodable(0xffff_ffff, Mode::A32));
    assert!(encodable(0x8000_0000, Mode::T32));
    assert!(encodable(0x0000_0102 >> 1, Mode::T32));
    assert!(!encodable(0x0000_01fe + 1, Mode::T32));
    for v in [
        0u32,
        1,
        0xff,
        0x100,
        0x1fe,
        0xab00ab,
        0xab00ab00,
        0xabababab,
        0xff00_0000,
        0x8000_0000,
        0x3fc0_0000,
        0x0000_ff00,
        0x7f80,
        1 << 31,
    ] {
        let enc = encode_thumb_modified_imm(v).unwrap();
        assert_eq!(decode_thumb_modified_imm(enc), Some(v), "{v:#x}");
        assert!(enc < 0x1000);
    }
    // Exhaustive: every encodable value decodes back to itself.
    let mut count = 0;
    for enc in 0..0x1000u32 {
        if let Some(v) = decode_thumb_modified_imm(enc) {
            let re = encode_thumb_modified_imm(v).unwrap();
            assert_eq!(decode_thumb_modified_imm(re), Some(v));
            count += 1;
        }
    }
    assert!(count > 1000);
}

#[test]
fn shifted_and_rotated_operands() {
    for (rotation, ror) in [(8, ", ror #8"), (16, ", ror #16"), (24, ", ror #24")] {
        for (op, a32, t32) in [
            (ExtOp::Sxtb, "sxtb", "sxtb.w"),
            (ExtOp::Uxth, "uxth", "uxth.w"),
            (ExtOp::Sxtb16, "sxtb16", "sxtb16"),
        ] {
            let inst = Extend {
                op,
                rd: r(1),
                rm: r(2),
                rotation,
            };
            check(inst, &format!("{a32} r1, r2{ror}"));
            ct(inst, &format!("{t32} r1, r2{ror}"));
        }
        for (op, name) in [(ExtAddOp::Uxtab16, "uxtab16"), (ExtAddOp::Sxtah, "sxtah")] {
            let inst = ExtendAdd {
                op,
                rd: r(1),
                rn: r(2),
                rm: r(3),
                rotation,
            };
            check(inst, &format!("{name} r1, r2, r3{ror}"));
            ct(inst, &format!("{name} r1, r2, r3{ror}"));
        }
    }
    for (op, name) in [(SatOp::Ssat, "ssat"), (SatOp::Usat, "usat")] {
        for (kind, amount, text) in [
            (ShiftKind::Lsl, 4, ", lsl #4"),
            (ShiftKind::Lsl, 31, ", lsl #0x1f"),
            (ShiftKind::Asr, 1, ", asr #1"),
            (ShiftKind::Asr, 15, ", asr #0xf"),
        ] {
            let inst = Sat {
                op,
                rd: r(1),
                sat_bits: 8,
                rm: r(2),
                shift: Shift { kind, amount },
            };
            check(inst, &format!("{name} r1, #8, r2{text}"));
            ct(inst, &format!("{name} r1, #8, r2{text}"));
        }
    }
    for shift in 1..4u8 {
        for (byte, name) in [(false, "ldr"), (true, "ldrb")] {
            let inst = LdrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift,
            };
            check(inst, &format!("{name} r1, [r2, r3, lsl #{shift}]"));
            ct(inst, &format!("{name}.w r1, [r2, r3, lsl #{shift}]"));
        }
        for (byte, name) in [(false, "str"), (true, "strb")] {
            let inst = StrReg {
                byte,
                rt: r(1),
                rn: r(2),
                rm: r(3),
                shift,
            };
            check(inst, &format!("{name} r1, [r2, r3, lsl #{shift}]"));
            ct(inst, &format!("{name}.w r1, [r2, r3, lsl #{shift}]"));
        }
    }
}
