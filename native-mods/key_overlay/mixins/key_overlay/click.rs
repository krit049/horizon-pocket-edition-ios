// A click on the settings page changes that choice and keeps it.
fn key_overlay_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::key_overlay as m;
    if mod_id != m::ID {
        return;
    }
    if let Some((key, value)) = m::click(button, |key| game.native_setting(m::ID, key)) {
        game.native_set_setting(m::ID, key, &value);
    }
}
