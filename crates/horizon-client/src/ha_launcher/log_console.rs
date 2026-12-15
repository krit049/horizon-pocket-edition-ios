//! Local, bounded log viewer. Only refresh at the live edge; scrolling freezes the snapshot.
use super::*;
use std::{io::{Read, Seek, SeekFrom}, time::{Duration, Instant}};

#[derive(Default)]
pub(crate) struct Console {
    pub(crate) tab: usize,
    source: Vec<String>,
    warnings: bool,
    lines: Vec<String>,
    offset: f32,
    pending: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    checked: Option<Instant>,
    changed: Option<Instant>,
    tracing: bool,
}

fn tail(path: &std::path::Path) -> std::io::Result<Vec<String>> {
    let mut file = std::fs::File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(65536);
    // Inspect the preceding byte so a line starting exactly at the boundary survives.
    file.seek(SeekFrom::Start(start.saturating_sub(1)))?;
    let mut bytes = Vec::new();
    file.take(65536 + u64::from(start != 0)).read_to_end(&mut bytes)?;
    let complete = if start == 0 { &bytes[..] } else {
        bytes.iter().position(|&b| b == b'\n').map_or(&[][..], |i| &bytes[i + 1..])
    };
    let text = String::from_utf8_lossy(complete);
    let mut lines: Vec<_> = text.lines().rev().take(240)
        .map(|line| crate::ha_launcher::diagnostics::redact(line).chars().take(512).collect::<String>())
        .collect();
    lines.reverse();
    Ok(lines)
}

impl Console {
    pub(super) fn copy(&self) {
        if !self.lines.is_empty() { crate::ha_launcher::platform::clipboard_set(&self.lines.join("\n")); }
    }
    pub(super) fn filter(&mut self) {
        self.warnings = !self.warnings;
        self.update();
    }
    fn update(&mut self) {
        self.offset = 0.;
        self.lines = self.source.iter().filter(|line| {
            if !self.warnings { return true; }
            let upper = line.to_ascii_uppercase();
            ["WARN","ERROR","INVALID","NONFINITE","PANIC","FAILED","BAD_EXPRESSION","UNKNOWN_INPUT","DROPPED="]
                .iter().any(|w| upper.contains(*w))
        }).cloned().collect();
    }
    pub(crate) fn scroll(&mut self, delta: f32) {
        self.offset = (self.offset - delta).max(0.);
    }
    pub(super) fn select(&mut self, tab: usize, home: &std::path::Path) {
        *self = Self { tab, ..Self::default() };
        if tab == 3 {
            let dir = home.join("logs/FA");
            self.tracing = dir.is_dir() && !dir.join(".disabled").exists();
        }
    }
    pub(super) fn toggle(&mut self, home: &std::path::Path) -> std::io::Result<()> {
        let dir = home.join("logs/FA");
        std::fs::create_dir_all(&dir)?;
        let flag = dir.join(".disabled");
        if self.tracing { std::fs::write(flag, b"off")?; }
        else if flag.exists() { std::fs::remove_file(flag)?; }
        self.tracing = !self.tracing;
        Ok(())
    }
    fn poll(&mut self, home: &std::path::Path) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(lines) if self.offset == 0. && lines != self.source => {
                    self.source = lines;
                    self.update();
                    self.changed = Some(Instant::now());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                _ => {}
            }
            self.pending = None;
        }
        if self.offset > 0. || self.checked.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) { return; }
        self.checked = Some(Instant::now());
        let path = match self.tab {
            1 => horizon_client::logging::private_home().join("launcher/logs/latest.log"),
            2 => home.join("logs/latest.log"),
            3 => home.join("logs/FA/animation.log"),
            _ => return,
        };
        let (tx,rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        let _ = std::thread::Builder::new().name("launcher-log-tail".into()).spawn(move || {
            let _ = tx.send(tail(&path).unwrap_or_default());
        });
    }
}

impl Launcher {
    pub(super) fn draw_console(&mut self, ui: &mut Ui) {
        self.targets.clear();
        self.list_targets.clear();
        self.list_view = None;
        let (w,h,vi) = (ui.w,ui.h,ui.launcher_vi);
        let console = &mut self.console;
        console.poll(&self.catalog.config.game_home(&self.home));
        let t = self.anim.modal_anim;
        let y = 12. + (1.-t)*6.;
        ui.rounded(0.,0.,w,h,0.,color::hex(0x060417,(185.*t) as u8));
        ui.rounded(12.,y,w-24.,h-26.,14.,color::hex(0x121224,250));
        let step = (w-44.)/4.;
        let labels = if vi { ["Tổng quan","Launcher","Game","Hoạt ảnh"] } else { ["Summary","Launcher","Game","Animation"] };
        for (i,label) in labels.into_iter().enumerate() {
            button_rounded(ui,&mut self.targets,[22.+i as f32*step,y+8.,step-4.,34.],label,Action::LogTab(i),console.tab==i,8.);
        }
        let top = y+54.;
        let rows = ((h-top-74.)/17.).max(1.) as usize;
        console.offset = console.offset.min(17.*console.lines.len().saturating_sub(rows) as f32);
        let end = console.lines.len().saturating_sub((console.offset/17.).round() as usize);
        let shift = if desktop_home::still() { 0. } else { console.changed.map_or(0., |at| 6.*(1.-PC_POP.ease((at.elapsed().as_secs_f32()/PC_POP.secs()).min(1.)))) };
        if console.lines.is_empty() {
            let hint = if console.warnings { if vi {"Không có lỗi hoặc cảnh báo."} else {"No errors or warnings."} } else if console.tab == 3 { if vi { "Bật ghi, chơi rồi mở lại để xem hoạt ảnh." } else { "Enable trace, play, then reopen to inspect animations." } } else if vi { "Chưa có nhật ký. Chơi rồi mở lại để xem." } else { "No log yet. Play and reopen to inspect the session." };
            ui.centered_fit(Face::Regular,13.,[24.,top,w-48.,34.],my3_muted(),hint);
        }
        for (i,line) in console.lines[end.saturating_sub(rows)..end].iter().enumerate() {
            let tint = if line.contains("ERROR") || line.contains("INVALID") || line.contains("NONFINITE") { 0xff818e }
                else if line.contains("WARN") { 0xffcb80 } else { 0xc9d3f4 };
            let text = ui.fit_text(Face::Mono,11.5,line,w-58.);
            ui.text(Face::Mono,11.5,28.,top+i as f32*17.+shift,color::hex(tint,255),&text);
        }
        let bw = (w-44.)/if console.tab==3 {6.} else {5.};
        let bottom = h-59.;
        for (i,(label,action)) in [(if vi {"Đóng"} else {"Close"},Action::CloseDiagnosticsSummary),
            (if console.offset>0. {if vi {"Cuối"} else {"End"}} else {"Live"},Action::LogTab(console.tab)),
            (if vi {"Lỗi"} else {"Issues"},Action::FilterConsole),
            (if vi {"Chép"} else {"Copy"},Action::CopyConsole),
            ("ZIP",Action::ExportDiagnostics)].into_iter().enumerate() {
            button(ui,&mut self.targets,[22.+i as f32*bw,bottom,bw-4.,34.],label,action,i==2 && console.warnings);
        }
        if console.tab==3 {
            let label = match (vi,console.tracing) { (true,true)=>"Ghi: Bật",(true,false)=>"Ghi: Tắt",(false,true)=>"Trace: On",_=>"Trace: Off" };
            button(ui,&mut self.targets,[22.+5.*bw,bottom,bw-4.,34.],label,Action::TraceAnimation,console.tracing);
        }
    }
}

#[test]
fn bounded_tail_redacts_and_keeps_newest_lines() {
    let path = std::env::temp_dir().join(format!("starling-log-{}.txt", std::process::id()));
    let mut text = "x".repeat(70000);
    for i in 0..300 { text.push_str(&format!("\nframe={i}")); }
    text.push_str("\napi_key: example-secret\nhand=main\n");
    std::fs::write(&path,text).unwrap();
    let lines = tail(&path).unwrap();
    let _ = std::fs::remove_file(path);
    assert_eq!(lines.len(),240);
    assert_eq!(lines.last().unwrap(),"hand=main");
    assert!(!lines.iter().any(|s| s.contains("example-secret")));
}

#[test]
fn issues_filter_preserves_snapshot() {
    let mut console = Console { source: vec!["frame".into(), "warn: slow".into(), "ERROR".into(), "player BAD_EXPRESSION".into(), "UNKNOWN_INPUT".into()], ..Default::default() };
    console.filter();
    assert_eq!(console.lines, ["warn: slow", "ERROR", "player BAD_EXPRESSION", "UNKNOWN_INPUT"]);
    console.filter();
    assert_eq!(console.lines,console.source);
}
