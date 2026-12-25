// Leaves and draws the wakes behind you and behind boats on water.
fn wakes_port_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::wakes_port as m;
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) {
        return;
    }
    let t = m::now();
    let mut wakes = m::wakes();
    if !game.native_on(m::ID) {
        wakes.clear();
        return;
    }
    if let Some(camera) = game.camera() {
        let [x, y, z] = camera.position;
        wakes.update(0, x, z, t, m::surface(game, x, y, z));
    }
    for boat in game.boats.iter() {
        let (x, y, z) = (boat.position.x, boat.position.y, boat.position.z);
        let surface = if boat.in_liquid() { m::surface(game, x, y + 0.3, z) } else { None };
        wakes.update(u32::from(boat.id) + 1, x, z, t, surface);
    }
    wakes.end_frame(t);
    let room = (draw.usage().quad_capacity as usize).saturating_sub(draw.usage().quads as usize);
    let quads: Vec<mod_api::WorldQuad> = wakes
        .shapes(t)
        .into_iter()
        .take(room)
        .map(|(corners, alpha)| {
            mod_api::WorldQuad::new(corners, m::white(alpha), mod_api::WorldDepth::Tested)
        })
        .collect();
    let _ = draw.quads(&quads);
}
