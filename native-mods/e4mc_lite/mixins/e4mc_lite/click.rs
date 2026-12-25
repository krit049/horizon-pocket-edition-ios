// A tap on the settings page: the two toggles.
fn e4mc_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::e4mc_lite as m;
    let _ = game;
    if mod_id != m::ID {
        return;
    }
    m::click(button);
}
