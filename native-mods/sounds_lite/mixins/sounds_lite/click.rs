// A tap on the settings page: toggles, cycles, the pack install and the test sound.
fn sounds_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::sounds_lite as m;
    if mod_id != m::ID {
        return;
    }
    m::click(game, button);
}
