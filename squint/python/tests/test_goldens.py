"""Hash-stability goldens (squint/SPEC.md §3).

The Python port is the reference: squint/spec/goldens.json was generated from
it, so this pins the reference against itself across Pillow / numpy / scipy
upgrades. A failure means a dependency changed a hash; fix or pin, never
regenerate to accept.
"""

from __future__ import annotations

import json
import warnings
from pathlib import Path

import pytest

import rosetta_squint as rs

REPO_ROOT = Path(__file__).resolve().parent.parent.parent.parent
GOLDENS = json.loads((REPO_ROOT / "squint" / "spec" / "goldens.json").read_text())
SIZES = GOLDENS["algorithms"]


def test_vector_set_is_complete():
    assert len(GOLDENS["vectors"]) >= 150


@pytest.mark.parametrize("vector", GOLDENS["vectors"], ids=lambda v: v["path"])
def test_vector_matches_golden(vector):
    data = (REPO_ROOT / vector["path"]).read_bytes()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        got = {name: str(getattr(rs, f"{name}_bytes")(data, size)) for name, size in SIZES.items()}
    assert got == vector["hashes"]
