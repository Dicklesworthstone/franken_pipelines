//! Synthetic expectations authored independently of candidate results. None of
//! these one/three-row fixtures represents either official RM26-6 workpaper.
use fpline_claim::{
    AbsoluteTolerance, FilingAdmission, Label, QueryCut, RightsManifest, ScopeId,
    SourceRestrictions, SourceRights, SourceSha256,
};
use fpline_core::{Digest, RuntimeId, WorldId, hash::hash};
use fpline_ratebase::{kahn::*, oracle::*, workpaper::WorkpaperIdentity};
use fpline_time::{AvailabilityTime, Instant};
use fpline_units::Rational;
use std::collections::BTreeSet;

fn q(n: i128, d: u128) -> Rational {
    Rational::new(n, d).unwrap()
}
fn id(text: &str) -> ScopeId {
    ScopeId::parse(text).unwrap()
}
fn identity() -> WorkpaperIdentity {
    WorkpaperIdentity {
        source_sha256: SourceSha256::parse_hex(&"12".repeat(32)).unwrap(),
        content_digest: hash(b"synthetic original cell mapping and raw tokens"),
    }
}
fn row(cid: &str, end: i128, volume: i128) -> KahnRow {
    KahnRow::new(cid, q(100, 1), q(end, 1), q(volume, 1), q(volume, 1)).unwrap()
}
fn input(rows: Vec<KahnRow>) -> KahnInput {
    KahnInput::new(
        rows,
        Rational::ONE,
        Rational::ONE,
        QuantileConvention::Type7,
    )
    .unwrap()
}
fn spec(expected: KahnInput, retained: &[&str], pp: Rational) -> KahnOracleSpec {
    let manifest_source = hash(b"independent synthetic oracle manifest");
    let registry = hash(b"synthetic registered comparison tolerance");
    KahnOracleSpec {
        id: id("synthetic-KA-RB-01"),
        manifest_source,
        workpaper: identity(),
        world: WorldId::parse("shp.kahn").unwrap(),
        cut: QueryCut::new(
            RuntimeId::parse("anc_kahn_oracle").unwrap(),
            10,
            Instant::from_unix_seconds(100),
        )
        .unwrap(),
        expected_input: expected,
        retained_cids: retained.iter().map(|cid| (*cid).to_owned()).collect(),
        expected_pp: pp,
        tolerance: AbsoluteTolerance::from_registry(id("TOL-KAHN-1E9"), MAX_ERROR_PP, registry)
            .unwrap(),
        answer_worksheet: "Synthetic Workpaper".into(),
        answer_cell: "C11".into(),
        admission: FilingAdmission {
            sequence: 1,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(Instant::from_unix_seconds(10)),
            witness: hash(b"synthetic oracle admission"),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights: RightsManifest::new(
                    [
                        manifest_source,
                        registry,
                        Digest::from_bytes(*identity().source_sha256.as_bytes()),
                    ]
                    .map(|source| SourceRights {
                        source,
                        terms: hash(b"synthetic oracle terms"),
                    }),
                )
                .unwrap(),
            },
        },
    }
}
fn pinned(spec: KahnOracleSpec) -> KahnOracle {
    // Tests pin a declared hand-authored expectation, never a result from compute_kahn.
    let pin = KahnOracle::content_digest(&spec).unwrap();
    KahnOracle::from_pinned(spec, pin).unwrap()
}
fn exact_case() -> (KahnInput, KahnOracle) {
    let input = input(vec![row("C000001", 3200, 1)]);
    // Cost factor 32: fifth root is exactly 2. PPI factor 1 gives exactly 100 pp.
    let oracle = pinned(spec(input.clone(), &["C000001"], q(100, 1)));
    (input, oracle)
}

#[test]
fn independent_exact_fixture_compares_unrounded_result() {
    let (input, oracle) = exact_case();
    let receipt = compute_kahn(&input).unwrap();
    let report = compare(&receipt, &identity(), &oracle).unwrap();
    assert_eq!(report.verdict(), ComparisonVerdict::WithinTolerance);
    assert!(report.structural_mismatches().is_empty());
    let numeric = report.numeric().unwrap();
    assert_eq!(numeric.observed_pp().get(), 100.0);
    assert_eq!(numeric.residual_pp(), Rational::ZERO);
    assert_eq!(numeric.observed_display().value, 10_000);
    assert_eq!(numeric.expected_display().value, 10_000);
    assert_eq!(report.oracle().pin(), oracle.pin());
    assert_eq!(report.receipt_digest(), receipt.digest());
    assert_eq!(report, compare(&receipt, &identity(), &oracle).unwrap());
}

#[test]
fn identical_counts_and_answer_do_not_hide_a_substituted_cid() {
    let (_, oracle) = exact_case();
    let changed = input(vec![row("C000002", 3200, 1)]);
    let receipt = compute_kahn(&changed).unwrap();
    assert_eq!(receipt.differential_pp().get(), 100.0);
    let report = compare(&receipt, &identity(), &oracle).unwrap();
    assert_eq!(report.verdict(), ComparisonVerdict::StructuralMismatch);
    assert!(report.numeric().is_none());
    assert!(
        report
            .structural_mismatches()
            .iter()
            .any(|mismatch| matches!(mismatch,
        StructuralMismatch::EligibleCids { missing, unexpected }
        if missing == &BTreeSet::from(["C000001".to_owned()])
            && unexpected == &BTreeSet::from(["C000002".to_owned()])))
    );
}

#[test]
fn changed_base_weight_fails_even_with_identical_growth_and_result() {
    let (_, oracle) = exact_case();
    let receipt = compute_kahn(&input(vec![row("C000001", 3200, 2)])).unwrap();
    assert_eq!(receipt.differential_pp().get(), 100.0);
    let report = compare(&receipt, &identity(), &oracle).unwrap();
    assert!(report.numeric().is_none());
    assert!(
        report
            .structural_mismatches()
            .contains(&StructuralMismatch::BaseWeights {
                cids: BTreeSet::from(["C000001".to_owned()]),
            })
    );
}

#[test]
fn wrong_retained_identity_fails_before_number_comparison() {
    let input = input(vec![
        row("C000001", 100, 1),
        row("C000002", 200, 1),
        row("C000003", 300, 1),
    ]);
    let receipt = compute_kahn(&input).unwrap();
    assert_eq!(receipt.retained_count(), 1);
    let oracle = pinned(spec(input, &["C000003"], q(0, 1)));
    let report = compare(&receipt, &identity(), &oracle).unwrap();
    assert!(report.numeric().is_none());
    assert!(
        report
            .structural_mismatches()
            .iter()
            .any(|mismatch| matches!(mismatch,
        StructuralMismatch::RetainedCids { missing, unexpected }
        if missing.contains("C000003") && unexpected.contains("C000002")))
    );
}

#[test]
fn matching_ppi_ratio_does_not_allow_replacing_workbook_endpoint_cells() {
    let (original, oracle) = exact_case();
    let changed = KahnInput::new(
        original.rows().to_vec(),
        q(2, 1),
        q(2, 1),
        QuantileConvention::Type7,
    )
    .unwrap();
    let receipt = compute_kahn(&changed).unwrap();
    assert_eq!(receipt.differential_pp().get(), 100.0);
    let report = compare(&receipt, &identity(), &oracle).unwrap();
    assert!(
        report
            .structural_mismatches()
            .contains(&StructuralMismatch::EndpointInputs)
    );
    assert!(report.numeric().is_none());
}

#[test]
fn replaced_workbook_or_changed_raw_mapping_never_reaches_numeric_acceptance() {
    let (input, oracle) = exact_case();
    let receipt = compute_kahn(&input).unwrap();
    let mut wrong_source = identity();
    wrong_source.source_sha256 = SourceSha256::parse_hex(&"34".repeat(32)).unwrap();
    let mut wrong_content = identity();
    wrong_content.content_digest = hash(b"same values from wrong source cells");
    for (identity, expected) in [
        (wrong_source, StructuralMismatch::WorkbookSource),
        (wrong_content, StructuralMismatch::WorkpaperContent),
    ] {
        let report = compare(&receipt, &identity, &oracle).unwrap();
        assert!(report.structural_mismatches().contains(&expected));
        assert!(report.numeric().is_none());
    }
}

#[test]
fn displayed_agreement_cannot_replace_the_registered_tolerance() {
    let (input, _) = exact_case();
    let oracle = pinned(spec(
        input.clone(),
        &["C000001"],
        q(50_000_000_001, 500_000_000),
    ));
    let report = compare(&compute_kahn(&input).unwrap(), &identity(), &oracle).unwrap();
    let numeric = report.numeric().unwrap();
    assert_eq!(numeric.absolute_error_pp(), q(1, 500_000_000));
    assert_eq!(
        numeric.observed_display().value,
        numeric.expected_display().value
    );
    assert_eq!(report.verdict(), ComparisonVerdict::OutsideTolerance);
}

#[test]
fn exact_tolerance_boundary_is_inclusive_without_binary64_threshold_rounding() {
    let input = input(vec![row("C000001", 100, 1)]); // exactly zero pp
    let receipt = compute_kahn(&input).unwrap();
    for (expected, verdict) in [
        (q(1, 1_000_000_000), ComparisonVerdict::WithinTolerance),
        (q(-1, 1_000_000_000), ComparisonVerdict::WithinTolerance),
        (
            q(1_000_000_001, 1_000_000_000_000_000_000),
            ComparisonVerdict::OutsideTolerance,
        ),
    ] {
        let oracle = pinned(spec(input.clone(), &["C000001"], expected));
        assert_eq!(
            compare(&receipt, &identity(), &oracle).unwrap().verdict(),
            verdict
        );
    }
}

#[test]
fn stale_oracle_pin_and_unregistered_or_weakened_tolerance_refuse() {
    let (input, oracle) = exact_case();
    let mut changed = oracle.spec().clone();
    changed.expected_pp = q(99, 1);
    assert_eq!(
        KahnOracle::from_pinned(changed, oracle.pin()),
        Err(OracleError::PinMismatch)
    );
    for tolerance in [q(1, 100_000_000), q(1, 1)] {
        let mut changed = spec(input.clone(), &["C000001"], q(100, 1));
        changed.tolerance = AbsoluteTolerance::from_registry(
            id("TOL-too-wide"),
            tolerance,
            changed.tolerance.registry_digest(),
        )
        .unwrap();
        assert!(matches!(
            KahnOracle::content_digest(&changed),
            Err(OracleError::Invalid(_))
        ));
    }
    let mut changed = oracle.spec().clone();
    changed.tolerance = AbsoluteTolerance::from_registry(
        id("TOL-zero-registry"),
        MAX_ERROR_PP,
        Digest::from_bytes([0; 32]),
    )
    .unwrap();
    assert!(matches!(
        KahnOracle::content_digest(&changed),
        Err(OracleError::Invalid(_))
    ));
}

#[test]
fn oracle_requires_exact_source_rights_and_valid_answer_coordinates() {
    let (_, oracle) = exact_case();
    let mut changed = oracle.spec().clone();
    changed.admission.restrictions.rights = RightsManifest::default();
    assert!(matches!(
        KahnOracle::content_digest(&changed),
        Err(OracleError::Invalid(_))
    ));
    for omitted in oracle.spec().admission.restrictions.rights.sources() {
        let mut changed = oracle.spec().clone();
        changed.admission.restrictions.rights = RightsManifest::new(
            oracle
                .spec()
                .admission
                .restrictions
                .rights
                .sources()
                .iter()
                .filter(|right| *right != omitted)
                .copied(),
        )
        .unwrap();
        assert!(matches!(
            KahnOracle::content_digest(&changed),
            Err(OracleError::Invalid(_))
        ));
    }
    for cell in ["", "c11", "A0", "A01", "A1048577", "XFE1", "A1:A2", "A1\n"] {
        let mut changed = oracle.spec().clone();
        changed.answer_cell = cell.into();
        assert!(
            matches!(
                KahnOracle::content_digest(&changed),
                Err(OracleError::Invalid(_))
            ),
            "{cell:?}"
        );
    }
    let mut changed = oracle.spec().clone();
    changed.retained_cids.insert("C999999".into());
    assert!(matches!(
        KahnOracle::content_digest(&changed),
        Err(OracleError::Invalid(_))
    ));
}
