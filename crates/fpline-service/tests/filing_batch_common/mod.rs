//! Synthetic owner admissions over the real governor, decoder, CAS and ledger.
//! No source, issuer, mapping or oracle in this module is live evidence.
#![allow(dead_code)]

#[path = "../../../fpline-harvest/tests/source_common/mod.rs"]
pub mod source_common;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_filing::{admission::*, extract::{CellStatus, ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec, SourceOperation,
    governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::LedgerStore;
use fpline_object::CasStore;
use fpline_service::{ProcessRole, ServiceNode, clock::RecordClock,
    harvest_store::{CaptureScope, CapturedBytes, GovernedCaptureStore, PrepareOutcome}};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Registry;
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
pub use source_common::{Fixture, at, digest, id, world};

const ENTRY: &str = "https://example.invalid/filing-store.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:filing-store">
<xs:element name="Amount" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Blank" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Nil" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Absent" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
</xs:schema>"#;
pub fn source(amount: &str, extra: &str) -> String {
    format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:t="urn:synthetic:filing-store" xmlns:iso="http://www.xbrl.org/2003/iso4217">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>
<t:Amount contextRef="c" unitRef="usd" decimals="INF">{amount}</t:Amount>
<t:Blank contextRef="c" unitRef="usd" decimals="INF">  </t:Blank>
<t:Nil contextRef="c" unitRef="usd" decimals="INF" xsi:nil="true"/>
{extra}</xbrli:xbrl>"#)
}
pub fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
pub fn registry() -> Registry { Registry::new(vec![], vec![]).unwrap() }
pub fn convention() -> PeriodConvention { PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset authority") } }
pub fn respondent() -> XbrlRespondentBinding {
    XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
        respondent: FilingRespondent::Cid(id("C001060")), authority: sha(b"synthetic source identity witness") }
}
pub fn request() -> ExtractionRequest {
    let date = |text: &str| PeriodDate { kind: PeriodDateKind::Date, lexical: text.into() };
    ExtractionRequest { form: FilingForm::Form2, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
        effective_on: CivilDate::new(2025, 7, 1).unwrap(), periods: BTreeMap::from([("current".into(),
            XbrlPeriod::Duration { start: date("2025-01-01"), end: date("2025-12-31") })]) }
}
pub fn with_parser<T>(calculate: impl FnOnce(&TaxonomySet<'_>, &ConceptMap) -> T) -> T {
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic-filing-store", version: "1", entrypoint: ENTRY,
        resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let mut map = format!(r#"schema_version = 1
id = "synthetic-store-map"
package_id = "synthetic-filing-store"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
    for (line, concept) in [("1", "Amount"), ("2", "Blank"), ("3", "Nil"), ("4", "Absent")] {
        map.push_str(&format!(r#"
[[concepts]]
id = "{concept}"
form = "2"
page = "110"
line = "{line}"
column = "current"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic:filing-store}}{concept}"
declared_type = "{{http://www.xbrl.org/2003/instance}}monetaryItemType"
transform = "decimal"
unit = {{ measures = ["{{http://www.xbrl.org/2003/iso4217}}USD"], output = "USD", currency = "USD" }}
dimensions = []
authority = "synthetic:reviewed-source-map"
"#));
    }
    let mapping = ConceptMap::load(&map, sha256_bytes(map.as_bytes())).unwrap();
    calculate(&taxonomy, &mapping)
}

pub fn handoff(bytes: &[u8], restrictions: SourceRestrictions) -> (FilingAdmissionContext, LegalFact) {
    let raw = sha(bytes); let filing_id = id("synthetic-filing");
    let recorded = RecordedIssuerAct::from_admitted(IssuerAct { actor: id("C001060"), role: id("synthetic-filer"),
        world: world(), at: at(-20), receipt: digest("synthetic issuer act, not a live filing"), origin: IssuerActOrigin::Ingested },
        SupportedTime::at(at(-20))).unwrap();
    let mut provenance = RecordProvenance::default(); provenance.sources.insert(raw);
    let act = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(id("C001060")),
        instrument: LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic filing source".into() },
        act: recorded, payload: LegalPayload::clause("synthetic FilingAct handoff".into(), raw).unwrap(),
        time: LegalTime::new(SupportedTime::at(at(-20)), TimeInterval::new(at(-86400), at(86400)).unwrap(),
            AvailabilityTime::at(at(-15)), TimeEvidence::new(TimeSource::Filing, at(-10), Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Nga4, record_support: None,
        conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(), provenance,
        input_restrictions: BTreeMap::from([(RecordInputId::Source(raw), restrictions)]),
        confidentiality: Label::public(), rights: RightsManifest::default(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    (FilingAdmissionContext { world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(-15)), confidentiality: Label::public(),
        rights: RightsManifest::default(), existence: Existence::ContentOnly }, act)
}
pub fn fixture(bytes: &[u8]) -> Fixture {
    fixture_with_material(bytes, true)
}
pub fn fixture_with_material(bytes: &[u8], exact_material: bool) -> Fixture {
    let text = source_common::registry(&["fixture.one"], source_common::ROBOTS)
        .replace("format = \"csv\"", "format = \"xbrl\"").replace(".csv", ".xml");
    let mut fixture = Fixture::from_text(text, source_common::ROBOTS);
    let old = fixture.sources[0].rights();
    let terms = fixture.catalog.terms("fixture.one").unwrap();
    let source = if exact_material {
        fixture.catalog.bind_source("fixture.one", &terms.artifact_scope, Digest::from_bytes(sha256_bytes(bytes))).unwrap()
    } else { fixture.sources[0].clone() };
    let mut usage = fixture.usage.sources.remove(&old).unwrap();
    usage.byte_objects = BTreeSet::from([source.rights().source, hash(bytes)]);
    fixture.usage.sources.insert(source.rights(), usage);
    fixture.sources = vec![source.clone()]; fixture.request_spec.primary = source.clone();
    fixture.request_spec.material_rights = RightsManifest::new([source.rights()]).unwrap();
    for permission in &mut fixture.spec.permissions {
        permission.source = source.clone(); permission.rights.source = source.rights();
        permission.rights.byte_objects = BTreeSet::from([source.rights().source, hash(bytes)]);
    }
    fixture.current_rights = fixture.spec.permissions.iter().map(|p| p.rights.clone()).collect();
    fixture.refresh_disclosure(1); fixture
}
pub fn grant_archives(fixture: &mut Fixture, bytes: &[u8], request: &ExtractionRequest,
    admission: &FilingAdmissionContext, act: &LegalFact) -> Vec<(FilingFactId, String)> {
    let restrictions = SourceRestrictions { label: fixture.spec.states[0].label.clone(), rights: fixture.request_spec.material_rights.clone() };
    let mut ids = Vec::new(); let mut objects = BTreeSet::from([act.id().digest()]);
    with_parser(|taxonomy, mapping| {
        let extracted = extract_xbrl(bytes, sha256_bytes(bytes), taxonomy, mapping, request).unwrap();
        for cell in extracted.cells().iter().filter(|cell| cell.status() == CellStatus::Present) {
            for occurrence in 0..cell.facts().len() {
                // Duplicate/invalid fixture tests intentionally have no grant
                // for impossible outputs; their extraction must refuse first.
                if let Ok(row) = admit_xbrl_observation(&extracted, cell.rule_id(), occurrence, &respondent(), admission,
                    convention(), &registry(), act, &restrictions, &Label::public()) {
                    objects.insert(row.fact().digest()); ids.push((row.fact().id().clone(), cell.rule_id().into()));
                }
            }
        }
    });
    for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
    for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
    fixture.refresh_disclosure(1); ids
}
pub fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], digest("filing-store-budget")).unwrap()
}
pub fn capture_scope() -> CaptureScope {
    CaptureScope { world: world(), principal: id("reader"), producer: "source-writer".into(),
        code_revision: "filing-store-test".into(), stack_lock_digest: digest("synthetic-stack") }
}
pub fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(1)).unwrap() }
pub fn capture(store: &mut GovernedCaptureStore<'_>, fixture: &Fixture, bytes: &[u8]) -> CapturedBytes {
    let plan = source_common::visible(HarvestPlan::prepare(HarvestPlanSpec { dataset: id("filing-fixture"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
        generation: 1, client: "fpline-source".into(), governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
        requests: vec![fixture.request()] }, &fixture.catalog, &fixture.policy(), &fixture.context()));
    let request = match store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), evidence(0)).unwrap() {
        Projected::Visible(PrepareOutcome::Dispatch(request)) => request, other => panic!("new actual durable request expected: {other:?}"),
    };
    let length = bytes.len().to_string();
    let receipt = match store.finish_response(&request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200,
        headers: &[("Content-Type", "application/xbrl+xml"), ("Content-Length", &length)], body: bytes, transfer_complete: true, retrieved_at: at(0) },
        &fixture.catalog, &fixture.policy(), &fixture.context(), evidence(0)).unwrap() {
        Projected::Visible(receipt) => receipt, other => panic!("committed actual response expected: {other:?}"),
    };
    let mut read = fixture.clone(); read.set_operation(SourceOperation::ReplayOpen);
    match store.read_raw(receipt.raw.as_ref().unwrap(), &read.request(), &read.catalog, &read.policy(), &read.context()).unwrap() {
        Projected::Visible(bytes) => bytes, other => panic!("actual captured bytes expected: {other:?}"),
    }
}
pub fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-extracted-{label}-{}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
pub fn stores(path: &Path) -> (LedgerStore, CasStore) {
    (LedgerStore::open(path.join("ledger"), "local_testfs").unwrap(), CasStore::open(path.join("cas")).unwrap())
}
#[derive(Clone)]
pub struct Clock(pub Arc<AtomicI64>);
impl Clock { pub fn new(seconds: i64) -> Self { Self(Arc::new(AtomicI64::new(seconds))) }
    pub fn set(&self, seconds: i64) { self.0.store(seconds, Ordering::SeqCst); } }
impl RecordClock for Clock { fn observe(&self) -> Result<TimeEvidence, String> { Ok(evidence(self.0.load(Ordering::SeqCst))) } }
pub fn node(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [41; 32], None, Box::new(clock.clone())).unwrap()
}
