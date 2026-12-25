// The mod's page (Options > Mods).
fn explosive_enhancement_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_explosive_enhancement::page(game, mod_id, buttons);
}
