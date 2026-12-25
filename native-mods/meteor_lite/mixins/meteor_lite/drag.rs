// The mouse moved with a button held over the open screen: the menu's slider follows it.
fn meteor_lite_drag(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::meteor_lite_gui::mouse_dragged(game, screen, canceled);
    std::ops::ControlFlow::Continue(())
}
