// Hook helper: Game::tick_particles
fn subtle_effects_tick(game: &mut crate::game::Game<'_>) {
    crate::game::official_subtle_effects::tick(game);
}
