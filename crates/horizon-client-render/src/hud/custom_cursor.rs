//! The launcher's PNG/GIF is shared across instances. Decode only when building the
//! GUI atlas, never while moving the pointer. Frame selection follows elapsed time.
mod ani;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const SPRITE: &str = "starling:gui/sprites/touch/custom_cursor";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

fn path() -> PathBuf {
    crate::logging::private_home().join("custom-cursor.png")
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

fn decode(bytes: &[u8]) -> Option<super::PackedImage> {
    let (w, h) = super::png_bytes_size(bytes)?;
    if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
        return None;
    }
    let (width, height, pixels) = super::decode_bytes(bytes).ok()?;
    if (width, height) != (w, h) || !pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
        return None;
    }
    Some((SPRITE.to_owned(), w, h, pixels))
}

type Timeline = Vec<(u64, String)>;
static FRAMES: std::sync::RwLock<Timeline> = std::sync::RwLock::new(Vec::new());

fn frames(data: &[u8]) -> Option<(Vec<super::PackedImage>, Timeline)> {
    use image::{AnimationDecoder, ImageDecoder};
    if !data.starts_with(b"GIF") {
        return Some((vec![decode(data)?], Vec::new()));
    }
    let mut gif = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(data)).ok()?;
    let (w, h) = gif.dimensions();
    if !(1..=512).contains(&w) || !(1..=512).contains(&h) { return None; }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(8 << 20);
    gif.set_limits(limits).ok()?;
    let mut images = Vec::new();
    let mut timing = Vec::new();
    let mut end = 0u64;
    let mut visible = false;
    for (i, frame) in gif.into_frames().enumerate() {
        if i >= 48 || (i + 1) * (w * h) as usize > 1_000_000 { return None; }
        let frame = frame.ok()?;
        let (ms, divisor) = frame.delay().numer_denom_ms();
        end += u64::from((ms / divisor.max(1)).max(20));
        let pixels = frame.into_buffer().into_raw();
        visible |= pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        let name = format!("{SPRITE}_{i}");
        timing.push((end, name.clone()));
        images.push((name, w, h, pixels));
    }
    visible.then_some((images, timing))
}

pub(super) fn load() -> Vec<super::PackedImage> {
    let (images, timeline) = read(&path()).and_then(|data| frames(&data)).unwrap_or_default();
    *FRAMES.write().unwrap_or_else(|e| e.into_inner()) = timeline;
    images
}

pub fn current<T>(draw: impl FnOnce(&str) -> T) -> T {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let timeline = FRAMES.read().unwrap_or_else(|e| e.into_inner());
    let Some((duration, _)) = timeline.last() else { return draw(SPRITE) };
    let t = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 % *duration;
    draw(&timeline[timeline.partition_point(|(end, _)| *end <= t)].1)
}

fn normalized(source: &Path) -> Option<Vec<u8>> {
    normalize(read(source)?)
}

fn normalize(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let data = if bytes.starts_with(b"RIFF") || bytes.starts_with(&[0,0,2,0]) {
        ani::convert(&bytes)?
    } else { bytes };
    frames(&data)?;
    Some(data)
}

pub fn gallery_copy(source: &Path, destination: &Path) -> bool {
    normalized(source).is_some_and(|data| fs::write(destination, data).is_ok())
}

/// A failed selection must leave the last usable cursor intact.
pub fn import(source: &Path) -> Option<()> {
    if source.extension().is_some_and(|s| s.eq_ignore_ascii_case("zip")) {
        return import_theme(source);
    }
    install(source, normalized(source)?)
}

// Only inspect image entries. Never extract archive paths or run install.inf.
fn import_theme(source: &Path) -> Option<()> {
    let file = fs::File::open(source).ok()?;
    if file.metadata().ok()?.len() > 16 << 20 { return None; }
    let mut zip = zip::ZipArchive::new(file).ok()?;
    if zip.len() > 256 { return None; }
    let mut ready = Vec::new();
    let mut budget = 16usize << 20;
    let mut output = 0usize;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).ok()?;
        let Ok(entry_name) = entry.name() else { continue };
        if entry.is_dir() || entry_name.starts_with("__MACOSX/") { continue; }
        let Some(name) = Path::new(entry_name.as_ref()).file_name() else { continue };
        let file = PathBuf::from(name);
        let ext = file.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "ani" | "cur" | "gif" | "png") { continue; }
        if ready.len() >= 32 || entry.size() > MAX_BYTES { return None; }
        let limit = budget.min(MAX_BYTES as usize);
        let mut bytes = Vec::new();
        entry.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() > limit { return None; }
        budget -= bytes.len();
        let data = normalize(bytes)?;
        output += data.len();
        if output > 16 << 20 { return None; }
        ready.push((file, data));
    }
    if ready.is_empty() { return None; }
    for (file, data) in ready {
        let stem = file.file_stem()?.to_str()?.to_ascii_lowercase();
        if role_name(&file).is_some() || matches!(stem.as_str(), "normal" | "arrow" | "default" | "cursor-arrow") {
            install(&file, data)?;
        } else {
            let folder = path().parent()?.join("cursors");
            fs::create_dir_all(&folder).ok()?;
            archive_as(&folder, &data, "extra")?;
        }
    }
    Some(())
}

fn install(source: &Path, data: Vec<u8>) -> Option<()> {
    // UIKit stores each role separately, but the archive holds all variants.
    let role = role_name(source);
    // Windows has extra states that the game never requests. Preserve them
    // for manual assignment without replacing the normal arrow on bulk import.
    if source.extension().is_some_and(|s| s.eq_ignore_ascii_case("ani") || s.eq_ignore_ascii_case("cur"))
        && role.is_none() && let Some(stem) = source.file_stem().and_then(|s| s.to_str())
        && matches!(stem.to_ascii_lowercase().as_str(), "busy" | "working" | "alternate" | "help" | "precision" | "handwriting" | "diagonal1" | "diagonal2" | "person" | "pin" | "location" | "wait" | "appstarting") {
        let folder = path().parent()?.join("cursors");
        fs::create_dir_all(&folder).ok()?;
        return archive_as(&folder, &data, stem);
    }
    let target = if let Some(role) = role {
        path().with_file_name(format!("cursor-{role}.png"))
    } else { path() };
    let folder = target.parent()?.join("cursors");
    fs::create_dir_all(&folder).ok()?;
    // Keep the previous cursor too, including PNGs from before the library existed.
    if let Some(old) = read(&target) {
        archive(&folder, &old)?;
    }
    archive_as(&folder, &data, role.unwrap_or("arrow"))?;
    let tmp = target.with_extension("png.tmp");
    fs::write(&tmp, data).ok()?;
    fs::rename(tmp, target).ok()
}

fn archive(dir: &Path, bytes: &[u8]) -> Option<()> {
    archive_as(dir, bytes, "saved")
}

fn archive_as(dir: &Path, bytes: &[u8], role: &str) -> Option<()> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        if read(&entry.path()).as_deref() == Some(bytes) { return Some(()); }
    }
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let file = dir.join(format!("{time}-{role}.cursor"));
    fs::write(&file, bytes).ok()
}

pub fn reset() -> bool {
    if let Some(old) = read(&path()) {
        let folder = crate::logging::private_home().join("cursors");
        if fs::create_dir_all(&folder).is_err() || archive(&folder, &old).is_none() { return false; }
    }
    match fs::remove_file(path()) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

// Match complete filename stems only: an arbitrary theme name remains an arrow.
fn role_name(source: &Path) -> Option<&'static str> {
    let stem = source.file_stem()?.to_str()?.to_ascii_lowercase();
    let name = stem.strip_prefix("cursor-").unwrap_or(&stem);
    match name {
        "pointer" | "hand" | "link" | "pointing_hand" => Some("pointer"),
        "text" | "ibeam" | "i-beam" => Some("text"),
        "blocked" | "unavailable" | "no" | "forbidden" | "not-allowed" | "not_allowed" => Some("blocked"),
        "vertical" | "sizens" | "resize_ns" | "ns-resize" => Some("vertical"),
        "horizontal" | "sizewe" | "resize_ew" | "ew-resize" => Some("horizontal"),
        "drag" | "sizeall" | "move" | "grab" | "grabbing" => Some("drag"),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn pc_cursor_file_roles() {
    for (file,role) in [("unavailable.ANI","blocked"),("vertical.ani","vertical"),("HAND.GIF","pointer"),("cursor-text.png","text"),
        ("forbidden.png","blocked"),("resize_ns.gif","vertical"),
        ("ew-resize.png","horizontal"),("move.gif","drag")] {
        assert_eq!(role_name(Path::new(file)), Some(role));
    }
    assert_eq!(role_name(Path::new("dragon.gif")),None);
}
