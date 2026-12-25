// Hook helper: Game::tick_particles
fn barrel_roll_tick(game: &mut crate::game::Game<'_>) {
    crate::game::official_barrel_roll::tick(game);
}
