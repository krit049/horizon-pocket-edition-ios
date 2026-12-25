// Looks for shores near you now and then, and draws a wave rolling in at each.
fn tidal_port_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::tidal_port as m;
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) || !game.native_on(m::ID) {
        return;
    }
    let Some(camera) = game.camera() else {
        return;
    };
    let here = [
        camera.position[0].floor() as i32,
        camera.position[1].floor() as i32,
        camera.position[2].floor() as i32,
    ];
    let t = m::now();
    let mut st = m::state();
    if m::stale(&st, here, t) {
        st.shores = m::scan(here, m::RADIUS, |x, y, z| m::cell(game, x, y, z));
        st.scanned_at = t;
        st.scanned_from = here;
        st.valid = true;
    }
    let eye = [camera.position[0], camera.position[2]];
    let mut near: Vec<(f64, f64, f32, m::Shore)> = Vec::new();
    for s in &st.shores {
        let (d, alpha) = m::wave(s, t);
        if alpha < 0.02 {
            continue;
        }
        let dist2 = (f64::from(s.x) + 0.5 - eye[0]).powi(2) + (f64::from(s.z) + 0.5 - eye[1]).powi(2);
        near.push((dist2, d, alpha, *s));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let room = (draw.usage().quad_capacity as usize).saturating_sub(draw.usage().quads as usize);
    let quads: Vec<mod_api::WorldQuad> = near
        .into_iter()
        .take(m::MAX_STRIPS.min(room))
        .map(|(_, d, alpha, s)| {
            mod_api::WorldQuad::new(m::strip(&s, d), m::white(alpha), mod_api::WorldDepth::Tested)
        })
        .collect();
    let _ = draw.quads(&quads);
}
