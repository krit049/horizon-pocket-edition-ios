// The mod's row in Options > Mods.
fn a_good_place_list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.extend(crate::game::edition_mods::row("a_good_place"));
}
