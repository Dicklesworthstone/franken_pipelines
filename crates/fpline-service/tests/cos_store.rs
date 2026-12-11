//! Seven real monetary XBRL extractions, governed source material, and durable
//! COS owner behavior. Synthetic source/issuer handoffs are not live oracles.
#![cfg(feature = "m0")]
#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;

use std::{collections::BTreeMap, fs, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_cos::{CosError, Page700Line};
use fpline_filing::{admission::*, extract::{ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::ContextId;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, cos_store::*, filing_store::*, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome}};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Registry;
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
use source_common::{Fixture, at, id, world};

const ENTRY: &str = "https://example.invalid/page700.xsd";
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
        let dir = std::env::temp_dir().join(format!("fpline-cos-store-{}-{}-{}", std::process::id(),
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
    fn grant_archive(&mut self, digest: Digest) {
        for grant in &mut self.fixture.current_rights { grant.byte_objects.insert(digest); }
        self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
    }
    fn record(&mut self, key: &str, request: &Page700CosRequest) -> Result<Projected<Page700CosCommit>, CosStoreError> {
        self.node.record_page700_cos(&self.credential, 501, &self.scope, key, request, &registry(), &self.fixture.context())
    }
    fn read(&self, receipt: &Page700CosReceipt) -> Result<Projected<Page700CosRecord>, CosStoreError> {
        self.node.read_page700_cos(&self.credential, 501, &self.scope, receipt.committed, &registry(), &self.fixture.context())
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

#[test]
fn seven_actual_extractions_keep_signed_residual_provenance_and_durable_replay() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let seed_cut = rig.admit_all(&filing, &inputs); let mapping = rig.mapping(&filing, &inputs, &seed_cut, 0);
    rig.time(120); let request = rig.request(&mapping, 120);
    let computed = visible(rig.compute(&request).unwrap());
    assert_eq!(computed.view.computed_total().minor(), 6500);
    assert_eq!(computed.view.filed_total().minor(), 6600);
    assert_eq!(computed.view.residual().minor(), -100);
    assert_eq!(computed.view.status().as_str(), "screen-only");
    for (line, fact) in Page700Line::ALL.into_iter().zip(&filing.facts) {
        assert_eq!(computed.view.components()[&line].selection().fact().id(), fact.fact().id());
    }
    // TypedValue permission is intentionally insufficient for a full archive.
    let before = files(rig.node.cas().root_dir());
    assert!(matches!(rig.record("first", &request).unwrap(), Projected::NotFound));
    assert_eq!(before, files(rig.node.cas().root_dir()));
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 0);
    rig.grant_archive(computed.archive_digest);
    let committed = visible(rig.record("first", &request).unwrap());
    assert_eq!(committed.receipt.archive_digest, computed.archive_digest);
    let policy = inputs.mapping.evidence().material_policy_cut().unwrap();
    let batch = &rig.node.ledger().batches_for(ContextId::CellScr)[0];
    assert!(batch.deltas.iter().flat_map(|delta| &delta.refs).any(|reference| *reference == policy));
    let archive = batch.deltas.iter().find(|row| row.kind == "cos.page700.archive").unwrap();
    let bytes = rig.node.cas().get_verified(archive.cas_root.unwrap()).unwrap().1;
    assert_eq!(hash(&bytes), computed.archive_digest);
    let body = fpline_envelope::json::parse(&bytes).unwrap();
    assert_eq!(body.get("production_gate").and_then(fpline_envelope::JsonValue::as_str), Some("not_evaluated"));
    let mut rig = rig.reopen(); rig.clock.fail.store(true, Ordering::SeqCst);
    assert_eq!(visible(rig.read(&committed.receipt).unwrap()).view, computed.view);
    let replay = visible(rig.record("first", &request).unwrap());
    assert!(replay.already_prepared); assert_eq!(replay.receipt, committed.receipt);
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 1);
}

#[test]
fn later_issuer_amendment_changes_new_cut_but_cannot_rewrite_old_result() {
    let original = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[6] = "65";
    let revised = Filing::new(values, None, 190, FilingVintage::Amended(1));
    let mut rig = Rig::new(&[&original, &revised]); let inputs = rig.inputs(&original, 0);
    let cut = rig.admit_all(&original, &inputs); let mapping = rig.mapping(&original, &inputs, &cut, 0);
    rig.time(120); let request = rig.request(&mapping, 120); let first = visible(rig.compute(&request).unwrap());
    rig.grant_archive(first.archive_digest); let first_record = visible(rig.record("original", &request).unwrap());
    let later = rig.inputs(&revised, 200);
    let amendment = rig.admit(&revised, &later, 6, 250, Some(original.facts[6].fact().id().clone()));
    rig.time(260); let mut newer = rig.request(&mapping, 260); newer.anchor = amendment.anchor;
    let next = visible(rig.compute(&newer).unwrap()); assert_eq!(next.view.residual().minor(), 0);
    assert_eq!(next.view.components()[&Page700Line::FiledTotal].selection().fact().id(), revised.facts[6].fact().id());
    assert_ne!(next.archive_digest, first.archive_digest);
    rig.grant_archive(next.archive_digest); let second = visible(rig.record("amended", &newer).unwrap());
    let rig = rig.reopen();
    assert_eq!(visible(rig.read(&first_record.receipt).unwrap()).view, first.view);
    assert_eq!(visible(rig.read(&second.receipt).unwrap()).view, next.view);
    let raw_path = rig.node.cas().root_path(later.raw.raw.as_ref().unwrap().cas_root);
    fs::rename(&raw_path, raw_path.with_extension("withheld")).unwrap();
    assert_eq!(visible(rig.read(&first_record.receipt).unwrap()).view, first.view);
    assert!(rig.read(&second.receipt).is_err());
}

#[test]
fn explicit_nil_remains_incomplete_and_never_fabricates_a_zero() {
    let filing = Filing::new(VALUES, Some(3), -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs); let mapping = rig.mapping(&filing, &inputs, &cut, 0);
    rig.time(120); let request = rig.request(&mapping, 120); let before = files(rig.node.cas().root_dir());
    let error = rig.record("nil", &request).unwrap_err(); assert_eq!(error.refusal_code(), Some(270));
    assert!(matches!(error, CosStoreError::Calculation(CosError::Incomplete { missing })
        if missing.len() == 1 && missing[0].line == Page700Line::DeferredEarningsAmortisation));
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 0); assert_eq!(before, files(rig.node.cas().root_dir()));
}

#[test]
fn swapped_mapping_roles_fail_against_captured_rule_before_any_write() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0); let cut = rig.admit_all(&filing, &inputs);
    rig.time(110); let mut seeds = filing.seeds(); let first = seeds[0].fact.clone();
    seeds[0].fact = seeds[1].fact.clone(); seeds[1].fact = first;
    let before = files(rig.node.cas().root_dir()); let head = rig.node.ledger().head(ContextId::CellFil);
    let error = rig.node.admit_page700_mapping(&rig.credential, 501, &rig.scope, &Page700MappingWrite {
        key: "swapped", source: &inputs.mapping, anchor: &cut, decided_at: at(110), available_to_decider: AvailabilityTime::at(at(110)),
        construction: id("signed-filed-components"), calendar_year: 2025, reporting_utc_offset_seconds: 0, seeds,
    }, &registry(), &rig.fixture.context()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(242)); assert_eq!(rig.node.ledger().head(ContextId::CellFil), head);
    assert_eq!(files(rig.node.cas().root_dir()), before);
}

#[test]
fn uncertain_mapping_clock_and_missing_vintage_preserve_temporal_refusals() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs); let mapping = rig.mapping(&filing, &inputs, &cut, 60);
    rig.time(120); let mut request = rig.request(&mapping, 120);
    assert_eq!(rig.compute(&request).unwrap_err().refusal_code(), Some(208));
    request.vintage_policy = None;
    assert_eq!(rig.compute(&request).unwrap_err().refusal_code(), Some(221));
    rig.time(170); let request = rig.request(&mapping, 170);
    assert_eq!(visible(rig.compute(&request).unwrap()).view.residual().minor(), -100);
    let mut older_policy = request.clone(); older_policy.vintage_policy = Some(FilingVintagePolicy::LatestAsKnownAt(at(120)));
    assert_eq!(rig.compute(&older_policy).unwrap_err().refusal_code(), Some(208));
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 0);
}

#[test]
fn revoked_mapping_rights_hide_missing_source_and_archive_diagnostics() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs); let mapping = rig.mapping(&filing, &inputs, &cut, 0);
    rig.time(120); let request = rig.request(&mapping, 120); let computed = visible(rig.compute(&request).unwrap());
    rig.grant_archive(computed.archive_digest); let stored = visible(rig.record("restricted", &request).unwrap());
    let map_digest = Digest::from_bytes(*inputs.mapping.metadata().source_sha256.as_bytes());
    rig.fixture.current_rights.retain(|grant| grant.source.source != map_digest);
    rig.fixture.refresh_disclosure(100);
    let map_root = inputs.mapping.receipt().raw.as_ref().unwrap().cas_root;
    let path = rig.node.cas().root_path(map_root); fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(matches!(rig.read(&stored.receipt).unwrap(), Projected::NotFound));
    assert!(matches!(rig.compute(&request).unwrap(), Projected::NotFound));
    let before = files(rig.node.cas().root_dir());
    assert!(matches!(rig.record("restricted", &request).unwrap(), Projected::NotFound));
    assert_eq!(files(rig.node.cas().root_dir()), before);
}

#[test]
fn fresh_clock_and_uid_refusals_precede_durable_output_but_replay_needs_no_clock() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let cut = rig.admit_all(&filing, &inputs); let mapping = rig.mapping(&filing, &inputs, &cut, 0);
    rig.time(120); let request = rig.request(&mapping, 120); let computed = visible(rig.compute(&request).unwrap());
    rig.grant_archive(computed.archive_digest); let before = files(rig.node.cas().root_dir());
    rig.clock.seconds.store(119, Ordering::SeqCst);
    assert!(matches!(rig.record("clock", &request), Err(CosStoreError::Clock(_))));
    assert_eq!(files(rig.node.cas().root_dir()), before); assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, 0);
    assert!(matches!(rig.node.compute_page700_cos(&rig.credential, 999, &rig.scope, &request, &registry(), &rig.fixture.context()),
        Err(CosStoreError::Authorization(_))));
    rig.time(120); let committed = visible(rig.record("clock", &request).unwrap());
    rig.clock.fail.store(true, Ordering::SeqCst);
    assert!(visible(rig.record("clock", &request).unwrap()).already_prepared);
    let mut changed = request.clone(); changed.vintage_policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    assert!(matches!(rig.record("clock", &changed), Err(CosStoreError::Conflict(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, committed.receipt.committed.seq);
}

#[test]
fn older_explicit_vintage_cannot_use_a_later_capture_with_earlier_source_times() {
    let original = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[6] = "65";
    let revised = Filing::new(values, None, -10, FilingVintage::Amended(1));
    let mut rig = Rig::new(&[&original, &revised]); let inputs = rig.inputs(&original, 0);
    let cut = rig.admit_all(&original, &inputs); let mapping = rig.mapping(&original, &inputs, &cut, 0);
    let later = rig.inputs(&revised, 200);
    // The issuer publication and owner delivery handoff precede policy time.
    // Actual capture/material/fact authority was only retained after that time.
    let amendment = rig.admit_available(&revised, &later, 6, 250,
        Some(original.facts[6].fact().id().clone()), AvailabilityTime::at(at(115)));
    rig.time(260); let mut request = rig.request(&mapping, 260); request.anchor = amendment.anchor;
    request.vintage_policy = Some(FilingVintagePolicy::LatestAsKnownAt(at(120)));
    let old = visible(rig.compute(&request).unwrap());
    assert_eq!(old.view.residual().minor(), -100);
    assert_eq!(old.view.components()[&Page700Line::FiledTotal].selection().fact().id(), original.facts[6].fact().id());
    request.vintage_policy = Some(FilingVintagePolicy::LatestAsKnownAt(at(260)));
    assert_eq!(visible(rig.compute(&request).unwrap()).view.residual().minor(), 0);
}

#[test]
fn actual_mapping_cannot_mix_monetary_columns_in_one_xbrl_calculation() {
    let filing = Filing::with_column(VALUES, None, -20, FilingVintage::OriginallyFiled, true);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0); let cut = rig.admit_all(&filing, &inputs);
    rig.time(110); let head = rig.node.ledger().head(ContextId::CellFil); let before = files(rig.node.cas().root_dir());
    let error = rig.node.admit_page700_mapping(&rig.credential, 501, &rig.scope, &Page700MappingWrite {
        key: "mixed-columns", source: &inputs.mapping, anchor: &cut, decided_at: at(110), available_to_decider: AvailabilityTime::at(at(110)),
        construction: id("signed-filed-components"), calendar_year: 2025, reporting_utc_offset_seconds: 0, seeds: filing.seeds(),
    }, &registry(), &rig.fixture.context()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(103)); assert_eq!(rig.node.ledger().head(ContextId::CellFil), head);
    assert_eq!(files(rig.node.cas().root_dir()), before);
}

#[test]
fn atomic_whole_instance_admission_supplies_all_seven_real_cos_selections() {
    let filing = Filing::new(VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&filing]); let inputs = rig.inputs(&filing, 0);
    let schema = schema();
    let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic", version: "1", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let map = ConceptMap::load(&filing.map, sha256_bytes(filing.map.as_bytes())).unwrap();
    let date = |value: &str| PeriodDate { lexical: value.into(), kind: PeriodDateKind::Date };
    let request = ExtractionRequest { form: FilingForm::Form6, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
        effective_on: CivilDate::new(2025, 7, 1).unwrap(), periods: BTreeMap::from([("current".into(), XbrlPeriod::Duration {
            start: date("2025-01-01"), end: date("2025-12-31") })]) };
    let admission = FilingAdmissionContext { world: world(), filing_id: id("synthetic-p700--20"), vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(-20)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly };
    let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
        respondent: FilingRespondent::Cid(id("C001060")), authority: sha(b"synthetic CID authority") };
    let convention = PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset") };
    let parsed = extract_xbrl(filing.xml.as_bytes(), sha256_bytes(filing.xml.as_bytes()), &taxonomy, &map, &request).unwrap();
    // The source owner grants the exact derived archive bodies. This repeat is
    // only for storage authorization; the service performs its own extraction.
    let restrictions = inputs.source.admission().restrictions.clone();
    let derived: Vec<_> = (0..7).map(|index| admit_xbrl_observation(&parsed, &format!("slot{index}"), 0, &respondent,
        &admission, convention, &registry(), &filing.act, &restrictions, &Label::public()).unwrap()).collect();
    for fact in &derived { rig.grant_archive(fact.fact().digest()); }
    rig.time(100);
    let admitted = visible(rig.node.admit_captured_xbrl(&rig.credential, 501, &rig.scope, &XbrlBatchWrite {
        key: "whole-page700-instance", capture: &inputs.source, taxonomy: &taxonomy, mapping: &map, request: &request,
        respondent: &respondent, admission: &admission, convention, filing_act: &filing.act, sender_taint: &Label::public(),
        evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource { raw: inputs.witness.raw.as_ref().unwrap().clone(), committed: inputs.witness.committed },
            available_to_decider: AvailabilityTime::at(at(90)), public_at: Some(SupportedTime::at(at(-20))) },
    }, &registry(), &rig.fixture.context()).unwrap());
    assert_eq!(admitted.receipts.len(), 7); assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 1);
    assert!(admitted.receipts.iter().all(|receipt| receipt.committed == admitted.receipts[0].committed));
    let seeds: Vec<_> = Page700Line::ALL.into_iter().zip(&derived).map(|(line, fact)| {
        assert!(admitted.receipts.iter().any(|receipt| &receipt.fact == fact.fact().id()));
        Page700Seed { line, fact: fact.fact().id().clone() }
    }).collect();
    rig.time(110);
    let mapping = visible(rig.node.admit_page700_mapping(&rig.credential, 501, &rig.scope, &Page700MappingWrite {
        key: "atomic-page700-map", source: &inputs.mapping, anchor: &admitted.anchor, decided_at: at(110), available_to_decider: AvailabilityTime::at(at(110)),
        construction: id("signed-filed-components"), calendar_year: 2025, reporting_utc_offset_seconds: 0, seeds,
    }, &registry(), &rig.fixture.context()).unwrap());
    rig.time(120); let request = rig.request(&mapping, 120); let computed = visible(rig.compute(&request).unwrap());
    assert_eq!(computed.view.residual().minor(), -100); assert_eq!(computed.view.components().len(), 7);
    rig.grant_archive(computed.archive_digest); let receipt = visible(rig.record("atomic-cos", &request).unwrap()).receipt;
    let rig = rig.reopen(); assert_eq!(visible(rig.read(&receipt).unwrap()).view, computed.view);
}
