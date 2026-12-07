use crate::error::{DecodeError, DecodeErrorKind};
use crate::types::Format;

/// Maximum number of pixels (width * height) accepted by any decoder.
/// Images whose declared dimensions exceed this limit are rejected with
/// `DecodeErrorKind::ImageTooLarge` before any size-proportional allocation.
/// 256 MiB / 1 byte-per-channel = 268_435_456 pixels.
pub const MAX_PIXELS: usize = 256 * 1024 * 1024; // 268_435_456

/// Caller-tunable resource limits for [`crate::decode_with_limits`].
///
/// The defaults reproduce [`crate::decode`] exactly. Services that decode
/// untrusted input (mail gateways, scanners) should lower `max_pixels`:
/// peak memory is proportional to the pixel count, and the spec-level cap of
/// [`MAX_PIXELS`] still allows gigabytes per image.
///
/// ```
/// use rosetta_squint_decode::DecodeLimits;
/// let limits = DecodeLimits::default()
///     .with_max_pixels(32 * 1024 * 1024)
///     .with_heic_fuel(Some(50_000_000_000));
/// assert_eq!(limits.max_pixels(), 32 * 1024 * 1024);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeLimits {
    max_pixels: usize,
    heic_fuel: Option<u64>,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        DecodeLimits { max_pixels: MAX_PIXELS, heic_fuel: None }
    }
}

impl DecodeLimits {
    /// Maximum `width * height` accepted. Values above [`MAX_PIXELS`] are
    /// clamped to it: the spec cap is a hard ceiling, not a default.
    pub fn with_max_pixels(mut self, max_pixels: usize) -> Self {
        self.max_pixels = max_pixels.min(MAX_PIXELS);
        self
    }

    /// CPU budget for the sandboxed HEIC decoder, in wasmtime fuel units
    /// (roughly one unit per executed WebAssembly instruction). `None`
    /// (the default) runs unmetered. When the budget runs out the decode
    /// fails with `ImageTooLarge`. The budget is deterministic: the same
    /// input consumes the same fuel on every host.
    pub fn with_heic_fuel(mut self, fuel: Option<u64>) -> Self {
        self.heic_fuel = fuel;
        self
    }

    pub fn max_pixels(&self) -> usize {
        self.max_pixels
    }

    pub fn heic_fuel(&self) -> Option<u64> {
        self.heic_fuel
    }

    /// Limits for the `image` crate decoders (PNG, GIF, TIFF). Its default
    /// allocation budget is 512 MiB; never raise it, and shrink it in step
    /// with a lowered pixel cap (8 bytes per pixel covers 16-bit RGBA) so a
    /// file whose header sniff was inconclusive still cannot over-allocate.
    pub(crate) fn image_limits(&self) -> image::Limits {
        const IMAGE_DEFAULT_MAX_ALLOC: u64 = 512 * 1024 * 1024;
        const SLACK: u64 = 16 * 1024 * 1024;
        let scaled = (self.max_pixels as u64).saturating_mul(8).saturating_add(SLACK);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(scaled.min(IMAGE_DEFAULT_MAX_ALLOC));
        limits
    }
}

/// Check that `width * height` does not exceed `max_pixels`.
///
/// Uses `checked_mul` so that on 32-bit targets the multiplication cannot
/// silently overflow; on 64-bit targets the product always fits in `usize` but
/// we still want the cap check.
pub fn check_dimensions(
    width: usize,
    height: usize,
    format: Format,
    max_pixels: usize,
) -> Result<(), DecodeError> {
    let pixels = width.checked_mul(height).ok_or_else(|| {
        DecodeError::new(
            DecodeErrorKind::ImageTooLarge,
            Some(format),
            format!("width*height overflow ({}x{})", width, height),
        )
    })?;
    if pixels > max_pixels {
        return Err(DecodeError::new(
            DecodeErrorKind::ImageTooLarge,
            Some(format),
            format!(
                "declared dimensions {}x{} = {} pixels exceeds MAX_PIXELS = {}",
                width, height, pixels, max_pixels
            ),
        ));
    }
    Ok(())
}
