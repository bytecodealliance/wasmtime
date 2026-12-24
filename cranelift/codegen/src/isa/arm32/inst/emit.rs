//! arm32 (A32) ISA: binary code emission.

use crate::binemit::Reloc;
use crate::ir::AtomicRmwOp;
use crate::isa::arm32::inst::*;
use crate::settings;
use asm::Gpr;
use asm::dp::DpOp;
use cranelift_assembler_arm32 as asm;
use cranelift_control::ControlPlane;
use smallvec::SmallVec;

/// Information carried along during emission, derived from the shared and ISA
/// flags.
pub struct EmitInfo {
    #[expect(dead_code, reason = "used by tail calls")]
    shared_flags: settings::Flags,
    #[expect(dead_code, reason = "may be used once more instructions are added")]
    isa_flags: super::super::settings::Flags,
    /// The instruction set to emit (A32).
    mode: asm::Mode,
}

impl EmitInfo {
    pub(crate) fn new(
        shared_flags: settings::Flags,
        isa_flags: super::super::settings::Flags,
        mode: asm::Mode,
    ) -> Self {
        Self {
            shared_flags,
            isa_flags,
            mode,
        }
    }
}

/// State carried between emissions of a sequence of instructions.
#[derive(Default, Clone, Debug)]
pub struct EmitState {
    /// Tracks user stack maps for safepoint instructions.
    stack_maps: StackMapEmitter<Inst>,
    /// Only used during fuzz-testing.
    ctrl_plane: ControlPlane,
    frame_layout: FrameLayout,
    post_call_debug_tag_offset: Option<CodeOffset>,
}

impl MachInstEmitState<Inst> for EmitState {
    fn new(
        abi: &Callee<crate::isa::arm32::abi::Arm32MachineDeps>,
        ctrl_plane: ControlPlane,
    ) -> Self {
        EmitState {
            stack_maps: StackMapEmitter::default(),
            ctrl_plane,
            frame_layout: abi.frame_layout().clone(),
            post_call_debug_tag_offset: None,
        }
    }

    fn stack_map_emitter(&mut self) -> &mut StackMapEmitter<Inst> {
        &mut self.stack_maps
    }

    fn ctrl_plane_mut(&mut self) -> &mut ControlPlane {
        &mut self.ctrl_plane
    }

    fn take_ctrl_plane(self) -> ControlPlane {
        self.ctrl_plane
    }

    fn frame_layout(&self) -> &FrameLayout {
        &self.frame_layout
    }

    fn post_call_debug_tag_offset_mut(&mut self) -> &mut Option<CodeOffset> {
        &mut self.post_call_debug_tag_offset
    }
}

/// A `CodeSink` writing into the machine-code buffer.
struct BufSink<'a, 'b>(&'a mut MachBuffers<'b, Inst>);

impl asm::CodeSink for BufSink<'_, '_> {
    fn put4(&mut self, word: u32) {
        for b in word.to_le_bytes() {
            self.0.put1(b);
        }
    }
    fn put2(&mut self, half: u16) {
        for b in half.to_le_bytes() {
            self.0.put1(b);
        }
    }
}

/// Encode one instruction into the buffer, in the given instruction set.
fn put(sink: &mut MachBuffers<Inst>, mode: asm::Mode, inst: impl asm::Encode) {
    inst.encode(mode, &mut BufSink(sink));
}

/// A `CodeSink` collecting the bytes of an instruction.
#[derive(Default)]
struct BytesSink(SmallVec<[u8; 4]>);

impl asm::CodeSink for BytesSink {
    fn put4(&mut self, word: u32) {
        self.0.extend_from_slice(&word.to_le_bytes());
    }
    fn put2(&mut self, half: u16) {
        self.0.extend_from_slice(&half.to_le_bytes());
    }
}

/// The machine code bytes of an instruction in the given instruction set.
fn bytes_of(mode: asm::Mode, inst: impl asm::Encode) -> SmallVec<[u8; 4]> {
    let mut sink = BytesSink::default();
    inst.encode(mode, &mut sink);
    sink.0
}

/// Emit an instruction conditionally. `inst` is given the condition to put in
/// the instruction itself.
fn put_cond<I: asm::Encode>(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    cond: asm::Cond,
    inst: impl FnOnce(asm::Cond) -> I,
) {
    put(sink, mode, inst(cond));
}

/// The size of a branch instruction (`B`, `B<cond>` or `BL`).
const BRANCH_SIZE: u32 = 4;

/// Emit a raw 32-bit data word (a literal or placeholder).
fn put_u32(sink: &mut MachBuffers<Inst>, word: u32) {
    asm::CodeSink::put4(&mut BufSink(sink), word);
}

/// Emit the inline 32-bit unsigned divide/remainder (see `Inst::UDivRem32`).
///
/// `q` holds the dividend on entry and the quotient on exit; `r` receives the
/// remainder. The divisor `d` is non-zero. This is the classic restoring
/// shift-subtract loop over the 64-bit value `r:q`, using the carry flag to
/// carry the previous iteration's quotient bit into the next shift:
///
/// ```text
///   cmp d, #0; blt big                ; d >= 2^31: the quotient is 0 or 1
///   mov r, #0; mov cnt, #32
/// lp:
///   adcs q, q, q; adc r, r, r         ; shift in the last quotient bit,
///                                     ; shift out the dividend's top bit
///   subs tmp, r, d; movcs r, tmp      ; carry set iff r >= d
///   sub cnt, cnt, #1; teq cnt, #0; bne lp   ; (teq #0 preserves carry)
///   adc q, q, q                       ; shift in the final bit
///   b done
/// big:
///   subs tmp, q, d; mov r, q; movcs r, tmp
///   mov q, #0; adc q, q, #0
/// done:
/// ```
///
/// Because `r < d < 2^31` before every shift, `r` never overflows 32 bits.
/// The bit shifted into `q` by the first `adcs` (the carry left by `cmp`) is
/// shifted out again by the 33rd shift.
fn emit_udivrem32(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    state: &mut EmitState,
    q: Gpr,
    r: Gpr,
    d: Gpr,
    cnt: Gpr,
    tmp: Gpr,
) {
    let done = sink.get_label();
    let big = sink.get_label();
    let lp = sink.get_label();

    let dp = |sink: &mut MachBuffers<Inst>, op: DpOp, s: bool, rd: Gpr, rn: Gpr, rm: Gpr| {
        put(
            sink,
            mode,
            asm::dp::DpReg {
                op,
                s,
                rd,
                rn,
                rm,
                shift: asm::dp::Shift::NONE,
            },
        );
    };
    let dp_imm = |sink: &mut MachBuffers<Inst>, op: DpOp, s: bool, rd: Gpr, rn: Gpr, imm: u32| {
        put(sink, mode, asm::dp::DpImm { op, s, rd, rn, imm });
    };
    let movcs = |sink: &mut MachBuffers<Inst>, rd: Gpr, rm: Gpr| {
        put_cond(sink, mode, asm::Cond::Hs, |cond| asm::dp::MovRegCond {
            cond,
            rd,
            rm,
        });
    };
    let branch = |sink: &mut MachBuffers<Inst>, cond: Option<Cond>, target: MachLabel| {
        let cur = sink.cur_offset();
        sink.use_label_at_offset(cur, target, LabelUse::Branch26);
        match cond {
            Some(cond) => put(
                sink,
                mode,
                asm::branch::BCond {
                    cond: cond.to_asm(),
                    offset: 0,
                },
            ),
            None => put(sink, mode, asm::branch::B { offset: 0 }),
        }
    };

    dp_imm(sink, DpOp::Cmp, true, Gpr(0), d, 0);
    branch(sink, Some(Cond::Lt), big);
    dp_imm(sink, DpOp::Mov, false, r, Gpr(0), 0);
    dp_imm(sink, DpOp::Mov, false, cnt, Gpr(0), 32);
    sink.bind_label(lp, state.ctrl_plane_mut());
    dp(sink, DpOp::Adc, true, q, q, q);
    dp(sink, DpOp::Adc, false, r, r, r);
    dp(sink, DpOp::Sub, true, tmp, r, d);
    movcs(sink, r, tmp);
    dp_imm(sink, DpOp::Sub, false, cnt, cnt, 1);
    dp_imm(sink, DpOp::Teq, true, Gpr(0), cnt, 0);
    branch(sink, Some(Cond::Ne), lp);
    dp(sink, DpOp::Adc, false, q, q, q);
    branch(sink, None, done);

    // `d >= 2^31`: the quotient is `n >= d`, and the remainder `n - d` or `n`.
    sink.bind_label(big, state.ctrl_plane_mut());
    dp(sink, DpOp::Sub, true, tmp, q, d);
    dp(sink, DpOp::Mov, false, r, Gpr(0), q);
    movcs(sink, r, tmp);
    dp_imm(sink, DpOp::Mov, false, q, Gpr(0), 0);
    dp_imm(sink, DpOp::Adc, false, q, q, 0);
    sink.bind_label(done, state.ctrl_plane_mut());
}

/// The core register of a real register.
fn machreg_to_gpr(reg: Reg) -> Gpr {
    Gpr(reg.to_real_reg().unwrap().hw_enc() & 0xf)
}

/// `add`/`sub sp, sp, #imm`, which may not be encodable (see
/// `asm::dp::DpImm::can_encode`).
fn sp_adjust(amount: i32) -> asm::dp::DpImm {
    let (op, mag) = if amount < 0 {
        (ALUOp::Sub, amount.unsigned_abs())
    } else {
        (ALUOp::Add, amount as u32)
    };
    asm::dp::DpImm {
        op: op.to_asm(),
        s: false,
        rd: Gpr::SP,
        rn: Gpr::SP,
        imm: mag,
    }
}

/// Common post-call sequence: record the safepoint/call site and load any
/// stack-carried return values.
fn emit_call_epilogue<T>(
    sink: &mut MachBuffers<Inst>,
    emit_info: &EmitInfo,
    state: &mut EmitState,
    info: &crate::machinst::CallInfo<T>,
) {
    use crate::isa::arm32::abi::Arm32MachineDeps;

    if let Some(s) = state.stack_maps.take(sink) {
        let offset = sink.cur_offset();
        state.stack_maps.push(sink, &state.frame_layout, offset, s);
    }
    sink.add_call_site();
    state.post_call_debug_tag_offset = Some(sink.cur_offset());

    info.emit_retval_loads::<Arm32MachineDeps, _, _>(
        state.frame_layout().stackslots_size,
        |inst| inst.emit(sink, emit_info, state),
        |_needed_space| None,
    );
}

impl MachInstEmit for Inst {
    type State = EmitState;
    type Info = EmitInfo;

    fn emit(&self, sink: &mut MachBuffers<Inst>, emit_info: &Self::Info, state: &mut EmitState) {
        let start = sink.cur_offset();
        let mode = emit_info.mode;
        match self {
            Inst::Nop0 | Inst::DummyUse { .. } => {}
            Inst::Nop4 => put(sink, mode, asm::dp::Nop),
            Inst::Ret => put(sink, mode, asm::branch::Bx { rm: Gpr::LR }),

            Inst::MovImm { rd, imm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                put(
                    sink,
                    mode,
                    asm::mov::Movw {
                        rd,
                        imm16: (imm & 0xffff) as u32,
                    },
                );
                if imm >> 16 != 0 {
                    put(
                        sink,
                        mode,
                        asm::mov::Movt {
                            rd,
                            imm16: (imm >> 16) as u32,
                        },
                    );
                }
            }
            Inst::MovRotImm { rd, imm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                put(
                    sink,
                    mode,
                    asm::dp::DpImm {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        imm: *imm,
                    },
                );
            }
            Inst::MvnRotImm { rd, imm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                put(
                    sink,
                    mode,
                    asm::dp::DpImm {
                        op: asm::dp::DpOp::Mvn,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        imm: *imm,
                    },
                );
            }
            Inst::Movw { rd, imm16 } => {
                put(
                    sink,
                    mode,
                    asm::mov::Movw {
                        rd: machreg_to_gpr(rd.to_reg()),
                        imm16: *imm16,
                    },
                );
            }
            Inst::Movt { rd, imm16 } => {
                put(
                    sink,
                    mode,
                    asm::mov::Movt {
                        rd: machreg_to_gpr(rd.to_reg()),
                        imm16: *imm16,
                    },
                );
            }
            Inst::MovReg { rd, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
            }
            Inst::MvnReg { rd, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mvn,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
            }

            Inst::AluRRR { op, rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: op.to_asm(),
                        s: false,
                        rd,
                        rn,
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
            }
            Inst::AluRRImm { op, rd, rn, imm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                put(
                    sink,
                    mode,
                    asm::dp::DpImm {
                        op: op.to_asm(),
                        s: false,
                        rd,
                        rn,
                        imm: *imm,
                    },
                );
            }
            Inst::AluRRRFlags { op, rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: op.to_asm(),
                        s: true,
                        rd,
                        rn,
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
            }
            Inst::ShiftImm { op, rd, rm, amount } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        rm,
                        shift: asm::dp::Shift {
                            kind: op.to_asm(),
                            amount: *amount,
                        },
                    },
                );
            }
            Inst::ShiftReg { op, rd, rm, rs } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                let rs = machreg_to_gpr(*rs);
                put(
                    sink,
                    mode,
                    asm::dp::DpRegShiftedReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        rm,
                        kind: op.to_asm(),
                        rs,
                    },
                );
            }
            Inst::Mul { rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(sink, mode, asm::mul::Mul { rd, rn, rm });
            }
            Inst::Mla { rd, rn, rm, ra } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                let ra = machreg_to_gpr(*ra);
                put(sink, mode, asm::mul::Mla { rd, rn, rm, ra });
            }
            Inst::Umull {
                rd_lo,
                rd_hi,
                rn,
                rm,
            } => {
                let rd_lo = machreg_to_gpr(rd_lo.to_reg());
                let rd_hi = machreg_to_gpr(rd_hi.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::mul::Mull {
                        signed: false,
                        rd_lo,
                        rd_hi,
                        rn,
                        rm,
                    },
                );
            }
            Inst::Smull {
                rd_lo,
                rd_hi,
                rn,
                rm,
            } => {
                let rd_lo = machreg_to_gpr(rd_lo.to_reg());
                let rd_hi = machreg_to_gpr(rd_hi.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::mul::Mull {
                        signed: true,
                        rd_lo,
                        rd_hi,
                        rn,
                        rm,
                    },
                );
            }
            Inst::Mls { rd, rn, rm, ra } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                let ra = machreg_to_gpr(*ra);
                put(sink, mode, asm::mul::Mls { rd, rn, rm, ra });
            }
            Inst::SDiv { rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::div::Div {
                        signed: true,
                        rd,
                        rn,
                        rm,
                    },
                );
            }
            Inst::UDivRem32 {
                q,
                r,
                n,
                d,
                cnt,
                tmp,
            } => {
                debug_assert_eq!(q.to_reg(), *n);
                emit_udivrem32(
                    sink,
                    mode,
                    state,
                    machreg_to_gpr(q.to_reg()),
                    machreg_to_gpr(r.to_reg()),
                    machreg_to_gpr(*d),
                    machreg_to_gpr(cnt.to_reg()),
                    machreg_to_gpr(tmp.to_reg()),
                )
            }
            Inst::UDiv { rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::div::Div {
                        signed: false,
                        rd,
                        rn,
                        rm,
                    },
                );
            }
            Inst::BitRR { op, rd, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::bits::BitUnary {
                        op: op.to_asm(),
                        rd,
                        rm,
                    },
                );
            }
            Inst::ExtRR { op, rd, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::ext::Extend {
                        op: op.to_asm(),
                        rd,
                        rm,
                        rotation: 0,
                    },
                );
            }
            Inst::CSet { cond, rd } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let mov = |cond, imm| asm::dp::MovImmCond { cond, rd, imm };
                put(sink, mode, mov(asm::Cond::Al, 0));
                put(sink, mode, mov(cond.to_asm(), 1));
            }
            Inst::CSel { cond, rd, rn, rm } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                // Default to the "false" value, then conditionally overwrite.
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd,
                        rn: Gpr(0),
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
                put_cond(sink, mode, cond.to_asm(), |cond| asm::dp::MovRegCond {
                    cond,
                    rd,
                    rm: rn,
                });
            }
            Inst::Udf { code } => {
                sink.add_trap(*code);
                put(sink, mode, asm::dp::Udf { imm16: 0 });
            }
            Inst::TrapIf { cond, code } => {
                // Branch over the trap when the condition does not hold.
                let skip = sink.get_label();
                let cur = sink.cur_offset();
                sink.use_label_at_offset(cur, skip, LabelUse::Branch26);
                put(
                    sink,
                    mode,
                    asm::branch::BCond {
                        cond: cond.invert().to_asm(),
                        offset: 0,
                    },
                );
                sink.add_trap(*code);
                put(sink, mode, asm::dp::Udf { imm16: 0 });
                sink.bind_label(skip, state.ctrl_plane_mut());
            }
            Inst::LoadEx { size, rt, rn } => {
                let rt = machreg_to_gpr(rt.to_reg());
                let rn = machreg_to_gpr(*rn);
                put(
                    sink,
                    mode,
                    asm::sync::LoadEx {
                        size: size.to_asm(),
                        rt,
                        rn,
                    },
                );
            }
            Inst::StoreEx { size, rd, rt, rn } => {
                let rd = machreg_to_gpr(rd.to_reg());
                let rt = machreg_to_gpr(*rt);
                let rn = machreg_to_gpr(*rn);
                put(
                    sink,
                    mode,
                    asm::sync::StoreEx {
                        size: size.to_asm(),
                        rd,
                        rt,
                        rn,
                    },
                );
            }
            Inst::Barrier { op } => put(sink, mode, asm::sync::Barrier { op: op.to_asm() }),
            Inst::AtomicRmw {
                op,
                size,
                rd,
                addr,
                operand,
                tmp1,
                tmp2,
            } => emit_atomic_rmw(
                sink,
                mode,
                state,
                *op,
                *size,
                machreg_to_gpr(rd.to_reg()),
                machreg_to_gpr(*addr),
                machreg_to_gpr(*operand),
                machreg_to_gpr(tmp1.to_reg()),
                machreg_to_gpr(tmp2.to_reg()),
            ),
            Inst::AtomicCas {
                size,
                rd,
                addr,
                expected,
                new,
                tmp,
            } => emit_atomic_cas(
                sink,
                mode,
                state,
                *size,
                machreg_to_gpr(rd.to_reg()),
                machreg_to_gpr(*addr),
                machreg_to_gpr(*expected),
                machreg_to_gpr(*new),
                machreg_to_gpr(tmp.to_reg()),
            ),
            Inst::CmpRR { op, rn, rm } => {
                let rn = machreg_to_gpr(*rn);
                let rm = machreg_to_gpr(*rm);
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: op.to_asm(),
                        s: true,
                        rd: Gpr(0),
                        rn,
                        rm,
                        shift: asm::dp::Shift::NONE,
                    },
                );
            }
            Inst::CmpRImm { op, rn, imm } => {
                let rn = machreg_to_gpr(*rn);
                put(
                    sink,
                    mode,
                    asm::dp::DpImm {
                        op: op.to_asm(),
                        s: true,
                        rd: Gpr(0),
                        rn,
                        imm: *imm,
                    },
                );
            }

            Inst::AdjustSp { amount } => {
                let inst = sp_adjust(*amount);
                if inst.can_encode(mode) {
                    put(sink, mode, inst);
                } else {
                    // A big frame: add the amount via the scratch register.
                    let value = inst.imm;
                    put(
                        sink,
                        mode,
                        asm::mov::Movw {
                            rd: ADDR_SCRATCH,
                            imm16: value & 0xffff,
                        },
                    );
                    if value >> 16 != 0 {
                        put(
                            sink,
                            mode,
                            asm::mov::Movt {
                                rd: ADDR_SCRATCH,
                                imm16: value >> 16,
                            },
                        );
                    }
                    put(
                        sink,
                        mode,
                        asm::dp::DpReg {
                            op: inst.op,
                            s: false,
                            rd: Gpr::SP,
                            rn: Gpr::SP,
                            rm: ADDR_SCRATCH,
                            shift: asm::dp::Shift::NONE,
                        },
                    );
                }
            }

            Inst::Load { rt, mem, kind } => {
                let rt = machreg_to_gpr(rt.to_reg());
                emit_load_store(sink, mode, rt, mem, state, LoadStore::Load(*kind));
            }
            Inst::Store { rt, mem, kind } => {
                let rt = machreg_to_gpr(*rt);
                emit_load_store(sink, mode, rt, mem, state, LoadStore::Store(*kind));
            }

            Inst::LoadAddr { rd, mem } => {
                let rd = machreg_to_gpr(rd.to_reg());
                match mem.resolve(state) {
                    ResolvedAMode::Imm { base, offset } => {
                        let add = |base, offset: i32| {
                            let (op, mag) = if offset < 0 {
                                (ALUOp::Sub, offset.unsigned_abs())
                            } else {
                                (ALUOp::Add, offset as u32)
                            };
                            asm::dp::DpImm {
                                op: op.to_asm(),
                                s: false,
                                rd,
                                rn: base,
                                imm: mag,
                            }
                        };
                        let (rn, offset) =
                            legalize_offset(sink, mode, machreg_to_gpr(base), offset, |offset| {
                                add(Gpr(0), offset).can_encode(mode)
                            });
                        put(sink, mode, add(rn, offset));
                    }
                    ResolvedAMode::Reg { base, index } => put(
                        sink,
                        mode,
                        asm::dp::DpReg {
                            op: DpOp::Add,
                            s: false,
                            rd,
                            rn: machreg_to_gpr(base),
                            rm: machreg_to_gpr(index),
                            shift: asm::dp::Shift::NONE,
                        },
                    ),
                }
            }

            Inst::Push { reg_list } => put(
                sink,
                mode,
                asm::mem::Push {
                    reg_list: (*reg_list) as u16,
                },
            ),
            Inst::Pop { reg_list } => put(
                sink,
                mode,
                asm::mem::Pop {
                    reg_list: (*reg_list) as u16,
                },
            ),

            Inst::Call { info } => {
                sink.add_reloc(Reloc::Arm32Call, &info.dest, 0);
                put(sink, mode, asm::branch::Bl { offset: 0 });
                emit_call_epilogue(sink, emit_info, state, info);
            }
            Inst::CallInd { info } => {
                let rm = machreg_to_gpr(info.dest);
                put(sink, mode, asm::branch::Blx { rm });
                emit_call_epilogue(sink, emit_info, state, info);
            }
            Inst::LoadExtName { rd, name, offset } => {
                let rd = machreg_to_gpr(rd.to_reg());
                // `ldr rd, [pc]` reads `pc` as this instruction's address + 8,
                // i.e. the inline literal placed two slots ahead.
                put(
                    sink,
                    mode,
                    asm::mem::LdrImm {
                        byte: false,
                        rt: rd,
                        rn: Gpr::PC,
                        offset: 0,
                    },
                );
                // `b .+8` branches over the literal (its `pc` is already the
                // instruction just past the `.word`, so the offset is 0).
                put(sink, mode, asm::branch::B { offset: 0 });
                // The literal: the symbol's absolute address plus `offset`,
                // supplied by the linker via an `Abs4` (32-bit absolute) reloc.
                sink.add_reloc(Reloc::Abs4, name.as_ref(), *offset);
                put_u32(sink, 0);
            }

            Inst::Jump { dest } => {
                let cur = sink.cur_offset();
                sink.use_label_at_offset(cur, *dest, LabelUse::Branch26);
                let cur = sink.cur_offset();
                sink.add_uncond_branch(cur, cur + BRANCH_SIZE, *dest);
                put(sink, mode, asm::branch::B { offset: 0 });
            }
            Inst::BrTable {
                index,
                tmp,
                targets,
            } => {
                let (default, entries) = targets.split_first().unwrap();
                let index = machreg_to_gpr(*index);
                let n = entries.len() as u32;

                // Bounds check: branch to the default block if `index >=u n`.
                let cmp_imm = asm::dp::DpImm {
                    op: CmpOp::Cmp.to_asm(),
                    s: true,
                    rd: Gpr(0),
                    rn: index,
                    imm: n,
                };
                if asm::encodable(n, mode) {
                    put(sink, mode, cmp_imm);
                } else {
                    let tmp = machreg_to_gpr(tmp.to_reg());
                    put(
                        sink,
                        mode,
                        asm::mov::Movw {
                            rd: tmp,
                            imm16: n & 0xffff,
                        },
                    );
                    if n >> 16 != 0 {
                        put(
                            sink,
                            mode,
                            asm::mov::Movt {
                                rd: tmp,
                                imm16: n >> 16,
                            },
                        );
                    }
                    put(
                        sink,
                        mode,
                        asm::dp::DpReg {
                            op: CmpOp::Cmp.to_asm(),
                            s: true,
                            rd: Gpr(0),
                            rn: index,
                            rm: tmp,
                            shift: asm::dp::Shift::NONE,
                        },
                    );
                }
                let cur = sink.cur_offset();
                sink.use_label_at_offset(cur, *default, LabelUse::Branch26);
                put(
                    sink,
                    mode,
                    asm::branch::BCond {
                        cond: Cond::Hs.to_asm(),
                        offset: 0,
                    },
                );

                // Jump into the inline table: `pc` reads as this instruction's
                // address + 8, so the table begins one slot after the filler.
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: DpOp::Add,
                        s: false,
                        rd: Gpr::PC,
                        rn: Gpr::PC,
                        rm: index,
                        shift: asm::dp::Shift {
                            kind: asm::dp::ShiftKind::Lsl,
                            amount: 2,
                        },
                    },
                ); // add pc, pc, index, lsl #2
                put(sink, mode, asm::dp::Nop); // nop (filler)
                for target in entries {
                    let cur = sink.cur_offset();
                    sink.use_label_at_offset(cur, *target, LabelUse::Branch26);
                    put(sink, mode, asm::branch::B { offset: 0 });
                }
            }
            Inst::CondBr {
                cond,
                taken,
                not_taken,
            } => {
                // Conditional branch to `taken`.
                let inverted = bytes_of(
                    mode,
                    asm::branch::BCond {
                        cond: cond.invert().to_asm(),
                        offset: 0,
                    },
                );
                let cur = sink.cur_offset();
                sink.use_label_at_offset(cur, *taken, LabelUse::Branch26);
                let cur = sink.cur_offset();
                sink.add_cond_branch(cur, cur + BRANCH_SIZE, *taken, &inverted);
                put(
                    sink,
                    mode,
                    asm::branch::BCond {
                        cond: cond.to_asm(),
                        offset: 0,
                    },
                );
                // Unconditional branch to `not_taken`.
                let cur = sink.cur_offset();
                sink.use_label_at_offset(cur, *not_taken, LabelUse::Branch26);
                let cur = sink.cur_offset();
                sink.add_uncond_branch(cur, cur + BRANCH_SIZE, *not_taken);
                put(sink, mode, asm::branch::B { offset: 0 });
            }

            Inst::Args { .. } | Inst::Rets { .. } => {
                // Pseudo-instructions: no machine code.
            }
        }

        // `BrTable` and calls emit variable-length sequences, so they are
        // exempt from the per-instruction worst-case-size check.
        let variable_length = matches!(
            self,
            Inst::BrTable { .. }
                | Inst::Args { .. }
                | Inst::Call { .. }
                | Inst::CallInd { .. }
                | Inst::UDivRem32 { .. }
                | Inst::AtomicRmw { .. }
                | Inst::AtomicCas { .. }
                | Inst::LoadExtName { .. }
        );
        let end = sink.cur_offset();
        debug_assert!(
            variable_length || (end - start) <= Inst::worst_case_size(),
            "instruction {self:?} exceeded worst-case size"
        );
    }

    fn pretty_print_inst(&self, state: &mut Self::State) -> String {
        self.print_with_state(state)
    }
}

/// The scratch register for materializing out-of-range address offsets. It is
/// never allocated (`ip`, r12).
const ADDR_SCRATCH: Gpr = Gpr(12);

/// If `offset` does not fit the addressing mode (as decided by `encodable`),
/// compute `base + offset` into the scratch register and return it with a zero
/// offset, else return `base` and `offset` unchanged.
fn legalize_offset(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    base: Gpr,
    offset: i32,
    encodable: impl FnOnce(i32) -> bool,
) -> (Gpr, i32) {
    if encodable(offset) {
        return (base, offset);
    }
    let value = offset as u32;
    put(
        sink,
        mode,
        asm::mov::Movw {
            rd: ADDR_SCRATCH,
            imm16: value & 0xffff,
        },
    );
    if value >> 16 != 0 {
        put(
            sink,
            mode,
            asm::mov::Movt {
                rd: ADDR_SCRATCH,
                imm16: value >> 16,
            },
        );
    }
    put(
        sink,
        mode,
        asm::dp::DpReg {
            op: DpOp::Add,
            s: false,
            rd: ADDR_SCRATCH,
            rn: base,
            rm: ADDR_SCRATCH,
            shift: asm::dp::Shift::NONE,
        },
    );
    (ADDR_SCRATCH, 0)
}

/// Emit the LDREX/op/STREX retry loop for an atomic read-modify-write.
///
/// The load zero-extends a sub-word value into `rd`; the store truncates. For
/// add/sub/and/or/xor/nand/xchg the low byte/halfword of the arithmetic is
/// correct regardless of the operand's upper bits, so no extension is needed.
/// The min/max comparisons do extend both inputs to the access width.
fn emit_atomic_rmw(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    state: &mut EmitState,
    op: AtomicRmwOp,
    size: AtomicSize,
    rd: Gpr,
    addr: Gpr,
    operand: Gpr,
    tmp1: Gpr,
    tmp2: Gpr,
) {
    let loop_lbl = sink.get_label();
    sink.bind_label(loop_lbl, state.ctrl_plane_mut());
    put(
        sink,
        mode,
        asm::sync::LoadEx {
            size: size.to_asm(),
            rt: rd,
            rn: addr,
        },
    ); // ldrex{,b,h} rd, [addr]

    // Compute the new value into tmp1.
    let alu = |sink: &mut MachBuffers<Inst>, op: ALUOp| {
        put(
            sink,
            mode,
            asm::dp::DpReg {
                op: op.to_asm(),
                s: false,
                rd: tmp1,
                rn: rd,
                rm: operand,
                shift: asm::dp::Shift::NONE,
            },
        );
    };
    match op {
        AtomicRmwOp::Add => alu(sink, ALUOp::Add),
        AtomicRmwOp::Sub => alu(sink, ALUOp::Sub),
        AtomicRmwOp::And => alu(sink, ALUOp::And),
        AtomicRmwOp::Or => alu(sink, ALUOp::Orr),
        AtomicRmwOp::Xor => alu(sink, ALUOp::Eor),
        AtomicRmwOp::Nand => {
            alu(sink, ALUOp::And);
            put(
                sink,
                mode,
                asm::dp::DpReg {
                    op: asm::dp::DpOp::Mvn,
                    s: false,
                    rd: tmp1,
                    rn: Gpr(0),
                    rm: tmp1,
                    shift: asm::dp::Shift::NONE,
                },
            ); // mvn tmp1, tmp1
        }
        AtomicRmwOp::Xchg => {
            put(
                sink,
                mode,
                asm::dp::DpReg {
                    op: asm::dp::DpOp::Mov,
                    s: false,
                    rd: tmp1,
                    rn: Gpr(0),
                    rm: operand,
                    shift: asm::dp::Shift::NONE,
                },
            ); // mov tmp1, operand
        }
        AtomicRmwOp::Umin | AtomicRmwOp::Umax | AtomicRmwOp::Smin | AtomicRmwOp::Smax => {
            let signed = matches!(op, AtomicRmwOp::Smin | AtomicRmwOp::Smax);
            let cond = match op {
                AtomicRmwOp::Umin => Cond::Lo,
                AtomicRmwOp::Umax => Cond::Hi,
                AtomicRmwOp::Smin => Cond::Lt,
                _ => Cond::Gt,
            };
            if size.is_subword() {
                // Extend both inputs to 32 bits so the comparison is correct,
                // using tmp1/tmp2 as scratch before selecting the result.
                let ext = size.extend_op(signed).to_asm();
                put(
                    sink,
                    mode,
                    asm::ext::Extend {
                        op: ext,
                        rd: tmp1,
                        rm: rd,
                        rotation: 0,
                    },
                ); // ext tmp1, rd
                put(
                    sink,
                    mode,
                    asm::ext::Extend {
                        op: ext,
                        rd: tmp2,
                        rm: operand,
                        rotation: 0,
                    },
                ); // ext tmp2, operand
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: CmpOp::Cmp.to_asm(),
                        s: true,
                        rd: Gpr(0),
                        rn: tmp1,
                        rm: tmp2,
                        shift: asm::dp::Shift::NONE,
                    },
                );
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd: tmp1,
                        rn: Gpr(0),
                        rm: operand,
                        shift: asm::dp::Shift::NONE,
                    },
                ); // mov tmp1, operand
                put_cond(sink, mode, cond.to_asm(), |cond| asm::dp::MovRegCond {
                    cond,
                    rd: tmp1,
                    rm: rd,
                }); // tmp1 = rd if cond
            } else {
                // tmp1 = operand; cmp rd, operand; tmp1 = rd if `cond`.
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: asm::dp::DpOp::Mov,
                        s: false,
                        rd: tmp1,
                        rn: Gpr(0),
                        rm: operand,
                        shift: asm::dp::Shift::NONE,
                    },
                );
                put(
                    sink,
                    mode,
                    asm::dp::DpReg {
                        op: CmpOp::Cmp.to_asm(),
                        s: true,
                        rd: Gpr(0),
                        rn: rd,
                        rm: operand,
                        shift: asm::dp::Shift::NONE,
                    },
                );
                put_cond(sink, mode, cond.to_asm(), |cond| asm::dp::MovRegCond {
                    cond,
                    rd: tmp1,
                    rm: rd,
                });
            }
        }
    }

    put(
        sink,
        mode,
        asm::sync::StoreEx {
            size: size.to_asm(),
            rd: tmp2,
            rt: tmp1,
            rn: addr,
        },
    ); // strex{,b,h} tmp2, tmp1, [addr]
    put(
        sink,
        mode,
        asm::dp::DpImm {
            op: CmpOp::Cmp.to_asm(),
            s: true,
            rd: Gpr(0),
            rn: tmp2,
            imm: 0,
        },
    ); // cmp tmp2, #0
    let cur = sink.cur_offset();
    sink.use_label_at_offset(cur, loop_lbl, LabelUse::Branch26);
    put(
        sink,
        mode,
        asm::branch::BCond {
            cond: Cond::Ne.to_asm(),
            offset: 0,
        },
    ); // bne loop
}

/// Emit the LDREX/compare/STREX retry loop for an atomic compare-and-swap.
fn emit_atomic_cas(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    state: &mut EmitState,
    size: AtomicSize,
    rd: Gpr,
    addr: Gpr,
    expected: Gpr,
    new: Gpr,
    tmp: Gpr,
) {
    let loop_lbl = sink.get_label();
    let done_lbl = sink.get_label();
    sink.bind_label(loop_lbl, state.ctrl_plane_mut());
    put(
        sink,
        mode,
        asm::sync::LoadEx {
            size: size.to_asm(),
            rt: rd,
            rn: addr,
        },
    ); // ldrex{,b,h} rd, [addr]
    // `rd` is zero-extended; compare it against a zero-extended `expected` so
    // only the accessed byte/halfword participates.
    if size.is_subword() {
        let ext = size.extend_op(false).to_asm();
        put(
            sink,
            mode,
            asm::ext::Extend {
                op: ext,
                rd: tmp,
                rm: expected,
                rotation: 0,
            },
        ); // uxt tmp, expected
        put(
            sink,
            mode,
            asm::dp::DpReg {
                op: CmpOp::Cmp.to_asm(),
                s: true,
                rd: Gpr(0),
                rn: rd,
                rm: tmp,
                shift: asm::dp::Shift::NONE,
            },
        ); // cmp rd, tmp
    } else {
        put(
            sink,
            mode,
            asm::dp::DpReg {
                op: CmpOp::Cmp.to_asm(),
                s: true,
                rd: Gpr(0),
                rn: rd,
                rm: expected,
                shift: asm::dp::Shift::NONE,
            },
        ); // cmp rd, expected
    }
    let cur = sink.cur_offset();
    sink.use_label_at_offset(cur, done_lbl, LabelUse::Branch26);
    put(
        sink,
        mode,
        asm::branch::BCond {
            cond: Cond::Ne.to_asm(),
            offset: 0,
        },
    ); // bne done
    put(
        sink,
        mode,
        asm::sync::StoreEx {
            size: size.to_asm(),
            rd: tmp,
            rt: new,
            rn: addr,
        },
    ); // strex{,b,h} tmp, new, [addr]
    put(
        sink,
        mode,
        asm::dp::DpImm {
            op: CmpOp::Cmp.to_asm(),
            s: true,
            rd: Gpr(0),
            rn: tmp,
            imm: 0,
        },
    ); // cmp tmp, #0
    let cur = sink.cur_offset();
    sink.use_label_at_offset(cur, loop_lbl, LabelUse::Branch26);
    put(
        sink,
        mode,
        asm::branch::BCond {
            cond: Cond::Ne.to_asm(),
            offset: 0,
        },
    ); // bne loop
    sink.bind_label(done_lbl, state.ctrl_plane_mut());
}

enum LoadStore {
    Load(LoadKind),
    Store(StoreKind),
}

fn emit_load_store(
    sink: &mut MachBuffers<Inst>,
    mode: asm::Mode,
    rt: Gpr,
    mem: &AMode,
    state: &EmitState,
    op: LoadStore,
) {
    use asm::mem::{HalfImm, HalfOp, LdrImm, LdrReg, StrImm, StrReg};
    match mem.resolve(state) {
        ResolvedAMode::Imm { base, offset } => {
            // Sub-word signed loads and halfword accesses have a narrower
            // offset range than word and byte ones.
            let wide = matches!(
                op,
                LoadStore::Load(LoadKind::Word | LoadKind::UByte)
                    | LoadStore::Store(StoreKind::Word | StoreKind::Byte)
            );
            let (rn, offset) =
                legalize_offset(sink, mode, machreg_to_gpr(base), offset, |offset| {
                    if wide {
                        asm::mem::ldr_offset_encodable(offset, mode)
                    } else {
                        asm::mem::half_offset_encodable(offset, mode)
                    }
                });
            let half = |op| HalfImm { op, rt, rn, offset };
            match op {
                LoadStore::Load(LoadKind::Word) => put(
                    sink,
                    mode,
                    LdrImm {
                        byte: false,
                        rt,
                        rn,
                        offset,
                    },
                ),
                LoadStore::Load(LoadKind::UByte) => put(
                    sink,
                    mode,
                    LdrImm {
                        byte: true,
                        rt,
                        rn,
                        offset,
                    },
                ),
                LoadStore::Load(LoadKind::SByte) => put(sink, mode, half(HalfOp::Ldrsb)),
                LoadStore::Load(LoadKind::UHalf) => put(sink, mode, half(HalfOp::Ldrh)),
                LoadStore::Load(LoadKind::SHalf) => put(sink, mode, half(HalfOp::Ldrsh)),
                LoadStore::Store(StoreKind::Word) => put(
                    sink,
                    mode,
                    StrImm {
                        byte: false,
                        rt,
                        rn,
                        offset,
                    },
                ),
                LoadStore::Store(StoreKind::Byte) => put(
                    sink,
                    mode,
                    StrImm {
                        byte: true,
                        rt,
                        rn,
                        offset,
                    },
                ),
                LoadStore::Store(StoreKind::Half) => put(sink, mode, half(HalfOp::Strh)),
            }
        }
        ResolvedAMode::Reg { base, index } => {
            let rn = machreg_to_gpr(base);
            let rm = machreg_to_gpr(index);
            match op {
                LoadStore::Load(LoadKind::Word) => put(
                    sink,
                    mode,
                    LdrReg {
                        byte: false,
                        rt,
                        rn,
                        rm,
                        shift: 0,
                    },
                ),
                LoadStore::Load(LoadKind::UByte) => put(
                    sink,
                    mode,
                    LdrReg {
                        byte: true,
                        rt,
                        rn,
                        rm,
                        shift: 0,
                    },
                ),
                LoadStore::Store(StoreKind::Word) => put(
                    sink,
                    mode,
                    StrReg {
                        byte: false,
                        rt,
                        rn,
                        rm,
                        shift: 0,
                    },
                ),
                LoadStore::Store(StoreKind::Byte) => put(
                    sink,
                    mode,
                    StrReg {
                        byte: true,
                        rt,
                        rn,
                        rm,
                        shift: 0,
                    },
                ),
                _ => unimplemented!("arm32: register-offset sub-word access not yet implemented"),
            }
        }
    }
}
