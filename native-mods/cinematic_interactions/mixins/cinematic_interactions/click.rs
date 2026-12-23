// A click on the mod's page.
fn cinematic_interactions_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    if mod_id == "cinematic_interactions" {
        game.edition_mod_click(mod_id, button);
    }
}
