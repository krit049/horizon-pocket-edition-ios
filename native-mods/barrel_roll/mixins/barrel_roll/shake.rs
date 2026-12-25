// Hook helper: native_camera_shake
fn barrel_roll_shake(
    partial: f32,
    shake: &mut crate::game::native_hooks::Shake,
) {
    crate::game::official_barrel_roll::shake(partial, shake);
}
