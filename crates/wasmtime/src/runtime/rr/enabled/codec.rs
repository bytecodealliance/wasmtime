//! Wire format. All lengths and numbers are little endian.
//!
//! A trace begins with a header, `WTRR` and the format's [`VERSION`] as a
//! `u32`, and then is a sequence of records, each with a one-byte [`Tag`] and
//! a four-byte payload length.
//!
//! Traces are written with a [`Writer`] and read with a [`Reader`], whose
//! methods correspond to each other. Types with an encoding implement
//! [`Codec`], which pairs their encoding and decoding. The kinds of things in
//! traces, such as records, are enums whose variants are encoded as one byte
//! each (see `byte_enum!`).
//!
//! # Compatibility
//!
//! A trace that an older version of Wasmtime recorded must always replay
//! correctly in a newer one. So once released, the encodings of records, and
//! of everything in them, must not change. The format evolves as the core Wasm
//! binary format does, by giving meaning to what was previously invalid:
//!
//! * A new kind of record, or a new variant of anything that a byte encodes,
//!   gets a new tag value.
//! * An encoding that must change gets a new tag value; the old one is then still
//!   read in a compatible way.
//! * Tag values are never reused for something else.
//!
//! Readers reject everything that they do not know, such as a record with a
//! tag from a newer version of Wasmtime, so that newer traces fail cleanly
//! rather than replaying incorrectly. None of this changes [`VERSION`].

use super::{Checksum, Objects};
use crate::prelude::*;
use crate::store::StoreOpaque;
use crate::{Func, HeapType, OutOfMemory, RefType, Trap, Val, ValType};
use core::fmt;

/// The first bytes of a trace.
const MAGIC: &[u8; 4] = b"WTRR";

/// The version of the format.
///
/// This changes only if the format must be redesigned in a way that the rules
/// above can't accommodate, so that older versions of Wasmtime reject newer
/// traces up front. Newer versions must then still replay traces of every
/// older version.
pub(super) const VERSION: u32 = 14;

/// The length of a trace's header.
pub(super) const HEADER_LEN: usize = MAGIC.len() + 4;

/// Defines a field-less enum, each of whose variants is encoded as its
/// discriminant, one byte. Decoding rejects any other byte, as from a newer
/// version of the format. These bytes must not change once released.
macro_rules! byte_enum {
    (
        $(#[$attr:meta])*
        pub(super) enum $name:ident ($what:literal) {
            $($(#[$vattr:meta])* $variant:ident = $byte:literal,)*
        }
    ) => {
        $(#[$attr])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub(super) enum $name {
            $($(#[$vattr])* $variant = $byte,)*
        }

        impl Codec for $name {
            fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
                writer.u8(*self as u8)
            }

            fn decode(reader: &mut Reader<'_>) -> Result<Self> {
                match reader.u8()? {
                    $($byte => Ok(Self::$variant),)*
                    byte => bail!(
                        "unknown {} {byte} in record/replay trace, which may be from a newer \
                         version of Wasmtime",
                        $what,
                    ),
                }
            }
        }
    };
}
pub(super) use byte_enum;

byte_enum! {
    /// The kind of a record.
    pub(super) enum Tag("record") {
        /// The end of the trace.
        End = 0,
        /// A call from the host into Wasm: `[function ID, call ID, arguments]`.
        EnterWasm = 1,
        /// The return of a call into Wasm: `[call ID, outcome]`.
        LeaveWasm = 2,
        /// A call from Wasm to the host: `[function ID, call ID, arguments]`.
        EnterHost = 3,
        /// The return of a call to the host: `[call ID, outcome]`.
        LeaveHost = 4,
        /// A write to a memory by the host: `[memory ID, offset, bytes]`.
        MemoryWrite = 5,
        /// A memory's growth by the host: `[memory ID, new size in bytes]`.
        MemoryResize = 6,
        /// A host function's definition: `[n, kind]`, and then its type as
        /// [`FuncTypeKind`] describes. This defines `FuncId::Host(n)`, where `n`
        /// is the number of host functions that the trace defined before it.
        Host = 7,
        /// A module's first instantiation: `[id, SHA-256 of its bytecode, source]`,
        /// and then as [`ModuleSource`] describes.
        Module = 8,
        /// An instance's creation: `[id, module id, imports]`, where `id` is the
        /// number of instances created before it, and each import is the
        /// `FuncId` or `EntityId` of its object.
        Instance = 9,
        /// A global that the host created: `[n, type, mutability, value]`. Like
        /// `Host`, this defines `EntityId::Host(n)` among globals.
        Global = 10,
        /// A memory that the host created: `[n, type]`. Like `Host`, this
        /// defines `EntityId::Host(n)` among memories.
        Memory = 11,
        /// A table that the host created: `[n, type, initial element]`. Like
        /// `Host`, this defines `EntityId::Host(n)` among tables.
        Table = 12,
        /// A guest's `memory.grow` or `table.grow`: `[growth, succeeded]`; see
        /// `growth::Growth`. These come between the records of the guest's
        /// calls to and returns from the host, where the guest grew.
        GuestGrowth = 13,
        /// The host's write to a component instance flag: `[global ID, value]`.
        GlobalWrite = 14,
        /// Output that the embedder recorded: `[channel, bytes]`. See
        /// `rr::RESERVED_CHANNELS` for the channels that Wasmtime designates.
        Output = 15,
    }
}

byte_enum! {
    /// How a [`Tag::Host`] record gives the function's type.
    pub(super) enum FuncTypeKind("kind of function type") {
        /// As `[parameter types, result types]`.
        Inline = 0,
    }
}

byte_enum! {
    /// Where the bytecode of a module in a [`Tag::Module`] record comes from.
    pub(super) enum ModuleSource("module source") {
        /// The embedder provides it, by its checksum; see
        /// `Trace::module_checksums`.
        Provided = 0,
        /// The trace embeds it, as `[length, bytecode]`. Traces embed the
        /// modules that Wasmtime generates, such as a component's adapter
        /// modules, which another version of Wasmtime may generate
        /// differently.
        Embedded = 1,
    }
}

pub(super) const UNSUPPORTED: &str =
    "record/replay does not support GC or typed reference boundaries";

/// A type that has an encoding in traces.
pub(super) trait Codec: Sized {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()>;
    fn decode(reader: &mut Reader<'_>) -> Result<Self>;
}

/// The types of values that cross the record/replay boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    I32,
    I64,
    F32,
    F64,
    V128,
    /// An abstract function reference.
    FuncRef {
        nullable: bool,
    },
    /// GC and typed references, which functions may use internally but which
    /// cannot cross the record/replay boundary.
    Unsupported,
}

impl Kind {
    pub fn new(ty: &ValType) -> Self {
        match ty {
            ValType::I32 => Self::I32,
            ValType::I64 => Self::I64,
            ValType::F32 => Self::F32,
            ValType::F64 => Self::F64,
            ValType::V128 => Self::V128,
            ValType::Ref(r) if r.heap_type().is_func() => Self::FuncRef {
                nullable: r.is_nullable(),
            },
            ValType::Ref(_) => Self::Unsupported,
        }
    }

    pub fn ty(self) -> Result<ValType> {
        Ok(match self {
            Self::I32 => ValType::I32,
            Self::I64 => ValType::I64,
            Self::F32 => ValType::F32,
            Self::F64 => ValType::F64,
            Self::V128 => ValType::V128,
            Self::FuncRef { nullable } => ValType::Ref(RefType::new(nullable, HeapType::Func)),
            Self::Unsupported => bail!(UNSUPPORTED),
        })
    }
}

/// Types are encoded as `valtype`s are in the Wasm binary format, so that
/// typed function references and other reference types can be added later in
/// the same way.
impl Codec for Kind {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        let encoded: &[u8] = match self {
            Self::I32 => &[0x7f],
            Self::I64 => &[0x7e],
            Self::F32 => &[0x7d],
            Self::F64 => &[0x7c],
            Self::V128 => &[0x7b],
            Self::FuncRef { nullable: true } => &[0x70],
            Self::FuncRef { nullable: false } => &[0x64, 0x70],
            Self::Unsupported => bail!(UNSUPPORTED),
        };
        writer.bytes(encoded)
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(match reader.u8()? {
            0x7f => Self::I32,
            0x7e => Self::I64,
            0x7d => Self::F32,
            0x7c => Self::F64,
            0x7b => Self::V128,
            0x70 => Self::FuncRef { nullable: true },
            0x64 if reader.u8()? == 0x70 => Self::FuncRef { nullable: false },
            _ => bail!("invalid value type in trace"),
        })
    }
}

impl Codec for Checksum {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        writer.bytes(self)
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(reader.take(32)?.try_into().unwrap())
    }
}

/// Appends to a trace, or to a buffer in the format of part of one.
pub(super) struct Writer<'a> {
    bytes: &'a mut TryVec<u8>,
}

impl<'a> Writer<'a> {
    pub fn new(bytes: &'a mut TryVec<u8>) -> Self {
        Self { bytes }
    }

    /// Appends raw bytes.
    pub fn bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.bytes.extend_from_slice(bytes)?;
        Ok(())
    }

    pub fn u8(&mut self, value: u8) -> Result<()> {
        self.bytes.push(value)?;
        Ok(())
    }

    pub fn u32(&mut self, value: u32) -> Result<()> {
        self.bytes(&value.to_le_bytes())
    }

    pub fn u64(&mut self, value: u64) -> Result<()> {
        self.bytes(&value.to_le_bytes())
    }

    pub fn bool(&mut self, value: bool) -> Result<()> {
        self.u8(u8::from(value))
    }

    pub fn encode<T: Codec>(&mut self, value: &T) -> Result<()> {
        value.encode(self)
    }

    /// Writes a length-prefixed sequence of bytes that `body` writes.
    pub fn blob(&mut self, body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let start = self.bytes.len();
        self.u32(0)?;
        let result = body(self).and_then(|()| {
            let len = u32::try_from(self.bytes.len() - start - 4)?;
            self.bytes[start..start + 4].copy_from_slice(&len.to_le_bytes());
            Ok(())
        });
        if result.is_err() {
            self.bytes.truncate(start);
        }
        result
    }

    /// Writes a record, whose payload `body` writes. On error, nothing is
    /// written.
    pub fn record(&mut self, tag: Tag, body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let start = self.bytes.len();
        self.encode(&tag)?;
        let result = self.blob(body);
        if result.is_err() {
            self.bytes.truncate(start);
        }
        result
    }

    /// Writes a trace's header.
    pub fn header(&mut self) -> Result<()> {
        self.bytes(MAGIC)?;
        self.u32(VERSION)
    }

    /// Writes a memory's or table's limits.
    pub fn limits(&mut self, min: u64, max: Option<u64>) -> Result<()> {
        self.u64(min)?;
        self.bool(max.is_some())?;
        self.u64(max.unwrap_or_default())
    }

    /// Writes a list of types.
    pub fn kinds(&mut self, kinds: &[Kind]) -> Result<()> {
        self.u32(u32::try_from(kinds.len())?)?;
        kinds.iter().try_for_each(|kind| self.encode(kind))
    }

    /// Writes a value, of a type that [`Kind`] supports, whose function
    /// references are registered in `objects`.
    pub fn value(&mut self, value: &Val, store: &StoreOpaque, objects: &Objects) -> Result<()> {
        match value {
            Val::I32(v) => self.u32(*v as u32),
            Val::I64(v) => self.u64(*v as u64),
            Val::F32(bits) => self.u32(*bits),
            Val::F64(bits) => self.u64(*bits),
            Val::V128(v) => self.bytes(&v.as_u128().to_le_bytes()),
            Val::FuncRef(func) => {
                let id = func.map(|f| objects.find_func(store, f)).transpose()?;
                self.encode(&id)
            }
            _ => bail!(UNSUPPORTED),
        }
    }

    pub fn values(&mut self, values: &[Val], store: &StoreOpaque, objects: &Objects) -> Result<()> {
        values
            .iter()
            .try_for_each(|value| self.value(value, store, objects))
    }

    /// Writes how a call returned: whether it succeeded, then its results
    /// or its [`Failure`].
    pub fn outcome(
        &mut self,
        outcome: Result<&[Val], &Failure>,
        store: &StoreOpaque,
        objects: &Objects,
    ) -> Result<()> {
        self.bool(outcome.is_ok())?;
        match outcome {
            Ok(results) => self.values(results, store, objects),
            Err(failure) => self.encode(failure),
        }
    }
}

/// How a call failed, as far as traces reproduce it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Trap(Trap),
    /// Any other error, of which only the root cause's message is reproduced:
    /// context, such as a Wasm backtrace, depends on the activation's callers
    /// and runtime configuration.
    Error(String),
    /// An exception that is being thrown (a `ThrownException`).
    Exception,
}

impl Failure {
    pub fn new(e: &Error) -> Result<Self> {
        Ok(if e.is::<crate::ThrownException>() {
            Self::Exception
        } else if let Some(trap) = e.downcast_ref::<Trap>() {
            Self::Trap(*trap)
        } else {
            Self::error(e.root_cause())?
        })
    }

    pub fn error(message: &dyn fmt::Display) -> Result<Self> {
        struct Message {
            text: String,
            oom: Option<OutOfMemory>,
        }
        impl fmt::Write for Message {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                if self.text.try_reserve(s.len()).is_err() {
                    self.oom = Some(OutOfMemory::new(self.text.len() + s.len()));
                    return Err(fmt::Error);
                }
                self.text.push_str(s);
                Ok(())
            }
        }
        let mut m = Message {
            text: String::new(),
            oom: None,
        };
        match fmt::write(&mut m, format_args!("{message}")) {
            Ok(()) => Ok(Self::Error(m.text)),
            Err(e) => Err(match m.oom {
                Some(oom) => Error::new(oom),
                None => Error::new(e),
            }),
        }
    }

    /// This failure as a trace records it for a call into Wasm that returns to
    /// the host.
    ///
    /// Traces record execution at the level of core Wasm. In calls
    /// into core Wasm, an uncaught exception is simply returned as
    /// such into the host.
    ///
    /// When making a call into the component, Wasmtime's runtime
    /// translates an uncaught exception at the boundary into a trap.
    ///
    /// Since we record the "lowered" execution into core Wasm, we
    /// record the exception here, undoing the
    /// translation-to-trap. That lets replay (which happens at the
    /// core Wasm level) match the execution without divergence.
    pub fn returned_to_host(self) -> Self {
        match self {
            Self::Trap(Trap::UncaughtException) => Self::Exception,
            failure => failure,
        }
    }
}

byte_enum! {
    /// The kind of a [`Failure`].
    pub(super) enum FailureKind("kind of failure") {
        /// Details: the trap's code, as in the C API's `wasmtime_trap_code_t`,
        /// which is stable.
        Trap = 0,
        /// Details: the error's message.
        Error = 1,
        /// No details.
        Exception = 2,
    }
}

/// A failure is encoded as its [`FailureKind`], then its details.
impl Codec for Failure {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        match self {
            Self::Trap(trap) => {
                writer.encode(&FailureKind::Trap)?;
                writer.u8(*trap as u8)
            }
            Self::Error(message) => {
                writer.encode(&FailureKind::Error)?;
                writer.blob(|w| w.bytes(message.as_bytes()))
            }
            Self::Exception => writer.encode(&FailureKind::Exception),
        }
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(match reader.decode()? {
            FailureKind::Trap => Self::Trap(
                Trap::from_u8(reader.u8()?)
                    .ok_or_else(|| format_err!("invalid trap code in trace"))?,
            ),
            FailureKind::Error => Self::Error(core::str::from_utf8(reader.blob()?.rest())?.into()),
            FailureKind::Exception => Self::Exception,
        })
    }
}

/// A cursor over the bytes of a trace or of a record.
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self::at(bytes, 0)
    }

    pub fn at(bytes: &'a [u8], position: usize) -> Self {
        Self { bytes, position }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    /// All bytes, regardless of what has been read.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Reads all remaining bytes.
    pub fn rest(&mut self) -> &'a [u8] {
        let rest = &self.bytes[self.position..];
        self.position = self.bytes.len();
        rest
    }

    pub fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .position
            .checked_add(len)
            .ok_or_else(|| format_err!("trace length overflow"))?;
        let result = self.bytes.get(self.position..end).ok_or_else(|| {
            format_err!("truncated record/replay trace at byte {}", self.position)
        })?;
        self.position = end;
        Ok(result)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn bool(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => bail!("invalid boolean in trace"),
        }
    }

    pub fn decode<T: Codec>(&mut self) -> Result<T> {
        T::decode(self)
    }

    /// Reads a [`Writer::blob`].
    pub fn blob(&mut self) -> Result<Reader<'a>> {
        let len = usize::try_from(self.u32()?)?;
        Ok(Reader::new(self.take(len)?))
    }

    /// Reads a [`Writer::header`], checking that this reads its version.
    pub fn header(&mut self) -> Result<()> {
        ensure!(
            self.take(MAGIC.len()).ok() == Some(MAGIC),
            "not a record/replay trace"
        );
        let version = self.u32()?;
        ensure!(
            version == VERSION,
            "unsupported record/replay trace format version {version}: this version of \
             Wasmtime replays version {VERSION}"
        );
        Ok(())
    }

    /// Reads a [`Writer::record`]: its tag and a reader of its payload.
    pub fn record(&mut self) -> Result<(Tag, Reader<'a>)> {
        let tag = self.decode()?;
        let body = self.blob()?;
        Ok((tag, body))
    }

    pub fn end(&self) -> Result<()> {
        ensure!(
            self.position == self.bytes.len(),
            "unexpected trailing trace data"
        );
        Ok(())
    }

    /// Reads [`Writer::limits`].
    pub fn limits(&mut self) -> Result<(u64, Option<u64>)> {
        let min = self.u64()?;
        let has_max = self.bool()?;
        let max = self.u64()?;
        Ok((min, has_max.then_some(max)))
    }

    /// Reads [`Writer::kinds`].
    pub fn kinds(&mut self) -> Result<TryVec<Kind>> {
        let len = self.u32()?;
        let mut kinds = TryVec::new();
        for _ in 0..len {
            kinds.push(self.decode()?)?;
        }
        Ok(kinds)
    }

    /// Reads [`Writer::value`], of type `kind`.
    pub fn value(&mut self, kind: Kind, objects: &Objects) -> Result<Val> {
        Ok(match kind {
            Kind::I32 => Val::I32(self.u32()? as i32),
            Kind::I64 => Val::I64(self.u64()? as i64),
            Kind::F32 => Val::F32(self.u32()?),
            Kind::F64 => Val::F64(self.u64()?),
            Kind::V128 => Val::V128(u128::from_le_bytes(self.take(16)?.try_into().unwrap()).into()),
            Kind::FuncRef { nullable } => {
                let func: Option<Func> = objects.decode_ref(self.decode()?)?;
                ensure!(
                    nullable || func.is_some(),
                    "null value of non-nullable type in trace"
                );
                Val::FuncRef(func)
            }
            Kind::Unsupported => bail!(UNSUPPORTED),
        })
    }

    /// Reads [`Writer::values`], of types `kinds`.
    pub fn values(&mut self, kinds: &[Kind], objects: &Objects) -> Result<TryVec<Val>> {
        let mut values = TryVec::with_capacity(kinds.len())?;
        for kind in kinds {
            values.push(self.value(*kind, objects)?)?;
        }
        Ok(values)
    }

    /// Reads [`Writer::outcome`] of a call to the host, whose results have
    /// types `kinds`, which must be the rest of the record.
    pub fn outcome(&mut self, kinds: &[Kind], objects: &Objects) -> Result<Result<TryVec<Val>>> {
        let result = if self.bool()? {
            Ok(self.values(kinds, objects)?)
        } else {
            Err(match self.decode()? {
                Failure::Trap(trap) => trap.into(),
                Failure::Error(message) => format_err!("{message}"),
                // Recording rejects host functions that throw.
                Failure::Exception => bail!("exception from the host in trace"),
            })
        };
        self.end()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_use_the_wasm_binary_encoding() -> Result<()> {
        use wasmparser::{RefType, ValType};

        for (kind, ty) in [
            (Kind::I32, ValType::I32),
            (Kind::I64, ValType::I64),
            (Kind::F32, ValType::F32),
            (Kind::F64, ValType::F64),
            (Kind::V128, ValType::V128),
            (Kind::FuncRef { nullable: true }, ValType::FUNCREF),
            (
                Kind::FuncRef { nullable: false },
                ValType::Ref(RefType::FUNC),
            ),
        ] {
            let mut bytes = TryVec::new();
            Writer::new(&mut bytes).encode(&kind)?;
            let mut reader = Reader::new(&bytes);
            assert_eq!(reader.decode::<Kind>()?, kind);
            reader.end()?;
            let mut reader = wasmparser::BinaryReader::new(&bytes, 0);
            assert_eq!(reader.read::<ValType>()?, ty);
            assert!(reader.eof());
        }
        assert!(
            Writer::new(&mut TryVec::new())
                .encode(&Kind::Unsupported)
                .is_err()
        );
        Ok(())
    }
}
