// Crystal Optimizer (after Marlow's Crystal Optimizer): the moment you hit an end
// crystal, this client takes it away instead of waiting for the server to say so,
// so the next crystal can be placed and hit without the round trip. The server
// still decides; when it disagrees, the next update of the crystal puts it back.
// In single player the wait it saves is at most one server tick.

pub const ID: &str = "crystal_optimizer";
pub const NAME: &str = "Crystal Optimizer";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Hit an end crystal and it is gone on your screen at once.";
const KEY: &str = "enabled";

/// On unless the stored value says "false".
pub fn is_on(stored: Option<String>) -> bool {
    stored.as_deref().map(str::trim) != Some("false")
}

pub fn label(on: bool) -> String {
    format!("Crystal optimizer: {}", if on { "ON" } else { "OFF" })
}

pub fn stored(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

pub fn enabled(game: &crate::game::Game<'_>) -> bool {
    game.native_on(ID) && is_on(game.native_setting(ID, KEY))
}

pub fn press(game: &mut crate::game::Game<'_>) {
    let on = !is_on(game.native_setting(ID, KEY));
    game.native_set_setting(ID, KEY, stored(on));
}

pub fn page(game: &crate::game::Game<'_>) -> String {
    label(is_on(game.native_setting(ID, KEY)))
}

/// An attack on entity `id` is about to be sent.
pub fn attacked(game: &mut crate::game::Game<'_>, id: i32) {
    if !enabled(game) || id < 0 {
        return;
    }
    game.crystals.retain(|c| c.id != id as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_by_default_and_off_when_stored_false() {
        assert!(is_on(None));
        assert!(is_on(Some("true".into())));
        assert!(!is_on(Some("false".into())));
        assert_eq!(label(false), "Crystal optimizer: OFF");
    }
}
