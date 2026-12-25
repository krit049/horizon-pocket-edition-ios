// An attack on an entity is about to go to the server.
fn crystal_optimizer_attack(game: &mut crate::game::Game<'_>, id: i32) {
    crate::game::crystal_optimizer::attacked(game, id);
}
