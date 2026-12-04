//! Speculation-hardening helpers for runtime code.
//!
//! Bounds checks in Rust are conditional branches, so on a mispredicted branch
//! code after a failed bounds check may speculatively execute with
//! out-of-bounds operands. Compiled Wasm code guards against this with
//! `select_spectre_guard`, which lowers to a conditional move that the CPU does
//! not predict. This module provides the same primitive for runtime code that
//! accesses memory on behalf of Wasm, such as the `memory.copy` and
//! `memory.fill` libcalls.
//!
//! Rust (as of our MSRV) has no select intrinsic that is guaranteed to lower to
//! a conditional move rather than a branch, so on our tier-1 platforms this is
//! implemented with inline assembly. Note that the comparison is performed
//! inside the assembly too, not just the conditional move: callers use these
//! helpers right after the corresponding architectural bounds check, at which
//! point the compiler knows the out-of-bounds condition is false and would be
//! free to constant-fold a condition computed in Rust.
//!
//! On other platforms, and under Miri, a plain Rust fallback is used which is
//! functionally identical but not guaranteed to be branchless.

mod imp {
    cfg_if::cfg_if! {
        if #[cfg(all(target_arch = "x86_64", not(miri)))] {
            mod x86_64;
            pub use x86_64::*;
        } else if #[cfg(all(target_arch = "aarch64", not(miri)))] {
            mod aarch64;
            pub use aarch64::*;
        } else {
            mod fallback;
            pub use fallback::*;
        }
    }
}

/// Returns `0` if `lhs > rhs` (unsigned), otherwise `value`, using a
/// conditional move rather than a branch on supported platforms.
#[inline(always)]
pub fn zero_if_ugt(lhs: usize, rhs: usize, value: usize) -> usize {
    imp::zero_if_ugt(lhs, rhs, value)
}

/// Speculation-hardens a host pointer `ptr` to `len` bytes at `offset` within
/// a region of `bound` bytes.
///
/// Returns `(ptr, len)` unchanged if `offset + len` neither overflows nor
/// exceeds `bound`, and `(null, 0)` otherwise.
///
/// This must be used only after the range has been architecturally
/// bounds-checked, so it never changes anything except under misspeculation
/// past that check. Both the pointer and the length are guarded: the host's
/// `memmove`/`memset` implementations do not access memory linearly from the
/// start (for example they may touch the end of the range first, or copy
/// backwards), so a null base with an unguarded length would still describe
/// an arbitrary range of memory.
///
/// To guard several ranges sharing one length, such as the source and
/// destination of a copy, chain the calls by passing the returned length into
/// the next call.
#[inline(always)]
pub fn guard_range(ptr: *mut u8, offset: usize, len: usize, bound: usize) -> (*mut u8, usize) {
    let end = offset.wrapping_add(len);
    let mut addr = ptr.addr();
    let mut len = len;

    // Out of bounds: `offset + len > bound`.
    addr = zero_if_ugt(end, bound, addr);
    len = zero_if_ugt(end, bound, len);

    // Overflow: `offset + len` wrapped around, so `offset > end`.
    addr = zero_if_ugt(offset, end, addr);
    len = zero_if_ugt(offset, end, len);

    (ptr.with_addr(addr), len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr;

    #[test]
    fn zero_if_ugt_works() {
        assert_eq!(zero_if_ugt(1, 2, 42), 42);
        assert_eq!(zero_if_ugt(2, 2, 42), 42);
        assert_eq!(zero_if_ugt(3, 2, 42), 0);
        assert_eq!(zero_if_ugt(usize::MAX, 0, 42), 0);
        assert_eq!(zero_if_ugt(0, usize::MAX, 42), 42);
        assert_eq!(zero_if_ugt(usize::MAX, usize::MAX, usize::MAX), usize::MAX);
    }

    #[test]
    fn guard_range_works() {
        let mut buf = [0u8; 16];
        let base = buf.as_mut_ptr();

        // In bounds, including exactly at the end and empty ranges.
        for (offset, len) in [(0, 16), (4, 8), (16, 0), (0, 0)] {
            let ptr = base.wrapping_add(offset);
            assert_eq!(guard_range(ptr, offset, len, 16), (ptr, len));
        }

        // Out of bounds.
        for (offset, len) in [(0, 17), (16, 1), (17, 0), (usize::MAX, 0)] {
            let ptr = base.wrapping_add(offset);
            assert_eq!(guard_range(ptr, offset, len, 16), (ptr::null_mut(), 0));
        }

        // `offset + len` overflows, wrapping to within `bound`.
        let (offset, len): (usize, usize) = (8, usize::MAX - 3);
        assert!(offset.wrapping_add(len) <= 16);
        let ptr = base.wrapping_add(offset);
        assert_eq!(guard_range(ptr, offset, len, 16), (ptr::null_mut(), 0));
    }
}
