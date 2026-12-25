// Before the player's own movement tick: Meteor Lite's body modules.
fn meteor_lite_motion(world: &mut crate::motion::MotionWorld<'_, '_, '_>) {
    let p = &mut *world.player;
    let moving = p.move_vector[0] != 0.0 || p.move_vector[1] != 0.0;
    crate::motion::meteor_lite_body::body(crate::motion::meteor_lite_body::Body {
        flying: &mut p.flying,
        flying_speed: &mut p.flying_speed,
        spectator: &mut p.spectator,
        fall_distance: &mut p.fall_distance,
        vx: &mut p.velocity.x,
        vy: &mut p.velocity.y,
        vz: &mut p.velocity.z,
        on_ground: p.ground.on_ground,
        moving,
        in_water: p.fluids.was_touching_water,
        horizontal_collision: p.ground.horizontal_collision,
        climbing: p.on_climbable,
        px: &mut p.position.x,
        py: &mut p.position.y,
        pz: &mut p.position.z,
    });
}
