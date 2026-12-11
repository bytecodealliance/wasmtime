//! Output in traces: bytes that the embedder records on numbered channels, such
//! as a program's standard output.

use super::*;
use crate::StoreContextMut;
use crate::sync::Mutex;

/// Records `bytes` as output on `channel` at the current point of a recording,
/// for replay to report as a [`ReplayStop::Output`] when it gets there. This
/// does nothing if the store is not recording.
///
/// Output carries information about the recorded execution, such as what it
/// printed, that the embedder wants to see again when replaying. It cannot
/// affect the replay itself. Traces keep the channel and bytes as they are, so
/// their meaning is entirely up to the embedder.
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

/// A handle through which code without access to the store, such as the
/// implementation of a host stream, records output on one channel of a store's
/// recording. Create one with [`StoreContextMut::rr_output_sink`]; it can be
/// cloned and sent to other threads.
///
/// Output recorded through a sink is buffered, and enters the trace when the
/// host next calls or returns to Wasm, or at the end of the recording. Once the
/// recording finishes, recording through the sink does nothing.
#[derive(Clone)]
pub struct OutputSink {
    channel: u32,
    pending: Arc<Mutex<PendingOutput>>,
}

/// Output that a store's sinks have recorded but that has not yet entered its
/// trace.
#[derive(Default)]
struct PendingOutput {
    /// Encoded output records, in the order they were recorded.
    bytes: TryVec<u8>,
    /// Set when the recording finishes.
    closed: bool,
    /// The first encoding failure, which fails the recording.
    failure: Option<Error>,
}

/// A recording's end of its [`OutputSink`]s, which closes them when the
/// recording is dropped.
pub(super) struct OutputReceiver {
    pending: Arc<Mutex<PendingOutput>>,
}

impl OutputSink {
    /// Records `bytes` on this sink's channel, as for [`record_output`].
    pub fn record(&self, bytes: &[u8]) {
        let mut pending = self.pending.lock();
        if pending.closed || pending.failure.is_some() {
            return;
        }
        if let Err(e) = encode(&mut pending.bytes, self.channel, bytes) {
            pending.failure = Some(e);
        }
    }
}

impl OutputReceiver {
    /// Appends the output recorded since the last call to `trace`.
    pub(super) fn drain(&self, trace: &mut TryVec<u8>) -> Result<()> {
        let mut pending = self.pending.lock();
        if let Some(e) = pending.failure.take() {
            return Err(e);
        }
        trace.extend_from_slice(&pending.bytes)?;
        pending.bytes.clear();
        Ok(())
    }
}

impl Drop for OutputReceiver {
    fn drop(&mut self) {
        let mut pending = self.pending.lock();
        pending.closed = true;
        pending.bytes = TryVec::new();
    }
}

impl<T: 'static> StoreContextMut<'_, T> {
    /// Creates a sink through which code without access to the store records
    /// output on `channel` of this store's recording. Sinks are useful to hand
    /// to output producers, for example to build into a WASI context.
    ///
    /// All of a store's sinks preserve the order in which output was recorded
    /// through them, including across channels.
    ///
    /// # Errors
    ///
    /// Returns an error if the store is not recording, or on allocation
    /// failure.
    pub fn rr_output_sink(&mut self, channel: u32) -> Result<OutputSink> {
        let store = &mut *self.0;
        ensure!(store.rr.recording(), "store is not recording");
        let recording = store.rr_session().mode.recording();
        let pending = match &recording.output {
            Some(receiver) => receiver.pending.clone(),
            None => {
                let pending = try_new::<Arc<_>>(Mutex::new(PendingOutput::default()))?;
                recording.output = Some(OutputReceiver {
                    pending: pending.clone(),
                });
                pending
            }
        };
        Ok(OutputSink { channel, pending })
    }
}

impl<T: 'static> Store<T> {
    /// Creates a sink for output on `channel` of this store's recording; see
    /// [`StoreContextMut::rr_output_sink`].
    pub fn rr_output_sink(&mut self, channel: u32) -> Result<OutputSink> {
        self.as_context_mut().rr_output_sink(channel)
    }
}
