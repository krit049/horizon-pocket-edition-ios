//! Glass home adapted to the phone renderer. Coordinates and tap areas are in dp.
use super::*;
use crate::ha_launcher::client::ui_theme::{GradientDirection, color::hex};
use horizon_theme::night::NIGHT;

pub(super) fn still() -> bool {
    use crate::ha_launcher::client::ui_theme::motion;
    motion::reduced_motion() || motion::launcher_animations_disabled()
}

// Run-length skyline art from launcher/src/sky.rs, scaled for landscape phones.
struct Skyline {
    runs: &'static [(usize, usize)],
    props: &'static [(usize, &'static [&'static str])],
    rows: usize,
}

const TREE: &[&str] = &[".###.", "#####", "#####", ".###.", "..#..", "..#.."];
const PINE: &[&str] = &["..#..", ".###.", "..#..", ".###.", "#####", "..#.."];
const POST: &[&str] = &[".#.", "###", ".#.", ".#.", ".#."];
const TOWER: &[&str] = &["#.#", "###", "###", "###", "###", "###", "###"];

const FAR: Skyline = Skyline {
    runs: &[
        (18, 8),
        (10, 10),
        (6, 13),
        (14, 11),
        (22, 9),
        (8, 12),
        (12, 14),
        (16, 11),
        (20, 8),
        (10, 10),
        (14, 12),
        (24, 9),
        (12, 11),
        (18, 8),
    ],
    props: &[(32, TOWER), (118, PINE), (176, TOWER)],
    rows: 20,
};

const NEAR: Skyline = Skyline {
    runs: &[
        (12, 7),
        (6, 9),
        (10, 8),
        (4, 11),
        (14, 10),
        (8, 8),
        (6, 6),
        (16, 7),
        (5, 10),
        (9, 12),
        (7, 9),
        (12, 7),
        (10, 8),
        (6, 11),
        (11, 9),
        (9, 7),
        (15, 7),
    ],
    props: &[
        (5, TREE),
        (36, POST),
        (60, PINE),
        (95, TREE),
        (124, POST),
        (139, TREE),
    ],
    rows: 18,
};

fn skyline(ui: &mut Ui, line: &Skyline, ink: u32, base: f32) {
    let length: usize = line.runs.iter().map(|r| r.0).sum();
    let dx = ui.w / length as f32;
    let dy = (ui.h * 0.17 / line.rows as f32).min(dx);
    let mut start = 0;
    for &(run, height) in line.runs {
        let y = base - height as f32 * dy;
        ui.fill(start as f32 * dx, y, run as f32 * dx + 0.5, ui.h-y, ink);
        for &(at, sprite) in line.props {
            if !(start..start+run).contains(&at) { continue; }
            for (j, row) in sprite.iter().enumerate() {
                let left = row.find('#').unwrap_or(0);
                let width = row.trim_matches('.').len();
                ui.fill((at+left) as f32*dx, y-(sprite.len()-j) as f32*dy,
                    width as f32*dx, dy+0.5, ink);
            }
        }
        start += run;
    }
}

fn sky(ui: &mut Ui) {
    let (w,h) = (ui.w,ui.h);
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = if still() { 0. } else { START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() };
    let stops = [0.,0.30,0.49,0.65,0.79,1.];
    for (i, pair) in NIGHT.sky.windows(2).enumerate() {
        ui.fill_gradient(0.,h*stops[i],w,h*(stops[i+1]-stops[i])+0.5,
            GradientDirection::Vertical,hex(pair[0],255),hex(pair[1],255),None,16);
    }
    for i in 1..82 {
        let a = 67. + 39.*(t*1.4+i as f32*7.7).sin();
        ui.fill((i*137%223) as f32*w/223.,(i*i*31%251) as f32*h/460.,1.2,1.2,hex(NIGHT.art.star,a as u8));
    }
    let radius = h*0.124;
    // Soft orange spill around the sun, behind the glass, not a striped badge.
    for i in (0..24).rev() {
        let r = radius*(0.68+i as f32*0.075);
        let tint = NIGHT.art.sun[if i<5 {0} else if i<10 {1} else {2}];
        ui.rounded(w*0.72-r,h*0.78-r,2.*r,2.*r,r,hex(tint,if i<8 {43} else {12}));
    }
    for layer in 0..3 {
        for j in 0..4 {
            let x = (j as f32*w*0.31+layer as f32*117.+t*6./(layer+1) as f32)%(w+145.)-120.;
            let y = h*(0.54+layer as f32*0.084)+(j%2) as f32*13.;
            for (k,len) in [48.,79.,114.,98.].into_iter().enumerate() {
                ui.fill(x+(114.-len)*0.48,y+k as f32*3.,len,3.,hex(NIGHT.art.lit[layer],29));
            }
        }
    }
    skyline(ui,&FAR,hex(NIGHT.art.far,255),h*0.965);
    skyline(ui,&NEAR,hex(NIGHT.art.near,255),h);
}

type Targets = Vec<([f32;4],Action)>;
const INK: u32 = hex(0xf7f6ff,255);
const SOFT: u32 = hex(0xd3cee9,255);
const EDGE: u32 = hex(0xddd8ff,26);

fn glass(ui: &mut Ui, [x,y,w,h]:[f32;4], radius:f32) {
    ui.rounded(x,y+2.,w,h,radius,hex(0x07061a,42));
    ui.rounded(x,y,w,h,radius,hex(0x393352,125));
    ui.border(x,y,w,h,radius,EDGE);
}

fn nav(ui:&mut Ui, targets:&mut Targets, rect:[f32;4], label:&str, action:Action, active:bool) {
    let [x,y,w,h] = rect;
    if active { ui.rounded(x,y,w,h,6.,hex(0xb2a5ed,46)); }
    ui.centered_fit(Face::Medium,12.,[x+3.,y,w-6.,h],if active {INK} else {SOFT},label);
    targets.push((rect,action));
}

pub(super) fn shell(ui:&mut Ui, targets:&mut Targets, account:&str, profile:u32, current:Page, version:&str) -> (f32,f32) {
    let (w,h,vi) = (ui.w,ui.h,ui.launcher_vi);
    sky(ui);
    targets.clear();
    let side = (w*0.165).clamp(112.,184.);
    let x = side+28.;
    let width = w-x-18.;
    glass(ui,[10.,10.,side,h-20.],12.);
    ui.text(Face::Medium,11.,22.,22.,SOFT,if vi {"Hồ sơ"} else {"Instances"});
    ui.icon(Icon::Plus,side-16.,21.,14.,SOFT);
    targets.push(([10.,10.,side,35.],Action::Profile));
    let selected = [16.,46.,side-12.,44.];
    ui.rounded(16.,46.,side-12.,44.,7.,hex(0xc3b6ff,34));
    ui.icon(Icon::HorizonLogo,22.,57.,22.,INK);
    ui.text(Face::SemiBold,11.5,50.,52.,INK,"Horizon");
    let name = format!("{} {}",if vi {"Hồ sơ"} else {"Profile"},profile.saturating_add(1));
    ui.text(Face::Regular,10.,50.,68.,SOFT,&name);
    targets.push((selected,Action::Profile));
    for (i,(icon,label,action)) in [
        (Icon::Packs,if vi {"Tài nguyên"} else {"Packs"},Action::Page(Page::Packs)),
        (Icon::Shaders,"Shaders",Action::Page(Page::Shaders)),
        (Icon::Share,"GitHub",Action::Repository),
    ].into_iter().enumerate() {
        let y = h-154.+i as f32*34.;
        if action==Action::Page(current) { ui.rounded(16.,y,side-12.,33.,6.,hex(0xffffff,27)); }
        ui.icon(icon,23.,y+9.,14.,SOFT);
        ui.text(Face::Medium,11.5,44.,y+8.,INK,label);
        targets.push(([16.,y,side-12.,34.],action));
    }
    ui.fill(22.,h-48.,side-24.,1.,EDGE);
    let version = ui.fit_text(Face::Regular,10.,version,side-24.);
    ui.text(Face::Regular,10.,22.,h-38.,SOFT,&version);

    let acc = (width*0.22).min(156.);
    let bar = (width-acc-10.).min(430.);
    glass(ui,[x,12.,bar,37.],9.);
    let tab = (bar-6.)/5.;
    for (i,(label,page)) in [(if vi {"Trang chủ"} else {"Home"},Page::Play),("Mods",Page::Mods),
        (if vi {"Đã cài"} else {"Installed"},Page::Installed),
        (if vi {"Ngoại hình"} else {"Wardrobe"},Page::Skins),(if vi {"Cài đặt"} else {"Settings"},Page::Settings)].into_iter().enumerate() {
        nav(ui,targets,[x+3.+i as f32*tab,15.,tab,31.],label,Action::Page(page),page==current);
    }
    let ax = x+width-acc;
    let account_rect = [ax,12.,acc,37.];
    glass(ui,account_rect,9.);
    crate::ha_launcher::skin_head::AvatarHead::avatar_head_2d(ui,ax+7.,19.,23.,account);
    let name = ui.fit_text(Face::SemiBold,11.5,account,(acc-55.).max(18.));
    ui.text(Face::SemiBold,11.5,ax+35.,22.,INK,&name);
    ui.icon(Icon::ChevronDown,ax+acc-18.,25.,11.,SOFT);
    targets.push((account_rect,Action::Account));
    (x,width)
}

pub(super) fn draw(ui:&mut Ui, targets:&mut Targets, x:f32, width:f32, installed:bool, slide:f32) {
    let (h,vi) = (ui.h,ui.launcher_vi);
    let y = (h*0.135).clamp(58.,95.) + slide;
    let compact = h < 365.;
    let title = if compact { 26. } else { 34. };
    ui.icon(Icon::Monitor,x,y+2.,13.,SOFT);
    ui.text(Face::Medium,11.,x+19.,y,SOFT,"Rust Edition");
    ui.icon(Icon::HorizonLogo,x,y+23.,title,INK);
    ui.text(Face::SemiBold,title,x+title+9.,y+17.,INK,"Horizon");
    let row = y+title+if compact { 32. } else { 58. };
    if !compact {
        let hint = if installed { if vi { "Sẵn sàng chơi" } else { "Ready to play" } }
            else if vi { "Chưa cài đặt dữ liệu trò chơi" } else { "Game files not installed" };
        ui.rounded(x+1.,row-21.,6.,6.,3.,hex(if installed {NIGHT.success} else {NIGHT.warn},255));
        ui.text(Face::Regular,12.,x+14.,row-27.,SOFT,hint);
    }
    let size = if compact || width < 375. { 38. } else { 44. };
    let play = if installed { if vi {"Chơi"} else {"Play"} } else if vi {"Thiết lập"} else {"Set up"};
    let pw = (width*0.32).min(175.);
    let vw = (width*0.31).min(166.);
    ui.rounded(x,row,pw,size,8.,hex(0x6446ed,255));
    ui.border(x,row,pw,size,8.,hex(0xd4caff,65));
    ui.icon(Icon::Play,x+12.,row+size/2.-8.,16.,INK);
    ui.centered_fit(Face::SemiBold,15.,[x+28.,row,pw-62.,size],INK,play);
    ui.fill(x+pw-33.,row+9.,1.,size-18.,hex(0xffffff,46));
    ui.icon(Icon::ChevronDown,x+pw-23.,row+size/2.-7.,14.,INK);
    targets.push(([x,row,pw-33.,size],Action::Play));
    targets.push(([x+pw-33.,row,33.,size],Action::Profile));
    let vx = x+pw+8.;
    let version = [vx,row,vw,size];
    glass(ui,version,8.);
    ui.text(Face::Regular,10.,vx+11.,row+size/2.-15.,SOFT,if vi {"Phiên bản"} else {"Version"});
    ui.text(Face::SemiBold,12.,vx+11.,row+size/2.-2.,INK,horizon_core::version::VERSION_ID);
    ui.icon(Icon::ChevronDown,vx+vw-23.,row+size/2.-7.,14.,SOFT);
    targets.push((version,Action::RuntimeInfo));
    for (i,(icon,action)) in [(Icon::Folder,Action::GameFiles),(Icon::Terminal,Action::Logs)].into_iter().enumerate() {
        let left = vx+vw+8.+i as f32*(size+6.);
        let rect = [left,row,size,size];
        glass(ui,rect,8.);
        ui.icon(icon,left+size/2.-9.,row+size/2.-9.,18.,INK);
        targets.push((rect,action));
    }
    let tabs = row+size+if compact {12.} else {22.};
    let step = (width/5.).min(104.);
    glass(ui,[x,tabs,step*5.,35.],8.);
    for (i,(icon,label,action)) in [
        (Icon::Installed,if vi {"Đã cài"} else {"Installed"},Action::Page(Page::Installed)),
        (Icon::Mods,"Mods",Action::Page(Page::Mods)),
        (Icon::Folder,if vi {"Thế giới"} else {"Worlds"},Action::WorldFiles),
        (Icon::Packs,if vi {"Tài nguyên"} else {"Packs"},Action::Page(Page::Packs)),
        (Icon::Shaders,"Shaders",Action::Page(Page::Shaders)),
    ].into_iter().enumerate() {
        let left = x+step*i as f32;
        let inset = if step>=92. {
            ui.icon(icon,left+9.,tabs+11.,13.,SOFT);
            22.
        } else { 0. };
        ui.centered_fit(Face::Medium,11.5,[left+inset+3.,tabs,step-inset-6.,35.],INK,label);
        targets.push(([left,tabs,step,35.],action));
    }
}

pub(super) fn theme(mut t: crate::ha_launcher::client::ui_theme::ResolvedTheme) -> crate::ha_launcher::client::ui_theme::ResolvedTheme {
    t.is_light = false;
    t.bg_solid = hex(NIGHT.page,255);
    t.surface = hex(0x25213e,211);
    t.surface_dim = hex(NIGHT.card,216);
    t.surface_bright = hex(0x393451,226);
    t.surface_selected = hex(0x4c4568,217);
    t.accent = hex(0x937eff,255);
    t.accent_soft = hex(0x6554a1,140);
    t.on_accent = INK;
    t.text_primary = INK;
    t.text_muted = SOFT;
    t.border = EDGE;
    t.border_strong = hex(NIGHT.stroke,80);
    t
}
