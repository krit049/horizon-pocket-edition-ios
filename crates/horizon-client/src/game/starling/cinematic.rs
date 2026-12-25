//! Horizon PE: "Cinematic Interactions" and "AFK Cinematics", in this client's own way and with
//! none of those mods' code or art. A workstation the player opens is leant into: the camera
//! eases to it, and at a crafting table or a furnace the menu's slots lie on the block itself,
//! their stacks drawn there in 3D and laid by the player's own arms. Only the slots' places and
//! the picture change: every click stays the menu's own (slot_position), so a server sees
//! vanilla's. A player who does nothing for a while is filmed: shots around them, cut to one
//! another, until they touch anything.
use super::{Game, Screen};
use horizon_client::{
    block_entity_render::vertex_light,
    containers::BlockEntity,
    hud::{HudBatch, rgba},
    items::ItemStack,
    mesher::Vertex,
};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use winit::event::{ElementState, TouchPhase, WindowEvent};

/// The camera's way to a station and back.
const ENTER: f32 = 0.45;
const LEAVE: f32 = 0.28;
/// How long a stack takes to its place, and the arm to it and back.
const LAY: f32 = 0.26;
const REACH: f32 = 0.52;
/// How long after a block is used its menu may still open (a server answers late).
const ANSWER: Duration = Duration::from_millis(4000);
/// How long an open menu may take to show what it is of, before it stays as ever.
const SETTLE: Duration = Duration::from_millis(700);
/// A shot's length, and how long the cut to the next is dark on each side.
const SHOT: f32 = 9.0;
const CUT: f32 = 0.45;
/// A slot no menu has here: off the screen.
const AWAY: f32 = -4096.0;

type Pose = (glam::DVec3, f32, f32);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Table,
    Furnace,
    /// Leant into, its menu as ever.
    Other,
}

struct Scene {
    at: [i32; 3],
    block: String,
    kind: Kind,
    /// Level, from the camera to the block: x and z.
    ahead: [f32; 2],
    pose: Pose,
    since: Instant,
    /// The player opened the recipe book here: the usual menu with it, until they close it.
    book: bool,
    /// The slots don't fit this window: the usual menu.
    unfit: bool,
    /// The menu closed: the way back.
    left: Option<Instant>,
    /// What each slot of the station held, and when that last changed.
    seen: Vec<(usize, Option<ItemStack>, Option<(Instant, bool)>)>,
}

struct Film {
    since: Instant,
    seed: u64,
    hidden_before: bool,
}

/// Where the scene's slots are, in GUI pixels from the menu's origin, for one window size.
#[derive(Clone, Default, PartialEq)]
struct Places {
    slots: Vec<(usize, [f32; 3])>,
    /// The menu's area: the slots on the block may lie outside vanilla's panel.
    image: [f32; 4],
}

#[derive(Default)]
struct State {
    /// The block last used, and when: what a menu that opens now is of.
    used: Option<([i32; 3], Instant)>,
    scene: Option<Scene>,
    /// When the menu open now was first looked at.
    opened: Option<Instant>,
    places: Option<Places>,
    /// What says the player is here: where they are and look, what they hold, their health.
    still: Option<([f32; 7], Instant)>,
    film: Option<Film>,
    /// The finger whose touch ended the filming: it does nothing else until it lifts.
    swallowed: Option<u64>,
}

static STATE: Mutex<State> = Mutex::new(State {
    used: None,
    scene: None,
    opened: None,
    places: None,
    still: None,
    film: None,
    swallowed: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Eased 0 to 1.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn turn(from: f32, to: f32, t: f32) -> f32 {
    from + ((to - from + 180.0).rem_euclid(360.0) - 180.0) * t
}

fn between(a: Pose, b: Pose, t: f32) -> Pose {
    (
        a.0.lerp(b.0, f64::from(t)),
        turn(a.1, b.1, t),
        a.2 + (b.2 - a.2) * t,
    )
}

/// The yaw and pitch from eye to target, in degrees.
fn look(eye: glam::DVec3, target: glam::DVec3) -> (f32, f32) {
    let d = target - eye;
    let level = (d.x * d.x + d.z * d.z).sqrt();
    (
        (-d.x).atan2(d.z).to_degrees() as f32,
        (-d.y).atan2(level).to_degrees() as f32,
    )
}

/// The station slots of kind, each at its place on the block at the origin, ahead being the
/// way from the camera to it: the place and half the width of what a finger may touch there.
fn slot_places(kind: Kind, ahead: [f32; 2]) -> Vec<(usize, glam::Vec3, f32)> {
    let ahead = glam::Vec3::new(ahead[0], 0.0, ahead[1]);
    let right = glam::Vec3::new(-ahead.z, 0.0, ahead.x);
    let middle = glam::Vec3::new(0.5, 0.0, 0.5);
    match kind {
        Kind::Table => (0..9)
            .map(|i| {
                let (row, column) = ((i / 3) as f32 - 1.0, (i % 3) as f32 - 1.0);
                let at = middle + right * column * 0.25 - ahead * row * 0.25;
                (100 + i, at + glam::Vec3::Y, 0.125)
            })
            .chain([(200, middle + ahead * 0.42 + glam::Vec3::Y * 1.18, 0.13)])
            .collect(),
        Kind::Furnace => {
            let face = middle - ahead * 0.54;
            vec![
                (300, face + glam::Vec3::Y * 0.70, 0.14),
                (301, face + glam::Vec3::Y * 0.25, 0.14),
                (302, face + right * 0.56 + glam::Vec3::Y * 0.50, 0.14),
            ]
        }
        Kind::Other => Vec::new(),
    }
}

/// at (from the camera) on a screen of aspect, 0 to 1 from its top left; None behind it.
fn on_screen(at: glam::Vec3, yaw: f32, pitch: f32, fov: f32, aspect: f32) -> Option<[f32; 2]> {
    let v = horizon_client::camera::view_matrix(yaw, pitch).transform_vector3(at);
    if v.z > -0.05 {
        return None;
    }
    let half = (fov.to_radians() * 0.5).tan();
    Some([
        0.5 + 0.5 * v.x / (-v.z * half * aspect),
        0.5 - 0.5 * v.y / (-v.z * half),
    ])
}

/// The filming's shot index: where from and at what, t (0 to 1) of the way through it, from
/// the player's feet; facing is the way their body looks, level. A close shot keeps to the
/// player, a wide one shows the land.
fn shot(index: u64, t: f32, facing: f32) -> (glam::DVec3, glam::DVec3) {
    let t = f64::from(t);
    let around = |degrees: f64, distance: f64, height: f64| {
        let a = (f64::from(facing) + degrees).to_radians();
        glam::DVec3::new(-a.sin() * distance, height, a.cos() * distance)
    };
    let face = glam::DVec3::new(0.0, 1.5, 0.0);
    let body = glam::DVec3::new(0.0, 1.05, 0.0);
    match index % 7 {
        // A slow ring around them.
        0 => (around(30.0 + 110.0 * t, 4.2, 1.9), body),
        // Low along the ground, past their feet.
        1 => (
            around(65.0 - 45.0 * t, 3.0, 0.35),
            body + glam::DVec3::Y * 0.3,
        ),
        // Up over their shoulder to the land ahead.
        2 => (
            around(180.0 - 12.0 * t, 2.6 + 3.4 * t, 1.7 + 3.0 * t),
            around(0.0, 9.0, 1.2),
        ),
        // Into their face.
        3 => (around(18.0 - 10.0 * t, 2.6 - 1.2 * t, 1.6), face),
        // Wide, from high up.
        4 => (around(-60.0 - 70.0 * t, 8.5, 6.0 - 1.5 * t), body),
        // Beside them, sliding along.
        5 => (
            around(90.0, 3.2, 1.3) + around(0.0, 1.8 - 3.6 * t, 0.0),
            body + around(0.0, 0.9 - 1.8 * t, 0.0),
        ),
        // Away from behind, growing small.
        _ => (around(150.0 + 25.0 * t, 2.2 + 6.0 * t, 1.4 + 2.2 * t), body),
    }
}

/// Whether the player is as they were: a tilted phone (gyro) or a mob's nudge is no play, a hit
/// or another held item is.
fn at_rest(old: &[f32; 7], now: &[f32; 7]) -> bool {
    let near = |i: usize, by: f32| (old[i] - now[i]).abs() <= by;
    (0..3).all(|i| near(i, 0.6))
        && (turn(old[3], now[3], 1.0) - old[3]).abs() <= 10.0
        && near(4, 10.0)
        && near(5, 0.1)
        && now[6] >= old[6] - 0.1
}

impl Game<'_> {
    fn cinematic_client(&self) -> bool {
        self.options.execution_role.is_client() && self.lan_acting.is_none()
    }

    /// The player uses the block at pos: a menu that opens next is that block's.
    pub(in crate::game) fn cinematic_used(&self, pos: [i32; 3]) {
        if self.cinematic_client() {
            state().used = Some((pos, Instant::now()));
        }
    }

    fn cinematic_open(&self, pos: glam::DVec3) -> bool {
        let at = pos.floor().as_ivec3();
        let block = self.world.block(at.x, at.y, at.z);
        !self.res.facts().get(block).solid_render
    }

    fn cinematic_block(&self, at: [i32; 3]) -> String {
        self.res
            .facts()
            .get(self.world.block(at[0], at[1], at[2]))
            .name
            .to_string()
    }

    /// What the open menu is, of the block name.
    fn cinematic_kind(&self, name: &str) -> Option<Kind> {
        let name = name.strip_prefix("minecraft:")?;
        if self.mount_active() || self.native_screen_shown() {
            return None;
        }
        if self.station.is_some() {
            return matches!(
                name,
                "enchanting_table"
                    | "anvil"
                    | "chipped_anvil"
                    | "damaged_anvil"
                    | "grindstone"
                    | "smithing_table"
                    | "stonecutter"
                    | "loom"
                    | "cartography_table"
            )
            .then_some(Kind::Other);
        }
        match self.container_kind() {
            None if self.container.is_none() && self.craft_size == 3 => {
                (name == "crafting_table").then_some(Kind::Table)
            }
            Some(BlockEntity::Furnace(_)) => {
                matches!(name, "furnace" | "blast_furnace" | "smoker").then_some(Kind::Furnace)
            }
            Some(BlockEntity::Brewing(_)) => (name == "brewing_stand").then_some(Kind::Other),
            _ => None,
        }
    }

    /// The scene follows the menu: it starts as a station's opens, and ends with it.
    pub(in crate::game) fn cinematic_sync(&self) {
        if !self.cinematic_client() {
            return;
        }
        let mut state = state();
        let open = self.screen == Screen::Inventory
            && self.title.is_none()
            && self.settings.extras.cinematic_stations
            && self.on(super::edition_mods::STATIONS)
            && self.camera_type.is_first_person()
            && self.player.is_some();
        if !open {
            state.opened = None;
            state.places = None;
        }
        if let Some(scene) = &mut state.scene {
            let same = open
                && scene.left.is_none()
                && self.cinematic_block(scene.at) == scene.block
                && self.cinematic_kind(&scene.block) == Some(scene.kind);
            if same {
                return;
            }
            let left = *scene.left.get_or_insert_with(Instant::now);
            if left.elapsed().as_secs_f32() >= LEAVE || self.player.is_none() {
                state.scene = None;
            }
        }
        if !open || state.opened.is_some_and(|at| at.elapsed() > SETTLE) {
            return;
        }
        state.opened.get_or_insert_with(Instant::now);
        let begun = state
            .used
            .filter(|(_, when)| when.elapsed() < ANSWER)
            .and_then(|(at, _)| self.cinematic_begin(at));
        if let Some(scene) = begun {
            state.scene = Some(scene);
            state.places = None;
        }
    }

    fn cinematic_begin(&self, at: [i32; 3]) -> Option<Scene> {
        let block = self.cinematic_block(at);
        let kind = self.cinematic_kind(&block)?;
        let eye = glam::DVec3::from_array(self.eye_position()?);
        let corner = glam::DVec3::new(f64::from(at[0]), f64::from(at[1]), f64::from(at[2]));
        let middle = corner + glam::DVec3::new(0.5, 0.0, 0.5);
        let from_player = middle - eye;
        // The side the player stands at; a furnace is worked from its front.
        let level = if from_player.x.abs() > from_player.z.abs() {
            [from_player.x.signum() as f32, 0.0]
        } else {
            [0.0, if from_player.z < 0.0 { -1.0 } else { 1.0 }]
        };
        let ahead = if kind == Kind::Furnace {
            let facing = self
                .pack
                .assets
                .registry
                .state(self.world.block(at[0], at[1], at[2]))
                .and_then(|s| s.properties.get("facing").cloned())?;
            match facing.as_str() {
                "north" => [0.0, 1.0],
                "south" => [0.0, -1.0],
                "west" => [1.0, 0.0],
                "east" => [-1.0, 0.0],
                _ => return None,
            }
        } else {
            level
        };
        let way = glam::DVec3::new(f64::from(ahead[0]), 0.0, f64::from(ahead[1]));
        let yaw = (-ahead[0]).atan2(ahead[1]).to_degrees();
        let (position, pitch) = match kind {
            Kind::Table => (middle - way * 0.42 + glam::DVec3::Y * 1.95, 52.0),
            Kind::Furnace => (middle - way * 1.45 + glam::DVec3::Y * 0.80, 6.5),
            Kind::Other => (middle - way * 1.20 + glam::DVec3::Y * 1.70, 42.0),
        };
        // From inside a wall there is nothing to see; a table is worked from above.
        let clear = self.cinematic_open(position)
            && (kind == Kind::Furnace || self.cinematic_open(middle + glam::DVec3::Y * 1.5));
        clear.then(|| Scene {
            at,
            block,
            kind,
            ahead,
            pose: (position, yaw, pitch),
            since: Instant::now(),
            book: false,
            unfit: false,
            left: None,
            seen: Vec::new(),
        })
    }

    /// The station's slots lie on its block now, not in vanilla's panel: the recipe book, open,
    /// needs the panel beside it.
    fn cinematic_hands_on(&self, batch: &HudBatch) -> bool {
        self.settings.extras.hands_on_stations && self.recipe_book_rect(batch).is_none()
    }

    /// The recipe book, however it was left, is shut while the station is worked by hand.
    pub(in crate::game) fn cinematic_book_shut(&self) -> bool {
        self.settings.extras.hands_on_stations
            && self.cinematic_client()
            && state()
                .scene
                .as_ref()
                .is_some_and(|s| s.left.is_none() && s.kind != Kind::Other && !s.book && !s.unfit)
    }

    /// The player pressed the book's button.
    pub(in crate::game) fn cinematic_book_asked(&self, open: bool) {
        if let Some(scene) = &mut state().scene {
            scene.book = open;
        }
    }

    /// Where the open menu's slots are for a window of batch, origin the menu's: read by
    /// slot_position until the next call, and what the menu's build is remade for.
    pub(in crate::game) fn cinematic_places(
        &self,
        batch: &HudBatch,
        origin: (f32, f32),
    ) -> Option<Vec<i32>> {
        self.cinematic_sync();
        let hands_on = self.cinematic_hands_on(batch);
        let mut state = state();
        let places = state
            .scene
            .as_ref()
            .filter(|s| hands_on && s.left.is_none() && s.kind != Kind::Other)
            .and_then(|scene| self.cinematic_layout(scene, batch, origin));
        if hands_on
            && let Some(scene) = &mut state.scene
            && scene.kind != Kind::Other
            && scene.left.is_none()
        {
            scene.unfit = places.is_none();
        }
        state.places = places;
        state.places.as_ref().map(|p| {
            p.slots
                .iter()
                .flat_map(|(_, place)| place.map(|v| v.round() as i32))
                .collect()
        })
    }

    fn cinematic_layout(
        &self,
        scene: &Scene,
        batch: &HudBatch,
        (ox, oy): (f32, f32),
    ) -> Option<Places> {
        let size = self
            .renderer
            .as_ref()
            .map(|r| [r.config.width as f32, r.config.height.max(1) as f32])?;
        let (camera, yaw, pitch) = scene.pose;
        let fov = self.fov_degrees(1.0, camera.to_array());
        let corner = glam::IVec3::from_array(scene.at).as_dvec3();
        let from_camera = (corner - camera).as_vec3();
        let right = glam::Vec3::new(-scene.ahead[1], 0.0, scene.ahead[0]);
        let gui = |at: glam::Vec3| {
            let p = on_screen(at, yaw, pitch, fov, size[0] / size[1])?;
            Some(self.interface_point([p[0] * size[0], p[1] * size[1]], batch.scale))
        };
        let middle = (batch.width / 2.0).floor();
        let mut image = [middle - 88.0, 0.0, middle + 88.0, batch.height];
        let mut slots = Vec::new();
        for (slot, at, half) in slot_places(scene.kind, scene.ahead) {
            let at = from_camera + at;
            let (x, y) = gui(at)?;
            let (edge, _) = gui(at + right * half)?;
            let reach = (edge - x).abs().clamp(9.0, 40.0);
            if x < 8.0 || x > batch.width - 8.0 || y < 88.0 || y > batch.height {
                // A window or a view this scene doesn't fit: the menu as ever.
                return None;
            }
            image[0] = image[0].min(x - reach);
            image[2] = image[2].max(x + reach);
            slots.push((slot, [x - 8.0 - ox, y - 8.0 - oy, reach]));
        }
        // What the player carries, along the top: the hotbar, the rest under it.
        let left = middle - 81.0 - ox;
        for i in 0..36usize {
            let y = if i < 9 {
                6.0
            } else {
                26.0 + ((i - 9) / 9) as f32 * 18.0
            };
            slots.push((i, [left + (i % 9) as f32 * 18.0 + 1.0, y - oy, 9.0]));
        }
        Some(Places {
            slots,
            image: [image[0], image[1], image[2] - image[0], image[3] - image[1]],
        })
    }

    /// slot_position in a scene.
    pub(in crate::game) fn cinematic_slot(&self, slot: usize) -> Option<(f32, f32)> {
        if self.screen != Screen::Inventory {
            return None;
        }
        let state = state();
        let places = state.places.as_ref()?;
        Some(
            places
                .slots
                .iter()
                .find(|(s, _)| *s == slot)
                .map_or((AWAY, AWAY), |(_, [x, y, _])| (*x, *y)),
        )
    }

    /// Half the width a finger may touch a slot of the scene in, from its middle.
    pub(in crate::game) fn cinematic_slot_reach(&self, slot: usize) -> Option<f32> {
        let state = state();
        let places = state.places.as_ref()?;
        let (_, [_, _, reach]) = places.slots.iter().find(|(s, _)| *s == slot)?;
        Some(*reach)
    }

    /// The menu's area in a scene (leftPos, topPos, imageWidth, imageHeight).
    pub(in crate::game) fn cinematic_image(&self) -> Option<[f32; 4]> {
        if self.screen != Screen::Inventory {
            return None;
        }
        state().places.as_ref().map(|p| p.image)
    }

    /// The menu in a scene: what the player carries over the picture, and on the block only the
    /// counts (its stacks are in the world). False without one: the menu draws as ever.
    pub(in crate::game) fn draw_cinematic_menu(&mut self, batch: &mut HudBatch) -> bool {
        if self.cinematic_image().is_none() {
            return false;
        }
        let kind = state().scene.as_ref().map(|s| s.kind);
        let (ox, oy) = self.inventory_origin(batch);
        super::screen_info::name_container(|| {
            horizon_client::lang::get_or("container.crafting", "Crafting")
        });
        self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
        let left = (batch.width / 2.0).floor() - 81.0;
        batch.fill(
            &self.gui.atlas,
            left - 3.0,
            2.0,
            168.0,
            80.0,
            rgba(12, 16, 22, 150),
        );
        for i in 0..36 {
            let (x, y) = self.slot_position(i);
            batch.fill(
                &self.gui.atlas,
                ox + x,
                oy + y,
                16.0,
                16.0,
                rgba(255, 255, 255, 26),
            );
        }
        self.draw_hovered_slot_highlight(batch, false, ox, oy);
        let drag = self.drag_view();
        for i in self.slots() {
            let (x, y) = self.slot_position(i);
            let (x, y) = (ox + x, oy + y);
            let stack = self.slot_view(i);
            let shared = drag.as_ref().is_some_and(|d| d.slots.contains_key(&i));
            if i < 36 || shared {
                self.draw_slot_item(batch, drag.as_ref(), i, &stack, x, y);
            } else if let Some(stack) = &stack {
                let reach = self.cinematic_slot_reach(i).unwrap_or(9.0) * 0.5;
                self.draw_item_decorations(batch, stack, x + reach - 4.0, y + reach - 4.0, None);
            }
        }
        self.draw_hovered_slot_highlight(batch, true, ox, oy);
        if kind == Some(Kind::Furnace) {
            self.draw_cinematic_smelting(batch, ox, oy);
        }
        let book_tip = self.draw_recipe_book(batch);
        let browser_tip = self.draw_mod_browser(batch);
        self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Foreground);
        if let Some(lines) = book_tip {
            self.draw_tooltip_lines(batch, &lines, self.cursor.0, self.cursor.1);
        }
        self.draw_carried(batch);
        self.draw_slot_tooltip(batch);
        if let Some(tooltip) = browser_tip {
            self.draw_mod_browser_tooltip(batch, tooltip);
        }
        true
    }

    /// How far the smelting and the fuel are, a bar under the place each is for.
    fn draw_cinematic_smelting(&self, batch: &mut HudBatch, ox: f32, oy: f32) {
        let Some(BlockEntity::Furnace(f)) = self.container_kind() else {
            return;
        };
        let share = |part: f32, whole: f32| {
            (part > 0.0 && whole > 0.0).then(|| (part / whole).clamp(0.0, 1.0))
        };
        let lit_total = if f.lit_total == 0 { 200 } else { f.lit_total };
        let bars = [
            (
                302,
                share(f.cooking_timer as f32, f.cooking_total as f32),
                rgba(240, 240, 240, 255),
            ),
            (
                301,
                share(f.lit_remaining as f32, lit_total as f32),
                rgba(255, 150, 40, 255),
            ),
        ];
        for (slot, share, colour) in bars {
            let Some(share) = share else {
                continue;
            };
            let (x, y) = self.slot_position(slot);
            let reach = self.cinematic_slot_reach(slot).unwrap_or(9.0);
            let (x, y) = (ox + x + 8.0 - 14.0, oy + y + 8.0 + reach + 2.0);
            batch.fill(&self.gui.atlas, x, y, 28.0, 4.0, rgba(0, 0, 0, 170));
            batch.fill(
                &self.gui.atlas,
                x + 1.0,
                y + 1.0,
                (26.0 * share).ceil(),
                2.0,
                colour,
            );
        }
    }

    /// The picture's camera, after the game and its mods placed it.
    pub(in crate::game) fn cinematic_camera(
        &mut self,
        partial: f32,
        position: &mut [f64; 3],
        yaw: &mut f32,
        pitch: &mut f32,
    ) {
        if !self.cinematic_client() {
            return;
        }
        self.cinematic_sync();
        let own: Pose = (glam::DVec3::from_array(*position), *yaw, *pitch);
        let mut posed = None;
        if let Some(scene) = &state().scene {
            let t = match scene.left {
                Some(left) => {
                    let reached = (left - scene.since).as_secs_f32() / ENTER;
                    smooth(reached) * (1.0 - smooth(left.elapsed().as_secs_f32() / LEAVE))
                }
                None => smooth(scene.since.elapsed().as_secs_f32() / ENTER),
            };
            posed = Some(between(own, scene.pose, t));
        }
        if posed.is_none() {
            posed = self.cinematic_film(partial);
        }
        if let Some((at, to_yaw, to_pitch)) = posed {
            *position = at.to_array();
            *yaw = to_yaw;
            *pitch = to_pitch;
        }
    }

    /// The arms in a scene, in place of the hand and what it holds: at rest at the picture's
    /// lower corners, one to a slot as its stack changes. Empty on the way in and out, and while
    /// the player is filmed.
    pub(in crate::game) fn cinematic_hands(
        &mut self,
        partial: f32,
    ) -> Option<(Vec<Vertex>, Vec<(u32, i32)>)> {
        if self.cinematic_filming() {
            return Some(Default::default());
        }
        let (pose, reaching, reached) = {
            let state = state();
            let scene = state.scene.as_ref()?;
            if scene.left.is_some() || state.places.is_none() || self.own_invisible() {
                return Some(Default::default());
            }
            let corner = glam::IVec3::from_array(scene.at).as_dvec3();
            let from_camera = (corner - scene.pose.0).as_vec3();
            let latest = scene
                .seen
                .iter()
                .filter_map(|(slot, _, changed)| Some((*slot, changed.as_ref()?.0)))
                .max_by_key(|(_, when)| *when)
                .filter(|(_, when)| when.elapsed().as_secs_f32() < REACH);
            let reaching = latest.and_then(|(slot, when)| {
                let place = slot_places(scene.kind, scene.ahead)
                    .into_iter()
                    .find(|(s, ..)| *s == slot)?;
                let t = when.elapsed().as_secs_f32();
                let there = if t < LAY {
                    smooth(t / LAY)
                } else {
                    1.0 - smooth((t - LAY) / (REACH - LAY))
                };
                Some((from_camera + place.1, there))
            });
            let entered = smooth(scene.since.elapsed().as_secs_f32() / ENTER);
            (scene.pose, reaching, entered)
        };
        let (camera, yaw, pitch) = pose;
        // On the way in, the picture's own turn.
        let (yaw, pitch) = self.posed_rotation.unwrap_or((yaw, pitch));
        let to_world = horizon_client::camera::view_matrix(yaw, pitch).inverse();
        let eye = camera.floor().as_ivec3();
        let light = vertex_light(self.world.light(eye.x, eye.y, eye.z));
        // The hand's own field of view beside the world's.
        let narrow = {
            let world = self.fov_degrees(partial, camera.to_array()).to_radians() * 0.5;
            let hand = self
                .hud_fov_degrees(partial, camera.to_array())
                .to_radians()
                * 0.5;
            hand.tan() / world.tan()
        };
        let target = reaching.map(|(at, there)| {
            let v = to_world.inverse().transform_vector3(at);
            (glam::Vec3::new(v.x * narrow, v.y * narrow, v.z), there)
        });
        let mut out = Vec::new();
        let mut runs = Vec::new();
        for left in [true, false] {
            let side = if left { -1.0 } else { 1.0 };
            let shoulder = glam::Vec3::new(side * 0.92, -1.0 - 0.6 * (1.0 - reached), -0.30);
            let rest = glam::Vec3::new(side * 0.60, -0.46 - 0.6 * (1.0 - reached), -0.82);
            let tip = match target {
                Some((at, there)) if (at.x < -0.02) == left => rest.lerp(at * 0.93, there),
                _ => rest,
            };
            let along = tip - shoulder;
            let length = along.length().max(0.01);
            let down = along / length;
            let across = glam::Vec3::X.reject_from(down).normalize_or(glam::Vec3::X);
            let through = across.cross(down);
            // An arm's model hangs from its shoulder: its hand is 12 pixels below, 6 to the side.
            let stretch = (length / 0.75).max(1.0);
            let pose =
                glam::Mat4::from_cols(
                    across.extend(0.0),
                    (down * stretch).extend(0.0),
                    through.extend(0.0),
                    tip.extend(1.0),
                ) * glam::Mat4::from_translation(glam::Vec3::new(side * 6.0, -12.0, 0.0) / 16.0);
            runs.push((out.len() as u32, 0));
            self.first_person_arm(left, to_world * pose, light, partial, &mut out);
        }
        Some((out, runs))
    }

    /// The stacks on the scene's block, in the world: a new one comes from the player's hand.
    pub(in crate::game) fn cinematic_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        use horizon_assets::item_model::DisplayContext;
        let mut guard = state();
        if guard.places.is_none() {
            return;
        }
        let Some(scene) = &mut guard.scene else {
            return;
        };
        let now = Instant::now();
        let corner = glam::IVec3::from_array(scene.at).as_dvec3();
        let ahead = glam::Vec3::new(scene.ahead[0], 0.0, scene.ahead[1]);
        let first = scene.seen.is_empty();
        let hand = {
            let (at, yaw, pitch) = scene.pose;
            let from = horizon_client::camera::view_matrix(yaw, pitch)
                .inverse()
                .transform_vector3(glam::Vec3::new(0.45, -0.42, -0.75));
            (at - camera).as_vec3() + from
        };
        let above = glam::IVec3::from_array(scene.at)
            + match scene.kind {
                Kind::Furnace => -ahead.as_ivec3(),
                _ => glam::IVec3::Y,
            };
        let light = vertex_light(self.world.light(above.x, above.y, above.z));
        // A stack's face (an item frame's is its -z) and its top, for a viewer above or ahead.
        let flat = glam::Mat3::from_cols(ahead.cross(glam::Vec3::NEG_Y), ahead, glam::Vec3::NEG_Y);
        let upright = glam::Mat3::from_cols(glam::Vec3::Y.cross(ahead), glam::Vec3::Y, ahead);
        for (slot, at, _) in slot_places(scene.kind, scene.ahead) {
            let stack = self.slot_view(slot);
            let index = scene.seen.iter().position(|(s, ..)| *s == slot);
            let index = index.unwrap_or_else(|| {
                scene.seen.push((slot, stack.clone(), None));
                scene.seen.len() - 1
            });
            let entry = &mut scene.seen[index];
            // The result appears by itself; a stack that shrinks as it smelts is no hand's work.
            let count = |s: &Option<ItemStack>| s.as_ref().map_or(0, |s| s.count);
            let other = entry.1.as_ref().map(|s| &s.item) != stack.as_ref().map(|s| &s.item);
            let laid = count(&stack) > count(&entry.1);
            let by_hand = match slot {
                200 | 302 => stack.is_none(),
                300 | 301 => laid || other && stack.is_some(),
                _ => other || laid,
            };
            if entry.1 != stack {
                if by_hand && !first {
                    entry.2 = Some((now, other && stack.is_some()));
                }
                entry.1 = stack.clone();
            }
            let Some(stack) = stack else {
                continue;
            };
            let state = self.resolve_item(&stack, DisplayContext::Fixed, None, 0);
            if state.is_empty() {
                continue;
            }
            // Its own size, laid as an item frame shows it: a flat one lies on a table, a block
            // stands on it.
            let mut measure = Vec::new();
            self.submit_item_world(&state, glam::Mat4::IDENTITY, light, &mut measure);
            let (low, high) = measure.iter().fold(
                (glam::Vec3::INFINITY, glam::Vec3::NEG_INFINITY),
                |(low, high), v| {
                    let p = glam::Vec3::from_array(v.pos);
                    (low.min(p), high.max(p))
                },
            );
            let span = high - low;
            if !span.is_finite() || span.max_element() <= 0.0 {
                continue;
            }
            let thin = span.z < span.max_element() * 0.3;
            let floats = slot == 200 || scene.kind == Kind::Furnace;
            let size = if slot == 200 { 0.22 } else { 0.19 };
            let scale = size / span.max_element();
            let turned = if thin && !floats { flat } else { upright };
            let lift = if floats {
                0.0
            } else if thin {
                span.z * scale * 0.5 + 0.004
            } else {
                span.y * scale * 0.5 + 0.002
            };
            let bob = if slot == 200 {
                (scene.since.elapsed().as_secs_f32() * 2.2).sin() * 0.012
            } else {
                0.0
            };
            let place = (corner - camera).as_vec3() + at + glam::Vec3::Y * (lift + bob);
            let place = match entry.2 {
                Some((when, true)) => {
                    let t = smooth((now - when).as_secs_f32() / LAY);
                    let arc = (t * std::f32::consts::PI).sin() * 0.05;
                    hand.lerp(place, t) + glam::Vec3::Y * arc
                }
                _ => place,
            };
            let centre = (low + high) * 0.5;
            let pose = glam::Mat4::from_translation(place)
                * glam::Mat4::from_mat3(turned)
                * glam::Mat4::from_scale(glam::Vec3::splat(scale))
                * glam::Mat4::from_translation(-centre);
            self.submit_item_world(&state, pose, light, out);
        }
    }

    /// The player is filmed now (AFK Cinematics).
    pub(in crate::game) fn cinematic_filming(&self) -> bool {
        self.cinematic_client() && state().film.is_some()
    }

    fn cinematic_stop(&mut self) {
        let Some(film) = state().film.take() else {
            return;
        };
        self.cinematic_hide(film.hidden_before, false);
    }

    /// The HUD and the touch buttons, hidden for the picture or back as they were.
    fn cinematic_hide(&mut self, hud: bool, buttons: bool) {
        self.ui.hide_gui = hud;
        cinematic_buttons(self, buttons);
    }

    /// Something the player did, straight from the window: it ends the filming, and is not also
    /// a tap on the world. True when nothing else may have it.
    pub(in crate::game) fn cinematic_input(&mut self, event: &WindowEvent) -> bool {
        if !self.cinematic_client() {
            return false;
        }
        let (acts, finger) = match event {
            WindowEvent::Touch(t) => (true, Some((t.id, t.phase))),
            WindowEvent::KeyboardInput { event, .. } => {
                (event.state == ElementState::Pressed, None)
            }
            WindowEvent::MouseInput { state, .. } => (*state == ElementState::Pressed, None),
            WindowEvent::MouseWheel { .. } => (true, None),
            WindowEvent::Focused(_) => (true, None),
            _ => (false, None),
        };
        if let Some((id, phase)) = finger {
            let mut state = state();
            if state.swallowed == Some(id) && phase != TouchPhase::Started {
                if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    state.swallowed = None;
                }
                return true;
            }
            state.swallowed = None;
        }
        if !acts {
            return false;
        }
        if let Some((_, since)) = &mut state().still {
            *since = Instant::now();
        }
        if !self.cinematic_filming() {
            return false;
        }
        self.cinematic_stop();
        if let Some((id, TouchPhase::Started)) = finger {
            state().swallowed = Some(id);
        }
        !matches!(event, WindowEvent::Focused(_))
    }

    /// The filming's camera, once the player has done nothing for a while.
    fn cinematic_film(&mut self, partial: f32) -> Option<Pose> {
        let here = self.settings.extras.afk_cinematics
            && self.on(super::edition_mods::AFK)
            && self.screen == Screen::Playing
            && self.title.is_none()
            && self.focused
            && self.sleeping.is_none()
            && !self.studio.flying()
            && !self.replay.playing()
            && !self.overlay_holds_view()
            && self.spectated_camera_snapshot().is_none()
            && self.camera_type.is_first_person();
        let sign = self.player.as_ref().map(|p| {
            let at = p.position;
            [
                at.x as f32,
                at.y as f32,
                at.z as f32,
                self.yaw,
                self.pitch,
                self.selected as f32,
                p.health.health(),
            ]
        });
        let still = match (here, sign) {
            (true, Some(sign)) => {
                let mut state = state();
                match &state.still {
                    Some((old, since)) if at_rest(old, &sign) => since.elapsed(),
                    _ => {
                        state.still = Some((sign, Instant::now()));
                        Duration::ZERO
                    }
                }
            }
            _ => {
                state().still = None;
                Duration::ZERO
            }
        };
        if still < Duration::from_secs(self.afk_wait().into()) {
            self.cinematic_stop();
            return None;
        }
        if !self.cinematic_filming() {
            let film = Film {
                since: Instant::now(),
                seed: self.world.game_time as u64,
                hidden_before: self.ui.hide_gui,
            };
            state().film = Some(film);
            self.cinematic_hide(true, true);
        }
        let (since, seed) = {
            let state = state();
            let film = state.film.as_ref()?;
            (film.since.elapsed().as_secs_f32(), film.seed)
        };
        let number = (since / SHOT) as u64;
        let t = since / SHOT - number as f32;
        let eye = glam::DVec3::from_array(self.eye_position()?);
        let feet = self
            .player
            .as_ref()
            .map(|p| glam::DVec3::new(p.position.x, p.position.y, p.position.z))?;
        let facing = horizon_client::mobs::anim::body_rot(self.player_model.as_ref()?, partial);
        // The first shot that has room, from this one's turn on: under a low roof only close
        // ones do.
        let mut best: Option<(f64, Pose)> = None;
        for next in 0..7 {
            // Three on at a time goes through all seven, unlike ones after another.
            let (from, target) = shot((seed + number * 3).wrapping_add(next), t, facing);
            let (from, target) = (feet + from, feet + target);
            let whole = (from - eye).length();
            let room = self.cinematic_room(eye, from);
            let at = eye + (from - eye) * (room / whole.max(1e-6));
            let (yaw, pitch) = look(at, target);
            if best
                .as_ref()
                .is_none_or(|(had, _)| room / whole > *had + 0.25)
            {
                best = Some((room / whole, (at, yaw, pitch)));
            }
            if room / whole > 0.75 {
                break;
            }
        }
        best.map(|(_, pose)| pose)
    }

    /// How far a camera may go from eye toward to before a wall, a little short of it.
    fn cinematic_room(&self, eye: glam::DVec3, to: glam::DVec3) -> f64 {
        let way = to - eye;
        let whole = way.length();
        let steps = (whole / 0.1).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let far = whole * i as f64 / steps as f64;
            if !self.cinematic_open(eye + way * (far / whole)) {
                return (far - 0.35).max(0.3);
            }
        }
        whole
    }

    /// The film's bars, and the dark between two shots.
    pub(in crate::game) fn draw_cinematic_bars(&self, batch: &mut HudBatch) {
        let Some(since) = state()
            .film
            .as_ref()
            .filter(|_| self.cinematic_client())
            .map(|f| f.since.elapsed().as_secs_f32())
        else {
            return;
        };
        let (w, h) = (batch.width, batch.height);
        let bar = (h * 0.11 * smooth(since / 0.8)).round();
        let black = rgba(0, 0, 0, 255);
        batch.fill(&self.gui.atlas, 0.0, 0.0, w, bar, black);
        batch.fill(&self.gui.atlas, 0.0, h - bar, w, bar, black);
        let into = since % SHOT;
        let edge = into.min(SHOT - into);
        let dark = (1.0 - smooth(edge / CUT)) * 255.0;
        if dark >= 1.0 {
            batch.fill(&self.gui.atlas, 0.0, 0.0, w, h, rgba(0, 0, 0, dark as u8));
        }
    }
}

/// The touch buttons go with the HUD, as they do for a recording. Outside the methods: a native
/// mod's stage refuses a hooked body with cfg in it.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn cinematic_buttons(game: &mut Game<'_>, hidden: bool) {
    game.mobile.ui.recording_hidden = hidden;
    game.mobile.controls.recording_hidden = hidden;
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn cinematic_buttons(_: &mut Game<'_>, _: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// On every side of a table and a furnace, each slot is on the screen, under the row of what
    /// the player carries, left to right and top to bottom as in the menu, and none on another.
    #[test]
    fn a_scenes_slots_keep_their_order_on_the_screen() {
        for ahead in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0f32]] {
            let way = glam::Vec3::new(ahead[0], 0.0, ahead[1]);
            let yaw = (-ahead[0]).atan2(ahead[1]).to_degrees();
            let middle = glam::Vec3::new(0.5, 0.0, 0.5);
            for (kind, camera, pitch) in [
                (
                    Kind::Table,
                    middle - way * 0.42 + glam::Vec3::Y * 1.95,
                    52.0,
                ),
                (
                    Kind::Furnace,
                    middle - way * 1.45 + glam::Vec3::Y * 0.80,
                    6.5,
                ),
            ] {
                let at: Vec<(usize, [f32; 2])> = slot_places(kind, ahead)
                    .into_iter()
                    .map(|(slot, p, _)| {
                        let p = on_screen(p - camera, yaw, pitch, 70.0, 2.16).unwrap();
                        (slot, p)
                    })
                    .collect();
                for (slot, [x, y]) in &at {
                    assert!((0.05..0.95).contains(x), "{slot}: {x}");
                    assert!((0.36..0.97).contains(y), "{slot}: {y}");
                }
                for (i, (_, a)) in at.iter().enumerate() {
                    for (_, b) in &at[i + 1..] {
                        let apart = ((a[0] - b[0]) * 2.16).hypot(a[1] - b[1]);
                        assert!(apart > 0.08, "{a:?} {b:?}");
                    }
                }
                if kind == Kind::Table {
                    let cell = |i: usize| at[i].1;
                    assert!(cell(0)[0] < cell(1)[0] && cell(1)[0] < cell(2)[0]);
                    assert!(cell(0)[1] < cell(3)[1] && cell(3)[1] < cell(6)[1]);
                    assert!(cell(9)[1] < cell(1)[1]);
                } else {
                    assert!(at[0].1[1] < at[1].1[1] && at[2].1[0] > at[0].1[0]);
                }
            }
        }
    }

    /// A gyro's drift is rest; a turn, a step, a hit and another slot are not.
    #[test]
    fn a_player_at_rest_is_told_from_one_who_plays() {
        let old = [10.0, 64.0, -3.0, 179.0, 5.0, 2.0, 18.0];
        let with = |i: usize, v: f32| {
            let mut now = old;
            now[i] = v;
            now
        };
        assert!(at_rest(&old, &old) && at_rest(&old, &with(3, -178.0)));
        assert!(at_rest(&old, &with(6, 20.0)));
        for (i, v) in [(0, 11.0), (3, 150.0), (4, 30.0), (5, 3.0), (6, 15.0)] {
            assert!(!at_rest(&old, &with(i, v)), "{i}");
        }
    }

    /// look and turn agree with the camera: ahead of the yaw and pitch is the target.
    #[test]
    fn a_shot_looks_at_its_target() {
        for index in 0..7 {
            for facing in [-170.0, 0.0, 95.0f32] {
                for t in [0.0, 0.5, 1.0] {
                    let (from, target) = shot(index, t, facing);
                    let (yaw, pitch) = look(from, target);
                    let at = on_screen((target - from).as_vec3(), yaw, pitch, 70.0, 2.0).unwrap();
                    assert!(
                        (at[0] - 0.5).abs() < 1e-3 && (at[1] - 0.5).abs() < 1e-3,
                        "{at:?}"
                    );
                }
            }
        }
        assert!((turn(170.0, -170.0, 0.5) - 180.0).abs() < 1e-3);
    }
}
