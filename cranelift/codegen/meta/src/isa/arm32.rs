use crate::cdsl::isa::TargetIsa;
use crate::cdsl::settings::SettingGroupBuilder;

pub(crate) fn define() -> TargetIsa {
    let mut settings = SettingGroupBuilder::new("arm32");

    settings.add_bool(
        "has_idiv",
        "Has hardware integer divide (the `sdiv`/`udiv` instructions, present \
         on ARMv7-R/M, ARMv7VE and ARMv8); when disabled, division is an \
         inline shift-subtract loop.",
        "",
        false,
    );

    TargetIsa::new("arm32", settings.build())
}
