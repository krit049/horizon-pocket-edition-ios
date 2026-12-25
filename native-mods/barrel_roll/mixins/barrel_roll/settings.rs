// The mod's page (Options > Mods > Barrel Roll).
fn barrel_roll_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_barrel_roll::page(game, mod_id, buttons);
}
