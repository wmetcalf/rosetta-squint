//! dhash / dhash_vertical: grayscale → Lanczos resize → adjacent-pixel diff.

use image::DynamicImage;

use crate::average::gray_resized;
use crate::{Hash, ImageHashError};

pub fn dhash(img: &DynamicImage, hash_size: usize) -> Result<Hash, ImageHashError> {
	if hash_size < 2 {
		return Err(ImageHashError::InvalidHashSize(hash_size));
	}
	let resized = gray_resized(img, hash_size + 1, hash_size);

	let mut bits: Vec<Vec<bool>> = Vec::with_capacity(hash_size);
	for y in 0..hash_size {
		let mut row = Vec::with_capacity(hash_size);
		for x in 0..hash_size {
			row.push(resized[y][x + 1] > resized[y][x]);
		}
		bits.push(row);
	}
	Ok(Hash::from_bits_unchecked(bits))
}

pub fn dhash_vertical(img: &DynamicImage, hash_size: usize) -> Result<Hash, ImageHashError> {
	if hash_size < 2 {
		return Err(ImageHashError::InvalidHashSize(hash_size));
	}
	// Resize to width=N, height=N+1
	let resized = gray_resized(img, hash_size, hash_size + 1);

	let mut bits: Vec<Vec<bool>> = Vec::with_capacity(hash_size);
	for y in 0..hash_size {
		let mut row = Vec::with_capacity(hash_size);
		for x in 0..hash_size {
			row.push(resized[y + 1][x] > resized[y][x]);
		}
		bits.push(row);
	}
	Ok(Hash::from_bits_unchecked(bits))
}
