// Group 6 — caller-supplied resource limits (`decode_with_limits`).
//
// The default limits must reproduce `decode` exactly; lowered limits must
// reject with `imageTooLarge` before/without producing pixels.

use rosetta_squint_decode::*;

#[path = "testkit.rs"]
mod testkit;

const FORMATS: [&str; 7] = ["bmp", "gif", "heic", "jpeg", "png", "tiff", "webp"];

#[test]
fn default_limits_match_decode() {
    let limits = DecodeLimits::default();
    assert_eq!(limits.max_pixels(), MAX_PIXELS);
    assert_eq!(limits.heic_fuel(), None);
    for format in FORMATS {
        for key in testkit::list_valid_fixtures(format) {
            let input = testkit::read_fixture(&key);
            assert_eq!(decode(&input), decode_with_limits(&input, &limits), "{key}");
        }
    }
}

#[test]
fn max_pixels_cannot_exceed_spec_cap() {
    let limits = DecodeLimits::default().with_max_pixels(usize::MAX);
    assert_eq!(limits.max_pixels(), MAX_PIXELS);
}

#[test]
fn lowered_pixel_cap_rejects_every_format() {
    let mut checked = 0;
    for format in FORMATS {
        for key in testkit::list_valid_fixtures(format) {
            let input = testkit::read_fixture(&key);
            let full = decode(&input).unwrap_or_else(|e| panic!("{key}: {e}"));
            let pixels = full.width * full.height;

            // A cap exactly at the image's size still decodes, byte-identically.
            // HEIC is excluded: its pre-decode sniff reads the coded size from
            // the first `ispe` box, which is padded up to the HEVC block size
            // and so can exceed the displayed size (16x16 is coded as 64x64).
            if format != "heic" {
                let at = DecodeLimits::default().with_max_pixels(pixels);
                assert_eq!(decode_with_limits(&input, &at).as_ref(), Ok(&full), "{key} at cap");
            }

            // One pixel less is rejected as imageTooLarge.
            let below = DecodeLimits::default().with_max_pixels(pixels - 1);
            match decode_with_limits(&input, &below) {
                Err(e) => assert_eq!(e.kind, DecodeErrorKind::ImageTooLarge, "{key}: {e}"),
                Ok(_) => panic!("{key}: decoded {pixels} px under a cap of {}", pixels - 1),
            }
            checked += 1;
        }
    }
    assert!(checked >= FORMATS.len(), "no fixtures found");
}

#[test]
fn heic_fuel_budget_is_enforced_and_does_not_change_pixels() {
    let fixtures = testkit::list_valid_fixtures("heic");
    assert!(!fixtures.is_empty());
    for key in fixtures {
        let input = testkit::read_fixture(&key);
        let unmetered = decode(&input).unwrap_or_else(|e| panic!("{key}: {e}"));

        let ample = DecodeLimits::default().with_heic_fuel(Some(u64::MAX));
        assert_eq!(decode_with_limits(&input, &ample).as_ref(), Ok(&unmetered), "{key} metered");

        let starved = DecodeLimits::default().with_heic_fuel(Some(1_000));
        let err = decode_with_limits(&input, &starved).expect_err("1k fuel must not finish a decode");
        assert_eq!(err.kind, DecodeErrorKind::ImageTooLarge, "{key}: {err}");
        assert!(err.detail.contains("fuel"), "{key}: {err}");
    }
}

#[test]
fn fuel_budget_does_not_affect_other_formats() {
    let starved = DecodeLimits::default().with_heic_fuel(Some(1));
    for format in ["bmp", "gif", "jpeg", "png", "tiff", "webp"] {
        for key in testkit::list_valid_fixtures(format) {
            let input = testkit::read_fixture(&key);
            assert_eq!(decode(&input), decode_with_limits(&input, &starved), "{key}");
        }
    }
}

/// On targets Cranelift can build for, build.rs embeds a precompiled HEIC
/// module and run time must use it instead of compiling. A silent fallback to
/// the JIT would bring back about 80 MB of retained compiler memory.
#[test]
fn heic_module_is_precompiled_on_supported_hosts() {
    let bytes = std::fs::read("fuzz/corpus/decode_any/16x16.heic").expect("fixture");
    rosetta_squint_decode::decode(&bytes).expect("decode");
    let source = rosetta_squint_decode::heic_module_source();
    if cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
        assert_eq!(source, Some("precompiled"));
    } else {
        assert!(source.is_some());
    }
}
