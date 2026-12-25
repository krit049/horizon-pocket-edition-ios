// The milliseconds a client tick lasts: Timer shortens them.
fn meteor_lite_timer(game: &crate::game::Game<'_>, millis: &mut f32) {
    crate::game::meteor_lite::timer(game, millis);
}
