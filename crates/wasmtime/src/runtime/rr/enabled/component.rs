//! Component instance flags, which the host's implementation of the
//! component model writes.

use super::*;
use crate::runtime::vm::VMGlobalDefinition;

impl StoreOpaque {
    /// Records the host's write to a component instance's flags, which core
    /// Wasm imports as a mutable global.
    pub(crate) fn rr_flags_written(&mut self, flags: NonNull<VMGlobalDefinition>) {
        if !self.rr.recording() {
            return;
        }
        // Flags that no core instance imports cannot be observed.
        let Some(id) = self.rr_objects().find_global_definition(flags) else {
            return;
        };
        // SAFETY: the flags belong to a live component instance in this store.
        let value = unsafe { flags.as_ref().get_i32() };
        let result = self.rr_session().record(codec::GLOBAL_WRITE, |w, _| {
            w.encode(&id)?;
            w.u32(value.cast_unsigned())
        });
        let _ = self.rr_poison_on_err(result);
    }
}
