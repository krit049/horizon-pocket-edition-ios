// The mod's settings page: pilot controls.
fn baritone_lite_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::baritone_lite as m;
    if mod_id == m::ID {
        m::menu(game, buttons);
    }
}
