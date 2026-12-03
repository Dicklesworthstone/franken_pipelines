//! Independent candidate-selection controls, not source/audit qualification.
use fpline_claim::ScopeId;
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_crosswalk::{
    candidates::*,
    matching::{self, Comparison, Feature, FeatureParameters, FsModel, ModelBinding},
    normalization::NamePolicy,
};
use fpline_time::{Instant, TimeInterval};
use fpline_units::Rational;
use std::collections::BTreeSet;

fn id(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn pin(value: &str) -> Digest {
    hash(value.as_bytes())
}
fn world() -> WorldId {
    WorldId::parse("shp.crosswalk").unwrap()
}
fn q(numerator: i128, denominator: u128) -> Rational {
    Rational::new(numerator, denominator).unwrap()
}
fn interval(start: i64, end: i64) -> TimeInterval {
    TimeInterval::new(
        Instant::from_unix_seconds(start),
        Instant::from_unix_seconds(end),
    )
    .unwrap()
}
fn set(scheme: &str, members: &[&str]) -> Availability<ComparableSet> {
    Availability::Available(
        ComparableSet::new(id(scheme), members.iter().map(|value| id(value))).unwrap(),
    )
}
fn missing<T>(reason: &str) -> Availability<T> {
    Availability::Unavailable(id(reason))
}
fn names() -> NamePolicy {
    NamePolicy::from_admitted(
        id("synthetic-company-name-policy"),
        pin("synthetic suffix policy"),
        ["LLC", "Company", "L.P.", "LP"].map(str::to_owned),
    )
    .unwrap()
}
fn policy() -> ComparisonPolicy {
    ComparisonPolicy::from_admitted(
        id("synthetic-comparison-policy"),
        pin("synthetic comparison source"),
        names(),
        q(2, 3),
        q(1, 2),
        id("WGS84-latitude-longitude"),
        AngularTolerance::new(1000, 1000).unwrap(),
    )
    .unwrap()
}
fn spec(identity: &str) -> ProfileSpec {
    ProfileSpec {
        id: id(identity),
        world: world(),
        valid: interval(0, 100),
        source: pin(&format!("synthetic source {identity}")),
        name: Availability::Available("Acme Pipeline LLC".into()),
        commodity: set("commodity-v1", &["gas"]),
        states: set("USPS-state-v1", &["ND", "MN", "IA"]),
        counties: set("FIPS-county-v1", &["38017", "27001"]),
        coordinates: Availability::Available(
            AngularCoordinates::new(id("WGS84-latitude-longitude"), 49_001_800, -97_057_100)
                .unwrap(),
        ),
    }
}
fn profile(identity: &str) -> CandidateProfile {
    CandidateProfile::new(spec(identity)).unwrap()
}
fn ids(receipt: &CandidateReceipt) -> Vec<&str> {
    receipt
        .pairs()
        .iter()
        .map(|pair| pair.candidate_id().as_str())
        .collect()
}

#[test]
fn source_bound_name_jaccard_and_coordinate_features_are_available_without_a_join_claim() {
    let query = profile("query-C000001");
    let mut target = spec("candidate-OPID1");
    target.name = Availability::Available("ACMÉ PIPELINE Company".into());
    target.states = set("USPS-state-v1", &["MN", "ND"]);
    target.counties = set("FIPS-county-v1", &["38017"]);
    let target = CandidateProfile::new(target).unwrap();
    let index = CandidateIndex::new(world(), vec![target.clone()]).unwrap();
    let receipt = index.generate(&query, &policy()).unwrap();
    assert_eq!(receipt.total_count(), 1);
    assert!(receipt.blocked().is_empty());
    let pair = &receipt.pairs()[0];
    assert_eq!(pair.comparisons().len(), 5);
    assert!(
        pair.comparisons()
            .values()
            .all(|value| value == &Comparison::Agree)
    );
    assert_eq!(pair.query_profile_digest(), query.digest());
    assert_eq!(pair.candidate_profile_digest(), target.digest());
    assert!(matches!(&pair.details()[&Feature::States],
        ComparisonDetail::SetOverlap { intersection: 2, union: 3, jaccard, .. }
        if *jaccard == q(2, 3)));
    assert!(matches!(&pair.details()[&Feature::Counties],
        ComparisonDetail::SetOverlap { intersection: 1, union: 2, jaccard, .. }
        if *jaccard == q(1, 2)));
    // Scoring this pure receipt is arithmetic only. History's identifier/entity/
    // evidence binding is a separate input identity and separate admission.
    let fields = [
        Feature::Name,
        Feature::Commodity,
        Feature::States,
        Feature::Counties,
        Feature::Coordinates,
    ]
    .into_iter()
    .map(|feature| FeatureParameters::new(feature, 0.8, 0.2).unwrap())
    .collect::<Vec<_>>();
    let binding = ModelBinding {
        source: pin("supplied synthetic model"),
        registry: pin("synthetic registry"),
        model: FsModel::parameter_digest(0.1, &fields).unwrap(),
    };
    let model = FsModel::new(0.1, fields, binding).unwrap();
    let score = matching::score(&model, pair.digest(), pair.comparisons().clone()).unwrap();
    assert!(score.posterior().get() > 0.98);
    assert_eq!(score.candidate_input_digest(), pair.digest());
}

#[test]
fn disjoint_comparable_commodity_or_states_block_and_all_causes_survive() {
    let mut wrong_commodity = spec("A-wrong-commodity");
    wrong_commodity.commodity = set("commodity-v1", &["oil"]);
    let mut wrong_states = spec("B-wrong-states");
    wrong_states.states = set("USPS-state-v1", &["TX"]);
    let mut both = spec("C-both");
    both.commodity = set("commodity-v1", &["oil"]);
    both.states = set("USPS-state-v1", &["TX"]);
    let index = CandidateIndex::new(
        world(),
        vec![
            CandidateProfile::new(both).unwrap(),
            profile("D-overlap"),
            CandidateProfile::new(wrong_states).unwrap(),
            CandidateProfile::new(wrong_commodity).unwrap(),
        ],
    )
    .unwrap();
    let receipt = index.generate(&profile("query"), &policy()).unwrap();
    assert_eq!(ids(&receipt), vec!["D-overlap"]);
    assert_eq!(
        receipt.total_count(),
        receipt.pairs().len() + receipt.blocked().len()
    );
    assert_eq!(receipt.blocked_for(BlockReason::CommodityDisjoint), 2);
    assert_eq!(receipt.blocked_for(BlockReason::StatesDisjoint), 2);
    assert_eq!(
        receipt.blocked()[2].causes(),
        &BTreeSet::from([BlockReason::CommodityDisjoint, BlockReason::StatesDisjoint,])
    );
}

#[test]
fn missing_block_fields_retain_the_pair_and_preserve_original_reasons() {
    let mut target = spec("candidate");
    target.commodity = missing("commodity-unreported");
    target.states = missing("page514-absent");
    target.counties = missing("county-not-comparable");
    target.coordinates = missing("coordinates-absent");
    let index = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()]).unwrap();
    let receipt = index.generate(&profile("query"), &policy()).unwrap();
    assert_eq!(ids(&receipt), vec!["candidate"]);
    assert!(receipt.blocked().is_empty());
    let pair = &receipt.pairs()[0];
    for feature in [
        Feature::Commodity,
        Feature::States,
        Feature::Counties,
        Feature::Coordinates,
    ] {
        assert!(matches!(
            &pair.comparisons()[&feature],
            Comparison::Unavailable(_)
        ));
    }
    assert!(
        matches!(&pair.details()[&Feature::States], ComparisonDetail::Unavailable {
        reason: UnavailableReason::CandidateMissing, query_reason: None, candidate_reason: Some(reason), ..
    } if reason.as_str() == "page514-absent")
    );
}

#[test]
fn unavailable_query_sets_do_not_become_negative_evidence() {
    let mut query = spec("query");
    query.commodity = missing("query-commodity-absent");
    query.states = missing("query-footprint-absent");
    query.name = missing("query-name-absent");
    let mut target = spec("candidate");
    target.commodity = set("commodity-v1", &["oil"]);
    target.states = set("USPS-state-v1", &["TX"]);
    target.name = missing("candidate-name-absent");
    let receipt = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()])
        .unwrap()
        .generate(&CandidateProfile::new(query).unwrap(), &policy())
        .unwrap();
    assert_eq!(receipt.pairs().len(), 1);
    assert!(
        matches!(&receipt.pairs()[0].details()[&Feature::Name], ComparisonDetail::Unavailable {
        reason: UnavailableReason::BothMissing, query_reason: Some(a), candidate_reason: Some(b), ..
    } if a.as_str() == "query-name-absent" && b.as_str() == "candidate-name-absent")
    );
}

#[test]
fn different_commodity_or_geographic_vocabularies_never_silently_block_or_agree() {
    let mut target = spec("candidate");
    target.commodity = set("different-commodity-revision", &["gas"]);
    target.states = set("FIPS-state-v1", &["38", "27"]);
    target.counties = set("county-names-v1", &["Cass", "Aitkin"]);
    let receipt = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()])
        .unwrap()
        .generate(&profile("query"), &policy())
        .unwrap();
    assert_eq!(receipt.pairs().len(), 1);
    for feature in [Feature::Commodity, Feature::States, Feature::Counties] {
        assert!(matches!(
            &receipt.pairs()[0].details()[&feature],
            ComparisonDetail::Unavailable {
                reason: UnavailableReason::IncomparableScheme,
                ..
            }
        ));
        assert!(matches!(
            &receipt.pairs()[0].comparisons()[&feature],
            Comparison::Unavailable(_)
        ));
    }
}

#[test]
fn empty_feature_set_requires_explicit_unavailability() {
    assert_eq!(
        ComparableSet::new(id("USPS-state-v1"), Vec::<ScopeId>::new()),
        Err(CandidateError::EmptySet)
    );
    let mut query = spec("query");
    let mut target = spec("candidate");
    query.states = missing("no-supported-state-set");
    target.states = missing("no-supported-state-set");
    let receipt = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()])
        .unwrap()
        .generate(&CandidateProfile::new(query).unwrap(), &policy())
        .unwrap();
    assert_eq!(receipt.pairs().len(), 1);
    assert!(receipt.blocked().is_empty());
    assert!(matches!(
        &receipt.pairs()[0].details()[&Feature::States],
        ComparisonDetail::Unavailable {
            reason: UnavailableReason::BothMissing,
            ..
        }
    ));
}

#[test]
fn jaccard_threshold_uses_the_full_exact_ratio_without_cross_product_overflow() {
    let query = profile("query");
    let mut target = spec("candidate");
    target.states = set("USPS-state-v1", &["ND", "MN"]); // exactly2/3
    let index = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()]).unwrap();
    let numerator = i128::MAX;
    let half = numerator as u128 / 2;
    assert!((numerator as u128).checked_mul(3).is_none());
    for (threshold, expected) in [
        (q(2, 3), Comparison::Agree),
        (q(numerator, half * 3), Comparison::Disagree),
        (q(numerator, (half + 1) * 3), Comparison::Agree),
    ] {
        let policy = ComparisonPolicy::from_admitted(
            id("exact-threshold-policy"),
            pin("threshold source"),
            names(),
            threshold,
            q(1, 2),
            id("WGS84-latitude-longitude"),
            AngularTolerance::new(1, 1).unwrap(),
        )
        .unwrap();
        let receipt = index.generate(&query, &policy).unwrap();
        assert_eq!(receipt.pairs()[0].comparisons()[&Feature::States], expected);
    }
}

#[test]
fn half_open_validity_must_overlap_and_blocked_rows_keep_their_identity() {
    let query = profile("query"); // [0,100)
    let mut past = spec("A-past");
    past.valid = interval(-50, 0);
    let mut future = spec("B-future");
    future.valid = interval(100, 200);
    let mut overlap = spec("C-overlap");
    overlap.valid = interval(99, 200);
    let receipt = CandidateIndex::new(
        world(),
        vec![past, future, overlap]
            .into_iter()
            .map(|spec| CandidateProfile::new(spec).unwrap())
            .collect(),
    )
    .unwrap()
    .generate(&query, &policy())
    .unwrap();
    assert_eq!(ids(&receipt), vec!["C-overlap"]);
    assert_eq!(receipt.blocked_for(BlockReason::ValidityDisjoint), 2);
    assert_eq!(
        receipt
            .blocked()
            .iter()
            .map(|row| row.id().as_str())
            .collect::<Vec<_>>(),
        vec!["A-past", "B-future"]
    );
}

#[test]
fn angular_comparison_wraps_longitude_and_keeps_inclusive_axis_tolerances() {
    let mut query = spec("query");
    query.coordinates = Availability::Available(
        AngularCoordinates::new(id("WGS84-latitude-longitude"), 45_000_000, 179_999_999).unwrap(),
    );
    let mut target = spec("candidate");
    target.coordinates = Availability::Available(
        AngularCoordinates::new(id("WGS84-latitude-longitude"), 45_000_000, -179_999_999).unwrap(),
    );
    let query = CandidateProfile::new(query).unwrap();
    let index = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()]).unwrap();
    for (longitude, expected) in [(2, Comparison::Agree), (1, Comparison::Disagree)] {
        let policy = ComparisonPolicy::from_admitted(
            id("angular-window-policy"),
            pin("explicit angular units"),
            names(),
            q(2, 3),
            q(1, 2),
            id("WGS84-latitude-longitude"),
            AngularTolerance::new(0, longitude).unwrap(),
        )
        .unwrap();
        let receipt = index.generate(&query, &policy).unwrap();
        assert_eq!(
            receipt.pairs()[0].comparisons()[&Feature::Coordinates],
            expected
        );
        assert!(matches!(
            &receipt.pairs()[0].details()[&Feature::Coordinates],
            ComparisonDetail::AngularCoordinates {
                latitude_delta_microdegrees: 0,
                longitude_delta_microdegrees: 2,
                ..
            }
        ));
    }
}

#[test]
fn incompatible_coordinate_frames_are_unavailable_and_not_transformed() {
    let mut target = spec("candidate");
    target.coordinates = Availability::Available(
        AngularCoordinates::new(id("NAD83-latitude-longitude"), 49_001_800, -97_057_100).unwrap(),
    );
    let receipt = CandidateIndex::new(world(), vec![CandidateProfile::new(target).unwrap()])
        .unwrap()
        .generate(&profile("query"), &policy())
        .unwrap();
    assert_eq!(receipt.pairs().len(), 1);
    assert!(
        matches!(&receipt.pairs()[0].details()[&Feature::Coordinates],
        ComparisonDetail::Unavailable { reason: UnavailableReason::IncomparableCoordinates,
            query_scheme: Some(a), candidate_scheme: Some(b), .. }
        if a.as_str() == "WGS84-latitude-longitude" && b.as_str() == "NAD83-latitude-longitude")
    );
}

#[test]
fn coordinate_and_policy_ranges_fail_before_any_candidate_is_claimed() {
    for (latitude, longitude) in [
        (90_000_001, 0),
        (-90_000_001, 0),
        (0, 180_000_001),
        (0, -180_000_001),
        (i32::MIN, i32::MAX),
    ] {
        assert_eq!(
            AngularCoordinates::new(id("geographic"), latitude, longitude),
            Err(CandidateError::InvalidCoordinate)
        );
    }
    assert!(AngularCoordinates::new(id("geographic"), 90_000_000, 180_000_000).is_ok());
    assert!(AngularCoordinates::new(id("geographic"), -90_000_000, -180_000_000).is_ok());
    assert_eq!(
        AngularTolerance::new(180_000_001, 0),
        Err(CandidateError::InvalidTolerance)
    );
    assert_eq!(
        AngularTolerance::new(0, 180_000_001),
        Err(CandidateError::InvalidTolerance)
    );
    for threshold in [q(-1, 10), q(11, 10)] {
        assert!(matches!(
            ComparisonPolicy::from_admitted(
                id("bad-threshold"),
                pin("declared source"),
                names(),
                threshold,
                q(1, 2),
                id("geographic"),
                AngularTolerance::new(1, 1).unwrap()
            ),
            Err(CandidateError::InvalidThreshold)
        ));
    }
}

#[test]
fn foreign_world_duplicate_profile_and_rebound_identity_refuse() {
    let mut foreign = spec("foreign");
    foreign.world = WorldId::parse("shp.other").unwrap();
    let foreign = CandidateProfile::new(foreign).unwrap();
    assert!(matches!(
        CandidateIndex::new(world(), vec![foreign.clone()]),
        Err(CandidateError::WorldMismatch)
    ));
    let candidate = profile("candidate");
    assert!(matches!(
        CandidateIndex::new(world(), vec![candidate.clone(), candidate.clone()]),
        Err(CandidateError::DuplicateProfile)
    ));
    let index = CandidateIndex::new(world(), vec![candidate.clone()]).unwrap();
    assert!(matches!(
        index.generate(&foreign, &policy()),
        Err(CandidateError::WorldMismatch)
    ));
    let receipt = index.generate(&candidate, &policy()).unwrap();
    assert!(receipt.pairs().is_empty());
    assert_eq!(receipt.blocked_for(BlockReason::SameProfile), 1);
    let mut rebound = spec("candidate");
    rebound.source = pin("different source for same profile id");
    assert!(matches!(
        index.generate(&CandidateProfile::new(rebound).unwrap(), &policy()),
        Err(CandidateError::ProfileIdentityConflict)
    ));
}

#[test]
fn candidate_and_set_permutations_are_identical_but_universe_changes_are_bound() {
    let mut first = spec("A");
    first.states = set("USPS-state-v1", &["MN", "ND", "IA", "ND"]);
    let second = spec("B");
    let a = CandidateProfile::new(first.clone()).unwrap();
    first.states = set("USPS-state-v1", &["IA", "MN", "ND"]);
    let a_reordered = CandidateProfile::new(first).unwrap();
    assert_eq!(a.digest(), a_reordered.digest());
    let b = CandidateProfile::new(second).unwrap();
    let index = CandidateIndex::new(world(), vec![b.clone(), a.clone()]).unwrap();
    let reversed = CandidateIndex::new(world(), vec![a_reordered, b]).unwrap();
    let query = profile("query");
    let original = index.generate(&query, &policy()).unwrap();
    assert_eq!(original, reversed.generate(&query, &policy()).unwrap());
    assert_eq!(ids(&original), vec!["A", "B"]);
    let mut later = spec("C-later-alias");
    later.valid = interval(100, 200);
    let enlarged = CandidateIndex::new(
        world(),
        vec![a, profile("B"), CandidateProfile::new(later).unwrap()],
    )
    .unwrap()
    .generate(&query, &policy())
    .unwrap();
    assert_eq!(ids(&original), ids(&enlarged));
    assert_ne!(original.universe_digest(), enlarged.universe_digest());
    assert_ne!(original.pairs()[0].digest(), enlarged.pairs()[0].digest());
    assert_ne!(original.digest(), enlarged.digest());
    assert_eq!(
        original,
        index.generate(&query, &policy()).unwrap(),
        "an older pinned index is unchanged"
    );
}

#[test]
fn source_normalization_and_comparison_policy_pins_remain_material() {
    let query = profile("query");
    let original = CandidateIndex::new(world(), vec![profile("candidate")])
        .unwrap()
        .generate(&query, &policy())
        .unwrap();
    let mut changed = spec("candidate");
    changed.source = pin("another raw source");
    let changed_source =
        CandidateIndex::new(world(), vec![CandidateProfile::new(changed).unwrap()])
            .unwrap()
            .generate(&query, &policy())
            .unwrap();
    assert_eq!(
        original.pairs()[0].comparisons(),
        changed_source.pairs()[0].comparisons()
    );
    assert_ne!(original.digest(), changed_source.digest());
    let new_names = NamePolicy::from_admitted(
        id("synthetic-company-name-policy"),
        pin("new admitted suffix source"),
        ["LLC", "Company", "L.P.", "LP"].map(str::to_owned),
    )
    .unwrap();
    let changed_policy = ComparisonPolicy::from_admitted(
        id("synthetic-comparison-policy"),
        pin("synthetic comparison source"),
        new_names,
        q(2, 3),
        q(1, 2),
        id("WGS84-latitude-longitude"),
        AngularTolerance::new(1000, 1000).unwrap(),
    )
    .unwrap();
    let changed_policy = CandidateIndex::new(world(), vec![profile("candidate")])
        .unwrap()
        .generate(&query, &changed_policy)
        .unwrap();
    assert_eq!(
        original.pairs()[0].comparisons(),
        changed_policy.pairs()[0].comparisons()
    );
    assert_ne!(original.policy_digest(), changed_policy.policy_digest());
    assert_ne!(original.digest(), changed_policy.digest());
}

#[test]
fn explicit_bounds_and_missing_source_pins_refuse_without_partial_results() {
    let mut missing_source = spec("candidate");
    missing_source.source = Digest::from_bytes([0; 32]);
    assert_eq!(
        CandidateProfile::new(missing_source),
        Err(CandidateError::MissingEvidence)
    );
    let mut empty_name = spec("candidate");
    empty_name.name = Availability::Available(String::new());
    assert_eq!(
        CandidateProfile::new(empty_name),
        Err(CandidateError::InvalidName)
    );
    assert!(matches!(
        CandidateIndex::new(world(), vec![profile("too-many"); MAX_PROFILES + 1]),
        Err(CandidateError::TooManyProfiles)
    ));
    assert_eq!(
        ComparableSet::new(
            id("large-set"),
            (0..=MAX_SET_MEMBERS).map(|i| id(&format!("member-{i}")))
        ),
        Err(CandidateError::TooManyMembers)
    );
    let empty = CandidateIndex::new(world(), Vec::new())
        .unwrap()
        .generate(&profile("query"), &policy())
        .unwrap();
    assert_eq!(empty.total_count(), 0);
    assert!(empty.pairs().is_empty() && empty.blocked().is_empty());
    assert_ne!(empty.query_digest(), Digest::from_bytes([0; 32]));
}

#[test]
fn a_large_mixed_universe_has_a_complete_canonical_partition() {
    let mut expected = Vec::new();
    let mut values = Vec::new();
    for index in 0..800 {
        let identity = format!("profile-{index:04}");
        let mut row = spec(&identity);
        if index % 4 == 0 {
            row.commodity = set("commodity-v1", &["oil"]);
        } else if index % 4 == 1 {
            row.states = set("USPS-state-v1", &["TX"]);
        } else {
            if index % 4 == 2 {
                row.states = missing("missing-page514");
            }
            expected.push(identity);
        }
        values.push(CandidateProfile::new(row).unwrap());
    }
    values.reverse();
    let receipt = CandidateIndex::new(world(), values)
        .unwrap()
        .generate(&profile("query"), &policy())
        .unwrap();
    assert_eq!(
        ids(&receipt),
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_eq!(receipt.total_count(), 800);
    assert_eq!(receipt.pairs().len(), 400);
    assert_eq!(receipt.blocked().len(), 400);
    assert_eq!(receipt.blocked_for(BlockReason::CommodityDisjoint), 200);
    assert_eq!(receipt.blocked_for(BlockReason::StatesDisjoint), 200);
}
