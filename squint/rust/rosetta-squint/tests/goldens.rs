//! Hash-stability goldens (squint/SPEC.md §3): every vector in
//! squint/spec/goldens.json must hash to the Python reference hex, or to this
//! port's frozen value in squint/spec/legacy.json where its released output
//! has always differed (squint/SPEC.md §1), through both
//! the bytes API and the decode_to_image + rosetta_squint_hash path that
//! embedders such as ClamAV use.

use std::fs;
use std::path::{Path, PathBuf};

use rosetta_squint::{
    average_hash_bytes, colorhash_bytes, decode_to_image, dhash_bytes, phash_bytes,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn every_vector_matches_the_python_reference() {
    let goldens: serde_json::Value = serde_json::from_slice(
        &fs::read(repo_root().join("squint/spec/goldens.json")).expect("read goldens.json"),
    )
    .expect("parse goldens.json");
    let vectors = goldens["vectors"].as_array().expect("vectors");
    let legacy: serde_json::Value = serde_json::from_slice(
        &fs::read(repo_root().join("squint/spec/legacy.json")).expect("read legacy.json"),
    )
    .expect("parse legacy.json");
    let legacy = &legacy["ports"]["rust"];
    assert!(
        vectors.len() >= 150,
        "expected the full vector set, got {}",
        vectors.len()
    );

    let mut failures = Vec::new();
    for v in vectors {
        let rel = v["path"].as_str().unwrap();
        let bytes = fs::read(repo_root().join(rel)).unwrap();
        let want = |k: &str| {
            legacy[rel][k]
                .as_str()
                .or_else(|| v["hashes"][k].as_str())
                .unwrap()
                .to_string()
        };
        let got = (
            phash_bytes(&bytes, 8).map(|h| h.to_hex()),
            dhash_bytes(&bytes, 8).map(|h| h.to_hex()),
            average_hash_bytes(&bytes, 8).map(|h| h.to_hex()),
            colorhash_bytes(&bytes, 4).map(|h| h.to_hex()),
        );
        match got {
            (Ok(p), Ok(d), Ok(a), Ok(c)) => {
                let want_all = [
                    want("phash"),
                    want("dhash"),
                    want("average_hash"),
                    want("colorhash"),
                ];
                if [&p, &d, &a, &c] != [&want_all[0], &want_all[1], &want_all[2], &want_all[3]] {
                    failures.push(format!(
                        "{rel}: got {p}/{d}/{a}/{c}, want {}",
                        want_all.join("/")
                    ));
                }
                // The embedder path must agree with the bytes API.
                let img = decode_to_image(&bytes).unwrap();
                let embedded = rosetta_squint_hash::phash(&img, 8).unwrap().to_hex();
                if embedded != p {
                    failures.push(format!("{rel}: decode_to_image phash {embedded} != {p}"));
                }
            }
            _ if v["native"] == "exact_or_error" || legacy[rel]["phash"] == "error" => {}
            other => failures.push(format!("{rel}: hashing failed: {other:?}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{} vectors diverge:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
