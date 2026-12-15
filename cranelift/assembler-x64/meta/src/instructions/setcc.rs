use crate::dsl::{Eflags::*, Feature::*, Inst, Location::*};
use crate::dsl::{fmt, inst, rex, w};

#[rustfmt::skip] // Keeps instructions on a single line.
pub fn list() -> Vec<Inst> {
    vec![
        // Note that the Intel manual lists several mnemonics for most
        // condition codes (e.g., `setae`, `setnb`, `setnc`); only the one Intel
        // XED prints is defined here.
        //
        // Also note that the `digit(0)` annotation here is not mentioned in the
        // manual's description for the encoding of these instructions. This is
        // due to:
        //
        // > The reg field of the ModR/M byte is not used for the SETCC
        // > instruction and those opcode bits are ignored by the processor.
        //
        // Here 0 is used in the reg field to match what other assemblers look
        // like they're doing of setting the reg bits to zero.
        inst("setnbe", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x97]).digit(0), _64b | compat),
        inst("setnb", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x93]).digit(0), _64b | compat),
        inst("setb", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x92]).digit(0), _64b | compat),
        inst("setbe", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x96]).digit(0), _64b | compat),
        inst("setz", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x94]).digit(0), _64b | compat),
        inst("setnle", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9f]).digit(0), _64b | compat),
        inst("setnl", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9d]).digit(0), _64b | compat),
        inst("setl", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9c]).digit(0), _64b | compat),
        inst("setle", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9e]).digit(0), _64b | compat),
        inst("setnz", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x95]).digit(0), _64b | compat),
        inst("setno", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x91]).digit(0), _64b | compat),
        inst("setnp", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9b]).digit(0), _64b | compat),
        inst("setns", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x99]).digit(0), _64b | compat),
        inst("seto", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x90]).digit(0), _64b | compat),
        inst("setp", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x9a]).digit(0), _64b | compat),
        inst("sets", fmt("M8", [w(rm8)]).flags(R), rex([0x0f, 0x98]).digit(0), _64b | compat),
    ]
}
