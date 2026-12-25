// Hook helper: Game::tick_particles
fn explosive_enhancement_tick(game: &mut crate::game::Game<'_>) {
    crate::game::official_explosive_enhancement::tick(game);
}
