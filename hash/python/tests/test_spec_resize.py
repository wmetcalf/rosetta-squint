"""Pin the Lanczos resize to the spec's pass order, independent of Pillow.

SPEC.md §Step 4 defines the resize as a horizontal pass followed by a
vertical pass, each rounding to uint8. Pillow runs the vertical pass first on
tall inputs: Pillow <= 12.3 beyond 100:1 (in ``Image.resize``), Pillow >= 13
beyond ~2:1 (in ``Resample.c``). Either changes the output, and so the
hashes. ``_spec_resize`` issues the two passes explicitly to pin the spec
order on any Pillow version.

Three guards:

1. ``_spec_resize`` reproduces every ``spec/lanczos_cases/*.bin`` reference
   vector (the same bins every native port tests against).
2. A deterministic 300x900 input resized through ``_spec_resize`` matches
   sha256 values frozen under Pillow 12.3.0. No fixture in ``spec/`` is
   taller than 2:1, so the goldens alone would not catch a pass-order
   change; this does.
3. A 5x1200 input (240:1, past Pillow 12.3's 100:1 cutoff) hashes to the
   values the Go port produces. rosetta-squint-hash <= 1.0.1 disagreed with
   Go on all eight.
"""

from __future__ import annotations

import hashlib
import json
import struct
from pathlib import Path

import numpy as np
import pytest
from PIL import Image

from rosetta_squint_hash._impl import _spec_resize

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
LANCZOS_DIR = REPO_ROOT / "spec" / "lanczos_cases"


def _lanczos_cases() -> list[str]:
    manifest = json.loads((LANCZOS_DIR / "MANIFEST.json").read_text())
    return [case["name"] for case in manifest["cases"]]


@pytest.mark.parametrize("name", _lanczos_cases())
def test_spec_resize_matches_lanczos_reference_bins(name: str):
    blob = (LANCZOS_DIR / f"{name}.bin").read_bytes()
    src_w, src_h, dst_w, dst_h = struct.unpack("<IIII", blob[:16])
    src = np.frombuffer(blob[16:16 + src_w * src_h], dtype=np.uint8).reshape((src_h, src_w))
    expected = np.frombuffer(blob[16 + src_w * src_h:], dtype=np.uint8).reshape((dst_h, dst_w))
    assert expected.size == dst_w * dst_h

    got = np.asarray(_spec_resize(Image.fromarray(src, mode="L"), (dst_w, dst_h)))
    assert np.array_equal(got, expected), f"{name}: _spec_resize diverged from reference bin"


def _tall_input() -> Image.Image:
    """300x900 'L' image (3:1 portrait) from a closed-form pattern — no RNG,
    so the pixels are identical on every numpy version."""
    y, x = np.mgrid[0:900, 0:300]
    return Image.fromarray(((x * 7 + y * 13 + (x * y) // 37) % 256).astype(np.uint8), mode="L")


# sha256 of the uint8 output buffer, frozen under Pillow 12.3.0 (spec order).
TALL_REFERENCE = {
    (9, 8): "d45c787e82e3a8d7ed37c344125dcc4788bb5b0262c98c526b3cc2dbf7bb436f",
    (8, 9): "b9eec45b17b0a6a4f6d2307c179f7e4bf6b877918c00910df28db83fa0c39c3d",
    (32, 32): "ed7fd456686280eac747381ddf4ee0d755c2d74d9184aab61b5c1ee1d6ea38a3",
    (300, 300): "21de1a0b71ebf19526b6a5660f9705785e9652c3dfc0cd3b054a50bdb9f05c50",
}


@pytest.mark.parametrize("size", sorted(TALL_REFERENCE))
def test_spec_resize_tall_input_is_pillow_independent(size: tuple[int, int]):
    out = np.asarray(_spec_resize(_tall_input(), size))
    assert out.shape == (size[1], size[0])
    assert hashlib.sha256(out.tobytes()).hexdigest() == TALL_REFERENCE[size], (
        f"_spec_resize {size} on a 3:1 input no longer matches the Pillow 12.3.0 "
        "reference — the installed Pillow changed its per-pass Lanczos arithmetic"
    )


def _very_tall_input() -> Image.Image:
    """5x1200 'L' image (240:1 portrait), closed-form like ``_tall_input``."""
    y, x = np.mgrid[0:1200, 0:5]
    return Image.fromarray(((x * 53 + y * 7 + (x * y) // 11) % 256).astype(np.uint8), mode="L")


# Hex output of rosetta-squint-hash 1.0.1 on Pillow 12.3.0 for the same
# pixels. Pillow <= 12.3 runs the vertical pass first past 100:1, so these
# differ from the Go port; they are frozen because a released hash never
# changes (squint/SPEC.md §1).
VERY_TALL_FROZEN = {
    ("average_hash", 8): "1cf38020f8997698",
    ("average_hash", 16): "07f0e0073ffc1f07fffce00f0000fe3ffe0001ff0180e1ff3fc00c0ff07cc3c0",
    ("dhash", 8): "704210400032c430",
    ("dhash", 16): "fe80031ff040d80f00400028050050202000024807040380f000302800e00f07",
    ("dhash_vertical", 8): "f10800f809f86688",
    ("dhash_vertical", 16): "f0071ff80f03e0f0000f01803e7ffe0001ff0007e0007fff1e00003ff0700380",
    ("phash", 8): "cd871d8359171d17",
    ("phash", 16): "8d76871d0c3697555837135d186f1316cd3f12560d3b121d4d7f92559a735715",
}


@pytest.mark.parametrize("algo,size", sorted(VERY_TALL_FROZEN))
def test_very_tall_input_keeps_its_released_hash(algo: str, size: int):
    import rosetta_squint_hash

    got = str(getattr(rosetta_squint_hash, algo)(_very_tall_input(), hash_size=size))
    assert got == VERY_TALL_FROZEN[(algo, size)], (
        f"{algo}({size}) on a 240:1 input changed from the value every release "
        "up to 1.0.1 produced (vertical pass first past 100:1)"
    )
