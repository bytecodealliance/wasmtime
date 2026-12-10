use crate::dsl::{Feature::*, Inst, Length::*, Location::*};
use crate::dsl::{align, fmt, inst, r, rex, rw, vex, w};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        // Galois field affine transformation.
        inst("gf2p8affineqb", fmt("A", [rw(xmm1), r(align(xmm_m128)), r(imm8)]), rex([0x66, 0x0F, 0x3A, 0xCE]).r().ib(), (_64b | compat) & gfni),
        inst("vgf2p8affineqb", fmt("B", [w(xmm1), r(xmm2), r(xmm_m128), r(imm8)]), vex(L128)._66()._0f3a().w1().op(0xCE).r().ib(), (_64b | compat) & avx & gfni),
    ]
}
