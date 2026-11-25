//! The module that implements the `wasmtime replay` command.

use crate::common::RunCommon;
use crate::rr::{load_replay, replayed_output};
use clap::Parser;
use std::path::PathBuf;
use wasmtime::rr::{ReplayStop, Replayer};
use wasmtime::{Engine, Result, RrConfig};

/// Replays an execution recorded with `wasmtime run -R path=...` or
/// `wasmtime serve -R path=...`.
///
/// Replay reproduces the recorded execution deterministically, without
/// running any host code: everything the guest received from the outside
/// world comes from the trace, and the guest's recorded output is printed
/// again.
///
/// Traces refer to the modules they instantiate by checksum. Replay finds
/// them in a trace bundle (recorded with `-R bundle`), or in the Wasm given
/// with `--module`.
#[derive(Parser)]
pub struct ReplayCommand {
    #[command(flatten)]
    #[expect(missing_docs, reason = "don't want to mess with clap doc-strings")]
    pub run: RunCommon,

    /// A Wasm module or component needed for replay. Unless the trace
    /// is a bundle, this command requires all original Wasm modules
    /// for replay as well.
    ///
    /// Multiple such options may be given.
    #[arg(long = "module", value_name = "WASM")]
    pub modules: Vec<PathBuf>,

    /// The trace to replay: a trace file, or a trace bundle directory.
    #[arg(value_name = "TRACE")]
    pub trace: PathBuf,
}

impl ReplayCommand {
    /// Executes the command.
    pub fn execute(self) -> Result<()> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_time()
            .enable_io()
            .build()?;
        runtime.block_on(self.replay())
    }

    async fn replay(mut self) -> Result<()> {
        if self.run.recording() {
            wasmtime::bail!("a replay cannot be recorded");
        }
        let trace_path = self.trace;
        self.run.common.init_logging()?;

        let mut config = self.run.common.config(None)?;
        config.rr(Some(RrConfig::Replaying));
        let engine = Engine::new(&config)?;
        let (trace, bytecode) = load_replay(&engine, &trace_path, &self.modules)?;
        let mut replayer = Replayer::new(&engine, trace)?;
        for wasm in &bytecode {
            replayer.add_bytecode(wasm)?;
        }

        // Print the recorded output again.
        loop {
            match replayer.run().await? {
                ReplayStop::Finished => break,
                ReplayStop::Output { channel, bytes } => replayed_output(channel, &bytes),
                _ => {}
            }
        }
        Ok(())
    }
}
