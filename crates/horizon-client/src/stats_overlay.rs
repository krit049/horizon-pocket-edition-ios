//! The Stats overlay (Horizon's Overlay setting, `stats`): frames with the 1% low, CPU and GPU
//! time, the process's memory and the GPU's, chunks, meshing and draws, temperatures and
//! throttling, the render distance and the graphics backend, in a panel at the top left. The
//! same numbers are `horizon-ctl perf`'s reply.
use crate::{
    perf_overlay::FrameSummary,
    system_stats::{SystemSample, thermal_name},
    ui_theme::{Face, Ui, color},
};
use serde_json::{Value, json};

/// The game's side of the numbers, gathered each frame (game/perf.rs).
#[derive(Clone, Debug, Default)]
pub struct StatsView {
    pub frames: Option<FrameSummary>,
    pub system: SystemSample,
    /// Device memory the backend's allocator holds (Vulkan): allocated and reserved.
    pub gpu_allocated: Option<u64>,
    pub gpu_reserved: Option<u64>,
    pub chunks: usize,
    pub meshed_sections: u64,
    /// Columns waiting for a worker, and sections being meshed.
    pub streaming_queue: usize,
    pub meshing: usize,
    pub pending_uploads: usize,
    pub draw_calls: usize,
    pub drawn_sections: usize,
    pub render_distance: i32,
    pub backend: String,
    pub gpu: String,
}

const GOOD: u32 = color::hex(0x7ed69a, 255);
const FAIR: u32 = color::hex(0xf0c860, 255);
const BAD: u32 = color::hex(0xf06a5a, 255);

fn mb(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "-".into(), |b| format!("{}", b / (1024 * 1024)))
}

fn celsius(c: Option<f32>) -> String {
    c.map_or_else(|| "-".into(), |c| format!("{c:.0}°C"))
}

impl StatsView {
    /// The panel's lines and their colours.
    pub fn lines(&self) -> Vec<(String, u32)> {
        self.selected_lines(63)
    }

    pub fn selected_lines(&self, mask: u8) -> Vec<(String, u32)> {
        let s = &self.system;
        let mut lines = Vec::new();
        match self.frames {
            Some(f) => {
                let tint = if f.fps >= 55.0 {
                    GOOD
                } else if f.fps >= 30.0 {
                    FAIR
                } else {
                    BAD
                };
                lines.push((
                    format!(
                        "{:.0} fps   frame {:.1} ms   1% low {:.0} fps",
                        f.fps, f.frame_ms, f.low_1pct_fps
                    ),
                    tint,
                ));
                if mask & 2 != 0 {
                    lines.push((format!("CPU {:.2} ms   worst frame {:.1} ms", f.cpu_ms, f.worst_ms), color::text()));
                }
                if mask & 4 != 0 {
                    let gpu = if f.gpu_ms > 0.0 { format!("{:.2} ms", f.gpu_ms) } else { "-".into() };
                    lines.push((format!("GPU {gpu}"), color::text()));
                }
            }
            None => lines.push(("no frames yet".into(), color::MUTED)),
        }
        if mask & 1 != 0 {
            lines.push((
                format!(
                    "{} · {}   RD {}",
                    self.gpu, self.backend, self.render_distance
                ),
                color::MUTED,
            ));
        }
        if mask & 8 != 0 {
            lines.push((
                format!(
                    "RAM rss {} MB   pss {} MB   heap {} MB",
                    mb(s.rss_bytes),
                    mb(s.pss_bytes),
                    mb(s.heap_bytes)
                ),
                color::text(),
            ));
            lines.push((
                format!(
                    "GPU memory {} MB in use, {} MB reserved",
                    mb(self.gpu_allocated),
                    mb(self.gpu_reserved)
                ),
                color::text(),
            ));
            #[cfg(target_os = "ios")]
            lines.push((format!("RAM {} MiB   app headroom {} MiB",
                mb(crate::system_stats::device_ram()), mb(crate::system_stats::available_now())), color::text()));
        }
        if mask & 16 != 0 {
            lines.push((
                format!(
                    "chunks {}   meshed {}   queue {}   meshing {}   uploads {}",
                    self.chunks,
                    self.meshed_sections,
                    self.streaming_queue,
                    self.meshing,
                    self.pending_uploads
                ),
                color::text(),
            ));
            lines.push((
                format!(
                    "draw calls {} ({} sections)",
                    self.draw_calls, self.drawn_sections
                ),
                color::text(),
            ));
        }
        if mask & 32 != 0 {
            let clock = s
                .cpu_mhz
                .map_or_else(String::new, |[cur, max]| format!("   cpu {cur}/{max} MHz"));
            lines.push((
                format!(
                    "temp cpu {}  gpu {}  battery {}{clock}",
                    celsius(s.cpu_celsius),
                    celsius(s.gpu_celsius),
                    celsius(s.battery_celsius)
                ),
                color::text(),
            ));
            let thermal = match s.thermal_status {
                Some(status) => {
                    let headroom = s
                        .thermal_headroom
                        .map_or_else(String::new, |h| format!("   headroom {h:.2}"));
                    let tint = match status {
                        0 => GOOD,
                        1 | 2 => FAIR,
                        _ => BAD,
                    };
                    (format!("thermal {}{headroom}", thermal_name(status)), tint)
                }
                None => ("thermal -".into(), color::MUTED),
            };
            lines.push(thermal);
        }
        lines
    }

    /// The panel at the top left, under the other overlays.
    pub fn draw(&self, ui: &mut Ui) {
        Self::draw_lines(ui, &self.lines());
    }

    pub fn draw_lines(ui: &mut Ui, lines: &[(String, u32)]) {
        let (size, step, pad) = (10.0, 13.0, 6.0);
        let width = lines
            .iter()
            .map(|(l, _)| ui.measure(Face::Regular, size, l))
            .fold(0.0, f32::max)
            + 2.0 * pad;
        let height = lines.len() as f32 * step + 2.0 * pad - 3.0;
        ui.rounded(
            6.0,
            6.0,
            width,
            height,
            6.0,
            color::with_alpha(color::bg(), 0.72),
        );
        for (i, (line, tint)) in lines.iter().enumerate() {
            ui.text(
                Face::Regular,
                size,
                6.0 + pad,
                6.0 + pad + i as f32 * step,
                *tint,
                line,
            );
        }
    }

    pub fn styled(ui: &mut Ui, lines: &[(String, u32)], styles: &[[u8;7];7]) {
        fn group(line: &str) -> usize {
            match line.split_whitespace().next().unwrap_or("") {
                "CPU" => 1, "GPU" if !line.starts_with("GPU memory") => 2,
                "RAM" | "GPU" => 4, "chunks" | "draw" => 5, "temp" | "thermal" => 6,
                _ if line.contains(" fps ") || line == "no frames yet" => 0,
                _ => 3,
            }
        }
        fn paint(index: u8, default: u32) -> u32 {
            if index == 0 { return default; }
            color::hex([0,0xffffff,0x101218,0x68ef94,0x64caff,0xffd860,0xff6969,0xc79aff][index as usize],255)
        }
        let bucket = |g: usize| if styles[g][5] <= 100 { 9+g } else { styles[g][0] as usize };
        let mut totals = [0.0;16];
        for (line,_) in lines {
            let g = group(line);
            totals[bucket(g)] += styles[g][1] as f32 * 0.13 + 4.;
        }
        let mut offsets = [0.0;16];
        for (line,tint) in lines {
            let g = group(line);
            let [pos,scale,alpha,ink,bg,px,py] = styles[g];
            let i = bucket(g);
            let (fx,fy) = if i >= 9 { (px as f32/100.,py as f32/100.) }
                else { ((pos%3) as f32*0.5,(pos/3) as f32*0.5) };
            let size = scale as f32 * 0.1;
            let h = scale as f32 * 0.13 + 4.;
            let width = ui.measure(Face::Regular,size,line).max(1.);
            let size = size * ((ui.w-20.).max(1.) / width).min(1.);
            let w = ui.measure(Face::Regular,size,line)+10.;
            let x = 5. + (ui.w-w-10.).max(0.) * fx;
            let y = 5. + (ui.h-totals[i]-10.).max(0.) * fy + offsets[i];
            offsets[i] += h;
            ui.rounded(x,y,w,h,3.,color::with_alpha(paint(bg,color::bg()),alpha as f32/100.));
            ui.text(Face::Regular,size,x+5.,y+2.,paint(ink,*tint),line);
        }
    }

    /// `horizon-ctl perf`.
    pub fn json(&self) -> Value {
        let s = &self.system;
        json!({
            "fps": self.frames.map(|f| f.fps),
            "frame_ms": self.frames.map(|f| f.frame_ms),
            "worst_ms": self.frames.map(|f| f.worst_ms),
            "low_1pct_fps": self.frames.map(|f| f.low_1pct_fps),
            "cpu_ms": self.frames.map(|f| f.cpu_ms),
            "gpu_ms": self.frames.map(|f| f.gpu_ms),
            "memory": {
                "rss_bytes": s.rss_bytes,
                "pss_bytes": s.pss_bytes,
                "heap_bytes": s.heap_bytes,
                "gpu_allocated_bytes": self.gpu_allocated,
                "gpu_reserved_bytes": self.gpu_reserved,
            },
            "world": {
                "chunks": self.chunks,
                "meshed_sections": self.meshed_sections,
                "streaming_queue": self.streaming_queue,
                "meshing": self.meshing,
                "pending_uploads": self.pending_uploads,
                "draw_calls": self.draw_calls,
                "drawn_sections": self.drawn_sections,
                "render_distance": self.render_distance,
            },
            "thermal": {
                "status": s.thermal_status.map(thermal_name),
                "headroom": s.thermal_headroom,
                "cpu_celsius": s.cpu_celsius,
                "gpu_celsius": s.gpu_celsius,
                "battery_celsius": s.battery_celsius,
                "cpu_mhz": s.cpu_mhz,
            },
            "backend": self.backend,
            "gpu": self.gpu,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_numbers_read_as_dashes_and_known_ones_in_units() {
        let mut view = StatsView {
            render_distance: 8,
            backend: "Vulkan".into(),
            gpu: "Adreno (TM) 740".into(),
            ..Default::default()
        };
        let lines = view.lines();
        assert_eq!(lines[0].0, "no frames yet");
        assert!(
            lines
                .iter()
                .any(|(l, _)| l == "RAM rss - MB   pss - MB   heap - MB")
        );
        assert!(lines.iter().any(|(l, _)| l == "thermal -"));
        view.frames = Some(FrameSummary {
            fps: 59.6,
            frame_ms: 16.8,
            worst_ms: 40.2,
            low_1pct_fps: 31.0,
            cpu_ms: 4.9,
            gpu_ms: 11.7,
        });
        view.system = SystemSample {
            rss_bytes: Some(828 * 1024 * 1024),
            thermal_status: Some(2),
            thermal_headroom: Some(0.81),
            cpu_celsius: Some(54.4),
            cpu_mhz: Some([864, 3187]),
            ..Default::default()
        };
        let lines = view.lines();
        assert_eq!(
            lines[0],
            ("60 fps   frame 16.8 ms   1% low 31 fps".into(), GOOD)
        );
        assert!(lines.iter().any(|(l, _)| l.starts_with("RAM rss 828 MB")));
        assert!(
            lines
                .iter()
                .any(|(l, _)| l == "temp cpu 54°C  gpu -  battery -   cpu 864/3187 MHz")
        );
        assert!(lines.contains(&("thermal moderate   headroom 0.81".into(), FAIR)));
        assert_eq!(view.selected_lines(0).len(), 1);
        assert!(view.selected_lines(1).iter().any(|(line, _)| line.contains("Adreno")));
        assert_eq!(view.selected_lines(2)[1].0, "CPU 4.90 ms   worst frame 40.2 ms");
        assert_eq!(view.selected_lines(4)[1].0, "GPU 11.70 ms");
        let json = view.json();
        assert_eq!(json["thermal"]["status"], "moderate");
        assert_eq!(json["world"]["render_distance"], 8);
    }
}
