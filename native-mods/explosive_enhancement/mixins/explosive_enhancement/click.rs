// A click on the mod's page.
fn explosive_enhancement_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_explosive_enhancement::page_click(game, mod_id, button);
}
