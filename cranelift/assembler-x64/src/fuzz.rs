//! A fuzz testing oracle for roundtrip assembly-disassembly.
//!
//! This contains manual implementations of the `Arbitrary` trait for types
//! throughout this crate to avoid depending on the `arbitrary` crate
//! unconditionally (use the `fuzz` feature instead).

use std::println;
use std::string::{String, ToString};
use std::vec::Vec;

use crate::{
    AmodeOffset, AmodeOffsetPlusKnownOffset, AsReg, CodeSink, DeferredTarget, Fixed, Gpr, Inst,
    KnownOffset, NonRspGpr, Registers, TrapCode, Xmm,
};
use arbitrary::{Arbitrary, Result, Unstructured};

/// Take a random assembly instruction and check its encoding and
/// pretty-printing against a known-good disassembler, Intel XED.
///
/// # Panics
///
/// This function panics to express failure as expected by the `arbitrary`
/// fuzzer infrastructure. It may fail during assembly, disassembly, or when
/// comparing the disassembled strings.
pub fn roundtrip(inst: &Inst<FuzzRegs>) {
    // Check that we can actually assemble and print this instruction.
    let assembled = assemble(inst);
    let actual = inst.to_string();
    let Some(expected) = disassemble_xed(&assembled, inst) else {
        return;
    };

    // Check that our pretty-printed output matches the known-good output. Our
    // `;; ...` annotations of implicit operands and trap codes have no XED
    // equivalent, and XED pads the mnemonic with extra spaces.
    let actual = remove_after_semicolon(&actual);
    if !expected.split_whitespace().eq(actual.split_whitespace()) {
        println!("> {inst}");
        println!("  debug: {inst:x?}");
        println!("  assembled: {}", pretty_print_hexadecimal(&assembled));
        println!("  expected (xed): {expected}");
        println!("  actual (to_string): {actual}");
        assert_eq!(expected, actual);
    }
}

/// Use this assembler to emit machine code into a byte buffer.
///
/// This will skip any traps or label registrations, but this is fine for the
/// single-instruction disassembly we're doing here.
fn assemble(inst: &Inst<FuzzRegs>) -> Vec<u8> {
    let mut sink = TestCodeSink::default();
    inst.encode(&mut sink);
    sink.patch_labels_as_if_they_referred_to_end();
    sink.buf
}

#[derive(Default)]
struct TestCodeSink {
    buf: Vec<u8>,
    offsets_using_label: Vec<usize>,
}

impl TestCodeSink {
    /// References to labels, e.g. RIP-relative addressing, is stored with an
    /// adjustment that takes into account the distance from the relative offset
    /// to the end of the instruction, where the offset is relative to. That
    /// means that to indeed make the offset relative to the end of the
    /// instruction, which is what we pretend all labels are bound to, it's
    /// required that this adjustment is taken into account.
    ///
    /// This function will iterate over all labels bound to this code sink and
    /// pretend the label is found at the end of the `buf`. That means that the
    /// distance from the label to the end of `buf` minus 4, which is the width
    /// of the offset, is added to what's already present in the encoding buffer.
    ///
    /// This is effectively undoing the `bytes_at_end` adjustment that's part of
    /// `Amode::RipRelative` addressing.
    fn patch_labels_as_if_they_referred_to_end(&mut self) {
        let len = i32::try_from(self.buf.len()).unwrap();
        for offset in self.offsets_using_label.iter() {
            let range = self.buf[*offset..].first_chunk_mut::<4>().unwrap();
            let offset = i32::try_from(*offset).unwrap() + 4;
            let rel_distance = len - offset;
            *range = (i32::from_le_bytes(*range) + rel_distance).to_le_bytes();
        }
    }
}

impl CodeSink for TestCodeSink {
    fn put1(&mut self, v: u8) {
        self.buf.extend_from_slice(&[v]);
    }

    fn put2(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn put4(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn put8(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn add_trap(&mut self, _: TrapCode) {}

    fn use_target(&mut self, _: DeferredTarget) {
        let offset = self.buf.len();
        self.offsets_using_label.push(offset);
    }

    fn known_offset(&self, target: KnownOffset) -> i32 {
        panic!("unsupported known target {target:?}")
    }
}

/// Disassemble a single instruction with Intel XED, returning its Intel-syntax
/// string, or `None` if XED does not work on this platform.
fn disassemble_xed(assembled: &[u8], original: &Inst<FuzzRegs>) -> Option<String> {
    // XED does not support big-endian hosts and seems like it just reads
    // everything in native-endian order which disassembles incorrectly.
    if cfg!(target_endian = "big") {
        return None;
    }
    match xed::decode_intel(assembled) {
        Ok(s) => Some(s),
        Err(e) => {
            println!("> {original}");
            println!("  debug: {original:x?}");
            println!("  assembled: {}", pretty_print_hexadecimal(assembled));
            panic!("{e}");
        }
    }
}

mod xed {
    use core::ffi::{CStr, c_char, c_int, c_uint};
    use std::format;
    use std::string::{String, ToString};
    use std::sync::Once;

    // Defined in `src/xed-shim.c`.
    unsafe extern "C" {
        fn cranelift_xed_tables_init();
        fn cranelift_xed_decode_intel(
            bytes: *const u8,
            len: c_uint,
            buf: *mut c_char,
            buf_len: c_int,
        ) -> *const c_char;
    }

    /// Decode exactly one instruction and format it in Intel syntax.
    pub fn decode_intel(inst: &[u8]) -> Result<String, String> {
        // XED requires a one-time global table initialization before any
        // decode.
        static INIT: Once = Once::new();
        INIT.call_once(|| unsafe { cranelift_xed_tables_init() });

        let mut buf = [0u8; 256];
        unsafe {
            let error = cranelift_xed_decode_intel(
                inst.as_ptr(),
                inst.len().try_into().unwrap(),
                buf.as_mut_ptr().cast(),
                buf.len().try_into().unwrap(),
            );
            if !error.is_null() {
                let error = CStr::from_ptr(error).to_string_lossy();
                return Err(format!("xed failed to decode: {error}"));
            }
        }
        Ok(CStr::from_bytes_until_nul(&buf)
            .map_err(|e| e.to_string())?
            .to_str()
            .map_err(|e| format!("xed returned invalid UTF-8: {e}"))?
            .to_string())
    }
}

fn pretty_print_hexadecimal(hex: &[u8]) -> String {
    use core::fmt::Write;
    let mut s = String::with_capacity(hex.len() * 2);
    for b in hex {
        write!(&mut s, "{b:02X}").unwrap();
    }
    s
}

/// Remove everything after the first semicolon in the disassembly and trim any
/// trailing spaces. This is necessary to remove the implicit operands and trap
/// codes we end up printing for Cranelift's sake.
fn remove_after_semicolon(dis: &str) -> &str {
    match dis.find(';') {
        None => dis,
        Some(idx) => {
            let (prefix, _) = dis.split_at(idx);
            prefix.trim()
        }
    }
}

#[test]
fn remove_after_semicolon_test() {
    assert_eq!(
        remove_after_semicolon("imul byte ptr [rcx+0x7658eddd] ;; implicit: ax"),
        "imul byte ptr [rcx+0x7658eddd]"
    );
}

/// Fuzz-specific registers.
///
/// For the fuzzer, we do not need any fancy register types; see [`FuzzReg`].
#[derive(Clone, Arbitrary, Debug)]
pub struct FuzzRegs;

impl Registers for FuzzRegs {
    type ReadGpr = FuzzReg;
    type ReadWriteGpr = FuzzReg;
    type WriteGpr = FuzzReg;
    type ReadXmm = FuzzReg;
    type ReadWriteXmm = FuzzReg;
    type WriteXmm = FuzzReg;
}

/// A simple `u8` register type for fuzzing only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuzzReg(u8);

impl<'a> Arbitrary<'a> for FuzzReg {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(Self(u.int_in_range(0..=15)?))
    }
}

impl AsReg for FuzzReg {
    fn new(enc: u8) -> Self {
        Self(enc)
    }
    fn enc(&self) -> u8 {
        self.0
    }
}

impl Arbitrary<'_> for AmodeOffset {
    fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
        // Custom implementation to try to generate some "interesting" offsets.
        // For example choose either an arbitrary 8-bit or 32-bit number as the
        // base, and then optionally shift that number to the left to create
        // multiples of constants. This can help stress some of the more
        // interesting encodings in EVEX instructions for example.
        let base = if u.arbitrary()? {
            i32::from(u.arbitrary::<i8>()?)
        } else {
            u.arbitrary::<i32>()?
        };
        Ok(match u.int_in_range(0..=5)? {
            0 => AmodeOffset::ZERO,
            n => AmodeOffset::new(base << (n - 1)),
        })
    }
}

impl Arbitrary<'_> for AmodeOffsetPlusKnownOffset {
    fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
        // For now, we don't generate offsets (TODO).
        Ok(Self {
            simm32: AmodeOffset::arbitrary(u)?,
            offset: None,
        })
    }
}

impl<R: AsReg, const E: u8> Arbitrary<'_> for Fixed<R, E> {
    fn arbitrary(_: &mut Unstructured<'_>) -> Result<Self> {
        Ok(Self::new(E))
    }
}

impl<R: AsReg> Arbitrary<'_> for NonRspGpr<R> {
    fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
        use crate::gpr::enc::*;
        let gpr = u.choose(&[
            RAX, RCX, RDX, RBX, RBP, RSI, RDI, R8, R9, R10, R11, R12, R13, R14, R15,
        ])?;
        Ok(Self::new(R::new(*gpr)))
    }
}
impl<'a, R: AsReg> Arbitrary<'a> for Gpr<R> {
    fn arbitrary(u: &mut Unstructured<'a>) -> Result<Self> {
        Ok(Self(R::new(u.int_in_range(0..=15)?)))
    }
}
impl<'a, R: AsReg> Arbitrary<'a> for Xmm<R> {
    fn arbitrary(u: &mut Unstructured<'a>) -> Result<Self> {
        Ok(Self(R::new(u.int_in_range(0..=15)?)))
    }
}

/// Helper trait that's used to be the same as `Registers` except with an extra
/// `for<'a> Arbitrary<'a>` bound on all of the associated types.
pub trait RegistersArbitrary:
    Registers<
        ReadGpr: for<'a> Arbitrary<'a>,
        ReadWriteGpr: for<'a> Arbitrary<'a>,
        WriteGpr: for<'a> Arbitrary<'a>,
        ReadXmm: for<'a> Arbitrary<'a>,
        ReadWriteXmm: for<'a> Arbitrary<'a>,
        WriteXmm: for<'a> Arbitrary<'a>,
    >
{
}

impl<R> RegistersArbitrary for R
where
    R: Registers,
    R::ReadGpr: for<'a> Arbitrary<'a>,
    R::ReadWriteGpr: for<'a> Arbitrary<'a>,
    R::WriteGpr: for<'a> Arbitrary<'a>,
    R::ReadXmm: for<'a> Arbitrary<'a>,
    R::ReadWriteXmm: for<'a> Arbitrary<'a>,
    R::WriteXmm: for<'a> Arbitrary<'a>,
{
}

#[cfg(test)]
mod test {
    use super::*;
    use arbtest::arbtest;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn smoke() {
        let count = AtomicUsize::new(0);
        arbtest(|u| {
            let inst: Inst<FuzzRegs> = u.arbitrary()?;
            roundtrip(&inst);
            println!("#{}: {inst}", count.fetch_add(1, Ordering::SeqCst));
            Ok(())
        })
        .budget_ms(1_000);

        // This will run the `roundtrip` fuzzer for one second. To repeatably
        // test a single input, append `.seed(0x<failing seed>)`.
    }

    #[test]
    fn callq() {
        for i in -500..500 {
            println!("immediate: {i}");
            let inst = crate::inst::call_d::new(i);
            roundtrip(&inst.into());
        }
    }

    /// Byte-level encoding check for the APX NDD (new-data-destination) form of
    /// `ADD`, promoted into EVEX "map 4" via the extended-EVEX prefix.
    ///
    /// We assert the exact bytes in addition to round-tripping through XED so
    /// that the encoding is pinned down independently of the oracle. With
    /// `ND = 1` the architectural destination is the `vvvv`-encoded register, so
    /// the `RVM` operands are `[ModRM.reg source, vvvv destination, ModRM.rm
    /// source]`. For `addq %rax, %rcx, %rdx` (destination `%rax` = 0 in `vvvv`,
    /// source `%rcx` = 1 in ModRM.reg, source `%rdx` = 2 in ModRM.rm), `W = 1`,
    /// `ND = 1`, `NF = 0`, the expected sequence is:
    ///
    /// ```text
    ///   62 F4 FC 18 01 CA
    ///   ^^ ^^ ^^ ^^ ^^ ^^
    ///   |  |  |  |  |  └ ModRM: mod=11 reg=rcx r/m=rdx
    ///   |  |  |  |  └ opcode 0x01 (ADD r/m, reg)
    ///   |  |  |  └ P2: ND=1 (bit4), V4=1 (bit3, inverted), NF=0
    ///   |  |  └ P1: W=1, vvvv=~rax=1111, U=1, pp=00
    ///   |  └ P0: R3 X3 B3 R4 = 1111, B4=0, map=100 (map 4)
    ///   └ EVEX identifier
    /// ```
    #[test]
    fn apx_add_rvm64_ndd_encoding() {
        use crate::inst::add_rvm64;
        // Format is `RVM` = [ModRM.reg source, vvvv destination, ModRM.rm
        // source], so the constructor arguments are (reg source = %rcx,
        // destination = %rax, r/m source = %rdx).
        let inst = add_rvm64::<FuzzRegs>::new(FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC1801CA");
    }

    /// Companion to [`apx_add_rvm64_ndd_encoding`] covering a memory operand.
    ///
    /// APX map-4 instructions are legacy instructions promoted into EVEX, so
    /// their `disp8` keeps legacy semantics: a plain byte offset. The
    /// compressed-displacement scheme that divides `disp8` by a tuple-derived
    /// factor `N` applies only to the vector EVEX encodings. Encoding
    /// `0x50(%rdi)` must therefore emit `0x50` and not `0x50 / 16 = 0x05`,
    /// which would silently address the wrong memory.
    #[test]
    fn apx_add_rvm64_ndd_disp8_is_unscaled() {
        use crate::inst::add_rvm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = add_rvm64::<FuzzRegs>::new(FuzzReg::new(7), FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418017F50");
    }

    /// Byte-level encoding check for the APX NDD (new-data-destination) form of
    /// `SUB`, promoted into EVEX "map 4" via the extended-EVEX prefix.
    ///
    /// Operand placement is the same as [`apx_add_rvm64_ndd_encoding`]: in `RVM`
    /// format the constructor arguments are `[ModRM.reg source,
    /// vvvv destination, ModRM.rm source]`. For `subq %rax, %rcx, %rdx`
    /// (destination `%rax` = 0 in `vvvv`, source `%rcx` = 1 in ModRM.reg,
    /// source `%rdx` = 2 in ModRM.rm), `W = 1`, `ND = 1`, `NF = 0`, and the
    /// legacy `SUB r/m, reg` opcode byte is `0x29`.
    #[test]
    fn apx_sub_rvm64_ndd_encoding() {
        use crate::inst::sub_rvm64;

        let inst = sub_rvm64::<FuzzRegs>::new(FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC1829CA");
    }

    /// Companion to [`apx_sub_rvm64_ndd_encoding`] covering a memory operand.
    #[test]
    fn apx_sub_rvm64_ndd_disp8_is_unscaled() {
        use crate::inst::sub_rvm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = sub_rvm64::<FuzzRegs>::new(FuzzReg::new(7), FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418297F50");
    }

    #[test]
    fn apx_and_rvm64_ndd_encoding() {
        use crate::inst::and_rvm64;

        let inst = and_rvm64::<FuzzRegs>::new(FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC1821CA");
    }

    #[test]
    fn apx_and_rvm64_ndd_disp8_is_unscaled() {
        use crate::inst::and_rvm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = and_rvm64::<FuzzRegs>::new(FuzzReg::new(7), FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418217F50");
    }

    #[test]
    fn apx_or_rvm64_ndd_encoding() {
        use crate::inst::or_rvm64;

        let inst = or_rvm64::<FuzzRegs>::new(FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC1809CA");
    }

    #[test]
    fn apx_or_rvm64_ndd_disp8_is_unscaled() {
        use crate::inst::or_rvm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = or_rvm64::<FuzzRegs>::new(FuzzReg::new(7), FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418097F50");
    }

    #[test]
    fn apx_xor_rvm64_ndd_encoding() {
        use crate::inst::xor_rvm64;

        let inst = xor_rvm64::<FuzzRegs>::new(FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC1831CA");
    }

    #[test]
    fn apx_xor_rvm64_ndd_disp8_is_unscaled() {
        use crate::inst::xor_rvm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = xor_rvm64::<FuzzRegs>::new(FuzzReg::new(7), FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418317F50");
    }

    /// Byte-level encoding check for the APX NDD form of `NEG`.
    ///
    /// `NEG` is a one-source instruction encoded with a `/3` opcode extension,
    /// so ModRM.reg holds the digit rather than a register. In `VM` format the
    /// constructor arguments are `[vvvv destination, ModRM.rm source]`. For a
    /// destination of `%rax` (0, in `vvvv`) and a source of `%rdx` (2, in
    /// ModRM.rm) with `W = 1` and `ND = 1`, the expected sequence is:
    ///
    /// ```text
    ///   62 F4 FC 18 F7 DA
    ///   ^^ ^^ ^^ ^^ ^^ ^^
    ///   |  |  |  |  |  `- ModRM: mod=11, reg=/3, r/m=rdx
    ///   |  |  |  |  `- opcode 0xF7 (group 3)
    ///   |  |  |  `- P2: ND=1, V4=1 (inverted), NF=0
    ///   |  |  `- P1: W=1, vvvv=~rax=1111, pp=00
    ///   |  `- P0: inverted R/X/B bits, map=100 (map 4)
    ///   `- EVEX identifier
    /// ```
    #[test]
    fn apx_negq_vm_ndd_encoding() {
        use crate::inst::neg_vm64;

        let inst = neg_vm64::<FuzzRegs>::new(FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC18F7DA");
    }

    /// Companion to [`apx_negq_vm_ndd_encoding`] covering a memory operand,
    /// confirming that map-4 `disp8` stays unscaled (`0x50` is not compressed).
    #[test]
    fn apx_negq_vm_ndd_disp8_is_unscaled() {
        use crate::inst::neg_vm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = neg_vm64::<FuzzRegs>::new(FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418F75F50");
    }

    /// Byte-level encoding check for the APX NDD form of `NOT`, which shares the
    /// group-3 opcode with `NEG` but uses the `/2` extension.
    #[test]
    fn apx_notq_vm_ndd_encoding() {
        use crate::inst::not_vm64;

        let inst = not_vm64::<FuzzRegs>::new(FuzzReg::new(0), FuzzReg::new(2));
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4FC18F7D2");
    }

    /// Companion to [`apx_notq_vm_ndd_encoding`] covering a memory operand.
    #[test]
    fn apx_notq_vm_ndd_disp8_is_unscaled() {
        use crate::inst::not_vm64;
        use crate::mem::{Amode, AmodeOffset, AmodeOffsetPlusKnownOffset, GprMem};

        let mem: GprMem<FuzzReg, FuzzReg> = GprMem::Mem(Amode::ImmReg {
            base: FuzzReg::new(7),
            simm32: AmodeOffsetPlusKnownOffset {
                simm32: AmodeOffset::new(0x50),
                offset: None,
            },
            trap: None,
        });
        let inst = not_vm64::<FuzzRegs>::new(FuzzReg::new(7), mem);
        let assembled = assemble(&inst.into());
        assert_eq!(pretty_print_hexadecimal(&assembled), "62F4C418F75750");
    }

    /// Byte-level encoding checks for the 32-bit APX NDD forms.
    ///
    /// These differ from their 64-bit counterparts only in the `W` bit, which
    /// lives in the second payload byte (`P1 = W vvvv U pp`). With `vvvv`
    /// holding the inverted destination `%rax` (`1111`), `U = 1` and `pp = 00`,
    /// `W = 1` gives `0xFC` for the `*q` forms and `W = 0` gives `0x7C` here.
    #[test]
    fn apx_32bit_rvm_ndd_encodings() {
        use crate::inst::{add_rvm32, and_rvm32, or_rvm32, sub_rvm32, xor_rvm32};

        // `<op>l %ecx, %eax, %edx`: ModRM.reg = %ecx, vvvv = %eax, ModRM.rm = %edx.
        let (reg, vvvv, rm) = (FuzzReg::new(1), FuzzReg::new(0), FuzzReg::new(2));

        let inst = add_rvm32::<FuzzRegs>::new(reg, vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C1801CA"
        );

        let inst = sub_rvm32::<FuzzRegs>::new(reg, vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C1829CA"
        );

        let inst = and_rvm32::<FuzzRegs>::new(reg, vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C1821CA"
        );

        let inst = or_rvm32::<FuzzRegs>::new(reg, vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C1809CA"
        );

        let inst = xor_rvm32::<FuzzRegs>::new(reg, vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C1831CA"
        );
    }

    /// Byte-level encoding checks for the 32-bit APX NDD unary forms, which
    /// keep the `/3` and `/2` opcode extensions in ModRM.reg.
    #[test]
    fn apx_32bit_vm_ndd_encodings() {
        use crate::inst::{neg_vm32, not_vm32};

        // `<op>l %edx, %eax`: vvvv = %eax, ModRM.rm = %edx.
        let (vvvv, rm) = (FuzzReg::new(0), FuzzReg::new(2));

        let inst = neg_vm32::<FuzzRegs>::new(vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C18F7DA"
        );

        let inst = not_vm32::<FuzzRegs>::new(vvvv, rm);
        assert_eq!(
            pretty_print_hexadecimal(&assemble(&inst.into())),
            "62F47C18F7D2"
        );
    }
}
