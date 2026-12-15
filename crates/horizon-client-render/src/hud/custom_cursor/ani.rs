//! Import Windows RIFF/ACON once. Both UIKit and the atlas consume the same GIF.
use image::{Delay, Frame, RgbaImage, codecs::gif::{GifEncoder, Repeat}};

fn word(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn chunk<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    let data = *rest;
    let len = word(data, 4)?;
    *rest = data.get(8 + len + len % 2..)?;
    Some((&data[..4], &data[8..8 + len]))
}

// A CUR directory uses the two ICO depth fields for hotspot coordinates.
// Select one image, not all the resolutions as separate animation frames.
fn icon(data: &[u8]) -> Option<RgbaImage> {
    if !matches!(data.get(..4)?, [0, 0, 1 | 2, 0]) { return None; }
    let n = usize::from(u16::from_le_bytes(data.get(4..6)?.try_into().ok()?));
    let dim = |b: u8| if b == 0 { 256usize } else { usize::from(b) };
    let entry = data.get(6..6 + n * 16)?.chunks_exact(16)
        .max_by_key(|e| dim(e[0]) * dim(e[1]))?;
    let (w, h) = (dim(entry[0]), dim(entry[1]));
    let body = data.get(word(entry, 12)?..)?.get(..word(entry, 8)?)?;
    if body.starts_with(b"\x89PNG") {
        let (_, pw, ph, pixels) = super::decode(body)?;
        if (pw as usize, ph as usize) != (w, h) { return None; }
        return RgbaImage::from_raw(pw, ph, pixels);
    }
    // Windows bottom-up XOR bitmap and one-bit AND transparency mask.
    let header = word(body, 0)?;
    if !matches!(header, 40 | 108 | 124) || word(body, 4)? != w || word(body, 8)? != h * 2
        || word(body, 16)? != 0 { return None; }
    let bpp = match body.get(14..16)? { [32, 0] => 4, [24, 0] => 3, _ => return None };
    let stride = (w * bpp).next_multiple_of(4);
    let pixels = body.get(header..header + stride * h)?;
    let mask = body.get(header + stride * h..)?;
    let row = w.div_ceil(32) * 4;
    let alpha = bpp == 4 && pixels.chunks_exact(4).any(|p| p[3] != 0);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in (0..h).rev() {
        for x in 0..w {
            let p = &pixels[y * stride + x * bpp..];
            let a = if alpha { p[3] } else if mask.get(y * row + x / 8)? & (128 >> (x % 8)) != 0 { 0 } else { 255 };
            rgba.extend_from_slice(&[p[2], p[1], p[0], a]);
        }
    }
    RgbaImage::from_raw(w as u32, h as u32, rgba)
}

pub(super) fn convert(data: &[u8]) -> Option<Vec<u8>> {
    let mut icons = Vec::new();
    let (mut rate, mut seq) = (None, None);
    let (mut steps, mut delay) = (1, 6);
    if data.starts_with(b"RIFF") {
        let mut rest = data.get(8..)?.get(..word(data, 4)?)?.strip_prefix(b"ACON")?;
        let mut header = None;
        while !rest.is_empty() {
            match chunk(&mut rest)? {
                (b"anih", h) => header = Some(h),
                (b"rate", r) => rate = Some(r),
                (b"seq ", s) => seq = Some(s),
                (b"LIST", list) if list.starts_with(b"fram") => {
                    let mut frames = &list[4..];
                    while !frames.is_empty() {
                        let (tag, body) = chunk(&mut frames)?;
                        if tag == b"icon" {
                            if icons.len() == 48 { return None; }
                            icons.push(body);
                        }
                    }
                }
                _ => {}
            }
        }
        let h = header?;
        if word(h, 4)? != icons.len() || word(h, 32)? & 1 == 0 { return None; }
        steps = word(h, 8)?;
        delay = word(h, 28)?;
        if word(h, 32)? & 2 != 0 && seq.is_none() { return None; }
    } else {
        icons.push(data);
    }
    if !(1..=48).contains(&steps) { return None; }
    let mut out = Vec::new();
    let mut size = None;
    {
        let mut gif = GifEncoder::new_with_speed(&mut out, 10);
        gif.set_repeat(Repeat::Infinite).ok()?;
        for i in 0..steps {
            let index = match seq { Some(s) => word(s, i * 4)?, None => i };
            let pixels = icon(icons.get(index)?)?;
            let (w, h) = pixels.dimensions();
            if steps * (w * h) as usize > 1_000_000 || size.replace((w,h)).is_some_and(|s| s != (w,h)) { return None; }
            let ticks = match rate { Some(r) => word(r, i * 4)?, None => delay };
            let ms = ((ticks.clamp(1, 36000) * 1000 + 30) / 60).max(20);
            gif.encode_frame(Frame::from_parts(pixels, 0, 0, Delay::from_numer_denom_ms(ms as u32, 1))).ok()?;
        }
    }
    (out.len() as u64 <= super::MAX_BYTES).then_some(out)
}

#[cfg(test)]
#[test]
fn reverse_sequence_and_jiffies() {
    fn block(tag: &[u8], body: &[u8]) -> Vec<u8> {
        [tag, &(body.len() as u32).to_le_bytes(), body].concat()
    }
    fn words(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    let mut list = b"fram".to_vec();
    for red in [0, 255] {
        let mut cur = vec![0,0,2,0,1,0,1,1,0,0,0,0,0,0];
        cur.extend(words(&[48,22,40,1,2,0x00200001,0,4,0,0,0,0]));
        cur.extend([0,0,red,255,0,0,0,0]);
        list.extend(block(b"icon", &cur));
    }
    let mut body = b"ACON".to_vec();
    body.extend(block(b"anih", &words(&[36,2,2,0,0,0,0,6,3])));
    body.extend(block(b"seq ", &words(&[1,0])));
    body.extend(block(b"rate", &words(&[6,12])));
    body.extend(block(b"LIST", &list));
    let ani = block(b"RIFF", &body);
    let (images, timeline) = super::frames(&convert(&ani).unwrap()).unwrap();
    assert_eq!((images[0].3[0], images[1].3[0]), (255, 0));
    assert_eq!((timeline[0].0, timeline[1].0), (100, 300));
    for end in 0..ani.len() { assert!(convert(&ani[..end]).is_none()); }
}
