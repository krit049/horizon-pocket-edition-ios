//! The Stats overlay's numbers from the game (horizon_client::stats_overlay), its panel over the
//! HUD, and the `perf` and `overlay` control commands.
use super::Game;
use horizon_client::{
    Result, graphics::Overlay, hud::HudBatch, stats_overlay::StatsView, system_stats::Sampler,
    ui_theme::Ui,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub(super) const HELP: &[&str] = &[
    "perf                           frames (1% low), CPU/GPU time, memory, chunks, meshing, draws, temperatures, throttling",
    "overlay off|fps|graph|stats    the performance overlay (stats: everything perf reports)",
];

/// How often the GPU allocator's report is taken: it walks every allocation.
const GPU_MEMORY_EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Perf {
    system: Sampler,
    #[cfg(target_os = "ios")]
    metal: MetalPanel,
    panel: Vec<(String, u32)>,
    sampled: Option<(Instant, u8)>,
    #[cfg(target_os = "ios")]
    cpu_sample: Option<(Instant, f64)>,
    /// The GPU allocator's (allocated, reserved) bytes, and when they were taken.
    gpu_memory: Option<(Option<u64>, Option<u64>, Instant)>,
}

impl Game<'_> {
    /// The last system sample (memory, temperatures, throttling), taken on the sampler's own
    /// thread: nothing else of the Stats overlay is gathered.
    pub(super) fn system_sample(&self) -> horizon_client::system_stats::SystemSample {
        self.stats_overlay.system.latest()
    }
    pub(super) fn stats_view(&mut self) -> StatsView {
        let now = Instant::now();
        if let Some(r) = &self.renderer
            && self
                .stats_overlay
                .gpu_memory
                .is_none_or(|(.., at)| now.duration_since(at) >= GPU_MEMORY_EVERY)
        {
            let report = r.device.generate_allocator_report();
            self.stats_overlay.gpu_memory = Some((
                report.as_ref().map(|m| m.total_allocated_bytes),
                report.as_ref().map(|m| m.total_reserved_bytes),
                now,
            ));
        }
        let (gpu_allocated, gpu_reserved) = self
            .stats_overlay
            .gpu_memory
            .map_or((None, None), |(a, r, _)| (a, r));
        let stages = self.streaming.stages();
        let stage = |name: &str| stages.iter().find(|(n, _)| *n == name).map_or(0, |s| s.1);
        StatsView {
            frames: self.frame_graph.summary(),
            system: self.stats_overlay.system.latest(),
            gpu_allocated,
            gpu_reserved,
            chunks: self.world.chunks.len(),
            meshed_sections: self.streaming.meshed_total,
            streaming_queue: stage("queued"),
            meshing: stage("meshing"),
            pending_uploads: self.pending_uploads.len(),
            draw_calls: self.renderer.as_ref().map_or(0, |r| r.section_draw_calls),
            drawn_sections: self.renderer.as_ref().map_or(0, |r| r.drawn_sections),
            render_distance: self.streaming.radius,
            backend: self
                .renderer
                .as_ref()
                .map_or_else(String::new, |r| format!("{:?}", r.info.backend)),
            gpu: self
                .renderer
                .as_ref()
                .map_or_else(String::new, |r| r.info.name.clone()),
        }
    }

    /// The Stats overlay's panel, when it is the chosen overlay.
    pub(super) fn draw_stats_overlay(&mut self, batch: &mut HudBatch) {
        if self.settings.horizon.overlay != Overlay::Stats {
            return;
        }
        // Avoid sorting 1,200 frame samples and formatting the HUD every frame.
        let mask = self.settings.horizon.stats_mask;
        let now = Instant::now();
        if self.stats_overlay.sampled.is_none_or(|(at, previous)| {
            previous != mask || now.duration_since(at) >= Duration::from_millis(250)
        }) {
            let lines = self.stats_view().selected_lines(mask);
            #[cfg(target_os = "ios")]
            let lines = {
                let mut panel = lines;
                let (cpu, cores) = horizon_gamecontroller::pocket::process_sample();
                if cpu >= 0.0 && cores > 0 {
                    if let Some((at, before)) = self.stats_overlay.cpu_sample.replace((now,cpu)) {
                        let elapsed = now.duration_since(at).as_secs_f64();
                        if mask & 2 != 0 && elapsed > 0.05 && cpu >= before {
                            let usage = (100.0 * (cpu-before) / elapsed / f64::from(cores)).min(100.);
                            panel.push((format!("CPU app {usage:.1}% · {cores} cores"), horizon_client::ui_theme::color::MUTED));
                        }
                    }
                }
                if mask & 1 != 0 {
                    panel.push((horizon_gamecontroller::pocket::hardware().into(), horizon_client::ui_theme::color::MUTED));
                    let key = horizon_gamecontroller::keyboard_connected();
                    let mouse = horizon_gamecontroller::mouse_connected();
                    let pads = horizon_gamecontroller::controllers().len();
                    if key || mouse || pads > 0 {
                        panel.push((format!("HID · Keyboard {} · Mouse {} · Pad {pads}", u8::from(key), u8::from(mouse)), horizon_client::ui_theme::color::MUTED));
                    }
                }
                panel
            };
            self.stats_overlay.panel = lines;
            self.stats_overlay.sampled = Some((now, mask));
        }
        let mut ui = Ui::new(&self.gui.atlas, batch, (-1.0, -1.0));
        StatsView::styled(&mut ui, &self.stats_overlay.panel, &self.settings.horizon.stats_style);
        ui.finish();
    }

    /// The three-finger tap: the Stats overlay on, or the overlay off.
    pub(super) fn toggle_stats_overlay(&mut self) {
        let overlay = &mut self.settings.horizon.overlay;
        *overlay = if *overlay == Overlay::Stats {
            Overlay::Off
        } else {
            Overlay::Stats
        };
    }

    pub(super) fn perf_command(&mut self, words: &[&str]) -> Result<Option<Value>> {
        match words.first().copied() {
            Some("perf") => Ok(Some(self.stats_view().json())),
            Some("overlay") => {
                let overlay = match words.get(1).copied() {
                    Some("off") => Overlay::Off,
                    Some("fps") => Overlay::Fps,
                    Some("graph") => Overlay::Graph,
                    Some("stats") => Overlay::Stats,
                    other => {
                        return Err(format!(
                            "overlay takes off, fps, graph or stats, not {}",
                            other.unwrap_or("nothing")
                        )
                        .into());
                    }
                };
                self.settings.horizon.overlay = overlay;
                Ok(Some(json!({ "ok": true, "overlay": words[1] })))
            }
            _ => Ok(None),
        }
    }
}

#[cfg(target_os = "ios")]
#[derive(Default)]
struct MetalPanel {
    last: Option<(Instant, u64, f64)>,
    rows: Vec<String>,
    gpu_sum: f64,
    gpu_count: u32,
    budget: f32,
}

#[cfg(target_os = "ios")]
impl Perf {
    pub(super) fn metal_gpu_samples(&mut self, times: &[f32]) {
        for &ms in times {
            if ms.is_finite() && ms > 0. {
                self.metal.gpu_sum += f64::from(ms);
                self.metal.gpu_count += 1;
            }
        }
    }
}

#[cfg(target_os = "ios")]
impl Game<'_> {
    pub(super) fn draw_metal_hud(&mut self, batch: &mut HudBatch) {
        use horizon_client::ui_theme::{Face, color::hex};
        use horizon_gamecontroller::pocket;
        let panel = &mut self.stats_overlay.metal;
        let now = Instant::now();
        if panel.last.is_none_or(|(at, ..)| now.duration_since(at) >= Duration::from_millis(500)) {
            let [allocated, footprint, thermal, hz, power] = pocket::metal_metrics();
            let (cpu, cores) = pocket::process_sample();
            let count = horizon_client_render::gfx::SURFACE_PRESENTS.load(std::sync::atomic::Ordering::Relaxed);
            let mut present = "--".to_owned();
            let mut load = "--".to_owned();
            if let Some((at, prev, before)) = panel.last.replace((now, count, cpu)) {
                let dt = now.duration_since(at).as_secs_f64();
                if dt <= 2. {
                    present = format!("{:.0}/s", count.wrapping_sub(prev) as f64 / dt);
                    if cores > 0 && before >= 0. && cpu >= before {
                        load = format!("{:.0}%", (100. * (cpu-before) / dt / f64::from(cores)).min(100.));
                    }
                }
            }
            let gpu = if panel.gpu_count > 0 {
                format!("{:.2}ms", panel.gpu_sum / f64::from(panel.gpu_count))
            } else { "--".into() };
            panel.gpu_count = 0;
            panel.gpu_sum = 0.;
            let mib = |n: u64| if n == u64::MAX { "--".into() } else { format!("{}", n >> 20) };
            let heat = match thermal { 0 => "Nominal", 1 => "Fair", 2 => "Serious", 3 => "Critical", _ => "--" };
            let display = if hz > 0 && hz <= 240 { format!("{hz}Hz max") } else { "--".into() };
            panel.budget = if hz > 0 && hz <= 240 { 1000. / hz as f32 } else { 0. };
            let rows = &mut panel.rows;
            rows.clear();
            if let Some(r) = &self.renderer {
                rows.push(format!("{:?} · {} · {display}", r.info.backend, r.info.name));
                let scale = self.frame_graph.dynamic_scale.unwrap_or(self.settings.horizon.resolution_scale);
                rows.push(format!("{}×{} · 3D {scale}% · RD {}",r.config.width,r.config.height,self.streaming.radius));
            }
            if let Some(f) = self.frame_graph.summary() {
                rows.push(format!("Engine {:.0} fps · Present {present}", f.fps));
                rows.push(format!("1% low {:.0} · Frame {:.2}ms", f.low_1pct_fps,f.frame_ms));
                rows.push(format!("CPU {:.2}ms · GPU {gpu}",f.cpu_ms));
            }
            rows.push(format!("App CPU {load} · RAM {} MiB",mib(footprint)));
            rows.push(format!("Metal {} MiB · {} draws",mib(allocated), self.renderer.as_ref().map_or(0, |r| r.section_draw_calls)));
            rows.push(format!("Thermal {heat}{}", if power == 1 { " · Low Power" } else { "" }));
        }
        let mut ui = Ui::new(&self.gui.atlas, batch, (-1.,-1.));
        let w = (ui.w-16.).clamp(80.,238.);
        let x = ui.w-w-8.;
        let y = 28.;
        let line = ((ui.h-y-48.) / panel.rows.len().max(1) as f32).clamp(9.,14.);
        let graph = y+9.+line*panel.rows.len() as f32;
        ui.rounded(x,y,w,graph-y+32.,9.,hex(0x080e18,222));
        for (i,text) in panel.rows.iter().enumerate() {
            let tint = if i==0 { 0x70dcff } else if text.contains("Critical") || text.contains("Serious") { 0xff9367 } else { 0xe6f0ff };
            let size = line*0.78;
            let width = ui.measure(Face::Mono, size, text).max(1.);
            let size = size * ((w - 16.) / width).min(1.);
            ui.text(Face::Mono,size,x+8.,y+5.+line*i as f32,hex(tint,255),text);
        }
        let step = (w-16.)/64.;
        let base = graph+24.;
        let scale = 24. / (panel.budget*2.).max(33.34);
        for (i,ms) in self.frame_graph.recent_ms().enumerate() {
            let height = (ms*scale).clamp(1.,24.);
            let tint = if panel.budget > 0. && ms > panel.budget*1.1 { 0xff9960 } else { 0x5cdeb8 };
            ui.fill(x+w-8.-step*(i+1) as f32,base-height,step*0.85,height,hex(tint,220));
        }
        if panel.budget > 0. { ui.fill(x+8.,base-panel.budget*scale,w-16.,1.,hex(0xffffff,155)); }
        ui.finish();
    }
}
