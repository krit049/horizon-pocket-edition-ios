// Barrel Roll: banked elytra turns and a roll dodge. Clean-room
// reimplementation of the flight feel of enjarai's Do a Barrel Roll
// (GPL-3.0; no code of it read or copied) onto Horizon's camera hooks:
// the tick hook tracks the glider's turn and the double-tap jump, the
// camera-shake hook adds, per frame, the banking roll and the dodge's
// roll, nose dip and side lean. Horizon bounds each shake axis at 10
// degrees (its own SHAKE_MAX_DEGREES), so the dodge is a hard lean and
// swing rather than a full 360-degree roll of the view.
use super::Game;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "barrel_roll";
const NAME: &str = "Barrel Roll";
const VERSION: &str = "1.0.0";

// ---- settings -----------------------------------------------------------------------

/// Banking strength: 0 off, 1 light, 2 normal, 3 hard.
static BANK: AtomicU32 = AtomicU32::new(2);
/// The roll dodge: 0 off, 1 light, 2 normal, 3 hard.
static DODGE: AtomicU32 = AtomicU32::new(2);
/// Trigger the dodge by double-tapping jump in flight.
static DTAP: AtomicBool = AtomicBool::new(true);
/// The whole mod can be turned off.
static ON: AtomicBool = AtomicBool::new(true);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

fn number(game: &Game<'_>, key: &str, default: u32, max: u32) -> u32 {
    game.native_setting(ID, key)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|v| *v <= max)
        .unwrap_or(default)
}

/// The player's choices, read once per session (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    BANK.store(number(game, "bank", 2, 3), Ordering::Relaxed);
    DODGE.store(number(game, "dodge", 2, 3), Ordering::Relaxed);
    DTAP.store(flag(game, "double_tap", true), Ordering::Relaxed);
    ON.store(flag(game, "on", true), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    let b = |v: bool| if v { "true" } else { "false" };
    game.native_set_setting(ID, "bank", &BANK.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "dodge", &DODGE.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "double_tap", b(DTAP.load(Ordering::Relaxed)));
    game.native_set_setting(ID, "on", b(ON.load(Ordering::Relaxed)));
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the flight state ---------------------------------------------------------------

/// The turn of the last tick, in degrees (-180..=180), the tick hook wrote.
static TURN: Mutex<f32> = Mutex::new(0.0);
/// Whether the glider flew on the last tick.
static GLIDING: AtomicBool = AtomicBool::new(false);
/// The jump input of the last tick, for the double-tap trigger.
static PREV_JUMP: AtomicBool = AtomicBool::new(false);
/// The tick of the last jump press (the game's own tick counter is not read;
/// a monotonic count the tick hook keeps).
static TICKS: AtomicU32 = AtomicU32::new(0);
/// The tick of the last accepted jump press, for the double-tap window.
static LAST_PRESS: AtomicU32 = AtomicU32::new(0);
/// The running dodge, as (tick started, direction +1 or -1); none when idle.
static DODGE_RUN: Mutex<Option<(u32, i32)>> = Mutex::new(None);
/// The banking roll smoothed so far, in degrees (the shake hook eases it).
static BANKED: Mutex<f32> = Mutex::new(0.0);
/// The direction of the next dodge, alternating.
static NEXT_DIR: Mutex<i32> = Mutex::new(1);
/// The glider's yaw of the last tick, to take the tick's turn from.
static PREV_YAW: Mutex<f32> = Mutex::new(0.0);

/// Dodge length in ticks by strength (1, 2, 3): 14, 18, 24.
fn dodge_ticks(strength: u32) -> u32 {
    match strength {
        1 => 14,
        3 => 24,
        _ => 18,
    }
}

/// How hard banking bites, by strength (0, 1, 2, 3).
fn bank_factor(strength: u32) -> f32 {
    match strength {
        0 => 0.0,
        1 => 0.55,
        3 => 1.4,
        _ => 1.0,
    }
}

fn wrap_degrees(d: f32) -> f32 {
    let mut d = d.rem_euclid(360.0);
    if d >= 180.0 {
        d -= 360.0;
    }
    d
}

/// Every game tick: track the turn and the jump presses; start a dodge on
/// a double-tap jump while gliding.
pub(super) fn tick(game: &Game<'_>) {
    load_settings(game);
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let Some(p) = game.player.as_ref() else {
        return;
    };
    GLIDING.store(p.fall_flying, Ordering::Relaxed);
    let turn = {
        let mut prev = PREV_YAW.lock().unwrap_or_else(|e| e.into_inner());
        let turn = wrap_degrees(p.yaw - *prev);
        *prev = p.yaw;
        turn
    };
    *TURN.lock().unwrap_or_else(|e| e.into_inner()) = turn;
    let jump = p.jumping;
    let was = PREV_JUMP.swap(jump, Ordering::Relaxed);
    if jump && !was && DTAP.load(Ordering::Relaxed) {
        let last = LAST_PRESS.load(Ordering::Relaxed);
        if n.saturating_sub(last) <= 6 && last > 0 && p.fall_flying {
            let dir = {
                let mut next = NEXT_DIR.lock().unwrap_or_else(|e| e.into_inner());
                *next = -*next;
                *next
            };
            let mut run = DODGE_RUN.lock().unwrap_or_else(|e| e.into_inner());
            if run.is_none() {
                *run = Some((n, dir));
            }
        }
        LAST_PRESS.store(n, Ordering::Relaxed);
    }
}

/// Start the dodge from the Roll key: a press while gliding, when idle.
/// (The double-tap setting only gates the jump trigger, not this key.)
pub(super) fn key_press() {
    if !GLIDING.load(Ordering::Relaxed) {
        return;
    }
    let mut run = DODGE_RUN.lock().unwrap_or_else(|e| e.into_inner());
    if run.is_none() {
        let dir = {
            let mut next = NEXT_DIR.lock().unwrap_or_else(|e| e.into_inner());
            *next = -*next;
            *next
        };
        *run = Some((TICKS.load(Ordering::Relaxed), dir));
    }
}

/// Every rendered frame: the banking and the dodge's roll, nose dip and
/// side lean, added to the frame's camera shake. Horizon bounds each axis
/// at 10 degrees, so the curves keep inside that and let it scale them.
pub(super) fn shake(partial: f32, shake: &mut crate::game::native_hooks::Shake) {
    let _ = partial;
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let n = TICKS.load(Ordering::Relaxed);

    // Banking: lean into the turn, eased, while gliding and moving.
    let mut banked = BANKED.lock().unwrap_or_else(|e| e.into_inner());
    let mut bank = 0.0;
    if GLIDING.load(Ordering::Relaxed) {
        let turn = *TURN.lock().unwrap_or_else(|e| e.into_inner());
        let target = (turn * bank_factor(BANK.load(Ordering::Relaxed)) * 2.2).clamp(-10.0, 10.0);
        bank += target;
    }
    *banked += (bank - *banked) * 0.18;
    let banked = *banked;

    // The dodge: a hard lean, a nose dip and a side swing, in and out on a
    // sine, direction alternating. Ended by the clock.
    let mut dodge_roll = 0.0;
    let mut dodge_pitch = 0.0;
    let mut dodge_side = 0.0;
    let run = {
        let mut run = DODGE_RUN.lock().unwrap_or_else(|e| e.into_inner());
        match *run {
            Some((start, dir)) => {
                let elapsed = n.saturating_sub(start) as f32 + partial.clamp(0.0, 1.0);
                let total = dodge_ticks(DODGE.load(Ordering::Relaxed)) as f32;
                if elapsed >= total {
                    *run = None;
                    None
                } else {
                    let t = (elapsed / total).clamp(0.0, 1.0);
                    let swing = (core::f32::consts::PI * t).sin();
                    let strength = match DODGE.load(Ordering::Relaxed) {
                        1 => 0.6,
                        3 => 1.0,
                        _ => 0.85,
                    };
                    dodge_roll = dir as f32 * 10.0 * swing * strength;
                    dodge_pitch = -7.0 * swing * strength;
                    dodge_side = dir as f32 * 0.4 * swing * strength;
                    Some(())
                }
            }
            None => None,
        }
    };
    let _ = run;

    let roll = (banked + dodge_roll).clamp(-10.0, 10.0);
    let pitch = dodge_pitch.clamp(-10.0, 10.0);
    if roll.abs() > 0.01 {
        shake.roll += roll;
    }
    if pitch.abs() > 0.01 {
        shake.pitch += pitch;
    }
    if dodge_side.abs() > 0.01 {
        shake.offset[0] += dodge_side.clamp(-0.5, 0.5);
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Bay elytra kiểu máy bay: tự động nghiêng người khi rẽ (banking), và \
         lăn né mạnh mẽ — nghiêng hết cỡ, chúc mũi, lệch ngang — khi nhảy đúp \
         trong lúc bay hoặc bấm phím Roll. Engine Horizon giới hạn góc lăn \
         camera ở ±10°, nên đây là nghiêng máy bay thực tế chứ không phải lăn \
         tròn 360°. Bản viết lại sạch của cảm giác bay của Do a Barrel Roll."
    } else {
        "Fly your elytra like a plane: lean into turns (banking) and do a \
         roll dodge — a hard lean, a nose dip and a side swing — by \
         double-tapping jump in flight or pressing the Roll key. Horizon \
         bounds the camera roll at 10 degrees, so this is realistic plane \
         banking rather than a full 360-degree roll. A clean-room port of \
         Do a Barrel Roll's flight feel."
    };
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{NAME} {VERSION}"),
        description: description.into(),
        keys: vec![[
            "roll".into(),
            if vietnamese() { "Phím lăn né" } else { "Roll dodge key" }.into(),
            "key.keyboard.r".into(),
        ]],
    });
}

pub(super) fn page(game: &Game<'_>, mod_id: &str, labels: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    let vi = vietnamese();
    let bank = match BANK.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        1 => if vi { "Nhẹ" } else { "Light" },
        3 => if vi { "Mạnh" } else { "Hard" },
        _ => if vi { "Vừa" } else { "Normal" },
    };
    let dodge = match DODGE.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        1 => if vi { "Nhẹ" } else { "Light" },
        3 => if vi { "Mạnh" } else { "Hard" },
        _ => if vi { "Vừa" } else { "Normal" },
    };
    let (dtap, on) = (DTAP.load(Ordering::Relaxed), ON.load(Ordering::Relaxed));
    if vi {
        labels.push(format!("Banking (nghiêng khi rẽ): {bank}"));
        labels.push(format!("Lăn né: {dodge}"));
        labels.push(format!("Nhảy đúp để lăn: {}", if dtap { "BẬT" } else { "TẮT" }));
        labels.push(format!("Bật: {}", if on { "BẬT" } else { "TẮT" }));
    } else {
        labels.push(format!("Banking: {bank}"));
        labels.push(format!("Roll dodge: {dodge}"));
        labels.push(format!("Double-tap jump: {}", if dtap { "ON" } else { "OFF" }));
        labels.push(format!("On: {}", if on { "ON" } else { "OFF" }));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => BANK.store((BANK.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        1 => DODGE.store((DODGE.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        2 => DTAP.store(!DTAP.load(Ordering::Relaxed), Ordering::Relaxed),
        3 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
