// The mod's page (Options > Mods > Particular).
fn official_particular_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    crate::game::official_particular::page(game, mod_id, buttons);
}
