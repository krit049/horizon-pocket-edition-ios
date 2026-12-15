//! Local player motion from an optional, user-supplied SPA archive. Data only.
use super::{Mob, anim::{Poses, State}};
use glam::{EulerRot, Quat};
use std::{cell::RefCell, io::Read, path::Path, sync::OnceLock};

const PARTS: [&str; 4] = ["right_leg", "left_leg", "right_arm", "left_arm"];
const NAMES: [&str; 16] = ["idle", "walking", "running", "sneak_idle", "sneak_walk",
    "jump_first", "jump_second", "falling", "land", "walk_back", "walk_left", "walk_right",
    "climbing_idle", "climbing", "eating", "drinking"];
struct Clip {
    tracks: Vec<Vec<(f32, Quat)>>,
    end: f32,
    fps: f32,
    repeat: bool,
}
static CLIPS: OnceLock<Vec<Clip>> = OnceLock::new();

fn parse(bytes: &[u8], action: bool) -> Option<Clip> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if v["format"] != "spa_clip/1" || v["space"] != "torso_chain_v1" { return None; }
    let fps = v["fps"].as_f64()? as f32;
    let end = v["end"].as_f64()? as f32;
    if !(1.0..=240.0).contains(&fps) || !(1.0..=10000.0).contains(&end) { return None; }
    let mut tracks = Vec::new();
    for part in PARTS.into_iter().chain(["spine"]) {
        if action && part != "right_arm" { continue; }
        let bones = if part == "spine" { ["body".to_owned(), "torso".to_owned()] }
            else { [part.to_owned(), format!("{part}_lower")] };
        for name in bones {
            let keys = v["bones"][name.as_str()]["rotation"].as_array()?;
            if keys.is_empty() || keys.len() > 2048 { return None; }
            let mut track = Vec::with_capacity(keys.len());
            let mut last = -1.0;
            for key in keys {
                let [t,w,x,y,z]: [f32;5] = serde_json::from_value(key.clone()).ok()?;
                let q = Quat::from_xyzw(x,y,z,w);
                if !(0.0..=end).contains(&t) || t <= last || !(0.5..=1.5).contains(&q.length_squared()) { return None; }
                last = t;
                track.push((t,q.normalize()));
            }
            tracks.push(track);
        }
    }
    Some(Clip { tracks, fps, end, repeat: v["loop"].as_bool()? })
}

fn read(path: &Path) -> Option<Vec<Clip>> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 16 << 20 { return None; }
    let mut jar = zip::ZipArchive::new(file).ok()?;
    NAMES.iter().map(|name| {
        let entry = jar.by_name(&format!("assets/spa_packs/spa/bent/{name}.json")).ok()?;
        let mut data = Vec::new();
        entry.take(524289).read_to_end(&mut data).ok()?;
        if data.len() > 524288 { return None; }
        parse(&data, matches!(*name, "eating" | "drinking"))
    }).collect()
}

pub fn valid_archive(path: &Path) -> bool { read(path).is_some() }

pub fn load(home: &Path) {
    let path = home.join("animations/smooth.jar");
    if !path.is_file() || CLIPS.get().is_some() { return; }
    if let Some(clips) = read(&path) {
        let _ = CLIPS.set(clips);
        log::info!("SPA: loaded local player locomotion");
    } else { log::warn!("SPA: unsupported smooth.jar, retaining default motion"); }
}

fn sample(track: &[(f32, Quat)], t: f32) -> Quat {
    let i = track.partition_point(|k| k.0 < t);
    if i == 0 { return track[0].1; }
    let (a, from) = track[i-1];
    let Some(&(b,to)) = track.get(i) else { return from };
    from.slerp(to, (t-a)/(b-a))
}

#[derive(Default)]
struct Motion {
    last: Option<f32>,
    index: usize,
    elapsed: f32,
    airborne: bool,
    alternate: bool,
    rotations: [Quat;4],
    lower: [Quat;4],
    spine: [Quat;2],
    lean: f32,
    lateral: f32,
    arm_blend: [f32; 2],
}
thread_local! { static MOTION: RefCell<Motion> = RefCell::new(Motion::default()); }

fn direction(yaw: f32, x: f32, z: f32, previous: usize) -> usize {
    let (sin,cos) = yaw.to_radians().sin_cos();
    let forward = z*cos - x*sin;
    let left = x*cos + z*sin;
    if forward.abs() + left.abs() < 0.005 { return 1; }
    // Hysteresis keeps diagonal joystick input from restarting the clip.
    let threshold = if matches!(previous, 10 | 11) { 0.8 } else { 1.2 };
    if left.abs() > forward.abs() * threshold {
        if left > 0.0 { 10 } else { 11 }
    } else if forward < 0.0 { 9 } else { 1 }
}

pub(super) fn apply(m: &Mob, s: &State, poses: &mut Poses) {
    let Some(clips) = CLIPS.get() else { return };
    if m.extra.local_jump_input.is_none() || m.emote.is_some() || m.skin_3d.is_some() { return; }
    if !s.age.is_finite() || !s.speed.is_finite() || !s.pos.is_finite()
        || m.extra.fall_flying || m.extra.creative_flight
        || m.extra.passenger || m.extra.auto_spin_attack || m.fluids.in_water || m.fluids.in_lava
        || m.extra.swim.amount(s.partial) > 0.0 || m.extra.avatar_pose == crate::pose::Pose::Sleeping {
        MOTION.with_borrow_mut(|motion| *motion = Motion::default());
        return;
    }
    poses.save_before_motion();
    MOTION.with_borrow_mut(|motion| {
        let dt = motion.last.map_or(1.0, |last| (s.age-last)/20.0);
        if !(0.0..=0.5).contains(&dt) { *motion = Motion::default(); }
        let reset = motion.last.is_none();
        if reset || dt > 0.0 {
            motion.last = Some(s.age);
            let next = if m.climbing {
                if m.velocity.y.abs() > 0.01 { 13 } else { 12 }
            } else if !m.on_ground {
                if !motion.airborne { motion.alternate = !motion.alternate; }
                if m.velocity.y > 0.0 { 5 + usize::from(motion.alternate) } else { 7 }
            } else if motion.airborne || (motion.index == 8 && motion.elapsed < 0.18) { 8 }
            else if m.extra.crouching { 3 + usize::from(s.speed > 0.05) }
            else if s.speed < 0.05 { 0 } else if m.extra.sprinting { 2 } else {
                direction(m.body_yaw, m.velocity.x as f32, m.velocity.z as f32, motion.index)
            };
            motion.airborne = !m.on_ground && !m.climbing;
            motion.elapsed = if !reset && (motion.index == next || (matches!(motion.index, 1 | 9..=11) && matches!(next, 1 | 9..=11))) { motion.elapsed + dt } else { 0.0 };
            motion.index = next;
            let clip = &clips[next];
            let t = motion.elapsed * clip.fps;
            let t = if clip.repeat { t % clip.end } else { t.min(clip.end) };
            let t = if next == 13 && m.velocity.y < 0.0 { clip.end - t } else { t };
            let weight = if reset { 1.0 } else { 1.0 - (-18.0 * dt).exp() };
            // New procedural moves, independent of any legacy movement clips.
            // Spring into a sprint, absorb landing, counterbalance the stride.
            let impact = if next == 8 { (motion.elapsed * std::f32::consts::PI / 0.18).sin().max(0.) } else { 0. };
            let lean = match next { 2 => 0.14, 1 => 0.045, 5 | 6 => 0.08, 8 => impact * 0.19, _ => 0. };
            let sway = if matches!(next, 1 | 2 | 4) {
                (s.pos * 0.6662).sin() * s.speed.clamp(0.,1.) * 0.045
            } else { 0. };
            motion.lean += (lean - motion.lean) * weight;
            let bank = match next { 10 => -0.075, 11 => 0.075, _ => 0.0 };
            motion.lateral += (sway + bank - motion.lateral) * weight;
            for (i, pair) in clip.tracks[..8].chunks_exact(2).enumerate() {
                motion.rotations[i] = motion.rotations[i].slerp(sample(&pair[0],t), weight).normalize();
                motion.lower[i] = motion.lower[i].slerp(sample(&pair[1],t), weight).normalize();
            }
            for (rot, track) in motion.spine.iter_mut().zip(&clip.tracks[8..]) {
                *rot = rot.slerp(sample(track,t), weight).normalize();
            }
        }
        let mut bends = [0.;5];
        if m.extra.using_item == 0 && s.swing <= 0.0 {
            let body = poses.get("body");
            let (roll,yaw,pitch) = (motion.spine[0]*motion.spine[1]).to_euler(EulerRot::ZYX);
            let flex = (-motion.spine[1].to_euler(EulerRot::ZYX).2).clamp(-0.55,0.55);
            // The body origin is at the neck. Counter-rotate below the waist,
            // keeping the pelvis in place and carrying the shoulders with it.
            bends[4] = -flex;
            let offset = glam::Vec3::Y*6. - glam::Quat::from_rotation_x(flex)*glam::Vec3::Y*6.;
            body[3] += motion.lean - pitch.clamp(-0.65,0.65);
            body[4] -= yaw.clamp(-0.45,0.45);
            body[5] += motion.lateral + roll.clamp(-0.35,0.35);
            for name in ["body", "head", "left_arm", "right_arm"] {
                if poses.pose_of(name).is_some() {
                    let part = poses.get(name);
                    part[1] += offset.y;
                    part[2] += offset.z;
                }
            }
        }
        use horizon_core::use_animation::UseAnimation;
        let eating = match m.extra.use_animation {
            UseAnimation::Eat => Some(14),
            UseAnimation::Drink => Some(15),
            _ => None,
        };
        let active_left = m.main_arm_left() != m.extra.using_off_hand;
        for (i, part) in PARTS.iter().enumerate() {
            let mut rotation = motion.rotations[i];
            let mut lower = motion.lower[i];
            if i >= 2 {
                let left = i == 3;
                let held = if left == m.main_arm_left() { m.extra.main_hand_id() } else { m.extra.off_hand_id() };
                // Keep both arms available to coordinated native actions (bow, shield, attack).
                if s.swing > 0.0 || m.extra.swing_right_arm.is_some() {
                    motion.arm_blend[i-2] = 0.0;
                    continue;
                }
                if m.extra.using_item > 0 {
                    let Some(index) = eating else { motion.arm_blend[i-2] = 0.0; continue };
                    if active_left == left {
                        let clip = &clips[index];
                        let t = ((m.extra.using_item as f32 - 1.0 + s.partial) * clip.fps / 20.) % clip.end;
                        rotation = sample(&clip.tracks[0],t);
                        lower = sample(&clip.tracks[1],t);
                        if left { rotation = Quat::from_xyzw(rotation.x,-rotation.y,-rotation.z,rotation.w); }
                    } else if held.is_some() { continue; }
                } else if held.is_some() {
                    motion.arm_blend[i-2] = 0.0;
                    continue;
                }
                let blend = &mut motion.arm_blend[i-2];
                if reset { *blend = 1.0; } else if dt > 0.0 { *blend += (1.0-*blend)*(1.0-(-20.0*dt).exp()); }
                let pose = poses.get(part);
                let base = Quat::from_euler(EulerRot::ZYX, pose[5], -pose[4], -pose[3]);
                rotation = base.slerp(rotation,*blend);
                lower = Quat::IDENTITY.slerp(lower,*blend);
            }
            if rotation.is_finite() && lower.is_finite() {
                bends[i] = (-lower.to_euler(EulerRot::ZYX).2).clamp(-1.8,1.8);
                let (z,y,x) = rotation.to_euler(EulerRot::ZYX);
                poses.get(part)[3..6].copy_from_slice(&[-x,-y,z]);
            }
        }
        poses.set_joints(bends);
    });
}

#[cfg(test)]
#[test]
fn movement_tracks_body_and_keeps_diagonal_phase() {
    assert_eq!(direction(0., 0., -1., 1), 9);
    assert_eq!(direction(90., 0., 1., 1), 10);
    assert_eq!(direction(0., -1., 0., 1), 11);
    assert_eq!(direction(0., 1., 1., 10), 10);
    assert_eq!(direction(0., 1., 1., 1), 1);
}
