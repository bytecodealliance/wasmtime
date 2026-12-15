//! Shared tracing information for GC collectors.
//!
//! Both the DRC and copying collectors need to know how to trace GC objects to
//! find outgoing GC-reference edges. This module provides a shared `TraceInfos`
//! type that both collectors use.

use crate::module::RegisteredModuleId;
use crate::vm::{GcStoreTraceState, TraceInfo};
use crate::{bail_bug, prelude::*};
use wasmtime_environ::{ModuleInternedTypeIndex, VMSharedTypeIndex};

#[derive(Clone, Copy)]
enum TraceInfoLoc {
    HostType(VMSharedTypeIndex),
    Module(RegisteredModuleId, ModuleInternedTypeIndex),
}

/// The number of entries in the `TraceInfos` cache.
const CACHE_SIZE: usize = 128;

/// A cache from GC type indices to where their tracing information can be
/// found.
///
/// This is a fixed-size, direct-mapped cache, so that looking up trace
/// information, which happens while collecting garbage and deallocating
/// objects, never needs to allocate. On a cache miss we just fall back to
/// `find_trace_info`, which is relatively cheap.
pub(super) struct TraceInfos {
    cache: [Option<(VMSharedTypeIndex, TraceInfoLoc)>; CACHE_SIZE],
}

impl Default for TraceInfos {
    fn default() -> Self {
        Self::new()
    }
}

impl TraceInfos {
    /// Create a new, empty `TraceInfos`.
    pub fn new() -> Self {
        Self {
            cache: [None; CACHE_SIZE],
        }
    }

    /// Remove all trace info from this collection.
    pub fn clear(&mut self) {
        self.cache = [None; CACHE_SIZE];
    }

    #[inline]
    fn cache_slot(ty: VMSharedTypeIndex) -> usize {
        // Fibonacci hashing.
        let hash = ty.bits().wrapping_mul(0x9E37_79B9);
        usize::try_from(hash >> (32 - CACHE_SIZE.ilog2())).unwrap()
    }

    /// Lookup trace information for `ty`.
    pub fn trace_info<'a>(
        &mut self,
        ty: &VMSharedTypeIndex,
        state: &'a GcStoreTraceState<'_>,
    ) -> Result<&'a TraceInfo> {
        match self.trace_info_(ty, state) {
            Some(info) => Ok(info),
            None => bail_bug!("failed to find trace information for {ty:?}"),
        }
    }

    fn trace_info_<'a>(
        &mut self,
        ty: &VMSharedTypeIndex,
        state: &'a GcStoreTraceState<'_>,
    ) -> Option<&'a TraceInfo> {
        // Determine where the trace information for `ty` is stored. This lookup
        // is cached within `self.cache` to avoid hitting `find_trace_info` too
        // often.
        let slot = &mut self.cache[Self::cache_slot(*ty)];
        let loc = match slot {
            Some((cached_ty, loc)) if cached_ty == ty => *loc,
            _ => {
                let loc = find_trace_info(ty, state)?;
                *slot = Some((*ty, loc));
                loc
            }
        };

        // Use `loc` to, relatively quickly, go to the trace information as
        // stored within `state`.
        Some(match loc {
            TraceInfoLoc::HostType(ty) => state.gc_host_alloc_types.get(&ty)?.1.as_ref()?,
            TraceInfoLoc::Module(module_id, ty) => state
                .modules
                .module_by_id(module_id)?
                .signatures()
                .trace_info(ty)?,
        })
    }
}

/// Locates the trace information for `ty` within `state`.
///
/// This is a one-time operation per-store which is used to determine where
/// exactly trace information can be found. This is structured to notably be
/// relatively cheap to compute but additionally require zero up-front compute
/// in terms of instantiation or when a store is created.
fn find_trace_info(ty: &VMSharedTypeIndex, state: &GcStoreTraceState<'_>) -> Option<TraceInfoLoc> {
    if state.gc_host_alloc_types.contains_key(ty) {
        return Some(TraceInfoLoc::HostType(*ty));
    }

    // It's expected that most stores have a small number of modules, hence the
    // linear iteration here.
    for (id, module) in state.modules.all_modules() {
        if let Some(module_ty) = module.signatures().shared_type_with_trace_info(*ty) {
            return Some(TraceInfoLoc::Module(id, module_ty));
        }
    }

    None
}
