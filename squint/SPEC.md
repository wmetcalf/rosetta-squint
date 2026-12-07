# rosetta-squint SPEC (decode + hash)

`rosetta-squint` decodes image bytes (decode/spec/SPEC.md) and hashes the
result (hash/spec/SPEC.md). This file covers only what the umbrella adds
between the two, and the guarantee it makes.

## §1 Guarantee

For identical input bytes, every port returns the same hash hex as the Python
reference — `rosetta_squint` (Pillow `Image.open`) + `rosetta_squint_hash`
(imagehash 4.3.2) — on every version. Stored hashes never change. A
divergence is a bug in the diverging port, never a new expected value.

A port may refuse an input it cannot decode (a typed decode error), but it
must never return a different hash.

## §2 Transparency keys are not alpha

Pillow keeps three kinds of transparency as a *key* on an opaque image rather
than as an alpha channel:

```text
PNG colour type 3 (palette) + tRNS     mode P,  info["transparency"]
PNG colour type 0 / 2 + tRNS           mode L / I;16 / RGB, info["transparency"]
GIF with a GCE transparency index      mode P,  info["transparency"]
```

`rosetta_squint_hash` converts these with `image.convert("RGB")`, which drops
the key: a transparent pixel hashes as its palette (or sample) colour. Only
true alpha images (`RGBA`, `LA`, e.g. PNG colour types 4/6, WebP alpha,
32-bit BMP) are composited onto black before hashing.

The native decoders return RGBA for palette PNGs with tRNS and for GIFs with
transparency (decode/spec/SPEC.md §11, §12). Before hashing, each native
umbrella drops that alpha channel when the input is a GIF or a PNG of colour
type 0, 2 or 3, keeping the RGB the decoder produced for every pixel. The
decoders themselves never synthesize alpha from a colour key (types 0 / 2).

Up to and including rosetta-squint 1.1.2 (crates.io / Maven 1.1.3 / npm
1.1.1) the native ports composited these keys onto black, so palette PNGs
with tRNS, colour-key PNGs (all native ports but Swift) and transparent GIFs
hashed differently from the Python reference. GIFs whose first frame is
smaller than the logical screen also differed (wrong canvas fill; Go also
returned only the frame rectangle).

## §3 Golden vectors

`squint/spec/goldens.json` holds phash (8), dhash (8), average_hash (8) and
colorhash (binbits 4) for:

```text
squint/spec/fixtures/*          synthesized by squint/spec/synth_fixtures.py
decode/spec/fixtures/{png,gif,bmp,jpeg,webp}/valid/*
```

Every port's test suite asserts every vector. `native` is `exact` (the hex
must match) or `exact_or_error` (a native port may refuse the input, see §4).
`python squint/spec/regenerate.py --check` must report no drift; never
regenerate to accept a changed hash.

## §4 Known gaps (native ports)

```text
CMYK / YCCK JPEG          refused by every native port (decode error)
palette TIFF              refused by the Rust port
TIFF with alpha           not covered by decode SPEC v1 (§15: RGB / gray only)
```

TIFF with an alpha channel (RGBA, LA, associated alpha) is outside the
decode v1 subset and has no golden vector; native output for it is not
guaranteed to match the reference.
