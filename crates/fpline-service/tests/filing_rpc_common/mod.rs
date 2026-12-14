//! Synthetic official-byte and publication handoffs for the real service path.
//! Extractors, authenticated admission, governed capture, CAS and ledger remain real.
use crate::{records_common, source_common};

use std::{collections::BTreeMap, path::{Path,PathBuf}, sync::{Arc,atomic::{AtomicBool,AtomicI64,AtomicU64,Ordering}}, time::{SystemTime,UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest,hash::{hash,sha256_bytes}};
use fpline_filing::{admission::*, extract::{ExtractionRequest,extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction,ConditionalGet,HarvestCadence,HarvestPlan,HarvestPlanSpec,
    governor::{GovernorConfig,HostClass,HostConfig}, response::ReceivedResponse};
use fpline_service::{CallerSurface,ProcessRole,ServiceNode,ServiceRoleCap,SessionCredential,
    clock::RecordClock, filing_store::*, harvest_store::PrepareOutcome};
use fpline_time::{AvailabilityTime,CivilDate,LegalTime,SupportedTime,TimeEvidence,TimeInterval,TimeSource};
use fpline_units::Registry;
use fpline_xbrl::{taxonomy::{PinnedResource,PinnedTaxonomyPackage,TaxonomyLimits,TaxonomySet,package_manifest_sha256},
    xbrl::{PeriodDate,PeriodDateKind,XbrlPeriod}};
use source_common::{Fixture,at,id,world};

const ENTRY: &str = "https://example.invalid/filing.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:durable-filing"><xs:element name="Energy" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#;
pub fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
pub fn registry() -> Registry {
    let mut owner = fpline_envelope::json::parse(include_bytes!("../fixtures/filing-deployment-deny-all.json")).unwrap();
    let fpline_envelope::JsonValue::Object(fields) = &mut owner else { panic!("owner fixture object"); };
    fields.insert("registry".into(), fpline_envelope::JsonValue::Object(BTreeMap::from([
        ("bases_toml".into(), fpline_envelope::JsonValue::string(include_str!("../../../../fixtures/golden/registry/bases/input.toml"))),
        ("bindings".into(), fpline_envelope::JsonValue::Array(vec![fpline_envelope::JsonValue::Object(BTreeMap::from([
            ("basis".into(), fpline_envelope::JsonValue::string("BTU-IT")),
            ("unit".into(), fpline_envelope::JsonValue::string("Dth")),
        ]))])),
    ])));
    let basis = fpline_service::FilingDeploymentConfig::parse(&fpline_envelope::json::encode(&owner).unwrap()).unwrap()
        .quantity_registry()
        .basis::<fpline_units::EnergyKind>(&fpline_core::BasisId::parse("BTU-IT").unwrap())
        .unwrap()
        .clone();
    Registry::new([basis], []).unwrap()
}
fn visible<T>(result: Projected<T>) -> T { match result { Projected::Visible(v) => v, _ => panic!("expected visible admitted fixture") } }
fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-filing-rpc-{}-{}-{}",std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)))
}
fn evidence_time(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp,at(seconds),Some(0)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig { host:"example.invalid".into(), class:HostClass::FederalBulk,
    initial_backoff_seconds:2,maximum_backoff_seconds:16 }],hash(b"typed filing source budget")).unwrap() }

pub struct Filing {
    pub xml: String,
    pub extracted: AdmittedExtraction,
    act: LegalFact,
    witness: String,
    published: i64,
}
pub fn filing(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str, previous: Option<&Filing>) -> Filing {
    filing_with_label(token,vintage,published,mapping_note,previous,Label::public())
}
fn filing_with_label(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str, previous: Option<&Filing>, label:Label) -> Filing {
    filing_with_company_label(token,vintage,published,mapping_note,previous,label,"C001060")
}
pub fn filing_with_company_label(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str, previous: Option<&Filing>, label:Label, company: &str) -> Filing {
    let date = |s: &str| PeriodDate { lexical:s.into(),kind:PeriodDateKind::Date };
    let period = XbrlPeriod::Duration { start: date("2025-01-01"), end: date("2025-12-31") };
    let convention = PeriodConvention::FixedOffset { minutes_east_of_utc:0,authority:sha(b"synthetic reporting offset") };
    filing_with_period(token, vintage, published, mapping_note, previous, label, company, period, convention)
}

#[allow(clippy::too_many_arguments)]
pub fn filing_with_period(token: &str, vintage: FilingVintage, published: i64, mapping_note: &str,
    previous: Option<&Filing>, label: Label, company: &str, period: XbrlPeriod, convention: PeriodConvention,
) -> Filing {
    let (period_xml, kind) = match &period {
        XbrlPeriod::Instant(value) => (format!("<xbrli:instant>{}</xbrli:instant>", value.lexical), "instant"),
        XbrlPeriod::Duration { start, end } => (format!("<xbrli:startDate>{}</xbrli:startDate><xbrli:endDate>{}</xbrli:endDate>",
            start.lexical, end.lexical), "duration"),
        XbrlPeriod::Forever => panic!("fixture requires a finite period"),
    };
    let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="urn:synthetic:durable-filing">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">{company}</xbrli:identifier></xbrli:entity><xbrli:period>{period_xml}</xbrli:period></xbrli:context>
<xbrli:unit id="u"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit><t:Energy contextRef="c" unitRef="u" decimals="INF">{token}</t:Energy></xbrli:xbrl>"#);
    from_original(xml, vintage, published, mapping_note, previous, label, company, period, convention, kind)
}

/// Re-extract the fixture from retained bytes, using the same independent
/// taxonomy, reporting interval, act inputs and mapping as admission.
#[allow(dead_code)]
pub fn reparse_retained(xml: String, vintage: FilingVintage, published: i64, mapping_note: &str) -> Filing {
    let date = |s: &str| PeriodDate { lexical:s.into(),kind:PeriodDateKind::Date };
    let period = XbrlPeriod::Duration { start: date("2025-01-01"), end: date("2025-12-31") };
    let convention = PeriodConvention::FixedOffset { minutes_east_of_utc:0,authority:sha(b"synthetic reporting offset") };
    from_original(xml, vintage, published, mapping_note, None, Label::public(), "C001060", period, convention, "duration")
}

#[allow(clippy::too_many_arguments)]
fn from_original(xml: String, vintage: FilingVintage, published: i64, mapping_note: &str,
    previous: Option<&Filing>, label: Label, company: &str, period: XbrlPeriod, convention: PeriodConvention,
    kind: &str,
) -> Filing {
    let schema = std::str::from_utf8(SCHEMA).unwrap().replace("periodType=\"duration\"", &format!("periodType=\"{kind}\""));
    let schema = schema.as_bytes();
    let resources = [PinnedResource { uri:ENTRY,bytes:schema,sha256:sha256_bytes(schema) }];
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
    let request = ExtractionRequest { form:FilingForm::Form2,entity_scheme:"urn:synthetic:cid".into(),entity_identifier:company.into(),
        effective_on:CivilDate::new(2025,7,1).unwrap(), periods:BTreeMap::from([("current".into(),period)]) };
    let batch = extract_xbrl(xml.as_bytes(),sha256_bytes(xml.as_bytes()),&taxonomy,&map,&request).unwrap();
    let restrictions = SourceRestrictions { label:Label::public(),rights:RightsManifest::new([]).unwrap() };
    let act = if let Some(previous) = previous { previous.act.clone() } else {
        let mut spec = records_common::legal_spec(&world(),at(published-1).unix_seconds(),LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id(company));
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
    let respondent = XbrlRespondentBinding { scheme:"urn:synthetic:cid".into(),identifier:company.into(),
        respondent:FilingRespondent::Cid(id(company)),authority:sha(b"synthetic CID authority") };
    let extracted = match previous {
        Some(old) => reextract_xbrl(old.extracted.fact(),&batch,"value",0,&respondent,&admission,convention,&registry(),&act,&restrictions,&Label::public()),
        None => admit_xbrl(&batch,"value",0,&respondent,&admission,convention,&registry(),&act,&restrictions,&Label::public()),
    }.unwrap();
    let witness = format!("<synthetic-publication source-sha256=\"{}\" published-unix=\"{}\"/>",sha(xml.as_bytes()).to_hex(),at(published).unix_seconds());
    Filing { xml,extracted,act,witness,published }
}

#[derive(Clone)]
struct Clock { seconds:Arc<AtomicI64>, bound:Arc<AtomicU64>, fail:Arc<AtomicBool> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence,String> {
        if self.fail.load(Ordering::SeqCst) { Err("synthetic unavailable record clock".into()) }
        else { TimeEvidence::new(TimeSource::Ntp,at(self.seconds.load(Ordering::SeqCst)),Some(self.bound.load(Ordering::SeqCst))).map_err(|e| e.to_string()) }
    }
}
pub struct Rig { pub dir:PathBuf,pub node:ServiceNode,pub credential:SessionCredential,pub fixture:Fixture,plan:HarvestPlan,pub scope:FilingDecisionScope,clock:Clock }
impl Rig {
    pub fn new(filings: &[&Filing]) -> Self {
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
    pub fn input(&mut self,filing:&Filing,start:i64) -> (RetainedFilingSource,RetainedFilingSource) {
        (self.capture(filing.xml.as_bytes(),start),self.capture(filing.witness.as_bytes(),start+10))
    }
    pub fn admit(&mut self,f:&Filing,source:&RetainedFilingSource,witness:&RetainedFilingSource,key:&str,at_record:i64,available:AvailabilityTime,replaces:Option<FilingFactId>) -> FilingCommit {
        self.admit_with_publication(f,source,witness,key,at_record,available,Some(SupportedTime::at(at(f.published))),replaces)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn admit_with_publication(&mut self,f:&Filing,source:&RetainedFilingSource,witness:&RetainedFilingSource,key:&str,
        at_record:i64,available:AvailabilityTime,public_at:Option<SupportedTime>,replaces:Option<FilingFactId>) -> FilingCommit {
        self.clock.seconds.store(at_record,Ordering::SeqCst); self.fixture.set_time(at_record);
        let write = FilingWrite { key,extraction:&f.extracted,filing_act:&f.act,source:source.clone(),
            evidence:FilingAvailabilityEvidence { witness:witness.clone(),available_to_decider:available,public_at },replaces };
        visible(self.node.admit_extracted_filing(&self.credential,501,&self.scope,&write,&registry(),&self.fixture.context()).unwrap())
    }
    pub fn set_time(&mut self, seconds:i64) {
        self.clock.seconds.store(seconds,Ordering::SeqCst);
        self.fixture.set_time(seconds);
    }
    pub fn reopen(self) -> Self {
        let Self { dir,node,fixture,plan,scope,clock,.. } = self;
        drop(node);
        let mut node = open(&dir,&clock); let credential = credential(&mut node);
        Self { dir,node,credential,fixture,plan,scope,clock }
    }
}
fn open(dir:&Path,clock:&Clock) -> ServiceNode { ServiceNode::open_with_clock(ProcessRole::Harvester,dir,world(),[82;32],None,Box::new(clock.clone())).unwrap() }
fn credential(node:&mut ServiceNode) -> SessionCredential { node.sessions_mut().issue("reader",[ServiceRoleCap::FilingWrite,ServiceRoleCap::Harvester,ServiceRoleCap::OperatorRead].into_iter().collect(),CallerSurface::Service,"fplined",501) }
