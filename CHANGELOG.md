# Changelog

All notable changes to rosetta-squint go here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.3.1] — Unreleased

**Restores every released hash that a later release changed.** A released hash must never
change (`squint/SPEC.md` §1). Releases 1.1.5, 1.1.6 and 1.1.8 each changed some, to make a
port agree with the others. This release reverts all three, so every port again returns the
hash it first returned for each input.

- **crates.io:** `rosetta-squint-hash` **1.0.2 → 1.0.3**, `rosetta-squint-decode` and
  `rosetta-squint` **1.3.0 → 1.3.1**.
- **npm:** `rosetta-squint-decode` **1.1.1 → 1.1.2**, `rosetta-squint` **1.1.2 → 1.1.3**.
- **Maven Central:** `rosetta-squint-hash` **1.0.2 → 1.0.3**, `rosetta-squint-decode`
  **1.1.2 → 1.1.3**, `rosetta-squint` **1.1.4 → 1.1.5**.
- **PyPI:** `rosetta-squint-hash` **1.1.0 → 1.1.1**, `rosetta-squint` **1.1.3 → 1.1.4**
  (requires hash ≥ 1.1.1).
- **Go:** `imagedecode` and `squint` **v1.3.1**. **Swift:** tag **`v1.3.1`**.

npm `rosetta-squint-hash` and Go `imagehash` never changed a hash and are not re-cut.

The cost: hashes stored with a reverting release for the affected inputs change back. That
means 1.1.8–1.3.0 for transparent PNGs and GIFs (about two days), PyPI hash 1.1.0 for images
taller than 100:1, and the 1.1.6 crop-rounding releases for `crop_resistant_hash` (about six
weeks).

### Fixed (reverts 1.1.5)
- **Python (`rosetta-squint-hash`):** images more than 100× taller than wide hash as in
  1.0.1 and earlier, with the vertical resize pass first, on any Pillow version. Checked
  against 1.0.1 on Pillow 12.3.0 over every hash fixture, algorithm and size plus 12
  synthetic tall images (2,432 values, 0 differences). Every other input is unaffected.

### Fixed (reverts 1.1.6)
- **Rust, Java, Swift `crop_resistant_hash`:** crop boxes round half away from zero again,
  as before 1.1.6 (crates hash 1.0.0, Maven hash 1.0.1). Affects images whose segment boxes
  land on exact `.5` coordinates. Go and JS always rounded half to even and are unchanged.

### Fixed (reverts 1.1.8)
- **Rust, Go, JS, Java, Swift:** palette PNGs with tRNS, colour-key PNGs (colour types 0
  and 2) and transparent GIFs hash as they did before 1.1.8. The umbrellas no longer drop
  the decoder's alpha, and the decoders again return the pre-1.1.8 pixels for colour-key
  PNGs.
- **Rust, Go, JS, Java, Swift:** GIFs whose first frame is smaller than the logical screen
  decode and hash as before 1.1.8. Rust again clips, rather than refuses, a first frame
  extending beyond the screen.
- Hashes stored with 1.1.8 through 1.3.0 for those images (about two days of releases)
  change back. Hashes stored with any earlier release, and every other hash, are
  unaffected.

### Tests
- New `squint/spec/legacy.json` and `hash/spec/legacy.json` freeze each port's own value
  wherever it has always differed from the reference goldens. Every port's golden test asserts it, so CI fails on
  any change to a released hash. Each value was produced by the pre-1.1.8 code and checked
  byte-for-byte against this release.
- The ten decode fixtures 1.1.8 added (duplicates of `squint/spec/fixtures` files) are
  removed from the decode spec, since their goldens encoded the reverted pixels.

## [1.3.0] — 2026-12-08 (crates.io only)

Rust only: **`rosetta-squint-decode` 1.2.0 → 1.3.0** and **`rosetta-squint` 1.2.0 → 1.3.0**.
No hash or pixel output changes relative to 1.2.0.

### Changed
- Minimum supported Rust lowered from **1.95 to 1.88** for `rosetta-squint-decode` and
  `rosetta-squint`, so both build with the Rust packaged in Ubuntu 24.04 (up to 1.91) and
  26.04 (1.93). `rosetta-squint-hash` stays at 1.84.
- The HEIC WebAssembly runtime moves from wasmtime 48 to the **wasmtime 36 LTS** line,
  which receives security fixes until about August 2027. wasmtime 48 needed Rust 1.95 and
  was the only dependency above 1.88. Decode speed is unchanged (the module is still
  compiled ahead of time) and HEIC output is byte-identical.
- Dependabot no longer proposes wasmtime major versions; patch releases on the LTS line
  still arrive. The next move is to the 48 LTS line, deliberately.

### Fixed
- The build-time copy of wasmtime now enables `component-model`, matching the runtime copy
  (where `wasmtime-wasi` enables it). wasmtime 36 refuses a precompiled module built with
  different features, which would have silently fallen back to run-time compilation
  (about 2 s and 60 MB extra per process).

## [1.2.0] — 2026-12-08

Rust: **`rosetta-squint-decode` 1.1.3 → 1.2.0**, **`rosetta-squint-hash` 1.0.1 → 1.0.2**
and **`rosetta-squint` 1.1.3 → 1.2.0** on crates.io (1.1.3 of decode and umbrella was
never published there; this release also carries the 1.1.8 fix below). No hash or pixel
output changes; the default limits are unchanged, so `decode()` behaves as before and
the cross-port `MAX_PIXELS` in `decode/spec/SPEC.md` §3.1 still holds.

Go and Swift: first releases outside users can actually install (see Fixed). Go module
versions track crates.io: `hash/go/imagehash` **v1.0.2**, `decode/go/imagedecode`
**v1.2.0**, `squint/go/squint` **v1.2.0**; Swift via git tag **`v1.2.0`**.

### Added

- `DecodeLimits` and `decode_with_limits()` (decode crate), `decode_to_image_with_limits()`
  and a `DecodeLimits` re-export (umbrella crate). Callers decoding untrusted input can lower
  the pixel cap below `MAX_PIXELS` (it cannot be raised) and set a HEIC fuel budget that bounds
  the CPU time of the WebAssembly HEVC decoder. Exceeding either returns `ImageTooLarge`.
  At the default cap a 33 KB PNG still costs about 1 GB of peak memory through decode + hash.
- `heic_module_source()` reports whether the HEIC module was loaded precompiled or compiled
  at run time.

### Changed

- Peak memory for decode + hash is now close to the decoded image itself. A 12-megapixel
  JPEG or PNG went from about 135 MB to about 50 MB, and the 268-megapixel worst case from
  about 2.7 GB to about 1 GB. Every hash is unchanged.
  - Hashing no longer builds two full RGB copies and a grayscale copy of the image: rows are
    converted and resized as they are read (`phash`, `phash_simple`, `dhash`,
    `dhash_vertical`, `average_hash`, `colorhash`, and the three `whash` variants).
    `crop_resistant_hash` still uses full-size buffers.
  - JPEG and WebP decode straight into the returned buffer instead of a second one that was
    then copied. PNG, GIF and TIFF hand over the decoder's buffer instead of cloning it, and
    GIF and TIFF drop alpha in place.
- HEIC: the WebAssembly module is compiled to native code by `build.rs` and embedded, instead
  of being compiled the first time a HEIC image is decoded. The first HEIC decode in a
  process went from about 0.6 s and 84 MB to under 10 ms and 16 MB; the 68 MB difference was
  compiler working memory that stayed in the process. The precompiled code targets the
  baseline CPU of the build target. If it cannot be built or loaded (cross-compiling to
  another architecture, or `ROSETTA_SQUINT_HEIC_JIT` set at build time) the module is
  compiled at run time as before.
- HEIC: there is now one fuel-metered module for both `decode()` and `decode_with_limits()`;
  `decode()` runs it with an effectively unlimited budget.
- Building `rosetta-squint-decode` now also builds wasmtime for the build host.

### Fixed
- Go: the `squint/go/squint` module required its sibling modules at `v0.0.0` through
  `replace` directives, which Go ignores in dependencies, and nested modules need
  path-prefixed tags (`squint/go/squint/vX`) that had never been pushed, so `go get`
  could not resolve any of the three modules. It now requires tagged versions and
  releases push per-module tags.
- Swift: SwiftPM can only consume a git URL with a `Package.swift` at the repository
  root. A root manifest now exposes `RosettaSquint`, `RosettaSquintDecode` and
  `RosettaSquintHash`.
- JPEG: the C shim leaked the whole output buffer (width × height × 3 bytes) whenever libjpeg
  hit a fatal error after decoding had started, because the buffer pointer was a non-`volatile`
  local read after `longjmp`. A truncated or corrupt 4000×4000 JPEG leaked 48 MB per call.
- BMP RLE: the intermediate index buffer used 8 bytes per pixel instead of 1.
- HEIC: the decoded size reported by the WebAssembly module is now checked against the pixel
  cap before the host allocates for it, and inputs over 2 GiB are rejected up front.
- PNG, GIF and TIFF decoders now receive an allocation limit derived from the pixel cap.

## [1.1.8] — 2026-12-07

> **Reverted in 1.3.1.** This release changed released native hashes, which
> `squint/SPEC.md` §1 forbids. 1.3.1 restores the pre-1.1.8 values.

Transparency-key hash fix. Affects the native decode and umbrella packages:
**crates.io** `rosetta-squint-decode` and `rosetta-squint` (shipped in **1.2.0**; 1.1.3 was
skipped),
**npm** `rosetta-squint-decode` **1.1.0 → 1.1.1** and `rosetta-squint`
**1.1.1 → 1.1.2**, **Maven Central** `rosetta-squint-decode` **1.1.1 → 1.1.2** and
`rosetta-squint` **1.1.3 → 1.1.4**, and git tag **`v1.1.8`** (Go / Swift consumers: see 1.2.0). PyPI is
the reference and is not re-cut; `rosetta-squint-hash` is unchanged everywhere.

### Fixed

- **Rust, Go, JS, Java, Swift — palette PNGs with tRNS and transparent GIFs now
  hash like the Python reference.** Pillow keeps palette transparency as a key on a
  `P` image and `rosetta_squint_hash` hashes `convert("RGB")`, so a transparent
  pixel hashes as its palette colour. The native decoders return RGBA for these
  (decode SPEC §11/§12) and the native hashers composited that alpha onto black,
  turning every transparent pixel black. The umbrellas now drop the alpha channel
  for GIF and for PNG colour types 0/2/3 before hashing (new `squint/SPEC.md` §2).
  **Native hashes of such images change** — to the value the Python package has
  always produced. Embedders that call `decode_to_image` (Rust) get the same
  canonical image. Native-port stored hashes for those images should be recomputed.
- **Rust, Go, JS, Java — PNG colour-key tRNS (colour types 0 and 2) no longer
  becomes alpha.** Pillow ignores the key (`L` / `I;16` / `RGB` + `info`); the
  decoders synthesized an alpha channel from it (JS also zeroed the RGB of keyed
  pixels; JS now removes only a CRC-valid tRNS that Pillow would read). They now
  return the opaque samples. 16-bit grayscale with a key clips
  to 255 like Pillow's `I;16 → L` (Go previously shifted).
- **Rust, Go, JS, Java, Swift — GIFs whose first frame is smaller than the logical
  screen.** Pixels outside the frame take the transparency index (else index 0),
  as Pillow does, instead of the background-colour index; Go returned only the
  frame rectangle and ignored a local-only colour table. The transparency index
  is now sticky across Graphic Control Extensions before the first image, as in
  Pillow (a later GCE without the flag cleared it). Rust now refuses a first
  frame that extends beyond the logical screen, like the other ports (it
  returned a clipped image). Decode SPEC §12 states the rules.
- **Go — palette PNG alpha detection** scans the palette instead of the first
  pixel (output channels could differ; hashes were unaffected).

### Tests

- **`squint/spec/goldens.json`: 167 hash vectors** (phash / dhash / average_hash /
  colorhash) over the new `squint/spec/fixtures` (palette + tRNS single / multi /
  full alpha and 1/4-bit, colour-key gray 1/2/4/8/16-bit and RGB 8/16-bit, LA,
  RGBA, 16-bit, GIF transparency / animation / local palette / offset frame,
  BMP 1/8/24/32-bit and gray, RGB / gray / CMYK JPEG, WebP, TIFF) plus every valid
  decode fixture for PNG, GIF, BMP, JPEG and WebP. Generated from the Python
  reference by `squint/spec/regenerate.py` (`--check` for drift) and asserted by
  every port's suite (Rust also through `decode_to_image`; JS through both
  entries). CMYK JPEG and palette TIFF are `exact_or_error`: native ports refuse
  them (squint/SPEC.md §4).
- **Decode fixtures:** colour-key PNGs (gray 1/2/8/16-bit, RGB 8/16-bit), a
  partial-alpha palette PNG and three GIFs (offset frame with and without
  transparency, local-only palette) with regenerated decode goldens.

## [1.1.7] — 2026-10-29

Maven Central only: **`rosetta-squint-decode` 1.1.0 → 1.1.1** and **`rosetta-squint`
1.1.2 → 1.1.3**. No other registry is affected. Verified after publish with
`tools/maven-consumer-check` against Maven Central and an empty local repository.
**Java users of either artifact should upgrade**: no earlier version resolves its
runtime dependencies.

### Build

- **`central-publishing-maven-plugin` 0.11.0 → 0.12.0** (#97). GitHub's
  `ubuntu-24.04` image moved to Maven 3.10.0, under which 0.11.0 bundled
  `maven-metadata-local.xml` at the artifact level and Central rejected the
  deployment ("Bundle has content that does NOT have a .pom file"). This blocked the
  1.1.6 Maven publish until fixed.

### Fixed

- **Java (Maven Central) — `rosetta-squint` and `rosetta-squint-decode` published POMs
  had no runtime dependencies.** Both modules build a CLI fat jar with `maven-shade`,
  which by default also swaps the POM that `install`/`deploy` publish for a
  dependency-reduced copy dropping everything it bundled into the CLI jar. The
  published artifacts are thin jars, so a project depending on them got only their
  own classes: `rosetta-squint` 1.0.0 – 1.1.2 lacked `rosetta-squint-hash` and
  `rosetta-squint-decode` (consumers could not compile against it), and
  `rosetta-squint-decode` 1.1.0 lacked `jna`, `imageio-tiff` and the Chicory
  `runtime`/`wasi` that its TIFF, WebP and HEIC paths need. Shade now runs with
  `createDependencyReducedPom=false`; the fat CLI jars are unchanged.
  `rosetta-squint-hash` does not use shade and was never affected.

### Tests

- **`tools/maven-consumer-check`**: a downstream project that depends only on
  `io.github.wmetcalf:rosetta-squint` and hashes a PNG, a TIFF and a HEIC through it.
  Runs in `squint-ci` (Java) against the freshly installed modules. It fails to
  compile against the old POMs (`cannot access …hash.ImageHash`).

## [1.1.6] — 2026-10-28

> **Reverted in 1.3.1.** This release changed released `crop_resistant_hash` values,
> which `squint/SPEC.md` §1 forbids. 1.3.1 restores the original rounding.

H-H1 crop-rounding fix. Affects **`rosetta-squint-hash`** on **crates.io (1.0.0 → 1.0.1)**,
**Maven Central (1.0.1 → 1.0.2)** and the **Swift tag `v1.1.6`**, plus the Maven umbrella
**`rosetta-squint` (1.1.1 → 1.1.2)**, whose exact pin on the hash artifact moves to 1.0.2
so umbrella users get the fix. The crates.io umbrella is not re-cut: its `1.0.0` caret
requirement already resolves hash 1.0.1. PyPI, npm and Go were already correct and are
not re-cut.

### Fixed

- **Rust, Java, Swift — `crop_resistant_hash` crop boxes now round half to even (H-H1).**
  SPEC §3.4 requires Python `round()` semantics when scaling segment bounding boxes
  back to the source image. Go and JS did this; Rust (`f64::round`), Java
  (`Math.round`) and Swift (`.rounded()`) rounded exact `.5` coordinates up, so on
  images whose box edges land on `.5` (e.g. a 150-px or 10-px dimension) those three
  ports returned a different `crop_resistant_hash` from Python, Go and JS. They now
  use `round_ties_even` / `Math.rint` / `.rounded(.toNearestOrEven)`. **Stored
  `crop_resistant_hash` values from the Rust, Java and Swift packages change for such
  images**, to the value the other three ports already produced. SPEC §3.4 claimed the
  Rust port was already correct; corrected.

### Tests

- **Extreme-aspect hash fixtures.** `hash/spec/fixtures/aspect-*` (3:1, 120:1, 240:1
  tall; 120:1 wide), generated by `hash/spec/synth_aspect.py`. No fixture was taller
  than 2:1 before, so no port's goldens could see Pillow's resize pass reorder
  (SPEC §Step 4). The tall ones fail published `rosetta-squint-hash` 1.0.1 on 68
  cases; the wide one exposed H-H1 above. Two of them join the 6-port
  `cross-squint-diff` default set (140 checks, was 70).
- **`crop-boundary-150.png` is back in the `crop_resistant_hash` goldens**, excluded
  since it was added because of H-H1.
- **Python — `hash/python/tests/test_goldens.py` checks every algorithm, fixture and
  size against `goldens.json`** (1,249 cases). The Python package's own suite
  previously checked only `whash_db4_robust` against the goldens.
- **Weekly `pypi-drift` workflow.** A fresh `pip install rosetta-squint
  rosetta-squint-hash` from PyPI on Python 3.11 and 3.13, i.e. whatever Pillow /
  numpy / scipy / PyWavelets users resolve that day, run against the hash goldens and
  (via `tools/pypi-drift/check_decode.py`) the decode goldens. Every other CI job
  installs exact pins, so a dependency release inside the shipped ranges that moved a
  hash would otherwise pass CI and reach users unnoticed. HEIC is skipped there:
  the umbrella decodes it with system libheif, which does not match the goldens
  (decode/spec/HEIC_REPRODUCIBILITY.md).

## [1.1.5] — 2026-10-28

> **Hash change reverted in 1.3.1.** The 100:1 change below altered released Python hashes,
> which `squint/SPEC.md` §1 forbids. 1.3.1 restores them. The Pillow 13 pass-order pin
> (inputs between about 2:1 and 100:1) is kept: it is what keeps those hashes unchanged.

Pillow security sweep. Affects **`rosetta-squint-hash`** (PyPI 1.0.1 → 1.1.0) and
**`rosetta-squint`** (umbrella, PyPI 1.1.2 → 1.1.3) on **PyPI only**: the shipped Pillow
pin and Python floor change. crates.io, npm, Maven Central and the Go/Swift tags carry
no change and are not re-cut. The umbrella's floor on `rosetta-squint-hash` rises to
`>=1.1.0` so an umbrella install always pulls the pass-order fix below.

### Security (dependencies)

- **Python — Pillow `12.3.*` → `>=13.0,<14`** across the shipped `rosetta-squint-hash`
  and `rosetta-squint` pins and the decode/hash spec tooling (`==13.0.0`). Clears the
  Pillow 13.0.0 advisory batch flagged by `pip-audit` (CVE-2026-96636 … -96644, -96778,
  -112398, -114501, GHSA-78g4-xqwv-q3g8), including the critical
  GHSA-v9pv-5gc8-w2m6 (stale native image storage reused after mode transitions) and
  the JPEG decoder buffer overflow, both reachable from `Image.open` on untrusted input.
  Pillow 13 drops Python 3.10, so both packages now require **Python ≥ 3.11**.

### Fixed

- **Python — hash output no longer depends on the installed Pillow's resize pass
  order.** Pillow 13.0 runs the vertical Lanczos pass before the horizontal one on
  inputs taller than ~2:1, which changed `average_hash` / `dhash` / `phash` /
  `crop_resistant_hash` for such images relative to Pillow ≤ 12.3, `spec/SPEC.md`
  §Step 4 and all five native ports. `rosetta_squint_hash` now issues the two passes
  explicitly (`_spec_resize`), so it matches the spec and the other ports on every
  Pillow version. Verified: decode and hash goldens are byte-identical under Pillow
  12.3.0 and 13.0.0; only the recorded `pillow_version` stamp changes.
- **Python — images taller than 100:1 now hash the same as the native ports.**
  Pillow ≤ 12.3's `Image.resize` also reorders the passes, when the source is more
  than 100× taller than wide and the height shrinks, so `rosetta-squint-hash` ≤ 1.0.1
  disagreed with every native port on such images. `_spec_resize` fixes this case
  too. **Stored Python hashes of images taller than 100:1 will change** (to the value
  every other port already produced). All other inputs hash identically to 1.0.1:
  checked across the hash fixtures, the full decode corpus (140 valid files, all
  formats, through the umbrella) and generated odd-shaped and RGBA images. New test
  `test_very_tall_input_matches_go_port` pins a 240:1 input to the Go port's hashes.

### Changed

- **Python (`rosetta-squint`) — an oversized WebP now raises
  `PIL.Image.DecompressionBombError` instead of `OSError`.** Pillow 13 rejects it in
  its pixel-limit check before libwebp sees it. `DecompressionBombError` does not
  subclass `OSError`, so callers that catch only `OSError` around `decode_*` / hash
  calls should also catch it. The input is still rejected.

Landed in CI via #92; the 100:1 note and test in #93.

## [1.1.4] — 2026-10-05

Security-advisory patch. Affects **`rosetta-squint-decode`** and **`rosetta-squint`**
(umbrella) on **crates.io only**, 1.1.1 → 1.1.2 each. PyPI, npm, Maven Central and the
Go/Swift tags carry no change and are not re-cut: only the Rust ports embed Wasmtime.

### Security (dependencies)

- **Rust — `wasmtime` / `wasmtime-wasi` `46` → `>=48.0.4, <49`** (resolves to 48.0.5),
  clearing seven RustSec advisories against the WASM host that runs libheif for HEIC:
  **RUSTSEC-2026-0327** (critical 9.3, native stack buffer overflow from an unvalidated
  component async callback result count), -0316, -0321, -0322, -0323, -0324 and -0314.
  The 46.x line had aged out of Wasmtime's support window and received no fix.

  48 is a Wasmtime **LTS** release (24-month security backports, to ~Aug 2028) rather
  than a 2-month normal release. Future Wasmtime advisories should therefore land as
  lockfile-only bumps inside the range instead of forcing a range change each time.
  The HEIC suite is byte-exact against the goldens on the new runtime; the
  `libheif_decode.wasm` binary is unchanged.

- **`rosetta-squint` now requires `rosetta-squint-decode` `1.1.2`** (was `1.1.0`), so
  resolving the umbrella can no longer select a decode release with the vulnerable runtime.

### Changed

- **`rust-version` raised to 1.95** for both crates (decode declared 1.70, the umbrella
  1.83). The old values were already inaccurate: Wasmtime 46 required 1.94. 1.95 is
  Wasmtime 48's floor and the floor of the resolved dependency tree. A new `msrv (rust)`
  CI job now builds each crate on exactly its declared `rust-version`.
- `rosetta-squint-decode`: behavior-identical clippy tidies in the BMP stride/RLE and
  16-bit gray+alpha PNG paths (`div_ceil`, `is_multiple_of`, `as_chunks`). Raising the
  MSRV enabled these MSRV-gated lints; the BMP/PNG goldens are byte-identical.

Landed in CI via #79.

## [1.1.3] — 2026-08-29

Affects **`rosetta-squint-hash`** on **Maven Central only** (1.0.0 → 1.0.1). PyPI
(1.0.1), npm (1.0.0) and crates.io (1.0.0) carry no change this round and are not
re-cut — the shipped artifact changed for the JVM port alone.

### Fixed

- **Java — compiled to release 17 instead of 21.** The `1.0.0` jar on Maven Central is
  Java 21 bytecode (class file major version 65). Any consumer building with
  `maven.compiler.release=17` cannot use it: javac rejects it outright with
  *"class file has wrong version 65.0, should be 61.0"*, which then cascades into
  `cannot find symbol` for every hash class. Apache Tika 4.x compiles at release 17, so
  the dependency was unusable there on any clean checkout.

  Nothing in the source requires 21 — the only post-17 construct is a `record`, which is
  Java 16. Rebuilt at `release=17`; all 1,671 tests pass unchanged, and the artifact now
  carries class major 61.

  The 1.0.0 jar stays on Central as-is (Central artifacts are immutable); consumers on
  JDK 21+ are unaffected either way and may stay on it.

## [1.1.2] — 2026-07-13

Security-advisory patch sweep. Affects **`rosetta-squint`** (umbrella, PyPI 1.1.1 → 1.1.2),
**`rosetta-squint-hash`** (PyPI 1.0.0 → 1.0.1), and **`rosetta-squint-decode`**
(crates.io 1.1.0 → 1.1.1). Published per-registry only where the shipped artifact
changed — npm and Maven Central carry no change this round and are not re-cut.

### Security (dependencies)

- **Python — Pillow `12.2.*` → `12.3.*`** (PYSEC-2026-2253 … -2257), across the shipped
  `rosetta-squint-hash` and `rosetta-squint` pins and the spec tooling. Verified
  reproducibility-safe: regenerating the decode and hash goldens under Pillow 12.3.0
  changes only the recorded `pillow_version` stamp — every fixture's decoded-pixel
  sha256 and every perceptual hash is byte-identical to 12.2.0, so the cross-port
  byte-exact guarantee is preserved.

- **Go — `golang.org/x/image` `0.41.0` → `0.43.0`** (GO-2026-5066, GO-2026-5062: TIFF
  panic on out-of-bounds strip offset + missing tile-size limit, both reachable via the
  decode path). Ships to Go consumers via the `v1.1.2` tag. Decode tests remain
  byte-exact against goldens.

- **Rust — `wasmtime-wasi` `45.0.2` → `45.0.3`** (RUSTSEC-2026-0188) and **`anyhow`
  `1.0.102` → `1.0.103`** (RUSTSEC-2026-0190), refreshed in the decode + umbrella
  lockfiles. `rosetta-squint-decode` 1.1.1 also carries a `clippy::byte_char_slices`
  source tidy (behavior-identical). `wasmtime-wasi` / `anyhow` are transitive of the
  decode WASM host; library consumers resolve them from range regardless.

The advisory fixes landed in CI via #6; this entry records the follow-on registry cut.

## [1.1.1] — 2026-06-12

Affects **`rosetta-squint`** (umbrella) — 1.1.0 → 1.1.1. **`rosetta-squint-decode`**
(1.1.0) is unchanged. **`rosetta-squint-hash`**'s published version stays **1.0.0**; it
picks up the same `__version__` hygiene fix below, which ships with its next release.

### Fixed (packaging)

- **Python: ship the PEP 561 `py.typed` marker.** `rosetta_squint` carries inline
  type annotations, but the published 1.1.0 wheel shipped no `py.typed` marker — so
  per PEP 561 type-checkers treated the package as untyped, and downstream consumers
  (e.g. ClippyShot) needed an `import-untyped` override to see its types. The marker
  is now declared via `[tool.setuptools.package-data]` and included in the wheel.

- **Python: `__version__` now derives from installed distribution metadata**
  (`importlib.metadata.version`) instead of a hand-maintained constant that had drifted
  to a stale `"0.1.0"`. `rosetta_squint.__version__` now reports the real package version
  (falling back to `"0.0.0+unknown"` only in an uninstalled source tree). The same fix is
  applied to `rosetta_squint_hash`.

- **npm: ship `dist/` in the umbrella tarball.** The `rosetta-squint` umbrella's
  `package.json` was missing the `files` allowlist its siblings (`rosetta-squint-decode`,
  `rosetta-squint-hash`) already have, so the gitignored `dist/` build output was dropped
  from the published tarball while `main`/`types`/`exports` all point at `./dist/index.js`
  — the package has been unimportable since 1.0.0. Added
  `"files": ["dist", "scripts", "README.md"]`; the tarball now ships `dist/` + the
  `squint-cli` bin and no longer leaks `src/`/`tests/`.

The crates.io / Maven Central / Go / Swift umbrella ports carry no functional change in
1.1.1 — bumped in lockstep so the umbrella release stays coherent across registries. (npm
additionally carries the packaging fix above.)

## [1.1.0] — 2026-06-01

Affects **`rosetta-squint-decode`** and **`rosetta-squint`** (both 1.0.0 → 1.1.0).
**`rosetta-squint-hash`** is unchanged (decode-free) and stays at **1.0.0**.

### Changed — HEIC now decodes through one shared byte-exact WASM

HEIC is decoded by a single repo-controlled WebAssembly module
(`decode/wasm/libheif_decode.wasm` — **libheif 1.21.2 + libde265 1.0.15**,
deblocking + SAO filters ON, single-threaded), run by each port's wasm runtime
(wazero / V8 / wasmtime / Chicory / WasmKit). This replaces per-platform system
libheif (native ports) and `libheif-js` (JS), neither of which was byte-stable:
the emscripten `libheif-js` build *disables* the HEVC in-loop filters, which was
the entire source of the old ±1–2 px JS divergence, and OS-managed libheif could
drift on an unrelated package update. HEIC output is now **bit-identical across
all six ports** and pinned to the repo, not the OS.

- **Output change (why this is a minor, not a patch):** for a given HEIC file the
  decoded bytes — and any perceptual hash derived from them — differ from 1.0.0.
  Other formats (PNG/JPEG/WebP/TIFF/GIF/BMP) are byte-identical to 1.0.0. The JS
  port's previous ±2 px HEIC tolerance is gone; it is now exact.
- **Dependency change:** the system `libheif` requirement is dropped; each port
  instead carries a pure wasm runtime (no native/system codec needed for HEIC).
- **Security:** libheif 1.21.2 includes the CVE-2025-68431 fix.

### Fixed (security/supply-chain)

- Go: `golang.org/x/image` 0.40.0 → 0.41.0 (GO-2026-5032).
- Rust: `wasmtime` → 45 (RUSTSEC-2026-0086 / -0087); `libheif-rs` dropped.
- JS (dev): `vitest` 2 → 4.1.8 (GHSA-5xrq-8626-4rwp).

## [1.0.0] — 2026-05-26

Initial public release across PyPI, crates.io, npm, and Maven Central.

This release rolls up the work from three external/fresh-eyes security audits
(Raptor, GPT-5.4, Claude Opus 4.7) on the merged `hash/` + `decode/` + `squint/`
codebase, plus the cross-port rename from `rosetta-image-{hash,decode}` to
`rosetta-squint-{hash,decode}` (Java `io.rosetta` → `io.github.wmetcalf`). The
raw audit reports are kept internal; this changelog lists the per-finding fix
status.

### Breaking changes

The hardening surfaced four contract violations whose fixes change public-API
shape. Callers consuming any of the affected ports as a library should plan a
migration:

- **Swift `ImageMultiHash`** lost `Hashable` conformance. The previous
  conformance was unsound — `==` calls similarity-threshold `matches()` which
  is non-reflexive/non-transitive/non-symmetric, so `a == b` did not imply
  `a.hashValue == b.hashValue`. Storing an `ImageMultiHash` in a `Set` or as a
  `Dictionary` key produced undefined behavior. `Hashable` is gone; use
  `segmentHashes` element-wise comparison for true identity, `matches()` for
  similarity.
- **Swift `ImageMultiHash.init(segmentHashes:)`** now `throws` —
  `ImageHashError.shapeMismatch` is raised on empty input. The previous
  behavior trapped via `precondition`. Callers must add `try`.
- **Swift `ImageMultiHash.bestMatch(_:)`** now `throws` on empty input
  (previously trapped via `precondition`).
- **Go `BestMatch(others []ImageMultiHash)`** now returns
  `(ImageMultiHash, error)` instead of `ImageMultiHash`. Empty `others`
  produces a typed error instead of a runtime panic.
- **JS `new ImageMultiHash(segmentHashes)`** throws `ImageHashError("ShapeMismatch")`
  on empty input. Previously the empty case slipped through and downstream
  `.bitCount()` access threw a less-helpful `TypeError`.
- **Java `ImageMultiHash.equals` / `hashCode`** Javadoc now documents the
  non-symmetric similarity-based equality and warns against use as a
  `HashMap`/`HashSet` key. No behavioral change — the contract violation
  always existed; the docs now call it out.

### Cross-port behavior changes (deliberate spec changes)

- **`SNAP_EPS = 1e-10`** snap-to-threshold tie-break added to `phash`,
  `phash_simple`, `whash_db4`, and `whash_db4_robust` across all 6 ports.
  The per-bit comparison is now `v > threshold + SNAP_EPS` (deterministic
  bit 0 on tie) rather than strict `v > threshold`. Eliminates
  cross-port FP-noise divergence at large hash sizes (32, 64). Hashes
  computed by upstream `imagehash` for inputs with near-median DCT
  coefficients may differ by ≤ 1 bit from rosetta_squint_hash hashes; the
  cross-port goldens are the new canonical reference. See SPEC.md
  §"Threshold tie-break" for the full rationale.

### Security hardening

#### Decompression-bomb defense

- **`MAX_PIXELS = 256MP`** guard now runs BEFORE the underlying decoder
  allocates the raster, in 7 port × format combos that previously had the
  check after decode: Rust GIF/TIFF, Java GIF/TIFF, JS JPEG/WebP/HEIC.
  Plus Rust/Go/Swift HEIC + Rust/Go/Swift WebP got byte-level header
  sniffers as the native libraries' internal limits (libwebp's 4 G area
  cap, libheif's 32768 per-side cap) would otherwise pre-empt the check
  with `corruptInput`. All 5 missing `too-large.*` fixtures (GIF/HEIC/
  JPEG/TIFF/WebP) ship as Group-4 regression tests.

#### File-input hardening (squint path APIs)

- **`MAX_FILE_SIZE = 256 MiB`** cap added to all 6 squint ports' `decodeFile`
  entry points. Reads larger than the cap are rejected before the bytes hit
  RAM.
- **Non-regular file rejection**: `/dev/zero`, FIFOs, sockets, and block
  devices are now rejected before any read attempt (`S_ISREG`/`isRegularFile`/
  `is_file()`/`isFile()`/`typeRegular`/`IsRegular()` per port). Previously,
  these would either block forever (FIFO without writer) or stream infinite
  bytes into memory (`/dev/zero` until OOM-kill), defeating the size cap
  entirely.

#### FFI bridge hardening

- **Python HEIC**: `libheif`-returning-`struct heif_error`-by-value functions
  now use the proper `HeifError` ctypes Structure instead of `ctypes.c_int64`,
  with `_check_heif()` raising `RuntimeError` on `err.code != 0`. Previously
  the error code, subcode, and message pointer were silently dropped.
- **Python HEIC handle leak window**: `_check_heif` now runs INSIDE the
  `try`/`finally` so a failure after the C call populates the out-pointer
  still releases the handle.
- **Python HEIC stride trust**: libheif-reported `stride` is now validated
  against `width * channels` and `width <= 0` / `height <= 0` are rejected
  before the row-copy loop.
- **JS HEIC**: explicit `decoder.free()` + `img.free()` cleanup in `try/finally`
  instead of waiting on Emscripten GC. Pinned `libheif-js` to exact `1.17.1`
  (was `^1.17.1`) — the private `$$.ptr` access path is version-fragile.
  Defensive `try/catch` around the `$$.ptr` read falls back to
  `hasAlpha = false` if the Emscripten internal layout changes.
- **Java `JPEGDecoder`**: narrowed `catch (Exception e)` to `catch (IOException e)`
  so RuntimeExceptions propagate instead of being silently mapped to
  `corruptInput`.
- **Rust WebP**: returned `width`/`height` from `WebPDecodeRGBA`/`WebPDecodeRGB`
  are now validated against the `WebPGetFeatures` probe before constructing
  the slice — catches an inconsistent libwebp buffer that would otherwise
  produce an OOB read.
- **Rust/Go/Swift HEIC**: post-decode plane dimensions are now validated
  against the handle dimensions before iterating, catching a corrupt input
  that yields a smaller-than-handle plane.

#### Algorithm correctness

- **`crop_resistant_hash` rounding**: Rust, Java, Swift now use banker's
  rounding (round-half-to-even) for segment-bounding-box coordinate scaling,
  matching Python/Go/JS. Previously the three diverged at `.5` ambiguity
  points (e.g., 150×150 inputs produced 3-way port divergence). Spec §3.4
  explicitly mandates banker's rounding.
- **Java `BitPack.unpackFlat`** now validates `hex.length() * 4 >= 14 * secondAxis`
  before parsing. Previously a truncated colorhash hex silently zero-extended
  via `BigInteger.testBit` returning `false` for indices past the bit length.
- **Swift `findAllSegments`** breaks when `findRegionExact` returns empty —
  defense-in-depth against an otherwise-unreachable infinite loop on
  pathological inputs.
- **Rust `f64::total_cmp`** replaces `partial_cmp(b).unwrap()` in `phash`
  and `whash` sorts. Previously NaN coefficients (theoretically reachable
  via crafted malformed pixel buffers) panicked.
- **Swift `hexToBits`** now rejects uppercase hex characters; spec mandates
  lowercase. Other 4 ports already rejected.

#### Buffer-shape validation

- **JS `RgbImage` / Swift `RGBImage`** now have a `validateRgbImage()` /
  `RGBImage.validate()` helper called at every hash function entrypoint.
  Catches `data.length != width * height * channels` mismatches at the API
  boundary instead of silently corrupting hashes (JS) or trapping (Swift).

#### BMP

- **`biClrUsed` clamp**: Java, Go, JS, Swift BMP decoders now clamp
  attacker-controlled `biClrUsed` to the bit-depth maximum (`2`, `16`, `256`
  for 1/4/8-bit). Previously a hostile BMP with `biClrUsed = 0x40000000`
  could request a 12 GB palette allocation.

#### GIF

- **JS / Swift per-frame dimension check**: in-tree GIF decoders now enforce
  `MAX_PIXELS` against frame width/height (not just canvas), and reject
  frames that extend beyond the canvas. Previously a hostile GIF image
  descriptor declaring 65535×65535 within a 16×16 canvas could drive a
  4 GB LZW output allocation.

#### Swift TIFF

- **TIFFClientOpen in-memory bridge**: Swift TIFF decoder now reads from a
  `[UInt8]` buffer via `TIFFClientOpen` instead of writing the input to
  `/tmp/tiff-<uuid>.tif`. Removes the disk-IO requirement (works under
  sandboxing/read-only-fs), eliminates the temp-file leak on SIGKILL, and
  matches the in-memory pattern of the other 4 ports.

#### Go JPEG

- **CMYK SOF marker coverage**: the pre-decode 4-component check now
  covers all 13 SOF marker variants (was 5). A lossless or arithmetic
  4-component JPEG no longer bypasses the rosetta-side CMYK check.

### CI / coverage

- **Top-level `squint-ci.yml`** workflow runs per-port squint tests,
  cross-squint-diff (regression mode), MAX_FILE_SIZE smoke tests against a
  300 MiB sparse file and `/dev/zero`, and dep-audit for the squint Python /
  Rust / JS / Go manifests with a weekly cron.
- **Per-half `ci.yml` dep-audit**: `cargo audit`, `npm audit --audit-level=high`,
  `pip-audit`, and `govulncheck` (Go) on the hash and decode lockfiles, also
  with a weekly cron.
- **Go fuzz harness** at `decode/go/imagedecode/fuzz_decode_test.go` —
  `FuzzDecodeAny` and `FuzzDecodeWithPrefix` mirror the Rust cargo-fuzz
  targets. Run: `go test -run='^$' -fuzz=FuzzDecodeAny -fuzztime=60s`.
- **Rust hash-side fuzz harness** at `hash/rust/rosetta-squint-hash/fuzz/`
  with three targets: `hex_to_hash`, `hex_to_flathash`, `hex_to_multihash`.
- **Python squint HEIC tests** in `squint/python/tests/test_squint.py`:
  7 new tests cover the ctypes-libheif bridge (happy path, RGBA path,
  lossless, malformed-input rejection, AVIF rejection).
- **Cross-squint-diff grid** extended with `hash_size = 2` for all algorithms
  — 8 new (algo × size) combinations × 2 fixtures = 16 new cross-port
  byte-exact checks. Total: 35 (algo × size) combinations × 2 fixtures = 70
  byte-exact verifications across 6 ports.
- **Hash boundary goldens**: `hash_size = 2` added to all algorithms. Sizes
  32 + 64 deferred for `phash`, `phash_simple`, `whash_db4`, `whash_db4_robust`,
  `crop_resistant_hash` per the per-algorithm divergence table in SPEC.md
  §"Boundary hash sizes".

### Tooling

- **Cross-port-diff harnesses** (both decode and squint sides) now count any
  port-level error as a fixture failure (was silent skip).
- **Bench harness** (`tools/bench/bench.py`): `startup_ms` calculation clamped
  to ≥ 0 to handle measurement noise on very fast cold-start ports.
- **Java classpath probe**: `tools/cross-squint-diff/diff_all_squint.py` and
  `tools/bench/bench.py` now honor `TURBOJPEG_JAR_PATH` / `TURBOJPEG_LIB_PATH`
  env vars and fall back through Debian/Ubuntu/RHEL/macOS-homebrew default
  locations. Previously hardcoded to Debian/x86-64.
- **JS browser entry**: `cropResistantHashBytes(bytes, limitSegments?)` now
  accepts the `limitSegments` argument the node entry has accepted all along.
- **Rust + Go `crop_resistant_hash`**: added the `limit_segments` parameter
  that Java/JS/Swift have. Stable sort by length descending matches Python.
- **Per-port `colorhash`**: `binbits <= 30` upper bound added in all 5
  native ports — prevents shift overflow for absurd binbits.
- **Per-port `1 << binbits` shift guard**: same.
- **JS hash functions**: now reject non-integer `hashSize` / `binbits` early
  (was silently treated as floor int).
- **Hash `unpack_square` perf nit**: linear sqrt loop replaced with
  `usize::isqrt` (Rust 1.84+), `math/bits` equivalent (Go), `Math.sqrt`
  (JS), `Double.squareRoot` (Swift).

### Removed

- The Swift dead `findRegion` function (lines 77-133 of pre-fix
  `FindSegments.swift`).
- JS `postinstall` symlink hack in `squint/js/rosetta-squint/package.json`.
  Replaced by direct `@jsquash/*` + `libheif-js` deps and a hoist-tolerant
  WASM URL resolver.

### Documentation

- Consolidated security/correctness audit (Raptor + GPT-5.4 + Claude Opus
  4.7 reviews + Claude fresh-eyes follow-up) — see [`SECURITY.md`](./SECURITY.md)
  for the per-reviewer breakdown (12 internal + 6 Raptor + 6 GPT-5.4 + 74+
  Claude findings across HIGH/MEDIUM/LOW/coverage-gap tiers), resolved or
  documented in this changelog. Raw audit reports are kept internal.
- `decode/SECURITY.md` updated: Go WebP via `chai2010/webp` is documented
  as bundling libwebp 1.4.0 source (not system libwebp); the original table
  was wrong about this. Fuzz coverage table added.
- `hash/spec/SPEC.md`: new "Boundary hash sizes" section documenting the
  size 2 win + size 32/64 deferred per-algorithm divergence pattern.
- `README.md` performance section: cold-start table with exact reproducible
  `make bench` command (one-shot CLI cost — startup + decode + hash + print).
