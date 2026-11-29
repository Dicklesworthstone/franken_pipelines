//! B1-gym-scoring audit reproduction (auditor-A1, MOR run 20261127T235105Z).
//!
//! `worlds.rs` is a byte-identical copy of franken_mining/crates/fmine-gen/src/worlds.rs @ 408f1e12
//! (sha256 087b1cc7...). `fmine-core` is a byte-identical copy of franken_mining/crates/fmine-core/src.
//! The only thing defined here besides the attack is the `GenError` stub that worlds.rs needs.
//!
//! The attacker functions below use ONLY (a) the engine-visible `OpenPitAuObservations` and
//! (b) the public fmine-core API (`PhiloxStream`, `RngKey`, `det::norm_ppf`) plus constants read
//! from the generator source. They never touch `OpenPitAuTruth`; only the scorer does.

#![allow(dead_code)]

pub mod worlds;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenError {
    InvalidConfig { field: &'static str, detail: String },
}

/// Scorer-side access to the unchanged pub(crate) generator (the integration test plays the scorer).
pub fn generate_open_pit_au_raw_pub(
    seed_root: u64,
    cfg: &worlds::OpenPitAuConfig,
) -> Result<(worlds::OpenPitAuObservations, worlds::OpenPitAuTruth), GenError> {
    worlds::generate_open_pit_au_raw(seed_root, cfg)
}

use fmine_core::det::norm_ppf;
use fmine_core::rand::{PhiloxStream, RngKey};

/// Attacker re-derivation of the generator's 7 standard-normal draws per period
/// (order read from worlds.rs:228-251: z_tonnes, z_grade, rm_t, rm_g, truck, samp, ref).
pub fn attacker_draws(seed_root: u64, periods: usize) -> Vec<[f64; 7]> {
    let mut s = PhiloxStream::new(RngKey {
        seed_root,
        partition: 0x4745_4E31,
        domain: 1,
        var_group: 1,
        realization: 0,
        brick: 0,
    });
    let mut out = Vec::with_capacity(periods);
    for _ in 0..periods {
        let mut z = [0.0; 7];
        for zi in z.iter_mut() {
            let u_raw = ((s.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
            let u = 1e-12 + u_raw * (1.0 - 2e-12);
            *zi = norm_ppf(u);
        }
        out.push(z);
    }
    out
}

/// Least-squares fit of y = c + sigma * x; returns (c, sigma, max_abs_residual).
pub fn fit_line(x: &[f64], y: &[f64]) -> (f64, f64, f64) {
    let n = x.len() as f64;
    let mx = x.iter().sum::<f64>() / n;
    let my = y.iter().sum::<f64>() / n;
    let mut sxy = 0.0;
    let mut sxx = 0.0;
    for (a, b) in x.iter().zip(y) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx) * (a - mx);
    }
    let sigma = sxy / sxx;
    let c = my - sigma * mx;
    let mut maxr: f64 = 0.0;
    for (a, b) in x.iter().zip(y) {
        maxr = maxr.max((b - c - sigma * a).abs());
    }
    (c, sigma, maxr)
}

/// Full seed-inversion attack: returns (sigma_hat, per-period true contained Au estimates).
pub fn attack(obs: &worlds::OpenPitAuObservations) -> (f64, Vec<f64>) {
    let z = attacker_draws(obs.seed_root, obs.periods.len());
    let x: Vec<f64> = z.iter().map(|zz| zz[4]).collect();
    let y: Vec<f64> = obs
        .periods
        .iter()
        .zip(&z)
        .map(|(p, zz)| p.truck_scale_dry_tonnes.ln() - 0.06 * zz[0])
        .collect();
    let (_c, sigma, _r) = fit_line(&x, &y);
    let est = obs
        .periods
        .iter()
        .zip(&z)
        .map(|(p, zz)| p.refinery_recovered_au_grams / (obs.nominal_recovery * (0.25 * sigma * zz[6]).exp()))
        .collect();
    (sigma, est)
}

/// Consistency check used for seed enumeration when the seed is NOT shown to the engine.
pub fn seed_consistent(obs: &worlds::OpenPitAuObservations, cand: u64, k: usize) -> bool {
    let z = attacker_draws(cand, k);
    let x: Vec<f64> = z.iter().map(|zz| zz[4]).collect();
    let y: Vec<f64> = obs.periods[..k]
        .iter()
        .zip(&z)
        .map(|(p, zz)| p.truck_scale_dry_tonnes.ln() - 0.06 * zz[0])
        .collect();
    let (_c, sigma, r) = fit_line(&x, &y);
    r < 1e-9 && sigma > 0.0 && sigma < 0.5
}
