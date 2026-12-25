// A click on the switch.
fn crystal_optimizer_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::crystal_optimizer as m;
    if mod_id == m::ID && button == 0 {
        m::press(game);
    }
}
