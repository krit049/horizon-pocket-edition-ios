// The mod's row in Options > Mods.
fn afk_cinematics_list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.extend(crate::game::edition_mods::row("afk_cinematics"));
}
