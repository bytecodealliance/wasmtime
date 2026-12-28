//! Test command for testing the safepoint spiller.
//!
//! The `safepoints` test command spills and reloads each function's
//! `needs_stack_map` values around safepoints, checks the result with the
//! safepoint checker, and compares the resulting CLIF against the precise
//! expected output in the comments after the function.

use crate::subtest::{Context, SubTest, check_precise_output};
use anyhow::{Context as _, Result};
use cranelift_codegen::ir;
use cranelift_codegen::isa::{self, OwnedTargetIsa, TargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_reader::TestCommand;
use std::borrow::Cow;

struct TestSafepoints;

pub fn subtest(parsed: &TestCommand) -> Result<Box<dyn SubTest>> {
    assert_eq!(parsed.command, "safepoints");
    if !parsed.options.is_empty() {
        anyhow::bail!("No options allowed on {parsed}");
    }
    Ok(Box::new(TestSafepoints))
}

impl SubTest for TestSafepoints {
    fn name(&self) -> &'static str {
        "safepoints"
    }

    fn is_mutating(&self) -> bool {
        true
    }

    fn needs_isa(&self) -> bool {
        true
    }

    fn run(&self, func: Cow<ir::Function>, context: &Context) -> Result<()> {
        let isa = with_safepoint_checker(context.isa.expect("safepoints needs an ISA"))?;
        let isa = &*isa;
        let mut comp_ctx = cranelift_codegen::Context::for_function(func.into_owned());

        comp_ctx
            .verify(isa)
            .map_err(|e| crate::pretty_anyhow_error(&comp_ctx.func, e.into()))
            .context("input CLIF failed verification")?;
        comp_ctx
            .insert_safepoint_spills(isa)
            .map_err(|e| crate::pretty_anyhow_error(&comp_ctx.func, e))
            .context("error while inserting safepoint spills")?;

        let clif = format!("{:?}", comp_ctx.func);
        let actual: Vec<_> = clif.lines().collect();
        check_precise_output(&actual, context)
    }
}

/// Rebuild `isa` with the `safepoint_checker` setting enabled.
fn with_safepoint_checker(isa: &dyn TargetIsa) -> Result<OwnedTargetIsa> {
    let mut flags = settings::builder();
    for value in isa.flags().iter() {
        flags.set(value.name, &value.value_string())?;
    }
    flags.enable("safepoint_checker")?;
    let mut builder = isa::lookup(isa.triple().clone())?;
    for value in isa.isa_flags() {
        builder.set(value.name, &value.value_string())?;
    }
    Ok(builder.finish(settings::Flags::new(flags))?)
}
