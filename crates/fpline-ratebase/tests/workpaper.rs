//! Synthetic workbook-owned cells; these tests are not sealed FERC workpapers,
//! independent filing-lineage evidence or production known-answer qualification.
use fpline_claim::*;
use fpline_core::{BasisId, Digest, RuntimeId, hash::hash};
use fpline_money::Ccy;
use fpline_ratebase::{
    kahn::{KahnError, QuantileConvention},
    workpaper::*,
};
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Rational, Source, Unit, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn digest(text: &str) -> Digest {
    hash(text.as_bytes())
}
fn scope(text: &str) -> ScopeId {
    ScopeId::parse(text).unwrap()
}
fn time(seconds: i64) -> Instant {
    Instant::from_unix_seconds(seconds)
}
fn interval(start: i64, end: i64) -> TimeInterval {
    TimeInterval::new(time(start), time(end)).unwrap()
}
fn cell(sheet: &str, a1: &str) -> WorkbookCell {
    WorkbookCell::new(sheet, a1).unwrap()
}
fn text(sheet: &str, a1: &str, raw: &str) -> WorkbookText {
    WorkbookText::new(cell(sheet, a1), raw).unwrap()
}
fn decimal(sheet: &str, a1: &str, raw: &str) -> WorkbookDecimal {
    WorkbookDecimal::new(cell(sheet, a1), raw).unwrap()
}
fn rights(name: &str) -> SourceRights {
    SourceRights {
        source: digest(name),
        terms: digest("synthetic source terms"),
    }
}
fn admission(name: &str, sequence: u64) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(20)),
        witness: digest(&format!("synthetic receipt {name}")),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([rights(name)]).unwrap(),
        },
    }
}
fn source_admission(
    source: WorkpaperSourceId,
    name: &str,
    sequence: u64,
) -> (WorkpaperSourceId, FilingAdmission) {
    let mut admission = admission(name, sequence);
    admission.restrictions.rights = RightsManifest::new([SourceRights {
        source: source.rights_source(),
        terms: digest("synthetic source terms"),
    }])
    .unwrap();
    (source, admission)
}
fn basis(unit: Unit, liquid: LiqBasis, reference: &str) -> BasisRow {
    BasisRow::new(
        BasisId::parse("BASE-WORKBOOK-BM").unwrap(),
        unit,
        if unit == Unit::BarrelMile {
            BasisDefinition::VolumeDistance(liquid)
        } else {
            BasisDefinition::Liquid(liquid)
        },
        Source::new(reference, digest("synthetic BM basis")).unwrap(),
    )
    .unwrap()
}
fn spec() -> WorkpaperSpec {
    let basis = basis(
        Unit::BarrelMile,
        LiqBasis::Gsv60F,
        "synthetic barrel-mile basis",
    );
    let mut rows = Vec::new();
    for index in 0..10 {
        let row = index + 2;
        rows.push(WorkpaperRow {
            cid: text("Inputs", &format!("A{row}"), &format!("C{:06}", index + 1)),
            disposition: WorkpaperDisposition::Eligible {
                base: WorkpaperEndpoint {
                    year: 2019,
                    cost: decimal("Inputs", &format!("B{row}"), "1000"),
                    currency: Ccy::Usd,
                    barrel_miles: decimal("Inputs", &format!("D{row}"), "100"),
                    barrel_mile_basis: basis.clone(),
                },
                end: WorkpaperEndpoint {
                    year: 2024,
                    cost: decimal(
                        "Inputs",
                        &format!("C{row}"),
                        &(1000 + index * 10).to_string(),
                    ),
                    currency: Ccy::Usd,
                    barrel_miles: decimal("Inputs", &format!("E{row}"), "100"),
                    barrel_mile_basis: basis.clone(),
                },
            },
        });
    }
    let exclusion = WorkpaperSourceId::Exclusion(digest("synthetic exclusion source"));
    rows.push(WorkpaperRow {
        cid: text("Inputs", "A12", "C000011"),
        disposition: WorkpaperDisposition::Excluded {
            reason: text("Inputs", "G12", "source-owner exclusion: missing endpoint"),
            evidence: BTreeSet::from([exclusion.clone()]),
        },
    });
    let source = SourceSha256::parse_hex(&"11".repeat(32)).unwrap();
    let mapping = digest("synthetic input-cell mapping");
    WorkpaperSpec {
        schema_version: WORKPAPER_SCHEMA,
        world: WorldId::parse("shp.workpaper").unwrap(),
        cut: QueryCut::new(RuntimeId::parse("anc_workpaper").unwrap(), 10, time(100)).unwrap(),
        source_sha256: source,
        accession: "20000101-0001".into(),
        vintage: "synthetic workbook v1".into(),
        publication_time: AvailabilityTime::at(time(10)),
        admission: admission("extraction", 5),
        mapping_digest: mapping,
        base_year: 2019,
        end_year: 2024,
        declared_cids: rows.iter().map(|row| row.cid.raw().to_owned()).collect(),
        rows,
        ppi: WorkpaperPpi {
            series: text("Index", "A2", "synthetic-PPI-series"),
            base_year: 2019,
            end_year: 2024,
            base: decimal("Index", "B2", "100.00"),
            end: decimal("Index", "C2", "100"),
        },
        quantiles: WorkpaperQuantiles {
            convention: QuantileConvention::Type7,
            lower_formula: text("Summary", "B10", "=PERCENTILE.INC(Inputs!F2:F11,0.1)"),
            upper_formula: text("Summary", "B11", "=PERCENTILE.INC(Inputs!F2:F11,0.9)"),
        },
        sources: BTreeMap::from([
            source_admission(WorkpaperSourceId::Workbook(source), "workbook", 1),
            source_admission(WorkpaperSourceId::Mapping(mapping), "mapping", 2),
            source_admission(
                WorkpaperSourceId::Basis(basis.source().digest()),
                "basis",
                3,
            ),
            source_admission(exclusion, "exclusion", 4),
        ]),
    }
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
fn internal() -> Label {
    Label::new([Restriction::Internal]).unwrap()
}
fn reader(spec: &WorkpaperSpec) -> Reader {
    reader_with(spec, None, internal(), DisclosureForm::TypedValue)
}
fn visible<T>(result: Result<Projected<Result<T, WorkpaperError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected authorized workpaper value"),
    }
}
fn domain_error(
    result: Result<Projected<Result<WorkpaperCalculation, WorkpaperError>>, ClaimError>,
) -> WorkpaperError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        _ => panic!("expected guarded workpaper refusal"),
    }
}
fn workpaper_view(spec: WorkpaperSpec) -> WorkpaperView {
    let reader = reader(&spec);
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    let calculation = visible(workpaper.project(&Label::public(), &reader.context()));
    visible(calculation.project(&reader.context()))
}

#[test]
fn exact_workbook_operands_and_excluded_rows_survive_guarded_reproduction() {
    let spec = spec();
    let reader = reader(&spec);
    let workpaper = Workpaper::from_admitted(spec).unwrap();
    let calculation = visible(workpaper.project(&Label::public(), &reader.context()));
    let view = visible(calculation.project(&reader.context()));
    assert_eq!(view.receipt().eligible_count(), 10);
    assert_eq!(view.receipt().retained_count(), 8);
    assert_eq!(view.receipt().input_digest(), view.input().digest());
    assert_eq!(view.function_digest(), function_digest());
    assert_ne!(view.fingerprint(), view.identity().content_digest);
    assert_eq!(view.identity(), workpaper.identity());
    assert_eq!(view.spec().rows.len(), 11);
    assert_eq!(view.spec().ppi.base.raw(), "100.00");
    assert_eq!(view.spec().ppi.base.cell(), &cell("Index", "B2"));
    assert_eq!(
        view.input().rows()[0].base_cost(),
        Rational::from_integer(1000)
    );
    assert_eq!(
        view.input().rows()[0].base_barrel_miles(),
        Rational::from_integer(100)
    );
    assert!(matches!(
        view.spec().rows[10].disposition,
        WorkpaperDisposition::Excluded { .. }
    ));
    for debug in [
        format!("{workpaper:?}"),
        format!("{calculation:?}"),
        format!("{view:?}"),
        format!("{:?}", view.spec()),
    ] {
        assert!(!debug.contains("C000001"));
        assert!(!debug.contains("100.00"));
        assert!(!debug.contains("Inputs"));
    }
}

#[test]
fn source_revocation_including_nonnumeric_exclusions_blocks_cached_reads() {
    let spec = spec();
    let allowed = reader(&spec);
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    let cached = visible(workpaper.project(&Label::public(), &allowed.context()));
    for source in std::iter::once(&spec.admission)
        .chain(spec.sources.values())
        .flat_map(|admission| admission.restrictions.rights.sources())
    {
        let revoked = reader_with(&spec, Some(*source), internal(), DisclosureForm::TypedValue);
        assert!(matches!(
            cached.project(&revoked.context()),
            Err(ClaimError::Refused(Refusal {
                code: RefusalCode::GrantConditionsExceeded,
                ..
            }))
        ));
        assert!(matches!(
            workpaper.project(&Label::public(), &revoked.context()),
            Err(ClaimError::Refused(Refusal {
                code: RefusalCode::GrantConditionsExceeded,
                ..
            }))
        ));
    }
    let narrowed = reader_with(&spec, None, internal(), DisclosureForm::Identifier);
    assert_eq!(
        domain_error(workpaper.project(&Label::public(), &narrowed.context())).refusal_code(),
        Some(344)
    );
}

#[test]
fn sender_taint_internal_audience_and_world_survive_caching() {
    let spec = spec();
    let allowed = reader(&spec);
    let workpaper = Workpaper::from_admitted(spec.clone()).unwrap();
    let sender = Label::new([Restriction::ShipperConfidential(scope("shipper-a"))]).unwrap();
    assert!(matches!(
        workpaper.project(&sender, &allowed.context()).unwrap(),
        Projected::NotFound
    ));
    let tainted_reader = reader_with(
        &spec,
        None,
        internal().join(&sender).unwrap(),
        DisclosureForm::TypedValue,
    );
    let cached = visible(workpaper.project(&sender, &tainted_reader.context()));
    assert!(matches!(
        cached.project(&allowed.context()).unwrap(),
        Projected::NotFound
    ));
    let no_internal = reader_with(&spec, None, Label::public(), DisclosureForm::TypedValue);
    assert!(matches!(
        workpaper
            .project(&Label::public(), &no_internal.context())
            .unwrap(),
        Projected::NotFound
    ));
    let mut other = reader(&spec);
    other.viewer = ViewerContext::from_resolved(
        WorldId::parse("shp.other").unwrap(),
        other.viewer.recipient().clone(),
        other.viewer.purpose().clone(),
        other.viewer.at(),
    );
    assert!(matches!(
        workpaper
            .project(&Label::public(), &other.context())
            .unwrap(),
        Projected::NotFound
    ));
    let mut public = reader(&spec);
    public.usage.venue = DisclosureVenue::Public(scope("public"));
    assert!(matches!(
        workpaper
            .project(&Label::public(), &public.context())
            .unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn publication_and_every_original_admission_must_be_available_at_the_cut() {
    let mut variants = Vec::new();
    for (publication, error) in [
        (
            AvailabilityTime::Unknown,
            WorkpaperError::VintageUnspecified,
        ),
        (
            AvailabilityTime::at(time(101)),
            WorkpaperError::AvailabilityLookahead,
        ),
        (
            AvailabilityTime::Supported(SupportedTime::new(time(99), time(101)).unwrap()),
            WorkpaperError::AvailabilityLookahead,
        ),
    ] {
        let mut changed = spec();
        changed.publication_time = publication;
        variants.push((changed, error));
    }
    for condition in 0..3 {
        let mut changed = spec();
        let error = if condition == 0 {
            changed.admission.available_to_decider = AvailabilityTime::Unknown;
            WorkpaperError::VintageUnspecified
        } else if condition == 1 {
            changed.admission.sequence = 11;
            WorkpaperError::AvailabilityLookahead
        } else {
            changed.admission.available_to_decider = AvailabilityTime::at(time(101));
            WorkpaperError::AvailabilityLookahead
        };
        variants.push((changed, error.clone()));
        for key in spec().sources.keys() {
            let mut changed = spec();
            let admission = changed.sources.get_mut(key).unwrap();
            if condition == 0 {
                admission.available_to_decider = AvailabilityTime::Unknown;
            } else if condition == 1 {
                admission.sequence = 11;
            } else {
                admission.available_to_decider = AvailabilityTime::at(time(101));
            }
            variants.push((changed, error.clone()));
        }
    }
    for (changed, expected) in variants {
        let allowed = reader(&changed);
        let hidden = reader_with(&changed, None, Label::public(), DisclosureForm::TypedValue);
        let workpaper = Workpaper::from_admitted(changed).unwrap();
        assert_eq!(
            domain_error(workpaper.project(&Label::public(), &allowed.context())),
            expected
        );
        assert!(matches!(
            workpaper
                .project(&Label::public(), &hidden.context())
                .unwrap(),
            Projected::NotFound
        ));
    }
    assert_eq!(WorkpaperError::VintageUnspecified.refusal_code(), Some(221));
    assert_eq!(
        WorkpaperError::AvailabilityLookahead.refusal_code(),
        Some(208)
    );
}

#[test]
fn each_material_source_requires_its_own_rights_pin_inside_the_guard() {
    for key in spec().sources.keys() {
        for mismatched in [false, true] {
            let mut changed = spec();
            changed.sources.get_mut(key).unwrap().restrictions.rights = if mismatched {
                RightsManifest::new([rights("unrelated source")]).unwrap()
            } else {
                RightsManifest::new([]).unwrap()
            };
            let allowed = reader(&changed);
            let hidden = reader_with(&changed, None, Label::public(), DisclosureForm::TypedValue);
            // An untrusted handoff can be stored without turning absent source
            // rights into a grant. Diagnostics are delayed until disclosure.
            let workpaper = Workpaper::from_admitted(changed).unwrap();
            assert_eq!(
                domain_error(workpaper.project(&Label::public(), &allowed.context())),
                WorkpaperError::SourceManifestMismatch
            );
            assert!(matches!(
                workpaper
                    .project(&Label::public(), &hidden.context())
                    .unwrap(),
                Projected::NotFound
            ));
        }
    }
}

#[test]
fn schema_year_currency_and_full_barrel_mile_basis_are_binding() {
    let mut wrong = spec();
    wrong.schema_version = 2;
    assert!(matches!(
        Workpaper::from_admitted(wrong),
        Err(WorkpaperError::InvalidSchema(_))
    ));
    for years in [(2024, 2019), (2019, 2023), (2019, 2025)] {
        let mut wrong = spec();
        wrong.base_year = years.0;
        wrong.end_year = years.1;
        assert!(matches!(
            Workpaper::from_admitted(wrong),
            Err(WorkpaperError::InvalidYears)
        ));
    }
    let mut wrong = spec();
    wrong.ppi.end_year = 2023;
    assert!(matches!(
        Workpaper::from_admitted(wrong),
        Err(WorkpaperError::InvalidYears)
    ));
    let mut wrong = spec();
    if let WorkpaperDisposition::Eligible { base, .. } = &mut wrong.rows[0].disposition {
        base.currency = Ccy::Cad;
    }
    assert!(matches!(
        Workpaper::from_admitted(wrong),
        Err(WorkpaperError::CurrencyMismatch)
    ));
    for changed in [
        basis(
            Unit::Barrel,
            LiqBasis::Gsv60F,
            "synthetic barrel-mile basis",
        ),
        basis(
            Unit::BarrelMile,
            LiqBasis::Nsv60F,
            "synthetic barrel-mile basis",
        ),
        basis(
            Unit::BarrelMile,
            LiqBasis::Gsv60F,
            "different source citation",
        ),
    ] {
        let mut wrong = spec();
        if let WorkpaperDisposition::Eligible { end, .. } = &mut wrong.rows[0].disposition {
            end.barrel_mile_basis = changed;
        }
        assert!(matches!(
            Workpaper::from_admitted(wrong),
            Err(WorkpaperError::BasisMismatch)
        ));
    }
}

#[test]
fn declared_cids_and_all_source_pins_prevent_silent_omission() {
    let mut missing = spec();
    missing.rows.pop();
    assert!(matches!(
        Workpaper::from_admitted(missing),
        Err(WorkpaperError::CohortMismatch)
    ));
    let mut duplicate = spec();
    duplicate.rows[1] = duplicate.rows[0].clone();
    assert!(matches!(
        Workpaper::from_admitted(duplicate),
        Err(WorkpaperError::CohortMismatch)
    ));
    let mut missing = spec();
    missing.sources.remove(&WorkpaperSourceId::Exclusion(digest(
        "synthetic exclusion source",
    )));
    assert!(matches!(
        Workpaper::from_admitted(missing),
        Err(WorkpaperError::SourceManifestMismatch)
    ));
    let mut extra = spec();
    extra.sources.insert(
        WorkpaperSourceId::Exclusion(digest("unconsumed")),
        admission("extra", 1),
    );
    assert!(matches!(
        Workpaper::from_admitted(extra),
        Err(WorkpaperError::SourceManifestMismatch)
    ));
    // A numerically unusable eligible row must refuse the complete calculation;
    // it cannot silently shrink the eligible universe or become an exclusion.
    let mut zero = spec();
    if let WorkpaperDisposition::Eligible { base, .. } = &mut zero.rows[0].disposition {
        base.barrel_miles = decimal("Inputs", "D2", "0");
    }
    let reader = reader(&zero);
    let workpaper = Workpaper::from_admitted(zero).unwrap();
    assert_eq!(
        domain_error(workpaper.project(&Label::public(), &reader.context())),
        WorkpaperError::Kahn(KahnError::NonPositiveBarrelMiles)
    );
}

#[test]
fn canonical_order_is_stable_but_tokens_locators_and_evidence_remain_material() {
    let base = spec();
    let baseline = workpaper_view(base.clone());
    let mut shuffled = base.clone();
    shuffled.rows.reverse();
    let shuffled = workpaper_view(shuffled);
    assert_eq!(baseline.identity(), shuffled.identity());
    assert_eq!(baseline.receipt(), shuffled.receipt());
    assert_eq!(baseline.fingerprint(), shuffled.fingerprint());
    let mut changed = base.clone();
    if let WorkpaperDisposition::Eligible { base, .. } = &mut changed.rows[0].disposition {
        base.cost = decimal("Inputs", "B2", "01000.00");
    }
    let lexical = workpaper_view(changed);
    assert_ne!(lexical.identity(), baseline.identity());
    assert_eq!(lexical.input().digest(), baseline.input().digest());
    assert_eq!(lexical.function_digest(), baseline.function_digest());
    assert_ne!(lexical.fingerprint(), baseline.fingerprint());
    let mut changed = base.clone();
    changed.ppi.base = decimal("Index", "B3", "100.00");
    assert_ne!(workpaper_view(changed).identity(), baseline.identity());
    let mut changed = base.clone();
    changed.admission.witness = digest("another admitted receipt");
    assert_ne!(workpaper_view(changed).identity(), baseline.identity());
    let mut changed = base;
    if let WorkpaperDisposition::Excluded { reason, .. } = &mut changed.rows[10].disposition {
        *reason = text(
            "Inputs",
            "G12",
            "a different explicit source-owner exclusion",
        );
    }
    assert_ne!(workpaper_view(changed).identity(), baseline.identity());
}

#[test]
fn source_decimals_are_exact_bounded_and_keep_their_lexical_spelling() {
    for (raw, expected) in [
        ("00100.00", Rational::from_integer(100)),
        ("1e2", Rational::from_integer(100)),
        (".125", Rational::new(1, 8).unwrap()),
        ("-1.50e-2", Rational::new(-3, 200).unwrap()),
        ("-0.00", Rational::ZERO),
        ("1e38", Rational::from_integer(10_i128.pow(38))),
    ] {
        let token = decimal("Input", "A1", raw);
        assert_eq!(token.value(), expected);
        assert_eq!(token.raw(), raw);
    }
    for raw in [
        "NaN", "inf", "1,000", " 1", "1 ", ".", "1e", "1e39", "1/2", "1..0",
    ] {
        assert!(WorkbookDecimal::new(cell("Input", "A1"), raw).is_err());
    }
    for coordinate in ["A0", "A01", "a1", "$A$1", "XFE1", "A1048577", "A1:B2", "é1"] {
        assert!(WorkbookCell::new("Input", coordinate).is_err());
    }
    assert!(WorkbookCell::new("Input", "XFD1048576").is_ok());
}

#[test]
fn workbook_percentile_formula_cannot_be_silently_reinterpreted() {
    let mut wrong = spec();
    wrong.quantiles.lower_formula = text("Summary", "B10", "=PERCENTILE.EXC(Inputs!F2:F11,0.1)");
    assert!(matches!(
        Workpaper::from_admitted(wrong),
        Err(WorkpaperError::UnsupportedFormula)
    ));
    let mut wrong = spec();
    wrong.quantiles.lower_formula = text("Summary", "B10", "=PERCENTILE.INC(Inputs!F2:F11,0.2)");
    assert!(matches!(
        Workpaper::from_admitted(wrong),
        Err(WorkpaperError::UnsupportedFormula)
    ));
    let mut type6 = spec();
    type6.quantiles.convention = QuantileConvention::Type6;
    type6.quantiles.lower_formula = text("Summary", "B10", "=PERCENTILE.EXC(Inputs!F2:F11,0.1)");
    type6.quantiles.upper_formula = text("Summary", "B11", "=PERCENTILE.EXC(Inputs!F2:F11,0.9)");
    let reader = reader(&type6);
    let workpaper = Workpaper::from_admitted(type6).unwrap();
    assert_eq!(
        domain_error(workpaper.project(&Label::public(), &reader.context())),
        WorkpaperError::Kahn(KahnError::UnsupportedQuantile)
    );
}

#[test]
fn pinned_xlsx_reader_output_enters_guarded_workpaper_calculation() {
    use fpline_ratebase::capture::{AnswerComparison, admit_rm26_report};
    use fpline_ratebase::comparison::Workpaper as Review;
    let data = extracted_report("extract(*make_fixture('20251120-3018'))");
    let (authority, excluded) = extraction_authority(&data);
    let reader = reader(&authority);
    let admission = || rm26_admission(&data, &authority, &excluded);
    let approved = admit_rm26_report(&data, admission()).unwrap();
    let calc = visible(approved.project(&Label::public(), &reader.context()));
    let view = visible(calc.project(&reader.context()));
    assert_eq!(view.spec().rows.len(), 197);
    assert_eq!(view.spec().ppi.series.raw(), "SYNTHETIC-PPI-FG");
    assert_eq!(view.spec().quantiles.lower_formula.raw(), "=_xlfn.PERCENTILE.INC('Inputs'!$L$1:$L$196,0.1)");
    let WorkpaperDisposition::Eligible { base, .. } = &view.spec().rows[0].disposition else {
        panic!("expected captured eligible row");
    };
    assert_eq!(base.barrel_miles.raw(), "5.00E+3");
    assert_eq!(base.barrel_miles.cell().a1(), "C1");
    let replay = view.compare_captured_outputs().unwrap().unwrap();
    assert!(matches!(replay.answer_comparison, AnswerComparison::RetainedSetMismatch));
    assert_eq!(replay.unexpected.len(), 40);
    assert!(replay.missing.is_empty());
    assert_eq!(replay.workbook_answer.raw(), "-1.23400E-2");
    assert_eq!(replay.workbook_retained["C000021"].cell().a1(), "J21");
    let mut changed = data.to_vec();
    changed.push(b' ');
    assert!(matches!(admit_rm26_report(&changed, admission()), Err(WorkpaperError::SourceManifestMismatch)));
    let mut swapped = admission();
    swapped.review = Review::Final;
    assert!(matches!(admit_rm26_report(&data, swapped), Err(WorkpaperError::SourceManifestMismatch)));
    let mut absent = admission();
    absent.declared_cids.remove("C000196");
    assert!(matches!(admit_rm26_report(&data, absent), Err(WorkpaperError::CohortMismatch)));
}


fn extracted_report(expression: &str) -> Vec<u8> {
    use std::{path::Path, process::Command};
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let script = format!(r#"
import json, sys
sys.path.insert(0, sys.argv[1])
from test_rm26_workpaper import make_fixture, extract, known_answer_fixture
print(json.dumps({expression}, sort_keys=True, separators=(',', ':')))
"#);
    let output = Command::new("python3").args(["-B", "-c", &script]).arg(tests).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output.stdout
}

fn extraction_authority(data: &[u8]) -> (WorkpaperSpec, WorkpaperRow) {
    let report = fpline_formats::json::parse(data).unwrap();
    let source = SourceSha256::parse_hex(report.get("source_sha256").unwrap().as_str().unwrap()).unwrap();
    let mut authority = spec();
    let excluded = WorkpaperRow {
        cid: text("Exclusions", "A2", "C900000"),
        disposition: authority.rows.pop().unwrap().disposition,
    };
    authority.declared_cids = (1..=196).map(|n| format!("C{n:06}")).collect();
    authority.declared_cids.insert("C900000".to_owned());
    authority.sources.remove(&WorkpaperSourceId::Workbook(authority.source_sha256));
    authority.source_sha256 = source;
    let (key, grant) = source_admission(WorkpaperSourceId::Workbook(source), "capture", 1);
    authority.sources.insert(key, grant);
    (authority, excluded)
}

fn rm26_admission(data: &[u8], authority: &WorkpaperSpec, excluded: &WorkpaperRow)
    -> fpline_ratebase::capture::Rm26Admission {
    let report = fpline_formats::json::parse(data).unwrap();
    fpline_ratebase::capture::Rm26Admission {
        review: fpline_ratebase::comparison::Workpaper::Nopr, report_digest: hash(data),
        source_sha256: authority.source_sha256,
        map_sha256: SourceSha256::parse_hex(report.get("mapping_sha256").unwrap().as_str().unwrap()).unwrap(),
        mapping_digest: authority.mapping_digest, world: authority.world.clone(), cut: authority.cut.clone(),
        vintage: authority.vintage.clone(), publication_time: authority.publication_time,
        admission: authority.admission.clone(), sources: authority.sources.clone(),
        barrel_mile_basis: basis(Unit::BarrelMile, LiqBasis::Gsv60F, "synthetic barrel-mile basis"),
        declared_cids: authority.declared_cids.clone(), exclusions: vec![excluded.clone()],
        quantile_convention: QuantileConvention::Type7,
    }
}

#[test]
fn captured_selection_answer_units_and_current_rights_control_replay() {
    use fpline_ratebase::capture::{AnswerComparison, admit_rm26_report};
    for (expression, expected_pp, agreement, swap) in [
        ("known_answer_fixture('fraction')", Some(100), true, false),
        ("known_answer_fixture('percentage_points', '100.0000')", Some(100), true, false),
        ("known_answer_fixture('percentage_points')", Some(1), false, false),
        ("known_answer_fixture(None)", None, false, false),
        ("known_answer_fixture('fraction', swap=True)", None, false, true),
    ] {
        let data = extracted_report(expression);
        let (authority, excluded) = extraction_authority(&data);
        let admitted = admit_rm26_report(&data, rm26_admission(&data, &authority, &excluded)).unwrap();
        let reader = reader(&authority);
        let calculation = visible(admitted.project(&Label::public(), &reader.context()));
        let view = visible(calculation.project(&reader.context()));
        let report = view.compare_captured_outputs().unwrap().unwrap();
        assert_eq!(report.report_digest, hash(&data));
        assert_eq!(report.agrees(), agreement, "{expression}");
        assert_eq!(report.workbook_answer.cell().a1(), "C11");
        match report.answer_comparison {
            AnswerComparison::Compared(numeric) => {
                assert_eq!(numeric.expected_pp(), Rational::from_integer(expected_pp.unwrap()));
                assert!((numeric.observed_pp().get() - 100.0).abs() < 1e-9);
                assert!(report.missing.is_empty() && report.unexpected.is_empty());
            }
            AnswerComparison::MissingAnswerUnit => assert!(expected_pp.is_none() && !swap),
            AnswerComparison::RetainedSetMismatch => {
                assert!(swap);
                assert_eq!(report.missing, BTreeSet::from([String::from("C000001")]));
                assert_eq!(report.unexpected, BTreeSet::from([String::from("C000021")]));
            }
        }
        let omitted = *authority.sources[&WorkpaperSourceId::Workbook(authority.source_sha256)]
            .restrictions.rights.sources().first().unwrap();
        let revoked = reader_with(&authority, Some(omitted), internal(), DisclosureForm::TypedValue);
        assert!(matches!(calculation.project(&revoked.context()),
            Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    }
}

#[test]
fn source_percentile_cohort_must_match_even_when_retained_set_and_answer_agree() {
    use fpline_ratebase::capture::{AnswerComparison, PercentileCohortComparison, admit_rm26_report};
    for (expression, lower_missing, lower_unexpected, upper_matches) in [
        ("known_answer_fixture('fraction')", 0, 0, true),
        ("known_answer_fixture('fraction', lower_range='L1:L10')", 186, 0, true),
        ("known_answer_fixture('fraction', lower_range='L2:L197')", 1, 1, true),
        ("known_answer_fixture('fraction', lower_range='Other!L1:L196')", 196, 196, true),
        ("known_answer_fixture('fraction', upper_range='L2:L197')", 0, 0, false),
    ] {
        let data = extracted_report(expression);
        let (authority, excluded) = extraction_authority(&data);
        let reader = reader(&authority);
        let admitted = admit_rm26_report(&data, rm26_admission(&data, &authority, &excluded)).unwrap();
        let calculation = visible(admitted.project(&Label::public(), &reader.context()));
        let view = visible(calculation.project(&reader.context()));
        let replay = view.compare_captured_outputs().unwrap().unwrap();
        assert!(replay.missing.is_empty() && replay.unexpected.is_empty());
        assert!(matches!(&replay.answer_comparison, AnswerComparison::Compared(value)
            if value.within_tolerance() && value.expected_pp() == Rational::from_integer(100)));
        assert_eq!(replay.percentiles.growth.len(), 196);
        let PercentileCohortComparison::Compared { missing, unexpected } = &replay.percentiles.lower.cohort
            else { panic!("literal range must be resolved"); };
        assert_eq!(missing.len(), lower_missing, "{expression}");
        assert_eq!(unexpected.len(), lower_unexpected, "{expression}");
        assert_eq!(replay.percentiles.upper.cohort.matches(), upper_matches);
        assert_eq!(replay.agrees(), lower_missing == 0 && lower_unexpected == 0 && upper_matches);
    }
}

#[test]
fn missing_or_unsupported_percentile_cohort_is_incomplete() {
    use fpline_ratebase::capture::{AnswerComparison, PercentileCohortComparison, admit_rm26_report};
    for (expression, legacy) in [
        ("known_answer_fixture('fraction', growth=False)", true),
        ("known_answer_fixture('fraction', lower_range='Growths')", false),
        ("known_answer_fixture('fraction', lower_range='L1:L1048576')", false),
    ] {
        let data = extracted_report(expression);
        let (authority, excluded) = extraction_authority(&data);
        let reader = reader(&authority);
        let admitted = admit_rm26_report(&data, rm26_admission(&data, &authority, &excluded)).unwrap();
        let calculation = visible(admitted.project(&Label::public(), &reader.context()));
        let view = visible(calculation.project(&reader.context()));
        let replay = view.compare_captured_outputs().unwrap().unwrap();
        assert!(!replay.agrees());
        assert!(matches!(replay.answer_comparison, AnswerComparison::Compared(value)
            if value.within_tolerance()));
        if legacy {
            assert_eq!(replay.percentiles.lower.cohort, PercentileCohortComparison::MissingGrowthCells);
            assert_eq!(replay.percentiles.upper.cohort, PercentileCohortComparison::MissingGrowthCells);
            assert!(replay.percentiles.growth.is_empty());
        } else {
            assert_eq!(replay.percentiles.lower.cohort, PercentileCohortComparison::UnsupportedRange);
            assert_eq!(replay.percentiles.growth.len(), 196);
        }
    }
}

#[test]
fn source_growth_and_quantile_caches_are_preserved_as_exact_diagnostics() {
    use fpline_ratebase::capture::{CacheResidual, admit_rm26_report};
    let mut fingerprints = BTreeSet::new();
    for (expression, expected_residual) in [
        ("known_answer_fixture('fraction')", Rational::ZERO),
        ("known_answer_fixture('fraction', changed_cache=True)", Rational::new(1, 4).unwrap()),
    ] {
        let data = extracted_report(expression);
        let (authority, excluded) = extraction_authority(&data);
        let reader = reader(&authority);
        let admitted = admit_rm26_report(&data, rm26_admission(&data, &authority, &excluded)).unwrap();
        let calculation = visible(admitted.project(&Label::public(), &reader.context()));
        let view = visible(calculation.project(&reader.context()));
        let replay = view.compare_captured_outputs().unwrap().unwrap();
        fingerprints.insert(replay.fingerprint);
        let row = &replay.percentiles.growth[20];
        assert_eq!(row.cid, "C000021");
        assert_eq!(row.workbook.cell(), &cell("Inputs", "L21"));
        assert_eq!(row.calculated_growth, Rational::from_integer(31));
        assert_eq!(row.signed_residual, CacheResidual::Exact(expected_residual));
        assert_eq!(replay.percentiles.lower.workbook.cell(), &cell("Inputs", "H1"));
        assert_eq!(replay.percentiles.lower.signed_residual, CacheResidual::Exact(expected_residual));
        assert_eq!(replay.percentiles.upper.signed_residual, CacheResidual::Exact(Rational::ZERO));
        // Source caches never replace the actual endpoint operands or invent a
        // tolerance. Their discrepancies remain separate from answer agreement.
        assert!(replay.agrees());
        assert!((view.receipt().differential_pp().get() - 100.0).abs() < 1e-9);
    }
    assert_eq!(fingerprints.len(), 2);
}

#[test]
fn admitting_a_report_rechecks_distinct_growth_cells() {
    use fpline_ratebase::capture::admit_rm26_report;
    let original = String::from_utf8(extracted_report("known_answer_fixture('fraction')")).unwrap();
    for replacement in ["\"cell\":\"L195\"", "\"cell\":\"B196\""] {
        let data = original.replace("\"cell\":\"L196\"", replacement).into_bytes();
        assert_ne!(data, original.as_bytes());
        let (authority, excluded) = extraction_authority(&data);
        assert!(admit_rm26_report(&data, rm26_admission(&data, &authority, &excluded)).is_err());
    }
}
