// Meteor Lite: a small set of Meteor Client's modules for your own worlds, each
// switched on or off from Options > Mods or with `/meteor <module>`.
// Fly, Speed, No fall and Noclip change only the local player's body; they are
// meant for single-player and LAN worlds you own. A server that checks movement
// will pull you back.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ID: &str = "meteor_lite";
pub const NAME: &str = "Meteor Lite";
pub const VERSION: &str = "0.9.0";
pub const DESCRIPTION: &str =
    "Meteor-style ClickGUI on Right Shift: categories, module settings, search. Combat, structure ESP, movement, HUD.";
pub const INK: u32 = 0xFFFF_FFFF;
pub const BACKGROUND: u32 = 0x9000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    ActiveModules,
    Fps,
    Cps,
    Coords,
    AutoRespawn,
    Fly,
    Speed,
    NoFall,
    Noclip,
    OreEsp,
    ChestEsp,
    SpawnerEsp,
    Tracers,
    Search,
    AutoWalk,
    AutoSprint,
    AutoMine,
    Glide,
    LavaEsp,
    Waypoint,
    DeathPoint,
    Direction,
    LookingAt,
    PortalEsp,
    TechEsp,
    TrapEsp,
    SculkEsp,
    SpecialEsp,
    GeodeEsp,
    BedEsp,
    DebrisEsp,
    WebEsp,
    RailEsp,
    ObsidianEsp,
    DungeonEsp,
    FortressEsp,
    TreasureEsp,
    Jetpack,
    Hover,
    LowGravity,
    PitchHud,
    NetherCoords,
    ChunkHud,
    BlockUnder,
    SpeedHud,
    Odometer,
    Session,
    LowY,
    AutoJump,
    AutoSneak,
    AutoTool,
    Vitals,
    Frames,
    HandHud,
    PlayerLines,
    AutoAttack,
    KillAura,
    FlyingBoat,
    Jesus,
    HighJump,
    AirJump,
    FastClimb,
    AntiVoid,
    Timer,
    Spider,
    Strafe,
    Criticals,
    AutoEat,
    AntiAfk,
    MobEsp,
    CityEsp,
    HoleEsp,
    TunnelEsp,
    BetterStorageEsp,
    BeehiveEsp,
    DripstoneEsp,
    KelpEsp,
    CobblestoneEsp,
    PillagerEsp,
    SkeletonHorseEsp,
    PlayerDetection,
    DrownedTridentEsp,
    BlockNotifier,
    TargetEsp,
    TargetHud,
}

impl Module {
    pub const ALL: [Module; 85] = [
        Module::ActiveModules,
        Module::Fps,
        Module::Cps,
        Module::Coords,
        Module::AutoRespawn,
        Module::Fly,
        Module::Speed,
        Module::NoFall,
        Module::Noclip,
        Module::OreEsp,
        Module::ChestEsp,
        Module::SpawnerEsp,
        Module::Tracers,
        Module::Search,
        Module::AutoWalk,
        Module::AutoSprint,
        Module::AutoMine,
        Module::Glide,
        Module::LavaEsp,
        Module::Waypoint,
        Module::DeathPoint,
        Module::Direction,
        Module::LookingAt,
        Module::PortalEsp,
        Module::TechEsp,
        Module::TrapEsp,
        Module::SculkEsp,
        Module::SpecialEsp,
        Module::GeodeEsp,
        Module::BedEsp,
        Module::DebrisEsp,
        Module::WebEsp,
        Module::RailEsp,
        Module::ObsidianEsp,
        Module::DungeonEsp,
        Module::FortressEsp,
        Module::TreasureEsp,
        Module::Jetpack,
        Module::Hover,
        Module::LowGravity,
        Module::PitchHud,
        Module::NetherCoords,
        Module::ChunkHud,
        Module::BlockUnder,
        Module::SpeedHud,
        Module::Odometer,
        Module::Session,
        Module::LowY,
        Module::AutoJump,
        Module::AutoSneak,
        Module::AutoTool,
        Module::Vitals,
        Module::Frames,
        Module::HandHud,
        Module::PlayerLines,
        Module::AutoAttack,
        Module::KillAura,
        Module::FlyingBoat,
        Module::Jesus,
        Module::HighJump,
        Module::AirJump,
        Module::FastClimb,
        Module::AntiVoid,
        Module::Timer,
        Module::Spider,
        Module::Strafe,
        Module::Criticals,
        Module::AutoEat,
        Module::AntiAfk,
        Module::MobEsp,
        Module::CityEsp,
        Module::HoleEsp,
        Module::TunnelEsp,
        Module::BetterStorageEsp,
        Module::BeehiveEsp,
        Module::DripstoneEsp,
        Module::KelpEsp,
        Module::CobblestoneEsp,
        Module::PillagerEsp,
        Module::SkeletonHorseEsp,
        Module::PlayerDetection,
        Module::DrownedTridentEsp,
        Module::BlockNotifier,
        Module::TargetEsp,
        Module::TargetHud,
    ];
    pub const fn key(self) -> &'static str {
        match self {
            Module::ActiveModules => "active-modules",
            Module::Fps => "fps",
            Module::Cps => "cps",
            Module::Coords => "coords",
            Module::AutoRespawn => "auto-respawn",
            Module::Fly => "fly",
            Module::Speed => "speed-boost",
            Module::NoFall => "no-fall",
            Module::Noclip => "noclip",
            Module::OreEsp => "ore-esp",
            Module::ChestEsp => "chest-esp",
            Module::SpawnerEsp => "spawner-esp",
            Module::Tracers => "tracers",
            Module::Search => "search",
            Module::AutoWalk => "auto-walk",
            Module::AutoSprint => "auto-sprint",
            Module::AutoMine => "auto-mine",
            Module::Glide => "glide",
            Module::LavaEsp => "lava-esp",
            Module::Waypoint => "waypoint",
            Module::DeathPoint => "death-point",
            Module::Direction => "direction",
            Module::LookingAt => "looking-at",
            Module::PortalEsp => "portal-esp",
            Module::TechEsp => "tech-esp",
            Module::TrapEsp => "trap-esp",
            Module::SculkEsp => "sculk-esp",
            Module::SpecialEsp => "special-esp",
            Module::GeodeEsp => "geode-esp",
            Module::BedEsp => "bed-esp",
            Module::DebrisEsp => "debris-esp",
            Module::WebEsp => "web-esp",
            Module::RailEsp => "rail-esp",
            Module::ObsidianEsp => "obsidian-esp",
            Module::DungeonEsp => "dungeon-esp",
            Module::FortressEsp => "fortress-esp",
            Module::TreasureEsp => "treasure-esp",
            Module::Jetpack => "jetpack",
            Module::Hover => "hover",
            Module::LowGravity => "low-gravity",
            Module::PitchHud => "pitch",
            Module::NetherCoords => "nether-coords",
            Module::ChunkHud => "chunk",
            Module::BlockUnder => "block-under",
            Module::SpeedHud => "speed-hud",
            Module::Odometer => "odometer",
            Module::Session => "session",
            Module::LowY => "low-y",
            Module::AutoJump => "auto-jump",
            Module::AutoSneak => "auto-sneak",
            Module::AutoTool => "auto-tool",
            Module::Vitals => "vitals",
            Module::Frames => "frame-stats",
            Module::HandHud => "held-item",
            Module::PlayerLines => "player-tracers",
            Module::AutoAttack => "auto-attack",
            Module::KillAura => "kill-aura",
            Module::FlyingBoat => "flying-boat",
            Module::Jesus => "jesus",
            Module::HighJump => "high-jump",
            Module::AirJump => "air-jump",
            Module::FastClimb => "fast-climb",
            Module::AntiVoid => "anti-void",
            Module::Timer => "timer",
            Module::Spider => "spider",
            Module::Strafe => "strafe",
            Module::Criticals => "criticals",
            Module::AutoEat => "auto-eat",
            Module::AntiAfk => "anti-afk",
            Module::MobEsp => "mob-esp",
            Module::CityEsp => "city-esp",
            Module::HoleEsp => "hole-esp",
            Module::TunnelEsp => "tunnel-esp",
            Module::BetterStorageEsp => "better-storage-esp",
            Module::BeehiveEsp => "beehive-esp",
            Module::DripstoneEsp => "dripstone-esp",
            Module::KelpEsp => "kelp-esp",
            Module::CobblestoneEsp => "cobblestone-esp",
            Module::PillagerEsp => "pillager-esp",
            Module::SkeletonHorseEsp => "skeleton-horse-esp",
            Module::PlayerDetection => "player-detection",
            Module::DrownedTridentEsp => "drowned-trident-esp",
            Module::BlockNotifier => "block-notifier",
            Module::TargetEsp => "target-esp",
            Module::TargetHud => "target-hud",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Module::ActiveModules => "Active modules",
            Module::Fps => "FPS",
            Module::Cps => "CPS",
            Module::Coords => "Coordinates",
            Module::AutoRespawn => "Auto respawn",
            Module::Fly => "Fly",
            Module::Speed => "Speed",
            Module::NoFall => "No fall",
            Module::Noclip => "Noclip",
            Module::OreEsp => "Ore ESP",
            Module::ChestEsp => "Chest ESP",
            Module::SpawnerEsp => "Spawner ESP",
            Module::Tracers => "Tracers",
            Module::Search => "Search",
            Module::AutoWalk => "Auto walk",
            Module::AutoSprint => "Auto sprint",
            Module::AutoMine => "Auto mine",
            Module::Glide => "Glide",
            Module::LavaEsp => "Lava ESP",
            Module::Waypoint => "Waypoint",
            Module::DeathPoint => "Death point",
            Module::Direction => "Direction",
            Module::LookingAt => "Looking at",
            Module::PortalEsp => "Portal ESP",
            Module::TechEsp => "Redstone ESP",
            Module::TrapEsp => "Trap ESP",
            Module::SculkEsp => "Sculk ESP",
            Module::SpecialEsp => "Special ESP",
            Module::GeodeEsp => "Geode ESP",
            Module::BedEsp => "Bed ESP",
            Module::DebrisEsp => "Debris ESP",
            Module::WebEsp => "Cobweb ESP",
            Module::RailEsp => "Rail ESP",
            Module::ObsidianEsp => "Obsidian ESP",
            Module::DungeonEsp => "Dungeon ESP",
            Module::FortressEsp => "Fortress ESP",
            Module::TreasureEsp => "Gold ESP",
            Module::Jetpack => "Jetpack",
            Module::Hover => "Hover",
            Module::LowGravity => "Low gravity",
            Module::PitchHud => "Pitch",
            Module::NetherCoords => "Nether coords",
            Module::ChunkHud => "Chunk",
            Module::BlockUnder => "Block under",
            Module::SpeedHud => "Speed readout",
            Module::Odometer => "Distance walked",
            Module::Session => "Session time",
            Module::LowY => "Low Y warning",
            Module::AutoJump => "Auto jump",
            Module::AutoSneak => "Auto sneak",
            Module::AutoTool => "Auto tool",
            Module::Vitals => "Health and food",
            Module::Frames => "FPS lows",
            Module::HandHud => "Held item",
            Module::PlayerLines => "Player tracers",
            Module::AutoAttack => "Auto attack",
            Module::KillAura => "KillAura",
            Module::FlyingBoat => "Flying boat",
            Module::Jesus => "Jesus",
            Module::HighJump => "High jump",
            Module::AirJump => "Air jump",
            Module::FastClimb => "Fast climb",
            Module::AntiVoid => "Anti void",
            Module::Timer => "Timer",
            Module::Spider => "Spider",
            Module::Strafe => "Strafe",
            Module::Criticals => "Criticals",
            Module::AutoEat => "Auto eat",
            Module::AntiAfk => "Anti AFK",
            Module::MobEsp => "Mob ESP",
            Module::CityEsp => "City ESP",
            Module::HoleEsp => "Hole ESP",
            Module::TunnelEsp => "Tunnel ESP",
            Module::BetterStorageEsp => "Better Storage ESP",
            Module::BeehiveEsp => "Beehive ESP",
            Module::DripstoneEsp => "Dripstone ESP",
            Module::KelpEsp => "Kelp ESP",
            Module::CobblestoneEsp => "Cobblestone ESP",
            Module::PillagerEsp => "Pillager ESP",
            Module::SkeletonHorseEsp => "Skeleton Horse ESP",
            Module::PlayerDetection => "Player Detection",
            Module::DrownedTridentEsp => "Drowned Trident ESP",
            Module::BlockNotifier => "Block Notifier",
            Module::TargetEsp => "Target ESP",
            Module::TargetHud => "Target HUD",
        }
    }
    /// The ClickGUI category: 0 Combat, 1 Player, 2 Movement, 3 Render, 4 World, 5 Misc, 6 HUD.
    pub const fn category(self) -> usize {
        use Module::*;
        match self {
            KillAura | AutoAttack | Criticals => 0,
            AutoRespawn | AutoTool | AutoMine | AutoEat | AutoWalk | AutoSprint | AutoJump
            | AutoSneak => 1,
            Fly | Speed | NoFall | Noclip | Glide | Jetpack | Hover | LowGravity | FlyingBoat
            | Jesus | HighJump | AirJump | FastClimb | AntiVoid | Spider | Strafe => 2,
            Tracers | PlayerLines | Search | Waypoint | DeathPoint | MobEsp | CityEsp | HoleEsp | TunnelEsp => 3,
            Timer | BlockNotifier => 4,
            AntiAfk | PlayerDetection => 5,
            ActiveModules | Fps | Cps | Coords | Direction | LookingAt | PitchHud
            | NetherCoords | ChunkHud | BlockUnder | SpeedHud | Odometer | Session | LowY
            | Vitals | Frames | HandHud | TargetHud => 6,
            _ => 3,
        }
    }
    /// What the module does, for its settings panel.
    pub const fn info(self) -> &'static str {
        match self {
            Module::ActiveModules => "Lists the modules that are on.",
            Module::Fps => "Frames per second.",
            Module::Cps => "Attack and use clicks per second.",
            Module::Coords => "Where you stand.",
            Module::AutoRespawn => "Presses the button on the death screen.",
            Module::Fly => "Flies. Hold jump to rise, sneak to sink.",
            Module::Speed => "Runs faster on the ground.",
            Module::NoFall => "Never takes fall damage.",
            Module::Noclip => "Walks through blocks.",
            Module::OreEsp => "Outlines ores through walls.",
            Module::ChestEsp => "Outlines chests, barrels and shulker boxes.",
            Module::SpawnerEsp => "Outlines spawners, vaults and portal frames.",
            Module::Tracers => "Draws a line from you to each outlined block.",
            Module::Search => "Outlines the block named in its settings.",
            Module::AutoWalk => "Holds forward.",
            Module::AutoSprint => "Sprints while moving.",
            Module::AutoMine => "Holds the attack key.",
            Module::Glide => "Falls slowly, like a feather.",
            Module::LavaEsp => "Outlines lava.",
            Module::Waypoint => "Marks the point you saved with /mt waypoint set.",
            Module::DeathPoint => "Marks where you last died.",
            Module::Direction => "Which way you face.",
            Module::LookingAt => "The block under the crosshair.",
            Module::PortalEsp => "Outlines portals and gateways.",
            Module::TechEsp => "Outlines redstone parts.",
            Module::TrapEsp => "Outlines TNT, tripwire and pressure plates.",
            Module::SculkEsp => "Outlines sculk.",
            Module::SpecialEsp => "Outlines beacons, conduits and other special blocks.",
            Module::GeodeEsp => "Outlines amethyst geodes.",
            Module::BedEsp => "Outlines beds.",
            Module::DebrisEsp => "Outlines ancient debris.",
            Module::WebEsp => "Outlines cobwebs.",
            Module::RailEsp => "Outlines rails.",
            Module::ObsidianEsp => "Outlines obsidian.",
            Module::DungeonEsp => "Outlines mossy cobblestone.",
            Module::FortressEsp => "Outlines nether bricks.",
            Module::TreasureEsp => "Outlines gold blocks.",
            Module::Jetpack => "Hold jump to rise in the air.",
            Module::Hover => "Holds your height in the air.",
            Module::LowGravity => "Falls slowly.",
            Module::PitchHud => "Where you look up or down.",
            Module::NetherCoords => "Your position in the other dimension.",
            Module::ChunkHud => "The chunk you are in.",
            Module::BlockUnder => "The block under your feet.",
            Module::SpeedHud => "How fast you move.",
            Module::Odometer => "How far you walked.",
            Module::Session => "Time in this session.",
            Module::LowY => "Warns near the void.",
            Module::AutoJump => "Jumps while walking.",
            Module::AutoSneak => "Holds sneak.",
            Module::AutoTool => "Picks the best hotbar tool while digging.",
            Module::Vitals => "Health, food and saturation.",
            Module::Frames => "Lowest FPS and 1% low.",
            Module::HandHud => "The item in your hand.",
            Module::PlayerLines => "Draws a line to each player.",
            Module::AutoAttack => "Swings every quarter of a second.",
            Module::KillAura => "Aims at and attacks what is in reach.",
            Module::FlyingBoat => "Your boat flies. Jump rises, sneak sinks.",
            Module::Jesus => "Walks on water. Sneak to sink.",
            Module::HighJump => "Jumps higher.",
            Module::AirJump => "Jumps again in mid-air.",
            Module::FastClimb => "Climbs ladders and vines faster.",
            Module::AntiVoid => "Returns you to the last ground if you fall out.",
            Module::Timer => "Changes the speed of your game.",
            Module::Spider => "Climbs walls.",
            Module::Strafe => "Keeps your speed in the air.",
            Module::Criticals => "Makes KillAura's hits critical.",
            Module::AutoEat => "Eats from the hotbar when hungry.",
            Module::AntiAfk => "Jumps or swings now and then so you are not idle.",
            Module::MobEsp => "Outlines players and mobs through walls.",
            Module::CityEsp => "Highlights obsidian near other players.",
            Module::HoleEsp => "Outlines enclosed two-block holes nearby.",
            Module::TunnelEsp => "Highlights enclosed one-wide passages nearby.",
            Module::BetterStorageEsp => "Colored outlines of storage and utility blocks. Enable Tracers for lines.",
            Module::BeehiveEsp => "Outlines bee nests and beehives.",
            Module::DripstoneEsp => "Outlines dripstone and pointed dripstone.",
            Module::KelpEsp => "Outlines kelp plants nearby.",
            Module::CobblestoneEsp => "Outlines cobblestone and mossy cobblestone.",
            Module::PillagerEsp => "Outlines nearby pillagers.",
            Module::SkeletonHorseEsp => "Outlines nearby skeleton horses.",
            Module::PlayerDetection => "Notifies when a remote player entity comes into view range.",
            Module::DrownedTridentEsp => "Outlines drowned carrying a trident when equipment is known.",
            Module::BlockNotifier => "Notifies when a matching loaded block enters scan range.",
            Module::TargetEsp => "Highlights the nearest living target within range.",
            Module::TargetHud => "Shows the nearest living target and health within range.",
        }
    }
    const fn default_on(self) -> bool {
        matches!(self, Module::ActiveModules | Module::Fps)
    }
    pub fn parse(name: &str) -> Option<Module> {
        let name = name.trim().to_ascii_lowercase().replace('_', "-");
        if name == "speed" {
            return Some(Module::Speed);
        }
        Module::ALL.into_iter().find(|m| m.key() == name)
    }
}

pub fn is_on(module: Module, get: impl Fn(&str) -> Option<String>) -> bool {
    match get(module.key()).as_deref().map(str::trim) {
        Some("true") => true,
        Some("false") => false,
        _ => module.default_on(),
    }
}

pub fn stored(on: bool) -> &'static str {
    if on {
        "true"
    } else {
        "false"
    }
}

pub fn labels(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    Module::ALL
        .into_iter()
        .map(|m| format!("{}: {}", m.label(), if is_on(m, &get) { "ON" } else { "OFF" }))
        .collect()
}

// ---- settings ----------------------------------------------------------------------

/// What a setting is, as the ClickGUI draws it and `/meteor <key> <value>` sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Toggle(bool),
    Number { min: f32, max: f32, step: f32, default: f32 },
    Choice { options: &'static [&'static str], default: usize },
    Text,
}

#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

impl Setting {
    pub const fn toggle(key: &'static str, label: &'static str, default: bool) -> Setting {
        Setting { key, label, kind: Kind::Toggle(default) }
    }
    pub const fn number(
        key: &'static str,
        label: &'static str,
        min: f32,
        max: f32,
        step: f32,
        default: f32,
    ) -> Setting {
        Setting { key, label, kind: Kind::Number { min, max, step, default } }
    }
    pub const fn choice(
        key: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        default: usize,
    ) -> Setting {
        Setting { key, label, kind: Kind::Choice { options, default } }
    }
    pub const fn text(key: &'static str, label: &'static str) -> Setting {
        Setting { key, label, kind: Kind::Text }
    }
}

pub const FLY_SPEED: Setting = Setting::number("fly-speed", "Fly speed", 1.0, 20.0, 0.5, 3.0);
pub const SPEED: Setting = Setting::number("speed", "Speed", 1.0, 20.0, 0.1, 1.6);
pub const ESP_RADIUS: Setting = Setting::number("esp-radius", "ESP radius", 4.0, 40.0, 1.0, 24.0);
pub const KA_RANGE: Setting = Setting::number("ka-range", "Range", 2.0, 6.0, 0.1, 4.5);
pub const KA_PLAYERS: Setting = Setting::toggle("ka-players", "Target players", true);
pub const KA_HOSTILES: Setting = Setting::toggle("ka-hostiles", "Target hostile mobs", true);
pub const KA_PASSIVES: Setting = Setting::toggle("ka-passives", "Target passive mobs", false);
pub const KA_ROTATE: Setting =
    Setting::choice("ka-rotate", "Rotate", &["Always", "On hit", "None"], 0);
pub const KA_WALLS: Setting = Setting::toggle("ka-walls", "Through walls", false);
pub const KA_DELAY: Setting =
    Setting::number("ka-delay", "Hit delay (0 = vanilla)", 0.0, 20.0, 1.0, 0.0);
pub const CRIT_MODE: Setting = Setting::choice("crit-mode", "Mode", &["Mini jump", "Jump"], 0);
pub const EAT_THRESHOLD: Setting = Setting::number("eat-threshold", "Eat below", 1.0, 20.0, 1.0, 14.0);
pub const TIMER_MULTIPLIER: Setting =
    Setting::number("timer-multiplier", "Multiplier", 0.1, 10.0, 0.1, 1.0);
pub const STRAFE_SPEED: Setting = Setting::number("strafe-speed", "Air speed", 0.1, 1.0, 0.01, 0.28);
pub const SPIDER_SPEED: Setting = Setting::number("spider-speed", "Climb speed", 0.05, 1.0, 0.05, 0.2);
pub const BOAT_SPEED: Setting = Setting::number("boat-speed", "Speed", 0.05, 2.0, 0.05, 0.3);
pub const AFK_MODE: Setting = Setting::choice("afk-mode", "Mode", &["Jump", "Swing", "Both"], 2);
/// What the Search module looks for: a block name or a part of one.
pub const SEARCH_KEY: &str = "search-block";
pub const SEARCH_BLOCK: Setting = Setting::text(SEARCH_KEY, "Block");

pub const STORAGE_CHEST: Setting = Setting::toggle("storage-chests", "Chests", true);
pub const STORAGE_ENDER: Setting = Setting::toggle("storage-ender", "Ender Chests", true);
pub const STORAGE_SHULKER: Setting = Setting::toggle("storage-shulker", "Shulker Boxes", true);
pub const STORAGE_SPAWNER: Setting = Setting::toggle("storage-spawner", "Spawners", true);
pub const STORAGE_FURNACE: Setting = Setting::toggle("storage-furnace", "Furnaces", true);
pub const STORAGE_BARREL: Setting = Setting::toggle("storage-barrel", "Barrels", true);
pub const STORAGE_ENCHANT: Setting = Setting::toggle("storage-enchant", "Enchanting Tables", true);
pub const STORAGE_PISTON: Setting = Setting::toggle("storage-piston", "Pistons", true);
pub const STORAGE_HOPPER: Setting = Setting::toggle("storage-hopper", "Hoppers", true);
pub const STORAGE_COLOR_CHEST: Setting = Setting::text("storage-color-chests", "Chests color hex");
pub const STORAGE_COLOR_ENDER: Setting = Setting::text("storage-color-ender", "Ender Chests color hex");
pub const STORAGE_COLOR_SHULKER: Setting = Setting::text("storage-color-shulker", "Shulker Boxes color hex");
pub const STORAGE_COLOR_SPAWNER: Setting = Setting::text("storage-color-spawner", "Spawners color hex");
pub const STORAGE_COLOR_FURNACE: Setting = Setting::text("storage-color-furnace", "Furnaces color hex");
pub const STORAGE_COLOR_BARREL: Setting = Setting::text("storage-color-barrel", "Barrels color hex");
pub const STORAGE_COLOR_ENCHANT: Setting = Setting::text("storage-color-enchant", "Enchanting Tables color hex");
pub const STORAGE_COLOR_PISTON: Setting = Setting::text("storage-color-piston", "Pistons color hex");
pub const STORAGE_COLOR_HOPPER: Setting = Setting::text("storage-color-hopper", "Hoppers color hex");
pub const STORAGE_ALPHA: Setting = Setting::number("storage-alpha", "Alpha", 0.0, 255.0, 1.0, 255.0);
pub const STORAGE_TRACERS: Setting = Setting::toggle("storage-tracers", "Storage tracers", false);
pub const STORAGE_SHAPE: Setting = Setting::choice("storage-shape", "Shape mode", &["Both", "Lines", "Sides"], 0);

/// Every setting there is, in the order `/meteor list` could name them.
pub const SETTINGS: [Setting; 39] = [
    FLY_SPEED,
    SPEED,
    ESP_RADIUS,
    KA_RANGE,
    KA_PLAYERS,
    KA_HOSTILES,
    KA_PASSIVES,
    KA_ROTATE,
    KA_WALLS,
    KA_DELAY,
    CRIT_MODE,
    EAT_THRESHOLD,
    TIMER_MULTIPLIER,
    STRAFE_SPEED,
    SPIDER_SPEED,
    BOAT_SPEED,
    AFK_MODE,
    SEARCH_BLOCK,
    STORAGE_CHEST,
    STORAGE_ENDER,
    STORAGE_SHULKER,
    STORAGE_SPAWNER,
    STORAGE_FURNACE,
    STORAGE_BARREL,
    STORAGE_ENCHANT,
    STORAGE_PISTON,
    STORAGE_HOPPER,
    STORAGE_COLOR_CHEST,
    STORAGE_COLOR_ENDER,
    STORAGE_COLOR_SHULKER,
    STORAGE_COLOR_SPAWNER,
    STORAGE_COLOR_FURNACE,
    STORAGE_COLOR_BARREL,
    STORAGE_COLOR_ENCHANT,
    STORAGE_COLOR_PISTON,
    STORAGE_COLOR_HOPPER,
    STORAGE_ALPHA,
    STORAGE_TRACERS,
    STORAGE_SHAPE,
];

pub fn setting_by_key(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.key == key)
}

/// The settings shown on a module's panel, the module's own switch first.
pub fn settings_of(module: Module) -> &'static [Setting] {
    match module {
        Module::Fly => &[FLY_SPEED],
        Module::Speed => &[SPEED],
        Module::KillAura => &[
            KA_RANGE,
            KA_PLAYERS,
            KA_HOSTILES,
            KA_PASSIVES,
            KA_ROTATE,
            KA_WALLS,
            KA_DELAY,
        ],
        Module::Criticals => &[CRIT_MODE],
        Module::AutoEat => &[EAT_THRESHOLD],
        Module::Timer => &[TIMER_MULTIPLIER],
        Module::Strafe => &[STRAFE_SPEED],
        Module::Spider => &[SPIDER_SPEED],
        Module::FlyingBoat => &[BOAT_SPEED],
        Module::AntiAfk => &[AFK_MODE],
        Module::Search => &[SEARCH_BLOCK],
        Module::BlockNotifier => &[SEARCH_BLOCK, ESP_RADIUS],
        Module::TargetEsp | Module::TargetHud => &[KA_RANGE],
        Module::BetterStorageEsp => &[ESP_RADIUS, STORAGE_ALPHA, STORAGE_TRACERS, STORAGE_SHAPE,
            STORAGE_CHEST,
            STORAGE_ENDER,
            STORAGE_SHULKER,
            STORAGE_SPAWNER,
            STORAGE_FURNACE,
            STORAGE_BARREL,
            STORAGE_ENCHANT,
            STORAGE_PISTON,
            STORAGE_HOPPER,
            STORAGE_COLOR_CHEST,
            STORAGE_COLOR_ENDER,
            STORAGE_COLOR_SHULKER,
            STORAGE_COLOR_SPAWNER,
            STORAGE_COLOR_FURNACE,
            STORAGE_COLOR_BARREL,
            STORAGE_COLOR_ENCHANT,
            STORAGE_COLOR_PISTON,
            STORAGE_COLOR_HOPPER,
        ],
        _ if module.key().ends_with("-esp") => &[ESP_RADIUS],
        _ => &[],
    }
}

/// A setting's value as it is stored.
pub fn show(get: &impl Fn(&str) -> Option<String>, setting: &Setting) -> String {
    match setting.kind {
        Kind::Toggle(default) => stored(flag(get, setting.key, default)).to_owned(),
        Kind::Number { .. } => format_number(number(get, setting.key, 0.0)),
        Kind::Choice { options, .. } => options[choice(get, setting.key)].to_owned(),
        Kind::Text => get(setting.key).unwrap_or_default(),
    }
}

/// The stored text of a setting's default.
pub fn default_of(setting: &Setting) -> String {
    match setting.kind {
        Kind::Toggle(on) => stored(on).to_owned(),
        Kind::Number { default, .. } => format_number(default),
        Kind::Choice { default, .. } => default.to_string(),
        Kind::Text => String::new(),
    }
}

/// `/meteor toggle <word>`, `on <word>` or `disable <word>` for a module or a switch setting:
/// whether `word` is one. A choice setting moves to its next option.
pub fn switch(game: &mut crate::game::Game<'_>, word: &str, want: Option<bool>) -> bool {
    let get = |key: &str| read(game, key);
    if let Some(module) = Module::parse(word) {
        let on = want.unwrap_or_else(|| !is_on(module, &get));
        write(game, module.key(), stored(on));
        game.native_chat(&format!("{}: {}", module.label(), if on { "ON" } else { "OFF" }));
        return true;
    }
    let Some(setting) = setting_by_key(word) else {
        return false;
    };
    match setting.kind {
        Kind::Toggle(default) => {
            let on = want.unwrap_or_else(|| !flag(&get, setting.key, default));
            write(game, setting.key, stored(on));
            game.native_chat(&format!("{}: {}", setting.label, if on { "ON" } else { "OFF" }));
            true
        }
        Kind::Choice { options, .. } => {
            let next = (choice(&get, setting.key) + 1) % options.len().max(1);
            write(game, setting.key, &next.to_string());
            game.native_chat(&format!("{}: {}", setting.label, options[next]));
            true
        }
        Kind::Text | Kind::Number { .. } => false,
    }
}

/// A number as it is kept: two decimals at most, without a trailing `.0`.
pub fn format_number(n: f32) -> String {
    let n = (n * 100.0).round() / 100.0;
    format!("{n}")
}

pub fn flag(get: &impl Fn(&str) -> Option<String>, key: &str, default: bool) -> bool {
    match get(key).as_deref().map(str::trim) {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

/// The selected option of a choice setting, by its setting key.
pub fn choice(get: &impl Fn(&str) -> Option<String>, key: &str) -> usize {
    let (len, default) = match setting_by_key(key).map(|s| s.kind) {
        Some(Kind::Choice { options, default }) => (options.len(), default),
        _ => (1, 0),
    };
    get(key)
        .and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(default, |v| v % len.max(1))
}

// The settings of a mod of the older format live in individual files. Reading one opens a file,
// so the HUD, the ClickGUI and the tick share what was read for 200 ms; a write updates it at once.
static CACHE: Mutex<Option<(Instant, std::collections::HashMap<String, Option<String>>)>> =
    Mutex::new(None);

/// The mod's setting `key`.
pub fn read(game: &crate::game::Game<'_>, key: &str) -> Option<String> {
    let mut slot = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let stale = slot
        .as_ref()
        .is_none_or(|c| c.0.elapsed() >= Duration::from_millis(200));
    if stale {
        *slot = Some((Instant::now(), std::collections::HashMap::new()));
    }
    let cache = &mut slot.as_mut().expect("the cache was just filled").1;
    cache
        .entry(key.to_owned())
        .or_insert_with(|| game.native_setting(ID, key))
        .clone()
}

/// Drops what was read, so the next read asks the game (a new game, and the tests).
pub fn forget() {
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Keeps the mod's setting `key`.
pub fn write(game: &crate::game::Game<'_>, key: &str, value: &str) {
    game.native_set_setting(ID, key, value);
    if let Some(cache) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        cache.1.insert(key.to_owned(), Some(value.to_owned()));
    }
}

/// The numeric settings: `/meteor fly-speed 5`, `/meteor speed 2`, `/meteor esp-radius 30`,
/// as (setting, lowest, highest).
pub fn number_key(word: &str) -> Option<(&'static str, f32, f32)> {
    let word = word.trim().to_ascii_lowercase();
    let word = match word.as_str() {
        "flyspeed" => "fly-speed",
        "radius" => "esp-radius",
        other => other,
    };
    SETTINGS.iter().find_map(|s| match s.kind {
        Kind::Number { min, max, .. } if s.key == word => Some((s.key, min, max)),
        _ => None,
    })
}

pub fn parse_number(word: &str, lo: f32, hi: f32) -> Option<f32> {
    let n: f32 = word.trim().parse().ok()?;
    n.is_finite().then(|| n.clamp(lo, hi))
}

/// The number setting `key`, by its own default when nothing is stored.
pub fn number(get: &impl Fn(&str) -> Option<String>, key: &str, default: f32) -> f32 {
    let (lo, hi, default) = match setting_by_key(key).map(|s| s.kind) {
        Some(Kind::Number { min, max, default, .. }) => (min, max, default),
        _ => (1.0, 20.0, default),
    };
    get(key).and_then(|v| parse_number(&v, lo, hi)).unwrap_or(default)
}

// ---- the body modules -------------------------------------------------------
// Their state lives in `crate::motion::meteor_lite_body` (body.rs), which the
// motion tick can reach; the game's tick copies the settings there.

/// Called every tick from the game.
pub fn sync(mod_on: bool, down: bool, up: bool, get: impl Fn(&str) -> Option<String>) {
    let on = |m: Module| mod_on && is_on(m, &get);
    crate::motion::meteor_lite_body::set(
        on(Module::Fly),
        on(Module::Speed),
        on(Module::NoFall),
        on(Module::Noclip),
        number(&get, "fly-speed", 3.0),
        number(&get, "speed", 1.6),
        down,
        on(Module::Glide),
    );
    crate::motion::meteor_lite_body::set_more(
        up,
        on(Module::Jetpack),
        on(Module::Hover),
        on(Module::LowGravity),
    );
    crate::motion::meteor_lite_body::set_extra(
        on(Module::Jesus),
        on(Module::HighJump),
        on(Module::AirJump),
        on(Module::FastClimb),
        on(Module::AntiVoid),
    );
    crate::motion::meteor_lite_body::set_advanced(
        on(Module::Spider),
        number(&get, "spider-speed", 0.2),
        on(Module::Strafe),
        number(&get, "strafe-speed", 0.28),
    );
}

/// Timer: the milliseconds a client tick lasts, shortened by the multiplier.
pub fn timer(game: &crate::game::Game<'_>, millis: &mut f32) {
    if !game.native_on(ID) || !is_on(Module::Timer, |key| read(game, key)) {
        return;
    }
    let multiplier = number(&|key| read(game, key), "timer-multiplier", 1.0);
    if multiplier.is_finite() && multiplier > 0.0 {
        *millis = (*millis / multiplier).max(1.0);
    }
}

/// Flying boat: the boat the player steers rises with jump, sinks with sneak and hovers
/// otherwise. The boat's own tick takes its gravity (0.04 a tick) off the vertical velocity
/// after this and leaves the vertical one alone otherwise (air friction scales the horizontal
/// speed only), so what is set here is the wanted movement plus that gravity.
pub fn boat_fly(game: &mut crate::game::Game<'_>) {
    use winit::keyboard::KeyCode as K;
    if !game.native_on(ID) || !is_on(Module::FlyingBoat, |key| read(game, key)) {
        return;
    }
    let Some(id) = game.riding else {
        return;
    };
    if !game.controls_boat(id) {
        return;
    }
    let up = game.keys.contains(&K::Space);
    let down = game.keys.contains(&K::ShiftLeft);
    let speed = f64::from(number(&|key| read(game, key), "boat-speed", 0.3));
    let Some(i) = game.boats.iter().position(|b| b.id == id) else {
        return;
    };
    game.boats.update(i, |b| {
        let want = if up {
            speed
        } else if down {
            -speed
        } else {
            0.0
        };
        b.velocity.y = want + 0.04;
        b.fall_distance = 0.0;
    });
}

// ---- readouts ------------------------------------------------------------------------

struct Track {
    last: Option<[f64; 3]>,
    speed: f64,
    walked: f64,
    since: Instant,
}

static TRACK: Mutex<Option<Track>> = Mutex::new(None);

/// Called once a tick with where the player is.
pub fn track_step(at: [f64; 3]) {
    let mut g = TRACK.lock().unwrap_or_else(|e| e.into_inner());
    let t = g.get_or_insert(Track {
        last: None,
        speed: 0.0,
        walked: 0.0,
        since: Instant::now(),
    });
    if let Some(l) = t.last {
        let d = ((at[0] - l[0]).powi(2) + (at[2] - l[2]).powi(2)).sqrt();
        if d < 20.0 {
            t.speed = d * 20.0;
            t.walked += d;
        } else {
            t.speed = 0.0;
        }
    }
    t.last = Some(at);
}

/// (blocks per second, blocks walked, seconds in this session)
pub fn track_read() -> (f64, f64, u64) {
    let g = TRACK.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0.0, 0.0, 0), |t| {
        (t.speed, t.walked, t.since.elapsed().as_secs())
    })
}

pub fn clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// The same place in the other dimension (the Nether is 8 times smaller).
pub fn other_dimension(dimension: &str, x: f64, z: f64) -> Option<(&'static str, f64, f64)> {
    match dimension {
        "minecraft:overworld" => Some(("Nether", (x / 8.0).floor(), (z / 8.0).floor())),
        "minecraft:the_nether" => Some(("Overworld", (x * 8.0).floor(), (z * 8.0).floor())),
        _ => None,
    }
}

pub fn chunk_of(x: f64, z: f64) -> ([i32; 2], [i32; 2]) {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    (
        [bx.div_euclid(16), bz.div_euclid(16)],
        [bx.rem_euclid(16), bz.rem_euclid(16)],
    )
}

/// The block name under the feet.
pub fn block_under(game: &crate::game::Game<'_>) -> Option<String> {
    let p = game.native_player()?;
    let state = game
        .world
        .block(p.x.floor() as i32, (p.y - 0.1).floor() as i32, p.z.floor() as i32);
    let name = game.res.facts().get(state).name.to_string();
    Some(name.strip_prefix("minecraft:").unwrap_or(&name).to_owned())
}

// ---- waypoints, facing, auto keys -----------------------------------------------

pub const WAYPOINT_KEY: &str = "waypoint-at";
pub const DEATH_KEY: &str = "death-at";

pub fn fmt_point(p: [f64; 3]) -> String {
    format!("{} {} {}", p[0], p[1], p[2])
}

pub fn parse_point(s: &str) -> Option<[f64; 3]> {
    let mut it = s
        .split_whitespace()
        .map(|w| w.parse::<f64>().ok().filter(|n| n.is_finite()));
    let p = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(p)
}

/// The points to draw: the waypoint (aqua) and the last death (red), centred on their block.
pub fn marks(get: &impl Fn(&str) -> Option<String>) -> Vec<([f64; 3], u32)> {
    let mut out = Vec::new();
    for (module, key, color) in [
        (Module::Waypoint, WAYPOINT_KEY, 0xFF33_FFFF_u32),
        (Module::DeathPoint, DEATH_KEY, 0xFFFF_3030),
    ] {
        if !is_on(module, get) {
            continue;
        }
        if let Some(p) = get(key).and_then(|v| parse_point(&v)) {
            out.push((
                [p[0].floor() + 0.5, p[1].floor() + 0.5, p[2].floor() + 0.5],
                color,
            ));
        }
    }
    out
}

/// Which way a yaw (degrees, 0 = south) faces.
pub fn facing(yaw: f64) -> &'static str {
    let y = yaw.rem_euclid(360.0);
    match (((y + 45.0) / 90.0).floor() as i32).rem_euclid(4) {
        0 => "South (+Z)",
        1 => "West (-X)",
        2 => "North (-Z)",
        _ => "East (+X)",
    }
}

/// The straight-line distance to a point.
pub fn distance(from: [f64; 3], to: [f64; 3]) -> f64 {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

static HELD: Mutex<Vec<winit::keyboard::KeyCode>> = Mutex::new(Vec::new());
static CLICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static AFK_TICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DEAD_SAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The foods Auto eat falls back on when the game's item tags have no `minecraft:foods`.
const FOODS: [&str; 40] = [
    "minecraft:apple",
    "minecraft:golden_apple",
    "minecraft:bread",
    "minecraft:carrot",
    "minecraft:potato",
    "minecraft:baked_potato",
    "minecraft:melon_slice",
    "minecraft:sweet_berries",
    "minecraft:glow_berries",
    "minecraft:cookie",
    "minecraft:pumpkin_pie",
    "minecraft:cooked_beef",
    "minecraft:cooked_porkchop",
    "minecraft:cooked_chicken",
    "minecraft:cooked_mutton",
    "minecraft:cooked_rabbit",
    "minecraft:cooked_cod",
    "minecraft:cooked_salmon",
    "minecraft:beef",
    "minecraft:porkchop",
    "minecraft:chicken",
    "minecraft:mutton",
    "minecraft:rabbit",
    "minecraft:cod",
    "minecraft:salmon",
    "minecraft:rotten_flesh",
    "minecraft:spider_eye",
    "minecraft:dried_kelp",
    "minecraft:beetroot",
    "minecraft:beetroot_soup",
    "minecraft:mushroom_stew",
    "minecraft:rabbit_stew",
    "minecraft:suspicious_stew",
    "minecraft:golden_carrot",
    "minecraft:enchanted_golden_apple",
    "minecraft:chorus_fruit",
    "minecraft:popped_chorus_fruit",
    "minecraft:poisonous_potato",
    "minecraft:tropical_fish",
    "minecraft:pufferfish",
];

fn is_food(game: &crate::game::Game<'_>, item: &str) -> bool {
    game.items()
        .item_tags
        .get("minecraft:foods")
        .is_some_and(|tag| tag.contains(item))
        || FOODS.contains(&item)
}

/// Auto walk, Auto sprint, Auto mine, Auto jump and Auto sneak hold their keys as the mod;
/// switching one off lets go. Auto attack swings, Auto eat eats, Anti AFK keeps you moving,
/// KillAura attacks what is in reach. Death point remembers where the last death happened.
/// Visible remote-player entity tracking. This is not a global server player list.
static DETECTED_PLAYERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static DETECTION_CHECKED: Mutex<Option<Instant>> = Mutex::new(None);

/// Returns newly visible IDs and updates the snapshot. Pure for tests.
pub fn newly_visible(previous: &mut Vec<u32>, visible: &[u32]) -> Vec<u32> {
    let mut now = visible.to_vec();
    now.sort_unstable();
    now.dedup();
    let new = now.iter().copied().filter(|id| !previous.contains(id)).collect();
    *previous = now;
    new
}

/// Loaded blocks reported to Block Notifier. Reset whenever the module is disabled.
struct NotifiedBlocks {
    last: Option<Instant>,
    key: String,
    points: std::collections::HashSet<[i32; 3]>,
}
static NOTIFIED_BLOCKS: Mutex<Option<NotifiedBlocks>> = Mutex::new(None);

pub fn block_name_matches(name: &str, query: &str) -> bool {
    !query.is_empty() && name.strip_prefix("minecraft:").unwrap_or(name).contains(query)
}

/// Bounded, throttled scan; this only knows chunks already loaded by the client.
pub fn block_notifier(game: &mut crate::game::Game<'_>) {
    let get = |key: &str| read(game, key);
    if !game.native_on(ID) || game.screen != crate::game::Screen::Playing
        || !is_on(Module::BlockNotifier, &get)
    {
        *NOTIFIED_BLOCKS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let Some(player) = game.native_player() else { return };
    let query = get(SEARCH_KEY).unwrap_or_default().trim().to_ascii_lowercase();
    if query.is_empty() {
        *NOTIFIED_BLOCKS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let radius = (number(&get, "esp-radius", 24.0) as i32).clamp(4, 16);
    let key = format!("{}|{}|{}", player.dimension, query, radius);
    let mut slot = NOTIFIED_BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    let snapshot = slot.get_or_insert_with(|| NotifiedBlocks { last: None, key: key.clone(), points: Default::default() });
    if snapshot.key != key {
        snapshot.key = key;
        snapshot.last = None;
        snapshot.points.clear();
    }
    if snapshot.last.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) { return; }
    snapshot.last = Some(Instant::now());
    let center = [player.x.floor() as i32, player.y.floor() as i32, player.z.floor() as i32];
    let facts = game.res.facts();
    let mut seen = std::collections::HashSet::new();
    let mut announce = Vec::new();
    for x in center[0]-radius..=center[0]+radius {
        for z in center[2]-radius..=center[2]+radius {
            for y in (center[1]-8).max(-64)..=center[1]+8 {
                let state = game.world.block(x, y, z);
                if facts.is_air(state) { continue; }
                let name = &facts.get(state).name;
                if !block_name_matches(name, &query) { continue; }
                let pos = [x,y,z];
                seen.insert(pos);
                if !snapshot.points.contains(&pos) && announce.len() < 4 {
                    announce.push((name.to_string(), pos));
                }
            }
        }
    }
    snapshot.points = seen;
    drop(slot);
    for (name, [x,y,z]) in announce {
        game.native_chat(&format!("[Block Notifier] {} at {x} {y} {z}", name.strip_prefix("minecraft:").unwrap_or(&name)));
    }
}

pub fn player_detection(game: &mut crate::game::Game<'_>) {
    let enabled = game.native_on(ID) && game.screen == crate::game::Screen::Playing
        && is_on(Module::PlayerDetection, |key| read(game, key));
    if !enabled || game.native_player().is_none() || game.remote.is_none() {
        DETECTED_PLAYERS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *DETECTION_CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    {
        let mut checked = DETECTION_CHECKED.lock().unwrap_or_else(|e| e.into_inner());
        if checked.is_some_and(|time| time.elapsed() < Duration::from_secs(1)) { return; }
        *checked = Some(Instant::now());
    }
    let mut players = game.remote_player_names();
    players.sort_by_key(|(id, _)| *id);
    let ids: Vec<u32> = players.iter().map(|(id, _)| *id).collect();
    let arrivals = newly_visible(&mut DETECTED_PLAYERS.lock().unwrap_or_else(|e| e.into_inner()), &ids);
    // Cap chat messages per scan on busy servers.
    for (id, name) in players.iter().filter(|(id, _)| arrivals.contains(id)).take(8) {
        let _ = id;
        game.native_chat(&format!("[Player Detection] {name} is nearby"));
    }
}

pub fn per_tick(game: &mut crate::game::Game<'_>) {
    use horizon_client::held::Source;
    use std::sync::atomic::Ordering::Relaxed;
    use winit::keyboard::KeyCode as K;
    let get = |k: &str| read(game, k);
    let on = game.native_on(ID) && game.screen == crate::game::Screen::Playing;
    let walk = on && is_on(Module::AutoWalk, &get);
    let sprint = on && is_on(Module::AutoSprint, &get);
    let mine = on && is_on(Module::AutoMine, &get);
    let walking = walk || game.keys.held_by(&K::KeyW, Source::Keyboard);
    let jump = on && is_on(Module::AutoJump, &get);
    let sneak = on && is_on(Module::AutoSneak, &get);
    let attack = on && is_on(Module::AutoAttack, &get);
    let killaura = on && is_on(Module::KillAura, &get);
    let tool = on && is_on(Module::AutoTool, &get) && (mine || game.mining.is_some());
    let eat = on && is_on(Module::AutoEat, &get);
    let threshold = number(&get, "eat-threshold", 14.0);
    let hungry = eat && game.player.as_ref().is_some_and(|p| (p.health.food.food as f32) < threshold);
    let afk = on && is_on(Module::AntiAfk, &get);
    let afk_mode = choice(&get, "afk-mode");
    let afk_tick = AFK_TICKS.fetch_add(1, Relaxed);
    let afk_swing = afk && afk_mode != 0 && afk_tick % 60 == 30;
    let afk_jump = afk && afk_mode != 1 && afk_tick % 60 == 0;
    let want = [
        (K::KeyW, walk),
        (K::ControlLeft, sprint && walking),
        (K::Space, (jump && walking) || afk_jump),
        (K::ShiftLeft, sneak),
    ];
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    for (key, down) in want {
        let has = held.contains(&key);
        if down && (!has || !game.keys.held_by(&key, Source::Mod)) {
            game.keys.press(key, Source::Mod);
            if !has {
                held.push(key);
            }
        } else if !down && has {
            game.keys.release(&key, Source::Mod);
            held.retain(|k| *k != key);
        }
    }
    drop(held);
    if tool {
        if let Some(hit) = game.pick() {
            best_tool(game, hit.pos);
        }
    }
    if mine {
        game.remote_continue_attack(true);
    }
    if attack {
        let n = CLICKS.fetch_add(1, Relaxed);
        if n % 5 == 0 {
            game.remote_start_attack();
        }
    }
    if afk_swing {
        game.remote_swing_packet();
    }
    if hungry && game.using.is_none() {
        let food = (0..9).find(|&i| game.stack_in(i).is_some_and(|s| is_food(game, &s.item)));
        if let Some(slot) = food {
            if slot != game.selected {
                let _ = game.select_hotbar_slot(slot as u8);
            }
            game.remote_use(::mod_api::InteractionAttempt::Held);
        }
    }
    if killaura {
        killaura_tick(game);
    }
    if let Some(p) = game.native_player() {
        track_step([p.x, p.y, p.z]);
    }
    // Death point.
    if game.native_on(ID) && game.screen == crate::game::Screen::Dead {
        if !DEAD_SAVED.swap(true, Relaxed) {
            if let Some(p) = game.native_player() {
                save_point(game, DEATH_KEY, [p.x, p.y, p.z]);
            }
        }
    } else {
        DEAD_SAVED.store(false, Relaxed);
    }
    // The ClickGUI asks for these from its clicks, which only read the game.
    crate::game::meteor_lite_gui::tick(game);
}

// ---- KillAura ----------------------------------------------------------------------

static AURA_TICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static AURA_HIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static AURA_HOP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The nearest living thing the settings want, as (its id, where to aim, how far its box is
/// from the eyes). Players, hostile mobs and passive mobs are told apart by what the client
/// knows of the entity.
fn aura_target(
    game: &crate::game::Game<'_>,
    eye: [f64; 3],
    range: f64,
    players: bool,
    hostiles: bool,
    passives: bool,
) -> Option<(u32, [f64; 3], f64)> {
    let me = game.player_model.as_ref().map(|m| m.id);
    let mut best: Option<(u32, [f64; 3], f64)> = None;
    for mob in game.mobs.iter() {
        if mob.removed || mob.health <= 0.0 || mob.death_time > 0 {
            continue;
        }
        if Some(mob.id) == me || Some(mob.id) == game.riding {
            continue;
        }
        let kind = mob.kind.id.strip_prefix("minecraft:").unwrap_or(&mob.kind.id);
        let is_player = kind == "player" || game.remote_player_uuid(mob.id).is_some();
        let wanted = if is_player {
            players
        } else if mob.kind.category == "monster" {
            hostiles
        } else {
            passives
        };
        if !wanted {
            continue;
        }
        let bounds = mob.bounds();
        let (lo, hi) = (bounds.min_position(), bounds.max_position());
        let nearest = [
            eye[0].clamp(lo.x, hi.x),
            eye[1].clamp(lo.y, hi.y),
            eye[2].clamp(lo.z, hi.z),
        ];
        let d = distance(eye, nearest);
        if d > range || best.is_some_and(|b| d >= b.2) {
            continue;
        }
        best = Some((mob.id, [(lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, (lo.z + hi.z) / 2.0], d));
    }
    best
}

/// A simple visible HUD target: closest loaded living entity, not a server-wide target.
pub fn nearest_target(game: &crate::game::Game<'_>) -> Option<(u32, f64)> {
    let eye = game.eye_position()?;
    let range = f64::from(number(&|key| read(game, key), "ka-range", 4.5));
    aura_target(game, eye, range, true, true, true).map(|(id, _, distance)| (id, distance))
}

pub fn target_hud_line(game: &crate::game::Game<'_>) -> Option<String> {
    let (id, distance) = nearest_target(game)?;
    let mob = game.mobs.iter().find(|mob| mob.id == id)?;
    let name = game.remote_player_name(id).unwrap_or_else(|| mob.kind.id.strip_prefix("minecraft:").unwrap_or(&mob.kind.id));
    Some(format!("Target: {name} | HP {:.1} | {:.1}m", mob.health.max(0.0), distance))
}

/// KillAura: face the nearest target in reach and attack it when the weapon is ready. The hit
/// goes to the target itself, so a block in the way never turns it into digging; Criticals hops
/// first and strikes on the way down.
fn killaura_tick(game: &mut crate::game::Game<'_>) {
    use std::sync::atomic::Ordering::Relaxed;
    let get = |k: &str| read(game, k);
    let range = f64::from(number(&get, "ka-range", 4.5));
    let players = flag(&get, "ka-players", true);
    let hostiles = flag(&get, "ka-hostiles", true);
    let passives = flag(&get, "ka-passives", false);
    let rotate = choice(&get, "ka-rotate");
    let walls = flag(&get, "ka-walls", false);
    let delay = number(&get, "ka-delay", 0.0) as u32;
    let criticals = is_on(Module::Criticals, &get);
    let crit_mode = choice(&get, "crit-mode");
    let Some(eye) = game.eye_position() else {
        return;
    };
    let Some((id, aim, d)) = aura_target(game, eye, range, players, hostiles, passives) else {
        AURA_HOP.store(0, Relaxed);
        return;
    };
    let tick = AURA_TICKS.fetch_add(1, Relaxed);
    let ready = if delay == 0 {
        game.attack_strength_scale() >= 1.0
    } else {
        tick.wrapping_sub(AURA_HIT.load(Relaxed)) >= delay
    };
    if rotate == 0 || (rotate == 1 && ready) {
        // Aim: yaw 0 faces south (+Z), pitch positive looks down.
        let (dx, dy, dz) = (aim[0] - eye[0], aim[1] - eye[1], aim[2] - eye[2]);
        let horizontal = (dx * dx + dz * dz).sqrt();
        game.yaw = (-dx).atan2(dz).to_degrees() as f32;
        game.pitch = (-dy).atan2(horizontal).to_degrees().clamp(-90.0, 90.0) as f32;
    }
    if !walls && !game.before_block(d) {
        return;
    }
    if !ready {
        return;
    }
    if criticals {
        let waited = AURA_HOP.load(Relaxed);
        let falling = game
            .player
            .as_ref()
            .is_some_and(|p| !p.ground.on_ground && p.velocity.y < 0.0 && (p.fall_distance > 0.0 || waited > 0));
        if !falling {
            if waited >= 10 {
                AURA_HOP.store(0, Relaxed);
            } else {
                if waited == 0 {
                    if let Some(p) = game.player.as_mut() {
                        if p.ground.on_ground {
                            p.velocity.y = if crit_mode == 0 { 0.1 } else { 0.42 };
                        }
                    }
                }
                AURA_HOP.store(waited + 1, Relaxed);
                return;
            }
        }
    }
    AURA_HOP.store(0, Relaxed);
    if game.remote_attack_entity(id as i32, d) {
        AURA_HIT.store(tick, Relaxed);
        game.remote_swing_packet();
    }
}

/// The name of the block under the crosshair.
pub fn looking_at(game: &crate::game::Game<'_>) -> Option<String> {
    let hit = game.pick()?;
    let [x, y, z] = hit.pos;
    let state = game.world.block(x, y, z);
    let name = game.res.facts().get(state).name.to_string();
    Some(name.strip_prefix("minecraft:").unwrap_or(&name).to_owned())
}

// ---- ESP and tracers ---------------------------------------------------------

const MAX_BLOCKS: usize = 400;
const REFRESH: Duration = Duration::from_millis(600);

struct Seen {
    at: Instant,
    center: [i32; 3],
    sig: String,
    found: Vec<([i32; 3], u32, bool)>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// Per-block choices for Better Storage ESP. Colors are RGB hex, alpha is shared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageConfig {
    pub enabled: [bool; 9],
    pub colors: [u32; 9],
    pub alpha: u8,
}
impl Default for StorageConfig {
    fn default() -> Self {
        Self { enabled: [true; 9], colors: [0xFFAA33, 0xAA55FF, 0xFF66DD, 0xFF3030, 0xAAAAAA, 0xA07040, 0x33CCEE, 0x55FF55, 0xFFFFFF], alpha: 255 }
    }
}
impl StorageConfig {
    pub fn read(get: &impl Fn(&str) -> Option<String>) -> Self {
        let mut cfg = Self::default();
        let keys = ["chests", "ender", "shulker", "spawner", "furnace", "barrel", "enchant", "piston", "hopper"];
        for (i, key) in keys.iter().enumerate() {
            cfg.enabled[i] = flag(get, &format!("storage-{key}"), true);
            if let Some(value) = get(&format!("storage-color-{key}")) {
                let hex = value.trim().trim_start_matches('#').trim_start_matches("0x");
                if hex.len() == 6 {
                    if let Ok(rgb) = u32::from_str_radix(hex, 16) { cfg.colors[i] = rgb; }
                }
            }
        }
        cfg.alpha = number(get, "storage-alpha", 255.0) as u8;
        cfg
    }
    pub fn color(&self, name: &str) -> Option<u32> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        // Selected from ten equivalent classifiers by a synthetic host benchmark.
        // Device performance can differ; keep classification independent of colors.
        let index = if name.ends_with("shulker_box") { 2 }
            else if name == "hopper" { 8 }
            else if name == "barrel" { 5 }
            else if name == "ender_chest" { 1 }
            else if name == "enchanting_table" { 6 }
            else if matches!(name, "chest" | "trapped_chest") { 0 }
            else if matches!(name, "spawner" | "trial_spawner") { 3 }
            else if matches!(name, "piston" | "sticky_piston") { 7 }
            else if matches!(name, "furnace" | "blast_furnace" | "smoker") { 4 }
            else { return None };
        self.enabled[index].then_some((u32::from(self.alpha) << 24) | self.colors[index])
    }
}

/// What the ESP modules look for.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Wanted {
    pub ores: bool,
    pub chests: bool,
    pub spawners: bool,
    pub lava: bool,
    pub groups: Vec<Module>,
    pub search: Option<String>,
    pub storage: StorageConfig,
}

impl Wanted {
    pub fn any(&self) -> bool {
        self.ores
            || self.chests
            || self.spawners
            || self.lava
            || !self.groups.is_empty()
            || self.search.is_some()
    }
    fn key(&self, radius: i32) -> String {
        format!(
            "{}{}{}{}|{}|{}|{}",
            u8::from(self.ores),
            u8::from(self.chests),
            u8::from(self.spawners),
            u8::from(self.lava),
            self.search.as_deref().unwrap_or(""),
            radius,
            self.groups.iter().map(|m| m.key()).collect::<Vec<_>>().join(",")
        ) + &format!("|{:?}", self.storage)
    }
    /// The outline colour of a block, if one of the modules wants it.
    pub fn color(&self, name: &str) -> Option<u32> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if self.ores {
            if let Some(c) = ore_color(name) {
                return Some(c);
            }
        }
        if self.chests {
            if name == "ender_chest" {
                return Some(0xFFAA_55FF);
            }
            if name == "chest" || name == "trapped_chest" || name == "barrel" {
                return Some(0xFFFF_AA33);
            }
            if name.ends_with("shulker_box") {
                return Some(0xFFFF_66DD);
            }
        }
        if self.spawners {
            match name {
                "spawner" | "trial_spawner" => return Some(0xFFFF_3030),
                "vault" => return Some(0xFFFF_DD33),
                "end_portal_frame" | "end_portal" => return Some(0xFF33_FF88),
                _ => {}
            }
        }
        for module in &self.groups {
            if *module == Module::BetterStorageEsp {
                if let Some(c) = self.storage.color(name) { return Some(c); }
                continue;
            }
            if let Some(c) = group_color(*module, name) {
                return Some(c);
            }
        }
        if self.lava && name == "lava" {
            return Some(0xFFFF_5500);
        }
        if let Some(word) = &self.search {
            if !word.is_empty() && name.contains(word.as_str()) {
                return Some(0xFFFF_FF66);
            }
        }
        None
    }
}

pub fn wanted(get: impl Fn(&str) -> Option<String>) -> Wanted {
    Wanted {
        storage: StorageConfig::read(&get),
        ores: is_on(Module::OreEsp, &get),
        chests: is_on(Module::ChestEsp, &get),
        spawners: is_on(Module::SpawnerEsp, &get),
        lava: is_on(Module::LavaEsp, &get),
        groups: GROUPS.into_iter().filter(|m| is_on(*m, &get)).collect(),
        search: is_on(Module::Search, &get)
            .then(|| get(SEARCH_KEY).map(|w| w.trim().to_ascii_lowercase()))
            .flatten()
            .filter(|w| !w.is_empty()),
    }
}

pub const GROUPS: [Module; 19] = [
    Module::PortalEsp,
    Module::TechEsp,
    Module::TrapEsp,
    Module::SculkEsp,
    Module::SpecialEsp,
    Module::GeodeEsp,
    Module::BedEsp,
    Module::DebrisEsp,
    Module::WebEsp,
    Module::RailEsp,
    Module::ObsidianEsp,
    Module::DungeonEsp,
    Module::FortressEsp,
    Module::TreasureEsp,
    Module::BetterStorageEsp,
    Module::BeehiveEsp,
    Module::DripstoneEsp,
    Module::KelpEsp,
    Module::CobblestoneEsp,
];

/// The outline colour a block of the named ESP group gets (`name` has no namespace).
pub fn group_color(module: Module, name: &str) -> Option<u32> {
    if module == Module::BetterStorageEsp {
        return Some(match name {
            "chest" | "trapped_chest" => 0xFFFF_AA33,
            "ender_chest" => 0xFFAA_55FF,
            n if n.ends_with("shulker_box") => 0xFFFF_66DD,
            "spawner" | "trial_spawner" => 0xFFFF_3030,
            "furnace" | "blast_furnace" | "smoker" => 0xFFAA_AAAA,
            "barrel" => 0xFFA0_7040,
            "enchanting_table" => 0xFF33_CCEE,
            "piston" | "sticky_piston" => 0xFF55_FF55,
            "hopper" => 0xFFFF_FFFF,
            _ => return None,
        });
    }
    let hit = match module {
        Module::BeehiveEsp => matches!(name, "bee_nest" | "beehive"),
        Module::DripstoneEsp => matches!(name, "dripstone_block" | "pointed_dripstone"),
        Module::KelpEsp => matches!(name, "kelp" | "kelp_plant"),
        Module::CobblestoneEsp => matches!(name, "cobblestone" | "mossy_cobblestone"),
        Module::PortalEsp => {
            matches!(
                name,
                "nether_portal" | "end_portal_frame" | "end_portal" | "end_gateway"
            )
        }
        Module::TechEsp => matches!(
            name,
            "hopper"
                | "dispenser"
                | "dropper"
                | "observer"
                | "piston"
                | "sticky_piston"
                | "comparator"
                | "repeater"
                | "redstone_lamp"
                | "daylight_detector"
        ),
        Module::TrapEsp => {
            matches!(name, "tnt" | "tripwire" | "tripwire_hook") || name.ends_with("_pressure_plate")
        }
        Module::SculkEsp => name.starts_with("sculk_") || name.starts_with("calibrated_sculk"),
        Module::SpecialEsp => matches!(
            name,
            "beacon"
                | "conduit"
                | "dragon_egg"
                | "enchanting_table"
                | "brewing_stand"
                | "anvil"
                | "chipped_anvil"
                | "damaged_anvil"
                | "lectern"
                | "jukebox"
                | "bell"
        ),
        Module::GeodeEsp => {
            name == "budding_amethyst" || name == "amethyst_cluster" || name.ends_with("_amethyst_bud")
        }
        Module::BedEsp => name.ends_with("_bed"),
        Module::DebrisEsp => name == "ancient_debris",
        Module::WebEsp => name == "cobweb",
        Module::RailEsp => matches!(name, "rail" | "powered_rail" | "detector_rail" | "activator_rail"),
        Module::ObsidianEsp => name == "obsidian" || name == "crying_obsidian",
        Module::DungeonEsp => name == "mossy_cobblestone",
        Module::FortressEsp => matches!(name, "nether_bricks" | "nether_brick_fence"),
        Module::TreasureEsp => {
            matches!(name, "gold_block" | "raw_gold_block" | "gilded_blackstone")
        }
        _ => false,
    };
    hit.then(|| match module {
        Module::BeehiveEsp => 0xFFFF_CC33,
        Module::DripstoneEsp => 0xFFDD_AA88,
        Module::KelpEsp => 0xFF44_CC66,
        Module::CobblestoneEsp => 0xFFAA_AAAA,
        Module::PortalEsp => 0xFFAA_55FF,
        Module::TechEsp => 0xFFFF_7777,
        Module::TrapEsp => 0xFFFF_9900,
        Module::SculkEsp => 0xFF22_CCCC,
        Module::SpecialEsp => 0xFFFF_FF99,
        Module::GeodeEsp => 0xFFCC_66FF,
        Module::BedEsp => 0xFFFF_6699,
        Module::DebrisEsp => 0xFF8B_5A2B,
        Module::WebEsp => 0xFFFF_FFFF,
        Module::RailEsp => 0xFFAA_AAAA,
        Module::ObsidianEsp => 0xFF77_33CC,
        Module::DungeonEsp => 0xFF66_CC66,
        Module::FortressEsp => 0xFFCC_3333,
        _ => 0xFFFF_DD33,
    })
}

/// The outline colour of an ore block, by name.
pub fn ore_color(name: &str) -> Option<u32> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let c = if name == "ancient_debris" {
        0xFF8B_5A2B
    } else if name.ends_with("_ore") {
        match name
            .trim_start_matches("deepslate_")
            .trim_start_matches("nether_")
        {
            "diamond_ore" => 0xFF33_FFFF,
            "emerald_ore" => 0xFF33_FF55,
            "gold_ore" => 0xFFFF_DD33,
            "iron_ore" => 0xFFE0_B090,
            "coal_ore" => 0xFF80_8080,
            "redstone_ore" => 0xFFFF_3030,
            "lapis_ore" => 0xFF3355_FF,
            "copper_ore" => 0xFFFF_8844,
            "quartz_ore" => 0xFFFF_FFFF,
            _ => 0xFFFF_66FF,
        }
    } else {
        return None;
    };
    Some(c)
}

/// The twelve edges of the box from `lo` to `hi`.
pub fn box_edges(lo: [f64; 3], hi: [f64; 3]) -> [([f64; 3], [f64; 3]); 12] {
    let p = |x: usize, y: usize, z: usize| [[lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]];
    [
        (p(0, 0, 0), p(1, 0, 0)),
        (p(0, 1, 0), p(1, 1, 0)),
        (p(0, 0, 1), p(1, 0, 1)),
        (p(1, 0, 1), p(0, 1, 1)),
        (p(0, 1, 1), p(0, 0, 1)),
        (p(0, 0, 0), p(0, 1, 0)),
        (p(1, 0, 0), p(1, 1, 0)),
        (p(1, 0, 1), p(1, 1, 1)),
        (p(0, 1, 1), p(0, 1, 0)),
        (p(0, 0, 0), p(0, 0, 1)),
        (p(1, 0, 0), p(1, 0, 1)),
        (p(1, 1, 0), p(1, 1, 1)),
    ]
}

/// Entity filters are independent: enabling one does not draw every mob.
pub fn entity_esp_matches(kind: &str, all: bool, pillagers: bool, skeleton_horses: bool) -> bool {
    all || (pillagers && kind == "pillager") || (skeleton_horses && kind == "skeleton_horse")
}

/// Equipment may be absent until the server sends an equipment update.
pub fn drowned_with_trident(kind: &str, main: Option<&str>, off: Option<&str>) -> bool {
    let trident = |id: Option<&str>| id.is_some_and(|id| id == "minecraft:trident" || id == "trident");
    kind == "drowned" && (trident(main) || trident(off))
}

pub fn esp(game: &crate::game::Game<'_>, draw: &mut horizon_client::world_geometry::WorldGeometry) {
    use mod_api::{WorldDepth, WorldLine, WorldQuad};
    if !game.native_on(ID) {
        return;
    }
    let get = |k: &str| read(game, k);
    let want = wanted(&get);
    let points = marks(&|key| match key {
        WAYPOINT_KEY | DEATH_KEY => point(game, key),
        _ => get(key),
    });
    if is_on(Module::PlayerLines, &get) {
        let cam = draw.camera();
        let used = draw.usage();
        let limit = used.line_capacity.saturating_sub(used.lines).min(32) as usize;
        let lines: Vec<_> = game
            .remote_player_names()
            .into_iter()
            .filter_map(|(id, _)| {
                let [x, y, z] = game.entity_position(game.entity(id)?)?;
                Some(WorldLine::new(
                    [cam[0], cam[1] - 0.25, cam[2]],
                    [x, y + 1.0, z],
                    0xFF67_E8F9,
                    1.5,
                    WorldDepth::ThroughWalls,
                ))
            })
            .take(limit)
            .collect();
        let _ = draw.lines(&lines);
    }
    if is_on(Module::TargetEsp, &get) {
        if let Some((id, _)) = nearest_target(game) {
            if let Some(mob) = game.mobs.iter().find(|mob| mob.id == id) {
                let used = draw.usage();
                if used.line_capacity.saturating_sub(used.lines) >= 12 {
                    let bounds = mob.bounds();
                    let (lo, hi) = (bounds.min_position(), bounds.max_position());
                    let edges: Vec<_> = box_edges([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]).into_iter()
                        .map(|(a,b)| WorldLine::new(a, b, 0xFFFF_55DD, 2.0, WorldDepth::ThroughWalls)).collect();
                    let _ = draw.lines(&edges);
                }
            }
        }
    }
    let mob_esp = is_on(Module::MobEsp, &get);
    let pillager_esp = is_on(Module::PillagerEsp, &get);
    let skeleton_horse_esp = is_on(Module::SkeletonHorseEsp, &get);
    let drowned_esp = is_on(Module::DrownedTridentEsp, &get);
    if mob_esp || pillager_esp || skeleton_horse_esp || drowned_esp {
        let cam = draw.camera();
        let used = draw.usage();
        let room = used.line_capacity.saturating_sub(used.lines) as usize;
        let radius = f64::from(number(&get, "esp-radius", 24.0));
        let mut lines: Vec<WorldLine> = Vec::new();
        for mob in game.mobs.iter() {
            if lines.len() + 12 > room {
                break;
            }
            if mob.removed || mob.invisible || mob.death_time > 0 {
                continue;
            }
            let kind = mob.kind.id.strip_prefix("minecraft:").unwrap_or(&mob.kind.id);
            let trident_drowned = drowned_esp && drowned_with_trident(kind, mob.extra.main_hand_id(), mob.extra.off_hand_id());
            if !entity_esp_matches(kind, mob_esp, pillager_esp, skeleton_horse_esp) && !trident_drowned {
                continue;
            }
            let bounds = mob.bounds();
            let (lo, hi) = (bounds.min_position(), bounds.max_position());
            let near = [
                cam[0].clamp(lo.x, hi.x),
                cam[1].clamp(lo.y, hi.y),
                cam[2].clamp(lo.z, hi.z),
            ];
            if distance(cam, near) > radius {
                continue;
            }
            let color = if kind == "player" || game.remote_player_uuid(mob.id).is_some() {
                0xFF67_E8F9
            } else if mob.kind.category == "monster" {
                0xFFFF_3030
            } else {
                0xFF55_FF55
            };
            for (from, to) in box_edges([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]) {
                lines.push(WorldLine::new(from, to, color, 1.5, WorldDepth::ThroughWalls));
            }
        }
        let _ = draw.lines(&lines);
    }
    structure_esp(game, draw);
    if !want.any() && points.is_empty() {
        return;
    }
    let radius = number(&get, "esp-radius", 24.0) as i32;
    let sig = want.key(radius);
    let tracers = is_on(Module::Tracers, &get);
    let storage_tracers = is_on(Module::BetterStorageEsp, &get) && flag(&get, "storage-tracers", false);
    let storage_shape = choice(&get, "storage-shape");
    let camera = draw.camera();
    let scan = want.any();
    let at = [
        camera[0].floor() as i32,
        camera[1].floor() as i32,
        camera[2].floor() as i32,
    ];
    let mut slot = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let stale = scan
        && match slot.as_ref() {
            None => true,
            Some(s) => {
                s.sig != sig
                    || s.at.elapsed() > REFRESH
                    || (s.center[0] - at[0]).abs() > 3
                    || (s.center[1] - at[1]).abs() > 3
                    || (s.center[2] - at[2]).abs() > 3
            }
        };
    if stale {
        let facts = game.res.facts();
        let up = radius.min(24);
        let mut found = Vec::new();
        for x in at[0] - radius..=at[0] + radius {
            for z in at[2] - radius..=at[2] + radius {
                for y in (at[1] - up).max(-64)..=at[1] + up {
                    let state = game.world.block(x, y, z);
                    if facts.is_air(state) {
                        continue;
                    }
                    let name = &facts.get(state).name;
                    if let Some(c) = want.color(name) {
                        let storage = want.groups.contains(&Module::BetterStorageEsp) && want.storage.color(name).is_some();
                        found.push(([x, y, z], c, storage));
                    }
                }
            }
        }
        found.sort_by_key(|(p, _, _)| {
            let d = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        });
        found.truncate(MAX_BLOCKS);
        *slot = Some(Seen {
            at: Instant::now(),
            center: at,
            sig,
            found,
        });
    }
    let empty = Vec::new();
    let found = if scan {
        slot.as_ref().map_or(&empty, |s| &s.found)
    } else {
        &empty
    };
    let usage = draw.usage();
    let room = usage.line_capacity.saturating_sub(usage.lines) as usize;
    let mut lines: Vec<WorldLine> = Vec::new();
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let quad_room = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    let mut faces: Vec<WorldQuad> = Vec::new();
    for (n, (p, color, storage)) in found.iter().enumerate() {
        let draw_lines = !*storage || storage_shape != 2;
        let draw_tracer = (tracers || (*storage && storage_tracers)) && n < 40;
        let needed_lines = if draw_lines { 12 } else { 0 } + usize::from(draw_tracer);
        if lines.len() + needed_lines > room {
            continue;
        }
        let (x0, y0, z0) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let (x1, y1, z1) = (x0 + 1.0, y0 + 1.0, z0 + 1.0);
        let c = [
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y0, z1],
            [x0, y0, z1],
            [x0, y1, z0],
            [x1, y1, z0],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        if draw_lines {
            for (a, b) in EDGES {
                lines.push(WorldLine::new(c[a], c[b], *color, 2.0, WorldDepth::ThroughWalls));
            }
        }
        if *storage && storage_shape != 1 && faces.len() + 6 <= quad_room {
            for [a, b, d, e] in [[0,1,2,3],[4,7,6,5],[0,4,5,1],[3,2,6,7],[0,3,7,4],[1,5,6,2]] {
                faces.push(WorldQuad::new([c[a], c[b], c[d], c[e]], *color, WorldDepth::ThroughWalls));
            }
        }
        // A tracer to the nearest forty.
        if draw_tracer {
            let from = [camera[0], camera[1] - 0.25, camera[2]];
            let to = [x0 + 0.5, y0 + 0.5, z0 + 0.5];
            lines.push(WorldLine::new(from, to, *color, 1.5, WorldDepth::ThroughWalls));
        }
    }
    // Waypoints and the death point: a line to it and a pillar above it.
    for (at, color) in &points {
        if lines.len() + 3 > room {
            break;
        }
        let from = [camera[0], camera[1] - 0.25, camera[2]];
        lines.push(WorldLine::new(from, *at, *color, 1.5, WorldDepth::ThroughWalls));
        lines.push(WorldLine::new(
            *at,
            [at[0], at[1] + 40.0, at[2]],
            *color,
            3.0,
            WorldDepth::ThroughWalls,
        ));
        lines.push(WorldLine::new(
            [at[0], at[1] - 40.0, at[2]],
            *at,
            *color,
            3.0,
            WorldDepth::ThroughWalls,
        ));
    }
    let _ = draw.quads(&faces);
    let _ = draw.lines(&lines);
}

#[derive(Clone, Copy)]
struct StructureBox {
    lo: [f64; 3],
    hi: [f64; 3],
    color: u32,
}

struct StructureSeen {
    at: Instant,
    center: [i32; 3],
    radius: i32,
    flags: [bool; 3],
    boxes: Vec<StructureBox>,
}

static STRUCTURE_SEEN: Mutex<Option<StructureSeen>> = Mutex::new(None);

/// Structure ESPs classify nearby geometry and cache the scan between render frames.
pub fn structure_esp(game: &crate::game::Game<'_>, draw: &mut horizon_client::world_geometry::WorldGeometry) {
    use mod_api::{WorldDepth, WorldLine};
    let get = |k: &str| read(game, k);
    let flags = [
        is_on(Module::CityEsp, &get),
        is_on(Module::HoleEsp, &get),
        is_on(Module::TunnelEsp, &get),
    ];
    if !game.native_on(ID) || !flags.iter().any(|on| *on) {
        return;
    }
    let cam = draw.camera();
    let center = [cam[0].floor() as i32, cam[1].floor() as i32, cam[2].floor() as i32];
    let radius = (number(&get, "esp-radius", 24.0) as i32).clamp(4, 16);
    const MAX_BOXES: usize = 40;
    let mut cached = STRUCTURE_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let stale = cached.as_ref().is_none_or(|seen| {
        seen.flags != flags
            || seen.radius != radius
            || seen.at.elapsed() > REFRESH
            || (0..3).any(|i| (seen.center[i] - center[i]).abs() > 2)
    });
    if stale {
        let facts = game.res.facts();
        let solid = |x: i32, y: i32, z: i32| !facts.is_air(game.world.block(x, y, z));
        let mut boxes = Vec::with_capacity(MAX_BOXES);
        if flags[0] {
            // City ESP: obsidian around remote players is commonly used for PvP citying.
            'players: for (id, _) in game.remote_player_names() {
                let Some(entity) = game.entity(id) else { continue };
                let Some([px, py, pz]) = game.entity_position(entity) else { continue };
                let (cx, cy, cz) = (px.floor() as i32, py.floor() as i32, pz.floor() as i32);
                for x in cx - 4..=cx + 4 {
                    for z in cz - 4..=cz + 4 {
                        for y in cy - 1..=cy + 2 {
                            let state = game.world.block(x, y, z);
                            let name = &facts.get(state).name;
                            if !facts.is_air(state) && name.ends_with("obsidian") {
                                boxes.push(StructureBox {
                                    lo: [x as f64, y as f64, z as f64],
                                    hi: [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
                                    color: 0xFFFF_55CC,
                                });
                                if boxes.len() >= MAX_BOXES { break 'players; }
                            }
                        }
                    }
                }
            }
        }
        if flags[1] || flags[2] {
            'scan: for x in center[0] - radius..=center[0] + radius {
                for z in center[2] - radius..=center[2] + radius {
                    for y in (center[1] - 8).max(-63)..=center[1] + 8 {
                        if boxes.len() >= MAX_BOXES { break 'scan; }
                        if !facts.is_air(game.world.block(x, y, z))
                            || !facts.is_air(game.world.block(x, y + 1, z))
                            || !solid(x, y - 1, z)
                        { continue; }
                        let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                        let enclosed = sides.iter().all(|(dx, dz)| {
                            solid(x + dx, y, z + dz) && solid(x + dx, y + 1, z + dz)
                        });
                        let roofed = solid(x, y + 2, z);
                        if flags[1] && enclosed {
                            let safe = sides.iter().all(|(dx, dz)| {
                                let name = &facts.get(game.world.block(x + dx, y, z + dz)).name;
                                name.ends_with("obsidian") || name.ends_with("bedrock")
                            });
                            boxes.push(StructureBox {
                                lo: [x as f64, y as f64, z as f64],
                                hi: [x as f64 + 1.0, y as f64 + 2.0, z as f64 + 1.0],
                                color: if safe { 0xFF33_DDFF } else { 0xFFFF_AA33 },
                            });
                        } else if flags[2] && roofed && sides.iter().any(|(dx, dz)| solid(x + dx, y, z + dz)) {
                            boxes.push(StructureBox {
                                lo: [x as f64, y as f64, z as f64],
                                hi: [x as f64 + 1.0, y as f64 + 2.0, z as f64 + 1.0],
                                color: 0xFF66_FF66,
                            });
                        }
                    }
                }
            }
        }
        *cached = Some(StructureSeen { at: Instant::now(), center, radius, flags, boxes });
    }
    let boxes = cached.as_ref().map(|seen| seen.boxes.clone()).unwrap_or_default();
    drop(cached);
    let usage = draw.usage();
    let capacity = usage.line_capacity.saturating_sub(usage.lines) as usize;
    let mut lines = Vec::with_capacity(boxes.len().min(capacity / 12) * 12);
    for b in boxes {
        if lines.len() + 12 > capacity { break; }
        for (a, c) in box_edges(b.lo, b.hi) {
            lines.push(WorldLine::new(a, c, b.color, 1.7, WorldDepth::ThroughWalls));
        }
    }
    let _ = draw.lines(&lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_esp_modules_are_registered_in_render() {
        for (key, module) in [
            ("city-esp", Module::CityEsp),
            ("hole-esp", Module::HoleEsp),
            ("tunnel-esp", Module::TunnelEsp),
        ] {
            assert_eq!(Module::parse(key), Some(module));
            assert_eq!(module.category(), 3);
            assert!(!module.info().is_empty());
        }
    }

    #[test]
    fn a_stored_value_overrides_the_default() {
        let none = |_: &str| None;
        assert!(is_on(Module::Fps, none));
        assert!(!is_on(Module::Fly, none));
        assert!(!is_on(Module::Fps, |_| Some("false".into())));
        assert!(is_on(Module::Fly, |_| Some("true".into())));
    }

    #[test]
    fn names_parse_with_dashes_or_underscores() {
        assert_eq!(Module::parse("Auto_Respawn"), Some(Module::AutoRespawn));
        assert_eq!(Module::parse("speed"), Some(Module::Speed));
        assert_eq!(Module::parse("nope"), None);
    }

    #[test]
    fn numbers_are_clamped() {
        assert_eq!(parse_number("50", 1.0, 20.0), Some(20.0));
        assert_eq!(parse_number("0.2", 1.0, 20.0), Some(1.0));
        assert_eq!(parse_number("x", 1.0, 20.0), None);
        assert_eq!(number_key("speed"), Some(("speed", 1.0, 20.0)));
        assert_eq!(number_key("esp-radius"), Some(("esp-radius", 4.0, 40.0)));
    }

    #[test]
    fn facing_points_and_marks() {
        assert_eq!(facing(0.0), "South (+Z)");
        assert_eq!(facing(90.0), "West (-X)");
        assert_eq!(facing(-90.0), "East (+X)");
        assert_eq!(facing(180.0), "North (-Z)");
        assert_eq!(facing(-10.0), "South (+Z)");
        assert_eq!(parse_point("1 2.5 -3"), Some([1.0, 2.5, -3.0]));
        assert_eq!(parse_point("1 2"), None);
        assert_eq!(parse_point("1 2 3 4"), None);
        assert_eq!(parse_point(&fmt_point([4.0, 5.0, 6.0])), Some([4.0, 5.0, 6.0]));
        assert!((distance([0.0; 3], [3.0, 4.0, 0.0]) - 5.0).abs() < 1e-9);
        let get = |k: &str| match k {
            "waypoint" => Some("true".to_string()),
            WAYPOINT_KEY => Some("10 64 20".to_string()),
            _ => None,
        };
        let m = marks(&get);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].0, [10.5, 64.5, 20.5]);
        assert!(marks(&|_: &str| None).is_empty());
    }

    #[test]
    fn readouts_and_groups() {
        assert_eq!(
            other_dimension("minecraft:overworld", 80.0, -17.0),
            Some(("Nether", 10.0, -3.0))
        );
        assert_eq!(
            other_dimension("minecraft:the_nether", 10.0, 1.0),
            Some(("Overworld", 80.0, 8.0))
        );
        assert_eq!(other_dimension("minecraft:the_end", 0.0, 0.0), None);
        assert_eq!(chunk_of(-1.0, 17.0), ([-1, 1], [15, 1]));
        assert_eq!(clock(3725), "01:02:05");
        assert!(group_color(Module::BedEsp, "red_bed").is_some());
        assert!(group_color(Module::BedEsp, "bedrock").is_none());
        assert!(group_color(Module::TrapEsp, "stone_pressure_plate").is_some());
        assert!(group_color(Module::GeodeEsp, "small_amethyst_bud").is_some());
        assert!(group_color(Module::SculkEsp, "sculk_shrieker").is_some());
        assert!(group_color(Module::Fly, "tnt").is_none());
        let get = |k: &str| (k == "portal-esp" || k == "rail-esp").then(|| "true".to_string());
        let w = wanted(get);
        assert_eq!(w.groups.len(), 2);
        assert!(w.color("minecraft:nether_portal").is_some() && w.color("minecraft:rail").is_some());
        assert!(w.color("minecraft:stone").is_none());
        track_step([0.0, 0.0, 0.0]);
        track_step([0.5, 0.0, 0.0]);
        assert!((track_read().0 - 10.0).abs() < 1e-9);
        let mut seen = std::collections::HashSet::new();
        for m in Module::ALL {
            assert!(seen.insert(m.key()), "duplicate key {}", m.key());
            assert_eq!(Module::parse(m.key()), Some(m));
        }
    }

    #[test]
    fn lava_esp_is_its_own_module() {
        let get = |k: &str| (k == "lava-esp").then(|| "true".to_string());
        let w = wanted(get);
        assert!(w.any() && w.color("minecraft:lava").is_some() && w.color("minecraft:water").is_none());
    }

    #[test]
    fn the_esp_modules_pick_their_blocks() {
        let get = |k: &str| match k {
            "chest-esp" => Some("true".to_string()),
            "search" => Some("true".to_string()),
            "search-block" => Some(" Glass ".to_string()),
            _ => None,
        };
        let w = wanted(get);
        assert!(w.any() && !w.ores);
        assert!(w.color("minecraft:chest").is_some());
        assert!(w.color("minecraft:ender_chest") != w.color("minecraft:chest"));
        assert!(w.color("minecraft:red_stained_glass").is_some());
        assert!(w.color("minecraft:diamond_ore").is_none());
        assert!(!wanted(|_| None).any() || wanted(|_| None).ores);
    }

    #[test]
    fn ores_get_colours() {
        assert!(ore_color("minecraft:deepslate_diamond_ore").is_some());
        assert!(ore_color("minecraft:ancient_debris").is_some());
        assert!(ore_color("minecraft:stone").is_none());
    }
}

pub const MENU_KEY: &str = "key.keyboard.right.shift";

/// The mod's own ClickGUI over the world; the Options > Mods page when no screen of a mod's own
/// can open here.
pub fn open_menu(game: &mut crate::game::Game<'_>) {
    if !crate::game::meteor_lite_gui::open(game) {
        open_options_page(game);
    }
}

/// The old way in: the mod's page in Options.
pub fn open_options_page(game: &mut crate::game::Game<'_>) {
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

// ---- the Options > Mods page (the same switches, as the game's own rows) --------------------

const TABS: [&str; 6] = ["All", "Movement", "ESP", "HUD", "Player", "Enabled"];
fn tab(game: &crate::game::Game<'_>) -> usize {
    read(game, "menu-tab")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0)
        % TABS.len()
}
fn group(m: Module) -> usize {
    match m.category() {
        2 => 1,
        3 => 2,
        6 => 3,
        _ => 4,
    }
}
fn visible(game: &crate::game::Game<'_>) -> Vec<Module> {
    let index = tab(game);
    Module::ALL
        .into_iter()
        .filter(|&m| match index {
            0 => true,
            5 => is_on(m, |k| read(game, k)),
            _ => group(m) == index,
        })
        .collect()
}
const NUMBERS: [(&str, f32, &[f32]); 3] = [
    ("fly-speed", 3.0, &[1., 2., 3., 5., 8., 12., 20.]),
    ("speed", 1.6, &[1., 1.3, 1.6, 2., 3., 5., 10., 20.]),
    ("esp-radius", 24., &[4., 8., 12., 16., 24., 32., 40.]),
];
pub fn menu(game: &crate::game::Game<'_>, buttons: &mut Vec<String>) {
    menu_rows(game, buttons, visible(game));
}
pub fn panel(game: &crate::game::Game<'_>, buttons: &mut Vec<String>) {
    menu_rows(game, buttons, Module::ALL.to_vec());
}
fn menu_rows(game: &crate::game::Game<'_>, buttons: &mut Vec<String>, modules: Vec<Module>) {
    buttons.push("Open ClickGUI".into());
    buttons.push(format!("Category >: {}", TABS[tab(game)]));
    for (key, default, _) in NUMBERS {
        buttons.push(format!(
            "{key} >: {}",
            number(&|k| read(game, k), key, default)
        ));
    }
    buttons.push(format!(
        "Fullbright (game): {}",
        if game.settings.extras.fullbright {
            "ON"
        } else {
            "OFF"
        }
    ));
    buttons.extend(modules.into_iter().map(|m| {
        format!(
            "{}: {}",
            m.label(),
            if is_on(m, |k| read(game, k)) {
                "ON"
            } else {
                "OFF"
            }
        )
    }));
    for action in [
        "Set waypoint",
        "Clear waypoint",
        "Save switches",
        "Load switches",
        "All off",
    ] {
        buttons.push(action.into());
    }
}
/// The rows before the modules: the menu button, the category, the three numbers, fullbright.
const FIXED: usize = 6;
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    let modules = visible(game);
    dispatch(game, button, &modules);
}
pub fn panel_click(game: &mut crate::game::Game<'_>, button: usize) {
    dispatch(game, button, &Module::ALL);
}
fn dispatch(game: &mut crate::game::Game<'_>, button: usize, modules: &[Module]) {
    match button {
        0 => open_menu(game),
        1 => write(game, "menu-tab", &((tab(game) + 1) % TABS.len()).to_string()),
        2..=4 => {
            let (key, default, values) = NUMBERS[button - 2];
            let current = number(&|k| read(game, k), key, default);
            let next = values.iter().copied().find(|v| *v > current).unwrap_or(values[0]);
            write(game, key, &format_number(next));
        }
        5 => {
            game.settings.extras.fullbright = !game.settings.extras.fullbright;
            game.hold_fullbright();
        }
        _ => {
            if let Some(&m) = modules.get(button - FIXED) {
                write(game, m.key(), stored(!is_on(m, |k| read(game, k))));
                return;
            }
            match button - FIXED - modules.len() {
                0 => {
                    if let Some(p) = game.native_player() {
                        save_point(game, WAYPOINT_KEY, [p.x, p.y, p.z]);
                        write(game, "waypoint", "true");
                    }
                }
                1 => clear_waypoint(game),
                2 => {
                    let keys: Vec<_> = Module::ALL
                        .into_iter()
                        .filter(|&m| is_on(m, |k| read(game, k)))
                        .map(Module::key)
                        .collect();
                    write(game, "profile", &format!("v1 {}", keys.join(" ")));
                }
                action @ (3 | 4) => {
                    let profile = read(game, "profile").unwrap_or_default();
                    if action == 3 && !profile.starts_with("v1") {
                        return;
                    }
                    for m in Module::ALL {
                        let enabled = action == 3 && profile.split_whitespace().any(|k| k == m.key());
                        write(game, m.key(), stored(enabled));
                    }
                }
                _ => {}
            }
        }
    }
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

pub fn save_point(game: &crate::game::Game<'_>, key: &str, at: [f64; 3]) {
    if let Some(id) = scope(game) {
        write(game, &format!("{key}-{id}"), &fmt_point(at));
    }
}
pub fn point(game: &crate::game::Game<'_>, key: &str) -> Option<String> {
    let id = scope(game)?;
    read(game, &format!("{key}-{id}"))
}
pub fn clear_waypoint(game: &crate::game::Game<'_>) {
    if let Some(id) = scope(game) {
        write(game, &format!("{WAYPOINT_KEY}-{id}"), "");
    }
}
