use crate::TRAP_INTERNAL_ASSERT;
use crate::alias_region::AliasRegions;
use crate::debug::DwarfSectionRelocTarget;
use crate::func_environ::FuncEnvironment;
use crate::translate::{FuncTranslator, VmctxLoadChain};
use crate::{BuiltinFunctionSignatures, builder::LinkOptions, wasm_call_signature};
use crate::{CompiledFunction, ModuleTextBuilder, array_call_signature};
use cranelift_codegen::binemit::CodeOffset;
use cranelift_codegen::cursor::FuncCursor;
use cranelift_codegen::inline::InlineCommand;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    self, InstBuilder, MemFlagsData, UserExternalName, UserFuncName, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::isa::{
    OwnedTargetIsa, TargetIsa,
    unwind::{UnwindInfo, UnwindInfoKind},
};
use cranelift_codegen::print_errors::pretty_error;
use cranelift_codegen::{
    CompiledCode, Context, MachBufferDebugTagList, MachBufferFrameLayout, MachCallSiteItem,
    MachDebugTagPos,
};
use cranelift_entity::PrimaryMap;
use cranelift_frontend::FunctionBuilder;
use object::write::{Object, StandardSegment, SymbolId};
use object::{RelocationEncoding, RelocationFlags, RelocationKind, SectionKind};
use std::any::Any;
use std::borrow::Cow;
use std::cmp;
use std::collections::HashMap;
use std::mem;
use std::ops::Range;
use std::path;
use std::sync::{Arc, Mutex};
use wasmparser::{FuncValidatorAllocations, FunctionBody};
use wasmtime_environ::error::{Context as _, Result};
use wasmtime_environ::obj::{ELF_WASMTIME_EXCEPTIONS, ELF_WASMTIME_FRAMES};
use wasmtime_environ::{
    Abi, AddressMapSection, BuiltinFunctionIndex, CacheStore, CallSite, CompileError,
    CompiledFunctionBody, DefinedFuncIndex, FlagValue, FrameInstPos, FrameStackShape,
    FrameStateSlotBuilder, FrameTableBuilder, FuncKey, FunctionBodyData, FunctionLoc, GetPtrSize,
    HostCall, InliningCompiler, ModulePC, ModuleStartup, ModuleTranslation, ModuleTypesBuilder,
    PtrSize, RrCallKind, RrConfig, RrYield, StackMapSection, StaticModuleIndex,
    TrapEncodingBuilder, TrapSentinel, TripleExt, Tunables, WasmFuncType, WasmValType, prelude::*,
};
use wasmtime_unwinder::ExceptionTableBuilder;

pub(crate) mod component;

struct IncrementalCacheContext {
    cache_store: Arc<dyn CacheStore>,
    num_hits: usize,
    num_cached: usize,
}

struct CompilerContext {
    func_translator: FuncTranslator,
    codegen_context: Context,
    incremental_cache_ctx: Option<IncrementalCacheContext>,
    validator_allocations: FuncValidatorAllocations,
    debug_slot_descriptor: Option<FrameStateSlotBuilder>,
    abi: Option<Abi>,
}

impl Default for CompilerContext {
    fn default() -> Self {
        Self {
            func_translator: FuncTranslator::new(),
            codegen_context: Context::new(),
            incremental_cache_ctx: None,
            validator_allocations: Default::default(),
            debug_slot_descriptor: None,
            abi: None,
        }
    }
}

/// A compiler that compiles a WebAssembly module with Compiler, translating
/// the Wasm to Compiler IR, optimizing it and then translating to assembly.
pub struct Compiler {
    tunables: Tunables,
    // Note that `CompilerContext` is quite large so the `Box` here is intended
    // to ensure that this can be efficiently removed/added from this list.
    contexts: Mutex<Vec<Box<CompilerContext>>>,
    // Contexts beyond this many are dropped instead of pooled, so that peak
    // memory scales with compilation parallelism, not function count.
    max_pooled_contexts: usize,
    isa: OwnedTargetIsa,
    emit_debug_checks: bool,
    linkopts: LinkOptions,
    cache_store: Option<Arc<dyn CacheStore>>,
    clif_dir: Option<path::PathBuf>,
    pub(crate) wmemcheck: bool,
}

impl Drop for Compiler {
    fn drop(&mut self) {
        if self.cache_store.is_none() {
            return;
        }

        let mut num_hits = 0;
        let mut num_cached = 0;
        for ctx in self.contexts.lock().unwrap().iter() {
            if let Some(ref cache_ctx) = ctx.incremental_cache_ctx {
                num_hits += cache_ctx.num_hits;
                num_cached += cache_ctx.num_cached;
            }
        }

        let total = num_hits + num_cached;
        if num_hits + num_cached > 0 {
            log::trace!(
                "Incremental compilation cache stats: {}/{} = {}% (hits/lookup)\ncached: {}",
                num_hits,
                total,
                (num_hits as f32) / (total as f32) * 100.0,
                num_cached
            );
        }
    }
}

/// Whether a trampoline records its calls into a record/replay trace.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TraceRecording {
    Enabled,
    Disabled,
}

impl Compiler {
    pub fn new(
        tunables: Tunables,
        isa: OwnedTargetIsa,
        cache_store: Option<Arc<dyn CacheStore>>,
        emit_debug_checks: bool,
        linkopts: LinkOptions,
        clif_dir: Option<path::PathBuf>,
        wmemcheck: bool,
    ) -> Compiler {
        let _ = wmemcheck;
        Compiler {
            contexts: Default::default(),
            max_pooled_contexts: std::thread::available_parallelism().map_or(1, |n| n.get()),
            tunables,
            isa,
            emit_debug_checks,
            linkopts,
            cache_store,
            clif_dir,
            wmemcheck,
        }
    }

    /// Perform an indirect call from Cranelift-generated code to native code in
    /// Wasmtime itself.
    ///
    /// For native platforms this is a simple `call_indirect` instruction but
    /// for the Pulley backend this is special as it's transitioning from
    /// Cranelift-generated bytecode to native code on the host. That requires a
    /// special opcode in the interpreter and is modeled slightly differently in
    /// Cranelift IR.
    fn call_indirect_host(
        &self,
        builder: &mut FunctionBuilder<'_>,
        hostcall: impl Into<HostCall>,
        sig: ir::SigRef,
        addr: Value,
        args: &[Value],
    ) -> ir::Inst {
        let signature = &builder.func.dfg.signatures[sig];

        // When calling the host we should always be using the platform's
        // default calling convention since it'll be calling Rust code in
        // Wasmtime itself.
        assert_eq!(signature.call_conv, self.isa.default_call_conv());

        // If this target is actually pulley then the goal is to emit the custom
        // `call_indirect_host` pulley opcode. That's encoded in Cranelift as a
        // `call` instruction where the name is `colocated: false`. This will
        // force a pulley-specific relocation to get emitted in addition to
        // using the `call_indirect_host` instruction.
        if self.isa.triple().is_pulley() {
            let mut new_signature = signature.clone();
            new_signature
                .params
                .insert(0, ir::AbiParam::new(self.isa.pointer_type()));
            let new_sig = builder.func.import_signature(new_signature);
            let key = FuncKey::PulleyHostCall(hostcall.into());
            let (namespace, index) = key.into_raw_parts();
            let name = ir::ExternalName::User(
                builder
                    .func
                    .declare_imported_user_function(ir::UserExternalName { namespace, index }),
            );
            let func = builder.func.import_function(ir::ExtFuncData {
                name,
                signature: new_sig,
                // This is the signal that a special `call_indirect_host`
                // opcode is used to jump from pulley to the host.
                colocated: false,
                patchable: false,
            });
            let mut raw_args = vec![addr];
            raw_args.extend_from_slice(args);
            return builder.ins().call(func, &raw_args);
        }

        builder.ins().call_indirect(sig, addr, args)
    }

    /// Whether trampolines across the host/Wasm boundary record their calls.
    fn trace_recording(&self) -> TraceRecording {
        match self.tunables.rr {
            Some(RrConfig::Recording) => TraceRecording::Enabled,
            Some(RrConfig::Replaying) | None => TraceRecording::Disabled,
        }
    }

    /// Compiles a Wasm-to-array trampoline: the `wasm_call` of host functions.
    ///
    /// With `TraceRecording::Enabled`, the trampoline records the call while
    /// the store records.
    fn compile_wasm_to_array_trampoline(
        &self,
        wasm_func_ty: &WasmFuncType,
        key: FuncKey,
        symbol: &str,
        recording: TraceRecording,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling wasm-to-array trampoline: {key:?} = {symbol:?}");

        let isa = &*self.isa;
        let pointer_type = isa.pointer_type();
        let wasm_call_sig = wasm_call_signature(isa, wasm_func_ty, &self.tunables);
        let array_call_sig = array_call_signature(isa);
        let mut alias_regions = AliasRegions::new(isa.pointer_bytes());

        let mut compiler = self.function_compiler();
        let func = ir::Function::with_name_signature(key_to_name(key), wasm_call_sig);
        let (mut builder, block0) = compiler.builder(func);

        let args = builder.func.dfg.block_params(block0).to_vec();
        let callee_vmctx = args[0];
        let caller_vmctx = args[1];

        // We are exiting Wasm, so save our PC and FP.
        //
        // Assert that the caller vmctx really is a core Wasm vmctx, since
        // that's what we are assuming with our offsets below.
        self.debug_assert_vmctx_kind(
            &mut builder,
            &mut alias_regions,
            caller_vmctx,
            wasmtime_environ::VMCONTEXT_MAGIC,
        );
        let vm_store_context = alias_regions
            .vmctx()
            .store_context()
            .load(&mut builder.cursor(), caller_vmctx);
        save_last_wasm_exit_fp_and_pc(
            &mut builder,
            pointer_type,
            &mut alias_regions,
            vm_store_context,
        );

        // Spill all wasm arguments to the stack in `ValRaw` slots.
        let (args_base, args_len) = self.allocate_stack_array_and_spill_args(
            &mut alias_regions,
            wasm_func_ty,
            &mut builder,
            &args[2..],
        );
        let args_len = builder.ins().iconst(pointer_type, i64::from(args_len));

        // Load the actual callee out of the
        // `VMArrayCallHostFuncContext::host_func`.
        let func_ref_offset = alias_regions
            .offsets()
            .get_ptr_size()
            .vmarray_call_host_func_context_func_ref();
        let callee = alias_regions
            .vm_func_ref()
            .array_call()
            .relative_to(func_ref_offset.into())
            .load(&mut builder.cursor(), callee_vmctx);

        let rr_call = (recording == TraceRecording::Enabled).then(|| {
            let func = builder
                .ins()
                .iadd_imm_s(callee_vmctx, i64::from(func_ref_offset));
            let (call, recorded) = self.rr_enter(
                &mut builder,
                &mut alias_regions,
                caller_vmctx,
                vm_store_context,
                func,
                args_base,
                RrCallKind::WasmToHost,
            );
            self.raise_if_host_trapped(&mut builder, &mut alias_regions, caller_vmctx, recorded);
            call
        });

        // Do an indirect call to the callee.
        let callee_signature = builder.func.import_signature(array_call_sig);
        let call = self.call_indirect_host(
            &mut builder,
            HostCall::ArrayCall,
            callee_signature,
            callee,
            &[callee_vmctx, caller_vmctx, args_base, args_len],
        );
        let mut succeeded = builder.func.dfg.inst_results(call)[0];

        // Record the outcome, and on failure the error that is raised below.
        if let Some(rr_call) = rr_call {
            let recorded = self.rr_leave(
                &mut builder,
                &mut alias_regions,
                caller_vmctx,
                rr_call,
                args_base,
                RrCallKind::WasmToHost,
                succeeded,
            );
            succeeded = builder.ins().band(succeeded, recorded);
        }

        // Invoke `raise` if the callee (host) returned an error.
        self.raise_if_host_trapped(&mut builder, &mut alias_regions, caller_vmctx, succeeded);

        // Return results from the array as native return values.
        let results = self.load_values_from_array(
            &mut alias_regions,
            wasm_func_ty.results(),
            &mut builder,
            args_base,
            args_len,
        );
        builder.ins().return_(&results);
        builder.finalize(self.isa().frontend_config());
        crate::alias_region::debug_assert_all_mem_insts_have_alias_regions(
            &compiler.cx.codegen_context.func,
        );

        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: false,
        })
    }

    /// Compile the entry point of a record/replay activation's raw fiber.
    ///
    /// This is called by the fiber's start routine with the activation's
    /// `VMReplayControl` and never returns:
    ///
    /// ```ignore
    /// unsafe extern "C" fn replay_start(control: *mut VMReplayControl, _: *mut u8) -> ! {
    ///     let f = (*control).entry;
    ///     let ok = (f.array_call)(f.vmctx, (*control).entry_caller,
    ///                             (*control).entry_values, (*control).entry_values_len);
    ///     (*control).reason = if ok { RrYield::Returned } else { RrYield::Trapped };
    ///     ((*control).switch)((*control).switch_arg);
    ///     unreachable!() // the driver never resumes a finished activation
    /// }
    /// ```
    ///
    /// A trap in the entry function lands in its array-to-Wasm trampoline,
    /// which returns `false` here, so every exit from the guest goes through
    /// this function's final yield and no host frames remain on the fiber.
    fn compile_replay_start(
        &self,
        key: FuncKey,
        symbol: &str,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling replay start trampoline: {key:?} = {symbol:?}");

        let isa = &*self.isa;
        let pointer_type = isa.pointer_type();
        let call_conv = CallConv::triple_default(isa.triple());
        let mut alias_regions = AliasRegions::new(isa.pointer_bytes());

        let mut sig = ir::Signature::new(call_conv);
        sig.params.push(ir::AbiParam::new(pointer_type));
        sig.params.push(ir::AbiParam::new(pointer_type));

        let mut compiler = self.function_compiler();
        let func = ir::Function::with_name_signature(key_to_name(key), sig);
        let (mut builder, block0) = compiler.builder(func);
        let control = builder.func.dfg.block_params(block0)[0];

        let mut cursor = builder.cursor();
        let entry = alias_regions
            .vm_replay_control()
            .entry()
            .load(&mut cursor, control);
        let caller = alias_regions
            .vm_replay_control()
            .entry_caller()
            .load(&mut cursor, control);
        let values = alias_regions
            .vm_replay_control()
            .entry_values()
            .load(&mut cursor, control);
        let values_len = alias_regions
            .vm_replay_control()
            .entry_values_len()
            .load(&mut cursor, control);
        let array_call = alias_regions
            .vm_func_ref()
            .array_call()
            .load(&mut cursor, entry);
        let callee_vmctx = alias_regions.vm_func_ref().vmctx().load(&mut cursor, entry);

        let array_call_sig = builder.func.import_signature(array_call_signature(isa));
        let call = builder.ins().call_indirect(
            array_call_sig,
            array_call,
            &[callee_vmctx, caller, values, values_len],
        );
        let succeeded = builder.func.dfg.inst_results(call)[0];
        let returned = builder
            .ins()
            .iconst(ir::types::I32, i64::from(RrYield::Returned as u32));
        let trapped = builder
            .ins()
            .iconst(ir::types::I32, i64::from(RrYield::Trapped as u32));
        let reason = builder.ins().select(succeeded, returned, trapped);
        alias_regions
            .vm_replay_control()
            .reason()
            .store(&mut builder.cursor(), control, reason);

        self.replay_yield(&mut builder, &mut alias_regions, control);
        builder.ins().trap(TRAP_INTERNAL_ASSERT);

        builder.finalize(self.isa().frontend_config());
        crate::alias_region::debug_assert_all_mem_insts_have_alias_regions(
            &compiler.cx.codegen_context.func,
        );
        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: false,
        })
    }

    /// Compile the array-call implementation of every host function during
    /// replay:
    ///
    /// ```ignore
    /// unsafe extern "C" fn replay_host_call(
    ///     callee: *mut VMOpaqueContext,
    ///     caller: *mut VMContext,
    ///     values: *mut ValRaw,
    ///     values_len: usize,
    /// ) -> bool {
    ///     let control = (*(*caller).store_context).replay_control;
    ///     (*control).reason = RrYield::HostCall;
    ///     (*control).host_callee = callee;
    ///     (*control).host_values = values;
    ///     (*control).host_values_len = values_len;
    ///     ((*control).switch)((*control).switch_arg);
    ///     (*control).host_succeeded
    /// }
    /// ```
    ///
    /// The driver identifies the callee, checks the arguments, and writes the
    /// recorded results into `values` (or records the error that the calling
    /// Wasm-to-array trampoline then raises) before resuming.
    fn compile_replay_host_call(
        &self,
        key: FuncKey,
        symbol: &str,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling replay host-call trampoline: {key:?} = {symbol:?}");

        let isa = &*self.isa;
        let mut alias_regions = AliasRegions::new(isa.pointer_bytes());

        let mut compiler = self.function_compiler();
        let func = ir::Function::with_name_signature(key_to_name(key), array_call_signature(isa));
        let (mut builder, block0) = compiler.builder(func);
        let (callee, caller, values, values_len) = {
            let params = builder.func.dfg.block_params(block0);
            (params[0], params[1], params[2], params[3])
        };

        // Host functions are only called from core Wasm during replay.
        self.debug_assert_vmctx_kind(
            &mut builder,
            &mut alias_regions,
            caller,
            wasmtime_environ::VMCONTEXT_MAGIC,
        );
        let mut cursor = builder.cursor();
        let store_context = alias_regions
            .vmctx()
            .store_context()
            .load(&mut cursor, caller);
        let control = alias_regions
            .vm_store_context()
            .replay_control()
            .load(&mut cursor, store_context);
        let host_call = cursor
            .ins()
            .iconst(ir::types::I32, i64::from(RrYield::HostCall as u32));
        alias_regions
            .vm_replay_control()
            .reason()
            .store(&mut cursor, control, host_call);
        alias_regions
            .vm_replay_control()
            .host_callee()
            .store(&mut cursor, control, callee);
        alias_regions
            .vm_replay_control()
            .host_values()
            .store(&mut cursor, control, values);
        alias_regions
            .vm_replay_control()
            .host_values_len()
            .store(&mut cursor, control, values_len);

        self.replay_yield(&mut builder, &mut alias_regions, control);

        // The driver stores exactly 0 or 1, the array calling convention's
        // `bool` result, so this needs no normalization.
        let succeeded = alias_regions
            .vm_replay_control()
            .host_succeeded()
            .load(&mut builder.cursor(), control);
        builder.ins().return_(&[succeeded]);

        builder.finalize(self.isa().frontend_config());
        crate::alias_region::debug_assert_all_mem_insts_have_alias_regions(
            &compiler.cx.codegen_context.func,
        );
        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: false,
        })
    }

    /// Yield to the replay loop if the running replay activation, if any, has
    /// been asked to stop:
    ///
    /// ```ignore
    /// let control = (*(*vmctx).store_context).replay_control;
    /// if !control.is_null() && (*control).reason == RrYield::Stopped {
    ///     ((*control).switch)((*control).switch_arg);
    /// }
    /// ```
    fn replay_yield_if_stopped<O: GetPtrSize>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
    ) {
        let check = builder.create_block();
        let stop = builder.create_block();
        let done = builder.create_block();
        let mut cursor = builder.cursor();
        let store_context = alias_regions
            .vmctx()
            .store_context()
            .load(&mut cursor, vmctx);
        let control = alias_regions
            .vm_store_context()
            .replay_control()
            .load(&mut cursor, store_context);
        builder.ins().brif(control, check, &[], done, &[]);

        builder.switch_to_block(check);
        builder.seal_block(check);
        let reason = alias_regions
            .vm_replay_control()
            .reason()
            .load(&mut builder.cursor(), control);
        let is_stop = builder.ins().icmp_imm_u(
            ir::condcodes::IntCC::Equal,
            reason,
            i64::from(RrYield::Stopped as u32),
        );
        builder.ins().brif(is_stop, stop, &[], done, &[]);

        builder.switch_to_block(stop);
        builder.seal_block(stop);
        self.replay_yield(builder, alias_regions, control);
        builder.ins().jump(done, &[]);

        builder.switch_to_block(done);
        builder.seal_block(done);
    }

    /// In the replay trampoline of a watchpoint builtin (`memory_watch_store`
    /// or `memory_watch_range`, whose arguments are `args`), calls
    /// `rr_replay_memory_write` to track the write for checkpoints, just
    /// before it happens.
    ///
    /// This must come after the watchpoint builtin, and after any stop there
    /// (see `replay_yield_if_stopped`), as the host may have taken or
    /// restored a checkpoint while replay was stopped. So it can't be folded
    /// into the watchpoint builtin: it has to observe what the debugger did
    /// while stopped, and stay logically as close to the actual store as
    /// possible. (Folding it in would need either a "pending write" or a
    /// "pending watchpoint" that is reported late in some circumstances, and
    /// invariants spread across the replay's state.)
    fn replay_memory_write<O: GetPtrSize>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        sigs: &BuiltinFunctionSignatures,
        vmctx: ir::Value,
        args: &[ir::Value],
    ) {
        let memory = args[1];
        let addr = args[2];
        // `memory_watch_store`'s length is a `u32`.
        let len = match builder.func.dfg.value_type(args[3]) {
            ir::types::I64 => args[3],
            _ => builder.ins().uextend(ir::types::I64, args[3]),
        };
        let write = BuiltinFunctionIndex::rr_replay_memory_write();
        let call = self.call_builtin(
            builder,
            alias_regions,
            vmctx,
            &[vmctx, memory, addr, len],
            write,
            sigs.host_signature(write),
        );
        let succeeded = builder.func.dfg.inst_results(call)[0];
        self.raise_if_host_trapped(builder, alias_regions, vmctx, succeeded);
    }

    /// Suspend a replay activation by calling the fiber switch routine named by
    /// its `VMReplayControl`. This returns when the driver resumes it.
    fn replay_yield<O: GetPtrSize>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        control: ir::Value,
    ) {
        let isa = &*self.isa;
        let pointer_type = isa.pointer_type();
        let mut sig = ir::Signature::new(CallConv::triple_default(isa.triple()));
        sig.params.push(ir::AbiParam::new(pointer_type));
        let sig = builder.func.import_signature(sig);
        let mut cursor = builder.cursor();
        let switch = alias_regions
            .vm_replay_control()
            .switch()
            .load(&mut cursor, control);
        let switch_arg = alias_regions
            .vm_replay_control()
            .switch_arg()
            .load(&mut cursor, control);
        builder.ins().call_indirect(sig, switch, &[switch_arg]);
    }

    fn compile_wasm_to_builtin(
        &self,
        key: FuncKey,
        symbol: &str,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling wasm-to-builtin trampoline: {key:?} = {symbol:?}");

        let isa = &*self.isa;
        let ptr_size = isa.pointer_bytes();
        let pointer_type = isa.pointer_type();
        let mut alias_regions = AliasRegions::new(ptr_size);
        let sigs = BuiltinFunctionSignatures::new(self);

        let (builtin_func_index, wasm_sig) = match key {
            FuncKey::WasmToBuiltinTrampoline(builtin) => (builtin, sigs.wasm_signature(builtin)),
            FuncKey::PatchableToBuiltinTrampoline(builtin) => {
                let mut sig = sigs.wasm_signature(builtin);
                // Patchable functions cannot return anything. We
                // raise any errors that occur below so this is fine.
                sig.returns.clear();
                sig.call_conv = CallConv::PreserveAll;
                (builtin, sig)
            }
            _ => unreachable!(),
        };
        let host_sig = sigs.host_signature(builtin_func_index);

        let mut compiler = self.function_compiler();
        let func = ir::Function::with_name_signature(key_to_name(key), wasm_sig.clone());
        let (mut builder, block0) = compiler.builder(func);
        let vmctx = builder.block_params(block0)[0];

        // Debug-assert that this is the right kind of vmctx, and then
        // additionally perform the "routine of the exit trampoline" of saving
        // fp/pc/etc.
        self.debug_assert_vmctx_kind(
            &mut builder,
            &mut alias_regions,
            vmctx,
            wasmtime_environ::VMCONTEXT_MAGIC,
        );
        let vm_store_context = alias_regions
            .vmctx()
            .store_context()
            .load(&mut builder.cursor(), vmctx);
        save_last_wasm_exit_fp_and_pc(
            &mut builder,
            pointer_type,
            &mut alias_regions,
            vm_store_context,
        );

        // Now it's time to delegate to the actual builtin. Forward all our own
        // arguments to the libcall itself.
        let args = builder.block_params(block0).to_vec();
        let call = self.call_builtin(
            &mut builder,
            &mut alias_regions,
            vmctx,
            &args,
            builtin_func_index,
            host_sig,
        );
        let results = builder.func.dfg.inst_results(call).to_vec();

        // Libcalls do not explicitly jump/raise on traps but instead return a
        // code indicating whether they trapped or not. This means that it's the
        // responsibility of the trampoline to check for an trapping return
        // value and raise a trap as appropriate. With the `results` above check
        // what `index` is and for each libcall that has a trapping return value
        // process it here.
        match builtin_func_index.trap_sentinel() {
            Some(TrapSentinel::Falsy) => {
                self.raise_if_host_trapped(&mut builder, &mut alias_regions, vmctx, results[0]);
            }
            Some(TrapSentinel::NegativeTwo) => {
                let ty = builder.func.dfg.value_type(results[0]);
                let trapped = builder.ins().iconst(ty, -2);
                let succeeded = builder.ins().icmp(IntCC::NotEqual, results[0], trapped);
                self.raise_if_host_trapped(&mut builder, &mut alias_regions, vmctx, succeeded);
            }
            Some(TrapSentinel::Negative) => {
                let ty = builder.func.dfg.value_type(results[0]);
                let zero = builder.ins().iconst(ty, 0);
                let succeeded =
                    builder
                        .ins()
                        .icmp(IntCC::SignedGreaterThanOrEqual, results[0], zero);
                self.raise_if_host_trapped(&mut builder, &mut alias_regions, vmctx, succeeded);
            }
            Some(TrapSentinel::NegativeOne) => {
                let ty = builder.func.dfg.value_type(results[0]);
                let minus_one = builder.ins().iconst(ty, -1);
                let succeeded = builder.ins().icmp(IntCC::NotEqual, results[0], minus_one);
                self.raise_if_host_trapped(&mut builder, &mut alias_regions, vmctx, succeeded);
            }
            None => {}
        }

        // During replay, a debug event (a breakpoint, watchpoint, trap, or
        // interrupt at an epoch check) stops the activation by yielding to the replay loop
        // once the libcall has returned, so that no host frames remain on the
        // suspended stack. Fuel and epoch checks also yield this way to let the
        // replay loop yield to the async executor.
        if self.tunables.rr == Some(RrConfig::Replaying)
            && [
                BuiltinFunctionIndex::breakpoint(),
                BuiltinFunctionIndex::rr_raise_event(),
                BuiltinFunctionIndex::memory_watch_store(),
                BuiltinFunctionIndex::memory_watch_range(),
                BuiltinFunctionIndex::new_epoch(),
                BuiltinFunctionIndex::out_of_gas(),
            ]
            .contains(&builtin_func_index)
        {
            self.replay_yield_if_stopped(&mut builder, &mut alias_regions, vmctx);
        }

        if self.tunables.rr == Some(RrConfig::Replaying)
            && (builtin_func_index == BuiltinFunctionIndex::memory_watch_store()
                || builtin_func_index == BuiltinFunctionIndex::memory_watch_range())
        {
            self.replay_memory_write(&mut builder, &mut alias_regions, &sigs, vmctx, &args);
        }

        // And finally, return all the results of this libcall.
        if !wasm_sig.returns.is_empty() {
            builder.ins().return_(&results);
        } else {
            builder.ins().return_(&[]);
        }
        builder.finalize(self.isa().frontend_config());
        crate::alias_region::debug_assert_all_mem_insts_have_alias_regions(
            &compiler.cx.codegen_context.func,
        );

        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: false,
        })
    }

    fn compile_module_startup(
        &self,
        translation: &ModuleTranslation<'_>,
        types: &ModuleTypesBuilder,
        key: FuncKey,
        ty: &WasmFuncType,
    ) -> Result<CompiledFunctionBody, CompileError> {
        let mut compiler = self.function_compiler();
        let context = &mut compiler.cx.codegen_context;
        context.func.signature = wasm_call_signature(&*self.isa, ty, &self.tunables);
        let (namespace, index) = key.into_raw_parts();
        context.func.name = UserFuncName::User(UserExternalName { namespace, index });
        let mut func_env = FuncEnvironment::new(self, translation, types, ty, key, None, 0, None);
        compiler
            .cx
            .func_translator
            .translate_module_startup(&mut context.func, &mut func_env)?;
        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: func_env.needs_gc_heap(),
        })
    }
}

fn box_dyn_any_compiled_function(f: CompiledFunction) -> Box<dyn Any + Send + Sync> {
    let b = box_dyn_any(f);
    debug_assert!(b.is::<CompiledFunction>());
    b
}

fn box_dyn_any_compiler_context(ctx: Option<Box<CompilerContext>>) -> Box<dyn Any + Send + Sync> {
    let b = box_dyn_any(ctx);
    debug_assert!(b.is::<Option<Box<CompilerContext>>>());
    b
}

fn box_dyn_any(x: impl Any + Send + Sync) -> Box<dyn Any + Send + Sync> {
    log::trace!(
        "making Box<dyn Any + Send + Sync> of {}",
        std::any::type_name_of_val(&x)
    );
    let b = Box::new(x);
    let r: &(dyn Any + Sync + Send) = &*b;
    log::trace!("  --> {r:#p}");
    b
}

impl wasmtime_environ::Compiler for Compiler {
    fn inlining_compiler(&self) -> Option<&dyn wasmtime_environ::InliningCompiler> {
        Some(self)
    }

    fn compile_function(
        &self,
        translation: &ModuleTranslation<'_>,
        key: FuncKey,
        input: FunctionBodyData<'_>,
        types: &ModuleTypesBuilder,
        component: Option<wasmtime_environ::EnclosingComponent<'_>>,
        symbol: &str,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling Wasm function: {key:?} = {symbol:?}");

        let isa = &*self.isa;
        let module = &translation.module;

        let (module_index, def_func_index) = key.unwrap_defined_wasm_function();
        debug_assert_eq!(translation.module_index(), module_index);

        let func_index = module.func_index(def_func_index);
        let sig = translation.module.functions[func_index]
            .signature
            .unwrap_module_type_index();
        let wasm_func_ty = types[sig].unwrap_func();

        let mut compiler = self.function_compiler();

        let context = &mut compiler.cx.codegen_context;
        context.func.signature = wasm_call_signature(isa, wasm_func_ty, &self.tunables);
        let (namespace, index) = key.into_raw_parts();
        context.func.name = UserFuncName::User(UserExternalName { namespace, index });

        if self.tunables.debug_native {
            context.func.collect_debug_info();
        }

        // Branch hints are keyed by function-body-relative offset, so the body's
        // module-relative start is needed to convert source locations later.
        let FunctionBodyData { validator, body } = input;
        let func_body_offset = body.get_binary_reader().original_position();

        let mut func_env = FuncEnvironment::new(
            self,
            translation,
            types,
            wasm_func_ty,
            key,
            Some(func_index),
            func_body_offset,
            component,
        );

        // The `stack_limit` global value below is the implementation of stack
        // overflow checks in Wasmtime.
        //
        // The Wasm spec defines that stack overflows will raise a trap, and
        // there's also an added constraint where as an embedder you frequently
        // are running host-provided code called from wasm. WebAssembly and
        // native code currently share the same call stack, so Wasmtime needs to
        // make sure that host-provided code will have enough call-stack
        // available to it.
        //
        // The way that stack overflow is handled here is by adding a prologue
        // check to all functions for how much native stack is remaining. The
        // `VMContext` pointer is the first argument to all functions, and the
        // first field of this structure is `*const VMStoreContext` and the
        // third field of that is the stack limit. Note that the stack limit in
        // this case means "if the stack pointer goes below this, trap". Each
        // function which consumes stack space or isn't a leaf function starts
        // off by loading the stack limit, checking it against the stack
        // pointer, and optionally traps.
        //
        // This manual check allows the embedder to give wasm a relatively
        // precise amount of stack allocation. Using this scheme we reserve a
        // chunk of stack for wasm code relative from where wasm code was
        // called. This ensures that native code called by wasm should have
        // native stack space to run, and the numbers of stack spaces here
        // should all be configurable for various embeddings.
        //
        // Note that this check is independent of each thread's stack guard page
        // here. If the stack guard page is reached that's still considered an
        // abort for the whole program since the runtime limits configured by
        // the embedder should cause wasm to trap before it reaches that
        // (ensuring the host has enough space as well for its functionality).
        if !isa.triple().is_pulley() {
            let store_ctx = func_env
                .alias_regions
                .vmctx()
                .store_context()
                .to_deferred_load(&mut context.func);
            let stack_limit = func_env
                .alias_regions
                .vm_store_context()
                .stack_limit()
                .to_deferred_load(&mut context.func);
            let stack_limit = VmctxLoadChain::new([store_ctx, stack_limit].into());
            let limit = stack_limit.emit_global(&mut context.func);
            context.func.stack_limit = if self.tunables.signals_based_traps {
                ir::StackLimit::Trap { limit }
            } else {
                // Without signal handlers we can't simply trap on overflow, so
                // instead the prologue's check tail-calls the `stack_overflow`
                // builtin's trampoline, which raises the trap. This works
                // because every wasm function's signature begins with the same
                // `vmctx` parameter as the trampoline's: see the builtin's
                // documentation.
                let func = func_env
                    .builtin_functions
                    .load_builtin(&mut context.func, BuiltinFunctionIndex::stack_overflow());
                ir::StackLimit::Call { limit, func }
            };
        }
        let mut validator =
            validator.into_validator(mem::take(&mut compiler.cx.validator_allocations));
        compiler.cx.func_translator.translate_body(
            &mut validator,
            body.clone(),
            &mut context.func,
            &mut func_env,
        )?;

        let needs_gc_heap = func_env.needs_gc_heap();

        if let Some((_, slot_builder)) = func_env.state_slot {
            compiler.cx.debug_slot_descriptor = Some(slot_builder);
        }

        let timing = cranelift_codegen::timing::take_current();
        log::debug!("`{symbol}` translated to CLIF in {:?}", timing.total());
        log::trace!("`{symbol}` timing info\n{timing}");

        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap,
        })
    }

    fn compile_trampoline(
        &self,
        translation: Option<&ModuleTranslation<'_>>,
        key: FuncKey,
        types: &ModuleTypesBuilder,
        symbol: &str,
    ) -> Result<CompiledFunctionBody, CompileError> {
        match key {
            FuncKey::ArrayToWasmTrampoline(module_index, def_func_index) => {
                let translation = translation.unwrap();
                let func_index = translation.module.func_index(def_func_index);
                let sig = translation.module.functions[func_index]
                    .signature
                    .unwrap_module_type_index();
                let record = (self.trace_recording() == TraceRecording::Enabled).then(|| {
                    let offsets = wasmtime_environ::VMOffsets::new(
                        self.isa.pointer_bytes(),
                        &translation.module,
                    );
                    let func_ref = translation.module.functions[func_index].func_ref;
                    offsets.func_refs().at(func_ref)
                });
                self.array_to_wasm_trampoline(
                    key,
                    FuncKey::DefinedWasmFunction(module_index, def_func_index),
                    types[sig].unwrap_func(),
                    symbol,
                    wasmtime_environ::VMCONTEXT_MAGIC,
                    record,
                    |alias_regions, _pointer_type, cursor, vmctx| {
                        alias_regions.vmctx().store_context().load(cursor, vmctx)
                    },
                )
            }

            FuncKey::WasmToArrayTrampoline(ty) => {
                let ty = types[ty].unwrap_func();
                self.compile_wasm_to_array_trampoline(ty, key, symbol, self.trace_recording())
            }
            // Host resource destructors run within the recorded host call of
            // their `resource.drop` trampoline.
            FuncKey::ResourceDropTrampoline => {
                let ty = types.find_resource_drop_signature().unwrap();
                let ty = types[ty].unwrap_func();
                self.compile_wasm_to_array_trampoline(ty, key, symbol, TraceRecording::Disabled)
            }

            FuncKey::DefinedWasmFunction(..) => {
                panic!("use `compile_function` instead")
            }

            FuncKey::WasmToBuiltinTrampoline(..) | FuncKey::PatchableToBuiltinTrampoline(_) => {
                self.compile_wasm_to_builtin(key, symbol)
            }

            FuncKey::PulleyHostCall(_) => unreachable!(),

            FuncKey::ReplayStart => self.compile_replay_start(key, symbol),
            FuncKey::ReplayHostCall => self.compile_replay_host_call(key, symbol),

            FuncKey::ComponentTrampoline(..) | FuncKey::UnsafeIntrinsic(..) => {
                unreachable!()
            }

            FuncKey::ModuleStartup(abi, module) => {
                let translation = translation.unwrap();
                let ty = match translation.module.startup {
                    ModuleStartup::None => unreachable!(),
                    ModuleStartup::Always(t) | ModuleStartup::IfMemoriesNeedInit(t) => {
                        t.unwrap_module_type_index()
                    }
                };
                let ty = types[ty].unwrap_func();
                match abi {
                    // This is a thin array-to-wasm shim around the actual
                    // implementation.
                    Abi::Array => self.array_to_wasm_trampoline(
                        key,
                        FuncKey::ModuleStartup(Abi::Wasm, module),
                        ty,
                        symbol,
                        wasmtime_environ::VMCONTEXT_MAGIC,
                        (self.trace_recording() == TraceRecording::Enabled).then(|| {
                            wasmtime_environ::VMOffsets::new(
                                self.isa.pointer_bytes(),
                                &translation.module,
                            )
                            .startup_func_ref()
                        }),
                        |alias_regions, _pointer_type, cursor, vmctx| {
                            alias_regions.vmctx().store_context().load(cursor, vmctx)
                        },
                    ),
                    // Delegate to a helper to finish compiling this.
                    Abi::Wasm => self.compile_module_startup(translation, types, key, ty),
                    Abi::Patchable => unreachable!(),
                }
            }
        }
    }

    fn append_code(
        &self,
        obj: &mut Object<'static>,
        funcs: &[(String, FuncKey, Box<dyn Any + Send + Sync>)],
        resolve_reloc: &dyn Fn(usize, FuncKey) -> usize,
    ) -> Result<Vec<(Option<SymbolId>, FunctionLoc)>> {
        log::trace!(
            "appending functions to object file: {:#?}",
            funcs.iter().map(|(sym, _, _)| sym).collect::<Vec<_>>()
        );

        let mut addrs = AddressMapSection::default();
        let mut traps = TrapEncodingBuilder::default();
        let mut stack_maps = StackMapSection::default();
        let mut exception_tables = ExceptionTableBuilder::default();
        let mut frame_tables = FrameTableBuilder::default();

        let funcs = funcs
            .iter()
            .map(|(sym, key, func)| {
                debug_assert!(!func.is::<Option<Box<CompilerContext>>>());
                debug_assert!(func.is::<CompiledFunction>());
                let func = func.downcast_ref::<CompiledFunction>().unwrap();
                (sym, *key, func)
            })
            .collect::<Vec<_>>();

        // The text builder places the constants after the functions so that it
        // can resolve relocations to them. `ModuleTextBuilder::finish` then
        // moves the constants to `.wasmtime.constants`.
        let num_constants: usize = funcs
            .iter()
            .filter_map(|(_, _, func)| func.constants.as_ref())
            .map(|constants| constants.offsets.len())
            .sum();
        let mut builder = ModuleTextBuilder::new(
            obj,
            self,
            self.isa.text_section_builder(funcs.len() + num_constants),
            funcs.len(),
        );
        if self.linkopts.force_jump_veneers {
            builder.force_veneers();
        }

        let mut frame_descriptors = HashMap::new();
        if self.tunables.debug_guest {
            for (_, key, func) in &funcs {
                frame_descriptors.insert(
                    *key,
                    func.debug_slot_descriptor
                        .as_ref()
                        .map(|builder| builder.serialize())
                        .unwrap_or_else(|| vec![]),
                );
            }
        }

        let mut breakpoint_table: Vec<(StaticModuleIndex, ModulePC, Range<u32>)> = Vec::new();
        let mut nop_units = None;

        let mut ret = Vec::with_capacity(funcs.len());
        for (i, (sym, _key, func)) in funcs.iter().enumerate() {
            let (sym_id, range) = builder.append_func(&sym, func, |idx| resolve_reloc(i, idx));
            log::trace!("symbol id {sym_id:?} = {sym:?}");

            if self.tunables.generate_address_map {
                let addr = func.address_map();
                addrs.push(range.clone(), &addr.instructions);
            }

            clif_to_env_stack_maps(
                &mut stack_maps,
                range.clone(),
                func.buffer.user_stack_maps(),
            );

            traps.push(
                range.clone(),
                &func.traps(&self.tunables).collect::<Vec<_>>(),
            );
            clif_to_env_exception_tables(
                &mut exception_tables,
                range.clone(),
                func.buffer.call_sites(),
            )?;
            if self.tunables.debug_guest {
                frame_tables.add_func_start(u32::try_from(range.start).unwrap());
            }
            if self.tunables.debug_guest
                && let Some(frame_layout) = func.buffer.frame_layout()
            {
                clif_to_env_frame_tables(
                    &mut frame_tables,
                    range.clone(),
                    func.buffer.debug_tags(),
                    frame_layout,
                    &frame_descriptors,
                )?;
            }
            if self.tunables.debug_guest {
                clif_to_env_breakpoints(
                    range.clone(),
                    func.breakpoint_patches(),
                    &mut breakpoint_table,
                )?;
                nop_units.get_or_insert_with(|| func.buffer.nop_units.clone());
            }
            builder.append_padding(self.linkopts.padding_between_functions);

            let info = FunctionLoc {
                start: u32::try_from(range.start).unwrap(),
                length: u32::try_from(range.end - range.start).unwrap(),
            };
            ret.push((sym_id, info));
        }

        // Sort breakpoints by module, then Wasm PC, now. Note that the
        // same Wasm PC may appear in multiple functions (due to
        // inlining), even in another module's functions, so it is only
        // now that we can aggregate all appearances of a PC together
        // for breakpoint metadata indexed by that module and PC.
        breakpoint_table.sort_by_key(|(module, wasm_pc, _text_range)| (*module, *wasm_pc));

        builder.finish(|text| {
            if !breakpoint_table.is_empty() {
                let nop_units = nop_units.as_ref().unwrap();
                let fill_with_nops = |mut slice: &mut [u8]| {
                    while !slice.is_empty() {
                        let nop_unit = nop_units
                            .iter()
                            .rev()
                            .find(|u| u.len() <= slice.len())
                            .expect("no NOP is small enough for remaining slice");
                        let (nop_sized_chunk, rest) = slice.split_at_mut(nop_unit.len());
                        nop_sized_chunk.copy_from_slice(&nop_unit);
                        slice = rest;
                    }
                };

                for (module, wasm_pc, text_range) in &breakpoint_table {
                    let start = usize::try_from(text_range.start).unwrap();
                    let end = usize::try_from(text_range.end).unwrap();
                    let text = &mut text[start..end];
                    frame_tables.add_breakpoint_patch(*module, *wasm_pc, text_range.start, text);
                    fill_with_nops(text);
                }
            }
        });

        if self.tunables.generate_address_map {
            addrs.append_to(obj);
        }
        stack_maps.append_to(obj);
        traps.append_to(obj);

        let exception_section = obj.add_section(
            obj.segment_name(StandardSegment::Data).to_vec(),
            ELF_WASMTIME_EXCEPTIONS.as_bytes().to_vec(),
            SectionKind::ReadOnlyData,
        );
        exception_tables.serialize(|bytes| {
            obj.append_section_data(exception_section, bytes, 1);
        });

        if self.tunables.debug_guest {
            let frame_table_section = obj.add_section(
                obj.segment_name(StandardSegment::Data).to_vec(),
                ELF_WASMTIME_FRAMES.as_bytes().to_vec(),
                SectionKind::ReadOnlyData,
            );
            frame_tables.serialize(|bytes| {
                obj.append_section_data(frame_table_section, bytes, 1);
            });
        }

        Ok(ret)
    }

    fn triple(&self) -> &target_lexicon::Triple {
        self.isa.triple()
    }

    fn flags(&self) -> Vec<(&'static str, FlagValue<'static>)> {
        crate::clif_flags_to_wasmtime(self.isa.flags().iter())
    }

    fn isa_flags(&self) -> Vec<(&'static str, FlagValue<'static>)> {
        crate::clif_flags_to_wasmtime(self.isa.isa_flags())
    }

    fn is_branch_protection_enabled(&self) -> bool {
        self.isa.is_branch_protection_enabled()
    }

    fn supports_wasm_simd(&self) -> bool {
        // Not all vector extensions support every `v128` lane type, such as
        // riscv64's Zve32x.
        self.isa.supports_vector_load_store(ir::types::F64X2)
    }

    fn component_compiler(&self) -> &dyn wasmtime_environ::component::ComponentCompiler {
        self
    }

    fn append_dwarf<'a>(
        &self,
        obj: &mut Object<'_>,
        translations: &'a PrimaryMap<StaticModuleIndex, ModuleTranslation<'a>>,
        get_func: &'a dyn Fn(
            StaticModuleIndex,
            DefinedFuncIndex,
        ) -> (Option<SymbolId>, &'a (dyn Any + Send + Sync)),
        dwarf_package_bytes: Option<&'a [u8]>,
        tunables: &'a Tunables,
    ) -> Result<()> {
        log::trace!("appending DWARF debug info");

        let get_func = move |m, f| {
            let (sym, any) = get_func(m, f);
            log::trace!("get_func({m:?}, {f:?}) -> ({sym:?}, {any:#p})");
            debug_assert!(!any.is::<Option<Box<CompilerContext>>>());
            debug_assert!(any.is::<CompiledFunction>());
            (
                sym,
                any.downcast_ref::<CompiledFunction>().unwrap().metadata(),
            )
        };

        let mut compilation = crate::debug::Compilation::new(
            &*self.isa,
            translations,
            &get_func,
            dwarf_package_bytes,
            tunables,
        );
        let dwarf_sections = crate::debug::emit_dwarf(&*self.isa, &mut compilation)
            .with_context(|| "failed to emit DWARF debug information")?;

        let (debug_bodies, debug_relocs): (Vec<_>, Vec<_>) = dwarf_sections
            .iter()
            .map(|s| ((s.name, &s.body), (s.name, &s.relocs)))
            .unzip();
        let mut dwarf_sections_ids = HashMap::new();
        for (name, body) in debug_bodies {
            let segment = obj.segment_name(StandardSegment::Debug).to_vec();
            let section_id = obj.add_section(segment, name.as_bytes().to_vec(), SectionKind::Debug);
            dwarf_sections_ids.insert(name, section_id);
            obj.append_section_data(section_id, &body, 1);
        }

        // Write all debug data relocations.
        for (name, relocs) in debug_relocs {
            let section_id = *dwarf_sections_ids.get(name).unwrap();
            for reloc in relocs {
                let target_symbol = match reloc.target {
                    DwarfSectionRelocTarget::Func(id) => compilation.symbol_id(id).unwrap(),
                    DwarfSectionRelocTarget::Section(name) => {
                        obj.section_symbol(dwarf_sections_ids[name])
                    }
                };
                obj.add_relocation(
                    section_id,
                    object::write::Relocation {
                        offset: u64::from(reloc.offset),
                        symbol: target_symbol,
                        addend: i64::from(reloc.addend),
                        flags: RelocationFlags::Generic {
                            size: reloc.size << 3,
                            kind: RelocationKind::Absolute,
                            encoding: RelocationEncoding::Generic,
                        },
                    },
                )?;
            }
        }

        Ok(())
    }

    fn create_systemv_cie(&self) -> Option<gimli::write::CommonInformationEntry> {
        self.isa.create_systemv_cie()
    }

    fn compiled_function_relocation_targets<'a>(
        &'a self,
        func: &'a dyn Any,
    ) -> Box<dyn Iterator<Item = FuncKey> + 'a> {
        debug_assert!(!func.is::<Option<Box<CompilerContext>>>());
        debug_assert!(func.is::<CompiledFunction>());
        let func = func.downcast_ref::<CompiledFunction>().unwrap();
        Box::new(func.relocations().map(|r| r.reloc_target))
    }

    fn release_caches(&self) {
        *self.contexts.lock().unwrap() = Vec::new();
    }
}

impl InliningCompiler for Compiler {
    fn calls(&self, func_body: &CompiledFunctionBody, calls: &mut IndexSet<FuncKey>) -> Result<()> {
        debug_assert!(!func_body.code.is::<CompiledFunction>());
        debug_assert!(func_body.code.is::<Option<Box<CompilerContext>>>());
        let cx = func_body
            .code
            .downcast_ref::<Option<Box<CompilerContext>>>()
            .unwrap()
            .as_ref()
            .unwrap();
        let func = &cx.codegen_context.func;
        calls.extend(
            func.params
                .user_named_funcs()
                .values()
                .map(|name| FuncKey::from_raw_parts(name.namespace, name.index))
                .filter(|key| match key {
                    FuncKey::DefinedWasmFunction(..) => true,
                    FuncKey::UnsafeIntrinsic(..) => true,
                    _ => false,
                }),
        );
        Ok(())
    }

    fn size(&self, func_body: &CompiledFunctionBody) -> u32 {
        debug_assert!(!func_body.code.is::<CompiledFunction>());
        debug_assert!(func_body.code.is::<Option<Box<CompilerContext>>>());
        let cx = func_body
            .code
            .downcast_ref::<Option<Box<CompilerContext>>>()
            .unwrap()
            .as_ref()
            .unwrap();
        let func = &cx.codegen_context.func;
        let size = func.dfg.values().len();
        u32::try_from(size).unwrap()
    }

    fn inline<'a>(
        &self,
        func_body: &mut CompiledFunctionBody,
        get_callee: &'a mut dyn FnMut(FuncKey, CallSite) -> Option<&'a CompiledFunctionBody>,
    ) -> Result<()> {
        debug_assert!(!func_body.code.is::<CompiledFunction>());
        debug_assert!(func_body.code.is::<Option<Box<CompilerContext>>>());
        let code = func_body
            .code
            .downcast_mut::<Option<Box<CompilerContext>>>()
            .unwrap();
        let cx = code.as_mut().unwrap();

        cx.codegen_context.inline(Inliner(get_callee))?;
        return Ok(());

        struct Inliner<'a>(
            &'a mut dyn FnMut(FuncKey, CallSite) -> Option<&'a CompiledFunctionBody>,
        );

        impl cranelift_codegen::inline::Inline for Inliner<'_> {
            fn inline(
                &mut self,
                caller: &ir::Function,
                call_inst: ir::Inst,
                _call_opcode: ir::Opcode,
                callee: ir::FuncRef,
                _call_args: &[ir::Value],
            ) -> InlineCommand<'_> {
                let callee = &caller.dfg.ext_funcs[callee].name;
                let callee = match callee {
                    ir::ExternalName::User(callee) => *callee,
                    ir::ExternalName::TestCase(_)
                    | ir::ExternalName::LibCall(_)
                    | ir::ExternalName::KnownSymbol(_) => return InlineCommand::KeepCall,
                };
                let callee = &caller.params.user_named_funcs()[callee];
                let callee = FuncKey::from_raw_parts(callee.namespace, callee.index);
                match callee {
                    FuncKey::DefinedWasmFunction(..) => {}
                    FuncKey::UnsafeIntrinsic(..) => {}
                    _ => return InlineCommand::KeepCall,
                }
                let is_cold = caller
                    .layout
                    .inst_block(call_inst)
                    .is_some_and(|block| caller.layout.is_cold(block));
                match (self.0)(callee, CallSite { is_cold }) {
                    None => InlineCommand::KeepCall,
                    Some(func_body) => {
                        debug_assert!(!func_body.code.is::<CompiledFunction>());
                        debug_assert!(func_body.code.is::<Option<Box<CompilerContext>>>());
                        let cx = func_body
                            .code
                            .downcast_ref::<Option<Box<CompilerContext>>>()
                            .unwrap();
                        InlineCommand::Inline {
                            callee: Cow::Borrowed(&cx.as_ref().unwrap().codegen_context.func),
                            // We've already visited the callee for inlining
                            // due to our bottom-up approach, no need to
                            // visit it again.
                            visit_callee: false,
                        }
                    }
                }
            }
        }
    }

    fn finish_compiling(
        &self,
        func_body: &mut CompiledFunctionBody,
        input: Option<wasmparser::FunctionBody<'_>>,
        symbol: &str,
    ) -> Result<()> {
        log::trace!("finish compiling {symbol:?}");
        debug_assert!(!func_body.code.is::<CompiledFunction>());
        debug_assert!(func_body.code.is::<Option<Box<CompilerContext>>>());
        let cx = func_body
            .code
            .downcast_mut::<Option<Box<CompilerContext>>>()
            .unwrap()
            .take()
            .unwrap();
        let compiler = FunctionCompiler { compiler: self, cx };

        let symbol = match compiler.cx.abi {
            None => Cow::Borrowed(symbol),
            Some(Abi::Wasm) => Cow::Owned(format!("{symbol}_wasm_call")),
            Some(Abi::Array) => Cow::Owned(format!("{symbol}_array_call")),
            Some(Abi::Patchable) => Cow::Owned(format!("{symbol}_patchable_call")),
        };

        let compiled_func = if let Some(input) = input {
            compiler.finish_with_info(Some((&input, &self.tunables)), &symbol)?
        } else {
            compiler.finish(&symbol)?
        };

        let timing = cranelift_codegen::timing::take_current();
        log::debug!("`{symbol}` compiled in {:?}", timing.total());
        log::trace!("`{symbol}` timing info\n{timing}");

        func_body.code = box_dyn_any_compiled_function(compiled_func);
        Ok(())
    }
}

struct CraneliftCacheStore(Arc<dyn CacheStore>);

impl cranelift_codegen::incremental_cache::CacheKvStore for CraneliftCacheStore {
    fn get(&self, key: &[u8]) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.0.get(key)
    }
    fn insert(&mut self, key: &[u8], val: Vec<u8>) {
        self.0.insert(key, val);
    }
}

fn compile_maybe_cached<'a>(
    context: &'a mut Context,
    isa: &dyn TargetIsa,
    cache_ctx: Option<&mut IncrementalCacheContext>,
) -> Result<CompiledCode, CompileError> {
    let cache_ctx = match cache_ctx {
        Some(ctx) => ctx,
        None => return compile_uncached(context, isa),
    };

    let mut cache_store = CraneliftCacheStore(cache_ctx.cache_store.clone());
    let (_compiled_code, from_cache) = context
        .compile_with_cache(isa, &mut cache_store, &mut Default::default())
        .map_err(|error| CompileError::Codegen(pretty_error(&error.func, error.inner)))?;

    if from_cache {
        cache_ctx.num_hits += 1;
    } else {
        cache_ctx.num_cached += 1;
    }

    Ok(context.take_compiled_code().unwrap())
}

fn compile_uncached<'a>(
    context: &'a mut Context,
    isa: &dyn TargetIsa,
) -> Result<CompiledCode, CompileError> {
    context
        .compile(isa, &mut Default::default())
        .map_err(|error| CompileError::Codegen(pretty_error(&error.func, error.inner)))?;
    Ok(context.take_compiled_code().unwrap())
}

impl Compiler {
    /// This function will allocate a stack slot suitable for storing both the
    /// arguments and return values of the function, and then the arguments will
    /// all be stored in this block.
    ///
    /// `block0` must be the entry block of the function and `ty` must be the
    /// Wasm function type of the trampoline.
    ///
    /// The stack slot pointer is returned in addition to the size, in units of
    /// `ValRaw`, of the stack slot.
    fn allocate_stack_array_and_spill_args<O>(
        &self,
        alias_regions: &mut AliasRegions<O>,
        ty: &WasmFuncType,
        builder: &mut FunctionBuilder,
        args: &[ir::Value],
    ) -> (Value, u32)
    where
        O: GetPtrSize,
    {
        let isa = &*self.isa;
        let pointer_type = isa.pointer_type();

        // Compute the size of the values vector.
        let value_size = mem::size_of::<u128>();
        let values_vec_len = cmp::max(ty.params().len(), ty.results().len());
        let values_vec_byte_size = u32::try_from(value_size * values_vec_len).unwrap();
        let values_vec_len = u32::try_from(values_vec_len).unwrap();

        // `ValRaw` is 8-byte aligned: its `v128` field is a byte array.
        let slot = builder.func.create_sized_stack_slot(ir::StackSlotData::new(
            ir::StackSlotKind::ExplicitSlot,
            values_vec_byte_size,
            3,
        ));
        let values_vec_ptr = builder.ins().stack_addr(pointer_type, slot, 0);

        {
            let values_vec_len = builder
                .ins()
                .iconst(ir::types::I32, i64::from(values_vec_len));
            self.store_values_to_array(
                alias_regions,
                builder,
                ty.params(),
                args,
                values_vec_ptr,
                values_vec_len,
            );
        }

        (values_vec_ptr, values_vec_len)
    }

    /// Store values to an array in the array calling convention.
    ///
    /// Used either to store arguments to the array when calling a function
    /// using the array calling convention, or used to store results to the
    /// array when implementing a function that exposes the array calling
    /// convention.
    fn store_values_to_array<O>(
        &self,
        alias_regions: &mut AliasRegions<O>,
        builder: &mut FunctionBuilder,
        types: &[WasmValType],
        values: &[Value],
        values_vec_ptr: Value,
        values_vec_capacity: Value,
    ) where
        O: GetPtrSize,
    {
        debug_assert_eq!(types.len(), values.len());
        self.debug_assert_enough_capacity_for_length(builder, types.len(), values_vec_capacity);
        if values.is_empty() {
            return;
        }

        // Note that loads and stores are unconditionally done in the
        // little-endian format rather than the host's native-endianness,
        // despite this load/store being unrelated to execution in Wasm itself.
        // For more details on this see the `ValRaw` type in
        // `wasmtime::runtime::vm`.
        let region = alias_regions.host_val_raw_region(builder.func);
        let flags = ir::MemFlagsData::new()
            .with_notrap()
            .with_endianness(ir::Endianness::Little)
            .with_alias_region(Some(region));

        let value_size = mem::size_of::<u128>();
        for (i, val) in values.iter().copied().enumerate() {
            crate::unbarriered_store_type_at_offset(
                &mut builder.cursor(),
                flags,
                values_vec_ptr,
                i32::try_from(i * value_size).unwrap(),
                val,
            );
        }
    }

    /// Used for loading the values of an array-call host function's value
    /// array.
    ///
    /// This can be used to load arguments out of the array if the trampoline we
    /// are building exposes the array calling convention, or it can be used to
    /// load results out of the array if the trampoline we are building calls a
    /// function that uses the array calling convention.
    fn load_values_from_array<O>(
        &self,
        alias_regions: &mut AliasRegions<O>,
        types: &[WasmValType],
        builder: &mut FunctionBuilder,
        values_vec_ptr: Value,
        values_vec_capacity: Value,
    ) -> Vec<ir::Value>
    where
        O: GetPtrSize,
    {
        let isa = &*self.isa;
        let value_size = mem::size_of::<u128>();

        self.debug_assert_enough_capacity_for_length(builder, types.len(), values_vec_capacity);
        if types.is_empty() {
            return Vec::new();
        }

        // Note that this is little-endian like `store_values_to_array` above,
        // see notes there for more information.
        let region = alias_regions.host_val_raw_region(builder.func);
        let flags = MemFlagsData::new()
            .with_notrap()
            .with_endianness(ir::Endianness::Little)
            .with_alias_region(Some(region));

        let mut results = Vec::new();
        for (i, ty) in types.iter().enumerate() {
            results.push(crate::unbarriered_load_type_at_offset(
                isa,
                &mut builder.cursor(),
                *ty,
                flags,
                values_vec_ptr,
                i32::try_from(i * value_size).unwrap(),
            ));
        }
        results
    }

    fn function_compiler(&self) -> FunctionCompiler<'_> {
        let saved_context = self.contexts.lock().unwrap().pop();
        FunctionCompiler {
            compiler: self,
            cx: saved_context
                .map(|mut ctx| {
                    ctx.codegen_context.clear();
                    ctx
                })
                .unwrap_or_else(|| {
                    Box::new(CompilerContext {
                        incremental_cache_ctx: self.cache_store.as_ref().map(|cache_store| {
                            IncrementalCacheContext {
                                cache_store: cache_store.clone(),
                                num_hits: 0,
                                num_cached: 0,
                            }
                        }),
                        ..Default::default()
                    })
                }),
        }
    }

    /// Invokes the `raise` libcall in `vmctx` if the `succeeded` value
    /// indicates if a trap happened.
    ///
    /// This helper is used when the host returns back to WebAssembly. The host
    /// returns a `bool` indicating whether the call succeeded. If the call
    /// failed then Cranelift needs to unwind back to the original invocation
    /// point. The unwind right now is then implemented in Wasmtime with an
    /// exceptional resume, one day this might be implemented differently with
    /// an unwind inside of Cranelift.
    ///
    /// Additionally in the future for pulley this will emit a special trap
    /// opcode for Pulley itself to cease interpretation and exit the
    /// interpreter.
    pub fn raise_if_host_trapped<O>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
        succeeded: ir::Value,
    ) where
        O: GetPtrSize,
    {
        let trapped_block = builder.create_block();
        let continuation_block = builder.create_block();
        builder.set_cold_block(trapped_block);
        builder
            .ins()
            .brif(succeeded, continuation_block, &[], trapped_block, &[]);

        builder.seal_block(trapped_block);
        builder.seal_block(continuation_block);

        builder.switch_to_block(trapped_block);
        let sigs = BuiltinFunctionSignatures::new(self);

        // During replay, raising an error is a debug event (a trap, an
        // exception, or a host call's error), at which the activation stops by
        // yielding to the replay loop before the error unwinds anything, as at a
        // breakpoint.
        if self.tunables.rr == Some(RrConfig::Replaying) && self.tunables.debug_guest {
            let event = BuiltinFunctionIndex::rr_raise_event();
            self.call_builtin(
                builder,
                alias_regions,
                vmctx,
                &[vmctx],
                event,
                sigs.host_signature(event),
            );
            self.replay_yield_if_stopped(builder, alias_regions, vmctx);
        }

        let sig = sigs.host_signature(BuiltinFunctionIndex::raise());
        self.call_builtin(
            builder,
            alias_regions,
            vmctx,
            &[vmctx],
            BuiltinFunctionIndex::raise(),
            sig,
        );
        builder.ins().trap(TRAP_INTERNAL_ASSERT);

        builder.switch_to_block(continuation_block);
    }

    /// While the store records, calls the `rr_enter` builtin to record a call
    /// to `func` (a `*const VMFuncRef`) with the arguments at `values`.
    ///
    /// Returns the call's ID as an `i32`, which is `-1` if the call is not
    /// recorded, and whether recording succeeded. A failed recording leaves
    /// its error pending, for the caller to raise like a trap.
    pub(crate) fn rr_enter<O>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
        vm_store_context: ir::Value,
        func: ir::Value,
        values: ir::Value,
        kind: RrCallKind,
    ) -> (ir::Value, ir::Value)
    where
        O: GetPtrSize,
    {
        let recording = alias_regions
            .vm_store_context()
            .recording()
            .load(&mut builder.cursor(), vm_store_context);
        let record_block = builder.create_block();
        builder.set_cold_block(record_block);
        let done = builder.create_block();
        let call = builder.append_block_param(done, ir::types::I32);
        let recorded = builder.append_block_param(done, ir::types::I8);
        let not_recorded = builder.ins().iconst(ir::types::I32, -1);
        let ok = builder.ins().iconst(ir::types::I8, 1);
        builder.ins().brif(
            recording,
            record_block,
            &[],
            done,
            &[not_recorded.into(), ok.into()],
        );
        builder.seal_block(record_block);

        builder.switch_to_block(record_block);
        let kind = builder.ins().iconst(ir::types::I8, i64::from(kind as u8));
        let sigs = BuiltinFunctionSignatures::new(self);
        let builtin = BuiltinFunctionIndex::rr_enter();
        let inst = self.call_builtin(
            builder,
            alias_regions,
            vmctx,
            &[vmctx, func, values, kind],
            builtin,
            sigs.host_signature(builtin),
        );
        let result = builder.func.dfg.inst_results(inst)[0];
        let record_call = builder.ins().ireduce(ir::types::I32, result);
        let record_ok = builder.ins().icmp_imm_s(IntCC::NotEqual, result, -1);
        builder
            .ins()
            .jump(done, &[record_call.into(), record_ok.into()]);
        builder.seal_block(done);

        builder.switch_to_block(done);
        (call, recorded)
    }

    /// Calls the `rr_leave` builtin for `call` from [`Compiler::rr_enter`],
    /// if it is recorded. The results are at `values` if `succeeded`;
    /// otherwise the error that is about to be raised is pending.
    ///
    /// Returns whether recording succeeded; a failed call is never reported
    /// as a failed recording, so that it raises its own error.
    pub(crate) fn rr_leave<O>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
        call: ir::Value,
        values: ir::Value,
        kind: RrCallKind,
        succeeded: ir::Value,
    ) -> ir::Value
    where
        O: GetPtrSize,
    {
        let record_block = builder.create_block();
        builder.set_cold_block(record_block);
        let done = builder.create_block();
        let recorded = builder.append_block_param(done, ir::types::I8);
        let is_recorded = builder.ins().icmp_imm_s(IntCC::NotEqual, call, -1);
        let ok = builder.ins().iconst(ir::types::I8, 1);
        builder
            .ins()
            .brif(is_recorded, record_block, &[], done, &[ok.into()]);
        builder.seal_block(record_block);

        builder.switch_to_block(record_block);
        let kind = builder.ins().iconst(ir::types::I8, i64::from(kind as u8));
        let sigs = BuiltinFunctionSignatures::new(self);
        let builtin = BuiltinFunctionIndex::rr_leave();
        let inst = self.call_builtin(
            builder,
            alias_regions,
            vmctx,
            &[vmctx, call, values, kind, succeeded],
            builtin,
            sigs.host_signature(builtin),
        );
        let result = builder.func.dfg.inst_results(inst)[0];
        builder.ins().jump(done, &[result.into()]);
        builder.seal_block(done);

        builder.switch_to_block(done);
        recorded
    }

    /// Helper to load the core `builtin` from `vmctx` and invoke it with
    /// `args`.
    fn call_builtin<O>(
        &self,
        builder: &mut FunctionBuilder<'_>,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
        args: &[ir::Value],
        builtin: BuiltinFunctionIndex,
        sig: ir::Signature,
    ) -> ir::Inst
    where
        O: GetPtrSize,
    {
        // Builtins are stored in an array in all `VMContext`s. First load the
        // base pointer of the array...
        let array_addr = alias_regions
            .vmctx()
            .builtin_functions()
            .load(&mut builder.cursor(), vmctx);
        // ... and then load the entry in the array that corresponds to this
        // builtin.
        let func_addr = alias_regions
            .vmctx()
            .builtin_functions_array(builtin)
            .load(&mut builder.cursor(), array_addr);

        let sig = builder.func.import_signature(sig);
        self.call_indirect_host(builder, builtin, sig, func_addr, args)
    }

    pub fn isa(&self) -> &(dyn TargetIsa + 'static) {
        &*self.isa
    }

    pub fn tunables(&self) -> &Tunables {
        &self.tunables
    }

    fn debug_assert_enough_capacity_for_length(
        &self,
        builder: &mut FunctionBuilder,
        length: usize,
        capacity: ir::Value,
    ) {
        if !self.emit_debug_checks {
            return;
        }
        let enough_capacity = builder.ins().icmp_imm_s(
            ir::condcodes::IntCC::UnsignedGreaterThanOrEqual,
            capacity,
            ir::immediates::Imm64::new(length.try_into().unwrap()),
        );
        builder.ins().trapz(enough_capacity, TRAP_INTERNAL_ASSERT);
    }

    fn debug_assert_vmctx_kind<O>(
        &self,
        builder: &mut FunctionBuilder,
        alias_regions: &mut AliasRegions<O>,
        vmctx: ir::Value,
        expected_vmctx_magic: u32,
    ) where
        O: GetPtrSize,
    {
        if !self.emit_debug_checks {
            return;
        }
        // NB: a `VMComponentContext`'s `magic` field is deliberately read
        // through the `VMContext` accessor: both types keep `magic` at offset
        // zero, and this check is the one place that reads a vmctx's magic
        // without knowing which of the two it has.
        let magic = alias_regions
            .vmctx()
            .magic()
            .load(&mut builder.cursor(), vmctx);
        let is_expected_vmctx = builder.ins().icmp_imm_s(
            ir::condcodes::IntCC::Equal,
            magic,
            i64::from(expected_vmctx_magic),
        );
        builder.ins().trapz(is_expected_vmctx, TRAP_INTERNAL_ASSERT);
    }

    /// Compiles an array-to-Wasm trampoline: the `array_call` of Wasm
    /// functions.
    ///
    /// With `record`, the offset in the callee's vmctx of the callee's
    /// `VMFuncRef`, the trampoline records the call while the store records.
    fn array_to_wasm_trampoline(
        &self,
        trampoline_key: FuncKey,
        callee_key: FuncKey,
        callee_sig: &WasmFuncType,
        symbol: &str,
        expected_vmctx_magic: u32,
        record: Option<u32>,
        mut load_vm_store_context: impl FnMut(
            &mut AliasRegions<u8>,
            ir::Type,
            &mut FuncCursor<'_>,
            ir::Value,
        ) -> ir::Value,
    ) -> Result<CompiledFunctionBody, CompileError> {
        log::trace!("compiling array-to-wasm trampoline: {trampoline_key:?} = {symbol:?}");

        let isa = &*self.isa;
        let pointer_type = isa.pointer_type();
        let mut alias_regions = AliasRegions::new(isa.pointer_bytes());
        let wasm_call_sig = wasm_call_signature(isa, callee_sig, &self.tunables);
        let array_call_sig = array_call_signature(isa);

        let mut compiler = self.function_compiler();
        let func = ir::Function::with_name_signature(key_to_name(trampoline_key), array_call_sig);
        let (mut builder, block0) = compiler.builder(func);

        let (vmctx, caller_vmctx, values_vec_ptr, values_vec_len) = {
            let params = builder.func.dfg.block_params(block0);
            (params[0], params[1], params[2], params[3])
        };

        // Validate `values_vec_len` as a defense-in-depth measure to ensure
        // it's large enough. This should always be verified dynamically by the
        // runtime, but should this be mistaken we want to halt ASAP as opposed
        // to reading or writing beyond host-side buffers.
        let required_capacity = cmp::max(callee_sig.params().len(), callee_sig.results().len());
        let required_capacity = u32::try_from(required_capacity).unwrap();
        let enough_capacity = builder.ins().icmp_imm_u(
            ir::condcodes::IntCC::UnsignedGreaterThanOrEqual,
            values_vec_len,
            i64::from(required_capacity),
        );
        builder.ins().trapz(enough_capacity, TRAP_INTERNAL_ASSERT);

        // Record the call before entering Wasm. A failed recording returns
        // its error, which the `rr_enter` builtin left pending.
        let rr_call = record.map(|func_ref_offset| {
            let vm_store_ctx = load_vm_store_context(
                &mut alias_regions,
                pointer_type,
                &mut builder.cursor(),
                vmctx,
            );
            let func = builder.ins().iadd_imm_s(vmctx, i64::from(func_ref_offset));
            let (call, recorded) = self.rr_enter(
                &mut builder,
                &mut alias_regions,
                vmctx,
                vm_store_ctx,
                func,
                values_vec_ptr,
                RrCallKind::HostToWasm,
            );
            let failed_block = builder.create_block();
            builder.set_cold_block(failed_block);
            let recorded_block = builder.create_block();
            builder
                .ins()
                .brif(recorded, recorded_block, &[], failed_block, &[]);
            builder.seal_block(failed_block);
            builder.seal_block(recorded_block);
            builder.switch_to_block(failed_block);
            let false_return = builder.ins().iconst(ir::types::I8, 0);
            builder.ins().return_(&[false_return]);
            builder.switch_to_block(recorded_block);
            call
        });

        let try_call_block = builder.create_block();
        builder.ins().jump(try_call_block, []);
        builder.switch_to_block(try_call_block);

        // Load the actual arguments out of the array.
        let mut args = self.load_values_from_array(
            &mut alias_regions,
            callee_sig.params(),
            &mut builder,
            values_vec_ptr,
            values_vec_len,
        );
        args.insert(0, caller_vmctx);
        args.insert(0, vmctx);

        // Just before we enter Wasm, save our context information.
        //
        // Assert that we were really given a core Wasm vmctx, since that's
        // what we are assuming with our offsets below.
        self.debug_assert_vmctx_kind(
            &mut builder,
            &mut alias_regions,
            vmctx,
            expected_vmctx_magic,
        );
        let vm_store_ctx = load_vm_store_context(
            &mut alias_regions,
            pointer_type,
            &mut builder.cursor(),
            vmctx,
        );
        save_last_wasm_entry_context(
            &mut builder,
            pointer_type,
            &mut alias_regions,
            vm_store_ctx,
            try_call_block,
        );

        // Create the invocation of wasm, which is notably done with a
        // `try_call` with an exception handler that's used to handle traps.
        let normal_return = builder.create_block();
        let exceptional_return = builder.create_block();
        let normal_return_values = wasm_call_sig
            .returns
            .iter()
            .map(|ty| {
                builder
                    .func
                    .dfg
                    .append_block_param(normal_return, ty.value_type)
            })
            .collect::<Vec<_>>();

        // Then call the Wasm function with those arguments.
        let signature = builder.func.import_signature(wasm_call_sig.clone());
        let callee = {
            let (namespace, index) = callee_key.into_raw_parts();
            let name = ir::ExternalName::User(
                builder
                    .func
                    .declare_imported_user_function(ir::UserExternalName { namespace, index }),
            );
            builder.func.dfg.ext_funcs.push(ir::ExtFuncData {
                name,
                signature,
                colocated: true,
                patchable: false,
            })
        };

        let dfg = &mut builder.func.dfg;
        let exception_table = dfg.exception_tables.push(ir::ExceptionTableData::new(
            signature,
            ir::BlockCall::new(
                normal_return,
                (0..wasm_call_sig.returns.len())
                    .map(|i| ir::BlockArg::TryCallRet(i.try_into().unwrap())),
                &mut dfg.value_lists,
            ),
            [ir::ExceptionTableItem::Default(ir::BlockCall::new(
                exceptional_return,
                None,
                &mut dfg.value_lists,
            ))],
        ));
        builder.ins().try_call(callee, &args, exception_table);

        builder.seal_block(try_call_block);
        builder.seal_block(normal_return);
        builder.seal_block(exceptional_return);

        // On the normal return path store all the results in the array we were
        // provided and return "true" for "returned successfully".
        builder.switch_to_block(normal_return);
        self.store_values_to_array(
            &mut alias_regions,
            &mut builder,
            callee_sig.results(),
            &normal_return_values,
            values_vec_ptr,
            values_vec_len,
        );
        let mut succeeded = builder.ins().iconst(ir::types::I8, 1);
        if let Some(rr_call) = rr_call {
            succeeded = self.rr_leave(
                &mut builder,
                &mut alias_regions,
                vmctx,
                rr_call,
                values_vec_ptr,
                RrCallKind::HostToWasm,
                succeeded,
            );
        }
        builder.ins().return_(&[succeeded]);

        // On the exceptional return path just return "false" for "did not
        // succeed". Note that register restoration is part of the `try_call`
        // and handler implementation.
        builder.switch_to_block(exceptional_return);
        if cfg!(feature = "component-model") && self.tunables().concurrency_support {
            // NB: A trap unwinds over any fused adapter frames without running
            // their `exit-sync-call`s. That can leave
            // `VMStoreContext::current_thread` pointing at an old, invalid
            // `VMDeferredThread` inside an old, since-unwound stack
            // frame. Therefore, we must reset `current_thread` to avoid
            // potential use-after-free bugs.
            let forced = builder.ins().iconst(
                pointer_type,
                i64::try_from(wasmtime_environ::VM_LAZY_THREAD_FORCED).unwrap(),
            );
            alias_regions.vm_store_context().current_thread().store(
                &mut builder.cursor(),
                vm_store_ctx,
                forced,
            );

            // Likewise, those frames held the only record of where their
            // lazy lends started. Those lends never touched a `lend_count`, so
            // discarding them all is exactly what unwinding the frames' exits
            // would have done.
            let zero = builder.ins().iconst(pointer_type, 0);
            alias_regions.vm_store_context().lazy_lenders_len().store(
                &mut builder.cursor(),
                vm_store_ctx,
                zero,
            );
        }
        let false_return = builder.ins().iconst(ir::types::I8, 0);
        if let Some(rr_call) = rr_call {
            // Record the trap or error that is unwinding.
            self.rr_leave(
                &mut builder,
                &mut alias_regions,
                vmctx,
                rr_call,
                values_vec_ptr,
                RrCallKind::HostToWasm,
                false_return,
            );
        }
        builder.ins().return_(&[false_return]);

        builder.finalize(self.isa().frontend_config());
        crate::alias_region::debug_assert_all_mem_insts_have_alias_regions(
            &compiler.cx.codegen_context.func,
        );

        Ok(CompiledFunctionBody {
            code: box_dyn_any_compiler_context(Some(compiler.cx)),
            needs_gc_heap: false,
        })
    }
}

struct FunctionCompiler<'a> {
    compiler: &'a Compiler,
    cx: Box<CompilerContext>,
}

/// The file stem used for a CLIF dump of `symbol`.
///
/// Symbols are derived from the Wasm name section and from generated
/// trampoline names, so they are untrusted input. Replace characters that
/// would create a path or that are not valid in a file name on every
/// supported host so that each dump stays a single entry in the
/// `--emit-clif` directory.
fn clif_file_stem(symbol: &str) -> String {
    symbol
        .chars()
        .map(|c| match c {
            ':' | '/' | '\\' | '<' | '>' | '"' | '|' | '?' | '*' => '-',
            c => c,
        })
        .collect()
}

impl FunctionCompiler<'_> {
    fn builder(&mut self, func: ir::Function) -> (FunctionBuilder<'_>, ir::Block) {
        self.cx.codegen_context.func = func;
        let mut builder = FunctionBuilder::new(
            &mut self.cx.codegen_context.func,
            self.cx.func_translator.context(),
        );
        builder.make_stack_map_alias_region(Box::new(AliasRegions::<u8>::stack_map_region));

        let block0 = builder.create_block();
        builder.append_block_params_for_function_params(block0);
        builder.switch_to_block(block0);
        builder.ensure_inserted_block();
        builder.seal_block(block0);
        (builder, block0)
    }

    /// Writes the CLIF dump for `symbol` into `dir`.
    fn write_clif_file(
        dir: &path::Path,
        symbol: &str,
        func: &ir::Function,
    ) -> Result<(), CompileError> {
        use std::io::Write;

        let mut path = dir.join(clif_file_stem(symbol));
        path.set_extension("clif");

        let result = (|| -> std::io::Result<()> {
            let mut output = std::fs::File::create(&path)?;
            write!(
                output,
                ";; Intermediate Representation of function <{symbol}>:\n",
            )?;
            write!(output, "{}", func.display())?;
            Ok(())
        })();
        result.map_err(|error| {
            CompileError::Codegen(format!(
                "failed to write CLIF file `{}`: {error}",
                path.display()
            ))
        })
    }

    fn finish(self, symbol: &str) -> Result<CompiledFunction, CompileError> {
        self.finish_with_info(None, symbol)
    }

    fn finish_with_info(
        mut self,
        body_and_tunables: Option<(&FunctionBody<'_>, &Tunables)>,
        symbol: &str,
    ) -> Result<CompiledFunction, CompileError> {
        let context = &mut self.cx.codegen_context;
        let isa = &*self.compiler.isa;

        // Run compilation, but don't propagate the error just yet. This'll
        // mutate `context` and the IR contained within (optionally) but it may
        // fail if the backend has a bug in it. Use `context` after this
        // finishes to optionally emit CLIF and then after that's done actually
        // propagate the error if one happened.
        let compilation_result =
            compile_maybe_cached(context, isa, self.cx.incremental_cache_ctx.as_mut());

        // Emit the CLIF dump before propagating a codegen error so that it is
        // available for debugging, but report a failed dump only after the
        // codegen error has been reported.
        let clif_result = match &self.compiler.clif_dir {
            Some(dir) => Self::write_clif_file(dir, symbol, &context.func),
            None => Ok(()),
        };

        let compiled_code = compilation_result?;
        clif_result?;

        // Give wasm functions, user defined code, a "preferred" alignment
        // instead of the minimum alignment as this can help perf in niche
        // situations.
        let preferred_alignment = if body_and_tunables.is_some() {
            self.compiler.isa.function_alignment().preferred
        } else {
            1
        };

        let alignment = compiled_code.buffer.min_alignment.max(preferred_alignment);
        let mut compiled_function = CompiledFunction::new(
            compiled_code.buffer.clone(),
            context.func.params.user_named_funcs().clone(),
            alignment,
        );
        compiled_function.constants = compiled_code.constants.clone();

        if let Some((body, tunables)) = body_and_tunables {
            let data = body.get_binary_reader();
            let offset = data.original_position();
            let len = data.bytes_remaining();
            compiled_function.set_address_map(
                offset.try_into().unwrap(),
                len.try_into().unwrap(),
                tunables.generate_address_map,
            );
        }

        if isa.flags().unwind_info() {
            let unwind = compiled_code
                .create_unwind_info(isa)
                .map_err(|error| CompileError::Codegen(pretty_error(&context.func, error)))?;

            if let Some(unwind_info) = unwind {
                compiled_function.set_unwind_info(unwind_info);
            }
        }

        if let Some(builder) = self.cx.debug_slot_descriptor.take() {
            compiled_function.debug_slot_descriptor = Some(builder);
        }

        if body_and_tunables
            .map(|(_, t)| t.debug_native)
            .unwrap_or(false)
        {
            compiled_function.set_value_labels_ranges(compiled_code.value_labels_ranges.clone());

            // DWARF debugging needs the CFA-based unwind information even on Windows.
            if !matches!(
                compiled_function.metadata().unwind_info,
                Some(UnwindInfo::SystemV(_))
            ) {
                let cfa_unwind = compiled_code
                    .create_unwind_info_of_kind(isa, UnwindInfoKind::SystemV)
                    .map_err(|error| CompileError::Codegen(pretty_error(&context.func, error)))?;

                if let Some(UnwindInfo::SystemV(cfa_unwind_info)) = cfa_unwind {
                    compiled_function.set_cfa_unwind_info(cfa_unwind_info);
                }
            }
        }

        let mut contexts = self.compiler.contexts.lock().unwrap();
        if contexts.len() < self.compiler.max_pooled_contexts {
            contexts.push(self.cx);
        }

        Ok(compiled_function)
    }
}

/// Convert from Cranelift's representation of a stack map to Wasmtime's
/// compiler-agnostic representation.
///
/// Here `section` is the wasmtime data section being created and `range` is the
/// range of the function being added. The `clif_stack_maps` entry is the raw
/// listing of stack maps from Cranelift.
fn clif_to_env_stack_maps(
    section: &mut StackMapSection,
    range: Range<u64>,
    clif_stack_maps: &[(CodeOffset, u32, ir::UserStackMap)],
) {
    for (offset, frame_size, stack_map) in clif_stack_maps {
        let mut frame_offsets = Vec::new();
        for (ty, frame_offset) in stack_map.entries() {
            assert_eq!(ty, ir::types::I32);
            frame_offsets.push(frame_offset);
        }
        let code_offset = range.start + u64::from(*offset);
        assert!(code_offset < range.end);
        section.push(code_offset, *frame_size, frame_offsets.into_iter());
    }
}

/// Convert from Cranelift's representation of exception handler
/// metadata to Wasmtime's compiler-agnostic representation.
///
/// Here `builder` is the wasmtime-unwinder exception section being
/// created and `range` is the range of the function being added. The
/// `call_sites` iterator is the raw iterator over callsite metadata
/// (including exception handlers) from Cranelift.
fn clif_to_env_exception_tables<'a>(
    builder: &mut ExceptionTableBuilder,
    range: Range<u64>,
    call_sites: impl Iterator<Item = MachCallSiteItem<'a>>,
) -> Result<()> {
    builder.add_func(CodeOffset::try_from(range.start).unwrap(), call_sites)
}

/// Convert from Cranelift's representation of frame state slots and
/// debug tags to Wasmtime's serialized metadata.
fn clif_to_env_frame_tables<'a>(
    builder: &mut FrameTableBuilder,
    range: Range<u64>,
    tag_sites: impl Iterator<Item = MachBufferDebugTagList<'a>>,
    frame_layout: &MachBufferFrameLayout,
    frame_descriptors: &HashMap<FuncKey, Vec<u8>>,
) -> Result<()> {
    let mut frame_descriptor_indices = HashMap::new();
    for tag_site in tag_sites {
        // Split into frames; each has three debug tags.
        let mut frames = vec![];
        for frame_tags in tag_site.tags.chunks_exact(3) {
            let &[
                ir::DebugTag::StackSlot(slot),
                ir::DebugTag::User(wasm_pc_raw),
                ir::DebugTag::User(stack_shape),
            ] = frame_tags
            else {
                panic!("Invalid tags");
            };

            let func_key = frame_layout.stackslots[slot]
                .key
                .expect("Key must be present on stackslot used as state slot")
                .bits();
            let func_key = FuncKey::from_raw_u64(func_key);
            let frame_descriptor = *frame_descriptor_indices.entry(slot).or_insert_with(|| {
                let slot_to_fp_offset =
                    frame_layout.frame_to_fp_offset - frame_layout.stackslots[slot].offset;
                let descriptor = frame_descriptors
                    .get(&func_key)
                    .expect("frame descriptor not present for FuncKey");
                builder.add_frame_descriptor(slot_to_fp_offset, &descriptor)
            });

            frames.push((
                ModulePC::new(wasm_pc_raw),
                frame_descriptor,
                FrameStackShape::from_raw(stack_shape),
            ));
        }

        let native_pc_in_code_section = u32::try_from(range.start)
            .unwrap()
            .checked_add(tag_site.offset)
            .unwrap();
        let pos = match tag_site.pos {
            MachDebugTagPos::PostCall => FrameInstPos::Post,
            MachDebugTagPos::Pre => FrameInstPos::Pre,
        };
        builder.add_program_point(native_pc_in_code_section, pos, &frames);
    }

    Ok(())
}

/// Convert from Cranelift's representation of breakpoint patches to
/// Wasmtime's serialized metadata.
fn clif_to_env_breakpoints(
    range: Range<u64>,
    breakpoint_patches: impl Iterator<Item = (StaticModuleIndex, ModulePC, Range<u32>)>,
    patch_table: &mut Vec<(StaticModuleIndex, ModulePC, Range<u32>)>,
) -> Result<()> {
    patch_table.extend(breakpoint_patches.map(|(module, wasm_pc, offset_range)| {
        let start = offset_range.start + u32::try_from(range.start).unwrap();
        let end = offset_range.end + u32::try_from(range.start).unwrap();
        (module, wasm_pc, start..end)
    }));
    Ok(())
}

fn save_last_wasm_entry_context<O>(
    builder: &mut FunctionBuilder,
    pointer_type: ir::Type,
    alias_regions: &mut AliasRegions<O>,
    vm_store_context: ir::Value,
    block: ir::Block,
) where
    O: GetPtrSize,
{
    // Save the current fp/sp of the entry trampoline into the `VMStoreContext`.
    let fp = builder.ins().get_frame_pointer(pointer_type);
    alias_regions.vm_store_context().last_wasm_entry_fp().store(
        &mut builder.cursor(),
        vm_store_context,
        fp,
    );
    let sp = builder.ins().get_stack_pointer(pointer_type);
    alias_regions.vm_store_context().last_wasm_entry_sp().store(
        &mut builder.cursor(),
        vm_store_context,
        sp,
    );

    // Also save the address of this function's exception handler. This is used
    // as a resumption point for traps, for example.
    let trap_handler = builder
        .ins()
        .get_exception_handler_address(pointer_type, block, 0);
    alias_regions
        .vm_store_context()
        .last_wasm_entry_trap_handler()
        .store(&mut builder.cursor(), vm_store_context, trap_handler);
}

fn save_last_wasm_exit_fp_and_pc<O>(
    builder: &mut FunctionBuilder,
    pointer_type: ir::Type,
    alias_regions: &mut AliasRegions<O>,
    limits: Value,
) where
    O: GetPtrSize,
{
    // Save the trampoline FP to the limits. Exception unwind needs
    // this so that it can know the SP (bottom of frame) for the very
    // last Wasm frame.
    let trampoline_fp = builder.ins().get_frame_pointer(pointer_type);
    alias_regions
        .vm_store_context()
        .last_wasm_exit_trampoline_fp()
        .store(&mut builder.cursor(), limits, trampoline_fp);

    // Finally save the Wasm return address to the limits.
    let wasm_pc = builder.ins().get_return_address(pointer_type);
    alias_regions.vm_store_context().last_wasm_exit_pc().store(
        &mut builder.cursor(),
        limits,
        wasm_pc,
    );
}

fn key_to_name(key: FuncKey) -> ir::UserFuncName {
    let (namespace, index) = key.into_raw_parts();
    ir::UserFuncName::User(ir::UserExternalName { namespace, index })
}

#[cfg(test)]
mod tests {
    use super::clif_file_stem;

    #[test]
    fn clif_file_stem_sanitizes_path_separators() {
        assert_eq!(
            clif_file_stem("wasm[0]::function[0]::a/b"),
            "wasm[0]--function[0]--a-b"
        );
        assert_eq!(clif_file_stem(r"a\b:c"), "a-b-c");
        assert_eq!(clif_file_stem("../../etc/passwd"), "..-..-etc-passwd");
    }
}
