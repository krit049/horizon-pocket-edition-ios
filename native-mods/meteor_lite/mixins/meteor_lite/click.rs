// Dispatch the selected control in the current category.
fn meteor_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::meteor_lite as m;
    if mod_id == m::ID {
        m::panel_click(game, button);
    }
}
