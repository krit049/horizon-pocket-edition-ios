// The mod's row in Options > Mods.
fn subtle_effects_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_subtle_effects::list(mods);
}
