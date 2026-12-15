use super::*;

// Simple Icons 16.41.0 (CC0): 18x18 alpha masks. Coalesce adjacent pixels per row.
fn logo(ui: &mut Ui, x: f32, y: f32, mask: &[u8; 324]) {
    for (row, line) in mask.chunks_exact(18).enumerate() {
        let mut i = 0;
        while i < line.len() {
            let start = i;
            let alpha = line[i];
            while i < line.len() && line[i] == alpha { i += 1; }
            if alpha != 0 {
                ui.fill(x + start as f32, y + row as f32, (i-start) as f32, 1.,
                    crate::ha_launcher::client::hud::rgba(255,255,255,alpha));
            }
        }
    }
}

// Transparent avatar sprites: x, y, horizontal length, straight RGBA.
fn avatar(ui: &mut Ui, x: f32, y: f32, sprite: &[u8]) {
    for run in sprite.chunks_exact(7) {
        let tint = crate::ha_launcher::client::hud::rgba(run[3], run[4], run[5], run[6]);
        ui.fill(x + run[0] as f32, y + run[1] as f32, run[2] as f32, 1., tint);
    }
}

pub(super) fn draw(ui: &mut Ui, targets: &mut Vec<([f32;4], Action)>, [x,y,w,h]: [f32;4]) {
    let vi = ui.launcher_vi;
    let left = x + 22.;
    let width = w - 44.;
    let wide = width >= 500.;
    let top = y + 79.;
    let bottom = y + h - 48.;
    let split = width * 0.46;
    let device = horizon_gamecontroller::pocket::hardware().split(" (").next().unwrap_or_default();
    let os = horizon_gamecontroller::pocket::system_version();
    let author = if vi { "Tác giả bản fork: vetcuongje-boop" } else { "Fork by vetcuongje-boop" };
    if wide {
        let ax = left + width - ui.measure(Face::SemiBold,14.,author);
        ui.text(Face::SemiBold,14.,ax,y+20.,my3_accent(),author);
        targets.push(([ax,y+13.,left+width-ax,30.],Action::Credit("https://github.com/vetcuongje-boop")));
    }
    let info = format!("{device}  ·  {os}");
    let label = ui.fit_text(Face::Medium, 13., &info, if wide {width - 248.} else {width});
    let dx = if wide { left + width - ui.measure(Face::Medium,13.,&label) } else { left };
    ui.text(Face::Medium,13.,dx,if wide {y+49.} else {y+52.},my3_muted(),&label);
    ui.fill(left,top-7.,width,1.,my3_border());
    let sources = [
        ("Horizon PE · shopifygav222", "https://github.com/shopifygav222/horizon-pocket-edition-ios"),
        ("Starling · JuanLuci & Vasysik", "https://github.com/starling-client/starling"),
        ("Horizon · Ludovic Marie & contributors", "https://github.com/ludovic111/horizon"),
        ("horizon-iOS · meehandaniel4", "https://github.com/meehandaniel4/horizon-iOS"),
    ];
    let notes = if vi { ["Thư viện con trỏ PNG/GIF", "Chỉnh điểm bấm và vùng PRI/RMB", "Âm thanh và tốc độ chuyển trang"] }
        else { ["PNG/GIF cursor library", "Cursor hotspot and PRI/RMB areas", "Launcher sounds and transition speed"] };
    let columns = [(if vi {"CÓ GÌ MỚI"} else {"WHAT’S NEW"},left,split-10.),
                   (if vi {"NGUỒN FORK"} else {"UPSTREAM"},left+split,width-split)];
    let step = (bottom-top-20.)/4.;
    for (col,(title,cx,cw)) in columns.into_iter().enumerate() {
        ui.text(Face::SemiBold,11.,cx,top,my3_accent(),title);
        for i in 0..4 {
            let row = top+18.+step*i as f32;
            let text = if col == 1 {
                targets.push(([cx,row,cw,step],Action::Credit(sources[i].1)));
                format!("{}  ›", sources[i].0)
            } else if i == 0 {
                if wide { if vi { "•  Đổi giao diện sáng hoặc tối".to_owned() } else { "•  Light and dark themes".to_owned() } } else { author.to_owned() }
            } else { format!("•  {}",notes[i-1]) };
            let size = (step-3.).clamp(10.,13.);
            let fitted = ui.fit_text(Face::Regular,size,&text,cw);
            ui.text(Face::Regular,size,cx,row+(step-size)*0.5-1.,my3_text(),&fitted);
        }
    }
    let bw = (width-16.)/3.;
    for (i,(name,short,url,mask,sprite,bg)) in [
        ("TikTok · @lvc38_","TikTok","https://www.tiktok.com/@lvc38_",include_bytes!("tiktok.mask"),include_bytes!("tiktok.runs").as_slice(),[15,15,18]),
        ("GitHub · vetcuongje-boop","GitHub","https://github.com/vetcuongje-boop",include_bytes!("github.mask"),include_bytes!("github.runs").as_slice(),[36,41,47]),
        ("Discord · KtugPxjGf","Discord","https://discord.gg/KtugPxjGf",include_bytes!("discord.mask"),include_bytes!("discord.runs").as_slice(),[88,101,242]),
    ].into_iter().enumerate() {
        let bx = left+i as f32*(bw+8.);
        ui.rounded(bx,bottom,bw,36.,12.,my3_surface_high());
        ui.border(bx,bottom,bw,36.,12.,my3_border());
        ui.rounded(bx+6.,bottom+5.,26.,26.,13.,crate::ha_launcher::client::hud::rgba(bg[0],bg[1],bg[2],255));
        logo(ui,bx+10.,bottom+9.,mask);
        avatar(ui, bx + bw - 35., bottom + 4., sprite);
        if bw >= 105. {
            ui.centered_fit(Face::Medium,12.5,[bx+34.,bottom,bw-71.,36.],my3_text(),if bw>=222. {name} else {short});
        }
        targets.push(([bx,bottom,bw,36.],Action::Credit(url)));
    }
}
