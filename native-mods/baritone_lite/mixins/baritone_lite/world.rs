// Draw the next path segment.
fn baritone_lite_world(
    game: &crate::game::Game<'_>,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    crate::game::baritone_lite::route(game, draw);
}
