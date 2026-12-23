// A click on the mod's page.
fn afk_cinematics_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    if mod_id == "afk_cinematics" {
        game.edition_mod_click(mod_id, button);
    }
}
