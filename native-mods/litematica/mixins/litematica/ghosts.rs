// Horizon PE: the blocks still missing, drawn as see-through copies of the real blocks.
fn litematica_ghosts(
    game: &crate::game::Game<'_>,
    ghosts: &mut Vec<([i32; 3], horizon_world::registry::BlockStateId)>,
) {
    crate::game::litematica::ghosts(game, ghosts);
}
