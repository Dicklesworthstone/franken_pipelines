//! Cross-schedule source integration over the real governor, XBRL decoder,
//! filing authority and retained CAS. Every source and interpretation here is
//! synthetic regression evidence, never a live issuer, official map or KA gate.
#![cfg(feature = "m0")]
#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_fuel/codec.rs"] mod codec;
#[path = "filing_fuel/page520.rs"] mod page520;
#[path = "filing_fuel/completeness.rs"] mod completeness;
#[path = "filing_fuel/deployment.rs"] mod deployment;
#[path = "filing_fuel/cer.rs"] mod cer;
#[path = "filing_fuel/explanations.rs"] mod explanations;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::filing_quarters::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::{admission::*, extract::{ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::ContextId;
use fpline_regscreen::cross_schedule_fuel::*;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    clock::RecordClock, filing_store::*, fuel_inputs::{CrossScheduleInput, FuelInputError, ResolvedCrossSchedule},
    harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome}};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{Rational, Registry, RuntimeId};
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
use source_common::{Fixture, at, id, world};

const ENTRY: &str = "https://example.invalid/fuel.xsd";
const NS: &str = "urn:synthetic:cross-schedule";
const MAPPING: &[u8] = b"Synthetic owner interpretation: Form 2 station rows North, South, Total; Total is a printed subtotal. Annual Fuel and Deliveries are Page 520; Peak is Page 518. Q1 direct, Q2 and Q3 compatible YTD differences; Q4 a reported Form 2 quarter. No independent oracle qualification.";
const TOLERANCE: &[u8] = b"Synthetic tolerance registry row: abs(a-b) <= max(1 Dth, 1e-6 * abs(reference)); no caller override.";

fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn energy_basis() -> fpline_units::BasisRow {
    // Use the exact canonical owner registry interpretation from admission
    // onward, including its source citation, so a standalone daemon can reopen
    // these facts without silently substituting a different basis definition.
    let mut owner = json::parse(include_bytes!("fixtures/filing-deployment-deny-all.json")).unwrap();
    let JsonValue::Object(fields) = &mut owner else { panic!("owner fixture object"); };
    fields.insert("registry".into(), JsonValue::Object(BTreeMap::from([
        ("bases_toml".into(), JsonValue::string(include_str!("../../../fixtures/golden/registry/bases/input.toml"))),
        ("bindings".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("basis".into(), JsonValue::string("BTU-IT")), ("unit".into(), JsonValue::string("Dth")),
        ]))])),
    ])));
    fpline_service::FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap()
        .quantity_registry().basis::<fpline_units::EnergyKind>(&fpline_core::BasisId::parse("BTU-IT").unwrap()).unwrap().clone()
}
fn registry() -> Registry { Registry::new([energy_basis()], []).unwrap() }
fn visible<T>(value: Projected<T>) -> T { match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic fuel evidence") } }
fn trusted_temp_dir(name: &str) -> PathBuf {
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
    let dir = base.join(name);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    }
    #[cfg(not(unix))]
    std::fs::create_dir(&dir).unwrap();
    dir
}
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn qname(name: &str) -> FilingQName { FilingQName { namespace: NS.into(), local_name: name.into() } }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
    initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], hash(b"synthetic cross-schedule capture budget")).unwrap() }

struct Filing {
    xml: String, witness: String, act: LegalFact, facts: BTreeMap<String, AdmittedExtraction>, published: i64,
}
struct FilingRelease<'a> { ns: &'a str, entry: &'a str, year: i32, filing_id: ScopeId, published: i64 }
type FilingRow<'a> = (&'a str, &'a str, &'a str, Option<&'a str>, &'a str, &'a str);

impl Filing {
    fn new(quarter: Option<u8>, nil_annual_fuel: bool) -> Self {
        let rows = match quarter {
            None => vec![
                ("north", "StationFuel", "annual", Some("North"), "508", "100"),
                ("south", "StationFuel", "annual", Some("South"), "508", "200"),
                ("subtotal", "StationFuel", "annual", Some("Total"), "508", "300"),
                ("fuel", "Fuel", "annual", None, "520", "300"),
                ("deliveries", "Deliveries", "annual", None, "520", "36500"),
                ("peak", "Peak", "annual", None, "518", "80"),
                ("q4", "Fuel", "q4", None, "520", "75"),
            ],
            Some(1) => vec![("fuel", "Fuel", "current", None, "520", "50")],
            Some(2) => vec![("fuel", "Fuel", "current", None, "520", "125")],
            Some(3) => vec![("fuel", "Fuel", "current", None, "520", "225")],
            _ => panic!("only Q1 through Q3 use separate synthetic filings"),
        };
        Self::from_rows(quarter, nil_annual_fuel, &["StationFuel", "Fuel", "Deliveries", "Peak"], &rows)
    }

    fn from_rows(
        quarter: Option<u8>, nil_annual_fuel: bool, concepts: &[&str],
        rows: &[FilingRow<'_>],
    ) -> Self {
        let release = FilingRelease { ns: NS, entry: ENTRY, year: 2025,
            filing_id: id(&format!("synthetic-fuel-{}", quarter.unwrap_or(4))),
            published: 1 + i64::from(quarter.unwrap_or(4)) };
        Self::from_release(release, quarter, nil_annual_fuel, concepts, rows)
    }
    fn from_release(
        release: FilingRelease<'_>, quarter: Option<u8>, nil_annual_fuel: bool,
        concepts: &[&str], rows: &[FilingRow<'_>],
    ) -> Self {
        Self::from_release_for_cid("C001060", release, quarter, nil_annual_fuel, concepts, rows)
    }
    fn from_release_for_cid(
        cid: &str, release: FilingRelease<'_>, quarter: Option<u8>, nil_annual_fuel: bool,
        concepts: &[&str], rows: &[FilingRow<'_>],
    ) -> Self {
        let FilingRelease { ns, entry, year, filing_id, published } = release;
        let next_year = year + 1;
        let mut extra_elements = BTreeSet::from(["SystemAxis", "Main"]);
        for (_, _, _, station, _, _) in rows {
            if let Some(member) = station {
                extra_elements.insert("StationAxis");
                extra_elements.insert(member);
            }
        }
        let extra_schema = extra_elements.into_iter().map(|name|
            format!(r#"<xs:element name="{name}" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#)
        ).collect::<String>();
        let schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{ns}">{}{extra_schema}</xs:schema>"#,
            concepts.iter().map(|name| {
                let period_type = if rows.iter().any(|(_, concept, period, ..)| concept == name && *period == "opening") { "instant" } else { "duration" };
                format!(r#"<xs:element name="{name}" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="{period_type}" nillable="true"/>"#)
            }).collect::<String>());
        let resources = [PinnedResource { uri: entry, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic-fuel", version: "1", entrypoint: entry,
            resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let pin = taxonomy.resolve(entry).unwrap();
        let mut map = format!(r#"schema_version = 1
id = "synthetic-fuel-map"
package_id = "synthetic-fuel"
taxonomy_version = "1"
entrypoint = "{entry}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "{year}-01-01"
effective_to = "{next_year}-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
        let mut contexts = BTreeMap::new(); let mut values = String::new();
        for (slot, concept, period, station, page, amount) in rows {
            let station_dimension = station.map_or(String::new(), |member| format!(r#", {{ axis = "{{{ns}}}StationAxis", container = "segment", member = "{{{ns}}}{member}" }}"#));
            let form = if quarter.is_some() { "3Q" } else { "2" };
            map.push_str(&format!(r#"
[[concepts]]
id = "{slot}"
form = "{form}"
page = "{page}"
line = "{slot}"
column = "reported"
period = "{period}"
required = true
collected = true
concept = "{{{ns}}}{concept}"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{{ns}}}Dth"], output = "Dth", basis = "BTU-IT" }}
dimensions = [{{ axis = "{{{ns}}}SystemAxis", container = "segment", member = "{{{ns}}}Main" }}{station_dimension}]
authority = "synthetic:owner-fuel-map"
"#));
            let context = format!("{period}-{}", station.unwrap_or("system"));
            let (start, end) = match (quarter, *period) {
                (_, "q4") => ("10-01", "12-31"),
                (Some(1), _) => ("01-01", "03-31"),
                (Some(2), _) => ("01-01", "06-30"),
                (Some(3), _) => ("01-01", "09-30"),
                _ => ("01-01", "12-31"),
            };
            let station_member = station.map_or(String::new(), |member|
                format!(r#"<xbrldi:explicitMember dimension="t:StationAxis">t:{member}</xbrldi:explicitMember>"#));
            let time = if *period == "opening" {
                format!("<xbrli:instant>{}-12-31</xbrli:instant>", year - 1)
            } else {
                format!("<xbrli:startDate>{year}-{start}</xbrli:startDate><xbrli:endDate>{year}-{end}</xbrli:endDate>")
            };
            contexts.insert(context.clone(), format!(r#"<xbrli:context id="{context}"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">{cid}</xbrli:identifier><xbrli:segment><xbrldi:explicitMember dimension="t:SystemAxis">t:Main</xbrldi:explicitMember>{station_member}</xbrldi:segment></xbrli:entity><xbrli:period>{time}</xbrli:period></xbrli:context>"#));
            if quarter.is_none() && *slot == "fuel" && nil_annual_fuel || *amount == "nil" {
                values.push_str(&format!(r#"<t:{concept} contextRef="{context}" unitRef="u" xsi:nil="true"/>"#));
            } else {
                values.push_str(&format!(r#"<t:{concept} contextRef="{context}" unitRef="u" decimals="INF">{amount}</t:{concept}>"#));
            }
        }
        let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:t="{ns}"><link:schemaRef xlink:type="simple" xlink:href="{entry}"/>{}<xbrli:unit id="u"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit>{values}</xbrli:xbrl>"#,
            contexts.into_values().collect::<String>());
        let date = |text: &str| PeriodDate { lexical: format!("{year}-{text}"), kind: PeriodDateKind::Date };
        let duration = |start, end| XbrlPeriod::Duration { start: date(start), end: date(end) };
        let periods = match quarter {
            None => BTreeMap::from([("annual".into(), duration("01-01", "12-31")), ("q4".into(), duration("10-01", "12-31")),
                ("opening".into(), XbrlPeriod::Instant(PeriodDate { lexical: format!("{}-12-31", year - 1), kind: PeriodDateKind::Date }))]),
            Some(value) => BTreeMap::from([("current".into(), duration("01-01", match value { 1 => "03-31", 2 => "06-30", _ => "09-30" }))]),
        };
        let request = ExtractionRequest { form: if quarter.is_some() { FilingForm::Form3Q } else { FilingForm::Form2 },
            entity_scheme: "urn:synthetic:cid".into(), entity_identifier: cid.into(), effective_on: CivilDate::new(year, 7, 1).unwrap(), periods };
        let mapping = ConceptMap::load(&map, sha256_bytes(map.as_bytes())).unwrap();
        let extracted = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &mapping, &request).unwrap();
        let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
        let mut act_spec = records_common::legal_spec(&world(), at(published - 1).unix_seconds(), LegalStatus::Filed);
        act_spec.kind = LegalKind::FilingAct; act_spec.issuer = Issuer::Transporter(id(cid));
        act_spec.instrument = LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic issuer filing".into() };
        act_spec.payload = LegalPayload::clause("synthetic gas filing".into(), sha(xml.as_bytes())).unwrap();
        act_spec.time = LegalTime::new(SupportedTime::at(at(published - 1)), TimeInterval::new(at(-86_400), at(86_400)).unwrap(), AvailabilityTime::at(at(published)), evidence(published));
        act_spec.conditions.clear(); act_spec.refund_conditions.clear(); act_spec.retroactivity = Retroactivity::None;
        act_spec.provenance.sources.insert(sha(xml.as_bytes()));
        act_spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(xml.as_bytes())), restrictions.clone())]);
        let act = LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap();
        let admission = FilingAdmissionContext { world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
            publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly };
        let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: cid.into(),
            respondent: FilingRespondent::Cid(id(cid)), authority: sha(b"synthetic respondent authority") };
        let facts = rows.iter().map(|(slot, ..)| ((*slot).into(), admit_xbrl(&extracted, slot, 0, &respondent, &admission,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset") },
            &registry(), &act, &restrictions, &Label::public()).unwrap())).collect();
        let witness = format!("Synthetic filing source={} publication={published}", sha(xml.as_bytes()).to_hex());
        Self { xml, witness, act, facts, published }
    }
}

#[derive(Clone)]
struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock { fn observe(&self) -> Result<TimeEvidence, String> { Ok(evidence(self.0.load(Ordering::SeqCst))) } }
struct Inputs { raw: CaptureReceipt, witness: CaptureReceipt, source: CapturedBytes, proof: CapturedBytes }
struct Rig { dir: PathBuf, node: ServiceNode, credential: SessionCredential, fixture: Fixture, plan: HarvestPlanSpec, scope: FilingDecisionScope, clock: Clock }
impl Rig {
    fn new(filings: &[Filing]) -> Self {
        let text = source_common::registry(&["fixture.one"], source_common::ROBOTS).replace("format = \"csv\"", "format = \"txt\"");
        let mut fixture = Fixture::from_text(text, source_common::ROBOTS);
        let objects: Vec<_> = [hash(MAPPING), hash(TOLERANCE)].into_iter().chain(filings.iter().flat_map(|filing|
            [hash(filing.xml.as_bytes()), hash(filing.witness.as_bytes()), filing.act.id().digest()].into_iter()
                .chain(filing.facts.values().map(|value| value.fact().digest())))).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        fixture.entitlements.push(EntitlementGrant { id: id("fuel-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [id("analysis")].into_iter().collect(),
            access: EntitlementAccess::Content, validity: source_common::validity() });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec { dataset: id("synthetic-cross-schedule"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
            generation: 1, client: "fpline-source".into(), governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
            requests: vec![fixture.request()] };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = trusted_temp_dir(&format!("fpline-filing-fuel-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let clock = Clock(Arc::new(AtomicI64::new(0)));
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope { world: world(),
            context: id("CELL-FIL"), principal: id("reader"), observation_policy: hash(b"synthetic frozen gas-schedule observation policy") } }
    }
    fn time(&mut self, seconds: i64) { self.fixture.set_time(seconds); self.clock.0.store(seconds, Ordering::SeqCst); }
    fn capture(&mut self, bytes: &[u8], seconds: i64) -> CaptureReceipt {
        self.time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let request = fixture.request();
        let slot = u64::try_from(seconds).unwrap() / 10;
        let (plan, usage) = filing_capture_plan::for_slot(fixture, &self.plan, &request, slot);
        let context = ViewContext { usage: &usage, ..fixture.context() };
        let captured = self.node.with_governed_capture(id("reader"), config(), at(0), |store| {
            let pending = visible(store.prepare(&plan, &request, slot, 0, None,
                &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?);
            let PrepareOutcome::Dispatch(request) = pending else { panic!("fresh synthetic source capture"); };
            let length = bytes.len().to_string(); let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200, headers: &headers,
                body: bytes, transfer_complete: true, retrieved_at: at(seconds) }, &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; captured
    }
    fn material(&mut self, receipts: &[&CaptureReceipt], seconds: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap(); let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let raw = receipt.raw.as_ref().unwrap();
            let source = self.fixture.catalog.bind_source(original.source_key(), original.artifact_scope(), Digest::from_bytes(*raw.source_sha256.as_bytes())).unwrap();
            let mut permission = self.fixture.spec.permissions.iter().find(|permission|
                permission.operation == SourceOperation::ReplayOpen && permission.source == original).unwrap().clone();
            permission.source = source.clone(); permission.rights.source = source.rights();
            permission.rights.id = id(&format!("fuel.material.{}", source.rights().source));
            self.fixture.current_rights.push(permission.rights.clone()); self.fixture.spec.permissions.push(permission);
            self.fixture.usage.sources.insert(source.rights(), self.fixture.usage.sources[&original.rights()].clone());
            requests.push(replay.replay_material(source).unwrap());
        }
        self.fixture.spec.epoch += 1; self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
        self.time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(seconds))).unwrap();
        self.time(seconds); let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store| receipts.iter().zip(&requests).map(|(receipt, request)|
            store.read_material(receipt.raw.as_ref().unwrap(), &replay, request, &fixture.catalog, &fixture.policy(), &fixture.context()).map(visible)).collect()).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; result
    }
    fn admit(&mut self, filing: &Filing, start: i64, missing: Option<&str>, unavailable: Option<&str>) -> (Inputs, String) {
        let raw = self.capture(filing.xml.as_bytes(), start); let witness = self.capture(filing.witness.as_bytes(), start + 10);
        let mut material = self.material(&[&raw, &witness], start + 20).into_iter();
        let inputs = Inputs { raw, witness, source: material.next().unwrap(), proof: material.next().unwrap() };
        let mut anchor = String::new();
        for (index, (slot, extraction)) in filing.facts.iter().filter(|(slot, _)| Some(slot.as_str()) != missing).enumerate() {
            self.time(start + 30 + index as i64);
            let write = FilingWrite { key: &format!("fuel-{}-{slot}", filing.published), extraction, filing_act: &filing.act,
                source: RetainedFilingSource { raw: inputs.raw.raw.as_ref().unwrap().clone(), committed: inputs.raw.committed },
                evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource { raw: inputs.witness.raw.as_ref().unwrap().clone(), committed: inputs.witness.committed },
                    available_to_decider: AvailabilityTime::at(at(if Some(slot.as_str()) == unavailable { 900 } else { start + 29 })),
                    public_at: Some(SupportedTime::at(at(filing.published))) }, replaces: None };
            anchor = visible(self.node.admit_captured_filing(&self.credential, 501, &self.scope, &write,
                FilingMaterial { source: &inputs.source, witness: &inputs.proof }, &registry(), &self.fixture.context()).unwrap()).anchor;
        }
        (inputs, anchor)
    }
    fn slot(&self, filing: &Filing, name: &str, anchor: &str, seconds: i64) -> FilingQuarterSource {
        let fact = visible(filing.facts[name].fact().project(&self.fixture.context()).unwrap()).unwrap();
        let selected = self.node.read_admitted_filing(&self.credential, 501, &self.scope, &FilingRead {
            anchor: anchor.into(), cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(seconds))), decided_at: at(seconds), mode: FilingReadMode::Operational, require_fact: None,
        }, &registry(), &self.fixture.context()).unwrap();
        let (source_sha256s, expected_fact) = match selected {
            Projected::Visible(Ok(selected)) => (selected.material_source_sha256s().clone(), Some(selected.fact().id().clone())),
            // This fixture knows the source, policy and intentionally absent
            // or unavailable admission. Production resolution proves absence
            // against the complete authorized retained scope.
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) | Projected::NotFound =>
                (BTreeSet::from([sha(filing.xml.as_bytes())]), None),
            other => panic!("unexpected synthetic selection failure: {other:?}"),
        };
        FilingQuarterSource { binding: FilingQuarterBinding { cell: fact.key().cell.clone(), extraction: fact.extraction().clone(), source_sha256s, expected_fact }, selected: None }
    }
    fn compute(&self, input: &CrossScheduleInput, anchor: &str) -> Result<Projected<ResolvedCrossSchedule>, FuelInputError> {
        self.node.compute_cross_schedule_fuel(&self.credential, 501, &self.scope, input, anchor, &registry(), &self.fixture.context())
    }
    fn reopen(self) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        Self { dir, node, credential, fixture, plan, scope, clock }
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode { ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [72; 32], None, Box::new(clock.clone())).unwrap() }
fn credential(node: &mut ServiceNode) -> SessionCredential { node.sessions_mut().issue("reader",
    [ServiceRoleCap::PublicRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead].into_iter().collect(), CallerSurface::Service, "fplined", 501) }

fn setup(nil: bool, missing: Option<&str>) -> (Rig, CrossScheduleInput, String) {
    setup_with_unavailable(nil, missing, None)
}
fn setup_with_unavailable(nil: bool, missing: Option<&str>, unavailable: Option<&str>) -> (Rig, CrossScheduleInput, String) {
    let filings = [Filing::new(None, nil), Filing::new(Some(1), false), Filing::new(Some(2), false), Filing::new(Some(3), false)];
    setup_filings(filings, missing, unavailable)
}
fn setup_filings(filings: [Filing; 4], missing: Option<&str>, unavailable: Option<&str>) -> (Rig, CrossScheduleInput, String) {
    let mut rig = Rig::new(&filings);
    let mapping = rig.capture(MAPPING, 0); let tolerance = rig.capture(TOLERANCE, 10);
    let mut captures = rig.material(&[&mapping, &tolerance], 20).into_iter();
    let mapping = captures.next().unwrap(); let tolerance = captures.next().unwrap();
    let mut material = Vec::new(); let mut anchor = String::new();
    for (index, filing) in filings.iter().enumerate() {
        let (inputs, committed) = rig.admit(filing, 50 + index as i64 * 100,
            if index == 0 { missing } else { None }, if index == 0 { unavailable } else { None });
        material.push(inputs); anchor = committed;
    }
    let seconds = rig.clock.0.load(Ordering::SeqCst);
    let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(), rig.node.ledger().head(ContextId::CellFil).seq, at(seconds)).unwrap();
    let admission = FilingAdmission { sequence: cut.sequence(), ordinal: 0, available_to_decider: AvailabilityTime::at(at(seconds)), witness: hash(MAPPING),
        restrictions: SourceRestrictions { label: Label::public(), rights: RightsManifest::new(rig.fixture.current_rights.iter().map(|grant| grant.source)).unwrap() } };
    let annual = rig.slot(&filings[0], "fuel", &anchor, seconds);
    let coordinate = match &annual.binding.cell.locator {
        FilingLocator::Xbrl { element, dimensions, .. } => FilingQuantityCoordinate::Xbrl { element: element.clone(), dimensions: dimensions.clone() },
        _ => panic!("source decoder must preserve XBRL coordinates"),
    };
    let contract = FilingQuarterContract { mapping_source: sha(MAPPING), admission: admission.clone(), scope: rig.scope.clone(), cut: cut.clone(),
        policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)), respondent: FilingRespondent::Cid(id("C001060")), year: 2025,
        reporting_utc_offset_seconds: 0, family: FilingQuarterFamily::GasForm2, vintage: FilingVintage::OriginallyFiled,
        coordinate, basis: energy_basis() };
    let q1 = rig.slot(&filings[1], "fuel", &anchor, seconds);
    let q2 = rig.slot(&filings[2], "fuel", &anchor, seconds);
    let q3 = rig.slot(&filings[3], "fuel", &anchor, seconds);
    let quarters = [
        FilingQuarterRequest { contract: contract.clone(), quarter: 1, inputs: FilingQuarterInputs::Direct(q1.clone()) },
        FilingQuarterRequest { contract: contract.clone(), quarter: 2, inputs: FilingQuarterInputs::YtdDifference { current: q2.clone(), previous: q1 } },
        FilingQuarterRequest { contract: contract.clone(), quarter: 3, inputs: FilingQuarterInputs::YtdDifference { current: q3, previous: q2 } },
        FilingQuarterRequest { contract, quarter: 4, inputs: FilingQuarterInputs::Direct(rig.slot(&filings[0], "q4", &anchor, seconds)) },
    ];
    let snapshot = CrossScheduleSnapshot { id: id("synthetic-fuel-owner-declaration"), mapping_source: sha(MAPPING), tolerance_source: sha(TOLERANCE), admission,
        decision: rig.scope.clone(), cut, policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)), reporting_utc_offset_seconds: 0,
        energy_basis: energy_basis(), cases: vec![CrossScheduleCase {
            key: FuelCaseKey { cid: id("C001060"), year: 2025, system: id("main") },
            system: FuelSystemScope::Xbrl { system_axis: qname("SystemAxis"), system_member: FilingDimensionValue::Explicit(qname("Main")), station_axis: qname("StationAxis") },
            family: FilingQuarterFamily::GasForm2, vintage: FilingVintage::OriginallyFiled,
            annual_filing_id: id("synthetic-fuel-4"), annual_source: sha(filings[0].xml.as_bytes()),
            station_fuel: Some(StationFuelInputs { page520_fuel: annual.clone(), stations: ["north", "south", "subtotal"].into_iter().map(|name| StationFuelRow {
                id: id(name), role: if name == "subtotal" { StationRowRole::DeclaredSubtotal(FuelCitation { source: sha(MAPPING), locator: "synthetic printed Page 508 Total caption".into() }) } else { StationRowRole::Fuel },
                source: rig.slot(&filings[0], name, &anchor, seconds),
            }).collect() }),
            annual_quarters: vec![AnnualQuarterLine { id: id("fuel"), line: Page520Line::Fuel, annual, quarters }],
            peak_day: Some(PeakDayInputs { page520_deliveries_including_fuel: rig.slot(&filings[0], "deliveries", &anchor, seconds),
                page518_reported_peak_day: rig.slot(&filings[0], "peak", &anchor, seconds) }),
        }] };
    let evidence: Vec<_> = material.iter().flat_map(|input| [&input.source, &input.proof]).collect();
    let input = CrossScheduleInput::from_captured(snapshot, Label::public(), &mapping, &tolerance).unwrap().with_evidence(&evidence).unwrap();
    rig.time(seconds + 10);
    (rig, input, anchor)
}
fn case(view: &ResolvedCrossSchedule) -> &CrossScheduleCaseView { view.view.cases.values().next().unwrap() }

type Args = BTreeMap<String, JsonValue>;
fn configure(rig: &mut Rig, input: &CrossScheduleInput) {
    let config = FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone() },
    )])).unwrap().with_cross_schedule_inputs(vec![input.clone()]).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}
fn args(anchor: &str) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("cross_schedule_fuel")), ("company_id".into(), JsonValue::string("C001060")),
    ("year".into(), JsonValue::unsigned(2025)), ("as_of".into(), JsonValue::string(anchor)),
    ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
fn call(rig: &mut Rig, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: key.map(str::to_owned) })
}
fn ok(reply: &ServiceReply) { assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none()); }
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["cases", "filing_inputs", "facts", "calculation_digest", "declaration_digest", "outcome_json"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden source disclosed {key}");
    }
}
fn array(value: &JsonValue) -> &[JsonValue] { let JsonValue::Array(values) = value else { panic!("array required"); }; values }
fn key(family: &str, subject: &str) -> String { format!("fpline1:{}:{family}:C001060:{subject}:FY2025:g0", world()) }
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
fn permit_body(rig: &mut Rig, input: &CrossScheduleInput, body: &Args) {
    let digest = hash(&json::encode(&JsonValue::Object(body.clone())).unwrap());
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); configure(rig, input);
}
fn packet_args(screen: &str) -> Args { BTreeMap::from([
    ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string("C001060")),
    ("screen_ref".into(), JsonValue::string(screen)),
]) }
fn packet_body(screen: &ServiceReply, key: &str) -> Args {
    let data = screen.envelope.data();
    let mut body = BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
        ("status".into(), JsonValue::string("screen-only-internal-draft")),
        ("anchor".into(), data["cut_anchor_id"].clone()), ("cut_anchor_digest".into(), data["cut_anchor_digest"].clone()),
        ("cell_fil_seq".into(), data["cell_fil_seq"].clone()), ("company_id".into(), data["company_id"].clone()),
        ("report_year".into(), data["report_year"].clone()), ("prepared_by".into(), JsonValue::string("reader")),
        ("summary_note".into(), JsonValue::string("Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.")),
        ("fact_count".into(), JsonValue::unsigned(array(&data["filing_inputs"]).len() as u64)),
        ("facts".into(), data["filing_inputs"].clone()), ("fact_scope".into(), JsonValue::string("declared_cross_schedule_systems")),
        ("source_evidence_schema".into(), JsonValue::string("fpline.cross-schedule-fuel-source/1")),
        ("recipe".into(), JsonValue::string("cross_schedule_fuel")),
        ("screen_ref".into(), data["screen_id"].clone()), ("screen_cell_scr_seq".into(), data["cell_scr_seq"].clone()),
        ("screen_cas_blake3".into(), data["screen_cas_blake3"].clone()),
        ("write_key_digest".into(), JsonValue::string(scoped_key_digest(key).to_hex())),
    ]);
    for name in ["state", "cases", "comparison_counts", "declaration_digest", "calculation_digest"] { body.insert(name.into(), data[name].clone()); }
    body
}

#[test]
fn captured_sources_drive_station_ytd_quarter_and_peak_arithmetic_after_reopen() {
    let (rig, input, anchor) = setup(false, None);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let station = case(&result).station_fuel.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(station.raw_station_sum, Some(Rational::from_integer(600)));
    assert_eq!(station.raw_relative_delta, Some(Rational::from_integer(1)));
    assert_eq!(station.adjusted_station_sum, Some(Rational::from_integer(300)));
    assert_eq!(station.class, FuelScreenClass::ExplainedSubtotal);
    assert_eq!(station.excluded_subtotal, Some(id("subtotal")));
    let quarters = case(&result).annual_quarters[&id("fuel")].as_ref().unwrap();
    assert_eq!(quarters.quarter_sum, Some(Rational::from_integer(300)));
    assert_eq!(quarters.delta, Some(Rational::ZERO));
    assert_eq!(quarters.class, FuelScreenClass::Consistent);
    assert_eq!(quarters.quarters[&2].as_ref().unwrap().construction(), FilingQuarterConstruction::CompatibleYtdDifference);
    assert_eq!(quarters.quarters[&3].as_ref().unwrap().value(), Rational::from_integer(100));
    let peak = case(&result).peak_day.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(peak.average_daily_deliveries, Some(Rational::from_integer(100)));
    assert_eq!(peak.class, FuelScreenClass::IssuerDiscrepancy);
    assert_eq!(peak.capacity, CapacityInference::UnsupportedReportedNumbersOnly);
    assert_eq!(case(&result).cer_comparison, CerComparison::NoMatchedSeries);
    assert_eq!(result.sources.len(), 10);
    assert!(result.evidence_refs.contains(&input.mapping_capture().committed));
    assert!(result.evidence_refs.contains(&input.tolerance_capture().committed));
    assert!(result.sources.values().all(|source| source.fact.id().as_str().starts_with("ff_")
        && source.committed.context == ContextId::CellFil));
    let reopened = rig.reopen();
    assert_eq!(visible(reopened.compute(&input, &anchor).unwrap()).view, result.view);
}

#[test]
fn annual_minus_q3_remains_construction_identity_despite_exact_arithmetic() {
    let (rig, mut input, anchor) = setup(false, None);
    let original = input.fingerprint().unwrap();
    let line = &mut input.snapshot.cases[0].annual_quarters[0];
    let FilingQuarterInputs::YtdDifference { current, .. } = &line.quarters[2].inputs else { panic!("Q3 YTD") };
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd { annual: line.annual.clone(), through_q3: current.clone() };
    assert_ne!(input.fingerprint().unwrap(), original);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let quarters = case(&result).annual_quarters[&id("fuel")].as_ref().unwrap();
    assert_eq!(quarters.quarter_sum, Some(Rational::from_integer(300)));
    assert_eq!(quarters.class, FuelScreenClass::Unsupported(FuelUnsupported::ConstructionIdentity));
}

#[test]
fn absent_station_and_reported_nil_remain_missing_instead_of_becoming_zero() {
    let (rig, input, anchor) = setup(true, Some("north"));
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let station = case(&result).station_fuel.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(station.class, FuelScreenClass::MissingInputs);
    assert_eq!(station.class.refusal_code(), Some(270));
    assert_eq!(station.raw_station_sum, None);
    assert!(station.stations.iter().any(|row| row.id == id("north") && row.observation == FuelObservation::Absent));
    assert!(matches!(station.page520_fuel, FuelObservation::Nil(_)));
    let quarters = case(&result).annual_quarters[&id("fuel")].as_ref().unwrap();
    assert_eq!(quarters.class, FuelScreenClass::MissingInputs);
    assert_eq!(result.sources.len(), 9);
}

#[test]
fn an_existing_but_originally_unavailable_cell_is_not_relabelled_as_absent() {
    let (rig, input, anchor) = setup_with_unavailable(false, None, Some("north"));
    assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound));
}

#[test]
fn declaration_identity_binds_semantics_and_normalizes_source_row_order() {
    let (rig, input, anchor) = setup(false, None);
    let original = input.fingerprint().unwrap();
    let mut reordered = input.clone();
    reordered.snapshot.cases[0].station_fuel.as_mut().unwrap().stations.reverse();
    reordered.snapshot.cases[0].annual_quarters[0].quarters.reverse();
    assert_eq!(reordered.fingerprint().unwrap(), original);
    assert_eq!(visible(rig.compute(&reordered, &anchor).unwrap()).view, visible(rig.compute(&input, &anchor).unwrap()).view);
    let StationRowRole::DeclaredSubtotal(citation) = &mut reordered.snapshot.cases[0].station_fuel.as_mut().unwrap().stations[0].role else { panic!("subtotal") };
    citation.locator.push_str(" changed interpretation");
    assert_ne!(reordered.fingerprint().unwrap(), original);
    let actual = visible(rig.compute(&input, &anchor).unwrap());
    reordered.snapshot.cases[0].station_fuel.as_mut().unwrap().page520_fuel.selected = actual.view.snapshot.cases[0].station_fuel.as_ref().unwrap().page520_fuel.selected.clone();
    assert!(reordered.fingerprint().is_err(), "owners cannot install copied selections");
}

#[test]
fn current_source_revocation_precedes_malformed_selector_diagnostics() {
    let (mut rig, mut input, anchor) = setup(false, None);
    let source = Digest::from_bytes(*sha(TOLERANCE).as_bytes());
    rig.fixture.current_rights.retain(|grant| grant.source.source != source);
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    input.snapshot.cases[0].station_fuel.as_mut().unwrap().stations[0].source.binding.expected_fact = Some(FilingFactId::parse(&format!("ff_{}", hash(b"wrong fact identity"))).unwrap());
    assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound));
    assert!(matches!(rig.reopen().compute(&input, &anchor).unwrap(), Projected::NotFound));
}

#[test]
fn declared_rights_cannot_invent_a_retained_explanation_source() {
    let (mut rig, mut input, anchor) = setup(false, None);
    let imaginary = sha(b"this alleged cause document was never captured");
    let mut grant = rig.fixture.current_rights[0].clone();
    grant.id = id("synthetic-uncaptured-citation-grant"); grant.source.source = Digest::from_bytes(*imaginary.as_bytes());
    let usage = rig.fixture.usage.sources[&rig.fixture.sources[0].rights()].clone();
    rig.fixture.usage.sources.insert(grant.source, usage);
    input.snapshot.admission.restrictions.rights = input.snapshot.admission.restrictions.rights.join(&RightsManifest::new([grant.source]).unwrap()).unwrap();
    rig.fixture.current_rights.push(grant); rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let StationRowRole::DeclaredSubtotal(citation) = &mut input.snapshot.cases[0].station_fuel.as_mut().unwrap().stations[2].role else { panic!("subtotal") };
    citation.source = imaginary;
    assert!(matches!(rig.compute(&input, &anchor), Err(FuelInputError::Screen(CrossScheduleError::SourceMismatch))));
}

#[test]
fn rpc_accepts_source_selectors_and_preserves_unsupported_physical_and_cer_states() {
    let (mut rig, input, anchor) = setup(false, None); configure(&mut rig, &input);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let mut request = args(&anchor); request.insert("recipe".into(), JsonValue::string("cross-schedule-fuel"));
    let result = call(&mut rig, "ratebase.screen", request, None); ok(&result);
    let data = result.envelope.data();
    assert_eq!(data["recipe"], JsonValue::string("cross_schedule_fuel"));
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.cross-schedule-fuel-source/1"));
    assert_eq!(data["mapping_authority"], JsonValue::string("owner-declared"));
    assert_eq!(data["independent_roster"], JsonValue::string("not-evaluated"));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    assert_eq!(array(&data["filing_inputs"]).len(), 10);
    let case = &array(&data["cases"])[0];
    assert_eq!(case.get("cer_comparison").unwrap().get("state"), Some(&JsonValue::string("unsupported")));
    assert_eq!(case.get("station_fuel").unwrap().get("raw_station_sum_dth_exact"), Some(&JsonValue::string("600/1")));
    for name in ["page520_fuel", "station_values", "source_rights", "tolerance_dth"] {
        let mut request = args(&anchor); request.insert(name.into(), JsonValue::unsigned(1));
        refused(&call(&mut rig, "ratebase.screen", request, None), 201);
    }
    let mut request = args(&anchor); request.remove("vintage");
    refused(&call(&mut rig, "ratebase.screen", request, None), 221);
    for purpose in ["meter-bias", "lauf-behavior", "physical-capacity"] {
        let mut request = args(&anchor); request.insert("purpose".into(), JsonValue::string(purpose));
        refused(&call(&mut rig, "ratebase.screen", request, None), 104);
    }
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn retained_screen_and_packet_need_whole_body_rights_and_original_declaration_after_restart() {
    let (mut rig, input, anchor) = setup(false, None); configure(&mut rig, &input);
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
    let screen_key = key("rsc", "cross_schedule_fuel");
    let before = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    hidden(&call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)));
    assert_eq!(rig.node.ledger().all_heads(), before); assert_eq!(rig.node.cas().published_roots(), &roots);
    let expected_screen = screen_body(&computed, &screen_key); permit_body(&mut rig, &input, &expected_screen);
    let registered = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let screen_root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(screen_root).unwrap().1).unwrap(), JsonValue::Object(expected_screen));
    let after_screen = rig.node.ledger().all_heads();
    let replayed = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&replayed);
    assert_eq!(replayed.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().all_heads(), after_screen);

    let packet_key = key("pkt", &screen_id); let request = packet_args(&screen_id);
    let roots = rig.node.cas().published_roots().clone();
    hidden(&call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)));
    assert_eq!(rig.node.ledger().all_heads(), after_screen); assert_eq!(rig.node.cas().published_roots(), &roots);
    let expected_packet = packet_body(&registered, &packet_key); permit_body(&mut rig, &input, &expected_packet);
    let packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&packet);
    assert_eq!(packet.envelope.data()["fact_count"], JsonValue::unsigned(10));
    let packet_id = packet.envelope.data()["packet_id"].as_str().unwrap().to_owned();
    let packet_root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(packet_root).unwrap().1).unwrap(), JsonValue::Object(expected_packet));

    let mut rig = rig.reopen();
    hidden(&call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)));
    configure(&mut rig, &input);
    let replayed = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&replayed);
    assert_eq!(replayed.envelope.data()["screen_id"], JsonValue::string(&screen_id));
    ok(&call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)));
    ok(&call(&mut rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&packet_id))]), None));

    let mut changed = input.clone();
    let StationRowRole::DeclaredSubtotal(citation) = &mut changed.snapshot.cases[0].station_fuel.as_mut().unwrap().stations[2].role else { panic!("subtotal") };
    citation.locator.push_str(" replacement interpretation"); configure(&mut rig, &changed);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let updated_live = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&updated_live);
    assert_ne!(updated_live.envelope.data()["declaration_digest"], computed.envelope.data()["declaration_digest"]);
    // Already committed screens and packets retain their original canonical
    // declaration in CELL-SCR so authorized replay remains deterministic even
    // after the live configured declaration changes.
    let replayed_screen = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&replayed_screen);
    assert_eq!(replayed_screen.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replayed_screen.envelope.data()["screen_id"], JsonValue::string(&screen_id));
    let replayed_packet = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)); ok(&replayed_packet);
    assert_eq!(replayed_packet.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replayed_packet.envelope.data()["cas_blake3"], JsonValue::string(packet_root.to_hex()));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);

    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(TOLERANCE).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); configure(&mut rig, &input);
    hidden(&call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)));
    hidden(&call(&mut rig, "packet.prepare", request, Some(&packet_key)));
    hidden(&call(&mut rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&packet_id))]), None));
}
