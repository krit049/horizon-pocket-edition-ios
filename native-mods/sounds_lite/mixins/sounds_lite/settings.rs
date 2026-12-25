// The mod's settings page in Options > Mods.
fn sounds_lite_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::sounds_lite as m;
    let _ = game;
    if mod_id != m::ID {
        return;
    }
    buttons.extend(m::labels());
}
