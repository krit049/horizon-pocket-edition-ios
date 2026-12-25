// The mod's row in Options > Mods.
fn baritone_lite_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::baritone_lite as b;
    mods.push(crate::game::native_hooks::NativeMod {
        id: b::ID.into(),
        title: format!("{} {}", b::NAME, b::VERSION),
        description: b::DESCRIPTION.into(),
        keys: vec![["menu".into(), format!("{} menu", b::NAME), b::MENU_KEY.into()]],
    });
}
