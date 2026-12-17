"""Deterministic pure-`mod_api` adaptations for iOS built-in catalog native mods.

An iPhone runs only code compiled into its own app bundle, so catalog `.hmod` packages that ship
small `[native.mixin]` or `[native.module]` hooks for desktop source-patching are adapted here at
workspace-unpack time (`native-mods-build/<id>/`) to pure `horizon-mod-api` (`mod_api`) equivalents,
while keeping the original `.hmod` files in `out/horizon-native-mods/<id>/` for `Runtime::load`.
"""

from __future__ import annotations

import tomllib


# Shared pure-Rust skin resolution helper (`DefaultPlayerSkin.get` + `skins/<sha1>` + offline skin)
# using only `mod_api::ClientHost::gui_sprite` / `DrawContext::sprite` and `GameProfile` properties.
SKIN_RESOLVER_RS = r'''
const DEFAULT_SKINS: [&str; 18] = [
    "entity/player/slim/alex",
    "entity/player/slim/ari",
    "entity/player/slim/efe",
    "entity/player/slim/kai",
    "entity/player/slim/makena",
    "entity/player/slim/noor",
    "entity/player/slim/steve",
    "entity/player/slim/sunny",
    "entity/player/slim/zuri",
    "entity/player/wide/alex",
    "entity/player/wide/ari",
    "entity/player/wide/efe",
    "entity/player/wide/kai",
    "entity/player/wide/makena",
    "entity/player/wide/noor",
    "entity/player/wide/steve",
    "entity/player/wide/sunny",
    "entity/player/wide/zuri",
];

pub fn default_skin_for(uuid: u128) -> &'static str {
    let hi = (uuid >> 64) as u64;
    let lo = uuid as u64;
    let hash = (hi ^ lo) as i64;
    let index = ((hash ^ (hash >> 32)) as i32).rem_euclid(DEFAULT_SKINS.len() as i32) as usize;
    DEFAULT_SKINS[index]
}

fn sha1_bytes(input: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, h) in [h0, h1, h2, h3, h4].into_iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&h.to_be_bytes());
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut i = 0;
    while i < clean.len() {
        let a = val(clean[i])?;
        let b = val(*clean.get(i + 1)?)?;
        out.push((a << 2) | (b >> 4));
        if let Some(&c_raw) = clean.get(i + 2) {
            let c = val(c_raw)?;
            out.push((b << 4) | (c >> 2));
            if let Some(&d_raw) = clean.get(i + 3) {
                let d = val(d_raw)?;
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Some(out)
}

fn texture_url_hash(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let path = &rest[rest.find('/').unwrap_or(rest.len())..];
    let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
    let name = &path[path.rfind(['/', '\\']).map_or(0, |i| i + 1)..];
    let base = &name[..name.rfind('.').unwrap_or(name.len())];
    (!base.is_empty()).then(|| base.to_owned())
}

pub fn skin_from_profile(profile: &mod_api::GameProfile) -> Option<(String, bool)> {
    let prop = profile.properties.iter().find(|p| p.name == "textures")?;
    let json = String::from_utf8(b64_decode(&prop.value)?).ok()?;
    let slim = json.contains("\"slim\"");
    let skin_idx = json.find("\"SKIN\"")?;
    let after_skin = &json[skin_idx..];
    let url_key = after_skin.find("\"url\"")?;
    let after_key = &after_skin[url_key + 5..];
    let colon = after_key.find(':')?;
    let after_colon = after_key[colon + 1..].trim_start();
    let rest = after_colon.strip_prefix('"')?;
    let url = &rest[..rest.find('"')?];
    let hash = texture_url_hash(url)?;
    let units: Vec<u8> = hash.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let digest = sha1_bytes(&units);
    let mut loc = String::from("skins/");
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut loc, "{b:02x}");
    }
    Some((loc, slim))
}

pub fn sprite_exists(host: &dyn mod_api::ClientHost, sprite: &str) -> bool {
    mod_api::Identifier::parse(sprite)
        .ok()
        .and_then(|id| host.gui_sprite(&id))
        .is_some()
}
'''


# Shared 48 kHz mobile microphone DSP preprocessor (2nd-order 85 Hz Butterworth HPF +
# speakerphone echo guard using live speaker-envelope tracking + presence clarity + soft limiter).
MOBILE_MIC_DSP_RS = r'''
static SPEAKER_ENV: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[inline]
fn record_speaker_frame(l: f32, r: f32) {
    let level = l.abs().max(r.abs()).min(2.0);
    let prev = f32::from_bits(SPEAKER_ENV.load(std::sync::atomic::Ordering::Relaxed));
    let coeff = if level > prev { 0.08 } else { 0.0006 };
    let next = prev + coeff * (level - prev);
    SPEAKER_ENV.store(next.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

struct MobileMicDsp {
    hp_x1: f32,
    hp_x2: f32,
    hp_y1: f32,
    hp_y2: f32,
    pr_x1: f32,
    pr_y1: f32,
    near_env: f32,
    echo_gain: f32,
}

impl MobileMicDsp {
    fn new() -> Self {
        Self {
            hp_x1: 0.0,
            hp_x2: 0.0,
            hp_y1: 0.0,
            hp_y2: 0.0,
            pr_x1: 0.0,
            pr_y1: 0.0,
            near_env: 0.0,
            echo_gain: 1.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        if !x.is_finite() {
            return 0.0;
        }
        // 2nd-order Butterworth high-pass at 85 Hz (fs = 48 kHz) to remove handling/wind rumble.
        const B0: f32 = 0.992_154_6;
        const B1: f32 = -1.984_309_2;
        const B2: f32 = 0.992_154_6;
        const A1: f32 = -1.984_247_5;
        const A2: f32 = 0.984_370_9;
        let hp = B0 * x + B1 * self.hp_x1 + B2 * self.hp_x2 - A1 * self.hp_y1 - A2 * self.hp_y2;
        self.hp_x2 = self.hp_x1;
        self.hp_x1 = x;
        self.hp_y2 = self.hp_y1;
        self.hp_y1 = hp;

        // Gentle +2.5 dB presence shelf above 2.4 kHz for speech intelligibility on phone mics.
        let low = 0.14 * hp + 0.86 * self.pr_y1;
        self.pr_x1 = hp;
        self.pr_y1 = low;
        let voiced = hp + 0.28 * (hp - low);

        // Speakerphone echo guard: suppress far-end bleed unless near-end voice dominates.
        let abs_v = voiced.abs();
        let atk = if abs_v > self.near_env { 0.02 } else { 0.0008 };
        self.near_env += atk * (abs_v - self.near_env);
        let far_env = f32::from_bits(SPEAKER_ENV.load(std::sync::atomic::Ordering::Relaxed));
        let target_gain = if far_env > 0.015 && self.near_env < far_env * 0.65 {
            0.18
        } else if far_env > 0.015 && self.near_env < far_env * 1.15 {
            0.55
        } else {
            1.0
        };
        let g_coeff = if target_gain < self.echo_gain { 0.015 } else { 0.002 };
        self.echo_gain += g_coeff * (target_gain - self.echo_gain);
        let clean = voiced * self.echo_gain;

        // Soft-knee limiter above 0.82 (-1.7 dBFS) so loud speech never clips Opus.
        let mag = clean.abs();
        if mag <= 0.82 {
            clean
        } else {
            let excess = mag - 0.82;
            let limited = 0.82 + 0.18 * (excess / (0.18 + excess));
            clean.signum() * limited
        }
    }
}
'''


def strip_native_patches(manifest_bytes: bytes) -> bytes:
    """Keep `[native]` identity keys (`game`, `horizon`, `mixins`) while stripping mixin/module/bridge/state tables."""
    text = manifest_bytes.decode("utf-8")
    out = []
    skipping = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[[") or (stripped.startswith("[") and not stripped.startswith("[[")):
            header = stripped.strip("[]").strip()
            skipping = header in (
                "native.mixin",
                "native.module",
                "native.bridge",
                "native.state",
            )
        if not skipping:
            out.append(line)
    result = "\n".join(out) + "\n"
    parsed = tomllib.loads(result)
    native = parsed.get("native", {})
    assert not any(isinstance(v, (list, dict)) for v in native.values()), native
    return result.encode("utf-8")


def _drop_mixins_dir(files: dict[str, bytes]) -> None:
    for key in [k for k in files if k.startswith("src/mixins/")]:
        del files[key]


def _adapt_universal_viewer(files: dict[str, bytes]) -> None:
    files["horizon-mod.toml"] = strip_native_patches(files["horizon-mod.toml"])
    _drop_mixins_dir(files)
    lib = files["src/lib.rs"].decode("utf-8")
    old = """fn to_rgba(colors: &[u8]) -> Option<Vec<u8>> {
    let palette = PALETTE.get()?;"""
    new = """const BASE_MAP_COLORS: [u32; 62] = [
    0, 8368696, 16247203, 13092807, 16711680, 10526975, 10987431, 31744, 16777215, 10791096,
    9923917, 7368816, 4210943, 9402184, 16776437, 14188339, 11685080, 6724056, 15066419, 8375321,
    15892389, 5000268, 10066329, 5013401, 8339378, 3361970, 6704179, 6717235, 10040115, 1644825,
    16445005, 6085589, 4882687, 55610, 8476209, 7340544, 13742497, 10441252, 9787244, 7367818,
    12223880, 6780213, 10505550, 3746083, 8874850, 5725276, 4996700, 4993571, 5001770, 3288858,
    9321518, 9430180, 12398641, 6030180, 1474182, 3837580, 8646770, 5667422, 6141985, 6579300,
    14200723, 8365974,
];

fn default_map_palette() -> Vec<[u8; 4]> {
    (0..=255u8)
        .map(|packed| {
            let id = usize::from(packed >> 2);
            if id == 0 || id >= BASE_MAP_COLORS.len() {
                return [0; 4];
            }
            let col = BASE_MAP_COLORS[id];
            let modifier = [180u32, 220, 255, 135][usize::from(packed & 3)];
            let ch = |shift: u32| (((col >> shift) & 255) * modifier / 255) as u8;
            [ch(16), ch(8), ch(0), 255]
        })
        .collect()
}

fn to_rgba(colors: &[u8]) -> Option<Vec<u8>> {
    let palette = PALETTE.get_or_init(default_map_palette);"""
    assert old in lib, "universal_viewer: expected to_rgba anchor not found"
    lib = lib.replace(old, new, 1)
    old_grad = """    draw.fill_gradient([x - 3.0, y - 3.0, 1.0, h + 6.0], TIP_TOP, TIP_BOTTOM);
    draw.fill_gradient([x + w + 2.0, y - 3.0, 1.0, h + 6.0], TIP_TOP, TIP_BOTTOM);
}"""
    new_grad = """    fill_vertical_gradient(draw, [x - 3.0, y - 3.0, 1.0, h + 6.0], TIP_TOP, TIP_BOTTOM);
    fill_vertical_gradient(draw, [x + w + 2.0, y - 3.0, 1.0, h + 6.0], TIP_TOP, TIP_BOTTOM);
}

fn fill_vertical_gradient(draw: &mut dyn DrawContext, rect: [f32; 4], top: u32, bottom: u32) {
    let [x, y, w, h] = rect;
    const STEPS: usize = 8;
    let step_h = h / STEPS as f32;
    let ch = |c: u32, shift: u32| ((c >> shift) & 0xFF) as f32;
    for i in 0..STEPS {
        let t = (i as f32 + 0.5) / STEPS as f32;
        let mix = |s: u32| ((ch(top, s) + (ch(bottom, s) - ch(top, s)) * t).round() as u32) << s;
        let color = mix(24) | mix(16) | mix(8) | mix(0);
        draw.fill([x, y + step_h * i as f32, w, step_h], color);
    }
}"""
    assert old_grad in lib, "universal_viewer: expected tooltip_box fill_gradient anchor not found"
    files["src/lib.rs"] = lib.replace(old_grad, new_grad, 1).encode("utf-8")


def _adapt_freecam_plus(files: dict[str, bytes]) -> None:
    files["horizon-mod.toml"] = strip_native_patches(files["horizon-mod.toml"])
    _drop_mixins_dir(files)
    files["src/lib.rs"] = r'''mod runtime;

use mod_api::{
    self, CameraPoseEvent, CameraType, ClientHost, ClientTickPostEvent, ClientTickPreEvent, Flow,
    Hooks, InputKeyEvent, KeyAction, KeyRegistration, MouseScrollingEvent, MovementInputEvent,
    Registrar, RegistrationContext, RenderFramePreEvent, SettingSpec,
};
use runtime as freecam;
use std::sync::Mutex;

pub use runtime::turn;

const ID: &str = "freecam_plus";
const TOGGLE: &str = "toggle";
const MOVES: [&str; 7] = [
    "key.keyboard.w",
    "key.keyboard.s",
    "key.keyboard.a",
    "key.keyboard.d",
    "key.keyboard.space",
    "key.keyboard.left.shift",
    "key.keyboard.left.control",
];
const VIEWS: [CameraType; 3] = [
    CameraType::FirstPerson,
    CameraType::ThirdPersonBack,
    CameraType::ThirdPersonFront,
];

#[derive(Clone, Copy)]
struct LockedLook {
    orig_yaw: f32,
    orig_pitch: f32,
    sample_yaw: f32,
    sample_pitch: f32,
    touch_move: [bool; 7],
}

static LOCKED_LOOK: Mutex<Option<LockedLook>> = Mutex::new(None);

#[derive(Default)]
struct Mod;

fn settings(host: &dyn ClientHost) -> freecam::Settings {
    freecam::Settings::new(
        host.setting_bool("noclip").unwrap_or(true),
        host.setting_f64("speed").unwrap_or(freecam::DEFAULT_SPEED),
    )
}

fn local_rot(host: &dyn ClientHost) -> Option<[f32; 2]> {
    host.local_player().and_then(|p| p.entity().rotation(host))
}

fn enter(host: &mut dyn ClientHost) {
    let Some(camera) = host.camera() else { return };
    let [orig_yaw, orig_pitch] = local_rot(&*host).unwrap_or([camera.yaw, camera.pitch]);
    let sample_pitch = orig_pitch.clamp(-80.0, 80.0);
    let _ = host.set_local_rotation(orig_yaw, sample_pitch);
    if let Ok(mut guard) = LOCKED_LOOK.lock() {
        *guard = Some(LockedLook {
            orig_yaw,
            orig_pitch,
            sample_yaw: orig_yaw,
            sample_pitch,
            touch_move: [false; 7],
        });
    }
    let view = VIEWS
        .iter()
        .position(|v| *v == host.camera_type())
        .unwrap_or(0) as u8;
    freecam::set_settings(settings(host));
    freecam::start(camera.position, camera.yaw, camera.pitch, view);
    host.set_camera_type(CameraType::ThirdPersonBack);
}

fn exit(host: &mut dyn ClientHost) {
    if let Ok(mut guard) = LOCKED_LOOK.lock()
        && let Some(locked) = guard.take()
    {
        let _ = host.set_local_rotation(locked.orig_yaw, locked.orig_pitch);
    }
    if let Some(view) = freecam::stop() {
        host.set_camera_type(VIEWS[usize::from(view).min(VIEWS.len() - 1)]);
    }
}

fn consume_look_delta(host: &mut dyn ClientHost, restore_exact: bool) {
    let Some([cur_yaw, cur_pitch]) = local_rot(&*host) else { return };
    let Ok(mut guard) = LOCKED_LOOK.lock() else { return };
    let Some(locked) = guard.as_mut() else { return };
    let dyaw = cur_yaw - locked.sample_yaw;
    let dpitch = cur_pitch - locked.sample_pitch;
    if dyaw.abs() > 1e-4 || dpitch.abs() > 1e-4 {
        freecam::turn((dyaw as f64) / 0.15, (dpitch as f64) / 0.15);
    }
    if restore_exact {
        let _ = host.set_local_rotation(locked.orig_yaw, locked.orig_pitch);
        locked.sample_yaw = locked.orig_yaw;
        locked.sample_pitch = locked.orig_pitch;
    } else {
        let base_pitch = locked.orig_pitch.clamp(-80.0, 80.0);
        let _ = host.set_local_rotation(locked.orig_yaw, base_pitch);
        locked.sample_yaw = locked.orig_yaw;
        locked.sample_pitch = base_pitch;
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(
            KeyRegistration::new(TOGGLE, "key.keyboard.u").label("key.freecam_plus.toggle"),
        );
        let specs = [
            SettingSpec::toggle("noclip", "freecam_plus.setting.noclip", true),
            SettingSpec::range(
                "speed",
                "freecam_plus.setting.speed",
                freecam::MIN_SPEED,
                freecam::MAX_SPEED,
                freecam::SPEED_STEP,
                freecam::DEFAULT_SPEED,
            ),
        ];
        for spec in specs {
            if let Err(error) = r.register_setting(spec) {
                eprintln!("[{ID}] setting refused: {error:?}");
            }
        }
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        let pressed = match event.action {
            KeyAction::Press => true,
            KeyAction::Release => false,
            _ => return,
        };
        if freecam::active()
            && let Some(input) = MOVES.iter().position(|m| *m == event.key)
            && (!pressed || host.playing())
        {
            freecam::hold(input, pressed);
        }
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        if freecam::active() {
            consume_look_delta(host, false);
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        if freecam::active() {
            consume_look_delta(host, true);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        while host.consume_click(ID, TOGGLE) {
            if freecam::active() {
                exit(host);
            } else {
                enter(host);
            }
        }
        if !freecam::active() {
            return;
        }
        if host.camera_entity().is_none() {
            exit(host);
            return;
        }
        consume_look_delta(host, false);
        host.set_camera_type(CameraType::ThirdPersonBack);
        let current = settings(host);
        freecam::set_settings(current);
        let host = &*host;
        freecam::tick(|block| !current.noclip && !host.block_collision(block).is_empty());
    }

    fn movement_input(&self, _: &dyn ClientHost, event: &mut MovementInputEvent) {
        if freecam::active() {
            // Support mobile touch D-pad/joystick + jump/sneak buttons alongside keyboard keys.
            let next_touch = [
                event.forward > 0.15 || event.forward_key,
                event.forward < -0.15 || event.backward_key,
                event.strafe > 0.15 || event.left_key,
                event.strafe < -0.15 || event.right_key,
                event.jump,
                event.sneak,
                event.sprint,
            ];
            if let Ok(mut guard) = LOCKED_LOOK.lock()
                && let Some(locked) = guard.as_mut()
            {
                for (i, &down) in next_touch.iter().enumerate() {
                    if down != locked.touch_move[i] {
                        freecam::hold(i, down);
                        locked.touch_move[i] = down;
                    }
                }
            }
            event.forward = 0.0;
            event.strafe = 0.0;
            event.jump = false;
            event.sneak = false;
            event.forward_key = false;
            event.backward_key = false;
            event.left_key = false;
            event.right_key = false;
            event.sprint = false;
        }
    }

    fn camera_pose(&self, _: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
        if let Some((at, yaw, pitch)) = freecam::view(event.partial) {
            *event.position = at;
            event.yaw = yaw;
            event.pitch = pitch;
        }
    }

    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        let steps = event.accumulated[1];
        if steps == 0 {
            return Flow::Continue;
        }
        match freecam::wheel(steps as f32) {
            Some(changed) => {
                host.set_setting(ID, "speed", &changed.speed.to_string());
                Flow::Cancel
            }
            None => Flow::Continue,
        }
    }
}
'''.encode("utf-8")


def _adapt_living_hands(files: dict[str, bytes]) -> None:
    files["horizon-mod.toml"] = strip_native_patches(files["horizon-mod.toml"])
    _drop_mixins_dir(files)
    files["src/skin_resolve.rs"] = (
        SKIN_RESOLVER_RS
        + r'''
pub fn update_own(host: &dyn mod_api::ClientHost) {
    let Some(player) = host.local_player() else {
        crate::arm::set_own(None);
        return;
    };
    let entity = player.entity();
    let invisible = entity.is_invisible(host).unwrap_or(false);
    let main_left = host.gui_options().main_hand_left;
    let uuid = player.uuid();
    let fallback = default_skin_for(uuid);
    let (skin, slim) = if let Some((loc, slim)) = player
        .profile(host)
        .as_ref()
        .and_then(skin_from_profile)
        && sprite_exists(host, &loc)
    {
        (loc, slim)
    } else if sprite_exists(host, "horizon/offline_skin") {
        ("horizon/offline_skin".to_owned(), fallback.contains("/slim/"))
    } else {
        (fallback.to_owned(), fallback.contains("/slim/"))
    };
    crate::arm::set_own(Some(crate::arm::Own {
        skin: Some(skin),
        slim,
        main_left,
        invisible,
    }));
}
'''
    ).encode("utf-8")

    lib = files["src/lib.rs"].decode("utf-8")
    assert "pub mod arm;\n" in lib, "living_hands: expected `pub mod arm;` in src/lib.rs"
    lib = lib.replace("pub mod arm;\n", "pub mod arm;\nmod skin_resolve;\n", 1)
    old_frame = """    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        hands::settings(|key| value(&*host, key));
        let reads: &dyn ClientHost = &*host;
        let look = reads.local_player().and_then(|p| p.entity().rotation(reads));
        hands::frame(event.elapsed.as_secs_f32(), look);
    }"""
    new_frame = """    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        hands::settings(|key| value(&*host, key));
        let reads: &dyn ClientHost = &*host;
        skin_resolve::update_own(reads);
        let look = reads.local_player().and_then(|p| p.entity().rotation(reads));
        hands::frame(event.elapsed.as_secs_f32(), look);
    }"""
    assert old_frame in lib, "living_hands: expected render_frame_pre anchor not found"
    files["src/lib.rs"] = lib.replace(old_frame, new_frame, 1).encode("utf-8")


def _adapt_earshot(files: dict[str, bytes]) -> None:
    files["horizon-mod.toml"] = strip_native_patches(files["horizon-mod.toml"])
    _drop_mixins_dir(files)

    # 1. Localize integrated/LAN empty server address to 127.0.0.1 in `src/client.rs`.
    client_rs = files["src/client.rs"].decode("utf-8")
    old_host_of = """pub fn host_of(address: &str) -> String {"""
    new_host_of = """pub fn host_of(address: &str) -> String {
    if address.trim().is_empty() {
        return "127.0.0.1".to_string();
    }"""
    assert old_host_of in client_rs, "earshot: expected host_of anchor not found"
    files["src/client.rs"] = client_rs.replace(old_host_of, new_host_of, 1).encode("utf-8")

    # 2. Upgrade `src/server.rs` to send/receive raw `voicechat:*` payloads via `mod_api`!
    server_rs = files["src/server.rs"].decode("utf-8")
    server_rs = server_rs.replace("online\n        .into_iter()", "online\n        .iter()", 1)
    old_tick_tail = """    with_server(|side| {
        let Some(voice) = side.voice.as_ref() else { return };
        let empty = players.is_empty();
        voice.set_players(players);
        if empty {
            side.announced.clear();
        }
    });
}"""
    new_tick_tail = """    let outgoing = with_server(|side| {
        if !online.is_empty() {
            start(side);
        }
        let Some(voice) = side.voice.as_ref() else { return Vec::new() };
        let empty = players.is_empty();
        voice.set_players(players);
        if empty {
            side.announced.clear();
        }
        voice
            .take_outgoing()
            .into_iter()
            .map(|(to, channel, data)| (u128::from_be_bytes(to.0), channel, data))
            .collect::<Vec<_>>()
    });
    flush_outgoing(host, &online, outgoing);
}

pub fn flush_outgoing(
    host: &mut dyn ServerHost,
    online: &[mod_api::PlayerRef],
    outgoing: Vec<(u128, &'static str, Vec<u8>)>,
) {
    for (uuid, channel, data) in outgoing {
        if let Some(&player) = online.iter().find(|p| p.uuid() == uuid) {
            let id = mod_api::PayloadId(channel.to_owned());
            let _ = player.send_payload(host, &id, mod_api::PayloadBytes(data));
        }
    }
}

pub fn on_raw_payload(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    channel: &str,
    data: &[u8],
) {
    let online = host.players().server_players();
    let reads: &dyn Host = &*host;
    let name = player
        .profile(reads)
        .map(|g| g.name)
        .or_else(|| player.entity().name(reads))
        .unwrap_or_default();
    let uuid = player.uuid();
    let outgoing = with_server(|side| {
        if side.settings.is_none() {
            let lines = ConfigPath::new(SETTINGS_FILE)
                .ok()
                .and_then(|p| reads.data_files().read(&p).ok())
                .and_then(|b| String::from_utf8(b).ok())
                .map(|t| parse(&t))
                .unwrap_or_default();
            side.settings = Some(lines);
        }
        start(side);
        let Some(voice) = side.voice.as_ref() else { return Vec::new() };
        if channel.starts_with("voicechat:") {
            voice.on_plugin(Uuid::from_u128(uuid), &name, channel, data);
        }
        voice
            .take_outgoing()
            .into_iter()
            .map(|(to, ch, bytes)| (u128::from_be_bytes(to.0), ch, bytes))
            .collect::<Vec<_>>()
    });
    flush_outgoing(host, &online, outgoing);
}"""
    assert old_tick_tail in server_rs, "earshot: expected server::tick anchor not found"
    files["src/server.rs"] = server_rs.replace(old_tick_tail, new_tick_tail, 1).encode("utf-8")

    # 3. Register `SERVER_RECEIVES` and `CLIENT_RECEIVES` via `play_raw` in `src/lib.rs`!
    lib_rs = files["src/lib.rs"].decode("utf-8")
    old_reg = """    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for (id, _, key) in client::KEYS {
            r.register_key_mapping(KeyRegistration::new(id, key).label(&format!("{ID}.key.{id}")));
        }
        let _ = r.register_setting(SettingSpec::toggle(client::SETTING_VOICE, format!("{ID}.option.voice_chat"), true));
        let _ = r.register_setting(SettingSpec::toggle(client::SETTING_DEBUG, format!("{ID}.option.debug"), false));
    }"""
    new_reg = """    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for (id, _, key) in client::KEYS {
            r.register_key_mapping(KeyRegistration::new(id, key).label(&format!("{ID}.key.{id}")));
        }
        let _ = r.register_setting(SettingSpec::toggle(client::SETTING_VOICE, format!("{ID}.option.voice_chat"), true));
        let _ = r.register_setting(SettingSpec::toggle(client::SETTING_DEBUG, format!("{ID}.option.debug"), false));
        let mut events = r.payload_handlers();
        let mut payloads = events.registrar("1");
        for &ch in earshot_core::plugin::SERVER_RECEIVES {
            payloads.play_raw(
                mod_api::PayloadId(ch.to_owned()),
                Some(std::sync::Arc::new(ServerRawVoice { channel: ch })),
            );
        }
        for &ch in earshot_core::plugin::CLIENT_RECEIVES {
            if !earshot_core::plugin::SERVER_RECEIVES.contains(&ch) {
                payloads.play_raw(mod_api::PayloadId(ch.to_owned()), None);
            }
        }
    }"""
    handler_struct = """
struct ServerRawVoice {
    channel: &'static str,
}

impl mod_api::IPayloadHandler for ServerRawVoice {
    fn handle(
        &self,
        payload: mod_api::PayloadBytes,
        context: &mut dyn mod_api::IPayloadContext,
    ) -> Result<(), mod_api::PayloadHandleError> {
        let Ok(player) = context.player() else {
            return Ok(());
        };
        let Ok(host) = context.server_host() else {
            return Ok(());
        };
        server::on_raw_payload(host, player, self.channel, &payload.0);
        Ok(())
    }
}
"""
    assert old_reg in lib_rs, "earshot: expected register anchor not found"
    files["src/lib.rs"] = (lib_rs.replace(old_reg, new_reg, 1) + handler_struct).encode("utf-8")

    # 4. Enable Opus in-band FEC + mobile complexity in `src/core/src/codec.rs`!
    codec_rs = files["src/core/src/codec.rs"].decode("utf-8")
    old_enc = "        let inner = OpusEncoder::new(SAMPLE_RATE as i32, 1, app).map_err(CodecError)?;"
    new_enc = (
        "        let mut inner = OpusEncoder::new(SAMPLE_RATE as i32, 1, app).map_err(CodecError)?;\n"
        "        inner.use_inband_fec = true;\n"
        "        inner.packet_loss_perc = 10;\n"
        "        inner.complexity = 6;"
    )
    assert old_enc in codec_rs, "earshot: expected OpusEncoder::new anchor not found"
    files["src/core/src/codec.rs"] = codec_rs.replace(old_enc, new_enc, 1).encode("utf-8")

    # 5. Add speaker-reference echo guard + 85 Hz Butterworth HPF + limiter in `src/core/src/audio.rs`!
    audio_rs = files["src/core/src/audio.rs"].decode("utf-8")
    old_in = """                let mut out = Vec::with_capacity(pending.len() * 2);
                while let Some([s]) = resampler.pull(&mut || pending.pop_front()) {
                    out.push(s);
                }"""
    new_in = """                let mut out = Vec::with_capacity(pending.len() * 2);
                while let Some([s]) = resampler.pull(&mut || pending.pop_front()) {
                    out.push(mic_dsp.process(s));
                }"""
    old_resampler_in = "    let mut resampler = Resampler::<1>::new(config.sample_rate.0, SAMPLE_RATE);"
    new_resampler_in = (
        "    let mut resampler = Resampler::<1>::new(config.sample_rate.0, SAMPLE_RATE);\n"
        "    let mut mic_dsp = MobileMicDsp::new();"
    )
    old_out = "                    let [l, r] = resampler.pull(&mut || q.pop_front()).unwrap_or([0.0, 0.0]);"
    new_out = (
        "                    let [l, r] = resampler.pull(&mut || q.pop_front()).unwrap_or([0.0, 0.0]);\n"
        "                    record_speaker_frame(l, r);"
    )
    assert old_in in audio_rs and old_resampler_in in audio_rs and old_out in audio_rs
    audio_rs = (
        audio_rs.replace(old_resampler_in, new_resampler_in, 1)
        .replace(old_in, new_in, 1)
        .replace(old_out, new_out, 1)
        + "\n"
        + MOBILE_MIC_DSP_RS
    )
    files["src/core/src/audio.rs"] = audio_rs.encode("utf-8")


def _adapt_voice_chat(files: dict[str, bytes]) -> None:
    files["horizon-mod.toml"] = strip_native_patches(files["horizon-mod.toml"])
    _drop_mixins_dir(files)

    # 1. Add `cpal = "0.16"` (matching root `Cargo.lock` `cpal 0.16.0`) to `Cargo.toml`, and the
    # crates the microphone's iOS side needs (AVAudioSession permission and category; all three
    # versions the workspace `Cargo.lock` already carries, so `--locked` still holds).
    cargo_toml = files["Cargo.toml"].decode("utf-8")
    assert 'aes-gcm = "0.10"' in cargo_toml, "voice_chat: expected aes-gcm in Cargo.toml"
    cargo_toml = cargo_toml.replace(
        'aes-gcm = "0.10"\n',
        'aes-gcm = "0.10"\n'
        'cpal = "0.16"\n'
        'objc2 = "0.6"\n'
        'objc2-foundation = { version = "0.3", default-features = false, features = ["std", "NSString"] }\n'
        'block2 = "0.6"\n',
        1,
    )
    assert 'cpal = "0.16"' in cargo_toml, "voice_chat: cpal not added to Cargo.toml"
    assert 'objc2 = "0.6"' in cargo_toml, "voice_chat: objc2 not added to Cargo.toml"
    files["Cargo.toml"] = cargo_toml.encode("utf-8")

    # 2. Enable Opus in-band FEC + mobile complexity in `src/engine/opus.rs`.
    opus_rs = files["src/engine/opus.rs"].decode("utf-8")
    old_enc_new = """        let inner = OpusEncoder::new(SAMPLE_RATE as i32, 1, application(app))
            .map_err(|e| format!("opus encoder: {e}"))?;"""
    new_enc_new = """        let mut inner = OpusEncoder::new(SAMPLE_RATE as i32, 1, application(app))
            .map_err(|e| format!("opus encoder: {e}"))?;
        inner.use_inband_fec = true;
        inner.packet_loss_perc = 10;
        inner.complexity = 6;"""
    old_enc_reset = """        if let Ok(inner) = OpusEncoder::new(SAMPLE_RATE as i32, 1, application(self.app)) {
            self.inner = inner;
        }"""
    new_enc_reset = """        if let Ok(mut inner) = OpusEncoder::new(SAMPLE_RATE as i32, 1, application(self.app)) {
            inner.use_inband_fec = true;
            inner.packet_loss_perc = 10;
            inner.complexity = 6;
            self.inner = inner;
        }"""
    assert old_enc_new in opus_rs and old_enc_reset in opus_rs
    files["src/engine/opus.rs"] = (
        opus_rs.replace(old_enc_new, new_enc_new, 1)
        .replace(old_enc_reset, new_enc_reset, 1)
        .encode("utf-8")
    )

    # 3. Add `src/audio_cpal.rs`: pure-Rust `CpalBackend` + speakerphone echo guard & HPF DSP!
    files["src/audio_cpal.rs"] = (
        r'''//! Sound card backend via `cpal` 0.16 with mobile speakerphone echo guard & 85 Hz HPF.
use crate::engine::audio::{AudioBackend, AudioStream, Devices, MicQueue, install_backend};
use crate::engine::mix::{Mixer, Resampler};
use crate::engine::opus::SAMPLE_RATE;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, mpsc};
use std::time::{Duration, Instant};

type DeviceChoice = (Option<String>, Option<String>);

static BACKEND: CpalBackend = CpalBackend;

pub fn ensure_installed() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| install_backend(&BACKEND));
}

struct CpalBackend;

struct CpalAudio {
    stop: Arc<AtomicBool>,
    restart: mpsc::Sender<DeviceChoice>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl CpalAudio {
    pub fn start(
        mixer: Arc<Mutex<Mixer>>,
        mic: Arc<MicQueue>,
        devices: Arc<Mutex<Devices>>,
        input: Option<String>,
        output: Option<String>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (restart, commands) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("voice_chat-audio".into())
            .spawn(move || {
                let host = cpal::default_host();
                let mut choice = (input, output);
                let (mut input_s, mut output_s, mut active) =
                    open_streams(&host, &choice, &mixer, &mic);
                if !flag.load(Ordering::Relaxed) {
                    *devices.lock().unwrap() = active.clone();
                }
                let mut scanned = Instant::now();
                while !flag.load(Ordering::Relaxed) {
                    let command = commands.recv_timeout(Duration::from_millis(50));
                    if matches!(command, Err(mpsc::RecvTimeoutError::Disconnected)) {
                        break;
                    }
                    let do_restart = command.is_ok();
                    if let Ok(new) = command {
                        choice = new;
                    }
                    let scan = scanned.elapsed() >= Duration::from_secs(2);
                    let rescan = scan && devices_changed(&host, &choice, &active);
                    if do_restart || rescan {
                        drop(input_s);
                        drop(output_s);
                        mic.clear();
                        (input_s, output_s, active) = open_streams(&host, &choice, &mixer, &mic);
                        if !flag.load(Ordering::Relaxed) {
                            *devices.lock().unwrap() = active.clone();
                        }
                    }
                    if do_restart || scan {
                        scanned = Instant::now();
                    }
                }
                drop(input_s);
                drop(output_s);
                mic.clear();
            })
            .map_err(|e| format!("starting audio thread: {e}"))?;
        Ok(Self {
            stop,
            restart,
            worker: Some(worker),
        })
    }
}

impl AudioStream for CpalAudio {
    fn restart(&self, input: Option<String>, output: Option<String>) -> Result<(), String> {
        self.restart
            .send((input, output))
            .map_err(|_| "audio thread stopped".into())
    }
}

impl AudioBackend for CpalBackend {
    fn start(
        &self,
        mixer: Arc<Mutex<Mixer>>,
        mic: Arc<MicQueue>,
        devices: Arc<Mutex<Devices>>,
        input: Option<String>,
        output: Option<String>,
    ) -> Result<Box<dyn AudioStream>, String> {
        CpalAudio::start(mixer, mic, devices, input, output)
            .map(|audio| Box::new(audio) as Box<dyn AudioStream>)
    }

    fn list_devices(&self) -> (Vec<String>, Vec<String>) {
        let host = cpal::default_host();
        fn names<I: Iterator<Item = cpal::Device>>(iter: Option<I>) -> Vec<String> {
            iter.map(|ds| ds.filter_map(|d| d.name().ok()).collect())
                .unwrap_or_default()
        }
        (names(host.input_devices().ok()), names(host.output_devices().ok()))
    }
}

impl Drop for CpalAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// The microphone's permission asked once and the audio session put where an input exists:
/// an Ambient session (what the game has without a microphone) has no input at all, which cpal
/// meets as "no usable microphone format". PlayAndRecord, mixed with other apps' sound and on
/// the speaker, as the game's own voice chat uses it.
#[cfg(target_os = "ios")]
fn prepare_session() {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::NSString;
    use std::sync::Once;

    fn session() -> Option<Retained<AnyObject>> {
        // SAFETY: a class method returning the shared session; any thread may call it.
        unsafe { msg_send![class!(AVAudioSession), sharedInstance] }
    }

    static ASK: Once = Once::new();
    ASK.call_once(|| {
        let Some(session) = session() else { return };
        let answered = block2::RcBlock::new(|granted: objc2::runtime::Bool| {
            let _ = granted.as_bool();
        });
        // SAFETY: the session copies the block and calls it once, on any thread.
        let _: () = unsafe { msg_send![&*session, requestRecordPermission: &*answered] };
    });
    let Some(session) = session() else { return };
    let category = NSString::from_str("AVAudioSessionCategoryPlayAndRecord");
    let mode = NSString::from_str("AVAudioSessionModeDefault");
    // mixWithOthers | allowBluetooth | defaultToSpeaker.
    let options: usize = 0x1 | 0x4 | 0x8;
    // SAFETY: `setCategory:mode:options:error:` with two strings, the options' bits and no
    // error wanted (the BOOL says enough).
    let _: bool = unsafe {
        msg_send![
            &*session,
            setCategory: &*category,
            mode: &*mode,
            options: options,
            error: std::ptr::null_mut::<*mut AnyObject>()
        ]
    };
    // SAFETY: `setActive:error:`, no error wanted.
    let _: bool = unsafe {
        msg_send![
            &*session,
            setActive: true,
            error: std::ptr::null_mut::<*mut AnyObject>()
        ]
    };
}

#[cfg(not(target_os = "ios"))]
fn prepare_session() {}

fn open_streams(
    host: &cpal::Host,
    choice: &DeviceChoice,
    mixer: &Arc<Mutex<Mixer>>,
    mic: &Arc<MicQueue>,
) -> (Option<Stream>, Option<Stream>, Devices) {
    prepare_session();
    let (output, out_info) = match pick_device(host, &choice.1, false)
        .ok_or_else(|| "no speakers".into())
        .and_then(|d| open_output(&d, mixer.clone()))
    {
        Ok((stream, name)) => (Some(stream), Ok(name)),
        Err(e) => (None, Err(e)),
    };
    let (input, in_info) = match pick_device(host, &choice.0, true)
        .ok_or_else(|| "no microphone".into())
        .and_then(|d| open_input(&d, mic.clone()))
    {
        Ok((stream, name)) => (Some(stream), Ok(name)),
        Err(e) => (None, Err(e)),
    };
    (
        input,
        output,
        Devices {
            input: in_info,
            output: out_info,
        },
    )
}

fn devices_changed(host: &cpal::Host, choice: &DeviceChoice, active: &Devices) -> bool {
    if active.input.is_err() || active.output.is_err() {
        return true;
    }
    let changed = |requested: &Option<String>, input: bool, current: &Result<String, String>| {
        let names = if input {
            host.input_devices()
                .ok()
                .map(|devices| devices.filter_map(|d| d.name().ok()).collect::<Vec<_>>())
        } else {
            host.output_devices()
                .ok()
                .map(|devices| devices.filter_map(|d| d.name().ok()).collect::<Vec<_>>())
        };
        let Some(names) = names else { return false };
        if let Some(requested) = requested {
            return !names.contains(requested);
        }
        let default = if input {
            host.default_input_device()
        } else {
            host.default_output_device()
        }
        .and_then(|d| d.name().ok());
        current.as_ref().ok() != default.as_ref()
    };
    changed(&choice.0, true, &active.input) || changed(&choice.1, false, &active.output)
}

fn choose(
    configs: Vec<cpal::SupportedStreamConfigRange>,
    default: Option<SupportedStreamConfig>,
) -> Option<SupportedStreamConfig> {
    let usable = |f: SampleFormat| {
        matches!(
            f,
            SampleFormat::F32
                | SampleFormat::I16
                | SampleFormat::I32
                | SampleFormat::U16
                | SampleFormat::U8
                | SampleFormat::I8
                | SampleFormat::F64
        )
    };
    let at_48k = |c: &cpal::SupportedStreamConfigRange| {
        c.min_sample_rate().0 <= SAMPLE_RATE
            && SAMPLE_RATE <= c.max_sample_rate().0
            && usable(c.sample_format())
    };
    if let Some(best) = configs
        .iter()
        .filter(|c| at_48k(c))
        .min_by_key(|c| (c.channels() == 0, c.channels()))
    {
        return Some(best.with_sample_rate(cpal::SampleRate(SAMPLE_RATE)));
    }
    if let Some(def) = default.filter(|d| usable(d.sample_format())) {
        return Some(def);
    }
    configs
        .into_iter()
        .find(|c| usable(c.sample_format()))
        .map(|c| c.with_max_sample_rate())
}

fn pick_device(host: &cpal::Host, wanted: &Option<String>, input: bool) -> Option<cpal::Device> {
    fn find_by_name<I: Iterator<Item = cpal::Device>>(iter: Option<I>, name: &str) -> Option<cpal::Device> {
        iter?.find(|d| d.name().ok().as_deref() == Some(name))
    }
    if let Some(name) = wanted {
        let found = if input {
            find_by_name(host.input_devices().ok(), name)
        } else {
            find_by_name(host.output_devices().ok(), name)
        };
        if let Some(found) = found {
            return Some(found);
        }
    }
    if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
}

fn open_output(
    device: &cpal::Device,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<(Stream, String), String> {
    let name = device.name().unwrap_or_else(|_| "speakers".into());
    let configs = device
        .supported_output_configs()
        .map(|c| c.collect())
        .unwrap_or_default();
    let supported =
        choose(configs, device.default_output_config().ok()).ok_or("no usable speaker format")?;
    let config: StreamConfig = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => output::<f32>(device, &config, mixer, |v| v),
        SampleFormat::I16 => output::<i16>(device, &config, mixer, |v| (v * 32767.0) as i16),
        SampleFormat::I32 => {
            output::<i32>(device, &config, mixer, |v| (v as f64 * 2147483647.0) as i32)
        }
        SampleFormat::U16 => {
            output::<u16>(device, &config, mixer, |v| ((v + 1.0) * 32767.5) as u16)
        }
        _ => return Err("no usable speaker format".into()),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, name))
}

fn output<T: SizedSample + Send + 'static>(
    device: &cpal::Device,
    config: &StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    convert: fn(f32) -> T,
) -> Result<Stream, String> {
    let channels = config.channels.max(1) as usize;
    let rate = config.sample_rate.0;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let mut m = mixer.lock().unwrap();
                for frame in data.chunks_mut(channels) {
                    let [l, r] = m.sample(rate);
                    record_speaker_frame(l, r);
                    match frame.len() {
                        1 => frame[0] = convert((l + r) * 0.5),
                        _ => {
                            frame[0] = convert(l);
                            frame[1] = convert(r);
                            for s in &mut frame[2..] {
                                *s = convert(0.0);
                            }
                        }
                    }
                }
            },
            |e| eprintln!("voice_chat: speaker error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

fn open_input(device: &cpal::Device, mic: Arc<MicQueue>) -> Result<(Stream, String), String> {
    let name = device.name().unwrap_or_else(|_| "microphone".into());
    let configs = device
        .supported_input_configs()
        .map(|c| c.collect())
        .unwrap_or_default();
    let supported =
        choose(configs, device.default_input_config().ok()).ok_or("no usable microphone format")?;
    let config: StreamConfig = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => input::<f32>(device, &config, mic, |v| v),
        SampleFormat::I16 => input::<i16>(device, &config, mic, |v| v as f32 / 32768.0),
        SampleFormat::I32 => {
            input::<i32>(device, &config, mic, |v| (v as f64 / 2147483648.0) as f32)
        }
        SampleFormat::U16 => input::<u16>(device, &config, mic, |v| v as f32 / 32768.0 - 1.0),
        SampleFormat::U8 => input::<u8>(device, &config, mic, |v| v as f32 / 128.0 - 1.0),
        SampleFormat::I8 => input::<i8>(device, &config, mic, |v| v as f32 / 128.0),
        SampleFormat::F64 => input::<f64>(device, &config, mic, |v| v as f32),
        _ => return Err("no usable microphone format".into()),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, name))
}

fn input<T: SizedSample + Send + 'static>(
    device: &cpal::Device,
    config: &StreamConfig,
    mic: Arc<MicQueue>,
    convert: fn(T) -> f32,
) -> Result<Stream, String> {
    let channels = config.channels.max(1) as usize;
    let mut resampler = Resampler::new(config.sample_rate.0);
    let mut dsp = MobileMicDsp::new();
    let mut raw = Vec::new();
    let mut mono = Vec::new();
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                raw.clear();
                mono.clear();
                for frame in data.chunks(channels) {
                    let sum: f32 = frame.iter().map(|s| convert(*s)).sum();
                    resampler.push(sum / frame.len() as f32, &mut raw);
                }
                mono.extend(raw.iter().map(|&s| dsp.process(s)));
                mic.push(&mono);
            },
            |e| eprintln!("voice_chat: microphone error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
'''
        + MOBILE_MIC_DSP_RS
    ).encode("utf-8")

    # 4. Add `src/skin_resolve.rs` + wire `audio_cpal` & `skin_resolve` into `src/lib.rs` and `src/hooks.rs`!
    files["src/skin_resolve.rs"] = SKIN_RESOLVER_RS.encode("utf-8")
    lib_rs = files["src/lib.rs"].decode("utf-8")
    lib_rs = "mod audio_cpal;\nmod skin_resolve;\n" + lib_rs
    files["src/lib.rs"] = lib_rs.encode("utf-8")

    hooks_rs = files["src/hooks.rs"].decode("utf-8")
    old_guard = "if !host.on(vc::ID) || host.client_session().client_server().is_none() {"
    new_guard = "if !host.on(vc::ID) || host.local_player().is_none() {"
    assert old_guard in hooks_rs, "voice_chat: expected client_server guard not found"
    hooks_rs = hooks_rs.replace(old_guard, new_guard, 1)

    old_tick_done = """        if vc::take_ui_click() {
            host.play_local_sound(&mod_api::SoundPlay::ui("minecraft:ui.button.click"), 0);
        }
        config::save(host);
    }"""
    new_tick_done = r'''        if vc::take_ui_click() {
            host.play_local_sound(&mod_api::SoundPlay::ui("minecraft:ui.button.click"), 0);
        }
        audio_cpal::ensure_installed();
        let raw_addr = host
            .client_session()
            .client_server()
            .and_then(|c| c.address)
            .unwrap_or_default();
        let address = if raw_addr.trim().is_empty() {
            "127.0.0.1".to_owned()
        } else {
            raw_addr
        };
        let (listener, players) = gather_world(&*host);
        let done = vc::tick(
            Some(vc::World {
                address: &address,
                listener,
                players,
                redirect: resolve_voice_host,
            }),
            &config::get,
        );
        if let Ok(id) = mod_api::Identifier::parse("minecraft:custom_payload") {
            for (channel, data) in done.payloads {
                let packet =
                    mod_api::ServerboundPlayPacket::new(id.clone(), payload_body(&channel, &data));
                let _ = host.send_packet(packet);
            }
        }
        for line in done.chat {
            let _ = host.chat_line(mod_api::Text::literal(line));
        }
        config::save(host);
    }'''
    assert old_tick_done in hooks_rs, "voice_chat: expected client_tick_pre anchor not found"

    old_hooks_end = """    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(vc::ID) {
            return Flow::Continue;
        }
        vc::menu_char(event.c);
        Flow::Cancel
    }
}"""
    new_hooks_end = r'''    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(vc::ID) {
            return Flow::Continue;
        }
        vc::menu_char(event.c);
        Flow::Cancel
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut mod_api::RenderGuiPostEvent<'_>) {
        if !host.on(vc::ID) {
            return;
        }
        draw_voice_hud(host, &mut *event.draw, &mut *event.corners);
    }

    fn render_player_post(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::RenderPlayerPostEvent<'_>,
    ) {
        if event.who.local || !host.on(vc::ID) {
            return;
        }
        draw_player_tag_icon(host, event);
    }
}

fn payload_body(channel: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(channel.len() + data.len() + 5);
    let mut n = channel.len() as u32;
    loop {
        let byte = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
    out.extend_from_slice(channel.as_bytes());
    out.extend_from_slice(data);
    out
}

fn resolve_voice_host(address: &str, default_port: u16) -> (String, u16) {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return ("127.0.0.1".to_owned(), default_port);
    }
    if let Some(rest) = trimmed.strip_prefix('[')
        && let Some((v6, tail)) = rest.split_once(']')
    {
        let port = tail
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(default_port);
        return (v6.to_owned(), port);
    }
    if let Some((h, p)) = trimmed.rsplit_once(':')
        && !h.contains(':')
        && let Ok(port) = p.parse::<u16>()
    {
        return (h.to_owned(), port);
    }
    (trimmed.to_owned(), default_port)
}

fn gather_world(host: &dyn ClientHost) -> (Option<vc::mix::Listener>, Vec<(u128, [f64; 3])>) {
    let reads: &dyn mod_api::Host = host;
    let local = host.local_player();
    let local_uuid = local.map(|p| p.uuid());
    let listener = host.camera().map(|c| vc::mix::Listener {
        eye: c.position,
        yaw: c.yaw,
    });
    let (Some(camera), Some(level)) = (
        host.camera(),
        local.and_then(|p| p.entity().level(reads)),
    ) else {
        return (listener, Vec::new());
    };
    let mut uuid_by_name = std::collections::HashMap::new();
    if let Some(tab) = host.client_session().client_tab_list() {
        for entry in tab.entries {
            uuid_by_name.insert(entry.name, entry.uuid);
        }
    }
    let [x, y, z] = camera.position;
    let r = 128.0;
    let players = level
        .entities_in(reads, [x - r, y - r, z - r], [x + r, y + r, z + r])
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.kind(reads).is_some_and(|k| k.id(reads) == "minecraft:player"))
        .filter_map(|e| {
            let pos = e.position(reads)?;
            let name = e.name(reads)?;
            let uuid = *uuid_by_name.get(&name)?;
            if Some(uuid) == local_uuid {
                return None;
            }
            Some((uuid, [pos[0], pos[1] + vc::EYE_HEIGHT, pos[2]]))
        })
        .collect();
    (listener, players)
}

fn draw_face_sprite(draw: &mut dyn mod_api::DrawContext, uuid: u128, skin: Option<&str>, x: f32, y: f32, size: f32) {
    let fallback = skin_resolve::default_skin_for(uuid);
    let chosen = skin.unwrap_or(fallback);
    if !draw.sprite(chosen, [8.0, 8.0, 8.0, 8.0], [x, y, size, size], None) {
        let _ = draw.sprite(fallback, [8.0, 8.0, 8.0, 8.0], [x, y, size, size], None);
        let _ = draw.sprite(fallback, [40.0, 8.0, 8.0, 8.0], [x, y, size, size], None);
    } else {
        let _ = draw.sprite(chosen, [40.0, 8.0, 8.0, 8.0], [x, y, size, size], None);
    }
}

fn draw_voice_hud(
    host: &dyn ClientHost,
    draw: &mut dyn mod_api::DrawContext,
    corners: &mut mod_api::Corners,
) {
    use mod_api::Corner;
    let reads: &dyn mod_api::Host = host;
    if let Some(group) = vc::hud_group() {
        let has_icon = group.icon.is_some_and(|n| skin_resolve::sprite_exists(host, n));
        let icon_w = if has_icon { 12.0 } else { 0.0 };
        let w = icon_w + draw.text_width(&group.text) + 4.0;
        let (x, y) = corners.place(Corner::TopLeft, w, 12.0);
        draw.fill([x, y, w, 12.0], 0x9000_0000);
        if let Some(name) = group.icon.filter(|_| has_icon) {
            let _ = draw.sprite(name, [0.0, 0.0, 16.0, 16.0], [x + 1.0, y + 1.0, 10.0, 10.0], None);
        }
        draw.text(&group.text, [x + icon_w + 2.0, y + 2.0], group.rgb | 0xFF00_0000, true);
    }
    let mute_badge = skin_resolve::sprite_exists(host, "voice_chat:gui/icon_mute");
    let max_heads = (draw.size()[1] / 32.0).floor().max(3.0) as usize;
    let local_uuid = host.local_player().map(|p| p.uuid());
    for head in vc::hud_heads(max_heads) {
        let name_w = draw.text_width(&head.name);
        let w = name_w + 24.0;
        let (x, y) = corners.place(Corner::TopLeft, w, 16.0);
        draw.fill([x, y, w, 16.0], 0x7000_0000);
        let profile_skin = reads
            .player(head.uuid)
            .and_then(|p| p.profile(reads))
            .and_then(|prof| skin_resolve::skin_from_profile(&prof))
            .map(|(loc, _)| loc)
            .or_else(|| {
                (Some(head.uuid) == local_uuid && skin_resolve::sprite_exists(host, "horizon/offline_skin"))
                    .then(|| "horizon/offline_skin".to_owned())
            });
        draw_face_sprite(draw, head.uuid, profile_skin.as_deref(), x + 1.0, y + 1.0, 14.0);
        if !head.talking {
            draw.fill([x + 1.0, y + 1.0, 14.0, 14.0], 0x4000_0000);
        }
        let frame = if head.talking { 0xFFFF_FFFF } else { 0x70AA_AAAA };
        draw.fill([x, y, 16.0, 1.0], frame);
        draw.fill([x, y + 15.0, 16.0, 1.0], frame);
        draw.fill([x, y, 1.0, 16.0], frame);
        draw.fill([x + 15.0, y, 1.0, 16.0], frame);
        if head.muted && mute_badge {
            draw.fill([x + 8.0, y + 8.0, 8.0, 8.0], 0xB010_1014);
            let _ = draw.sprite(
                "voice_chat:gui/icon_mute",
                [0.0, 0.0, 16.0, 16.0],
                [x + 8.0, y + 8.0, 8.0, 8.0],
                None,
            );
        }
        draw.text(
            &head.name,
            [x + 20.0, y + 4.0],
            if head.talking { 0xFFFF_FFFF } else { 0xFFAA_AAAA },
            true,
        );
    }
    for line in vc::hud() {
        let has_icon = line.icon.is_some_and(|n| skin_resolve::sprite_exists(host, n));
        let icon_w = if has_icon { 12.0 } else { 0.0 };
        let w = icon_w + draw.text_width(&line.text) + 4.0;
        let (x, y) = corners.place(Corner::BottomLeft, w, 12.0);
        draw.fill([x, y, w, 12.0], 0x9000_0000);
        if let Some(name) = line.icon.filter(|_| has_icon) {
            let _ = draw.sprite(name, [0.0, 0.0, 16.0, 16.0], [x + 1.0, y + 1.0, 10.0, 10.0], None);
        }
        draw.text(&line.text, [x + icon_w + 2.0, y + 2.0], line.rgb | 0xFF00_0000, true);
    }
}

fn draw_player_tag_icon(host: &dyn ClientHost, event: &mut mod_api::RenderPlayerPostEvent<'_>) {
    const TAG_UNIT: f32 = 0.025;
    const WHITE: &str = "block/white_concrete";
    const FULL_BRIGHT: u32 = 0xf0f0;

    let Some(icon) = vc::name_tag_icon(event.who.name) else { return };
    let Some(camera) = host.camera() else { return };
    let muted = icon.contains("off") || icon.contains("mute") || icon.contains("disconnect");
    let whisper = icon.contains("whisper");
    let argb = if muted {
        0xFFFF_5555
    } else if whisper {
        0xFFFF_AA00
    } else {
        0xFF55_FF55
    };
    let speaker_lines: &[([f32; 2], [f32; 2])] = if muted {
        &[
            ([-3.0, -1.5], [-1.0, -1.5]),
            ([-1.0, -1.5], [1.5, -3.5]),
            ([1.5, -3.5], [1.5, 3.5]),
            ([1.5, 3.5], [-1.0, 1.5]),
            ([-1.0, 1.5], [-3.0, 1.5]),
            ([-3.0, 1.5], [-3.0, -1.5]),
            ([-3.5, -3.5], [3.5, 3.5]),
        ]
    } else {
        &[
            ([-3.0, -1.5], [-1.0, -1.5]),
            ([-1.0, -1.5], [1.5, -3.5]),
            ([1.5, -3.5], [1.5, 3.5]),
            ([1.5, 3.5], [-1.0, 1.5]),
            ([-1.0, 1.5], [-3.0, 1.5]),
            ([-3.0, 1.5], [-3.0, -1.5]),
            ([3.0, -2.0], [3.8, 0.0]),
            ([3.8, 0.0], [3.0, 2.0]),
        ]
    };
    let name_w = host
        .text_width(&mod_api::Text::literal(event.who.name))
        .map_or(event.who.name.len() as f32 * 6.0, |w| w as f32);
    let height = if event.player.baby { 0.9 } else { 1.8 };
    let draw = &mut *event.draw;
    draw.push();
    draw.set_light(FULL_BRIGHT);
    draw.translate([0.0, height + 0.5 - 4.0 * TAG_UNIT, 0.0]);
    draw.rotate_about([0.0, 1.0, 0.0], event.player.body_yaw - camera.yaw - 180.0, [0.0; 3]);
    let offset = (name_w / 2.0 + 9.0) * TAG_UNIT;
    for &(a, b) in speaker_lines {
        let p = |q: [f32; 2]| [offset + q[0] * TAG_UNIT, -q[1] * TAG_UNIT];
        let (pa, pb) = (p(a), p(b));
        let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (nx, ny) = (-dy / len * TAG_UNIT * 0.5, dx / len * TAG_UNIT * 0.5);
        let corners = [
            [pa[0] - nx, pa[1] - ny, 0.0],
            [pb[0] - nx, pb[1] - ny, 0.0],
            [pb[0] + nx, pb[1] + ny, 0.0],
            [pa[0] + nx, pa[1] + ny, 0.0],
        ];
        draw.quad(WHITE, corners, [0.0, 0.0, 1.0, 1.0], argb);
    }
    draw.pop();
}'''
    assert old_hooks_end in hooks_rs, "voice_chat: expected screen_char_typed_pre anchor not found"
    files["src/hooks.rs"] = (
        hooks_rs.replace(old_tick_done, new_tick_done, 1)
        .replace(old_hooks_end, new_hooks_end, 1)
        .encode("utf-8")
    )


TYPED_PAYLOADS_RS = r'''
#[allow(dead_code)]
pub(crate) mod horizon_pe_typed_payloads {
    use std::marker::PhantomData;
    use std::sync::Arc;

    pub struct ToServer<T> {
        id: mod_api::PayloadId,
        _marker: PhantomData<fn(&T)>,
    }

    impl<T> Clone for ToServer<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id.clone(),
                _marker: PhantomData,
            }
        }
    }

    impl<T> std::fmt::Debug for ToServer<T> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("ToServer").field("id", &self.id).finish()
        }
    }

    impl<T: mod_api::PayloadCodec> ToServer<T> {
        pub fn id(&self) -> &mod_api::PayloadId {
            &self.id
        }

        pub fn send(
            &self,
            host: &mut dyn mod_api::ClientHost,
            value: &T,
        ) -> Result<mod_api::PayloadAccepted, mod_api::PayloadSendError> {
            let bytes = mod_api::encode_payload(value, 32_767)
                .map_err(|e| mod_api::PayloadSendError::EncodeFailed(format!("{e:?}")))?;
            host.send_payload_to_server(&self.id, mod_api::PayloadBytes(bytes))
        }

        pub fn reply(
            &self,
            context: &mut dyn mod_api::IPayloadContext,
            value: &T,
        ) -> Result<mod_api::PayloadAccepted, mod_api::PayloadSendError> {
            let bytes = mod_api::encode_payload(value, 32_767)
                .map_err(|e| mod_api::PayloadSendError::EncodeFailed(format!("{e:?}")))?;
            context.reply(&self.id, mod_api::PayloadBytes(bytes))
        }
    }

    pub struct ToClient<T> {
        id: mod_api::PayloadId,
        _marker: PhantomData<fn(&T)>,
    }

    impl<T> Clone for ToClient<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id.clone(),
                _marker: PhantomData,
            }
        }
    }

    impl<T> std::fmt::Debug for ToClient<T> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("ToClient").field("id", &self.id).finish()
        }
    }

    impl<T: mod_api::PayloadCodec> ToClient<T> {
        pub fn id(&self) -> &mod_api::PayloadId {
            &self.id
        }

        pub fn send(
            &self,
            host: &mut dyn mod_api::ServerHost,
            player: mod_api::PlayerRef,
            value: &T,
        ) -> Result<mod_api::PayloadAccepted, mod_api::PayloadSendError> {
            let bytes = mod_api::encode_payload(value, 1_048_576)
                .map_err(|e| mod_api::PayloadSendError::EncodeFailed(format!("{e:?}")))?;
            player.send_payload(host, &self.id, mod_api::PayloadBytes(bytes))
        }

        pub fn reply(
            &self,
            context: &mut dyn mod_api::IPayloadContext,
            value: &T,
        ) -> Result<mod_api::PayloadAccepted, mod_api::PayloadSendError> {
            let bytes = mod_api::encode_payload(value, 1_048_576)
                .map_err(|e| mod_api::PayloadSendError::EncodeFailed(format!("{e:?}")))?;
            context.reply(&self.id, mod_api::PayloadBytes(bytes))
        }
    }

    struct TypedHandler<T, F> {
        handler: F,
        _marker: PhantomData<fn() -> T>,
    }

    impl<T, F> mod_api::IPayloadHandler for TypedHandler<T, F>
    where
        T: mod_api::PayloadCodec + 'static,
        F: Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String> + Send + Sync + 'static,
    {
        fn handle(
            &self,
            payload: mod_api::PayloadBytes,
            context: &mut dyn mod_api::IPayloadContext,
        ) -> Result<(), mod_api::PayloadHandleError> {
            let value = mod_api::decode_payload::<T>(&payload.0)
                .map_err(|e| mod_api::PayloadHandleError::Failed(format!("{e:?}")))?;
            (self.handler)(value, context).map_err(mod_api::PayloadHandleError::Failed)
        }
    }

    pub trait PayloadRegistrarTypedExt {
        fn play_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T>;

        fn play_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T>;

        fn configuration_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T>;

        fn configuration_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T>;

        fn common_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T>;

        fn common_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T>;
    }

    impl PayloadRegistrarTypedExt for mod_api::PayloadRegistrar<'_> {
        fn play_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T> {
            self.play_to_server(
                id.clone(),
                Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                }),
            );
            ToServer {
                id,
                _marker: PhantomData,
            }
        }

        fn play_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T> {
            self.play_to_client(
                id.clone(),
                Some(Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                })),
            );
            ToClient {
                id,
                _marker: PhantomData,
            }
        }

        fn configuration_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T> {
            self.configuration_to_server(
                id.clone(),
                Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                }),
            );
            ToServer {
                id,
                _marker: PhantomData,
            }
        }

        fn configuration_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T> {
            self.configuration_to_client(
                id.clone(),
                Some(Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                })),
            );
            ToClient {
                id,
                _marker: PhantomData,
            }
        }

        fn common_to_server_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToServer<T> {
            self.common_to_server(
                id.clone(),
                Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                }),
            );
            ToServer {
                id,
                _marker: PhantomData,
            }
        }

        fn common_to_client_typed<T: mod_api::PayloadCodec + 'static>(
            &mut self,
            id: mod_api::PayloadId,
            handler: impl Fn(T, &mut dyn mod_api::IPayloadContext) -> Result<(), String>
            + Send
            + Sync
            + 'static,
        ) -> ToClient<T> {
            self.common_to_client(
                id.clone(),
                Some(Arc::new(TypedHandler {
                    handler,
                    _marker: PhantomData,
                })),
            );
            ToClient {
                id,
                _marker: PhantomData,
            }
        }
    }
}
'''


def _rewrite_mod_api_typed_imports(source: str) -> tuple[str, bool]:
    """Strip `ToClient` / `ToServer` from `use mod_api::...` and import the local typed-payload shim."""
    import re

    changed = False

    def fix_brace(match: re.Match[str]) -> str:
        nonlocal changed
        body = match.group(1)
        items = [part.strip() for part in body.split(",")]
        kept = []
        removed = False
        for item in items:
            if item in ("ToClient", "ToServer"):
                removed = True
            elif item:
                kept.append(item)
        if not removed:
            return match.group(0)
        changed = True
        prefix = "#[allow(unused_imports)]\nuse crate::horizon_pe_typed_payloads::{PayloadRegistrarTypedExt as _, ToClient, ToServer};\n"
        if not kept:
            return prefix.rstrip("\n")
        return prefix + "use mod_api::{" + ", ".join(kept) + "};"

    out = re.sub(r"use\s+mod_api::\{([^}]*)\};", fix_brace, source, flags=re.S)
    for single in ("ToClient", "ToServer"):
        pat = rf"use\s+mod_api::{single}\s*;"
        if re.search(pat, out):
            changed = True
            out = re.sub(
                pat,
                "#[allow(unused_imports)]\nuse crate::horizon_pe_typed_payloads::{PayloadRegistrarTypedExt as _, ToClient, ToServer};",
                out,
            )
    return out, changed


def _adapt_typed_payloads(files: dict[str, bytes]) -> bool:
    """Provide `ToClient<T>`, `ToServer<T>`, and `*_typed` registrar methods for newer-SDK mods."""
    if "src/lib.rs" not in files:
        return False
    any_changed = False
    for name in sorted(files):
        if not (name.startswith("src/") and name.endswith(".rs")):
            continue
        try:
            src = files[name].decode("utf-8")
        except UnicodeDecodeError:
            continue
        rewritten, changed = _rewrite_mod_api_typed_imports(src)
        if changed:
            files[name] = rewritten.encode("utf-8")
            any_changed = True
    if any_changed:
        lib_src = files["src/lib.rs"].decode("utf-8")
        if "mod horizon_pe_typed_payloads" not in lib_src:
            files["src/lib.rs"] = (lib_src.rstrip() + "\n" + TYPED_PAYLOADS_RS).encode("utf-8")
    return any_changed


def _normalize_text_newlines(files: dict[str, bytes]) -> dict[str, bytes]:
    """Normalize CRLF -> LF in `.rs` and `.toml` files (Windows-packaged `.hmod` archives)."""
    out = {}
    for name, data in files.items():
        if name.endswith((".rs", ".toml")) and b"\r\n" in data:
            out[name] = data.replace(b"\r\n", b"\n")
        else:
            out[name] = data
    return out


def _adapt_jei_hzn(files: dict[str, bytes]) -> None:
    """Horizon PE: JEI 0.10.12 against this build's mod API, which has no clip stack on
    `DrawContext`, no `MenuRef::slot_kinds` / `MenuSlotKind` and no transfer by recipe id.
    The search text and panel edges draw unclipped; a station transfer quick-moves from the
    player's 36 slots at the menu's end (JEI's own fallback when slots are unnamed); a transfer
    by recipe id says it isn't available here."""

    def edit(name: str, pairs: list[tuple[str, str]]) -> None:
        text = files[name].decode("utf-8")
        for old, new in pairs:
            if old not in text:
                raise SystemExit(f"ios_native_sdk_ports: jei_hzn {name}: {old!r} not found")
            text = text.replace(old, new)
        files[name] = text.encode("utf-8")

    edit("src/render.rs", [
        ("if draw.push_clip(clip).is_ok() {", "if { let _ = clip; true } {"),
        ("if draw.push_clip(edge).is_ok() {", "if { let _ = edge; true } {"),
        ("let _ = draw.pop_clip();", ""),
    ])
    edit("src/ui.rs", [
        ("host.transfer_recipe_id(&id, max);\n                Ok(Some(format!(\"Transfer requested: {id}\")))",
         "let _ = max;\n                Ok(Some(format!(\"Recipe transfer is not available in this build: {id}\")))"),
        ("menu.slot_kinds(host)", "menu.slot_count(host).map(|n| vec![(); n])"),
        ("matches!(kinds[slot], mod_api::MenuSlotKind::Player(_))", "{ let _ = &kinds[slot]; false }"),
    ])


MUSICA_COMPAT_RS = r'''
/// Horizon PE: what this build's mod API lacks, made from what it has. A gradient is drawn as
/// bands of `fill`; there is no clip stack, so clipped text draws unclipped; the corner check
/// keeps the widget where the player put it.
trait PeDrawCompat {
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32);
    fn push_clip(&mut self, rect: [f32; 4]) -> Result<(), ()>;
    fn pop_clip(&mut self) -> Result<(), ()>;
}

impl<T: DrawContext + ?Sized> PeDrawCompat for T {
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32) {
        let bands = ((rect[3] / 2.0).ceil() as usize).clamp(1, 16);
        let h = rect[3] / bands as f32;
        for i in 0..bands {
            let t = if bands == 1 { 0.0 } else { i as f32 / (bands - 1) as f32 };
            let mix = |shift: u32| -> u32 {
                let a = ((top >> shift) & 0xff) as f32;
                let b = ((bottom >> shift) & 0xff) as f32;
                ((a * (1.0 - t) + b * t).round() as u32) & 0xff
            };
            let color = (mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0);
            self.fill([rect[0], rect[1] + h * i as f32, rect[2], h], color);
        }
    }

    fn push_clip(&mut self, _rect: [f32; 4]) -> Result<(), ()> {
        Err(())
    }

    fn pop_clip(&mut self) -> Result<(), ()> {
        Ok(())
    }
}

trait PeHostCompat {
    fn native_corner_shown(&self, corner: mod_api::Corner) -> bool;
}

impl<T: ClientHost + ?Sized> PeHostCompat for T {
    fn native_corner_shown(&self, _corner: mod_api::Corner) -> bool {
        true
    }
}
'''


def _adapt_musica(files: dict[str, bytes]) -> None:
    """Horizon PE: Show the Lyrics Horizon (musica 1.14.4), a WebAssembly mod an iPhone can't run,
    built from its own Rust source as a native catalog mod. Its manifest's [wasm] table becomes a
    [native] one and mod.wasm is dropped; against this build's mod API the gradients are drawn in
    bands, clipping is skipped, photo mode says it isn't available and the beat-swaying camera
    (a hook this build lacks) is left out."""
    import re

    files.pop("mod.wasm", None)
    manifest = files["horizon-mod.toml"].decode("utf-8")
    start = manifest.index("[wasm]")
    rest = manifest[start + len("[wasm]"):]
    nxt = re.search(r"^\[", rest, re.M)
    end = start + len("[wasm]") + (nxt.start() if nxt else len(rest))
    native = ('[native]\ngame = "26.3"\nhorizon = "11cd4438f756aa5ed1fb90802dfde0cf7a9e38be"\n'
              'mixins = "5a64af938ec86b00d53d16a408aabc0038fb3e57"\n')
    files["horizon-mod.toml"] = (manifest[:start] + native + manifest[end:]).encode("utf-8")

    lib = files["src/lib.rs"].decode("utf-8")

    def swap(old: str, new: str) -> None:
        nonlocal lib
        if old not in lib:
            raise SystemExit(f"ios_native_sdk_ports: musica src/lib.rs: {old[:60]!r} not found")
        lib = lib.replace(old, new, 1)

    swap("use mod_api::*;\n", "use mod_api::*;\n" + MUSICA_COMPAT_RS)
    swap('''            let msg = match host.request_screenshot() {
                Ok(()) => "Foto guardada en la carpeta screenshots",
                Err(mod_api::ScreenshotError::Busy) => "Espera, ya se está sacando una foto",
                Err(mod_api::ScreenshotError::BudgetExhausted) => "Ya sacaste demasiadas fotos en esta sesión",
                Err(_) => "No se pudo sacar la foto",
            };''', '''            let msg = "Photo mode isn't available in this build";''')
    head = "    // The camera sways side to side with the beat, if the player wants it.\n    fn camera_roll("
    at = lib.index(head)
    close = lib.index("\n    }\n", at) + len("\n    }\n")
    lib = lib[:at] + lib[close:]
    files["src/lib.rs"] = lib.encode("utf-8")


ADAPTERS = {
    ("universal_viewer", "0.2.1"): _adapt_universal_viewer,
    ("freecam_plus", "2.0.1"): _adapt_freecam_plus,
    ("living_hands", "1.0.1"): _adapt_living_hands,
    ("earshot", "2.1.3"): _adapt_earshot,
    ("voice_chat", "1.0.3"): _adapt_voice_chat,
    ("jei_hzn", "0.10.12"): _adapt_jei_hzn,
    ("musica", "1.14.4"): _adapt_musica,
}


def adapt_for_ios(files: dict[str, bytes]) -> dict[str, bytes]:
    """Return a workspace-build copy of `files` adapted to pure `mod_api` when a known port exists."""
    if "horizon-mod.toml" not in files:
        return files
    normalized = _normalize_text_newlines(files)
    try:
        manifest = tomllib.loads(normalized["horizon-mod.toml"].decode("utf-8"))
    except Exception:
        return files
    key = (manifest.get("id"), manifest.get("version"))
    adapter = ADAPTERS.get(key)
    if adapter is not None:
        copied = dict(normalized)
        adapter(copied)
        _adapt_typed_payloads(copied)
        return copied
    copied = dict(normalized)
    if _adapt_typed_payloads(copied):
        return copied
    return files
