//! The module that implements the `wasmtime replay` command.

use crate::code_builder::configure_code_builder;
#[cfg(feature = "debug")]
use crate::commands::RunCommand;
use crate::common::GdbstubOption;
use crate::rr::files::{BUNDLE_MODULES, BUNDLE_TRACE};
use crate::rr::{BundleModules, EXIT_CODE, STDERR, STDOUT};
use clap::Parser;
use std::path::{Path, PathBuf};
use wasmtime::rr::{ReplayStop, Replayer, Trace, checksum_hex, core_modules};
use wasmtime::{CodeBuilder, Engine, Result, RrConfig, bail, error::Context as _, format_err};
use wasmtime_cli_flags::CommonOptions;

/// Replays an execution recorded with `wasmtime run -R path=...` or
/// `wasmtime serve -R path=...`.
///
/// Replay reproduces the recorded execution deterministically, without
/// running any host code: everything the guest received from the outside
/// world comes from the trace, and the guest's recorded output is printed
/// again. A replay can be debugged with `-g` or `-Ddebugger=...` like
/// `wasmtime run`.
///
/// Traces refer to the modules they instantiate by checksum. Replay finds
/// them in a trace bundle (recorded with `-R bundle`), or in the Wasm given
/// with `--wasm-binary`.
#[derive(Parser)]
pub struct ReplayCommand {
    #[command(flatten)]
    #[expect(missing_docs, reason = "don't want to mess with clap doc-strings")]
    pub common: CommonOptions,

    #[command(flatten)]
    #[expect(missing_docs, reason = "don't want to mess with clap doc-strings")]
    pub gdbstub: GdbstubOption,

    /// A Wasm module or component needed for replay. Unless the trace
    /// is a bundle, this command requires all original Wasm modules
    /// for replay as well.
    ///
    /// Multiple such options may be given.
    #[arg(short = 'w', long = "wasm-binary", value_name = "WASM")]
    pub wasm_binaries: Vec<PathBuf>,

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
        if self.common.record.path.is_some() {
            bail!("a replay cannot be recorded");
        }
        self.common.init_logging()?;
        // This also enables guest debugging and epoch interruption, so that
        // the debugger can interrupt the replay.
        #[cfg(feature = "debug")]
        let debug_run = RunCommand::debugger_for(&mut self.common, &self.gdbstub)?;

        let mut config = self.common.config(None)?;
        config.rr(Some(RrConfig::Replaying));
        let engine = Engine::new(&config)?;
        let (trace, bytecode) =
            load_replay(&self.common, &engine, &self.trace, &self.wasm_binaries)?;
        let mut replayer = Replayer::new(&engine, trace)?;
        for wasm in &bytecode {
            replayer.add_bytecode(wasm)?;
        }

        // A debugger runs the replay itself, continuing past its output, which
        // is printed again as without one.
        #[cfg(feature = "debug")]
        if let Some(mut debug_run) = debug_run {
            let debuggee = wasmtime_debugger::Debuggee::new_replay(replayer);
            let output = std::sync::Arc::new(replayed_output);
            debug_run.run_debugger(debuggee, Some(output)).await?;
            return Ok(());
        }

        // Print the recorded output again.
        loop {
            match replayer.run().await? {
                ReplayStop::Finished => break,
                ReplayStop::Output { channel, bytes } => replayed_output(channel, &bytes)?,
                _ => {}
            }
        }
        Ok(())
    }
}

/// Reads the trace at `path`, a trace file or a trace bundle directory, and
/// the bytecode of the modules it instantiates, from the bundle or from the
/// modules and components in `wasm_binaries`, which take precedence.
fn load_replay(
    common: &CommonOptions,
    engine: &Engine,
    path: &Path,
    wasm_binaries: &[PathBuf],
) -> Result<(Trace, Vec<Vec<u8>>)> {
    let bundle = path.is_dir();
    let trace_path = if bundle {
        path.join(BUNDLE_TRACE)
    } else {
        path.to_path_buf()
    };
    let bytes = std::fs::read(&trace_path)
        .with_context(|| format!("failed to read trace `{}`", Path::display(&trace_path)))?;
    let trace = Trace::from_bytes(bytes)?;
    let mut provided = BundleModules::new();
    for file in wasm_binaries {
        let wasm = std::fs::read(file)
            .with_context(|| format!("failed to read `{}`", Path::display(file)))?;
        let mut code = CodeBuilder::new(engine);
        code.wasm_binary_or_text(&wasm, Some(file))?;
        configure_code_builder(common, &mut code)?;
        let modules = core_modules(&code)
            .with_context(|| format!("failed to find the modules of `{}`", Path::display(file)))?;
        for (checksum, wasm) in modules {
            provided.insert(checksum, wasm.into());
        }
    }
    let mut bytecode = Vec::new();
    let mut missing = Vec::new();
    for checksum in trace.module_checksums()? {
        if let Some(wasm) = provided.get(&checksum) {
            bytecode.push(wasm.to_vec());
            continue;
        }
        let name = format!("{}.wasm", checksum_hex(&checksum));
        let file = path.join(BUNDLE_MODULES).join(&name);
        if bundle && file.exists() {
            bytecode.push(
                std::fs::read(&file)
                    .with_context(|| format!("failed to read `{}`", Path::display(&file)))?,
            );
            continue;
        }
        missing.push(name);
    }
    if !missing.is_empty() {
        bail!(
            "the trace instantiates modules that were not provided ({}); pass the \
             program's Wasm with `--wasm-binary`, or record a trace bundle with `-R bundle`",
            missing.join(", ")
        );
    }
    Ok((trace, bytecode))
}

/// Handles output of the recorded program that replay reached on `channel`
/// (see `ReplayStop::Output`): prints it again, and reports its WASI exit
/// status.
fn replayed_output(channel: u32, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    fn write(mut out: impl Write, bytes: &[u8]) -> Result<()> {
        out.write_all(bytes)?;
        out.flush()?;
        Ok(())
    }
    match channel {
        STDOUT => write(std::io::stdout(), bytes).context("failed to write replayed stdout"),
        STDERR => write(std::io::stderr(), bytes).context("failed to write replayed stderr"),
        // The replay reports the program's exit status via a message
        // on stderr rather than exiting with it. This is for two main
        // reasons:
        //
        // 1. We want the replay command's own status to reflect
        //    whether the replay succeeded, not whether the original
        //    program execution was successful.
        //
        // 2. We don't want to tear down the process in case we're
        //    serving a debugging session.
        EXIT_CODE => {
            let code = <[u8; 4]>::try_from(bytes)
                .map_err(|_| format_err!("invalid exit code in trace"))?;
            let message = format!(
                "[ replayed guest WASI exit code: {} ]\n",
                i32::from_le_bytes(code)
            );
            write(std::io::stderr(), message.as_bytes())
                .context("failed to write replayed exit code")
        }
        _ => bail!("output on unknown channel {channel} in trace"),
    }
}
