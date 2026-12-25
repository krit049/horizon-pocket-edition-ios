// A click on the mod's page.
fn official_particular_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_particular::page_click(game, mod_id, button);
}
