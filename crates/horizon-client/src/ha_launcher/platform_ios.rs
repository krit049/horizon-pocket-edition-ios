//! The launcher's platform services on iOS (M1): the same API as `platform.rs`, over
//! UIKit through `horizon-gamecontroller` (this crate forbids unsafe code) and winit's iOS
//! backend. Text reaches the launcher through winit's own events (`Ime::Commit` from the
//! on-screen keyboard, `KeyEvent::text` from a hardware one), so [`poll`] is empty: there is no
//! text mirror to drain.
use crate::ha_launcher::client::osk::Output;
use std::cell::RefCell;

thread_local! {
    static EDIT: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The launcher's window, for the on-screen keyboard (`show`/`hide`).
    static WINDOW: RefCell<Option<std::sync::Arc<winit::window::Window>>> =
        const { RefCell::new(None) };
}

/// The window the keyboard shows over; the launcher sets it once it opens one.
pub fn set_window(window: std::sync::Arc<winit::window::Window>) {
    WINDOW.with(|slot| *slot.borrow_mut() = Some(window));
}

/// The launcher's window is gone (Play starts the game in this process): forget it, so the
/// game opens its own. iOS-only: Android's launcher and game are separate processes.
pub fn clear_window() {
    WINDOW.with(|slot| *slot.borrow_mut() = None);
}

pub fn vibrate(pulse: crate::ha_launcher::client::gamepad::Pulse) {
    let amplitude = pulse.strong.max(pulse.weak).clamp(0.0, 1.0);
    if amplitude == 0.0 || pulse.millis == 0 {
        return;
    }
    // iOS taps come in three weights, not lengths: the amplitude picks one.
    if amplitude < 0.34 {
        horizon_gamecontroller::haptic_light();
    } else if amplitude < 0.67 {
        horizon_gamecontroller::haptic_medium();
    } else {
        horizon_gamecontroller::haptic_rigid();
    }
}

pub fn cancel_vibration() {
    // iOS taps are one-shot: nothing to cancel.
}

pub fn clipboard_get() -> Option<String> {
    Some(horizon_gamecontroller::clipboard_text().unwrap_or_default())
}

pub fn set_orientation(_orientation: crate::ha_launcher::catalog::Orientation) {
    // iOS turns the interface itself; there is nothing to ask for.
}

pub fn cache_dir() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    let dir = home.join("Library/Caches");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

pub fn open_repository() -> bool {
    open_url("https://github.com/vetcuongje-boop/horizon-pocket-edition-ios")
}

/// The game folder is the app's Documents, already in the Files app; iOS opens no file
/// manager at a folder. M1: nothing to open.
pub fn open_documents(_id: &str) -> bool {
    false
}

pub fn open_url(url: &str) -> bool {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return false;
    }
    horizon_gamecontroller::open_url(url)
}

pub fn performance_power() -> serde_json::Value {
    horizon_gamecontroller::power().map_or(serde_json::Value::Null, |(low, thermal)| {
        serde_json::json!({"ios_low_power": low, "thermal_state": thermal})
    })
}

pub fn clipboard_set(text: &str) {
    horizon_gamecontroller::set_clipboard_text(text);
}

pub fn copy_login_code(text: &str) -> bool {
    horizon_gamecontroller::set_clipboard_text(text)
}

pub fn active() -> bool {
    EDIT.with(|e| e.borrow().is_some())
}

pub fn finish() {
    // iOS apps are never finished programmatically; leaving is the exit question's `exit()`.
}

pub fn capture_mouse(_capture: bool) -> bool {
    false
}

pub fn show_secret(text: &str) {
    show(text);
}

pub fn show(text: &str) {
    EDIT.with(|e| *e.borrow_mut() = Some(text.into()));
    WINDOW.with(|slot| {
        if let Some(window) = slot.borrow().as_ref() {
            window.set_ime_allowed(true);
        } else {
            log::warn!("iOS system keyboard is unavailable");
        }
    });
}

pub fn show_multiline(text: &str) {
    show(text);
}

pub fn hide() {
    EDIT.with(|e| *e.borrow_mut() = None);
    WINDOW.with(|slot| {
        if let Some(window) = slot.borrow().as_ref() {
            window.set_ime_allowed(false);
        }
    });
}

/// Empty: winit hands typed text to the launcher's window events directly.
pub fn poll() -> Vec<Output> {
    Vec::new()
}

/// Field hit tests use the same GUI coordinates as the touch menus.
pub fn field_at(p: [f32; 2]) -> bool {
    crate::ha_launcher::client::widgets::last_targets()
        .iter()
        .any(|t| {
            let [x, y, w, h] = t.rect;
            t.kind == crate::ha_launcher::client::widgets::Kind::Field
                && (x..x + w).contains(&p[0])
                && (y..y + h).contains(&p[1])
        })
}

/// Only Microsoft's device-code verification pages can be opened by the login panel.
pub fn open_login_url(url: &str) -> Result<(), String> {
    let fixed = [
        "https://www.microsoft.com/link",
        "https://microsoft.com/link",
        "https://microsoft.com/devicelogin",
        "https://www.microsoft.com/devicelogin",
        "https://aka.ms/mce-reviewappid",
    ]
    .contains(&url);
    let verification = url::Url::parse(url).is_ok_and(|u| {
        let pairs = u.query_pairs().collect::<Vec<_>>();
        u.scheme() == "https"
            && matches!(u.host_str(), Some("microsoft.com" | "www.microsoft.com"))
            && matches!(u.path(), "/link" | "/devicelogin")
            && u.username().is_empty()
            && u.password().is_none()
            && u.port_or_known_default() == Some(443)
            && u.fragment().is_none()
            && pairs.len() == 1
            && pairs[0].0 == "otc"
            && pairs[0].1.len() <= 32
            && pairs[0]
                .1
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    let authorize = url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str() == Some("login.microsoftonline.com")
            && u.port_or_known_default() == Some(443)
            && u.username().is_empty()
            && u.password().is_none()
            && u.path() == "/consumers/oauth2/v2.0/authorize"
            && u.fragment().is_none()
    });
    if !fixed && !authorize && !verification {
        return Err("Unexpected Microsoft sign-in URL.".into());
    }
    if horizon_gamecontroller::open_url(url) {
        Ok(())
    } else {
        Err("Could not open the sign-in page.".into())
    }
}

/// GameController keeps its pads current itself: nothing to poll.
pub fn poll_gamepad_connections() {}

/// The screen's scale, queried once.
pub fn display_density() -> f32 {
    static CACHED_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let cached = f32::from_bits(CACHED_BITS.load(std::sync::atomic::Ordering::Relaxed));
    if cached >= 1.0 && cached <= 6.0 {
        return cached;
    }
    let queried = horizon_gamecontroller::screen_scale()
        .map_or(2.0, |scale| scale as f32)
        .clamp(1.0, 5.0);
    CACHED_BITS.store(queried.to_bits(), std::sync::atomic::Ordering::Relaxed);
    queried
}

pub fn display_rotation() -> i32 {
    horizon_gamecontroller::interface_rotation()
}
