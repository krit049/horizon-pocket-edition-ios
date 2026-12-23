//! Starling: a tree a saw felled tips over away from the saw before it breaks, each block
//! breaking where it lands. Create breaks a felled tree where it stands (TreeCutter), its drops
//! thrown away from the saw; this is the fall it leaves to the eye. The saw's block entity keeps
//! the falling tree (`Felling`) for the window and the players near to draw; where the world is
//! simulated, its drops wait for it to land.
use super::Game;
use std::time::Instant;
use horizon_client::items::ItemStack;
use horizon_client::mesher::Vertex;
use horizon_core::nbt::Tag;
use horizon_core::position::BlockPos;
use horizon_world::registry::{BlockRegistry, BlockStateId};

/// The ticks a felled tree takes to drop onto the log cut from under it, before it tips.
const DROP: f64 = 5.0;

/// A felled tree's block: where it stood, what it was, what it drops, and whether its break
/// shows (`BlockHelper.destroyBlockAs`'s chance, drawn when it was cut).
pub(super) struct Fallen {
    pub(super) pos: [i32; 3],
    pub(super) state: BlockStateId,
    pub(super) drops: Vec<ItemStack>,
    pub(super) burst: bool,
}

/// A tree falling: its blocks where they stood, the log the saw cut, the way it falls (the saw's
/// facing) and when it was cut (game time).
pub(super) struct FallingTree {
    blocks: Vec<([i32; 3], BlockStateId)>,
    cut: [i32; 3],
    toward: [i32; 3],
    since: i64,
}

/// A felled tree where the world is simulated: the saw that keeps it, and its blocks' drops.
pub(super) struct Felled {
    saw: [i32; 3],
    tree: FallingTree,
    fallen: Vec<Fallen>,
}

impl FallingTree {
    /// The cut log's bottom edge away from the saw, which the tree turns about.
    fn pivot(&self) -> glam::DVec3 {
        let c = self.cut.map(f64::from);
        glam::DVec3::new(c[0] + 0.5, c[1], c[2] + 0.5) + self.way() * 0.5
    }
    fn way(&self) -> glam::DVec3 {
        glam::DVec3::new(f64::from(self.toward[0]), 0.0, f64::from(self.toward[2]))
    }
    /// The ticks it takes to fall (dropping onto the cut first), and how far it turns: until
    /// its lowest block in front meets the ground, at least a third of a turn, at most a quarter.
    fn fall(&self) -> (f64, f64) {
        let (pivot, way) = (self.pivot(), self.way());
        let mut height: f64 = 1.0;
        let mut angle = std::f64::consts::FRAC_PI_2;
        for (pos, _) in &self.blocks {
            let corner = glam::DVec3::from_array(pos.map(f64::from)) - pivot - glam::DVec3::Y;
            // The block's lowest edge farthest ahead: it meets the ground first.
            let ahead = corner.dot(way) + way.x.max(0.0) + way.z.max(0.0);
            height = height.max(corner.y + 1.0);
            if ahead > 0.0 && corner.y >= 1.0 {
                angle = angle.min(corner.y.atan2(ahead));
            }
        }
        // A taller tree takes longer, as a falling pole does (its time grows with the root of
        // its height).
        (
            DROP + 8.0 + 8.0 * height.sqrt(),
            angle.max(std::f64::consts::FRAC_PI_3),
        )
    }

    /// Where it is `t` ticks after it was cut: dropping the block it lost, then turning about
    /// its pivot, up towards where it falls, faster as it goes, as a falling tree.
    fn turn(&self, t: f64) -> glam::DMat4 {
        if t < DROP {
            let f = t / DROP;
            return glam::DMat4::from_translation(glam::DVec3::NEG_Y * f * f);
        }
        let (ticks, angle) = self.fall();
        let f = ((t - DROP) / (ticks - DROP)).clamp(0.0, 1.0);
        let pivot = self.pivot();
        let axis = glam::DVec3::Y.cross(self.way()).normalize();
        glam::DMat4::from_translation(pivot)
            * glam::DMat4::from_axis_angle(axis, angle * f * f)
            * glam::DMat4::from_translation(-pivot - glam::DVec3::Y)
    }

    fn tag(&self, registry: &BlockRegistry) -> Tag {
        let blocks = self
            .blocks
            .iter()
            .filter_map(|(p, s)| {
                Some(Tag::compound([
                    ("X", Tag::Int(p[0])),
                    ("Y", Tag::Int(p[1])),
                    ("Z", Tag::Int(p[2])),
                    ("State", registry.state(*s)?.to_nbt()),
                ]))
            })
            .collect();
        Tag::compound([
            ("Blocks", Tag::List(blocks)),
            ("Cut", Tag::IntArray(self.cut.to_vec())),
            ("Toward", Tag::IntArray(self.toward.to_vec())),
            ("Since", Tag::Long(self.since)),
        ])
    }

    fn read(tag: &Tag, registry: &BlockRegistry) -> Option<Self> {
        let int = |t: &Tag, k: &str| match t.get(k) {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        };
        let three = |k: &str| match tag.get(k) {
            Some(Tag::IntArray(v)) if v.len() == 3 => Some([v[0], v[1], v[2]]),
            _ => None,
        };
        let Some(Tag::List(list)) = tag.get("Blocks") else {
            return None;
        };
        let blocks = list
            .iter()
            .filter_map(|b| {
                let state = horizon_world::chunk::BlockState::from_nbt(b.get("State")?).ok()?;
                Some((
                    [int(b, "X"), int(b, "Y"), int(b, "Z")],
                    registry.id(&state)?,
                ))
            })
            .collect();
        Some(FallingTree {
            blocks,
            cut: three("Cut")?,
            toward: three("Toward")?,
            since: match tag.get("Since") {
                Some(Tag::Long(v)) => *v,
                _ => 0,
            },
        })
    }
}

impl Game<'_> {
    /// The tree the saw at `saw` cut at `cut`, falling `toward` its facing: kept in the saw's
    /// block entity, its drops here until it lands.
    pub(super) fn start_falling_tree(
        &mut self,
        saw: [i32; 3],
        cut: [i32; 3],
        toward: [i32; 3],
        fallen: Vec<Fallen>,
    ) {
        let tree = FallingTree {
            blocks: fallen.iter().map(|b| (b.pos, b.state)).collect(),
            cut,
            toward,
            since: self.world.game_time,
        };
        if let Some((_, mut e)) = self.machine_entity(saw) {
            e.felling = Some(tree.tag(self.pack.assets.registry));
            self.set_machine_entity(saw, &e);
        }
        self.machines.falling.push(Felled { saw, tree, fallen });
    }

    /// The trees falling: each lands when its time is up, its blocks breaking where they lie,
    /// their drops there, and its saw lets it go.
    pub(super) fn tick_falling_trees(&mut self) -> super::Result<()> {
        let now = self.world.game_time;
        let (landed, falling) = std::mem::take(&mut self.machines.falling)
            .into_iter()
            .partition::<Vec<_>, _>(|f| (now - f.tree.since) as f64 >= f.tree.fall().0);
        self.machines.falling = falling;
        for felled in landed {
            let turn = felled.tree.turn(f64::INFINITY);
            for b in felled.fallen {
                let center = turn
                    .transform_point3(glam::DVec3::from_array(b.pos.map(|v| f64::from(v) + 0.5)));
                if b.burst {
                    let at = center.floor().as_ivec3().to_array();
                    self.level_event_at(2001, at, b.state.0 as i32);
                }
                for stack in b.drops {
                    self.spawn_item(stack, center.to_array(), [0.0, 0.1, 0.0], 0);
                }
            }
            if let Some((_, mut e)) = self.machine_entity(felled.saw)
                && e.felling.is_some()
            {
                e.felling = None;
                self.set_machine_entity(felled.saw, &e);
            }
        }
        self.process_level_events()
    }

    /// The trees the saws in the window are felling, turned as far as each has fallen, tinted
    /// and lit where they stood.
    pub(super) fn falling_tree_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        let registry = self.pack.assets.registry;
        let now = self.world.game_time as f64 + self.clock.fraction();
        for (pos, (_, part)) in &self.kinetics.parts {
            if part.kind != horizon_client::kinetics::KineticPart::Saw {
                continue;
            }
            let Some(tree) = super::spill::saved_entity(&self.world, *pos)
                .and_then(|tag| FallingTree::read(tag.get("Felling")?, registry))
            else {
                continue;
            };
            let t = now - tree.since as f64;
            // One kept past its fall (a world saved as it fell) is not drawn.
            if t >= tree.fall().0 {
                continue;
            }
            let turn = glam::DMat4::from_translation(-camera) * tree.turn(t);
            for (at, state) in &tree.blocks {
                let corner = glam::DVec3::from_array(at.map(f64::from));
                let pose = (turn * glam::DMat4::from_translation(corner)).as_mat4();
                let light = self.world.light(at[0], at[1], at[2]);
                let packed = (u32::from(light >> 4) * 16) | ((u32::from(light & 15) * 16) << 8);
                let seed = BlockPos::new(at[0], at[1], at[2]);
                let tint = self.particle_sprite(*state, *at).map(|(_, tint)| tint);
                let start = out.len();
                self.block_model_vertices(
                    *state,
                    horizon_core::random::position_seed(seed),
                    pose,
                    packed,
                    false,
                    out,
                );
                if let Some(tint) = tint {
                    let tint = horizon_client::mobs::render::abgr(tint);
                    for vertex in &mut out[start..] {
                        vertex.color = horizon_client::hud_layout::multiply(vertex.color, tint);
                    }
                }
            }
        }
    }
}

/// Horizon PE: the most ghost blocks drawn in a frame, and their colour (white, about 60% opaque).
const MAX_GHOSTS: usize = 1500;
const GHOST_TINT: u32 = 0x99FF_FFFF;

impl Game<'_> {
    /// Horizon PE: the blocks native mods ask to see where they are not built yet (a schematic's
    /// missing blocks), as their real models, see-through and fully lit, in the translucent item
    /// material so what stands behind them shows.
    pub(super) fn ghost_block_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        let mut ghosts = Vec::new();
        self.native_ghost_blocks(&mut ghosts);
        for (at, state) in ghosts.into_iter().take(MAX_GHOSTS) {
            let corner = glam::DVec3::from_array(at.map(f64::from)) - camera;
            let pose = glam::DMat4::from_translation(corner).as_mat4();
            let packed = (15 * 16) | ((15 * 16) << 8);
            let seed = BlockPos::new(at[0], at[1], at[2]);
            let tint = self.particle_sprite(state, at).map(|(_, tint)| tint);
            let start = out.len();
            self.block_model_vertices(
                state,
                horizon_core::random::position_seed(seed),
                pose,
                packed,
                false,
                out,
            );
            let tint = tint.map(horizon_client::mobs::render::abgr);
            for vertex in &mut out[start..] {
                if let Some(tint) = tint {
                    vertex.color = horizon_client::hud_layout::multiply(vertex.color, tint);
                }
                vertex.color = horizon_client::hud_layout::multiply(vertex.color, GHOST_TINT);
                vertex.layer =
                    (vertex.layer & !0xffff) | horizon_client::gfx::TRANSLUCENT_ITEM_OVERLAY;
            }
        }
    }
}

/// Horizon PE: "A Good Place" (MehVahdJukaar, MIT licence), in this client's own way. A block
/// the player places lands with a pop: a see-through copy of it, a little larger, comes in from
/// the player's side and settles onto the block as it fades. The real block is there at once
/// (its collision, its light), so nothing about play changes; only the look.
mod place_pop {
    use horizon_world::registry::BlockStateId;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// How long a place stays watched for the block to appear (a server answers late).
    pub(super) const WATCH: Duration = Duration::from_millis(1500);
    /// How long the pop lasts.
    pub(super) const POP: f32 = 0.34;
    /// The most pops drawn at once (a fast bridge).
    pub(super) const MAX: usize = 48;

    pub(super) struct Watch {
        pub(super) at: [i32; 3],
        pub(super) before: BlockStateId,
        pub(super) from: [f32; 3],
        pub(super) since: Instant,
    }
    pub(super) struct Pop {
        pub(super) at: [i32; 3],
        pub(super) state: BlockStateId,
        pub(super) from: [f32; 3],
        pub(super) since: Instant,
    }
    #[derive(Default)]
    pub(super) struct State {
        pub(super) watches: Vec<Watch>,
        pub(super) pops: Vec<Pop>,
    }
    pub(super) static STATE: Mutex<State> = Mutex::new(State {
        watches: Vec::new(),
        pops: Vec::new(),
    });
}

impl Game<'_> {
    /// Horizon PE (A Good Place): the player is about to use what they hold on the block they
    /// aim at; the two places a block could land (the block itself when it is replaced, or the
    /// one beside the face) are watched for a new block.
    pub(in crate::game) fn place_pop_watch(&self) {
        // A LAN guest's or the server's own turn is not the player's.
        if !self.options.execution_role.is_client() || self.lan_acting.is_some() {
            return;
        }
        let Some(hit) = self.pick() else {
            return;
        };
        // Horizon PE (Cinematic Interactions): the menu this may open is that block's.
        self.cinematic_used(hit.pos);
        if !self.on(super::edition_mods::PLACE) {
            return;
        }
        let Some((eye, _)) = self.aim() else {
            return;
        };
        let Ok(mut state) = place_pop::STATE.lock() else {
            return;
        };
        let now = Instant::now();
        state.watches.retain(|w| now.duration_since(w.since) < place_pop::WATCH);
        let beside = std::array::from_fn(|i| hit.pos[i] + hit.face[i]);
        for at in [hit.pos, beside] {
            let centre = at.map(|v| f64::from(v) + 0.5);
            let d = std::array::from_fn::<f64, 3, _>(|i| eye[i] - centre[i]);
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            let from = d.map(|v| (v / len) as f32);
            let before = self.world.block(at[0], at[1], at[2]);
            state.watches.retain(|w| w.at != at);
            state.watches.push(place_pop::Watch { at, before, from, since: now });
        }
        state.watches.truncate(place_pop::MAX * 2);
    }

    /// Horizon PE (A Good Place): the pops of the blocks just placed.
    pub(super) fn place_pop_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        self.cinematic_geometry(camera, out);
        let Ok(mut state) = place_pop::STATE.lock() else {
            return;
        };
        if state.watches.is_empty() && state.pops.is_empty() {
            return;
        }
        let now = Instant::now();
        let facts = self.res.facts();
        let mut landed = Vec::new();
        state.watches.retain(|w| {
            if now.duration_since(w.since) >= place_pop::WATCH {
                return false;
            }
            let block = self.world.block(w.at[0], w.at[1], w.at[2]);
            if block != w.before && !facts.is_air(block) {
                landed.push(place_pop::Pop { at: w.at, state: block, from: w.from, since: now });
                return false;
            }
            true
        });
        state.pops.extend(landed);
        state
            .pops
            .retain(|p| now.duration_since(p.since).as_secs_f32() < place_pop::POP);
        let skip = state.pops.len().saturating_sub(place_pop::MAX);
        let (grow, away) = [(0.16, 0.25), (0.35, 0.55), (0.60, 1.0)][self.place_pop_size() as usize];
        for pop in &state.pops[skip..] {
            let t = (now.duration_since(pop.since).as_secs_f32() / place_pop::POP).clamp(0.0, 1.0);
            // Solid until it has landed, then it gives way to the block itself.
            let ease = 1.0 - (1.0 - t).powi(3);
            let scale = 1.012 + grow * (1.0 - ease);
            let push = away * (1.0 - ease);
            let alpha = (((1.0 - t) / 0.3).min(1.0) * 255.0) as u32;
            if alpha < 4 {
                continue;
            }
            let at = pop.at;
            let centre = glam::DVec3::from_array(at.map(|v| f64::from(v) + 0.5)) - camera
                + glam::DVec3::from_array(pop.from.map(|v| f64::from(v * push)));
            let pose = (glam::DMat4::from_translation(centre)
                * glam::DMat4::from_scale(glam::DVec3::splat(f64::from(scale)))
                * glam::DMat4::from_translation(glam::DVec3::splat(-0.5)))
            .as_mat4();
            let light = self.world.light(at[0], at[1], at[2]);
            let packed = (u32::from(light >> 4) * 16) | ((u32::from(light & 15) * 16) << 8);
            let seed = BlockPos::new(at[0], at[1], at[2]);
            let tint = self.particle_sprite(pop.state, at).map(|(_, tint)| tint);
            let start = out.len();
            self.block_model_vertices(
                pop.state,
                horizon_core::random::position_seed(seed),
                pose,
                packed,
                false,
                out,
            );
            let tint = tint.map(horizon_client::mobs::render::abgr);
            let fade = (alpha << 24) | 0x00FF_FFFF;
            for vertex in &mut out[start..] {
                if let Some(tint) = tint {
                    vertex.color = horizon_client::hud_layout::multiply(vertex.color, tint);
                }
                vertex.color = horizon_client::hud_layout::multiply(vertex.color, fade);
                vertex.layer =
                    (vertex.layer & !0xffff) | horizon_client::gfx::TRANSLUCENT_ITEM_OVERLAY;
            }
        }
    }
}
