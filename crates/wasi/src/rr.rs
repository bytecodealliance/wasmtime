//! Capturing WASI output in record/replay traces.
//!
//! Wasmtime's record/replay ([`wasmtime::rr`]) replays guest execution without
//! running host code, so a replayed guest's writes to stdout and stderr go
//! nowhere. This module records that output in the trace, on the
//! [`STDOUT`](wasmtime::rr::STDOUT) and [`STDERR`](wasmtime::rr::STDERR) output
//! channels. Replay then reports it as
//! [`ReplayStop::Output`](wasmtime::rr::ReplayStop::Output), for the embedder
//! to write out again.
//!
//! To record, wrap the stdout and stderr streams given to
//! [`WasiCtxBuilder`](crate::WasiCtxBuilder) in [`RecordedOutput`], using the
//! sink of an [`output_channel`](wasmtime::rr::output_channel), and attach the
//! channel's receiver to the store:
//!
//! ```no_run
//! # use wasmtime::{Config, Engine, RrConfig, Result, Store};
//! # use wasmtime_wasi::WasiCtxBuilder;
//! # use wasmtime_wasi::rr::{OutputKind, RecordedOutput};
//! # fn main() -> Result<()> {
//! let mut config = Config::new();
//! config.rr(Some(RrConfig::Recording));
//! let engine = Engine::new(&config)?;
//! let (sink, receiver) = wasmtime::rr::output_channel();
//! let wasi = WasiCtxBuilder::new()
//!     .stdout(RecordedOutput::new(
//!         wasmtime_wasi::cli::stdout(),
//!         sink.clone(),
//!         OutputKind::Stdout,
//!     ))
//!     .stderr(RecordedOutput::new(
//!         wasmtime_wasi::cli::stderr(),
//!         sink,
//!         OutputKind::Stderr,
//!     ))
//!     .build();
//! let mut store = Store::new_recording(&engine, wasi)?;
//! store.rr_attach_output(receiver)?;
//! // ... instantiate and run the guest, then `store.finish_recording()`.
//! # Ok(())
//! # }
//! ```
//!
//! Output is recorded when the guest's write is accepted by the stream: for
//! WASIp1 and WASIp2 streams that is inside the host call performing the
//! write, so the output appears in the trace right after that call. WASIp3
//! output is written by host tasks, and enters the trace at the store's next
//! call or return to Wasm, or at the end of the recording. Output
//! written after the recording has finished is not recorded.

use crate::cli::{IsTerminal, StdoutStream};
use bytes::Bytes;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::AsyncWrite;
use wasmtime::rr::OutputSink;
use wasmtime_wasi_io::poll::Pollable;
use wasmtime_wasi_io::streams::{OutputStream, StreamResult};

/// Which standard output stream a guest wrote to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputKind {
    /// The guest's standard output.
    Stdout,
    /// The guest's standard error.
    Stderr,
}

impl OutputKind {
    /// The output channel of this stream in traces.
    pub fn channel(self) -> u32 {
        match self {
            OutputKind::Stdout => wasmtime::rr::STDOUT,
            OutputKind::Stderr => wasmtime::rr::STDERR,
        }
    }
}

/// A [`StdoutStream`] that records everything written to it on its output
/// channel, and forwards it to an inner stream.
///
/// Each write that the stream accepts is recorded exactly once, in the order
/// they were accepted, whichever WASI version performs it.
pub struct RecordedOutput<S> {
    inner: S,
    sink: OutputSink,
    kind: OutputKind,
}

impl<S> RecordedOutput<S> {
    /// Records writes to `inner` through `sink` (from
    /// [`output_channel`](wasmtime::rr::output_channel)) as output of kind
    /// `kind`.
    pub fn new(inner: S, sink: OutputSink, kind: OutputKind) -> Self {
        RecordedOutput { inner, sink, kind }
    }
}

impl<S: IsTerminal> IsTerminal for RecordedOutput<S> {
    fn is_terminal(&self) -> bool {
        self.inner.is_terminal()
    }
}

impl<S: StdoutStream> StdoutStream for RecordedOutput<S> {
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

impl<S> RecordedOutput<S> {
    fn recorder(&self) -> Recorder {
        Recorder {
            sink: self.sink.clone(),
            kind: self.kind,
        }
    }
}

struct Recorder {
    sink: OutputSink,
    kind: OutputKind,
}

impl Recorder {
    fn record(&self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.sink.record(self.kind.channel(), bytes);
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
