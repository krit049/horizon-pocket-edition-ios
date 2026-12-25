// Key Overlay: the key bound to each hotbar slot, drawn in the slot's corner.
// A port of KeyOverlay 1.0 (seyit). It only draws; it plays nothing for the player.
// This file is both the mod's library (its tests) and the module the bundle adds.

/// The mod's id: its settings and its row in Options > Mods.
pub const ID: &str = "key_overlay";
pub const NAME: &str = "Key Overlay";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Shows the key of each hotbar slot in its corner.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Position {
    pub const ALL: [Position; 4] = [
        Position::TopLeft,
        Position::TopRight,
        Position::BottomLeft,
        Position::BottomRight,
    ];
    pub const fn key(self) -> &'static str {
        match self {
            Position::TopLeft => "top-left",
            Position::TopRight => "top-right",
            Position::BottomLeft => "bottom-left",
            Position::BottomRight => "bottom-right",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Position::TopLeft => "Top left",
            Position::TopRight => "Top right",
            Position::BottomLeft => "Bottom left",
            Position::BottomRight => "Bottom right",
        }
    }
    pub fn parse(name: &str) -> Option<Position> {
        Position::ALL.into_iter().find(|p| p.key() == name.trim())
    }
    pub fn next(self) -> Position {
        let at = Position::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Position::ALL[(at + 1) % Position::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    White,
    Yellow,
    Green,
    Aqua,
    Red,
    Gray,
}

impl Color {
    pub const ALL: [Color; 6] = [
        Color::White,
        Color::Yellow,
        Color::Green,
        Color::Aqua,
        Color::Red,
        Color::Gray,
    ];
    pub const fn key(self) -> &'static str {
        match self {
            Color::White => "white",
            Color::Yellow => "yellow",
            Color::Green => "green",
            Color::Aqua => "aqua",
            Color::Red => "red",
            Color::Gray => "gray",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Color::White => "White",
            Color::Yellow => "Yellow",
            Color::Green => "Green",
            Color::Aqua => "Aqua",
            Color::Red => "Red",
            Color::Gray => "Gray",
        }
    }
    /// Opaque ARGB.
    pub const fn argb(self) -> u32 {
        match self {
            Color::White => 0xFFFF_FFFF,
            Color::Yellow => 0xFFFF_FF55,
            Color::Green => 0xFF55_FF55,
            Color::Aqua => 0xFF55_FFFF,
            Color::Red => 0xFFFF_5555,
            Color::Gray => 0xFFAA_AAAA,
        }
    }
    pub fn parse(name: &str) -> Option<Color> {
        Color::ALL.into_iter().find(|c| c.key() == name.trim())
    }
    pub fn next(self) -> Color {
        let at = Color::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Color::ALL[(at + 1) % Color::ALL.len()]
    }
}

/// The player's choices, read from the stored settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub position: Position,
    pub hide_active: bool,
    pub background: bool,
    pub color: Color,
}

pub const BACKGROUND: u32 = 0x8000_0000;

fn flag(value: Option<String>) -> Option<bool> {
    match value.as_deref().map(str::trim) {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

pub fn stored(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

impl Settings {
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Settings {
        Settings {
            position: get("position")
                .and_then(|v| Position::parse(&v))
                .unwrap_or(Position::TopLeft),
            hide_active: flag(get("hide-active")).unwrap_or(false),
            background: flag(get("background")).unwrap_or(false),
            color: get("color")
                .and_then(|v| Color::parse(&v))
                .unwrap_or(Color::White),
        }
    }
}

/// The settings page's buttons, in the order `Button` numbers them.
pub fn labels(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let s = Settings::read(get);
    let on = |v: bool| if v { "ON" } else { "OFF" };
    vec![
        format!("Corner: {}", s.position.label()),
        format!("Hide on selected slot: {}", on(s.hide_active)),
        format!("Background: {}", on(s.background)),
        format!("Text colour: {}", s.color.label()),
    ]
}

/// A click on settings button `button`: the key to store and its new value.
pub fn click(button: usize, get: impl Fn(&str) -> Option<String>) -> Option<(&'static str, String)> {
    let s = Settings::read(get);
    match button {
        0 => Some(("position", s.position.next().key().to_owned())),
        1 => Some(("hide-active", stored(!s.hide_active).to_owned())),
        2 => Some(("background", stored(!s.background).to_owned())),
        3 => Some(("color", s.color.next().key().to_owned())),
        _ => None,
    }
}

/// The short text for a key: `name` is how the game shows it ("Left Shift"),
/// `binding` how it is stored ("key.keyboard.left.shift"). Nothing for an unbound key.
pub fn short_label(name: &str, binding: &str) -> String {
    if binding == "key.keyboard.unknown" || binding.is_empty() {
        return String::new();
    }
    let lower = name.to_lowercase();
    let side = |left: &str, right: &str, any: &str| {
        if lower.contains("left") {
            left
        } else if lower.contains("right") {
            right
        } else {
            any
        }
        .to_owned()
    };
    if lower.contains("space") {
        return "SPC".into();
    }
    if lower.contains("shift") {
        return side("LSH", "RSH", "SHF");
    }
    if lower.contains("control") || lower.contains("ctrl") {
        return side("LCT", "RCT", "CTL");
    }
    if lower.contains("alt") {
        return side("LAL", "RAL", "ALT");
    }
    if lower.contains("enter") {
        return "ENT".into();
    }
    if lower.contains("escape") {
        return "ESC".into();
    }
    if lower.contains("tab") {
        return "TAB".into();
    }
    if lower.contains("caps") {
        return "CAP".into();
    }
    if lower.contains("backspace") {
        return "BSP".into();
    }
    // F1..F12 keep their F; other names with digits show the digits ("Numpad 1" -> "1").
    let name = name.trim();
    let mut chars = name.chars();
    if matches!(chars.next(), Some('F' | 'f')) && !name[1..].is_empty() && name[1..].chars().all(|c| c.is_ascii_digit()) {
        return name.to_uppercase();
    }
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    if !digits.is_empty() {
        return digits;
    }
    name.chars().take(3).collect::<String>().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_get_short_labels() {
        let key = "key.keyboard.x";
        assert_eq!(short_label("Space", key), "SPC");
        assert_eq!(short_label("Left Shift", key), "LSH");
        assert_eq!(short_label("Right Control", key), "RCT");
        assert_eq!(short_label("Left Alt", key), "LAL");
        assert_eq!(short_label("1", key), "1");
        assert_eq!(short_label("Numpad 7", key), "7");
        assert_eq!(short_label("F5", key), "F5");
        assert_eq!(short_label("Q", key), "Q");
        assert_eq!(short_label("Mouse Button", key), "MOU");
        assert_eq!(short_label("whatever", "key.keyboard.unknown"), "");
    }

    #[test]
    fn defaults_and_stored_values() {
        let none = |_: &str| None;
        let s = Settings::read(none);
        assert_eq!(s.position, Position::TopLeft);
        assert!(!s.hide_active && !s.background);
        assert_eq!(s.color, Color::White);
        let s = Settings::read(|k: &str| match k {
            "position" => Some("bottom-right".into()),
            "hide-active" => Some("true".into()),
            "color" => Some("red".into()),
            _ => None,
        });
        assert_eq!(s.position, Position::BottomRight);
        assert!(s.hide_active);
        assert_eq!(s.color, Color::Red);
    }

    #[test]
    fn clicks_cycle_and_toggle() {
        let none = |_: &str| None;
        assert_eq!(click(0, none), Some(("position", "top-right".into())));
        assert_eq!(click(1, none), Some(("hide-active", "true".into())));
        assert_eq!(click(3, none), Some(("color", "yellow".into())));
        assert_eq!(click(9, none), None);
        assert_eq!(Position::BottomRight.next(), Position::TopLeft);
        assert_eq!(labels(none).len(), 4);
    }
}
