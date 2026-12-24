//! tariff.cos resolves durable source-bound mappings at actual retained cuts.
//! Real monetary XBRL extraction, governed material permissions and admission
//! exercise the transport boundary. Synthetic handoffs are not live oracles.
#![cfg(feature = "m0")]
#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;

use std::{collections::BTreeMap, fs, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_cos::{Page700Line, annual_period};
use fpline_filing::{admission::*, extract::{ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::ContextId;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, cos_store::*, filing_store::*, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    cos_compute::{Page700InputSet, Page700MappingSelector}};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Registry;
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    taxonomy_files::DocumentList, xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
use source_common::{Fixture, at, id, world};

const ENTRY: &str = "https://example.invalid/page700.xsd";
/// KPL Northern States, LLC's public Form 6 for 2025 and FERC's form-6-2025-04-01 taxonomy, as
/// described in data/fixtures/bd-055/README.md, with the reviewed map for that taxonomy.
const KPL: &str = include_str!("../../../data/fixtures/bd-055/kpl-northern-states-2025.xbrl");
const KPL_CID: &str = "C010477";
const MAP_2025: &str = include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml");
const LIST_2025: &str = include_str!("../../../registries/ferc_xbrl_concepts/form6-2025-04-01.sha256");
/// The map's Page 700 rules, in `Page700Line::ALL` order.
const RULES_2025: [&str; 7] = ["f6.p700.l01.om", "f6.p700.l02.depr", "f6.p700.l03.afudc_depr",
    "f6.p700.l04.def_earn_amort", "f6.p700.l07c.total_return", "f6.p700.l08.income_tax", "f6.p700.l09.total_cos"];
const VALUES: [&str; 7] = ["10", "20", "3", "-2", "30", "4", "66"];
fn schema() -> String {
    let concepts = Page700Line::ALL.iter().enumerate().map(|(index, _)| format!(
        r#"<xs:element name="L{index}" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#)).collect::<String>();
    format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:page700">{concepts}</xs:schema>"#)
}
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn visible<T>(value: Projected<T>) -> T { match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic Page 700 input") } }
fn evidence(seconds: i64, bound: u64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(bound)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
    initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], hash(b"synthetic Page 700 source budget")).unwrap() }
fn files(path: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path(); if path.is_dir() { result.extend(files(&path)); } else { result.push(path); }
    }
    result.sort(); result
}

struct Filing { xml: String, map: String, witness: String, act: LegalFact, facts: Vec<AdmittedExtraction>, published: i64 }
impl Filing {
    fn new(values: [&str; 7], nil: Option<usize>, published: i64, vintage: FilingVintage) -> Self {
        Self::with_column(values, nil, published, vintage, false)
    }
    fn with_column(values: [&str; 7], nil: Option<usize>, published: i64, vintage: FilingVintage, mixed: bool) -> Self {
        Self::with_parser_note(values, nil, published, vintage, mixed, "v1")
    }
    fn with_parser_note(values: [&str; 7], nil: Option<usize>, published: i64, vintage: FilingVintage, mixed: bool, parser_note: &str) -> Self {
        let schema = schema();
        let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic", version: "1", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let pin = taxonomy.resolve(ENTRY).unwrap();
        let mut map = format!(r#"schema_version = 1
id = "synthetic-page700"
package_id = "synthetic"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
        let mut cells = String::new();
        for (index, line) in Page700Line::ALL.into_iter().enumerate() {
            let column = if mixed && index == 1 { "prior-year" } else { "current-year" };
            map.push_str(&format!(r#"
[[concepts]]
id = "slot{index}"
form = "6"
page = "700"
line = "{}"
column = "{column}"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic:page700}}L{index}"
declared_type = "{{http://www.xbrl.org/2003/instance}}monetaryItemType"
transform = "decimal"
unit = {{ measures = ["{{http://www.xbrl.org/2003/iso4217}}USD"], output = "USD", currency = "USD" }}
dimensions = []
authority = "synthetic:reviewed-page700-map"
attributes = {{ interpretation = "{parser_note}" }}
"#, line.printed_line()));
            if nil == Some(index) { cells.push_str(&format!(r#"<t:L{index} contextRef="c" unitRef="usd" xsi:nil="true"/>"#)); }
            else { cells.push_str(&format!(r#"<t:L{index} contextRef="c" unitRef="usd" decimals="INF">{}</t:L{index}>"#, values[index])); }
        }
        let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="urn:synthetic:page700">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>{cells}</xbrli:xbrl>"#);
        let mapping = ConceptMap::load(&map, sha256_bytes(map.as_bytes())).unwrap();
        let date = |value: &str| PeriodDate { lexical: value.into(), kind: PeriodDateKind::Date };
        let request = ExtractionRequest { form: FilingForm::Form6, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
            effective_on: CivilDate::new(2025, 7, 1).unwrap(), periods: BTreeMap::from([("current".into(), XbrlPeriod::Duration {
                start: date("2025-01-01"), end: date("2025-12-31") })]) };
        let batch = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &mapping, &request).unwrap();
        let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
        let mut spec = records_common::legal_spec(&world(), at(published - 1).unix_seconds(), LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id("C001060"));
        spec.instrument = LegalInstrument { identity: id(&format!("synthetic-p700-{published}")), version: id("v1"), locator: "synthetic issuer handoff".into() };
        spec.payload = LegalPayload::clause("synthetic Page 700 filing".into(), sha(xml.as_bytes())).unwrap();
        spec.time = LegalTime::new(SupportedTime::at(at(published - 1)), TimeInterval::new(at(-86_400), at(86_400)).unwrap(),
            AvailabilityTime::at(at(published)), evidence(published, 0));
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        spec.provenance.sources.insert(sha(xml.as_bytes()));
        spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(xml.as_bytes())), restrictions.clone())]);
        let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let admission = FilingAdmissionContext { world: world(), filing_id: id(&format!("synthetic-p700-{published}")), vintage,
            publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly };
        let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(b"synthetic CID authority") };
        let facts = (0..7).map(|index| admit_xbrl(&batch, &format!("slot{index}"), 0, &respondent, &admission,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset") },
            &registry(), &act, &restrictions, &Label::public()).unwrap()).collect();
        let witness = format!("Synthetic publication source={} at={}", sha(xml.as_bytes()).to_hex(), at(published).unix_seconds());
        Self { xml, map, witness, act, facts, published }
    }
    /// The real KPL filing, read with FERC's taxonomy and the reviewed map exactly as the
    /// annual reader does. Lines 7c and 8 are year-end instants there. The capture times,
    /// availability witness and issuer handoff are this rig's, not FERC's.
    fn kpl(published: i64) -> Self {
        let (xml, map) = (KPL.to_owned(), MAP_2025.to_owned());
        let mapping = ConceptMap::load(&map, sha256_bytes(map.as_bytes())).unwrap();
        let folder: PathBuf = [env!("CARGO_MANIFEST_DIR"), "../../data/fixtures/bd-055/form6-2025-04-01"].iter().collect();
        let documents: Vec<Vec<u8>> = files(&folder).iter().map(|path| fs::read(path).unwrap()).collect();
        let list = DocumentList::parse(LIST_2025).unwrap();
        let resources = list.find(&documents).unwrap();
        let pin = mapping.pin();
        let package = PinnedTaxonomyPackage { package_id: &pin.package_id, version: &pin.version, entrypoint: &pin.entrypoint,
            resources: &resources, package_sha256: pin.package_sha256 };
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let date = |value: &str| PeriodDate { lexical: value.into(), kind: PeriodDateKind::Date };
        let request = ExtractionRequest { form: FilingForm::Form6, entity_scheme: "http://www.ferc.gov/CID".into(),
            entity_identifier: KPL_CID.into(), effective_on: CivilDate::new(2025, 12, 31).unwrap(), periods: BTreeMap::from([
                ("annual_duration".into(), XbrlPeriod::Duration { start: date("2025-01-01"), end: date("2025-12-31") }),
                ("year_end_instant".into(), XbrlPeriod::Instant(date("2025-12-31"))),
            ]) };
        let batch = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &mapping, &request).unwrap();
        let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
        let instrument = id(&format!("kpl-form6-2025-{published}"));
        let mut spec = records_common::legal_spec(&world(), at(published - 1).unix_seconds(), LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id(KPL_CID));
        spec.instrument = LegalInstrument { identity: instrument.clone(), version: id("v1"), locator: "KPL Northern States Form 6 2025 (data/fixtures/bd-055)".into() };
        spec.payload = LegalPayload::clause("KPL Northern States, LLC Form 6 for 2025".into(), sha(xml.as_bytes())).unwrap();
        spec.time = LegalTime::new(SupportedTime::at(at(published - 1)), TimeInterval::new(at(-86_400), at(86_400)).unwrap(),
            AvailabilityTime::at(at(published)), evidence(published, 0));
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        spec.provenance.sources.insert(sha(xml.as_bytes()));
        spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(xml.as_bytes())), restrictions.clone())]);
        let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let admission = FilingAdmissionContext { world: world(), filing_id: instrument, vintage: FilingVintage::OriginallyFiled,
            publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly };
        let respondent = XbrlRespondentBinding { scheme: "http://www.ferc.gov/CID".into(), identifier: KPL_CID.into(),
            respondent: FilingRespondent::Cid(id(KPL_CID)), authority: sha(b"rig CID authority") };
        let facts = RULES_2025.iter().map(|rule| admit_xbrl(&batch, rule, 0, &respondent, &admission,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"rig reporting offset") },
            &registry(), &act, &restrictions, &Label::public()).unwrap()).collect();
        let witness = format!("Rig availability witness for the KPL fixture source={} at={}", sha(xml.as_bytes()).to_hex(), at(published).unix_seconds());
        Self { xml, map, witness, act, facts, published }
    }
    fn seeds(&self) -> Vec<Page700Seed> {
        Page700Line::ALL.into_iter().zip(&self.facts).map(|(line, fact)| Page700Seed { line, fact: fact.fact().id().clone() }).collect()
    }
}

#[derive(Clone)]
struct Clock { seconds: Arc<AtomicI64>, bound: Arc<AtomicU64>, fail: Arc<AtomicBool> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        if self.fail.load(Ordering::SeqCst) { return Err("synthetic unavailable record clock".into()); }
        Ok(evidence(self.seconds.load(Ordering::SeqCst), self.bound.load(Ordering::SeqCst)))
    }
}
struct Inputs { raw: CaptureReceipt, witness: CaptureReceipt, source: CapturedBytes, proof: CapturedBytes, mapping: CapturedBytes }
struct Rig { dir: PathBuf, node: ServiceNode, credential: SessionCredential, fixture: Fixture, plan: HarvestPlanSpec, scope: FilingDecisionScope, clock: Clock }
impl Rig {
    fn new(filings: &[&Filing]) -> Self {
        // All three captures are text documents. No remote endpoint is invoked.
        let text = source_common::registry(&["fixture.one"], source_common::ROBOTS).replace("format = \"csv\"", "format = \"txt\"");
        let mut fixture = Fixture::from_text(text, source_common::ROBOTS);
        let objects: Vec<_> = filings.iter().flat_map(|filing| [hash(filing.xml.as_bytes()), hash(filing.map.as_bytes()), hash(filing.witness.as_bytes()), filing.act.id().digest()]
            .into_iter().chain(filing.facts.iter().map(|fact| fact.fact().digest()))).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        fixture.entitlements.push(EntitlementGrant { id: id("cos-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [id("analysis")].into_iter().collect(),
            access: EntitlementAccess::Content, validity: source_common::validity() });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec { dataset: id("synthetic-page700"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
            generation: 1, client: "fpline-source".into(), governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
            requests: vec![fixture.request()] };
        let clock = Clock { seconds: Arc::new(AtomicI64::new(0)), bound: Arc::new(AtomicU64::new(0)), fail: Arc::new(AtomicBool::new(false)) };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("fpline-filing-cos-rpc-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope { world: world(),
            context: id("CELL-FIL"), principal: id("reader"), observation_policy: hash(b"synthetic frozen Page 700 observation policy") } }
    }
    fn time(&mut self, seconds: i64) { self.fixture.set_time(seconds); self.clock.seconds.store(seconds, Ordering::SeqCst); }
    fn capture(&mut self, bytes: &[u8], seconds: i64) -> CaptureReceipt {
        self.fixture.set_time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let request = fixture.request();
        let slot = u64::try_from(seconds).unwrap() / 10;
        let (plan, usage) = filing_capture_plan::for_slot(fixture, &self.plan, &request, slot);
        let context = ViewContext { usage: &usage, ..fixture.context() };
        let captured = self.node.with_governed_capture(id("reader"), config(), at(0), |store| {
            let pending = visible(store.prepare(&plan, &request, slot, 0, None,
                &fixture.catalog, &fixture.policy(), &context, evidence(seconds, 0))?);
            let PrepareOutcome::Dispatch(request) = pending else { panic!("fresh capture required"); };
            let length = bytes.len().to_string(); let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200,
                headers: &headers, body: bytes, transfer_complete: true, retrieved_at: at(seconds) },
                &fixture.catalog, &fixture.policy(), &context, evidence(seconds, 0))?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; captured
    }
    fn material(&mut self, receipts: &[&CaptureReceipt], fence: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap(); let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let raw = receipt.raw.as_ref().unwrap();
            let material = self.fixture.catalog.bind_source(original.source_key(), original.artifact_scope(), Digest::from_bytes(*raw.source_sha256.as_bytes())).unwrap();
            if !self.fixture.spec.permissions.iter().any(|p| p.operation == SourceOperation::ReplayOpen && p.source == material) {
                let mut permission = self.fixture.spec.permissions.iter().find(|p| p.operation == SourceOperation::ReplayOpen && p.source == original).unwrap().clone();
                permission.source = material.clone(); permission.rights.source = material.rights();
                permission.rights.id = id(&format!("cos.material.{}", material.rights().source));
                self.fixture.current_rights.push(permission.rights.clone()); self.fixture.spec.permissions.push(permission);
            }
            self.fixture.usage.sources.insert(material.rights(), self.fixture.usage.sources[&original.rights()].clone());
            requests.push(replay.replay_material(material).unwrap());
        }
        self.fixture.spec.epoch += 1;
        self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
        self.fixture.set_time(fence); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(fence, 0))).unwrap();
        self.fixture.set_time(fence + 1); let fixture = &self.fixture;
        let material = self.node.with_governed_capture(id("reader"), config(), at(0), |store| receipts.iter().zip(&requests)
            .map(|(receipt, request)| store.read_material(receipt.raw.as_ref().unwrap(), &replay, request,
                &fixture.catalog, &fixture.policy(), &fixture.context()).map(visible)).collect()).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; material
    }
    fn inputs(&mut self, filing: &Filing, start: i64) -> Inputs {
        let raw = self.capture(filing.xml.as_bytes(), start);
        let witness = self.capture(filing.witness.as_bytes(), start + 10);
        let map = self.capture(filing.map.as_bytes(), start + 20);
        let mut material = self.material(&[&raw, &witness, &map], start + 30).into_iter();
        Inputs { raw, witness, source: material.next().unwrap(), proof: material.next().unwrap(), mapping: material.next().unwrap() }
    }
    fn admit(&mut self, filing: &Filing, inputs: &Inputs, index: usize, seconds: i64, replaces: Option<FilingFactId>) -> FilingCommit {
        self.admit_available(filing, inputs, index, seconds, replaces, AvailabilityTime::at(at(seconds - 1)))
    }
    #[allow(clippy::too_many_arguments)]
    fn admit_available(&mut self, filing: &Filing, inputs: &Inputs, index: usize, seconds: i64,
        replaces: Option<FilingFactId>, available: AvailabilityTime,
    ) -> FilingCommit {
        self.time(seconds);
        let key = format!("filing-{}-{index}", filing.published);
        let write = FilingWrite { key: &key, extraction: &filing.facts[index], filing_act: &filing.act,
            source: RetainedFilingSource { raw: inputs.raw.raw.as_ref().unwrap().clone(), committed: inputs.raw.committed },
            evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource { raw: inputs.witness.raw.as_ref().unwrap().clone(), committed: inputs.witness.committed },
                available_to_decider: available, public_at: Some(SupportedTime::at(at(filing.published))) }, replaces };
        visible(self.node.admit_captured_filing(&self.credential, 501, &self.scope, &write,
            FilingMaterial { source: &inputs.source, witness: &inputs.proof }, &registry(), &self.fixture.context()).unwrap())
    }
    fn admit_all(&mut self, filing: &Filing, inputs: &Inputs) -> String {
        let mut anchor = String::new(); for index in 0..7 { anchor = self.admit(filing, inputs, index, 100 + index as i64, None).anchor; } anchor
    }
    fn mapping(&mut self, filing: &Filing, inputs: &Inputs, anchor: &str, bound: u64) -> Page700MappingCommit {
        self.time(110); self.clock.bound.store(bound, Ordering::SeqCst);
        let result = visible(self.node.admit_page700_mapping(&self.credential, 501, &self.scope, &Page700MappingWrite {
            key: "page700-map", source: &inputs.mapping, anchor, decided_at: at(110), available_to_decider: AvailabilityTime::at(at(110)),
            construction: id("signed-filed-components"), calendar_year: 2025, reporting_utc_offset_seconds: 0, seeds: filing.seeds(),
        }, &registry(), &self.fixture.context()).unwrap());
        self.clock.bound.store(0, Ordering::SeqCst); result
    }
    fn request(&self, mapping: &Page700MappingCommit, seconds: i64) -> Page700CosRequest {
        Page700CosRequest { mapping: mapping.receipt.committed, anchor: mapping.anchor.clone(), decided_at: at(seconds),
            vintage_policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(seconds))), sender: Label::public() }
    }
    fn compute(&self, request: &Page700CosRequest) -> Result<Projected<Page700CosComputed>, CosStoreError> {
        self.node.compute_page700_cos(&self.credential, 501, &self.scope, request, &registry(), &self.fixture.context())
    }
    fn reopen(self) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        Self { dir, node, fixture, plan, scope, clock, credential }
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode { ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [72; 32], None, Box::new(clock.clone())).unwrap() }
fn credential(node: &mut ServiceNode) -> SessionCredential { node.sessions_mut().issue("reader",
    [ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead].into_iter().collect(), CallerSurface::Service, "fplined", 501) }

type Args = BTreeMap<String, JsonValue>;

fn filing_config(rig: &Rig) -> FilingReadConfig {
    FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone() },
    )])).unwrap()
}
fn selector(rig: &Rig, mapping: &Page700MappingCommit) -> Page700MappingSelector { selector_for(rig, mapping, "C001060") }
fn selector_for(rig: &Rig, mapping: &Page700MappingCommit, company: &str) -> Page700MappingSelector {
    Page700MappingSelector { scope: rig.scope.clone(), company_id: id(company), calendar_year: 2025,
        mapping: mapping.receipt.committed, sender_taint: Label::public() }
}
fn configure(rig: &mut Rig, mapping: &Page700MappingCommit) { configure_for(rig, mapping, "C001060") }
fn configure_for(rig: &mut Rig, mapping: &Page700MappingCommit, company: &str) {
    let config = filing_config(rig).with_page700_mappings(vec![selector_for(rig, mapping, company)]).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}
fn args(anchor: &str) -> Args { args_for(anchor, "C001060") }
fn args_for(anchor: &str, company: &str) -> Args {
    BTreeMap::from([
        ("company_id".into(), JsonValue::string(company)),
        ("year".into(), JsonValue::unsigned(2025)),
        ("rules".into(), JsonValue::string("p700-v1")),
        ("as_of".into(), JsonValue::string(anchor)),
        ("vintage".into(), JsonValue::string("latest-at-cut")),
    ])
}
fn call(rig: &mut Rig, args: Args) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: "tariff.cos".into(), args, idempotency_key: None })
}
fn run(rig: &mut Rig, anchor: &str) -> ServiceReply { call(rig, args(anchor)) }
fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_none());
}
fn unavailable(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_some());
    for key in ["components", "computed_total", "filed_total", "residual", "missing_components",
        "calculation_digest", "calculation_id", "calculation_archive_digest", "mapping_admission",
        "mapping_digest", "evidence_digests", "raw_token", "value"] {
        assert!(!reply.envelope.data().contains_key(key), "unavailable reply exposed {key}");
    }
}
fn array(value: &JsonValue) -> &[JsonValue] {
    match value { JsonValue::Array(values) => values, _ => panic!("expected array") }
}
fn money(value: &JsonValue, minor: &str) {
    assert_eq!(value.get("currency").and_then(JsonValue::as_str), Some("USD"));
    assert_eq!(value.get("minor").and_then(JsonValue::as_str), Some(minor));
}
fn missing_return(reply: &ServiceReply, reason: &str) {
    assert_eq!(reply.envelope.refusal().unwrap().code(), 270, "{}", reply.human);
    assert_eq!(reply.envelope.data()["complete"], JsonValue::Bool(false));
    assert_eq!(reply.envelope.data()["assured"], JsonValue::Bool(false));
    let missing = array(&reply.envelope.data()["missing_components"]);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].get("line").and_then(JsonValue::as_str), Some("7c"));
    assert_eq!(missing[0].get("reason").and_then(JsonValue::as_str), Some(reason));
    for key in ["computed_total", "filed_total", "residual", "components", "calculation_archive_digest"] {
        assert!(!reply.envelope.data().contains_key(key));
    }
}

#[test]
fn rpc_uses_captured_mapping_and_exact_archive_commitment_without_writing_a_result() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]);
    let inputs = rig.inputs(&filing, 0);
    let seed_cut = rig.admit_all(&filing, &inputs);
    let mapping = rig.mapping(&filing, &inputs, &seed_cut, 0);
    rig.time(120);
    configure(&mut rig, &mapping);
    // The transport's original knowledge time is the retained anchor's t110,
    // independently of the current disclosure clock at t120.
    let expected = visible(rig.compute(&rig.request(&mapping, 110)).unwrap());
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let before = files(rig.node.cas().root_dir());
    let reply = run(&mut rig, &mapping.anchor);
    ok(&reply);
    let data = reply.envelope.data();
    money(&data["computed_total"], "6500");
    money(&data["filed_total"], "6600");
    money(&data["residual"], "-100");
    assert_eq!(data["calculation_id"].as_str(), Some(expected.id.as_str()));
    assert_eq!(data["calculation_archive_digest"], JsonValue::string(expected.archive_digest.to_hex()));
    assert_eq!(data["calculation_digest"], JsonValue::string(expected.view.fingerprint().to_hex()));
    assert_eq!(data["mapping_digest"], JsonValue::string(hash(filing.map.as_bytes()).to_hex()));
    assert_eq!(data["result_recorded"], JsonValue::Bool(false));
    assert_eq!(data["status"].as_str(), Some("screen-only"));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    assert_eq!(data["production_gate"].as_str(), Some("not-evaluated"));
    assert_eq!(data["row_oracle"].as_str(), Some("not-evaluated"));
    assert_eq!(data["decision_unix_seconds"], JsonValue::Number(at(110).unix_seconds().to_string()));
    assert_eq!(data["mapping_admission"].get("context").and_then(JsonValue::as_str), Some("CELL-FIL"));
    assert_eq!(data["mapping_admission"].get("seq"), Some(&JsonValue::unsigned(mapping.receipt.committed.seq)));
    assert_eq!(data["mapping_admission"].get("digest"), Some(&JsonValue::string(mapping.receipt.committed.digest.to_hex())));
    assert_eq!(reply.envelope.anchor(), Some(mapping.anchor.as_str()));
    let evidence = array(&data["evidence_digests"]);
    assert!(evidence.contains(&JsonValue::string(mapping.receipt.committed.digest.to_hex())));
    let components = array(&data["components"]);
    assert_eq!(components.len(), 7);
    for ((line, fact), component) in Page700Line::ALL.into_iter().zip(&filing.facts).zip(components) {
        let selected = expected.view.components()[&line].selection();
        assert_eq!(component.get("line").and_then(JsonValue::as_str), Some(line.printed_line()));
        assert_eq!(component.get("fact_id").and_then(JsonValue::as_str), Some(fact.fact().id().as_str()));
        assert_eq!(component.get("selection_digest"), Some(&JsonValue::string(selected.selection_digest().to_hex())));
        assert!(evidence.contains(&JsonValue::string(selected.selection_digest().to_hex())));
        let source = component.get("source").unwrap();
        assert_eq!(source.get("source_sha256"), Some(&JsonValue::string(sha(filing.xml.as_bytes()).to_hex())));
        assert_eq!(source.get("raw_token").and_then(JsonValue::as_str), Some(selected.fact().raw_token()));
        for key in ["fact_cas_digest", "source_cas_digest", "admission_cas_digest", "filing_act_cas_digest", "availability_witness_cas_digest"] {
            assert!(evidence.contains(source.get(key).unwrap()), "missing source commitment {key}");
        }
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 0);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(files(rig.node.cas().root_dir()), before);
    let original = reply.envelope.data().clone();

    let mut rig = rig.reopen();
    unavailable(&run(&mut rig, &mapping.anchor));
    configure(&mut rig, &mapping);
    let replay = run(&mut rig, &mapping.anchor);
    ok(&replay);
    assert_eq!(replay.envelope.data(), &original);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn the_production_kernel_computes_a_real_filed_page_700() {
    // KPL Northern States, LLC, 2025, as filed: 166,044 + 22,173 + 174 + 748 + 39,788.07 + 8,625
    // against a filed line 9 of 237,552 (Catalyst's extract, fpline-filing real_form6_bd_055). The
    // page700 screen reports the same 7-cent residual from its own arithmetic (form6_page_700_bd_055).
    let filing = Filing::kpl(-20);
    let mut rig = Rig::new(&[&filing]);
    let inputs = rig.inputs(&filing, 0);
    let seed_cut = rig.admit_all(&filing, &inputs);
    let mapping = rig.mapping(&filing, &inputs, &seed_cut, 0);
    rig.time(120);
    configure_for(&mut rig, &mapping, KPL_CID);
    let expected = visible(rig.compute(&rig.request(&mapping, 110)).unwrap());
    // FERC files 7c ReturnOnRateBase and 8 IncomeTaxAllowance at the year-end instant; the
    // kernel consumed them there and the other five lines on the 2025 duration.
    let year = annual_period(2025, 0).unwrap();
    let periods: Vec<FilingPeriod> = Page700Line::ALL.iter()
        .map(|line| expected.view.components()[line].selection().fact().key().cell.period).collect();
    let (end, all) = (FilingPeriod::Instant(year.end()), FilingPeriod::Duration(year));
    assert_eq!(periods, [all, all, all, all, end, end, all]);
    let reply = call(&mut rig, args_for(&mapping.anchor, KPL_CID));
    ok(&reply);
    let data = reply.envelope.data();
    money(&data["computed_total"], "23755207");
    money(&data["filed_total"], "23755200");
    money(&data["residual"], "7");
    assert_eq!(data["calculation_id"].as_str(), Some(expected.id.as_str()));
    assert_eq!(data["mapping_digest"], JsonValue::string(hash(MAP_2025.as_bytes()).to_hex()));
    assert_eq!(data["status"].as_str(), Some("screen-only"));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    let components = array(&data["components"]);
    assert_eq!(components.len(), 7);
    for ((line, fact), component) in Page700Line::ALL.into_iter().zip(&filing.facts).zip(components) {
        assert_eq!(component.get("line").and_then(JsonValue::as_str), Some(line.printed_line()));
        assert_eq!(component.get("fact_id").and_then(JsonValue::as_str), Some(fact.fact().id().as_str()));
        let source = component.get("source").unwrap();
        assert_eq!(source.get("source_sha256"), Some(&JsonValue::string(sha(KPL.as_bytes()).to_hex())));
    }
    assert_eq!(expected.view.components()[&Page700Line::Return].selection().fact().raw_token(), "39788.07");
}

#[test]
fn one_durable_mapping_selects_partial_amendments_and_preserves_old_cuts() {
    let original = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES;
    values[4] = "45";
    let amended = Filing::new(values, None, 190, FilingVintage::Amended(1));
    let mut rig = Rig::new(&[&original, &amended]);
    let inputs = rig.inputs(&original, 0);
    let cut = rig.admit_all(&original, &inputs);
    let mapping = rig.mapping(&original, &inputs, &cut, 0);
    rig.time(120);
    configure(&mut rig, &mapping);
    let first = run(&mut rig, &mapping.anchor);
    ok(&first);
    let old_digest = first.envelope.data()["calculation_archive_digest"].clone();

    let later = rig.inputs(&amended, 200);
    let admission = rig.admit(&amended, &later, 4, 250, Some(original.facts[4].fact().id().clone()));
    rig.time(260);
    // Newly captured exact hashes need their current disclosure grants. The
    // original durable mapping is unchanged; no replacement fact IDs, rules
    // or amounts are installed for the new anchor.
    configure(&mut rig, &mapping);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let after = run(&mut rig, &admission.anchor);
    ok(&after);
    money(&after.envelope.data()["computed_total"], "8000");
    money(&after.envelope.data()["residual"], "1400");
    assert_eq!(after.envelope.data()["mapping_admission"], first.envelope.data()["mapping_admission"]);
    assert_ne!(after.envelope.data()["calculation_archive_digest"], old_digest);
    for (line, component) in Page700Line::ALL.into_iter().zip(array(&after.envelope.data()["components"])) {
        let expected = if line == Page700Line::Return { &amended.facts[4] }
            else { &original.facts[Page700Line::ALL.iter().position(|value| *value == line).unwrap()] };
        assert_eq!(component.get("fact_id").and_then(JsonValue::as_str), Some(expected.fact().id().as_str()));
    }
    let before = run(&mut rig, &mapping.anchor);
    ok(&before);
    assert_eq!(before.envelope.data()["calculation_archive_digest"], old_digest);
    money(&before.envelope.data()["computed_total"], "6500");
    let new_digest = after.envelope.data()["calculation_archive_digest"].clone();

    let mut rig = rig.reopen();
    configure(&mut rig, &mapping);
    assert_eq!(run(&mut rig, &mapping.anchor).envelope.data()["calculation_archive_digest"], old_digest);
    assert_eq!(run(&mut rig, &admission.anchor).envelope.data()["calculation_archive_digest"], new_digest);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn current_mapping_and_source_denial_hide_incomplete_and_damaged_evidence() {
    for revoked in ["mapping", "raw", "internal"] {
        let filing = Filing::new(VALUES, Some(4), -20, FilingVintage::OriginallyFiled);
        let mut rig = Rig::new(&[&filing]);
        let inputs = rig.inputs(&filing, 0);
        let cut = rig.admit_all(&filing, &inputs);
        let mapping = rig.mapping(&filing, &inputs, &cut, 0);
        rig.time(120);
        configure(&mut rig, &mapping);
        missing_return(&run(&mut rig, &mapping.anchor), "reported_nil");
        let grants = rig.fixture.current_rights.clone();
        let entitlements = rig.fixture.entitlements.clone();
        let withdrawn = match revoked {
            "mapping" => Some(Digest::from_bytes(*inputs.mapping.metadata().source_sha256.as_bytes())),
            "raw" => Some(Digest::from_bytes(*inputs.source.metadata().source_sha256.as_bytes())),
            "internal" => None,
            _ => unreachable!(),
        };
        if let Some(source) = withdrawn { rig.fixture.current_rights.retain(|grant| grant.source.source != source); }
        else { rig.fixture.entitlements.clear(); }
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        configure(&mut rig, &mapping);
        let root = rig.node.cas().root_path(inputs.mapping.receipt().raw.as_ref().unwrap().cas_root);
        fs::rename(&root, root.with_extension("withheld")).unwrap();
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let denied = run(&mut rig, &mapping.anchor);
        unavailable(&denied);
        assert_ne!(denied.envelope.refusal().unwrap().code(), 270);
        assert_eq!(denied.envelope.anchor(), Some(mapping.anchor.as_str()));
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);

        rig.fixture.current_rights = grants;
        rig.fixture.entitlements = entitlements;
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        configure(&mut rig, &mapping);
        unavailable(&run(&mut rig, &mapping.anchor));
        fs::rename(root.with_extension("withheld"), &root).unwrap();
        missing_return(&run(&mut rig, &mapping.anchor), "reported_nil");
    }
}

#[test]
fn wrong_owner_routing_does_not_relabel_another_company_or_its_missing_diagnostic() {
    let filing = Filing::new(VALUES, Some(4), -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]);
    let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs);
    let mapping = rig.mapping(&filing, &inputs, &cut, 0);
    rig.time(120);
    let heads = rig.node.ledger().all_heads();
    for wrong_company in [true, false] {
        let mut selected = selector(&rig, &mapping);
        let mut query = args(&mapping.anchor);
        if wrong_company {
            selected.company_id = id("C009999");
            query.insert("company_id".into(), JsonValue::string("C009999"));
        } else {
            selected.calendar_year = 2024;
            query.insert("year".into(), JsonValue::unsigned(2024));
        }
        let config = filing_config(&rig).with_page700_mappings(vec![selected]).unwrap();
        rig.node.configure_filing_reads(config).unwrap();
        let denied = call(&mut rig, query);
        unavailable(&denied);
        assert_eq!(denied.envelope.refusal().unwrap().title(), "NoClaimInDomain");
        assert!(denied.envelope.refusal().unwrap().why().starts_with("CosInputsUnavailable: "), "{}", denied.human);
        assert_ne!(denied.envelope.refusal().unwrap().code(), 270);
    }
    configure(&mut rig, &mapping);
    missing_return(&run(&mut rig, &mapping.anchor), "reported_nil");
    assert_eq!(rig.node.ledger().all_heads(), heads);
}

#[test]
fn mapping_selection_is_owned_and_wire_callers_cannot_override_values_or_authority() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]);
    let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs);
    let mapping = rig.mapping(&filing, &inputs, &cut, 0);
    rig.time(120);
    let selected = selector(&rig, &mapping);
    let computed = visible(rig.compute(&rig.request(&mapping, 110)).unwrap());
    let ephemeral = Page700InputSet { rules: computed.view.rules().clone(),
        fact_ids: filing.facts.iter().map(|fact| fact.fact().id().clone()).collect(), sender_taint: Label::public() };
    assert!(filing_config(&rig).with_page700_mappings(vec![selected.clone(), selected.clone()]).is_err());
    assert!(filing_config(&rig).with_page700_mappings(vec![selected.clone()]).unwrap()
        .with_page700_inputs(vec![ephemeral.clone()]).is_err());
    assert!(filing_config(&rig).with_page700_inputs(vec![ephemeral]).unwrap()
        .with_page700_mappings(vec![selected.clone()]).is_err());
    for invalid in 0..6 {
        let mut bad = selected.clone();
        match invalid {
            0 => bad.company_id = id("not-a-cid"),
            1 => bad.calendar_year = 0,
            2 => bad.mapping.context = ContextId::CellScr,
            3 => bad.mapping.seq = 0,
            4 => bad.mapping.digest = Digest::from_bytes([0; 32]),
            _ => bad.scope.observation_policy = hash(b"unconfigured original decider policy"),
        }
        assert!(filing_config(&rig).with_page700_mappings(vec![bad]).is_err());
    }
    configure(&mut rig, &mapping);
    let heads = rig.node.ledger().all_heads();
    for (key, value) in [
        ("computed_total", JsonValue::string("999999")),
        ("mapping", JsonValue::string(mapping.receipt.committed.digest.to_hex())),
        ("sender_taint", JsonValue::string("public")),
        ("fact_ids", JsonValue::Array(vec![])),
    ] {
        let mut query = args(&mapping.anchor);
        query.insert(key.into(), value);
        let denied = call(&mut rig, query);
        unavailable(&denied);
        assert_eq!(denied.exit, ExitCode::Usage);
    }
    let denied = rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 999,
        audience: "fplined".into(), verb: "tariff.cos".into(), args: args(&mapping.anchor), idempotency_key: None });
    unavailable(&denied);
    assert_eq!(denied.exit, ExitCode::Authorization);
    let unprivileged = rig.node.sessions_mut().issue("reader", [ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let denied = rig.node.dispatch(ServiceRequest { credential: unprivileged, peer_uid: 501,
        audience: "fplined".into(), verb: "tariff.cos".into(), args: args(&mapping.anchor), idempotency_key: None });
    unavailable(&denied);
    assert_eq!(denied.exit, ExitCode::Authorization);
    rig.clock.fail.store(true, Ordering::SeqCst);
    let denied = run(&mut rig, &mapping.anchor);
    unavailable(&denied);
    assert_eq!(denied.envelope.refusal().unwrap().code(), 542);
    assert_eq!(rig.node.ledger().all_heads(), heads);
}

#[test]
fn retained_mapping_clock_support_cannot_be_bypassed_by_current_disclosure_time() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]);
    let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs);
    let mapping = rig.mapping(&filing, &inputs, &cut, 60);
    rig.time(120);
    configure(&mut rig, &mapping);
    let denied = run(&mut rig, &mapping.anchor);
    unavailable(&denied);
    assert_eq!(denied.envelope.refusal().unwrap().code(), 208);
    rig.time(200);
    let still_denied = run(&mut rig, &mapping.anchor);
    unavailable(&still_denied);
    assert_eq!(still_denied.envelope.refusal().unwrap().code(), 208);
    // A real later authority cut can include the full mapping record support.
    // Its unrelated scalar row supplies no Page 700 monetary operand.
    let later = rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: "filing.ingest".into(), args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_later_operational_cut")),
            ("amount_mantissa".into(), JsonValue::string("999999")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]), idempotency_key: Some("later-cut".into()) });
    ok(&later);
    let heads = rig.node.ledger().all_heads();
    let computed = run(&mut rig, later.envelope.anchor().unwrap());
    ok(&computed);
    money(&computed.envelope.data()["computed_total"], "6500");
    money(&computed.envelope.data()["residual"], "-100");
    assert_eq!(rig.node.ledger().all_heads(), heads);
}

#[test]
fn newer_issuer_vintage_with_a_different_parser_does_not_resurrect_old_return() {
    let original = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES;
    values[4] = "45";
    let amended = Filing::with_parser_note(values, None, 190, FilingVintage::Amended(1), false, "v2");
    let mut rig = Rig::new(&[&original, &amended]);
    let inputs = rig.inputs(&original, 0);
    let cut = rig.admit_all(&original, &inputs);
    let mapping = rig.mapping(&original, &inputs, &cut, 0);
    rig.time(120);
    configure(&mut rig, &mapping);
    ok(&run(&mut rig, &mapping.anchor));
    let later = rig.inputs(&amended, 200);
    let admission = rig.admit(&amended, &later, 4, 250, Some(original.facts[4].fact().id().clone()));
    rig.time(260);
    configure(&mut rig, &mapping);
    missing_return(&run(&mut rig, &admission.anchor), "absent");
    let old = run(&mut rig, &mapping.anchor);
    ok(&old);
    money(&old.envelope.data()["computed_total"], "6500");
}
