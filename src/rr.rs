//! Support for recording executions (`-R`) and `wasmtime replay`.

use crate::common::RunCommon;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wasmtime::rr::{Checksum, Trace, checksum_hex, core_modules};
use wasmtime::{Engine, Result, Store, bail, error::Context as _, format_err};
use wasmtime_wasi::WasiCtx;

/// The output channel on which `-R` records the guest's WASI stdout.
const STDOUT: u32 = 0;

/// The output channel on which `-R` records the guest's WASI stderr.
const STDERR: u32 = 1;

/// The output channel on which `-R` records the status with which the guest
/// exited through WASI, as the bytes of `i32::to_le_bytes`.
const EXIT_CODE: u32 = 2;

/// Core module bytecode by checksum.
pub(crate) type BundleModules = BTreeMap<Checksum, Arc<[u8]>>;

/// Creates a store, which records its execution if `record`.
pub fn new_store<T: 'static>(engine: &Engine, data: T, record: bool) -> Result<Store<T>> {
    if record {
        Store::new_recording(engine, data)
    } else {
        Ok(Store::new(engine, data))
    }
}

/// The name of the trace in a trace bundle directory.
const BUNDLE_TRACE: &str = "trace";

/// The directory of a trace bundle holding the bytecode of the modules the
/// trace instantiates, each in `<checksum>.wasm`.
const BUNDLE_MODULES: &str = "modules";

/// Where `-R` writes a recording.
#[derive(Clone)]
pub struct RecordTarget {
    /// The trace file or, with `-R bundle`, the bundle directory. Nothing is
    /// written if this is empty.
    pub path: PathBuf,
    /// With `-R bundle`, the bytecode of the program's modules.
    bundle: Option<BundleModules>,
}

impl RunCommon {
    /// Whether `-R` records the execution.
    pub fn recording(&self) -> bool {
        self.common.record.path.is_some()
    }

    /// Records the guest's WASI stdout and stderr, as selected, if `-R` records
    /// the execution. `ctx` finds the WASI context in `store`'s data, after
    /// that context has been built.
    pub fn record_wasi_output<T: 'static>(
        &self,
        store: &mut Store<T>,
        ctx: impl FnOnce(&mut T) -> &mut WasiCtx,
        stdout: bool,
        stderr: bool,
    ) -> Result<()> {
        if !self.recording() {
            return Ok(());
        }
        let stdout = stdout.then(|| store.rr_output_sink(STDOUT)).transpose()?;
        let stderr = stderr.then(|| store.rr_output_sink(STDERR)).transpose()?;
        let ctx = ctx(store.data_mut());
        if let Some(sink) = stdout {
            ctx.rr_record_stdout(sink);
        }
        if let Some(sink) = stderr {
            ctx.rr_record_stderr(sink);
        }
        Ok(())
    }

    /// Where `-R` writes the recording, once the program has been loaded.
    pub fn record_target(&self) -> Option<RecordTarget> {
        let path = self.common.record.path.as_ref()?;
        Some(RecordTarget {
            path: path.into(),
            bundle: (self.common.record.bundle == Some(true))
                .then(|| self.bundle_modules.lock().unwrap().clone()),
        })
    }
}

/// Finishes `store`'s recording and writes the trace to `target`.
///
/// `exit_code` is the status with which the program exited through WASI, if it
/// did. It is recorded on the `EXIT_CODE` output channel, so that `wasmtime
/// replay` can report it.
pub fn finish_recording<T: 'static>(
    store: &mut Store<T>,
    target: &RecordTarget,
    exit_code: Option<i32>,
) -> Result<()> {
    if let Some(code) = exit_code {
        wasmtime::rr::record_output(&mut *store, EXIT_CODE, &code.to_le_bytes())?;
    }
    let trace = store
        .finish_recording()
        .context("failed to record the execution")?;
    let path = &target.path;
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    let Some(modules) = &target.bundle else {
        return std::fs::write(path, trace.as_bytes())
            .with_context(|| format!("failed to write trace to `{}`", Path::display(path)));
    };
    let dir = path.join(BUNDLE_MODULES);
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create trace bundle `{}`", Path::display(path)))?;
    for checksum in trace.module_checksums()? {
        let name = format!("{}.wasm", checksum_hex(&checksum));
        let wasm = modules.get(&checksum).ok_or_else(|| {
            format_err!("the trace instantiates a module ({name}) that is not part of the program")
        })?;
        std::fs::write(dir.join(&name), wasm)
            .with_context(|| format!("failed to write `{name}` to trace bundle"))?;
    }
    let trace_path = path.join(BUNDLE_TRACE);
    std::fs::write(&trace_path, trace.as_bytes())
        .with_context(|| format!("failed to write trace to `{}`", Path::display(&trace_path)))?;
    Ok(())
}

/// Reads the trace at `path`, a trace file or a trace bundle directory, and
/// the bytecode of the modules it instantiates, from the bundle or from the
/// modules and components in `modules`, which take precedence.
pub fn load_replay(
    engine: &Engine,
    path: &Path,
    modules: &[PathBuf],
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
    for file in modules {
        let wasm = std::fs::read(file)
            .with_context(|| format!("failed to read `{}`", Path::display(file)))?;
        let modules = core_modules(engine, &wasm)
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
             program's Wasm with `--module`, or record a trace bundle with `-R bundle`",
            missing.join(", ")
        );
    }
    Ok((trace, bytecode))
}

/// Handles output of the recorded program that replay reached on `channel`
/// (see `ReplayStop::Output`): prints it again, and reports its WASI exit
/// status. Errors writing it are ignored, since they cannot affect the replay.
pub fn replayed_output(channel: u32, bytes: &[u8]) {
    use std::io::Write;
    fn write(mut out: impl Write, bytes: &[u8]) {
        let _ = out.write_all(bytes).and_then(|()| out.flush());
    }
    match channel {
        STDOUT => write(std::io::stdout(), bytes),
        STDERR => write(std::io::stderr(), bytes),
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
            if let Ok(code) = <[u8; 4]>::try_from(bytes) {
                eprintln!(
                    "[ replayed guest WASI exit code: {} ]",
                    i32::from_le_bytes(code)
                );
            }
        }
        _ => {}
    }
}
