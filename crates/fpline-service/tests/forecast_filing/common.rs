//! Synthetic annual and quarterly filings through the actual XBRL admission path.
//! The values, source ownership and log keys are regression fixtures, not live evidence.

#[path = "../filing_batch_common/mod.rs"]
mod base;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, Ordering}},
};

use fpline_claim::*;
use fpline_core::{BasisId, Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_filing::{
    admission::{AdmittedExtraction, FilingAdmissionContext, admit_xbrl_observation},
    extract::{ExtractionRequest, extract_xbrl},
    mapping::{ConceptMap, MemberRole},
};
use fpline_service::{
    CallerSurface, FilingForecastMeasure, FilingForecastObservation, FilingForecastSource, FilingForecastTarget, FilingSupport,
    FilingReadConfig, FilingReader, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential, clock::RecordClock,
    filing_store::{FilingAvailabilityEvidence, RetainedFilingSource, XbrlBatchWrite},
};
use fpline_time::{AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisRow, BtuDef, LiqBasis, Rational, Registry, Source, Unit};
use fpline_xbrl::taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256,
};
use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};

use super::{ISSUE, LOG, QUESTION, Registered, call, hex, log, signed_receipt, source_request};
use base::{at, digest, id, sha, world};

const ENTRY: &str = "https://example.invalid/forecast-filings.xsd";
const NS: &str = "urn:synthetic:forecast-filings";
const ANNUAL_END: i64 = 1_767_225_600;
const Q1_END: i64 = 1_743_465_600;

#[derive(Clone, Copy)]
enum ValueUnit { Usd, BarrelMile, Dth }

struct Cell {
    name: &'static str,
    line: &'static str,
    token: &'static str,
    unit: ValueUnit,
}

const OIL: &[Cell] = &[
    Cell { name: "Cos", line: "9", token: "66", unit: ValueUnit::Usd },
    Cell { name: "Revenue", line: "10", token: "1234.56", unit: ValueUnit::Usd },
    Cell { name: "BarrelMiles", line: "12", token: "3456.75", unit: ValueUnit::BarrelMile },
];
// Synthetic coordinate in this fixture's own map, never a production default.
const OIL_Q1: &[Cell] = &[
    Cell { name: "OperatingRevenue", line: "1", token: "277.21", unit: ValueUnit::Usd },
];
const GAS: &[Cell] = &[
    Cell { name: "Receipts", line: "16", token: "1000", unit: ValueUnit::Dth },
    Cell { name: "Fuel", line: "28", token: "87.125", unit: ValueUnit::Dth },
    Cell { name: "Deliveries", line: "30", token: "900", unit: ValueUnit::Dth },
    Cell { name: "FiledLauf", line: "32", token: "-3.5", unit: ValueUnit::Dth },
];

fn is_gas(measure: FilingForecastMeasure) -> bool {
    matches!(measure, FilingForecastMeasure::Page520Fuel | FilingForecastMeasure::Page520FiledLauf)
}
fn cells(measure: FilingForecastMeasure) -> &'static [Cell] {
    if is_gas(measure) { GAS } else if measure == FilingForecastMeasure::OperatingRevenue { OIL_Q1 } else { OIL }
}
fn selected_name(measure: FilingForecastMeasure) -> &'static str {
    match measure {
        FilingForecastMeasure::OperatingRevenue => "OperatingRevenue",
        FilingForecastMeasure::Page700Cos => "Cos",
        FilingForecastMeasure::Page700Revenue => "Revenue",
        FilingForecastMeasure::Page700BarrelMiles => "BarrelMiles",
        FilingForecastMeasure::Page520Fuel => "Fuel",
        FilingForecastMeasure::Page520FiledLauf => "FiledLauf",
    }
}

pub fn qname(name: &str) -> FilingQName {
    FilingQName { namespace: NS.into(), local_name: name.into() }
}
pub fn dimensions(member: &str) -> BTreeMap<FilingQName, FilingDimensionValue> {
    BTreeMap::from([(qname("SystemAxis"), FilingDimensionValue::Explicit(qname(member)))])
}

fn energy_basis() -> BasisRow {
    BasisRow::new(BasisId::parse("BTU-IT").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        Source::new("synthetic forecast energy basis", digest("synthetic forecast energy basis")).unwrap(),
    ).unwrap()
}
pub fn alternate_energy_basis() -> BasisRow {
    BasisRow::new(BasisId::parse("BTU-FORECAST-THERMO").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::Thermochemical,
            joules_per_btu: Rational::new(105_435, 100).unwrap() },
        Source::new("synthetic alternate energy basis", digest("synthetic alternate energy basis")).unwrap(),
    ).unwrap()
}
fn distance_basis() -> BasisRow {
    BasisRow::new(BasisId::parse("BASE-FORECAST-BARREL-MILE").unwrap(), Unit::BarrelMile,
        BasisDefinition::VolumeDistance(LiqBasis::Gsv60F),
        Source::new("synthetic forecast volume-distance basis", digest("synthetic forecast volume-distance basis")).unwrap(),
    ).unwrap()
}
pub fn changed_basis_source(basis: &BasisRow) -> BasisRow {
    BasisRow::new(basis.id().clone(), basis.unit(), basis.definition().clone(),
        Source::new("changed basis owner interpretation", digest("changed basis owner interpretation")).unwrap(),
    ).unwrap()
}
fn registry() -> Registry {
    Registry::new([energy_basis(), alternate_energy_basis(), distance_basis()], []).unwrap()
}

fn source(measure: FilingForecastMeasure, quarterly: bool) -> String {
    let dimension = if is_gas(measure) {
        "<xbrli:segment><xbrldi:explicitMember dimension=\"t:SystemAxis\">t:Main</xbrldi:explicitMember></xbrli:segment>"
    } else { "" };
    let mut xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="{NS}" xmlns:iso="http://www.xbrl.org/2003/iso4217">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier>{dimension}</xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>
<xbrli:unit id="distance"><xbrli:measure>t:BblMile</xbrli:measure></xbrli:unit>
<xbrli:unit id="energy"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit>
"#);
    if quarterly { xml = xml.replace("2025-12-31", "2025-03-31"); }
    for cell in cells(measure) {
        let unit = match cell.unit { ValueUnit::Usd => "usd", ValueUnit::BarrelMile => "distance", ValueUnit::Dth => "energy" };
        xml.push_str(&format!("<t:{} contextRef=\"c\" unitRef=\"{unit}\" decimals=\"INF\">{}</t:{}>\n",
            cell.name, cell.token, cell.name));
    }
    xml.push_str("</xbrli:xbrl>");
    xml
}

fn request(measure: FilingForecastMeasure, quarterly: bool) -> ExtractionRequest {
    let mut request = base::request();
    if quarterly {
        request.form = if is_gas(measure) { FilingForm::Form3Q } else { FilingForm::Form6Q };
        let date = |value: &str| PeriodDate { kind: PeriodDateKind::Date, lexical: value.into() };
        request.periods.insert("current".into(), XbrlPeriod::Duration {
            start: date("2025-01-01"), end: date("2025-03-31"),
        });
    } else {
        request.form = if is_gas(measure) { FilingForm::Form2 } else { FilingForm::Form6 };
    }
    request
}

fn handoff(measure: FilingForecastMeasure, bytes: &[u8], restrictions: SourceRestrictions, end: i64)
    -> (FilingAdmissionContext, LegalFact) {
    let raw = sha(bytes);
    let filing_id = id("synthetic-forecast-filing");
    let act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("C001060"), role: id("synthetic-filer"), world: world(), at: at(-20),
        receipt: digest("synthetic forecast filing issuer act"), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(at(-20))).unwrap();
    let legal = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(id("C001060")),
        instrument: LegalInstrument { identity: filing_id.clone(), version: id("v1"),
            locator: "synthetic forecast filing source".into() },
        act, payload: LegalPayload::clause(if end == ANNUAL_END {
            "synthetic annual filing act"
        } else { "synthetic quarterly filing act" }.into(), raw).unwrap(),
        time: LegalTime::new(SupportedTime::at(at(-20)), TimeInterval::new(
            Instant::from_unix_seconds(1_735_689_600), Instant::from_unix_seconds(end),
        ).unwrap(), AvailabilityTime::at(at(-15)),
            TimeEvidence::new(TimeSource::Filing, at(-10), Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None,
        jurisdiction: if is_gas(measure) { Jurisdiction::Nga4 } else { Jurisdiction::Ica },
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([raw]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(raw), restrictions)]),
        confidentiality: Label::public(), rights: RightsManifest::default(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    (FilingAdmissionContext { world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(-15)), confidentiality: Label::public(),
        rights: RightsManifest::default(), existence: Existence::ContentOnly }, legal)
}

fn with_parser<T>(measure: FilingForecastMeasure, quarterly: bool, run: impl FnOnce(&TaxonomySet<'_>, &ConceptMap) -> T) -> T {
    let mut schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NS}">"#);
    for cell in cells(measure) {
        let kind = match cell.unit { ValueUnit::Usd => "monetaryItemType", _ => "decimalItemType" };
        schema.push_str(&format!(r#"<xs:element name="{}" type="xbrli:{kind}" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#, cell.name));
    }
    for name in ["SystemAxis", "Main"] {
        schema.push_str(&format!(r#"<xs:element name="{name}" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#));
    }
    schema.push_str("</xs:schema>");
    let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic-forecast-filings", version: "1",
        entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let mut mapping = format!(r#"schema_version = 1
id = "synthetic-forecast-filings-map"
package_id = "synthetic-forecast-filings"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
    let (form, page) = match (is_gas(measure), quarterly) {
        (true, false) => ("2", "520"), (false, false) => ("6", "700"),
        (true, true) => ("3Q", "520"), (false, true) => ("6Q", "910"),
    };
    let dimensions = if is_gas(measure) {
        format!(r#"[{{ axis = "{{{NS}}}SystemAxis", container = "segment", member = "{{{NS}}}Main" }}]"#)
    } else { "[]".into() };
    for cell in cells(measure) {
        let (kind, unit) = match cell.unit {
            ValueUnit::Usd => ("monetaryItemType", r#"{ measures = ["{http://www.xbrl.org/2003/iso4217}USD"], output = "USD", currency = "USD" }"#.to_owned()),
            ValueUnit::BarrelMile => ("decimalItemType", format!(r#"{{ measures = ["{{{NS}}}BblMile"], output = "bbl-mi", basis = "BASE-FORECAST-BARREL-MILE" }}"#)),
            ValueUnit::Dth => ("decimalItemType", format!(r#"{{ measures = ["{{{NS}}}Dth"], output = "Dth", basis = "BTU-IT" }}"#)),
        };
        mapping.push_str(&format!(r#"
[[concepts]]
id = "{}"
form = "{form}"
page = "{page}"
line = "{}"
column = "current"
period = "current"
required = true
collected = true
concept = "{{{NS}}}{}"
declared_type = "{{http://www.xbrl.org/2003/instance}}{kind}"
transform = "decimal"
unit = {unit}
dimensions = {dimensions}
role = "reported"
authority = "synthetic:reviewed-forecast-map"
"#, cell.name, cell.line, cell.name));
    }
    let mapping = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
    run(&taxonomy, &mapping)
}

fn visible<T: std::fmt::Debug>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, other => panic!("visible synthetic source required: {other:?}") }
}
fn scope() -> FilingDecisionScope {
    FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: digest("synthetic forecast filing original-decider policy") }
}
#[derive(Clone)]
struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Ntp, at(self.0.load(Ordering::SeqCst)), Some(0)).map_err(|e| e.to_string())
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [93; 32], None,
        Box::new(clock.clone())).unwrap()
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead,
    ]), CallerSurface::Service, "fplined", 501)
}
fn read_config(fixture: &base::Fixture, source: FilingForecastSource) -> Result<FilingReadConfig, &'static str> {
    let mut usage = fixture.usage.clone();
    usage.form = DisclosureForm::TypedValue;
    FilingReadConfig::new(registry(), fixture.disclosure.clone(), BTreeMap::from([
        (id("reader"), FilingReader { scope: source.scope.clone(), purpose: id("analysis"), usage }),
    ]))?.with_forecast_filing_sources(vec![source])
}

pub struct MetricRig {
    pub node: ServiceNode,
    pub credential: SessionCredential,
    pub xml: String,
    dir: PathBuf,
    fixture: base::Fixture,
    clock: Clock,
    raw_source: Digest,
    filing_anchor: String,
}

impl MetricRig {
    pub fn prepare(measure: FilingForecastMeasure) -> (Self, Registered) {
        Self::prepare_with(measure, measure, |_| {})
    }

    /// The selector is frozen before the source is captured. Negative tests use
    /// a genuinely different declared target, not a post-registration edit.
    pub fn prepare_with(measure: FilingForecastMeasure, law_measure: FilingForecastMeasure,
        edit_source: impl FnOnce(&mut FilingForecastSource)) -> (Self, Registered) {
        Self::prepare_period(measure, law_measure, None, edit_source)
    }

    pub fn prepare_period(measure: FilingForecastMeasure, law_measure: FilingForecastMeasure,
        support: Option<FilingSupport>, edit_source: impl FnOnce(&mut FilingForecastSource)) -> (Self, Registered) {
        let quarterly = support.is_some_and(|value| value != FilingSupport::Annual);
        let end = if quarterly { Q1_END } else { ANNUAL_END };
        let xml = source(measure, quarterly);
        let mut fixture = base::fixture(xml.as_bytes());
        let raw_rights = fixture.sources[0].rights();
        let restrictions = SourceRestrictions { label: Label::public(), rights: fixture.request_spec.material_rights.clone() };
        let (admission, act) = handoff(measure, xml.as_bytes(), restrictions.clone(), end);
        let (rows, mapping_source): (Vec<(&str, AdmittedExtraction)>, Digest) = with_parser(measure, quarterly, |taxonomy, mapping| {
            let extracted = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, mapping, &request(measure, quarterly)).unwrap();
            let rows = cells(measure).iter().map(|cell| (cell.name, admit_xbrl_observation(
                &extracted, cell.name, 0, &base::respondent(), &admission, base::convention(),
                &registry(), &act, &restrictions, &Label::public(),
            ).unwrap())).collect();
            (rows, Digest::from_bytes(mapping.sha256()))
        });
        let mut objects: BTreeSet<_> = rows.iter().map(|(_, row)| row.fact().digest()).collect();
        objects.insert(act.id().digest());
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        let mut mapping_rights = raw_rights.clone();
        mapping_rights.source = mapping_source;
        let mut mapping_use = fixture.usage.sources[&raw_rights].clone();
        mapping_use.byte_objects = BTreeSet::from([mapping_source]);
        mapping_use.reconstruction_inputs.clear();
        mapping_use.conditions.clear();
        fixture.usage.sources.insert(mapping_rights.clone(), mapping_use);
        let mut mapping_grant = fixture.current_rights[0].clone();
        mapping_grant.id = id("synthetic.forecast.mapping.right");
        mapping_grant.source = mapping_rights;
        mapping_grant.byte_objects = BTreeSet::from([mapping_source]);
        mapping_grant.reconstruction_inputs.clear();
        mapping_grant.required_conditions.clear();
        fixture.current_rights.push(mapping_grant);
        fixture.entitlements.push(EntitlementGrant {
            id: id("synthetic-forecast-filing-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
            validity: base::source_common::validity(),
        });
        fixture.refresh_disclosure(1);
        fixture.usage.form = DisclosureForm::TypedValue;
        let row = &rows.iter().find(|(name, _)| *name == selected_name(measure)).unwrap().1;
        let fact = visible(row.fact().project(&fixture.context()).unwrap()).unwrap();
        let basis = match measure {
            FilingForecastMeasure::Page700Cos | FilingForecastMeasure::Page700Revenue |
            FilingForecastMeasure::OperatingRevenue => None,
            FilingForecastMeasure::Page700BarrelMiles => Some(distance_basis()),
            FilingForecastMeasure::Page520Fuel | FilingForecastMeasure::Page520FiledLauf => Some(energy_basis()),
        };
        let clock = Clock(Arc::new(AtomicI64::new(ISSUE)));
        let dir = base::scratch("forecast-filing-metrics");
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        let policy = log(&mut node);
        let mut selected = FilingForecastSource {
            scope: scope(), question_id: QUESTION.into(),
            source_locator: format!("ferc:ecollection:C001060:{}:2025", measure.quantity()),
            respondent_id: id("C001060"), target_start_unix_secs: 1_735_689_600,
            target_end_unix_secs: end, parser: fact.extraction().clone(),
            mapping_sha256: sha_from_digest(mapping_source), column: "current".into(),
            member_role: MemberRole::Reported,
            target: support.map(|support| {
                let observer = node.sessions_mut().issue("anchor-observer", BTreeSet::from([ServiceRoleCap::PublicRead]),
                    CallerSurface::Service, "fplined", 501);
                let cut = call(&mut node, &observer, "anchor.show", BTreeMap::new());
                FilingForecastTarget {
                    concept: qname(selected_name(measure)), support,
                    page: if is_gas(measure) { "520" } else if quarterly { "910" } else { "700" }.into(),
                    line: cells(measure).iter().find(|c| c.name == selected_name(measure)).unwrap().line.into(),
                    schedule_digest: digest("synthetic frozen filing schedule"),
                    input_anchor: cut.envelope.anchor().unwrap().to_owned(),
                    information_cutoff_unix_secs: at(ISSUE).unix_seconds(),
                    time_policy: policy.policy_digest(), law: fpline_service::FilingForecastLaw::Gaussian,
                }
            }),
            observation: Some(FilingForecastObservation { measure, basis,
                dimensions: if is_gas(measure) { dimensions("Main") } else { BTreeMap::new() } }),
        };
        edit_source(&mut selected);
        node.configure_filing_reads(read_config(&fixture, selected.clone()).unwrap()).unwrap();
        let rule = selected.resolution_rule(at(ISSUE).unix_seconds(), policy.policy_digest());
        let resolution_policy = JsonValue::Object(BTreeMap::from([
            ("source_locator".into(), JsonValue::string(&rule.target.source_locator)),
            ("target_end_unix_secs".into(), JsonValue::Number(rule.target.target_end_exclusive.to_string())),
            ("vintage".into(), JsonValue::string("first_published")),
            ("first_disclosure_search".into(), JsonValue::string(&rule.first_disclosure_search)),
            ("information_cutoff_unix_secs".into(), JsonValue::Number(rule.information_cutoff_unix_secs.to_string())),
            ("source_policy".into(), JsonValue::string(rule.source_policy.to_hex())),
            ("time_policy".into(), JsonValue::string(rule.time_policy.to_hex())),
        ]));
        let reply = call(&mut node, &credential, "forecast.register", BTreeMap::from([
            ("question_id".into(), JsonValue::string(QUESTION)),
            ("respondent_id".into(), JsonValue::string("C001060")),
            ("target_start_unix_secs".into(), JsonValue::Number(selected.target_start_unix_secs.to_string())),
            ("law_kind".into(), JsonValue::string("gaussian")),
            ("mean".into(), JsonValue::string("0")), ("std_dev".into(), JsonValue::string("5")),
            ("quantity".into(), JsonValue::string(law_measure.quantity())),
            ("unit".into(), JsonValue::string(law_measure.unit())),
            ("resolution_policy".into(), resolution_policy),
        ]));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let commitment = Digest::parse_hex(reply.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
        let registered = Registered {
            id: reply.envelope.data()["registration_id"].as_str().unwrap().into(),
            commitment,
            source: selected, receipt: signed_receipt(&policy, commitment), policy,
            before_source: reply.envelope.anchor().unwrap().into(),
        };
        clock.0.store(0, Ordering::SeqCst);
        fixture.usage.form = DisclosureForm::Artifact;
        let mut capture_fixture = fixture.clone();
        let manifest_sources = capture_fixture.request().manifest().sources().clone();
        capture_fixture.usage.sources.retain(|source, _| manifest_sources.contains(source));
        let raw = node.with_governed_capture(id("reader"), base::config(), at(0),
            |store| Ok(base::capture(store, &capture_fixture, xml.as_bytes()))).unwrap();
        fixture.usage.form = DisclosureForm::TypedValue;
        fixture.set_time(10);
        clock.0.store(10, Ordering::SeqCst);
        let availability = FilingAvailabilityEvidence {
            witness: RetainedFilingSource { raw: raw.receipt().raw.clone().unwrap(), committed: raw.receipt().committed },
            available_to_decider: AvailabilityTime::at(at(5)), public_at: Some(SupportedTime::at(at(-15))),
        };
        let commit = visible(with_parser(measure, quarterly, |taxonomy, mapping| node.admit_captured_xbrl(
            &credential, 501, &scope(), &XbrlBatchWrite {
                key: "forecast-metric-observations", capture: &raw, taxonomy, mapping,
                request: &request(measure, quarterly), respondent: &base::respondent(), admission: &admission,
                convention: base::convention(), filing_act: &act, sender_taint: &Label::public(), evidence: availability,
            }, &registry(), &fixture.context(),
        )).unwrap());
        assert_eq!(commit.receipts.len(), cells(measure).len());
        assert_eq!(commit.receipts.iter().map(|row| row.fact.clone()).collect::<BTreeSet<_>>(),
            rows.iter().map(|(_, row)| row.fact().id().clone()).collect::<BTreeSet<_>>());
        (Self { node, credential, xml, dir, fixture, clock, raw_source: raw_rights.source,
            filing_anchor: commit.anchor }, registered)
    }

    pub fn configure(&mut self, source: FilingForecastSource) -> Result<(), &'static str> {
        self.node.configure_filing_reads(read_config(&self.fixture, source)?)
    }
    pub fn attach_receipt(&mut self, registration: &Registered) -> ServiceReply {
        self.clock.0.store(20, Ordering::SeqCst);
        self.fixture.set_time(20);
        self.node.dispatch(ServiceRequest {
            credential: self.credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "forecast.receipt.record".into(),
            idempotency_key: Some(format!("fpline1:{}:fc:C001060:{}:receipt:g0", world(), registration.id)),
            args: BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&registration.id)),
                ("log_proof_hex".into(), JsonValue::string(hex(&registration.receipt))),
                ("expect_anchor".into(), JsonValue::string(&self.filing_anchor)),
            ]),
        })
    }
    pub fn resolve_source(&mut self, registration: &Registered, cut: &str) -> ServiceReply {
        self.clock.0.store(30, Ordering::SeqCst);
        self.fixture.set_time(30);
        self.node.dispatch(ServiceRequest {
            credential: self.credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "forecast.resolve".into(), args: source_request(registration, cut),
            idempotency_key: Some(format!("fpline1:{}:fc:C001060:{}:resolve:g0", world(), registration.id)),
        })
    }
    pub fn resolve(&mut self, registration: &Registered, value: &str) -> ServiceReply {
        self.clock.0.store(30, Ordering::SeqCst);
        self.fixture.set_time(30);
        call(&mut self.node, &self.credential, "forecast.resolve", BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&registration.id)),
            ("receipt_unix_secs".into(), JsonValue::Number(at(ISSUE + 10).unix_seconds().to_string())),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string(LOG)), ("checkpoint_index".into(), JsonValue::unsigned(1)),
            ("trust_anchor_digest".into(), JsonValue::string(registration.policy.policy_digest().to_hex())),
            ("receipt_token_digest".into(), JsonValue::string(hash(&registration.receipt).to_hex())),
            ("proof_hex".into(), JsonValue::string(hex(&registration.receipt))),
            ("disclosure_unix_secs".into(), JsonValue::Number(at(-15).unix_seconds().to_string())),
            ("disclosure_locator".into(), JsonValue::string(&registration.source.source_locator)),
            ("observation_source_digest".into(), JsonValue::string(hash(self.xml.as_bytes()).to_hex())),
            ("outcome_value".into(), JsonValue::string(value)),
        ]))
    }
    pub fn verify(&mut self, registration: &Registered, anchor: Option<&str>) -> ServiceReply {
        let mut args = BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&registration.id)),
            ("verify".into(), JsonValue::Bool(true)),
        ]);
        if let Some(anchor) = anchor { args.insert("as_of".into(), JsonValue::string(anchor)); }
        call(&mut self.node, &self.credential, "forecast.show", args)
    }
    pub fn reopen(self) -> Self {
        let Self { node, dir, fixture, clock, xml, raw_source, filing_anchor, .. } = self;
        drop(node);
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        Self { node, dir, fixture, clock, xml, raw_source, filing_anchor, credential }
    }
    pub fn revoke_source(&mut self, source: FilingForecastSource) {
        self.fixture.current_rights.retain(|grant| grant.source.source != self.raw_source);
        self.fixture.refresh_disclosure(2);
        self.configure(source).unwrap();
    }
}

fn sha_from_digest(value: Digest) -> SourceSha256 {
    SourceSha256::parse_hex(&value.to_hex()).unwrap()
}
