// After the hotbar layer: each slot's key in the slot's corner. On a phone the
// hotbar is drawn bigger (its zoom), so the corners are worked out in the zoomed
// hotbar's own pixels and scaled to the screen.
fn key_overlay_hud(game: &crate::game::Game<'_>, layer: &str, batch: &mut horizon_client::hud::HudBatch) {
    use crate::game::key_overlay as m;
    if layer != "minecraft:hotbar" || !game.native_on(m::ID) || game.spectator() {
        return;
    }
    let settings = m::Settings::read(|key| game.native_setting(m::ID, key));
    #[cfg(any(target_os = "ios", target_os = "android"))]
    let zoom: f32 = game.mobile.controls.hotbar_fit.zoom;
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    let zoom: f32 = 1.0;
    let zoom = zoom.max(1.0);
    let lift = 22.0 * (zoom - 1.0);
    let zoomed_width = batch.width / zoom;
    let zoomed_height = (batch.height + lift) / zoom;
    let left = (zoomed_width / 2.0 - 91.0).floor();
    let top = zoomed_height - 22.0 - 1.0;
    for slot in 0..9usize {
        if settings.hide_active && slot == game.selected {
            continue;
        }
        let binding = game.settings.keys.get(&format!("key.hotbar.{}", slot + 1)).to_owned();
        let name = horizon_client::keybinds::display_name(&binding).plain();
        let text = m::short_label(&name, &binding);
        if text.is_empty() {
            continue;
        }
        let slot_x = (left + 3.0 + slot as f32 * 20.0) * zoom;
        let slot_y = (top + 3.0) * zoom;
        let size = 20.0 * zoom;
        let width = game.native_text_width(batch, &text);
        let height = 8.0;
        let (x, y) = match settings.position {
            m::Position::TopLeft => (slot_x, slot_y),
            m::Position::TopRight => (slot_x + size - width, slot_y),
            m::Position::BottomLeft => (slot_x, slot_y + size - height),
            m::Position::BottomRight => (slot_x + size - width, slot_y + size - height),
        };
        let (x, y) = (x.round(), y.round());
        if settings.background {
            game.native_fill(batch, [x - 1.0, y - 1.0, width + 2.0, height + 2.0], m::BACKGROUND);
        }
        game.native_text(batch, &text, [x, y], settings.color.argb(), true);
    }
}
