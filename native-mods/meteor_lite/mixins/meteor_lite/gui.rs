// Meteor Lite's ClickGUI: the mod's own screen over the world, opened with Right Shift or
// `/meteor`. Categories run across the top like Meteor's, each a window of module buttons;
// a click toggles a module, its `...` (or a right click) opens its settings, and the search box
// filters the modules by name.
//
// The layout is one pure function of the screen size and the GUI's state (`widgets`), so what
// is drawn and what a click hits can never disagree, and both are tested without a game.

use crate::game::meteor_lite as m;
use std::sync::Mutex;

// Meteor's theme: a dark translucent background, a purple accent, white text.
pub const ACCENT: u32 = 0xFF91_3DE2;
pub const TEXT: u32 = 0xFFFF_FFFF;
pub const DIM: u32 = 0xFF96_9696;
pub const BACKDROP: u32 = 0xC814_1414;
pub const PANEL: u32 = 0xF014_1414;
pub const FIELD: u32 = 0xFF0A_0A0A;
pub const ACTIVE: u32 = 0xC832_3232;
pub const HOVER: u32 = 0x40FF_FFFF;
pub const OUTLINE: u32 = 0xFF00_0000;

/// The categories, in the order their windows stand.
pub const CATEGORIES: [&str; 7] =
    ["Combat", "Player", "Movement", "Render", "World", "Misc", "HUD"];
/// The window the search box fills with its results.
const RESULTS: usize = CATEGORIES.len();
/// The row of the Render window that switches the game's own Fullbright option.
pub const FULLBRIGHT: usize = m::Module::ALL.len();

const TOP: f32 = 22.0;
const HEAD: f32 = 16.0;
const ROW: f32 = 15.0;
const SET_ROW: f32 = 16.0;
const PAD: f32 = 4.0;
const GAP: f32 = 4.0;
const MIN_COL: f32 = 92.0;
const MAX_COL: f32 = 130.0;
/// The width of a character, for the lines the layout wraps without measuring.
const CHAR: f32 = 6.0;
const LINE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bar,
    Tab(usize),
    Search,
    Window(usize),
    Title(usize),
    Module(usize),
    Gear(usize),
    Panel,
    ClosePanel,
    Enable,
    Toggle(usize),
    Choice(usize),
    Slider(usize),
    Text(usize),
    Reset,
    PageUp,
    PageDown,
    Close,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widget {
    pub rect: [f32; 4],
    pub kind: Kind,
}

#[derive(Default)]
pub struct Gui {
    /// The category of the first window.
    pub first: usize,
    /// How far each category's list is scrolled, in pixels.
    pub scroll: [f32; 7],
    pub results_scroll: f32,
    pub panel_start: usize,
    /// The module whose settings panel is open.
    pub open: Option<usize>,
    pub search: String,
    /// The search box has the keyboard.
    pub typing: bool,
    /// The text setting being typed in, of the open module.
    pub edit: Option<usize>,
    /// The slider being dragged, of the open module.
    pub drag: Option<usize>,
    /// Asked for by a click, done by the next tick: closing the menu.
    pub close: bool,
    /// ... switching the game's Fullbright.
    pub fullbright: bool,
    /// ... telling the phone whether its keyboard should be up.
    pub typing_changed: bool,
}

static GUI: Mutex<Gui> = Mutex::new(Gui {
    first: 0,
    scroll: [0.0; 7],
    results_scroll: 0.0,
    panel_start: 0,
    open: None,
    search: String::new(),
    typing: false,
    edit: None,
    drag: None,
    close: false,
    fullbright: false,
    typing_changed: false,
});

/// The lock, whatever happened to a thread that held it.
pub fn gui() -> std::sync::MutexGuard<'static, Gui> {
    GUI.lock().unwrap_or_else(|e| e.into_inner())
}

/// Back to the closed, empty menu (the tests, and a new game).
pub fn reset() {
    *gui() = Gui::default();
}

/// Where the mod's settings are kept, as the ClickGUI reads and writes them.
pub trait Store {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: &str);
}

struct GameStore<'a, 'b>(&'a crate::game::Game<'b>);

impl Store for GameStore<'_, '_> {
    fn get(&self, key: &str) -> Option<String> {
        m::read(self.0, key)
    }
    fn set(&mut self, key: &str, value: &str) {
        m::write(self.0, key, value);
    }
}

/// Something to draw on. The game's HUD batch is one; the tests record what is drawn.
pub trait Canvas {
    fn fill(&mut self, rect: [f32; 4], argb: u32);
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool);
    fn text_width(&self, text: &str) -> f32;
}

struct Hud<'a, 'b, 'c> {
    game: &'a crate::game::Game<'b>,
    batch: &'c mut horizon_client::hud::HudBatch,
}

impl Canvas for Hud<'_, '_, '_> {
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.game.native_fill(self.batch, rect, argb);
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        self.game.native_text(self.batch, text, at, argb, shadow);
    }
    fn text_width(&self, text: &str) -> f32 {
        self.game.native_text_width(self.batch, text)
    }
}

// ---- the screen, from the game's side ----------------------------------------------

/// Opens the ClickGUI over the world; false when no screen of a mod's own can open here.
pub fn open(game: &mut crate::game::Game<'_>) -> bool {
    let opened = game.native_mod_screen_open(m::ID);
    if opened {
        let mut g = gui();
        g.open = None;
        g.edit = None;
        g.drag = None;
        g.typing = false;
        g.typing_changed = true;
    }
    opened
}

/// What the clicks asked for and could not do themselves (they only read the game).
pub fn tick(game: &mut crate::game::Game<'_>) {
    let (close, fullbright, typing, changed) = {
        let mut g = gui();
        (
            std::mem::take(&mut g.close),
            std::mem::take(&mut g.fullbright),
            g.typing || g.edit.is_some(),
            std::mem::take(&mut g.typing_changed),
        )
    };
    let ours = game.native_mod_screen() == Some(m::ID);
    if close && ours {
        game.native_mod_screen_close(m::ID);
    }
    if fullbright {
        game.settings.extras.fullbright = !game.settings.extras.fullbright;
        game.hold_fullbright();
    }
    if changed && ours {
        game.native_mod_screen_typing(m::ID, typing);
    }
}

/// `native_screen_render_post`: the ClickGUI, when it is the mod's own screen that is open.
pub fn screen(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    let size = [batch.width, batch.height];
    let mut hud = Hud { game, batch };
    render(
        &mut hud,
        size,
        screen.mouse,
        &GameStore(game),
        game.settings.extras.fullbright,
    );
}

/// `native_screen_mouse_button_pressed_pre`: a click on the widget under the pointer.
pub fn mouse_pressed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    button: i32,
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = true;
    press(
        &mut GameStore(game),
        [screen.rect[2], screen.rect[3]],
        screen.mouse,
        button,
    );
}

/// `native_screen_mouse_button_released_pre`: the end of a slider drag.
pub fn mouse_released(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = true;
    gui().drag = None;
}

/// `native_screen_mouse_dragged_pre`: a slider follows the pointer.
pub fn mouse_dragged(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = true;
    drag(
        &mut GameStore(game),
        [screen.rect[2], screen.rect[3]],
        screen.mouse,
    );
}

/// `native_screen_mouse_scrolled_pre`: the wheel scrolls the window under the pointer.
pub fn mouse_scrolled(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    scroll: [f64; 2],
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = true;
    wheel([screen.rect[2], screen.rect[3]], screen.mouse, scroll[1] as f32);
}

/// `native_screen_key_pressed_pre`: Escape leaves the search box, or the game closes the menu.
pub fn key_pressed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    key: &str,
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = press_key(&mut GameStore(game), key);
}

/// `native_screen_char_typed_pre`: typing goes into the search box or the text setting.
pub fn char_typed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    c: char,
    canceled: &mut bool,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    *canceled = true;
    type_char(&mut GameStore(game), c);
}

// ---- layout ---------------------------------------------------------------------------

pub fn inside(rect: [f32; 4], at: [f32; 2]) -> bool {
    at[0] >= rect[0] && at[0] < rect[0] + rect[2] && at[1] >= rect[1] && at[1] < rect[1] + rect[3]
}

/// How many category windows fit, and how wide each is.
pub fn columns(size: [f32; 2]) -> (usize, f32) {
    let w = size[0].max(1.0);
    let n = ((w - 2.0 * PAD + GAP) / (MIN_COL + GAP)).floor().clamp(1.0, 7.0) as usize;
    let col = ((w - 2.0 * PAD - GAP * (n as f32 - 1.0)) / n as f32).min(MAX_COL);
    (n, col)
}

/// The modules of a category window, by their index in `Module::ALL` (the search window lists
/// every module whose name or key has the search in it).
pub fn modules_in(category: usize, search: &str) -> Vec<usize> {
    let all = m::Module::ALL;
    if category == RESULTS {
        let word = search.trim().to_ascii_lowercase();
        return (0..all.len())
            .filter(|&i| {
                all[i].label().to_ascii_lowercase().contains(&word)
                    || all[i].key().contains(&word)
            })
            .collect();
    }
    let mut list: Vec<usize> = (0..all.len()).filter(|&i| all[i].category() == category).collect();
    if category == 3 {
        list.push(FULLBRIGHT);
    }
    list
}

/// The space a window's module list is given.
fn list_height(size: [f32; 2]) -> f32 {
    (size[1] - TOP - PAD - 14.0 - TOP - PAD).max(ROW)
}

/// How far a window's list can be scrolled.
fn scroll_limit(size: [f32; 2], category: usize, search: &str) -> f32 {
    let list = modules_in(category, search).len() as f32 * ROW;
    (list - (list_height(size) - HEAD)).max(0.0)
}

/// The slider's track inside its row: the label takes the first 44%, the value the last 30.
pub fn slider_track(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + rect[2] * 0.44, rect[1] + rect[3] / 2.0 - 1.0, rect[2] * 0.56 - 32.0, 2.0]
}

/// The lines a module's description takes in a panel `width` wide.
pub fn wrap(text: &str, width: f32) -> Vec<String> {
    let cols = ((width - 2.0 * PAD) / CHAR).floor().max(8.0) as usize;
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > cols {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The panel of the open module's settings: (x, y, width, height).
pub fn panel_rect(size: [f32; 2], module: usize) -> [f32; 4] {
    let settings = m::settings_of(m::Module::ALL[module]);
    let w = (size[0] - 2.0 * PAD).min(210.0);
    let info = wrap(m::Module::ALL[module].info(), w).len() as f32 * LINE;
    let h = HEAD + ROW + info + settings.len() as f32 * SET_ROW + ROW + 3.0 * PAD;
    let h = h.min((size[1] - TOP - 2.0 * PAD).max(HEAD + ROW));
    [(size[0] - w) / 2.0, ((size[1] - h) / 2.0).max(TOP + PAD), w, h]
}

/// Every widget of the ClickGUI at this size, back to front: the last one under the pointer is
/// the one a click takes.
pub fn widgets(size: [f32; 2]) -> Vec<Widget> {
    let g = gui();
    let w = size[0].max(1.0);
    let h = size[1].max(1.0);
    let mut out = Vec::new();
    let add = |out: &mut Vec<Widget>, rect: [f32; 4], kind: Kind| out.push(Widget { rect, kind });
    add(&mut out, [0.0, 0.0, w, TOP], Kind::Bar);
    let search_w = (w * 0.26).clamp(48.0, 130.0).min(w * 0.3);
    let tab_w = ((w - search_w - 3.0 * PAD) / CATEGORIES.len() as f32).max(8.0);
    for i in 0..CATEGORIES.len() {
        add(&mut out, [PAD + i as f32 * tab_w, 2.0, tab_w - 2.0, TOP - 4.0], Kind::Tab(i));
    }
    add(&mut out, [w - search_w - PAD, 2.0, search_w, TOP - 4.0], Kind::Search);

    let searching = !g.search.trim().is_empty();
    let (n, col) = if searching {
        (1, (w - 2.0 * PAD).min(200.0))
    } else {
        columns(size)
    };
    let first = if searching { 0 } else { g.first.min(CATEGORIES.len() - n) };
    let top = TOP + PAD;
    let height = list_height(size);
    for j in 0..n {
        let category = if searching { RESULTS } else { first + j };
        let x = PAD + j as f32 * (col + GAP);
        add(&mut out, [x, top, col, height], Kind::Window(category));
        add(&mut out, [x, top, col, HEAD], Kind::Title(category));
        let list = modules_in(category, &g.search);
        let limit = scroll_limit(size, category, &g.search);
        let scrolled = if searching { g.results_scroll } else { g.scroll[category] };
        let mut y = top + HEAD - scrolled.clamp(0.0, limit);
        for &index in &list {
            if y + ROW > top + HEAD && y < top + height {
                add(&mut out, [x, y, col, ROW], Kind::Module(index));
                add(&mut out, [x + col - 13.0, y, 13.0, ROW], Kind::Gear(index));
            }
            y += ROW;
        }
    }
    add(&mut out, [0.0, h - 12.0, w, 12.0], Kind::Help);

    if let Some(module) = g.open.filter(|&i| i < m::Module::ALL.len()) {
        let [x, y, pw, ph] = panel_rect(size, module);
        let settings = m::settings_of(m::Module::ALL[module]);
        add(&mut out, [x, y, pw, ph], Kind::Panel);
        add(&mut out, [x + pw - 14.0, y + 2.0, 12.0, 12.0], Kind::ClosePanel);
        let info = wrap(m::Module::ALL[module].info(), pw).len() as f32 * LINE;
        let mut row = y + HEAD + info;
        add(&mut out, [x, row, pw, ROW], Kind::Enable);
        row += ROW;
        let bottom = y + ph - ROW - PAD;
        let visible = (((bottom - PAD - row) / SET_ROW).floor() as usize).max(1);
        let start = g.panel_start.min(settings.len().saturating_sub(visible));
        for (j, setting) in settings.iter().enumerate().skip(start).take(visible) {
            let kind = match setting.kind {
                m::Kind::Toggle(_) => Kind::Toggle(j),
                m::Kind::Choice { .. } => Kind::Choice(j),
                m::Kind::Number { .. } => Kind::Slider(j),
                m::Kind::Text => Kind::Text(j),
            };
            add(&mut out, [x + PAD, row, pw - 2.0 * PAD, SET_ROW], kind);
            row += SET_ROW;
        }
        if settings.len() > visible {
            let bw = (pw - 5.0 * PAD) / 4.0;
            add(&mut out, [x + PAD, bottom, bw, ROW], Kind::PageUp);
            add(&mut out, [x + 2.0*PAD + bw, bottom, bw, ROW], Kind::PageDown);
            add(&mut out, [x + 3.0*PAD + 2.0*bw, bottom, bw, ROW], Kind::Reset);
            add(&mut out, [x + 4.0*PAD + 3.0*bw, bottom, bw, ROW], Kind::Close);
        } else {
            let half = (pw - 3.0 * PAD) / 2.0;
            add(&mut out, [x + PAD, bottom, half, ROW], Kind::Reset);
            add(&mut out, [x + 2.0 * PAD + half, bottom, half, ROW], Kind::Close);
        }
    }
    out
}

/// The topmost widget under the pointer.
pub fn hit(size: [f32; 2], at: [f32; 2]) -> Option<Widget> {
    widgets(size).into_iter().rev().find(|w| inside(w.rect, at))
}

fn panel_widget(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Panel
            | Kind::ClosePanel
            | Kind::Enable
            | Kind::Toggle(_)
            | Kind::Choice(_)
            | Kind::Slider(_)
            | Kind::Text(_)
            | Kind::Reset
            | Kind::PageUp
            | Kind::PageDown
            | Kind::Close
    )
}

// ---- input ----------------------------------------------------------------------------

fn module_on(store: &impl Store, index: usize) -> bool {
    let module = m::Module::ALL[index];
    m::is_on(module, |key| store.get(key))
}

fn toggle(store: &mut impl Store, index: usize) {
    if index == FULLBRIGHT {
        gui().fullbright = true;
        return;
    }
    let key = m::Module::ALL[index].key();
    let on = module_on(store, index);
    store.set(key, m::stored(!on));
}

/// A press at `at`: button 0 does the widget's action, button 1 opens the settings of the
/// module under the pointer (or closes the panel).
pub fn press(store: &mut impl Store, size: [f32; 2], at: [f32; 2], button: i32) {
    let found = hit(size, at);
    let panel = gui().open.is_some();
    if button == 1 {
        let mut g = gui();
        g.open = match found.map(|w| w.kind) {
            Some(Kind::Module(index) | Kind::Gear(index)) if index < FULLBRIGHT => Some(index),
            _ => None,
        };
        g.panel_start = 0;
        g.edit = None;
        g.drag = None;
        return;
    }
    if button != 0 {
        return;
    }
    let Some(widget) = found else {
        let mut g = gui();
        g.typing = false;
        g.edit = None;
        g.typing_changed = true;
        return;
    };
    // With a panel open, a click beside it closes it and goes no further.
    if panel && !panel_widget(widget.kind) {
        let mut g = gui();
        g.open = None;
        g.edit = None;
        g.drag = None;
        return;
    }
    let open = gui().open;
    let settings = open.map(|i| m::settings_of(m::Module::ALL[i])).unwrap_or(&[]);
    match widget.kind {
        Kind::Bar | Kind::Window(_) | Kind::Title(_) | Kind::Panel | Kind::Help => {}
        Kind::Tab(i) => {
            let (n, _) = columns(size);
            gui().first = i.min(CATEGORIES.len() - n);
        }
        Kind::Search => {
            let mut g = gui();
            g.typing = true;
            g.edit = None;
            g.typing_changed = true;
        }
        Kind::Module(index) => toggle(store, index),
        Kind::Gear(index) if index < FULLBRIGHT => {
            let mut g = gui();
            g.open = Some(index);
            g.panel_start = 0;
            g.edit = None;
            g.drag = None;
        }
        Kind::Gear(_) => {}
        Kind::ClosePanel => {
            let mut g = gui();
            g.open = None;
            g.edit = None;
            g.drag = None;
        }
        Kind::Enable => {
            if let Some(index) = open {
                toggle(store, index);
            }
        }
        Kind::Toggle(j) => {
            if let Some(setting) = settings.get(j) {
                let default = matches!(setting.kind, m::Kind::Toggle(true));
                let on = m::flag(&|key| store.get(key), setting.key, default);
                store.set(setting.key, m::stored(!on));
            }
        }
        Kind::Choice(j) => {
            if let Some(setting) = settings.get(j) {
                let next = m::choice(&|key| store.get(key), setting.key) + 1;
                let len = match setting.kind {
                    m::Kind::Choice { options, .. } => options.len(),
                    _ => 1,
                };
                store.set(setting.key, &(next % len.max(1)).to_string());
            }
        }
        Kind::Slider(j) => {
            gui().drag = Some(j);
            slide(store, settings, widget.rect, at[0]);
        }
        Kind::Text(j) => {
            let mut g = gui();
            g.typing = false;
            g.edit = Some(j);
            g.typing_changed = true;
        }
        Kind::PageUp => { let mut g = gui(); g.panel_start = g.panel_start.saturating_sub(1); g.edit = None; }
        Kind::PageDown => { let mut g = gui(); g.panel_start = (g.panel_start + 1).min(settings.len().saturating_sub(1)); g.edit = None; }
        Kind::Reset => {
            for setting in settings {
                store.set(setting.key, &m::default_of(setting));
            }
        }
        Kind::Close => gui().close = true,
    }
}

fn slide(store: &mut impl Store, settings: &[m::Setting], rect: [f32; 4], x: f32) {
    let Some(setting) = settings.get(gui().drag.unwrap_or(usize::MAX)) else {
        return;
    };
    let m::Kind::Number { min, max, step, .. } = setting.kind else {
        return;
    };
    let track = slider_track(rect);
    let fraction = ((x - track[0]) / track[2].max(1.0)).clamp(0.0, 1.0);
    let value = min + fraction * (max - min);
    let value = if step > 0.0 { (value / step).round() * step } else { value };
    store.set(setting.key, &m::format_number(value.clamp(min, max)));
}

/// A held move at `at`: the slider being dragged follows the pointer.
pub fn drag(store: &mut impl Store, size: [f32; 2], at: [f32; 2]) {
    let Some(j) = gui().drag else {
        return;
    };
    let Some(rect) = widgets(size).into_iter().find_map(|w| (w.kind == Kind::Slider(j)).then_some(w.rect)) else {
        return;
    };
    let settings = gui()
        .open
        .map(|i| m::settings_of(m::Module::ALL[i]))
        .unwrap_or(&[]);
    slide(store, settings, rect, at[0]);
}

/// The wheel over the window under the pointer.
pub fn wheel(size: [f32; 2], at: [f32; 2], amount: f32) {
    let open = gui().open;
    if let Some(module) = open {
        if inside(panel_rect(size, module), at) {
            let mut g = gui();
            if amount > 0.0 { g.panel_start = g.panel_start.saturating_sub(1); }
            else if amount < 0.0 { g.panel_start = (g.panel_start + 1).min(m::settings_of(m::Module::ALL[module]).len().saturating_sub(1)); }
            return;
        }
    }
    let Some(category) = widgets(size).into_iter().find_map(|w| match w.kind {
        Kind::Window(category) if inside(w.rect, at) => Some(category),
        _ => None,
    }) else {
        return;
    };
    let limit = scroll_limit(size, category, &gui().search);
    let mut g = gui();
    let scrolled = if category == RESULTS {
        &mut g.results_scroll
    } else {
        &mut g.scroll[category]
    };
    *scrolled = (*scrolled - amount * 12.0).clamp(0.0, limit);
}

/// A key press: true when the ClickGUI took it. Escape leaves the box being typed in; with no
/// box it is not taken, so the game closes the menu.
pub fn press_key(store: &mut impl Store, key: &str) -> bool {
    let mut g = gui();
    let typing = g.typing || g.edit.is_some();
    if !typing {
        return false;
    }
    match key {
        "key.keyboard.escape" => {
            g.typing = false;
            g.edit = None;
            g.typing_changed = true;
        }
        "key.keyboard.backspace" => {
            if g.typing {
                g.search.pop();
            } else if let (Some(j), Some(module)) = (g.edit, g.open) {
                if let Some(setting) = m::settings_of(m::Module::ALL[module]).get(j) {
                    let mut value = store.get(setting.key).unwrap_or_default();
                    value.pop();
                    store.set(setting.key, &value);
                }
            }
        }
        _ => {}
    }
    true
}

/// A typed character, into the search box or the text setting being edited.
pub fn type_char(store: &mut impl Store, c: char) {
    if c.is_control() {
        return;
    }
    let mut g = gui();
    if g.typing {
        if g.search.chars().count() < 32 {
            g.search.push(c);
        }
        return;
    }
    let (Some(j), Some(module)) = (g.edit, g.open) else {
        return;
    };
    let Some(setting) = m::settings_of(m::Module::ALL[module]).get(j) else {
        return;
    };
    let mut value = store.get(setting.key).unwrap_or_default();
    if value.chars().count() < 48 {
        value.push(c);
    }
    store.set(setting.key, &value);
}

// ---- drawing --------------------------------------------------------------------------

fn centered(canvas: &mut impl Canvas, text: &str, rect: [f32; 4], argb: u32) {
    let width = canvas.text_width(text);
    let x = rect[0] + (rect[2] - width) / 2.0;
    canvas.text(text, [x, rect[1] + (rect[3] - 9.0) / 2.0], argb, false);
}

fn left(canvas: &mut impl Canvas, text: &str, rect: [f32; 4], argb: u32) {
    canvas.text(text, [rect[0] + PAD, rect[1] + (rect[3] - 9.0) / 2.0], argb, false);
}

fn right(canvas: &mut impl Canvas, text: &str, rect: [f32; 4], argb: u32) {
    let width = canvas.text_width(text);
    canvas.text(text, [rect[0] + rect[2] - PAD - width, rect[1] + (rect[3] - 9.0) / 2.0], argb, false);
}

fn checkbox(canvas: &mut impl Canvas, rect: [f32; 4], on: bool) {
    let [x, y, w, h] = rect;
    let box_ = [x + w - PAD - 9.0, y + (h - 9.0) / 2.0, 9.0, 9.0];
    canvas.fill(box_, if on { ACCENT } else { FIELD });
    canvas.fill([box_[0], box_[1], box_[2], 1.0], OUTLINE);
    canvas.fill([box_[0], box_[1] + 8.0, box_[2], 1.0], OUTLINE);
    canvas.fill([box_[0], box_[1], 1.0, box_[3]], OUTLINE);
    canvas.fill([box_[0] + 8.0, box_[1], 1.0, box_[3]], OUTLINE);
}

/// The ClickGUI at `size` with the pointer at `mouse`.
pub fn render(
    canvas: &mut impl Canvas,
    size: [f32; 2],
    mouse: [f32; 2],
    store: &impl Store,
    fullbright: bool,
) {
    let get = |key: &str| store.get(key);
    let list = widgets(size);
    let (first, n, searching) = {
        let g = gui();
        let searching = !g.search.trim().is_empty();
        let n = if searching { 1 } else { columns(size).0 };
        (if searching { 0 } else { g.first.min(CATEGORIES.len() - n) }, n, searching)
    };
    let open = gui().open;
    for widget in &list {
        let [x, y, w, h] = widget.rect;
        let over = inside(widget.rect, mouse);
        match widget.kind {
            Kind::Bar => {
                canvas.fill(widget.rect, PANEL);
                canvas.fill([0.0, TOP - 1.0, w, 1.0], OUTLINE);
            }
            Kind::Tab(i) => {
                let shown = !searching && i >= first && i < first + n;
                if shown {
                    canvas.fill([x, y + h - 2.0, w, 2.0], ACCENT);
                }
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                centered(canvas, CATEGORIES[i], widget.rect, if shown { TEXT } else { DIM });
            }
            Kind::Search => {
                canvas.fill(widget.rect, FIELD);
                canvas.fill([x, y + h - 1.0, w, 1.0], if gui().typing { ACCENT } else { OUTLINE });
                let text = gui().search.clone();
                if text.is_empty() && !gui().typing {
                    left(canvas, "Search...", widget.rect, DIM);
                } else {
                    left(canvas, &format!("{text}{}", if gui().typing { "_" } else { "" }), widget.rect, TEXT);
                }
            }
            Kind::Window(_) => {
                canvas.fill(widget.rect, BACKDROP);
                canvas.fill([x, y, w, 1.0], OUTLINE);
                canvas.fill([x, y + h - 1.0, w, 1.0], OUTLINE);
                canvas.fill([x, y, 1.0, h], OUTLINE);
                canvas.fill([x + w - 1.0, y, 1.0, h], OUTLINE);
            }
            Kind::Title(category) => {
                canvas.fill([x, y + HEAD - 1.0, w, 1.0], OUTLINE);
                let name = if category == RESULTS { "Search" } else { CATEGORIES[category] };
                centered(canvas, name, widget.rect, ACCENT);
            }
            Kind::Module(index) => {
                let (label, on) = if index == FULLBRIGHT {
                    ("Fullbright", fullbright)
                } else {
                    (m::Module::ALL[index].label(), module_on(store, index))
                };
                if on {
                    canvas.fill(widget.rect, ACTIVE);
                    canvas.fill([x, y, 2.0, h], ACCENT);
                }
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                centered(canvas, label, widget.rect, TEXT);
            }
            Kind::Gear(index) => {
                if index != FULLBRIGHT {
                    canvas.text("...", [x + 2.0, y + (h - 9.0) / 2.0], if over { TEXT } else { DIM }, false);
                }
            }
            Kind::Help => {
                centered(
                    canvas,
                    "Click: toggle    ...: settings    Right click: settings    Esc: close",
                    widget.rect,
                    DIM,
                );
            }
            Kind::Panel => {
                canvas.fill(widget.rect, PANEL);
                canvas.fill([x, y, w, 1.0], ACCENT);
                canvas.fill([x, y + h - 1.0, w, 1.0], ACCENT);
                canvas.fill([x, y, 1.0, h], ACCENT);
                canvas.fill([x + w - 1.0, y, 1.0, h], ACCENT);
            }
            Kind::ClosePanel => {
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                centered(canvas, "x", widget.rect, TEXT);
            }
            Kind::Enable => {
                let Some(module) = open else { continue };
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                left(canvas, "Enabled", widget.rect, TEXT);
                checkbox(canvas, widget.rect, module_on(store, module));
            }
            Kind::Toggle(j) => {
                let Some(setting) = open.and_then(|i| m::settings_of(m::Module::ALL[i]).get(j)) else {
                    continue;
                };
                let default = matches!(setting.kind, m::Kind::Toggle(true));
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                left(canvas, setting.label, widget.rect, TEXT);
                checkbox(canvas, widget.rect, m::flag(&get, setting.key, default));
            }
            Kind::Choice(j) => {
                let Some(setting) = open.and_then(|i| m::settings_of(m::Module::ALL[i]).get(j)) else {
                    continue;
                };
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                left(canvas, setting.label, widget.rect, TEXT);
                let value = m::show(&get, setting);
                right(canvas, &format!("{value} >"), widget.rect, ACCENT);
            }
            Kind::Slider(j) => {
                let Some(setting) = open.and_then(|i| m::settings_of(m::Module::ALL[i]).get(j)) else {
                    continue;
                };
                let m::Kind::Number { min, max, .. } = setting.kind else {
                    continue;
                };
                let value = m::number(&get, setting.key, min);
                let track = slider_track(widget.rect);
                let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
                canvas.fill([track[0], track[1], track[2], 2.0], FIELD);
                canvas.fill([track[0], track[1], track[2] * fraction, 2.0], ACCENT);
                canvas.fill([track[0] + track[2] * fraction - 1.0, track[1] - 2.0, 2.0, 6.0], TEXT);
                left(canvas, setting.label, widget.rect, TEXT);
                right(canvas, &m::format_number(value), widget.rect, DIM);
            }
            Kind::Text(j) => {
                let Some(setting) = open.and_then(|i| m::settings_of(m::Module::ALL[i]).get(j)) else {
                    continue;
                };
                let editing = gui().edit == Some(j);
                let value = get(setting.key).unwrap_or_default();
                let field = [x + w * 0.4, y + 1.0, w * 0.6, h - 2.0];
                canvas.fill(field, FIELD);
                canvas.fill([field[0], field[1] + field[3] - 1.0, field[2], 1.0], if editing { ACCENT } else { OUTLINE });
                let shown = if value.is_empty() && !editing {
                    "type...".to_owned()
                } else {
                    format!("{value}{}", if editing { "_" } else { "" })
                };
                canvas.text(&shown, [field[0] + 3.0, field[1] + (field[3] - 9.0) / 2.0], if value.is_empty() { DIM } else { TEXT }, false);
                left(canvas, setting.label, widget.rect, TEXT);
            }
            Kind::Reset | Kind::PageUp | Kind::PageDown | Kind::Close => {
                canvas.fill(widget.rect, FIELD);
                canvas.fill([x, y, w, 1.0], OUTLINE);
                canvas.fill([x, y + h - 1.0, w, 1.0], OUTLINE);
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                let label = match widget.kind { Kind::Reset => "Reset", Kind::PageUp => "^", Kind::PageDown => "v", _ => "Close" };
                centered(canvas, label, widget.rect, TEXT);
            }
        }
    }
    // The open module's name and what it does, over its panel.
    if let Some(module) = open {
        let [x, y, pw, _] = panel_rect(size, module);
        centered(canvas, m::Module::ALL[module].label(), [x, y, pw, HEAD], ACCENT);
        for (i, line) in wrap(m::Module::ALL[module].info(), pw).iter().enumerate() {
            canvas.text(line, [x + PAD, y + HEAD + i as f32 * LINE], DIM, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(HashMap<String, String>);

    impl Store for Memory {
        fn get(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set(&mut self, key: &str, value: &str) {
            self.0.insert(key.to_owned(), value.to_owned());
        }
    }

    #[derive(Default)]
    struct Recorder {
        fills: usize,
        texts: Vec<String>,
    }

    impl Canvas for Recorder {
        fn fill(&mut self, _rect: [f32; 4], _argb: u32) {
            self.fills += 1;
        }
        fn text(&mut self, text: &str, _at: [f32; 2], _argb: u32, _shadow: bool) {
            self.texts.push(text.to_owned());
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * CHAR
        }
    }

    fn kind_at(size: [f32; 2], at: [f32; 2]) -> Option<Kind> {
        hit(size, at).map(|w| w.kind)
    }

    fn module_rect(size: [f32; 2], index: usize) -> [f32; 4] {
        widgets(size)
            .into_iter()
            .find(|w| w.kind == Kind::Module(index))
            .expect("the module is listed")
            .rect
    }

    #[test]
    fn every_module_is_in_exactly_one_category() {
        let mut seen = vec![0; CATEGORIES.len()];
        for module in m::Module::ALL {
            seen[module.category()] += 1;
        }
        assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
        assert_eq!(seen.iter().sum::<usize>(), m::Module::ALL.len());
        assert!(m::Module::ALL.iter().all(|module| !module.info().is_empty()));
    }

    #[test]
    fn windows_fit_the_screen() {
        reset();
        assert_eq!(columns([844.0, 390.0]).0, 7);
        assert_eq!(columns([633.0, 292.0]).0, 6);
        assert_eq!(columns([400.0, 250.0]).0, 4);
        assert_eq!(columns([200.0, 200.0]).0, 2);
        for size in [[844.0, 390.0], [633.0, 292.0], [400.0, 250.0], [200.0, 200.0]] {
            let (n, col) = columns(size);
            assert!(col <= MAX_COL && (n == 1 || col >= MIN_COL), "{size:?} {n} {col}");
        }
        for size in [[844.0, 390.0], [633.0, 292.0], [400.0, 250.0], [200.0, 200.0]] {
            let list = widgets(size);
            for widget in &list {
                assert!(widget.rect[0] >= 0.0 && widget.rect[1] >= 0.0);
                assert!(widget.rect[0] + widget.rect[2] <= size[0] + 0.01, "{widget:?}");
                assert!(widget.rect[1] + widget.rect[3] <= size[1] + 0.01, "{widget:?}");
            }
        }
    }

    #[test]
    fn a_click_toggles_and_the_gear_opens_settings() {
        reset();
        let size = [844.0, 390.0];
        let mut store = Memory::default();
        let fly = m::Module::ALL.iter().position(|module| *module == m::Module::Fly).unwrap();
        let rect = module_rect(size, fly);
        press(&mut store, size, [rect[0] + 10.0, rect[1] + 5.0], 0);
        assert_eq!(store.get("fly").as_deref(), Some("true"));
        press(&mut store, size, [rect[0] + 10.0, rect[1] + 5.0], 0);
        assert_eq!(store.get("fly").as_deref(), Some("false"));
        // A right click opens the panel, and the panel's own switch toggles the module.
        press(&mut store, size, [rect[0] + 10.0, rect[1] + 5.0], 1);
        assert_eq!(gui().open, Some(fly));
        let enable = widgets(size).into_iter().find(|w| w.kind == Kind::Enable).unwrap();
        press(&mut store, size, [enable.rect[0] + 5.0, enable.rect[1] + 5.0], 0);
        assert_eq!(store.get("fly").as_deref(), Some("true"));
        // A click beside the panel closes it.
        press(&mut store, size, [5.0, 5.0], 0);
        assert_eq!(gui().open, None);
    }

    #[test]
    fn the_panel_edits_the_settings() {
        reset();
        let size = [844.0, 390.0];
        let mut store = Memory::default();
        let aura = m::Module::ALL.iter().position(|module| *module == m::Module::KillAura).unwrap();
        gui().open = Some(aura);
        let find = |kind: Kind| widgets(size).into_iter().find(|w| w.kind == kind).unwrap().rect;
        // A toggle.
        let players = find(Kind::Toggle(1));
        press(&mut store, size, [players[0] + 5.0, players[1] + 5.0], 0);
        assert_eq!(store.get("ka-players").as_deref(), Some("false"));
        // A choice moves to its next option and wraps.
        let rotate = find(Kind::Choice(4));
        for expected in ["1", "2", "0"] {
            press(&mut store, size, [rotate[0] + 5.0, rotate[1] + 5.0], 0);
            assert_eq!(store.get("ka-rotate").as_deref(), Some(expected));
        }
        // A slider follows the pointer and snaps to its step.
        let range = find(Kind::Slider(0));
        let track = slider_track(range);
        press(&mut store, size, [track[0] + track[2] / 2.0, range[1] + 5.0], 0);
        assert_eq!(store.get("ka-range").as_deref(), Some("4"));
        drag(&mut store, size, [track[0] + track[2] + 50.0, range[1] + 5.0]);
        assert_eq!(store.get("ka-range").as_deref(), Some("6"));
        // Reset puts them all back.
        let reset_button = find(Kind::Reset);
        press(&mut store, size, [reset_button[0] + 5.0, reset_button[1] + 5.0], 0);
        assert_eq!(store.get("ka-range").as_deref(), Some("4.5"));
        assert_eq!(store.get("ka-players").as_deref(), Some("true"));
        assert_eq!(store.get("ka-rotate").as_deref(), Some("0"));
    }

    #[test]
    fn search_and_typing() {
        reset();
        let size = [633.0, 292.0];
        let mut store = Memory::default();
        let search = widgets(size).into_iter().find(|w| w.kind == Kind::Search).unwrap().rect;
        press(&mut store, size, [search[0] + 5.0, search[1] + 5.0], 0);
        assert!(gui().typing);
        for c in "fly".chars() {
            type_char(&mut store, c);
        }
        assert_eq!(gui().search, "fly");
        let found = modules_in(RESULTS, "fly");
        assert!(found.contains(&m::Module::ALL.iter().position(|module| *module == m::Module::Fly).unwrap()));
        assert!(found.len() < 5);
        // Escape leaves the box and is taken; with no box it is not, so the game closes the menu.
        assert!(press_key(&mut store, "key.keyboard.escape"));
        assert!(!gui().typing);
        assert!(!press_key(&mut store, "key.keyboard.escape"));
        // A text setting takes the keyboard instead.
        let search_module = m::Module::ALL.iter().position(|module| *module == m::Module::Search).unwrap();
        gui().open = Some(search_module);
        let field = widgets(size).into_iter().find(|w| w.kind == Kind::Text(0)).unwrap().rect;
        press(&mut store, size, [field[0] + 5.0, field[1] + 5.0], 0);
        for c in "glass".chars() {
            type_char(&mut store, c);
        }
        assert_eq!(store.get(m::SEARCH_KEY).as_deref(), Some("glass"));
        assert!(press_key(&mut store, "key.keyboard.backspace"));
        assert_eq!(store.get(m::SEARCH_KEY).as_deref(), Some("glas"));
    }

    #[test]
    fn the_wheel_scrolls_a_long_window_only() {
        reset();
        let size = [633.0, 200.0];
        let window = widgets(size).into_iter().find(|w| w.kind == Kind::Window(0)).unwrap().rect;
        // Combat has three modules: nothing to scroll.
        wheel(size, [window[0] + 5.0, window[1] + 30.0], -5.0);
        assert_eq!(gui().scroll[0], 0.0);
        // Render is long.
        let render = widgets(size).into_iter().find(|w| w.kind == Kind::Window(3)).unwrap().rect;
        wheel(size, [render[0] + 5.0, render[1] + 30.0], -5.0);
        assert!(gui().scroll[3] > 0.0);
        let limit = scroll_limit(size, 3, "");
        wheel(size, [render[0] + 5.0, render[1] + 30.0], -500.0);
        assert_eq!(gui().scroll[3], limit);
        wheel(size, [render[0] + 5.0, render[1] + 30.0], 500.0);
        assert_eq!(gui().scroll[3], 0.0);
    }

    #[test]
    fn tabs_move_the_windows_on_a_narrow_screen() {
        reset();
        let size = [400.0, 250.0];
        let hud = widgets(size).into_iter().find(|w| w.kind == Kind::Tab(6)).unwrap().rect;
        press(&mut Memory::default(), size, [hud[0] + 5.0, hud[1] + 5.0], 0);
        assert_eq!(gui().first, 3);
        let kinds: Vec<Kind> = widgets(size).into_iter().map(|w| w.kind).collect();
        assert!(kinds.contains(&Kind::Window(3)) && kinds.contains(&Kind::Window(6)));
        assert!(!kinds.contains(&Kind::Window(0)));
    }

    #[test]
    fn drawing_covers_every_widget() {
        reset();
        let size = [844.0, 390.0];
        let mut canvas = Recorder::default();
        render(&mut canvas, size, [10.0, 10.0], &Memory::default(), false);
        assert!(canvas.fills > 40);
        assert!(canvas.texts.iter().any(|t| t == "KillAura"));
        assert!(canvas.texts.iter().any(|t| t == "Search..."));
        let aura = m::Module::ALL.iter().position(|module| *module == m::Module::KillAura).unwrap();
        gui().open = Some(aura);
        render(&mut canvas, size, [10.0, 10.0], &Memory::default(), false);
        assert!(canvas.texts.iter().any(|t| t == "Enabled"));
        assert!(canvas.texts.iter().any(|t| t == "Range"));
    }

    #[test]
    fn wrap_breaks_on_words() {
        assert_eq!(wrap("one two three", 60.0), vec!["one two", "three"]);
        assert_eq!(wrap("", 60.0), Vec::<String>::new());
    }

    #[test]
    fn fullbright_and_close_are_asked_for_not_done() {
        reset();
        // Tall enough for the whole Render list, whose last row is Fullbright.
        let size = [844.0, 600.0];
        let mut store = Memory::default();
        let rect = module_rect(size, FULLBRIGHT);
        press(&mut store, size, [rect[0] + 5.0, rect[1] + 5.0], 0);
        assert!(gui().fullbright);
        gui().open = Some(0);
        let close = widgets(size).into_iter().find(|w| w.kind == Kind::Close).unwrap().rect;
        press(&mut store, size, [close[0] + 5.0, close[1] + 5.0], 0);
        assert!(gui().close);
    }
}
