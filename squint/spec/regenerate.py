"""Regenerate squint/spec/goldens.json from the Python reference port.

The reference is `rosetta_squint` (Pillow decode) + `rosetta_squint_hash`
(imagehash 4.3.2 with Rosetta's RGBA/LA composite). Every other port must
produce the same hex for every vector (squint/SPEC.md §3).

Usage (from the repo root, reference environment):
  python squint/spec/regenerate.py           # write goldens.json
  python squint/spec/regenerate.py --check   # exit 1 if goldens.json would change

A changed golden is a hash change for real users. Never accept one by
regenerating: find which side diverged from Pillow and fix it.
"""
from __future__ import annotations

import argparse
import json
import sys
import warnings
from importlib.metadata import version
from pathlib import Path

import rosetta_squint as rs

SPEC = Path(__file__).resolve().parent
ROOT = SPEC.parent.parent
GOLDENS = SPEC / "goldens.json"
ALGORITHMS = {"phash": 8, "dhash": 8, "average_hash": 8, "colorhash": 4}
DECODE_FORMATS = ("png", "gif", "bmp", "jpeg", "webp")
IMAGE_SUFFIXES = {".png", ".gif", ".bmp", ".jpg", ".jpeg", ".webp", ".tif", ".tiff"}
# Native ports may refuse these (decode error) but must never return a
# different hash: CMYK JPEG and palette TIFF are outside their decode subset.
EXACT_OR_ERROR = {"squint/spec/fixtures/jpeg-cmyk.jpg", "squint/spec/fixtures/tiff-p.tif"}


def vector_paths() -> list[Path]:
    paths = sorted(p for p in (SPEC / "fixtures").iterdir() if p.suffix in IMAGE_SUFFIXES)
    for fmt in DECODE_FORMATS:
        valid = ROOT / "decode" / "spec" / "fixtures" / fmt / "valid"
        paths += sorted(p for p in valid.iterdir() if p.suffix in IMAGE_SUFFIXES)
    return paths


def build() -> dict:
    vectors = []
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for path in vector_paths():
            rel = path.relative_to(ROOT).as_posix()
            hashes = {name: str(getattr(rs, name)(path, size)) for name, size in ALGORITHMS.items()}
            vectors.append({"path": rel, "native": "exact_or_error" if rel in EXACT_OR_ERROR else "exact",
                            "hashes": hashes})
    return {
        "schema_version": 1,
        "reference": {name: version(name) for name in
                      ("pillow", "imagehash", "rosetta-squint", "rosetta-squint-hash")},
        "algorithms": ALGORITHMS,
        "vectors": vectors,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    text = json.dumps(build(), indent=2) + "\n"
    if args.check:
        if not GOLDENS.exists() or GOLDENS.read_text() != text:
            print("squint goldens drift: a hash changed. Fix the diverging port; never regenerate to accept.")
            return 1
        print("squint goldens: no drift.")
        return 0
    GOLDENS.write_text(text)
    print(f"wrote {GOLDENS.relative_to(ROOT)} with {text.count('\"path\"')} vectors")
    return 0


if __name__ == "__main__":
    sys.exit(main())
