//! Synthetic arithmetic controls, not the independent labelled crosswalk audit.
use fpline_claim::ScopeId;
use fpline_core::{Digest, hash::hash};
use fpline_crosswalk::matching::*;
use fpline_units::Rational;
use std::collections::{BTreeMap, BTreeSet};

fn pin(value: &str) -> Digest {
    hash(value.as_bytes())
}
fn unavailable() -> Comparison {
    Comparison::Unavailable(ScopeId::parse("state-not-reported").unwrap())
}
fn field(feature: Feature, m: f64, u: f64) -> FeatureParameters {
    FeatureParameters::new(feature, m, u).unwrap()
}
fn model(prior: f64, fields: Vec<FeatureParameters>) -> FsModel {
    let parameters = FsModel::parameter_digest(prior, &fields).unwrap();
    FsModel::new(
        prior,
        fields,
        ModelBinding {
            source: pin("synthetic explicitly supplied parameters"),
            registry: pin("synthetic method-prior registry"),
            model: parameters,
        },
    )
    .unwrap()
}
fn comparisons(values: &[(Feature, Comparison)]) -> BTreeMap<Feature, Comparison> {
    values.iter().cloned().collect()
}
fn close(actual: f64, expected: f64, absolute: f64) {
    assert!(
        (actual - expected).abs() <= absolute,
        "actual={actual:.17e}, expected={expected:.17e}"
    );
}
fn observation(name: &str, values: &[(Feature, Comparison)]) -> EmObservation {
    EmObservation::new(pin(name), comparisons(values)).unwrap()
}
fn two_field_model() -> FsModel {
    model(
        0.1,
        vec![
            field(Feature::Name, 0.9, 0.1),
            field(Feature::Commodity, 0.8, 0.2),
        ],
    )
}

#[test]
fn bead_known_answer_preserves_likelihood_weight_and_prior_separately() {
    let result = score(
        &two_field_model(),
        pin("pair-C000001-OPID1"),
        comparisons(&[
            (Feature::Name, Comparison::Agree),
            (Feature::Commodity, Comparison::Disagree),
        ]),
    )
    .unwrap();
    // Independently: likelihood ratio 9 * (1/4) = 9/4; prior odds1/9;
    // posterior odds1/4 and posterior1/5. Decimal reference lives beside tests.
    close(result.weight().get(), 0.810_930_216_216_328_8, 2e-15);
    close(
        result.prior_log_odds().get(),
        -2.197_224_577_336_219_6,
        2e-15,
    );
    close(result.log_odds().get(), -1.386_294_361_119_890_6, 3e-15);
    close(result.posterior().get(), 0.2, 8e-16);
    assert_eq!(result.candidate_input_digest(), pin("pair-C000001-OPID1"));
    assert_eq!(result.model_digest(), two_field_model().digest());
    assert_eq!(result.model_binding(), two_field_model().binding());
}

#[test]
fn exposed_contributions_sum_to_exact_stored_weight() {
    let fields = vec![
        field(Feature::Name, 0.91, 0.03),
        field(Feature::Commodity, 0.81, 0.31),
        field(Feature::States, 0.73, 0.42),
        field(Feature::Counties, 0.64, 0.23),
        field(Feature::Coordinates, 0.96, 0.01),
    ];
    let values = comparisons(&[
        (Feature::Coordinates, Comparison::Disagree),
        (Feature::Commodity, Comparison::Agree),
        (Feature::Name, Comparison::Agree),
        (Feature::States, unavailable()),
        (Feature::Counties, Comparison::Disagree),
    ]);
    let result = score(&model(0.23, fields), pin("all-fields"), values).unwrap();
    let sum = result
        .contributions()
        .iter()
        .filter_map(FeatureContribution::weight)
        .fold(0.0, |sum, value| sum + value.get());
    assert_eq!(sum.to_bits(), result.weight().to_bits());
    assert_eq!(
        result
            .contributions()
            .iter()
            .map(FeatureContribution::feature)
            .collect::<Vec<_>>(),
        vec![
            Feature::Name,
            Feature::Commodity,
            Feature::States,
            Feature::Counties,
            Feature::Coordinates
        ]
    );
    assert!(result.contributions()[2].weight().is_none());
}

#[test]
fn model_and_input_permutation_preserve_all_score_bytes() {
    let fields = vec![
        field(Feature::Name, 0.9, 0.1),
        field(Feature::Commodity, 0.8, 0.2),
    ];
    let mut reversed = fields.clone();
    reversed.reverse();
    assert_eq!(
        FsModel::parameter_digest(0.1, &fields),
        FsModel::parameter_digest(0.1, &reversed)
    );
    let a = model(0.1, fields);
    let b = model(0.1, reversed);
    assert_eq!(a, b);
    let one = comparisons(&[
        (Feature::Name, Comparison::Agree),
        (Feature::Commodity, Comparison::Disagree),
    ]);
    let two = comparisons(&[
        (Feature::Commodity, Comparison::Disagree),
        (Feature::Name, Comparison::Agree),
    ]);
    assert_eq!(score(&a, pin("pair"), one), score(&b, pin("pair"), two));
}

#[test]
fn missing_comparison_is_omitted_and_keeps_its_reason() {
    let full_model = two_field_model();
    let missing = score(
        &full_model,
        pin("missing-field"),
        comparisons(&[
            (Feature::Name, Comparison::Agree),
            (Feature::Commodity, unavailable()),
        ]),
    )
    .unwrap();
    let single = score(
        &model(0.1, vec![field(Feature::Name, 0.9, 0.1)]),
        pin("single-field"),
        comparisons(&[(Feature::Name, Comparison::Agree)]),
    )
    .unwrap();
    assert_eq!(missing.weight(), single.weight());
    assert_eq!(missing.posterior(), single.posterior());
    assert_eq!(missing.contributions()[1].comparison(), &unavailable());
    assert_eq!(missing.contributions()[1].weight(), None);
    let disagree = score(
        &full_model,
        pin("negative-evidence"),
        comparisons(&[
            (Feature::Name, Comparison::Agree),
            (Feature::Commodity, Comparison::Disagree),
        ]),
    )
    .unwrap();
    assert_ne!(missing.weight(), disagree.weight());
}

#[test]
fn all_missing_returns_the_prior_without_fabricating_evidence() {
    let result = score(
        &two_field_model(),
        pin("both-unavailable"),
        comparisons(&[
            (Feature::Name, unavailable()),
            (Feature::Commodity, unavailable()),
        ]),
    )
    .unwrap();
    assert_eq!(result.weight().to_bits(), 0);
    close(result.posterior().get(), 0.1, 2e-16);
    assert!(
        result
            .contributions()
            .iter()
            .all(|row| row.weight().is_none())
    );
}

#[test]
fn unknown_feature_is_not_equivalent_to_silently_dropping_a_feature() {
    let model = two_field_model();
    assert_eq!(
        score(
            &model,
            pin("incomplete"),
            comparisons(&[(Feature::Name, Comparison::Agree)])
        ),
        Err(MatchError::FeatureRosterMismatch)
    );
    assert_eq!(
        score(
            &model,
            pin("extra"),
            comparisons(&[
                (Feature::Name, Comparison::Agree),
                (Feature::Commodity, Comparison::Agree),
                (Feature::Coordinates, unavailable()),
            ])
        ),
        Err(MatchError::FeatureRosterMismatch)
    );
}

#[test]
fn changing_missing_reason_or_evidence_pins_changes_identity_even_when_numbers_match() {
    let model = two_field_model();
    let values = comparisons(&[
        (Feature::Name, Comparison::Agree),
        (Feature::Commodity, unavailable()),
    ]);
    let original = score(&model, pin("original pair"), values.clone()).unwrap();
    let other_pair = score(&model, pin("other pair"), values.clone()).unwrap();
    assert_eq!(original.posterior(), other_pair.posterior());
    assert_ne!(original.digest(), other_pair.digest());
    let mut other_reason = values.clone();
    other_reason.insert(
        Feature::Commodity,
        Comparison::Unavailable(ScopeId::parse("commodity-not-comparable").unwrap()),
    );
    let other_reason = score(&model, pin("original pair"), other_reason).unwrap();
    assert_eq!(original.posterior(), other_reason.posterior());
    assert_ne!(original.digest(), other_reason.digest());
    let mut binding = *model.binding();
    binding.registry = pin("different source registry");
    let other_model = FsModel::new(
        model.prior().get(),
        model.parameters().values().copied().collect(),
        binding,
    )
    .unwrap();
    let other_model = score(&other_model, pin("original pair"), values).unwrap();
    assert_eq!(original.posterior(), other_model.posterior());
    assert_ne!(original.model_digest(), other_model.model_digest());
    assert_ne!(original.digest(), other_model.digest());
}

#[test]
fn extreme_likelihood_ratios_do_not_overflow_before_the_logarithm() {
    let tiny = f64::from_bits(1);
    assert!((0.9 / tiny).is_infinite());
    let high = score(
        &model(0.5, vec![field(Feature::Name, 0.9, tiny)]),
        pin("extreme-high"),
        comparisons(&[(Feature::Name, Comparison::Agree)]),
    )
    .unwrap();
    assert!(high.weight().get().is_finite());
    assert_eq!(high.posterior().get(), 1.0);
    let low = score(
        &model(0.5, vec![field(Feature::Name, tiny, 0.9)]),
        pin("extreme-low"),
        comparisons(&[(Feature::Name, Comparison::Agree)]),
    )
    .unwrap();
    assert!(low.weight().get().is_finite());
    assert!(
        low.posterior().get() > 0.0,
        "a representable subnormal posterior must survive"
    );
}

#[test]
fn saturated_logits_are_finite_closed_interval_probabilities() {
    let fields = [
        Feature::Name,
        Feature::Commodity,
        Feature::States,
        Feature::Counties,
        Feature::Coordinates,
    ];
    for (m, u, expected) in [(1e-300, 0.9, 0.0), (0.9, 1e-300, 1.0)] {
        let model = model(
            0.5,
            fields.iter().map(|feature| field(*feature, m, u)).collect(),
        );
        let values = fields
            .iter()
            .map(|feature| (*feature, Comparison::Agree))
            .collect();
        let result = score(&model, pin("saturated-pair"), values).unwrap();
        assert!(result.weight().get().is_finite());
        assert!(result.log_odds().get().is_finite());
        assert_eq!(result.posterior().get(), expected);
    }
}

#[test]
fn malformed_probabilities_and_pins_refuse_instead_of_getting_defaults() {
    for value in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -0.1,
        -0.0,
        0.0,
        1.0,
        1.1,
    ] {
        assert_eq!(
            FeatureParameters::new(Feature::Name, value, 0.1),
            Err(MatchError::InvalidProbability)
        );
        assert_eq!(
            FeatureParameters::new(Feature::Name, 0.9, value),
            Err(MatchError::InvalidProbability)
        );
        assert_eq!(
            FsModel::parameter_digest(value, &[field(Feature::Name, 0.9, 0.1)]),
            Err(MatchError::InvalidProbability)
        );
    }
    let fields = vec![field(Feature::Name, 0.9, 0.1)];
    let binding = ModelBinding {
        source: pin("source"),
        registry: pin("registry"),
        model: FsModel::parameter_digest(0.1, &fields).unwrap(),
    };
    assert_eq!(
        FsModel::new(0.2, fields.clone(), binding),
        Err(MatchError::ModelPinMismatch)
    );
    assert_eq!(
        FsModel::new(
            0.1,
            fields.clone(),
            ModelBinding {
                source: Digest::from_bytes([0; 32]),
                ..binding
            }
        ),
        Err(MatchError::MissingEvidence)
    );
    assert_eq!(
        FsModel::parameter_digest(0.1, &[]),
        Err(MatchError::EmptyFeatures)
    );
    assert_eq!(
        FsModel::parameter_digest(0.1, &[fields[0], fields[0]]),
        Err(MatchError::DuplicateFeature)
    );
    assert_eq!(
        score(
            &model(0.1, fields),
            Digest::from_bytes([0; 32]),
            comparisons(&[(Feature::Name, Comparison::Agree)])
        ),
        Err(MatchError::MissingEvidence)
    );
}

#[test]
fn jaccard_is_exact_and_empty_union_is_unavailable() {
    let left = BTreeSet::from(["ND", "MN", "IA"]);
    let right = BTreeSet::from(["ND", "MN"]);
    assert_eq!(
        jaccard(&left, &right).unwrap(),
        Some(Rational::new(2, 3).unwrap())
    );
    assert_eq!(jaccard(&left, &right), jaccard(&right, &left));
    assert_eq!(jaccard(&left, &left).unwrap(), Some(Rational::ONE));
    assert_eq!(
        jaccard(&left, &BTreeSet::from(["TX"])).unwrap(),
        Some(Rational::ZERO)
    );
    assert_eq!(
        jaccard(&left, &BTreeSet::new()).unwrap(),
        Some(Rational::ZERO)
    );
    assert_eq!(
        jaccard::<&str>(&BTreeSet::new(), &BTreeSet::new()).unwrap(),
        None
    );
}

fn forty_sixty() -> Vec<EmObservation> {
    (0..100)
        .map(|index| {
            observation(
                &format!("independent-pair-{index:03}"),
                &[(
                    Feature::Name,
                    if index < 40 {
                        Comparison::Agree
                    } else {
                        Comparison::Disagree
                    },
                )],
            )
        })
        .collect()
}

#[test]
fn em_first_step_matches_independent_fraction_update_and_reports_nonconvergence() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let fitted = fit_em(&initial, forty_sixty(), EmPolicy::new(1, 1e-12).unwrap()).unwrap();
    // Responsibilities .9 for40 agreements and .1 for60 disagreements:
    // prior=42/100, m=36/42, u=4/58. These are independent Fraction results.
    assert_eq!(fitted.status(), EmStatus::IterationLimit);
    assert_eq!(fitted.steps().len(), 1);
    close(fitted.model().prior().get(), 0.42, 4e-15);
    close(
        fitted.model().parameters()[&Feature::Name].m().get(),
        6.0 / 7.0,
        4e-15,
    );
    close(
        fitted.model().parameters()[&Feature::Name].u().get(),
        2.0 / 29.0,
        4e-15,
    );
    assert!(fitted.steps()[0].max_parameter_change().get() > 1e-12);
    assert_eq!(fitted.initial_model_digest(), initial.digest());
    assert_eq!(fitted.model().binding().source, fitted.input_digest());
}

#[test]
fn em_converges_to_a_fitted_candidate_without_claiming_calibration() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let fitted = fit_em(&initial, forty_sixty(), EmPolicy::new(50, 1e-12).unwrap()).unwrap();
    assert_eq!(fitted.status(), EmStatus::Converged);
    assert!(fitted.steps().len() >= 2);
    assert!(fitted.steps().last().unwrap().max_parameter_change().get() <= 1e-12);
    close(fitted.model().prior().get(), 0.42, 1e-13);
    let m = fitted.model().parameters()[&Feature::Name].m().get();
    let u = fitted.model().parameters()[&Feature::Name].u().get();
    close(
        fitted.model().prior().get() * m + (1.0 - fitted.model().prior().get()) * u,
        0.4,
        1e-13,
    );
    // The independently derived Bernoulli mixture log likelihood is
    // 40 ln(.4) +60 ln(.6); the helper reference does not call candidate code.
    close(
        fitted.steps().last().unwrap().log_likelihood().get(),
        -67.301_166_700_925_65,
        2e-12,
    );
}

#[test]
fn em_omits_unavailable_values_from_both_feature_denominators() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let observations = vec![
        observation("agree", &[(Feature::Name, Comparison::Agree)]),
        observation("disagree", &[(Feature::Name, Comparison::Disagree)]),
        observation("unknown-one", &[(Feature::Name, unavailable())]),
        observation("unknown-two", &[(Feature::Name, unavailable())]),
    ];
    let fitted = fit_em(&initial, observations, EmPolicy::new(5, 1e-12).unwrap()).unwrap();
    assert_eq!(fitted.status(), EmStatus::Converged);
    assert_eq!(fitted.steps().len(), 1);
    close(fitted.model().prior().get(), 0.5, 1e-15);
    close(
        fitted.model().parameters()[&Feature::Name].m().get(),
        0.9,
        1e-15,
    );
    close(
        fitted.model().parameters()[&Feature::Name].u().get(),
        0.1,
        1e-15,
    );
}

#[test]
fn em_retains_a_small_nonmatch_tail_when_the_displayed_match_probability_is_one() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 1e-20)]);
    let agreement = score(
        &initial,
        pin("strong-agreement"),
        comparisons(&[(Feature::Name, Comparison::Agree)]),
    )
    .unwrap();
    assert_eq!(agreement.posterior().get(), 1.0);
    assert_eq!(1.0 - agreement.posterior().get(), 0.0);
    assert!(agreement.nonmatch_posterior().get() > 0.0);
    let fitted = fit_em(
        &initial,
        vec![
            observation("strong-agreement", &[(Feature::Name, Comparison::Agree)]),
            observation(
                "weak-disagreement",
                &[(Feature::Name, Comparison::Disagree)],
            ),
        ],
        EmPolicy::new(1, 1e-12).unwrap(),
    )
    .unwrap();
    assert_eq!(fitted.status(), EmStatus::IterationLimit);
    // Fraction arithmetic in matching_reference.py gives a positive u' near
    // 11e-20/9. Subtracting rounded P from1 would instead force a false zero.
    close(
        fitted.model().parameters()[&Feature::Name].u().get(),
        11e-20 / 9.0,
        1e-33,
    );
    close(
        fitted.model().parameters()[&Feature::Name].m().get(),
        11.0 / 12.0,
        2e-15,
    );
}

#[test]
fn em_permutation_is_bit_identical_and_stopping_policy_is_bound() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let observations = forty_sixty();
    let mut reversed = observations.clone();
    reversed.reverse();
    let policy = EmPolicy::new(50, 1e-12).unwrap();
    let one = fit_em(&initial, observations.clone(), policy).unwrap();
    let two = fit_em(&initial, reversed, policy).unwrap();
    assert_eq!(one, two);
    let different_policy =
        fit_em(&initial, observations, EmPolicy::new(51, 1e-12).unwrap()).unwrap();
    assert_ne!(one.input_digest(), different_policy.input_digest());
    assert_ne!(one.digest(), different_policy.digest());
}

#[test]
fn em_refuses_degenerate_and_unidentified_features_without_probability_clamps() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let snapshot = initial.clone();
    let policy = EmPolicy::new(10, 1e-10).unwrap();
    assert_eq!(
        fit_em(
            &initial,
            vec![observation("missing", &[(Feature::Name, unavailable())])],
            policy
        ),
        Err(MatchError::UnidentifiedFeature(Feature::Name))
    );
    assert_eq!(
        fit_em(
            &initial,
            vec![observation(
                "only-agreement",
                &[(Feature::Name, Comparison::Agree)]
            )],
            policy
        ),
        Err(MatchError::DegenerateFeature(Feature::Name))
    );
    assert_eq!(initial, snapshot);
}

#[test]
fn em_cohort_and_policy_are_bounded_and_explicit() {
    let initial = model(0.5, vec![field(Feature::Name, 0.9, 0.1)]);
    let policy = EmPolicy::new(10, 1e-10).unwrap();
    assert_eq!(
        fit_em(&initial, vec![], policy),
        Err(MatchError::EmptyCohort)
    );
    let row = observation("duplicate", &[(Feature::Name, Comparison::Agree)]);
    assert_eq!(
        fit_em(&initial, vec![row.clone(), row.clone()], policy),
        Err(MatchError::DuplicateCandidate)
    );
    assert_eq!(
        fit_em(&initial, vec![row; MAX_EM_OBSERVATIONS + 1], policy),
        Err(MatchError::TooManyObservations)
    );
    let wrong = observation("wrong-feature", &[(Feature::Commodity, Comparison::Agree)]);
    assert_eq!(
        fit_em(&initial, vec![wrong], policy),
        Err(MatchError::FeatureRosterMismatch)
    );
    for iterations in [0, MAX_EM_ITERATIONS + 1] {
        assert_eq!(
            EmPolicy::new(iterations, 1e-10),
            Err(MatchError::InvalidFitPolicy)
        );
    }
    for tolerance in [0.0, -0.1, 1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            EmPolicy::new(10, tolerance),
            Err(MatchError::InvalidFitPolicy)
        );
    }
}
