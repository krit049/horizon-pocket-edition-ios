// The mod's page (Options > Mods > Cinematic Interactions).
fn cinematic_interactions_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == "cinematic_interactions" {
        game.edition_mod_page(mod_id, buttons);
    }
}
