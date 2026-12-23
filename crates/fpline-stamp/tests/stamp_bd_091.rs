#![forbid(unsafe_code)]

//! Comprehensive unit, property/metamorphic, refusal, and `GATE-FILE-05` smoke tests
//! for `fpline-stamp` (`BD-091`: Form 6 Page 700 re-render, shared concept map v0,
//! `FilingSpec`/`EditCheck`, `§28.10` assurance guard, separate PCT screen, unified wording lint,
//! and zero-setter hard-false flag vector).
//!
//! No protected D-02 flag identifier appears literally anywhere in this crate.

use fpline_claim::*;
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_cos::{Page700Binding, Page700Line, Page700Rules, Page700RulesSpec, annual_period};
use fpline_money::{Ccy, Money};
use fpline_registry::profile::{self, Value};
use fpline_registry::wording::{
    AdmittedSourceCatalog, PrimarySourceAuthority, RenderContext, TextSegment, ValidatedQuote,
    WordingLint,
};
use fpline_stamp::{
    AssuranceDisposition, AssuranceGuard, Audience, CeilingComparison, ConceptMap,
    CrossScheduleInputs, DRAFT_WATERMARK, Draft, DraftFlags, EditCheckOutcome, FilingSpec,
    GateRecordCitation, GateRecordState, PctInput, PctOutcome, RenderRequest, StampError,
    hard_false_flag_names, present_draft_as_filed, render_form6_p700,
};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use fpline_units::{Digest, Rational, RuntimeId, WorldId};
use std::collections::{BTreeMap, BTreeSet};

const SHARED_CONCEPT_MAP_TOML: &str =
    include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml");
const KEYSTONE_FIXTURE_TOML: &str =
    include_str!("../../../fixtures/stamp/keystone_p700_2021_2025.toml");
const WORDING_REGISTRY_TOML: &str = include_str!("../../../registries/wording.toml");
const REAL_2025_MAP_TOML: &str =
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml");
const WORDING_SMOKE_TOML: &str =
    include_str!("../../../fixtures/stamp/wording_smoke_subset.toml");

const PUBLICATION: i64 = 1_780_000_000;
const CUT: i64 = 1_790_000_000;

fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).expect("valid scope")
}

fn dig(value: &str) -> Digest {
    hash(value.as_bytes())
}

const fn inst(value: i64) -> Instant {
    Instant::from_unix_seconds(value)
}

fn world() -> WorldId {
    WorldId::parse("shp.stampfixture").expect("valid world")
}

fn rights() -> RightsManifest {
    RightsManifest::new([]).expect("empty rights")
}

fn restrictions() -> SourceRestrictions {
    SourceRestrictions {
        label: Label::public(),
        rights: rights(),
    }
}

fn source_sha() -> SourceSha256 {
    SourceSha256::parse_hex(
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    )
    .expect("valid sha")
}

fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("synthetic-stamp-context"),
        principal: scope("original-decider"),
        observation_policy: dig("synthetic stamp observation policy"),
    }
}

fn cut() -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_stamp").expect("anc"), 10, inst(CUT)).expect("cut")
}

fn admission(sequence: u64, ordinal: u32) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal,
        available_to_decider: AvailabilityTime::at(inst(PUBLICATION + 1)),
        witness: dig(&format!("synthetic stamp admission {sequence}/{ordinal}")),
        restrictions: restrictions(),
    }
}

fn parser() -> FilingExtraction {
    FilingExtraction {
        parser: scope("synthetic-xbrl-parser"),
        parser_version: scope("p700-v0"),
    }
}

struct Disclosure {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}

impl Disclosure {
    fn context(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}

fn internal_disclosure() -> Disclosure {
    let principal = scope("rates-reviewer");
    let purpose = scope("p700-rerender");
    let validity = TimeInterval::new(inst(0), inst(4_000_000_000)).expect("validity");
    Disclosure {
        viewer: ViewerContext::from_resolved(
            world(),
            Recipient::Principal(principal.clone()),
            purpose.clone(),
            inst(CUT),
        ),
        policy: DisclosurePolicy::new(
            1,
            vec![(world(), Label::public())],
            vec![EntitlementGrant {
                id: scope("internal-grant"),
                principal,
                world: world(),
                compartments: Label::new([Restriction::Internal]).expect("label"),
                purposes: BTreeSet::from([purpose]),
                access: EntitlementAccess::Content,
                validity,
            }],
            vec![],
        )
        .expect("policy"),
        usage: DisclosureUse {
            venue: DisclosureVenue::Internal(scope("internal-review")),
            form: DisclosureForm::TypedValue,
            sources: BTreeMap::new(),
        },
    }
}

struct YearRow {
    year: i32,
    minor: [i128; 7],
    l10_revenue: i128,
    l11_barrels: i128,
    l12_barrel_miles: i128,
    p600_barrels: i128,
    p601_barrel_miles: i128,
    cer_barrels: i128,
}

fn req_i128(t: &profile::Table, k: &str) -> i128 {
    match t.get(k) {
        Some(Value::Int(v)) => i128::from(*v),
        other => panic!("expected int key `{k}`, got {other:?}"),
    }
}

fn load_keystone_years() -> Vec<YearRow> {
    let root = profile::parse(KEYSTONE_FIXTURE_TOML).expect("parse keystone fixture");
    let Some(Value::Array(arr)) = root.get("year") else {
        panic!("missing [[year]] array");
    };
    arr.iter()
        .map(|v| {
            let Value::Table(t) = v else {
                panic!("year entry must be table");
            };
            YearRow {
                year: i32::try_from(req_i128(t, "year")).expect("year i32"),
                minor: [
                    req_i128(t, "l1_om"),
                    req_i128(t, "l2_depr"),
                    req_i128(t, "l3_afudc_depr"),
                    req_i128(t, "l4_def_earn"),
                    req_i128(t, "l7c_return"),
                    req_i128(t, "l8_tax"),
                    req_i128(t, "l9_total_cos"),
                ],
                l10_revenue: req_i128(t, "l10_revenue"),
                l11_barrels: req_i128(t, "l11_barrels"),
                l12_barrel_miles: req_i128(t, "l12_barrel_miles"),
                p600_barrels: req_i128(t, "p600_barrels"),
                p601_barrel_miles: req_i128(t, "p601_barrel_miles"),
                cer_barrels: req_i128(t, "cer_barrels"),
            }
        })
        .collect()
}

struct SmokeSentence {
    id: String,
    banned: bool,
    text: String,
}

fn load_wording_smoke() -> Vec<SmokeSentence> {
    let root = profile::parse(WORDING_SMOKE_TOML).expect("parse wording smoke");
    let Some(Value::Array(arr)) = root.get("sentence") else {
        panic!("missing [[sentence]]");
    };
    arr.iter()
        .map(|v| {
            let Value::Table(t) = v else {
                panic!("sentence must be table");
            };
            let id = match t.get("id") {
                Some(Value::Str(s)) => s.clone(),
                other => panic!("bad id {other:?}"),
            };
            let banned = match t.get("banned") {
                Some(Value::Bool(b)) => *b,
                other => panic!("bad banned {other:?}"),
            };
            let text = match t.get("text") {
                Some(Value::Str(s)) => s.clone(),
                other => panic!("bad text {other:?}"),
            };
            SmokeSentence { id, banned, text }
        })
        .collect()
}

fn load_shared_map() -> ConceptMap {
    let sha = sha256_bytes(SHARED_CONCEPT_MAP_TOML.as_bytes());
    ConceptMap::load(SHARED_CONCEPT_MAP_TOML, sha).expect("load shared 2025-v0.toml")
}

fn load_lint() -> WordingLint {
    WordingLint::load(WORDING_REGISTRY_TOML).expect("load registries/wording.toml")
}

fn default_spec(year: i32, map: &ConceptMap) -> FilingSpec {
    FilingSpec {
        id: format!("fsp_form6_p700_{year}"),
        form: "6".into(),
        form_year: year,
        rule_citation: "18 CFR 357.2; Order 783 App. B".into(),
        edition_date: format!("{year}-04-01"),
        filer_test: "interstate oil pipeline subject to ICA annual Form 6".into(),
        due_date_rule: "April 18 of the following calendar year".into(),
        renderer_version: "fpline-stamp/0.0.1".into(),
        concept_map_version: map.taxonomy_version().to_owned(),
        concept_map_sha256: map.sha256(),
    }
}

fn build_p700_fixture(
    cid: &str,
    year: i32,
    minor: [i128; 7],
) -> (Page700Rules, Vec<FilingSelection>, Disclosure) {
    build_p700_fixture_cells(cid, year, minor, |line, period| FilingCell {
        respondent: FilingRespondent::Cid(scope(cid)),
        form: FilingForm::Form6,
        period: FilingPeriod::Duration(period),
        locator: FilingLocator::PageLine {
            page: "700".into(),
            line: line.printed_line().into(),
            column: Some("current-year".into()),
        },
    })
}

fn build_p700_fixture_cells(
    cid: &str,
    year: i32,
    minor: [i128; 7],
    cell_for: impl Fn(Page700Line, TimeInterval) -> FilingCell,
) -> (Page700Rules, Vec<FilingSelection>, Disclosure) {
    let period = annual_period(year, 0).expect("annual period");
    let issuer = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-filer"),
            role: scope("filing-officer"),
            world: world(),
            at: inst(PUBLICATION),
            receipt: dig("synthetic issuer act"),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(inst(PUBLICATION)),
    )
    .expect("issuer act");
    let instrument = scope(&format!("synthetic-{cid}-{year}"));
    let act = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope(cid)),
            instrument: LegalInstrument {
                identity: instrument.clone(),
                version: scope("original"),
                locator: format!("synthetic Form 6 filing {cid} FY{year}"),
            },
            act: issuer,
            payload: LegalPayload::clause("synthetic Form 6 XBRL bytes".into(), source_sha())
                .expect("payload"),
            time: LegalTime::new(
                SupportedTime::at(inst(PUBLICATION)),
                period,
                AvailabilityTime::at(inst(PUBLICATION)),
                TimeEvidence::new(TimeSource::Filing, inst(PUBLICATION), Some(0)).expect("te"),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([source_sha()]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(RecordInputId::Source(source_sha()), restrictions())]),
            confidentiality: Label::public(),
            rights: rights(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .expect("legal fact");

    let mut bindings = Vec::new();
    let mut versions = Vec::new();
    let mut queries = Vec::new();
    for (idx, line) in Page700Line::ALL.into_iter().enumerate() {
        let cell = cell_for(line, period);
        bindings.push(Page700Binding {
            line,
            cell: cell.clone(),
            extraction: parser(),
        });
        let amt = Money::new(Ccy::Usd, minor[idx]);
        let mag = amt.minor().unsigned_abs();
        let raw_token = format!(
            "{}{}.{:02}",
            if amt.minor() < 0 { "-" } else { "" },
            mag / 100,
            mag % 100
        );
        let fspec = FilingFactSpec {
            key: FilingKey {
                cell: cell.clone(),
                vintage: FilingVintage::OriginallyFiled,
            },
            world: world(),
            filing_id: instrument.clone(),
            value: FilingValue::money(amt),
            publication_time: AvailabilityTime::at(inst(PUBLICATION)),
            raw_token,
            source_sha256: source_sha(),
            extraction: parser(),
            confidentiality: Label::public(),
            rights: rights(),
            existence: Existence::ContentOnly,
        };
        let fact = FilingFact::from_admitted_act(fspec, &act, &restrictions(), &Label::public())
            .expect("filing fact");
        versions.push(AdmittedFilingFact {
            fact,
            admission: admission(1, u32::try_from(idx).expect("u32")),
            public_proof: None,
        });
        queries.push(FilingQuery {
            cell,
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(inst(CUT))),
            cut: cut(),
            parser: parser(),
            mode: FilingReadMode::Operational,
            require_fact: None,
        });
    }
    let history =
        FilingHistory::from_admitted(decision_scope(), versions, vec![], vec![]).expect("history");
    let reader = internal_disclosure();
    let selections = queries
        .iter()
        .map(|q| match history.project(q, &reader.context()).expect("project") {
            Projected::Visible(Ok(sel)) => sel,
            other => panic!("expected visible selection, got {other:?}"),
        })
        .collect();
    let rules = Page700Rules::from_admitted(Page700RulesSpec {
        rules_version: scope("p700-v1"),
        construction: scope("signed-filed-components"),
        mapping_digest: dig("shared-ferc-form6-p700-2025-v0"),
        scope: decision_scope(),
        cut: cut(),
        vintage_policy: FilingVintagePolicy::LatestAsKnownAt(inst(CUT)),
        respondent: FilingRespondent::Cid(scope(cid)),
        calendar_year: year,
        reporting_utc_offset_seconds: 0,
        admission: admission(2, 0),
        bindings,
        blank_zero_rules: vec![],
    })
    .expect("rules");
    (rules, selections, reader)
}

#[test]
fn rerender_line9() {
    assert_eq!(Draft::OUTPUT_CLASS, OutputClass::Exact);
    let map = load_shared_map();
    let lint = load_lint();
    let years = load_keystone_years();
    assert_eq!(years.len(), 5);
    for row in &years {
        let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
        let spec = default_spec(row.year, &map);
        let extra = CrossScheduleInputs {
            line10_revenue: Some(Money::new(Ccy::Usd, row.l10_revenue)),
            line11_barrels: Some(row.l11_barrels),
            line12_barrel_miles: Some(row.l12_barrel_miles),
            pages_600_barrels: Some(row.p600_barrels),
            pages_601_barrel_miles: Some(row.p601_barrel_miles),
            cer_annual_barrels: Some(row.cer_barrels),
            ..CrossScheduleInputs::default()
        };
        let req = RenderRequest {
            spec: Some(&spec),
            concept_map: &map,
            rules: &rules,
            selections: &sels,
            sender: &Label::public(),
            view_context: &reader.context(),
            audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(),
            wording_lint: &lint,
            extra,
        };
        let draft1 = render_form6_p700(&req).expect("render exact Page 700");
        let draft2 = render_form6_p700(&req).expect("re-render exact Page 700");
        assert_eq!(draft1.canonical_bytes(), draft2.canonical_bytes());
        assert_eq!(draft1.draft_digest, draft2.draft_digest);
        assert!(draft1.id.starts_with("drf_"));
        assert_eq!(draft1.respondent_cid, "C001060");
        assert_eq!(draft1.form_year, row.year);
        assert!(draft1.gaps.is_empty());
        assert!(draft1.diffs.is_empty());
        assert_eq!(
            draft1.computed_total_cos,
            Some(Money::new(Ccy::Usd, row.minor[6]))
        );
        assert_eq!(draft1.filed_total_cos, draft1.computed_total_cos);
        assert_eq!(draft1.cos_residual, Some(Money::new(Ccy::Usd, 0)));
        let expected_ratio =
            Rational::new(row.l10_revenue, u128::try_from(row.minor[6]).unwrap()).unwrap();
        assert_eq!(draft1.revenue_cos_ratio, Some(expected_ratio));
        assert_eq!(draft1.pages.len(), 1);
        assert_eq!(draft1.pages[0].lines.len(), 10);
        for (i, p700_line) in Page700Line::ALL.into_iter().enumerate() {
            let dl = &draft1.pages[0].lines[i];
            assert_eq!(dl.line, p700_line.printed_line());
            assert_eq!(dl.amount, Some(Money::new(Ccy::Usd, row.minor[i])));
            assert!(dl.source_fact_id.as_deref().is_some_and(|s| s.starts_with("ff_")));
        }
        assert_eq!(draft1.assurance.disposition, AssuranceDisposition::ScreenOnly);
        let flag_entries = draft1.flags.entries();
        assert_eq!(flag_entries.len(), 10);
        assert!(flag_entries.iter().all(|(_, hf)| !hf.value()));
    }
}

#[test]
fn real_2025_map_renders_lines_7c_and_8_at_the_year_end_instant() {
    // FERC's form-6-2025-04-01 taxonomy declares ReturnOnRateBase (7c) and
    // IncomeTaxAllowance (8) with periodType instant, and filers report both at the end
    // of the calendar year. All other Page 700 lines are annual durations.
    let map = ConceptMap::load(REAL_2025_MAP_TOML, sha256_bytes(REAL_2025_MAP_TOML.as_bytes()))
        .expect("load the real 2025-04-01 Page 700 map");
    let lint = load_lint();
    let row = load_keystone_years()
        .into_iter()
        .find(|row| row.year == 2025)
        .expect("2025 fixture row");
    let (rules, sels, reader) = build_p700_fixture_cells("C001060", 2025, row.minor, |line, period| {
        let entry = map.entry_for_line(line.printed_line()).expect("mapped Page 700 line");
        let year_end = line.xbrl_year_end_instant();
        FilingCell {
            respondent: FilingRespondent::Cid(scope("C001060")),
            form: FilingForm::Form6,
            period: if year_end { FilingPeriod::Instant(period.end()) } else { FilingPeriod::Duration(period) },
            locator: FilingLocator::Xbrl {
                element: FilingQName {
                    namespace: entry.concept.namespace.clone(),
                    local_name: entry.concept.local_name.clone(),
                },
                context: if year_end { "c-year-end" } else { "c-annual" }.into(),
                dimensions: BTreeMap::new(),
            },
        }
    });
    let periods: Vec<bool> = rules
        .spec()
        .bindings
        .iter()
        .map(|binding| matches!(binding.cell.period, FilingPeriod::Instant(_)))
        .collect();
    assert_eq!(periods, [false, false, false, false, true, true, false]);
    let spec = default_spec(2025, &map);
    let extra = CrossScheduleInputs {
        line10_revenue: Some(Money::new(Ccy::Usd, row.l10_revenue)),
        line11_barrels: Some(row.l11_barrels),
        line12_barrel_miles: Some(row.l12_barrel_miles),
        pages_600_barrels: Some(row.p600_barrels),
        pages_601_barrel_miles: Some(row.p601_barrel_miles),
        cer_annual_barrels: Some(row.cer_barrels),
        ..CrossScheduleInputs::default()
    };
    let req = RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra,
    };
    let draft = render_form6_p700(&req).expect("render Page 700 on the real 2025-04-01 map");
    assert!(draft.gaps.is_empty(), "lines 7c and 8 must not become gaps: {:?}", draft.gaps);
    assert_eq!(draft.computed_total_cos, Some(Money::new(Ccy::Usd, row.minor[6])));
    assert_eq!(draft.cos_residual, Some(Money::new(Ccy::Usd, 0)));
    for (i, p700_line) in Page700Line::ALL.into_iter().enumerate() {
        let dl = &draft.pages[0].lines[i];
        assert_eq!(dl.line, p700_line.printed_line());
        assert_eq!(dl.amount, Some(Money::new(Ccy::Usd, row.minor[i])));
    }
}

#[test]
fn gap_not_plug() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4]; // 2025
    let (rules, mut sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    // Drop line 2 (index 1: depreciation).
    sels.remove(1);
    let spec = default_spec(row.year, &map);
    let mut expected_concepts = BTreeMap::new();
    expected_concepts.insert("2".into(), "{http://example.invalid/ferc}WrongDepr".into());
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            expected_concepts,
            ..CrossScheduleInputs::default()
        },
    })
    .expect("missing line 2 yields explicit gap, not error");
    assert_eq!(draft.gaps.len(), 1);
    assert_eq!(draft.gaps[0].line, "2");
    assert!(draft.gaps[0].evidence_needed.contains("line 2"));
    assert!(draft.gaps[0].evidence_needed.contains("C001060"));
    assert_eq!(draft.computed_total_cos, None);
    assert_eq!(draft.cos_residual, None);
    assert_eq!(draft.filed_total_cos, Some(Money::new(Ccy::Usd, row.minor[6])));
    assert_eq!(
        draft.edit_checks[0].outcome,
        EditCheckOutcome::SkippedMissingInput
    );
    // Concept drift on gap line is still reported as an explicit diff.
    assert_eq!(draft.diffs.len(), 1);
    assert_eq!(draft.diffs[0].line, "2");
    assert_eq!(draft.diffs[0].field, "concept");

    // Attempting to plug line 2 or line 9 refuses with FPLINE-REF-107 PlugAttempt (exit 3).
    let mut plugs = BTreeMap::new();
    plugs.insert("9".into(), Money::new(Ccy::Usd, row.minor[6]));
    let err = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            plug_overrides: plugs,
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    assert_eq!(err.refusal_code(), Some(107));
    assert_eq!(err.exit_code(), 3);
    assert!(matches!(err, StampError::PlugAttempt { ref line, .. } if line == "9"));
}

#[test]
fn identity_unexplained() {
    let map = load_shared_map();
    let lint = load_lint();
    let mut minor = load_keystone_years()[4].minor;
    minor[6] += 500; // filed line 9 off by $5.00
    let (rules, sels, reader) = build_p700_fixture("C001060", 2025, minor);
    let spec = default_spec(2025, &map);

    let err = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err.refusal_code(), Some(798));
    assert_eq!(err.exit_code(), 3);

    // When caller records identity mismatches as listed edit failures, line 9 is NOT corrected.
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            record_identity_mismatch_as_edit_failure: true,
            ..CrossScheduleInputs::default()
        },
    })
    .expect("recorded edit failure succeeds without auto-correction");
    assert_eq!(draft.edit_checks[0].outcome, EditCheckOutcome::Fail);
    assert_eq!(draft.filed_total_cos, Some(Money::new(Ccy::Usd, minor[6])));
    assert_eq!(draft.cos_residual, Some(Money::new(Ccy::Usd, -500)));
    assert!(draft.diffs.iter().any(|d| d.line == "9" && d.field == "identity_residual"));
}

#[test]
fn unmapped_taxonomy() {
    let map = load_shared_map();
    let lint = load_lint();
    let minor = load_keystone_years()[4].minor;
    let (rules, sels, reader) = build_p700_fixture("C001060", 2027, minor);
    let spec = default_spec(2027, &map);
    let err = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err.refusal_code(), Some(797));
    assert_eq!(err.exit_code(), 3);

    // Version mismatch between FilingSpec and ConceptMap also gives 797.
    let (rules25, sels25, reader25) = build_p700_fixture("C001060", 2025, minor);
    let mut bad_ver = default_spec(2025, &map);
    bad_ver.concept_map_version = "2028-v9".into();
    let err2 = render_form6_p700(&RenderRequest {
        spec: Some(&bad_ver),
        concept_map: &map,
        rules: &rules25,
        selections: &sels25,
        sender: &Label::public(),
        view_context: &reader25.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err2.refusal_code(), Some(797));
}

#[test]
fn watermark_present() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[0];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .expect("render");
    assert_eq!(
        DRAFT_WATERMARK,
        "DRAFT — prepared by franken_pipelines for a human filer; not filed; not a certification"
    );
    assert_eq!(draft.watermark, DRAFT_WATERMARK);
    assert!(!draft.pages.is_empty());
    for page in &draft.pages {
        assert_eq!(page.watermark, DRAFT_WATERMARK);
    }
}

#[test]
fn pct_inputs_separate() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    let ceiling = CeilingComparison {
        proposed_rate_minor: Money::new(Ccy::Usd, 425),
        ceiling_rate_minor: Money::new(Ccy::Usd, 450),
        within_ceiling: true,
    };
    let cases = [
        // COS +5% (100 -> 105), proposed +15 pp => exact 10 pp tie => Undecidable.
        (
            Some(Money::new(Ccy::Usd, 10_000)),
            Some(Money::new(Ccy::Usd, 10_500)),
            15,
            PctOutcome::Undecidable,
        ),
        // COS +5%, proposed +16 pp => spread 11 pp > 10 pp => ExceedsTenPpScreen.
        (
            Some(Money::new(Ccy::Usd, 10_000)),
            Some(Money::new(Ccy::Usd, 10_500)),
            16,
            PctOutcome::ExceedsTenPpScreen,
        ),
        // COS +5%, proposed +14 pp => spread 9 pp < 10 pp => WithinTenPpScreen.
        (
            Some(Money::new(Ccy::Usd, 10_000)),
            Some(Money::new(Ccy::Usd, 10_500)),
            14,
            PctOutcome::WithinTenPpScreen,
        ),
        // Missing prior year => Undecidable.
        (None, Some(Money::new(Ccy::Usd, 10_500)), 14, PctOutcome::Undecidable),
        // Zero prior year => Undecidable.
        (
            Some(Money::new(Ccy::Usd, 0)),
            Some(Money::new(Ccy::Usd, 10_500)),
            14,
            PctOutcome::Undecidable,
        ),
    ];
    for (c2, c1, prop, expected_outcome) in cases {
        let draft = render_form6_p700(&RenderRequest {
            spec: Some(&spec),
            concept_map: &map,
            rules: &rules,
            selections: &sels,
            sender: &Label::public(),
            view_context: &reader.context(),
            audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(),
            wording_lint: &lint,
            extra: CrossScheduleInputs {
                pct: Some(PctInput {
                    proposed_increase_pp: Rational::from_integer(prop),
                    prior_year_minus_2_cos: c2,
                    prior_year_minus_1_cos: c1,
                }),
                ceiling: Some(ceiling),
                ..CrossScheduleInputs::default()
            },
        })
        .expect("render with separate PCT & ceiling");
        let ps = draft.pct_screen.expect("pct_screen populated");
        assert_eq!(ps.outcome, expected_outcome);
        assert_eq!(ps.threshold_pp, Rational::from_integer(10));
        // Ceiling comparison remains strictly separate and unmodified even when PCT exceeds/ties!
        assert_eq!(draft.ceiling_comparison, Some(ceiling));
    }
}

#[test]
fn guard_matrix() {
    let pass_f = GateRecordCitation::cited("KA-FILE-01", "gtr_ka_file_01_ok", GateRecordState::Pass).unwrap();
    let pass_r = GateRecordCitation::cited("KA-RB-05", "gtr_ka_rb_05_ok", GateRecordState::Pass).unwrap();
    let pass_t = GateRecordCitation::cited("GATE-TRF-01", "gtr_gate_trf_01_ok", GateRecordState::Pass).unwrap();

    // Default M0: all pending -> screen-only.
    let m0 = AssuranceGuard::m0_default();
    assert_eq!(m0.disposition, AssuranceDisposition::ScreenOnly);
    assert_eq!(m0.ka_file_01.state, GateRecordState::Pending);
    assert_eq!(m0.row_oracle.state, GateRecordState::Pending);
    assert_eq!(m0.gate_trf_01.state, GateRecordState::Pending);

    // Each prerequisite separately Pending, Fail, and OracleBlocked -> ScreenOnly.
    for st in [GateRecordState::Pending, GateRecordState::Fail, GateRecordState::OracleBlocked] {
        let bad_f = GateRecordCitation::cited("KA-FILE-01", "gtr_f_bad", st).unwrap();
        let bad_r = GateRecordCitation::cited("KA-RB-05", "gtr_r_bad", st).unwrap();
        let bad_t = GateRecordCitation::cited("GATE-TRF-01", "gtr_t_bad", st).unwrap();

        let g1 = AssuranceGuard::evaluate(bad_f, pass_r.clone(), pass_t.clone());
        assert_eq!(g1.disposition, AssuranceDisposition::ScreenOnly);
        assert_eq!(g1.ka_file_01.state, st);
        assert_eq!(g1.row_oracle.state, GateRecordState::Pass);
        assert_eq!(g1.gate_trf_01.state, GateRecordState::Pass);

        let g2 = AssuranceGuard::evaluate(pass_f.clone(), bad_r, pass_t.clone());
        assert_eq!(g2.disposition, AssuranceDisposition::ScreenOnly);
        assert_eq!(g2.row_oracle.state, st);

        let g3 = AssuranceGuard::evaluate(pass_f.clone(), pass_r.clone(), bad_t);
        assert_eq!(g3.disposition, AssuranceDisposition::ScreenOnly);
        assert_eq!(g3.gate_trf_01.state, st);
    }

    // Invalid record_id prefixes rejected.
    assert!(GateRecordCitation::cited("KA-FILE-01", "gtr_", GateRecordState::Pass).is_err());
    assert!(GateRecordCitation::cited("KA-FILE-01", "bad_1", GateRecordState::Pass).is_err());
    // Wrong gate_id cannot yield Assured.
    let wrong_gate = GateRecordCitation::cited("WRONG-GATE", "gtr_x_1", GateRecordState::Pass).unwrap();
    assert_eq!(
        AssuranceGuard::evaluate(wrong_gate, pass_r.clone(), pass_t.clone()).disposition,
        AssuranceDisposition::ScreenOnly
    );

    // Struct-literal spoofing attempt with disposition=Assured but pending citations is stripped by render.
    let spoofed = AssuranceGuard {
        ka_file_01: GateRecordCitation::pending("KA-FILE-01"),
        row_oracle: pass_r.clone(),
        gate_trf_01: pass_t.clone(),
        disposition: AssuranceDisposition::Assured,
    };
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);
    let draft_spoof = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: spoofed,
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .expect("render");
    assert_eq!(draft_spoof.assurance.disposition, AssuranceDisposition::ScreenOnly);

    // ONLY (Pass, Pass, Pass) with valid gtr_* ids yields Assured.
    let all_ok = AssuranceGuard::evaluate(pass_f, pass_r, pass_t);
    assert_eq!(all_ok.disposition, AssuranceDisposition::Assured);
}

#[test]
fn fsp_required() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);

    // Missing spec -> G-FILE-3 refusal.
    let err_none = render_form6_p700(&RenderRequest {
        spec: None,
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert!(matches!(err_none, StampError::MissingRuleCitation(_)));
    assert_eq!(err_none.exit_code(), 3);

    // Empty / non-ISO / impossible calendar edition_date -> G-FILE-3 refusal.
    for bad_date in ["", "2025", "2025-02-31", "04/01/2025"] {
        let mut s = default_spec(row.year, &map);
        s.edition_date = bad_date.into();
        let err = s.validate().unwrap_err();
        assert!(matches!(err, StampError::MissingRuleCitation(_)), "bad_date={bad_date}");
    }
    let mut bad_id = default_spec(row.year, &map);
    bad_id.id = "bad_prefix".into();
    assert!(matches!(bad_id.validate().unwrap_err(), StampError::MissingRuleCitation(_)));
}

#[test]
fn edc_written() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            line10_revenue: Some(Money::new(Ccy::Usd, row.l10_revenue)),
            line11_barrels: Some(row.l11_barrels),
            line12_barrel_miles: Some(row.l12_barrel_miles),
            pages_600_barrels: Some(row.p600_barrels + 10), // mismatch listed, never corrected
            pages_601_barrel_miles: Some(row.p601_barrel_miles),
            cer_annual_barrels: Some(row.l11_barrels - row.l11_barrels / 50), // ~2% > 1%
            pct: Some(PctInput {
                proposed_increase_pp: Rational::from_integer(8),
                prior_year_minus_2_cos: Some(Money::new(Ccy::Usd, 10_000)),
                prior_year_minus_1_cos: Some(Money::new(Ccy::Usd, 10_200)),
            }),
            ..CrossScheduleInputs::default()
        },
    })
    .expect("render with edit checks");
    let ids: Vec<&str> = draft.edit_checks.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids.len(), 6);
    assert!(ids.iter().all(|id| id.starts_with("edc_")));
    assert!(draft.edit_checks.iter().all(|e| !e.rule_source.is_empty() && !e.lines.is_empty()));
    let o767_bbl = draft.edit_checks.iter().find(|e| e.id.starts_with("edc_order767_barrels_")).unwrap();
    assert_eq!(o767_bbl.outcome, EditCheckOutcome::Fail);
    let cer = draft.edit_checks.iter().find(|e| e.id.starts_with("edc_cer_line11_1pct_")).unwrap();
    assert_eq!(cer.outcome, EditCheckOutcome::Fail);
    assert!(draft.diffs.iter().any(|d| d.line == "11" && d.field == "order_767_barrels"));
}

#[test]
fn shared_map_single_source() {
    let sha = sha256_bytes(SHARED_CONCEPT_MAP_TOML.as_bytes());
    let map = ConceptMap::load(SHARED_CONCEPT_MAP_TOML, sha).expect("load shared map");
    assert_eq!(map.id(), "ferc-form6-p700-2025-v0");
    assert_eq!(map.taxonomy_version(), "2025-v0");
    assert_eq!(map.entries().len(), 10);

    // Digest drift fails closed with FPLINE-REF-242 SchemaDrift.
    let mut wrong = sha;
    wrong[31] ^= 0x01;
    let err = ConceptMap::load(SHARED_CONCEPT_MAP_TOML, wrong).unwrap_err();
    assert_eq!(err.refusal_code(), Some(242));
    assert_eq!(err.exit_code(), 3);

    // FilingSpec carrying a drifted SHA-256 also fails with 242.
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let mut bad_spec = default_spec(row.year, &map);
    bad_spec.concept_map_sha256 = wrong;
    let err2 = render_form6_p700(&RenderRequest {
        spec: Some(&bad_spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err2.refusal_code(), Some(242));
}

#[test]
fn public_audience_refused() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    // Real pipeline named on public audience -> FPLINE-REF-346 RealPipelineNamed (exit 7).
    let err_346 = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Public,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            pipeline_label: Some("Keystone".into()),
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    assert_eq!(err_346.refusal_code(), Some(346));
    assert_eq!(err_346.exit_code(), 7);

    // Restricted / non-public sender label reaching public audience -> FPLINE-REF-301 SocWall (exit 7).
    let restricted = Label::new([Restriction::Internal]).expect("internal label");
    let err_301 = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &restricted,
        view_context: &reader.context(),
        audience: Audience::Public,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err_301.refusal_code(), Some(301));
    assert_eq!(err_301.exit_code(), 7);

    // Public audience without a pipeline name still fails closed under OPEN-NAMING-PUBLIC (301).
    let err_pub = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Public,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs::default(),
    })
    .unwrap_err();
    assert_eq!(err_pub.refusal_code(), Some(301));
}

#[test]
fn metamorphic_permutation_unrelated_filer_and_single_line_delta() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    let render = |input_sels: &[FilingSelection]| {
        render_form6_p700(&RenderRequest {
            spec: Some(&spec),
            concept_map: &map,
            rules: &rules,
            selections: input_sels,
            sender: &Label::public(),
            view_context: &reader.context(),
            audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(),
            wording_lint: &lint,
            extra: CrossScheduleInputs::default(),
        })
        .expect("render")
    };
    let base = render(&sels);

    // Reverse permutation yields byte-identical draft.
    let mut rev = sels.clone();
    rev.reverse();
    let d_rev = render(&rev);
    assert_eq!(base.canonical_bytes(), d_rev.canonical_bytes());
    assert_eq!(base.draft_digest, d_rev.draft_digest);

    // Rotation + swap yields byte-identical draft.
    let mut rot = sels.clone();
    rot.rotate_left(3);
    rot.swap(0, 5);
    let d_rot = render(&rot);
    assert_eq!(base.canonical_bytes(), d_rot.canonical_bytes());

    // Adding an unrelated filer (C009999) leaves draft byte-identical.
    let (_, other_sels, _) = build_p700_fixture("C009999", row.year, row.minor);
    let mut mixed = other_sels;
    mixed.extend(sels.iter().cloned());
    let d_mixed = render(&mixed);
    assert_eq!(base.canonical_bytes(), d_mixed.canonical_bytes());

    // Changing line 8 changes ONLY line 8's line entry, plus identity check/residual/diff.
    let mut minor_l8 = row.minor;
    minor_l8[5] += 100;
    let (rules_l8, sels_l8, reader_l8) = build_p700_fixture("C001060", row.year, minor_l8);
    let d_l8 = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules_l8,
        selections: &sels_l8,
        sender: &Label::public(),
        view_context: &reader_l8.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            record_identity_mismatch_as_edit_failure: true,
            ..CrossScheduleInputs::default()
        },
    })
    .expect("render line 8 delta");
    for i in 0..7 {
        let a = &base.pages[0].lines[i];
        let b = &d_l8.pages[0].lines[i];
        if i == 5 {
            assert_eq!(a.line, "8");
            assert_ne!(a.amount, b.amount);
        } else {
            assert_eq!(a.amount, b.amount, "unexpected change on line {}", a.line);
        }
    }
    assert_eq!(d_l8.edit_checks[0].outcome, EditCheckOutcome::Fail);
}

#[test]
fn wording_lint_validated_quote_exempt_and_authored_banned_refused() {
    let map = load_shared_map();
    let smoke = load_wording_smoke();
    let banned_text = &smoke.iter().find(|s| s.id == "st_ban_01").unwrap().text;

    let src_bytes = format!("18 CFR 357.2 text: {banned_text} (excerpt).").into_bytes();
    let mut trusted_cat = AdmittedSourceCatalog::new();
    trusted_cat
        .admit(
            PrimarySourceAuthority::CfrEdition,
            "18 CFR 357.2 (2025-04-01)",
            hash(&src_bytes),
            hash(b"receipt:cfr-357-2-2025"),
        )
        .expect("admit source");
    let quote = ValidatedQuote::bind_from_catalog(
        &trusted_cat,
        "18 CFR 357.2 (2025-04-01)",
        &src_bytes,
        banned_text.clone(),
    )
    .expect("bind quote");

    let lint_with_cat = load_lint().with_trusted_catalog(trusted_cat);
    let lint_empty_cat = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    // 1. Trusted ValidatedQuote is exempted strictly by type.
    let ok_draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint_with_cat,
        extra: CrossScheduleInputs {
            notes: vec![TextSegment::ValidatedQuote(quote.clone())],
            ..CrossScheduleInputs::default()
        },
    })
    .expect("trusted ValidatedQuote exempt");
    assert!(ok_draft
        .edit_checks
        .iter()
        .any(|e| e.id.starts_with("edc_wording_lint_") && e.detail.contains("validated_quotes_exempted=1")));

    // 2. Same quote against an untrusted (empty) catalog fails closed with 307.
    let untrusted_err = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint_empty_cat,
        extra: CrossScheduleInputs {
            notes: vec![TextSegment::ValidatedQuote(quote)],
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    assert_eq!(untrusted_err.refusal_code(), Some(307));

    // 3. Authored banned text fails closed with 307 + non-empty replacement guidance.
    let authored_err = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint_with_cat,
        extra: CrossScheduleInputs {
            notes: vec![TextSegment::Authored(banned_text.clone())],
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    match authored_err {
        StampError::FlagAssertion { guidance, .. } => assert!(!guidance.trim().is_empty()),
        other => panic!("expected FlagAssertion, got {other:?}"),
    }
}

#[test]
fn refusals_795_796_307_and_negative_subdollar_revenue() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    // Negative sub-dollar line 10 preserves leading minus sign (`-0.50`).
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            line10_revenue: Some(Money::new(Ccy::Usd, -50)),
            ..CrossScheduleInputs::default()
        },
    })
    .expect("render");
    let l10 = draft.pages[0].lines.iter().find(|l| l.line == "10").unwrap();
    assert_eq!(l10.raw_token.as_deref(), Some("-0.50"));

    // 795 DraftAsFiled without valid external DisclosureAct (`dsa_*`).
    assert_eq!(present_draft_as_filed(&draft, None).unwrap_err().refusal_code(), Some(795));
    assert_eq!(present_draft_as_filed(&draft, Some("dsa_")).unwrap_err().refusal_code(), Some(795));
    assert_eq!(present_draft_as_filed(&draft, Some("bad")).unwrap_err().refusal_code(), Some(795));
    assert!(present_draft_as_filed(&draft, Some("dsa_2026_001")).is_ok());

    // 796 NonGaapUnreconciled.
    let err_796 = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            non_gaap_labels: vec!["adj_ebitda".into()],
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    assert_eq!(err_796.refusal_code(), Some(796));
    assert_eq!(err_796.exit_code(), 3);

    // 307 FlagAssertion for every single dynamically loaded D-02 flag name (zero hardcoded literals!).
    assert_eq!(hard_false_flag_names().len(), 10);
    for fname in hard_false_flag_names() {
        let err = DraftFlags::refuse_flag_assertion(fname).unwrap_err();
        assert_eq!(err.refusal_code(), Some(307));
        assert_eq!(err.exit_code(), 7);
        let dashed = fname.replace('_', "-").to_ascii_uppercase();
        assert_eq!(DraftFlags::refuse_flag_assertion(&dashed).unwrap_err().refusal_code(), Some(307));
    }
    let err_req = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &sels,
        sender: &Label::public(),
        view_context: &reader.context(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            requested_flag_assertions: vec![hard_false_flag_names()[0].clone()],
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap_err();
    assert_eq!(err_req.refusal_code(), Some(307));
}

#[test]
fn gate_file_05_smoke_subset_zero_fn_zero_fp() {
    let lint = load_lint();
    let rows = load_wording_smoke();
    assert_eq!(rows.len(), 22);
    let mut fn_count = 0usize;
    let mut fp_count = 0usize;
    let mut banned_total = 0usize;
    let mut allowed_total = 0usize;
    for r in &rows {
        let v = lint.check_text(RenderContext::FilingDraft, &r.text);
        if r.banned {
            banned_total += 1;
            if v.passed {
                fn_count += 1;
                eprintln!("FALSE NEGATIVE on {}: {}", r.id, r.text);
            }
        } else {
            allowed_total += 1;
            if !v.passed {
                fp_count += 1;
                eprintln!("FALSE POSITIVE on {}: {:?} ({})", r.id, v.findings, r.text);
            }
        }
    }
    assert_eq!(banned_total, 11);
    assert_eq!(allowed_total, 11);
    assert_eq!(fn_count, 0, "GATE-FILE-05 requires 0 false negatives");
    assert_eq!(fp_count, 0, "smoke subset expects 0 false positives (<= 2% ceiling)");
    // Any single missed banned sentence fails GATE-FILE-05 predicate (`fn_count == 0 && fp * 50 <= allowed`).
    let gate_ok = |fn_c: usize, fp_c: usize, allow_n: usize| fn_c == 0 && fp_c * 50 <= allow_n;
    assert!(gate_ok(fn_count, fp_count, allowed_total));
    assert!(!gate_ok(1, 0, allowed_total));
    assert!(!gate_ok(0, 1, allowed_total));
}

#[test]
fn wave17_audit_regressions_stamp() {
    let map = load_shared_map();
    let lint = load_lint();
    let row = &load_keystone_years()[4];
    let (rules, sels, reader) = build_p700_fixture("C001060", row.year, row.minor);
    let spec = default_spec(row.year, &map);

    // W16-ST-01: AssuranceGuard blocks bogus row_oracle gate_id, duplicate gtr_ replay, and whitespace ids.
    let pf = GateRecordCitation::cited("KA-FILE-01", "gtr_same_1", GateRecordState::Pass).unwrap();
    let pr_dup = GateRecordCitation::cited("KA-RB-05", "gtr_same_1", GateRecordState::Pass).unwrap();
    let pt_dup = GateRecordCitation::cited("GATE-TRF-01", "gtr_same_1", GateRecordState::Pass).unwrap();
    assert_eq!(AssuranceGuard::evaluate(pf.clone(), pr_dup, pt_dup).disposition, AssuranceDisposition::ScreenOnly);
    let pr_bogus = GateRecordCitation::cited("KA-FILE-01", "gtr_r_2", GateRecordState::Pass).unwrap();
    let pt_ok = GateRecordCitation::cited("GATE-TRF-01", "gtr_t_3", GateRecordState::Pass).unwrap();
    assert_eq!(AssuranceGuard::evaluate(pf.clone(), pr_bogus, pt_ok.clone()).disposition, AssuranceDisposition::ScreenOnly);
    assert!(GateRecordCitation::cited("KA-FILE-01", "gtr_ ", GateRecordState::Pass).is_err());
    assert!(GateRecordCitation::cited("KA-FILE-01", "gtr_a\nb", GateRecordState::Pass).is_err());
    let pr_official = GateRecordCitation::cited("KA-RB-05/official", "gtr_r_2", GateRecordState::Pass).unwrap();
    assert_eq!(AssuranceGuard::evaluate(pf, pr_official, pt_ok).disposition, AssuranceDisposition::Assured);

    // W16-ST-02: WordingLint catches banned phrases in ValidatedQuote.citation(), spec.rule_citation, and expected_concepts.
    let banned_text = &load_wording_smoke().iter().find(|s| s.id == "st_ban_01").unwrap().text.clone();
    let src_bytes = format!("18 CFR 357.2 text: {banned_text}").into_bytes();
    let mut cat = AdmittedSourceCatalog::new();
    cat.admit(PrimarySourceAuthority::CfrEdition, "18 CFR 357.2 (2025-04-01)", hash(&src_bytes), hash(b"rcpt:w17-cite")).unwrap();
    let bad_cite_q = ValidatedQuote::bind_from_catalog(
        &cat,
        format!("18 CFR 357.2 (2025-04-01) - {banned_text}"),
        &src_bytes,
        banned_text.clone(),
    ).unwrap();
    let lint_cat = load_lint().with_trusted_catalog(cat);
    assert_eq!(
        render_form6_p700(&RenderRequest {
            spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
            sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(), wording_lint: &lint_cat,
            extra: CrossScheduleInputs { notes: vec![TextSegment::ValidatedQuote(bad_cite_q)], ..CrossScheduleInputs::default() },
        }).unwrap_err().refusal_code(),
        Some(307)
    );
    let mut bad_rule_spec = spec.clone();
    bad_rule_spec.rule_citation = format!("18 CFR 357.2; {banned_text}");
    assert_eq!(
        render_form6_p700(&RenderRequest {
            spec: Some(&bad_rule_spec), concept_map: &map, rules: &rules, selections: &sels,
            sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(), wording_lint: &lint,
            extra: CrossScheduleInputs::default(),
        }).unwrap_err().refusal_code(),
        Some(307)
    );
    assert_eq!(
        render_form6_p700(&RenderRequest {
            spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
            sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(), wording_lint: &lint,
            extra: CrossScheduleInputs {
                expected_concepts: BTreeMap::from([("8".into(), banned_text.clone())]),
                ..CrossScheduleInputs::default()
            },
        }).unwrap_err().refusal_code(),
        Some(307)
    );

    // W16-ST-03: record_id None vs Some("") produce distinct canonical_bytes and draft_digest.
    let mut g_empty = AssuranceGuard::m0_default();
    g_empty.ka_file_01.record_id = Some(String::new());
    let d_none = render_form6_p700(&RenderRequest {
        spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
        sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(), wording_lint: &lint, extra: CrossScheduleInputs::default(),
    }).unwrap();
    let d_empty = render_form6_p700(&RenderRequest {
        spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
        sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
        assurance: g_empty, wording_lint: &lint, extra: CrossScheduleInputs::default(),
    }).unwrap();
    assert_ne!(d_none.canonical_bytes(), d_empty.canonical_bytes());
    assert_ne!(d_none.draft_digest, d_empty.draft_digest);

    // W16-ST-04: overflow-free PCT comparison (1 / 2^125 < 10 pp -> WithinTenPpScreen) + CAD refused 182.
    let tiny = Rational::new(1, 1u128 << 125).unwrap();
    let d_tiny = render_form6_p700(&RenderRequest {
        spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
        sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(), wording_lint: &lint,
        extra: CrossScheduleInputs {
            pct: Some(PctInput {
                proposed_increase_pp: tiny,
                prior_year_minus_2_cos: Some(Money::new(Ccy::Usd, 100)),
                prior_year_minus_1_cos: Some(Money::new(Ccy::Usd, 100)),
            }),
            ..CrossScheduleInputs::default()
        },
    }).unwrap();
    assert_eq!(d_tiny.pct_screen.unwrap().outcome, PctOutcome::WithinTenPpScreen);
    let err_cad_pct = render_form6_p700(&RenderRequest {
        spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
        sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(), wording_lint: &lint,
        extra: CrossScheduleInputs {
            pct: Some(PctInput {
                proposed_increase_pp: Rational::from_integer(16),
                prior_year_minus_2_cos: Some(Money::new(Ccy::Cad, 10_000)),
                prior_year_minus_1_cos: Some(Money::new(Ccy::Cad, 10_500)),
            }),
            ..CrossScheduleInputs::default()
        },
    }).unwrap_err();
    assert_eq!(err_cad_pct.refusal_code(), Some(182));

    // W16-ST-05/06/07: ConceptMap rejects invalid scale, bogus sign, and partial-year window.
    let bad_scale = SHARED_CONCEPT_MAP_TOML.replace("scale = \"0\"", "scale = \"O\"");
    assert_eq!(ConceptMap::load_unpinned(&bad_scale).unwrap_err().refusal_code(), Some(797));
    let bad_sign = SHARED_CONCEPT_MAP_TOML.replacen("sign = \"+\"", "sign = \"bogus\"", 1);
    assert_eq!(ConceptMap::load_unpinned(&bad_sign).unwrap_err().refusal_code(), Some(797));
    let partial_yr = SHARED_CONCEPT_MAP_TOML.replace("effective_to = \"2026-01-01\"", "effective_to = \"2025-07-01\"");
    let pm = ConceptMap::load_unpinned(&partial_yr).unwrap();
    assert_eq!(pm.require_covers_year(2025).unwrap_err().refusal_code(), Some(797));
    assert!(pm.require_covers_year(2024).is_ok());

    // W16-ST-08: CamelCase, dotted, spaced, and zero-width flag assertions refused 307 (dynamic, 0 literals).
    for fname in hard_false_flag_names() {
        let camel: String = fname.split('_').enumerate().map(|(i, p)| {
            if i == 0 { p.to_owned() } else {
                let mut ch = p.chars();
                match ch.next() { Some(c) => format!("{}{}", c.to_ascii_uppercase(), ch.as_str()), None => String::new() }
            }
        }).collect();
        let dotted = fname.replace('_', ".");
        let spaced = fname.replace('_', " ");
        let zw = fname.replacen('_', "\u{200B}_", 1);
        for v in [camel, dotted, spaced, zw] {
            assert_eq!(DraftFlags::refuse_flag_assertion(&v).unwrap_err().refusal_code(), Some(307), "missed {v}");
        }
    }

    // W16-ST-10/11/12/16: line 10/11 drift, missing line 10 amount diff, CeilingComparison recompute/CAD, MissingRuleCitation=None.
    let d_extra = render_form6_p700(&RenderRequest {
        spec: Some(&spec), concept_map: &map, rules: &rules, selections: &sels,
        sender: &Label::public(), view_context: &reader.context(), audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(), wording_lint: &lint,
        extra: CrossScheduleInputs {
            line11_barrels: Some(1000),
            cer_annual_barrels: Some(900),
            expected_amounts: BTreeMap::from([("10".into(), Money::new(Ccy::Usd, 999))]),
            expected_concepts: BTreeMap::from([("11".into(), "{https://example.invalid/ferc}Other".into())]),
            ceiling: Some(CeilingComparison {
                proposed_rate_minor: Money::new(Ccy::Usd, 500),
                ceiling_rate_minor: Money::new(Ccy::Usd, 400),
                within_ceiling: true, // spoofed! must be recomputed to false
            }),
            pct: Some(PctInput {
                proposed_increase_pp: Rational::from_integer(5),
                prior_year_minus_2_cos: None,
                prior_year_minus_1_cos: Some(Money::new(Ccy::Usd, 100)),
            }),
            ..CrossScheduleInputs::default()
        },
    }).unwrap();
    assert!(!d_extra.ceiling_comparison.unwrap().within_ceiling);
    assert!(d_extra.diffs.iter().any(|d| d.line == "10" && d.observed == "missing"));
    assert!(d_extra.diffs.iter().any(|d| d.line == "11" && d.field == "concept"));
    assert!(d_extra.diffs.iter().any(|d| d.line == "11" && d.field == "cer_line11_1pct"));
    assert_eq!(
        d_extra.edit_checks.iter().find(|e| e.id.starts_with("edc_pct_screen_")).unwrap().outcome,
        EditCheckOutcome::SkippedMissingInput
    );
    assert_eq!(StampError::MissingRuleCitation("g-file-3").refusal_code(), None);
}
