pub mod encode {
    use crate::{CodeSink, inst};

    /// `NOP`
    pub fn nop_1b(_: &inst::nop_1b, buf: &mut impl CodeSink) {
        buf.put1(0x90);
    }

    /// `66 NOP`
    pub fn nop_2b(_: &inst::nop_2b, buf: &mut impl CodeSink) {
        buf.put1(0x66);
        buf.put1(0x90);
    }

    /// `NOP DWORD ptr [EAX]`
    pub fn nop_3b(_: &inst::nop_3b, buf: &mut impl CodeSink) {
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x00);
    }

    /// `NOP DWORD ptr [EAX + 00H]`
    pub fn nop_4b(_: &inst::nop_4b, buf: &mut impl CodeSink) {
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x40);
        buf.put1(0x00);
    }

    /// `NOP DWORD ptr [EAX + EAX*1 + 00H]`
    pub fn nop_5b(_: &inst::nop_5b, buf: &mut impl CodeSink) {
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x44);
        buf.put2(0x00_00);
    }

    /// `66 NOP DWORD ptr [EAX + EAX*1 + 00H]`
    pub fn nop_6b(_: &inst::nop_6b, buf: &mut impl CodeSink) {
        buf.put1(0x66);
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x44);
        buf.put2(0x00_00);
    }

    /// `NOP DWORD ptr [EAX + 00000000H]`
    pub fn nop_7b(_: &inst::nop_7b, buf: &mut impl CodeSink) {
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x80);
        buf.put4(0x00_00_00_00);
    }

    /// `NOP DWORD ptr [EAX + EAX*1 + 00000000H]`
    pub fn nop_8b(_: &inst::nop_8b, buf: &mut impl CodeSink) {
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x84);
        buf.put1(0x00);
        buf.put4(0x00_00_00_00);
    }

    /// `66 NOP DWORD ptr [EAX + EAX*1 + 00000000H]`
    pub fn nop_9b(_: &inst::nop_9b, buf: &mut impl CodeSink) {
        buf.put1(0x66);
        buf.put1(0x0F);
        buf.put1(0x1F);
        buf.put1(0x84);
        buf.put1(0x00);
        buf.put4(0x00_00_00_00);
    }
}

pub mod display {
    use crate::inst;
    use crate::{Amode, Gpr, GprMem, Registers, Size};
    use core::fmt;

    /// The Intel-syntax size prefix of a memory operand of `size`.
    fn ptr(size: Size) -> &'static str {
        match size {
            Size::Byte => "byte ptr",
            Size::Word => "word ptr",
            Size::Doubleword => "dword ptr",
            Size::Quadword => "qword ptr",
        }
    }

    pub fn call_d(f: &mut fmt::Formatter, inst: &inst::call_d) -> fmt::Result {
        let inst::call_d { imm32 } = inst;
        display_displacement(f, inst.mnemonic(), i64::from(imm32.value()) + 5)
    }

    pub fn nop_1b(f: &mut fmt::Formatter, _: &inst::nop_1b) -> fmt::Result {
        write!(f, "nop")
    }

    pub fn nop_2b(f: &mut fmt::Formatter, _: &inst::nop_2b) -> fmt::Result {
        // XED spells the operand-size prefix out for the two-byte form.
        write!(f, "data16 nop")
    }

    pub fn nop_3b(f: &mut fmt::Formatter, _: &inst::nop_3b) -> fmt::Result {
        write!(f, "nop dword ptr [rax]")
    }

    pub fn nop_4b(f: &mut fmt::Formatter, _: &inst::nop_4b) -> fmt::Result {
        write!(f, "nop dword ptr [rax]")
    }

    pub fn nop_5b(f: &mut fmt::Formatter, _: &inst::nop_5b) -> fmt::Result {
        write!(f, "nop dword ptr [rax+rax*1]")
    }

    pub fn nop_6b(f: &mut fmt::Formatter, _: &inst::nop_6b) -> fmt::Result {
        write!(f, "nop word ptr [rax+rax*1]")
    }

    pub fn nop_7b(f: &mut fmt::Formatter, _: &inst::nop_7b) -> fmt::Result {
        write!(f, "nop dword ptr [rax]")
    }

    pub fn nop_8b(f: &mut fmt::Formatter, _: &inst::nop_8b) -> fmt::Result {
        write!(f, "nop dword ptr [rax+rax*1]")
    }

    pub fn nop_9b(f: &mut fmt::Formatter, _: &inst::nop_9b) -> fmt::Result {
        write!(f, "nop word ptr [rax+rax*1]")
    }

    pub fn xchg_rm8<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        inst: &inst::xchg_rm8<R>,
    ) -> fmt::Result {
        let inst::xchg_rm8 { r8, m8 } = inst;
        xchg_rm::<R>(f, r8, m8, Size::Byte)
    }

    pub fn xchg_rm16<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        inst: &inst::xchg_rm16<R>,
    ) -> fmt::Result {
        let inst::xchg_rm16 { r16, m16 } = inst;
        xchg_rm::<R>(f, r16, m16, Size::Word)
    }

    pub fn xchg_rm32<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        inst: &inst::xchg_rm32<R>,
    ) -> fmt::Result {
        let inst::xchg_rm32 { r32, m32 } = inst;
        xchg_rm::<R>(f, r32, m32, Size::Doubleword)
    }

    pub fn xchg_rm64<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        inst: &inst::xchg_rm64<R>,
    ) -> fmt::Result {
        let inst::xchg_rm64 { r64, m64 } = inst;
        xchg_rm::<R>(f, r64, m64, Size::Quadword)
    }

    /// Swap the order of printing (memory first) to match XED.
    fn xchg_rm<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        reg: &Gpr<R::ReadWriteGpr>,
        mem: &Amode<R::ReadGpr>,
        size: Size,
    ) -> fmt::Result {
        let reg = reg.to_string(size);
        let ptr = ptr(size);
        write!(f, "xchg {ptr} {mem}, {reg}")
    }

    pub fn sar_m1_8<R: Registers>(f: &mut fmt::Formatter, inst: &inst::sar_m1_8<R>) -> fmt::Result {
        let inst::sar_m1_8 { rm8 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm8, Size::Byte)
    }

    pub fn sar_m1_16<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::sar_m1_16<R>,
    ) -> fmt::Result {
        let inst::sar_m1_16 { rm16 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm16, Size::Word)
    }

    pub fn sar_m1_32<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::sar_m1_32<R>,
    ) -> fmt::Result {
        let inst::sar_m1_32 { rm32 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm32, Size::Doubleword)
    }

    pub fn sar_m1_64<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::sar_m1_64<R>,
    ) -> fmt::Result {
        let inst::sar_m1_64 { rm64 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm64, Size::Quadword)
    }

    pub fn shl_m1_8<R: Registers>(f: &mut fmt::Formatter, inst: &inst::shl_m1_8<R>) -> fmt::Result {
        let inst::shl_m1_8 { rm8 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm8, Size::Byte)
    }

    pub fn shl_m1_16<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shl_m1_16<R>,
    ) -> fmt::Result {
        let inst::shl_m1_16 { rm16 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm16, Size::Word)
    }

    pub fn shl_m1_32<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shl_m1_32<R>,
    ) -> fmt::Result {
        let inst::shl_m1_32 { rm32 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm32, Size::Doubleword)
    }

    pub fn shl_m1_64<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shl_m1_64<R>,
    ) -> fmt::Result {
        let inst::shl_m1_64 { rm64 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm64, Size::Quadword)
    }

    pub fn shr_m1_8<R: Registers>(f: &mut fmt::Formatter, inst: &inst::shr_m1_8<R>) -> fmt::Result {
        let inst::shr_m1_8 { rm8 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm8, Size::Byte)
    }

    pub fn shr_m1_16<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shr_m1_16<R>,
    ) -> fmt::Result {
        let inst::shr_m1_16 { rm16 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm16, Size::Word)
    }

    pub fn shr_m1_32<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shr_m1_32<R>,
    ) -> fmt::Result {
        let inst::shr_m1_32 { rm32 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm32, Size::Doubleword)
    }

    pub fn shr_m1_64<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::shr_m1_64<R>,
    ) -> fmt::Result {
        let inst::shr_m1_64 { rm64 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm64, Size::Quadword)
    }

    pub fn ror_m1_8<R: Registers>(f: &mut fmt::Formatter, inst: &inst::ror_m1_8<R>) -> fmt::Result {
        let inst::ror_m1_8 { rm8 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm8, Size::Byte)
    }

    pub fn ror_m1_16<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::ror_m1_16<R>,
    ) -> fmt::Result {
        let inst::ror_m1_16 { rm16 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm16, Size::Word)
    }

    pub fn ror_m1_32<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::ror_m1_32<R>,
    ) -> fmt::Result {
        let inst::ror_m1_32 { rm32 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm32, Size::Doubleword)
    }

    pub fn ror_m1_64<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::ror_m1_64<R>,
    ) -> fmt::Result {
        let inst::ror_m1_64 { rm64 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm64, Size::Quadword)
    }

    pub fn rol_m1_8<R: Registers>(f: &mut fmt::Formatter, inst: &inst::rol_m1_8<R>) -> fmt::Result {
        let inst::rol_m1_8 { rm8 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm8, Size::Byte)
    }

    pub fn rol_m1_16<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::rol_m1_16<R>,
    ) -> fmt::Result {
        let inst::rol_m1_16 { rm16 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm16, Size::Word)
    }

    pub fn rol_m1_32<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::rol_m1_32<R>,
    ) -> fmt::Result {
        let inst::rol_m1_32 { rm32 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm32, Size::Doubleword)
    }

    pub fn rol_m1_64<R: Registers>(
        f: &mut fmt::Formatter,
        inst: &inst::rol_m1_64<R>,
    ) -> fmt::Result {
        let inst::rol_m1_64 { rm64 } = inst;
        shift_m1::<R>(f, inst.mnemonic(), rm64, Size::Quadword)
    }

    fn shift_m1<R: Registers>(
        f: &mut fmt::Formatter<'_>,
        mnemonic: &str,
        rm: &GprMem<R::ReadWriteGpr, R::ReadGpr>,
        size: Size,
    ) -> fmt::Result {
        // XED always states the implicit shift count.
        let op = rm.to_string(size, ptr(size));
        write!(f, "{mnemonic} {op}, 0x1")
    }

    pub fn jmp_d8(f: &mut fmt::Formatter<'_>, jmp: &inst::jmp_d8) -> fmt::Result {
        let inst::jmp_d8 { imm8 } = jmp;
        display_displacement(f, "jmp", i64::from(imm8.value()) + 2)
    }

    pub fn jmp_d32(f: &mut fmt::Formatter<'_>, jmp: &inst::jmp_d32) -> fmt::Result {
        let inst::jmp_d32 { imm32 } = jmp;
        display_displacement(f, "jmp", i64::from(imm32.value()) + 5)
    }

    macro_rules! jcc {
        ($($j8:ident / $j32:ident;)*) => ($(
            pub fn $j8(f: &mut fmt::Formatter<'_>, jmp: &inst::$j8) -> fmt::Result {
                let inst::$j8 { imm8 } = jmp;
                display_displacement(f, &jmp.mnemonic(), i64::from(imm8.value()) + 2)
            }

            pub fn $j32(f: &mut fmt::Formatter<'_>, jmp: &inst::$j32) -> fmt::Result {
                let inst::$j32 { imm32 } = jmp;
                display_displacement(f, &jmp.mnemonic(), i64::from(imm32.value()) + 6)
            }
        )*)
    }

    jcc! {
        jnbe_d8 / jnbe_d32;
        jnb_d8 / jnb_d32;
        jb_d8 / jb_d32;
        jbe_d8 / jbe_d32;
        jz_d8 / jz_d32;
        jnle_d8 / jnle_d32;
        jnl_d8 / jnl_d32;
        jl_d8 / jl_d32;
        jle_d8 / jle_d32;
        jnz_d8 / jnz_d32;
        jno_d8 / jno_d32;
        jnp_d8 / jnp_d32;
        jns_d8 / jns_d32;
        jo_d8 / jo_d32;
        jp_d8 / jp_d32;
        js_d8 / js_d32;
    }

    fn display_displacement(
        f: &mut fmt::Formatter<'_>,
        mnemonic: &str,
        displacement: i64,
    ) -> fmt::Result {
        // XED always writes the target in hexadecimal.
        write!(f, "{mnemonic} {displacement:#x}")
    }
}

pub mod visit {
    use crate::inst::*;
    use crate::{Amode, Fixed, Gpr, GprMem, RegisterVisitor, Registers, gpr};

    pub fn mulx_rvm32<R: Registers>(
        mulx: &mut mulx_rvm32<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        visit_mulx(
            &mut mulx.r32a,
            &mut mulx.r32b,
            &mut mulx.rm32,
            &mut mulx.edx,
            visitor,
        )
    }

    pub fn mulx_rvm64<R: Registers>(
        mulx: &mut mulx_rvm64<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        visit_mulx(
            &mut mulx.r64a,
            &mut mulx.r64b,
            &mut mulx.rm64,
            &mut mulx.rdx,
            visitor,
        )
    }

    /// Both mulxl and mulxq have custom register allocator behavior where if the
    /// two writable registers are the same then only one is flagged as writable.
    /// That represents how when they're both the same only one register is written,
    /// not both.
    fn visit_mulx<R: Registers>(
        ra: &mut Gpr<R::WriteGpr>,
        rb: &mut Gpr<R::WriteGpr>,
        src1: &mut GprMem<R::ReadGpr, R::ReadGpr>,
        src2: &mut Fixed<R::ReadGpr, { gpr::enc::RDX }>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        if ra == rb {
            visitor.write_gpr(ra.as_mut());
            *rb = *ra;
        } else {
            visitor.write_gpr(ra.as_mut());
            visitor.write_gpr(rb.as_mut());
        }
        visitor.read_gpr_mem(src1);
        let enc = src2.expected_enc();
        visitor.fixed_read_gpr(&mut src2.0, enc);
    }

    pub fn lock_xadd_mr8<R: Registers>(
        lock_xadd: &mut lock_xadd_mr8<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        let lock_xadd_mr8 { r8, m8 } = lock_xadd;
        lock_xadd_mr(r8, m8, visitor)
    }

    pub fn lock_xadd_mr16<R: Registers>(
        lock_xadd: &mut lock_xadd_mr16<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        let lock_xadd_mr16 { r16, m16 } = lock_xadd;
        lock_xadd_mr(r16, m16, visitor)
    }

    pub fn lock_xadd_mr32<R: Registers>(
        lock_xadd: &mut lock_xadd_mr32<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        let lock_xadd_mr32 { r32, m32 } = lock_xadd;
        lock_xadd_mr(r32, m32, visitor)
    }

    pub fn lock_xadd_mr64<R: Registers>(
        lock_xadd: &mut lock_xadd_mr64<R>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        let lock_xadd_mr64 { r64, m64 } = lock_xadd;
        lock_xadd_mr(r64, m64, visitor)
    }

    /// Intel says the memory operand comes first, but regalloc requires the
    /// register operand comes first, so the custom visit implementation here
    /// resolves that.
    fn lock_xadd_mr<R: Registers>(
        reg: &mut Gpr<R::ReadWriteGpr>,
        mem: &mut Amode<R::ReadGpr>,
        visitor: &mut impl RegisterVisitor<R>,
    ) {
        visitor.read_write_gpr(reg.as_mut());
        visitor.read_amode(mem);
    }
}
