//! Synthetic source-owner handoffs through real FilingFact/FilingHistory and
//! MovementCeiling APIs. These are specification regressions, not captured
//! official Page 700 rows, independent row oracles or production qualification.
use crate::movement_common as movement;
use fpline_claim::*;
use fpline_money::{Ccy, Money};
use fpline_tariff::*;
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::WorldId;
use std::collections::{BTreeMap, BTreeSet};

pub fn annual_period(year: i32) -> TimeInterval {
    let endpoint = |year| Instant::from_utc(CivilDate::new(year, 1, 1).unwrap(), 0, 0, 0).unwrap();
    TimeInterval::new(endpoint(year), endpoint(year + 1)).unwrap()
}
pub fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: movement::world(), context: movement::scope("synthetic-pct-context"),
        principal: movement::scope("original-filing-decider"),
        observation_policy: movement::digest("synthetic PCT observation policy"),
    }
}
pub fn extraction() -> FilingExtraction {
    FilingExtraction { parser: movement::scope("synthetic-form6-parser"),
        parser_version: movement::scope("page700-line9-v1") }
}
pub fn line9_cell(year: i32) -> FilingCell {
    FilingCell {
        respondent: FilingRespondent::Cid(movement::scope("C001060")),
        form: FilingForm::Form6, period: FilingPeriod::Duration(annual_period(year)),
        locator: FilingLocator::PageLine { page: "700".into(), line: "9".into(),
            column: Some("current-year".into()) },
    }
}
pub fn restrictions() -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::default() }
}
fn money_token(minor: i128) -> String {
    let magnitude = minor.unsigned_abs();
    format!("{}{}.{:02}", if minor < 0 { "-" } else { "" }, magnitude / 100, magnitude % 100)
}
#[derive(Clone)]
pub struct FiledCostSpec {
    pub cell: FilingCell,
    pub value: FilingValue,
    pub raw_token: String,
    pub extraction: FilingExtraction,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub restrictions: SourceRestrictions,
    pub source: SourceSha256,
    pub publication: Instant,
    pub admission: FilingAdmission,
}
pub fn filed_cost(year: i32, minor: i128) -> FiledCostSpec {
    let publication = movement::due().checked_add_seconds(-60 * movement::DAY).unwrap();
    let mut admission = movement::admitted(10);
    admission.ordinal = u32::try_from(year).unwrap();
    admission.available_to_decider = AvailabilityTime::at(publication.checked_add_seconds(1).unwrap());
    admission.witness = movement::digest(&format!("synthetic line9 admission {year}"));
    FiledCostSpec {
        cell: line9_cell(year), value: FilingValue::money(Money::new(Ccy::Usd, minor)),
        raw_token: money_token(minor), extraction: extraction(), scope: decision_scope(),
        cut: movement::cut(), policy: FilingVintagePolicy::LatestAsKnownAt(movement::cut().at()),
        restrictions: restrictions(), source: movement::source(), publication, admission,
    }
}
fn filing_version(input: &FiledCostSpec, vintage: FilingVintage, suffix: &str) -> AdmittedFilingFact {
    let FilingRespondent::Cid(cid) = &input.cell.respondent else {
        panic!("synthetic fixture requires a CID respondent");
    };
    let FilingPeriod::Duration(period) = input.cell.period else {
        panic!("synthetic fixture requires an annual duration");
    };
    let identity = movement::scope(&format!("synthetic-line9-{cid}-{suffix}"));
    let act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: movement::scope("synthetic-filer"), role: movement::scope("filing-officer"),
        world: input.scope.world.clone(), at: input.publication,
        receipt: movement::digest(&format!("synthetic line9 issuer {identity}")),
        origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(input.publication)).unwrap();
    let filing = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(cid.clone()),
        instrument: LegalInstrument { identity: identity.clone(), version: movement::scope(suffix),
            locator: format!("synthetic/{identity}/page700/line9") },
        act, payload: LegalPayload::clause("synthetic Page 700 source".into(), input.source).unwrap(),
        time: LegalTime::new(SupportedTime::at(input.publication), period,
            AvailabilityTime::at(input.publication),
            TimeEvidence::new(TimeSource::Filing, input.publication, Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([input.source]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(input.source), input.restrictions.clone())]),
        confidentiality: input.restrictions.label.clone(), rights: input.restrictions.rights.clone(),
        existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let fact = FilingFact::from_admitted_act(FilingFactSpec {
        key: FilingKey { cell: input.cell.clone(), vintage }, world: input.scope.world.clone(),
        filing_id: identity, value: input.value.clone(), publication_time: AvailabilityTime::at(input.publication),
        raw_token: input.raw_token.clone(), source_sha256: input.source,
        extraction: input.extraction.clone(), confidentiality: input.restrictions.label.clone(),
        rights: input.restrictions.rights.clone(), existence: Existence::ContentOnly,
    }, &filing, &input.restrictions, &Label::public()).unwrap();
    let mut admission = input.admission.clone();
    admission.restrictions = input.restrictions.clone();
    AdmittedFilingFact { fact, admission, public_proof: None }
}
fn query(input: &FiledCostSpec) -> FilingQuery {
    FilingQuery { cell: input.cell.clone(), policy: Some(input.policy.clone()),
        cut: input.cut.clone(), parser: input.extraction.clone(),
        mode: FilingReadMode::Operational, require_fact: None }
}
pub fn select_cost(input: &FiledCostSpec, reader: &movement::Disclosure) -> FilingSelection {
    let version = filing_version(input, FilingVintage::OriginallyFiled, "original");
    let history = FilingHistory::from_admitted(input.scope.clone(), vec![version], vec![], vec![]).unwrap();
    movement::visible(history.project(&query(input), &reader.context()).unwrap()).unwrap()
}
/// A licensed predecessor is material to choosing the public winning amendment.
/// The old source cannot disappear from a downstream screen's current grant check.
pub fn select_revised_cost(
    year: i32, minor: i128, predecessor_rights: SourceRights, reader: &movement::Disclosure,
) -> FilingSelection {
    let mut original = filed_cost(year, minor - 1);
    original.restrictions.rights = RightsManifest::new([predecessor_rights]).unwrap();
    let first = filing_version(&original, FilingVintage::OriginallyFiled, "original");
    let mut replacement = filed_cost(year, minor);
    replacement.source = SourceSha256::parse_hex(
        "88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589").unwrap();
    replacement.publication = original.publication.checked_add_seconds(100).unwrap();
    replacement.admission.sequence = 11;
    replacement.admission.available_to_decider =
        AvailabilityTime::at(replacement.publication.checked_add_seconds(1).unwrap());
    replacement.admission.witness = movement::digest("synthetic line9 replacement admission");
    let second = filing_version(&replacement, FilingVintage::Resubmitted(1), "resubmitted1");
    let mut revision_admission = replacement.admission.clone();
    revision_admission.sequence = 12;
    revision_admission.witness = movement::digest("synthetic line9 revision admission");
    let revision = FilingRevision {
        predecessor: first.fact.id().clone(), successor: second.fact.id().clone(),
        source_sha256: replacement.source, admission: revision_admission, public_proof: None,
    };
    let history = FilingHistory::from_admitted(replacement.scope.clone(),
        vec![first, second], vec![revision], vec![]).unwrap();
    movement::visible(history.project(&query(&replacement), &reader.context()).unwrap()).unwrap()
}
pub fn cost_rules() -> PctCostRules {
    PctCostRules::from_admitted(PctCostRulesSpec {
        rules_version: movement::scope("pct-v1"),
        mapping_digest: movement::digest("synthetic admitted Page700 line9 meaning"),
        scope: decision_scope(), cut: movement::cut(),
        vintage_policy: FilingVintagePolicy::LatestAsKnownAt(movement::cut().at()),
        respondent: FilingRespondent::Cid(movement::scope("C001060")),
        index_year: movement::YEAR, reporting_utc_offset_seconds: 0,
        earlier: PctCostBinding { cell: line9_cell(movement::YEAR - 2), extraction: extraction() },
        later: PctCostBinding { cell: line9_cell(movement::YEAR - 1), extraction: extraction() },
        admission: movement::admitted(20),
    }).unwrap()
}
pub struct Fixture {
    pub request: PctRequest,
    pub reader: movement::Disclosure,
}
pub fn fixture(earlier_minor: i128, later_minor: i128) -> Fixture {
    let mut source = movement::fixture();
    movement::set_index_amounts(&mut source, 20_000, 10_000, 1_000_000);
    movement::set_proposed(&mut source, 11_000, movement::due());
    from_movement(source, earlier_minor, later_minor)
}
pub fn from_movement(source: movement::Fixture, earlier_minor: i128, later_minor: i128) -> Fixture {
    let earlier = select_cost(&filed_cost(movement::YEAR - 2, earlier_minor), &source.reader);
    let later = select_cost(&filed_cost(movement::YEAR - 1, later_minor), &source.reader);
    let request = PctRequest { movement: movement::assess(&source), cost_rules: cost_rules(),
        earlier: Some(earlier), later: Some(later), sender: Label::public() };
    Fixture { request, reader: source.reader }
}
pub fn assess(fixture: &Fixture) -> PctScreen {
    movement::visible(screen_pct(&fixture.request, &fixture.reader.context()).unwrap()).unwrap()
}
pub fn view(fixture: &Fixture) -> PctScreenView {
    movement::visible(assess(fixture).project(&fixture.reader.context()).unwrap()).unwrap()
}
pub fn error(fixture: &Fixture) -> PctError {
    match movement::visible(screen_pct(&fixture.request, &fixture.reader.context()).unwrap()) {
        Ok(_) => panic!("expected a typed PCT refusal"),
        Err(error) => error,
    }
}
pub fn reader_with(
    world: WorldId, sources: &[SourceRights], extra_compartments: &Label,
) -> movement::Disclosure {
    let principal = movement::scope("movement-reviewer");
    let purpose = movement::scope("tariff-movement-review");
    let viewer = ViewerContext::from_resolved(world.clone(), Recipient::Principal(principal.clone()),
        purpose.clone(), movement::cut().at());
    let mut usage = DisclosureUse { venue: DisclosureVenue::Internal(movement::scope("movement-review")),
        form: DisclosureForm::TypedValue, sources: BTreeMap::new() };
    let validity = TimeInterval::new(Instant::from_unix_seconds(0),
        Instant::from_unix_seconds(4_000_000_000)).unwrap();
    let entitlements = vec![EntitlementGrant {
        id: movement::scope("pct-internal-and-source"), principal, world: world.clone(),
        compartments: Label::new([Restriction::Internal]).unwrap().join(extra_compartments).unwrap(),
        purposes: BTreeSet::from([purpose]), access: EntitlementAccess::Content, validity,
    }];
    let grants = sources.iter().enumerate().map(|(index, source)| {
        usage.sources.insert(*source, SourceUse::default());
        RightsGrant {
            id: movement::scope(&format!("pct-source-{index}")), source: *source, world: world.clone(),
            recipients: BTreeSet::from([viewer.recipient().clone()]),
            purposes: BTreeSet::from([viewer.purpose().clone()]),
            venues: BTreeSet::from([usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue]), fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity,
        }
    }).collect();
    let policy = DisclosurePolicy::new(1, vec![(world, Label::public())], entitlements, grants).unwrap();
    movement::Disclosure { viewer, policy, usage }
}
