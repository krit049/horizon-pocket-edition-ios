// The HUD modules: FPS and CPS in the top-left box, the enabled modules in the
// top-right one. A corner F3's debug screen holds stays empty.
fn meteor_lite_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    use crate::game::meteor_lite as m;
    use horizon_client::extras::Corner;
    if !game.native_on(m::ID) || game.native_player().is_none() {
        return;
    }
    let on: Vec<(m::Module, bool)> = m::Module::ALL
        .into_iter()
        .map(|module| (module, m::is_on(module, |key| m::read(game, key))))
        .collect();
    let is = |wanted: m::Module| on.iter().any(|(module, on)| *module == wanted && *on);
    let mut left = Vec::new();
    if is(m::Module::Fps) {
        left.push(format!("FPS: {}", game.native_frame_rate().0));
    }
    if is(m::Module::TargetHud) {
        if let Some(line) = m::target_hud_line(game) {
            left.push(line);
        }
    }
    if is(m::Module::Vitals) {
        if let Some(p) = &game.player {
            left.push(format!(
                "HP {:.1} | Food {} | Sat {:.1}",
                p.health.health(),
                p.health.food.food,
                p.health.food.saturation
            ));
        }
    }
    if is(m::Module::Frames) {
        let (_, slow, low) = game.native_frame_rate();
        left.push(format!("FPS min {slow} | 1% low {low}"));
    }
    if is(m::Module::HandHud) {
        if let Some(stack) = game.held() {
            left.push(format!(
                "{} x{}",
                stack.item.strip_prefix("minecraft:").unwrap_or(&stack.item),
                stack.count
            ));
        }
    }
    if is(m::Module::Coords) {
        if let Some(p) = game.native_player() {
            left.push(format!("XYZ: {:.1} {:.1} {:.1}", p.x, p.y, p.z));
        }
    }
    if is(m::Module::Direction) {
        if let Some(p) = game.native_player() {
            left.push(format!(
                "Facing: {} ({:.0})",
                m::facing(f64::from(p.yaw)),
                f64::from(p.yaw)
            ));
        }
    }
    if let Some(p) = game.native_player() {
        if is(m::Module::PitchHud) {
            left.push(format!("Pitch: {:.0}", p.pitch));
        }
        if is(m::Module::NetherCoords) {
            if let Some((name, x, z)) = m::other_dimension(p.dimension, p.x, p.z) {
                left.push(format!("{name}: {x:.0} {z:.0}"));
            }
        }
        if is(m::Module::ChunkHud) {
            let (c, i) = m::chunk_of(p.x, p.z);
            left.push(format!("Chunk: {} {} (in {} {})", c[0], c[1], i[0], i[1]));
        }
        if is(m::Module::LowY) && p.y < -50.0 {
            left.push("LOW Y: the void is near".to_owned());
        }
    }
    if is(m::Module::BlockUnder) {
        if let Some(name) = m::block_under(game) {
            left.push(format!("Standing on: {name}"));
        }
    }
    let (speed, walked, secs) = m::track_read();
    if is(m::Module::SpeedHud) {
        left.push(format!("Speed: {speed:.1} b/s"));
    }
    if is(m::Module::Odometer) {
        left.push(format!("Walked: {walked:.0} blocks"));
    }
    if is(m::Module::Session) {
        left.push(format!("Time: {}", m::clock(secs)));
    }
    if is(m::Module::LookingAt) {
        if let Some(name) = m::looking_at(game) {
            left.push(format!("Looking at: {name}"));
        }
    }
    let here = game.native_player().map(|p| [p.x, p.y, p.z]);
    for (module, key, label) in [
        (m::Module::Waypoint, m::WAYPOINT_KEY, "Waypoint"),
        (m::Module::DeathPoint, m::DEATH_KEY, "Death"),
    ] {
        if !is(module) {
            continue;
        }
        let at = m::point(game, key).and_then(|v| m::parse_point(&v));
        if let (Some(at), Some(here)) = (at, here) {
            left.push(format!("{label}: {:.0} m", m::distance(here, at)));
        }
    }
    if is(m::Module::Cps) {
        let (attack, used) = game.native_clicks();
        left.push(format!("CPS: {attack} | {used}"));
    }
    let mut right = Vec::new();
    if is(m::Module::ActiveModules) {
        right.extend(
            on.iter()
                .filter(|(module, on)| *on && *module != m::Module::ActiveModules)
                .map(|(module, _)| module.label().to_owned()),
        );
    }
    // A large number of active modules must not obscure the whole screen.
    if right.len() > 12 {
        let extra = right.len() - 11;
        right.truncate(11);
        right.push(format!("+{extra} more"));
    }
    let game = &*game;
    let mut draw_box = |corner: Corner, lines: &[String], right_aligned: bool| {
        if lines.is_empty() || !game.native_corner_shown(corner) {
            return;
        }
        let widths: Vec<f32> = lines
            .iter()
            .map(|line| game.native_text_width(batch, line))
            .collect();
        let w = widths.iter().copied().fold(0.0, f32::max) + 4.0;
        let h = 10.0 * lines.len() as f32 + 2.0;
        let (x, y) = corners.place(corner, w, h);
        game.native_fill(batch, [x, y, w, h], m::BACKGROUND);
        for (i, line) in lines.iter().enumerate() {
            let at = if right_aligned {
                x + w - 2.0 - widths[i]
            } else {
                x + 2.0
            };
            game.native_text(batch, line, [at, y + 2.0 + 10.0 * i as f32], m::INK, true);
        }
    };
    draw_box(Corner::TopLeft, &left, false);
    draw_box(Corner::TopRight, &right, true);
}
