// Sounds Lite's own side: settings, the sound pack it writes into the game's
// resourcepacks folder, and the tick that plays its extras on the moments vanilla is
// quiet about (a screen opening, a chat line arriving, a hotbar slot selected).
//
// The replacement table itself lives beside the sound engine
// (horizon_client_render::native_sounds_lite), which this side mirrors its settings into
// every tick — the engine has no game at hand, only its `LoopContext`.
use std::sync::Mutex;

pub const ID: &str = "sounds_lite";
pub const NAME: &str = "Sounds Lite";
pub const VERSION: &str = "1.0.0";
pub const DESCRIPTION: &str =
    "Plays its own synthesized SFX: vanilla events are replaced, screens, chat, the hotbar \
     and the options menu get the sounds vanilla never had";

/// The pack the game's Resource Packs screen lists as `file/Sounds Lite`.
pub const PACK_DIR: &str = "Sounds Lite";
const MARKER: &str = "sounds_lite.txt";
/// The game's own resource pack format (horizon_core::version::RESOURCE_PACK_FORMAT), with
/// a range wide enough to stay selectable across game updates.
const PACK_MCMETA: &str = "{\"pack\":{\"pack_format\":97,\"supported_formats\":[1,999],\
\"description\":\"Sounds Lite 1.0.0 — synthesized sounds\"}}";

pub const HELP: &[&str] = &[
    "Sounds Lite 1.0.0:",
    "/sounds on|off — the extra sounds' master switch",
    "/sounds replace on|off — vanilla sounds replaced with the mod's own",
    "/sounds ui|chat|hotbar|screens on|off — sound groups",
    "/sounds volume 50..150 — the extras' volume, in percent",
    "/sounds install — (re)write the sound pack into resourcepacks/",
    "/sounds test — play a test sound",
    "/sounds status — the pack and the settings' state",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Help,
    Status,
    On(bool),
    Replace(bool),
    Group(&'static str, bool),
    Volume(u32),
    Test,
    Install,
}

/// The settings and the tick's trackers. Pure data: the game's `Screen` is narrowed to a
/// key here (`screen_key`), so the state stays testable without a game.
pub struct State {
    pub master: bool,
    pub replacements: bool,
    pub ui: bool,
    pub chat: bool,
    pub hotbar: bool,
    pub screens: bool,
    pub volume_pct: u32,
    /// The pack folder is written and current.
    pub pack_ok: bool,
    /// Last pack write attempt, so a failure retries every 20 s, not every tick.
    pub last_try: Option<std::time::Instant>,
    pub last_screen: Option<u8>,
    pub last_selected: Option<usize>,
    pub last_received: u64,
}

impl State {
    pub const fn new() -> Self {
        Self {
            master: true,
            replacements: true,
            ui: true,
            chat: true,
            hotbar: true,
            screens: true,
            volume_pct: 100,
            pack_ok: false,
            last_try: None,
            last_screen: None,
            last_selected: None,
            last_received: 0,
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

pub fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The screen's narrow key, for `State::last_screen`.
pub fn screen_key(screen: crate::game::Screen) -> u8 {
    match screen {
        crate::game::Screen::Playing => 0,
        crate::game::Screen::Paused => 1,
        crate::game::Screen::Options => 2,
        crate::game::Screen::Chat => 3,
        crate::game::Screen::Inventory => 4,
        crate::game::Screen::Creative => 5,
        _ => 6,
    }
}

/// The mod's settings, mirrored to the sound engine's hook. The engine reads only these,
/// live: its side has no game and no settings files at hand.
pub fn sync_hook(on: bool, st: &State) {
    horizon_client_render::native_sounds_lite::sync(on && st.master && st.replacements, st.volume_pct);
}

/// `words` after the command's name; `/sounds` alone is help.
pub fn parse_command(words: &[&str]) -> Result<Command, String> {
    let (head, rest) = match words.split_first() {
        Some(pair) => pair,
        None => return Ok(Command::Help),
    };
    let on_off = |value: &str, what: &str| match value {
        "on" | "1" | "true" => Ok(true),
        "off" | "0" | "false" => Ok(false),
        _ => Err(format!("{what} is on or off, not {value:?}")),
    };
    match *head {
        "help" | "" => Ok(Command::Help),
        "status" => Ok(Command::Status),
        "on" => Ok(Command::On(true)),
        "off" => Ok(Command::On(false)),
        "replace" | "replacements" => match rest.first() {
            Some(&value) => on_off(value, "replace").map(Command::Replace),
            None => Ok(Command::Replace(true)),
        },
        "ui" | "chat" | "hotbar" | "screens" => {
            let what: &'static str = match *head {
                "ui" => "ui",
                "chat" => "chat",
                "hotbar" => "hotbar",
                _ => "screens",
            };
            match rest.first() {
                Some(&value) => on_off(value, head).map(|on| Command::Group(what, on)),
                None => Ok(Command::Group(what, true)),
            }
        }
        "volume" => match rest.first() {
            Some(&value) => match value.parse::<u32>() {
                Ok(number) if (50..=150).contains(&number) => Ok(Command::Volume(number)),
                _ => Err("volume is 50 to 150".to_owned()),
            },
            None => Ok(Command::Volume(100)),
        },
        "test" => Ok(Command::Test),
        "install" => Ok(Command::Install),
        other => Err(format!("unknown /sounds word {other:?} — try /sounds help")),
    }
}

/// The mod's settings page in Options > Mods.
pub fn labels() -> Vec<String> {
    let st = state();
    let on_off = |on| if on { "ON" } else { "OFF" };
    vec![
        format!("Sounds: {}", on_off(st.master)),
        format!("Replace vanilla sounds: {}", on_off(st.replacements)),
        format!("UI sounds: {}", on_off(st.ui)),
        format!("Chat sounds: {}", on_off(st.chat)),
        format!("Hotbar sounds: {}", on_off(st.hotbar)),
        format!("Screen sounds: {}", on_off(st.screens)),
        format!("Volume: {}%", st.volume_pct),
        "Install sound pack now".to_owned(),
        "Play a test sound".to_owned(),
    ]
}

/// The pack folder the game's Resource Packs screen lists (`packs_dir`'s folder, beside
/// the game's other folders).
pub fn pack_dir() -> std::path::PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("resourcepacks")
        .join(PACK_DIR)
}

/// Every file the pack folder holds, as (path under the folder, bytes): the metadata, the
/// events' sounds.json, and each embedded .ogg decoded.
pub fn pack_file_plan(
    sounds_json: &str,
    files: &[(&str, &str)],
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![
        ("pack.mcmeta".to_owned(), PACK_MCMETA.as_bytes().to_vec()),
        (
            "assets/sounds_lite/sounds.json".to_owned(),
            sounds_json.as_bytes().to_vec(),
        ),
    ];
    for (path, embedded) in files {
        let bytes = base64_decode(embedded)
            .ok_or_else(|| format!("not base64: {path}"))?;
        if !bytes.starts_with(b"OggS") {
            return Err(format!("not an ogg: {path}"));
        }
        out.push((format!("assets/sounds_lite/sounds/{path}"), bytes));
    }
    Ok(out)
}

/// Writes the pack folder. `force` rewrites a current one; otherwise a marker naming this
/// version skips the write.
pub fn write_pack(force: bool) -> Result<usize, String> {
    let plan = pack_file_plan(
        crate::game::sounds_lite_assets::SOUNDS_JSON,
        crate::game::sounds_lite_assets::FILES,
    )?;
    let dir = pack_dir();
    let marker = dir.join(MARKER);
    if !force
        && std::fs::read_to_string(&marker)
            .is_ok_and(|text| text.trim() == VERSION)
    {
        return Ok(0);
    }
    let mut wrote = 0;
    for (path, bytes) in &plan {
        let target = dir.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))?;
        wrote += 1;
    }
    std::fs::write(&marker, VERSION).map_err(|e| format!("{}: {e}", marker.display()))?;
    Ok(wrote)
}

/// The first tick's pack write, retried every 20 s while it fails.
fn ensure_pack(st: &mut State) {
    if st.pack_ok {
        return;
    }
    let now = std::time::Instant::now();
    if st
        .last_try
        .is_some_and(|at| now.duration_since(at) < std::time::Duration::from_secs(20))
    {
        return;
    }
    st.last_try = Some(now);
    if write_pack(false).is_ok() {
        st.pack_ok = true;
    }
}

/// One of the mod's own sounds, at `base` volume times the settings'.
fn play(game: &mut crate::game::Game<'_>, event: &str, base: f32) {
    use mod_api::ClientHost as _;
    let pct = state().volume_pct as f32 / 100.0;
    let _ = game.play_local_sound(&mod_api::SoundPlay::ui(event).with_volume(base * pct), 0);
}

/// The client tick: the pack's first write, then the extras — a screen opening or
/// closing, a chat line arriving, a hotbar slot selected. The trackers follow the game
/// even while the mod is off, so re-enabling it never replays stale transitions.
pub fn tick(game: &mut crate::game::Game<'_>) {
    let on = game.native_on(ID);
    let key = screen_key(game.screen);
    let selected = game.selected;
    let received = game.ui.chat.received;
    let (master, ui_on, chat_on, hotbar_on, screens_on, old_screen, old_selected, old_received, volume_pct) = {
        let mut st = state();
        if on {
            ensure_pack(&mut st);
        }
        (
            st.master,
            st.ui,
            st.chat,
            st.hotbar,
            st.screens,
            st.last_screen,
            st.last_selected,
            st.last_received,
            st.volume_pct,
        )
    };
    let factor = f32::from(u16::try_from(volume_pct).unwrap_or(100)) / 100.0;
    if let Some(old) = old_screen {
        if old != key {
            if master && screens_on {
                match (old, key) {
                    (0, _) => play(game, "sounds_lite:ui.open", 0.8 * factor),
                    (_, 0) => play(game, "sounds_lite:ui.close", 0.8 * factor),
                    _ if ui_on => play(game, "sounds_lite:ui.switch", 0.5 * factor),
                    _ => {}
                }
            }
        }
    }
    if old_selected.is_some() && Some(selected) != old_selected && key == 0 && master && hotbar_on
    {
        play(game, "sounds_lite:ui.hotbar", 0.7 * factor);
    }
    if received > old_received && old_received != 0 && master && chat_on {
        play(game, "sounds_lite:ui.chat", 0.75 * factor);
    }
    let mut st = state();
    st.last_screen = Some(key);
    st.last_selected = Some(selected);
    st.last_received = received;
    sync_hook(on, &st);
}

/// A tap on the settings page: toggles, cycles, the pack install and the test sound.
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    let on = game.native_on(ID);
    match button {
        0 => {
            let mut st = state();
            st.master = !st.master;
        }
        1 => {
            let mut st = state();
            st.replacements = !st.replacements;
        }
        2 => {
            let mut st = state();
            st.ui = !st.ui;
        }
        3 => {
            let mut st = state();
            st.chat = !st.chat;
        }
        4 => {
            let mut st = state();
            st.hotbar = !st.hotbar;
        }
        5 => {
            let mut st = state();
            st.screens = !st.screens;
        }
        6 => {
            let mut st = state();
            st.volume_pct = match st.volume_pct {
                50 => 75,
                75 => 100,
                100 => 125,
                125 => 150,
                _ => 50,
            };
        }
        7 => match write_pack(true) {
            Ok(n) => game.native_chat(&format!(
                "Sounds Lite: wrote {n} files to {} — enable the pack once in Options > \
                 Resource Packs (file/Sounds Lite)",
                pack_dir().display()
            )),
            Err(e) => game.native_chat(&format!("Sounds Lite: the pack failed: {e}")),
        },
        8 => play(game, "sounds_lite:ui.notify", 1.0),
        _ => {}
    }
    let st = state();
    sync_hook(on, &st);
}

/// `/sounds`: the command's answers, as chat lines.
pub fn command(game: &mut crate::game::Game<'_>, words: &[&str]) -> Vec<String> {
    let on = game.native_on(ID);
    let cmd = match parse_command(words) {
        Ok(cmd) => cmd,
        Err(e) => return vec![format!("Sounds Lite: {e}")],
    };
    let mut say: Vec<String> = Vec::new();
    match cmd {
        Command::Help => say.extend(HELP.iter().map(|s| s.to_string())),
        Command::Status => {
            let st = state();
            say.push(format!(
                "Sounds Lite {}: extras {}, replacements {}, volume {}%, pack {}",
                VERSION,
                on_off(st.master),
                on_off(st.replacements),
                st.volume_pct,
                if st.pack_ok {
                    format!("written to {}", pack_dir().display())
                } else {
                    "not written yet (it goes on the first tick in a world)".to_owned()
                },
            ));
            say.push(
                "The pack plays once it is enabled in Options > Resource Packs \
                 (file/Sounds Lite)."
                    .to_owned(),
            );
        }
        Command::On(value) => state().master = value,
        Command::Replace(value) => state().replacements = value,
        Command::Group(what, value) => {
            let mut st = state();
            match what {
                "ui" => st.ui = value,
                "chat" => st.chat = value,
                "hotbar" => st.hotbar = value,
                _ => st.screens = value,
            }
        }
        Command::Volume(pct) => state().volume_pct = pct,
        Command::Test => play(game, "sounds_lite:ui.notify", 1.0),
        Command::Install => match write_pack(true) {
            Ok(n) => say.push(format!(
                "Sounds Lite: wrote {n} files to {} — enable the pack once in Options > \
                 Resource Packs (file/Sounds Lite)",
                pack_dir().display()
            )),
            Err(e) => say.push(format!("Sounds Lite: the pack failed: {e}")),
        },
    }
    let st = state();
    sync_hook(on, &st);
    say
}

fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

/// The hook's settings come from here, so the engine's side stays free of files and of
/// the game. `0` padding, `A-Z a-z 0-9 + /`, `-` and `_` tolerated (the URL alphabets).
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(ch: u8) -> Option<u32> {
        match ch {
            b'A'..=b'Z' => Some(u32::from(ch - b'A')),
            b'a'..=b'z' => Some(u32::from(ch - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(ch - b'0') + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for ch in text.bytes() {
        if ch == b'=' || ch == b'\n' || ch == b'\r' {
            continue;
        }
        buffer = (buffer << 6) | value(ch)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64() {
        assert_eq!(base64_decode("").as_deref(), Some(&b""[..]));
        assert_eq!(base64_decode("SGVsbG8=").as_deref(), Some(&b"Hello"[..]));
        assert_eq!(
            base64_decode("SGVsbG8h").as_deref(),
            Some(&b"Hello!"[..])
        );
        assert_eq!(base64_decode("aGV\nsbG8=").as_deref(), Some(&b"hello"[..]));
        // "-" and "_" decode as the URL alphabets' 62 and 63
        assert_eq!(
            base64_decode("AAC_-9==").as_deref(),
            Some(&[0u8, 0, 191, 251][..])
        );
        assert_eq!(base64_decode("not*base64"), None);
    }

    #[test]
    fn plans_the_pack() {
        let files = [("ui/click1.ogg", "T2dnUwACAAAAAAAA")];
        let plan = pack_file_plan("{\"ui.click\":{}}", &files).unwrap();
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].0, "pack.mcmeta");
        assert_eq!(plan[1].0, "assets/sounds_lite/sounds.json");
        assert_eq!(plan[2].0, "assets/sounds_lite/sounds/ui/click1.ogg");
        assert!(plan[2].1.starts_with(b"OggS"), "an ogg starts with its magic");
    }

    #[test]
    fn refuses_bad_embeds() {
        assert!(pack_file_plan("{}", &[("x", "no!")]).is_err());
        assert!(pack_file_plan("{}", &[("x", "aGVsbG8=")]).is_err());
    }

    #[test]
    fn pack_meta_parses_and_names_the_format() {
        let meta: serde_json::Value =
            serde_json::from_str(PACK_MCMETA).expect("pack.mcmeta parses");
        assert_eq!(meta["pack"]["pack_format"], 97);
        assert_eq!(meta["pack"]["supported_formats"][0], 1);
    }

    #[test]
    fn parses_commands() {
        use Command::*;
        assert_eq!(parse_command(&[]).unwrap(), Help);
        assert_eq!(parse_command(&["help"]).unwrap(), Help);
        assert_eq!(parse_command(&["on"]).unwrap(), On(true));
        assert_eq!(parse_command(&["off"]).unwrap(), On(false));
        assert_eq!(parse_command(&["replace", "off"]).unwrap(), Replace(false));
        assert_eq!(parse_command(&["replace"]).unwrap(), Replace(true));
        assert_eq!(parse_command(&["chat", "on"]).unwrap(), Group("chat", true));
        assert_eq!(parse_command(&["screens", "off"]).unwrap(), Group("screens", false));
        assert_eq!(parse_command(&["volume", "125"]).unwrap(), Volume(125));
        assert_eq!(parse_command(&["volume"]).unwrap(), Volume(100));
        assert_eq!(parse_command(&["test"]).unwrap(), Test);
        assert_eq!(parse_command(&["install"]).unwrap(), Install);
        assert!(parse_command(&["volume", "40"]).is_err());
        assert!(parse_command(&["volume", "999"]).is_err());
        assert!(parse_command(&["warp"]).is_err());
        assert!(parse_command(&["ui", "maybe"]).is_err());
    }

    #[test]
    fn the_settings_page_has_every_button() {
        let buttons = labels();
        assert_eq!(buttons.len(), 9);
        assert!(buttons.iter().all(|label| !label.is_empty()));
        assert!(buttons[6].starts_with("Volume: "));
    }

    #[test]
    fn screen_keys_narrow_the_enum() {
        assert_eq!(screen_key(crate::game::Screen::Playing), 0);
        assert_ne!(screen_key(crate::game::Screen::Inventory), 0);
        assert_ne!(screen_key(crate::game::Screen::Creative), 0);
    }

    #[test]
    fn state_starts_sounding() {
        let st = State::new();
        assert!(st.master && st.replacements && st.ui && st.chat && st.hotbar && st.screens);
        assert_eq!(st.volume_pct, 100);
        assert_eq!(st.last_screen, None);
    }
}
