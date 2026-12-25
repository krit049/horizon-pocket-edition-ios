// Tidal Port: waves that wash up on beaches and rocky shores. Flat white translucent strips on
// the water roll in toward the land and fade, and splash particles fly up where they break.
// Inspired by Tidal (Superkat32, MIT); written from scratch, no code or textures are copied.

use std::sync::Mutex;
use std::time::Instant;

pub const ID: &str = "tidal_port";
pub const NAME: &str = "Tidal Port";
pub const VERSION: &str = "0.2.0";
pub const DESCRIPTION: &str =
    "Waves roll in and break on shores with splashes. Tidal (MIT) idea, original code.";

/// How far from you, in blocks, shores are looked for.
pub const RADIUS: i32 = 20;
/// Seconds between two looks at the shores.
pub const RESCAN: f64 = 1.5;
/// Seconds one wave takes to roll in.
pub const PERIOD: f64 = 5.5;
/// How far offshore a wave starts, blocks.
pub const REACH: f64 = 3.2;
/// Most strips drawn in a frame (the nearest).
pub const MAX_STRIPS: usize = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    Water,
    Land,
}

/// A water block at the surface with land beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shore {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// From the land out over the water: (-1, 0), (1, 0), (0, -1) or (0, 1).
    pub out: [i32; 2],
}

/// Every shore within `radius` of `centre`; `cell` tells what is at a block.
pub fn scan(centre: [i32; 3], radius: i32, cell: impl Fn(i32, i32, i32) -> Cell) -> Vec<Shore> {
    let mut found = Vec::new();
    for x in centre[0] - radius..=centre[0] + radius {
        for z in centre[2] - radius..=centre[2] + radius {
            // The topmost open water in this column, within a few blocks of the player.
            let surface = (centre[1] - 8..=centre[1] + 6)
                .rev()
                .find(|&y| cell(x, y, z) == Cell::Water && cell(x, y + 1, z) == Cell::Air);
            let Some(y) = surface else {
                continue;
            };
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if cell(x + dx, y, z + dz) == Cell::Land {
                    found.push(Shore { x, y, z, out: [-dx, -dz] });
                }
            }
        }
    }
    found
}

/// Where a wave is on its way in at time `t` seconds: (distance from the land edge, opacity).
pub fn wave(s: &Shore, t: f64) -> (f64, f32) {
    let offset = f64::from(s.x) * 0.113 + f64::from(s.z) * 0.071;
    let phase = (t / PERIOD + offset).rem_euclid(1.0);
    let distance = REACH * (1.0 - phase) + 0.12;
    let alpha = ((phase * std::f64::consts::PI).sin().powf(1.2) * 0.5) as f32;
    (distance, alpha)
}

/// The four corners of the strip for `s` at distance `d` from the land edge.
pub fn strip(s: &Shore, d: f64) -> [[f64; 3]; 4] {
    let (ox, oz) = (f64::from(s.out[0]), f64::from(s.out[1]));
    // The land edge of the block, where its neighbour begins.
    let (ex, ez) = (f64::from(s.x) + 0.5 - ox * 0.5, f64::from(s.z) + 0.5 - oz * 0.5);
    let (cx, cz) = (ex + ox * d, ez + oz * d);
    let (ax, az) = (-oz * 0.5, ox * 0.5); // along the shore, half a block each way
    let (bx, bz) = (ox * 0.18, oz * 0.18); // thickness
    let y = f64::from(s.y) + 0.89 + 0.02;
    [
        [cx + ax + bx, y, cz + az + bz],
        [cx + ax - bx, y, cz + az - bz],
        [cx - ax - bx, y, cz - az - bz],
        [cx - ax + bx, y, cz - az + bz],
    ]
}

pub struct State {
    pub shores: Vec<Shore>,
    pub scanned_at: f64,
    pub scanned_from: [i32; 3],
    pub valid: bool,
}

pub static STATE: Mutex<State> =
    Mutex::new(State { shores: Vec::new(), scanned_at: 0.0, scanned_from: [0; 3], valid: false });
pub static START: Mutex<Option<Instant>> = Mutex::new(None);

pub fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Seconds since the first call.
pub fn now() -> f64 {
    let mut start = START.lock().unwrap_or_else(|e| e.into_inner());
    start.get_or_insert_with(Instant::now).elapsed().as_secs_f64()
}

/// What is at a block, for `scan`.
#[cfg(not(test))]
pub fn cell(game: &super::Game<'_>, x: i32, y: i32, z: i32) -> Cell {
    let state = game.world.block(x, y, z);
    let facts = game.res.facts();
    if facts.is_air(state) {
        return Cell::Air;
    }
    let f = facts.get(state);
    match &*f.name {
        "minecraft:water"
        | "minecraft:seagrass"
        | "minecraft:tall_seagrass"
        | "minecraft:kelp"
        | "minecraft:kelp_plant"
        | "minecraft:bubble_column" => Cell::Water,
        _ if f.full_collision => Cell::Land,
        _ => Cell::Air,
    }
}

/// Where waves are breaking at time `t`: a few shores whose wave is about to reach the land,
/// picked by `seed`, each with a splash position and velocity. At most `max`.
pub fn spray(shores: &[Shore], t: f64, seed: &mut u32, max: usize) -> Vec<([f64; 3], [f64; 3])> {
    let mut out = Vec::new();
    if shores.is_empty() {
        return out;
    }
    for _ in 0..24 {
        if out.len() >= max {
            break;
        }
        let mut x = (*seed).max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *seed = x;
        let s = &shores[x as usize % shores.len()];
        let (d, alpha) = wave(s, t);
        // Only as the wave arrives at the land: close, and still visible.
        if d > 0.7 || alpha < 0.15 {
            continue;
        }
        let q = strip(s, d);
        let (ox, oz) = (f64::from(s.out[0]), f64::from(s.out[1]));
        let jitter = f64::from(x % 100) / 100.0 - 0.5;
        let along = [-oz * jitter, ox * jitter];
        out.push((
            [(q[0][0] + q[2][0]) / 2.0 + along[0], q[0][1] + 0.05, (q[0][2] + q[2][2]) / 2.0 + along[1]],
            [ox * 0.03 - along[0] * 0.02, 0.16 + 0.08 * (f64::from(x % 7) / 7.0), oz * 0.03 - along[1] * 0.02],
        ));
    }
    out
}

pub struct Rng {
    pub seed: u32,
}

pub static RNG: Mutex<Rng> = Mutex::new(Rng { seed: 0x2545_F491 });

/// Every game tick: splashes where the waves break.
#[cfg(not(test))]
pub(super) fn tick(game: &mut super::Game<'_>) {
    use horizon_client::particles::{ParticleOptions, ParticleType as T};
    if !game.native_on(ID) {
        return;
    }
    let t = now();
    let adds = {
        let st = state();
        if !st.valid {
            return;
        }
        let mut rng = RNG.lock().unwrap_or_else(|e| e.into_inner());
        let mut seed = rng.seed;
        let adds = spray(&st.shores, t, &mut seed, 4);
        rng.seed = seed;
        adds
    };
    for (p, v) in adds {
        game.particles.create(&ParticleOptions::simple(T::Splash), p, v);
    }
}

/// Whether the shores should be looked at again.
pub fn stale(st: &State, here: [i32; 3], t: f64) -> bool {
    let moved = (0..3).any(|i| (here[i] - st.scanned_from[i]).abs() > 5);
    !st.valid || moved || t - st.scanned_at > RESCAN
}

pub fn white(alpha: f32) -> u32 {
    (((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24) | 0x00FF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Water for x < 0 at y <= 62, sand for x >= 0 at y <= 62, air above.
    fn beach(x: i32, y: i32, _z: i32) -> Cell {
        if y > 62 {
            Cell::Air
        } else if y < 50 {
            Cell::Land
        } else if x < 0 {
            Cell::Water
        } else {
            Cell::Land
        }
    }

    #[test]
    fn finds_the_waters_edge() {
        let shores = scan([-3, 63, 0], 6, beach);
        assert!(!shores.is_empty());
        for s in &shores {
            assert_eq!((s.x, s.y, s.out), (-1, 62, [-1, 0]));
        }
        assert_eq!(shores.len(), 13);
    }

    #[test]
    fn open_water_has_no_shore() {
        let all_water = |_x: i32, y: i32, _z: i32| if y > 62 { Cell::Air } else { Cell::Water };
        assert!(scan([0, 63, 0], 8, all_water).is_empty());
    }

    #[test]
    fn waves_roll_in_and_fade_at_the_ends() {
        let s = Shore { x: -1, y: 62, z: 0, out: [-1, 0] };
        let (d0, a0) = wave(&s, 0.0);
        let mut last = f64::MAX;
        let mut peak = 0.0f32;
        for i in 0..100 {
            let t = i as f64 * 0.05;
            let (d, a) = wave(&s, t);
            assert!(d >= 0.1 && d <= REACH + 0.2 && (0.0..=0.5).contains(&a));
            peak = peak.max(a);
            let _ = last;
            last = d;
        }
        assert!(peak > 0.4);
        assert!(d0 >= 0.0 && a0 >= 0.0);
        // Over a period the wave comes closer.
        let phase_time = |t: f64| wave(&s, t).0;
        let base = (s.x as f64 * 0.113 + s.z as f64 * 0.071).rem_euclid(1.0) * -PERIOD;
        assert!(phase_time(base + 0.2 * PERIOD) > phase_time(base + 0.8 * PERIOD));
    }

    #[test]
    fn the_strip_sits_over_the_water_beside_the_land() {
        let s = Shore { x: -1, y: 62, z: 0, out: [-1, 0] };
        // The land begins at x = 0; the edge of this water block is x = 0.
        let q = strip(&s, 1.0);
        for c in q {
            assert!(c[0] < 0.0 && (c[1] - 62.91).abs() < 1e-9, "{c:?}");
        }
        // The strip is a block wide along the shore (z).
        let zs: Vec<f64> = q.iter().map(|c| c[2]).collect();
        let span = zs.iter().cloned().fold(f64::MIN, f64::max) - zs.iter().cloned().fold(f64::MAX, f64::min);
        assert!((span - 1.0).abs() < 1e-9);
    }

    #[test]
    fn spray_comes_only_from_arriving_waves() {
        let shores = scan([-3, 63, 0], 6, beach);
        let mut seed = 12345;
        let mut seen = 0;
        for i in 0..400 {
            let t = f64::from(i) * 0.05;
            for (p, v) in spray(&shores, t, &mut seed, 4) {
                assert!(p.iter().chain(v.iter()).all(|c| c.is_finite()));
                assert!(p[0] < 0.2 && p[0] > -1.5, "{p:?}"); // right beside the land edge (x = 0)
                assert!(v[1] > 0.0);
                seen += 1;
            }
        }
        assert!(seen > 20, "{seen}");
        assert!(spray(&[], 0.0, &mut seed, 4).is_empty());
    }

    #[test]
    fn rescan_when_stale() {
        let mut st = State { shores: vec![], scanned_at: 0.0, scanned_from: [0; 3], valid: true };
        assert!(!stale(&st, [1, 0, 1], 0.5));
        assert!(stale(&st, [9, 0, 0], 0.5));
        assert!(stale(&st, [0, 0, 0], 2.0));
        st.valid = false;
        assert!(stale(&st, [0, 0, 0], 0.1));
        assert_eq!(white(1.0), 0xFFFF_FFFF);
    }
}
