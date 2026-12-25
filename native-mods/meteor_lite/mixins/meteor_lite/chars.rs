// A character was typed at the open screen: it goes into the menu's text box.
fn meteor_lite_chars(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    c: char,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::meteor_lite_gui::char_typed(game, screen, c, canceled);
    std::ops::ControlFlow::Continue(())
}
