/// Number of color channels in a DecodedImage's pixel buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channels {
    Rgb,
    Rgba,
}

impl Channels {
    /// Returns 3 for Rgb, 4 for Rgba.
    pub fn bytes_per_pixel(&self) -> usize {
        match self {
            Channels::Rgb => 3,
            Channels::Rgba => 4,
        }
    }
}

/// Image format tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Bmp,
    Png,
    Gif,
    Jpeg,
    Webp,
    Tiff,
    Heic,
    Emf,
    Wmf,
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Format::Bmp => "bmp",
            Format::Png => "png",
            Format::Gif => "gif",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Heic => "heic",
            Format::Emf => "emf",
            Format::Wmf => "wmf",
        };
        f.write_str(s)
    }
}

/// Result of a successful Decode call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
    pub channels: Channels,
    pub format: Format,
}

/// Convert a decoded image to packed RGB8 without holding two full buffers.
///
/// RGB8 is handed over as is. RGBA8 has its alpha bytes squeezed out in place,
/// which gives the same bytes as `DynamicImage::to_rgb8` (alpha is dropped,
/// not blended). Any other layout goes through the image crate's conversion.
pub(crate) fn into_rgb8_raw(img: image::DynamicImage) -> Vec<u8> {
    match img {
        image::DynamicImage::ImageRgba8(buf) => {
            let mut raw = buf.into_raw();
            let pixels = raw.len() / 4;
            for i in 0..pixels {
                raw.copy_within(i * 4..i * 4 + 3, i * 3);
            }
            raw.truncate(pixels * 3);
            raw.shrink_to_fit();
            raw
        }
        other => other.into_rgb8().into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::into_rgb8_raw;
    use image::{DynamicImage, ImageBuffer, Luma, Rgb, Rgba};

    #[test]
    fn into_rgb8_raw_matches_to_rgb8() {
        let v = |a: u32, b: u32| ((a * 61 + b * 149 + 7) % 256) as u8;
        let (w, h) = (9u32, 4u32);
        let imgs = [
            DynamicImage::ImageRgba8(ImageBuffer::from_fn(w, h, |x, y| {
                Rgba([v(x, y), v(y, x), v(x + y, 3), v(x * y, 1)])
            })),
            DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| Rgb([v(x, y), v(y, x), 9]))),
            DynamicImage::ImageLuma8(ImageBuffer::from_fn(w, h, |x, y| Luma([v(x, y)]))),
            DynamicImage::ImageRgba8(ImageBuffer::new(0, 0)),
        ];
        for img in imgs {
            let want = img.to_rgb8().into_raw();
            assert_eq!(into_rgb8_raw(img), want);
        }
    }
}
