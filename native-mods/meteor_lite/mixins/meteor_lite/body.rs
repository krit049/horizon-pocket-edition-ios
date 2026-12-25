// Meteor Lite's body modules: the game's tick writes the settings, the motion
// tick reads them. Pure standard library, so it compiles wherever motion does.
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

static FLY: AtomicBool = AtomicBool::new(false);
static SPEED: AtomicBool = AtomicBool::new(false);
static NOFALL: AtomicBool = AtomicBool::new(false);
static NOCLIP: AtomicBool = AtomicBool::new(false);
static FLY_OWNED: AtomicBool = AtomicBool::new(false);
static NOCLIP_OWNED: AtomicBool = AtomicBool::new(false);
static UP: AtomicBool = AtomicBool::new(false);
static JETPACK: AtomicBool = AtomicBool::new(false);
static HOVER: AtomicBool = AtomicBool::new(false);
static LOWGRAV: AtomicBool = AtomicBool::new(false);
static GLIDE: AtomicBool = AtomicBool::new(false);
static DOWN: AtomicBool = AtomicBool::new(false);
static FLY_MULT: AtomicU32 = AtomicU32::new(0);
static SPEED_MULT: AtomicU32 = AtomicU32::new(0);
// The modules added in 0.7.0: Jesus, High jump, Air jump, Fast climb and
// Anti void, plus the jump-key edge and the anti-void memory.
static JESUS: AtomicBool = AtomicBool::new(false);
static HIGHJUMP: AtomicBool = AtomicBool::new(false);
static AIRJUMP: AtomicBool = AtomicBool::new(false);
static FASTCLIMB: AtomicBool = AtomicBool::new(false);
static ANTIVOID: AtomicBool = AtomicBool::new(false);
static UP_PREV: AtomicBool = AtomicBool::new(false);
static LAST_GROUND: Mutex<Option<[f64; 3]>> = Mutex::new(None);
// The modules added in 0.8.0: Spider (climb walls) and Strafe (keep the
// speed in the air). The flying boat moves the boat itself, not this body.
static SPIDER: AtomicBool = AtomicBool::new(false);
static STRAFE: AtomicBool = AtomicBool::new(false);
static SPIDER_SPEED: AtomicU32 = AtomicU32::new(0);
static STRAFE_SPEED: AtomicU32 = AtomicU32::new(0);

/// The fields of the player's body the modules change.
pub struct Body<'a> {
    pub flying: &'a mut bool,
    pub flying_speed: &'a mut f32,
    pub spectator: &'a mut bool,
    pub fall_distance: &'a mut f64,
    pub vx: &'a mut f64,
    pub vy: &'a mut f64,
    pub vz: &'a mut f64,
    pub on_ground: bool,
    pub moving: bool,
    /// The player's body is in water (`fluids.was_touching_water`).
    pub in_water: bool,
    /// The player's body is against a wall (`ground.horizontal_collision`).
    pub horizontal_collision: bool,
    /// The block under the feet is a ladder or vine (`on_climbable`).
    pub climbing: bool,
    /// The player's position, written back by Anti void.
    pub px: &'a mut f64,
    pub py: &'a mut f64,
    pub pz: &'a mut f64,
}

/// Vanilla's flying speed.
const BASE_FLY: f32 = 0.05;
/// The fastest ground speed Speed will push to, per tick, at multiplier 1.
const GROUND_CAP: f64 = 0.28;

pub fn body(b: Body<'_>) {
    let fly = FLY.load(Relaxed);
    if fly {
        *b.flying = true;
        *b.flying_speed = BASE_FLY * f32::from_bits(FLY_MULT.load(Relaxed));
        FLY_OWNED.store(true, Relaxed);
    } else if FLY_OWNED.swap(false, Relaxed) {
        *b.flying = false;
        *b.flying_speed = BASE_FLY;
    }
    let noclip = NOCLIP.load(Relaxed);
    if noclip {
        *b.spectator = true;
        NOCLIP_OWNED.store(true, Relaxed);
    } else if NOCLIP_OWNED.swap(false, Relaxed) {
        *b.spectator = false;
    }
    // Flying or noclipping, sneak goes down (a spectator body has no other way).
    if (fly || noclip) && DOWN.load(Relaxed) {
        let mult = f32::from_bits(FLY_MULT.load(Relaxed));
        *b.vy = -f64::from((0.2 + 0.1 * mult).min(1.0));
    }
    // Jetpack (hold jump to climb), Hover (stay put in the air) and Low gravity (fall slowly).
    if !fly && !noclip && !b.on_ground {
        let up = UP.load(Relaxed);
        let down = DOWN.load(Relaxed);
        if JETPACK.load(Relaxed) && up {
            *b.vy = 0.35;
            *b.fall_distance = 0.0;
        } else if HOVER.load(Relaxed) && !down {
            *b.vy = 0.0;
            *b.fall_distance = 0.0;
        } else if LOWGRAV.load(Relaxed) && *b.vy < 0.0 {
            *b.vy *= 0.55;
        }
    }
    // Glide: fall no faster than a feather.
    if GLIDE.load(Relaxed) && !fly && !noclip && !b.on_ground && *b.vy < -0.12 {
        *b.vy = -0.12;
        *b.fall_distance = 0.0;
    }
    if NOFALL.load(Relaxed) {
        *b.fall_distance = 0.0;
    }
    if SPEED.load(Relaxed) && !fly && b.moving && b.on_ground {
        let mult = f64::from(f32::from_bits(SPEED_MULT.load(Relaxed)));
        let cap = GROUND_CAP * mult;
        let now = (*b.vx * *b.vx + *b.vz * *b.vz).sqrt();
        if now < cap {
            let k = 1.0 + 0.12 * (mult - 1.0).max(0.1);
            *b.vx *= k;
            *b.vz *= k;
        }
    }

    // ---- the modules added in 0.7.0 ---------------------------------------

    // Jesus: float on the surface of the water; hold sneak to sink instead.
    if JESUS.load(Relaxed) && b.in_water && !b.on_ground && !fly && !noclip {
        if !DOWN.load(Relaxed) && *b.vy < 0.0 {
            *b.vy = 0.0;
            *b.fall_distance = 0.0;
        }
        if b.moving {
            *b.vx *= 1.4;
            *b.vz *= 1.4;
        }
    }
    // Spider: a wall in the way lifts you.
    if SPIDER.load(Relaxed) && b.horizontal_collision && !fly && !noclip && !b.in_water {
        let speed = f64::from(f32::from_bits(SPIDER_SPEED.load(Relaxed)));
        if *b.vy < speed {
            *b.vy = speed;
        }
    }
    // Strafe: in the air the speed stays where it is set, in the direction of the motion.
    if STRAFE.load(Relaxed) && !fly && !noclip && !b.on_ground && b.moving {
        let now = (*b.vx * *b.vx + *b.vz * *b.vz).sqrt();
        if now > 1e-4 {
            let k = f64::from(f32::from_bits(STRAFE_SPEED.load(Relaxed))) / now;
            *b.vx *= k;
            *b.vz *= k;
        }
    }
    // High jump and Air jump share the jump key's rising edge.
    let up_now = UP.load(Relaxed);
    let up_edge = up_now && !UP_PREV.swap(up_now, Relaxed);
    if up_edge && !fly && !noclip {
        if AIRJUMP.load(Relaxed) && !b.on_ground {
            *b.vy = 0.42;
            *b.fall_distance = 0.0;
        }
        if HIGHJUMP.load(Relaxed) && (b.on_ground || (*b.vy > 0.0 && *b.vy <= 0.43)) {
            *b.vy = 0.62;
        }
    }
    // Fast climb: ladders and vines at running speed (hold sneak to climb down).
    if FASTCLIMB.load(Relaxed) && b.climbing && b.moving && !DOWN.load(Relaxed) {
        *b.vy = 0.3;
    }
    // Anti void: falling out of the world returns you to the last block you
    // stood on; with no memory of one, rise until there is ground again.
    if ANTIVOID.load(Relaxed) {
        if b.on_ground {
            let mut last = LAST_GROUND.lock().unwrap_or_else(|e| e.into_inner());
            *last = Some([*b.px, *b.py, *b.pz]);
        } else if *b.py < -50.0 {
            *b.fall_distance = 0.0;
            let home = LAST_GROUND
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            match home {
                Some([x, y, z]) => {
                    *b.px = x;
                    *b.py = y + 1.0;
                    *b.pz = z;
                    *b.vy = 0.0;
                }
                None => {
                    if *b.vy < 0.6 {
                        *b.vy = 0.6;
                    }
                }
            }
        }
    }
}

/// The settings for the next motion ticks.
pub fn set_more(up: bool, jetpack: bool, hover: bool, low_gravity: bool) {
    UP.store(up, Relaxed);
    JETPACK.store(jetpack, Relaxed);
    HOVER.store(hover, Relaxed);
    LOWGRAV.store(low_gravity, Relaxed);
}

pub fn set(
    fly: bool,
    speed: bool,
    no_fall: bool,
    noclip: bool,
    fly_mult: f32,
    speed_mult: f32,
    down: bool,
    glide: bool,
) {
    DOWN.store(down, Relaxed);
    GLIDE.store(glide, Relaxed);
    FLY.store(fly, Relaxed);
    SPEED.store(speed, Relaxed);
    NOFALL.store(no_fall, Relaxed);
    NOCLIP.store(noclip, Relaxed);
    FLY_MULT.store(fly_mult.to_bits(), Relaxed);
    SPEED_MULT.store(speed_mult.to_bits(), Relaxed);
}

/// The settings of the modules added in 0.7.0, for the next motion ticks.
pub fn set_extra(
    jesus: bool,
    high_jump: bool,
    air_jump: bool,
    fast_climb: bool,
    anti_void: bool,
) {
    JESUS.store(jesus, Relaxed);
    HIGHJUMP.store(high_jump, Relaxed);
    AIRJUMP.store(air_jump, Relaxed);
    FASTCLIMB.store(fast_climb, Relaxed);
    ANTIVOID.store(anti_void, Relaxed);
}

/// The settings of the modules added in 0.8.0, for the next motion ticks.
pub fn set_advanced(spider: bool, spider_speed: f32, strafe: bool, strafe_speed: f32) {
    SPIDER.store(spider, Relaxed);
    SPIDER_SPEED.store(spider_speed.to_bits(), Relaxed);
    STRAFE.store(strafe, Relaxed);
    STRAFE_SPEED.store(strafe_speed.to_bits(), Relaxed);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fly_sets_and_clears_the_body() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vy, mut vz) = (0.05f32, false, 5.0f64, 0.0, 0.0, 0.0);
        set(true, false, true, false, 3.0, 1.6, false, false);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(fl && fd == 0.0 && (fs - 0.15).abs() < 1e-6);
        set(false, false, false, false, 3.0, 1.6, false, false);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(!fl && (fs - 0.05).abs() < 1e-6);
    }

    #[test]
    fn jetpack_climbs_and_hover_holds() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vy, mut vz) = (0.05f32, false, 3.0f64, 0.0, -0.5, 0.0);
        set(false, false, false, false, 3.0, 1.6, false, false);
        set_more(true, true, false, false);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(vy > 0.3 && fd == 0.0);
        set_more(false, false, true, false);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert_eq!(vy, 0.0);
        set_more(false, false, false, true);
        vy = -1.0;
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(vy > -0.6 && vy < 0.0);
        set_more(false, false, false, false);
    }

    #[test]
    fn sneak_goes_down_while_noclipping() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vy, mut vz) = (0.05f32, false, 0.0f64, 0.0, 0.0, 0.0);
        set(false, false, false, true, 3.0, 1.6, true, false);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(sp && vy < -0.3);
        set(false, false, false, false, 3.0, 1.6, true, false);
        vy = 0.0;
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut 0.0, py: &mut 64.0, pz: &mut 0.0 });
        assert!(!sp && vy == 0.0);
    }

    #[test]
    fn jesus_floats_and_the_wall_climbs() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vy, mut vz) = (0.05f32, false, 2.0f64, 1.0, -0.5, 0.0);
        let (mut px, mut py, mut pz) = (0.0f64, 64.0, 0.0f64);
        set(false, false, false, false, 3.0, 1.6, false, false);
        set_more(false, false, false, false);
        set_extra(true, false, false, false, false);
        // In water, falling stops at the surface and the swim gets faster.
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: true, in_water: true, horizontal_collision: false, climbing: false, px: &mut px, py: &mut py, pz: &mut pz });
        assert_eq!(vy, 0.0);
        assert!((vx - 1.4).abs() < 1e-9);
        // Spider: against a wall the body climbs; Strafe: in the air it keeps its speed.
        set_extra(false, false, false, false, false);
        set_advanced(true, 0.2, true, 0.28);
        vy = -0.5;
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: true, in_water: false, horizontal_collision: true, climbing: false, px: &mut px, py: &mut py, pz: &mut pz });
        assert!((vy - 0.2).abs() < 1e-6);
        assert!((vx - 0.28).abs() < 1e-6);
        // With no wall and the feet on the ground, neither applies.
        vy = -0.5;
        vx = 0.1;
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: true, moving: true, in_water: false, horizontal_collision: false, climbing: false, px: &mut px, py: &mut py, pz: &mut pz });
        assert_eq!(vy, -0.5);
        assert!((vx - 0.1).abs() < 1e-9);
        set_advanced(false, 0.2, false, 0.28);
    }

    #[test]
    fn anti_void_returns_to_the_last_ground() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vy, mut vz) = (0.05f32, false, 0.0f64, 0.0, -1.0, 0.0);
        let (mut px, mut py, mut pz) = (10.0f64, 70.0, -3.0f64);
        set(false, false, false, false, 3.0, 1.6, false, false);
        set_extra(false, false, false, false, true);
        // Standing records the spot.
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: true, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut px, py: &mut py, pz: &mut pz });
        // Falling out of the world teleports back to it.
        py = -60.0;
        vy = -1.0;
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vy: &mut vy, vz: &mut vz, on_ground: false, moving: false, in_water: false, horizontal_collision: false, climbing: false, px: &mut px, py: &mut py, pz: &mut pz });
        assert_eq!(px, 10.0);
        assert_eq!(py, 71.0);
        assert_eq!(pz, -3.0);
        assert_eq!(vy, 0.0);
        set_extra(false, false, false, false, false);
    }
}
