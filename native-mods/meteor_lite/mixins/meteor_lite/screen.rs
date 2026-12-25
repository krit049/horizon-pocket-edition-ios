// The open screen has drawn itself: the ClickGUI, when it is the mod's own screen that is open.
fn meteor_lite_screen(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::meteor_lite_gui::screen(game, batch, screen);
}
