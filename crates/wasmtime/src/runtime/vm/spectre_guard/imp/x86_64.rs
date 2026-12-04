//! x86-64 implementation of the Spectre guard primitives.

use core::arch::asm;

/// Returns `0` if `lhs > rhs` (unsigned), otherwise `value`.
///
/// Implemented as a `cmp` + `cmova` sequence, which is not subject to branch
/// prediction.
#[inline(always)]
pub fn zero_if_ugt(lhs: usize, rhs: usize, mut value: usize) -> usize {
    // SAFETY: this only operates on registers; it does not access memory or
    // the stack.
    unsafe {
        asm!(
            "cmp {lhs}, {rhs}",
            "cmova {value}, {zero}",
            lhs = in(reg) lhs,
            rhs = in(reg) rhs,
            zero = in(reg) 0usize,
            value = inout(reg) value,
            options(pure, nomem, nostack),
        );
    }
    value
}
