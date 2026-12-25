// A click on the mod's page.
fn barrel_roll_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_barrel_roll::page_click(game, mod_id, button);
}
