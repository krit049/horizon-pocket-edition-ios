// Each tick: hand the settings to the movement hook, and press the death
// screen's button for Auto respawn. The screen's own wait and the hardcore
// confirmation still apply.
fn meteor_lite_tick(game: &mut crate::game::Game<'_>) {
    use crate::game::meteor_lite as m;
    let on = game.native_on(m::ID);
    let down = game.keys.contains(&winit::keyboard::KeyCode::ShiftLeft);
    let up = game.keys.contains(&winit::keyboard::KeyCode::Space);
    m::sync(on, down, up, |key| m::read(game, key));
    m::per_tick(game);
    m::player_detection(game);
    m::block_notifier(game);
    if !on || game.screen != crate::game::Screen::Dead {
        return;
    }
    if !m::is_on(m::Module::AutoRespawn, |key| m::read(game, key)) {
        return;
    }
    if game.ui.death_confirm.is_some() {
        return;
    }
    let _ = game.death_click();
}
