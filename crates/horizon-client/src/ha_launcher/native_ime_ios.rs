//! The launcher's keyboard, pointer and screen bridge on iOS (M1): the same API as
//! `native_ime.rs`. The on-screen keyboard is winit's (`platform_ios` allows it while a field
//! edits); typed text arrives as window events, so the editor below only remembers whether one
//! is open. Files come from Files' picker, whose answer reaches [`picked`] through
//! `documents::picked`.
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub enum Key {
    Enter,
    Back,
    Backspace,
}

struct Editor {
    active: bool,
    text: String,
}

static EDITOR: Mutex<Editor> = Mutex::new(Editor {
    active: false,
    text: String::new(),
});

fn editor() -> std::sync::MutexGuard<'static, Editor> {
    EDITOR.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn show(text: &str) -> bool {
    let mut e = editor();
    e.active = true;
    e.text = text.to_owned();
    true
}

pub fn show_secret(text: &str) -> bool {
    show(text)
}

pub fn hide() {
    editor().active = false;
}

/// The editor's text now, None while it is hidden.
pub fn text() -> Option<String> {
    let e = editor();
    e.active.then(|| e.text.clone())
}

/// The keys the keyboard sent since the last call, after [`text`]: none, on iOS. winit's own
/// keyboard and IME events reach the launcher directly.
pub fn take_keys() -> Vec<Key> {
    Vec::new()
}

pub fn capture_mouse(_capture: bool) -> bool {
    false
}

/// Where the screen's visible part ends above the keyboard, in window pixels; None without one.
pub fn viewport_bottom() -> Option<u32> {
    horizon_gamecontroller::keyboard_top()
}

/// Files' picker, whose answer comes back to `documents::picked`.
pub fn pick_document() -> bool {
    horizon_gamecontroller::pick(
        horizon_gamecontroller::Pick::Files,
        Box::new(|paths| crate::ha_launcher::documents::picked(paths)),
    )
}

pub fn configure_screen(_immersive: bool, _avoid_cutout: bool) {}
pub fn refresh_bounds() {}
