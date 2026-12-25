// Dispatch the selected control for this player.
fn flow_moves_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::flow_moves as m;
    if mod_id == m::ID {
        m::click(game, button);
    }
}
