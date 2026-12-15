//! In-game AI control panel (iOS): floating button + collapsible panel.

use super::{Game, Screen};
use horizon_client::hud::{HudBatch, rgba};

const PANEL_W: f32 = 280.0;
const PANEL_H: f32 = 220.0;
const BTN_H: f32 = 24.0;
const PAD: f32 = 8.0;

fn contains(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
    x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
}

impl Game<'_> {
    pub(super) fn ai_panel_enabled(&self) -> bool {
        #[cfg(target_os = "ios")]
        {
            crate::ha_launcher::SHOW_AI.load(std::sync::atomic::Ordering::Relaxed)
                && crate::ios::ai_control().is_some()
        }
        #[cfg(not(target_os = "ios"))]
        {
            false
        }
    }

    pub(super) fn ai_panel_typing(&self) -> bool {
        self.ai_panel_enabled() && self.ai_panel.open
            && !self.ai_panel.collapsed
            && (self.ai_panel.focus_goal || self.ai_panel.focus_json)
    }

    pub(super) fn ai_panel_type_text(&mut self, text: &str) {
        if !self.ai_panel_typing() {
            return;
        }
        let target = if self.ai_panel.focus_json {
            &mut self.ai_panel.json
        } else {
            &mut self.ai_panel.goal
        };
        for c in text.chars() {
            if !c.is_control() {
                target.push(c);
            }
        }
    }

    pub(super) fn ai_panel_backspace(&mut self) {
        if !self.ai_panel_typing() {
            return;
        }
        let target = if self.ai_panel.focus_json {
            &mut self.ai_panel.json
        } else {
            &mut self.ai_panel.goal
        };
        target.pop();
    }

    pub(super) fn ai_panel_handle_key_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        if !self.ai_panel_typing() {
            return false;
        }
        if let winit::event::WindowEvent::KeyboardInput { event, .. } = event {
            if event.state != winit::event::ElementState::Pressed {
                return true;
            }
            match event.physical_key {
                winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Backspace) => {
                    self.ai_panel_backspace();
                    return true;
                }
                winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape)
                | winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Enter)
                | winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::NumpadEnter) => {
                    self.ai_panel.focus_goal = false;
                    self.ai_panel.focus_json = false;
                    return true;
                }
                _ => {
                    // While typing in the panel, swallow game keybinds.
                    return true;
                }
            }
        }
        false
    }

    pub(in crate::game) fn ai_panel_button_rect(batch: &HudBatch) -> (f32, f32, f32, f32) {
        // Keep clear of the title/menu bar's Back button and FPS overlay at the top-right.
        // The left gutter below the top bar is free on the iOS world list and in-game HUD.
        let w = 42.0;
        let h = 24.0;
        let x = 8.0;
        let y = 72.0;
        (x, y, w, h)
    }

    fn ai_panel_rect(batch: &HudBatch) -> (f32, f32, f32, f32) {
        let x = (batch.width - PANEL_W - 8.0).max(8.0);
        let y = 36.0;
        (x, y, PANEL_W, PANEL_H.min((batch.height - 44.0).max(120.0)))
    }

    fn sync_ai_panel_runtime(&mut self) {
        #[cfg(target_os = "ios")]
        {
            let Some(hook) = crate::ios::ai_control() else {
                return;
            };
            let status = (hook.status_json)();
            let log = (hook.log_text)();
            self.ai_panel.log = log;
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&status) {
                let running = v.get("running").and_then(|x| x.as_bool()).unwrap_or(false);
                let status_line = v.get("status").and_then(|x| x.as_str()).unwrap_or("Idle");
                let step = v.get("step").and_then(|x| x.as_u64()).unwrap_or(0);
                let err = v.get("last_error").and_then(|x| x.as_str()).unwrap_or("");
                let mut line = status_line.to_owned();
                if running && step > 0 {
                    line = format!("{line} (step {step})");
                }
                if !err.is_empty() {
                    line = format!("{line} | {err}");
                }
                self.ai_panel.status = line;
            }
        }
    }

    pub(super) fn draw_ai_control_panel(&mut self, batch: &mut HudBatch) {
        if !self.ai_panel_enabled() {
            return;
        }
        // Only show in-game (playing) or when already open.
        let in_game = matches!(self.screen, Screen::Playing | Screen::Paused);
        if !in_game && !self.ai_panel.open {
            return;
        }

        let (bx, by, bw, bh) = Self::ai_panel_button_rect(batch);
        // Button
        let button_bg = if self.ai_panel.open {
            rgba(70, 120, 70, 220)
        } else {
            rgba(30, 30, 30, 180)
        };
        batch.fill(&self.gui.atlas, bx, by, bw, bh, button_bg);
        batch.text(&self.gui.atlas, "AI", bx + 12.0, by + 8.0, 0xFFFFFFFF, true);

        if !self.ai_panel.open {
            return;
        }

        self.sync_ai_panel_runtime();
        let vi = horizon_client::lang::code() == "vi_vn";

        let (px, py, pw, ph) = Self::ai_panel_rect(batch);
        let panel_h = if self.ai_panel.collapsed { 44.0 } else { ph };
        // Panel background
        batch.fill(&self.gui.atlas, px, py, pw, panel_h, rgba(0, 0, 0, 170));

        // Title row
        batch.text(
            &self.gui.atlas,
            if vi { "Điều khiển AI" } else { "AI Control" },
            px + PAD,
            py + 6.0,
            0xFFFFFFFF,
            true,
        );
        // Collapse/expand button
        let cbx = px + pw - 54.0;
        let cby = py + 4.0;
        batch.fill(&self.gui.atlas, cbx, cby, 22.0, 18.0, rgba(60, 60, 60, 220));
        batch.text(
            &self.gui.atlas,
            if self.ai_panel.collapsed { "+" } else { "-" },
            cbx + 7.0,
            cby + 5.0,
            0xFFFFFFFF,
            true,
        );
        // Close
        let xbx = px + pw - 28.0;
        batch.fill(&self.gui.atlas, xbx, cby, 22.0, 18.0, rgba(90, 40, 40, 220));
        batch.text(&self.gui.atlas, "X", xbx + 7.0, cby + 5.0, 0xFFFFFFFF, true);

        if self.ai_panel.collapsed {
            let status = if self.ai_panel.status.is_empty() {
                "Idle"
            } else {
                &self.ai_panel.status
            };
            batch.text(
                &self.gui.atlas,
                &truncate(status, 36),
                px + PAD,
                py + 26.0,
                0xFFB0B0B0,
                true,
            );
            return;
        }

        // Status
        let status = if self.ai_panel.status.is_empty() {
            "Idle"
        } else {
            &self.ai_panel.status
        };
        batch.text(
            &self.gui.atlas,
            &truncate(status, 38),
            px + PAD,
            py + 24.0,
            0xFFB0FFB0,
            true,
        );

        // Goal input label + box
        let gy = py + 40.0;
        batch.text(&self.gui.atlas, if vi { "Mục tiêu:" } else { "Goal:" }, px + PAD, gy, 0xFFA0A0A0, true);
        let gx = px + PAD + 34.0;
        let gw = pw - PAD * 2.0 - 34.0;
        let goal_bg = if self.ai_panel.focus_goal {
            rgba(60, 60, 90, 230)
        } else {
            rgba(35, 35, 35, 230)
        };
        batch.fill(&self.gui.atlas, gx, gy - 2.0, gw, 16.0, goal_bg);
        let goal_text = if self.ai_panel.goal.is_empty() && !self.ai_panel.focus_goal {
            "/ask · /offline · /hybrid"
        } else {
            &self.ai_panel.goal
        };
        let goal_color = if self.ai_panel.goal.is_empty() && !self.ai_panel.focus_goal {
            0xFF888888
        } else {
            0xFFFFFFFF
        };
        batch.text(
            &self.gui.atlas,
            &truncate(goal_text, 28),
            gx + 3.0,
            gy + 2.0,
            goal_color,
            true,
        );

        // JSON input
        let jy = gy + 20.0;
        batch.text(&self.gui.atlas, "JSON:", px + PAD, jy, 0xFFA0A0A0, true);
        let jx = px + PAD + 34.0;
        let jw = pw - PAD * 2.0 - 34.0;
        let json_bg = if self.ai_panel.focus_json {
            rgba(60, 60, 90, 230)
        } else {
            rgba(35, 35, 35, 230)
        };
        batch.fill(&self.gui.atlas, jx, jy - 2.0, jw, 16.0, json_bg);
        let json_text = if self.ai_panel.json.is_empty() && !self.ai_panel.focus_json {
            "{\"commands\":[...],\"done\":false}"
        } else {
            &self.ai_panel.json
        };
        let json_color = if self.ai_panel.json.is_empty() && !self.ai_panel.focus_json {
            0xFF888888
        } else {
            0xFFFFFFFF
        };
        batch.text(
            &self.gui.atlas,
            &truncate(json_text, 28),
            jx + 3.0,
            jy + 2.0,
            json_color,
            true,
        );

        // Buttons: Start / STOP / Run JSON / Settings
        let by2 = jy + 22.0;
        let bw2 = 58.0;
        draw_panel_button(
            batch,
            &self.gui.atlas,
            px + PAD,
            by2,
            bw2,
            BTN_H,
            if vi { "Bắt đầu" } else { "Start" },
            rgba(50, 100, 50, 230),
        );
        draw_panel_button(
            batch,
            &self.gui.atlas,
            px + PAD + 62.0,
            by2,
            bw2,
            BTN_H,
            if vi { "DỪNG" } else { "STOP" },
            rgba(160, 40, 40, 240),
        );
        draw_panel_button(
            batch,
            &self.gui.atlas,
            px + PAD + 124.0,
            by2,
            70.0,
            BTN_H,
            if vi { "Chạy JSON" } else { "Run JSON" },
            rgba(70, 70, 110, 230),
        );
        draw_panel_button(
            batch,
            &self.gui.atlas,
            px + PAD + 198.0,
            by2,
            64.0,
            BTN_H,
            if vi { "Cài đặt" } else { "Settings" },
            rgba(70, 70, 70, 230),
        );

        // Log
        let ly = by2 + 30.0;
        batch.text(&self.gui.atlas, if vi { "Nhật ký:" } else { "Log:" }, px + PAD, ly, 0xFFA0A0A0, true);
        let log_y = ly + 12.0;
        let max_lines = ((panel_h - (log_y - py) - 6.0) / 10.0).floor().max(1.0) as usize;
        if self.ai_panel.status == "Chat" {
            let chars: Vec<_> = self.ai_panel.log.replace('\n', " ").chars().collect();
            let pages = chars.len().div_ceil(38 * max_lines).max(1);
            let page = self.ai_panel.answer_page % pages;
            self.ai_panel.answer_page = page;
            batch.text(&self.gui.atlas, &format!("<  {} / {}  >",page+1,pages),px+155.,ly,0xFF88DDFF,true);
            for (i,line) in chars.chunks(38).skip(page*max_lines).take(max_lines).enumerate() {
                batch.text(&self.gui.atlas,&line.iter().collect::<String>(),px+PAD,log_y+i as f32*10.,0xFFEEEEEE,true);
            }
            return;
        }
        let lines: Vec<&str> = self.ai_panel.log.lines().rev().take(max_lines).collect();
        for (i, line) in lines.into_iter().rev().enumerate() {
            batch.text(
                &self.gui.atlas,
                &truncate(line, 40),
                px + PAD,
                log_y + (i as f32) * 10.0,
                0xFFCCCCCC,
                true,
            );
        }
    }

    /// Handles a click at (x,y) while playing/not-captured. Returns true if consumed.
    pub(super) fn ai_panel_click(&mut self, x: f32, y: f32, batch_w: f32, batch_h: f32) -> bool {
        if !self.ai_panel_enabled() {
            return false;
        }
        let batch = HudBatch::new(
            [batch_w as u32, batch_h as u32],
            self.settings.gui_scale_inputs(),
        );
        let (bx, by, bw, bh) = Self::ai_panel_button_rect(&batch);
        if contains(x, y, bx, by, bw, bh) {
            self.ai_panel.open = !self.ai_panel.open;
            if !self.ai_panel.open {
                self.ai_panel.focus_goal = false;
                self.ai_panel.focus_json = false;
            }
            return true;
        }
        if !self.ai_panel.open {
            return false;
        }
        let (px, py, pw, ph) = Self::ai_panel_rect(&batch);
        let panel_h = if self.ai_panel.collapsed { 44.0 } else { ph };
        if !contains(x, y, px, py, pw, panel_h) {
            // click outside panel: don't consume (let game capture)
            return false;
        }

        // Collapse
        let cbx = px + pw - 54.0;
        let cby = py + 4.0;
        if contains(x, y, cbx, cby, 22.0, 18.0) {
            self.ai_panel.collapsed = !self.ai_panel.collapsed;
            return true;
        }
        // Close
        let xbx = px + pw - 28.0;
        if contains(x, y, xbx, cby, 22.0, 18.0) {
            self.ai_panel.open = false;
            self.ai_panel.focus_goal = false;
            self.ai_panel.focus_json = false;
            return true;
        }
        if self.ai_panel.collapsed {
            return true;
        }

        // Goal input
        let gy = py + 40.0;
        let gx = px + PAD + 34.0;
        let gw = pw - PAD * 2.0 - 34.0;
        if contains(x, y, gx, gy - 2.0, gw, 16.0) {
            self.ai_panel.focus_goal = true;
            self.ai_panel.focus_json = false;
            #[cfg(target_os = "ios")]
            self.touch_request_keyboard();
            return true;
        }
        let jy = gy + 20.0;
        let jx = px + PAD + 34.0;
        let jw = pw - PAD * 2.0 - 34.0;
        if contains(x, y, jx, jy - 2.0, jw, 16.0) {
            self.ai_panel.focus_json = true;
            self.ai_panel.focus_goal = false;
            #[cfg(target_os = "ios")]
            self.touch_request_keyboard();
            return true;
        }

        // Buttons
        let by2 = jy + 22.0;
        let bw2 = 58.0;
        if contains(x, y, px + PAD, by2, bw2, BTN_H) {
            self.ai_panel_start_goal();
            return true;
        }
        if contains(x, y, px + PAD + 62.0, by2, bw2, BTN_H) {
            self.ai_panel_stop();
            return true;
        }
        if contains(x, y, px + PAD + 124.0, by2, 70.0, BTN_H) {
            self.ai_panel_run_json();
            return true;
        }
        if contains(x, y, px + PAD + 198.0, by2, 64.0, BTN_H) {
            self.ai_panel_open_settings();
            return true;
        }

        if self.ai_panel.status == "Chat" && y >= by2+28. {
            if x < px+pw*0.5 { self.ai_panel.answer_page = self.ai_panel.answer_page.saturating_sub(1); }
            else { self.ai_panel.answer_page = self.ai_panel.answer_page.saturating_add(1); }
        }
        // Clicked inside panel but not on a control: consume.
        self.ai_panel.focus_goal = false;
        self.ai_panel.focus_json = false;
        true
    }

    fn ai_panel_start_goal(&mut self) {
        #[cfg(target_os = "ios")]
        {
            let Some(hook) = crate::ios::ai_control() else {
                return;
            };
            let goal = self.ai_panel.goal.trim().to_owned();
            if goal.is_empty() {
                self.ai_panel.status = "Goal is empty.".to_owned();
                return;
            }
            self.ai_panel.answer_page = 0;
            match (hook.start_goal)(goal) {
                Ok(()) => self.ai_panel.status = "Starting...".to_owned(),
                Err(e) => self.ai_panel.status = format!("Error: {e}"),
            }
        }
    }

    fn ai_panel_stop(&mut self) {
        #[cfg(target_os = "ios")]
        {
            let Some(hook) = crate::ios::ai_control() else {
                return;
            };
            (hook.stop)();
            self.ai_panel.status = "Stopping...".to_owned();
        }
    }

    fn ai_panel_run_json(&mut self) {
        #[cfg(target_os = "ios")]
        {
            let Some(hook) = crate::ios::ai_control() else {
                return;
            };
            let json = self.ai_panel.json.trim().to_owned();
            if json.is_empty() {
                self.ai_panel.status = "JSON is empty.".to_owned();
                return;
            }
            match (hook.start_json)(json) {
                Ok(()) => self.ai_panel.status = "Running JSON...".to_owned(),
                Err(e) => self.ai_panel.status = format!("Error: {e}"),
            }
        }
    }

    fn ai_panel_open_settings(&mut self) {
        self.open_options_at(false, horizon_client::options_ui::Page::AiControl);
        self.ai_panel.open = false;
        self.ai_panel.focus_goal = false;
        self.ai_panel.focus_json = false;
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push_str("...");
        out
    }
}

fn draw_panel_button(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    bg: u32,
) {
    batch.fill(atlas, x, y, w, h, bg);
    batch.text(atlas, label, x + 4.0, y + 7.0, 0xFFFFFFFF, true);
}
