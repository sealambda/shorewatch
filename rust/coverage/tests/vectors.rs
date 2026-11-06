//! The engine against the reference's path vectors (spec 12.2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_coverage::p526::{Medium, Params, Path, path_loss_db};
use serde::Deserialize;

#[derive(Deserialize)]
struct Doc {
    version: u32,
    tolerance_db: f64,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    d_km: f64,
    di: Vec<f64>,
    hi: Vec<f64>,
    h1: f64,
    hn: f64,
    hts: f64,
    hrs: f64,
    omega: f64,
    freq_hz: f64,
    k_factor: f64,
    water: [f64; 2],
    land: [f64; 2],
    vertical: bool,
    loss_db: f64,
}

#[test]
fn path_loss_matches_the_reference() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/test-vectors/coverage-v0.json"
    ))
    .expect("coverage-v0.json: run `just vectors`");
    let doc: Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(doc.version, 0);
    assert!(doc.cases.len() >= 20);
    for c in &doc.cases {
        let medium = |m: [f64; 2]| Medium {
            permittivity: m[0],
            conductivity: m[1],
        };
        let params = Params {
            freq_hz: c.freq_hz,
            k_factor: c.k_factor,
            water: medium(c.water),
            land: medium(c.land),
            vertical: c.vertical,
        };
        let path = Path {
            d: c.d_km,
            di: &c.di,
            hi: &c.hi,
            h1: c.h1,
            hn: c.hn,
            hts: c.hts,
            hrs: c.hrs,
            omega: c.omega,
        };
        let got = path_loss_db(&path, &params);
        assert!(
            (got - c.loss_db).abs() <= doc.tolerance_db,
            "{}: engine {got} dB, reference {} dB",
            c.name,
            c.loss_db
        );
    }
}
