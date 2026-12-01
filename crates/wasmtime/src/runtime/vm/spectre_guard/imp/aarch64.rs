//! AArch64 implementation of the Spectre guard primitives.

use core::arch::asm;

/// Returns `0` if `lhs > rhs` (unsigned), otherwise `value`.
///
/// Implemented as a `cmp` + `csel` sequence, which is not subject to branch
/// prediction, followed by a `csdb` barrier. That matches Cranelift's lowering
/// of `select_spectre_guard` on AArch64, following Arm's guidance that
/// conditional selects may otherwise be subject to value speculation. `csdb`
/// is encoded as `hint #20` so that it assembles without requiring any target
/// feature, and executes as a no-op on cores which predate it.
#[inline(always)]
pub fn zero_if_ugt(lhs: usize, rhs: usize, mut value: usize) -> usize {
    // SAFETY: this only operates on registers; it does not access memory or
    // the stack.
    unsafe {
        asm!(
            "cmp {lhs}, {rhs}",
            "csel {value}, xzr, {value}, hi",
            "hint #20", // csdb
            lhs = in(reg) lhs,
            rhs = in(reg) rhs,
            value = inout(reg) value,
            options(pure, nomem, nostack),
        );
    }
    value
}
