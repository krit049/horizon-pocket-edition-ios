// A click on the mod's page.
fn a_good_place_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    if mod_id == "a_good_place" {
        game.edition_mod_click(mod_id, button);
    }
}
