// Wakes Port: foam wakes behind you and behind boats, plus splashes. Foam is flat, translucent
// white quads on the water surface; splashes and spray are vanilla particles. Inspired by Wakes
// (Goby56, GPL-3.0); written from scratch, no code, textures or sounds are copied.

use std::sync::Mutex;
use std::time::Instant;

pub const ID: &str = "wakes_port";
pub const NAME: &str = "Wakes Port";
pub const VERSION: &str = "0.2.0";
pub const DESCRIPTION: &str =
    "Foam wakes behind you and boats, splash when you fall in, bow spray. Wakes (GPL-3.0) idea, original code.";

/// Most foam pieces alive at once.
pub const MAX_NODES: usize = 600;
/// Seconds a piece lives.
pub const LIFE: f64 = 2.6;
/// Slowest speed, in blocks a second, that leaves a wake.
pub const MIN_SPEED: f64 = 0.7;
/// Blocks travelled between two pairs of pieces.
pub const STEP: f64 = 0.3;
/// Sideways drift of a piece, blocks a second.
pub const DRIFT: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Unit direction of travel when it was left.
    pub fwd: [f64; 2],
    /// Unit direction it drifts: out to one side.
    pub side: [f64; 2],
    pub born: f64,
}

pub struct Wake {
    nodes: Vec<Node>,
    last: Option<(f64, f64, f64)>,
    carry: f64,
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l < 1e-9 {
        [1.0, 0.0]
    } else {
        [v[0] / l, v[1] / l]
    }
}

impl Wake {
    pub const fn new() -> Wake {
        Wake { nodes: Vec::new(), last: None, carry: 0.0 }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.last = None;
        self.carry = 0.0;
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// The swimmer is at (`x`, `z`) at time `t` seconds; `surface` is the water surface under
    /// them (None when they are not on water).
    pub fn update(&mut self, x: f64, z: f64, t: f64, surface: Option<f64>) {
        self.nodes.retain(|n| t - n.born < LIFE);
        let previous = self.last;
        let Some(y) = surface else {
            self.last = None;
            self.carry = 0.0;
            return;
        };
        self.last = Some((x, z, t));
        let Some((px, pz, pt)) = previous else {
            return;
        };
        let (dx, dz, dt) = (x - px, z - pz, t - pt);
        let dist = (dx * dx + dz * dz).sqrt();
        if dt <= 1e-4 || dist > 8.0 || dist / dt < MIN_SPEED {
            return;
        }
        let fwd = unit([dx, dz]);
        self.carry += dist;
        while self.carry >= STEP {
            self.carry -= STEP;
            for sign in [1.0, -1.0] {
                if self.nodes.len() >= MAX_NODES {
                    self.nodes.remove(0);
                }
                self.nodes.push(Node {
                    x,
                    y: y + 0.02,
                    z,
                    fwd,
                    side: [-fwd[1] * sign, fwd[0] * sign],
                    born: t,
                });
            }
        }
    }

    /// The foam alive at `t`, as the four corners of a flat quad and its opacity 0 to 1.
    pub fn shapes(&self, t: f64) -> Vec<([[f64; 3]; 4], f32)> {
        self.nodes.iter().filter_map(|n| crest(n, t)).collect()
    }
}

/// One piece at time `t`: a short crest leaning back from the boat's path, drifting out and
/// fading.
pub fn crest(n: &Node, t: f64) -> Option<([[f64; 3]; 4], f32)> {
    let age = t - n.born;
    if !(0.0..LIFE).contains(&age) {
        return None;
    }
    let k = age / LIFE;
    let centre = [n.x + n.side[0] * DRIFT * age, n.z + n.side[1] * DRIFT * age];
    let axis = unit([-n.fwd[0] * 0.55 + n.side[0] * 0.85, -n.fwd[1] * 0.55 + n.side[1] * 0.85]);
    let across = [-axis[1], axis[0]];
    let half_len = 0.3 + 0.35 * k;
    let half_wid = 0.07 + 0.05 * k;
    let corner = |a: f64, b: f64| {
        [
            centre[0] + axis[0] * half_len * a + across[0] * half_wid * b,
            n.y,
            centre[1] + axis[1] * half_len * a + across[1] * half_wid * b,
        ]
    };
    let alpha = ((1.0 - k).powf(1.5) * 0.6) as f32;
    Some(([corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0), corner(-1.0, 1.0)], alpha))
}

/// The wakes of everything that makes one: 0 is the player, boats are their id + 1.
pub struct Wakes {
    sources: Vec<(u32, Wake, bool)>,
}

impl Wakes {
    pub const fn new() -> Wakes {
        Wakes { sources: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.sources.clear();
    }

    /// `source` is at (`x`, `z`) at time `t`; `surface` as in `Wake::update`.
    pub fn update(&mut self, source: u32, x: f64, z: f64, t: f64, surface: Option<f64>) {
        let at = match self.sources.iter().position(|s| s.0 == source) {
            Some(at) => at,
            None => {
                self.sources.push((source, Wake::new(), false));
                self.sources.len() - 1
            }
        };
        let entry = &mut self.sources[at];
        entry.1.update(x, z, t, surface);
        entry.2 = true;
    }

    /// Ends a frame: what was not updated has gone (it leaves no more foam, and the foam
    /// it left fades); what has faded away is forgotten.
    pub fn end_frame(&mut self, t: f64) {
        for (_, wake, touched) in &mut self.sources {
            if !*touched {
                wake.update(0.0, 0.0, t, None);
            }
        }
        self.sources.retain(|s| s.1.len() > 0 || s.2);
        for s in &mut self.sources {
            s.2 = false;
        }
    }

    pub fn shapes(&self, t: f64) -> Vec<([[f64; 3]; 4], f32)> {
        self.sources.iter().flat_map(|s| s.1.shapes(t)).collect()
    }

    pub fn sources(&self) -> usize {
        self.sources.len()
    }
}

pub static WAKES: Mutex<Wakes> = Mutex::new(Wakes::new());
pub static START: Mutex<Option<Instant>> = Mutex::new(None);

pub fn wakes() -> std::sync::MutexGuard<'static, Wakes> {
    WAKES.lock().unwrap_or_else(|e| e.into_inner())
}

/// The water surface under a point: the block holding it or the one below, if that is water
/// with no water above.
#[cfg(not(test))]
pub fn surface(game: &super::Game<'_>, x: f64, y: f64, z: f64) -> Option<f64> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    for by in [y.floor() as i32, y.floor() as i32 - 1] {
        let here = game.res.facts().get(game.world.block(bx, by, bz));
        if &*here.name != "minecraft:water" {
            continue;
        }
        let above = game.res.facts().get(game.world.block(bx, by + 1, bz));
        if &*above.name == "minecraft:water" {
            continue;
        }
        return Some(f64::from(by) + f64::from(f32::from(here.fluid_level) / 9.0));
    }
    None
}

// ---- splashes (game ticks) ----------------------------------------------------------

/// A small xorshift so the splashes differ, with no dependency.
pub fn rng(seed: &mut u32) -> f64 {
    let mut x = (*seed).max(1);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    f64::from(x % 10_000) / 10_000.0
}

/// How hard a fall into water splashes: 0 for a gentle one, up to 1.
pub fn splash_strength(fall_speed: f64) -> f64 {
    ((fall_speed - 0.15) / 0.9).clamp(0.0, 1.0)
}

/// Positions and velocities for a ring of splash drops at (`x`, `y`, `z`).
pub fn ring(x: f64, y: f64, z: f64, strength: f64, seed: &mut u32) -> Vec<([f64; 3], [f64; 3])> {
    let n = (4.0 + 12.0 * strength) as usize;
    (0..n)
        .map(|i| {
            let angle = (i as f64 + rng(seed)) / n as f64 * std::f64::consts::TAU;
            let out = 0.05 + 0.1 * strength * (0.5 + rng(seed));
            (
                [x + angle.cos() * 0.25, y + 0.05, z + angle.sin() * 0.25],
                [angle.cos() * out, 0.18 + 0.25 * strength * rng(seed), angle.sin() * out],
            )
        })
        .collect()
}

/// Bow spray for something moving at `speed` blocks a tick heading (`dx`, `dz`) (a unit
/// vector): two jets to the sides of the bow.
pub fn bow(x: f64, y: f64, z: f64, dx: f64, dz: f64, speed: f64) -> [([f64; 3], [f64; 3]); 2] {
    let (sx, sz) = (-dz, dx);
    let lift = 0.12 + speed * 0.35;
    let jet = |side: f64| {
        (
            [x + dx * 0.85 + sx * side * 0.42, y + 0.05, z + dz * 0.85 + sz * side * 0.42],
            [sx * side * 0.07 + dx * 0.02, lift, sz * side * 0.07 + dz * 0.02],
        )
    };
    [jet(-1.0), jet(1.0)]
}

pub struct Mover {
    pub last_y: Option<f64>,
    pub in_water: bool,
    pub ticks: u32,
    pub seed: u32,
}

pub static MOVER: Mutex<Mover> = Mutex::new(Mover { last_y: None, in_water: false, ticks: 0, seed: 0x9E37_79B1 });

/// Every game tick: a splash when the player falls into water, and spray at the bow of
/// every boat under way.
#[cfg(not(test))]
pub(super) fn tick(game: &mut super::Game<'_>) {
    use horizon_client::particles::{ParticleOptions, ParticleType as T};
    if !game.native_on(ID) {
        return;
    }
    let mut adds: Vec<(T, [f64; 3], [f64; 3])> = Vec::new();
    {
        let mut mv = MOVER.lock().unwrap_or_else(|e| e.into_inner());
        mv.ticks = mv.ticks.wrapping_add(1);
        if let Some(camera) = game.camera() {
            let [x, y, z] = camera.position;
            let water = surface(game, x, y, z);
            if let (Some(last), Some(top)) = (mv.last_y, water) {
                let strength = splash_strength(last - y);
                if !mv.in_water && strength > 0.0 {
                    let mut seed = mv.seed;
                    for (p, v) in ring(x, top, z, strength, &mut seed) {
                        adds.push((T::Splash, p, v));
                    }
                    for k in 0..(2.0 + 6.0 * strength) as usize {
                        adds.push((T::Bubble, [x + 0.1 * k as f64 - 0.2, top - 0.4, z], [0.0, 0.05, 0.0]));
                    }
                    mv.seed = seed;
                }
            }
            mv.in_water = water.is_some();
            mv.last_y = Some(y);
        } else {
            mv.last_y = None;
            mv.in_water = false;
        }
        let ticks = mv.ticks;
        for boat in game.boats.iter() {
            let speed2 = boat.velocity.x * boat.velocity.x + boat.velocity.z * boat.velocity.z;
            if speed2 < 0.004 || !boat.in_liquid() || (ticks + u32::from(boat.id)) % 2 != 0 {
                continue;
            }
            let speed = speed2.sqrt();
            let (dx, dz) = (boat.velocity.x / speed, boat.velocity.z / speed);
            for (p, v) in bow(boat.position.x, boat.position.y + 0.08, boat.position.z, dx, dz, speed) {
                adds.push((T::Splash, p, v));
            }
        }
    }
    for (ty, at, v) in adds.iter().take(24) {
        game.particles.create(&ParticleOptions::simple(*ty), *at, *v);
    }
}

/// Seconds since the first call.
pub fn now() -> f64 {
    let mut start = START.lock().unwrap_or_else(|e| e.into_inner());
    start.get_or_insert_with(Instant::now).elapsed().as_secs_f64()
}

/// 0xAARRGGBB white at `alpha` 0 to 1.
pub fn white(alpha: f32) -> u32 {
    (((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24) | 0x00FF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moving_swimmer_leaves_pairs() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        for i in 1..=20 {
            let t = i as f64 * 0.05;
            w.update(i as f64 * 0.1, 0.0, t, Some(63.0)); // 2 blocks a second
        }
        assert!(w.len() >= 10 && w.len() % 2 == 0, "{}", w.len());
    }

    #[test]
    fn standing_still_or_on_land_leaves_nothing() {
        let mut w = Wake::new();
        for i in 0..40 {
            w.update(0.0, 0.0, i as f64 * 0.05, Some(63.0));
        }
        assert_eq!(w.len(), 0);
        for i in 0..40 {
            w.update(i as f64, 0.0, i as f64 * 0.05, None);
        }
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn a_teleport_leaves_nothing_and_pieces_expire() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        w.update(500.0, 0.0, 0.05, Some(63.0));
        assert_eq!(w.len(), 0);
        w.update(500.0, 0.0, 0.1, Some(63.0));
        w.update(501.0, 0.0, 0.2, Some(63.0));
        assert!(w.len() > 0);
        w.update(501.0, 0.0, 100.0, None);
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn the_cap_holds() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        for i in 1..2000 {
            w.update(i as f64 * 0.2, 0.0, i as f64 * 0.001, Some(63.0));
        }
        assert!(w.len() <= MAX_NODES);
    }

    #[test]
    fn several_sources_share_a_frame() {
        let mut ws = Wakes::new();
        for i in 0..20u32 {
            let t = f64::from(i) * 0.05;
            ws.update(0, f64::from(i) * 0.1, 0.0, t, Some(63.0));
            ws.update(7, 10.0, f64::from(i) * 0.1, t, Some(63.0));
            ws.end_frame(t);
        }
        assert_eq!(ws.sources(), 2);
        assert!(!ws.shapes(1.0).is_empty());
        // Source 7 stops being updated: it leaves no more, and is forgotten once it faded.
        for i in 20..120u32 {
            let t = f64::from(i) * 0.05;
            ws.update(0, f64::from(i) * 0.1, 0.0, t, Some(63.0));
            ws.end_frame(t);
        }
        assert_eq!(ws.sources(), 1);
    }

    #[test]
    fn splashes_scale_with_the_fall() {
        assert_eq!(splash_strength(0.05), 0.0);
        assert!(splash_strength(1.2) == 1.0);
        let mut seed = 1;
        let small = ring(0.0, 63.0, 0.0, 0.1, &mut seed);
        let big = ring(0.0, 63.0, 0.0, 1.0, &mut seed);
        assert!(big.len() > small.len());
        for (p, v) in big.iter().chain(small.iter()) {
            assert!(p.iter().chain(v.iter()).all(|c| c.is_finite()));
            assert!(v[1] > 0.0);
        }
        let jets = bow(0.0, 63.0, 0.0, 1.0, 0.0, 0.3);
        assert!(jets[0].0[2] < 0.0 && jets[1].0[2] > 0.0 && jets[0].0[0] > 0.5);
    }

    #[test]
    fn crests_fade_and_stay_on_the_surface() {
        let n = Node { x: 0.0, y: 63.02, z: 0.0, fwd: [1.0, 0.0], side: [0.0, 1.0], born: 0.0 };
        let (q0, a0) = crest(&n, 0.0).unwrap();
        let (q1, a1) = crest(&n, LIFE * 0.9).unwrap();
        assert!(a0 > a1 && a1 > 0.0);
        assert!(crest(&n, LIFE + 0.1).is_none());
        for c in q0.iter().chain(q1.iter()) {
            assert!((c[1] - 63.02).abs() < 1e-9 && c[0].is_finite() && c[2].is_finite());
        }
        // It drifted out sideways (+z) as it aged.
        assert!(q1[0][2] > q0[0][2] + 0.5);
        assert_eq!(white(1.0), 0xFFFF_FFFF);
        assert_eq!(white(0.0), 0x00FF_FFFF);
    }
}
