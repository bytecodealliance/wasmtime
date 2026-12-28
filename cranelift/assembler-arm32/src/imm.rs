//! The A32 "modified immediate" constant encoding.

use crate::Mode;

/// Decode a 12-bit A32 modified immediate (`rot:imm8`) to its value.
pub fn decode_modified_imm(enc: u32) -> u32 {
    let rot = (enc >> 8) & 0xf;
    let imm8 = enc & 0xff;
    imm8.rotate_right(2 * rot)
}

/// Encode `val` as an A32 modified immediate:
/// an 8-bit value rotated right by an even amount.
/// Returns the 12-bit field (`rot << 8 | imm8`) if `val` is representable.
pub fn encode_modified_imm(val: u32) -> Option<u32> {
    if val <= 0xff {
        return Some(val);
    }
    for rot in 1..16u32 {
        // The immediate is `imm8` rotated right by `2 * rot`; to recover imm8
        // we rotate `val` left by the same amount.
        let rotated = val.rotate_left(2 * rot);
        if rotated <= 0xff {
            return Some((rot << 8) | rotated);
        }
    }
    None
}

/// Decode a 12-bit T32 modified immediate
/// (`i:imm3:imm8`, "ThumbExpandImm") to its value.
/// Returns `None` for the unpredictable encodings
/// (a non-zero replicated byte pattern with `imm8 == 0`).
pub fn decode_thumb_modified_imm(enc: u32) -> Option<u32> {
    let imm8 = enc & 0xff;
    if (enc >> 10) & 3 == 0 {
        match (enc >> 8) & 3 {
            0 => Some(imm8),
            sel => {
                if imm8 == 0 {
                    return None;
                }
                Some(match sel {
                    1 => (imm8 << 16) | imm8,
                    2 => (imm8 << 24) | (imm8 << 8),
                    _ => imm8 * 0x0101_0101,
                })
            }
        }
    } else {
        let unrotated = 0x80 | (enc & 0x7f);
        Some(unrotated.rotate_right((enc >> 7) & 0x1f))
    }
}

/// Encode `val` as a T32 modified immediate (ThumbExpandImm):
/// `0x000000XY`, `0x00XY00XY`, `0xXY00XY00`, `0xXYXYXYXY`,
/// or an 8-bit value with the top bit set rotated right.
/// Returns the 12-bit field (`i:imm3:imm8`, in the order they appear in the
/// 12-bit value: bit 11 = `i`) if representable.
pub fn encode_thumb_modified_imm(val: u32) -> Option<u32> {
    if val <= 0xff {
        return Some(val);
    }
    let b0 = val & 0xff;
    if val == (b0 << 16 | b0) {
        return Some(0x100 | b0);
    }
    let b1 = (val >> 8) & 0xff;
    if val == (b1 << 24 | b1 << 8) {
        return Some(0x200 | b1);
    }
    if val == b0 * 0x0101_0101 {
        return Some(0x300 | b0);
    }
    for rot in 8..32u32 {
        let rotated = val.rotate_left(rot);
        if (0x80..=0xff).contains(&rotated) {
            return Some((rot << 7) | (rotated & 0x7f));
        }
    }
    None
}

/// Whether `value` can be encoded as a data-processing modified immediate in
/// the given instruction set mode: A32 rotated immediates for [`Mode::A32`],
/// ThumbExpandImm constants for [`Mode::T32`].
pub fn encodable(value: u32, mode: Mode) -> bool {
    match mode {
        Mode::A32 => encode_modified_imm(value).is_some(),
        Mode::T32 => encode_thumb_modified_imm(value).is_some(),
    }
}
