// Dispatch the selected pilot action.
fn baritone_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::baritone_lite as m;
    if mod_id == m::ID {
        m::click(game, button);
    }
}
