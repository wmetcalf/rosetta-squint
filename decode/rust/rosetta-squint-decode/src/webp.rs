//! WebP decoder via libwebp FFI (libwebp-sys2).
//!
//! Uses WebPGetFeatures to probe alpha/dimensions, then dispatches to
//! WebPDecodeRGBAInto (4ch) or WebPDecodeRGBInto (3ch) matching PIL behaviour.
//! libwebp writes into a buffer this crate allocates and returns.

use crate::error::{DecodeError, DecodeErrorKind};
use crate::limits::{check_dimensions, DecodeLimits};
use crate::types::{Channels, DecodedImage, Format};

use libwebp_sys::{
    WebPBitstreamFeatures, WebPDecodeRGBAInto, WebPDecodeRGBInto, WebPGetFeatures,
    VP8_STATUS_OK,
};
use std::os::raw::c_int;

pub(crate) fn decode_webp(bytes: &[u8], limits: &DecodeLimits) -> Result<DecodedImage, DecodeError> {
    // Sniff VP8X canvas dimensions BEFORE invoking libwebp. WebPGetFeatures
    // rejects oversized VP8X canvases with VP8_STATUS_BITSTREAM_ERROR (which
    // surfaces as corruptInput); this pre-check produces the canonical
    // imageTooLarge required by Spec §3.1.
    if let Some((w, h)) = crate::dimension_sniff::sniff_webp_dimensions(bytes) {
        check_dimensions(w, h, Format::Webp, limits.max_pixels())?;
    }
    unsafe {
        // --- probe bitstream features (width, height, has_alpha) ---
        let mut features: WebPBitstreamFeatures = std::mem::zeroed();
        let status = WebPGetFeatures(bytes.as_ptr(), bytes.len(), &mut features);
        if status != VP8_STATUS_OK {
            return Err(DecodeError::new(
                DecodeErrorKind::CorruptInput,
                Some(Format::Webp),
                format!("WebPGetFeatures status={}", status),
            ));
        }

        let w = features.width as usize;
        let h = features.height as usize;
        let has_alpha = features.has_alpha != 0;

        check_dimensions(w, h, Format::Webp, limits.max_pixels())?;

        // Decode straight into the buffer that is returned, instead of
        // into a libwebp allocation that is then copied.
        let bpp = if has_alpha { 4 } else { 3 };
        let too_big = || {
            DecodeError::new(
                DecodeErrorKind::CorruptInput,
                Some(Format::Webp),
                "out of memory allocating output buffer",
            )
        };
        let size = w.checked_mul(h).and_then(|n| n.checked_mul(bpp)).ok_or_else(too_big)?;
        let stride = c_int::try_from(w * bpp).map_err(|_| too_big())?;
        let mut data: Vec<u8> = Vec::new();
        data.try_reserve_exact(size).map_err(|_| too_big())?;
        data.resize(size, 0);

        let out_ptr = if has_alpha {
            WebPDecodeRGBAInto(bytes.as_ptr(), bytes.len(), data.as_mut_ptr(), size, stride)
        } else {
            WebPDecodeRGBInto(bytes.as_ptr(), bytes.len(), data.as_mut_ptr(), size, stride)
        };
        if out_ptr.is_null() {
            return Err(DecodeError::new(
                DecodeErrorKind::CorruptInput,
                Some(Format::Webp),
                if has_alpha { "WebPDecodeRGBA returned null" } else { "WebPDecodeRGB returned null" },
            ));
        }
        Ok(DecodedImage {
            width: w,
            height: h,
            data,
            channels: if has_alpha { Channels::Rgba } else { Channels::Rgb },
            format: Format::Webp,
        })
    }
}
