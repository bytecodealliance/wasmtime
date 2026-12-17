//! Emission tests for the arm32 instructions whose encoding the backend
//! chooses or that expand to several machine instructions. Plain one-to-one
//! encodings are covered by `cranelift-assembler-arm32`, and every lowered
//! instruction by the disassembly in the `isa/arm32` filetests.

use super::*;

/// Emit a single instruction and return the encoded bytes.
fn encode(inst: Inst) -> Vec<u8> {
    use crate::isa::arm32::settings as arm32_settings;
    use crate::settings::{self, Configurable};

    let mut b = settings::builder();
    b.set("enable_verifier", "false").unwrap();
    let flags = settings::Flags::new(b);
    let isa_flags = arm32_settings::Flags::new(&flags, &arm32_settings::builder());
    let emit_info = EmitInfo::new(flags, isa_flags, cranelift_assembler_arm32::Mode::A32);

    let mut buffer = MachBuffer::new();
    let mut state = EmitState::default();
    inst.emit(
        &mut MachBuffers::text_only(&mut buffer),
        &emit_info,
        &mut state,
    );
    let mut ctrl_plane = Default::default();
    let buffer = buffer.finish(&Default::default(), &mut ctrl_plane);
    buffer.data().to_vec()
}

fn u32_le(inst: Inst) -> u32 {
    let bytes = encode(inst);
    assert_eq!(bytes.len(), 4, "expected a single 4-byte instruction");
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The little-endian 32-bit words of an encoded sequence.
fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect()
}

#[test]
fn data_movement() {
    assert_eq!(u32_le(Inst::Ret), 0xe12f_ff1e); // bx lr
    assert_eq!(u32_le(Inst::Nop4), 0xe320_f000);
    assert_eq!(
        u32_le(Inst::MovReg {
            rd: writable_xreg(0),
            rm: xreg(1),
        }),
        0xe1a0_0001
    );
    assert_eq!(
        u32_le(Inst::Movw {
            rd: writable_xreg(0),
            imm16: 42,
        }),
        0xe300_002a
    );
    assert_eq!(
        u32_le(Inst::MovImm {
            rd: writable_xreg(0),
            imm: 42,
        }),
        0xe300_002a
    );
    assert_eq!(
        u32_le(Inst::MovRotImm {
            rd: writable_xreg(0),
            imm: 255,
        }),
        0xe3a0_00ff // mov r0, #255
    );
    assert_eq!(
        u32_le(Inst::MvnRotImm {
            rd: writable_xreg(0),
            imm: 0,
        }),
        0xe3e0_0000 // mvn r0, #0
    );
}

#[test]
fn conditional_select() {
    // csel ne r0, r1, r2  =>  mov r0, r2 ; movne r0, r1
    let bytes = encode(Inst::CSel {
        cond: Cond::Ne,
        rd: writable_xreg(0),
        rn: xreg(1),
        rm: xreg(2),
    });
    assert_eq!(bytes.len(), 8);
    let w0 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let w1 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    assert_eq!(w0, 0xe1a0_0002); // mov r0, r2
    assert_eq!(w1, 0x11a0_0001); // movne r0, r1
}

#[test]
fn memory() {
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: LoadKind::Word,
        }),
        0xe591_0004 // ldr r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Store {
            rt: xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: StoreKind::Word,
        }),
        0xe581_0004 // str r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: LoadKind::UByte,
        }),
        0xe5d1_0004 // ldrb r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Store {
            rt: xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: StoreKind::Byte,
        }),
        0xe5c1_0004 // strb r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: LoadKind::UHalf,
        }),
        0xe1d1_00b4 // ldrh r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Store {
            rt: xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: StoreKind::Half,
        }),
        0xe1c1_00b4 // strh r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: LoadKind::SByte,
        }),
        0xe1d1_00d4 // ldrsb r0, [r1, #4]
    );
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegOffset {
                rn: xreg(1),
                offset: 4
            },
            kind: LoadKind::SHalf,
        }),
        0xe1d1_00f4 // ldrsh r0, [r1, #4]
    );
    // Register-offset word forms.
    assert_eq!(
        u32_le(Inst::Load {
            rt: writable_xreg(0),
            mem: AMode::RegReg {
                rn: xreg(1),
                rm: xreg(2)
            },
            kind: LoadKind::Word,
        }),
        0xe791_0002 // ldr r0, [r1, r2]
    );
    assert_eq!(
        u32_le(Inst::Store {
            rt: xreg(0),
            mem: AMode::RegReg {
                rn: xreg(1),
                rm: xreg(2)
            },
            kind: StoreKind::Word,
        }),
        0xe781_0002 // str r0, [r1, r2]
    );
}

#[test]
fn push_pop_and_sp() {
    // push/pop {fp, lr}
    let list = (1 << 11) | (1 << 14);
    assert_eq!(u32_le(Inst::Push { reg_list: list }), 0xe92d_4800);
    assert_eq!(u32_le(Inst::Pop { reg_list: list }), 0xe8bd_4800);
    assert_eq!(u32_le(Inst::AdjustSp { amount: -8 }), 0xe24d_d008);
    assert_eq!(u32_le(Inst::AdjustSp { amount: 8 }), 0xe28d_d008);
}

#[test]
fn wide_constant() {
    // A constant wider than 16 bits: `movw` + `movt`.
    let bytes = encode(Inst::MovImm {
        rd: writable_xreg(0),
        imm: 0x1234_5678,
    });
    assert_eq!(words(&bytes), [0xe305_0678, 0xe341_0234]); // movw r0, #0x5678; movt r0, #0x1234
}

#[test]
fn conditional_set() {
    // cset ne r0  =>  mov r0, #0 ; movne r0, #1
    let bytes = encode(Inst::CSet {
        cond: Cond::Ne,
        rd: writable_xreg(0),
    });
    assert_eq!(words(&bytes), [0xe3a0_0000, 0x13a0_0001]);
}

#[test]
fn trap_if() {
    // trapif eq  =>  bne 1f ; udf #0 ; 1:
    let bytes = encode(Inst::TrapIf {
        cond: Cond::Eq,
        code: crate::ir::TrapCode::INTEGER_DIVISION_BY_ZERO,
    });
    assert_eq!(words(&bytes), [0x1a00_0000, 0xe7f0_00f0]);
}

#[test]
fn large_sp_adjustment() {
    // An amount that is not a rotated immediate goes through `ip`:
    // movw ip, #0x2345 ; movt ip, #0x1 ; add sp, sp, ip
    let bytes = encode(Inst::AdjustSp { amount: 0x1_2345 });
    assert_eq!(words(&bytes), [0xe302_c345, 0xe340_c001, 0xe08d_d00c]);
}
