mod common;

use common::*;
use fpline_core::{det, pairwise_sum};
use fpline_forecast::*;
use fpline_registry::ToleranceKind;

fn mixture(parts: &[(f64, f64, f64)]) -> GaussianMixture {
    GaussianMixture::new(
        parts.iter().map(|&(mean, sigma, _)| {
            if sigma == 0.0 { MixtureComponent::Atom(target(mean)) }
            else { MixtureComponent::Gaussian(gaussian(mean, sigma)) }
        }).collect(),
        parts.iter().map(|&(_, _, mass)| weight(mass)).collect(),
    ).unwrap()
}

fn measure(atoms: &[f64]) -> DominatingMeasure {
    DominatingMeasure::lebesgue_with_atoms(
        space(), atoms.iter().copied().map(target).collect(),
    ).unwrap()
}

fn mixed_oracle(case: &str) -> f64 {
    include_str!("../fixtures/mixture_oracles.tsv").lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(name, _)| *name == case).unwrap().1.parse().unwrap()
}

fn mixed_close(actual: f64, expected: f64) {
    let bound = tolerance("TOL-SCORE-MIXTURE-CLOSED-FORM", ToleranceKind::Absolute);
    assert!(actual.is_finite() && expected.is_finite());
    assert!((actual - expected).abs() <= bound, "actual {actual:?}, expected {expected:?}, bound {bound:?}");
}

#[test]
fn zero_inflated_gaussian_crps_and_log_match_independent_closed_forms() {
    let law = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    let shared = measure(&[0.0]);
    for (y, suffix) in [(0.0, "0"), (0.7, "p7"), (2.0, "2")] {
        let crps = law.crps(&target(y)).unwrap();
        let log = law.log_score(&target(y), &shared).unwrap();
        mixed_close(finite(&crps), mixed_oracle(&format!("zero_crps_{suffix}")));
        mixed_close(finite(&log), mixed_oracle(&format!("zero_log_{suffix}")));
        crps.require_full_law().unwrap();
        log.require_full_law().unwrap();
        assert_eq!(crps.evaluation(), Evaluation::AnalyticMixtureCrps);
        assert_eq!(crps.representation(), Representation::GaussianMixture);
        assert_eq!(crps.representation().schema_name(), "cdf_closed_form");
        assert_eq!(crps.contract().elicited_object(), ElicitedObject::FullDistribution);
        assert_eq!(log.contract().units(), ScoreUnits::Nats(shared.clone()));
    }
}

#[test]
fn multimodal_continuous_and_atomic_laws_match_independent_references() {
    let law = mixture(&[(0.0, 0.0, 0.2), (-2.0, 0.5, 0.35), (3.0, 1.25, 0.45)]);
    let shared = measure(&[0.0]);
    for (y, suffix) in [(0.0, "0"), (1.0, "1"), (-3.0, "minus3")] {
        mixed_close(
            finite(&law.crps(&target(y)).unwrap()), mixed_oracle(&format!("modes_crps_{suffix}")),
        );
        mixed_close(
            finite(&law.log_score(&target(y), &shared).unwrap()),
            mixed_oracle(&format!("modes_log_{suffix}")),
        );
    }
    let continuous = mixture(&[(-2.0, 0.5, 0.25), (3.0, 1.25, 0.75)]);
    mixed_close(finite(&continuous.crps(&target(1.0)).unwrap()), mixed_oracle("continuous_crps_1"));
    mixed_close(
        finite(&continuous.log_score(&target(1.0), &measure(&[])).unwrap()),
        mixed_oracle("continuous_log_1"),
    );
}

#[test]
fn a_mixed_law_has_positive_crps_at_its_atom_even_when_the_median_loss_is_zero() {
    let law = mixture(&[(0.0, 0.0, 0.3), (0.0, 1.0, 0.7)]);
    mixed_close(finite(&law.crps(&target(0.0)).unwrap()), mixed_oracle("centered_crps_0"));
    mixed_close(finite(&law.crps(&target(0.7)).unwrap()), mixed_oracle("centered_crps_p7"));
    assert_eq!(finite(&quantiles(&[0.5], &[1.0], &[0.0]).score(&target(0.0)).unwrap()), 0.0);
    let at_atom = law.log_score(&target(0.0), &measure(&[0.0])).unwrap();
    mixed_close(finite(&at_atom), mixed_oracle("centered_log_0"));
    mixed_close(
        finite(&law.log_score(&target(0.7), &measure(&[0.0])).unwrap()),
        mixed_oracle("centered_log_p7"),
    );
}

#[test]
fn a_single_or_repeated_gaussian_reduces_to_the_existing_gaussian_law() {
    let one = mixture(&[(0.2, 0.8, 7.0)]);
    let repeated = mixture(&[(0.2, 0.8, 1.0), (0.2, 0.8, 3.0)]);
    for y in [-3.0, 0.2, 0.7, 5.0] {
        let original = gaussian(0.2, 0.8);
        for report in [&one, &repeated] {
            let crps = report.crps(&target(y)).unwrap();
            let log = report.log_score(&target(y), &measure(&[])).unwrap();
            mixed_close(finite(&crps), finite(&original.crps(&target(y)).unwrap()));
            mixed_close(finite(&log), finite(&original.log_score(&target(y)).unwrap()));
            crps.ensure_compatible_with(&original.crps(&target(y)).unwrap()).unwrap();
            log.ensure_compatible_with(&original.log_score(&target(y)).unwrap()).unwrap();
        }
    }
    assert_eq!(measure(&[]), DominatingMeasure::lebesgue(space()));
}

#[test]
fn all_atomic_and_repeated_atom_components_reduce_to_a_finite_law() {
    let report = mixture(&[(0.0, 0.0, 1.0), (0.0, 0.0, 2.0), (1.0, 0.0, 1.0)]);
    let reference = discrete(&[0.0, 1.0], &[3.0, 1.0]);
    let shared = measure(&[0.0, 1.0]);
    for y in [-2.0, 0.0, 0.7, 1.0, 3.0] {
        let result = report.crps(&target(y)).unwrap();
        let exact = reference.crps(&target(y)).unwrap();
        mixed_close(finite(&result), finite(&exact));
        result.ensure_compatible_with(&exact).unwrap();
    }
    for y in [0.0, 1.0] {
        mixed_close(
            finite(&report.log_score(&target(y), &shared).unwrap()),
            finite(&reference.log_score(&target(y)).unwrap()),
        );
    }
    assert_eq!(report.log_score(&target(0.7), &shared).unwrap().loss(), LossValue::PositiveInfinity);
    // Numerically equal values do not erase the different measure contracts.
    refusal(report.log_score(&target(0.0), &shared).unwrap().ensure_compatible_with(
        &reference.log_score(&target(0.0)).unwrap(),
    ));
}

#[test]
fn continuous_density_is_never_added_to_mass_at_a_declared_atom() {
    let sharp = mixture(&[(0.0, 0.0, 0.3), (0.0, 0.001, 0.7)]);
    let wide = mixture(&[(0.0, 0.0, 0.3), (0.0, 100.0, 0.7)]);
    for law in [sharp, wide] {
        mixed_close(
            finite(&law.log_score(&target(0.0), &measure(&[0.0])).unwrap()),
            mixed_oracle("zero_log_0"),
        );
    }
    let no_mass = mixture(&[(0.0, 0.001, 1.0)]);
    let atom_score = no_mass.log_score(&target(0.0), &measure(&[0.0])).unwrap();
    assert_eq!(atom_score.loss(), LossValue::PositiveInfinity);
    atom_score.require_full_law().unwrap();
    assert!(finite(&no_mass.log_score(&target(0.0), &measure(&[])).unwrap()) < 0.0);
}

#[test]
fn shared_measure_can_include_atoms_absent_from_one_of_the_reports() {
    let zero = mixture(&[(0.0, 0.0, 0.2), (2.0, 1.0, 0.8)]);
    let one = mixture(&[(1.0, 0.0, 0.4), (2.0, 1.0, 0.6)]);
    let shared = measure(&[0.0, 1.0]);
    let finite_mass = zero.log_score(&target(0.0), &shared).unwrap();
    let impossible = one.log_score(&target(0.0), &shared).unwrap();
    assert!(finite_mass.loss().finite().is_some());
    assert_eq!(impossible.loss(), LossValue::PositiveInfinity);
    finite_mass.ensure_compatible_with(&impossible).unwrap();
    let continuous = zero.log_score(&target(2.0), &shared).unwrap();
    continuous.ensure_compatible_with(&one.log_score(&target(2.0), &shared).unwrap()).unwrap();
}

#[test]
fn measures_must_dominate_the_whole_law_and_match_across_comparisons() {
    let law = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    refusal(law.log_score(&target(2.0), &measure(&[])));
    refusal(law.log_score(&target(2.0), &measure(&[1.0])));
    refusal(law.log_score(&target(2.0), &DominatingMeasure::quantity_counting(space())));
    refusal(law.log_score(
        &target(2.0), &DominatingMeasure::named("gas-day-flow", "lebesgue-plus-unit-atoms").unwrap(),
    ));
    let one = law.log_score(&target(2.0), &measure(&[0.0])).unwrap();
    let other = law.log_score(&target(2.0), &measure(&[0.0, 1.0])).unwrap();
    assert_eq!(one.loss(), other.loss());
    refusal(one.ensure_compatible_with(&other));
    refusal(one.ensure_compatible_with(&law.log_score(&target(3.0), &measure(&[0.0])).unwrap()));
}

#[test]
fn mixed_measure_validation_preserves_exact_coordinate_support() {
    refusal(DominatingMeasure::lebesgue_with_atoms(space(), vec![target(1.0), target(0.0)]));
    refusal(DominatingMeasure::lebesgue_with_atoms(space(), vec![target(0.0), target(0.0)]));
    let other = TargetValue::new(QuantitySpace::new("gas-day-flow", "MMcf/d").unwrap(), number(0.0));
    refusal(DominatingMeasure::lebesgue_with_atoms(space(), vec![other]));
    let shared = measure(&[-1.0, 0.0, 2.0]);
    assert_eq!(shared.atom_support().unwrap(), &[target(-1.0), target(0.0), target(2.0)]);
    assert_eq!(shared.quantity_space(), Some(&space()));
    assert_eq!(shared.sample_space(), "gas-day-flow");
    assert_eq!(shared.measure_name(), "lebesgue-plus-unit-atoms");
}

#[test]
fn constructor_rejects_shapes_ineffective_weights_and_coordinate_substitution() {
    refusal(GaussianMixture::new(vec![], vec![]));
    refusal(GaussianMixture::new(vec![MixtureComponent::Atom(target(0.0))], vec![]));
    let excessive = GaussianMixture::MAX_COMPONENTS + 1;
    refusal(GaussianMixture::new(
        vec![MixtureComponent::Atom(target(0.0)); excessive], vec![weight(1.0); excessive],
    ));
    refusal(GaussianMixture::new(
        vec![MixtureComponent::Atom(target(0.0)), MixtureComponent::Gaussian(gaussian(0.0, 1.0))],
        vec![weight(f64::MAX), weight(f64::from_bits(1))],
    ));
    let other = TargetValue::new(QuantitySpace::new("other-flow", "Bcf/d").unwrap(), number(0.0));
    refusal(GaussianMixture::new(
        vec![MixtureComponent::Atom(other.clone()), MixtureComponent::Gaussian(gaussian(0.0, 1.0))],
        vec![weight(1.0); 2],
    ));
    let valid = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    refusal(valid.crps(&other));
    refusal(valid.log_score(&other, &measure(&[0.0])));
    let wrong_measure = DominatingMeasure::lebesgue_with_atoms(
        other.space().clone(), vec![other],
    ).unwrap();
    refusal(valid.log_score(&target(0.0), &wrong_measure));
}

#[test]
fn maximum_size_is_finite_and_original_component_order_and_weights_are_retained() {
    let count = GaussianMixture::MAX_COMPONENTS;
    let report = GaussianMixture::new(
        vec![MixtureComponent::Atom(target(0.0)); count], vec![weight(f64::MAX); count],
    ).unwrap();
    assert_eq!(report.components().len(), count);
    assert_eq!(report.weights(), vec![weight(f64::MAX); count]);
    assert_eq!(finite(&report.crps(&target(0.0)).unwrap()), 0.0);
    assert_eq!(finite(&report.log_score(&target(0.0), &measure(&[0.0])).unwrap()), 0.0);
}

#[test]
fn weight_scaling_and_component_reordering_preserve_the_law() {
    let first = mixture(&[(0.0, 0.0, 1.0), (-2.0, 0.5, 2.0), (3.0, 1.25, 3.0)]);
    let permuted = mixture(&[(3.0, 1.25, 6.0), (0.0, 0.0, 2.0), (-2.0, 0.5, 4.0)]);
    mixed_close(finite(&first.crps(&target(1.0)).unwrap()), finite(&permuted.crps(&target(1.0)).unwrap()));
    mixed_close(
        finite(&first.log_score(&target(1.0), &measure(&[0.0])).unwrap()),
        finite(&permuted.log_score(&target(1.0), &measure(&[0.0])).unwrap()),
    );
    let huge = mixture(&[(0.0, 0.0, f64::MAX), (0.0, 1.0, f64::MAX)]);
    let unit = mixture(&[(0.0, 0.0, 1.0), (0.0, 1.0, 1.0)]);
    assert_eq!(huge.crps(&target(0.0)).unwrap(), unit.crps(&target(0.0)).unwrap());
}

#[test]
fn crps_and_mixed_log_respect_translation_and_coordinate_scaling() {
    let base = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    let translated = mixture(&[(8.0, 0.0, 0.3), (10.0, 1.0, 0.7)]);
    let scaled = mixture(&[(8.0, 0.0, 0.3), (16.0, 4.0, 0.7)]);
    for y in [0.0, 0.7, 2.0] {
        let original = finite(&base.crps(&target(y)).unwrap());
        mixed_close(finite(&translated.crps(&target(y + 8.0)).unwrap()), original);
        mixed_close(finite(&scaled.crps(&target(4.0 * y + 8.0)).unwrap()), 4.0 * original);
    }
    let atomic_log = finite(&base.log_score(&target(0.0), &measure(&[0.0])).unwrap());
    mixed_close(finite(&scaled.log_score(&target(8.0), &measure(&[8.0])).unwrap()), atomic_log);
    let continuous_log = finite(&base.log_score(&target(0.7), &measure(&[0.0])).unwrap());
    mixed_close(
        finite(&scaled.log_score(&target(10.8), &measure(&[8.0])).unwrap()),
        continuous_log + mixed_oracle("ln_4"),
    );
}

#[test]
fn a_rare_continuous_component_keeps_its_squared_crps_and_atomic_log_complement() {
    let report = mixture(&[(0.0, 0.0, 1.0), (0.0, 1.0, 1.0e-20)]);
    let crps = finite(&report.crps(&target(0.0)).unwrap());
    assert!(crps > 0.0);
    mixed_close(crps / 1.0e-40, oracle("gaussian_standard_zero"));
    let log = finite(&report.log_score(&target(0.0), &measure(&[0.0])).unwrap());
    assert!(log > 0.0);
    mixed_close(log / 1.0e-20, 1.0);
}

#[test]
fn dimensional_kernel_is_weighted_before_tiny_probabilities_are_squared() {
    let report = mixture(&[(0.0, 0.0, 1.0), (0.0, 1.0e300, 1.0e-200)]);
    let crps = finite(&report.crps(&target(0.0)).unwrap());
    assert!(crps > 0.0);
    mixed_close(crps * 1.0e100, oracle("gaussian_standard_zero"));
    let too_small = mixture(&[(0.0, 0.0, 1.0), (0.0, 1.0, 1.0e-200)]);
    refusal(too_small.crps(&target(0.0)));
}

#[test]
fn unequal_centered_scales_use_the_rationalized_positive_cross_moment() {
    let wide = mixture(&[(0.0, 1.0e200, 1.0e-100), (0.0, 1.0, 1.0)]);
    mixed_close(finite(&wide.crps(&target(0.0)).unwrap()), 2.0 * oracle("gaussian_standard_zero"));
    let huge = mixture(&[(0.0, f64::MAX, 1.0), (0.0, f64::MAX * 0.5, 1.0)]);
    let unit = mixture(&[(0.0, 1.0, 1.0), (0.0, 0.5, 1.0)]);
    mixed_close(finite(&huge.crps(&target(0.0)).unwrap()) / f64::MAX, finite(&unit.crps(&target(0.0)).unwrap()));
}

#[test]
fn log_sum_exp_keeps_finite_far_tail_loss_when_every_raw_density_underflows() {
    let law = mixture(&[(0.0, 1.0, 0.4), (1.0, 1.0, 0.6)]);
    let score = law.log_score(&target(40.0), &measure(&[])).unwrap();
    mixed_close(finite(&score), mixed_oracle("log_tail_40"));
    score.require_full_law().unwrap();
    let rare = mixture(&[(10.0, 0.0, 1.0), (0.0, 1.0, 1.0e-300)]);
    assert!(finite(&rare.log_score(&target(0.0), &measure(&[10.0])).unwrap()) > 690.0);
}

#[test]
fn true_zero_and_arithmetic_range_failure_are_distinct_log_outcomes() {
    let absent = mixture(&[(0.0, 0.0, 1.0)]);
    assert_eq!(absent.log_score(&target(1.0), &measure(&[0.0])).unwrap().loss(), LossValue::PositiveInfinity);
    // Unrepresentable relative density refuses when total == 0.0 (entire log density would vanish).
    // Power-of-two weights [0.125, 0.125, 0.25, 0.5] normalize without rounding in `normalized_weights`
    // (max = 0.5, denominator = 2.0) and admit an exact binary64 sigma with `ln(0.125) - loss == 0.0`.
    let target_log = det::ln(0.125).unwrap();
    let approx_sigma = det::exp(target_log - 0.5 * det::ln(std::f64::consts::TAU).unwrap()).unwrap();
    let mut exact_sigma = None;
    let base_bits = approx_sigma.to_bits();
    for delta in -16_i64..=16_i64 {
        let s = f64::from_bits(base_bits.wrapping_add_signed(delta));
        let loss = gaussian(0.0, s).log_score(&target(0.0)).unwrap().loss().finite().unwrap().get();
        if target_log - loss == 0.0 {
            exact_sigma = Some(s);
            break;
        }
    }
    let s0 = exact_sigma.expect("expected exact binary64 sigma yielding maximum == 0.0");
    refusal(
        mixture(&[(0.0, s0, 0.125), (100.0, s0, 0.125), (100.0, s0, 0.25), (100.0, s0, 0.5)])
            .log_score(&target(0.0), &measure(&[])),
    );
    // When post-cancellation total != 0.0, a provably negligible far-away Gaussian tail elides cleanly.
    let separated_log = mixture(&[(0.0, 1.0, 0.5), (100.0, 1.0, 0.5)]).log_score(&target(0.0), &measure(&[])).unwrap();
    mixed_close(finite(&separated_log), -(det::ln(0.5).unwrap() - 0.5 * det::ln(std::f64::consts::TAU).unwrap()));
    refusal(mixture(&[(0.0, f64::MIN_POSITIVE, 1.0)]).log_score(&target(f64::MAX), &measure(&[])));
}

#[test]
fn unresolved_positive_cross_terms_refuse_instead_of_becoming_atoms_or_clipped_zero() {
    let unresolved = mixture(&[(0.0, 1.0, 1.0), (1.0 + f64::EPSILON, 0.0, 1.0)]);
    refusal(unresolved.crps(&target(1.0)));
    // Opposite-side far-separated Gaussians have baseline == 0 and unrepresentable positive overlap.
    let opposite_far = mixture(&[(-40.0, 1.0, 1.0), (40.0, 1.0, 1.0)]);
    refusal(opposite_far.crps(&target(0.0)));
    refusal(mixture(&[(-f64::MAX, 0.0, 1.0)]).crps(&target(f64::MAX)));
}

#[test]
fn separated_same_side_mixtures_preserve_exact_closed_form_crps_and_ledger_dispatch() {
    // Independent analytic value for 0.5*N(100,1) + 0.5*delta(1) at y=0 (BD-039 Defect 1):
    // 0.25*(100 - 1/sqrt(pi)) + 0.25*1 + 0.5*1 = 25.75 - 1/(4*sqrt(pi)) (tails ~ 10^-2133).
    let expected_100_1 = 25.75 - 0.25 / std::f64::consts::PI.sqrt();
    let right_sep = mixture(&[(100.0, 1.0, 0.5), (1.0, 0.0, 0.5)]);
    mixed_close(finite(&right_sep.crps(&target(0.0)).unwrap()), expected_100_1);
    // Mirror reflection across y=0 and translation by +50.
    let left_sep = mixture(&[(-100.0, 1.0, 0.5), (-1.0, 0.0, 0.5)]);
    mixed_close(finite(&left_sep.crps(&target(0.0)).unwrap()), expected_100_1);
    let shifted = mixture(&[(150.0, 1.0, 0.5), (51.0, 0.0, 0.5)]);
    mixed_close(finite(&shifted.crps(&target(50.0)).unwrap()), expected_100_1);

    // Same-side Gaussian pair 0.5*N(0,1) + 0.5*N(1,1) at y=40 has exact baseline=39, pair_tail=T(1,sqrt(2)).
    let pair_s = 2.0_f64.sqrt();
    let z = 1.0 / pair_s;
    let t_pair = pair_s
        * (det::exp(-0.5 * z * z).unwrap() / std::f64::consts::TAU.sqrt()
            - z * 0.5 * det::erfc(z * std::f64::consts::FRAC_1_SQRT_2).unwrap());
    let expected_0_1_40 = 0.25 * (40.0 - 1.0 / std::f64::consts::PI.sqrt())
        + 0.25 * (39.0 - 1.0 / std::f64::consts::PI.sqrt())
        + 0.5 * (39.0 - t_pair);
    let pair_far = mixture(&[(0.0, 1.0, 1.0), (1.0, 1.0, 1.0)]);
    mixed_close(finite(&pair_far.crps(&target(40.0)).unwrap()), expected_0_1_40);

    // BD-039 AC1: RegisteredLaw::GaussianMixture ledger registration + resolution dispatch.
    let zero_inf = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    let world = fpline_core::WorldId::parse("shp.deplocal").unwrap();
    // Omitting atom 0.0 from declared_atoms must fail validation with 617!
    let bad_mix = fpline_forecast::RegisteredMixture::from_declared_atoms(zero_inf.clone(), vec![]);
    assert!(bad_mix.is_err());

    let reg_mix = fpline_forecast::RegisteredMixture::from_declared_atoms(zero_inf, vec![target(0.0)])
        .expect("valid registered mixture");
    let reg = ForecastRegistration::freeze(
        world, "Q-MIX-1", "C000101", "anc_1", "op",
        ForecastEstimand::Observable, 1_800_000_000, "ferc:p700",
        RegisteredLaw::GaussianMixture(reg_mix),
        vec![], false,
    ).expect("valid mixture registration");
    let nonce = BlindingNonce::from_bytes(*fpline_core::hash::hash(b"bd039-mix-nonce-1").as_bytes()).unwrap();
    let commit = BlindedCommitment::commit(&reg, nonce);
    let mut proof = b"TSA-MIX:".to_vec();
    proof.extend_from_slice(commit.commitment_digest.to_hex().as_bytes());
    let receipt = IndependentTimeReceipt {
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.test".into(),
            token_digest: fpline_core::hash::hash(&proof),
        },
        commitment_digest: commit.commitment_digest,
        receipt_unix_secs: 1_799_999_000,
        trust_anchor_digest: fpline_core::hash::hash(b"ta"),
        proof_bytes: proof,
    };
    let disc = DisclosureEvidence {
        question_id: "Q-MIX-1".into(),
        respondent_id: "C000101".into(),
        earliest_public_disclosure_unix_secs: 1_800_100_000,
        disclosure_locator: "ferc:accession:1".into(),
        observation_source_digest: fpline_core::hash::hash(b"obs"),
    };
    let out = ForecastOutcome::Real { space: space(), value: number(0.7) };
    let res = resolve_forecast(&reg, &commit, nonce, &receipt, &disc, Some(&out), None).expect("resolve mixture");
    assert_eq!(res.disposition, ResolutionDisposition::Counted);
    mixed_close(finite(res.primary_score.as_ref().unwrap()), mixed_oracle("zero_crps_p7"));
    mixed_close(finite(res.secondary_log_score.as_ref().unwrap()), mixed_oracle("zero_log_p7"));

    // W16-FC-2: 2-Gaussian same-side separated mixture resolves BOTH CRPS and secondary log score!
    let sep_gauss = mixture(&[(1.0, 1.0, 0.5), (100.0, 1.0, 0.5)]);
    let sep_mix = fpline_forecast::RegisteredMixture::from_declared_atoms(sep_gauss, vec![])
        .expect("valid separated registered mixture");
    let sep_reg = ForecastRegistration::freeze(
        fpline_core::WorldId::parse("shp.deplocal").unwrap(), "Q-MIX-SEP", "C000101", "anc_1", "op",
        ForecastEstimand::Observable, 1_800_000_000, "ferc:p700",
        RegisteredLaw::GaussianMixture(sep_mix),
        vec![], false,
    ).expect("valid separated gaussian mixture");
    let sep_commit = BlindedCommitment::commit(&sep_reg, nonce);
    let mut sep_proof = b"TSA-SEP:".to_vec();
    sep_proof.extend_from_slice(sep_commit.commitment_digest.to_hex().as_bytes());
    let sep_rcpt = IndependentTimeReceipt {
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa.test".into(), token_digest: fpline_core::hash::hash(&sep_proof) },
        commitment_digest: sep_commit.commitment_digest,
        receipt_unix_secs: 1_799_999_000, trust_anchor_digest: fpline_core::hash::hash(b"ta"), proof_bytes: sep_proof,
    };
    let sep_disc = DisclosureEvidence {
        question_id: "Q-MIX-SEP".into(), respondent_id: "C000101".into(),
        earliest_public_disclosure_unix_secs: 1_800_100_000,
        disclosure_locator: "ferc:accession:sep".into(), observation_source_digest: fpline_core::hash::hash(b"obs-sep"),
    };
    let sep_out = ForecastOutcome::Real { space: space(), value: number(0.0) };
    let sep_res = resolve_forecast(&sep_reg, &sep_commit, nonce, &sep_rcpt, &sep_disc, Some(&sep_out), None)
        .expect("separated Gaussian mixture must resolve both CRPS and log score");
    assert_eq!(sep_res.disposition, ResolutionDisposition::Counted);
    assert!(sep_res.primary_score.is_some());
    mixed_close(
        finite(sep_res.secondary_log_score.as_ref().unwrap()),
        -(det::ln(0.5).unwrap() - 0.5 - 0.5 * det::ln(std::f64::consts::TAU).unwrap()),
    );
    assert_eq!(res.primary_score.as_ref().unwrap().representation(), Representation::GaussianMixture);
}

#[test]
fn identical_input_order_replays_all_score_metadata_and_bits() {
    let law = mixture(&[(0.0, 0.0, 0.2), (-2.0, 0.5, 0.35), (3.0, 1.25, 0.45)]);
    let crps = law.crps(&target(1.0)).unwrap();
    let log = law.log_score(&target(1.0), &measure(&[0.0])).unwrap();
    for _ in 0..100 {
        assert_eq!(law.crps(&target(1.0)).unwrap(), crps);
        assert_eq!(law.log_score(&target(1.0), &measure(&[0.0])).unwrap(), log);
    }
}

/// Test-only integration against an independent expectation. It is neither a
/// public numerical CRPS algorithm nor a numerical error certificate.
fn integrate(f: impl Fn(f64) -> f64, lower: f64, upper: f64) -> f64 {
    let count = 8192_u32;
    let step = (upper - lower) / f64::from(count);
    let mut terms = vec![f(lower), f(upper)];
    for index in 1..count {
        let factor = if index % 2 == 0 { 2.0 } else { 4.0 };
        terms.push(factor * f(lower + f64::from(index) * step));
    }
    pairwise_sum(&terms).unwrap() * step / 3.0
}

#[test]
fn honest_mixed_distribution_minimizes_expected_crps_against_weight_and_width_distortions() {
    let mut scores = Vec::new();
    for (atom_weight, sigma, name) in [
        (0.3, 1.0, "honest"), (0.6, 1.0, "wrong_mass"), (0.3, 1.25, "inflated"),
    ] {
        let law = mixture(&[(0.0, 0.0, atom_weight), (2.0, sigma, 1.0 - atom_weight)]);
        let integrand = |y: f64| {
            let z = y - 2.0;
            finite(&law.crps(&target(y)).unwrap())
                * det::exp(-0.5 * z * z).unwrap() / std::f64::consts::TAU.sqrt()
        };
        // Split the cusp at the atom; twelve Gaussian standard deviations
        // surround the continuous truth. The separate atomic expectation is exact.
        let expected = 0.3 * finite(&law.crps(&target(0.0)).unwrap())
            + 0.7 * (integrate(integrand, -10.0, 0.0) + integrate(integrand, 0.0, 14.0));
        mixed_close(expected, mixed_oracle(&format!("expected_zero_{name}")));
        scores.push(expected);
    }
    assert!(scores[0] < scores[1] && scores[0] < scores[2]);
}

#[test]
fn honest_mixed_log_loss_minimizes_the_known_atomic_and_gaussian_expectation() {
    let mut scores = Vec::new();
    for (atom_weight, sigma, name) in [
        (0.3, 1.0, "honest"), (0.6, 1.0, "wrong_mass"), (0.3, 1.25, "inflated"),
    ] {
        let law = mixture(&[(0.0, 0.0, atom_weight), (2.0, sigma, 1.0 - atom_weight)]);
        let shared = measure(&[0.0]);
        let log = |y| finite(&law.log_score(&target(y), &shared).unwrap());
        // Off the atom this one-Gaussian log density is quadratic. These normal
        // quadrature nodes integrate that polynomial exactly and never hit zero.
        let offset = 3.0_f64.sqrt();
        let continuous = log(2.0 - offset) / 6.0 + 2.0 * log(2.0) / 3.0 + log(2.0 + offset) / 6.0;
        let expected = 0.3 * log(0.0) + 0.7 * continuous;
        mixed_close(expected, mixed_oracle(&format!("expected_zero_log_{name}")));
        scores.push(expected);
    }
    assert!(scores[0] < scores[1] && scores[0] < scores[2]);
}

fn freeze_ensemble(law: GaussianMixture, measure: DominatingMeasure) -> ForecastRegistration {
    let ensemble = ledger::RegisteredMixture::new(law, measure).unwrap();
    ForecastRegistration::freeze(
        fpline_core::WorldId::parse("sho.local.1").unwrap(), "flow-day", "station", "anc_input",
        "ensemble", ForecastEstimand::Observable, 200, "published daily flow",
        RegisteredLaw::GaussianMixture(ensemble), vec![], false,
    ).unwrap()
}

#[test]
fn registered_mixed_law_replays_atom_continuous_and_zero_mass_losses() {
    use fpline_core::hash::hash;
    use ledger::{ForecastScoreChannel, replay_recorded_resolution};

    let shared = measure(&[0.0, 1.0]);
    let law = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    let registration = freeze_ensemble(law.clone(), shared.clone());
    let nonce = BlindingNonce::from_bytes(*hash(b"mixture-opening").as_bytes()).unwrap();
    let commitment = BlindedCommitment::commit(&registration, nonce);
    let proof = commitment.commitment_digest.as_bytes().to_vec();
    let receipt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest, receipt_unix_secs: 100,
        trust_anchor_digest: hash(b"fixture authority"),
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "fixture authority".into(), token_digest: hash(&proof),
        },
        proof_bytes: proof,
    };
    let disclosure = DisclosureEvidence {
        question_id: registration.question_id.clone(), respondent_id: registration.respondent_id.clone(),
        earliest_public_disclosure_unix_secs: 300, disclosure_locator: "published station reading".into(),
        observation_source_digest: hash(b"fixture station data"),
    };

    for (y, oracle_suffix) in [(0.0, Some("0")), (2.0, Some("2")), (1.0, None)] {
        let observation = ForecastOutcome::Real { space: space(), value: number(y) };
        let result = resolve_forecast(
            &registration, &commitment, nonce, &receipt, &disclosure, Some(&observation), None,
        ).unwrap();
        assert_eq!(result.disposition, ResolutionDisposition::Counted);
        let primary = result.primary_score.as_ref().unwrap();
        let log = result.secondary_log_score.as_ref().unwrap();
        assert_eq!(primary.contract(), &registration.law.score_contract(ForecastScoreChannel::Primary).unwrap());
        assert_eq!(log.contract(), &registration.law.score_contract(ForecastScoreChannel::Log).unwrap());
        assert_eq!(log.contract().units(), ScoreUnits::Nats(shared.clone()));
        assert_eq!(primary, &law.crps(&target(y)).unwrap());
        if let Some(suffix) = oracle_suffix {
            mixed_close(finite(primary), mixed_oracle(&format!("zero_crps_{suffix}")));
            mixed_close(finite(log), mixed_oracle(&format!("zero_log_{suffix}")));
        } else {
            // The comparison measure has an atom here that this report assigns no mass.
            assert_eq!(log.loss(), LossValue::PositiveInfinity);
        }
        let replayed = replay_recorded_resolution(
            &registration, &commitment, nonce, &receipt, &disclosure, Some(&observation),
            None, result.resolution_digest,
        ).unwrap();
        assert_eq!(replayed, result);
    }
}

#[test]
fn mixture_opening_binds_component_kinds_order_parameters_weights_and_shared_measure() {
    use fpline_core::hash::hash;
    use ledger::{ForecastScoreChannel, RegisteredMixture};

    let shared = measure(&[0.0, 1.0]);
    let original = mixture(&[(0.0, 0.0, 0.3), (2.0, 1.0, 0.7)]);
    let registration = freeze_ensemble(original.clone(), shared.clone());
    let nonce = BlindingNonce::from_bytes(*hash(b"mixture-commitment").as_bytes()).unwrap();
    let commitment = BlindedCommitment::commit(&registration, nonce);
    commitment.verify_reveal(&registration, nonce).unwrap();
    for parts in [
        [(2.0, 1.0, 0.7), (0.0, 0.0, 0.3)],
        [(0.0, 0.1, 0.3), (2.0, 1.0, 0.7)],
        [(1.0, 0.0, 0.3), (2.0, 1.0, 0.7)],
        [(0.0, 0.0, 0.3), (3.0, 1.0, 0.7)],
        [(0.0, 0.0, 0.3), (2.0, 1.5, 0.7)],
        [(0.0, 0.0, 0.6), (2.0, 1.0, 1.4)],
    ] {
        let changed = freeze_ensemble(mixture(&parts), shared.clone());
        assert_eq!(commitment.verify_reveal(&changed, nonce), Err(LedgerForecastError::CommitmentMismatch));
    }
    let alternate = freeze_ensemble(original.clone(), measure(&[0.0]));
    assert_eq!(commitment.verify_reveal(&alternate, nonce), Err(LedgerForecastError::CommitmentMismatch));
    let original_log = registration.law.score_contract(ForecastScoreChannel::Log).unwrap();
    refusal(original_log.ensure_same_rule(&alternate.law.score_contract(ForecastScoreChannel::Log).unwrap()));

    for invalid in [
        measure(&[1.0]), DominatingMeasure::lebesgue(space()),
        DominatingMeasure::quantity_counting(space()), DominatingMeasure::named("flow", "custom").unwrap(),
        DominatingMeasure::lebesgue(QuantitySpace::new("gas-day-flow", "m3/s").unwrap()),
    ] {
        refusal(RegisteredMixture::new(original.clone(), invalid));
    }
}
