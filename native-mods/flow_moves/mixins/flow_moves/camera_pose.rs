fn flow_moves_camera_pose(game: &crate::game::Game<'_>, position: &mut [f64; 3], yaw: &mut f32) {
    crate::game::flow_moves::camera_pose(game, position, *yaw);
}
