#![allow(dead_code)]
//! Synthetic admitted source handoffs. These exercise actual FilingFact,
//! FilingHistory and COS code; they are not captured official filing oracles.
use fpline_claim::*;
use fpline_cos::*;
use fpline_money::{Ccy, Money};
use fpline_time::{AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{Digest, RuntimeId, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

pub const MINOR: [i128; 7] = [1_000, 2_000, 300, -200, 3_000, 400, 6_600];
pub const PUBLICATION: i64 = 1_780_000_000;
pub const CUT: i64 = 1_790_000_000;

pub fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
pub fn digest(value: &str) -> Digest { hash(value.as_bytes()) }
pub const fn time(value: i64) -> Instant { Instant::from_unix_seconds(value) }
pub fn interval(from: i64, to: i64) -> TimeInterval { TimeInterval::new(time(from), time(to)).unwrap() }
pub fn world() -> WorldId { WorldId::parse("shp.cosfixture").unwrap() }
pub fn rights() -> RightsManifest { RightsManifest::new([]).unwrap() }
pub fn restrictions() -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: rights() }
}
pub fn source() -> SourceSha256 {
    // A synthetic source-owner reference, not an independently captured filing.
    SourceSha256::parse_hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap()
}
pub fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope { world: world(), context: scope("synthetic-filing-context"),
        principal: scope("original-decider"), observation_policy: digest("synthetic observation policy") }
}
pub fn cut() -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_cos").unwrap(), 10, time(CUT)).unwrap()
}
pub fn admission(sequence: u64, ordinal: u32) -> FilingAdmission {
    FilingAdmission { sequence, ordinal, available_to_decider: AvailabilityTime::at(time(PUBLICATION + 1)),
        witness: digest(&format!("synthetic admission {sequence}/{ordinal}")), restrictions: restrictions() }
}
pub fn parser() -> FilingExtraction {
    FilingExtraction { parser: scope("synthetic-parser"), parser_version: scope("p700-v1") }
}

pub struct Disclosure {
    pub viewer: ViewerContext,
    pub policy: DisclosurePolicy,
    pub usage: DisclosureUse,
}
impl Disclosure {
    pub fn context(&self) -> ViewContext<'_> {
        ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage }
    }
}
pub fn disclosure() -> Disclosure {
    let principal = scope("reviewer");
    let purpose = scope("cos-review");
    Disclosure {
        viewer: ViewerContext::from_resolved(world(), Recipient::Principal(principal.clone()), purpose.clone(), time(CUT)),
        policy: DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![EntitlementGrant {
            id: scope("internal-grant"), principal, world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([purpose]), access: EntitlementAccess::Content,
            validity: interval(0, 4_000_000_000),
        }], vec![]).unwrap(),
        usage: DisclosureUse { venue: DisclosureVenue::Internal(scope("review")),
            form: DisclosureForm::TypedValue, sources: BTreeMap::new() },
    }
}

pub struct Fixture {
    pub rules: Page700Rules,
    pub selections: Vec<FilingSelection>,
    pub reader: Disclosure,
    pub versions: Vec<AdmittedFilingFact>,
}
pub fn fixture() -> Fixture { fixture_for("C000001", 2025, MINOR) }
pub fn fixture_for(cid: &str, year: i32, minor: [i128; 7]) -> Fixture {
    fixture_with(cid, year, minor, |_, _, _| {})
}
pub fn fixture_with(
    cid: &str, year: i32, minor: [i128; 7],
    mut change: impl FnMut(Page700Line, &mut FilingFactSpec, &mut FilingAdmission),
) -> Fixture {
    let period = annual_period(year, 0).unwrap();
    let issuer = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-filer"), role: scope("filing-officer"), world: world(),
        at: time(PUBLICATION), receipt: digest("synthetic issuer act"), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(time(PUBLICATION))).unwrap();
    let instrument = scope(&format!("synthetic-{cid}-{year}"));
    let act = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(scope(cid)),
        instrument: LegalInstrument { identity: instrument.clone(), version: scope("original"),
            locator: "synthetic issuer filing".into() },
        act: issuer, payload: LegalPayload::clause("synthetic filing bytes".into(), source()).unwrap(),
        time: LegalTime::new(SupportedTime::at(time(PUBLICATION)), period,
            AvailabilityTime::at(time(PUBLICATION)),
            TimeEvidence::new(TimeSource::Filing, time(PUBLICATION), Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([source()]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(source()), restrictions())]),
        confidentiality: Label::public(), rights: rights(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let mut bindings = Vec::new();
    let mut versions = Vec::new();
    let mut queries = Vec::new();
    for (index, line) in Page700Line::ALL.into_iter().enumerate() {
        let cell = FilingCell {
            respondent: FilingRespondent::Cid(scope(cid)), form: FilingForm::Form6,
            period: FilingPeriod::Duration(period),
            locator: FilingLocator::PageLine { page: "700".into(), line: line.printed_line().into(),
                column: Some("current-year".into()) },
        };
        bindings.push(Page700Binding { line, cell: cell.clone(), extraction: parser() });
        let amount = Money::new(Ccy::Usd, minor[index]);
        let magnitude = amount.minor().unsigned_abs();
        let raw_token = format!("{}{}.{:02}", if amount.minor() < 0 { "-" } else { "" },
            magnitude / 100, magnitude % 100);
        let mut spec = FilingFactSpec {
            key: FilingKey { cell, vintage: FilingVintage::OriginallyFiled }, world: world(),
            filing_id: instrument.clone(), value: FilingValue::money(amount),
            publication_time: AvailabilityTime::at(time(PUBLICATION)), raw_token,
            source_sha256: source(), extraction: parser(), confidentiality: Label::public(),
            rights: rights(), existence: Existence::ContentOnly,
        };
        let mut admitted = admission(1, u32::try_from(index).unwrap());
        change(line, &mut spec, &mut admitted);
        queries.push(FilingQuery { cell: spec.key.cell.clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(CUT))), cut: cut(),
            parser: spec.extraction.clone(), mode: FilingReadMode::Operational, require_fact: None });
        let fact = FilingFact::from_admitted_act(spec, &act, &restrictions(), &Label::public()).unwrap();
        versions.push(AdmittedFilingFact { fact, admission: admitted, public_proof: None });
    }
    let history = FilingHistory::from_admitted(decision_scope(), versions.clone(), vec![], vec![]).unwrap();
    let reader = disclosure();
    let selections = queries.iter().map(|query|
        visible(history.project(query, &reader.context()).unwrap()).unwrap()).collect();
    let rules = Page700Rules::from_admitted(Page700RulesSpec {
        rules_version: scope("p700-v1"), construction: scope("signed-filed-components"),
        mapping_digest: digest("synthetic independently supplied Page 700 interpretation"),
        scope: decision_scope(), cut: cut(), vintage_policy: FilingVintagePolicy::LatestAsKnownAt(time(CUT)),
        respondent: FilingRespondent::Cid(scope(cid)), calendar_year: year, reporting_utc_offset_seconds: 0,
        admission: admission(2, 0), bindings, blank_zero_rules: vec![],
    }).unwrap();
    Fixture { rules, selections, reader, versions }
}

/// One real, cell-scoped history amendment changes only the filed return.
/// Unchanged cells retain their original issuer vintages at the same cut.
pub fn partial_amendment_fixture() -> Fixture {
    let mut f = fixture();
    let published = PUBLICATION + 100;
    let amendment_source = SourceSha256::parse_hex(
        "88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589").unwrap();
    let issuer = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-filer"), role: scope("filing-officer"), world: world(),
        at: time(published), receipt: digest("synthetic amended issuer act"), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(time(published))).unwrap();
    let instrument = scope("synthetic-C000001-2025-amended");
    let act = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(scope("C000001")),
        instrument: LegalInstrument { identity: instrument.clone(), version: scope("resubmitted1"),
            locator: "synthetic partial amendment".into() },
        act: issuer, payload: LegalPayload::clause("synthetic amended filing".into(), amendment_source).unwrap(),
        time: LegalTime::new(SupportedTime::at(time(published)), f.rules.period(),
            AvailabilityTime::at(time(published)),
            TimeEvidence::new(TimeSource::Filing, time(published), Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([amendment_source]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(amendment_source), restrictions())]),
        confidentiality: Label::public(), rights: rights(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let replacement = FilingFact::from_admitted_act(FilingFactSpec {
        key: FilingKey { cell: f.selections[4].fact().key().cell.clone(), vintage: FilingVintage::Resubmitted(1) },
        world: world(), filing_id: instrument, value: FilingValue::money(Money::new(Ccy::Usd, 3100)),
        publication_time: AvailabilityTime::at(time(published)), raw_token: "31.00".into(),
        source_sha256: amendment_source, extraction: parser(), confidentiality: Label::public(),
        rights: rights(), existence: Existence::ContentOnly,
    }, &act, &restrictions(), &Label::public()).unwrap();
    let mut replacement_admission = admission(3, 0);
    replacement_admission.available_to_decider = AvailabilityTime::at(time(published + 1));
    let mut revision_admission = admission(4, 0);
    revision_admission.available_to_decider = AvailabilityTime::at(time(published + 1));
    let revision = FilingRevision {
        predecessor: f.versions[4].fact.id().clone(), successor: replacement.id().clone(),
        source_sha256: amendment_source, admission: revision_admission, public_proof: None,
    };
    f.versions.push(AdmittedFilingFact { fact: replacement,
        admission: replacement_admission, public_proof: None });
    let history = FilingHistory::from_admitted(decision_scope(), f.versions.clone(), vec![revision], vec![]).unwrap();
    f.selections = f.rules.spec().bindings.iter().map(|binding| {
        let query = FilingQuery { cell: binding.cell.clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(CUT))), cut: cut(),
            parser: parser(), mode: FilingReadMode::Operational, require_fact: None };
        visible(history.project(&query, &f.reader.context()).unwrap()).unwrap()
    }).collect();
    f
}

pub fn visible<T: std::fmt::Debug, E: std::fmt::Debug>(
    result: Projected<Result<T, E>>,
) -> Result<T, E> {
    match result {
        Projected::Visible(value) => value,
        other => panic!("expected visible result, got {other:?}"),
    }
}
pub fn calculate_fixture(f: &Fixture) -> Result<CostOfService, CosError> {
    visible(cos(&f.rules, &f.selections, &Label::public(), &f.reader.context()).unwrap())
}
pub fn view(f: &Fixture, value: &CostOfService) -> CostOfServiceView {
    visible(value.project(&f.reader.context()).unwrap()).unwrap()
}
