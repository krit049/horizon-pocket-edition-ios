// The menu key (Right Shift by default) opens the ClickGUI while playing and closes it while
// it is open. A key the player left unbound falls back to the default.
fn meteor_lite_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use crate::game::meteor_lite as plugin;
    if !pressed || !game.native_on(plugin::ID) {
        return;
    }
    let bound = game.native_mod_key(plugin::ID, "menu", plugin::MENU_KEY);
    let bound = if bound.is_empty() || bound == "key.keyboard.unknown" {
        plugin::MENU_KEY
    } else {
        bound.as_str()
    };
    if key != bound {
        return;
    }
    if game.native_mod_screen() == Some(plugin::ID) {
        game.native_mod_screen_close(plugin::ID);
    } else if game.native_playing() {
        plugin::open_menu(game);
    }
}
