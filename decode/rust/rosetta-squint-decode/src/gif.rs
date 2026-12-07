use crate::error::{DecodeError, DecodeErrorKind};
use crate::limits::{check_dimensions, DecodeLimits};
use crate::types::{Channels, DecodedImage, Format};

use image::ImageReader;
use std::io::Cursor;

/// Returns true if the GIF's first frame has a Graphic Control Extension
/// with the transparency flag set — matching PIL's img.info['transparency'] logic.
fn gif_has_transparency(bytes: &[u8]) -> bool {
    if bytes.len() < 13 {
        return false;
    }
    // Skip 6-byte header + 7-byte logical screen descriptor
    let packed = bytes[10];
    let gct_flag = (packed >> 7) & 1;
    let gct_size = packed & 7;

    let mut i: usize = 13;
    // Skip global color table
    if gct_flag != 0 {
        let n_colors = 1usize << (gct_size + 1);
        i += n_colors * 3;
    }

    // Walk blocks until we hit the first image descriptor
    while i < bytes.len() {
        let block_type = bytes[i];
        match block_type {
            0x3B => return false, // GIF trailer
            0x21 => {
                // Extension block
                if i + 1 >= bytes.len() {
                    return false;
                }
                let ext_label = bytes[i + 1];
                if ext_label == 0xF9 {
                    // Graphic Control Extension
                    // Format: 0x21 0xF9 <block-size=4> <flags> <delay-lo> <delay-hi> <transparent-idx> 0x00
                    if i + 3 < bytes.len() {
                        let flags = bytes[i + 3];
                        if flags & 1 != 0 {
                            return true;
                        }
                    }
                    // No flag here: keep scanning. Pillow takes the index from
                    // any flagged GCE before the first image and never clears it.
                    i += 2;
                    while i < bytes.len() {
                        let sub_len = bytes[i] as usize;
                        i += 1;
                        if sub_len == 0 {
                            break;
                        }
                        i += sub_len;
                    }
                } else {
                    // Other extension — skip it
                    i += 2;
                    while i < bytes.len() {
                        let sub_len = bytes[i] as usize;
                        i += 1;
                        if sub_len == 0 {
                            break;
                        }
                        i += sub_len;
                    }
                }
            }
            0x2C => {
                // Image descriptor — first frame reached, no GCE transparency found
                return false;
            }
            _ => {
                // Unknown block, stop
                return false;
            }
        }
    }
    false
}

pub(crate) fn decode_gif(bytes: &[u8], limits: &DecodeLimits) -> Result<DecodedImage, DecodeError> {
    // Sniff the canvas dimensions from the Logical Screen Descriptor (LSD)
    // at offsets 6..10 BEFORE invoking the image crate's decoder, so the
    // MAX_PIXELS guard fires before the underlying decoder allocates the
    // raster. Spec §3.1 requires this ordering.
    if bytes.len() >= 10 {
        let gif_width = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
        let gif_height = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        check_dimensions(gif_width, gif_height, Format::Gif, limits.max_pixels())?;
    }

    let mut reader = ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Gif);
    reader.limits(limits.image_limits());
    let img = match reader.decode() {
        Ok(i) => i,
        Err(e) => {
            return Err(DecodeError::new(
                DecodeErrorKind::CorruptInput,
                Some(Format::Gif),
                format!("image::decode failed: {}", e),
            ))
        }
    };

    let (width, height) = (img.width() as usize, img.height() as usize);
    // Defense in depth: the image crate composes individual frames onto the
    // canvas, so its output dimensions match the LSD. We've already checked
    // those above; re-checking here is cheap and protects against any
    // future divergence between LSD and decoded dimensions.
    check_dimensions(width, height, Format::Gif, limits.max_pixels())?;

    // The image crate always returns RGBA8 for GIF palette images.
    // We replicate PIL's behaviour: use RGBA only if the first frame has a
    // Graphic Control Extension with the transparency flag set.
    let (mut data, channels) = if gif_has_transparency(bytes) {
        (img.into_rgba8().into_raw(), Channels::Rgba)
    } else {
        (crate::types::into_rgb8_raw(img), Channels::Rgb)
    };
    if let Some(frame) = gif_first_frame(bytes) {
        // Pillow grows the canvas to fit a first frame that extends past the
        // logical screen; the image crate clips it. Refuse rather than return
        // pixels Pillow would not (Go, JS and Java also refuse).
        if frame.left + frame.width > width || frame.top + frame.height > height {
            return Err(DecodeError::new(
                DecodeErrorKind::CorruptInput,
                Some(Format::Gif),
                "first frame extends beyond the logical screen".to_string(),
            ));
        }
        fill_outside_first_frame(&mut data, width, height, channels, &frame);
    }
    Ok(DecodedImage {
        width,
        height,
        data,
        channels,
        format: Format::Gif,
    })
}

/// What Pillow uses to build the first frame: the frame rectangle, its
/// palette (local colour table, else global) and its transparency index.
struct FirstFrame {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    palette: Vec<[u8; 3]>,
    transparent: Option<u8>,
}

fn gif_color_table(bytes: &[u8], off: usize, n: usize) -> Option<Vec<[u8; 3]>> {
    let raw = bytes.get(off..off.checked_add(n * 3)?)?;
    Some(raw.as_chunks::<3>().0.to_vec())
}

/// Walk the blocks up to the first image descriptor. The transparency index
/// comes from the last Graphic Control Extension before it.
fn gif_first_frame(bytes: &[u8]) -> Option<FirstFrame> {
    let packed = *bytes.get(10)?;
    let mut pos = 13usize;
    let mut global = None;
    if packed & 0x80 != 0 {
        let n = 1usize << ((packed & 7) + 1);
        global = Some(gif_color_table(bytes, pos, n)?);
        pos += n * 3;
    }
    let mut transparent = None;
    loop {
        match *bytes.get(pos)? {
            0x21 => {
                let is_gce = *bytes.get(pos + 1)? == 0xF9;
                pos += 2;
                let mut first = true;
                loop {
                    let size = *bytes.get(pos)? as usize;
                    pos += 1;
                    if size == 0 {
                        break;
                    }
                    if is_gce && first && size >= 4 {
                        let flags = *bytes.get(pos)?;
                        // Sticky: Pillow never clears info["transparency"].
                        if flags & 1 != 0 {
                            transparent = Some(*bytes.get(pos + 3)?);
                        }
                    }
                    first = false;
                    pos += size;
                }
            }
            0x2C => {
                let d = bytes.get(pos + 1..pos + 10)?;
                let u16_at = |i: usize| u16::from_le_bytes([d[i], d[i + 1]]) as usize;
                let palette = if d[8] & 0x80 != 0 {
                    gif_color_table(bytes, pos + 10, 1usize << ((d[8] & 7) + 1))?
                } else {
                    global?
                };
                return Some(FirstFrame {
                    left: u16_at(0),
                    top: u16_at(2),
                    width: u16_at(4),
                    height: u16_at(6),
                    palette,
                    transparent,
                });
            }
            _ => return None,
        }
    }
}

/// Pillow fills the part of the logical screen the first frame does not cover
/// with the transparency index, or index 0 without one
/// (GifImagePlugin.load_prepare). The image crate leaves it transparent black.
fn fill_outside_first_frame(
    data: &mut [u8],
    width: usize,
    height: usize,
    channels: Channels,
    frame: &FirstFrame,
) {
    let covers = |x: usize, y: usize| {
        x >= frame.left
            && y >= frame.top
            && x - frame.left < frame.width
            && y - frame.top < frame.height
    };
    if width == 0 || height == 0 || (covers(0, 0) && covers(width - 1, height - 1)) {
        return;
    }
    let fill = frame.transparent.unwrap_or(0);
    let rgb = frame
        .palette
        .get(fill as usize)
        .copied()
        .unwrap_or([0, 0, 0]);
    let bpp = channels.bytes_per_pixel();
    for y in 0..height {
        for x in 0..width {
            if covers(x, y) {
                continue;
            }
            let i = (y * width + x) * bpp;
            data[i..i + 3].copy_from_slice(&rgb);
            if bpp == 4 {
                data[i + 3] = if frame.transparent.is_some() { 0 } else { 255 };
            }
        }
    }
}
