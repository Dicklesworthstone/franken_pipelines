mod common;

use common::*;
use fpline_core::{det, pairwise_sum};
use fpline_registry::ToleranceKind;

/// Test-only quadrature of the production per-observation scores. This is not a
/// public CRPS implementation, a certified integration or an admitted score.
fn integrate(f: impl Fn(f64) -> f64, lower: f64, upper: f64, count: u32) -> f64 {
    assert_eq!(count % 2, 0);
    let width = (upper - lower) / f64::from(count);
    let mut terms = vec![f(lower), f(upper)];
    for index in 1..count {
        let factor = if index % 2 == 0 { 2.0 } else { 4.0 };
        terms.push(factor * f(lower + f64::from(index) * width));
    }
    pairwise_sum(&terms).unwrap() * width / 3.0
}

fn standard_density(y: f64) -> f64 {
    det::exp(-0.5 * y * y).unwrap() / std::f64::consts::TAU.sqrt()
}

#[test]
fn calibrated_gaussian_beats_the_width_inflation_control_in_expected_crps() {
    for (sigma, case) in [(1.0, "expected_crps_honest"), (1.25, "expected_crps_inflated")] {
        let law = gaussian(0.0, sigma);
        let expected = integrate(
            |y| finite(&law.crps(&target(y)).unwrap()) * standard_density(y), -12.0, 12.0, 8192,
        );
        close(expected, oracle(case));
    }
    assert!(oracle("expected_crps_honest") < oracle("expected_crps_inflated"));
}

#[test]
fn width_inflation_fails_registered_sharpness_and_worsens_expected_winkler() {
    let c = 1.6449;
    let allowed = tolerance("TOL-SCORE-SHARPNESS", ToleranceKind::Relative);
    let honest_width = 2.0 * c;
    let inflated_width = 1.25 * honest_width;
    assert!(
        (inflated_width - honest_width) / honest_width > allowed,
        "planted widening must fail the registered sharpness allowance",
    );
    for (half_width, case) in [(c, "expected_winkler_honest"), (1.25 * c, "expected_winkler_inflated")] {
        let report = interval(-half_width, half_width, 0.1);
        let integrand = |y| finite(&report.winkler(&target(y)).unwrap()) * standard_density(y);
        // Split at both kinks so the independent Simpson oracle exercises the
        // production interval score without an unregistered endpoint error.
        let expected = integrate(integrand, -12.0, -half_width, 8192)
            + integrate(integrand, -half_width, half_width, 8192)
            + integrate(integrand, half_width, 12.0, 8192);
        close(expected, oracle(case));
    }
    assert!(oracle("expected_winkler_honest") < oracle("expected_winkler_inflated"));
}

#[test]
fn constant_climatology_never_beats_n_clim_and_honest_binary_probability_minimizes_expectation() {
    use fpline_forecast::{EventSpace, empirical_climatology, skill_score};
    let ev = EventSpace::new("OFO-issued").unwrap();
    // Empty history must refuse 617.
    refusal(empirical_climatology(ev.clone(), &[]));

    // Derive N-CLIM from two distinct historical series so a hardcoded constant selector cannot pass.
    let hist_20 = [true, false, false, false, false, true, false, false, false, false];
    let n_clim_20 = empirical_climatology(ev.clone(), &hist_20).unwrap();
    close(n_clim_20.probability().value().get(), 0.2);

    let hist_75 = [true, true, false, true];
    let n_clim_75 = empirical_climatology(ev.clone(), &hist_75).unwrap();
    close(n_clim_75.probability().value().get(), 0.75);
    assert_ne!(n_clim_20.probability(), n_clim_75.probability());

    // On a common eligible schedule matching the 20% climatology, constant p=0.2 ties N-CLIM (SS=0)
    // and mismatched constants (p=0.5, p=0.05) have strictly worse mean Brier (SS < 0).
    let ref_scores: Vec<_> = hist_20.iter().map(|&o| n_clim_20.brier(o).unwrap()).collect();
    let same_scores: Vec<_> = hist_20.iter().map(|&o| bernoulli(0.2).brier(o).unwrap()).collect();
    let ss_same = skill_score(&same_scores, &ref_scores).unwrap();
    close(ss_same.candidate_mean_loss.get(), 0.16);
    close(ss_same.reference_mean_loss.get(), 0.16);
    close(ss_same.skill.unwrap().get(), 0.0);

    for bad_p in [0.05, 0.5, 0.9] {
        let bad_scores: Vec<_> = hist_20.iter().map(|&o| bernoulli(bad_p).brier(o).unwrap()).collect();
        let ss_bad = skill_score(&bad_scores, &ref_scores).unwrap();
        assert!(ss_bad.skill.unwrap().get() < 0.0, "wrong constant p={bad_p} must have negative skill");
    }

    // When reference mean loss is 0 (degenerate constant history + matching outcomes), skill is undefined (None).
    let n_clim_zero = empirical_climatology(ev, &[false, false]).unwrap();
    let zero_ref = vec![n_clim_zero.brier(false).unwrap(), n_clim_zero.brier(false).unwrap()];
    let ss_zero = skill_score(&zero_ref, &zero_ref).unwrap();
    assert_eq!(ss_zero.reference_mean_loss.get(), 0.0);
    assert!(ss_zero.skill.is_none());
}

#[test]
fn certified_cdf_grid_crps_and_near_threshold_joint_error_box_withhold() {
    use fpline_forecast::{
        CdfGrid, ContrastDecision, Evaluation, QuadratureCertificate, Representation, Score,
        contrast_mean_losses, contrast_scores,
    };
    let student_t2_cdf = |x: f64| 0.5 + x / (2.0 * (2.0 + x * x).sqrt());
    let build_grid = |half_width: f64, steps: usize, err_bound: Option<f64>| {
        let mut nodes = Vec::with_capacity(steps + 1);
        let mut cdf = Vec::with_capacity(steps + 1);
        let dx = (2.0 * half_width) / (steps as f64);
        for i in 0..=steps {
            let x = -half_width + (i as f64) * dx;
            nodes.push(target(x));
            cdf.push(probability(student_t2_cdf(x).clamp(0.0, 1.0)));
        }
        let cert = err_bound.map(|eb| {
            QuadratureCertificate::new(
                "trapezoid-split-y-v1",
                "truncated-flat-tail-with-t2-bound",
                "TOL-SCORE-CLOSED-FORM",
                steps + 1,
                number(eb),
            )
            .unwrap()
        });
        CdfGrid::new(space(), nodes, cdf, cert).unwrap()
    };

    // Uncertified numerical CRPS refuses 617.
    let uncert = build_grid(8.0, 200, None);
    refusal(uncert.crps(&target(0.0)));

    // Certified Student-t2 CRPS on [-4,4], [-8,8], [-20,20] (dx = 0.01) converges toward exact sqrt(2)*(1 - pi/4).
    let exact_t2_y0 = std::f64::consts::SQRT_2 * (1.0 - std::f64::consts::FRAC_PI_4);
    let mut prev_err = f64::INFINITY;
    for (hw, steps, bound) in [(4.0, 800, 0.003), (8.0, 1600, 0.0005), (20.0, 4000, 0.00005)] {
        let g = build_grid(hw, steps, Some(bound));
        let sc = g.crps(&target(0.0)).unwrap();
        assert_eq!(sc.representation(), Representation::CdfGrid);
        assert_eq!(sc.representation().schema_name(), "cdf_grid");
        assert_eq!(sc.evaluation(), Evaluation::CertifiedCdfGridCrps);
        assert_eq!(sc.error_bound(), Some(number(bound)));
        sc.require_full_law().unwrap();
        let err = (finite(&sc) - exact_t2_y0).abs();
        assert!(err < bound, "hw={hw}: |{} - {exact_t2_y0}| = {err} >= {bound}", finite(&sc));
        assert!(err < prev_err, "hw={hw} did not improve accuracy");
        prev_err = err;
    }

    // PeachKite AC2 exact case: nominal lead 0.0105 with ±0.001 on both sides vs threshold 0.01 -> Withheld!
    let cert_001 = QuadratureCertificate::new(
        "trap-v1", "tail-bounded", "TOL-SCORE-CLOSED-FORM", 101, number(0.001),
    ).unwrap();
    let cand = Score::certified_numerical_crps(target(0.0), number(0.2000), cert_001.clone()).unwrap();
    let refr = Score::certified_numerical_crps(target(0.0), number(0.2105), cert_001.clone()).unwrap();
    let near = contrast_scores(&cand, &refr, number(0.01)).unwrap();
    assert_eq!(near.decision, ContrastDecision::Withheld { reason: "joint_error_box_spans_threshold" });
    close(near.nominal_lead.unwrap().get(), 0.0105);
    close(near.combined_error.get(), 0.002);
    close(near.lower_gap.unwrap().get(), 0.0085);
    close(near.upper_gap.unwrap().get(), 0.0125);

    // Clear lead 0.015 with ±0.001 each -> lower_gap 0.013 > 0.01 -> CandidateBetter (and flipped -> ReferenceBetter).
    let refr_far = Score::certified_numerical_crps(target(0.0), number(0.2150), cert_001).unwrap();
    let clear = contrast_scores(&cand, &refr_far, number(0.01)).unwrap();
    assert_eq!(clear.decision, ContrastDecision::CandidateBetter);
    let rev = contrast_scores(&refr_far, &cand, number(0.01)).unwrap();
    assert_eq!(rev.decision, ContrastDecision::ReferenceBetter);

    // Paired mean contrast propagates joint error box across multiple observations.
    let paired_near = contrast_mean_losses(&[cand.clone(), cand], &[refr.clone(), refr], number(0.01)).unwrap();
    assert_eq!(paired_near.decision, ContrastDecision::Withheld { reason: "joint_error_box_spans_threshold" });

    // W16-FC-1: Out-of-bracket CdfGrid outcome with nonzero residual tail mass refuses 617;
    // exact [0.0, 1.0] endpoints outside the bracket integrate cleanly as flat 0/1 tails.
    let tail_grid = build_grid(4.0, 40, Some(0.05));
    refusal(tail_grid.crps(&target(-5.0)));
    refusal(tail_grid.crps(&target(5.0)));
    let closed_cert = QuadratureCertificate::new(
        "trap-v1", "compact-support", "TOL-SCORE-CLOSED-FORM", 2, number(0.0),
    ).unwrap();
    let closed_grid = CdfGrid::new(
        space(),
        vec![target(0.0), target(1.0)],
        vec![probability(0.0), probability(1.0)],
        Some(closed_cert),
    ).unwrap();
    // Uniform [0,1] CDF evaluated at y = 2.0: int_0^1 x^2 dx (trapezoid=0.5) + int_1^2 1 dx (=1.0) = 1.5.
    close(finite(&closed_grid.crps(&target(2.0)).unwrap()), 1.5);
    close(finite(&closed_grid.crps(&target(-1.0)).unwrap()), 1.5);

    // W16-FC-3: Outward directed rounding prevents exact-1-ULP boundary from flipping Withheld -> CandidateBetter.
    let zero_cert = QuadratureCertificate::new(
        "trap-v1", "exact", "TOL-SCORE-CLOSED-FORM", 2, number(0.0),
    ).unwrap();
    let c_edge = Score::certified_numerical_crps(target(0.0), number(0.1), zero_cert.clone()).unwrap();
    let r_edge = Score::certified_numerical_crps(target(0.0), number(0.1 + 0.2), zero_cert).unwrap();
    // (0.1_f64 + 0.2_f64) - 0.1_f64 rounds slightly above 0.2_f64 in binary64, or hits 1 ULP from 0.2.
    let edge_c = contrast_scores(&c_edge, &r_edge, number(0.2)).unwrap();
    assert!(edge_c.lower_gap.unwrap().get() < edge_c.nominal_lead.unwrap().get());
    assert!(edge_c.upper_gap.unwrap().get() > edge_c.nominal_lead.unwrap().get());
    let tight_thresh = edge_c.nominal_lead.unwrap();
    let tight_c = contrast_scores(&c_edge, &r_edge, tight_thresh).unwrap();
    assert_eq!(tight_c.decision, ContrastDecision::Withheld { reason: "joint_error_box_spans_threshold" });
}

#[test]
fn late_registration_leaked_truth_and_e_refuse_scorer_controls_fail_as_expected() {
    use fpline_forecast::{
        BlindedCommitment, BlindingNonce, DisclosureEvidence, EventSpace, ForecastEstimand,
        ForecastOutcome, ForecastRegistration, IndependentTimeReceipt, RegisteredLaw,
        TimeReceiptKind, empirical_climatology, evaluate_arm_refusals, is_clairvoyant_leak_flagged,
        resolve_forecast,
    };
    // 1. Late registration refused with FPLINE-REF-608 (exit 7).
    let world = fpline_core::WorldId::parse("shp.deplocal").unwrap();
    let ev = EventSpace::new("OFO-issued").unwrap();
    let reg = ForecastRegistration::freeze(
        world, "Q-LATE", "C000101", "anc_1", "op", ForecastEstimand::Observable,
        1_800_000_000, "ferc:ofo",
        RegisteredLaw::Bernoulli { event: ev.clone(), probability: probability(0.95) },
        vec![], false,
    ).unwrap();
    let nonce = BlindingNonce::from_bytes(*fpline_core::hash::hash(b"bd039-late-nonce").as_bytes()).unwrap();
    let commit = BlindedCommitment::commit(&reg, nonce);
    let mut proof = b"TSA:".to_vec();
    proof.extend_from_slice(commit.commitment_digest.to_hex().as_bytes());
    let late_rcpt = IndependentTimeReceipt {
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa".into(), token_digest: fpline_core::hash::hash(&proof) },
        commitment_digest: commit.commitment_digest,
        receipt_unix_secs: 1_800_100_000, // == earliest_public_disclosure_unix_secs -> late!
        trust_anchor_digest: fpline_core::hash::hash(b"ta"),
        proof_bytes: proof,
    };
    let disc = DisclosureEvidence {
        question_id: "Q-LATE".into(), respondent_id: "C000101".into(),
        earliest_public_disclosure_unix_secs: 1_800_100_000,
        disclosure_locator: "ferc:ofo:1".into(), observation_source_digest: fpline_core::hash::hash(b"obs"),
    };
    let out = ForecastOutcome::Binary { event: ev.clone(), occurred: true };
    let err = resolve_forecast(&reg, &commit, nonce, &late_rcpt, &disc, Some(&out), None).unwrap_err();
    assert_eq!(err.refusal_code(), 608);
    assert_eq!(err.exit_code(), 7);

    // 2. §35.5 synthetic leaked-truth forecaster (clairvoyant 0-loss on mixed outcomes) is caught.
    let outcomes = [true, false, true, false, false, true, false, false, true, false];
    let leaked_scores: Vec<_> = outcomes
        .iter()
        .map(|&o| bernoulli(if o { 1.0 } else { 0.0 }).brier(o).unwrap())
        .collect();
    assert!(is_clairvoyant_leak_flagged(&outcomes, &leaked_scores, 8).unwrap());
    let n_clim = empirical_climatology(ev, &outcomes).unwrap();
    let honest_scores: Vec<_> = outcomes.iter().map(|&o| n_clim.brier(o).unwrap()).collect();
    assert!(!is_clairvoyant_leak_flagged(&outcomes, &honest_scores, 8).unwrap());

    // 3. E-REFUSE (always-refuse) fails whenever a column scores refusals.
    let e_refuse = evaluate_arm_refusals(0, 10, probability(0.2)).unwrap();
    assert!(!e_refuse.passed);
    close(e_refuse.refusal_share.get(), 1.0);
    let excessive = evaluate_arm_refusals(5, 5, probability(0.2)).unwrap();
    assert!(!excessive.passed);
    let compliant = evaluate_arm_refusals(9, 1, probability(0.2)).unwrap();
    assert!(compliant.passed);
    refusal(evaluate_arm_refusals(0, 0, probability(0.2)));
}
