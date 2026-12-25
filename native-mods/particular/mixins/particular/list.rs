// The mod's row in Options > Mods.
fn official_particular_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_particular::list(mods);
}
