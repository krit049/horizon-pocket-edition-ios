// A click on the mod's page.
fn entity_culling_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::names::official_entity_culling::page_click(game, mod_id, button);
}
