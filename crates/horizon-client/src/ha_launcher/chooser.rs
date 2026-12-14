//! Explicit, scrollable selections. Values never cycle on repeated button taps.
use super::{
    Launcher,
    pages::{Action, button_rounded},
};
use crate::ha_launcher::catalog::RendererMode;
use crate::ha_launcher::client::android_display::DisplayOption;
use crate::ha_launcher::client::ui_theme::{Face, Ui, color::with_alpha};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Display(DisplayOption),
    DisplayHz,
    CacheBudget,
    WorkerLimit,
    Renderer,
    RenderScale,
    Profile,
    InputHost,
    UiScale,
    ControlProfile,
}
#[derive(Default)]
struct Frame {
    bounds: [f32; 4],
    offset: [f32; 2],
    screen: [f32; 2],
    size: Option<[f32; 2]>,
    resizing: bool,
    grab: Option<(u64, f32, f32)>,
    zoom: bool,
    amount: f32,
    tick: Option<std::time::Instant>,
    floating: bool,
    slide: f32,
}

impl Frame {
    fn layout(&mut self, width: f32, height: f32, floating: bool) {
        self.screen = [width, height];
        self.floating = floating;
        if !floating {
            self.bounds = [0., 0., width, height];
            self.grab = None;
            return;
        }
        let now = std::time::Instant::now();
        let dt = self.tick.replace(now).map_or(0., |last| now.duration_since(last).as_secs_f32());
        self.amount = if crate::ha_launcher::client::ui_theme::motion::reduced_motion() {
            if self.zoom { 1. } else { 0. }
        } else {
            (self.amount + dt * if self.zoom { 5. } else { -5. }).clamp(0., 1.)
        };
        let rest = 1. - horizon_theme::QUICK.ease(self.amount);
        let [w,h] = self.size.unwrap_or([width*0.72, height*0.82]);
        let mx = (width - w.clamp(500., width)) / 2.;
        let my = (height - h.clamp(330., height)) / 2.;
        self.offset[0] = self.offset[0].clamp(-mx, mx);
        self.offset[1] = self.offset[1].clamp(-my, my);
        self.bounds = [(mx + self.offset[0]) * rest, (my + self.offset[1]) * rest,
            width - 2. * mx * rest, height - 2. * my * rest];
    }
}

pub(super) struct Chooser {
    frame: Frame,
    pub(super) kind: Option<Kind>,
    pub(super) title: &'static str,
    help: &'static str,
    device: Option<String>,
    choices: Vec<(String, String, Action, bool)>,
    /// Starling: a Delete at the right of a choice (a profile's), by its index.
    deletes: Vec<Option<Action>>,
    pub scroll: f32,
}
impl Launcher {
    pub(super) fn open_chooser(&mut self, kind: Kind) {
        crate::ha_launcher::platform::hide();
        self.catalog.editing = None;
        let device = if matches!(kind, Kind::Renderer) {
            self.renderer.as_ref().map(|r| {
                format!(
                    "GPU: {} / {} {}",
                    r.info.name, r.info.driver, r.info.driver_info
                )
            })
        } else {
            None
        };
        let c = &self.catalog.config;
        let vi = self.language_profile.is_some_and(|v| v.1);
        let mut deletes = Vec::new();
        let (title, help, choices) = match kind {
            Kind::Display(option) => {
                let current = option.value(&c.game_settings(&self.home));
                (
                    option.name(),
                    "Saved for the selected game instance.",
                    (0..=option.max())
                        .map(|value| (
                            option.choice_name(value).into(),
                            String::new(),
                            Action::ChooseDisplay(option, value),
                            current == value,
                        ))
                        .collect(),
                )
            }
            Kind::CacheBudget => (
                "Reusable RAM cache",
                "Decoded sounds (80%) and empty mesh buffers (20%). Recreated at the same quality. Smaller budgets can increase CPU work. Not total RAM/VRAM. Applies on next Play.",
                [0, 16, 32, 64, 128, 256]
                    .into_iter()
                    .map(|mib| {
                        (
                            if mib == 0 {
                                "Engine default (80 MiB)".into()
                            } else {
                                format!("{mib} MiB")
                            },
                            String::new(),
                            Action::ChooseCacheBudget(mib),
                            c.cache_budget_mib == mib,
                        )
                    })
                    .collect(),
            ),
            Kind::WorkerLimit => (
                "Chunk worker limit",
                "Ceiling for generation and meshing workers, not all app threads. Lower values can reduce CPU contention but slow loading. Applies on next Play.",
                (0..=64u32)
                    .map(|limit| {
                        (
                            if limit == 0 {
                                "No additional limit".into()
                            } else {
                                format!("{limit} worker(s)")
                            },
                            String::new(),
                            Action::ChooseWorkerLimit(limit),
                            c.worker_limit == limit,
                        )
                    })
                    .collect(),
            ),
            Kind::DisplayHz => (
                "Display refresh rate",
                "An Android display preference, not a game FPS cap. Unsupported rates may be ignored.",
                crate::ha_launcher::device_preferences::DISPLAY_RATES
                    .into_iter()
                    .map(|hz| {
                        (
                            if hz == 0 {
                                "System default".into()
                            } else {
                                format!("{hz} Hz")
                            },
                            String::new(),
                            Action::ChooseDisplayHz(hz),
                            c.device.display_hz == hz,
                        )
                    })
                    .collect(),
            ),
            Kind::RenderScale => {
                let current = c.game_render_scale(&self.home).percent();
                let mut choices: Vec<_> = crate::ha_launcher::display::RenderScale::PRESETS
                    .into_iter()
                    .map(|percent| {
                        (
                            format!("{percent}%"),
                            if percent == 100 {
                                "Native resolution".into()
                            } else if percent > 100 {
                                "Higher 3D rendering resolution".into()
                            } else {
                                "Lower 3D rendering resolution".into()
                            },
                            Action::ChooseRenderScale(crate::ha_launcher::display::RenderScale::new(percent)),
                            current == percent,
                        )
                    })
                    .collect();
                choices.push((
                    "Custom percentage...".into(),
                    "Enter a value from 25 to 200".into(),
                    Action::Field("render_scale"),
                    false,
                ));
                (
                    "Client resolution",
                    "Small screens retain a usable menu size.",
                    choices,
                )
            }
            Kind::InputHost => (
                "Input mode",
                "Mouse mode uses a physical keyboard. Touch mode keeps the Android keyboard.",
                crate::ha_launcher::catalog::InputHost::ALL
                    .into_iter()
                    .map(|mode| {
                        (
                            mode.label().into(),
                            String::new(),
                            Action::ChooseInputHost(mode),
                            c.input_host == mode,
                        )
                    })
                    .collect(),
            ),
            Kind::Renderer => (
                "Rendering mode",
                "Uses the system GPU driver. Applies on the next game launch.",
                vec![
                    (
                        "OpenGL ES / experimental".into(),
                        "For older GPUs. Requires ES 3.0+ and sufficient driver limits.".into(),
                        Action::ChooseRenderer(RendererMode::OpenGl),
                        c.renderer == RendererMode::OpenGl,
                    ),
                    (
                        "Vulkan / GPU batching".into(),
                        "Optimized Vulkan pipeline with per-page draw batching and high-throughput chunk streaming.".into(),
                        Action::ChooseRenderer(RendererMode::Vulkan),
                        c.renderer == RendererMode::Vulkan,
                    ),
                    (
                        "Vulkan / compatibility".into(),
                        "Standard Vulkan rendering path with direct per-section draws."
                            .into(),
                        Action::ChooseRenderer(RendererMode::VulkanCompatibility),
                        c.renderer == RendererMode::VulkanCompatibility,
                    ),
                ],
            ),
            Kind::Profile => {
                let mut ids = vec![0, c.profile];
                ids.extend(
                    std::fs::read_dir(self.home.join("profiles"))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|e| e.path().is_dir())
                        .filter_map(|e| {
                            e.file_name()
                                .to_str()?
                                .strip_prefix("profile-")?
                                .parse::<u32>()
                                .ok()
                        }),
                );
                ids.sort_unstable();
                ids.dedup();
                let next = ids.last().copied().unwrap_or(0).checked_add(1);
                // Every profile but the game folder itself (0) can be deleted.
                deletes = ids
                    .iter()
                    .map(|&id| (id != 0).then_some(Action::DeleteProfile(id)))
                    .collect();
                let mut choices: Vec<_> = ids
                    .into_iter()
                    .map(|id| {
                        (
                            // As the Play page counts them: Profile 1 is the game folder (0).
                            format!("{} {}", if vi { "Hồ sơ" } else { "Profile" }, id + 1),
                            if id == 0 {
                                (if vi { "Hồ sơ mặc định" } else { "Default profile" }).into()
                            } else {
                                (if vi { "Thế giới, mod và tài nguyên riêng" } else { "Separate saves, mods and packs" }).into()
                            },
                            Action::ChooseProfile(id),
                            id == c.profile,
                        )
                    })
                    .collect();
                if let Some(id) = next {
                    choices.push((
                        (if vi { "+ Tạo hồ sơ" } else { "+ Create profile" }).into(),
                        format!("{} {}", if vi { "Tạo hồ sơ" } else { "Create Profile" }, id + 1),
                        Action::ChooseProfile(id),
                        false,
                    ));
                }
                (
                    if vi { "Hồ sơ Horizon" } else { "Choose profile" },
                    if vi { "Mỗi hồ sơ có cài đặt và thế giới riêng." } else { "Each profile keeps its own game settings and saves." },
                    choices,
                )
            }
            Kind::UiScale => (
                "Launcher UI scale",
                "Adapts the launcher to your phone's DPI. Increase or decrease if touch controls and text feel too small or too large.",
                [
                    (
                        0u32,
                        "Auto (Phone DPI)",
                        "Automatically matches your display's DPI density",
                    ),
                    (85, "85% (Compact)", "Fits more rows on screen"),
                    (100, "100% (Default DPI)", "Standard phone DPI scaling"),
                    (115, "115% (Large)", "Larger buttons, cards and text"),
                    (
                        130,
                        "130% (Extra Large)",
                        "Maximum touch comfort on high-DPI phones",
                    ),
                ]
                .into_iter()
                .map(|(pct, title, desc)| {
                    (
                        title.into(),
                        desc.into(),
                        Action::ChooseUiScale(pct),
                        c.ui_scale_percent == pct,
                    )
                })
                .collect(),
            ),
            Kind::ControlProfile => {
                let game_home = c.game_home(&self.home);
                let touch = crate::ha_launcher::client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                let style = touch.control_style;
                let presets = crate::ha_launcher::client::touch::Settings::list_presets(&game_home, style);
                let choices = presets
                    .into_iter()
                    .enumerate()
                    .map(|(idx, meta)| {
                        let active = touch.preset_id.eq_ignore_ascii_case(&meta.id);
                        let mut title = meta.name.clone();
                        if meta.is_default {
                            title.push_str("  [Protected Default]");
                        }
                        let sub = format!(
                            "{}  •  controls/{}/{}.json",
                            meta.description,
                            style.storage_subdir(),
                            meta.id
                        );
                        (title, sub, Action::ChooseControlProfile(idx as u32), active)
                    })
                    .collect();
                (
                    match style {
                        crate::ha_launcher::client::touch::ControlStyle::Mcpe => "MCPE Control Presets",
                        crate::ha_launcher::client::touch::ControlStyle::GoyControl => {
                            "GoyControl Control Presets"
                        }
                    },
                    match style {
                        crate::ha_launcher::client::touch::ControlStyle::Mcpe => {
                            "Independent MCPE presets stored in controls/mcpe/. Default is protected."
                        }
                        crate::ha_launcher::client::touch::ControlStyle::GoyControl => {
                            "Independent GoyControl presets stored in controls/goycontrol/. Default is protected."
                        }
                    },
                    choices,
                )
            }
        };
        self.chooser = Some(Chooser {
            title,
            help,
            choices,
            deletes,
            device,
            kind: Some(kind), frame: Frame::default(),
            scroll: 0.0,
        });
    }
}
impl Chooser {
    pub(super) fn runtimes(vi: bool) -> Self {
        use horizon_core::version as live;
        // Release metadata only. Never negotiate 778 or write worlds using 5136
        // with the 26.3 codec. https://github.com/misode/mcmeta/blob/26.4-summary/version.json
        let active = format!("Rust {} • {}", live::VERSION_ID, if vi { "Đang dùng" } else { "Active" });
        Self {
            title: "Starling • Rust Runtime",
            help: if vi { "Giao thức / Dữ liệu thế giới / Gói tài nguyên / Gói dữ liệu" }
                  else { "Protocol / World data / Resource pack / Data pack" },
            device: None,
            choices: vec![
                (active, format!("{} / {} / {}.{} / {}.{}", live::PROTOCOL_VERSION, live::DATA_VERSION,
                    live::RESOURCE_PACK_FORMAT.0, live::RESOURCE_PACK_FORMAT.1,
                    live::DATA_PACK_FORMAT.0, live::DATA_PACK_FORMAT.1), Action::Dismiss, true),
                ((if vi { "26.4 • Chưa hỗ trợ" } else { "26.4 • Unsupported" }).into(),
                    "778 / 5136 / 104.0 / 129.0".into(), Action::Dismiss, false),
            ],
            deletes: Vec::new(), scroll: 0., kind: None, frame: Frame::default(),
        }
    }

    pub(super) fn confirm_delete(name: String) -> Self {
        Self {
            title: "Remove add-on?",
            help: "Deletes only the selected file from this profile. This cannot be undone.",
            device: Some(name),
            choices: vec![
                (
                    "Remove".into(),
                    String::new(),
                    Action::ConfirmDeleteLocal,
                    false,
                ),
                ("Cancel".into(), String::new(), Action::Dismiss, true),
            ],
            deletes: Vec::new(),
            kind: None, frame: Frame::default(),
            scroll: 0.0,
        }
    }
    /// Starling: deleting profile `id` (its folder: worlds, mods, packs, settings) asks first;
    /// Cancel goes back to the profiles.
    pub(super) fn confirm_delete_profile(id: u32) -> Self {
        Self {
            title: "Delete profile?",
            help: "Deletes its worlds, mods, packs and settings. This cannot be undone.",
            device: Some(format!("Profile {}", id + 1)),
            choices: vec![
                (
                    "Delete".into(),
                    format!("Delete Profile {} for good", id + 1),
                    Action::ConfirmDeleteProfile(id),
                    false,
                ),
                (
                    "Cancel".into(),
                    "Back to the profiles".into(),
                    Action::Profile,
                    true,
                ),
            ],
            deletes: Vec::new(),
            kind: None, frame: Frame::default(),
            scroll: 0.0,
        }
    }
    pub(super) fn zoom(&mut self) {
        self.frame.zoom ^= true;
        self.frame.grab = None;
        self.frame.tick = Some(std::time::Instant::now());
    }
    pub(super) fn moving(&self) -> bool {
        self.frame.floating && (self.frame.grab.is_some() ||
            if self.frame.zoom { self.frame.amount < 1. } else { self.frame.amount > 0. })
    }
    pub(super) fn release(&mut self) { self.frame.grab = None; }
    pub(super) fn title_input(&mut self, id: u64, x: f32, y: f32, start: bool, end: bool) -> bool {
        let f = &mut self.frame;
        let [left, top, width, height] = f.bounds;
        if start && f.floating && !f.zoom && f.amount == 0. && f.grab.is_none()
            && (left+width-64. .. left+width-12.).contains(&x)
            && (top+height-64. .. top+height-12.).contains(&y) {
            f.resizing = true;
            f.grab = Some((id, x-width, y-height));
        }
        if start && f.floating && !f.zoom && f.amount == 0. && f.grab.is_none()
            && (left+16. .. left+width-176.).contains(&x)
            && (top+14. .. top+68.).contains(&y) {
            f.resizing = false;
            f.grab = Some((id, x-f.offset[0], y-f.offset[1]));
        }
        let Some((owner, dx, dy)) = f.grab else { return false; };
        if owner == id {
            if end { f.grab = None; } else if f.resizing {
                let [sw, sh] = f.screen;
                let w = (x-dx).clamp(500., (sw-left).max(500.));
                let h = (y-dy).clamp(330., (sh-top).max(330.));
                f.size = Some([w,h]);
                f.offset = [left-(sw-w)/2., top-(sh-h)/2.];
            } else { f.offset = [x-dx, y-dy]; }
        }
        true
    }
    pub(super) fn rail(&self) -> f32 {
        let [x, _, w, _] = self.frame.bounds;
        x + w - if self.frame.floating { 25. } else { 10. }
    }
    pub(super) fn navigation(&self) -> Vec<([f32; 4], Action)> {
        let [x,y,width,_] = self.frame.bounds;
        self.choices
            .iter()
            .enumerate()
            .map(|(i, (_, _, action, _))| {
                (
                    [
                        x + 32.0,
                        y + 132.0 + self.frame.slide + i as f32 * 84.0 - self.scroll,
                        width - 64.0,
                        76.0,
                    ],
                    *action,
                )
            })
            .collect()
    }
    pub(super) fn viewport(&self) -> [f32; 3] {
        let [_,y,_,height] = self.frame.bounds;
        [
            y + 132.0 + self.frame.slide,
            y + height - 94.0,
            (self.choices.len() as f32 * 84.0 - (height - 226.0 - self.frame.slide)).max(0.0),
        ]
    }
    pub fn draw(&mut self, ui: &mut Ui, targets: &mut Vec<([f32; 4], Action)>, modal_anim: f32, desktop: bool) {
        self.frame.layout(ui.w, ui.h, desktop && ui.w >= 560. && ui.h >= 330.);
        let [left, top_y, w, height] = self.frame.bounds;
        let h = top_y + height;
        let vietnamese = ui.launcher_vi;
        let theme = crate::ha_launcher::client::ui_theme::active_theme();
        let slide = (1.0 - modal_anim.clamp(0.0, 1.0)) * if desktop { 6. } else { 16. };
        self.frame.slide = slide;
        targets.clear();
        if desktop {
            use crate::ha_launcher::client::ui_theme::color::hex;
            ui.rounded(0., 0., ui.w, ui.h, 0., hex(0x060517, (165. * modal_anim) as u8));
            ui.rounded(left+16., top_y+14. + slide, w-32., height-30., 15., with_alpha(theme.surface, 0.96));
            ui.border(left+16., top_y+14. + slide, w-32., height-30., 15., theme.border);
            if self.frame.floating {
                if self.kind.is_some() {
                    button_rounded(ui, targets, [left+w-169., top_y+25.+slide, 42., 36.],
                        "_", Action::ParkWindow, false, 8.);
                }
                if !self.frame.zoom {
                    for n in 0..3 {
                        let len = 6. + n as f32 * 5.;
                        ui.rounded(left+w-29.-len, h-30.-n as f32*5., len, 2., 1., theme.text_muted);
                    }
                }
                button_rounded(ui, targets, [left+w-121., top_y+25.+slide, 42., 36.],
                    if self.frame.zoom { "↙" } else { "+" }, Action::WindowZoom, false, 8.);
            }
            button_rounded(ui, targets, [left+w-73., top_y+25.+slide, 42., 36.], "×", Action::Dismiss, false, 8.);
        } else {
            ui.draw_theme_background(0.0, 0.0, w, h, &theme);
        }
        let margin = if desktop { 213. } else { 64. };
        let title = ui.fit_text(Face::SemiBold, 24., self.title, (w-margin).max(60.));
        let help = ui.fit_text(Face::Regular, 14., self.help, w-64.);
        ui.text(
            Face::SemiBold,
            24.0,
            left + 32.0,
            top_y + 32.0 + slide,
            theme.text_primary,
            &title,
        );
        ui.text(
            Face::Regular,
            14.0,
            left + 32.0,
            top_y + 74.0 + slide,
            theme.text_muted,
            &help,
        );
        if let Some(device) = &self.device {
            ui.hint_line(left + 32.0, top_y + 100.0 + slide, w - 64.0, device, theme.accent);
        }
        let top = top_y + 132.0 + slide;
        let bottom = h - 94.0;
        self.scroll = self.scroll.clamp(
            0.0,
            (self.choices.len() as f32 * 84.0 - (bottom - top)).max(0.0),
        );
        ui.set_clip(Some([left, top, w, (bottom - top).max(1.0)]));
        for (i, (label, detail, action, selected)) in self.choices.iter().enumerate() {
            let y = top + i as f32 * 84.0 - self.scroll;
            if y + 76.0 < top || y > bottom {
                continue;
            }
            ui.rounded(
                left + 32.0,
                y,
                w - 64.0,
                74.0,
                10.0,
                if *selected {
                    theme.surface_selected
                } else {
                    theme.surface
                },
            );
            ui.stroke_rounded(
                left + 32.0,
                y,
                w - 64.0,
                74.0,
                10.0,
                if *selected { 1.6 } else { 1.0 },
                if *selected {
                    theme.accent
                } else {
                    theme.border
                },
            );
            ui.stroke_rounded(
                left + 48.0,
                y + 26.0,
                22.0,
                22.0,
                11.0,
                1.8,
                if *selected {
                    theme.accent
                } else {
                    theme.text_muted
                },
            );
            if *selected {
                ui.rounded(left + 53.0, y + 31.0, 12.0, 12.0, 6.0, theme.accent);
            }
            let reserve = if self.deletes.get(i).is_some_and(Option::is_some) { 240. } else { 132. };
            let label = ui.fit_text(Face::SemiBold, 17., label, (w-reserve).max(40.));
            let detail = ui.fit_text(Face::Regular, 13., detail, (w-reserve).max(40.));
            ui.text(
                Face::SemiBold,
                17.0,
                left + 84.0,
                y + 11.0,
                theme.text_primary,
                &label,
            );
            ui.text(
                Face::Regular,
                13.0,
                left + 84.0,
                y + 40.0,
                theme.text_muted,
                &detail,
            );
            if let Some(c) = ui.clip_rect([left + 32.0, y, w - 64.0, 74.0]) {
                targets.push((c, *action));
            }
            // After the card's own target: the last one under a finger wins.
            if let Some(delete) = self.deletes.get(i).copied().flatten() {
                let r = [left + w - 48.0 - 96.0, y + 17.0, 96.0, 40.0];
                ui.rounded(r[0], r[1], r[2], r[3], 10.0, with_alpha(theme.danger, 0.16));
                ui.border(r[0], r[1], r[2], r[3], 10.0, theme.danger);
                ui.centered_fit(Face::Medium, 14.0, r, theme.danger, if ui.launcher_vi { "Xóa" } else { "Delete" });
                if let Some(c) = ui.clip_rect(r) {
                    targets.push((c, delete));
                }
            }
        }
        ui.set_clip(None);
        button_rounded(
            ui,
            targets,
            [left + 32.0, h - 74.0, 160.0, 44.0],
            if vietnamese { "Hủy" } else { "Cancel" },
            Action::Dismiss,
            false,
            10.0,
        );
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn resize_anchors_top_left_and_ignores_second_finger() {
        let mut c = Chooser::runtimes(false);
        c.frame.layout(1000., 600., true);
        let [x,y,w,h] = c.frame.bounds;
        let (px,py) = (x+w-32., y+h-32.);
        assert!(c.title_input(1,px,py,true,false));
        assert!(c.title_input(2,0.,0.,false,true));
        assert!(c.title_input(1,px-100.,py-50.,false,false));
        assert!(c.title_input(1,px-100.,py-50.,false,true));
        c.frame.layout(1000., 600., true);
        for (got, expected) in c.frame.bounds.into_iter().zip([x,y,w-100.,h-50.]) {
            assert!((got-expected).abs() < 0.001);
        }
        assert!(!c.moving());
        c.frame.layout(390., 844., false);
        assert_eq!(c.frame.bounds, [0.,0.,390.,844.]);
    }
}
