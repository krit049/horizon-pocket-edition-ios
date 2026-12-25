// Subtle Effects: small ambient details around the player, vanilla
// particles only, every family its own switch. An original mod written for
// Horizon's tick hook: the sampler walks a few world cells a frame (the
// engine's own ambient-tick way) for the glow and fire blocks, the local
// player's motion makes the sprint dust, landing puffs and sleeping Z
// clouds, and the mobs show their flames and slime trails. No code,
// assets or feature list from any ambient-detail mod it is named after.
use super::Game;
use horizon_client::particles::ParticleOptions;
use horizon_client::mobs::Species;
use mod_api::{ModParticle, ParticleProvider, ParticleProviders};
use std::sync::Arc;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "subtle_effects";
const NAME: &str = "Subtle Effects";
const VERSION: &str = "1.0.2";

// ---- settings -----------------------------------------------------------------------

static DUST: AtomicBool = AtomicBool::new(true);
static LANDING: AtomicBool = AtomicBool::new(true);
static SNORE: AtomicBool = AtomicBool::new(true);
static BURNING: AtomicBool = AtomicBool::new(true);
static SLIME: AtomicBool = AtomicBool::new(true);
static SPARKLE: AtomicBool = AtomicBool::new(true);
static FIRE: AtomicBool = AtomicBool::new(true);
static LEAVES: AtomicBool = AtomicBool::new(true);
static ON: AtomicBool = AtomicBool::new(true);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

/// The player's choices, read once per session (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    DUST.store(flag(game, "dust", true), Ordering::Relaxed);
    LANDING.store(flag(game, "landing", true), Ordering::Relaxed);
    SNORE.store(flag(game, "snore", true), Ordering::Relaxed);
    BURNING.store(flag(game, "burning", true), Ordering::Relaxed);
    SLIME.store(flag(game, "slime", true), Ordering::Relaxed);
    SPARKLE.store(flag(game, "sparkle", true), Ordering::Relaxed);
    FIRE.store(flag(game, "fire", true), Ordering::Relaxed);
    LEAVES.store(flag(game, "leaves", true), Ordering::Relaxed);
    ON.store(flag(game, "on", true), Ordering::Relaxed);
    *kept = Some(());
}

fn store(game: &mut Game<'_>) {
    let b = |v: bool| if v { "true" } else { "false" };
    for (key, v) in [
        ("dust", DUST.load(Ordering::Relaxed)),
        ("landing", LANDING.load(Ordering::Relaxed)),
        ("snore", SNORE.load(Ordering::Relaxed)),
        ("burning", BURNING.load(Ordering::Relaxed)),
        ("slime", SLIME.load(Ordering::Relaxed)),
        ("sparkle", SPARKLE.load(Ordering::Relaxed)),
        ("fire", FIRE.load(Ordering::Relaxed)),
        ("leaves", LEAVES.load(Ordering::Relaxed)),
        ("on", ON.load(Ordering::Relaxed)),
    ] {
        game.native_set_setting(ID, key, b(v));
    }
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// Original textures need the companion resource pack. Motion is owned by
// the engine's particle provider; no work is done per rendered frame here.
struct SubtleParticle { kind: u8 }
impl ParticleProvider for SubtleParticle {
    fn tick(&self, p: &mut ModParticle) {
        if p.age == 1 {
            p.lifetime = match self.kind { 0 => 26, 1 => 28, _ => 100 };
        }
        let remaining = (p.lifetime - p.age).max(0) as f32;
        match self.kind {
            0 => { // Small drifting sprint/landing puff.
                p.position[0] += p.velocity[0]; p.position[1] += p.velocity[1]; p.position[2] += p.velocity[2];
                for v in &mut p.velocity { *v *= 0.90; }
                // A short, blocky puff: it expands quickly then eases out,
                // and fades only near the end. size is a half-width in blocks.
                let grow = (p.age as f32 / 20.0).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - grow) * (1.0 - grow);
                p.size = 0.06 + 0.34 * ease;
                p.rgba[3] = (remaining / 8.0).clamp(0.0, 1.0) * 0.88;
            }
            1 => { // A slow, twinkling item sparkle.
                p.position[0] += p.velocity[0]; p.position[1] += p.velocity[1]; p.position[2] += p.velocity[2];
                let pulse = ((p.age as f32 * 0.35).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                p.size = 0.035 + 0.035 * pulse;
                p.rgba[3] = (remaining / 8.0).clamp(0.0, 1.0) * pulse;
            }
            _ => { // A flat patch on the floor, growing then fading.
                p.size = 0.25 + (p.age as f32 / 10.0).clamp(0.0, 1.0) * 0.12;
                p.rgba[3] = (remaining / 25.0).clamp(0.0, 1.0) * 0.72;
            }
        }
    }
}
pub(super) fn register_all(providers: &mut dyn ParticleProviders) {
    for (name, kind) in [("subtle_effects:dust",0), ("subtle_effects:sparkle",1), ("subtle_effects:slime",2)] {
        providers.register(name.into(), Arc::new(SubtleParticle { kind }));
    }
}
fn custom_spawn(game: &mut Game<'_>, name: &str, p: [f64; 3], v: [f64; 3]) {
    game.particles.create(&ParticleOptions::named(name), p, v);
}

// ---- the sampler --------------------------------------------------------------------

/// The tick count and a small deterministic generator, so the details
/// breathe without a random source of their own.
static TICKS: AtomicU32 = AtomicU32::new(0);
static SEED: Mutex<u32> = Mutex::new(0x5EED_1234);

fn rng() -> u32 {
    let mut s = SEED.lock().unwrap_or_else(|e| e.into_inner());
    *s = s.wrapping_mul(1_934_605_431).wrapping_add(7_727_589);
    *s
}

/// The vertical fall of the last tick, for the landing puff.
static PREV_FALL: Mutex<f64> = Mutex::new(0.0);

fn spawn(game: &mut Game<'_>, ty: &str, p: [f64; 3], v: [f64; 3]) {
    if ty.starts_with("subtle_effects:") {
        custom_spawn(game, ty, p, v);
        return;
    }
    // The engine's own vanilla types go through `simple` (the type's vanilla
    // implementation); `named` is for a mod's sprite-set types only, and a
    // vanilla name has no sprite set of its own, so it used to spawn nothing.
    use horizon_client::particles::ParticleType as T;
    let ty = match ty {
        "minecraft:cloud" => T::Cloud,
        "minecraft:smoke" => T::Smoke,
        "minecraft:flame" => T::Flame,
        "minecraft:small_flame" => T::SmallFlame,
        "minecraft:item_slime" => T::ItemSlime,
        "minecraft:end_rod" => T::EndRod,
        _ => return,
    };
    game.particles.create(&ParticleOptions::simple(ty), p, v);
}
/// Falling leaves: each leaf block its own vanilla leaf particle, the
/// tinted kinds coloured by their tree (the engine takes the tint from the
/// options), the cherry and the flowering azalea the engine's own pink.
fn leaf_particle(name: &str) -> (horizon_client::particles::ParticleType, Option<[f32; 3]>) {
    use horizon_client::particles::ParticleType as T;
    match name {
        "minecraft:cherry_leaves" | "minecraft:flowering_azalea_leaves" => (T::CherryLeaves, None),
        "minecraft:pale_oak_leaves" => (T::PaleOakLeaves, None),
        "minecraft:birch_leaves" => (T::TintedLeaves, Some([0.66, 0.73, 0.44])),
        "minecraft:jungle_leaves" => (T::TintedLeaves, Some([0.30, 0.51, 0.15])),
        "minecraft:spruce_leaves" => (T::TintedLeaves, Some([0.35, 0.42, 0.35])),
        "minecraft:azalea_leaves" => (T::TintedLeaves, Some([0.35, 0.45, 0.20])),
        "minecraft:acacia_leaves" => (T::TintedLeaves, Some([0.44, 0.52, 0.15])),
        "minecraft:dark_oak_leaves" => (T::TintedLeaves, Some([0.32, 0.35, 0.12])),
        "minecraft:mangrove_leaves" => (T::TintedLeaves, Some([0.55, 0.28, 0.16])),
        _ => (T::TintedLeaves, Some([0.44, 0.57, 0.18])),
    }
}

fn spawn_leaf(
    game: &mut Game<'_>,
    ty: horizon_client::particles::ParticleType,
    color: Option<[f32; 3]>,
    p: [f64; 3],
    v: [f64; 3],
) {
    let mut o = ParticleOptions::simple(ty);
    if let Some([r, g, b]) = color {
        o.color = [r, g, b, 1.0];
    }
    game.particles.create(&o, p, v);
}


/// Blocks that sparkle, by their own name.
const SPARKLE_BLOCKS: &[&str] = &[
    "minecraft:glowstone",
    "minecraft:sea_lantern",
    "minecraft:redstone_block",
    "minecraft:crying_obsidian",
    "minecraft:amethyst_cluster",
    "minecraft:large_amethyst_bud",
    "minecraft:medium_amethyst_bud",
    "minecraft:glow_lichen",
    "minecraft:jack_o_lantern",
    "minecraft:shroomlight",
    "minecraft:ochre_froglight",
    "minecraft:verdant_froglight",
    "minecraft:pearlescent_froglight",
];

/// Blocks that throw sparks, by their own name.
const FIRE_BLOCKS: &[&str] = &[
    "minecraft:fire",
    "minecraft:soul_fire",
    "minecraft:magma_block",
    "minecraft:campfire",
    "minecraft:soul_campfire",
];

fn name_ends_torch(name: &str) -> bool {
    name.ends_with("_torch")
}

/// Every game tick: the sampler. Twelve world cells a frame over a 29 by 21
/// by 29 box around the player (a full sweep every few seconds), plus the
/// player's own details and the mobs'.
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_on(ID) {
        return;
    }
    load_settings(game);
    if !ON.load(Ordering::Relaxed) {
        *PREV_FALL.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;
        return;
    }
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let (px, py, pz) = match game.player.as_ref() {
        Some(p) => (p.position.x, p.position.y, p.position.z),
        None => return,
    };
    let mut player = game.player.take();
    if let Some(p) = player.as_mut() {
        details(game, n, p, [px, py, pz]);
    }
    game.player = player;
    mobs(game, n);
    dropped_sparkles(game, n, [px, py, pz]);
    blocks(game, n, px.floor() as i32, py.floor() as i32, pz.floor() as i32);
}

/// The local player's own details: sprint dust, landing puffs, snoring Z
/// clouds, and a thin smoke while burning.
fn details(game: &mut Game<'_>, n: u32, p: &crate::motion::PlayerMotion, at: [f64; 3]) {
    let speed2 = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z;

    // A small puff when moving on the ground. Test horizontal speed rather
    // than the sprint flag: touch controls do not always set that flag, and
    // the velocity here is already reduced by ground friction.
    if DUST.load(Ordering::Relaxed)
        && p.ground.on_ground
        && speed2 > 0.0036
        && n % 5 == 0
    {
        custom_spawn(
            game,
            "subtle_effects:dust",
            [at[0] - p.velocity.x * 1.25, at[1] + 0.15, at[2] - p.velocity.z * 1.25],
            [-p.velocity.x * 0.08, 0.02, -p.velocity.z * 0.08],
        );
    }

    // A landing puff when a fast fall stops dead.
    let fall = {
        let mut prev = PREV_FALL.lock().unwrap_or_else(|e| e.into_inner());
        let prev_v = *prev;
        *prev = p.velocity.y;
        prev_v
    };
    if LANDING.load(Ordering::Relaxed)
        && fall < -0.55
        && p.ground.on_ground
        && p.velocity.y.abs() < 0.08
        && !p.fall_flying
    {
        for i in 0..8 {
            let a = (i as f64) * std::f64::consts::TAU / 8.0;
            custom_spawn(
                game,
                "subtle_effects:dust",
                [at[0] + a.cos() * 0.45, at[1] + 0.1, at[2] + a.sin() * 0.45],
                [a.cos() * 0.03, 0.01, a.sin() * 0.03],
            );
        }
    }

    // Snoring: a slow cloud above the sleeper's head.
    if SNORE.load(Ordering::Relaxed) && p.sleeping && n % 24 == 0 {
        spawn(
            game,
            "minecraft:cloud",
            [at[0] + 0.6, at[1] + 2.1, at[2] + 0.2],
            [0.02, 0.05, 0.01],
        );
    }

    // Burning: thin smoke off the body, vanilla shows the flames itself.
    if BURNING.load(Ordering::Relaxed) && p.fire_ticks > 0 && n % 10 == 0 {
        spawn(
            game,
            "minecraft:smoke",
            [at[0], at[1] + 1.4, at[2]],
            [0.0, 0.03, 0.0],
        );
    }
}

// At most six nearby item sparkles on any tick, to cap iPhone work.
fn dropped_sparkles(game: &mut Game<'_>, n: u32, player: [f64; 3]) {
    if !SPARKLE.load(Ordering::Relaxed) { return; }
    let positions: Vec<[f64; 3]> = game.dropped.iter()
        .filter(|it| n.wrapping_add(it.id) % 16 == 0)
        .filter(|it| {
            let dx = it.position.x - player[0]; let dy = it.position.y - player[1]; let dz = it.position.z - player[2];
            dx * dx + dy * dy + dz * dz <= 144.0
        })
        .take(6).map(|it| [it.position.x, it.position.y + 0.22, it.position.z]).collect();
    for at in positions {
        let r = rng();
        custom_spawn(game, "subtle_effects:sparkle", [at[0] + (r % 9) as f64 * 0.035 - 0.14, at[1], at[2] + ((r >> 8) % 9) as f64 * 0.035 - 0.14], [0.0, 0.009, 0.0]);
    }
}

/// The mobs': flames and smoke on burning ones (a charged blaze burns too),
/// a slime trail under slimes that move, a puff when one lands hard.
fn mobs(game: &mut Game<'_>, n: u32) {
    if !BURNING.load(Ordering::Relaxed)
        && !SLIME.load(Ordering::Relaxed)
        && !LANDING.load(Ordering::Relaxed)
    {
        return;
    }
    // The spawns this tick asks for, gathered while the mobs borrow, then
    // spawned once the borrow is done (`spawn` needs the game itself).
    let mut adds: Vec<(String, [f64; 3], [f64; 3])> = Vec::new();
    for m in game.mobs.iter_mut() {
        if m.removed {
            continue;
        }
        let at = m.position;
        let moved = (at.x - m.previous.x).abs() + (at.z - m.previous.z).abs() > 0.01;
        let id = m.id;

        if BURNING.load(Ordering::Relaxed) && m.is_on_fire() && (n + id) % 6 == 0 {
            let r = rng();
            adds.push(("minecraft:flame".into(), [at.x + (r % 9) as f64 / 20.0 - 0.2, at.y + 0.4, at.z + (r % 7) as f64 / 20.0 - 0.15], [0.0, 0.02, 0.0]));
            if (n + id) % 12 == 0 {
                adds.push(("minecraft:smoke".into(), [at.x, at.y + 1.0, at.z], [0.0, 0.04, 0.0]));
            }
        }
        if BURNING.load(Ordering::Relaxed)
            && m.species() == Species::Blaze
            && m.extra.flag
            && (n + id) % 9 == 0
        {
            adds.push(("minecraft:small_flame".into(), [at.x, at.y + 0.9, at.z], [0.0, 0.01, 0.0]));
        }

        if SLIME.load(Ordering::Relaxed)
            && moved
            && m.on_ground
            && m.kind.id.contains("slime")
            && n.wrapping_add(id) % 8 == 0
        {
            adds.push(("subtle_effects:slime".into(), [at.x, at.y + 0.018, at.z], [0.0, 0.0, 0.0]));
        }

        // A hard landing, seen as a big drop since the last tick onto the
        // ground: a puff at the feet.
        if LANDING.load(Ordering::Relaxed)
            && m.on_ground
            && m.previous.y - at.y > 0.35
            && (n + id) % 2 == 0
        {
            adds.push(("minecraft:cloud".into(), [at.x, at.y + 0.1, at.z], [0.0, 0.01, 0.0]));
        }
    }
    for (ty, at, v) in &adds {
        spawn(game, ty, *at, *v);
    }
}

/// The world cells: sparkles off the glow blocks, sparks off the fire ones.
/// Twelve cells a frame over the box, a full sweep every few seconds.
fn blocks(game: &mut Game<'_>, n: u32, px: i32, py: i32, pz: i32) {
    if !SPARKLE.load(Ordering::Relaxed) && !FIRE.load(Ordering::Relaxed) && !LEAVES.load(Ordering::Relaxed) {
        return;
    }
    for _ in 0..12 {
        let r = rng();
        let ox = (r % 29) as i32 - 14;
        let oy = ((r >> 5) % 21) as i32 - 12;
        let oz = ((r >> 10) % 29) as i32 - 14;
        let (x, y, z) = (px + ox, py + oy, pz + oz);
        let here = game.world.block(x, y, z);
        let name = game.res.facts().get(here).name.clone();
        let cx = f64::from(x) + 0.5;
        let cy = f64::from(y);
        let cz = f64::from(z) + 0.5;

        if SPARKLE.load(Ordering::Relaxed)
            && n % 2 == 0
            && SPARKLE_BLOCKS.contains(&&*name)
            && rng() % 100 < 9
        {
            spawn(
                game,
                "minecraft:end_rod",
                [cx + (rng() % 9) as f64 / 20.0 - 0.2, cy + 0.55, cz + (rng() % 9) as f64 / 20.0 - 0.2],
                [(rng() % 3) as f64 / 200.0 - 0.007, 0.02, (rng() % 3) as f64 / 200.0 - 0.007],
            );
            continue;
        }

        if FIRE.load(Ordering::Relaxed)
            && (FIRE_BLOCKS.contains(&&*name) || name_ends_torch(&name))
            && rng() % 100 < 11
        {
            spawn(
                game,
                "minecraft:small_flame",
                [cx + (rng() % 7) as f64 / 20.0 - 0.15, cy + 1.05, cz + (rng() % 7) as f64 / 20.0 - 0.15],
                [0.0, 0.015, 0.0],
            );
            continue;
        }

        // Falling leaves under the leaf blocks: the sampler meets a canopy
        // every so often, and a leaf drifts down from under it, its own
        // tree's kind. The engine's leaf particles flutter, swirl and land.
        if LEAVES.load(Ordering::Relaxed)
            && n % 4 == 0
            && name.ends_with("leaves")
            && rng() % 100 < 20
        {
            let (ty, color) = leaf_particle(&name);
            spawn_leaf(
                game,
                ty,
                color,
                [cx + (rng() % 9) as f64 / 20.0 - 0.2, cy - 0.15, cz + (rng() % 9) as f64 / 20.0 - 0.2],
                [0.0, 0.0, 0.0],
            );
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Chi tiết nhỏ cho thế giới: người chạy vắt bụi, đáp đất nặng bật bụi, người ngủ ngáy chữ Z, mob cháy bốc lửa, slime để lại vết, khối phát \
         sáng lấp lánh, đuốc/trại lửa bắn tia lửa và lá rơi từ tán cây. Chỉ \
         dùng particle vanilla, mỗi nhóm hiệu ứng bật/tắt riêng ở trang cài \
         đặt. Mod viết lại từ đầu, \
         không lấy code/tài nguyên từ mod nào."
    } else {
        "Small world details: sprinters kick up dust, hard landings puff, sleepers snore Z clouds, burning mobs flame, slimes leave a trail, \
         glow blocks sparkle, torches and campfires throw sparks and leaves \
         fall from the canopy. Vanilla particles only, every family its own \
         switch on the page. An original mod, written from scratch."
    };
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{NAME} {VERSION}"),
        description: description.into(),
        keys: Vec::new(),
    });
}

pub(super) fn page(game: &Game<'_>, mod_id: &str, labels: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    let row = |on: bool, vi_label: &str, en_label: &str| -> String {
        let state = if vietnamese() {
            if on { "BẬT" } else { "TẮT" }
        } else {
            if on { "ON" } else { "OFF" }
        };
        if vietnamese() {
            format!("{vi_label}: {state}")
        } else {
            format!("{en_label}: {state}")
        }
    };
    labels.push(row(DUST.load(Ordering::Relaxed), "Bụi chạy", "Sprint dust"));
    labels.push(row(LANDING.load(Ordering::Relaxed), "Đáp đất", "Landing puff"));
    labels.push(row(SNORE.load(Ordering::Relaxed), "Ngáy Zzz", "Snoring Z"));
    labels.push(row(BURNING.load(Ordering::Relaxed), "Lửa mob cháy", "Burning mobs"));
    labels.push(row(SLIME.load(Ordering::Relaxed), "Vết slime", "Slime trail"));
    labels.push(row(SPARKLE.load(Ordering::Relaxed), "Khối phát sáng", "Glow sparkles"));
    labels.push(row(FIRE.load(Ordering::Relaxed), "Tia lửa lửa", "Fire sparks"));
    labels.push(row(LEAVES.load(Ordering::Relaxed), "Lá rơi", "Falling leaves"));
    labels.push(row(ON.load(Ordering::Relaxed), "Bật", "On"));
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => DUST.store(!DUST.load(Ordering::Relaxed), Ordering::Relaxed),
        1 => LANDING.store(!LANDING.load(Ordering::Relaxed), Ordering::Relaxed),
        2 => SNORE.store(!SNORE.load(Ordering::Relaxed), Ordering::Relaxed),
        3 => BURNING.store(!BURNING.load(Ordering::Relaxed), Ordering::Relaxed),
        4 => SLIME.store(!SLIME.load(Ordering::Relaxed), Ordering::Relaxed),
        5 => SPARKLE.store(!SPARKLE.load(Ordering::Relaxed), Ordering::Relaxed),
        6 => FIRE.store(!FIRE.load(Ordering::Relaxed), Ordering::Relaxed),
        7 => LEAVES.store(!LEAVES.load(Ordering::Relaxed), Ordering::Relaxed),
        8 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
