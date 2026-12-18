//! Exception-throw logic for Wasm exceptions.

use super::VMContext;
use crate::runtime::vm::LibcallEffectsRef;
use crate::{
    store::{InstanceId, StoreOpaque},
    vm::Instance,
};
use core::ptr::NonNull;
use wasmtime_environ::{DefinedTagIndex, TagIndex};
use wasmtime_unwinder::{ExceptionTable, Frame, Handler};

/// Compute the target of the pending exception on the store.
///
/// # Safety
///
/// The stored last-exit state in `store` either must be valid, or
/// must have a zeroed exit FP if no Wasm is on the stack.
pub unsafe fn compute_handler(
    store: &mut StoreOpaque,
    effects: LibcallEffectsRef,
    throwing_tag_instance_id: InstanceId,
    throwing_tag_defined_tag_index: DefinedTagIndex,
) -> Option<Handler> {
    log::trace!(
        "throwing: tag defined in instance {throwing_tag_instance_id:?} defined-tag {throwing_tag_defined_tag_index:?}"
    );

    // Get the state needed for a stack walk.
    let (exit_pc, exit_fp, entry_fp) = unsafe {
        (
            store.vm_store_context().last_wasm_exit_pc.get(effects),
            store.vm_store_context().last_wasm_exit_fp(effects),
            store.vm_store_context().last_wasm_entry_fp.get(effects),
        )
    };

    // Early out: if there is no exit FP -- which can happen if a host
    // func, wrapped up as a `Func`, is called directly via
    // `Func::call` -- then the only possible action we can take is
    // `None` (i.e., no handler, unwind to entry from host).
    if exit_fp == 0 {
        return None;
    }

    // Walk the stack, looking up the module with each PC, and using
    // that module to resolve local tag indices into (instance, tag)
    // tuples.
    let handler_lookup = |frame: &Frame| -> Option<(usize, usize)> {
        log::trace!(
            "exception-throw stack walk: frame at FP={:x} PC={:x}",
            frame.fp(),
            frame.pc()
        );
        // Note that this lookup also resolves PCs within the engine's copy of
        // code when the store has a private copy (as with guest debugging):
        // store-invariant trampolines, such as the one that invokes resource
        // destructors, run directly out of engine code and may have exception
        // handlers of their own.
        let (code, rel_pc) = store.modules().code_memory_by_pc(frame.pc())?;
        let et = ExceptionTable::parse(code.exception_tables())
            .expect("Exception tables were validated on module load");
        let (frame_offset, handlers) = et.lookup_pc(u32::try_from(rel_pc).unwrap());
        let fp_to_sp = frame_offset.map(|frame_offset| -isize::try_from(frame_offset).unwrap());
        for handler in handlers {
            log::trace!("-> checking handler: {handler:?}");
            let is_match = match handler.tag {
                // Catch-all/default handler. Always come last in sequence.
                None => true,
                Some(module_local_tag_index) => {
                    let fp_to_sp =
                        fp_to_sp.expect("frame offset is necessary for exception unwind");
                    let fp_offset = fp_to_sp
                        + isize::try_from(
                            handler
                                .context_sp_offset
                                .expect("dynamic context not present for handler record"),
                        )
                        .unwrap();
                    let frame_vmctx = unsafe { frame.read_slot_from_fp(fp_offset) };
                    log::trace!("-> read vmctx from frame: {frame_vmctx:x}");
                    let frame_vmctx =
                        NonNull::new(frame_vmctx as *mut VMContext).expect("null vmctx in frame");

                    // SAFETY: we use `Instance::from_vmctx` to get a
                    // `NonNull<Instance>` from a raw vmctx we read off the
                    // stack frame. That method's safety requirements are that
                    // the `vmctx` is a valid vmctx allocation which should be
                    // true of all frames on the stack.
                    //
                    // Next the `.as_ref()` call enables reading this pointer,
                    // and the validity of this relies on the fact that all wasm
                    // frames for this activation belong to the same store and
                    // there's no other active instance borrows at this time.
                    // This function takes `&mut dyn VMStore` representing no
                    // other active borrows, and internally the borrow is scoped
                    // to this one block.
                    let (handler_tag_instance, handler_tag_index) = unsafe {
                        let store_id = store.id();
                        let instance = Instance::from_vmctx(frame_vmctx);
                        let tag = instance
                            .as_ref()
                            .get_exported_tag(store_id, TagIndex::from_u32(module_local_tag_index));
                        tag.to_raw_indices()
                    };
                    log::trace!(
                        "-> handler's tag {module_local_tag_index:?} resolves to instance {handler_tag_instance:?} defined-tag {handler_tag_index:?}"
                    );

                    handler_tag_instance == throwing_tag_instance_id
                        && handler_tag_index == throwing_tag_defined_tag_index
                }
            };
            if is_match {
                let fp_to_sp = fp_to_sp.expect("frame offset must be known if we found a handler");
                // Compute the handler PC relative to this frame's PC
                // rather than `code`'s base address: the frame may be
                // executing in the engine's copy of the code rather
                // than the store's (see above).
                let text_start = frame.pc().wrapping_sub(rel_pc);
                return Some((
                    text_start.wrapping_add(
                        usize::try_from(handler.handler_offset).expect("Module larger than usize"),
                    ),
                    frame.fp().wrapping_add_signed(fp_to_sp),
                ));
            }
        }
        None
    };
    let unwinder = store.unwinder();
    let action = unsafe { Handler::find(unwinder, handler_lookup, exit_pc, exit_fp, entry_fp) };
    log::trace!("throw action: {action:?}");
    action
}
