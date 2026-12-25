// Hook helper: Game::tick_particles
fn entity_culling_tick(game: &mut crate::game::Game<'_>) {
    crate::game::names::official_entity_culling::tick(game);
}
