// Particular: the ambience particles. Clean-room port of Chailotl's Particular
// (LGPL-3.0) onto Horizon's own particle API: the mod's particle types are
// registered once (`register_particle_providers`), each with its own
// `ParticleProvider` that moves its particles, and the ambient spawner samples
// the world around the player every frame (`tick_particles`), spawning leaves
// under canopies, fireflies at night, cascades and sprays at waterfalls,
// ripples on still water, cave dust at dripstone and bubbles at ender chests.
use super::Game;
use horizon_client::particles::ParticleOptions;
use mod_api::{ModParticle, ParticleProvider, ParticleProviders};
use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}};

pub(super) const ID: &str = "particular";
const NAME: &str = "Particular";
const VERSION: &str = "1.0.0";

// ---- settings -----------------------------------------------------------------------

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
static TICKS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Settings {
    /// Falling leaves under canopies.
    pub leaves: bool,
    /// Fireflies over grass and flowers at night.
    pub fireflies: bool,
    /// Cascades, sprays and ripples at water.
    pub water: bool,
    /// Cave dust at dripstone; ender bubbles at ender chests.
    pub caves: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { leaves: true, fireflies: true, water: true, caves: true }
    }
}

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

pub(super) fn settings(game: &Game<'_>) -> Settings {
    let mut kept = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = *kept {
        return s;
    }
    let d = Settings::default();
    let s = Settings {
        leaves: flag(game, "leaves", d.leaves),
        fireflies: flag(game, "fireflies", d.fireflies),
        water: flag(game, "water", d.water),
        caves: flag(game, "caves", d.caves),
    };
    *kept = Some(s);
    s
}

fn store(game: &mut Game<'_>, s: Settings) {
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    let b = |v: bool| if v { "true" } else { "false" };
    game.native_set_setting(ID, "leaves", b(s.leaves));
    game.native_set_setting(ID, "fireflies", b(s.fireflies));
    game.native_set_setting(ID, "water", b(s.water));
    game.native_set_setting(ID, "caves", b(s.caves));
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the providers ------------------------------------------------------------------
// Every type's motion is its own provider: per-particle data lives in
// `particle.state`, the provider is shared. Fades follow vanilla: alpha runs
// out over the last few ticks.

fn fade(p: &ModParticle, last: i32) -> f32 {
    let left = (p.lifetime - p.age).clamp(0, last) as f32;
    if last <= 0 { 1.0 } else { (left / last as f32).clamp(0.0, 1.0) }
}

/// A falling leaf: it sways side to side as it settles down, fluttering.
struct Leaf { tint: [f32; 3], sway: f64, fall: f64 }

impl ParticleProvider for Leaf {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += self.sway;
        p.state[1] = (p.state[1] + 0.0035).min(self.fall);
        p.position[0] += p.state[0].cos() * 0.02 + p.velocity[0];
        p.position[1] -= p.state[1];
        p.position[2] += (p.state[0] * 0.63).sin() * 0.014 + p.velocity[2];
        p.size = 0.075 + (p.state[0] * 1.3).sin().abs() as f32 * 0.02;
        p.rgba = [self.tint[0], self.tint[1], self.tint[2], fade(p, 8)];
    }
}

/// A conifer needle: small, it falls almost straight, wobbling a little.
struct Needle { tint: [f32; 3] }

impl ParticleProvider for Needle {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += 0.05;
        p.state[1] = (p.state[1] + 0.006).min(0.09);
        p.position[0] += (p.state[0] * 2.1).sin() * 0.006;
        p.position[1] -= p.state[1];
        p.position[2] += (p.state[0] * 1.7).cos() * 0.006;
        p.size = 0.035;
        p.rgba = [self.tint[0], self.tint[1], self.tint[2], fade(p, 10)];
    }
}

/// A big leaf: the azalea's, it rocks slowly from side to side.
struct BigLeaf { tint: [f32; 3] }

impl ParticleProvider for BigLeaf {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += 0.04;
        p.state[1] = (p.state[1] + 0.002).min(0.035);
        p.position[0] += (p.state[0] * 0.9).sin() * 0.03;
        p.position[1] -= p.state[1];
        p.size = 0.14 + (p.state[0] * 0.9).cos().abs() as f32 * 0.02;
        p.rgba = [self.tint[0], self.tint[1], self.tint[2], fade(p, 12)];
    }
}

/// A firefly: it wanders slowly and pulses its glow, as the original's does.
struct Firefly;

impl ParticleProvider for Firefly {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += 0.11;
        p.state[2] += (p.state[3] * 0.07).sin() * 0.08;
        p.position[0] += p.state[1].sin() * 0.02 + p.velocity[0];
        p.position[1] += (p.state[0] * 0.5).sin() * 0.008;
        p.position[2] += p.state[2].cos() * 0.02 + p.velocity[2];
        p.state[1] += 0.013;
        let glow = (p.state[0].sin() * 0.5 + 0.5).powi(2);
        p.rgba = [1.0, 0.92, 0.45, ((0.25 + 0.75 * glow) * f64::from(fade(p, 20))) as f32];
        p.size = 0.06 + glow as f32 * 0.02;
    }
}

/// A cascade: a droplet of a waterfall's face, falling fast in the splash frames.
struct Cascade;

impl ParticleProvider for Cascade {
    fn tick(&self, p: &mut ModParticle) {
        p.position[0] += p.velocity[0];
        p.position[1] += p.velocity[1];
        p.position[2] += p.velocity[2];
        p.velocity[1] = (p.velocity[1] - 0.012).max(-0.5);
        p.frame = ((p.age as u32) % 4);
        p.rgba[3] = fade(p, 4);
    }
}

/// A spray: thrown out at a waterfall's base, it rises and drops back.
struct Spray;

impl ParticleProvider for Spray {
    fn tick(&self, p: &mut ModParticle) {
        p.position[0] += p.velocity[0];
        p.position[1] += p.velocity[1];
        p.position[2] += p.velocity[2];
        p.velocity[1] -= 0.045;
        p.frame = ((p.age as u32) % 4);
        p.rgba = [0.85, 0.92, 1.0, fade(p, 6)];
    }
}

/// A ripple: a ring on still water, it widens as it fades out.
struct Ripple;

impl ParticleProvider for Ripple {
    fn tick(&self, p: &mut ModParticle) {
        p.size = 0.04 + p.age as f32 * 0.014;
        p.rgba = [0.9, 0.95, 1.0, (1.0 - p.age as f32 / p.lifetime.max(1) as f32).clamp(0.0, 1.0) * 0.7];
    }
}

/// Cave dust: a mote drifting in the dark near dripstone.
struct Dust;

impl ParticleProvider for Dust {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += 0.02;
        p.position[0] += (p.state[0] * 0.7).sin() * 0.004 + p.velocity[0];
        p.position[1] -= 0.0015;
        p.position[2] += (p.state[0] * 0.5).cos() * 0.004 + p.velocity[2];
        p.size = 0.02;
        p.rgba = [0.72, 0.66, 0.55, (0.5 * fade(p, 30)).max(0.0)];
    }
}

/// An ender bubble: it rises from an ender chest, wobbling, and pops.
struct Bubble;

impl ParticleProvider for Bubble {
    fn tick(&self, p: &mut ModParticle) {
        p.state[0] += 0.09;
        p.position[0] += (p.state[0] * 1.3).sin() * 0.01 + p.velocity[0];
        p.position[1] += 0.035;
        p.position[2] += (p.state[0] * 1.1).cos() * 0.01 + p.velocity[2];
        p.size = 0.05 + (p.state[0] * 2.0).sin().abs() as f32 * 0.015;
        p.rgba = [0.72, 0.4, 0.9, fade(p, 6)];
    }
}

/// Registers every type the mod owns. The names are the spawner's, below, and
/// the sprite sets live in `assets/particular/particles/<name>.json`.
pub(super) fn register_all(providers: &mut dyn ParticleProviders) {
    let oak = [0.44_f32, 0.57, 0.18];
    providers.register("particular:leaf".into(), Arc::new(Leaf { tint: oak, sway: 0.11, fall: 0.05 }));
    providers.register("particular:leaf_birch".into(), Arc::new(Leaf { tint: [0.66, 0.73, 0.44], sway: 0.13, fall: 0.045 }));
    providers.register("particular:leaf_jungle".into(), Arc::new(Leaf { tint: [0.30, 0.51, 0.15], sway: 0.09, fall: 0.055 }));
    providers.register("particular:leaf_cherry".into(), Arc::new(Leaf { tint: [1.0, 1.0, 1.0], sway: 0.07, fall: 0.03 }));
    providers.register("particular:leaf_conifer".into(), Arc::new(Needle { tint: [0.35, 0.42, 0.35] }));
    providers.register("particular:leaf_big".into(), Arc::new(BigLeaf { tint: [0.35, 0.45, 0.20] }));
    providers.register("particular:firefly".into(), Arc::new(Firefly));
    providers.register("particular:cascade".into(), Arc::new(Cascade));
    providers.register("particular:spray".into(), Arc::new(Spray));
    providers.register("particular:ripple".into(), Arc::new(Ripple));
    providers.register("particular:dust".into(), Arc::new(Dust));
    providers.register("particular:bubble".into(), Arc::new(Bubble));
}

// ---- the ambient spawner ------------------------------------------------------------

fn spawn(game: &mut Game<'_>, ty: &str, p: [f64; 3], v: [f64; 3]) {
    game.particles.create(&ParticleOptions::named(ty), p, v);
}

/// The world around the player, sampled. Twelve cells a frame over a 33 by 21
/// by 33 box (a full sweep every few seconds), each cell checked by block name,
/// as the engine's own ambient ticks are. Spawns keep to the family's switch.
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_on(ID) {
        return;
    }
    let s = settings(game);
    let Some(p) = game.native_player() else {
        return;
    };
    let ticks = TICKS.fetch_add(1, Ordering::Relaxed);
    let px = p.x as i32;
    let py = p.y as i32;
    let pz = p.z as i32;
    let day_time = game.world.day_time as i64;
    let of_day = day_time.rem_euclid(24_000);
    let night = (13_000..=22_500).contains(&of_day);
    let mut rng = (day_time as u64)
        .wrapping_mul(6_364_136_223_846_793_005)
        ^ 0xB502_6AF5_A0E1_A6A7
        ^ ticks.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        | 1;
    for _ in 0..12 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let ox = (rng % 33) as i32 - 16;
        rng ^= rng << 13;
        let oy = (rng % 21) as i32 - 6;
        rng ^= rng << 13;
        let oz = (rng % 33) as i32 - 16;
        let x = px + ox;
        let y = py + oy;
        let z = pz + oz;
        let here = game.world.block(x, y, z);
        let name = game.res.facts().get(here).name.clone();
        let above = game.world.block(x, y + 1, z);
        let below = game.world.block(x, y - 1, z);
        let above_name = game.res.facts().get(above).name.clone();
        let below_name = game.res.facts().get(below).name.clone();
        let cx = f64::from(x) + 0.5;
        let cy = f64::from(y);
        let cz = f64::from(z) + 0.5;

        // Falling leaves, by the leaf's own kind.
        if s.leaves
            && name.len() > 7
            && &name[name.len() - 7..] == "_leaves"
            && rng % 100 < 10
        {
            let ty = match &*name {
                "minecraft:cherry_leaves" => "particular:leaf_cherry",
                "minecraft:spruce_leaves" => "particular:leaf_conifer",
                "minecraft:azalea_leaves" | "minecraft:flowering_azalea_leaves" => "particular:leaf_big",
                "minecraft:birch_leaves" => "particular:leaf_birch",
                "minecraft:jungle_leaves" => "particular:leaf_jungle",
                _ => "particular:leaf",
            };
            spawn(
                game,
                ty,
                [cx + (rng % 7) as f64 / 10.0 - 0.3, cy + 0.9, cz + (rng % 7) as f64 / 10.0 - 0.3],
                [0.0, 0.0, 0.0],
            );
            continue;
        }

        // Fireflies at night, over grass and flowers.
        if s.fireflies
            && night
            && rng % 100 < 7
            && matches!(
                &*name,
                "minecraft:grass_block"
                    | "minecraft:poppy"
                    | "minecraft:dandelion"
                    | "minecraft:oxeye_daisy"
                    | "minecraft:cornflower"
                    | "minecraft:azure_bluet"
            )
        {
            spawn(game, "particular:firefly", [cx, cy + 1.3, cz], [0.0, 0.0, 0.0]);
            continue;
        }

        // Water: cascades on a falling column's face, sprays and ripples at its
        // base, a ripple on still water now and then.
        if s.water && &*name == "minecraft:water" {
            let falls = &*above_name == "minecraft:water";
            if !falls && &*below_name == "minecraft:water" && rng % 100 < 22 {
                // A column's top: droplets torn off its face.
                let side = rng % 4;
                let (dx, dz) = match side {
                    0 => (0.45, 0.0),
                    1 => (-0.45, 0.0),
                    2 => (0.0, 0.45),
                    _ => (0.0, -0.45),
                };
                spawn(game, "particular:cascade", [cx + dx, cy + 0.7, cz + dz], [0.0, -0.42, 0.0]);
            } else if falls && &*below_name != "minecraft:water" && rng % 100 < 30 {
                // A column's base: spray thrown up, a ring on the pool.
                let a = (rng % 360) as f64 / 57.29;
                spawn(
                    game,
                    "particular:spray",
                    [cx, cy + 1.05, cz],
                    [a.sin() * 0.16, 0.24, a.cos() * 0.16],
                );
                if rng % 3 == 0 {
                    spawn(game, "particular:ripple", [cx, cy + 1.06, cz], [0.0, 0.0, 0.0]);
                }
            } else if !falls && rng % 100 < 3 {
                // Still water: a ripple now and then.
                spawn(game, "particular:ripple", [cx, cy + 1.04, cz], [0.0, 0.0, 0.0]);
            }
            continue;
        }

        // Cave dust near dripstone; ender bubbles over an ender chest.
        if s.caves {
            if name.contains("pointed_dripstone") && rng % 100 < 12 {
                spawn(game, "particular:dust", [cx, cy + 0.8, cz], [0.0, 0.0, 0.0]);
            } else if &*name == "minecraft:ender_chest" && rng % 100 < 5 {
                spawn(game, "particular:bubble", [cx, cy + 1.0, cz], [0.0, 0.0, 0.0]);
            }
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Hiệu ứng không khí: lá rơi dưới tán cây, đom đóm ban đêm, thác nước bắn \
         tơ nước, gợn sóng mặt nước, bụi hang động và bong bóng ender. Bật tắt \
         từng hiệu ứng ở trang cài đặt."
    } else {
        "The ambience particles: falling leaves under canopies, fireflies at \
         night, waterfall cascades and sprays, water ripples, cave dust and \
         ender bubbles. Each family switches on its own page."
    };
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{NAME} {VERSION}"),
        description: description.into(),
        keys: Vec::new(),
    });
}

fn on_off(v: bool, vi: bool) -> &'static str {
    match (v, vi) {
        (true, false) => "ON",
        (false, false) => "OFF",
        (true, true) => "BẬT",
        (false, true) => "TẮT",
    }
}

pub(super) fn page(game: &Game<'_>, mod_id: &str, labels: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    let s = settings(game);
    let vi = vietnamese();
    if vi {
        labels.push(format!("Lá rơi: {}", on_off(s.leaves, vi)));
        labels.push(format!("Đom đóm: {}", on_off(s.fireflies, vi)));
        labels.push(format!("Nước: {}", on_off(s.water, vi)));
        labels.push(format!("Hang động: {}", on_off(s.caves, vi)));
    } else {
        labels.push(format!("Leaves: {}", on_off(s.leaves, vi)));
        labels.push(format!("Fireflies: {}", on_off(s.fireflies, vi)));
        labels.push(format!("Water: {}", on_off(s.water, vi)));
        labels.push(format!("Caves: {}", on_off(s.caves, vi)));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut s = settings(game);
    match button {
        0 => s.leaves = !s.leaves,
        1 => s.fireflies = !s.fireflies,
        2 => s.water = !s.water,
        3 => s.caves = !s.caves,
        _ => return,
    }
    store(game, s);
}
