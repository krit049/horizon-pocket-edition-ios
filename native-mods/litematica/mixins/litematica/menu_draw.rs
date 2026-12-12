// Litematica's menu, drawn over the AI Agent page it borrows while open.
// Horizon PE: on the contents pass (OptionsUi::draw was split into background, contents and
// overlays); the frame is marked complete so the overlays pass has nothing of the page to draw.
fn litematica_menu_draw(
    options: &mut crate::options_ui::OptionsUi,
    batch: &mut crate::hud::HudBatch,
    atlas: &crate::hud::HudAtlas,
    cursor: (f32, f32),
) -> core::ops::ControlFlow<()> {
    use crate::options_ui::litematica_menu as m;
    if !m::shows(options) {
        return core::ops::ControlFlow::Continue(());
    }
    options.frame_draw = Some(crate::options_ui::draw::FrameDraw::Complete);
    m::draw(batch, atlas, cursor);
    core::ops::ControlFlow::Break(())
}
