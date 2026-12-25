// The mod's row in Options > Mods.
fn barrel_roll_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_barrel_roll::list(mods);
}
