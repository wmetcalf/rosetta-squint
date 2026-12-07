//! Normalize any `image::DynamicImage` to a canonical Vec<Vec<[u8; 3]>>
//! row-major RGB buffer. Non-opaque sources are composited on opaque black.

use image::{DynamicImage, GenericImageView};

pub fn to_rgb(img: &DynamicImage) -> Vec<Vec<[u8; 3]>> {
    let (w, h) = img.dimensions();
    let w = w as usize;
    let h = h as usize;

    // For ImageRgba8 specifically, manually composite on black to ensure
    // PIL-compatible semantics. For other types, to_rgb8() handles the
    // conversion (including indexed palette expansion).
    let rgb8 = match img {
        DynamicImage::ImageRgba8(rgba) => {
            // Composite RGBA on opaque black via straight-alpha-against-black formula.
            // For PIL parity: out = src.rgb * (alpha/255). When alpha=0, out=(0,0,0).
            let mut buf = image::ImageBuffer::<image::Rgb<u8>, Vec<u8>>::new(w as u32, h as u32);
            for (x, y, p) in rgba.enumerate_pixels() {
                let a = u32::from(p.0[3]);
                let r = (u32::from(p.0[0]) * a / 255) as u8;
                let g = (u32::from(p.0[1]) * a / 255) as u8;
                let b = (u32::from(p.0[2]) * a / 255) as u8;
                buf.put_pixel(x, y, image::Rgb([r, g, b]));
            }
            buf
        }
        _ => img.to_rgb8(),
    };

    let mut out: Vec<Vec<[u8; 3]>> = Vec::with_capacity(h);
    for y in 0..h {
        let mut row: Vec<[u8; 3]> = Vec::with_capacity(w);
        for x in 0..w {
            let p = rgb8.get_pixel(x as u32, y as u32);
            row.push([p.0[0], p.0[1], p.0[2]]);
        }
        out.push(row);
    }
    out
}

/// Call `f` once per row, top to bottom, with that row as packed RGB bytes
/// (`width * 3` long). Pixel values are identical to [`to_rgb`], but no copy
/// of the whole image is made for 8-bit RGB and RGBA sources, so the caller's
/// peak memory does not grow with the image size.
pub fn for_each_rgb_row<F: FnMut(&[u8])>(img: &DynamicImage, mut f: F) {
    let (w, h) = img.dimensions();
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 {
        return;
    }
    match img {
        DynamicImage::ImageRgb8(rgb) => {
            // `take(h)`: the backing buffer may be longer than the image.
            for row in rgb.as_raw().chunks_exact(w * 3).take(h) {
                f(row);
            }
        }
        DynamicImage::ImageRgba8(rgba) => {
            // Same straight-alpha-on-black composite as `to_rgb`.
            let mut out = vec![0u8; w * 3];
            for row in rgba.as_raw().chunks_exact(w * 4).take(h) {
                for (dst, src) in out.chunks_exact_mut(3).zip(row.chunks_exact(4)) {
                    let a = u32::from(src[3]);
                    dst[0] = (u32::from(src[0]) * a / 255) as u8;
                    dst[1] = (u32::from(src[1]) * a / 255) as u8;
                    dst[2] = (u32::from(src[2]) * a / 255) as u8;
                }
                f(&out);
            }
        }
        _ => {
            // Other pixel layouts go through the image crate's conversion,
            // which needs one converted copy.
            let rgb = img.to_rgb8();
            for row in rgb.as_raw().chunks_exact(w * 3) {
                f(row);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, Rgba};

    #[test]
    fn rgb8_passthrough() {
        let mut img = ImageBuffer::new(2, 1);
        img.put_pixel(0, 0, Rgb([255, 0, 0]));
        img.put_pixel(1, 0, Rgb([0, 255, 0]));
        let dyn_img = DynamicImage::ImageRgb8(img);
        let rgb = to_rgb(&dyn_img);
        assert_eq!(rgb.len(), 1);
        assert_eq!(rgb[0].len(), 2);
        assert_eq!(rgb[0][0], [255, 0, 0]);
        assert_eq!(rgb[0][1], [0, 255, 0]);
    }

    #[test]
    fn rgba_transparent_composites_on_black() {
        let mut img = ImageBuffer::new(1, 1);
        img.put_pixel(0, 0, Rgba([255, 255, 255, 0]));
        let dyn_img = DynamicImage::ImageRgba8(img);
        let rgb = to_rgb(&dyn_img);
        assert_eq!(rgb[0][0], [0, 0, 0]);
    }

    #[test]
    fn rgba_opaque_passes_through() {
        let mut img = ImageBuffer::new(1, 1);
        img.put_pixel(0, 0, Rgba([100, 150, 200, 255]));
        let dyn_img = DynamicImage::ImageRgba8(img);
        let rgb = to_rgb(&dyn_img);
        assert_eq!(rgb[0][0], [100, 150, 200]);
    }

    fn rows(img: &DynamicImage) -> Vec<Vec<[u8; 3]>> {
        let mut out = Vec::new();
        for_each_rgb_row(img, |row| {
            out.push(row.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect());
        });
        out
    }

    #[test]
    fn row_streaming_ignores_storage_past_the_image() {
        // `from_raw` accepts a buffer longer than width * height pixels; only
        // the declared rows are image data.
        let rgb = ImageBuffer::<Rgb<u8>, _>::from_raw(1, 1, vec![255, 255, 255, 0, 0, 0]).unwrap();
        let img = DynamicImage::ImageRgb8(rgb);
        assert_eq!(rows(&img), to_rgb(&img));
        assert_eq!(rows(&img), vec![vec![[255, 255, 255]]]);

        let rgba =
            ImageBuffer::<Rgba<u8>, _>::from_raw(1, 1, vec![9, 8, 7, 255, 1, 2, 3, 255]).unwrap();
        let img = DynamicImage::ImageRgba8(rgba);
        assert_eq!(rows(&img), to_rgb(&img));
        assert_eq!(rows(&img), vec![vec![[9, 8, 7]]]);
    }

    #[test]
    fn row_streaming_matches_to_rgb_for_every_layout() {
        let (w, h) = (7u32, 5u32);
        let v = |i: u32, k: u32| ((i * 37 + k * 101) % 256) as u8;
        let rgb = ImageBuffer::from_fn(w, h, |x, y| Rgb([v(x, y), v(y, x + 3), v(x + y, 9)]));
        let rgba =
            ImageBuffer::from_fn(w, h, |x, y| Rgba([v(x, y), v(y, x + 3), v(x + y, 9), v(x * y, 5)]));
        let luma = ImageBuffer::from_fn(w, h, |x, y| image::Luma([v(x, y)]));
        let rgb16 = ImageBuffer::from_fn(w, h, |x, y| {
            Rgb([u16::from(v(x, y)) * 257, u16::from(v(y, x)) * 201, 65535u16])
        });
        for img in [
            DynamicImage::ImageRgb8(rgb),
            DynamicImage::ImageRgba8(rgba),
            DynamicImage::ImageLuma8(luma),
            DynamicImage::ImageRgb16(rgb16),
        ] {
            assert_eq!(rows(&img), to_rgb(&img));
        }
    }

    #[test]
    fn shape_matches_image_size() {
        let img = ImageBuffer::new(5, 3);
        let dyn_img = DynamicImage::ImageRgb8(img);
        let rgb = to_rgb(&dyn_img);
        assert_eq!(rgb.len(), 3);
        assert_eq!(rgb[0].len(), 5);
    }
}
