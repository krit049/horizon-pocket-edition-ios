// Baritone Lite: walks to a place (`/baritone goto x y z`) or mines the nearest
// block of a kind (`/baritone mine diamond_ore`) by pressing the same keys you
// would. For your own worlds. It plans over plain terrain (walk, jump up one
// block, drop up to three, swim); mining can excavate natural rock to reach enclosed ore.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Mutex;

pub const ID: &str = "baritone_lite";
pub const NAME: &str = "Baritone Lite";
pub const VERSION: &str = "0.4.1";
pub const DESCRIPTION: &str =
    "/bt menu, follow, waypoints, auto-walk and auto-mine. /baritone goto <x y z>, /baritone mine <block>, /baritone stop.";

// ---- planning (no game types) -------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Open,
    Solid,
    Water,
    Danger,
}

pub trait Grid {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell;
}

pub type P = [i32; 3];

fn passable(c: Cell) -> bool {
    matches!(c, Cell::Open | Cell::Water)
}

pub fn standable(g: &impl Grid, p: P) -> bool {
    let feet = g.cell(p[0], p[1], p[2]);
    let head = g.cell(p[0], p[1] + 1, p[2]);
    let below = g.cell(p[0], p[1] - 1, p[2]);
    passable(feet) && passable(head) && (below == Cell::Solid || feet == Cell::Water)
}

#[derive(Clone, Copy, Debug)]
pub enum Goal {
    At(P),
    Column(i32, i32),
}

impl Goal {
    pub fn reached(self, p: P) -> bool {
        match self {
            Goal::At(g) => p[0] == g[0] && p[2] == g[2] && (p[1] - g[1]).abs() <= 1,
            Goal::Column(x, z) => p[0] == x && p[2] == z,
        }
    }
    fn h(self, p: P) -> f32 {
        let (gx, gy, gz) = match self {
            Goal::At(g) => (g[0], g[1], g[2]),
            Goal::Column(x, z) => (x, p[1], z),
        };
        let dx = (p[0] - gx).abs() as f32;
        let dz = (p[2] - gz).abs() as f32;
        let dy = (p[1] - gy).abs() as f32;
        let (a, b) = if dx > dz { (dx, dz) } else { (dz, dx) };
        a + 0.414 * b + dy * 1.5
    }
}

fn moves(g: &impl Grid, p: P, out: &mut Vec<(P, f32)>) {
    out.clear();
    let [x, y, z] = p;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, nz) = (x + dx, z + dz);
        let same = [nx, y, nz];
        if standable(g, same) {
            let wet = if g.cell(nx, y, nz) == Cell::Water {
                2.0
            } else {
                1.0
            };
            out.push((same, wet));
            continue;
        }
        // One up: headroom over the start, then the step.
        let up = [nx, y + 1, nz];
        if passable(g.cell(x, y + 2, z)) && standable(g, up) && g.cell(nx, y, nz) == Cell::Solid {
            out.push((up, 2.0));
            continue;
        }
        // Down one to three.
        if passable(g.cell(nx, y, nz)) && passable(g.cell(nx, y + 1, nz)) {
            for k in 1..=3 {
                if !passable(g.cell(nx, y - k, nz)) {
                    break;
                }
                let d = [nx, y - k, nz];
                if standable(g, d) {
                    out.push((d, 1.0 + 0.6 * k as f32));
                    break;
                }
            }
        }
    }
    for (dx, dz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let side = |a: i32, b: i32| passable(g.cell(a, y, b)) && passable(g.cell(a, y + 1, b));
        if side(x + dx, z) && side(x, z + dz) {
            let d = [x + dx, y, z + dz];
            if standable(g, d) {
                out.push((d, 1.414));
            }
        }
    }
}

pub struct Plan {
    pub path: Vec<P>,
    /// False when the search ran out of nodes: the path ends at the closest
    /// point it found.
    pub complete: bool,
}

pub fn find(g: &impl Grid, start: P, goal: Goal, limit: usize) -> Option<Plan> {
    let key = |c: f32| (c * 100.0) as u32;
    let mut best: HashMap<P, (f32, P)> = HashMap::new();
    let mut open = BinaryHeap::new();
    best.insert(start, (0.0, start));
    open.push(Reverse((key(goal.h(start)), start, 0)));
    let mut closest = (goal.h(start), start);
    let mut scratch = Vec::new();
    let mut expanded = 0usize;
    while let Some(Reverse((_, p, queued_cost))) = open.pop() {
        if queued_cost != key(best[&p].0) {
            continue;
        }
        if goal.reached(p) {
            return Some(Plan {
                path: unwind(&best, p),
                complete: true,
            });
        }
        expanded += 1;
        if expanded > limit {
            break;
        }
        let g_here = best[&p].0;
        moves(g, p, &mut scratch);
        for &(n, cost) in &scratch {
            let g_new = g_here + cost;
            if best.get(&n).is_none_or(|(old, _)| g_new < *old) {
                best.insert(n, (g_new, p));
                let h = goal.h(n);
                if h < closest.0 {
                    closest = (h, n);
                }
                open.push(Reverse((key(g_new + h), n, key(g_new))));
            }
        }
    }
    if closest.1 == start {
        return None;
    }
    Some(Plan {
        path: unwind(&best, closest.1),
        complete: false,
    })
}

fn unwind(best: &HashMap<P, (f32, P)>, end: P) -> Vec<P> {
    let mut path = vec![end];
    let mut at = end;
    while let Some(&(_, parent)) = best.get(&at) {
        if parent == at {
            break;
        }
        path.push(parent);
        at = parent;
    }
    path.reverse();
    path
}

// ---- aiming -----------------------------------------------------------------

fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// Yaw that faces (dx, dz): 0 is south (+z), 90 west (-x).
pub fn yaw_to(dx: f64, dz: f64) -> f32 {
    (-dx).atan2(dz).to_degrees() as f32
}

pub fn pitch_to(dy: f64, flat: f64) -> f32 {
    (-dy).atan2(flat.max(1e-6)).to_degrees() as f32
}

/// `cur` turned toward `target` by at most `max` degrees.
pub fn turn(cur: f32, target: f32, max: f32) -> f32 {
    cur + wrap(target - cur).clamp(-max, max)
}

pub fn parse_coord(word: &str, here: f64) -> Option<i32> {
    let v = if let Some(rest) = word.strip_prefix('~') {
        let off: f64 = if rest.is_empty() { 0.0 } else { rest.parse().ok()? };
        here + off
    } else {
        word.parse::<f64>().ok()?
    };
    (v.is_finite() && v.abs() <= 30_000_000.0).then(|| v.floor() as i32)
}

/// Whether the block `name` is what `want` asks for: `diamond_ore`,
/// `minecraft:diamond_ore`, and the deepslate kind of an ore.
fn allowed(name: &str, hardness: f32) -> bool {
    hardness.is_finite()
        && hardness >= 0.
        && !matches!(
            name.strip_prefix("minecraft:").unwrap_or(name),
            "air"
                | "cave_air"
                | "void_air"
                | "water"
                | "lava"
                | "bubble_column"
                | "bedrock"
                | "barrier"
                | "light"
                | "end_portal"
                | "nether_portal"
                | "end_gateway"
                | "end_portal_frame"
                | "command_block"
                | "repeating_command_block"
                | "chain_command_block"
                | "structure_block"
                | "structure_void"
                | "jigsaw"
                | "fire"
                | "soul_fire"
        )
}
fn bulk_ok(n: &str) -> bool {
    let Some(n) = n
        .strip_prefix("minecraft:")
        .or_else(|| (!n.contains(':')).then_some(n))
    else {
        return false;
    };
    ![
        "chest",
        "barrel",
        "shulker_box",
        "furnace",
        "hopper",
        "dispenser",
        "dropper",
        "smoker",
        "brewing_stand",
        "beacon",
        "spawner",
        "crafter",
        "lectern",
        "jukebox",
        "chiseled_bookshelf",
        "decorated_pot",
        "beehive",
        "bee_nest",
        "campfire",
        "vault",
        "_bed",
        "_sign",
        "_banner",
        "tnt",
        "respawn_anchor",
        "piston",
        "redstone",
        "tripwire",
        "sculk_sensor",
        "pressure_plate",
    ]
    .iter()
    .any(|word| n.contains(word))
}
pub fn matches_block(name: &str, want: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if want == "all" {
        return allowed(name, 0.) && bulk_ok(name);
    }
    want.split(',').any(|w| match w {
        "ores" => n.ends_with("_ore") || n == "ancient_debris",
        "logs" => {
            n.ends_with("_log")
                || n.ends_with("_wood")
                || n.ends_with("_hyphae")
                || matches!(
                    n,
                    "crimson_stem" | "warped_stem" | "stripped_crimson_stem" | "stripped_warped_stem"
                )
        }
        "leaves" => n.ends_with("_leaves"),
        "planks" => n.ends_with("_planks"),
        _ => {
            let id = w.strip_prefix("minecraft:").unwrap_or(w);
            n == id || (id.ends_with("_ore") && n.strip_prefix("deepslate_") == Some(id))
        }
    })
}
fn area(origin: P, at: P) -> bool {
    let dx = at[0] - origin[0];
    let dz = at[2] - origin[2];
    (0..=3).contains(&(at[1] - origin[1])) && dx.abs() <= 5 && dz.abs() <= 5 && dx * dx + dz * dz <= 25
}
fn valid_names(s: &str) -> bool {
    s.len() <= 320
        && s.split(',').count() <= 12
        && s.split(',').all(|n| {
            !n.is_empty()
                && n != "all"
                && n != "*"
                && n.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-.:/".contains(&c))
                && allowed(n, 0.)
        })
}

// ---- the pilot ----------------------------------------------------------------

#[derive(Clone)]
enum Task {
    Idle,
    Goto(Goal),
    Follow(String),
    Mine { name: String, left: u32, origin: P },
}

struct Mining {
    expected: String,
    clearing: bool,
    ore: P,
    stand: P,
    ticks: u32,
    started: bool,
}

struct Pilot {
    task: Task,
    saved: Option<(Goal, String)>,
    paused: bool,
    dimension: String,
    path: Vec<P>,
    at: usize,
    complete: bool,
    last: [f64; 2],
    still: u32,
    fails: u8,
    mining: Option<Mining>,
    /// A block just broken during a mine task: walk onto it to pick its drop up
    /// (position, ticks waited there).
    collect: Option<(P, u8)>,
    skip: Vec<P>,
    pressed: Vec<winit::keyboard::KeyCode>,
}

static PILOT: Mutex<Option<Pilot>> = Mutex::new(None);

fn pilot() -> std::sync::MutexGuard<'static, Option<Pilot>> {
    let mut g = PILOT.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(Pilot {
            task: Task::Idle,
            saved: None,
            paused: false,
            dimension: String::new(),
            path: Vec::new(),
            at: 0,
            complete: true,
            last: [0.0; 2],
            still: 0,
            fails: 0,
            mining: None,
            collect: None,
            skip: Vec::new(),
            pressed: Vec::new(),
        });
    }
    g
}

impl Pilot {
    fn reset_path(&mut self) {
        self.path.clear();
        self.at = 0;
        self.still = 0;
    }
    fn idle(&mut self) {
        self.task = Task::Idle;
        self.paused = false;
        self.dimension.clear();
        self.mining = None;
        self.collect = None;
        self.skip.clear();
        self.fails = 0;
        self.reset_path();
    }
}

// ---- the world as a grid --------------------------------------------------------

struct Terrain<'a, 'g>(&'a crate::game::Game<'g>);

fn classify(name: &str, full: bool) -> Cell {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if n == "water" || n == "bubble_column" || n == "kelp" || n == "seagrass" || n == "tall_seagrass" {
        return Cell::Water;
    }
    if n.contains("lava")
        || n.contains("fire")
        || n.contains("cactus")
        || n == "magma_block"
        || n == "sweet_berry_bush"
        || n == "powder_snow"
        || n == "cobweb"
        || n == "wither_rose"
        || n == "pointed_dripstone"
        || n == "campfire"
        || n == "soul_campfire"
    {
        return Cell::Danger;
    }
    if n.ends_with("_fence")
        || n.ends_with("_wall")
        || n.ends_with("_fence_gate")
        || n.ends_with("_slab")
        || n.ends_with("_stairs")
        || n.ends_with("_door")
        || n.ends_with("_trapdoor")
    {
        return Cell::Danger;
    }
    if full {
        return Cell::Solid;
    }
    Cell::Open
}

impl Grid for Terrain<'_, '_> {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
        let game = self.0;
        let state = game.world.block(x, y, z);
        let facts = game.res.facts();
        if facts.is_air(state) {
            return Cell::Open;
        }
        let f = facts.get(state);
        classify(&f.name, f.full_collision)
    }
}

fn say(game: &mut crate::game::Game<'_>, text: &str) {
    game.native_chat(&format!("[Baritone] {text}"));
}

struct Me {
    x: f64,
    y: f64,
    z: f64,
}

fn me_of(game: &crate::game::Game<'_>) -> Option<Me> {
    let p = game.native_player()?;
    Some(Me {
        x: p.x,
        y: p.y,
        z: p.z,
    })
}

fn feet(me: &Me) -> P {
    [
        me.x.floor() as i32,
        (me.y + 0.01).floor() as i32,
        me.z.floor() as i32,
    ]
}

const MOVE_KEYS: [winit::keyboard::KeyCode; 4] = [
    winit::keyboard::KeyCode::KeyW,
    winit::keyboard::KeyCode::KeyA,
    winit::keyboard::KeyCode::KeyS,
    winit::keyboard::KeyCode::KeyD,
];

fn press(game: &mut crate::game::Game<'_>, p: &mut Pilot, key: winit::keyboard::KeyCode) {
    game.keys.press(key, horizon_client::held::Source::Mod);
    p.pressed.push(key);
}

/// Called after the player's tick: let go of what the pilot pressed.
pub fn release(game: &mut crate::game::Game<'_>) {
    let mut g = pilot();
    let Some(p) = g.as_mut() else { return };
    for key in p.pressed.drain(..) {
        game.keys.release(&key, horizon_client::held::Source::Mod);
    }
}

// ---- commands -------------------------------------------------------------------

pub fn command(game: &mut crate::game::Game<'_>, args: &[&str]) {
    if matches!(args, [] | ["menu"] | ["gui"]) {
        open_menu(game);
        return;
    }
    if matches!(args, ["stop"] | ["cancel"]) {
        reset(game);
        say(game, "stopped");
        return;
    }
    if args == ["status"] {
        say(game, &status());
        return;
    }
    let Some(me) = me_of(game) else {
        return;
    };
    match args {
        ["pause"] | ["resume"] => {
            let mut lock = pilot();
            if let Some(p) = lock.as_mut() {
                if matches!(p.task,Task::Idle) { say(game,"idle"); return; }
                p.paused = args[0]=="pause";
                p.reset_path();
                if p.mining.take().is_some() { game.remote_continue_attack(false); }
            }
            drop(lock);
            release(game);
            say(game,&status());
        }
        ["repath"] => {
            if let Some(p) = pilot().as_mut() { p.reset_path(); p.fails=0; }
            say(game,"path cleared");
        }
        ["follow",name] => {
            if locate(game,name).is_none() { say(game,"player not loaded"); return; }
            start(game,Task::Follow((*name).to_owned()));
            say(game,&format!("following {name}"));
        }
        ["thisway",n] => {
            let Ok(n) = n.parse::<u16>() else { say(game,"thisway 1..4096"); return; };
            if !(1..=4096).contains(&n) { say(game,"thisway 1..4096"); return; }
            let angle=f64::from(game.yaw).to_radians();
            let x=(me.x-angle.sin()*f64::from(n)).floor() as i32;
            let z=(me.z+angle.cos()*f64::from(n)).floor() as i32;
            start(game,Task::Goto(Goal::Column(x,z)));
            say(game,&format!("going to {x} {z}"));
        }
        ["sethome"] => {
            let [x,y,z]=feet(&me);
            if let Some(player)=game.native_player() {
                let Some(id)=scope(game) else { return; };
                game.native_set_setting(ID,&format!("home-{id}"),&format!("{} {x} {y} {z}",player.dimension));
                say(game,"home saved");
            }
        }
        ["home"] | ["waypoint"] | ["death"] => {
            let Some(player)=game.native_player() else { return; };
            let Some(id)=scope(game) else { return; };
            let point = match args[0] {
                "home" => game.native_setting(ID,&format!("home-{id}")),
                "death" => game.native_setting("meteor_lite",&format!("death-at-{id}")),
                _ => game.native_setting("meteor_lite",&format!("waypoint-at-{id}")),
            }.unwrap_or_default();
            let mut fields=point.split_whitespace();
            if args[0]=="home" && fields.next()!=Some(player.dimension) { say(game,"no home in this dimension"); return; }
            let coords:Vec<_>=fields.collect();
            if let [x,y,z]=coords.as_slice() { command(game,&["goto",x,y,z]); }
            else { say(game,"point not set"); }
        }
        ["find",name] => {
            let targets=scan(game,&name.to_ascii_lowercase(),feet(&me),&[],feet(&me));
            if targets.is_empty() { say(game,"block not found in scan"); }
            for (_, [x,y,z]) in targets.into_iter().take(3) {say(game,&format!("{name}: {x} {y} {z}"));}
        }
        ["blacklist"] => {
            let skipped={
                let mut guard=pilot();
                guard.as_mut().and_then(|p| {
                    let target=p.mining.take()?;
                    p.skip.push(target.ore);
                    p.reset_path();
                    Some(target)
                })
            };
            if let Some(target)=skipped {
                if target.started { game.remote_continue_attack(false); }
                say(game,"skipped current target");
            } else { say(game,"no mining target"); }
        }
        ["path"] => {
            let saved=pilot().as_ref().and_then(|p|p.saved.clone());
            match saved {
                Some((goal,id)) if scope(game).as_ref()==Some(&id) => {start(game,Task::Goto(goal));say(game,"going");}
                _ => say(game,"set a goal in this world first"),
            }
        }
        ["goto" | "goal", rest @ ..] => {
            let here = [me.x, me.y, me.z];
            let goal = match rest {
                [x, z] => match (parse_coord(x, here[0]), parse_coord(z, here[2])) {
                    (Some(x), Some(z)) => Some(Goal::Column(x, z)),
                    _ => None,
                },
                [x, y, z] => match (
                    parse_coord(x, here[0]),
                    parse_coord(y, here[1]),
                    parse_coord(z, here[2]),
                ) {
                    (Some(x), Some(y), Some(z)) => Some(Goal::At([x, y, z])),
                    _ => None,
                },
                _ => None,
            };
            let Some(goal) = goal else {
                say(game, "usage: /baritone goto <x> <y> <z> or <x> <z> (~ for here)");
                return;
            };
            if let Some(id)=scope(game) {
                if let Some(p)=pilot().as_mut() { p.saved=Some((goal,id)); }
            }
            if args[0]=="goal" {say(game,"goal saved; /bt path to walk");return;}
            start(game,Task::Goto(goal));
            say(game, "going");
        }
        ["mine", name, rest @ ..] => {
            let mut name=name.to_ascii_lowercase();
            if name=="*" {name="all".into();}
            let all=name=="all";
            if all && rest.is_empty(){say(game,"Use /bt mine all <1-324>. Clears nearby blocks within radius 5, feet to +3. Back up first!");return;}
            let left=match rest {[]=>Some(32u32),[n]=>n.parse().ok(),_=>None};
            let Some(left @ 1..=1000)=left else {say(game,"mine <block> [1..1000]");return;};
            if all && left>324{say(game,"mine all needs 1..324 blocks");return;}
            let mut first=None;
            if name=="look" {
                let Some(hit)=game.pick()else{say(game,"Aim at a block first");return;};
                let [x,y,z]=hit.pos;
                let facts=game.res.facts();let block=facts.get(game.world.block(x,y,z));
                if facts.is_air(game.world.block(x,y,z))||!allowed(&block.name,block.hardness){say(game,"Not a breakable block");return;}
                name=block.name.to_string();first=Some(hit.pos);
            }
            if !all&&!valid_names(&name){say(game,"Use a breakable block ID, logs, ores or look");return;}
            let origin=feet(&me);
            start(game,Task::Mine{name:name.clone(),left,origin});
            if let Some(at)=first {
                if at==[origin[0],origin[1]-1,origin[2]]||!safe_cut(&Terrain(game),at,&|b|material(game,b)){
                    reset(game);say(game,"Unsafe target. Aim beside you, not under your feet.");return;
                }
                if let Some(p)=pilot().as_mut(){p.mining=Some(Mining{expected:name.clone(),ore:at,stand:origin,clearing:false,ticks:0,started:false});}
            }
            say(game,&format!("mining {name} x{left} | /bt stop"));
        }
        ["mine"]=>say(game,"/bt mine <id | look | logs | ores | stone,dirt | all> <1-1000>"),
        _ => say(
            game,
            "/bt menu | goto/goal x [y] z | path | find block | blacklist | thisway n | mine block [n] | follow name | sethome | home | waypoint | death | pause | resume | repath | stop | status",
        ),
    }
}

// ---- the tick -------------------------------------------------------------------

const NODE_LIMIT: usize = 25_000;
const SEARCH: i32 = 24;
const REACH: f64 = 4.3;

pub fn drive(game: &mut crate::game::Game<'_>) {
    if !game.native_on(ID) || game.screen == crate::game::Screen::Dead {
        reset(game);
        return;
    }
    if game.screen != crate::game::Screen::Playing {
        let was_digging = pilot()
            .as_mut()
            .and_then(|p| p.mining.as_mut())
            .is_some_and(|m| std::mem::take(&mut m.started));
        if was_digging {
            game.remote_continue_attack(false);
        }
        return;
    }
    let mut g = pilot();
    let Some(p) = g.as_mut() else { return };
    if p.paused || matches!(p.task, Task::Idle) {
        return;
    }
    let Some(me) = me_of(game) else { return };
    if game.native_player().is_none_or(|me| me.dimension != p.dimension) {
        p.idle();
        return;
    }
    if MOVE_KEYS.iter().any(|k| {
        game.keys.held_by(k, horizon_client::held::Source::Keyboard)
            || game.keys.held_by(k, horizon_client::held::Source::Pad)
    }) {
        if p.mining.is_some() {
            game.remote_continue_attack(false);
        }
        p.idle();
        say(game, "stopped, you moved");
        return;
    }
    let here = feet(&me);

    // Choose or finish a mining target.
    if let Task::Mine { name, left, origin } = p.task.clone() {
        if left == 0 {
            p.idle();
            say(game, "done");
            return;
        }
        if p.mining.is_none() && p.collect.is_none() {
            match pick_target(game, p, &name, here, origin) {
                Some(m) => {
                    p.mining = Some(m);
                    p.reset_path();
                }
                None => {
                    p.idle();
                    say(game, &format!("no safe route to {name}; /bt find {name}"));
                    return;
                }
            }
        }
        if let Some(m) = p.mining.as_mut() {
            let stand = m.stand;
            let near = here[0] == stand[0] && here[2] == stand[2] && (me.y - f64::from(stand[1])).abs() < 1.3;
            if near {
                if dig(game, m, &me) {
                    let clearing = m.clearing;
                    let ore = m.ore;
                    p.mining = None;
                    p.fails = 0;
                    if clearing {
                        p.reset_path();
                        return;
                    }
                    p.skip.push(ore);
                    if let Task::Mine { left, .. } = &mut p.task {
                        *left -= 1;
                    }
                    // Stand on the block just broken so its drop comes in reach.
                    p.collect = Some((ore, 0));
                    p.reset_path();
                } else if p.mining.as_ref().is_some_and(|m| m.ticks > 500) {
                    let ore = p.mining.take().map(|m| m.ore);
                    game.remote_continue_attack(false);
                    p.skip.extend(ore);
                }
                return;
            }
        }
    }

    // Where to walk.
    let goal = match (&p.task, &p.mining, p.collect) {
        // After a break: walk onto the empty block to pick its drop up.
        (Task::Mine { .. }, None, Some((pos, _))) => Goal::At(pos),
        (_, Some(m), _) => Goal::At(m.stand),
        (Task::Goto(goal), _, _) => *goal,
        (Task::Follow(name), _, _) => {
            let Some(pos) = locate(game, name) else {
                p.idle();
                say(game, "player left view");
                return;
            };
            let dist = |a: P, b: P| (a[0] - b[0]).abs().max((a[2] - b[2]).abs());
            if dist(here, pos) <= 2 && (here[1] - pos[1]).abs() <= 2 {
                p.reset_path();
                return;
            }
            if p.path
                .last()
                .is_some_and(|&last| p.complete && (dist(last, pos) > 2 || (last[1] - pos[1]).abs() > 2))
            {
                p.reset_path();
            }
            Goal::At(pos)
        }
        _ => return,
    };
    if goal.reached(here) && p.at >= p.path.len() {
        if let Some((pos, waited)) = p.collect {
            // A moment on the block lets the drop land in pickup range.
            if waited >= 12 {
                p.collect = None;
            } else {
                p.collect = Some((pos, waited + 1));
            }
            return;
        }
        if matches!(p.task, Task::Goto(_)) {
            p.idle();
            say(game, "arrived");
        }
        return;
    }
    if p.at >= p.path.len() {
        let plan = find(&Terrain(game), here, goal, NODE_LIMIT);
        match plan {
            Some(plan) if plan.path.len() > 1 || goal.reached(here) => {
                p.path = plan.path;
                p.at = p.path.len().min(1);
                p.complete = plan.complete;
                p.still = 0;
            }
            _ => {
                if p.collect.is_some() {
                    // The drop can wait: keep mining instead of giving up.
                    p.collect = None;
                    p.fails = 0;
                    p.reset_path();
                    say(game, "drop out of reach");
                    return;
                }
                p.fails += 1;
                if p.fails >= 3 {
                    p.idle();
                    say(game, "no path");
                }
                return;
            }
        }
    }
    walk(game, p, &me);
}

fn walk(game: &mut crate::game::Game<'_>, p: &mut Pilot, me: &Me) {
    use winit::keyboard::KeyCode as K;
    while p.at < p.path.len() {
        let n = p.path[p.at];
        let d = ((me.x - f64::from(n[0]) - 0.5).powi(2) + (me.z - f64::from(n[2]) - 0.5).powi(2)).sqrt();
        if d < 0.35 && (me.y - f64::from(n[1])).abs() < 1.0 {
            p.at += 1;
        } else {
            break;
        }
    }
    if p.at >= p.path.len() {
        p.reset_path();
        return;
    }
    let n = p.path[p.at];
    let (cx, cz) = (f64::from(n[0]) + 0.5, f64::from(n[2]) + 0.5);
    let want = yaw_to(cx - me.x, cz - me.z);
    game.yaw = turn(game.yaw, want, 55.0);
    game.pitch = turn(game.pitch, 0.0, 20.0);
    let facing = wrap(want - game.yaw).abs() < 35.0;
    // Stuck: barely moved for a while.
    let moved = ((me.x - p.last[0]).powi(2) + (me.z - p.last[1]).powi(2)).sqrt();
    p.last = [me.x, me.z];
    if facing && moved < 0.01 {
        p.still += 1;
    } else {
        p.still = 0;
    }
    if p.still > 40 {
        p.reset_path();
        if p.collect.is_some() {
            // Stuck walking to the drop: skip it and carry on mining.
            p.collect = None;
            p.fails = 0;
            say(game, "drop out of reach");
            return;
        }
        p.fails += 1;
        if p.fails >= 6 {
            if p.mining.is_some() {
                game.remote_continue_attack(false);
            }
            p.idle();
            say(game, "stuck");
        }
        return;
    }
    if facing {
        press(game, p, K::KeyW);
        let straight = p
            .path
            .get(p.at + 1)
            .is_some_and(|m| m[1] == n[1] && (m[0] - n[0]).abs() + (m[2] - n[2]).abs() <= 1);
        if straight && p.at + 1 < p.path.len() && option(game, "sprint", true) {
            press(game, p, K::ControlLeft);
        }
        let up = n[1] > (me.y + 0.01).floor() as i32;
        if up || p.still > 10 {
            press(game, p, K::Space);
        }
    }
}

/// Keep only the closest 48 targets, even if the search is for stone.
fn scan(game: &crate::game::Game<'_>, name: &str, here: P, skip: &[P], origin: P) -> Vec<(i32, P)> {
    let facts = game.res.facts();
    let all = name == "all";
    let search = if all {
        5
    } else if option(game, "short-scan", false) {
        12
    } else {
        SEARCH
    };
    let [cx, cy, cz] = if all { origin } else { here };
    let mut found = BinaryHeap::new();
    let excluded: std::collections::HashSet<P> = skip.iter().copied().collect();
    for x in cx - search..=cx + search {
        for z in cz - search..=cz + search {
            for y in cy - search..=cy + search {
                let at = [x, y, z];
                if all && !area(origin, at) {
                    continue;
                }
                let distance = (x - here[0]).pow(2) + (y - here[1]).pow(2) + (z - here[2]).pow(2);
                if found.len() == 48 && found.peek().is_some_and(|&(best, _)| distance > best) {
                    continue;
                }
                let state = game.world.block(x, y, z);
                if facts.is_air(state) {
                    continue;
                }
                let b = facts.get(state);
                if !allowed(&b.name, b.hardness) || !matches_block(&b.name, name) || excluded.contains(&at) {
                    continue;
                }
                found.push((distance, at));
                if found.len() > 48 {
                    found.pop();
                }
            }
        }
    }
    found.into_sorted_vec()
}
fn pick_target(
    game: &mut crate::game::Game<'_>,
    p: &mut Pilot,
    name: &str,
    here: P,
    origin: P,
) -> Option<Mining> {
    let found = scan(game, name, here, &p.skip, origin);
    // Prefer a visible block already within reach, including logs directly overhead.
    let me = me_of(game)?;
    let saved = (game.yaw, game.pitch);
    for &(d, ore) in &found {
        if d > 36 {
            break;
        }
        if ore == [here[0], here[1] - 1, here[2]] || !safe_cut(&Terrain(game), ore, &|b| material(game, b)) {
            continue;
        }
        let hit = aim_block(game, ore, &me);
        (game.yaw, game.pitch) = saved;
        if hit {
            return Some(Mining {
                expected: material(game, ore),
                ore,
                stand: here,
                clearing: false,
                ticks: 0,
                started: false,
            });
        }
    }
    let terrain = Terrain(game);
    let mut attempts = 0;
    'exposed: for &(_, ore) in &found {
        if !safe_cut(&terrain, ore, &|b| material(game, b)) {
            continue;
        }
        let [x, y, z] = ore;
        let mut stands = [
            [x + 1, y, z],
            [x - 1, y, z],
            [x, y, z + 1],
            [x, y, z - 1],
            [x + 1, y - 1, z],
            [x - 1, y - 1, z],
            [x, y - 1, z + 1],
            [x, y - 1, z - 1],
            [x + 1, y + 1, z],
            [x - 1, y + 1, z],
            [x, y + 1, z + 1],
            [x, y + 1, z - 1],
        ];
        stands.sort_by_key(|s| (s[0] - here[0]).abs() + (s[1] - here[1]).abs() + (s[2] - here[2]).abs());
        for stand in stands {
            // No stand directly on top of the ore: do not remove our own floor.
            if stand[1] > y && terrain.cell(x, y + 1, z) != Cell::Open {
                continue;
            }
            if !standable(&terrain, stand) {
                continue;
            }
            // Bound search work per scan, especially for enclosed targets on a phone.
            if attempts >= 6 {
                break 'exposed;
            }
            attempts += 1;
            if let Some(plan) = find(&terrain, here, Goal::At(stand), 3000) {
                if plan.complete {
                    return Some(Mining {
                        expected: material(game, ore),
                        clearing: false,
                        ore,
                        stand,
                        ticks: 0,
                        started: false,
                    });
                }
            }
        }
    }
    if name != "all" && option(game, "tunnel", true) {
        for (_, target) in found.into_iter().take(3) {
            if !safe_cut(&terrain, target, &|b| material(game, b)) {
                continue;
            }
            if let Some((stand, ore)) = tunnel(&terrain, here, target, |b| material(game, b), &p.skip) {
                return Some(Mining {
                    ore,
                    stand,
                    expected: material(game, ore),
                    clearing: ore != target && !matches_block(&material(game, ore), name),
                    ticks: 0,
                    started: false,
                });
            }
        }
    }
    None
}

// Try centre, both slab heights and near-face points for thin blocks. Every
// candidate must be confirmed by Horizon's normal picking ray.
fn aim_block(game: &mut crate::game::Game<'_>, at: P, me: &Me) -> bool {
    let saved = (game.yaw, game.pitch);
    let eye = game.eye_position().unwrap_or([me.x, me.y + 1.62, me.z]);
    for [u, v, w] in [
        [0.5, 0.5, 0.5],
        [0.5, 0.15, 0.5],
        [0.5, 0.85, 0.5],
        [0.5, 0.04, 0.5],
        [0.05, 0.5, 0.5],
        [0.95, 0.5, 0.5],
        [0.5, 0.5, 0.05],
        [0.5, 0.5, 0.95],
    ] {
        let dx = f64::from(at[0]) + u - eye[0];
        let dy = f64::from(at[1]) + v - eye[1];
        let dz = f64::from(at[2]) + w - eye[2];
        let flat = dx.hypot(dz);
        if flat.hypot(dy) > REACH {
            continue;
        }
        game.yaw = yaw_to(dx, dz);
        game.pitch = pitch_to(dy, flat);
        if game.pick().is_some_and(|hit| hit.pos == at) {
            return true;
        }
    }
    (game.yaw, game.pitch) = saved;
    false
}
fn dig(game: &mut crate::game::Game<'_>, m: &mut Mining, me: &Me) -> bool {
    let state = game.world.block(m.ore[0], m.ore[1], m.ore[2]);
    if game.res.facts().is_air(state) {
        game.remote_continue_attack(false);
        if !m.started {
            m.ticks = 501;
            return false;
        }
        return true;
    }
    let facts = game.res.facts();
    let current = facts.get(state);
    if &*current.name != m.expected.as_str()
        || !allowed(&current.name, current.hardness)
        || (m.clearing && !natural(&m.expected))
        || !safe_cut(&Terrain(game), m.ore, &|b| material(game, b))
    {
        game.remote_continue_attack(false);
        m.ticks = 501;
        return false;
    }
    m.ticks += 1;
    if (m.ore[0] == me.x.floor() as i32 && m.ore[2] == me.z.floor() as i32 && m.ore[1] < me.y.floor() as i32)
        || !aim_block(game, m.ore, me)
    {
        if m.started {
            game.remote_continue_attack(false);
            m.started = false;
        }
        m.ticks += 15;
        return false;
    }
    if !m.started {
        if option(game, "auto-tool", true) {
            best_tool(game, m.ore);
        }
        m.started = true;
        game.remote_start_attack();
    }
    game.remote_continue_attack(true);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// y < 0 solid, a wall at x == 3 for |z| < 5 up to y 3, a one-block step at x == 6.
    struct Flat;
    impl Grid for Flat {
        fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
            if x == 1 && z == 0 && y == -1 {
                return Cell::Danger;
            }
            if y < 0 || (x >= 6 && y == 0) {
                return Cell::Solid;
            }
            if x == 3 && z.abs() < 5 && (0..3).contains(&y) {
                return Cell::Solid;
            }
            Cell::Open
        }
    }

    #[test]
    fn walks_around_a_wall() {
        let plan = find(&Flat, [0, 0, 0], Goal::At([4, 0, 0]), 20_000).unwrap();
        assert!(plan.complete);
        assert_eq!(*plan.path.last().unwrap(), [4, 0, 0]);
        assert!(plan
            .path
            .iter()
            .all(|p| !(p[0] == 3 && p[2].abs() < 5 && p[1] < 3)));
    }

    #[test]
    fn steps_up_a_block() {
        let plan = find(&Flat, [5, 0, 0], Goal::At([7, 1, 0]), 20_000).unwrap();
        assert!(plan.complete);
        assert!(plan.path.contains(&[6, 1, 0]));
    }

    #[test]
    fn never_stands_on_danger() {
        let plan = find(&Flat, [0, 0, 0], Goal::At([2, 0, 0]), 20_000).unwrap();
        assert!(!plan.path.contains(&[1, 0, 0]));
    }

    #[test]
    fn a_far_goal_gives_a_partial_path() {
        let plan = find(&Flat, [0, 0, 0], Goal::Column(-500, 0), 300).unwrap();
        assert!(!plan.complete);
        assert!(plan.path.len() > 2);
    }

    #[test]
    fn aiming_matches_the_game_convention() {
        assert!((yaw_to(0.0, 1.0)).abs() < 1e-4); // south
        assert!((yaw_to(-1.0, 0.0) - 90.0).abs() < 1e-3); // west
        assert!(pitch_to(-1.0, 1.0) > 40.0 || pitch_to(-1.0, 1.0) < -40.0);
        assert!((turn(170.0, -170.0, 30.0) - 190.0).abs() < 1e-3);
        assert_eq!(turn(0.0, 10.0, 30.0), 10.0);
    }

    #[test]
    fn coordinates_and_block_names() {
        assert_eq!(parse_coord("~", 10.7), Some(10));
        assert_eq!(parse_coord("~-3", 10.7), Some(7));
        assert_eq!(parse_coord("12", 0.0), Some(12));
        assert_eq!(parse_coord("x", 0.0), None);
        for word in ["NaN", "~inf", "1e300", "-30000001"] {
            assert_eq!(parse_coord(word, 0.0), None);
        }
        assert!(matches_block("minecraft:deepslate_iron_ore", "iron_ore"));
        assert!(matches_block("minecraft:oak_log", "minecraft:oak_log"));
        assert!(!matches_block("minecraft:stone", "iron_ore"));
    }

    #[test]
    fn blocks_are_classified() {
        assert_eq!(classify("minecraft:lava", false), Cell::Danger);
        assert_eq!(classify("minecraft:stone", true), Cell::Solid);
        assert_eq!(classify("minecraft:oak_fence", false), Cell::Danger);
        assert_eq!(classify("minecraft:short_grass", false), Cell::Open);
        assert_eq!(classify("minecraft:water", false), Cell::Water);
    }
}

pub const MENU_KEY: &str = "key.keyboard.right.bracket";

pub fn open_menu(game: &mut crate::game::Game<'_>) {
    if let Some(i) = game.settings.mods.installed.iter().position(|row| row.id == ID) {
        game.native_settings_refresh(i);
        game.open_options_at(false, horizon_client::options_ui::Page::NativeMod(i));
    } else {
        game.native_chat("Mod page not available. Check the native build.");
    }
}

// Compare the actual block and item rules, not item names. Keep the selected slot on ties.
fn best_tool(game: &mut crate::game::Game<'_>, [x, y, z]: [i32; 3]) {
    let facts = game.res.facts().get(game.world.block(x, y, z));
    if facts.hardness <= 0.0 {
        return;
    }
    let score = |slot| {
        let stack = game.stack_in(slot);
        let harvest = !facts.requires_tool || game.items().correct_for_drops(stack, &facts.name);
        (harvest, game.items().mining_speed(stack, &facts.name))
    };
    let mut best = game.selected;
    for i in 0..9 {
        if game.stack_in(i).is_some() && score(i) > score(best) {
            best = i;
        }
    }
    if best != game.selected {
        let _ = game.select_hotbar_slot(best as u8);
    }
}

fn locate(game: &crate::game::Game<'_>, name: &str) -> Option<P> {
    let (id, _) = game
        .remote_player_names()
        .into_iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))?;
    let [x, y, z] = game.entity_position(game.entity(id)?)?;
    Some(feet(&Me { x, y, z }))
}
pub fn reset(game: &mut crate::game::Game<'_>) {
    release(game);
    let digging = {
        let mut guard = pilot();
        let Some(p) = guard.as_mut() else { return };
        let digging = p.mining.as_ref().is_some_and(|m| m.started);
        p.idle();
        digging
    };
    if digging {
        game.remote_continue_attack(false);
    }
}
fn start(game: &mut crate::game::Game<'_>, task: Task) {
    reset(game);
    if let (Some(p), Some(me)) = (pilot().as_mut(), game.native_player()) {
        p.dimension = me.dimension.to_owned();
        p.task = task;
    }
}
fn status() -> String {
    let guard = pilot();
    let Some(p) = guard.as_ref() else {
        return "idle".into();
    };
    let task = match &p.task {
        Task::Idle => return "idle".into(),
        Task::Mine { name, left, .. } => format!("{name} x{left}"),
        Task::Follow(name) => format!("follow {name}"),
        Task::Goto(Goal::At([x, y, z])) => format!("goto {x} {y} {z}"),
        Task::Goto(Goal::Column(x, z)) => format!("goto {x} {z}"),
    };
    format!(
        "{}{task} | {} steps",
        if p.paused { "paused " } else { "" },
        p.path.len().saturating_sub(p.at)
    )
}
fn option(game: &crate::game::Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |s| s == "true")
}
const OPTIONS: [(&str, &str, bool); 5] = [
    ("render", "Show route", true),
    ("sprint", "Sprint", true),
    ("auto-tool", "Auto tool", true),
    ("short-scan", "Short scan (12)", false),
    ("tunnel", "Tunnel to selected blocks", true),
];
const ACTIONS: &[(&str, &str)] = &[
    ("Status", "status"),
    ("Stop", "stop"),
    ("Pause", "pause"),
    ("Resume", "resume"),
    ("Recalculate", "repath"),
    ("Walk forward 32", "thisway 32"),
    ("Set home", "sethome"),
    ("Go home", "home"),
    ("Meteor waypoint", "waypoint"),
    ("Meteor death point", "death"),
    ("Mine diamond x8", "mine diamond_ore 8"),
    ("Mine iron x16", "mine iron_ore 16"),
    ("Mine coal x16", "mine coal_ore 16"),
    ("Mine gold x8", "mine gold_ore 8"),
    ("Mine debris x4", "mine ancient_debris 4"),
    ("Mine oak x16", "mine oak_log 16"),
    ("Skip current block", "blacklist"),
    ("Walk to saved goal", "path"),
    ("Mine aimed type x1", "mine look 1"),
    ("Mine aimed type x32", "mine look 32"),
    ("Mine logs x32", "mine logs 32"),
    ("Mine mixed ores x16", "mine ores 16"),
    ("Mine stone x64", "mine stone 64"),
    ("Mine dirt x32", "mine dirt 32"),
    ("Mine sand x32", "mine sand 32"),
    ("Mine obsidian x8", "mine obsidian 8"),
];
pub fn menu(game: &crate::game::Game<'_>, buttons: &mut Vec<String>) {
    for &(label, cmd) in ACTIONS {
        buttons.push(if cmd == "status" {
            format!("Status: {}", status())
        } else {
            label.into()
        });
    }
    for (key, label, default) in OPTIONS {
        buttons.push(format!(
            "{label}: {}",
            if option(game, key, default) { "ON" } else { "OFF" }
        ));
    }
}
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    if let Some((_, cmd)) = ACTIONS.get(button) {
        if game.native_on(ID) && game.native_player().is_some() {
            command(game, &cmd.split_whitespace().collect::<Vec<_>>());
        }
    } else if let Some(&(key, _, default)) = OPTIONS.get(button - ACTIONS.len()) {
        game.native_set_setting(
            ID,
            key,
            if option(game, key, default) {
                "false"
            } else {
                "true"
            },
        );
    }
}
pub fn route(game: &crate::game::Game<'_>, draw: &mut horizon_client::world_geometry::WorldGeometry) {
    use mod_api::{WorldDepth, WorldLine};
    if !game.native_on(ID) {
        return;
    }
    let guard = pilot();
    let Some(p) = guard.as_ref() else { return };
    if p.path.is_empty() || !option(game, "render", true) {
        return;
    }
    let usage = draw.usage();
    let room = usage.line_capacity.saturating_sub(usage.lines).min(128) as usize;
    let center = |[x, y, z]: P| [f64::from(x) + 0.5, f64::from(y) + 0.12, f64::from(z) + 0.5];
    let color = if p.complete { 0xFF40_FFAA } else { 0xFFFF_B347 };
    let lines: Vec<_> = p
        .path
        .windows(2)
        .skip(p.at.saturating_sub(1))
        .take(room)
        .map(|w| WorldLine::new(center(w[0]), center(w[1]), color, 2.5, WorldDepth::ThroughWalls))
        .collect();
    drop(guard);
    let _ = draw.lines(&lines);
}

// Stable per world and dimension, without putting a server address in the path.
fn scope(game: &crate::game::Game<'_>) -> Option<String> {
    let (kind, world) = game.native_world_key()?;
    let dim = game.native_player()?.dimension;
    let hash = format!("{kind}:{world}:{dim}")
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    Some(format!("{hash:016x}"))
}

// Plan a two-high corridor, but commit to only the first reachable dig.
// Re-read the world after each break. No direct world writes or virtual reach.
fn natural(n: &str) -> bool {
    matches!(
        n.strip_prefix("minecraft:").unwrap_or(n),
        "stone"
            | "deepslate"
            | "andesite"
            | "diorite"
            | "granite"
            | "tuff"
            | "dirt"
            | "grass_block"
            | "calcite"
            | "netherrack"
            | "basalt"
            | "blackstone"
            | "dripstone_block"
    )
}
fn material(game: &crate::game::Game<'_>, [x, y, z]: P) -> String {
    game.res.facts().get(game.world.block(x, y, z)).name.to_string()
}
fn safe_cut(g: &impl Grid, [x, y, z]: P, name: &impl Fn(P) -> String) -> bool {
    for (dx, dy, dz) in [
        (0, 1, 0),
        (0, -1, 0),
        (1, 0, 0),
        (-1, 0, 0),
        (0, 0, 1),
        (0, 0, -1),
    ] {
        if matches!(g.cell(x + dx, y + dy, z + dz), Cell::Danger | Cell::Water) {
            return false;
        }
    }
    let top = name([x, y + 1, z]);
    !top.ends_with("sand") && !top.ends_with("gravel") && !top.ends_with("concrete_powder")
}
fn tunnel(g: &impl Grid, start: P, target: P, name: impl Fn(P) -> String, skip: &[P]) -> Option<(P, P)> {
    let [tx, ty, tz] = target;
    let heuristic = |[x, y, z]: P| (x - tx).abs() + (z - tz).abs() + (y - ty).abs();
    let mut best = HashMap::new();
    let mut open = BinaryHeap::new();
    best.insert(start, (0i32, None::<(P, P)>));
    open.push(Reverse((0, 0, start)));
    let mut budget = 2400;
    while let Some(Reverse((_, cost, at))) = open.pop() {
        let (known, first) = best[&at];
        if known != cost {
            continue;
        }
        if budget == 0 {
            break;
        }
        budget -= 1;
        let [x, y, z] = at;
        if (x - tx).abs() + (z - tz).abs() == 1 && (y == ty || y + 1 == ty) {
            return Some(first.unwrap_or((at, target)));
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [0, -1, 1] {
                let next = [x + dx, y + dy, z + dz];
                let [nx, ny, nz] = next;
                if (nx - start[0]).abs() > 27
                    || (ny - start[1]).abs() > 26
                    || (nz - start[2]).abs() > 27
                    || ny < -63
                {
                    continue;
                }
                if g.cell(nx, ny - 1, nz) != Cell::Solid || [nx, ny - 1, nz] == target {
                    continue;
                }
                let mut cut = first;
                let mut price = cost + 10 + dy.abs() * 4;
                if best.get(&next).is_some_and(|v| v.0 <= price) {
                    continue;
                }
                let mut clear = true;
                let cells = [[x, y + 2, z], [nx, y + 1, nz], [nx, y, nz], [nx, ny, nz]];
                for (idx, b) in cells.into_iter().enumerate() {
                    if (idx == 0 && dy != 1) || (idx == 2 && dy == 1) || (idx == 3 && dy == 0) {
                        continue;
                    }
                    let b = if idx == 3 && dy == 1 { [nx, y + 2, nz] } else { b };
                    let [a, h, c] = b;
                    if b == target || b == [start[0], start[1] - 1, start[2]] {
                        clear = false;
                        break;
                    }
                    match g.cell(a, h, c) {
                        Cell::Open => {}
                        Cell::Solid if !skip.contains(&b) && natural(&name(b)) => {
                            if cut.is_none() {
                                if !safe_cut(g, b, &name) {
                                    clear = false;
                                    break;
                                }
                                cut = Some((at, b));
                            }
                            price += 14;
                        }
                        _ => {
                            clear = false;
                            break;
                        }
                    }
                }
                if clear && best.get(&next).is_none_or(|v| price < v.0) {
                    best.insert(next, (price, cut));
                    open.push(Reverse((price + heuristic(next) * 31, price, next)));
                }
            }
        }
    }
    None
}
#[cfg(test)]
mod tunnel_tests {
    use super::*;
    struct Rock;
    impl Grid for Rock {
        fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
            if x == 0 && z == 0 && (0..2).contains(&y) {
                Cell::Open
            } else {
                Cell::Solid
            }
        }
    }
    #[test]
    fn buried() {
        for target in [[5, 0, 0], [2, -5, 0], [2, 5, 0], [0, -6, 0]] {
            let (at, b) = tunnel(&Rock, [0; 3], target, |_| "minecraft:deepslate".into(), &[]).unwrap();
            assert_eq!(at, [0; 3]);
            assert_ne!(b, [0, -1, 0]);
            assert_ne!(b, target);
        }
    }
    #[test]
    fn adjacent() {
        assert_eq!(
            tunnel(&Rock, [0; 3], [1, 0, 0], |_| "stone".into(), &[]),
            Some(([0; 3], [1, 0, 0]))
        );
    }
    #[test]
    fn excavate_sequence() {
        struct Site(Vec<P>);
        impl Grid for Site {
            fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
                if self.0.contains(&[x, y, z]) {
                    Cell::Open
                } else {
                    Cell::Solid
                }
            }
        }
        for target in [[6, 0, 0], [7, -4, 0], [7, 4, 0], [0, -6, 0]] {
            let mut g = Site(vec![[0, 0, 0], [0, 1, 0]]);
            let mut here = [0; 3];
            for _ in 0..64 {
                let (stand, b) = tunnel(&g, here, target, |_| "stone".into(), &[]).unwrap();
                assert!(standable(&g, stand));
                assert!(find(&g, here, Goal::At(stand), 3000).unwrap().complete);
                assert_ne!(b, [stand[0], stand[1] - 1, stand[2]]);
                assert!(!g.0.contains(&b));
                g.0.push(b);
                here = stand;
                if b == target {
                    break;
                }
            }
            assert!(g.0.contains(&target), "target {target:?}");
        }
    }
    #[test]
    fn protected() {
        assert!(tunnel(&Rock, [0; 3], [4, 0, 0], |_| "minecraft:chest".into(), &[]).is_none());
        assert!(!natural("minecraft:bedrock"));
        assert!(!safe_cut(&Rock, [1, 0, 0], &|_| "gravel".into()));
    }
}

#[cfg(test)]
mod all_block_tests {
    use super::*;
    #[test]
    fn selectors() {
        for (n, q) in [
            ("minecraft:stone", "dirt,stone"),
            ("oak_log", "logs"),
            ("warped_stem", "logs"),
            ("deepslate_diamond_ore", "ores"),
            ("custom:ruby_block", "custom:ruby_block"),
            ("ancient_debris", "ores"),
            ("dark_oak_planks", "planks"),
            ("azalea_leaves", "leaves"),
        ] {
            assert!(matches_block(n, q));
        }
        assert!(!matches_block("stone", "ores"));
    }
    #[test]
    fn protection() {
        for b in [
            "minecraft:bedrock",
            "lava",
            "water",
            "minecraft:air",
            "cave_air",
            "end_portal",
            "light",
        ] {
            assert!(!allowed(b, 0.));
        }
        assert!(allowed("minecraft:torch", 0.));
        assert!(!allowed("mod:locked", -1.));
        for n in [
            "minecraft:chest",
            "ender_chest",
            "tnt",
            "red_shulker_box",
            "hopper",
            "mod:machine",
        ] {
            assert!(!matches_block(n, "all"));
        }
        assert!(matches_block("minecraft:glass", "all"));
        assert!(!valid_names("all,stone"));
        assert!(!valid_names("stone,,dirt"));
    }
    #[test]
    fn bounds() {
        let p = [10, -20, 10];
        assert!(area(p, [13, -17, 14]));
        for q in [[10, -21, 10], [10, -16, 10], [14, -20, 14], [16, -20, 10]] {
            assert!(!area(p, q));
        }
    }
}
