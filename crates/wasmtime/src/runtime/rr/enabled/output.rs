//! Output in traces: bytes that the embedder records on numbered channels, such
//! as a program's standard output.

use super::*;
use crate::sync::RwLock;

/// The channel of a program's standard output, such as a WASI guest's.
pub const STDOUT: u32 = 0;

/// The channel of a program's standard error, such as a WASI guest's.
pub const STDERR: u32 = 1;

/// The channel of a program's exit code, as an `i32` in little-endian, such as
/// the one that `wasmtime run` records.
pub const EXIT_CODE: u32 = 2;

/// The channels that Wasmtime designates, as it does [`STDOUT`], [`STDERR`],
/// and [`EXIT_CODE`]. Embedders may record their own output on other channels.
pub const RESERVED_CHANNELS: core::ops::Range<u32> = 0..256;

/// Records `bytes` as output on `channel` at the current point of a recording,
/// for replay to report as a [`ReplayStop::Output`] when it gets there. This
/// does nothing if the store is not recording.
///
/// Output carries information about the recorded execution, such as what it
/// printed, that the embedder wants to see again when replaying. It cannot
/// affect the replay itself. Traces keep the bytes as they are, so their
/// meaning is up to the embedder, other than on the [`RESERVED_CHANNELS`].
pub fn record_output(mut store: impl AsContextMut, channel: u32, bytes: &[u8]) -> Result<()> {
    let store = store.as_context_mut().0;
    if !store.rr.recording() {
        return Ok(());
    }
    let result = encode(
        &mut store.rr_session().mode.recording().bytes,
        channel,
        bytes,
    );
    store.rr_poison_on_err(result)
}

/// Appends a record of output to `bytes`: `[channel, bytes]`.
fn encode(trace: &mut TryVec<u8>, channel: u32, bytes: &[u8]) -> Result<()> {
    Writer::new(trace).record(Tag::Output, |w| {
        w.u32(channel)?;
        w.bytes(bytes)
    })
}

/// Creates a channel through which code without access to a store, such as the
/// implementation of a host stream, records output.
///
/// The sink can be handed to output producers (for example, built into a WASI
/// context) before the store is created. Output that it records is buffered
/// until the receiver is attached to a store's recording, with
/// [`Store::rr_attach_output`], from when it enters the trace when the host
/// next calls or returns to Wasm, or at the end of the recording. Once the
/// receiver is dropped, as it is when its recording finishes, recording through
/// the sink does nothing.
pub fn output_channel() -> (OutputSink, OutputReceiver) {
    let buffer = Arc::new(RwLock::new(Buffer::default()));
    (
        OutputSink {
            buffer: buffer.clone(),
        },
        OutputReceiver { buffer },
    )
}

/// The producing end of an [`output_channel`], which can be cloned and sent to
/// other threads.
#[derive(Clone)]
pub struct OutputSink {
    buffer: Arc<RwLock<Buffer>>,
}

/// The receiving end of an [`output_channel`].
pub struct OutputReceiver {
    buffer: Arc<RwLock<Buffer>>,
}

#[derive(Default)]
struct Buffer {
    /// Encoded output records, in the order they were recorded.
    bytes: TryVec<u8>,
    /// Set when the receiver is dropped.
    closed: bool,
    /// The first encoding failure, which fails the recording.
    failure: Option<Error>,
}

impl OutputSink {
    /// Records `bytes` on `channel`, as for [`record_output`].
    pub fn record(&self, channel: u32, bytes: &[u8]) {
        let mut buffer = self.buffer.write();
        if buffer.closed || buffer.failure.is_some() {
            return;
        }
        if let Err(e) = encode(&mut buffer.bytes, channel, bytes) {
            buffer.failure = Some(e);
        }
    }
}

impl OutputReceiver {
    /// Appends the output recorded since the last call to `trace`.
    pub(super) fn drain(&self, trace: &mut TryVec<u8>) -> Result<()> {
        let mut buffer = self.buffer.write();
        if let Some(e) = buffer.failure.take() {
            return Err(e);
        }
        trace.extend_from_slice(&buffer.bytes)?;
        buffer.bytes.clear();
        Ok(())
    }
}

impl Drop for OutputReceiver {
    fn drop(&mut self) {
        let mut buffer = self.buffer.write();
        buffer.closed = true;
        buffer.bytes = TryVec::new();
    }
}

impl<T: 'static> Store<T> {
    /// Attaches the receiving end of an [`output_channel`] to this store's
    /// recording, so that output recorded through its sinks enters the trace.
    /// Fails if the store is not recording.
    pub fn rr_attach_output(&mut self, receiver: OutputReceiver) -> Result<()> {
        let store = self.as_context_mut().0;
        ensure!(store.rr.recording(), "store is not recording");
        let recording = store.rr_session().mode.recording();
        recording.receivers.push(receiver)?;
        Ok(())
    }
}
