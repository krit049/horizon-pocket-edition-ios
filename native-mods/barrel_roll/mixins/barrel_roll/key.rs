// Hook helper: native_input_key
fn barrel_roll_key(key: &str, action: mod_api::KeyAction) {
    if action == mod_api::KeyAction::Press {
        crate::game::official_barrel_roll::key_press();
    }
}
