// The mod's page (Options > Mods > A Good Place).
fn a_good_place_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == "a_good_place" {
        game.edition_mod_page(mod_id, buttons);
    }
}
