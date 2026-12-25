fn flow_moves_list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::flow_moves as m;
    mods.push(crate::game::native_hooks::NativeMod {
        id: m::ID.into(),
        title: "Flow Moves 0.2.0".into(),
        description: "Third-person camera and local pack poses. /moves menu".into(),
        keys: vec![["menu".into(), "Flow Moves menu".into(), m::MENU_KEY.into()]],
    });
}
