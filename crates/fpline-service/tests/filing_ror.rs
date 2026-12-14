//! Source-derived return RPCs over actual captured and admitted monetary XBRL.
//! The source/card/qualification handoffs below are synthetic regression data,
//! not live FERC mappings, independent oracle evidence or production approval.
#![cfg(feature = "m0")]
#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_ror/deployment.rs"] mod deployment;

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::{admission::*, extract::{ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef, DeltaRecord};
use fpline_object::CasStore;
use fpline_regscreen::ror_interval::*;
use fpline_runtime::storage::DurabilityClass;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, filing_store::*, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    ror_compute::{ReturnPopulationInput, ReturnPopulationSelector}, ror_store::*};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{Rational, Registry, RuntimeId};
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
use source_common::{Fixture, at, id, world};

const ENTRY: &str = "https://example.invalid/ror.xsd";
const REVIEW: &[u8] = b"Synthetic separate construction and concept review; C1 plant minus ADIT; C2 adds working capital and regulatory assets minus liabilities; synthetic C3 adds its separately mapped worksheet adjustment. No official Form 501-G interpretation or gate qualification.";
const VALUES: [&str; 7] = ["10000000", "120000000", "20000000", "5000000", "2000000", "1000000", "10000000"];
fn term_at(index: usize) -> ReturnTerm { match index {
    0 => ReturnTerm::OperatingIncome, 1 => ReturnTerm::NetUtilityPlant, 2 => ReturnTerm::AdIt,
    3 => ReturnTerm::WorkingCapital, 4 => ReturnTerm::RegulatoryAssets, 5 => ReturnTerm::RegulatoryLiabilities,
    6 => ReturnTerm::WorksheetAdjustment(id("synthetic-501g-adjustment")), _ => unreachable!(),
} }
fn schema() -> String {
    let concepts = (0..7).map(|index| format!(
        r#"<xs:element name="L{index}" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="{}" nillable="true"/>"#,
        if index == 0 { "duration" } else { "instant" })).collect::<String>();
    format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:ror">{concepts}</xs:schema>"#)
}
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn visible<T>(value: Projected<T>) -> T { match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic Page 700 input") } }
fn evidence(seconds: i64, bound: u64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(bound)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
    initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], hash(b"synthetic Page 700 source budget")).unwrap() }

struct Filing { cid: String, xml: String, map: String, witness: String, act: LegalFact, facts: Vec<AdmittedExtraction>, published: i64 }
impl Filing {
    fn new(cid: &str, values: [&str; 7], nil: Option<usize>, published: i64, vintage: FilingVintage) -> Self {
        let schema = schema();
        let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic", version: "1", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let pin = taxonomy.resolve(ENTRY).unwrap();
        let mut map = format!(r#"schema_version = 1
id = "synthetic-ror"
package_id = "synthetic"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
        let mut cells = String::new();
        for index in 0..7 {
            let period = if index == 0 { "annual" } else { "closing" };
            let page = if index == 0 { "114" } else { "110" };
            map.push_str(&format!(r#"
[[concepts]]
id = "slot{index}"
form = "2"
page = "{page}"
line = "{index}"
column = "current-year"
period = "{period}"
required = true
collected = true
concept = "{{urn:synthetic:ror}}L{index}"
declared_type = "{{http://www.xbrl.org/2003/instance}}monetaryItemType"
transform = "decimal"
unit = {{ measures = ["{{http://www.xbrl.org/2003/iso4217}}USD"], output = "USD", currency = "USD" }}
dimensions = []
authority = "synthetic:reviewed-ror-map"
"#));
            if nil == Some(index) { cells.push_str(&format!(r#"<t:L{index} contextRef="{period}" unitRef="usd" xsi:nil="true"/>"#)); }
            else { cells.push_str(&format!(r#"<t:L{index} contextRef="{period}" unitRef="usd" decimals="INF">{}</t:L{index}>"#, values[index])); }
        }
        let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="urn:synthetic:ror">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="annual"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">{cid}</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:context id="closing"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">{cid}</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:instant>2025-12-31</xbrli:instant></xbrli:period></xbrli:context>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>{cells}</xbrli:xbrl>"#);
        let mapping = ConceptMap::load(&map, sha256_bytes(map.as_bytes())).unwrap();
        let date = |value: &str| PeriodDate { lexical: value.into(), kind: PeriodDateKind::Date };
        let request = ExtractionRequest { form: FilingForm::Form2, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: cid.into(),
            effective_on: CivilDate::new(2025, 7, 1).unwrap(), periods: BTreeMap::from([
                ("annual".into(), XbrlPeriod::Duration { start: date("2025-01-01"), end: date("2025-12-31") }),
                ("closing".into(), XbrlPeriod::Instant(date("2025-12-31"))),
            ]) };
        let batch = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &mapping, &request).unwrap();
        let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
        let filing_id = id(&format!("synthetic-ror-{cid}-{published}"));
        let mut spec = records_common::legal_spec(&world(), at(published - 1).unix_seconds(), LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id(cid));
        spec.instrument = LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic issuer handoff".into() };
        spec.payload = LegalPayload::clause("synthetic Form 2 filing".into(), sha(xml.as_bytes())).unwrap();
        spec.time = LegalTime::new(SupportedTime::at(at(published - 1)), TimeInterval::new(at(-86_400), at(86_400)).unwrap(),
            AvailabilityTime::at(at(published)), evidence(published, 0));
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        spec.provenance.sources.insert(sha(xml.as_bytes()));
        spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(xml.as_bytes())), restrictions.clone())]);
        let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let admission = FilingAdmissionContext { world: world(), filing_id, vintage,
            publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly };
        let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: cid.into(),
            respondent: FilingRespondent::Cid(id(cid)), authority: sha(b"synthetic CID authority") };
        let facts = (0..7).map(|index| admit_xbrl(&batch, &format!("slot{index}"), 0, &respondent, &admission,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset") },
            &registry(), &act, &restrictions, &Label::public()).unwrap()).collect();
        let witness = format!("Synthetic publication source={} at={}", sha(xml.as_bytes()).to_hex(), at(published).unix_seconds());
        Self { cid: cid.into(), xml, map, witness, act, facts, published }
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
struct Inputs { raw: CaptureReceipt, witness: CaptureReceipt, source: CapturedBytes, proof: CapturedBytes, _review: CapturedBytes }
struct Rig { dir: PathBuf, node: ServiceNode, credential: SessionCredential, fixture: Fixture, plan: HarvestPlanSpec, scope: FilingDecisionScope, clock: Clock }
impl Rig {
    fn new(filings: &[&Filing]) -> Self {
        // Captures and interpretation evidence are synthetic text documents.
        // No remote endpoint is invoked.
        let text = source_common::registry(&["fixture.one"], source_common::ROBOTS).replace("format = \"csv\"", "format = \"txt\"");
        let mut fixture = Fixture::from_text(text, source_common::ROBOTS);
        let objects: Vec<_> = filings.iter().flat_map(|filing| [hash(filing.xml.as_bytes()), hash(filing.map.as_bytes()), hash(filing.witness.as_bytes()), hash(REVIEW), filing.act.id().digest()]
            .into_iter().chain(filing.facts.iter().map(|fact| fact.fact().digest()))).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        fixture.entitlements.push(EntitlementGrant { id: id("ror-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [id("analysis")].into_iter().collect(),
            access: EntitlementAccess::Content, validity: source_common::validity() });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec { dataset: id("synthetic-ror"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
            generation: 1, client: "fpline-source".into(), governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
            requests: vec![fixture.request()] };
        let clock = Clock { seconds: Arc::new(AtomicI64::new(0)), bound: Arc::new(AtomicU64::new(0)), fail: Arc::new(AtomicBool::new(false)) };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        #[cfg(unix)]
        let base = {
            use std::os::unix::fs::MetadataExt;
            let candidate = std::env::temp_dir();
            let uid = fpline_runtime::unix_peer::current_process_uid().unwrap_or(u32::MAX);
            let trusted = std::fs::canonicalize(&candidate).ok().is_some_and(|dir| {
                dir.ancestors().all(|ancestor| {
                    std::fs::symlink_metadata(ancestor).ok().is_some_and(|m| {
                        let sticky_root = m.uid() == 0 && m.mode() & 0o1000 != 0;
                        m.is_dir() && (m.uid() == uid || m.uid() == 0) && (m.mode() & 0o022 == 0 || sticky_root)
                    })
                })
            });
            if trusted { candidate } else { PathBuf::from("/tmp") }
        };
        #[cfg(not(unix))]
        let base = std::env::temp_dir();
        let dir = base.join(format!("fpline-filing-ror-rpc-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        }
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope { world: world(),
            context: id("CELL-FIL"), principal: id("reader"), observation_policy: hash(b"synthetic frozen ROR observation policy") } }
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
                permission.rights.id = id(&format!("ror.material.{}", material.rights().source));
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
        let review = self.capture(REVIEW, start + 20);
        let mut material = self.material(&[&raw, &witness, &review], start + 30).into_iter();
        Inputs { raw, witness, source: material.next().unwrap(), proof: material.next().unwrap(), _review: material.next().unwrap() }
    }
    fn admit(&mut self, filing: &Filing, inputs: &Inputs, index: usize, seconds: i64, replaces: Option<FilingFactId>) -> FilingCommit {
        self.admit_available(filing, inputs, index, seconds, replaces, AvailabilityTime::at(at(seconds - 1)))
    }
    #[allow(clippy::too_many_arguments)]
    fn admit_available(&mut self, filing: &Filing, inputs: &Inputs, index: usize, seconds: i64,
        replaces: Option<FilingFactId>, available: AvailabilityTime,
    ) -> FilingCommit {
        self.time(seconds);
        let key = format!("filing-{}-{}-{index}", filing.cid, filing.published);
        let write = FilingWrite { key: &key, extraction: &filing.facts[index], filing_act: &filing.act,
            source: RetainedFilingSource { raw: inputs.raw.raw.as_ref().unwrap().clone(), committed: inputs.raw.committed },
            evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource { raw: inputs.witness.raw.as_ref().unwrap().clone(), committed: inputs.witness.committed },
                available_to_decider: available, public_at: Some(SupportedTime::at(at(filing.published))) }, replaces };
        visible(self.node.admit_captured_filing(&self.credential, 501, &self.scope, &write,
            FilingMaterial { source: &inputs.source, witness: &inputs.proof }, &registry(), &self.fixture.context()).unwrap())
    }
    fn admit_all(&mut self, filing: &Filing, inputs: &Inputs, start: i64, previous: Option<&Filing>) -> String {
        let mut anchor = String::new();
        for index in 0..7 {
            anchor = self.admit(filing, inputs, index, start + index as i64,
                previous.map(|old| old.facts[index].fact().id().clone())).anchor;
        }
        anchor
    }
    fn reopen(self) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        Self { dir, node, fixture, plan, scope, clock, credential }
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode { ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [72; 32], None, Box::new(clock.clone())).unwrap() }
fn credential(node: &mut ServiceNode) -> SessionCredential { node.sessions_mut().issue("reader",
    [ServiceRoleCap::PublicRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead].into_iter().collect(), CallerSurface::Service, "fplined", 501) }


type Args = BTreeMap<String, JsonValue>;
fn configure(rig: &mut Rig, populations: &[ReturnPopulationInput]) {
    let config = FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone() },
    )])).unwrap().with_return_populations(populations.to_vec()).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}
fn population(rig: &Rig, filings: &[&Filing], anchor: &str, seconds: i64) -> ReturnPopulationInput {
    let cap = rig.node.ledger().head(ContextId::CellFil).seq;
    let cut = QueryCut::new(RuntimeId::parse(anchor).unwrap(), cap, at(seconds)).unwrap();
    let restrictions = SourceRestrictions { label: Label::public(),
        rights: RightsManifest::new(rig.fixture.current_rights.iter().map(|grant| grant.source)).unwrap() };
    let admission = FilingAdmission { sequence: cap, ordinal: 0, available_to_decider: AvailabilityTime::at(at(seconds)),
        witness: hash(REVIEW), restrictions };
    let members = filings.iter().map(|filing| {
        let cells = filing.facts.iter().enumerate().map(|(index, extraction)| {
            let fact = visible(extraction.fact().project(&rig.fixture.context()).unwrap()).unwrap();
            let selected = rig.node.read_admitted_filing(&rig.credential, 501, &rig.scope, &FilingRead {
                anchor: anchor.into(), cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
                policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(seconds))), decided_at: at(seconds),
                mode: FilingReadMode::Operational, require_fact: None,
            }, &registry(), &rig.fixture.context()).unwrap();
            let sources = match selected {
                Projected::Visible(Ok(selected)) => selected.material_source_sha256s().clone(),
                Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => BTreeSet::from([sha(filing.xml.as_bytes())]),
                Projected::NotFound => {
                    // These synthetic fixtures deliberately capture some
                    // filers without admitting their facts. No hidden
                    // committed fixture is allowed to masquerade as absent.
                    assert!(!rig.node.ledger().batches_for(ContextId::CellFil).iter()
                        .flat_map(|batch| &batch.deltas).any(|delta|
                            delta.kind == "filing.admitted" && delta.subject == fact.id().as_str()));
                    BTreeSet::from([sha(filing.xml.as_bytes())])
                },
                Projected::Visible(Err(error)) => panic!("synthetic population selection: {error}"),
                Projected::Redacted { .. } => panic!("synthetic population fixture must not hide an admitted cell"),
            };
            let mut binding = ReturnCellBinding { id: id(&format!("slot{index}")), term: term_at(index),
                position: if index == 0 { CellPosition::Annual } else { CellPosition::Closing },
                part_201_account: id(&format!("synthetic-account-{index}")), cell: fact.key().cell.clone(),
                extraction: fact.extraction().clone(), source_sha256s: sources, concept_receipt: None };
            binding.concept_receipt = Some(ConceptReceipt { concept_contract: hash(b"synthetic independently checked concept contract"),
                binding_digest: binding.binding_digest(), independent_check_sha256: sha(REVIEW) });
            binding
        }).collect();
        ReturnMemberSpec { respondent: FilingRespondent::Cid(id(&filing.cid)), cells }
    }).collect();
    let cards = [Construction::C1, Construction::C2, Construction::C3].into_iter().map(|kind| {
        let mut rate_base = BTreeMap::from([(ReturnTerm::NetUtilityPlant, Rational::ONE), (ReturnTerm::AdIt, Rational::from_integer(-1))]);
        if kind == Construction::C2 { rate_base.extend([(ReturnTerm::WorkingCapital, Rational::ONE),
            (ReturnTerm::RegulatoryAssets, Rational::ONE), (ReturnTerm::RegulatoryLiabilities, Rational::from_integer(-1))]); }
        if kind == Construction::C3 { rate_base.insert(term_at(6), Rational::ONE); }
        ConstructionCard { construction: kind, method: id(&format!("synthetic-{kind:?}")), metric: ReturnMetric::ReturnOnRateBase,
            base_timing: BaseTiming::Ending, tax_regime: TaxAllowanceRegime::Corporate,
            noi_definition: id("synthetic-filed-operating-income"), capital_structure_basis: id("total-capital"),
            debt_cost_basis: id("not-subtracted-for-total-capital"), effective: fpline_cos::annual_period(2025, 0).unwrap(),
            rate_base, operating_income: BTreeMap::from([(ReturnTerm::OperatingIncome, Rational::ONE)]),
            worksheet_501g: (kind == Construction::C3).then(|| id("synthetic-worksheet-not-official")),
            source_sha256: sha(REVIEW), admission: admission.clone() }
    }).collect();
    ReturnPopulationInput { mapping: ReturnPopulationMapping::from_admitted(ReturnPopulationSpec {
        id: id("synthetic-return-population"), recipe_digest: hash(b"synthetic ror recipe"), scope: rig.scope.clone(), cut,
        vintage_policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)), calendar_year: 2025, reporting_utc_offset_seconds: 0,
        cards, members, admission,
    }).unwrap(), sender_taint: Label::public() }
}
fn setup(filings: &[&Filing]) -> (Rig, Vec<Inputs>, ReturnPopulationInput, String) {
    let mut rig = Rig::new(filings);
    let inputs: Vec<_> = filings.iter().enumerate().map(|(i, filing)| rig.inputs(filing, 40 * i as i64)).collect();
    let mut anchor = String::new();
    for (i, (filing, input)) in filings.iter().zip(&inputs).enumerate() {
        anchor = rig.admit_all(filing, input, 400 + 10 * i as i64, None);
    }
    let seconds = 406 + 10 * (filings.len() as i64 - 1);
    let population = population(&rig, filings, &anchor, seconds);
    rig.time(seconds + 1); configure(&mut rig, std::slice::from_ref(&population));
    (rig, inputs, population, anchor)
}
fn args(cid: &str, anchor: &str) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("ror_interval")), ("company_id".into(), JsonValue::string(cid)),
    ("year".into(), JsonValue::unsigned(2025)), ("as_of".into(), JsonValue::string(anchor)),
    ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
fn call(rig: &mut Rig, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: key.map(str::to_owned) })
}
fn run(rig: &mut Rig, cid: &str, anchor: &str) -> ServiceReply { call(rig, "ratebase.screen", args(cid, anchor), None) }
fn stability_args(cid: &str, anchor: &str) -> Args {
    let mut request = args(cid, anchor);
    request.insert("recipe".into(), JsonValue::string("ror_stability"));
    request
}
fn ok(reply: &ServiceReply) { assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none()); }
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["interval", "min_return_exact", "constructions", "filing_inputs", "median_by_construction", "calculation_digest", "rank", "packet", "state", "cause"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden source exposed {key}");
    }
}
fn array(value: &JsonValue) -> &[JsonValue] { let JsonValue::Array(values) = value else { panic!("array required"); }; values }
fn key(family: &str, cid: &str, subject: &str) -> String { format!("fpline1:{}:{family}:{cid}:{subject}:FY2025:g0", world()) }
fn scoped_key_digest(key: &str) -> Digest {
    let world = world().to_string(); hash(format!("{}:{world}:6:reader:{key}", world.len()).as_bytes())
}
fn screen_body(reply: &ServiceReply, key: &str) -> Args {
    let mut data = reply.envelope.data().clone();
    for name in ["untrusted", "disclosure_policy_epoch", "disclosure_policy_digest"] { data.remove(name); }
    data.insert("report_year".into(), data["year"].clone());
    data.insert("cut_anchor_id".into(), data["input_anchor"].clone());
    data.insert("cut_anchor_digest".into(), data["input_anchor_digest"].clone());
    data.insert("write_key_digest".into(), JsonValue::string(scoped_key_digest(key).to_hex()));
    data
}
fn permit_body(rig: &mut Rig, populations: &[ReturnPopulationInput], body: &Args) {
    let digest = hash(&json::encode(&JsonValue::Object(body.clone())).unwrap());
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    configure(rig, populations);
}
fn packet_args(cid: &str, screen: &str) -> Args { BTreeMap::from([
    ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string(cid)),
    ("screen_ref".into(), JsonValue::string(screen)),
]) }
fn legacy_packet_body(screen: &ServiceReply, key: &str) -> Args {
    let data = screen.envelope.data();
    BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
        ("status".into(), JsonValue::string("screen-only-internal-draft")),
        ("anchor".into(), data["cut_anchor_id"].clone()), ("cut_anchor_digest".into(), data["cut_anchor_digest"].clone()),
        ("cell_fil_seq".into(), data["cell_fil_seq"].clone()), ("company_id".into(), data["company_id"].clone()),
        ("report_year".into(), data["report_year"].clone()), ("prepared_by".into(), JsonValue::string("reader")),
        ("summary_note".into(), JsonValue::string("Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.")),
        ("fact_count".into(), JsonValue::unsigned(array(&data["filing_inputs"]).len() as u64)),
        ("facts".into(), data["filing_inputs"].clone()), ("fact_scope".into(), JsonValue::string("declared_return_population")),
        ("source_evidence_schema".into(), JsonValue::string("fpline.ror-source/1")),
        ("screen_ref".into(), data["screen_id"].clone()), ("screen_cell_scr_seq".into(), data["cell_scr_seq"].clone()),
        ("screen_cas_blake3".into(), data["screen_cas_blake3"].clone()),
        ("write_key_digest".into(), JsonValue::string(scoped_key_digest(key).to_hex())),
    ])
}

// Whole-artifact permissions bind exact bytes. This fixture describes those
// bytes independently; the tests below separately assert the numerical result,
// unavailable-input causes, claim limits and the real retained read behavior.
fn packet_body(screen: &ServiceReply, key: &str) -> Args {
    let data = screen.envelope.data();
    let mut body = legacy_packet_body(screen, key);
    let object = |fields: Vec<(&str, JsonValue)>| JsonValue::Object(fields.into_iter()
        .map(|(key, value)| (key.to_owned(), value)).collect());
    let eligibility = data["eligibility"].as_str().unwrap();
    let cause = match eligibility {
        "refused_incomplete" => object(vec![
            ("reason", JsonValue::string("filing_incomplete")),
            ("refusal_code", JsonValue::unsigned(270)),
            ("missing_constructions", JsonValue::Array(array(&data["constructions"]).iter()
                .filter(|card| card.get("state").and_then(JsonValue::as_str) == Some("unavailable"))
                .map(|card| object(vec![
                    ("construction", card.get("id").unwrap().clone()),
                    ("cause", card.get("unavailable").unwrap().clone()),
                ])).collect())),
        ]),
        "excluded_c1_at_or_below_floor" | "undecidable_constructions_below_three" =>
            object(vec![("reason", JsonValue::string(eligibility))]),
        "eligible" => object(vec![
            ("reason", JsonValue::string("rank_and_staff_comparability_unqualified")),
            ("source_rank_refusal", data["rank_refusal"].clone()),
        ]),
        _ => panic!("unexpected return eligibility"),
    };
    let rank_refusal = if data["rank_refusal"] == JsonValue::Null {
        object(vec![("code", JsonValue::unsigned(271)),
            ("detail", object(vec![("reason", JsonValue::string("T-4:unqualified"))]))])
    } else { data["rank_refusal"].clone() };
    let deciles = match &data["rank"] {
        JsonValue::Null => JsonValue::Null,
        JsonValue::Object(ranks) => JsonValue::Object(ranks.iter().map(|(kind, row)| (kind.clone(), object(vec![
            ("best_decile", row.get("best_decile").unwrap().clone()),
            ("worst_decile", row.get("worst_decile").unwrap().clone()),
            ("population", row.get("population").unwrap().clone()),
        ]))).collect()),
        _ => panic!("unexpected rank shape"),
    };
    body.extend([
        ("result_schema".into(), JsonValue::string("fpline.packet.ror/1")),
        ("recipe".into(), JsonValue::string("ror_interval")),
        ("state".into(), JsonValue::string(if eligibility == "refused_incomplete" { "refused" } else { "undecidable" })),
        ("cause".into(), cause), ("screen_only".into(), JsonValue::Bool(true)),
        ("assured".into(), JsonValue::Bool(false)), ("reporting".into(), JsonValue::string("deciles_only")),
        ("rank".into(), JsonValue::Null), ("rank_refusal".into(), rank_refusal),
        ("deciles_by_construction".into(), deciles),
        ("rank_qualification".into(), object(vec![
            ("stage", JsonValue::string("GATE-RB-07/M1/t4")),
            ("status", JsonValue::string("not-evaluated")), ("qualified", JsonValue::Bool(false)),
            ("procedure_review", JsonValue::string("OPEN-GYM-STAT-2")),
        ])),
        ("staff_comparability".into(), object(vec![
            ("metric", JsonValue::string("earned_equity_return")), ("state", JsonValue::string("undecidable")),
            ("gate", JsonValue::string("KA-RB-GAS")), ("stage", JsonValue::string("rebuild")),
            ("status", JsonValue::string("not-evaluated")), ("qualified", JsonValue::Bool(false)),
        ])),
    ]);
    for name in ["metric", "label", "engine", "population_id", "recipe_digest", "mapping_digest",
        "calculation_digest", "decision_unix_seconds", "vintage", "period", "eligibility",
        "c1_floor_usd_minor", "constructions", "interval", "median_by_construction", "population_n",
        "declared_population", "excluded_population", "unavailable_population", "evidence_refs",
        "evidence_digests", "mapping_authority", "concept_gate", "staff_comparability_gate"] {
        body.insert(name.into(), data[name].clone());
    }
    for name in ["min_return_exact", "max_return_exact", "c1_return_exact", "c2_return_exact",
        "c3_return_exact", "c4_return_exact", "c5_return_exact", "mapping_admission",
        "population_declaration_digest", "population_archive_digest", "population_admission_input_digest",
        "population_declaration_cut", "population_declaration_cards", "population_sender_taint"] {
        if let Some(value) = data.get(name) { body.insert(name.into(), value.clone()); }
    }
    body
}

fn no_ordinal_rank(value: &JsonValue) {
    match value {
        JsonValue::Object(fields) => {
            for key in ["best_position", "worst_position"] { assert!(!fields.contains_key(key)); }
            for value in fields.values() { no_ordinal_rank(value); }
        },
        JsonValue::Array(values) => { for value in values { no_ordinal_rank(value); } },
        _ => {},
    }
}

struct PopulationCapture { source: CapturedBytes, anchor: String, decided_at: i64 }
fn latest_anchor(rig: &mut Rig) -> String {
    let reply = call(rig, "doctor.run", BTreeMap::new(), None); ok(&reply);
    reply.envelope.anchor().unwrap().to_owned()
}
fn capture_population(rig: &mut Rig, input: &ReturnPopulationInput, start: i64) -> PopulationCapture {
    let bytes = encode_return_population(input).unwrap();
    let digest = hash(&bytes);
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    for permission in &mut rig.fixture.spec.permissions { permission.rights.byte_objects.insert(digest); }
    rig.fixture.spec.epoch += 1;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    rig.time(start - 1); rig.fixture.usage.form = DisclosureForm::Artifact;
    let fixture = &rig.fixture;
    rig.node.with_governed_capture(id("reader"), config(), at(0), |store|
        store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(start - 1, 0))).unwrap();
    let receipt = rig.capture(&bytes, start);
    let source = rig.material(&[&receipt], start + 10).pop().unwrap();
    rig.time(start + 12);
    PopulationCapture { source, anchor: latest_anchor(rig), decided_at: start + 12 }
}
fn population_write<'a>(capture: &'a PopulationCapture, inputs: &'a [Inputs], key: &'a str) -> ReturnPopulationWrite<'a> {
    ReturnPopulationWrite { key, source: &capture.source,
        evidence: inputs.iter().flat_map(|input| [&input.source, &input.proof, &input._review]).collect(),
        anchor: &capture.anchor, decided_at: at(capture.decided_at),
        available_to_decider: AvailabilityTime::at(at(capture.decided_at)) }
}
fn admit_population(rig: &mut Rig, inputs: &[Inputs], capture: &PopulationCapture, key: &str) -> ReturnPopulationCommit {
    let write = population_write(capture, inputs, key);
    visible(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &write,
        &registry(), &rig.fixture.context()).unwrap())
}
fn population_selector(rig: &Rig, commit: &ReturnPopulationCommit) -> ReturnPopulationSelector {
    ReturnPopulationSelector { scope: rig.scope.clone(), calendar_year: 2025,
        mapping: commit.receipt.committed, sender_taint: Label::public() }
}
fn configure_mappings(rig: &mut Rig, mappings: &[ReturnPopulationSelector]) {
    let config = FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone() },
    )])).unwrap().with_return_mappings(mappings.to_vec()).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}
fn permit_mapping_body(rig: &mut Rig, mappings: &[ReturnPopulationSelector], body: &Args) {
    let digest = hash(&json::encode(&JsonValue::Object(body.clone())).unwrap());
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    configure_mappings(rig, mappings);
}
fn population_request(commit: &ReturnPopulationCommit) -> ReturnPopulationRequest {
    ReturnPopulationRequest { mapping: commit.receipt.committed, anchor: commit.anchor.clone(),
        decided_at: commit.receipt.record_time.observed_at() }
}

#[test]
fn captured_form2_population_drives_exact_constructions_medians_and_ranks_without_writing() {
    let middle = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[0] = "5000000";
    let low = Filing::new("C000102", values, None, -20, FilingVintage::OriginallyFiled);
    values[0] = "20000000";
    let high = Filing::new("C000103", values, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, _, cut) = setup(&[&middle, &low, &high]);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let result = run(&mut rig, "C000101", &cut); ok(&result);
    let data = result.envelope.data();
    assert_eq!(data["min_return_exact"], JsonValue::string("1/11"));
    assert_eq!(data["max_return_exact"], JsonValue::string("1/10"));
    assert_eq!(data["c2_return_exact"], JsonValue::string("5/53"));
    assert_eq!(data["label"], JsonValue::string("total-capital ROR screen"));
    assert_eq!(data["population_n"], JsonValue::unsigned(3));
    assert_eq!(array(&data["constructions"]).len(), 3);
    assert_eq!(array(&data["filing_inputs"]).len(), 21);
    assert_eq!(data["median_by_construction"].get("C2").unwrap().get("value_exact"), Some(&JsonValue::string("5/53")));
    assert_eq!(data["rank"], JsonValue::Null);
    assert_eq!(data["rank_refusal"].get("detail").unwrap().get("reason"), Some(&JsonValue::string("spans_median")));
    for row in array(&data["filing_inputs"]) {
        assert!(row.get("fact_id").unwrap().as_str().unwrap().starts_with("ff_"));
        assert!(row.get("provenance").is_some());
        assert!(row.get("committed").unwrap().get("seq").is_some());
    }
    let mut ranked = args("C000103", &cut); ranked.insert("rank".into(), JsonValue::Bool(true));
    let ranked = call(&mut rig, "ratebase.screen", ranked, None); ok(&ranked);
    assert_eq!(ranked.envelope.data()["rank"].get("C1").unwrap().get("best_position"), Some(&JsonValue::unsigned(1)));
    let repeat = run(&mut rig, "C000101", &cut);
    assert_eq!(result.envelope.encode_line().unwrap(), repeat.envelope.encode_line().unwrap());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn t4_never_grants_rank_even_for_an_unchanged_top_set() {
    let low = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[0] = "20000000";
    let high = Filing::new("C000102", values, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, _, cut) = setup(&[&low, &high]);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let source = run(&mut rig, &high.cid, &cut); ok(&source);
    let mut request = stability_args(&high.cid, &cut);
    let result = call(&mut rig, "ratebase.screen", request.clone(), None); ok(&result);
    let data = result.envelope.data();
    for key in ["year", "input_anchor_digest", "calculation_digest", "mapping_digest", "filing_inputs", "interval"] {
        assert_eq!(data[key], source.envelope.data()[key]);
    }
    assert_eq!(data["recipe"], JsonValue::string("ror_stability"));
    assert!(!data.contains_key("rank"));
    let diag = &data["stability"];
    assert_eq!(diag.get("status"), Some(&JsonValue::string("measured_unqualified")));
    assert_eq!(diag.get("qualified"), Some(&JsonValue::Bool(false)));
    assert_eq!(diag.get("reporting"), Some(&JsonValue::string("deciles_only")));
    assert_eq!(diag.get("common_population"), Some(&JsonValue::unsigned(2)));
    assert_eq!(diag.get("decile_interval").unwrap().get("best"), Some(&JsonValue::unsigned(1)));
    let churn = diag.get("three_way").unwrap();
    assert_eq!(churn.get("union_n"), Some(&JsonValue::unsigned(1)));
    assert_eq!(churn.get("churn_exact"), Some(&JsonValue::string("0/1")));
    assert_eq!(diag.get("pairwise").unwrap().get("C1_C3"), Some(churn));
    let repeat = call(&mut rig, "ratebase.screen", request.clone(), None); ok(&repeat);
    assert_eq!(repeat.envelope.encode_line().unwrap(), result.envelope.encode_line().unwrap());
    let question = call(&mut rig, "question.run", Args::from([
        ("question_id".into(), JsonValue::string("Q-RATES-03")),
        ("company_id".into(), request["company_id"].clone()),
        ("year".into(), request["year"].clone()),
        ("as_of".into(), request["as_of"].clone()),
    ]), None);
    ok(&question);
    let answer = question.envelope.data();
    assert_eq!(answer["pinned_anchor"], JsonValue::string(&cut));
    assert_eq!(answer["authority_unchanged"], JsonValue::Bool(true));
    assert_eq!(answer["next_action"], JsonValue::Null);
    let steps = array(&answer["steps"]);
    assert_eq!(steps.len(), 1);
    let nested = steps[0].get("envelope").unwrap().get("data").unwrap();
    assert_eq!(nested.get("stability"), Some(diag));
    assert_eq!(nested.get("interval"), Some(&data["interval"]));
    assert!(nested.get("rank").is_none());
    request.insert("rank".into(), JsonValue::Bool(true));
    let blocked = call(&mut rig, "ratebase.screen", request.clone(), None); refused(&blocked, 271);
    assert!(!blocked.envelope.data().contains_key("rank"));
    assert_eq!(blocked.envelope.data()["stability_digest"], data["stability_digest"]);
    assert_eq!(blocked.envelope.data()["rank_refusal"].get("detail").unwrap().get("reason"),
        Some(&JsonValue::string("T-4:unqualified")));
    request.insert("qualified".into(), JsonValue::Bool(true));
    refused(&call(&mut rig, "ratebase.screen", request, None), 201);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn inclusive_median_rank_refusal_keeps_the_interval_and_register_envelope_without_writing() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, _, cut) = setup(&[&filing]);
    let mut request = args(&filing.cid, &cut); request.insert("rank".into(), JsonValue::Bool(true));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let result = call(&mut rig, "ratebase.screen", request.clone(), None); refused(&result, 271);
    assert_eq!(result.envelope.data()["min_return_exact"], JsonValue::string("1/11"));
    assert_eq!(result.envelope.data()["max_return_exact"], JsonValue::string("1/10"));
    let registered = call(&mut rig, "ratebase.screen.register", request, Some(&key("rsc", &filing.cid, "ror_interval")));
    refused(&registered, 271); assert_eq!(registered.envelope.data(), result.envelope.data());
    let encoded = registered.envelope.encode_line().unwrap();
    assert_eq!(fpline_envelope::validate_ndjson(&encoded).unwrap(), registered.envelope);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn exact_floor_and_missing_or_unqualified_constructions_never_emit_a_point_or_two_construction_interval() {
    let mut values = VALUES; values[1] = "70000000";
    let floor = Filing::new("C000101", values, None, -20, FilingVintage::OriginallyFiled);
    let missing = Filing::new("C000102", VALUES, Some(3), -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&floor, &missing]);
    let result = run(&mut rig, &floor.cid, &cut); ok(&result);
    assert_eq!(result.envelope.data()["eligibility"], JsonValue::string("excluded_c1_at_or_below_floor"));
    assert_eq!(result.envelope.data()["interval"], JsonValue::Null);
    assert!(!result.envelope.data().contains_key("min_return_exact"));
    let result = run(&mut rig, &missing.cid, &cut); refused(&result, 270);
    assert_eq!(result.envelope.data()["interval"], JsonValue::Null);
    assert_eq!(array(&result.envelope.data()["constructions"])[1].get("unavailable").unwrap().get("reason"),
        Some(&JsonValue::string("reported_nil")));
    let mut spec = population.mapping.spec().clone();
    for binding in &mut spec.members[1].cells { binding.concept_receipt = None; }
    let unqualified = ReturnPopulationInput { mapping: ReturnPopulationMapping::from_admitted(spec).unwrap(), sender_taint: Label::public() };
    configure(&mut rig, &[unqualified]);
    let result = run(&mut rig, &missing.cid, &cut); refused(&result, 270);
    assert_eq!(result.envelope.data()["interval"], JsonValue::Null);
    assert_eq!(array(&result.envelope.data()["constructions"])[2].get("unavailable").unwrap().get("reason"),
        Some(&JsonValue::string("concept_not_qualified")));
}

#[test]
fn wire_cannot_supply_money_medians_source_cards_or_another_owner_population() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&filing]);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    for field in ["operating_income_cents", "comparison_median", "cards", "fact_ids", "rights", "population_id"] {
        let mut request = args(&filing.cid, &cut); request.insert(field.into(), JsonValue::string("1"));
        let result = call(&mut rig, "ratebase.screen", request, None); refused(&result, 201); hidden(&result);
    }
    let mut request = args(&filing.cid, &cut); request.remove("vintage");
    refused(&call(&mut rig, "ratebase.screen", request, None), 221);
    let mut request = args(&filing.cid, &cut); request.insert("metric".into(), JsonValue::string("earned_equity_return"));
    refused(&call(&mut rig, "ratebase.screen", request, None), 103);
    hidden(&run(&mut rig, "C999999", &cut));
    let cfg = FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone() },
    )])).unwrap();
    assert!(cfg.with_return_populations(vec![population.clone(), population]).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn a_missing_declared_filer_does_not_shrink_rank_coverage_or_disappear() {
    let first = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[0] = "20000000";
    let second = Filing::new("C000102", values, None, -20, FilingVintage::OriginallyFiled);
    let missing = Filing::new("C000103", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut rig = Rig::new(&[&first, &second, &missing]);
    let one = rig.inputs(&first, 0); let two = rig.inputs(&second, 40); let three = rig.inputs(&missing, 80);
    rig.admit_all(&first, &one, 400, None);
    let cut = rig.admit_all(&second, &two, 410, None);
    let population = population(&rig, &[&first, &second, &missing], &cut, 416);
    rig.time(417); configure(&mut rig, std::slice::from_ref(&population));
    let result = run(&mut rig, &second.cid, &cut); ok(&result);
    assert_eq!(result.envelope.data()["declared_population"], JsonValue::unsigned(3));
    assert_eq!(result.envelope.data()["population_n"], JsonValue::unsigned(2));
    assert_eq!(result.envelope.data()["unavailable_population"], JsonValue::unsigned(1));
    assert_eq!(result.envelope.data()["rank_refusal"].get("detail").unwrap().get("reason"),
        Some(&JsonValue::string("incomplete_population")));
    let absent = run(&mut rig, &missing.cid, &cut); refused(&absent, 270);
    assert_eq!(absent.envelope.data()["interval"], JsonValue::Null);

    // The same absent filer must survive actual declaration admission and
    // restart. Its source bytes remain mandatory even without a FilingFact.
    let archive = capture_population(&mut rig, &population, 600);
    let commit = admit_population(&mut rig, &[one, two, three], &archive, "cohort-with-unadmitted-filer");
    let selector = population_selector(&rig, &commit);
    configure_mappings(&mut rig, std::slice::from_ref(&selector));
    let durable = run(&mut rig, &second.cid, &commit.anchor); ok(&durable);
    let stability = stability_args(&second.cid, &commit.anchor);
    let incomplete = call(&mut rig, "ratebase.screen", stability.clone(), None); ok(&incomplete);
    let diag = &incomplete.envelope.data()["stability"];
    assert_eq!(diag.get("status"), Some(&JsonValue::string("NOT-RUN")));
    assert_eq!(diag.get("reason"), Some(&JsonValue::string("incomplete_c1_c2_c3")));
    assert!(diag.get("three_way").is_none());
    assert!(diag.get("decile_interval").is_none());
    assert_eq!(incomplete.envelope.data()["population_archive_digest"], durable.envelope.data()["population_archive_digest"]);
    assert_eq!(durable.envelope.data()["declared_population"], JsonValue::unsigned(3));
    assert_eq!(durable.envelope.data()["population_n"], JsonValue::unsigned(2));
    assert_eq!(durable.envelope.data()["unavailable_population"], JsonValue::unsigned(1));
    assert_eq!(durable.envelope.data()["rank_refusal"].get("detail").unwrap().get("reason"),
        Some(&JsonValue::string("incomplete_population")));
    assert_eq!(array(&durable.envelope.data()["filing_inputs"]).len(), 14);
    let mut rig = rig.reopen(); configure_mappings(&mut rig, std::slice::from_ref(&selector));
    let reread = run(&mut rig, &second.cid, &commit.anchor); ok(&reread);
    let replay = call(&mut rig, "ratebase.screen", stability.clone(), None); ok(&replay);
    assert_eq!(replay.envelope.data()["stability_digest"], incomplete.envelope.data()["stability_digest"]);
    assert_eq!(reread.envelope.data()["calculation_digest"], durable.envelope.data()["calculation_digest"]);
    assert_eq!(reread.envelope.data()["declared_population"], JsonValue::unsigned(3));
    let absent = run(&mut rig, &missing.cid, &commit.anchor); refused(&absent, 270);
    assert_eq!(absent.envelope.data()["interval"], JsonValue::Null);
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(missing.xml.as_bytes()).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    configure_mappings(&mut rig, &[selector]);
    hidden(&run(&mut rig, &second.cid, &commit.anchor));
    let denied = call(&mut rig, "ratebase.screen", stability, None); hidden(&denied);
    assert!(!denied.envelope.data().contains_key("stability"));
    assert!(!denied.envelope.data().contains_key("stability_digest"));
    hidden(&run(&mut rig, &missing.cid, &commit.anchor));
}

#[test]
fn source_and_concept_permissions_hide_incomplete_diagnostics_before_damaged_cas_reads() {
    for withdrawal in ["raw", "review", "internal"] {
        let filing = Filing::new("C000101", VALUES, Some(3), -20, FilingVintage::OriginallyFiled);
        let (mut rig, inputs, population, cut) = setup(&[&filing]);
        let incomplete = run(&mut rig, &filing.cid, &cut); refused(&incomplete, 270);
        assert!(incomplete.envelope.data().contains_key("constructions"));
        if withdrawal == "internal" { rig.fixture.entitlements.clear(); }
        else {
            let source = if withdrawal == "raw" { sha(filing.xml.as_bytes()) } else { sha(REVIEW) };
            rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != source.as_bytes());
        }
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        configure(&mut rig, std::slice::from_ref(&population));
        let hidden_before = run(&mut rig, &filing.cid, &cut); hidden(&hidden_before);
        let root = rig.node.cas().root_path(inputs[0].source.receipt().raw.as_ref().unwrap().cas_root);
        fs::rename(&root, root.with_extension("withheld")).unwrap();
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        let hidden_after = run(&mut rig, &filing.cid, &cut); hidden(&hidden_after);
        assert_eq!(hidden_before.envelope.encode_line().unwrap(), hidden_after.envelope.encode_line().unwrap());
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
        fs::rename(root.with_extension("withheld"), root).unwrap();
    }
}

#[test]
fn screen_and_packet_require_whole_body_rights_and_replay_actual_population_evidence_after_restart() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&filing]);
    let populations = [population];
    let computed = run(&mut rig, &filing.cid, &cut); ok(&computed);
    let screen_key = key("rsc", &filing.cid, "ror_interval");
    let before = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let denied = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); hidden(&denied);
    assert_eq!(rig.node.ledger().all_heads(), before); assert_eq!(rig.node.cas().published_roots(), &roots);
    let expected_screen = screen_body(&computed, &screen_key);
    permit_body(&mut rig, &populations, &expected_screen);
    let registered = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let screen_root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    let (_, bytes) = rig.node.cas().get_verified(screen_root).unwrap();
    assert_eq!(json::parse(&bytes).unwrap(), JsonValue::Object(expected_screen));
    let referenced = rig.node.ledger().batches_for(ContextId::CellScr).last().unwrap().deltas[0].refs.len();
    assert!(referenced >= 7, "screen must retain every actual filing and source dependency");
    let after_screen = rig.node.ledger().all_heads();
    let replay = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().all_heads(), after_screen);

    let packet_key = key("pkt", &filing.cid, &screen_id);
    let packet_request = packet_args(&filing.cid, &screen_id);
    let roots = rig.node.cas().published_roots().clone();
    let denied = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); hidden(&denied);
    assert_eq!(rig.node.ledger().all_heads(), after_screen); assert_eq!(rig.node.cas().published_roots(), &roots);
    let expected_packet = packet_body(&registered, &packet_key);
    permit_body(&mut rig, &populations, &expected_packet);
    let packet = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); ok(&packet);
    assert_eq!(packet.envelope.data()["fact_count"], JsonValue::unsigned(7));
    assert_eq!(packet.envelope.data()["state"], JsonValue::string("undecidable"));
    let packet_id = packet.envelope.data()["packet_id"].as_str().unwrap().to_owned();
    let packet_root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    let (_, bytes) = rig.node.cas().get_verified(packet_root).unwrap();
    assert_eq!(json::parse(&bytes).unwrap(), JsonValue::Object(expected_packet.clone()));
    let packet_heads = rig.node.ledger().all_heads();
    let replay = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let explain = call(&mut rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&packet_id))]), None);
    ok(&explain); assert_eq!(explain.envelope.data()["kind"], JsonValue::string("evidence_packet"));
    assert_eq!(explain.envelope.data()["screen_ref"], JsonValue::string(&screen_id));
    assert_eq!(explain.envelope.data()["cut_anchor_id"], JsonValue::string(&cut));
    let rendered = &explain.envelope.data()["packet"];
    assert_eq!(rendered, &JsonValue::Object(expected_packet.clone()));
    assert_eq!(rendered.get("min_return_exact"), Some(&JsonValue::string("1/11")));
    assert_eq!(rendered.get("max_return_exact"), Some(&JsonValue::string("1/10")));
    assert_eq!(rendered.get("c2_return_exact"), Some(&JsonValue::string("5/53")));
    assert_eq!(rendered.get("metric"), Some(&JsonValue::string("return_on_rate_base")));
    assert_eq!(rendered.get("rank"), Some(&JsonValue::Null));
    assert_eq!(rendered.get("rank_refusal").unwrap().get("detail").unwrap().get("reason"),
        Some(&JsonValue::string("spans_median")));
    assert_eq!(rendered.get("staff_comparability").unwrap().get("state"), Some(&JsonValue::string("undecidable")));
    no_ordinal_rank(rendered);
    let envelope = explain.envelope.to_value().unwrap();
    let JsonValue::Object(flags) = envelope.get("flags").unwrap() else { panic!("typed flags"); };
    assert_eq!(flags.len(), 10); assert!(flags.values().all(|flag| flag == &JsonValue::Bool(false)));
    let packet_anchor = explain.envelope.anchor().unwrap().to_owned();
    let lookup = |id: &str, at: &str| BTreeMap::from([
        ("id".into(), JsonValue::string(id)), ("as_of".into(), JsonValue::string(at)),
    ]);
    let screen = call(&mut rig, "explain.id", lookup(&screen_id, &packet_anchor), None);
    ok(&screen);
    assert_eq!(screen.envelope.data()["cas_blake3"], JsonValue::string(screen_root.to_hex()));
    assert_eq!(screen.envelope.data()["cut_anchor_id"], JsonValue::string(&cut));
    let fact_ids = &screen.envelope.data()["filing_fact_ids"];
    assert_eq!(array(fact_ids).len(), 7);
    assert_eq!(explain.envelope.data().get("filing_fact_ids"), Some(fact_ids));
    for id in [&packet_id, &screen_id] {
        let before_commit = call(&mut rig, "explain.id", lookup(id, &cut), None);
        assert_eq!(before_commit.envelope.refusal().unwrap().title(), "RecordNotFound");
        assert_eq!(before_commit.envelope.anchor(), Some(cut.as_str()));
    }
    assert_eq!(rig.node.ledger().all_heads(), packet_heads);

    let mut rig = rig.reopen();
    hidden(&call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)));
    configure(&mut rig, &populations);
    let reread = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&reread);
    assert_eq!(reread.envelope.data()["screen_id"], JsonValue::string(&screen_id));
    let reread = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); ok(&reread);
    assert_eq!(reread.envelope.data()["outcome_json"], replay.envelope.data()["outcome_json"]);
    let reread = call(&mut rig, "explain.id", lookup(&packet_id, &packet_anchor), None); ok(&reread);
    assert_eq!(reread.envelope.data()["packet"], *rendered);

    // Individual source/screen permissions cannot substitute for permission
    // to render the complete packet artifact after a policy change.
    let digest = hash(&bytes);
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.remove(&digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); configure(&mut rig, &populations);
    ok(&call(&mut rig, "explain.id", lookup(&screen_id, &packet_anchor), None));
    hidden(&call(&mut rig, "explain.id", lookup(&packet_id, &packet_anchor), None));
    hidden(&call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)));
    permit_body(&mut rig, &populations, &expected_packet);
    ok(&call(&mut rig, "explain.id", lookup(&packet_id, &packet_anchor), None));

    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(REVIEW).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); configure(&mut rig, &populations);
    let before = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    hidden(&call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)));
    hidden(&call(&mut rig, "packet.prepare", packet_request, Some(&packet_key)));
    hidden(&call(&mut rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&packet_id))]), None));
    for id in [&screen_id, &packet_id] {
        let denied = call(&mut rig, "explain.id", lookup(id, &packet_anchor), None);
        let absent = call(&mut rig, "explain.id", lookup("rsc_0000000000000000", &packet_anchor), None);
        assert_eq!(denied.envelope, absent.envelope);
    }
    assert_eq!(rig.node.ledger().all_heads(), before); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn source_return_packet_preserves_the_interval_but_never_promotes_an_unqualified_ordinal_rank() {
    let low = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[0] = "20000000";
    let high = Filing::new("C000102", values, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&low, &high]);
    let populations = [population];
    let computed = run(&mut rig, &high.cid, &cut); ok(&computed);
    assert_eq!(computed.envelope.data()["rank"].get("C1").unwrap().get("best_position"),
        Some(&JsonValue::unsigned(1)));
    let screen_key = key("rsc", &high.cid, "ror_interval");
    permit_body(&mut rig, &populations, &screen_body(&computed, &screen_key));
    let screen = call(&mut rig, "ratebase.screen.register", args(&high.cid, &cut), Some(&screen_key)); ok(&screen);
    let screen_id = screen.envelope.data()["screen_id"].as_str().unwrap();
    let packet_key = key("pkt", &high.cid, screen_id);
    let expected = packet_body(&screen, &packet_key);
    permit_body(&mut rig, &populations, &expected);
    let request = packet_args(&high.cid, screen_id);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    assert_eq!(packet.envelope.data()["state"], JsonValue::string("undecidable"));
    let lookup = Args::from([("id".into(), packet.envelope.data()["packet_id"].clone())]);
    let explained = call(&mut rig, "explain.id", lookup.clone(), None); ok(&explained);
    let body = &explained.envelope.data()["packet"];
    assert_eq!(body.get("min_return_exact"), Some(&JsonValue::string("2/11")));
    assert_eq!(body.get("max_return_exact"), Some(&JsonValue::string("1/5")));
    assert_eq!(body.get("c2_return_exact"), Some(&JsonValue::string("10/53")));
    assert_eq!(body.get("constructions"), computed.envelope.data().get("constructions"));
    assert_eq!(body.get("facts"), computed.envelope.data().get("filing_inputs"));
    assert_eq!(array(body.get("facts").unwrap()).len(), 14);
    assert_eq!(body.get("declared_population"), Some(&JsonValue::unsigned(2)));
    assert_eq!(body.get("calculation_digest"), computed.envelope.data().get("calculation_digest"));
    assert_eq!(body.get("rank"), Some(&JsonValue::Null));
    assert_eq!(body.get("rank_refusal").unwrap().get("code"), Some(&JsonValue::unsigned(271)));
    assert_eq!(body.get("rank_refusal").unwrap().get("detail").unwrap().get("reason"),
        Some(&JsonValue::string("T-4:unqualified")));
    assert_eq!(body.get("reporting"), Some(&JsonValue::string("deciles_only")));
    assert_eq!(body.get("deciles_by_construction").unwrap().get("C1").unwrap().get("best_decile"),
        Some(&JsonValue::unsigned(5)));
    assert_eq!(body.get("deciles_by_construction").unwrap().get("C3").unwrap().get("population"),
        Some(&JsonValue::unsigned(2)));
    assert_eq!(body.get("rank_qualification").unwrap().get("qualified"), Some(&JsonValue::Bool(false)));
    assert_eq!(body.get("staff_comparability").unwrap().get("state"), Some(&JsonValue::string("undecidable")));
    assert_eq!(body.get("assured"), Some(&JsonValue::Bool(false)));
    assert_eq!(body.get("screen_only"), Some(&JsonValue::Bool(true)));
    no_ordinal_rank(body);
    let mut rig = rig.reopen(); configure(&mut rig, &populations);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "packet.prepare", request, Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["state"], JsonValue::string("undecidable"));
    let reread = call(&mut rig, "explain.id", lookup, None); ok(&reread);
    assert_eq!(reread.envelope.data()["packet"], *body);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn incomplete_source_return_prepares_a_refused_packet_with_missing_constructions_and_replays_after_restart() {
    let filing = Filing::new("C000101", VALUES, Some(3), -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&filing]);
    let populations = [population];
    let computed = run(&mut rig, &filing.cid, &cut); refused(&computed, 270);
    let screen_key = key("rsc", &filing.cid, "ror_interval");
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let mut ranked = args(&filing.cid, &cut); ranked.insert("rank".into(), JsonValue::Bool(true));
    refused(&call(&mut rig, "ratebase.screen.register", ranked, Some(&screen_key)), 271);
    hidden(&call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    permit_body(&mut rig, &populations, &screen_body(&computed, &screen_key));
    let screen = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&screen);
    assert_eq!(screen.envelope.data()["eligibility"], JsonValue::string("refused_incomplete"));
    assert_eq!(screen.envelope.data()["interval"], JsonValue::Null);
    let screen_id = screen.envelope.data()["screen_id"].as_str().unwrap();
    let packet_key = key("pkt", &filing.cid, screen_id);
    let expected = packet_body(&screen, &packet_key);
    permit_body(&mut rig, &populations, &expected);
    let request = packet_args(&filing.cid, screen_id);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    assert_eq!(packet.envelope.data()["state"], JsonValue::string("refused"));
    assert_eq!(packet.envelope.data()["cause"].get("refusal_code"), Some(&JsonValue::unsigned(270)));
    let lookup = Args::from([("id".into(), packet.envelope.data()["packet_id"].clone())]);
    let explained = call(&mut rig, "explain.id", lookup.clone(), None); ok(&explained);
    let body = &explained.envelope.data()["packet"];
    assert_eq!(body.get("interval"), Some(&JsonValue::Null));
    assert!(body.get("min_return_exact").is_none()); assert!(body.get("max_return_exact").is_none());
    assert_eq!(body.get("population_n"), Some(&JsonValue::unsigned(0)));
    assert_eq!(body.get("declared_population"), Some(&JsonValue::unsigned(1)));
    assert_eq!(body.get("unavailable_population"), Some(&JsonValue::unsigned(1)));
    let missing = array(body.get("cause").unwrap().get("missing_constructions").unwrap());
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].get("construction"), Some(&JsonValue::string("C2")));
    assert_eq!(missing[0].get("cause").unwrap().get("reason"), Some(&JsonValue::string("reported_nil")));
    let cards = array(body.get("constructions").unwrap());
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0].get("return_exact"), Some(&JsonValue::string("1/10")));
    assert_eq!(cards[1].get("state"), Some(&JsonValue::string("unavailable")));
    assert_eq!(cards[2].get("return_exact"), Some(&JsonValue::string("1/11")));
    assert_eq!(body.get("facts"), computed.envelope.data().get("filing_inputs"));
    no_ordinal_rank(body);
    let mut rig = rig.reopen(); configure(&mut rig, &populations);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "packet.prepare", request, Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["state"], JsonValue::string("refused"));
    let reread = call(&mut rig, "explain.id", lookup, None); ok(&reread);
    assert_eq!(reread.envelope.data()["packet"], *body);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

/// Retain adversarial bytes to exercise the actual archive reader. Successful
/// packet production in these tests always uses packet.prepare above.
fn append_packet_archive(rig: &mut Rig, screen: &ServiceReply, body: Args, label: &str) -> String {
    let bytes = json::encode_object(&body).unwrap();
    let root = CasStore::open(rig.dir.join("cas")).unwrap().put_bytes(&bytes).unwrap().0.root;
    let id = format!("pkt_{}", &root.to_hex()[..16]);
    let screen_id = screen.envelope.data()["screen_id"].as_str().unwrap();
    let batch = rig.node.ledger().batches_for(ContextId::CellScr).iter()
        .find(|batch| batch.deltas.iter().any(|delta| delta.subject == screen_id && delta.kind == "screen.ratebase")).unwrap();
    let screen_ref = ContextRef { context: ContextId::CellScr, seq: batch.seq, digest: batch.digest() };
    let writer = rig.node.ledger().writer_owner(ContextId::CellScr).unwrap().to_owned();
    let time = rig.clock.observe().unwrap();
    rig.node.ledger_mut().append_batch(ContextId::CellScr, label, writer, "packet-regression",
        hash(b"synthetic retained packet boundary"), DurabilityClass::Durable,
        vec![DeltaRecord { subject: id.clone(), kind: "packet.ratebase".into(), lane: "operator".into(),
            cas_root: Some(root), refs: vec![screen_ref], payload: bytes }], vec![], Some(time)).unwrap();
    id
}

#[test]
fn retained_packet_reader_rejects_changed_results_and_preserves_legacy_metadata_only_reads() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&filing]);
    let populations = [population];
    let computed = run(&mut rig, &filing.cid, &cut); ok(&computed);
    let screen_key = key("rsc", &filing.cid, "ror_interval");
    permit_body(&mut rig, &populations, &screen_body(&computed, &screen_key));
    let screen = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&screen);
    let screen_id = screen.envelope.data()["screen_id"].as_str().unwrap();
    let packet_key = key("pkt", &filing.cid, screen_id);
    let expected = packet_body(&screen, &packet_key);
    permit_body(&mut rig, &populations, &expected);
    let packet = call(&mut rig, "packet.prepare", packet_args(&filing.cid, screen_id), Some(&packet_key)); ok(&packet);
    let valid_id = packet.envelope.data()["packet_id"].as_str().unwrap().to_owned();
    let mut altered_ids = Vec::new();
    for (name, value) in [
        ("interval", JsonValue::Object(Args::from([
            ("lower_exact".into(), JsonValue::string("1/2")), ("upper_exact".into(), JsonValue::string("1/1")),
        ]))),
        ("rank", JsonValue::Object(Args::from([("best_position".into(), JsonValue::unsigned(1))]))),
        ("state", JsonValue::string("consistent")),
        ("staff_comparability", JsonValue::Object(Args::from([("qualified".into(), JsonValue::Bool(true))]))),
        ("earned_equity_return_exact", JsonValue::string("1/2")),
    ] {
        let mut body = expected.clone(); body.insert(name.into(), value);
        permit_body(&mut rig, &populations, &body);
        altered_ids.push(append_packet_archive(&mut rig, &screen, body, &format!("altered-{name}")));
    }
    let legacy = legacy_packet_body(&screen, &packet_key);
    permit_body(&mut rig, &populations, &legacy);
    let legacy_id = append_packet_archive(&mut rig, &screen, legacy, "legacy-packet");
    // Startup publishes the actual appended cut, so all adversarial records
    // are inside the served anchor rather than accidentally hidden by age.
    let mut rig = rig.reopen(); configure(&mut rig, &populations);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let lookup = |id: &str| Args::from([("id".into(), JsonValue::string(id))]);
    let valid = call(&mut rig, "explain.id", lookup(&valid_id), None); ok(&valid);
    assert_eq!(valid.envelope.data()["packet"], JsonValue::Object(expected));
    for id in altered_ids {
        let denied = call(&mut rig, "explain.id", lookup(&id), None); hidden(&denied);
        let absent = call(&mut rig, "explain.id", lookup("pkt_0000000000000000"), None);
        assert_eq!(denied.envelope, absent.envelope);
    }
    let old = call(&mut rig, "explain.id", lookup(&legacy_id), None); ok(&old);
    assert_eq!(array(&old.envelope.data()["filing_fact_ids"]).len(), 7);
    assert!(!old.envelope.data().contains_key("packet"));
    assert!(!old.envelope.data().contains_key("state"));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn source_bound_registration_and_packets_keep_key_scope_cut_and_optimistic_head_contracts() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, _, population, cut) = setup(&[&filing]);
    let populations = [population];
    let computed = run(&mut rig, &filing.cid, &cut); ok(&computed);
    let screen_key = key("rsc", &filing.cid, "ror_interval");
    for invalid in [None, Some(key("rsc", "C999999", "ror_interval")), Some(screen_key.replace("FY2025", "FY2024"))] {
        refused(&call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), invalid.as_deref()), 201);
    }
    permit_body(&mut rig, &populations, &screen_body(&computed, &screen_key));
    let registered = call(&mut rig, "ratebase.screen.register", args(&filing.cid, &cut), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let packet_key = key("pkt", &filing.cid, &screen_id);
    for invalid in [None, Some(key("pkt", "C999999", &screen_id)), Some(packet_key.replace("FY2025", "FY2024"))] {
        refused(&call(&mut rig, "packet.prepare", packet_args(&filing.cid, &screen_id), invalid.as_deref()), 201);
    }
    let mut stale = args(&filing.cid, &cut); stale.insert("expect_anchor".into(), JsonValue::string(&cut));
    refused(&call(&mut rig, "ratebase.screen.register", stale, Some(&screen_key.replace(":g0", ":g1"))), 561);
    let mut stale = packet_args(&filing.cid, &screen_id); stale.insert("expect_anchor".into(), JsonValue::string(&cut));
    refused(&call(&mut rig, "packet.prepare", stale, Some(&packet_key)), 561);
    let mut wrong_cut = packet_args(&filing.cid, &screen_id); wrong_cut.insert("as_of".into(), JsonValue::string("anc_0000000000000000"));
    refused(&call(&mut rig, "packet.prepare", wrong_cut, Some(&packet_key)), 201);
    let mut changed = args(&filing.cid, &cut); changed.insert("as_of".into(), JsonValue::string("anc_0000000000000000"));
    refused(&call(&mut rig, "ratebase.screen.register", changed, Some(&screen_key)), 560);
    permit_body(&mut rig, &populations, &packet_body(&registered, &packet_key));
    let request = packet_args(&filing.cid, &screen_id);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    let mut changed = request; changed.insert("as_of".into(), JsonValue::string("anc_0000000000000000"));
    refused(&call(&mut rig, "packet.prepare", changed, Some(&packet_key)), 560);
}

#[test]
fn retained_cuts_survive_amendments_and_restart_without_mixing_issuer_vintages() {
    let old = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut revised = VALUES; revised[0] = "20000000";
    let new = Filing::new("C000101", revised, None, 450, FilingVintage::Amended(1));
    let mut rig = Rig::new(&[&old, &new]);
    let old_inputs = rig.inputs(&old, 0);
    let old_cut = rig.admit_all(&old, &old_inputs, 400, None);
    let old_population = population(&rig, &[&old], &old_cut, 406);
    rig.time(407); configure(&mut rig, std::slice::from_ref(&old_population));
    let initial = run(&mut rig, &old.cid, &old_cut); ok(&initial);
    let old_screen_key = key("rsc", &old.cid, "ror_interval");
    permit_body(&mut rig, std::slice::from_ref(&old_population), &screen_body(&initial, &old_screen_key));
    let old_screen = call(&mut rig, "ratebase.screen.register", args(&old.cid, &old_cut), Some(&old_screen_key));
    ok(&old_screen);
    let inputs = rig.inputs(&new, 460);
    let partial_cut = rig.admit(&new, &inputs, 0, 510, Some(old.facts[0].fact().id().clone())).anchor;
    let partial_population = population(&rig, &[&new], &partial_cut, 510);
    rig.time(511); configure(&mut rig, &[old_population.clone(), partial_population.clone()]);
    let partial = run(&mut rig, &old.cid, &partial_cut); refused(&partial, 270);
    assert_eq!(partial.envelope.data()["interval"], JsonValue::Null);
    let old_after = run(&mut rig, &old.cid, &old_cut); ok(&old_after);
    assert_eq!(old_after.envelope.data()["calculation_digest"], initial.envelope.data()["calculation_digest"]);
    assert_eq!(old_after.envelope.data()["max_return_exact"], JsonValue::string("1/10"));
    let mut new_cut = partial_cut;
    for index in 1..7 {
        new_cut = rig.admit(&new, &inputs, index, 510 + index as i64, Some(old.facts[index].fact().id().clone())).anchor;
    }
    let new_population = population(&rig, &[&new], &new_cut, 516);
    rig.time(517);
    let populations = [old_population, new_population];
    configure(&mut rig, &populations);
    let amended = run(&mut rig, &new.cid, &new_cut); ok(&amended);
    assert_eq!(amended.envelope.data()["max_return_exact"], JsonValue::string("1/5"));
    assert_eq!(amended.envelope.data()["min_return_exact"], JsonValue::string("2/11"));
    assert_ne!(amended.envelope.data()["calculation_digest"], initial.envelope.data()["calculation_digest"]);
    let mut rig = rig.reopen(); configure(&mut rig, &populations);
    let original = run(&mut rig, &old.cid, &old_cut); ok(&original);
    assert_eq!(original.envelope.data()["calculation_digest"], initial.envelope.data()["calculation_digest"]);
    let repeat = run(&mut rig, &new.cid, &new_cut); ok(&repeat);
    assert_eq!(repeat.envelope.data()["calculation_digest"], amended.envelope.data()["calculation_digest"]);

    // A new packet prepared after the newer issuer vintage and process restart
    // still reconstructs its older registered screen, not the current filing.
    let screen_id = old_screen.envelope.data()["screen_id"].as_str().unwrap();
    let packet_key = key("pkt", &old.cid, screen_id);
    let expected = packet_body(&old_screen, &packet_key);
    permit_body(&mut rig, &populations, &expected);
    let request = packet_args(&old.cid, screen_id);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    assert_eq!(packet.envelope.data()["cut_anchor_id"], JsonValue::string(&old_cut));
    assert_eq!(packet.envelope.data()["cut_anchor_digest"], initial.envelope.data()["input_anchor_digest"]);
    let root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    let (_, bytes) = rig.node.cas().get_verified(root).unwrap();
    let body = json::parse(&bytes).unwrap();
    assert_eq!(body.get("min_return_exact"), Some(&JsonValue::string("1/11")));
    assert_eq!(body.get("max_return_exact"), Some(&JsonValue::string("1/10")));
    assert_eq!(body.get("calculation_digest"), initial.envelope.data().get("calculation_digest"));
    assert_ne!(body.get("calculation_digest"), amended.envelope.data().get("calculation_digest"));
    assert_eq!(body.get("constructions"), initial.envelope.data().get("constructions"));
    no_ordinal_rank(&body);
    let facts = array(body.get("facts").unwrap());
    let old_ids: BTreeSet<_> = old.facts.iter().map(|fact| fact.fact().id().as_str()).collect();
    let actual_ids: BTreeSet<_> = facts.iter().map(|fact| fact.get("fact_id").unwrap().as_str().unwrap()).collect();
    assert_eq!(actual_ids, old_ids);
    assert!(facts.iter().all(|fact| !new.facts.iter().any(|updated|
        fact.get("fact_id").unwrap().as_str() == Some(updated.fact().id().as_str()))));
    let income = facts.iter().find(|fact| fact.get("term").and_then(JsonValue::as_str) == Some("operating_income")).unwrap();
    let original_income = array(&initial.envelope.data()["filing_inputs"]).iter()
        .find(|fact| fact.get("term").and_then(JsonValue::as_str) == Some("operating_income")).unwrap();
    let amended_income = array(&amended.envelope.data()["filing_inputs"]).iter()
        .find(|fact| fact.get("term").and_then(JsonValue::as_str) == Some("operating_income")).unwrap();
    assert_eq!(income.get("value"), original_income.get("value"));
    assert_ne!(income.get("value"), amended_income.get("value"));
    let explained = call(&mut rig, "explain.id", Args::from([("id".into(), packet.envelope.data()["packet_id"].clone())]), None);
    ok(&explained); assert_eq!(explained.envelope.data()["packet"], body);
    let heads = rig.node.ledger().all_heads();
    let replay = call(&mut rig, "packet.prepare", request, Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().all_heads(), heads);
}

#[test]
fn durable_population_retains_full_cohort_optional_cards_and_real_admission_after_restart() {
    let middle = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut low_values = VALUES; low_values[0] = "5000000";
    let low = Filing::new("C000102", low_values, None, -20, FilingVintage::OriginallyFiled);
    let mut high_values = VALUES; high_values[0] = "20000000";
    let high = Filing::new("C000103", high_values, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, inputs, mut original, seed_cut) = setup(&[&middle, &low, &high]);
    let mut spec = original.mapping.spec().clone();
    let mut optional = spec.cards[2].clone();
    optional.construction = Construction::C5; optional.method = id("synthetic-optional-tax-construction");
    optional.rate_base = BTreeMap::from([(ReturnTerm::NetUtilityPlant, Rational::ONE),
        (ReturnTerm::AdIt, Rational::from_integer(-1)), (ReturnTerm::WorkingCapital, Rational::ONE)]);
    spec.cards.push(optional);
    original.mapping = ReturnPopulationMapping::from_admitted(spec).unwrap();
    let archive = capture_population(&mut rig, &original, 600);
    assert_ne!(archive.anchor, seed_cut, "the declaration is captured after its source filing cut");
    let before = rig.node.ledger().head(ContextId::CellFil);
    let commit = admit_population(&mut rig, &inputs, &archive, "complete-cohort");
    assert!(!commit.already_prepared); assert_eq!(commit.receipt.committed.seq, before.seq + 1);
    assert_eq!(commit.receipt.population_digest, original.mapping.fingerprint());
    let request = population_request(&commit);
    let loaded = visible(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &request,
        &registry(), &rig.fixture.context()).unwrap());
    assert_eq!(loaded.declaration_cut, original.mapping.spec().cut);
    assert_eq!(loaded.archive_digest, hash(archive.source.bytes()));
    assert_eq!(loaded.input.mapping.spec().members, original.mapping.spec().members);
    assert_eq!(loaded.input.mapping.spec().cards.len(), 4);
    assert_eq!(loaded.input.mapping.spec().admission.sequence, commit.receipt.committed.seq);
    assert_eq!(loaded.input.mapping.spec().admission.witness, commit.receipt.committed.digest);
    assert_eq!(loaded.input.mapping.spec().cut.anchor().as_str(), commit.anchor);
    assert_ne!(loaded.input.mapping.fingerprint(), original.mapping.fingerprint());
    for card in &original.mapping.spec().cards {
        assert_eq!(loaded.declaration_card_digests[&card.construction], card.fingerprint().unwrap());
        let bound = loaded.input.mapping.spec().cards.iter().find(|bound| bound.construction == card.construction).unwrap();
        assert_eq!(bound.rate_base, card.rate_base); assert_eq!(bound.operating_income, card.operating_income);
        assert_eq!(bound.source_sha256, card.source_sha256);
        assert_eq!(bound.admission.witness, commit.receipt.committed.digest);
    }
    assert!(loaded.evidence_refs.contains(&commit.receipt.committed));
    for input in &inputs {
        for capture in [&input.source, &input.proof, &input._review] {
            assert!(loaded.evidence_refs.contains(&capture.receipt().committed));
        }
    }
    let mapping = population_selector(&rig, &commit);
    configure_mappings(&mut rig, std::slice::from_ref(&mapping));
    let computed = run(&mut rig, &middle.cid, &commit.anchor); ok(&computed);
    assert_eq!(computed.envelope.data()["declared_population"], JsonValue::unsigned(3));
    assert_eq!(computed.envelope.data()["max_return_exact"], JsonValue::string("1/10"));
    assert_eq!(computed.envelope.data()["min_return_exact"], JsonValue::string("1/11"));
    assert_eq!(array(&computed.envelope.data()["filing_inputs"]).len(), 21);
    assert_eq!(computed.envelope.data()["population_declaration_digest"], JsonValue::string(original.mapping.fingerprint().to_hex()));
    assert_eq!(computed.envelope.data()["population_archive_digest"], JsonValue::string(hash(archive.source.bytes()).to_hex()));
    assert_eq!(computed.envelope.data()["concept_gate"], JsonValue::string("not-evaluated"));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    rig.clock.fail.store(true, Ordering::SeqCst);
    let replay = admit_population(&mut rig, &inputs, &archive, "complete-cohort");
    assert!(replay.already_prepared); assert_eq!(replay.receipt, commit.receipt);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig.clock.fail.store(false, Ordering::SeqCst);
    let mut rig = rig.reopen();
    configure_mappings(&mut rig, std::slice::from_ref(&mapping));
    let reread = run(&mut rig, &middle.cid, &commit.anchor); ok(&reread);
    assert_eq!(reread.envelope.data()["calculation_digest"], computed.envelope.data()["calculation_digest"]);
    assert_eq!(reread.envelope.data()["filing_inputs"], computed.envelope.data()["filing_inputs"]);
    assert_eq!(reread.envelope.data()["population_declaration_cards"], computed.envelope.data()["population_declaration_cards"]);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let replay = admit_population(&mut rig, &inputs, &archive, "complete-cohort");
    assert!(replay.already_prepared); assert_eq!(replay.receipt, commit.receipt);
}

#[test]
fn durable_population_refuses_digest_only_proofs_forged_cuts_and_preadmission_reads_without_writing() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, inputs, original, seed_cut) = setup(&[&filing]);
    let archive = capture_population(&mut rig, &original, 600);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let mut missing_review = population_write(&archive, &inputs, "missing-review");
    missing_review.evidence.retain(|capture| capture.metadata().source_sha256 != sha(REVIEW));
    assert!(matches!(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &missing_review,
        &registry(), &rig.fixture.context()), Err(RorStoreError::Invalid(_))));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let commit = admit_population(&mut rig, &inputs, &archive, "real-population");
    let before_admission = ReturnPopulationRequest { mapping: commit.receipt.committed, anchor: seed_cut,
        decided_at: original.mapping.spec().cut.at() };
    let error = rig.node.load_return_population(&rig.credential, 501, &rig.scope, &before_admission,
        &registry(), &rig.fixture.context()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(208));
    let mut forged = population_request(&commit); forged.mapping.digest = hash(b"unretained population receipt");
    assert!(matches!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &forged,
        &registry(), &rig.fixture.context()).unwrap(), Projected::NotFound));
    let mut wrong_time = population_request(&commit); wrong_time.decided_at = at(611);
    assert!(matches!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &wrong_time,
        &registry(), &rig.fixture.context()), Err(RorStoreError::Invalid(_))));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let mut changed = population_write(&archive, &inputs, "real-population");
    changed.anchor = &commit.anchor;
    assert_eq!(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &changed,
        &registry(), &rig.fixture.context()).unwrap_err().refusal_code(), Some(560));
    let stale = population_write(&archive, &inputs, "new-key-stale-cut");
    assert_eq!(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &stale,
        &registry(), &rig.fixture.context()).unwrap_err().refusal_code(), Some(561));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);

    for (index, mutation) in ["seed-time", "seed-sequence", "uncaptured-pin"].into_iter().enumerate() {
        let mut spec = original.mapping.spec().clone();
        match mutation {
            "seed-time" => {
                spec.cut = QueryCut::new(spec.cut.anchor().clone(), spec.cut.sequence(), at(407)).unwrap();
                spec.vintage_policy = FilingVintagePolicy::LatestAsKnownAt(at(407));
            }
            "seed-sequence" => spec.cut = QueryCut::new(spec.cut.anchor().clone(), spec.cut.sequence() + 1, spec.cut.at()).unwrap(),
            "uncaptured-pin" => { spec.members[0].cells[0].source_sha256s.insert(sha(b"no such retained source capture")); },
            _ => unreachable!(),
        }
        let altered = ReturnPopulationInput { mapping: ReturnPopulationMapping::from_admitted(spec).unwrap(), sender_taint: Label::public() };
        let captured = capture_population(&mut rig, &altered, 700 + index as i64 * 100);
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        let write = population_write(&captured, &inputs, mutation);
        assert!(matches!(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &write,
            &registry(), &rig.fixture.context()), Err(RorStoreError::Invalid(_))));
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn durable_population_preserves_unknown_and_late_owner_availability() {
    for available in [AvailabilityTime::Unknown, AvailabilityTime::at(at(900))] {
        let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
        let (mut rig, inputs, mut original, _) = setup(&[&filing]);
        let mut spec = original.mapping.spec().clone();
        spec.cards[2].admission.available_to_decider = available;
        original.mapping = ReturnPopulationMapping::from_admitted(spec).unwrap();
        let archive = capture_population(&mut rig, &original, 600);
        let commit = admit_population(&mut rig, &inputs, &archive, "availability");
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        assert_eq!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &population_request(&commit),
            &registry(), &rig.fixture.context()).unwrap_err().refusal_code(), Some(208));
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn durable_population_guards_all_capture_chunks_before_damaged_archives_and_replay_conflicts() {
    let filings: Vec<_> = (101..110).map(|cid| Filing::new(&format!("C{cid:06}"), VALUES,
        None, -20, FilingVintage::OriginallyFiled)).collect();
    let refs: Vec<_> = filings.iter().collect();
    let (mut rig, inputs, original, _) = setup(&refs);
    let archive = capture_population(&mut rig, &original, 600);
    let commit = admit_population(&mut rig, &inputs, &archive, "guarded-population");
    let request = population_request(&commit);
    let stored = rig.node.ledger().batches_for(ContextId::CellFil).last().unwrap().deltas.iter()
        .find(|row| row.kind == "ror.population.admission").unwrap();
    let metadata = json::parse(&stored.payload).unwrap();
    let captured = array(metadata.get("evidence").unwrap());
    assert!(captured.len() + 1 > 16);
    let unique_sources: BTreeSet<_> = captured.iter().map(|item| item.get("sha256").unwrap().as_str().unwrap()).collect();
    assert!(unique_sources.len() > 16);
    // Source archive occupies slot zero; find a source wholly in a later chunk.
    let earlier: BTreeSet<_> = captured[..15].iter().map(|item| item.get("sha256").unwrap().as_str().unwrap()).collect();
    let hidden_sha = captured[15..].iter().map(|item| item.get("sha256").unwrap().as_str().unwrap())
        .find(|sha| !earlier.contains(sha)).unwrap().to_owned();
    let root = rig.node.cas().root_path(archive.source.receipt().raw.as_ref().unwrap().cas_root);
    let saved_rights = rig.fixture.current_rights.clone();
    rig.fixture.current_rights.retain(|grant| grant.source.source.to_hex() != hidden_sha);
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    fs::rename(&root, root.with_extension("withheld")).unwrap();
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    assert!(matches!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &request,
        &registry(), &rig.fixture.context()).unwrap(), Projected::NotFound));
    let mut unknown = request.clone(); unknown.mapping.seq += 1000;
    assert!(matches!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &unknown,
        &registry(), &rig.fixture.context()).unwrap(), Projected::NotFound));
    for changed in [false, true] {
        let mut write = population_write(&archive, &inputs, "guarded-population");
        if changed { write.available_to_decider = AvailabilityTime::Unknown; }
        assert!(matches!(rig.node.admit_return_population(&rig.credential, 501, &rig.scope, &write,
            &registry(), &rig.fixture.context()).unwrap(), Projected::NotFound));
    }
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig.fixture.current_rights = saved_rights;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    assert!(matches!(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &request,
        &registry(), &rig.fixture.context()), Err(RorStoreError::Cas(_))));
    fs::rename(root.with_extension("withheld"), root).unwrap();
    let recovered = visible(rig.node.load_return_population(&rig.credential, 501, &rig.scope, &request,
        &registry(), &rig.fixture.context()).unwrap());
    assert_eq!(recovered.receipt, commit.receipt);
}

#[test]
fn durable_population_amendments_need_new_pins_but_old_packets_keep_their_original_admission() {
    let old = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES; values[0] = "20000000";
    let amended = Filing::new("C000101", values, None, 650, FilingVintage::Amended(1));
    let mut rig = Rig::new(&[&old, &amended]);
    let old_inputs = rig.inputs(&old, 0);
    let seed = rig.admit_all(&old, &old_inputs, 400, None);
    let original = population(&rig, &[&old], &seed, 406);
    let old_archive = capture_population(&mut rig, &original, 600);
    let mut inputs = vec![old_inputs];
    let old_commit = admit_population(&mut rig, &inputs, &old_archive, "original-population");
    let old_selector = population_selector(&rig, &old_commit);
    configure_mappings(&mut rig, std::slice::from_ref(&old_selector));
    let computed = run(&mut rig, &old.cid, &old_commit.anchor); ok(&computed);
    let screen_key = key("rsc", &old.cid, "ror_interval");
    permit_mapping_body(&mut rig, std::slice::from_ref(&old_selector), &screen_body(&computed, &screen_key));
    let registered = call(&mut rig, "ratebase.screen.register", args(&old.cid, &old_commit.anchor), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();

    let amended_inputs = rig.inputs(&amended, 660);
    let revised_cut = rig.admit_all(&amended, &amended_inputs, 700, Some(&old));
    rig.time(707); configure_mappings(&mut rig, std::slice::from_ref(&old_selector));
    let not_rebound = run(&mut rig, &old.cid, &revised_cut); refused(&not_rebound, 270);
    hidden(&not_rebound);
    let original_again = run(&mut rig, &old.cid, &old_commit.anchor); ok(&original_again);
    assert_eq!(original_again.envelope.data()["calculation_digest"], computed.envelope.data()["calculation_digest"]);
    let updated = population(&rig, &[&amended], &revised_cut, 706);
    inputs.push(amended_inputs);
    let new_archive = capture_population(&mut rig, &updated, 800);
    let new_commit = admit_population(&mut rig, &inputs, &new_archive, "updated-population");
    let new_selector = population_selector(&rig, &new_commit);
    configure_mappings(&mut rig, std::slice::from_ref(&new_selector));
    let current = run(&mut rig, &old.cid, &new_commit.anchor); ok(&current);
    assert_eq!(current.envelope.data()["max_return_exact"], JsonValue::string("1/5"));
    assert_eq!(current.envelope.data()["min_return_exact"], JsonValue::string("2/11"));
    assert_ne!(current.envelope.data()["population_declaration_digest"], computed.envelope.data()["population_declaration_digest"]);
    // A direct read follows the current selector and cannot backdate its later
    // admission into the original served cut.
    hidden(&run(&mut rig, &old.cid, &old_commit.anchor));
    let mut rig = rig.reopen(); configure_mappings(&mut rig, std::slice::from_ref(&new_selector));
    let before = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "ratebase.screen.register", args(&old.cid, &old_commit.anchor), Some(&screen_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["screen_id"], registered.envelope.data()["screen_id"]);
    assert_eq!(rig.node.ledger().all_heads(), before); assert_eq!(rig.node.cas().published_roots(), &roots);
    let mut changed = args(&old.cid, &old_commit.anchor);
    changed.insert("as_of".into(), JsonValue::string(&new_commit.anchor));
    refused(&call(&mut rig, "ratebase.screen.register", changed.clone(), Some(&screen_key)), 560);

    // Preparing a NEW packet after changing the configured mapping and
    // reopening must still follow the registered screen's exact old admission.
    let packet_key = key("pkt", &old.cid, &screen_id);
    let expected = packet_body(&registered, &packet_key);
    permit_mapping_body(&mut rig, std::slice::from_ref(&new_selector), &expected);
    let request = packet_args(&old.cid, &screen_id);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    let root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    let body = json::parse(&rig.node.cas().get_verified(root).unwrap().1).unwrap();
    assert_eq!(body, JsonValue::Object(expected));
    let facts = array(body.get("facts").unwrap());
    assert_eq!(facts.len(), 7);
    let ids: BTreeSet<_> = facts.iter().map(|fact| fact.get("fact_id").unwrap().as_str().unwrap()).collect();
    let old_ids: BTreeSet<_> = old.facts.iter().map(|fact| fact.fact().id().as_str()).collect();
    assert_eq!(ids, old_ids);
    assert!(facts.iter().all(|fact| !amended.facts.iter().any(|updated|
        fact.get("fact_id").unwrap().as_str() == Some(updated.fact().id().as_str()))));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);

    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(REVIEW).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    configure_mappings(&mut rig, std::slice::from_ref(&new_selector));
    let denied = call(&mut rig, "ratebase.screen.register", changed, Some(&screen_key));
    hidden(&denied); refused(&denied, 270);
    let unchanged_denied = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key));
    hidden(&unchanged_denied); refused(&unchanged_denied, 201);
    let mut changed_packet = request; changed_packet.insert("as_of".into(), JsonValue::string(&new_commit.anchor));
    let denied = call(&mut rig, "packet.prepare", changed_packet, Some(&packet_key));
    hidden(&denied); refused(&denied, 201);
    assert_eq!(denied.envelope.encode_line().unwrap(), unchanged_denied.envelope.encode_line().unwrap());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}
