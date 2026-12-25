// Sounds Lite's replacement table, read by the sound engine's play hook. Lives beside the
// engine (this crate) so every sound ask reaches it with no cross-crate plumbing; the game's
// own side (horizon_client::game::sounds_lite) keeps the settings and mirrors them here.
//
// Litematica-style clean-room port of the idea behind IMB11's Sounds: vanilla events play
// the mod's own synthesized SFX instead, per event, with the ask's volume and pitch kept.
use mod_api::SoundPlay;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Replacements on (the game's side mirrors its settings here, live).
static REPLACEMENTS: AtomicBool = AtomicBool::new(true);
/// Extra sounds' volume, in percent of their base (50 to 150).
static VOLUME: AtomicU32 = AtomicU32::new(100);

/// (vanilla event, this mod's event, pitch multiplier) — sorted by the vanilla id, for
/// `binary_search_by`. The multiplier keeps a mapping's character when vanilla asks at
/// pitch 1 (steps) but also rides the ask's own pitch (a door asked lower stays lower).
const MAP: &[(&str, &str, f32)] = &[
    ("minecraft:block.amethyst.step", "sounds_lite:step.glass", 1.1),
    ("minecraft:block.barrel.close", "sounds_lite:wood.close", 1.1),
    ("minecraft:block.barrel.open", "sounds_lite:wood.open", 1.1),
    ("minecraft:block.brewing_stand.brew", "sounds_lite:ui.chat", 1.2),
    ("minecraft:block.chest.close", "sounds_lite:wood.close", 0.9),
    ("minecraft:block.chest.locked", "sounds_lite:metal.latch", 1.0),
    ("minecraft:block.chest.open", "sounds_lite:wood.open", 0.9),
    ("minecraft:block.comparator.click", "sounds_lite:ui.click", 1.4),
    ("minecraft:block.deepslate.break", "sounds_lite:dig.stone", 0.8),
    ("minecraft:block.deepslate.hit", "sounds_lite:step.stone", 0.8),
    ("minecraft:block.deepslate.step", "sounds_lite:step.stone", 0.8),
    ("minecraft:block.dirt.break", "sounds_lite:dig.grass", 0.85),
    ("minecraft:block.dirt.hit", "sounds_lite:step.grass", 0.85),
    ("minecraft:block.dirt.step", "sounds_lite:step.grass", 0.85),
    ("minecraft:block.dispenser.dispense", "sounds_lite:ui.click", 0.7),
    ("minecraft:block.dispenser.launch", "sounds_lite:bow.shoot", 0.9),
    ("minecraft:block.ender_chest.close", "sounds_lite:wood.close", 0.8),
    ("minecraft:block.ender_chest.open", "sounds_lite:wood.creak", 0.85),
    ("minecraft:block.fence_gate.close", "sounds_lite:wood.close", 1.15),
    ("minecraft:block.fence_gate.open", "sounds_lite:wood.open", 1.15),
    ("minecraft:block.fire.extinguish", "sounds_lite:item.splash", 1.2),
    ("minecraft:block.glass.break", "sounds_lite:break.glass", 1.0),
    ("minecraft:block.glass.place", "sounds_lite:place.thud", 1.3),
    ("minecraft:block.glass.step", "sounds_lite:step.glass", 1.0),
    ("minecraft:block.grass.break", "sounds_lite:dig.grass", 1.0),
    ("minecraft:block.grass.hit", "sounds_lite:step.grass", 1.0),
    ("minecraft:block.grass.place", "sounds_lite:place.thud", 1.1),
    ("minecraft:block.grass.step", "sounds_lite:step.grass", 1.0),
    ("minecraft:block.gravel.break", "sounds_lite:dig.sand", 0.9),
    ("minecraft:block.gravel.hit", "sounds_lite:step.sand", 0.9),
    ("minecraft:block.gravel.step", "sounds_lite:step.gravel", 1.0),
    ("minecraft:block.iron_door.close", "sounds_lite:metal.close", 1.0),
    ("minecraft:block.iron_door.open", "sounds_lite:metal.open", 1.0),
    ("minecraft:block.iron_trapdoor.close", "sounds_lite:metal.close", 1.25),
    ("minecraft:block.iron_trapdoor.open", "sounds_lite:metal.open", 1.25),
    ("minecraft:block.ladder.step", "sounds_lite:step.wood", 1.2),
    ("minecraft:block.leaves.break", "sounds_lite:dig.grass", 1.2),
    ("minecraft:block.leaves.step", "sounds_lite:step.grass", 1.2),
    ("minecraft:block.lever.click", "sounds_lite:ui.switch", 0.9),
    ("minecraft:block.metal.break", "sounds_lite:dig.stone", 1.1),
    ("minecraft:block.metal.hit", "sounds_lite:step.metal", 1.0),
    ("minecraft:block.metal.place", "sounds_lite:place.thud", 1.1),
    ("minecraft:block.metal.step", "sounds_lite:step.metal", 1.0),
    ("minecraft:block.moss.step", "sounds_lite:step.grass", 0.8),
    ("minecraft:block.netherrack.break", "sounds_lite:dig.stone", 0.9),
    ("minecraft:block.netherrack.hit", "sounds_lite:step.stone", 0.9),
    ("minecraft:block.netherrack.step", "sounds_lite:step.stone", 0.9),
    ("minecraft:block.piston.contract", "sounds_lite:metal.close", 0.85),
    ("minecraft:block.piston.extend", "sounds_lite:metal.open", 0.85),
    ("minecraft:block.repeater.click", "sounds_lite:ui.click", 1.35),
    ("minecraft:block.sand.break", "sounds_lite:dig.sand", 1.0),
    ("minecraft:block.sand.hit", "sounds_lite:step.sand", 1.0),
    ("minecraft:block.sand.place", "sounds_lite:dig.sand", 0.8),
    ("minecraft:block.sand.step", "sounds_lite:step.sand", 1.0),
    ("minecraft:block.shulker_box.close", "sounds_lite:metal.close", 1.3),
    ("minecraft:block.shulker_box.open", "sounds_lite:metal.open", 1.3),
    ("minecraft:block.snow.break", "sounds_lite:dig.sand", 0.75),
    ("minecraft:block.snow.hit", "sounds_lite:step.snow", 0.8),
    ("minecraft:block.snow.step", "sounds_lite:step.snow", 1.0),
    ("minecraft:block.stone.break", "sounds_lite:dig.stone", 1.0),
    ("minecraft:block.stone.button.click_off", "sounds_lite:ui.click", 0.8),
    ("minecraft:block.stone.button.click_on", "sounds_lite:ui.click", 0.85),
    ("minecraft:block.stone.hit", "sounds_lite:step.stone", 1.0),
    ("minecraft:block.stone.place", "sounds_lite:place.thud", 0.9),
    ("minecraft:block.stone.step", "sounds_lite:step.stone", 1.0),
    ("minecraft:block.stonecutter.use_wood", "sounds_lite:dig.wood", 1.0),
    ("minecraft:block.wood.break", "sounds_lite:dig.wood", 1.0),
    ("minecraft:block.wood.hit", "sounds_lite:step.wood", 1.0),
    ("minecraft:block.wood.place", "sounds_lite:place.thud", 1.05),
    ("minecraft:block.wood.step", "sounds_lite:step.wood", 1.0),
    ("minecraft:block.wooden_button.click_off", "sounds_lite:ui.switch", 1.0),
    ("minecraft:block.wooden_button.click_on", "sounds_lite:ui.switch", 1.1),
    ("minecraft:block.wooden_door.close", "sounds_lite:wood.close", 1.0),
    ("minecraft:block.wooden_door.open", "sounds_lite:wood.open", 1.0),
    ("minecraft:block.wooden_trapdoor.close", "sounds_lite:wood.close", 1.3),
    ("minecraft:block.wooden_trapdoor.open", "sounds_lite:wood.open", 1.3),
    ("minecraft:block.wool.break", "sounds_lite:dig.grass", 0.65),
    ("minecraft:block.wool.hit", "sounds_lite:step.wool", 0.8),
    ("minecraft:block.wool.step", "sounds_lite:step.wool", 1.0),
    ("minecraft:entity.arrow.hit", "sounds_lite:step.wood", 1.35),
    ("minecraft:entity.arrow.shoot", "sounds_lite:bow.shoot", 1.0),
    ("minecraft:entity.experience_orb.pickup", "sounds_lite:item.orb", 1.0),
    ("minecraft:entity.fishing_hook.splash", "sounds_lite:item.splash", 1.2),
    ("minecraft:entity.generic.drink", "sounds_lite:item.drink", 1.0),
    ("minecraft:entity.generic.eat", "sounds_lite:item.eat", 1.0),
    ("minecraft:entity.generic.explode", "sounds_lite:world.thunder", 0.75),
    ("minecraft:entity.generic.splash", "sounds_lite:item.splash", 1.0),
    ("minecraft:entity.item.break", "sounds_lite:break.glass", 0.9),
    ("minecraft:entity.item.pickup", "sounds_lite:item.pickup", 1.0),
    ("minecraft:entity.lightning_bolt.impact", "sounds_lite:world.thunder", 1.15),
    ("minecraft:entity.lightning_bolt.thunder", "sounds_lite:world.thunder", 1.0),
    ("minecraft:entity.player.levelup", "sounds_lite:item.levelup", 1.0),
    ("minecraft:ui.button.click", "sounds_lite:ui.click", 1.0),
    ("minecraft:ui.cartography_table.take_result", "sounds_lite:ui.notify", 1.0),
    ("minecraft:ui.loom.select_pattern", "sounds_lite:ui.click", 1.0),
    ("minecraft:ui.loom.take_result", "sounds_lite:ui.notify", 1.0),
    ("minecraft:ui.stonecutter.select_recipe", "sounds_lite:ui.click", 1.0),
    ("minecraft:ui.stonecutter.take_result", "sounds_lite:ui.notify", 1.0),
    ("minecraft:ui.toast.challenge_complete", "sounds_lite:item.levelup", 1.0),
    ("minecraft:ui.toast.challenge_failed", "sounds_lite:ui.close", 0.8),
];

/// The game's side mirrors its settings into these, live (a settings click, the mod's
/// enabled flag). No atomics harmed: two writes per tick at most.
pub fn sync(replacements: bool, volume_pct: u32) {
    REPLACEMENTS.store(replacements, Ordering::Relaxed);
    VOLUME.store(volume_pct.clamp(50, 150), Ordering::Relaxed);
}

/// The play hook's work: a vanilla ask becomes this mod's event, its own volume and
/// pitch kept, the mapping's pitch multiplier riding on the ask's pitch.
pub fn play(sound: &mut Option<SoundPlay>) {
    let Some(sound) = sound.as_mut() else {
        return;
    };
    if !REPLACEMENTS.load(Ordering::Relaxed) {
        return;
    }
    let Ok(i) = MAP.binary_search_by(|probe| probe.0.cmp(sound.identifier.as_str())) else {
        return;
    };
    let (.., ours, pitch) = MAP[i];
    sound.identifier = ours.to_owned();
    sound.pitch = (sound.pitch * pitch).clamp(0.25, 4.0);
    let volume = VOLUME.load(Ordering::Relaxed) as f32 / 100.0;
    if (volume - 1.0).abs() > f32::EPSILON {
        sound.volume *= volume;
    }
}

/// Whether `event` (without its namespace) is one of the mod's, so a mod's own play is
/// never replaced again (its ids are not in the table, but keep this for the tests).
pub fn ours(identifier: &str) -> bool {
    identifier.starts_with("sounds_lite:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_is_sorted_and_namespaces_vanilla() {
        for pair in MAP.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} before {}", pair[0].0, pair[1].0);
        }
        for row in MAP {
            assert!(row.0.starts_with("minecraft:"), "{}", row.0);
            assert!(ours(row.1), "{}", row.1);
        }
    }

    #[test]
    fn replaces_and_keeps_volume_and_pitch() {
        let mut ask = Some(SoundPlay::ui("minecraft:ui.button.click"));
        play(&mut ask);
        let got = ask.unwrap();
        assert_eq!(got.identifier, "sounds_lite:ui.click");
        assert!((got.volume - 1.0).abs() < 1e-4);
        let mut low = Some(SoundPlay::at(
            "minecraft:block.wooden_door.open",
            mod_api::SoundSource::Blocks,
            [0.0, 64.0, 0.0],
        ))
        .map(|s| s.with_pitch(0.8));
        play(&mut low);
        let got = low.unwrap();
        assert_eq!(got.identifier, "sounds_lite:wood.open");
        assert!((got.pitch - 0.8).abs() < 1e-4);
    }

    #[test]
    fn leaves_strangers_alone() {
        let mut ask = Some(SoundPlay::ui("minecraft:entity.pig.ambient"));
        play(&mut ask);
        assert_eq!(ask.unwrap().identifier, "minecraft:entity.pig.ambient");
        let mut own = Some(SoundPlay::ui("sounds_lite:ui.open"));
        play(&mut own);
        assert_eq!(own.unwrap().identifier, "sounds_lite:ui.open");
    }

    #[test]
    fn off_means_off() {
        sync(false, 100);
        let mut ask = Some(SoundPlay::ui("minecraft:ui.button.click"));
        play(&mut ask);
        assert_eq!(ask.unwrap().identifier, "minecraft:ui.button.click");
        sync(true, 150);
        let mut loud = Some(SoundPlay::ui("minecraft:ui.button.click").with_volume(0.4));
        play(&mut loud);
        let got = loud.unwrap();
        assert_eq!(got.identifier, "sounds_lite:ui.click");
        assert!((got.volume - 0.6).abs() < 1e-4);
        sync(true, 100);
    }
}
