//! JPEG decoder via the in-tree C shim (`c-src/jpeg_decode_shim.c`),
//! which uses libjpeg-turbo with the canonical `setjmp`/`longjmp`
//! error-recovery pattern.
//!
//! ## Why a C shim and not direct FFI?
//!
//! libjpeg's error model: install an `error_exit` callback; on fatal errors
//! libjpeg invokes it; the callback is expected to call `longjmp` back to
//! a `setjmp` point in the caller, which then returns an error.
//!
//! `longjmp` skips Rust destructors — using it through Rust frames is UB.
//! Earlier versions of this file used a `panic!()` + `catch_unwind`
//! workaround. That works under `cargo test` (panic=unwind) but **breaks
//! under `panic=abort` builds** like cargo-fuzz, where panics SIGABRT and
//! libFuzzer's signal handler intercepts before `catch_unwind` fires.
//!
//! The fix: keep `setjmp`/`longjmp` entirely in C. The shim does the full
//! decode pipeline in one C call; Rust just gets a return code + buffer.
//! Real bug found by fuzzing: `[0xFF, 0xD8]` (bare SOI marker) used to
//! crash the process under panic=abort; now returns `CorruptInput` properly
//! in any build profile.
//!
//! Configures `out_color_space = JCS_RGB`, `dct_method = JDCT_ISLOW` (matches
//! PIL's default; ensures cross-architecture pixel parity). CMYK/YCCK input
//! → `UnsupportedFeature`.

use crate::error::{DecodeError, DecodeErrorKind};
use crate::limits::DecodeLimits;
use crate::types::{Channels, DecodedImage, Format};

use std::os::raw::{c_int, c_uchar, c_void};

// Force the linker to pull in mozjpeg-sys's bundled libjpeg-turbo even though
// this module no longer references any of its symbols directly — our C shim
// in c-src/jpeg_decode_shim.c calls jpeg_create_decompress / jpeg_read_header
// / etc., and without a Rust-side reference, the linker drops mozjpeg-sys's
// static library and the shim's libjpeg calls go unresolved.
#[allow(unused_imports)]
use mozjpeg_sys::jpeg_std_error as _force_libjpeg_link;

// Return codes from the C shim. Must stay in sync with c-src/jpeg_decode_shim.c.
const RID_OK: c_int = 0;
const RID_ERR_CMYK: c_int = -1;
const RID_ERR_TOO_LARGE: c_int = -2;
const RID_ERR_UNEXPECTED_COMPONENTS: c_int = -3;
const RID_ERR_ALLOC: c_int = -4;
const RID_ERR_BAD_HEADER: c_int = -5;
const RID_ERR_LIBJPEG_BASE: c_int = 1000;

extern "C" {
    fn rid_decode_jpeg(
        bytes: *const c_uchar,
        len: usize,
        max_pixels: usize,
        out_width: *mut u32,
        out_height: *mut u32,
        alloc: extern "C" fn(*mut c_void, usize) -> *mut c_uchar,
        alloc_ctx: *mut c_void,
    ) -> c_int;
}

/// Allocation callback for the shim: sizes the output `Vec` once the image
/// dimensions are known, so libjpeg writes scanlines straight into the buffer
/// that is returned to the caller instead of into a second copy.
///
/// Returns null if the memory is not available. It cannot unwind: the only
/// allocation is the fallible `try_reserve_exact`, and `resize` then stays
/// within the reserved capacity. Zero-filling means a decode that fails part
/// way never leaves uninitialised bytes behind the `Vec`'s length.
extern "C" fn alloc_output(ctx: *mut c_void, size: usize) -> *mut c_uchar {
    // SAFETY: `ctx` is the `&mut Vec<u8>` passed by `decode_jpeg` below, which
    // does not touch the Vec again until `rid_decode_jpeg` has returned.
    let data = unsafe { &mut *(ctx as *mut Vec<u8>) };
    if data.try_reserve_exact(size).is_err() {
        return std::ptr::null_mut();
    }
    data.resize(size, 0);
    data.as_mut_ptr()
}

pub(crate) fn decode_jpeg(bytes: &[u8], limits: &DecodeLimits) -> Result<DecodedImage, DecodeError> {
    let max_pixels = limits.max_pixels();
    if bytes.is_empty() {
        return Err(DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            "empty input",
        ));
    }

    let mut width: u32 = 0;
    let mut height: u32 = 0;
    let mut data: Vec<u8> = Vec::new();

    // SAFETY: rid_decode_jpeg never reads past bytes.as_ptr() + bytes.len()
    // (libjpeg's mem source is bounded by the len argument). It writes to
    // width and height, and to the buffer `alloc_output` hands it, which is
    // `data` sized to exactly the bytes libjpeg will write. `data` is not
    // otherwise touched until the call returns, and is dropped here on error.
    let rc = unsafe {
        rid_decode_jpeg(
            bytes.as_ptr(),
            bytes.len(),
            max_pixels,
            &mut width,
            &mut height,
            alloc_output,
            &mut data as *mut Vec<u8> as *mut c_void,
        )
    };

    if rc != RID_OK {
        return Err(map_shim_error(rc, max_pixels));
    }

    let width = width as usize;
    let height = height as usize;
    if data.len() != width * height * 3 {
        return Err(DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            "decoded size does not match the reported dimensions",
        ));
    }

    Ok(DecodedImage {
        width,
        height,
        data,
        channels: Channels::Rgb,
        format: Format::Jpeg,
    })
}

fn map_shim_error(rc: c_int, max_pixels: usize) -> DecodeError {
    match rc {
        RID_ERR_CMYK => DecodeError::new(
            DecodeErrorKind::UnsupportedFeature,
            Some(Format::Jpeg),
            "CMYK color space",
        ),
        RID_ERR_TOO_LARGE => DecodeError::new(
            DecodeErrorKind::ImageTooLarge,
            Some(Format::Jpeg),
            format!("declared dimensions exceed MAX_PIXELS = {}", max_pixels),
        ),
        RID_ERR_UNEXPECTED_COMPONENTS => DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            "unexpected output_components (libjpeg returned non-RGB)",
        ),
        RID_ERR_ALLOC => DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            "out of memory allocating output buffer",
        ),
        RID_ERR_BAD_HEADER => DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            "jpeg_read_header returned non-OK (corrupt header)",
        ),
        x if x >= RID_ERR_LIBJPEG_BASE => DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            format!("libjpeg fatal error msg_code={}", x - RID_ERR_LIBJPEG_BASE),
        ),
        _ => DecodeError::new(
            DecodeErrorKind::CorruptInput,
            Some(Format::Jpeg),
            format!("unknown jpeg shim error code: {}", rc),
        ),
    }
}
