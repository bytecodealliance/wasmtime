//! Capturing WASI output in record/replay traces; see
//! [`WasiCtx::rr_record_stdout`].

use crate::WasiCtx;
use crate::cli::{IsTerminal, StdoutStream};
use bytes::Bytes;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::AsyncWrite;
use wasmtime::rr::OutputSink;
use wasmtime_wasi_io::poll::Pollable;
use wasmtime_wasi_io::streams::{OutputStream, StreamResult};

impl WasiCtx {
    /// Records the guest's writes to stdout in a record/replay trace, through
    /// `sink`, as well as writing them to the stdout stream that this context
    /// was built with.
    ///
    /// Wasmtime's record/replay ([`wasmtime::rr`]) replays guest execution
    /// without running host code, so a replayed guest's writes to stdout and
    /// stderr would otherwise go nowhere. With this, replay reports them as
    /// [`ReplayStop::Output`](wasmtime::rr::ReplayStop::Output) on the sink's
    /// channel, for the embedder to write out again.
    ///
    /// The sink comes from the recording store, with
    /// [`Store::rr_output_sink`](wasmtime::Store::rr_output_sink), so it is
    /// attached to a context that has already been built, typically one in the
    /// store's data. Call this before the guest runs: streams that the guest
    /// has already opened are not recorded.
    ///
    /// ```no_run
    /// # use wasmtime::{Config, Engine, RrConfig, Result, Store};
    /// # use wasmtime_wasi::WasiCtx;
    /// # fn main() -> Result<()> {
    /// let mut config = Config::new();
    /// config.rr(Some(RrConfig::Recording));
    /// let engine = Engine::new(&config)?;
    /// let wasi = WasiCtx::builder().inherit_stdio().build();
    /// let mut store = Store::new_recording(&engine, wasi)?;
    /// // The embedder's choice of channels, which its replay must know.
    /// let (stdout_channel, stderr_channel) = (0, 1);
    /// let stdout = store.rr_output_sink(stdout_channel)?;
    /// let stderr = store.rr_output_sink(stderr_channel)?;
    /// store.data_mut().rr_record_stdout(stdout);
    /// store.data_mut().rr_record_stderr(stderr);
    /// // ... instantiate and run the guest, then `store.finish_recording()`.
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Each write that the stream accepts is recorded exactly once, in the
    /// order they were accepted, whichever WASI version performs it. For
    /// WASIp1 and WASIp2 that is inside the host call performing the write, so
    /// the output appears in the trace right after that call. WASIp3 output is
    /// written by host tasks, and enters the trace at the store's next call or
    /// return to Wasm, or at the end of the recording. Output written after the
    /// recording has finished is not recorded.
    pub fn rr_record_stdout(&mut self, sink: OutputSink) {
        record(&mut self.cli.stdout, sink);
    }

    /// Records the guest's writes to stderr in a record/replay trace, through
    /// `sink`; see [`WasiCtx::rr_record_stdout`].
    pub fn rr_record_stderr(&mut self, sink: OutputSink) {
        record(&mut self.cli.stderr, sink);
    }
}

/// Wraps `stream` so that writes to it are recorded through `sink`.
fn record(stream: &mut Box<dyn StdoutStream>, sink: OutputSink) {
    let inner = core::mem::replace(stream, Box::new(tokio::io::empty()));
    *stream = Box::new(RecordedOutput { inner, sink });
}

/// A [`StdoutStream`] that records everything written to it through an
/// [`OutputSink`], on the sink's channel, and forwards it to an inner stream.
struct RecordedOutput {
    inner: Box<dyn StdoutStream>,
    sink: OutputSink,
}

impl IsTerminal for RecordedOutput {
    fn is_terminal(&self) -> bool {
        self.inner.is_terminal()
    }
}

impl StdoutStream for RecordedOutput {
    // Both methods wrap the corresponding inner stream, so that an inner
    // `p2_stream` implemented with `async_stream` cannot record twice.
    fn p2_stream(&self) -> Box<dyn OutputStream> {
        Box::new(RecordedP2Stream {
            inner: self.inner.p2_stream(),
            recorder: self.recorder(),
        })
    }

    fn async_stream(&self) -> Box<dyn AsyncWrite + Send + Sync> {
        Box::new(RecordedAsyncWrite {
            inner: Pin::from(self.inner.async_stream()),
            recorder: self.recorder(),
        })
    }
}

impl RecordedOutput {
    fn recorder(&self) -> Recorder {
        Recorder {
            sink: self.sink.clone(),
        }
    }
}

struct Recorder {
    sink: OutputSink,
}

impl Recorder {
    fn record(&self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.sink.record(bytes);
    }
}

struct RecordedP2Stream {
    inner: Box<dyn OutputStream>,
    recorder: Recorder,
}

#[async_trait::async_trait]
impl Pollable for RecordedP2Stream {
    async fn ready(&mut self) {
        self.inner.ready().await
    }
}

// The provided methods `blocking_write_and_flush`, `write_zeroes` and
// `write_ready` are deliberately not forwarded: their default implementations
// write through `write`, which records.
#[async_trait::async_trait]
impl OutputStream for RecordedP2Stream {
    fn write(&mut self, bytes: Bytes) -> StreamResult<()> {
        self.inner.write(bytes.clone())?;
        // The guest observes the write as accepted here.
        self.recorder.record(&bytes);
        Ok(())
    }

    fn flush(&mut self) -> StreamResult<()> {
        self.inner.flush()
    }

    fn check_write(&mut self) -> StreamResult<usize> {
        self.inner.check_write()
    }

    async fn cancel(&mut self) {
        self.inner.cancel().await
    }
}

struct RecordedAsyncWrite {
    inner: Pin<Box<dyn AsyncWrite + Send + Sync>>,
    recorder: Recorder,
}

// Vectored writes use the default implementation, through `poll_write`.
impl AsyncWrite for RecordedAsyncWrite {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let result = self.inner.as_mut().poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = result {
            self.recorder.record(&buf[..n.min(buf.len())]);
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.inner.as_mut().poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.inner.as_mut().poll_shutdown(cx)
    }
}
