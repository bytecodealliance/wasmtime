//! Support for recording executions with `-R`, and the parts of the trace
//! format that `wasmtime replay` shares with it.
//!
//! This compiles without the `rr` feature as well; in that case `-R`
//! is rejected as the engine is configured.

use crate::common::RunCommon;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use wasmtime::{Engine, Result, Store, bail};
use wasmtime_wasi::WasiCtx;

/// The output channel on which `-R` records the guest's WASI stdout.
pub(crate) const STDOUT: u32 = 0;

/// The output channel on which `-R` records the guest's WASI stderr.
pub(crate) const STDERR: u32 = 1;

/// The output channel on which `-R` records the status with which the guest
/// exited through WASI, as the bytes of `i32::to_le_bytes`.
pub(crate) const EXIT_CODE: u32 = 2;

/// Core module bytecode by checksum (`wasmtime::rr::Checksum`).
pub(crate) type BundleModules = BTreeMap<[u8; 32], Arc<[u8]>>;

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

    /// Whether `-R bundle` records a trace bundle.
    fn recording_bundle(&self) -> bool {
        self.recording() && self.common.record.bundle == Some(true)
    }

    /// Checks that `-R` is not combined with options that it does not
    /// support. Call this once any debugger has been set up.
    pub fn check_recording(&self) -> Result<()> {
        if !self.recording() {
            return Ok(());
        }
        if self.common.debug.debugger.is_some() {
            bail!("recording with -R cannot be combined with a debugger; debug the replay instead");
        }
        // Guest profiling runs host code at epoch deadlines. (A timeout or
        // running out of fuel stops the guest at a point that the trace
        // cannot represent, so that the recording fails.)
        if self.profile.is_some() {
            bail!("recording with -R cannot be combined with --profile");
        }
        Ok(())
    }

    /// Checks that `-R bundle` is not given precompiled code, whose modules it
    /// cannot include.
    pub(crate) fn check_bundle_precompiled(&self) -> Result<()> {
        if self.recording_bundle() {
            bail!("`-R bundle` requires Wasm input, not precompiled code");
        }
        Ok(())
    }

    /// With `-R bundle`, adds the modules that `code` compiles to the trace
    /// bundle.
    #[cfg(any(feature = "cranelift", feature = "winch"))]
    pub(crate) fn add_bundle_modules(&mut self, code: &wasmtime::CodeBuilder<'_>) -> Result<()> {
        if !self.recording_bundle() {
            return Ok(());
        }
        #[cfg(feature = "rr")]
        for (checksum, wasm) in wasmtime::rr::core_modules(code)? {
            self.bundle_modules.insert(checksum, wasm.into());
        }
        #[cfg(not(feature = "rr"))]
        let _ = code;
        Ok(())
    }

    /// Creates a store, which records its execution with `-R`.
    pub fn new_store<T: 'static>(&self, engine: &Engine, data: T) -> Result<Store<T>> {
        if !self.recording() {
            return Ok(Store::new(engine, data));
        }
        #[cfg(feature = "rr")]
        return Store::new_recording(engine, data);
        #[cfg(not(feature = "rr"))]
        bail!("support for record/replay was disabled at compile time");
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
            bundle: self.recording_bundle().then(|| self.bundle_modules.clone()),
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
        store.rr_output_sink(EXIT_CODE)?.record(&code.to_le_bytes());
    }
    #[cfg(feature = "rr")]
    return files::write_trace(store, target);
    #[cfg(not(feature = "rr"))]
    {
        let _ = (&target.path, &target.bundle);
        bail!("support for record/replay was disabled at compile time");
    }
}

/// Trace files and bundles, which only exist with the `rr` feature.
#[cfg(feature = "rr")]
pub(crate) mod files {
    use super::RecordTarget;
    use std::path::Path;
    use wasmtime::error::Context as _;
    use wasmtime::rr::checksum_hex;
    use wasmtime::{Result, Store, format_err};

    /// The name of the trace in a trace bundle directory.
    pub(crate) const BUNDLE_TRACE: &str = "trace";

    /// The directory of a trace bundle holding the bytecode of the modules the
    /// trace instantiates, each in `<checksum>.wasm`.
    pub(crate) const BUNDLE_MODULES: &str = "modules";

    /// Finishes `store`'s recording and writes the trace to `target`.
    pub(super) fn write_trace<T: 'static>(
        store: &mut Store<T>,
        target: &RecordTarget,
    ) -> Result<()> {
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
                format_err!(
                    "the trace instantiates a module ({name}) that is not part of the program"
                )
            })?;
            std::fs::write(dir.join(&name), wasm)
                .with_context(|| format!("failed to write `{name}` to trace bundle"))?;
        }
        let trace_path = path.join(BUNDLE_TRACE);
        std::fs::write(&trace_path, trace.as_bytes()).with_context(|| {
            format!("failed to write trace to `{}`", Path::display(&trace_path))
        })?;
        Ok(())
    }
}
