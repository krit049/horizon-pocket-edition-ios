//! The launcher's device knobs on iOS (M1): the settings `device_runtime.rs` keeps,
//! without Android's frame-rate requests, performance hints or sensors. iOS paces the display
//! itself (the game asks for its rate); the launcher keeps the preference for the game's run.
use std::sync::atomic::{AtomicU32, Ordering};

// One atomic snapshot avoids mixing frequency and flags when the client changes
// its preferences. Touch profiles never own these system settings.
static PREFERENCES: AtomicU32 = AtomicU32::new(0);

pub fn configure(mut settings: crate::ha_launcher::device_preferences::Settings) {
    settings.sanitize();
    let bits = u32::from(settings.display_hz)
        | (u32::from(settings.performance_hints) << 16)
        | (u32::from(settings.gpu_profile) << 17);
    PREFERENCES.store(bits, Ordering::Relaxed);
}

pub fn preferences() -> crate::ha_launcher::device_preferences::Settings {
    let bits = PREFERENCES.load(Ordering::Relaxed);
    crate::ha_launcher::device_preferences::Settings {
        display_hz: bits as u16,
        performance_hints: bits & (1 << 16) != 0,
        gpu_profile: bits & (1 << 17) != 0,
    }
}
