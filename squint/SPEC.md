# rosetta-squint SPEC (decode + hash)

`rosetta-squint` decodes image bytes (decode/spec/SPEC.md) and hashes the
result (hash/spec/SPEC.md). This file covers only what the umbrella adds
between the two, and the guarantee it makes.

## §1 Guarantee

**A released hash never changes.** For identical input bytes, every version
of a port returns the hash that port has always returned. That holds even
when a port's value differs from the Python reference: a later "fix" that
would change it is a breaking change and is not made to the existing
functions. A port that diverges from the reference for an input keeps its
frozen value, recorded in `squint/spec/legacy.json`.

For every other input, every port returns the same hash hex as the Python
reference: `rosetta_squint` (Pillow `Image.open`) + `rosetta_squint_hash`
(imagehash 4.3.2).

A port may refuse an input it cannot decode (a typed decode error), but it
must never return a different hash from the one it returned before.

## §2 Transparency keys (frozen native divergence)

Pillow keeps three kinds of transparency as a *key* on an opaque image rather
than as an alpha channel:

```text
PNG colour type 3 (palette) + tRNS     mode P,  info["transparency"]
PNG colour type 0 / 2 + tRNS           mode L / I;16 / RGB, info["transparency"]
GIF with a GCE transparency index      mode P,  info["transparency"]
```

`rosetta_squint_hash` converts these with `image.convert("RGB")`, which drops
the key: a transparent pixel hashes as its palette (or sample) colour.

The native ports have always handled these differently, and that output is
frozen. Their decoders return RGBA for palette PNGs with tRNS and for GIFs
with transparency, and most of them also synthesize alpha from a colour key
(types 0 / 2). The hash composites that alpha onto black. GIFs whose first
frame is smaller than the logical screen also differ from Pillow in the
canvas fill (Go returns only the frame rectangle). The exact per-port values
are in `squint/spec/legacy.json`.

Release 1.1.8 (crates.io 1.2.0 and 1.3.0, npm decode 1.1.1 and squint
1.1.2, Maven decode 1.1.2 and squint 1.1.4, Go decode and squint v1.2.0,
Swift tags v1.1.8 and v1.2.0)
changed these native hashes to the Python values. That broke §1 and was
reverted in 1.3.1: native hashes are again the values every earlier release
produced.

## §3 Golden vectors

`squint/spec/goldens.json` holds phash (8), dhash (8), average_hash (8) and
colorhash (binbits 4) for:

```text
squint/spec/fixtures/*          synthesized by squint/spec/synth_fixtures.py
decode/spec/fixtures/{png,gif,bmp,jpeg,webp}/valid/*
```

Every port's test suite asserts every vector. `native` is `exact` (the hex
must match) or `exact_or_error` (a native port may refuse the input, see §4).
Where `squint/spec/legacy.json` lists a path for a port, that port must
return the frozen value instead (§2). `"error"` there means the port has
always refused the input.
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
