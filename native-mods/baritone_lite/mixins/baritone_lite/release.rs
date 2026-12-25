// After the player's tick: let go of the keys Baritone Lite pressed.
fn baritone_lite_release(game: &mut crate::game::Game<'_>) {
    crate::game::baritone_lite::release(game);
}
