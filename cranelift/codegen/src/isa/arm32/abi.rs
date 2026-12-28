//! Implementation of a standard Arm32 ABI.

use crate::CodegenResult;
use crate::ir;
use crate::ir::types::*;
use crate::ir::{Signature, Type};
use crate::isa;
use crate::isa::arm32::inst::*;
use crate::isa::arm32::settings::Flags as Arm32Flags;
use crate::machinst::*;
use crate::settings;
use alloc::{boxed::Box, vec::Vec};
use regalloc2::{MachineEnv, PRegSet};
use smallvec::{SmallVec, smallvec};

/// Support for the arm32 ABI from the callee side (within a function body).
pub(crate) type Arm32Callee = Callee<Arm32MachineDeps>;

/// arm32-specific ABI behavior. This struct just serves as an implementation
/// point for the trait; it is never actually instantiated.
pub struct Arm32MachineDeps;

impl IsaFlags for Arm32Flags {}

impl ABIMachineSpec for Arm32MachineDeps {
    type I = Inst;
    type F = Arm32Flags;

    /// 128 MB, as with the other backends, to avoid overflow with 32-bit
    /// arithmetic on stack offsets.
    const STACK_ARG_RET_SIZE_LIMIT: u32 = 128 * 1024 * 1024;

    fn word_bits() -> u32 {
        32
    }

    fn stack_align(_call_conv: isa::CallConv) -> u32 {
        // AAPCS requires 8-byte stack alignment at public interfaces.
        8
    }

    fn compute_arg_locs(
        call_conv: isa::CallConv,
        flags: &settings::Flags,
        params: &[ir::AbiParam],
        args_or_rets: ArgsOrRets,
        add_ret_area_ptr: bool,
        mut args: ArgsAccumulator,
    ) -> CodegenResult<(u32, Option<usize>)> {
        // Integer arguments/returns go in r0-r3 (r0-r1 for returns), the rest on
        // the stack. This is a simplified AAPCS.
        let (x_start, x_end) = match args_or_rets {
            ArgsOrRets::Args => (0u8, 3u8),
            ArgsOrRets::Rets => (0u8, 1u8),
        };
        let mut next_x_reg = x_start;
        let mut next_stack: u32 = 0;

        let ret_area_ptr = if add_ret_area_ptr {
            assert!(ArgsOrRets::Args == args_or_rets);
            let reg = xreg(next_x_reg);
            next_x_reg += 1;
            Some(ABIArg::reg(
                reg.to_real_reg().unwrap(),
                I32,
                ir::ArgumentExtension::None,
                ir::ArgumentPurpose::Normal,
            ))
        } else {
            None
        };

        for param in params {
            if let ir::ArgumentPurpose::StructArgument(_) = param.purpose {
                panic!("StructArgument parameters are not supported on arm32.");
            }

            let (rcs, reg_tys) = Inst::rc_for_type(&param.value_type)?;

            let mut slots = ABIArgSlotVec::new();
            for (rc, reg_ty) in rcs.iter().zip(reg_tys.iter()) {
                let reg = match rc {
                    RegClass::Int if next_x_reg <= x_end => {
                        let r = xreg(next_x_reg);
                        next_x_reg += 1;
                        Some(r)
                    }
                    RegClass::Int => None,
                    RegClass::Float | RegClass::Vector => {
                        unreachable!("arm32 has no float or vector registers yet")
                    }
                };
                if let Some(reg) = reg {
                    slots.push(ABIArgSlot::Reg {
                        reg: reg.to_real_reg().unwrap(),
                        ty: *reg_ty,
                        extension: param.extension,
                    });
                } else {
                    if args_or_rets == ArgsOrRets::Rets && !flags.enable_multi_ret_implicit_sret() {
                        return Err(crate::CodegenError::Unsupported(
                            "Too many return values to fit in registers.".into(),
                        ));
                    }
                    let size = core::cmp::max(reg_ty.bytes(), 4);
                    next_stack = align_to(next_stack, size);
                    slots.push(ABIArgSlot::Stack {
                        offset: next_stack as i64,
                        ty: *reg_ty,
                        extension: param.extension,
                    });
                    next_stack += size;
                }
            }
            args.push(ABIArg::Slots {
                slots,
                purpose: param.purpose,
            });
        }

        let pos = if let Some(ret_area_ptr) = ret_area_ptr {
            args.push_non_formal(ret_area_ptr);
            Some(args.args().len() - 1)
        } else {
            None
        };

        next_stack = align_to(next_stack, Self::stack_align(call_conv));
        Ok((next_stack, pos))
    }

    fn gen_load_stack(mem: StackAMode, into_reg: Writable<Reg>, _ty: Type) -> Inst {
        Inst::Load {
            rt: into_reg,
            mem: amode_from_stack(mem),
            kind: LoadKind::Word,
        }
    }

    fn gen_store_stack(mem: StackAMode, from_reg: Reg, _ty: Type) -> Inst {
        Inst::Store {
            rt: from_reg,
            mem: amode_from_stack(mem),
            kind: StoreKind::Word,
        }
    }

    fn gen_move(to_reg: Writable<Reg>, from_reg: Reg, ty: Type) -> Inst {
        Inst::gen_move(to_reg, from_reg, ty)
    }

    fn gen_extend(
        to_reg: Writable<Reg>,
        from_reg: Reg,
        signed: bool,
        from_bits: u8,
        to_bits: u8,
    ) -> Inst {
        let op = match (signed, from_bits, to_bits) {
            (false, 8, 32) => ExtOp::Uxtb,
            (false, 16, 32) => ExtOp::Uxth,
            (true, 8, 32) => ExtOp::Sxtb,
            (true, 16, 32) => ExtOp::Sxth,
            _ => unimplemented!("cannot extend {from_bits} to {to_bits} as signed? {signed}"),
        };
        Inst::ExtRR {
            op,
            rd: to_reg,
            rm: from_reg,
        }
    }

    fn get_ext_mode(
        _call_conv: isa::CallConv,
        specified: ir::ArgumentExtension,
        _location: ABIArgLocation,
    ) -> ir::ArgumentExtension {
        specified
    }

    fn gen_args(args: Box<[ArgPair]>) -> Inst {
        Inst::Args { args }
    }

    fn gen_rets(rets: Box<[RetPair]>) -> Inst {
        Inst::Rets { rets }
    }

    fn get_stacklimit_reg(_call_conv: isa::CallConv) -> Reg {
        spilltmp_reg()
    }

    fn gen_add_imm(
        _call_conv: isa::CallConv,
        into_reg: Writable<Reg>,
        from_reg: Reg,
        imm: u32,
    ) -> SmallInstVec<Inst> {
        // The stack-limit register (`ip`) is both source and destination here
        // and there is no second scratch register, so the addend is split into
        // byte-sized pieces: each is encodable as an immediate in both A32 and
        // T32.
        let mut insts = smallvec![];
        let mut from = from_reg;
        for k in 0..4 {
            let chunk = imm & (0xff << (8 * k));
            if chunk != 0 {
                insts.push(Inst::AluRRImm {
                    op: ALUOp::Add,
                    rd: into_reg,
                    rn: from,
                    imm: chunk,
                });
                from = into_reg.to_reg();
            }
        }
        if insts.is_empty() && from_reg != into_reg.to_reg() {
            insts.push(Inst::gen_move(into_reg, from_reg, I32));
        }
        insts
    }

    fn gen_stack_lower_bound_trap(limit_reg: Reg) -> SmallInstVec<Inst> {
        smallvec![
            Inst::CmpRR {
                op: CmpOp::Cmp,
                rn: stack_reg(),
                rm: limit_reg,
            },
            Inst::TrapIf {
                cond: Cond::Lo,
                code: ir::TrapCode::STACK_OVERFLOW,
            },
        ]
    }

    fn gen_stack_lower_bound_jump(
        _limit_reg: Reg,
        _handler: &ir::ExternalName,
    ) -> SmallInstVec<Inst> {
        unimplemented!("arm32: stack-limit handler jumps not yet implemented")
    }

    fn gen_get_stack_addr(mem: StackAMode, into_reg: Writable<Reg>) -> Inst {
        Inst::LoadAddr {
            rd: into_reg,
            mem: amode_from_stack(mem),
        }
    }

    fn gen_load_base_offset(
        into_reg: Writable<Reg>,
        base: Reg,
        offset: i32,
        _ty: Type,
    ) -> SmallInstVec<Inst> {
        let mem = AMode::RegOffset { rn: base, offset };
        smallvec![Inst::Load {
            rt: into_reg,
            mem,
            kind: LoadKind::Word,
        }]
    }

    fn gen_store_base_offset(
        base: Reg,
        offset: i32,
        from_reg: Reg,
        _ty: Type,
    ) -> SmallInstVec<Inst> {
        let mem = AMode::RegOffset { rn: base, offset };
        smallvec![Inst::Store {
            rt: from_reg,
            mem,
            kind: StoreKind::Word,
        }]
    }

    fn gen_sp_reg_adjust(amount: i32) -> SmallInstVec<Inst> {
        if amount == 0 {
            smallvec![]
        } else {
            smallvec![Inst::AdjustSp { amount }]
        }
    }

    fn gen_prologue_frame_setup(
        _call_conv: isa::CallConv,
        _flags: &settings::Flags,
        _isa_flags: &Arm32Flags,
        frame_layout: &FrameLayout,
    ) -> SmallInstVec<Inst> {
        let mut insts = smallvec![];
        if frame_layout.setup_area_size > 0 {
            // push {callee-saved registers, fp, lr}; fp = address of the saved
            // fp (`sp` when no register is pushed with it), which is where
            // the unwinder expects the `{fp, lr}` record.
            let saved = if pushes_clobbers_with_setup(frame_layout) {
                clobbered_gprs(frame_layout)
            } else {
                0
            };
            insts.push(Inst::Push {
                reg_list: saved | FP_LR_REG_LIST,
            });
            if saved == 0 {
                insts.push(Inst::MovReg {
                    rd: writable_fp_reg(),
                    rm: stack_reg(),
                });
            } else {
                insts.push(Inst::AluRRImm {
                    op: ALUOp::Add,
                    rd: writable_fp_reg(),
                    rn: stack_reg(),
                    imm: 4 * saved.count_ones(),
                });
            }
        }
        insts
    }

    fn gen_epilogue_frame_restore(
        call_conv: isa::CallConv,
        _flags: &settings::Flags,
        _isa_flags: &Arm32Flags,
        frame_layout: &FrameLayout,
    ) -> SmallInstVec<Inst> {
        let mut insts = smallvec![];
        if frame_layout.setup_area_size > 0 {
            // pop {callee-saved registers, fp, lr}, or `pc` instead of `lr`
            // where nothing is left to do after that (see `pops_pc`).
            let saved = if pushes_clobbers_with_setup(frame_layout) {
                clobbered_gprs(frame_layout)
            } else {
                0
            };
            let ret = if pops_pc(call_conv, frame_layout) {
                (1 << 11) | (1 << 15)
            } else {
                FP_LR_REG_LIST
            };
            insts.push(Inst::Pop {
                reg_list: saved | ret,
            });
        }
        insts
    }

    fn gen_return(
        call_conv: isa::CallConv,
        _isa_flags: &Arm32Flags,
        frame_layout: &FrameLayout,
    ) -> SmallInstVec<Inst> {
        if pops_pc(call_conv, frame_layout) {
            // The epilogue's `pop` already returned.
            smallvec![]
        } else {
            smallvec![Inst::Ret]
        }
    }

    fn gen_probestack(_insts: &mut SmallInstVec<Self::I>, _frame_size: u32) {
        unimplemented!("arm32: probestack not yet implemented")
    }

    fn gen_inline_probestack(
        _insts: &mut SmallInstVec<Self::I>,
        _call_conv: isa::CallConv,
        _frame_size: u32,
        _guard_size: u32,
    ) {
        unimplemented!("arm32: inline probestack not yet implemented")
    }

    fn gen_clobber_save(
        _call_conv: isa::CallConv,
        _flags: &settings::Flags,
        frame_layout: &FrameLayout,
    ) -> SmallVec<[Inst; 16]> {
        let mut insts = smallvec![];

        // Callee-saved registers are saved at the top of the frame (below the
        // `{fp, lr}` record) with `push`, together with fp and lr when
        // possible, see `gen_prologue_frame_setup`; the rest of the frame
        // (alignment padding, fixed stack slots, outgoing arguments) follows.
        let gprs = clobbered_gprs(frame_layout);
        if gprs != 0 && !pushes_clobbers_with_setup(frame_layout) {
            insts.push(Inst::Push { reg_list: gprs });
        }
        insts.extend(Self::gen_sp_reg_adjust(
            -(frame_below_pushes(frame_layout) as i32),
        ));
        insts
    }

    fn gen_clobber_restore(
        _call_conv: isa::CallConv,
        _flags: &settings::Flags,
        frame_layout: &FrameLayout,
    ) -> SmallVec<[Inst; 16]> {
        let mut insts = smallvec![];
        // Mirror `gen_clobber_save`.
        insts.extend(Self::gen_sp_reg_adjust(
            frame_below_pushes(frame_layout) as i32
        ));
        let gprs = clobbered_gprs(frame_layout);
        if gprs != 0 && !pushes_clobbers_with_setup(frame_layout) {
            insts.push(Inst::Pop { reg_list: gprs });
        }
        insts
    }

    fn gen_memcpy<F: FnMut(Type) -> Writable<Reg>>(
        _call_conv: isa::CallConv,
        _dst: Reg,
        _src: Reg,
        _size: usize,
        _alloc_tmp: F,
    ) -> SmallVec<[Self::I; 8]> {
        unimplemented!("arm32: memcpy not yet implemented")
    }

    fn get_number_of_spillslots_for_value(
        rc: RegClass,
        _target_vector_bytes: u32,
        _isa_flags: &Arm32Flags,
    ) -> u32 {
        match rc {
            RegClass::Int => 1,
            RegClass::Float | RegClass::Vector => {
                unimplemented!("arm32 has no float or vector registers yet")
            }
        }
    }

    fn get_machine_env(_flags: &settings::Flags, _call_conv: isa::CallConv) -> &MachineEnv {
        static MACHINE_ENV: MachineEnv = create_reg_environment();
        &MACHINE_ENV
    }

    fn get_regs_clobbered_by_call(
        _call_conv_of_callee: isa::CallConv,
        _is_exception: bool,
    ) -> PRegSet {
        DEFAULT_CLOBBERS
    }

    fn compute_frame_layout(
        call_conv: isa::CallConv,
        flags: &settings::Flags,
        _sig: &Signature,
        regs: &[Writable<RealReg>],
        function_calls: FunctionCalls,
        incoming_args_size: u32,
        tail_args_size: u32,
        stackslots_size: u32,
        fixed_frame_storage_size: u32,
        outgoing_args_size: u32,
    ) -> FrameLayout {
        let is_callee_saved = |reg: &Writable<RealReg>| match call_conv {
            isa::CallConv::PreserveAll => true,
            _ => DEFAULT_CALLEE_SAVES.contains(reg.to_reg().into()),
        };
        let mut regs: Vec<Writable<RealReg>> =
            regs.iter().cloned().filter(is_callee_saved).collect();
        regs.sort_unstable();

        let clobber_size = compute_clobber_size(&regs);

        let setup_area_size = if flags.preserve_frame_pointers()
            || function_calls != FunctionCalls::None
            || incoming_args_size > 0
            || clobber_size > 0
            || fixed_frame_storage_size > 0
        {
            8 // FP, LR
        } else {
            0
        };

        FrameLayout {
            word_bytes: 4,
            incoming_args_size,
            tail_args_size,
            setup_area_size,
            clobber_size,
            fixed_frame_storage_size,
            stackslots_size,
            outgoing_args_size,
            clobbered_callee_saves: regs,
            function_calls,
        }
    }

    fn retval_temp_reg(_call_conv_of_callee: isa::CallConv) -> Writable<Reg> {
        // r2 is caller-saved and never used to return a value. r12 (ip) would
        // not do: storing the temporary to a distant spill slot computes the
        // slot's address in r12.
        writable_xreg(2)
    }
}

/// Register-list mask for `{fp, lr}` (r11 and r14), as used by push/pop.
// TODO: AAPCS for Thumb uses r7 as the frame pointer. Following it needs the
// ISA flags in `get_machine_env` (r7 would have to leave the allocatable set
// in Thumb mode); until then Thumb mode keeps r11 like A32 does.
const FP_LR_REG_LIST: u32 = (1 << 11) | (1 << 14);

/// The callee-saved general registers this function saves, as a register
/// list (bit `n` for `rn`).
fn clobbered_gprs(frame_layout: &FrameLayout) -> u32 {
    let mut list = 0;
    for reg in &frame_layout.clobbered_callee_saves {
        if reg.to_reg().class() == RegClass::Int {
            list |= 1 << reg.to_reg().hw_enc();
        }
    }
    debug_assert_eq!(list & ((1 << 11) | (1 << 13) | (1 << 14) | (1 << 15)), 0);
    list
}

/// Whether the callee-saved general registers are pushed by the same `push`
/// as `fp` and `lr` (with `fp` pointing at the saved `fp` in the middle of
/// it), rather than by a `push` of their own below the `{fp, lr}` record.
/// The latter is needed when a `return_call` here needs more incoming
/// argument space than we were called with: then the record is moved down
/// right after being pushed, which has to be the only thing above it.
fn pushes_clobbers_with_setup(frame_layout: &FrameLayout) -> bool {
    frame_layout.setup_area_size > 0
        && frame_layout.tail_args_size == frame_layout.incoming_args_size
}

/// Whether the epilogue returns by popping the return address into `pc`
/// instead of into `lr` followed by `bx lr`. Not possible when the stack
/// pointer still has to be adjusted afterwards (the `tail` convention pops
/// the arguments).
fn pops_pc(call_conv: isa::CallConv, frame_layout: &FrameLayout) -> bool {
    frame_layout.setup_area_size > 0
        && !(call_conv == isa::CallConv::Tail && frame_layout.tail_args_size > 0)
}

/// The size of the part of the frame that the prologue allocates with a
/// separate stack pointer adjustment after pushing the callee-saved
/// registers: alignment padding, the fixed stack slots and the outgoing
/// arguments.
fn frame_below_pushes(frame_layout: &FrameLayout) -> u32 {
    let pushed = 4 * clobbered_gprs(frame_layout).count_ones();
    frame_layout.clobber_size - pushed
        + frame_layout.fixed_frame_storage_size
        + frame_layout.outgoing_args_size
}

/// Convert a `StackAMode` (a nominal stack reference) into an `AMode` that is
/// resolved against the frame layout at emit time.
fn amode_from_stack(mem: StackAMode) -> AMode {
    match mem {
        StackAMode::IncomingArg(off, stack_args_size) => AMode::IncomingArg {
            offset: i64::from(stack_args_size) - off,
        },
        StackAMode::Slot(off) => AMode::SlotOffset { offset: off },
        StackAMode::OutgoingArg(off) => AMode::SPOffset { offset: off },
    }
}

/// Callee-saved registers under AAPCS: GPRs r4-r11.
const DEFAULT_CALLEE_SAVES: PRegSet = PRegSet::empty()
    .with(preg(4))
    .with(preg(5))
    .with(preg(6))
    .with(preg(7))
    .with(preg(8))
    .with(preg(9))
    .with(preg(10))
    .with(preg(11));

/// Caller-saved (clobbered) registers: GPRs r0-r3 and r12.
const DEFAULT_CLOBBERS: PRegSet = PRegSet::empty()
    .with(preg(0))
    .with(preg(1))
    .with(preg(2))
    .with(preg(3))
    .with(preg(12));

fn compute_clobber_size(clobbers: &[Writable<RealReg>]) -> u32 {
    let mut size = 0;
    for reg in clobbers {
        match reg.to_reg().class() {
            RegClass::Int => size += 4,
            RegClass::Float | RegClass::Vector => {
                unreachable!("arm32 has no float or vector registers yet")
            }
        }
    }
    align_to(size, 8)
}
