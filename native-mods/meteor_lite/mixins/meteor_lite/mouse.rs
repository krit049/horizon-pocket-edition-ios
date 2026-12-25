// A mouse button went down over the open screen: the menu takes it when it is its own.
fn meteor_lite_mouse(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    button: i32,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::meteor_lite_gui::mouse_pressed(game, screen, button, canceled);
    std::ops::ControlFlow::Continue(())
}
