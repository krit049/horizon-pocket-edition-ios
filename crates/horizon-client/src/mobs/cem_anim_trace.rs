//! Optional, local-only player trace. Never block the render thread on disk I/O.
use super::{Animation, Frame, Mob, State, SLOTS};
use std::{cell::Cell, io::Write, sync::{OnceLock, mpsc::{SyncSender, sync_channel}}, time::Instant};

static TRACE: OnceLock<(Instant, SyncSender<String>)> = OnceLock::new();
const LIMIT: u64 = 2 * 1024 * 1024;

pub fn start(home: &std::path::Path) {
    let dir = home.join("logs/FA");
    if !dir.is_dir() || dir.join(".disabled").exists() || TRACE.get().is_some() { return; }
    let (tx, rx) = sync_channel::<String>(128);
    let result = std::thread::Builder::new().name("FA trace".into()).spawn(move || {
        let path = dir.join("animation.log");
        let mut size = 0;
        let mut file = None;
        for line in rx {
            if size + line.len() as u64 + 1 > LIMIT { file = None; }
            if file.is_none() {
                if path.exists() && std::fs::rename(&path, dir.join("previous.log")).is_err() { break; }
                let Ok(f) = std::fs::File::create_new(&path) else { break };
                file = Some(f);
                size = 0;
            }
            if let Some(f) = &mut file && writeln!(f, "{line}").is_err() { break; }
            size += line.len() as u64 + 1;
        }
    });
    if result.is_ok() && TRACE.set((Instant::now(), tx)).is_ok() {
        emit("START local player CEM; time=ms; limb rotations=radians".into());
    }
}

pub(super) fn frame_gap(raw: f32) {
    emit(format!("WARN=frame_gap raw_ms={:.2}",raw*1000.));
}

fn emit(line: String) {
    if let Some((start, tx)) = TRACE.get() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static LOST: AtomicU64 = AtomicU64::new(0);
        let lost = LOST.swap(0, Ordering::Relaxed);
        let mut msg = format!("{} {line}", start.elapsed().as_millis());
        if lost != 0 { msg.push_str(&format!(" dropped={lost}")); }
        if tx.try_send(msg).is_err() { LOST.fetch_add(lost + 1, Ordering::Relaxed); }
    }
}

pub(super) fn enabled() -> bool { TRACE.get().is_some() }

pub(super) fn compile_event(model: &str, kind: &str, detail: &str) {
    if enabled() && model.contains("player") {
        let clean = |s: &str| s.chars().filter(|c| c.is_ascii_graphic()).take(96).collect::<String>();
        emit(format!("{} {} {}", clean(model), kind, clean(detail)));
    }
}

thread_local! {
    static LAST: Cell<Option<(u32,u16,Instant)>> = const { Cell::new(None) };
    static BAD: Cell<Option<u32>> = const { Cell::new(None) };
}

pub(super) fn invalid(counter: u32, step: usize, slot: u32) {
    if enabled() && BAD.replace(Some(counter)) != Some(counter) {
        emit(format!("NONFINITE frame={counter} expression={step} slot={slot} retained_previous_value"));
    }
}

pub(super) fn sample(anim: &Animation, m: &Mob, s: &State, frame: &Frame) {
    let flags = [m.on_ground, m.extra.local_jump_input.unwrap_or(false), m.extra.sprinting,
        m.extra.creative_flight, m.extra.fall_flying, m.extra.swing_right_arm == Some(true),
        m.extra.swing_right_arm == Some(false), m.extra.using_item > 0, frame.paused];
    let bits = flags.iter().enumerate().fold(0u16, |v,(i,b)| v | (u16::from(*b)<<i));
    let now = Instant::now();
    let interval = if s.swing > 0. || m.extra.swing_right_arm.is_some() { 50 } else { 200 };
    if let Some((prev,old,at)) = LAST.get() && (prev == frame.frame_counter ||
        (old == bits && now.duration_since(at).as_millis() < interval)) { return; }
    LAST.set(Some((frame.frame_counter,bits,now)));
    let [ground,jump,sprint,fly,glide,right,left,using,paused] = flags;
    let mut line = format!("frame={} dt_ms={:.1} ground={ground} jump={jump} sprint={sprint} creative={fly} elytra={glide} right={right} left={left} use={using} paused={paused} vy={:.3} walk={:.3} swing={:.3}",frame.frame_counter,frame.frame_time*1000.,m.velocity.y,s.speed,s.swing);
    SLOTS.with_borrow(|slots| {
        use std::fmt::Write;
        for (name, idx) in &anim.trace_vars {
            let _ = write!(line," {name}={:.3}",slots[*idx as usize]);
        }
        for part in &anim.parts {
            if matches!(part.name.as_str(),"right_arm"|"left_arm"|"right_leg"|"left_leg"|"body") {
                let i = part.base as usize + 3;
                let _ = write!(line," {}=({:.2},{:.2},{:.2})",part.name,slots[i],slots[i+1],slots[i+2]);
            }
        }
    });
    if fly && glide { line.push_str(" WARN=flight_overlap"); }
    if s.swing > 0. && !right && !left { line.push_str(" hand_source=main_fallback"); }
    emit(line);
}

/// Sample final first-person poses even when no custom entity model is installed.
pub fn hand_pose(off: bool, swing: f32, equip: f32, pose: [f32; 7], native: bool) {
    if !enabled() { return; }
    thread_local! {
        static HANDS: Cell<[Option<Instant>; 2]> = const { Cell::new([None; 2]) };
    }
    let mut last = HANDS.get();
    let slot = usize::from(off);
    let now = Instant::now();
    if last[slot].is_some_and(|t| now.duration_since(t).as_millis() < if swing > 0. {16} else {100}) { return; }
    last[slot] = Some(now);
    HANDS.set(last);
    let side = if off { "off" } else { "main" };
    let flag = if pose.iter().all(|v| v.is_finite()) { "" } else { " WARN=nonfinite" };
    emit(format!("hand={side} swing={swing:.3} equip={equip:.3} native_pose={native} xyz_deg_scale={pose:.3?}{flag}"));
}
