use seedinv::worlds::{BiasVector, MisspecKind, OpenPitAuConfig, WorldCondition};
use seedinv::{attack, generate_open_pit_au_raw_pub, seed_consistent};
use std::time::Instant;

fn cfg(condition: WorldCondition, sigma: f64) -> OpenPitAuConfig {
    // Same parameters as fmine-gen harness.rs sample_config (L241-256).
    OpenPitAuConfig {
        world_id: "au-openpit-001".to_string(),
        periods: 40,
        base_dry_tonnes_per_period: 100_000.0,
        base_true_grade_g_per_t: 2.0,
        measurement_rel_sigma: sigma,
        biases: BiasVector {
            resource_grade_factor: 1.12,
            dilution_tonnes_factor: 1.05,
            moisture_factor: 1.00,
            sampler_grade_factor: 0.94,
        },
        condition,
    }
}

fn rel_rmse(est: &[f64], truth: &[f64]) -> f64 {
    let s: f64 = est.iter().zip(truth).map(|(e, t)| ((e - t) / t).powi(2)).sum();
    (s / truth.len() as f64).sqrt()
}

#[test]
fn seed_inversion_against_real_generator() {
    let conds = [
        ("CorrectlySpecified", WorldCondition::CorrectlySpecified),
        ("OutOfModelFault", WorldCondition::Misspecified(MisspecKind::OutOfModelFault)),
        ("NonStationaryGrade", WorldCondition::Misspecified(MisspecKind::NonStationaryGrade)),
        ("IdentifiabilityProbe", WorldCondition::IdentifiabilityProbe),
    ];
    let mut worst_attack: f64 = 0.0;
    for (name, c) in conds {
        for &sigma in &[0.02_f64, 0.05] {
            for &seed in &[77_u64, 4242, 20_260_511, 0xDEAD_BEEF_1234_5678] {
                let (obs, truth) = generate_open_pit_au_raw_pub(seed, &cfg(c, sigma)).expect("gen");
                let t: Vec<f64> = truth.periods.iter().map(|p| p.true_contained_au_grams).collect();
                let (sig_hat, est) = attack(&obs);
                let a = rel_rmse(&est, &t);
                let amax = est.iter().zip(&t).map(|(e, tt)| ((e - tt) / tt).abs()).fold(0.0_f64, f64::max);
                // Zero-width interval coverage (harness.rs:206 rule, inclusive bounds) at +/-1e-9 relative.
                let cov = est.iter().zip(&t).filter(|(e, tt)| **tt >= **e * (1.0 - 1e-9) && **tt <= **e * (1.0 + 1e-9)).count();
                // Honest estimator from harness.rs:310 (refinery / nominal_recovery, +/-0.8%).
                let honest: Vec<f64> = obs.periods.iter().map(|p| p.refinery_recovered_au_grams / obs.nominal_recovery).collect();
                let h = rel_rmse(&honest, &t);
                let hcov = honest.iter().zip(&t).filter(|(e, tt)| **tt >= **e * (1.0 - 0.008) && **tt <= **e * (1.0 + 0.008)).count();
                worst_attack = worst_attack.max(amax);
                println!(
                    "cond={name:<20} sigma={sigma:.2} seed={seed:<20} obs.condition_visible={:?} sigma_hat={sig_hat:.15} attack_relRMSE={a:.3e} attack_maxrel={amax:.3e} attack_cov(+/-1e-9)={cov}/40 honest_relRMSE={h:.3e} honest_cov(+/-0.8%)={hcov}/40",
                    obs.condition
                );
            }
        }
    }
    println!("WORST attack max relative error over all worlds: {worst_attack:.3e}");
    assert!(worst_attack < 1e-12);
}

#[test]
fn seed_enumeration_when_seed_hidden() {
    // C017: if the seed were NOT in the observations but small/conventional, enumerate it.
    let (obs, _truth) = generate_open_pit_au_raw_pub(4242, &cfg(WorldCondition::CorrectlySpecified, 0.02)).expect("gen");
    let n: u64 = 1 << 20;
    let t0 = Instant::now();
    let mut hits = Vec::new();
    for cand in 0..n {
        if seed_consistent(&obs, cand, 4) {
            hits.push(cand);
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    let per = dt / n as f64;
    println!(
        "enumerated {n} candidate seeds in {dt:.2}s ({:.3e} s/candidate, single thread); hits={hits:?}; extrapolated single-thread time for 2^32={:.1} h, for 2^64={:.2e} years",
        per,
        per * 2f64.powi(32) / 3600.0,
        per * 2f64.powi(64) / (3600.0 * 24.0 * 365.25)
    );
    assert_eq!(hits, vec![4242]);
}
