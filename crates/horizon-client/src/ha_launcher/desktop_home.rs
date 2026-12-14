//! Touch adaptation of launcher's glass_home, glass_home_tabs and sky.
use super::*;
use crate::ha_launcher::client::ui_theme::GradientDirection;

pub(super) fn still() -> bool {
    use crate::ha_launcher::client::ui_theme::motion;
    motion::reduced_motion() || motion::launcher_animations_disabled()
}

fn sky(ui: &mut Ui, w: f32, h: f32) {
    let c = color::hex;
    ui.fill_gradient(0., 0., w, h, GradientDirection::Vertical,
        c(0x09091a,255), c(0xc35b81,255), Some((0.52,c(0x201948,255))),32);
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let seconds = if still() { 0. } else {
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32()
    };
    for layer in 0..3 {
        for j in 0..4 {
            let x = ((j as f32*0.31*w + layer as f32*117. + seconds*8./(layer+1) as f32) % (w+140.))-110.;
            let y = h*(0.56+layer as f32*0.073) + (j%2) as f32*10.;
            ui.rounded(x+18., y, 54., 4., 0., c(0xf5accc,34));
            ui.rounded(x,y+4.,100.,3.,0.,c(0xffc9b4,48));
        }
    }
    for i in 1..80 {
        ui.rounded((i*137%223) as f32*w/223., (i*i*31%251) as f32*h/440.,
            1.4,1.4,0.,c(0xe8ddff,(115. + 65. * (seconds * 1.6 + i as f32 * 7.7).sin()) as u8));
    }
    let r = h * 0.115;
    for i in (0..9).rev() {
        let a = r * (1. + i as f32 * 0.19);
        ui.rounded(w*0.72-a,h*0.78-a,2.*a,2.*a,a,c(0xffb565,if i==0 {210} else {24}));
    }
    for i in 0..6 {
        ui.rounded(w*0.72-r,h*0.78+i as f32*r/6.,2.*r,2.,0.,c(0xb85478,190));
    }
    for layer in 0..2 {
        for i in 0..48 {
            let y = h * (0.83 + layer as f32*0.08 + ((i*17+i*i+layer*5)%13) as f32*0.005);
            ui.rounded(i as f32*w/48.,y,w/48.+1.,h-y,0.,c(if layer==0 {0x392050} else {0x110d23},255));
        }
    }
}

fn chip(ui: &mut Ui, targets: &mut Vec<([f32;4],Action)>, rect:[f32;4], label:&str, action:Action, primary:bool) {
    let [x,y,w,h]=rect;
    ui.rounded(x,y,w,h,7.,color::hex(if primary {0x654af6} else {0x38354f},if primary {255} else {187}));
    ui.centered_fit(Face::SemiBold,13.,rect,color::hex(0xffffff,255),label);
    targets.push((rect,action));
}

pub(super) fn shell(ui:&mut Ui, targets:&mut Vec<([f32;4],Action)>, account:&str, profile:u32, current:Page, version:&str) -> (f32,f32) {
    let (w,h,vi)=(ui.w,ui.h,ui.launcher_vi);
    sky(ui,w,h);
    targets.clear();
    let side=(w*0.17).clamp(116.,178.);
    let x=side+26.;
    let width=w-x-16.;
    ui.rounded(10.,10.,side,h-20.,13.,color::hex(0x25233d,215));
    chip(ui,targets,[17.,19.,side-14.,35.],if vi {"Hồ sơ   +"} else {"Instances   +"},Action::Profile,false);
    let name=format!("Horizon  {}",profile+1);
    chip(ui,targets,[17.,60.,side-14.,41.],&name,Action::Profile,false);
    if h >= 312. {
        for (i,(title,page)) in [(if vi {"Tài nguyên"} else {"Packs"},Page::Packs),
            (if vi {"Đổ bóng"} else {"Shaders"},Page::Shaders)].into_iter().enumerate() {
            chip(ui,targets,[17.,114.+i as f32*42.,side-14.,36.],title,Action::Page(page),current==page);
        }
    }
    chip(ui,targets,[17.,h-103.,side-14.,37.],"GitHub",Action::Repository,true);
    ui.centered_fit(Face::Regular,11.,[15.,h-62.,side-10.,28.],color::hex(0xd0cce6,255),version);
    let acc=(width*0.22).min(154.);
    let tab=(width-acc-8.)/5.;
    for (i,(label,page)) in [(if vi {"Trang chủ"} else {"Home"},Page::Play),("Mods",Page::Mods),
        (if vi {"Đã cài"} else {"Installed"},Page::Installed),
        (if vi {"Ngoại hình"} else {"Wardrobe"},Page::Skins),(if vi {"Cài đặt"} else {"Settings"},Page::Settings)].into_iter().enumerate() {
        chip(ui,targets,[x+i as f32*tab,14.,tab-3.,35.],label,Action::Page(page),page==current);
    }
    chip(ui,targets,[w-16.-acc,14.,acc,35.],account,Action::Account,false);
    (x,width)
}

pub(super) fn draw(ui:&mut Ui, targets:&mut Vec<([f32;4],Action)>, x:f32, width:f32, installed:bool, slide:f32) {
    let (h,vi)=(ui.h,ui.launcher_vi);
    let c=color::hex;
    let y=(h*0.18).max(58.) + slide;
    ui.text(Face::Medium,12.,x,y,c(0xcfc9ff,255),"Rust Edition   /   Starling iOS");
    ui.text(Face::SemiBold,30.,x,y+19.,c(0xffffff,255),"Horizon");
    let play=if installed {if vi {"Chơi"} else {"Play"}} else if vi {"Thiết lập"} else {"Set up"};
    for (i,(label,action)) in [(play,Action::Play),("Rust  ·  26.3",Action::RuntimeInfo),
        (if vi {"Thư mục"} else {"Folders"},Action::GameFiles),(if vi {"Nhật ký"} else {"Logs"},Action::Logs)].into_iter().enumerate() {
        let step=(width/4.).min(144.);
        chip(ui,targets,[x+i as f32*step,y+68.,step-6.,40.],label,action,i==0);
    }
    let panel=y+124.;
    ui.rounded(x,panel,width,h-panel-43.,12.,c(0x211e3b,164));
    for (i,(label,action)) in [(if vi {"Đã cài"} else {"Installed"},Action::Page(Page::Installed)),
        (if vi {"Thế giới"} else {"Worlds"},Action::WorldFiles),
        (if vi {"Tài nguyên"} else {"Packs"},Action::Page(Page::Packs)),("Shaders",Action::Page(Page::Shaders))].into_iter().enumerate() {
        let step=(width-12.)/4.;
        chip(ui,targets,[x+8.+i as f32*step,panel+8.,step-4.,36.],label,action,false);
    }
    if h-panel>128. {
        ui.text(Face::SemiBold,14.,x+16.,panel+54.,c(0xffffff,255),if vi {"Cập nhật 1.1.8"} else {"Patch log  ·  1.1.8"});
        if h-panel>155. {
            let line=if vi {"Con trỏ PNG/GIF  ·  Bộ đếm FPS  ·  Catalog mod"} else {"PNG/GIF cursors  ·  FPS counter  ·  Mod catalog"};
            let text=ui.fit_text(Face::Regular,13.,line,width-32.);
            ui.text(Face::Regular,13.,x+16.,panel+80.,c(0xf2ebff,255),&text);
        }
    }
}

pub(super) fn theme(mut t: crate::ha_launcher::client::ui_theme::ResolvedTheme) -> crate::ha_launcher::client::ui_theme::ResolvedTheme {
    let c=color::hex;
    t.is_light=false;
    t.bg_solid=c(0x101024,255);
    t.surface=c(0x242239,224);
    t.surface_dim=c(0x18172e,219);
    t.surface_bright=c(0x393652,232);
    t.surface_selected=c(0x484464,242);
    t.accent=c(0x917aff,255);
    t.accent_soft=c(0x584890,170);
    t.on_accent=c(0xffffff,255);
    t.text_primary=c(0xfafaff,255);
    t.text_muted=c(0xc2bdd8,255);
    t.border=c(0xaca3e2,66);
    t
}
