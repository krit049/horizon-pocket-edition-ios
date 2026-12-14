//! The launcher's PNG is shared across instances. Decode only when building the
//! GUI atlas, never while moving the pointer. The top-left pixel is the hotspot.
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
    if (width, height) != (w, h) || !pixels.chunks_exact(4).any(|p| p[3] != 0) {
        return None;
    }
    Some((SPRITE.to_owned(), w, h, pixels))
}

pub(super) fn load() -> Option<super::PackedImage> {
    decode(&read(&path())?)
}

/// A failed selection must leave the last usable cursor intact.
pub fn import(source: &Path) -> Option<()> {
    let data = read(source)?;
    decode(&data)?;
    let target = path();
    let tmp = target.with_extension("png.tmp");
    fs::write(&tmp, data).ok()?;
    fs::rename(tmp, target).ok()
}

pub fn reset() -> bool {
    match fs::remove_file(path()) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}
