// Ore ESP: outlines of the ores around the camera, seen through walls.
fn meteor_lite_world(game: &crate::game::Game<'_>, draw: &mut horizon_client::world_geometry::WorldGeometry) {
    crate::game::meteor_lite::esp(game, draw);
}
