//! Checks that `finalize_definitions` returns an error instead of panicking when
//! the host refuses to grant execute permission to memory.
//!
//! `prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN)` cannot be undone, so both
//! memory providers are exercised by this single test.

#![cfg(target_os = "linux")]

use cranelift_codegen::Context;
use cranelift_codegen::ir::*;
use cranelift_codegen::isa::{CallConv, OwnedTargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::*;
use cranelift_module::*;

fn builder() -> Option<JITBuilder> {
    let mut flag_builder = settings::builder();
    flag_builder.set("use_colocated_libcalls", "false").unwrap();
    let is_pic = if cfg!(target_arch = "x86_64") {
        "true"
    } else {
        "false"
    };
    flag_builder.set("is_pic", is_pic).unwrap();
    let isa_builder = cranelift_native::builder().ok()?;
    let isa: OwnedTargetIsa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .ok()?;
    Some(JITBuilder::with_isa(isa, default_libcall_names()))
}

fn compile_and_finalize(builder: JITBuilder) -> ModuleResult<()> {
    let mut module = JITModule::new(builder);

    let sig = Signature {
        params: vec![],
        returns: vec![],
        call_conv: CallConv::SystemV,
    };
    let func_id = module.declare_function("abc", Linkage::Local, &sig)?;

    let mut ctx = Context::new();
    ctx.func = Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), sig);
    let mut func_ctx = FunctionBuilderContext::new();
    {
        let mut bcx = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
        let block = bcx.create_block();
        bcx.switch_to_block(block);
        bcx.ins().return_(&[]);
    }
    module.define_function(func_id, &mut ctx)?;

    module.finalize_definitions()
}

fn assert_denied(result: ModuleResult<()>, provider: &str) {
    let err = match result {
        Ok(()) => panic!("{provider} provider: expected finalize_definitions to fail"),
        Err(err) => err,
    };
    let msg = err.to_string();
    assert!(
        matches!(err, ModuleError::Backend(_)),
        "{provider} provider: unexpected error variant: {msg}"
    );
    assert!(
        msg.contains("unable to make memory readable+executable"),
        "{provider} provider: unexpected error: {msg}"
    );
}

#[test]
fn finalize_definitions_reports_denied_exec_memory() {
    let Some(system_builder) = builder() else {
        return;
    };
    let Some(mut arena_builder) = builder() else {
        return;
    };

    #[allow(trivial_numeric_casts, reason = "`c_ulong` width is platform specific")]
    let rc = unsafe {
        libc::prctl(
            libc::PR_SET_MDWE,
            libc::PR_MDWE_REFUSE_EXEC_GAIN as libc::c_ulong,
            0,
            0,
            0,
        )
    };
    if rc != 0 {
        let e = std::io::Error::last_os_error();
        match e.raw_os_error() {
            Some(libc::EINVAL) | Some(libc::ENOSYS) => {
                eprintln!("skipping: PR_SET_MDWE is unsupported by this kernel: {e}");
                return;
            }
            _ => panic!("prctl(PR_SET_MDWE) failed: {e}"),
        }
    }

    assert_denied(compile_and_finalize(system_builder), "system");

    let arena = ArenaMemoryProvider::new_with_size(1 << 20).unwrap();
    arena_builder.memory_provider(Box::new(arena));
    assert_denied(compile_and_finalize(arena_builder), "arena");
}
