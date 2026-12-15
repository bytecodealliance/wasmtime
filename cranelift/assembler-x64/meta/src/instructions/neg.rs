use crate::dsl::{Feature::*, Inst, Location::*};
use crate::dsl::{fmt, inst, rex, rw};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        // Two's complement negation.
        inst("neg", fmt("M8", [rw(rm8)]), rex(0xF6).digit(3), _64b | compat),
        inst("neg", fmt("M16", [rw(rm16)]), rex([0x66, 0xF7]).digit(3), _64b | compat),
        inst("neg", fmt("M32", [rw(rm32)]), rex(0xF7).digit(3), _64b | compat),
        inst("neg", fmt("M64", [rw(rm64)]), rex(0xF7).w().digit(3), _64b),
        // One's complement negation.
        inst("not", fmt("M8", [rw(rm8)]), rex(0xF6).digit(2), _64b | compat),
        inst("not", fmt("M16", [rw(rm16)]), rex([0x66, 0xF7]).digit(2), _64b | compat),
        inst("not", fmt("M32", [rw(rm32)]), rex(0xF7).digit(2), _64b | compat),
        inst("not", fmt("M64", [rw(rm64)]), rex(0xF7).w().digit(2), _64b),
    ]
}
