//! Portable fallback for the Spectre guard primitives, used on platforms
//! without an inline-assembly implementation and under Miri.
//!
//! This is functionally identical but is not guaranteed to compile to a
//! branchless sequence, so it provides no speculation hardening guarantee.

/// Returns `0` if `lhs > rhs` (unsigned), otherwise `value`.
#[inline(always)]
pub fn zero_if_ugt(lhs: usize, rhs: usize, value: usize) -> usize {
    if lhs > rhs { 0 } else { value }
}
