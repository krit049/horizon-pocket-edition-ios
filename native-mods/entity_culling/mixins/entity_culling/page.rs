// The mod's page (Options > Mods > Entity Culling).
fn entity_culling_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    crate::game::names::official_entity_culling::page(game, mod_id, buttons);
}
