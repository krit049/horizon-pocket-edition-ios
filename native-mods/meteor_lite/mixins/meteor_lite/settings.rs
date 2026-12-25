// The mod's settings page: tabs, controls and module switches.
fn meteor_lite_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::meteor_lite as m;
    if mod_id == m::ID {
        m::panel(game, buttons);
    }
}
