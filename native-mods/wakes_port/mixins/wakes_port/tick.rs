// Splash particles, once a game tick.
fn wakes_port_tick(game: &mut crate::game::Game<'_>) {
    crate::game::wakes_port::tick(game);
}
