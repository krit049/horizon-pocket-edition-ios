// A click on the mod's page.
fn subtle_effects_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_subtle_effects::page_click(game, mod_id, button);
}
