//! ahash: convert to grayscale, Lanczos resize to NxN, threshold against mean.

use image::DynamicImage;

use crate::internal::{img_rgb, lanczos, pil_gray};

#[cfg(test)]
use crate::internal::lanczos::resize as full_resize;
use crate::{Hash, ImageHashError};

pub fn average_hash(img: &DynamicImage, hash_size: usize) -> Result<Hash, ImageHashError> {
	if hash_size < 2 {
		return Err(ImageHashError::InvalidHashSize(hash_size));
	}
	let resized = gray_resized(img, hash_size, hash_size);

	let mut sum: u64 = 0;
	for row in &resized {
		for &p in row {
			sum += u64::from(p);
		}
	}
	let avg = sum as f64 / (hash_size * hash_size) as f64;

	let mut bits: Vec<Vec<bool>> = Vec::with_capacity(hash_size);
	for y in 0..hash_size {
		let mut row = Vec::with_capacity(hash_size);
		for x in 0..hash_size {
			row.push(f64::from(resized[y][x]) > avg);
		}
		bits.push(row);
	}
	Ok(Hash::from_bits_unchecked(bits))
}

/// Grayscale `img` and Lanczos-resize it to `dst_w` x `dst_h`, one row at a
/// time. Bit-identical to `lanczos::resize(&rgb_to_gray(&to_rgb(img)), ..)`
/// without building the full-size RGB and grayscale copies.
pub(crate) fn gray_resized(img: &DynamicImage, dst_w: usize, dst_h: usize) -> Vec<Vec<u8>> {
	let width = image::GenericImageView::width(img) as usize;
	let mut resizer = lanczos::RowResizer::new(width, dst_w);
	let mut gray = vec![0u8; width];
	img_rgb::for_each_rgb_row(img, |row| {
		for (g, p) in gray.iter_mut().zip(row.chunks_exact(3)) {
			*g = pil_gray::to_gray(p[0], p[1], p[2]);
		}
		resizer.push_row(&gray);
	});
	resizer.finish(dst_h)
}

/// Grayscale a full RGB buffer. Used where the whole image is needed.
pub(crate) fn rgb_to_gray(rgb: &[Vec<[u8; 3]>]) -> Vec<Vec<u8>> {
	let h = rgb.len();
	let w = rgb[0].len();
	let mut out: Vec<Vec<u8>> = Vec::with_capacity(h);
	for y in 0..h {
		let mut row = Vec::with_capacity(w);
		for x in 0..w {
			let p = rgb[y][x];
			row.push(pil_gray::to_gray(p[0], p[1], p[2]));
		}
		out.push(row);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use image::{ImageBuffer, Rgb, Rgba};

	#[test]
	fn gray_resized_matches_the_full_buffer_path() {
		let v = |a: u32, b: u32| ((a * 53 + b * 197 + a * b) % 256) as u8;
		for (w, h) in [(1u32, 1u32), (5, 3), (64, 64), (301, 177), (97, 513)] {
			let rgb = ImageBuffer::from_fn(w, h, |x, y| Rgb([v(x, y), v(y, x + 1), v(x + y, 7)]));
			let rgba = ImageBuffer::from_fn(w, h, |x, y| {
				Rgba([v(x, y), v(y, x + 1), v(x + y, 7), v(x * 3, y * 5)])
			});
			for img in [DynamicImage::ImageRgb8(rgb), DynamicImage::ImageRgba8(rgba)] {
				for (dw, dh) in [(8, 8), (9, 8), (8, 9), (32, 32), (300, 300)] {
					let want = full_resize(&rgb_to_gray(&img_rgb::to_rgb(&img)), dw, dh);
					assert_eq!(gray_resized(&img, dw, dh), want, "{w}x{h} -> {dw}x{dh}");
				}
			}
		}
	}
}
