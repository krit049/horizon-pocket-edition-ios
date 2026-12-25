// The mod's row in Options > Mods.
fn explosive_enhancement_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_explosive_enhancement::list(mods);
}
