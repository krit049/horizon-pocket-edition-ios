// A click on the switch.
fn anchor_optimizer_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::anchor_optimizer as m;
    if mod_id == m::ID && button == 0 {
        m::press(game);
    }
}
