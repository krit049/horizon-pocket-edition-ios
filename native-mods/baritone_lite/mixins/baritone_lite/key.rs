fn baritone_lite_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use crate::game::baritone_lite as plugin;
    if pressed
        && game.native_playing()
        && game.native_on(plugin::ID)
        && key == game.native_mod_key(plugin::ID, "menu", plugin::MENU_KEY)
    {
        plugin::open_menu(game);
    }
}
