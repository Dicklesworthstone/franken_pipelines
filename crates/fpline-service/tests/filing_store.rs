//! Real decoder/extractor, governed captures, CAS and ledger on synthetic bytes.
//! Issuer/publication handoffs are labelled test inputs, never live FERC proof.
#![cfg(feature = "m0")]
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;

use std::{collections::BTreeMap, fs, path::{Path,PathBuf}, sync::{Arc,atomic::{AtomicBool,AtomicI64,AtomicU64,Ordering}}, time::{SystemTime,UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest,hash::{hash,sha256_bytes}};
use fpline_filing::{admission::*, extract::{ExtractionRequest,extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction,ConditionalGet,HarvestCadence,HarvestPlan,HarvestPlanSpec,SourceOperation,
    governor::{GovernorConfig,HostClass,HostConfig}, response::ReceivedResponse};
use fpline_ledger::ContextId;
use fpline_service::{CallerSurface,ProcessRole,ServiceNode,ServiceRoleCap,SessionCredential,
    clock::RecordClock, filing_store::*, harvest_store::{CapturedBytes,PrepareOutcome}};
use fpline_time::{AvailabilityTime,CivilDate,Instant,LegalTime,SupportedTime,TimeEvidence,TimeInterval,TimeSource};
use fpline_units::{Registry,WorldId};
use fpline_xbrl::{taxonomy::{PinnedResource,PinnedTaxonomyPackage,TaxonomyLimits,TaxonomySet,package_manifest_sha256},
    xbrl::{PeriodDate,PeriodDateKind,XbrlPeriod}};
use source_common::{Fixture,at,id,world};

const ENTRY: &str = "https://example.invalid/filing.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:durable-filing"><xs:element name="Energy" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#;
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn visible<T>(result: Projected<T>) -> T { match result { Projected::Visible(v) => v, _ => panic!("expected visible admitted fixture") } }
fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-typed-filing-{}-{}-{}",std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)))
}
fn evidence_time(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp,at(seconds),Some(0)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig { host:"example.invalid".into(), class:HostClass::FederalBulk,
    initial_backoff_seconds:2,maximum_backoff_seconds:16 }],hash(b"typed filing source budget")).unwrap() }

struct Filing {
    xml: String,
    extracted: AdmittedExtraction,
    act: LegalFact,
    view: FilingFactView,
    witness: String,
    published: i64,
}
fn filing(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str, previous: Option<&Filing>) -> Filing {
    filing_with_label(token,vintage,published,mapping_note,previous,Label::public())
}
fn filing_with_label(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str, previous: Option<&Filing>, label:Label) -> Filing {
    let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="urn:synthetic:durable-filing">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="u"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit><t:Energy contextRef="c" unitRef="u" decimals="INF">{token}</t:Energy></xbrli:xbrl>"#);
    let resources = [PinnedResource { uri:ENTRY,bytes:SCHEMA,sha256:sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage { package_id:"synthetic",version:"1",entrypoint:ENTRY,resources:&resources,package_sha256:[0;32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package],TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let mapping = format!(r#"schema_version = 1
id = "synthetic-durable-filing"
package_id = "synthetic"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
[[concepts]]
id = "value"
form = "2"
page = "520"
line = "synthetic"
column = "current"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic:durable-filing}}Energy"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{urn:synthetic:durable-filing}}Dth"], output = "Dth", basis = "BTU-IT" }}
dimensions = []
authority = "synthetic:reviewed-map"
attributes = {{ interpretation = "{mapping_note}" }}
"#,Digest::from_bytes(pin.package_sha256),Digest::from_bytes(pin.entrypoint_sha256));
    let map = ConceptMap::load(&mapping,sha256_bytes(mapping.as_bytes())).unwrap();
    let date = |s: &str| PeriodDate { lexical:s.into(),kind:PeriodDateKind::Date };
    let request = ExtractionRequest { form:FilingForm::Form2,entity_scheme:"urn:synthetic:cid".into(),entity_identifier:"C001060".into(),
        effective_on:CivilDate::new(2025,7,1).unwrap(), periods:BTreeMap::from([("current".into(),XbrlPeriod::Duration {
            start:date("2025-01-01"),end:date("2025-12-31") })]) };
    let batch = extract_xbrl(xml.as_bytes(),sha256_bytes(xml.as_bytes()),&taxonomy,&map,&request).unwrap();
    let restrictions = SourceRestrictions { label:Label::public(),rights:RightsManifest::new([]).unwrap() };
    let act = if let Some(previous) = previous { previous.act.clone() } else {
        let mut spec = records_common::legal_spec(&world(),at(published-1).unix_seconds(),LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id("C001060"));
        spec.instrument = LegalInstrument { identity:id(&format!("synthetic-filing-{published}")),version:id("v1"),locator:"synthetic official-byte handoff".into() };
        spec.payload = LegalPayload::clause("synthetic filing act".into(),sha(xml.as_bytes())).unwrap();
        spec.time = LegalTime::new(SupportedTime::at(at(published-1)),TimeInterval::new(at(-86_400),at(86_400)).unwrap(),
            AvailabilityTime::at(at(published)),evidence_time(published));
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        spec.confidentiality = label.clone();
        spec.provenance.sources.insert(sha(xml.as_bytes()));
        spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(xml.as_bytes())),restrictions.clone())]);
        LegalFact::from_admitted_act(spec,&Label::public()).unwrap()
    };
    let admission = FilingAdmissionContext { world:world(),filing_id:id(&format!("synthetic-filing-{published}")),vintage,
        publication_time:AvailabilityTime::at(at(published)),confidentiality:label,rights:RightsManifest::new([]).unwrap(),existence:Existence::ContentOnly };
    let respondent = XbrlRespondentBinding { scheme:"urn:synthetic:cid".into(),identifier:"C001060".into(),
        respondent:FilingRespondent::Cid(id("C001060")),authority:sha(b"synthetic CID authority") };
    let convention = PeriodConvention::FixedOffset { minutes_east_of_utc:0,authority:sha(b"synthetic reporting offset") };
    let extracted = match previous {
        Some(old) => reextract_xbrl(old.extracted.fact(),&batch,"value",0,&respondent,&admission,convention,&registry(),&act,&restrictions,&Label::public()),
        None => admit_xbrl(&batch,"value",0,&respondent,&admission,convention,&registry(),&act,&restrictions,&Label::public()),
    }.unwrap();
    let disclosure = records_common::disclosure(&world(),true);
    let view = visible(extracted.fact().project(&disclosure.context()).unwrap()).unwrap();
    let witness = format!("<synthetic-publication source-sha256=\"{}\" published-unix=\"{}\"/>",sha(xml.as_bytes()).to_hex(),at(published).unix_seconds());
    Filing { xml,extracted,act,view,witness,published }
}

#[derive(Clone)]
struct Clock { seconds:Arc<AtomicI64>, bound:Arc<AtomicU64>, fail:Arc<AtomicBool> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence,String> {
        if self.fail.load(Ordering::SeqCst) { Err("synthetic unavailable record clock".into()) }
        else { TimeEvidence::new(TimeSource::Ntp,at(self.seconds.load(Ordering::SeqCst)),Some(self.bound.load(Ordering::SeqCst))).map_err(|e| e.to_string()) }
    }
}
struct Rig { dir:PathBuf,node:ServiceNode,credential:SessionCredential,fixture:Fixture,plan:HarvestPlan,scope:FilingDecisionScope,clock:Clock }
impl Rig {
    fn new(filings: &[&Filing]) -> Self {
        let text = source_common::registry(&["fixture.one"],source_common::ROBOTS).replace("format = \"csv\"","format = \"xbrl\"");
        let mut fixture = Fixture::from_text(text,source_common::ROBOTS);
        let objects: Vec<_> = filings.iter().flat_map(|f| [hash(f.xml.as_bytes()),hash(f.witness.as_bytes()),f.extracted.fact().digest(),f.act.id().digest()]).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        fixture.entitlements.push(EntitlementGrant { id:id("typed-filing-internal"),principal:id("reader"),world:world(),
            compartments:Label::new([Restriction::Internal]).unwrap(),purposes:[id("analysis")].into_iter().collect(),
            access:EntitlementAccess::Content,validity:source_common::validity() });
        fixture.refresh_disclosure(1);
        let plan = source_common::visible(HarvestPlan::prepare(HarvestPlanSpec { dataset:id("typed-filing-fixture"),action:AcquisitionAction::Fetch,
            window:TimeInterval::new(at(0),at(3600)).unwrap(),cadence:HarvestCadence::EverySeconds(10),coordinate:"2026-11-30".into(),generation:1,
            client:"fpline-source".into(),governor_config:config().fingerprint(),conditional_get:ConditionalGet::IfAvailable,requests:vec![fixture.request()] },
            &fixture.catalog,&fixture.policy(),&fixture.context()));
        let clock = Clock { seconds:Arc::new(AtomicI64::new(0)),bound:Arc::new(AtomicU64::new(0)),fail:Arc::new(AtomicBool::new(false)) };
        let dir = scratch(); let mut node = open(&dir,&clock);
        let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir,node,credential,fixture,plan,scope:FilingDecisionScope { world:world(),context:id("CELL-FIL"),principal:id("reader"),observation_policy:hash(b"frozen synthetic observation policy") },clock }
    }
    fn capture(&mut self,bytes:&[u8],seconds:i64) -> RetainedFilingSource {
        self.capture_with_bounds(bytes,seconds,0,0)
    }
    fn capture_with_bounds(&mut self,bytes:&[u8],seconds:i64,dispatch_bound:u64,completion_bound:u64) -> RetainedFilingSource {
        self.fixture.set_time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture; let plan = &self.plan;
        let receipt = self.node.with_governed_capture(id("reader"),config(),at(0),|store| {
            let dispatched = TimeEvidence::new(TimeSource::Ntp,at(seconds),Some(dispatch_bound)).unwrap();
            let completed = TimeEvidence::new(TimeSource::Ntp,at(seconds),Some(completion_bound)).unwrap();
            let request = visible(store.prepare(plan,&fixture.request(),seconds as u64 / 10,0,None,&fixture.catalog,&fixture.policy(),&fixture.context(),dispatched)?);
            let PrepareOutcome::Dispatch(request) = request else { panic!("new capture expected"); };
            let length = bytes.len().to_string(); let headers = [("Content-Type","application/xml"),("Content-Length",length.as_str())];
            Ok(visible(store.finish_response(&request,ReceivedResponse { endpoint:&fixture.endpoint(),status:200,headers:&headers,body:bytes,
                transfer_complete:true,retrieved_at:at(seconds) },&fixture.catalog,&fixture.policy(),&fixture.context(),completed)?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        RetainedFilingSource { raw:receipt.raw.unwrap(),committed:receipt.committed }
    }
    fn input(&mut self,filing:&Filing,start:i64) -> (RetainedFilingSource,RetainedFilingSource) {
        (self.capture(filing.xml.as_bytes(),start),self.capture(filing.witness.as_bytes(),start+10))
    }
    fn raw_handoff(&mut self, source:&RetainedFilingSource) -> CapturedBytes {
        self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"),config(),at(0),|store| {
            Ok(visible(store.read_raw(&source.raw,&fixture.request().replay_open().unwrap(),
                &fixture.catalog,&fixture.policy(),&fixture.context())?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }
    fn material_handoffs(&mut self, sources:[&RetainedFilingSource;2], fence_at:i64, checked_at:i64)
        -> [CapturedBytes;2]
    {
        let replay = self.fixture.request().replay_open().unwrap();
        let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for source in sources {
            let material = self.fixture.catalog.bind_source(original.source_key(),original.artifact_scope(),
                Digest::from_bytes(*source.raw.source_sha256.as_bytes())).unwrap();
            let mut permission = self.fixture.spec.permissions.iter()
                .find(|p| p.operation == SourceOperation::ReplayOpen && p.source == original).unwrap().clone();
            permission.source = material.clone(); permission.rights.source = material.rights();
            permission.rights.id = id(&format!("material.{}",material.rights().source));
            self.fixture.current_rights.push(permission.rights.clone());
            self.fixture.spec.permissions.push(permission);
            let usage = self.fixture.usage.sources[&original.rights()].clone();
            self.fixture.usage.sources.insert(material.rights(),usage);
            requests.push(replay.replay_material(material).unwrap());
        }
        self.fixture.spec.epoch += 1;
        self.fixture.refresh_disclosure(self.fixture.spec.epoch);
        self.fixture.set_time(fence_at); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"),config(),at(0),|store| {
            store.record_policy_fence(&fixture.catalog,&fixture.policy(),&fixture.context(),evidence_time(fence_at))
        }).unwrap();
        self.fixture.set_time(checked_at);
        let fixture = &self.fixture;
        let values = self.node.with_governed_capture(id("reader"),config(),at(0),|store| {
            let first = visible(store.read_material(&sources[0].raw,&replay,&requests[0],
                &fixture.catalog,&fixture.policy(),&fixture.context())?);
            let second = visible(store.read_material(&sources[1].raw,&replay,&requests[1],
                &fixture.catalog,&fixture.policy(),&fixture.context())?);
            Ok([first,second])
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        values
    }
    fn admit(&mut self,f:&Filing,source:&RetainedFilingSource,witness:&RetainedFilingSource,key:&str,at_record:i64,available:AvailabilityTime,replaces:Option<FilingFactId>) -> FilingCommit {
        self.clock.seconds.store(at_record,Ordering::SeqCst); self.fixture.set_time(at_record);
        let write = FilingWrite { key,extraction:&f.extracted,filing_act:&f.act,source:source.clone(),
            evidence:FilingAvailabilityEvidence { witness:witness.clone(),available_to_decider:available,public_at:Some(SupportedTime::at(at(f.published))) },replaces };
        visible(self.node.admit_extracted_filing(&self.credential,501,&self.scope,&write,&registry(),&self.fixture.context()).unwrap())
    }
    fn read(&self,f:&Filing,anchor:&str,at_decision:i64,mode:FilingReadMode,policy:Option<FilingVintagePolicy>,force:Option<FilingFactId>) -> Result<Projected<Result<FilingSelection,FilingQueryError>>,FilingStoreError> {
        self.node.read_admitted_filing(&self.credential,501,&self.scope,&FilingRead { anchor:anchor.into(),decided_at:at(at_decision),
            cell:f.view.key().cell.clone(),parser:f.view.extraction().clone(),policy,mode,require_fact:force },&registry(),&self.fixture.context())
    }
    fn reopen(self) -> Self {
        let Self { dir,node,fixture,plan,scope,clock,.. } = self;
        drop(node);
        let mut node = open(&dir,&clock); let credential = credential(&mut node);
        Self { dir,node,credential,fixture,plan,scope,clock }
    }
}
fn open(dir:&Path,clock:&Clock) -> ServiceNode { ServiceNode::open_with_clock(ProcessRole::Harvester,dir,world(),[82;32],None,Box::new(clock.clone())).unwrap() }
fn credential(node:&mut ServiceNode) -> SessionCredential { node.sessions_mut().issue("reader",[ServiceRoleCap::FilingWrite,ServiceRoleCap::Harvester,ServiceRoleCap::OperatorRead].into_iter().collect(),CallerSurface::Service,"fplined",501) }
fn latest(at_decision:i64) -> Option<FilingVintagePolicy> { Some(FilingVintagePolicy::LatestAsKnownAt(at(at_decision))) }

#[test]
fn real_extraction_retains_sources_vintage_edges_and_exact_old_cuts_after_restart() {
    let original = filing("0012.500",FilingVintage::OriginallyFiled,-20,"v1",None);
    let revised = filing("88",FilingVintage::Amended(1),150,"v1",None);
    let mut rig = Rig::new(&[&original,&revised]);
    let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"original",100,AvailabilityTime::at(at(20)),None);
    let read_first = visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap();
    assert_eq!(read_first.fact().raw_token(),"0012.500");
    assert_eq!(read_first.fact().source_sha256(),sha(original.xml.as_bytes()));
    assert_eq!(read_first.admission_witness(),witness.raw.content_digest);
    assert_eq!(first.receipt.record_time,evidence_time(100));
    let (raw2,witness2) = rig.input(&revised,200);
    let second = rig.admit(&revised,&raw2,&witness2,"revision",300,
        AvailabilityTime::Supported(SupportedTime::new(at(290),at(310)).unwrap()),Some(original.extracted.fact().id().clone()));
    // The entire supported interval must be available. Forcing the straddling
    // new version reports the existing typed 208 rather than choosing its start.
    assert_eq!(visible(rig.read(&original,&second.anchor,300,FilingReadMode::Operational,latest(300),None).unwrap()).unwrap().fact().id(),original.extracted.fact().id());
    assert_eq!(visible(rig.read(&revised,&second.anchor,300,FilingReadMode::Operational,latest(300),Some(revised.extracted.fact().id().clone())).unwrap()).unwrap_err(),FilingQueryError::AvailabilityLookahead);
    assert_eq!(visible(rig.read(&revised,&second.anchor,310,FilingReadMode::Operational,latest(310),None).unwrap()).unwrap().fact().raw_token(),"88");
    // A newer anchor cannot backdate the fact's later admission into an earlier
    // operational decision. Independent proof permits only the labelled mode.
    assert_eq!(visible(rig.read(&original,&second.anchor,250,FilingReadMode::Operational,latest(250),None).unwrap()).unwrap().fact().id(),original.extracted.fact().id());
    let reconstruction = visible(rig.read(&revised,&second.anchor,250,FilingReadMode::HistoricalPublic,latest(250),None).unwrap()).unwrap();
    assert_eq!(reconstruction.fact().id(),revised.extracted.fact().id());
    assert!(reconstruction.require_operational().is_err());
    assert_eq!(visible(rig.read(&original,&second.anchor,310,FilingReadMode::Operational,None,None).unwrap()).unwrap_err(),FilingQueryError::VintageUnspecified);
    rig = rig.reopen();
    let after = visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap();
    assert_eq!(read_first,after);
    // Reopening under a failed clock still permits an authenticated, currently
    // entitled same-key replay with its original durable receipt.
    rig.clock.fail.store(true,Ordering::SeqCst);
    let replay = rig.admit(&original,&raw,&witness,"original",400,AvailabilityTime::at(at(20)),None);
    assert!(replay.already_prepared); assert_eq!(replay.receipt,first.receipt);
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,2);
    let later_root = rig.node.cas().root_path(raw2.raw.cas_root);
    fs::rename(&later_root,later_root.with_extension("withheld")).unwrap();
    assert_eq!(read_first,visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap());
    assert!(rig.read(&revised,&second.anchor,310,FilingReadMode::Operational,latest(310),None).is_err());
}

#[test]
fn unqualified_order_unknown_availability_and_unordered_amendments_stay_closed() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let revised = filing("11",FilingVintage::Amended(1),150,"v1",None);
    let mut rig = Rig::new(&[&original,&revised]); let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"first",100,AvailabilityTime::Unknown,None);
    assert!(matches!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap(),Projected::NotFound));
    assert_eq!(visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),Some(original.extracted.fact().id().clone())).unwrap()).unwrap_err(),FilingQueryError::AvailabilityLookahead);
    let (raw2,witness2) = rig.input(&revised,200);
    let second = rig.admit(&revised,&raw2,&witness2,"unresolved",300,AvailabilityTime::at(at(200)),None);
    // Both exact source vintages are publicly proved but no issuer edge exists.
    assert_eq!(visible(rig.read(&revised,&second.anchor,310,FilingReadMode::HistoricalPublic,latest(310),None).unwrap()).unwrap_err(),FilingQueryError::Conflicted);
    let order = LegalFactId::parse(&format!("lf_{}",hash(b"unadmitted order"))).unwrap();
    assert!(!matches!(rig.read(&original,&second.anchor,310,FilingReadMode::HistoricalPublic,Some(FilingVintagePolicy::AsUsedBy(order)),None).unwrap(),Projected::Visible(Ok(_))));
}

#[test]
fn retained_capture_never_supplies_a_missing_publication_proof() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    rig.clock.seconds.store(100,Ordering::SeqCst); rig.fixture.set_time(100);
    let write = FilingWrite { key:"no-independent-proof",extraction:&original.extracted,filing_act:&original.act,source:raw,
        evidence:FilingAvailabilityEvidence { witness,available_to_decider:AvailabilityTime::at(at(20)),public_at:None },replaces:None };
    let committed = visible(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&write,&registry(),&rig.fixture.context()).unwrap());
    assert_eq!(visible(rig.read(&original,&committed.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap().fact().raw_token(),"10");
    assert!(matches!(rig.read(&original,&committed.anchor,100,FilingReadMode::HistoricalPublic,latest(100),None).unwrap(),Projected::NotFound));
    rig = rig.reopen();
    assert!(matches!(rig.read(&original,&committed.anchor,100,FilingReadMode::HistoricalPublic,latest(100),None).unwrap(),Projected::NotFound));
}

#[test]
fn authenticated_scope_and_legacy_operator_rows_cannot_relabel_the_typed_history() {
    use fpline_envelope::{ExitCode,JsonValue};
    use fpline_service::ServiceRequest;
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"first",100,AvailabilityTime::at(at(20)),None);
    let read = FilingRead { anchor:first.anchor.clone(),decided_at:at(100),cell:original.view.key().cell.clone(),
        parser:original.view.extraction().clone(),policy:latest(100),mode:FilingReadMode::Operational,require_fact:None };
    assert!(matches!(rig.node.read_admitted_filing(&rig.credential,502,&rig.scope,&read,&registry(),&rig.fixture.context()),Err(FilingStoreError::Authorization(_))));
    for wrong_policy in [false,true] {
        let mut wrong = rig.scope.clone();
        if wrong_policy { wrong.observation_policy = hash(b"unadmitted observation policy"); } else { wrong.principal = id("another-decider"); }
        assert!(matches!(rig.node.read_admitted_filing(&rig.credential,501,&wrong,&read,&registry(),&rig.fixture.context()).unwrap(),Projected::NotFound));
    }
    rig.clock.seconds.store(200,Ordering::SeqCst); rig.fixture.set_time(200);
    let reply = rig.node.dispatch(ServiceRequest { credential:rig.credential.clone(),peer_uid:501,audience:"fplined".into(),verb:"filing.ingest".into(),
        args:BTreeMap::from([("fact_id".into(),JsonValue::string(original.extracted.fact().id().as_str())),
            ("amount_mantissa".into(),JsonValue::string("999")),("amount_scale".into(),JsonValue::unsigned(0))]),idempotency_key:Some("legacy-row".into()) });
    assert_eq!(reply.exit,ExitCode::Usage);
    assert_eq!(reply.envelope.refusal().map(|refusal| refusal.title()),Some("ReservedFilingIdentity"));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,1);
    // Caller-assigned scalar keys still work without acquiring the canonical
    // extracted identity. The refused request did not consume this key.
    let reply = rig.node.dispatch(ServiceRequest { credential:rig.credential.clone(),peer_uid:501,audience:"fplined".into(),verb:"filing.ingest".into(),
        args:BTreeMap::from([("fact_id".into(),JsonValue::string("ff_input_a")),
            ("amount_mantissa".into(),JsonValue::string("999")),("amount_scale".into(),JsonValue::unsigned(0))]),idempotency_key:Some("legacy-row".into()) });
    assert_eq!(reply.exit,ExitCode::Ok);
    let legacy_cut = reply.envelope.anchor().unwrap();
    let typed = visible(rig.read(&original,legacy_cut,200,FilingReadMode::Operational,latest(200),None).unwrap()).unwrap();
    assert_eq!(typed.fact().raw_token(),"10"); assert_eq!(typed.fact().source_sha256(),sha(original.xml.as_bytes()));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,2);
}

#[test]
fn source_mismatch_revocation_and_failed_fresh_clock_never_append() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let revised = filing("11",FilingVintage::Amended(1),150,"v1",None);
    let mut rig = Rig::new(&[&original,&revised]); let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"first",100,AvailabilityTime::at(at(20)),None);
    let (other,other_witness) = rig.input(&revised,200);
    let write = FilingWrite { key:"wrong-source",extraction:&original.extracted,filing_act:&original.act,source:other.clone(),
        evidence:FilingAvailabilityEvidence { witness:other_witness.clone(),available_to_decider:AvailabilityTime::at(at(20)),public_at:None },replaces:None };
    assert!(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&write,&registry(),&rig.fixture.context()).is_err());
    let write = FilingWrite { key:"fresh-clock-failure",extraction:&original.extracted,filing_act:&original.act,source:raw.clone(),
        evidence:FilingAvailabilityEvidence { witness:witness.clone(),available_to_decider:AvailabilityTime::at(at(20)),public_at:Some(SupportedTime::at(at(-20))) },replaces:None };
    // A changed request under an existing key is rejected before either clock
    // use or any durable state change.
    let mut conflict = FilingWrite { key:"first",..write };
    conflict.evidence.available_to_decider = AvailabilityTime::at(at(21));
    assert!(matches!(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&conflict,&registry(),&rig.fixture.context()),Err(FilingStoreError::Conflict(_))));
    let fresh = FilingWrite { key:"new-revision",extraction:&revised.extracted,filing_act:&revised.act,source:other,
        evidence:FilingAvailabilityEvidence { witness:other_witness,available_to_decider:AvailabilityTime::at(at(200)),public_at:None },
        replaces:Some(original.extracted.fact().id().clone()) };
    let before = cas_files(&rig.dir.join("cas"));
    rig.clock.fail.store(true,Ordering::SeqCst);
    assert!(matches!(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&fresh,&registry(),&rig.fixture.context()),Err(FilingStoreError::Clock(_))));
    assert_eq!(before,cas_files(&rig.dir.join("cas")));
    rig.fixture.current_rights.clear(); rig.fixture.refresh_disclosure(2);
    assert!(!matches!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None),Ok(Projected::Visible(Ok(_)))));
    assert!(!matches!(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&conflict,&registry(),&rig.fixture.context()),Ok(Projected::Visible(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,1);
}

#[test]
fn parser_reextraction_preserves_vintage_and_missing_raw_refuses_the_affected_cut() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let parser2 = filing("10",FilingVintage::OriginallyFiled,-20,"v2",Some(&original));
    let mut rig = Rig::new(&[&original,&parser2]); let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"first",100,AvailabilityTime::at(at(20)),None);
    let second = rig.admit(&parser2,&raw,&witness,"parser2",200,AvailabilityTime::at(at(20)),None);
    assert_ne!(first.receipt.fact,second.receipt.fact);
    assert_eq!(visible(rig.read(&parser2,&second.anchor,200,FilingReadMode::Operational,Some(FilingVintagePolicy::AsOriginallyFiled),None).unwrap()).unwrap().fact().key().vintage,FilingVintage::OriginallyFiled);
    let before = visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap();
    rig = rig.reopen();
    assert_eq!(before,visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap());
    let root = rig.node.cas().root_path(raw.raw.cas_root);
    fs::rename(&root,root.with_extension("withheld")).unwrap();
    assert!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).is_err());
    assert!(rig.read(&parser2,&second.anchor,200,FilingReadMode::Operational,latest(200),None).is_err());
}

#[test]
fn intrinsic_private_archives_are_guarded_before_missing_object_diagnostics() {
    let original = filing_with_label("10",FilingVintage::OriginallyFiled,-20,"v1",None,Label::new([Restriction::Internal]).unwrap());
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    let first = rig.admit(&original,&raw,&witness,"private",100,AvailabilityTime::at(at(20)),None);
    let archive = visible(original.act.project_archive(&rig.fixture.context()).unwrap()).unwrap();
    let header = archive.disclosure_for_storage();
    original.act.verify_storage_disclosure(header).unwrap();
    for field in ["world","digest","label","rights","existence"] {
        let mut altered = header.clone();
        match field {
            "world" => altered.world = WorldId::parse("shp.other").unwrap(),
            "digest" => altered.digest = hash(b"different legal body"),
            "label" => altered.label = Label::public(),
            "rights" => altered.rights = RightsManifest::new([SourceRights { source:hash(b"different source"),terms:hash(b"different terms") }]).unwrap(),
            "existence" => altered.existence = Existence::Under(Label::public()),
            _ => unreachable!(),
        }
        assert!(original.act.verify_storage_disclosure(&altered).is_err());
    }
    let roots: Vec<_> = rig.node.ledger().batches_for(ContextId::CellFil).iter()
        .find(|batch| batch.seq == first.receipt.committed.seq).unwrap().deltas.iter().filter_map(|delta| delta.cas_root).collect();
    for root in roots {
        let path = rig.node.cas().root_path(root); fs::rename(&path,path.with_extension("withheld")).unwrap();
    }
    // Raw captures are public and intact, but the derived archives are Internal.
    // Revoking that additional grant hides even their integrity diagnostics.
    rig.fixture.entitlements.clear(); rig.fixture.refresh_disclosure(2);
    assert!(matches!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap(),Projected::NotFound));
    let absent = FilingFactId::parse("ff_absent").unwrap();
    assert!(matches!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),Some(absent)).unwrap(),Projected::NotFound));
}

#[test]
fn record_clock_uncertainty_excludes_both_a_record_and_its_causal_successors() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let revised = filing("11",FilingVintage::Amended(1),-10,"v1",None);
    for (parent_bound,child_bound,expected) in [(0,0,Some("11")),(60,0,None),(0,60,Some("10"))] {
        let mut rig = Rig::new(&[&original,&revised]);
        // Both source versions are captured before either fact admission. Their
        // supported availability is already known; record uncertainty alone
        // controls these negative cases, separately from publication/receipt.
        let (raw,witness) = rig.input(&original,0); let (raw2,witness2) = rig.input(&revised,20);
        rig.clock.bound.store(parent_bound,Ordering::SeqCst);
        rig.admit(&original,&raw,&witness,"parent",100,AvailabilityTime::at(at(40)),None);
        rig.clock.bound.store(child_bound,Ordering::SeqCst);
        let second = rig.admit(&revised,&raw2,&witness2,"child",110,AvailabilityTime::at(at(50)),Some(original.extracted.fact().id().clone()));
        let result = rig.read(&revised,&second.anchor,120,FilingReadMode::Operational,latest(120),None).unwrap();
        match expected {
            Some(token) => assert_eq!(visible(result).unwrap().fact().raw_token(),token),
            None => assert!(matches!(result,Projected::NotFound)),
        }
        let complete = (100 + parent_bound as i64).max(110 + child_bound as i64);
        let earlier = rig.read(&revised,&second.anchor,complete-1,FilingReadMode::Operational,latest(complete-1),None).unwrap();
        assert!(!matches!(earlier,Projected::Visible(Ok(ref selection)) if selection.fact().id() == revised.extracted.fact().id()));
        assert_eq!(visible(rig.read(&revised,&second.anchor,complete,FilingReadMode::Operational,latest(complete),None).unwrap()).unwrap().fact().raw_token(),"11");
        let historical = visible(rig.read(&revised,&second.anchor,120,FilingReadMode::HistoricalPublic,latest(120),None).unwrap()).unwrap();
        assert_eq!(historical.fact().raw_token(),"11"); assert!(historical.require_operational().is_err());
    }
}

#[test]
fn source_and_witness_dispatches_and_completions_are_real_temporal_dependencies() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    for bounds in [[0,0,0,0],[60,0,0,0],[0,60,0,0],[0,0,60,0],[0,0,0,60]] {
        let mut rig = Rig::new(&[&original]);
        let raw = rig.capture_with_bounds(original.xml.as_bytes(),70,bounds[0],bounds[1]);
        let witness = rig.capture_with_bounds(original.witness.as_bytes(),80,bounds[2],bounds[3]);
        let first = rig.admit(&original,&raw,&witness,"captured",100,AvailabilityTime::at(at(90)),None);
        let admission = rig.node.ledger().batches_for(ContextId::CellFil).first().unwrap();
        let refs: std::collections::BTreeSet<_> = admission.deltas.iter().flat_map(|delta| delta.refs.iter().copied()).collect();
        let expected: std::collections::BTreeSet<_> = rig.node.ledger().batches_for(ContextId::CellSrc).iter().map(|batch|
            fpline_ledger::ContextRef { context:ContextId::CellSrc,seq:batch.seq,digest:batch.digest() }).collect();
        assert_eq!(refs,expected);
        assert_eq!(refs.len(),4);
        let eligible = bounds == [0,0,0,0];
        let read = rig.read(&original,&first.anchor,120,FilingReadMode::Operational,latest(120),None).unwrap();
        if eligible { assert_eq!(visible(read).unwrap().fact().raw_token(),"10"); }
        else { assert!(matches!(read,Projected::NotFound)); }
        let complete = 100.max(70 + bounds[0].max(bounds[1]) as i64).max(80 + bounds[2].max(bounds[3]) as i64);
        assert!(matches!(rig.read(&original,&first.anchor,complete-1,FilingReadMode::Operational,latest(complete-1),None).unwrap(),Projected::NotFound));
        assert_eq!(visible(rig.read(&original,&first.anchor,complete,FilingReadMode::Operational,latest(complete),None).unwrap()).unwrap().fact().raw_token(),"10");
        let reconstruction = visible(rig.read(&original,&first.anchor,120,FilingReadMode::HistoricalPublic,latest(120),None).unwrap()).unwrap();
        assert!(reconstruction.require_operational().is_err());
        rig = rig.reopen();
        assert_eq!(matches!(rig.read(&original,&first.anchor,120,FilingReadMode::Operational,latest(120),None).unwrap(),Projected::Visible(Ok(_))),eligible);
    }
}

#[test]
fn earlier_vintage_policy_excludes_later_record_and_source_diagnostics() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let revised = filing("11",FilingVintage::Amended(1),-10,"v1",None);
    let mut rig = Rig::new(&[&original,&revised]);
    let (raw,witness) = rig.input(&original,0);
    let (raw2,witness2) = rig.input(&revised,20);
    rig.admit(&original,&raw,&witness,"original",100,AvailabilityTime::at(at(40)),None);
    let later = rig.admit(&revised,&raw2,&witness2,"later",600,AvailabilityTime::at(at(40)),
        Some(original.extracted.fact().id().clone()));
    rig.fixture.set_time(900);
    let frozen = visible(rig.read(&original,&later.anchor,900,FilingReadMode::Operational,latest(300),None).unwrap()).unwrap();
    assert_eq!(frozen.fact().id(),original.extracted.fact().id());
    assert_eq!(visible(rig.read(&revised,&later.anchor,900,FilingReadMode::Operational,latest(600),None).unwrap())
        .unwrap().fact().id(),revised.extracted.fact().id());
    rig = rig.reopen();
    assert_eq!(frozen,visible(rig.read(&original,&later.anchor,900,FilingReadMode::Operational,latest(300),None).unwrap()).unwrap());
    let path = rig.node.cas().root_path(raw2.raw.cas_root);
    fs::rename(&path,path.with_extension("withheld")).unwrap();
    // The newer whole anchor does not permit reading a later source at a
    // deliberately earlier policy time, even when declared delivery predates it.
    assert_eq!(frozen,visible(rig.read(&original,&later.anchor,900,FilingReadMode::Operational,latest(300),None).unwrap()).unwrap());
    assert!(rig.read(&revised,&later.anchor,900,FilingReadMode::Operational,latest(600),None).is_err());
}

fn material_write<'a>(filing:&'a Filing, source:&RetainedFilingSource, witness:&RetainedFilingSource, key:&'a str) -> FilingWrite<'a> {
    FilingWrite { key,extraction:&filing.extracted,filing_act:&filing.act,source:source.clone(),
        evidence:FilingAvailabilityEvidence { witness:witness.clone(),available_to_decider:AvailabilityTime::at(at(30)),
            public_at:Some(SupportedTime::at(at(filing.published))) },replaces:None }
}

#[test]
fn unknown_response_material_is_bound_persisted_and_rechecked_after_restart() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    let raw_only = rig.raw_handoff(&raw); let witness_only = rig.raw_handoff(&witness);
    let write = material_write(&original,&raw,&witness,"material");
    rig.fixture.set_time(100); rig.clock.seconds.store(100,Ordering::SeqCst);
    let before = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&raw_only,witness:&witness_only },&registry(),&rig.fixture.context()),Err(FilingStoreError::Capture(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,0);
    assert_eq!(cas_files(rig.node.cas().root_dir()),before);

    let [source,proof] = rig.material_handoffs([&raw,&witness],20,21);
    let policy_cut = source.evidence().material_policy_cut().unwrap();
    assert_eq!(policy_cut,proof.evidence().material_policy_cut().unwrap());
    rig.fixture.set_time(100);
    let first = visible(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&source,witness:&proof },&registry(),&rig.fixture.context()).unwrap());
    let batch = rig.node.ledger().batches_for(ContextId::CellFil).last().unwrap();
    assert!(batch.deltas.iter().any(|delta| delta.refs.contains(&policy_cut)));
    let delta = batch.deltas.iter().find(|delta| delta.kind == "filing.admitted").unwrap();
    let event = fpline_envelope::json::parse(&delta.payload).unwrap();
    assert_eq!(event.get("schema").and_then(fpline_envelope::JsonValue::as_str),Some("fpline.admitted-filing/2"));
    assert!(event.get("material").is_some());
    assert!(matches!(rig.read(&original,&first.anchor,99,FilingReadMode::Operational,latest(99),None).unwrap(),Projected::NotFound));
    let selected = visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap();
    assert_eq!(selected.fact().raw_token(),"10");
    rig = rig.reopen(); rig.clock.fail.store(true,Ordering::SeqCst);
    let replay = visible(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&source,witness:&proof },&registry(),&rig.fixture.context()).unwrap());
    assert!(replay.already_prepared); assert_eq!(replay.receipt,first.receipt);
    assert_eq!(selected,visible(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap()).unwrap());
    let policy_root = rig.node.ledger().batches_for(ContextId::CellSrc).iter().find(|b| b.seq == policy_cut.seq).unwrap()
        .deltas.iter().find(|d| d.kind == "harvest.store.event").unwrap().cas_root.unwrap();
    let path = rig.node.cas().root_path(policy_root); fs::rename(&path,path.with_extension("withheld")).unwrap();
    assert!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).is_err());
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != raw.raw.source_sha256.as_bytes());
    rig.fixture.refresh_disclosure(3);
    assert!(matches!(rig.read(&original,&first.anchor,100,FilingReadMode::Operational,latest(100),None).unwrap(),Projected::NotFound));
}

#[test]
fn material_handoffs_cannot_replace_legacy_keys_or_other_source_receipts() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    let legacy = rig.admit(&original,&raw,&witness,"legacy",100,AvailabilityTime::at(at(30)),None);
    let original_payload = rig.node.ledger().batches_for(ContextId::CellFil).last().unwrap().deltas.clone();
    let [source,proof] = rig.material_handoffs([&raw,&witness],120,121);
    rig.fixture.set_time(130); rig.clock.fail.store(true,Ordering::SeqCst);
    let write = material_write(&original,&raw,&witness,"legacy");
    assert!(matches!(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&source,witness:&proof },&registry(),&rig.fixture.context()),Err(FilingStoreError::Conflict(_))));
    assert!(matches!(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&proof,witness:&source },&registry(),&rig.fixture.context()),Err(FilingStoreError::Invalid(_))));
    let replay = visible(rig.node.admit_extracted_filing(&rig.credential,501,&rig.scope,&write,&registry(),&rig.fixture.context()).unwrap());
    assert_eq!(replay.receipt,legacy.receipt); assert!(replay.already_prepared);
    assert_eq!(rig.node.ledger().batches_for(ContextId::CellFil).last().unwrap().deltas,original_payload);
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,1);
}

#[test]
fn fresh_filing_rechecks_permissions_at_its_clock_before_any_cas_write() {
    let original = filing("10",FilingVintage::OriginallyFiled,-20,"v1",None);
    let mut rig = Rig::new(&[&original]); let (raw,witness) = rig.input(&original,0);
    let [source,proof] = rig.material_handoffs([&raw,&witness],20,21);
    rig.fixture.set_time(100); rig.clock.seconds.store(99,Ordering::SeqCst);
    let write = material_write(&original,&raw,&witness,"clock");
    let before = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&source,witness:&proof },&registry(),&rig.fixture.context()),Err(FilingStoreError::Invalid(_))));
    for grant in &mut rig.fixture.current_rights { grant.validity = TimeInterval::new(at(-86_400),at(150)).unwrap(); }
    rig.fixture.refresh_disclosure(3); rig.clock.seconds.store(200,Ordering::SeqCst);
    assert!(matches!(rig.node.admit_captured_filing(&rig.credential,501,&rig.scope,&write,
        FilingMaterial { source:&source,witness:&proof },&registry(),&rig.fixture.context()).unwrap(),Projected::NotFound));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq,0);
    assert_eq!(cas_files(rig.node.cas().root_dir()),before);
}

fn cas_files(path:&Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { files.extend(cas_files(&path)); } else { files.push(path); }
    }
    files.sort(); files
}
