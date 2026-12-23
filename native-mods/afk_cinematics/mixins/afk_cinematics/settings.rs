// The mod's page (Options > Mods > AFK Cinematics).
fn afk_cinematics_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == "afk_cinematics" {
        game.edition_mod_page(mod_id, buttons);
    }
}
