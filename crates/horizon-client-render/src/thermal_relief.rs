//! Thermal relief: what a phone gives up while it runs hot. **Off (Horizon PE).**
//!
//! This module used to cap a hot phone at [`RELIEF_FPS`] (30) and drop the clouds. On this port
//! that read as "Unlimited still locks 30 fps": the cap arrives exactly when a session has warmed
//! up, which is the moment a player is watching the counter. 1.1.6 had no such mechanism and never
//! showed the symptom, so the relief is disabled here: [`ThermalRelief::observe`] never turns it
//! on, and [`ThermalRelief::fps`] / [`ThermalRelief::clouds`] pass the player's own values through
//! unchanged.
//!
//! The type, its `Change` values and the call sites stay, so `Game::framerate_limit` and the
//! frame's `clouds` read the same as before and nothing else has to move. Set [`RELIEF_ENABLED`]
//! back to `true` to restore the behaviour described below.
//!
//! Original behaviour: a phone plays well for a few minutes and then throttles: the chip the GPU
//! and the render thread share is held back by the heat they made themselves, the same scene
//! starts missing vsync, and the game stutters. Waiting does not fix it, because drawing more
//! frames is what keeps it hot — the one slow-down whose cure is to draw fewer. The platform
//! already says how hot it is ([`crate::system_stats::Probes::thermal_status`]: Android's
//! `AThermalStatus`, iOS's `NSProcessInfo.thermalState`), and nothing but the Stats overlay
//! listened to it.
//!
//! So while the device reports pressure that lasts, the frame rate is capped at [`RELIEF_FPS`]
//! and the clouds go. Everything came back once it was cool again.
//!
//! Nothing here changes the player's settings: the cap is applied where the frame rate is
//! decided (`Game::framerate_limit`, as Battery Mode's) and the clouds where the frame reads
//! them, so `options.txt` and `horizon-graphics.txt` keep what the player chose, and the
//! graphics screen goes on showing it.

use std::time::{Duration, Instant};

/// Whether the relief runs at all. **`false` on Horizon PE**: a hot phone keeps drawing what the
/// player asked for, as 1.1.6 did before this module existed (see the module docs). Set it back to
/// `true` to restore the cap and the dropped clouds.
pub const RELIEF_ENABLED: bool = false;

/// The thermal status from which a device is relieved: Android's `moderate`, iOS's `serious`
/// (which iOS reports as 3, `ios.rs` `thermal_status`).
const HOT: i32 = 2;
/// The status relieved after only [`URGENT_AFTER`]: Android's `critical` and up, iOS's
/// `critical`. A platform already holding the chip back that hard has no half minute to spare.
const URGENT: i32 = 4;
/// The status at which a device counts as cool again: Android's `light`, iOS's `fair`.
const COOL: i32 = 1;
/// How long pressure of at least [`HOT`] must last before the relief starts.
const RELIEF_AFTER: Duration = Duration::from_secs(30);
/// How long pressure of at least [`URGENT`] must last.
const URGENT_AFTER: Duration = Duration::from_secs(10);
/// How long a cool device must stay cool before everything is given back. A phone sheds heat
/// slowly, and going back to full draw too early only makes it throttle again.
const RESTORE_AFTER: Duration = Duration::from_secs(180);
/// Each relief after the first waits this much longer than [`RELIEF_AFTER`].
const BACKOFF: Duration = Duration::from_secs(60);
/// Reliefs the backoff counts: a fourth, at most, and the wait stops growing.
const MAX_BACKOFF_STEPS: u32 = 4;
/// How often the platform is asked. A call into it is cheap but not free, and a thermal state
/// moves in minutes.
const SAMPLE_EVERY: Duration = Duration::from_secs(1);
/// The frame cap while relieved: half of the 60 frames a second phones draw, a quarter of 120,
/// and both are whole vsyncs on a 60 Hz and a 120 Hz screen.
pub const RELIEF_FPS: i32 = 30;

/// What the Clouds option reads as while relieved.
const CLOUDS_OFF: &str = "false";

/// What `observe` changed, for the caller to say in the log and the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The device is hot: the frame rate and the clouds are lowered from this frame.
    Relief,
    /// The device is cool again: the player's frame rate and clouds are back.
    Restored,
}

/// The relief's state: what the platform said, since when, and whether the relief is on.
#[derive(Clone, Debug)]
pub struct ThermalRelief {
    /// When the platform was last asked.
    sampled: Option<Instant>,
    /// Since when the status has been at least [`HOT`] (`hot_since`), at least [`URGENT`]
    /// (`urgent_since`) and at most [`COOL`] (`cool_since`). `None` while it is not.
    hot_since: Option<Instant>,
    urgent_since: Option<Instant>,
    cool_since: Option<Instant>,
    /// The frame rate and the clouds are lowered now.
    active: bool,
    /// Reliefs so far, which the backoff counts.
    reliefs: u32,
}

/// Whether `since` is at least `span` before `now`: the window a state has held without a break.
fn held(since: Option<Instant>, span: Duration, now: Instant) -> bool {
    since.is_some_and(|at| now.duration_since(at) >= span)
}

impl Default for ThermalRelief {
    fn default() -> Self {
        Self::new()
    }
}

impl ThermalRelief {
    pub fn new() -> Self {
        Self {
            sampled: None,
            hot_since: None,
            urgent_since: None,
            cool_since: None,
            active: false,
            reliefs: 0,
        }
    }

    /// Whether the frame rate and the clouds are lowered now.
    pub fn active(&self) -> bool {
        self.active
    }

    /// A frame or a tick: asks `thermal` how hot the device is, at most once a
    /// [`SAMPLE_EVERY`], and answers what that changed (`None` when nothing did).
    ///
    /// A platform that does not say, or stops saying, counts as no pressure: it ends a relief
    /// that is on — a device without a thermal reading is not left capped for good — and never
    /// starts one.
    pub fn observe(
        &mut self,
        now: Instant,
        thermal: impl FnOnce() -> Option<i32>,
    ) -> Option<Change> {
        // Off on this port: the cap landed right when a session had warmed up, which read as
        // "Unlimited still locks 30 fps". The platform is not even asked, so nothing can turn it
        // on and the chat stays quiet. See the module docs.
        if !RELIEF_ENABLED {
            let _ = (now, thermal);
            return None;
        }
        if self
            .sampled
            .is_some_and(|at| now.duration_since(at) < SAMPLE_EVERY)
        {
            return None;
        }
        self.sampled = Some(now);
        let status = thermal().unwrap_or(0);
        // Each window starts with the sample that first met it and is dropped by the first that
        // does not, so what is measured is how long the state has held without a break.
        if status >= HOT {
            self.hot_since.get_or_insert(now);
        } else {
            self.hot_since = None;
        }
        if status >= URGENT {
            self.urgent_since.get_or_insert(now);
        } else {
            self.urgent_since = None;
        }
        if status <= COOL {
            self.cool_since.get_or_insert(now);
        } else {
            self.cool_since = None;
        }
        if self.active {
            if held(self.cool_since, RESTORE_AFTER, now) {
                self.active = false;
                self.reliefs = self.reliefs.saturating_add(1);
                self.cool_since = None;
                return Some(Change::Restored);
            }
            return None;
        }
        if held(self.hot_since, self.relief_after(), now)
            || held(self.urgent_since, URGENT_AFTER, now)
        {
            self.active = true;
            self.hot_since = None;
            self.urgent_since = None;
            self.cool_since = None;
            return Some(Change::Relief);
        }
        None
    }

    /// How long this device's pressure must last before the next relief: [`RELIEF_AFTER`], and
    /// [`BACKOFF`] longer for every relief that came before it, so a phone that heats up again
    /// and again spends more of its time at full draw.
    fn relief_after(&self) -> Duration {
        RELIEF_AFTER + BACKOFF * self.reliefs.min(MAX_BACKOFF_STEPS)
    }

    /// The frame cap `limit` with the relief applied: a cap is only ever lowered here, never
    /// raised, so a player who asked for fewer frames keeps them.
    pub fn fps(&self, limit: i32) -> i32 {
        if RELIEF_ENABLED && self.active {
            limit.min(RELIEF_FPS)
        } else {
            limit
        }
    }

    /// The Clouds option `setting` as the frame draws it: off while relieved.
    pub fn clouds<'a>(&self, setting: &'a str) -> &'a str {
        if RELIEF_ENABLED && self.active {
            CLOUDS_OFF
        } else {
            setting
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_relief_is_off_on_this_port() {
        assert!(
            !RELIEF_ENABLED,
            "1.1.6 behaviour: a hot phone keeps its frame rate"
        );
    }

    /// The bug this fixes: a session warms up, the counter sits at 30 although the slider says
    /// Unlimited. A phone that reports pressure for ten minutes must never lower the cap.
    #[test]
    fn a_hot_phone_keeps_the_players_frame_rate() {
        let mut relief = ThermalRelief::new();
        let start = Instant::now();
        // iOS `serious`, then `critical`: the two states that used to relieve.
        for second in 0..600u64 {
            let status = if second < 300 { 3 } else { 4 };
            let change = relief.observe(start + Duration::from_secs(second), || Some(status));
            assert_eq!(change, None, "no change at {second} s");
            assert_eq!(
                relief.fps(260),
                260,
                "Unlimited stays Unlimited at {second} s"
            );
            assert_eq!(relief.fps(60), 60, "a chosen 60 stays 60 at {second} s");
            assert_eq!(
                relief.clouds("fast"),
                "fast",
                "clouds untouched at {second} s"
            );
        }
        assert!(!relief.active(), "the relief never turned on");
    }

    /// A platform that never answers is no pressure either, and nothing is capped.
    #[test]
    fn an_unknown_thermal_state_caps_nothing() {
        let mut relief = ThermalRelief::new();
        let start = Instant::now();
        for second in 0..120u64 {
            assert_eq!(
                relief.observe(start + Duration::from_secs(second), || None),
                None
            );
            assert_eq!(relief.fps(260), 260);
        }
    }

    /// The state machine is kept for the day [`RELIEF_ENABLED`] is turned back on: a cooled phone
    /// is never left capped, and an inactive relief never touches a value.
    #[test]
    fn an_inactive_relief_passes_every_value_through() {
        let relief = ThermalRelief::new();
        for limit in [30, 60, 120, 260] {
            assert_eq!(relief.fps(limit), limit);
        }
        for clouds in ["off", "fast", "fancy"] {
            assert_eq!(relief.clouds(clouds), clouds);
        }
    }
}
