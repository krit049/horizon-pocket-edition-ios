// The mod's row in Options > Mods.
fn entity_culling_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::names::official_entity_culling::list(mods);
}
