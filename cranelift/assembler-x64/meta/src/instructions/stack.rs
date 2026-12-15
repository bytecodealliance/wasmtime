use crate::dsl::{Feature::*, Inst, Location::*};
use crate::dsl::{fmt, inst, r, rex, sxq, w};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        inst("pop", fmt("M16", [w(rm16)]), rex([0x66, 0x8F]).digit(0), _64b | compat),
        inst("pop", fmt("M64", [w(rm64)]), rex(0x8F).digit(0), _64b),
        inst("pop", fmt("O16", [w(r16)]), rex([0x66, 0x58]).rw(), _64b | compat),
        inst("pop", fmt("O64", [w(r64)]), rex(0x58).ro(), _64b),
        inst("push", fmt("M16", [r(rm16)]), rex([0x66, 0xFF]).digit(6), _64b | compat),
        inst("push", fmt("M64", [r(rm64)]), rex(0xFF).digit(6), _64b),
        inst("push", fmt("O16", [r(r16)]), rex([0x66, 0x50]).rw(), _64b | compat),
        inst("push", fmt("O64", [r(r64)]), rex(0x50).ro(), _64b),
        inst("push", fmt("I8", [r(sxq(imm8))]), rex(0x6A).ib(), _64b | compat),
        inst("push", fmt("I16", [r(imm16)]), rex([0x66, 0x68]).iw(), _64b | compat),
        inst("push", fmt("I32", [r(sxq(imm32))]), rex(0x68).id(), _64b | compat),
    ]
}
