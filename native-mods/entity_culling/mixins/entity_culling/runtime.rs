// Entity Culling: turns on the game's occlusion culling of entities and
// block entities hidden behind blocks, and hides the name tags of the
// entities the culling hides. Port, for Horizon's native mod system, of
// Rayan-XOO's Android Entity Culling mod (MIT), onto the game's own
// entity-culling engine code (the engine ships the feature default Off):
// the tick hook keeps the mode on the choice made on the mod's page, and
// the name-tag hook asks the engine's own occlusion query per entity.
//
// This module sits in the name-tag pass's file (game/interface/names.rs)
// so it can reach both the game's private fields and the interface-visible
// culling helpers (`entity_culling::cull_box`, `at` and the game's
// `cull_entity_camera_bounds`) the tags hook answers with.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use crate::game::Game;
use horizon_client::graphics::EntityCullingMode;

const ID: &str = "entity_culling";
const NAME: &str = "Entity Culling";
const VERSION: &str = "1.0.0";

// ---- settings -----------------------------------------------------------------------

/// The culling mode: 0 off, 1 synchronous, 2 asynchronous (default).
static MODE: AtomicU32 = AtomicU32::new(2);
/// Hide the name tags of entities the culling hides (default on).
static TAGS: AtomicBool = AtomicBool::new(true);
/// Every game tick the tick hook counts, so the mode is reapplied now and then.
static TICKS: AtomicU32 = AtomicU32::new(0);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

fn number(game: &Game<'_>, key: &str, default: u32, max: u32) -> u32 {
    game.native_setting(ID, key)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|v| *v <= max)
        .unwrap_or(default)
}

/// The player's choices, read once per session (the page writes through).
pub(crate) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    *kept = Some(());
    MODE.store(number(game, "mode", 2, 2), Ordering::Relaxed);
    TAGS.store(flag(game, "tags", true), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    game.native_set_setting(ID, "mode", &MODE.load(Ordering::Relaxed).to_string());
    game.native_set_setting(
        ID,
        "tags",
        if TAGS.load(Ordering::Relaxed) { "true" } else { "false" },
    );
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

fn engine_mode(want: u32) -> EntityCullingMode {
    match want {
        1 => EntityCullingMode::Synchronous,
        _ => EntityCullingMode::Asynchronous,
    }
}

// ---- the hooks ----------------------------------------------------------------------

/// Every game tick: now and then, put the engine's culling mode back on the
/// player's choice, in case the game reset its options. The player's own
/// Entity Culling choice in the video settings, when not off, wins over the
/// mod, like the Android mod's engine does; the mod only lifts the default.
pub(crate) fn tick(game: &mut Game<'_>) {
    load_settings(game);
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    if n % 200 == 1 {
        let want = MODE.load(Ordering::Relaxed);
        if want != 0 && game.settings.horizon.entity_culling == EntityCullingMode::Off {
            game.settings.horizon.entity_culling = engine_mode(want);
        }
    }
}

/// A name tag about to draw: hidden when the entity stands behind blocks.
/// The engine's own answer for the entity's render bounds is asked, so the
/// tag hides exactly when the culling hides the entity's mesh.
pub(crate) fn tags(
    game: &Game<'_>,
    entity_id: u32,
    _kind: &str,
    _vanilla_visible: bool,
    visible: &mut bool,
    _text: &mut Option<String>,
) {
    if !TAGS.load(Ordering::Relaxed) || !*visible {
        return;
    }
    for m in game.mobs.iter() {
        if m.id == entity_id {
            let (lo, hi) = crate::game::entity_culling::cull_box(m, 1.0);
            if game.cull_entity_camera_bounds(lo.as_vec3(), hi.as_vec3()) {
                *visible = false;
            }
            return;
        }
    }
    for a in &game.armor_stands {
        if a.id == entity_id {
            // The stand's tag box, the name-tag pass's own dimensions
            // (names.rs): height by marker/small, width the same, grown by
            // a worn dragon head.
            let height = match (a.marker, a.small) {
                (true, _) => 0.0,
                (false, true) => 0.9875,
                _ => 1.975,
            };
            let width = if a.marker {
                0.0
            } else if a.small {
                0.25
            } else {
                0.5
            };
            let dragon = a.equipment[5]
                .as_ref()
                .is_some_and(|i| &*i.item == "minecraft:dragon_head");
            let grow = if dragon { 1.0 } else { 0.5 };
            let origin = crate::game::entity_culling::at(a.render_position(1.0));
            let half = glam::DVec3::new(width / 2.0 + grow, grow, width / 2.0 + grow);
            if game.cull_entity_camera_bounds(
                (origin - half).as_vec3(),
                (origin + glam::DVec3::new(half.x, height + grow, half.z)).as_vec3(),
            ) {
                *visible = false;
            }
            return;
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(crate) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Bật ẩn quái vật và block-entity đứng sau khối (entity culling) để tăng FPS: \
         engine Horizon tự trả lời câu hỏi bị che mỗi khung hình ở chế độ bất đồng bộ. \
         Kèm ẩn luôn tên của quái bị che. Chế độ (bất đồng bộ/đồng bộ/tắt) và ẩn tên \
         đổi được ngay trong trang này. Bản port của mod Entity Culling cho Horizon Android."
    } else {
        "Turns on the game's occlusion culling of entities and block entities hidden \
         behind blocks to raise FPS: the engine answers an occlusion query per frame, \
         asynchronously. The name tags of entities it hides hide with them. The mode \
         (asynchronous/synchronous/off) and the name tags switch on this page. A port \
         of the Entity Culling mod for Horizon Android."
    };
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{NAME} {VERSION}"),
        description: description.into(),
        keys: Vec::new(),
    });
}

pub(crate) fn page(game: &Game<'_>, mod_id: &str, labels: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    let vi = vietnamese();
    let mode = match MODE.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "Off" },
        1 => if vi { "ĐỒNG BỘ" } else { "Synchronous" },
        _ => if vi { "BẤT ĐỒNG BỘ" } else { "Asynchronous" },
    };
    let tags = TAGS.load(Ordering::Relaxed);
    if vi {
        labels.push(format!("Che quái sau khối (culling): {mode}"));
        labels.push(format!("Ẩn tên quái bị che: {}", if tags { "BẬT" } else { "TẮT" }));
    } else {
        labels.push(format!("Cull entities behind blocks: {mode}"));
        labels.push(format!("Hide occluded name tags: {}", if tags { "ON" } else { "OFF" }));
    }
}

pub(crate) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => {
            let next = (MODE.load(Ordering::Relaxed) + 1) % 3;
            MODE.store(next, Ordering::Relaxed);
            // Right away, so the click is felt; the tick keeps it after.
            game.settings.horizon.entity_culling = match next {
                0 => EntityCullingMode::Off,
                1 => EntityCullingMode::Synchronous,
                _ => EntityCullingMode::Asynchronous,
            };
        }
        1 => TAGS.store(!TAGS.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
