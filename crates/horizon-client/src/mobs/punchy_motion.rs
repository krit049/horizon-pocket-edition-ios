//! Data-only player hand adapter. Never execute an archive's mixins.
use glam::Vec3;
use std::{io::Read, path::Path, sync::OnceLock};

type Track = Vec<(f32, Vec3)>;
struct Action { rotation: Track, position: Track, duration: f32 }
static ACTIONS: OnceLock<[Action; 3]> = OnceLock::new();

fn track(json: &serde_json::Value) -> Option<Track> {
    let map = json.as_object()?;
    if !(2..=256).contains(&map.len()) { return None; }
    let mut keys = Vec::with_capacity(map.len());
    for (time, value) in map {
        let time = time.parse::<f32>().ok()?;
        let xyz: [f32;3] = serde_json::from_value(value.get("post").unwrap_or(value).clone()).ok()?;
        let v = Vec3::from_array(xyz);
        if !(0.0..=30.0).contains(&time) || !v.is_finite() || v.abs().max_element() > 720.0 { return None; }
        keys.push((time,v));
    }
    keys.sort_by(|a,b| a.0.total_cmp(&b.0));
    Some(keys)
}
fn read(path: &Path) -> Option<[Action;3]> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 8 << 20 { return None; }
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let entry = zip.by_name("native-mods/punchy/mixins/punchy/engine/data/animations.json").ok()?;
    let mut bytes = Vec::new();
    entry.take(3_000_001).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 3_000_000 { return None; }
    let root: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let clip = |name: &str| {
        let c = &root["animations"][name];
        let arm = &c["bones"]["right_arm"];
        let duration = c["animation_length"].as_f64()? as f32;
        if !(0.01..=30.).contains(&duration) { return None; }
        Some(Action { rotation: track(&arm["rotation"])?, position: track(&arm["position"])?, duration })
    };
    Some([clip("new_punch_attack")?, clip("attack_1")?, clip("new_punch_loop")?])
}
pub fn valid_archive(path: &Path) -> bool { read(path).is_some() }

pub fn load(home: &Path) {
    let file = home.join("animations/punchy-code.hnmod");
    if !file.is_file() || ACTIONS.get().is_some() { return; }
    if let Some(actions) = read(&file) {
        let _ = ACTIONS.set(actions);
        log::info!("Punchy: hand tracks ready");
    } else { log::warn!("Punchy: invalid hand tracks, retaining standard swing"); }
}
fn sample(keys: &Track, time: f32) -> Vec3 {
    let i = keys.partition_point(|k| k.0 < time);
    if i == 0 { return keys[0].1; }
    let (start, a) = keys[i-1];
    let Some(&(end,b)) = keys.get(i) else { return a };
    a.lerp(b, (time-start)/(end-start))
}

/// Translation in view units and angles in degrees. Fade at both ends so
/// releasing mining mid-loop does not leave the wrist at the last key.
pub fn swing(t: f32, left: bool, armed: bool, mining: bool) -> Option<([f32;3],[f32;3])> {
    let action = &ACTIONS.get()?[if mining { 2 } else { usize::from(armed) }];
    let time = t.clamp(0.,1.) * action.duration;
    let side = if left { -1. } else { 1. };
    let fade = (t.min(1.-t) * 10.).clamp(0.,1.);
    let pos = sample(&action.position,time) * Vec3::new(side,1.,1.) * (fade / 96.);
    let rot = sample(&action.rotation,time) * Vec3::new(-1.,side,side) * (fade * 0.24);
    Some((pos.clamp(Vec3::splat(-0.14),Vec3::splat(0.14)).to_array(),
        rot.clamp(Vec3::splat(-24.),Vec3::splat(24.)).to_array()))
}
