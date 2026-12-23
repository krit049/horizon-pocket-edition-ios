// The mod's row in Options > Mods.
fn cinematic_interactions_list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.extend(crate::game::edition_mods::row("cinematic_interactions"));
}
