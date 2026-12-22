use crate::dsl::{Feature::*, Inst, Length::*, Location::*, TupleType::*};
use crate::dsl::{align, evex, fmt, inst, r, rex, rw, vex, w};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        // From 32-bit floating point.
        inst("cvtps2pd", fmt("A", [w(xmm1), r(xmm_m64)]), rex([0x0F, 0x5A]).r(), (_64b | compat) & sse2),
        inst("cvttps2dq", fmt("A", [w(xmm1), r(align(xmm_m128))]), rex([0xF3, 0x0F, 0x5B]).r(), (_64b | compat) & sse2),
        inst("cvtss2sd", fmt("A", [rw(xmm1), r(xmm_m32)]), rex([0xF3, 0x0F, 0x5A]).r(), (_64b | compat) & sse2),
        inst("cvtss2si", fmt("A", [w(r32), r(xmm_m32)]), rex([0xF3, 0x0F, 0x2D]).r(), (_64b | compat) & sse),
        inst("cvtss2si", fmt("AQ", [w(r64), r(xmm_m32)]), rex([0xF3, 0x0F, 0x2D]).w().r(), _64b & sse),
        inst("cvttss2si", fmt("A", [w(r32), r(xmm_m32)]), rex([0xF3, 0x0F, 0x2C]).r(), (_64b | compat) & sse),
        inst("cvttss2si", fmt("AQ", [w(r64), r(xmm_m32)]), rex([0xF3, 0x0F, 0x2C]).w().r(), _64b & sse),

        inst("vcvtps2pd", fmt("A", [w(xmm1), r(xmm_m64)]), vex(L128)._0f().op(0x5A).r(), (_64b | compat) & avx),
        inst("vcvttps2dq", fmt("A", [w(xmm1), r(xmm_m128)]), vex(L128)._f3()._0f().op(0x5B).r(), (_64b | compat) & avx),
        inst("vcvtss2sd", fmt("B", [w(xmm1), r(xmm2), r(xmm_m32)]), vex(LIG)._f3()._0f().op(0x5A).r(), (_64b | compat) & avx),
        inst("vcvtss2si", fmt("A", [w(r32), r(xmm_m32)]), vex(LIG)._f3()._0f().w0().op(0x2D).r(), (_64b | compat) & avx),
        inst("vcvtss2si", fmt("AQ", [w(r64), r(xmm_m32)]), vex(LIG)._f3()._0f().w1().op(0x2D).r(), _64b & avx),
        inst("vcvttss2si", fmt("A", [w(r32), r(xmm_m32)]), vex(LIG)._f3()._0f().w0().op(0x2C).r(), (_64b | compat) & avx),
        inst("vcvttss2si", fmt("AQ", [w(r64), r(xmm_m32)]), vex(LIG)._f3()._0f().w1().op(0x2C).r(), _64b & avx),

        // From 16-bit floating point (F16C).
        inst("vcvtph2ps", fmt("A", [w(xmm1), r(xmm_m64)]), vex(L128)._66()._0f38().w0().op(0x13).r(), (_64b | compat) & f16c),

        // From 64-bit floating point.
        inst("cvtpd2ps", fmt("A", [w(xmm1), r(align(xmm_m128))]), rex([0x66, 0x0F, 0x5A]).r(), (_64b | compat) & sse2),
        inst("cvttpd2dq", fmt("A", [w(xmm1), r(align(xmm_m128))]), rex([0x66, 0x0F, 0xE6]).r(), (_64b | compat) & sse2),
        inst("cvtsd2ss", fmt("A", [rw(xmm1), r(xmm_m64)]), rex([0xF2, 0x0F, 0x5A]).r(), (_64b | compat) & sse2),
        inst("cvtsd2si", fmt("A", [w(r32), r(xmm_m64)]), rex([0xF2, 0x0F, 0x2D]).r(), (_64b | compat) & sse2),
        inst("cvtsd2si", fmt("AQ", [w(r64), r(xmm_m64)]), rex([0xF2, 0x0F, 0x2D]).w().r(), _64b & sse2),
        inst("cvttsd2si", fmt("A", [w(r32), r(xmm_m64)]), rex([0xF2, 0x0F, 0x2C]).r(), (_64b | compat) & sse2),
        inst("cvttsd2si", fmt("AQ", [w(r64), r(xmm_m64)]), rex([0xF2, 0x0F, 0x2C]).w().r(), _64b & sse2),

        inst("vcvtpd2ps", fmt("A", [w(xmm1), r(xmm_m128)]), vex(L128)._66()._0f().op(0x5A).r(), (_64b | compat) & avx),
        inst("vcvttpd2dq", fmt("A", [w(xmm1), r(xmm_m128)]), vex(L128)._66()._0f().op(0xE6).r(), (_64b | compat) & avx),
        inst("vcvtsd2ss", fmt("B", [w(xmm1), r(xmm2), r(xmm_m64)]), vex(LIG)._f2()._0f().op(0x5A).r(), (_64b | compat) & avx),
        inst("vcvtsd2si", fmt("A", [w(r32), r(xmm_m64)]), vex(LIG)._f2()._0f().w0().op(0x2D).r(), (_64b | compat) & avx),
        inst("vcvtsd2si", fmt("AQ", [w(r64), r(xmm_m64)]), vex(LIG)._f2()._0f().w1().op(0x2D).r(), _64b & avx),
        inst("vcvttsd2si", fmt("A", [w(r32), r(xmm_m64)]), vex(LIG)._f2()._0f().w0().op(0x2C).r(), (_64b | compat) & avx),
        inst("vcvttsd2si", fmt("AQ", [w(r64), r(xmm_m64)]), vex(LIG)._f2()._0f().w1().op(0x2C).r(), _64b & avx),

        // From signed 32-bit integer.
        inst("cvtdq2ps", fmt("A", [w(xmm1), r(align(xmm_m128))]), rex([0x0F, 0x5B]).r(), (_64b | compat) & sse2),
        inst("cvtdq2pd", fmt("A", [w(xmm1), r(xmm_m64)]), rex([0xF3, 0x0F, 0xE6]).r(), (_64b | compat) & sse2),
        inst("cvtsi2ss", fmt("A", [rw(xmm1), r(rm32)]), rex([0xF3, 0x0F, 0x2A]).r(), (_64b | compat) & sse),
        inst("cvtsi2ss", fmt("AQ", [rw(xmm1), r(rm64)]), rex([0xF3, 0x0F, 0x2A]).w().r(), _64b & sse),
        inst("cvtsi2sd", fmt("A", [rw(xmm1), r(rm32)]), rex([0xF2, 0x0F, 0x2A]).r(), (_64b | compat) & sse2),
        inst("cvtsi2sd", fmt("AQ", [rw(xmm1), r(rm64)]), rex([0xF2, 0x0F, 0x2A]).w().r(), _64b & sse2),

        inst("vcvtdq2pd", fmt("A", [w(xmm1), r(xmm_m64)]), vex(L128)._f3()._0f().op(0xE6).r(), (_64b | compat) & avx),
        inst("vcvtdq2ps", fmt("A", [w(xmm1), r(xmm_m128)]), vex(L128)._0f().op(0x5B).r(), (_64b | compat) & avx),
        inst("vcvtsi2sd", fmt("B", [w(xmm1), r(xmm2), r(rm32)]), vex(LIG)._f2()._0f().w0().op(0x2A).r(), (_64b | compat) & avx),
        inst("vcvtsi2sd", fmt("BQ", [w(xmm1), r(xmm2), r(rm64)]), vex(LIG)._f2()._0f().w1().op(0x2A).r(), _64b & avx),
        inst("vcvtsi2ss", fmt("B", [w(xmm1), r(xmm2), r(rm32)]), vex(LIG)._f3()._0f().w0().op(0x2A).r(), (_64b | compat) & avx),
        inst("vcvtsi2ss", fmt("BQ", [w(xmm1), r(xmm2), r(rm64)]), vex(LIG)._f3()._0f().w1().op(0x2A).r(), _64b & avx),

        // Currently omitted as Cranelift doesn't need them but could be added
        // in the future:
        //
        // * cvtpd2dq
        // * cvtpd2pi
        // * cvtpi2pd
        // * cvtpi2ps
        // * cvtps2dq
        // * cvtps2pi
        // * cvttpd2pi
        // * cvttps2pi

        inst("vcvtudq2ps", fmt("A", [w(xmm1), r(xmm_m128)]), evex(L128, Full)._f2()._0f().w0().op(0x7A).r(), (_64b | compat) & avx512vl & avx512f),
        inst("vcvtudq2pd", fmt("A", [w(xmm1), r(xmm_m64)]), evex(L128, Half)._f3()._0f().w0().op(0x7A).r(), (_64b | compat) & avx512vl & avx512f),
        inst("vcvttps2udq", fmt("A", [w(xmm1), r(xmm_m128)]), evex(L128, Full)._0f().w0().op(0x78).r(), (_64b | compat) & avx512vl & avx512f),
        inst("vcvtusi2ss", fmt("A", [w(xmm1), r(xmm2), r(rm64)]), evex(LIG, Tuple1Scalar)._f3()._0f().w1().op(0x7B).r(), _64b & avx512f),
        inst("vcvtusi2sd", fmt("A", [w(xmm1), r(xmm2), r(rm64)]), evex(LIG, Tuple1Scalar)._f2()._0f().w1().op(0x7B).r(), _64b & avx512f),
        inst("vcvttss2usi", fmt("A", [w(r32), r(xmm_m32)]), evex(LIG, Tuple1Fixed)._f3()._0f().w0().op(0x78).r(), (_64b | compat) & avx512f),
        inst("vcvttss2usi", fmt("AQ", [w(r64), r(xmm_m32)]), evex(LIG, Tuple1Fixed)._f3()._0f().w1().op(0x78).r(), _64b & avx512f),
        inst("vcvttsd2usi", fmt("A", [w(r32), r(xmm_m64)]), evex(LIG, Tuple1Fixed)._f2()._0f().w0().op(0x78).r(), (_64b | compat) & avx512f),
        inst("vcvttsd2usi", fmt("AQ", [w(r64), r(xmm_m64)]), evex(LIG, Tuple1Fixed)._f2()._0f().w1().op(0x78).r(), _64b & avx512f),
        inst("vcvttpd2udq", fmt("A", [w(xmm1), r(xmm_m128)]), evex(L128, Full)._0f().w1().op(0x78).r(), (_64b | compat) & avx512vl & avx512f),
    ]
}
