// Splash particles, once a game tick.
fn tidal_port_tick(game: &mut crate::game::Game<'_>) {
    crate::game::tidal_port::tick(game);
}
