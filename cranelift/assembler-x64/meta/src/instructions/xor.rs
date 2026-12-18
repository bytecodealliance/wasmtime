use crate::dsl::{Feature::*, Inst, Length::*, Location::*, TupleType::*};
use crate::dsl::{align, evex, fmt, inst, r, rex, rw, sxl, sxq, vex, w};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        inst("xor", fmt("I8", [rw(al), r(imm8)]), rex(0x34).ib(), _64b | compat),
        inst("xor", fmt("I16", [rw(ax), r(imm16)]), rex([0x66, 0x35]).iw(), _64b | compat),
        inst("xor", fmt("I32", [rw(eax), r(imm32)]), rex(0x35).id(), _64b | compat),
        inst("xor", fmt("I64_SXL", [rw(rax), sxq(imm32)]), rex(0x35).w().id(), _64b),
        inst("xor", fmt("MI8", [rw(rm8), r(imm8)]), rex(0x80).digit(6).ib(), _64b | compat),
        inst("xor", fmt("MI16", [rw(rm16), r(imm16)]), rex([0x66, 0x81]).digit(6).iw(), _64b | compat),
        inst("xor", fmt("MI32", [rw(rm32), r(imm32)]), rex(0x81).digit(6).id(), _64b | compat),
        inst("xor", fmt("MI64_SXL", [rw(rm64), sxq(imm32)]), rex(0x81).w().digit(6).id(), _64b),
        inst("xor", fmt("MI32_SXB", [rw(rm32), sxl(imm8)]), rex(0x83).digit(6).ib(), _64b | compat),
        inst("xor", fmt("MI64_SXB", [rw(rm64), sxq(imm8)]), rex(0x83).w().digit(6).ib(), _64b),
        inst("xor", fmt("MR8", [rw(rm8), r(r8)]), rex(0x30).r(), _64b | compat),
        inst("xor", fmt("MR16", [rw(rm16), r(r16)]), rex([0x66, 0x31]).r(), _64b | compat),
        inst("xor", fmt("MR32", [rw(rm32), r(r32)]), rex(0x31).r(), _64b | compat),
        inst("xor", fmt("MR64", [rw(rm64), r(r64)]), rex(0x31).w().r(), _64b),
        inst("xor", fmt("RM8", [rw(r8), r(rm8)]), rex(0x32).r(), _64b | compat),
        inst("xor", fmt("RM16", [rw(r16), r(rm16)]), rex([0x66, 0x33]).r(), _64b | compat),
        inst("xor", fmt("RM32", [rw(r32), r(rm32)]), rex(0x33).r(), _64b | compat),
        inst("xor", fmt("RM64", [rw(r64), r(rm64)]), rex(0x33).w().r(), _64b),
        // APX: NDD form of `XOR`, promoted into EVEX map 4.
        inst("xor", fmt("RVM8", [r(r8b), w(r8a), r(rm8)]), evex(L128, Full).map4().w0().nd().op(0x30).r(), _64b & apx),
        inst("xor", fmt("RVM16", [r(r16b), w(r16a), r(rm16)]), evex(L128, Full)._66().map4().w0().nd().op(0x31).r(), _64b & apx),
        inst("xor", fmt("RVM64", [r(r64b), w(r64a), r(rm64)]), evex(L128, Full).map4().w1().nd().op(0x31).r(), _64b & apx),
        inst("xor", fmt("RVM32", [r(r32b), w(r32a), r(rm32)]), evex(L128, Full).map4().w0().nd().op(0x31).r(), _64b & apx),
        // `LOCK`-prefixed memory-writing instructions.
        inst("lock xor", fmt("MI8", [rw(m8), r(imm8)]), rex([0xf0, 0x80]).digit(6).ib(), _64b | compat),
        inst("lock xor", fmt("MI16", [rw(m16), r(imm16)]), rex([0xf0, 0x66, 0x81]).digit(6).iw(), _64b | compat),
        inst("lock xor", fmt("MI32", [rw(m32), r(imm32)]), rex([0xf0, 0x81]).digit(6).id(), _64b | compat),
        inst("lock xor", fmt("MI64_SXL", [rw(m64), sxq(imm32)]), rex([0xf0, 0x81]).w().digit(6).id(), _64b),
        inst("lock xor", fmt("MI32_SXB", [rw(m32), sxl(imm8)]), rex([0xf0, 0x83]).digit(6).ib(), _64b | compat),
        inst("lock xor", fmt("MI64_SXB", [rw(m64), sxq(imm8)]), rex([0xf0, 0x83]).w().digit(6).ib(), _64b),
        inst("lock xor", fmt("MR8", [rw(m8), r(r8)]), rex([0xf0, 0x30]).r(), _64b | compat),
        inst("lock xor", fmt("MR16", [rw(m16), r(r16)]), rex([0xf0, 0x66, 0x31]).r(), _64b | compat),
        inst("lock xor", fmt("MR32", [rw(m32), r(r32)]), rex([0xf0, 0x31]).r(), _64b | compat),
        inst("lock xor", fmt("MR64", [rw(m64), r(r64)]), rex([0xf0, 0x31]).w().r(), _64b),
        // Vector instructions.
        inst("xorps", fmt("A", [rw(xmm1), r(align(xmm_m128))]), rex([0x0F, 0x57]).r(), (_64b | compat) & sse).alt(avx, "vxorps_b"),
        inst("xorpd", fmt("A", [rw(xmm1), r(align(xmm_m128))]), rex([0x66, 0x0F, 0x57]).r(), (_64b | compat) & sse2).alt(avx, "vxorpd_b"),
        inst("pxor", fmt("A", [rw(xmm1), r(align(xmm_m128))]), rex([0x66, 0x0F, 0xEF]).r(), (_64b | compat) & sse2).alt(avx, "vpxor_b"),
        inst("vxorps", fmt("B", [w(xmm1), r(xmm2), r(xmm_m128)]), vex(L128)._0f().op(0x57).r(), (_64b | compat) & avx),
        inst("vxorpd", fmt("B", [w(xmm1), r(xmm2), r(xmm_m128)]), vex(L128)._66()._0f().op(0x57).r(), (_64b | compat) & avx),
        inst("vpxor", fmt("B", [w(xmm1), r(xmm2), r(xmm_m128)]), vex(L128)._66()._0f().op(0xEF).r(), (_64b | compat) & avx),
    ]
}
