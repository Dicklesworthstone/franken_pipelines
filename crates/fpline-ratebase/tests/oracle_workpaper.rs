//! Synthetic integration fixtures for the complete workbook/oracle disclosure
//! boundary. The independent answer is 100 pp: 3200 / 100 = 32, whose fifth
//! root is 2, while the PPI factor is 1. These are not official FERC fixtures.
use fpline_claim::*;
use fpline_core::{BasisId, Digest, RuntimeId, hash::hash};
use fpline_money::Ccy;
use fpline_ratebase::{
    kahn::{KahnError, KahnInput, KahnRow, QuantileConvention},
    oracle::{
        ComparisonVerdict, KahnOracle, KahnOracleSpec, MAX_ERROR_PP, OracleError,
        StructuralMismatch, compare_workpaper,
    },
    workpaper::*,
};
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Rational, Source, Unit, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn digest(value: &str) -> Digest {
    hash(value.as_bytes())
}
fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn time(value: i64) -> Instant {
    Instant::from_unix_seconds(value)
}
fn interval(start: i64, end: i64) -> TimeInterval {
    TimeInterval::new(time(start), time(end)).unwrap()
}
fn text(sheet: &str, a1: &str, raw: &str) -> WorkbookText {
    WorkbookText::new(WorkbookCell::new(sheet, a1).unwrap(), raw).unwrap()
}
fn decimal(sheet: &str, a1: &str, raw: &str) -> WorkbookDecimal {
    WorkbookDecimal::new(WorkbookCell::new(sheet, a1).unwrap(), raw).unwrap()
}
fn admission(source: Digest, name: &str, sequence: u64) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(20)),
        witness: digest(&format!("synthetic admission {name}")),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([SourceRights {
                source,
                terms: digest("synthetic workbook terms"),
            }])
            .unwrap(),
        },
    }
}
fn source_admission(
    source: WorkpaperSourceId,
    name: &str,
    sequence: u64,
) -> (WorkpaperSourceId, FilingAdmission) {
    let admitted = admission(source.rights_source(), name, sequence);
    (source, admitted)
}
fn exclusion() -> WorkpaperSourceId {
    WorkpaperSourceId::Exclusion(digest("synthetic exclusion evidence"))
}
fn spec() -> WorkpaperSpec {
    let basis = BasisRow::new(
        BasisId::parse("BASE-WORKBOOK-BM").unwrap(),
        Unit::BarrelMile,
        BasisDefinition::VolumeDistance(LiqBasis::Gsv60F),
        Source::new("synthetic barrel-mile basis", digest("synthetic BM basis")).unwrap(),
    )
    .unwrap();
    let source_sha256 = SourceSha256::parse_hex(&"11".repeat(32)).unwrap();
    let mapping_digest = digest("synthetic input-cell mapping");
    WorkpaperSpec {
        schema_version: WORKPAPER_SCHEMA,
        world: WorldId::parse("shp.workpaper").unwrap(),
        cut: QueryCut::new(RuntimeId::parse("anc_workpaper").unwrap(), 10, time(100)).unwrap(),
        source_sha256,
        accession: "20000101-0001".into(),
        vintage: "synthetic workbook v1".into(),
        publication_time: AvailabilityTime::at(time(10)),
        admission: admission(digest("synthetic extraction"), "extraction", 5),
        mapping_digest,
        base_year: 2019,
        end_year: 2024,
        declared_cids: BTreeSet::from(["C000001".into(), "C000002".into()]),
        rows: vec![
            WorkpaperRow {
                cid: text("Inputs", "A2", "C000001"),
                disposition: WorkpaperDisposition::Eligible {
                    base: WorkpaperEndpoint {
                        year: 2019,
                        cost: decimal("Inputs", "B2", "100"),
                        currency: Ccy::Usd,
                        barrel_miles: decimal("Inputs", "D2", "100"),
                        barrel_mile_basis: basis.clone(),
                    },
                    end: WorkpaperEndpoint {
                        year: 2024,
                        cost: decimal("Inputs", "C2", "3200"),
                        currency: Ccy::Usd,
                        barrel_miles: decimal("Inputs", "E2", "100"),
                        barrel_mile_basis: basis.clone(),
                    },
                },
            },
            WorkpaperRow {
                cid: text("Inputs", "A3", "C000002"),
                disposition: WorkpaperDisposition::Excluded {
                    reason: text("Inputs", "G3", "source-owner exclusion: missing endpoint"),
                    evidence: BTreeSet::from([exclusion()]),
                },
            },
        ],
        ppi: WorkpaperPpi {
            series: text("Index", "A2", "synthetic-PPI-series"),
            base_year: 2019,
            end_year: 2024,
            base: decimal("Index", "B2", "100.00"),
            end: decimal("Index", "C2", "100"),
        },
        quantiles: WorkpaperQuantiles {
            convention: QuantileConvention::Type7,
            lower_formula: text("Summary", "B10", "=PERCENTILE.INC(Inputs!F2:F2,0.1)"),
            upper_formula: text("Summary", "B11", "=PERCENTILE.INC(Inputs!F2:F2,0.9)"),
        },
        sources: BTreeMap::from([
            source_admission(WorkpaperSourceId::Workbook(source_sha256), "workbook", 1),
            source_admission(WorkpaperSourceId::Mapping(mapping_digest), "mapping", 2),
            source_admission(
                WorkpaperSourceId::Basis(basis.source().digest()),
                "basis",
                3,
            ),
            source_admission(exclusion(), "exclusion", 4),
        ]),
    }
}
fn oracle_spec(spec: &WorkpaperSpec) -> KahnOracleSpec {
    let manifest_source = digest("independent synthetic oracle manifest");
    let registry = digest("synthetic oracle tolerance registry");
    let mut admitted = admission(manifest_source, "oracle", 6);
    admitted.restrictions.rights = RightsManifest::new(
        [
            manifest_source,
            registry,
            WorkpaperSourceId::Workbook(spec.source_sha256).rights_source(),
        ]
        .map(|source| SourceRights {
            source,
            // Distinct terms ensure an actual-workbook grant cannot silently
            // substitute for the oracle's expected-workbook grant.
            terms: digest("synthetic oracle terms"),
        }),
    )
    .unwrap();
    KahnOracleSpec {
        id: scope("synthetic-workpaper-oracle"),
        world: spec.world.clone(),
        cut: spec.cut.clone(),
        manifest_source,
        // Only the source-only identity is obtained from the declared fixture.
        // All expected operands, sets, weights and answer below are independent
        // constants; no candidate calculation is consulted to build the oracle.
        workpaper: Workpaper::from_admitted(spec.clone())
            .unwrap()
            .identity()
            .clone(),
        expected_input: KahnInput::new(
            vec![
                KahnRow::new(
                    "C000001",
                    Rational::from_integer(100),
                    Rational::from_integer(3200),
                    Rational::from_integer(100),
                    Rational::from_integer(100),
                )
                .unwrap(),
            ],
            Rational::from_integer(100),
            Rational::from_integer(100),
            QuantileConvention::Type7,
        )
        .unwrap(),
        retained_cids: BTreeSet::from(["C000001".into()]),
        expected_pp: Rational::from_integer(100),
        tolerance: AbsoluteTolerance::from_registry(scope("TOL-KAHN-1E9"), MAX_ERROR_PP, registry)
            .unwrap(),
        answer_worksheet: "Synthetic Answer".into(),
        answer_cell: "C11".into(),
        admission: admitted,
    }
}
fn pinned(spec: KahnOracleSpec) -> KahnOracle {
    let pin = KahnOracle::content_digest(&spec).unwrap();
    KahnOracle::from_pinned(spec, pin).unwrap()
}
fn internal() -> Label {
    Label::new([Restriction::Internal]).unwrap()
}
fn confidential() -> Label {
    Label::new([Restriction::ShipperConfidential(scope("shipper-a"))]).unwrap()
}
struct Reader {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}
impl Reader {
    fn context(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}
fn reader_with(
    spec: &WorkpaperSpec,
    oracle: &KahnOracle,
    omitted: Option<SourceRights>,
    compartments: Label,
    form: DisclosureForm,
) -> Reader {
    let viewer = ViewerContext::from_resolved(
        spec.world.clone(),
        Recipient::Principal(scope("reviewer")),
        scope("workpaper-review"),
        time(1000),
    );
    let venue = DisclosureVenue::Internal(scope("private-review"));
    let sources: BTreeSet<_> = std::iter::once(&spec.admission)
        .chain(spec.sources.values())
        .chain(std::iter::once(&oracle.spec().admission))
        .flat_map(|admission| admission.restrictions.rights.sources().iter().copied())
        .collect();
    let grants = sources
        .iter()
        .filter(|source| Some(**source) != omitted)
        .enumerate()
        .map(|(index, source)| RightsGrant {
            id: scope(&format!("grant-{index}")),
            source: *source,
            world: spec.world.clone(),
            recipients: BTreeSet::from([viewer.recipient().clone()]),
            purposes: BTreeSet::from([viewer.purpose().clone()]),
            venues: BTreeSet::from([venue.clone()]),
            forms: BTreeSet::from([form]),
            fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: interval(0, 2000),
        })
        .collect();
    let entitlement = EntitlementGrant {
        id: scope("internal-review"),
        principal: scope("reviewer"),
        world: spec.world.clone(),
        compartments,
        purposes: BTreeSet::from([viewer.purpose().clone()]),
        access: EntitlementAccess::Content,
        validity: interval(0, 2000),
    };
    Reader {
        viewer,
        policy: DisclosurePolicy::new(
            1,
            vec![(spec.world.clone(), Label::public())],
            vec![entitlement],
            grants,
        )
        .unwrap(),
        usage: DisclosureUse {
            venue,
            form,
            sources: sources
                .into_iter()
                .map(|source| (source, SourceUse::default()))
                .collect(),
        },
    }
}
fn reader(spec: &WorkpaperSpec, oracle: &KahnOracle) -> Reader {
    reader_with(spec, oracle, None, internal(), DisclosureForm::TypedValue)
}
fn visible<T>(result: Result<Projected<Result<T, OracleError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected authorized workpaper conformance"),
    }
}
fn domain_error<T>(result: Result<Projected<Result<T, OracleError>>, ClaimError>) -> OracleError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        _ => panic!("expected an authorized domain refusal"),
    }
}
fn rights_refusal<T>(result: Result<Projected<Result<T, OracleError>>, ClaimError>) {
    assert!(matches!(
        result,
        Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded,
            ..
        }))
    ));
}

#[test]
fn complete_guarded_path_reproduces_independent_answer_and_preserves_cache_identity() {
    let spec = spec();
    let oracle = pinned(oracle_spec(&spec));
    let allowed = reader(&spec, &oracle);
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    let view = visible(cached.project(&allowed.context()));
    assert_eq!(view.report().verdict(), ComparisonVerdict::WithinTolerance);
    assert!(view.report().structural_mismatches().is_empty());
    assert_eq!(view.report().numeric().unwrap().observed_pp().get(), 100.0);
    assert_eq!(
        view.report().numeric().unwrap().residual_pp(),
        Rational::ZERO
    );
    assert_eq!(view.workpaper().receipt().eligible_count(), 1);
    assert_eq!(view.workpaper().receipt().retained_count(), 1);
    assert_eq!(view.workpaper().spec().rows.len(), 2);
    assert_eq!(view.workpaper().identity(), workpaper.identity());
    assert_eq!(view.report().oracle().pin(), oracle.pin());
    assert_eq!(
        view.fingerprint(),
        visible(cached.project(&allowed.context())).fingerprint()
    );
    assert_ne!(view.fingerprint(), view.workpaper().fingerprint());
    for debug in [format!("{cached:?}"), format!("{view:?}")] {
        assert!(!debug.contains("C000001"));
        assert!(!debug.contains("3200"));
        assert!(!debug.contains("Synthetic Answer"));
    }
}

#[test]
fn every_oracle_right_is_required_again_for_cached_comparisons() {
    let spec = spec();
    let oracle = pinned(oracle_spec(&spec));
    let allowed = reader(&spec, &oracle);
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    assert_eq!(
        oracle.spec().admission.restrictions.rights.sources().len(),
        3
    );
    for source in oracle.spec().admission.restrictions.rights.sources() {
        let revoked = reader_with(
            &spec,
            &oracle,
            Some(*source),
            internal(),
            DisclosureForm::TypedValue,
        );
        rights_refusal(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &revoked.context(),
        ));
        rights_refusal(cached.project(&revoked.context()));
    }
}

#[test]
fn actual_workbook_mapping_basis_and_exclusion_rights_cannot_be_dropped_from_comparison() {
    let spec = spec();
    let oracle = pinned(oracle_spec(&spec));
    let allowed = reader(&spec, &oracle);
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    for source in std::iter::once(&spec.admission)
        .chain(spec.sources.values())
        .flat_map(|admission| admission.restrictions.rights.sources())
    {
        let revoked = reader_with(
            &spec,
            &oracle,
            Some(*source),
            internal(),
            DisclosureForm::TypedValue,
        );
        rights_refusal(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &revoked.context(),
        ));
        rights_refusal(cached.project(&revoked.context()));
    }
}

#[test]
fn hidden_oracle_suppresses_public_workpaper_numeric_and_clock_diagnostics() {
    for unknown_clock in [false, true] {
        let mut spec = spec();
        if unknown_clock {
            spec.publication_time = AvailabilityTime::Unknown;
        } else {
            spec.quantiles.convention = QuantileConvention::Type6;
            spec.quantiles.lower_formula =
                text("Summary", "B10", "=PERCENTILE.EXC(Inputs!F2:F2,0.1)");
            spec.quantiles.upper_formula =
                text("Summary", "B11", "=PERCENTILE.EXC(Inputs!F2:F2,0.9)");
        }
        let mut oracle = oracle_spec(&spec);
        oracle.admission.restrictions.label = confidential();
        let oracle = pinned(oracle);
        let hidden = reader(&spec, &oracle);
        let allowed = reader_with(
            &spec,
            &oracle,
            None,
            internal().join(&confidential()).unwrap(),
            DisclosureForm::TypedValue,
        );
        let workpaper = Workpaper::from_admitted(spec).unwrap();
        assert!(matches!(
            compare_workpaper(&workpaper, &oracle, &Label::public(), &hidden.context()).unwrap(),
            Projected::NotFound
        ));
        let error = domain_error(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &allowed.context(),
        ));
        if unknown_clock {
            assert_eq!(
                error,
                OracleError::Workpaper(WorkpaperError::VintageUnspecified)
            );
            assert_eq!(error.refusal_code(), Some(221));
        } else {
            assert_eq!(
                error,
                OracleError::Workpaper(WorkpaperError::Kahn(KahnError::UnsupportedQuantile))
            );
        }
    }
}

#[test]
fn hidden_exclusion_evidence_suppresses_oracle_diagnostics_before_any_calculation() {
    let mut spec = spec();
    spec.sources
        .get_mut(&exclusion())
        .unwrap()
        .restrictions
        .label = confidential();
    let mut oracle = oracle_spec(&spec);
    oracle.admission.available_to_decider = AvailabilityTime::Unknown;
    let oracle = pinned(oracle);
    let hidden = reader(&spec, &oracle);
    let allowed = reader_with(
        &spec,
        &oracle,
        None,
        internal().join(&confidential()).unwrap(),
        DisclosureForm::TypedValue,
    );
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    assert!(matches!(
        compare_workpaper(&workpaper, &oracle, &Label::public(), &hidden.context()).unwrap(),
        Projected::NotFound
    ));
    assert_eq!(
        domain_error(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &allowed.context()
        )),
        OracleError::VintageUnspecified
    );
}

#[test]
fn oracle_unknown_future_uncertain_and_postcut_admissions_refuse_after_authorization() {
    let spec = spec();
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    for (availability, sequence, expected) in [
        (
            AvailabilityTime::Unknown,
            6,
            OracleError::VintageUnspecified,
        ),
        (
            AvailabilityTime::at(time(101)),
            6,
            OracleError::AvailabilityLookahead,
        ),
        (
            AvailabilityTime::Supported(SupportedTime::new(time(99), time(101)).unwrap()),
            6,
            OracleError::AvailabilityLookahead,
        ),
        (
            AvailabilityTime::at(time(20)),
            11,
            OracleError::AvailabilityLookahead,
        ),
    ] {
        let mut oracle = oracle_spec(&spec);
        oracle.admission.available_to_decider = availability;
        oracle.admission.sequence = sequence;
        let oracle = pinned(oracle);
        let allowed = reader(&spec, &oracle);
        let error = domain_error(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &allowed.context(),
        ));
        assert_eq!(error, expected);
        assert_eq!(
            error.refusal_code(),
            Some(if expected == OracleError::VintageUnspecified {
                221
            } else {
                208
            })
        );
    }
}

#[test]
fn actual_source_availability_remains_binding_inside_oracle_comparison() {
    for (availability, expected) in [
        (
            AvailabilityTime::Unknown,
            WorkpaperError::VintageUnspecified,
        ),
        (
            AvailabilityTime::at(time(101)),
            WorkpaperError::AvailabilityLookahead,
        ),
    ] {
        let mut spec = spec();
        spec.sources
            .get_mut(&exclusion())
            .unwrap()
            .available_to_decider = availability;
        let oracle = pinned(oracle_spec(&spec));
        let allowed = reader(&spec, &oracle);
        let workpaper = Workpaper::from_admitted(spec).unwrap();
        let error = domain_error(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &allowed.context(),
        ));
        assert_eq!(error.refusal_code(), expected.refusal_code());
        assert_eq!(error, OracleError::Workpaper(expected));
    }
}

#[test]
fn cut_anchor_sequence_and_time_must_match_after_the_aggregate_guard() {
    let spec = spec();
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    for cut in [
        QueryCut::new(RuntimeId::parse("anc_different").unwrap(), 10, time(100)).unwrap(),
        QueryCut::new(RuntimeId::parse("anc_workpaper").unwrap(), 11, time(100)).unwrap(),
        QueryCut::new(RuntimeId::parse("anc_workpaper").unwrap(), 10, time(101)).unwrap(),
    ] {
        let mut oracle = oracle_spec(&spec);
        oracle.cut = cut;
        oracle.admission.restrictions.label = confidential();
        let oracle = pinned(oracle);
        let hidden = reader(&spec, &oracle);
        let allowed = reader_with(
            &spec,
            &oracle,
            None,
            internal().join(&confidential()).unwrap(),
            DisclosureForm::TypedValue,
        );
        assert!(matches!(
            compare_workpaper(&workpaper, &oracle, &Label::public(), &hidden.context()).unwrap(),
            Projected::NotFound
        ));
        assert_eq!(
            domain_error(compare_workpaper(
                &workpaper,
                &oracle,
                &Label::public(),
                &allowed.context()
            )),
            OracleError::CutMismatch
        );
    }
}

#[test]
fn mismatched_oracle_or_viewer_world_never_discloses_conformance() {
    let spec = spec();
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    let mut foreign = oracle_spec(&spec);
    foreign.world = WorldId::parse("shp.other").unwrap();
    foreign.admission.available_to_decider = AvailabilityTime::Unknown;
    let foreign = pinned(foreign);
    let allowed = reader(&spec, &foreign);
    assert!(matches!(
        compare_workpaper(&workpaper, &foreign, &Label::public(), &allowed.context()).unwrap(),
        Projected::NotFound
    ));
    let oracle = pinned(oracle_spec(&spec));
    let allowed = reader(&spec, &oracle);
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    let mut other = reader(&spec, &oracle);
    other.viewer = ViewerContext::from_resolved(
        WorldId::parse("shp.other").unwrap(),
        other.viewer.recipient().clone(),
        other.viewer.purpose().clone(),
        other.viewer.at(),
    );
    assert!(matches!(
        compare_workpaper(&workpaper, &oracle, &Label::public(), &other.context()).unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        cached.project(&other.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn identifier_only_grants_cannot_read_typed_oracle_or_cached_workpaper_payloads() {
    let spec = spec();
    let oracle = pinned(oracle_spec(&spec));
    let allowed = reader(&spec, &oracle);
    let narrow = reader_with(&spec, &oracle, None, internal(), DisclosureForm::Identifier);
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    for error in [
        domain_error(compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &narrow.context(),
        )),
        domain_error(cached.project(&narrow.context())),
    ] {
        assert!(matches!(error, OracleError::Record(_)));
        assert_eq!(error.refusal_code(), Some(344));
    }
}

#[test]
fn cached_conformance_retains_sender_taint_and_internal_audience() {
    let spec = spec();
    let oracle = pinned(oracle_spec(&spec));
    let ordinary = reader(&spec, &oracle);
    let allowed = reader_with(
        &spec,
        &oracle,
        None,
        internal().join(&confidential()).unwrap(),
        DisclosureForm::TypedValue,
    );
    let public_only = reader_with(
        &spec,
        &oracle,
        None,
        Label::public(),
        DisclosureForm::TypedValue,
    );
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    let cached = visible(compare_workpaper(
        &workpaper,
        &oracle,
        &confidential(),
        &allowed.context(),
    ));
    assert!(matches!(
        cached.project(&ordinary.context()).unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        compare_workpaper(
            &workpaper,
            &oracle,
            &Label::public(),
            &public_only.context()
        )
        .unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn public_actual_workbook_does_not_authorize_a_different_expected_workbook() {
    let original = spec();
    let mut declared = oracle_spec(&original);
    declared.admission.restrictions.label = confidential();
    let oracle = pinned(declared);
    let mut actual_spec = original.clone();
    actual_spec
        .sources
        .remove(&WorkpaperSourceId::Workbook(original.source_sha256));
    actual_spec.source_sha256 = SourceSha256::parse_hex(&"22".repeat(32)).unwrap();
    let (id, admitted) = source_admission(
        WorkpaperSourceId::Workbook(actual_spec.source_sha256),
        "workbook-b",
        1,
    );
    actual_spec.sources.insert(id, admitted);
    let actual = Workpaper::from_admitted(actual_spec.clone()).unwrap();
    let hidden = reader(&actual_spec, &oracle);
    // The candidate B remains fully readable on its own; A's expected rows
    // must nevertheless taint the combined comparison, including mismatches.
    assert!(matches!(
        actual.project(&Label::public(), &hidden.context()),
        Ok(Projected::Visible(Ok(_)))
    ));
    assert!(matches!(
        compare_workpaper(&actual, &oracle, &Label::public(), &hidden.context()).unwrap(),
        Projected::NotFound
    ));
    let expected_right = *oracle
        .spec()
        .admission
        .restrictions
        .rights
        .sources()
        .iter()
        .find(|right| {
            right.source == WorkpaperSourceId::Workbook(original.source_sha256).rights_source()
        })
        .unwrap();
    let revoked = reader_with(
        &actual_spec,
        &oracle,
        Some(expected_right),
        internal().join(&confidential()).unwrap(),
        DisclosureForm::TypedValue,
    );
    rights_refusal(compare_workpaper(
        &actual,
        &oracle,
        &Label::public(),
        &revoked.context(),
    ));
    let allowed = reader_with(
        &actual_spec,
        &oracle,
        None,
        internal().join(&confidential()).unwrap(),
        DisclosureForm::TypedValue,
    );
    let cached = visible(compare_workpaper(
        &actual,
        &oracle,
        &Label::public(),
        &allowed.context(),
    ));
    let view = visible(cached.project(&allowed.context()));
    assert_eq!(
        view.report().verdict(),
        ComparisonVerdict::StructuralMismatch
    );
    assert!(
        view.report()
            .structural_mismatches()
            .contains(&StructuralMismatch::WorkbookSource)
    );
    assert!(view.report().numeric().is_none());
    assert!(matches!(
        cached.project(&hidden.context()).unwrap(),
        Projected::NotFound
    ));
    rights_refusal(cached.project(&revoked.context()));
}
