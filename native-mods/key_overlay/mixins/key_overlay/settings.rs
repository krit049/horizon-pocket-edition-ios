// The mod's settings page: corner, hide on the selected slot, background, colour.
fn key_overlay_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::key_overlay as m;
    if mod_id != m::ID {
        return;
    }
    let game = &*game;
    buttons.extend(m::labels(|key| game.native_setting(m::ID, key)));
}
