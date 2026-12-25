// Anchor Optimizer (after cutebow's Anchor-Optimizer): outside the Nether, the
// click that makes a charged respawn anchor explode takes it off your screen at
// once instead of waiting for the server. The server still decides and sends the
// real block back if it disagrees. In single player it saves at most one tick.

pub const ID: &str = "anchor_optimizer";
pub const NAME: &str = "Anchor Optimizer";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "A charged respawn anchor you click outside the Nether is gone at once.";
const KEY: &str = "enabled";

/// On unless the stored value says "false".
pub fn is_on(stored: Option<String>) -> bool {
    stored.as_deref().map(str::trim) != Some("false")
}

pub fn label(on: bool) -> String {
    format!("Anchor optimizer: {}", if on { "ON" } else { "OFF" })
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

/// What a right click does to a charged anchor, from its charges and what is held.
pub fn explodes(charges: i32, glowstone_in_hand: bool, works_here: bool) -> bool {
    if charges <= 0 || works_here {
        return false;
    }
    !(glowstone_in_hand && charges < 4)
}

/// A right click is about to be used: if it would blow the anchor under the
/// crosshair up, the block goes now.
pub fn clicked(game: &mut crate::game::Game<'_>) {
    if !enabled(game) || game.anchor_works() {
        return;
    }
    let Some(hit) = game.pick() else { return };
    let [x, y, z] = hit.pos;
    let state = game.world.block(x, y, z);
    if !game.is_anchor(state) {
        return;
    }
    let charges: i32 = game
        .pack
        .assets
        .registry
        .state(state)
        .and_then(|s| s.properties.get("charges"))
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let glowstone = game.held().is_some_and(|s| &*s.item == "minecraft:glowstone");
    if explodes(charges, glowstone, false) {
        let air = game.world.air;
        let _ = game.world.set(x, y, z, air);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_charged_anchor_outside_the_nether_explodes() {
        assert!(explodes(1, false, false));
        assert!(!explodes(0, false, false));
        assert!(!explodes(2, false, true));
        assert!(!explodes(2, true, false)); // glowstone charges it instead
        assert!(explodes(4, true, false)); // already full
    }

    #[test]
    fn on_by_default_and_off_when_stored_false() {
        assert!(is_on(None));
        assert!(is_on(Some("true".into())));
        assert!(!is_on(Some("false".into())));
        assert_eq!(label(false), "Anchor optimizer: OFF");
    }
}
