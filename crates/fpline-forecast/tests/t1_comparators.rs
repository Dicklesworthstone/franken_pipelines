//! Independent synthetic BD-094 arithmetic and cutoff controls.
#![forbid(unsafe_code)]
use fpline_core::{CanonicalF64, Digest};
use fpline_forecast::{
    DiscreteDistribution, PositiveWeight, QuantitySpace, TargetValue,
    real_lane::{ArmOutcome, BaselineArmKind::*, CardKind, ComparatorRecipe, EstimandHorizon,
        HistoricalObservation, RealLaneQuestion, validate_and_freeze_card,
        comparators::{ComparatorError, Prepared, Prior, Snapshot, Support, prepare}},
};

fn d(n: u8) -> Digest { Digest::from_bytes([n; 32]) }
const CUT: i64 = 1_796_000_000;

fn fixture() -> (RealLaneQuestion, ComparatorRecipe, Snapshot) {
    let card = validate_and_freeze_card(RealLaneQuestion {
        card_id: String::new(), digest: d(0), card_key: "synthetic-fuel".into(),
        internal_cid: "C000001".into(), internal_respondent_name: "Synthetic Gas".into(),
        kind: CardKind::GasPage520Fuel, unit: "Dth".into(),
        horizon: EstimandHorizon::YtdConditioned { year: 2026, ytd_quarter: 3, ytd_value_minor: 900,
            ytd_fact_id: "ff_current".into(), ytd_digest: d(3) },
        ytd_vintage_present: true, is_t1_nowcast: true, is_annual_labelled: false,
        cutoff_unix_secs: CUT, anchor_id: "anc_0000000000000012".into(), resolution_policy: "first_published".into(),
    }).unwrap();
    let recipe = ComparatorRecipe {
        recipe_id: "conditioned".into(), persistence_rule: "q4".into(), index_ref: "fixture-index".into(),
        index_multiplier_millionths: Some(1_050_000), climatology_window_years: 5, min_clim_history_years: 3,
        anchor_id: card.anchor_id.clone(), cutoff_unix_secs: CUT,
    };
    (card, recipe, Snapshot { registry_epoch: 1, minor_scale: 1, manifest: d(1), series: d(2),
        series_available_at: CUT - 100, ytd_available_at: Some(CUT) })
}

fn observation(year: u16, support: Support, value: i128) -> Prior {
    Prior {
        fact: HistoricalObservation { year, value_minor: value, fact_id: format!("ff_{year}_{}", support.name()),
            fact_digest: d((year - 2000) as u8 + support as u8), published_at_unix_secs: CUT - 1 },
        respondent: "C000001".into(), kind: "gas.page520.fuel".into(), unit: "Dth".into(), support,
        vintage: "as_of_cutoff".into(),
    }
}

fn values(prepared: &Prepared, kind: fpline_forecast::real_lane::BaselineArmKind) -> &[i128] {
    let ArmOutcome::Forecast { empirical_values_minor, .. } = &prepared.bundle().arms[&kind] else { unreachable!() };
    empirical_values_minor
}

#[test]
fn q4_prior_year_conditioned_persistence_indexed_and_identity() {
    let (card, mut recipe, cut) = fixture();
    let facts = [observation(2025, Support::JanSep, 820), observation(2025, Support::Annual, 1100)];
    let prepared = prepare(&card, &recipe, cut, &facts).unwrap();
    assert_eq!(prepared.sources()[&2025], [facts[1].fact.clone(), facts[0].fact.clone()]);
    assert_eq!(values(&prepared, NPersist), [1180]);
    assert_eq!(values(&prepared, PersistenceTimesIndex), [1194]);
    recipe.index_ref = "identity:physical_quantity".into();
    recipe.index_multiplier_millionths = Some(1_000_000);
    let identity = prepare(&card, &recipe, cut, &facts).unwrap();
    assert_eq!(values(&identity, PersistenceTimesIndex), [1180]);
    assert_ne!(identity.digest(), prepared.digest());
    let mut fourth = card.clone();
    fourth.horizon = EstimandHorizon::Q4Exact { year: 2026, ytd_q3_fact_id: "ff_current".into(), ytd_q3_digest: d(3) };
    let fourth = validate_and_freeze_card(fourth).unwrap();
    let residual = prepare(&fourth, &recipe, cut, &facts).unwrap();
    assert_eq!(values(&residual, NPersist), [280]);
    assert_eq!(residual.target_start(), fpline_forecast::real_lane::comparators::Q4_START);
}

#[test]
fn revenue_times_multiplier_and_typed_missing_arms() {
    let (mut card, mut recipe, mut cut) = fixture();
    card.kind = CardKind::OilPage700Revenue;
    card.unit = "USD".into();
    card.horizon = EstimandHorizon::AnnualUnconditioned { year: 2026 };
    card.ytd_vintage_present = false;
    let card = validate_and_freeze_card(card).unwrap();
    cut.ytd_available_at = None;
    cut.minor_scale = 2;
    recipe.index_ref = "oil_index_multiplier".into();
    recipe.persistence_rule = "annual".into();
    recipe.index_multiplier_millionths = Some(1_014_290);
    let facts = [2024, 2025].map(|year| Prior { kind: card.kind.as_str().into(), unit: "USD".into(),
        ..observation(year, Support::Annual, 100_000_000) });
    let built = prepare(&card, &recipe, cut, &facts).unwrap();
    assert_eq!(values(&built, PersistenceTimesIndex), [101_429_000]);
    assert_eq!(built.bundle().arms[&NClim], ArmOutcome::InsufficientHistory { observed_periods: 2, required_periods: 3 });
    recipe.index_multiplier_millionths = None;
    let missing = prepare(&card, &recipe, cut, &facts).unwrap();
    assert_eq!(missing.bundle().arms[&PersistenceTimesIndex], ArmOutcome::MissingIndex { observed_periods: 2 });
    assert_eq!(values(&missing, NPersist), [100_000_000]);
    let empty = prepare(&card, &recipe, cut, &[]).unwrap();
    assert_eq!(empty.bundle().arms.len(), 3);
    for kind in [NPersist, PersistenceTimesIndex] {
        assert_eq!(empty.bundle().arms[&kind], ArmOutcome::InsufficientHistory { observed_periods: 0, required_periods: 1 });
    }
}

#[test]
fn frozen_cut_and_every_operand_are_bound_even_for_insufficient_history() {
    let (card, recipe, cut) = fixture();
    let mut rows = vec![observation(2025, Support::FourthQuarter, -50), observation(2024, Support::FourthQuarter, 7)];
    let original = prepare(&card, &recipe, cut, &rows).unwrap().digest();
    rows.reverse();
    assert_eq!(prepare(&card, &recipe, cut, &rows).unwrap().digest(), original);
    for changed in [Snapshot { manifest: d(9), ..cut }, Snapshot { series: d(9), ..cut },
        Snapshot { registry_epoch: 2, ..cut }, Snapshot { minor_scale: 2, ..cut },
        Snapshot { ytd_available_at: Some(CUT - 1), ..cut }, Snapshot { series_available_at: CUT, ..cut }] {
        assert_ne!(prepare(&card, &recipe, changed, &rows).unwrap().digest(), original);
    }
    let mut revised = rows.clone();
    revised[0].fact.value_minor += 1;
    assert_ne!(prepare(&card, &recipe, cut, &revised).unwrap().digest(), original);
    revised[0].fact.published_at_unix_secs = CUT + 1;
    assert_eq!(prepare(&card, &recipe, cut, &revised).unwrap_err(), ComparatorError::Lookahead);
    assert_eq!(prepare(&card, &recipe, cut, &rows).unwrap().digest(), original);
    for late in [Snapshot { ytd_available_at: Some(CUT + 1), ..cut }, Snapshot { series_available_at: CUT + 1, ..cut }] {
        assert_eq!(prepare(&card, &recipe, late, &rows).unwrap_err().refusal_code(), 208);
    }
    for mut wrong in [Prior { respondent: "other".into(), ..rows[0].clone() },
        Prior { unit: "USD".into(), ..rows[0].clone() }, Prior { support: Support::Annual, ..rows[0].clone() }] {
        assert_eq!(prepare(&card, &recipe, cut, &[wrong.clone()]).unwrap_err().refusal_code(), 103);
        wrong.vintage.clear();
        assert_eq!(prepare(&card, &recipe, cut, &[wrong]).unwrap_err().refusal_code(), 221);
    }
    let mut counted = card.clone();
    counted.is_t1_nowcast = false;
    assert_eq!(prepare(&counted, &recipe, cut, &rows).unwrap_err().refusal_code(), 608);
}

#[test]
fn n_clim_empirical_crps_permutation_translation_and_scale() {
    let (card, mut recipe, cut) = fixture();
    recipe.index_ref = "identity:physical_quantity".into();
    recipe.index_multiplier_millionths = Some(1_000_000);
    let facts = [observation(2023, Support::FourthQuarter, -899),
        observation(2024, Support::FourthQuarter, -898), observation(2025, Support::FourthQuarter, -897)];
    let original = prepare(&card, &recipe, cut, &facts).unwrap();
    assert_eq!(values(&original, NClim), [1, 2, 3]);
    for order in [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]] {
        let reordered = order.map(|i| facts[i].clone());
        assert_eq!(prepare(&card, &recipe, cut, &reordered).unwrap().digest(), original.digest());
    }
    for (shift, scale) in [(0, 1), (110, 1), (-8, 10)] {
        let mut shifted = card.clone();
        let EstimandHorizon::YtdConditioned { ytd_value_minor, .. } = &mut shifted.horizon else { unreachable!() };
        *ytd_value_minor = (*ytd_value_minor + shift) * scale;
        let shifted = validate_and_freeze_card(shifted).unwrap();
        let mut scaled = facts.clone();
        for prior in &mut scaled { prior.fact.value_minor *= scale; }
        let rebuilt = prepare(&shifted, &recipe, cut, &scaled).unwrap();
        for arm in [NPersist, PersistenceTimesIndex, NClim] {
            let expected: Vec<i128> = values(&original, arm).iter().map(|v| (v + shift) * scale).collect();
            assert_eq!(values(&rebuilt, arm), expected);
        }
        let draws = values(&rebuilt, NClim).to_vec();
        let y = (2 + shift) * scale;
        // n * sum |x-y| minus the unordered sum of pairwise distances, over n^2.
        let numerator: i128 = 3 * draws.iter().map(|v| (v - y).abs()).sum::<i128>()
            - draws.iter().enumerate().map(|(i, a)| draws.iter().take(i).map(|b| (a-b).abs()).sum::<i128>()).sum::<i128>();
        assert_eq!(numerator, 2 * scale);
        let space = QuantitySpace::new("page520_fuel", "Dth").unwrap();
        let value = |v: i128| TargetValue::new(space.clone(), CanonicalF64::new(v as f64).unwrap());
        let law = DiscreteDistribution::new(draws.into_iter().map(value).collect(),
            vec![PositiveWeight::new(CanonicalF64::new(1.0).unwrap()).unwrap(); 3]).unwrap();
        let score = law.crps(&value(y)).unwrap().loss().finite().unwrap().get();
        assert!((score - numerator as f64 / 9.0).abs() <= 1.0e-12);
    }
}

#[test]
fn common_cut_without_primary_and_common_source_void_never_promote() {
    use fpline_core::{WorldId, hash::hash};
    use fpline_forecast::{
        BlindedCommitment, BlindingNonce, DisclosureEvidence, ForecastEstimand, ForecastOutcome,
        ForecastRegistration, IndependentTimeReceipt, RegisteredLaw, ResolutionDisposition,
        TimeReceiptKind, resolve_forecast,
        real_lane::comparators::{FY_START, FY_END},
        receipt_verify::{ParsedMerkleProof, merkle_leaf_hash_blake3, try_encode_merkle_proof_frame},
        resolved_score::{ForecastResolutionRule, ResolutionTarget, ResolutionVintage},
    };
    let (card, recipe, cut) = fixture();
    let mut rows = [2023, 2024, 2025].map(|year| observation(year, Support::FourthQuarter, 280));
    // With no submission all three reference laws still exist at the original cut.
    let baseline = prepare(&card, &recipe, cut, &rows).unwrap();
    assert_eq!(baseline.bundle().cutoff_unix_secs, CUT);
    assert_eq!(values(&baseline, NClim), [1180; 3]);
    assert_eq!(values(&baseline, NPersist), [1180]);
    assert_eq!(values(&baseline, PersistenceTimesIndex), [1194]);
    let rule = ForecastResolutionRule {
        target: ResolutionTarget {
            world: WorldId::parse("shp.fixture").unwrap(), question: card.card_key.clone(),
            respondent: card.internal_cid.clone(), source_locator: "fixture:page520/fuel".into(),
            target_start: FY_START, target_end_exclusive: FY_END, vintage: ResolutionVintage::FirstPublished,
        },
        first_disclosure_search: "first published fuel observation".into(),
        information_cutoff_unix_secs: CUT, source_policy: d(4), time_policy: d(5),
    };
    assert!(ForecastResolutionRule::from_registration_binding(&rule.registration_binding()).is_err());
    let space = QuantitySpace::new("page520_fuel", "Dth").unwrap();
    let reg = ForecastRegistration::freeze(
        rule.target.world.clone(), &card.card_key, &card.internal_cid, &card.anchor_id, "analyst",
        ForecastEstimand::Observable, FY_START, rule.registration_binding(), RegisteredLaw::Gaussian {
            space: space.clone(), mean: CanonicalF64::new(120.0).unwrap(), std_dev: CanonicalF64::new(1.0).unwrap(),
        }, Vec::new(), true,
    ).unwrap();
    let mut wrong = reg.clone();
    if let RegisteredLaw::Gaussian { space, .. } = &mut wrong.law {
        *space = QuantitySpace::new("page520_filed_lauf", "Dth").unwrap();
    }
    assert!(wrong.with_t1_comparators(&baseline).is_err());
    let mut interval = reg.clone();
    interval.law = RegisteredLaw::CentralInterval {
        space: space.clone(), lower: CanonicalF64::new(105.0).unwrap(), upper: CanonicalF64::new(135.0).unwrap(),
        alpha: fpline_forecast::Probability::new(CanonicalF64::new(0.1).unwrap()).unwrap(),
    };
    assert_eq!(interval.with_t1_comparators(&baseline).unwrap_err().refusal_code(), 617);
    let bound = reg.clone().with_t1_comparators(&baseline).unwrap();
    assert_eq!(ForecastResolutionRule::for_registration(&bound).unwrap(), rule);
    let nonce = BlindingNonce::from_bytes(*hash(b"synthetic common cut nonce").as_bytes()).unwrap();
    let commit = BlindedCommitment::commit(&bound, nonce);
    assert!(commit.verify_reveal(&reg, nonce).is_err());
    rows[2].fact.value_minor += 1;
    let altered = reg.with_t1_comparators(&prepare(&card, &recipe, cut, &rows).unwrap()).unwrap();
    assert_ne!(commit.commitment_digest, BlindedCommitment::commit(&altered, nonce).commitment_digest);
    assert_eq!(commit.verify_reveal(&altered, nonce).unwrap_err().refusal_code(), 608);

    // A one-leaf synthetic inclusion proof exercises the ledger binding.
    // Independent signature verification is exercised by the service fixture.
    let mut leaf = commit.commitment_digest.as_bytes().to_vec();
    leaf.extend_from_slice(&(CUT + 1).to_le_bytes());
    let proof_bytes = try_encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0, tree_size: 1, expected_root: merkle_leaf_hash_blake3(&leaf),
        audit_path: Vec::new(), signature: Vec::new(),
    }).unwrap();
    let receipt = IndependentTimeReceipt {
        commitment_digest: commit.commitment_digest, receipt_unix_secs: CUT + 1,
        trust_anchor_digest: rule.time_policy, kind: TimeReceiptKind::TransparencyLog {
            log_id: "synthetic".into(), checkpoint_index: 0, inclusion_proof_digest: hash(&proof_bytes),
        }, proof_bytes,
    };
    let disclosure = DisclosureEvidence {
        question_id: card.card_key, respondent_id: card.internal_cid, earliest_public_disclosure_unix_secs: FY_END + 1,
        disclosure_locator: rule.target.source_locator, observation_source_digest: d(7),
    };
    let result = ForecastOutcome::Real { space, value: CanonicalF64::new(118.0).unwrap() };
    let normal = resolve_forecast(&bound, &commit, nonce, &receipt, &disclosure, Some(&result), None).unwrap();
    assert_eq!(normal.disposition, ResolutionDisposition::Nowcast);
    let void = resolve_forecast(&bound, &commit, nonce, &receipt, &disclosure, None, Some("common source void")).unwrap();
    assert_eq!(void.disposition, ResolutionDisposition::Void { reason: "common source void".into() });
    assert!(void.primary_score.is_none() && void.secondary_log_score.is_none());
    assert!(resolve_forecast(&bound, &commit, nonce, &receipt, &disclosure, Some(&result), Some("void")).is_err());
}
