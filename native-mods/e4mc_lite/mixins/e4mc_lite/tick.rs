// Once a tick: follow the world's LAN port and show what the relay session said.
fn e4mc_lite_tick(game: &mut crate::game::Game<'_>) {
    crate::game::e4mc_lite::tick(game);
}
