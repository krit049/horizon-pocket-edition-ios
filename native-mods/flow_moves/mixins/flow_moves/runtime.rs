// Flow Moves: numeric Bedrock animation reader for the local Horizon player.
// No bundled clips, scripts, expression evaluation or archive extraction.
use crate::game::Game;
use horizon_client::mobs::anim::BodyPose;
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, fs::File, io::Read, path::Path, sync::Arc};
pub const ID: &str = "flow_moves";
pub const MENU_KEY: &str = "key.keyboard.left.bracket";
const FILES: &[&str] = &[
    "player-general",
    "player-old-general",
    "actions-old-keybinds",
    "events-falling",
    "events-player-swimming",
    "events-old-elytra",
    "outdated-non-named",
    "emotes-dances",
    "events-player-crawl",
    "events-player-turn",
    "actions-general-item",
    "actions-tool-pickaxe",
    "actions-tool-shovel",
    "actions-tool-axe",
];
const SELECT: &[&str] = &[
    "idle",
    "run_start_left",
    "run_start_right",
    "stop_running",
    "hoprunning_left",
    "hoprunning_right",
    "crawling_backward",
    "crawling_leftward",
    "crawling_rightward",
    "sf_add",
    "nf_add",
    "normal_forward",
    "slow_forward",
    "sprint_add",
    "sidestep_left",
    "sidestep_right",
    "jumping",
    "jump-landing",
    "sneaking",
    "free_fall",
    "swimming_vertical",
    "swimming_underwater",
    "swimming_overwater",
    "elytra_loop",
    "creative_fly_pose",
    "shuuba_dance",
    "butt_wiggle",
    "crawling_forward",
    "step_left",
    "step_right",
    "eat_right",
    "eat_left",
    "drink_right",
    "drink_left",
    "pickaxe_mining_right",
    "pickaxe_mining_left",
    "axe_mining_right",
    "axe_mining_left",
    "shovel_mining_right",
    "shovel_mining_left",
    "mine_left",
    "mine_right",
];
type V = [f32; 3];
type Track = Vec<(f32, V)>;
type Body = [[f32; 9]; 6];
#[derive(Default, Debug)]
struct Bone {
    r: Track,
    p: Track,
}
#[derive(Debug)]
struct Clip {
    duration: f32,
    bones: [Bone; 7],
}
type Library = HashMap<String, Arc<Clip>>;
fn vector(v: &Value) -> Option<V> {
    let v = v.get("post").or_else(|| v.get("pre")).unwrap_or(v).as_array()?;
    let mut a = [0.; 3];
    for (i, x) in a.iter_mut().enumerate() {
        *x = v.get(i)?.as_f64()? as f32;
        if !x.is_finite() || x.abs() > 3600.0 {
            return None;
        }
    }
    Some(a)
}
fn track(val: &Value) -> Track {
    if let Some(v) = vector(val) {
        return vec![(0., v)];
    }
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    let mut t: Track = obj
        .iter()
        .take(2048)
        .filter_map(|(s, v)| {
            let k = s.parse::<f32>().ok()?;
            (0.0..=120.).contains(&k).then_some((k, vector(v)?))
        })
        .collect();
    t.sort_by(|a, b| a.0.total_cmp(&b.0));
    t.dedup_by(|a, b| a.0 == b.0);
    t
}
fn sample(keys: &Track, t: f32) -> Option<V> {
    let n = keys.partition_point(|k| k.0 <= t);
    if n == 0 {
        return keys.first().map(|v| v.1);
    }
    let (a, v) = keys[n - 1];
    let Some(&(b, w)) = keys.get(n) else {
        return Some(v);
    };
    let k = (t - a) / (b - a);
    Some(std::array::from_fn(|i| v[i] + (w[i] - v[i]) * k))
}
fn clip(v: &Value) -> Option<Clip> {
    let src = v.get("bones")?.as_object()?;
    let bones = [
        "head",
        "body",
        "right_arm",
        "left_arm",
        "right_leg",
        "left_leg",
        "root",
    ]
    .map(|name| {
        let Some(b) = src
            .get(name)
            .or_else(|| if name == "body" { src.get("waist") } else { None })
        else {
            return Bone::default();
        };
        Bone {
            r: track(&b["rotation"]),
            p: track(&b["position"]),
        }
    });
    if !bones[..6].iter().any(|b| !b.r.is_empty() || !b.p.is_empty()) {
        return None;
    }
    let duration = v["animation_length"].as_f64().unwrap_or(1.).clamp(0.01, 120.) as f32;
    Some(Clip { bones, duration })
}
fn load(path: &Path) -> Result<Library, String> {
    let f = File::open(path).map_err(|_| "Missing resourcepacks/Fluid-Foolish.zip")?;
    if f.metadata().map_err(|_| "Cannot stat pack")?.len() > 32 * 1024 * 1024 {
        return Err("ZIP exceeds 32 MiB".into());
    }
    let mut zip = zip::ZipArchive::new(f).map_err(|_| "Invalid ZIP")?;
    let mut lib = Library::new();
    for file in FILES {
        let path = format!("assets/punchy_moves/animations/creator/{file}.animation.json");
        let Ok(entry) = zip.by_name(&path) else { continue };
        let mut buf = Vec::new();
        entry
            .take(524289)
            .read_to_end(&mut buf)
            .map_err(|_| "Unreadable clip")?;
        if buf.len() > 524288 {
            return Err("Animation JSON exceeds 512 KiB".into());
        }
        let root: Value = serde_json::from_slice(&buf).map_err(|_| format!("Invalid JSON: {file}"))?;
        for &name in SELECT {
            if let Some(c) = clip(&root["animations"][name]) {
                lib.insert(name.to_owned(), Arc::new(c));
            }
        }
    }
    if !lib.contains_key("idle") || !lib.contains_key("normal_forward") {
        return Err("Expected Fluid & Foolish 1.0.1, unmodified ZIP".into());
    }
    Ok(lib)
}
fn pack() -> Result<Library, String> {
    let dir = Game::game_dir().join("resourcepacks");
    let path = dir.join("Fluid-Foolish.zip");
    if path.is_file() {
        return load(&path);
    }
    let original = dir.join("Fluid & Foolish 1.0.1.zip");
    if original.is_file() {
        return load(&original);
    }
    // Also recognize renamed downloads without unpacking them.
    if let Ok(files) = std::fs::read_dir(&dir) {
        let mut files: Vec<_> = files
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                n.ends_with(".zip") && n.contains("fluid") && n.contains("foolish")
            })
            .collect();
        files.sort();
        for path in files.into_iter().take(4) {
            if let Ok(lib) = load(&path) {
                return Ok(lib);
            }
        }
    }
    Err("Missing resourcepacks/Fluid-Foolish.zip".into())
}
// Single-shot transitions must follow the duration in the resource pack.
fn transition_ticks(duration: Option<f32>, fallback: f32) -> f32 {
    duration.filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| (v * 20.0).clamp(1.0, 40.0))
        .unwrap_or(fallback)
}

// Once a jump starts, do not cut it short merely because downward velocity
// passed a threshold. Landing and flight states still take precedence.
fn keep_air_clip(name: &str, age: f32, start: f32, duration: f32) -> bool {
    matches!(name, "jumping" | "hoprunning_left" | "hoprunning_right")
        && age >= start && (age - start) < duration * 20.0
}

#[derive(Debug, Clone)]
struct Layer {
    clip: Arc<Clip>,
    start: f32,
    rate: f32,
    once: bool,
    // Elytra's small limb offsets layer over the vanilla gliding posture.
    additive_base: bool,
}
impl Layer {
    fn apply(&self, age: f32, rest: &Body, out: &mut Body, weight: f32, add: bool, arms_free: bool) {
        let elapsed = ((age - self.start) * self.rate / 20.).max(0.);
        let t = if self.once {
            elapsed.min(self.clip.duration)
        } else {
            elapsed.rem_euclid(self.clip.duration)
        };
        let root = sample(&self.clip.bones[6].p, t).unwrap_or([0.; 3]);
        let tilt = sample(&self.clip.bones[6].r, t)
            .unwrap_or_default()
            .map(|a| a.clamp(-28., 28.));
        for i in 0..6 {
            if arms_free && (i == 2 || i == 3) {
                continue;
            }
            let b = &self.clip.bones[i];
            let r = sample(&b.r, t);
            let p = sample(&b.p, t);
            for j in 0..3 {
                if let Some(rot) = r {
                    let delta = rot[j].to_radians() * [-1., -1., 1.][j];
                    let base = if add || i == 0 {
                        out[i][j + 3]
                    } else {
                        rest[i][j + 3]
                    };
                    let diff = base + delta - out[i][j + 3];
                    out[i][j + 3] += weight * diff.sin().atan2(diff.cos());
                }
                if (!add || self.additive_base) && i != 0 {
                    out[i][j + 3] += weight * tilt[j].to_radians() * [-1., -1., 1.][j];
                }
                let offset = (root[j] + p.unwrap_or_default()[j]).clamp(-6., 6.) * [1., -1., 1.][j];
                if p.is_some() || root[j] != 0. {
                    let base = if add { out[i][j] } else { rest[i][j] };
                    out[i][j] += weight * (base + offset - out[i][j]);
                }
            }
        }
    }
}
// Blend rotations across the shortest angular arc instead of spinning at +/-PI.
fn blend_pose_value(before: f32, after: f32, weight: f32, rotation: bool) -> f32 {
    let difference = after - before;
    before + weight * if rotation { difference.sin().atan2(difference.cos()) } else { difference }
}

#[derive(Debug)]
struct Motion {
    // Playback rate retimes Layer.start; the crossfade needs its own clock.
    blend_at: f32,
    main: Layer,
    prev: Option<Layer>,
    overlay: Option<Layer>,
    arms_free: bool,
    gain: f32,
}
impl BodyPose for Motion {
    fn pose(&self, age: f32, rest: &Body, poses: &mut Body) -> bool {
        let fade = ((age - self.blend_at) / 4.).clamp(0., 1.);
        let mut before = *poses;
        if let Some(last) = &self.prev {
            last.apply(age, rest, &mut before, self.gain, last.additive_base, self.arms_free);
        }
        self.main
            .apply(age, rest, poses, self.gain, self.main.additive_base, self.arms_free);
        if let Some(extra) = &self.overlay {
            extra.apply(age, rest, poses, self.gain, true, false);
        }
        for i in 0..6 {
            for j in 0..6 {
                poses[i][j] = blend_pose_value(before[i][j], poses[i][j], fade, j >= 3);
            }
        }
        true
    }
}
#[derive(Default)]
struct State {
    lib: Option<Result<Library, String>>,
    name: &'static str,
    last: Option<Layer>,
    current: Option<Layer>,
    blend_at: f32,
    action: String,
    action_at: f32,
    dance: u8,
    ground: Option<bool>,
    sprint: bool,
    transition: Option<(&'static str, f32)>,
    warned: bool,
    landing: f32,
    yaw: Option<f32>,
    camera: f32,
    fov: f32,
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
fn number(g: &Game<'_>, key: &str, def: usize, n: usize) -> usize {
    g.native_setting(ID, key)
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v < n)
        .unwrap_or(def)
}
const SETTINGS: [(&str, &str, usize, &[&str]); 7] = [
    ("motion", "Pack animation", 1, &["OFF", "ON"]),
    ("strength", "Pose blend", 2, &["50%", "80%", "100%"]),
    (
        "distance",
        "Third person distance",
        2,
        &["75%", "90%", "100%", "125%", "150%"],
    ),
    ("dynamic", "Dynamic framing", 1, &["OFF", "ON"]),
    ("fov", "FOV offset", 1, &["-5", "0", "+5", "+10"]),
    ("camera_side", "Camera side offset", 2, &["-0.50", "-0.25", "0", "+0.25", "+0.50"]),
    ("camera_height", "Camera height offset", 2, &["-0.50", "-0.25", "0", "+0.25", "+0.50"]),
];
fn option(g: &Game<'_>, i: usize) -> usize {
    let (key, _, def, choices) = SETTINGS[i];
    number(g, key, def, choices.len())
}
pub fn menu(g: &Game<'_>, buttons: &mut Vec<String>) {
    for (i, (_, label, _, choices)) in SETTINGS.iter().enumerate() {
        buttons.push(format!("{label}: {}", choices[option(g, i)]));
    }
    buttons.push(format!("Reload ZIP: {}", status()));
    for s in ["Cycle view", "Dance 1", "Dance 2", "Stop dance"] {
        buttons.push(s.to_owned());
    }
}
fn status() -> String {
    STATE.with(|s| match &s.borrow().lib {
        None => "Not loaded".into(),
        Some(Ok(lib)) => format!("{} clips", lib.len()),
        Some(Err(e)) => e.clone(),
    })
}
fn reload() {
    let data = pack();
    STATE.with(|s| {
        *s.borrow_mut() = State {
            lib: Some(data),
            ..Default::default()
        }
    });
}
fn dance(g: &mut Game<'_>, which: u8) {
    if which > 0 {
        if option(g, 0) == 0 {
            g.native_chat("Enable Pack animation in /moves first");
            return;
        }
        if STATE.with(|s| s.borrow().lib.is_none()) {
            reload();
        }
        if STATE.with(|s| {
            !s.borrow().lib.as_ref().is_some_and(|lib| {
                lib.as_ref()
                    .is_ok_and(|l| l.contains_key(if which == 1 { "shuuba_dance" } else { "butt_wiggle" }))
            })
        }) {
            g.native_chat(&format!("Dance unavailable: {}", status()));
            return;
        }
    }
    if which > 0 && g.camera_type.is_first_person() {
        g.apply_camera_type(mod_api::CameraType::ThirdPersonFront);
    }
    STATE.with(|s| s.borrow_mut().dance = which);
}
pub fn click(g: &mut Game<'_>, button: usize) {
    if let Some(&(key, _, _, choices)) = SETTINGS.get(button) {
        g.native_set_setting(ID, key, &((option(g, button) + 1) % choices.len()).to_string());
        return;
    }
    if button == SETTINGS.len() {
        reload();
        return;
    }
    if g.player.is_none() {
        return;
    }
    match button - SETTINGS.len() {
        1 => g.cycle_camera(),
        2 => dance(g, 1),
        3 => dance(g, 2),
        4 => dance(g, 0),
        _ => {}
    }
}
pub fn open_menu(g: &mut Game<'_>) {
    if let Some(i) = g.settings.mods.installed.iter().position(|row| row.id == ID) {
        g.native_settings_refresh(i);
        g.open_options_at(false, horizon_client::options_ui::Page::NativeMod(i));
    }
}
pub fn command(g: &mut Game<'_>, args: &[&str]) {
    match args {
        [] | ["menu"] => open_menu(g),
        ["view"] => g.cycle_camera(),
        ["back"] => g.apply_camera_type(mod_api::CameraType::ThirdPersonBack),
        ["front"] => g.apply_camera_type(mod_api::CameraType::ThirdPersonFront),
        ["dance", "1"] => dance(g, 1),
        ["dance", "2"] => dance(g, 2),
        ["stop"] => dance(g, 0),
        ["reload"] | ["status"] => {
            if args[0] == "reload" || STATE.with(|s| s.borrow().lib.is_none()) {
                reload();
            }
            g.native_chat(&format!("Flow Moves: {}", status()));
        }
        _ => g.native_chat("/moves menu | back | front | view | dance 1/2 | stop | reload | status"),
    }
}
pub fn reset() {
    STATE.with(|s| *s.borrow_mut() = State::default());
}
pub fn camera(g: &Game<'_>, dist: &mut f32) {
    if !g.camera_type.is_first_person() && g.native_on(ID) && !g.scoping() {
        STATE.with(|s| {
            let factor = s.borrow().camera;
            if factor > 0. {
                *dist *= factor;
            }
        });
    }
}
pub fn fov(g: &Game<'_>, degrees: &mut f32) {
    if !g.camera_type.is_first_person() && g.native_on(ID) && !g.scoping() && *degrees >= 40. {
        STATE.with(|s| *degrees = (*degrees + s.borrow().fov).clamp(30., 150.));
    }
}
// Camera-space shoulder shift; only a small range is offered to limit clipping.
fn desired_camera_offset(yaw: f32, side: f64, height: f64) -> [f64; 3] {
    let yaw = f64::from(yaw).to_radians();
    [side * yaw.cos(), height, side * yaw.sin()]
}

// Conservative collision check: if a sample crosses any non-air block, keep
// vanilla's clipped camera. This may reject a shift next to transparent blocks.
fn clear_offset(start: [f64; 3], offset: [f64; 3], mut blocked: impl FnMut([i32; 3]) -> bool) -> bool {
    (1..=8).all(|step| {
        let t = f64::from(step) / 8.0;
        let at = std::array::from_fn(|i| (start[i] + offset[i] * t).floor() as i32);
        !blocked(at)
    })
}

pub fn camera_pose(g: &Game<'_>, position: &mut [f64; 3], yaw: f32) {
    if !g.native_on(ID) || g.camera_type.is_first_person() || g.scoping() || g.spectator() || g.studio.flying() || !yaw.is_finite() || !position.iter().all(|v| v.is_finite()) {
        return;
    }
    let values = [-0.5, -0.25, 0.0, 0.25, 0.5];
    let offset = desired_camera_offset(yaw, values[option(g, 5)], values[option(g, 6)]);
    if offset == [0.0; 3] { return; }
    let facts = g.res.facts();
    if clear_offset(*position, offset, |[x, y, z]| !facts.is_air(g.world.block(x, y, z))) {
        for i in 0..3 { position[i] += offset[i]; }
    }
}
fn detach(g: &mut Game<'_>) {
    if let Some(m) = g.player_model.as_mut() {
        if m.emote
            .as_ref()
            .is_some_and(|e| (**e).type_id() == std::any::TypeId::of::<Motion>())
        {
            m.emote = None;
        }
    }
}
pub fn tick(g: &mut Game<'_>) {
    if !g.native_on(ID)
        || g.camera_type.is_first_person()
        || g.sleeping.is_some()
        || g.riding.is_some()
        || g.spectator()
    {
        detach(g);
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.dance = 0;
            s.ground = None;
            s.sprint = false;
            s.transition = None;
            s.current = None;
            s.last = None;
            s.name = "";
            s.camera = 0.;
            s.fov = 0.;
        });
        return;
    }
    let (Some(p), Some(m)) = (g.player.as_ref(), g.player_model.as_ref()) else {
        return;
    };
    if m.emote
        .as_ref()
        .is_some_and(|v| (**v).type_id() != std::any::TypeId::of::<Motion>())
    {
        return;
    }
    let age = m.age as f32;
    let speed = p.velocity.x.hypot(p.velocity.z);
    let running = p.sprinting && speed > 0.035;
    let water = p.fluids.was_touching_water;
    let ground = p.ground.on_ground;
    let flying = p.flying;
    let gliding = p.fall_flying;
    let swimming = p.swimming;
    let vy = p.velocity.y;
    let sneak = m.extra.crouching;
    let crawling = p.pose == horizon_client::pose::Pose::Swimming && !water;
    let yaw = g.yaw;
    let r = f64::from(yaw).to_radians();
    let forward = p.velocity.z * r.cos() - p.velocity.x * r.sin();
    let side = p.velocity.x * r.cos() + p.velocity.z * r.sin();
    let dead = p.health.dead_or_dying();
    let busy = g.swing.swinging() || g.using.is_some() || g.mining.is_some();
    let hand = if g.settings.main_hand_left {
        "left"
    } else {
        "right"
    };
    let mut action = String::new();
    if g.mining.is_some() {
        let item = g.held().map(|s| s.item.as_ref()).unwrap_or("");
        let kind = if item.ends_with("_pickaxe") {
            "pickaxe_mining"
        } else if item.ends_with("_axe") {
            "axe_mining"
        } else if item.ends_with("_shovel") {
            "shovel_mining"
        } else {
            "mine"
        };
        action = format!("{kind}_{hand}");
    } else if let Some((slot, _)) = g.using {
        if let Some(stack) = g.stack_in(slot) {
            let item = stack.item.strip_prefix("minecraft:").unwrap_or(&stack.item);
            let actual = if slot == g.selected {
                hand
            } else if hand == "left" {
                "right"
            } else {
                "left"
            };
            if matches!(item, "milk_bucket" | "potion" | "honey_bottle") {
                action = format!("drink_{actual}");
            } else if matches!(
                item,
                "apple"
                    | "golden_apple"
                    | "bread"
                    | "carrot"
                    | "golden_carrot"
                    | "baked_potato"
                    | "melon_slice"
                    | "sweet_berries"
            ) || item.starts_with("cooked_")
            {
                action = format!("eat_{actual}");
            }
        }
    }
    let motion = option(g, 0) == 1;
    let gain = [0.5, 0.8, 1.][option(g, 1)];
    let distance = [0.75, 0.9, 1., 1.25, 1.5][option(g, 2)];
    let dynamic = option(g, 3) == 1;
    let fov = [-5., 0., 5., 10.][option(g, 4)];
    let pose = STATE.with(|slot| -> Option<Motion> {
        let mut state = slot.borrow_mut();
        let s = &mut *state;
        let zoom = if !dynamic {
            1.
        } else if gliding {
            1.22
        } else if running {
            1.12
        } else if sneak || busy {
            0.86
        } else {
            1.
        };
        let target = distance * zoom;
        if s.camera == 0. {
            s.camera = target;
        }
        s.camera += (target - s.camera) * 0.23;
        s.fov += (fov - s.fov) * 0.25;
        if !motion || dead {
            s.name = "";
            s.current = None;
            s.last = None;
            s.dance = 0;
            return None;
        }
        let lib = s.lib.get_or_insert_with(pack).as_ref().ok()?;
        let turn = (yaw - s.yaw.replace(yaw).unwrap_or(yaw) + 180.).rem_euclid(360.) - 180.;
        if speed > 0.02 || !ground || busy || sneak || water {
            s.dance = 0;
        }
        if ground && s.ground == Some(false) && !water {
            let duration = lib.get("jump-landing").map(|clip| clip.duration);
            s.landing = age + transition_ticks(duration, 5.);
        }
        s.ground = Some(ground);
        let lead = age as i64 % 2 == 0;
        if !ground || sneak || water || flying || gliding || busy || s.dance != 0 {
            s.transition = None;
        } else if running && !s.sprint && forward > 0.02 {
            let clip = if lead { "run_start_left" } else { "run_start_right" };
            let duration = lib.get(clip).map(|c| c.duration);
            s.transition = Some((clip, age + transition_ticks(duration, 10.)));
        } else if !running && s.sprint && speed < 0.13 {
            let duration = lib.get("stop_running").map(|c| c.duration);
            s.transition = Some(("stop_running", age + transition_ticks(duration, 12.)));
        }
        if s.transition
            .is_some_and(|(n, end)| age >= end || (n == "stop_running" && speed > 0.13))
        {
            s.transition = None;
        }
        s.sprint = running;
        let name = if gliding {
            "elytra_loop"
        } else if flying {
            "creative_fly_pose"
        } else if water {
            if swimming && vy > 0.03 {
                "swimming_overwater"
            } else if swimming {
                "swimming_underwater"
            } else {
                "swimming_vertical"
            }
        } else if crawling {
            if side.abs() > speed * 0.8 {
                if side > 0. {
                    "crawling_leftward"
                } else {
                    "crawling_rightward"
                }
            } else if forward < -0.015 {
                "crawling_backward"
            } else {
                "crawling_forward"
            }
        } else if !ground && s.current.as_ref().is_some_and(|c| {
            keep_air_clip(s.name, age, c.start, c.clip.duration)
        }) {
            s.name
        } else if !ground && running && vy > -0.17 {
            if matches!(s.name, "hoprunning_left" | "hoprunning_right") {
                s.name
            } else if lead {
                "hoprunning_left"
            } else {
                "hoprunning_right"
            }
        } else if !ground {
            if vy < -0.17 {
                "free_fall"
            } else {
                "jumping"
            }
        } else if s.dance == 1 {
            "shuuba_dance"
        } else if s.dance == 2 {
            "butt_wiggle"
        } else if let Some((clip, _)) = s.transition {
            clip
        } else if age < s.landing {
            "jump-landing"
        } else if sneak && speed < 0.02 {
            "sneaking"
        } else if speed > 0.02 && side.abs() > speed * 0.82 {
            if side > 0. {
                "sidestep_left"
            } else {
                "sidestep_right"
            }
        } else if speed > 0.02 {
            if sneak || speed < 0.075 {
                "slow_forward"
            } else {
                "normal_forward"
            }
        } else if turn.abs() > 7. {
            if turn > 0. {
                "step_right"
            } else {
                "step_left"
            }
        } else {
            "idle"
        };
        let name = if lib.contains_key(name) {
            name
        } else if crawling {
            "crawling_forward"
        } else if !ground {
            "jumping"
        } else if speed > 0.02 {
            "normal_forward"
        } else {
            "idle"
        };
        let clip = lib.get(name)?;
        if name != s.name || s.current.as_ref().is_none_or(|c| age < c.start) {
            s.last = s.current.take();
            s.blend_at = age;
            s.name = name;
            s.current = Some(Layer {
                clip: clip.clone(),
                start: age,
                rate: 1.,
                additive_base: name == "elytra_loop",
                once: matches!(
                    name,
                    "run_start_left"
                        | "run_start_right"
                        | "stop_running"
                        | "hoprunning_left"
                        | "hoprunning_right"
                        | "jumping"
                        | "jump-landing"
                        | "sneaking"
                        | "step_right"
                        | "step_left"
                ),
            });
        }
        let main = s.current.as_mut()?;
        let new_rate = match name {
            "normal_forward" => (speed as f32 / 0.14).clamp(0.78, 1.55),
            "slow_forward" | "sidestep_left" | "sidestep_right" => (speed as f32 / 0.08).clamp(0.68, 1.35),
            _ => 1.,
        };
        if !main.once && (new_rate - main.rate).abs() > 0.001 {
            main.start = age - (age - main.start) * main.rate / new_rate;
            main.rate = new_rate;
        }
        if age - s.blend_at >= 4. {
            s.last = None;
        }
        if action.is_empty() && running && !busy && name == "normal_forward" {
            action = "sprint_add".into();
        } else if !busy && action.is_empty() && name == "normal_forward" {
            action = "nf_add".into();
        } else if !busy && action.is_empty() && name == "slow_forward" {
            action = "sf_add".into();
        }
        if s.action != action {
            s.action = action;
            s.action_at = age;
        }
        let overlay = lib.get(&s.action).map(|clip| Layer {
            clip: clip.clone(),
            start: s.action_at,
            rate: 1.,
            once: false,
            additive_base: false,
        });
        Some(Motion {
            blend_at: s.blend_at,
            main: main.clone(),
            prev: s.last.clone(),
            overlay,
            arms_free: busy,
            gain,
        })
    });
    let warning = STATE.with(|slot| {
        let mut s = slot.borrow_mut();
        if s.warned {
            return None;
        }
        let err = s.lib.as_ref()?.as_ref().err()?.clone();
        s.warned = true;
        Some(err)
    });
    if let Some(msg) = warning {
        g.native_chat(&format!("Flow Moves: {msg}. /moves reload"));
    }
    if let (Some(m), Some(pose)) = (g.player_model.as_mut(), pose) {
        m.emote = Some(Arc::new(pose));
    } else {
        detach(g);
    }
}
