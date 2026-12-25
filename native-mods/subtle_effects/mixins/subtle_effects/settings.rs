// The mod's page (Options > Mods > Subtle Effects).
fn subtle_effects_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_subtle_effects::page(game, mod_id, buttons);
}
