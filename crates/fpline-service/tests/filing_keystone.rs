//! BD-080/092 source integration over real governed captures, DBF/XBRL
//! extraction and retained filing authority. Every byte and admission in this
//! fixture is synthetic regression evidence, never a qualified issuer or KA.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_config_common/mod.rs"] mod owner_config;
#[path = "filing_keystone/filings.rs"] mod filings;
#[path = "filing_keystone/resolve.rs"] mod resolve;
#[path = "filing_keystone/codec.rs"] mod codec;
#[path = "filing_keystone/rpc.rs"] mod rpc;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::filing_quarters::{FilingQuarterBinding, FilingQuarterSource};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::admission::*;
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_harvest::cer::{CerMonthlyDateConvention, CerMonthlySeriesKey, CerOilSchema};
use fpline_ledger::ContextId;
use fpline_regscreen::keystone::{InterstateLine, KeystoneError, Product, HASKETT};
use fpline_service::{CallerSurface, FilingDeploymentConfig,
    ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential, ServiceReply, ServiceRequest,
    clock::RecordClock, filing_store::*, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    keystone_inputs::{KeystoneCapture, KeystoneInput, KeystoneInputError, KeystoneSpec, KeystoneYearSpec,
        ResolvedKeystone, decode_keystone_input, encode_keystone_input}};
use fpline_time::{AvailabilityTime, CivilDate, LegalTime, Month, SupportedTime, TimeEvidence,
    TimeInterval, TimeSource};
use fpline_units::{BasisRow, LiquidVolume, Rational, Registry, RuntimeId};
use source_common::{Fixture, at, id, world};
use filings::{Filing, NS};

const MAPPING: &[u8] = b"Synthetic declared Haskett/Keystone South Export Heavy+Light alias to C001060; 2020 Form6 f6_annual_cost_serv respondent286 row110 current; 2021-2025 Form6 NumberOfBarrelsReceivedAndDeliveredOutInterstate; UTC calendar and explicitly compatible reported barrel basis. No issuer qualification, independent metering or known-answer admission.";
const METADATA: &[u8] = b"Synthetic captured oil monthly header and MonthStart convention; revision1 published at second1; revision2 publication is second2 for ordinary replay or second2000 for the explicitly delayed-release fixture. The stale-source variant dates revision1 at second -90001 and its unchanged revision2 at second2. These are declared regression variants, not an official CER dictionary or independent source qualification.";
const COMPANY: &str = "South Bow GP (Canada) Ltd.";
const HEADER: &str = "Date,Company,Pipeline,Key Point,Direction Of Flow,Trade Type,Product,Throughput (1000 m3/d)\n";
const BASES: &str = r#"# Synthetic owner basis, not official measurement assurance.
registry = "bases"
schema_version = 1
epoch = 1
[[bases]]
id = "BASE-KEYSTONE-BBL-GSV60"
kind = "liquid"
liquid_basis = "gsv_60f"
source = { reference = "SYNTHETIC-KEYSTONE-BBL", locator = "fixture:declared-liquid-basis", digest = { algorithm = "sha256", hex = "691b185de65aa938171f1689a4ae223132a554c7dc79390c54dc756073f12323" }, origin = "synthetic" }
"#;

fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
fn visible<T>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic Keystone evidence") }
}
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn unit_registry() -> JsonValue { owner_config::object([
    ("bases_toml", JsonValue::string(BASES)),
    ("bindings", JsonValue::Array(vec![owner_config::object([
        ("basis", JsonValue::string("BASE-KEYSTONE-BBL-GSV60")), ("unit", JsonValue::string("bbl")),
    ])])),
]) }
fn basis() -> BasisRow {
    // Preserve the complete canonical citation, not only the basis id. The
    // same row must reconstruct facts after standalone owner-config startup.
    let mut owner = json::parse(include_bytes!("fixtures/filing-deployment-deny-all.json")).unwrap();
    owner_config::map(&mut owner).insert("registry".into(), unit_registry());
    FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap()
        .quantity_registry().basis::<LiquidVolume>(
            &fpline_core::BasisId::parse("BASE-KEYSTONE-BBL-GSV60").unwrap()).unwrap().clone()
}
fn registry() -> Registry { Registry::new([basis()], []).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig {
    host: "example.invalid".into(), class: HostClass::FederalBulk,
    initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
}], hash(b"synthetic Keystone capture host budget")).unwrap() }
fn key_for(product: &str) -> CerMonthlySeriesKey { CerMonthlySeriesKey {
    company: COMPANY.into(), pipeline: "Keystone".into(), point: HASKETT.into(),
    direction: Some("South".into()), trade_type: Some("Export".into()), commodity: None,
    product: Some(product.into()), service: None,
} }
fn csv(missing: Option<(i32, u8, Product)>, duplicate: Option<(i32, u8, Product)>, excess: bool) -> Vec<u8> {
    let mut bytes = String::from(HEADER);
    for year in 2020..=2025 {
        for month in 1..=12 {
            for product in [Product::Heavy, Product::Light] {
                if missing == Some((year, month, product)) { continue; }
                let name = if product == Product::Heavy { "Heavy" } else { "Light" };
                // Independent source fixture: two half-barrel daily rates,
                // expressed in the CSV's declared thousand-cubic-metre unit.
                let amount = if excess && year == 2025 { "0.000158987294928" } else { "0.000079493647464" };
                let row = format!("{year}-{month:02}-01,{COMPANY},Keystone,\"{HASKETT}\",South,Export,{name},{amount}\n");
                bytes.push_str(&row);
                if duplicate == Some((year, month, product)) { bytes.push_str(&row); }
            }
        }
    }
    bytes.into_bytes()
}

#[derive(Clone)]
struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> { Ok(evidence(self.0.load(Ordering::SeqCst))) }
}
struct Rig {
    dir: PathBuf, node: ServiceNode, credential: SessionCredential, fixture: Fixture,
    plan: HarvestPlanSpec, scope: FilingDecisionScope, clock: Clock,
}
fn oil_catalog() -> String {
    source_common::registry(&["cer.throughput.synthetic-keystone"], source_common::ROBOTS)
        .replace("format = \"csv\"", "format = \"txt\"")
}

impl Rig {
    fn new(filings: &[Filing], csvs: &[Vec<u8>], supporting: &[Vec<u8>]) -> Self {
        let mut fixture = Fixture::from_text(oil_catalog(), source_common::ROBOTS);
        let objects: Vec<_> = [hash(MAPPING), hash(METADATA)].into_iter()
            .chain(csvs.iter().chain(supporting).map(|bytes| hash(bytes)))
            .chain(filings.iter().flat_map(|filing| [hash(&filing.raw), hash(filing.witness.as_bytes()),
                filing.act.id().digest(), filing.extraction.fact().digest()])).collect();
        for grant in &mut fixture.current_rights {
            grant.byte_objects.extend(objects.iter().copied()); grant.fields.insert(id("cer.oil.series"));
        }
        for permission in &mut fixture.spec.permissions {
            permission.rights.byte_objects.extend(objects.iter().copied()); permission.rights.fields.insert(id("cer.oil.series"));
        }
        for usage in fixture.usage.sources.values_mut() { usage.fields.insert(id("cer.oil.series")); }
        fixture.entitlements.push(EntitlementGrant {
            id: id("keystone-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: BTreeSet::from([id("analysis")]),
            access: EntitlementAccess::Content, validity: source_common::validity(),
        });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec {
            dataset: id("synthetic-keystone-panel"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10),
            coordinate: "2026-11-30".into(), generation: 1, client: "fpline-source".into(),
            governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
            requests: vec![fixture.request()],
        };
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
        let dir = base.join(format!("fpline-keystone-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        }
        let clock = Clock(Arc::new(AtomicI64::new(0)));
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope {
            world: world(), context: id("CELL-FIL"), principal: id("reader"),
            observation_policy: hash(b"synthetic frozen Keystone observation policy"),
        } }
    }
    fn time(&mut self, seconds: i64) {
        self.fixture.set_time(seconds); self.clock.0.store(seconds, Ordering::SeqCst);
    }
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
            let PrepareOutcome::Dispatch(request) = pending else { panic!("fresh synthetic capture") };
            let length = bytes.len().to_string();
            let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse {
                endpoint: &fixture.endpoint(), status: 200, headers: &headers, body: bytes,
                transfer_complete: true, retrieved_at: at(seconds),
            }, &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; captured
    }
    fn material(&mut self, receipts: &[&CaptureReceipt], seconds: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap(); let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let raw = receipt.raw.as_ref().unwrap();
            let source = self.fixture.catalog.bind_source(original.source_key(), original.artifact_scope(),
                Digest::from_bytes(*raw.source_sha256.as_bytes())).unwrap();
            let mut permission = self.fixture.spec.permissions.iter().find(|permission|
                permission.operation == SourceOperation::ReplayOpen && permission.source == original).unwrap().clone();
            permission.source = source.clone(); permission.rights.source = source.rights();
            permission.rights.id = id(&format!("keystone.material.{}", source.rights().source));
            self.fixture.current_rights.push(permission.rights.clone()); self.fixture.spec.permissions.push(permission);
            self.fixture.usage.sources.insert(source.rights(), self.fixture.usage.sources[&original.rights()].clone());
            requests.push(replay.replay_material(source).unwrap());
        }
        self.fixture.spec.epoch += 1; self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
        self.time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(seconds))).unwrap();
        self.time(seconds + 1); let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            receipts.iter().zip(&requests).map(|(receipt, request)| store.read_material(
                receipt.raw.as_ref().unwrap(), &replay, request, &fixture.catalog, &fixture.policy(),
                &fixture.context()).map(visible)).collect()).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue; result
    }
    fn admit(&mut self, filing: &Filing, seconds: i64) -> String {
        let raw = self.capture(&filing.raw, seconds); let witness = self.capture(filing.witness.as_bytes(), seconds + 10);
        let material = self.material(&[&raw, &witness], seconds + 20);
        self.time(seconds + 30);
        let write = FilingWrite {
            key: &format!("keystone-filing-{}", filing.year), extraction: &filing.extraction, filing_act: &filing.act,
            source: RetainedFilingSource { raw: raw.raw.as_ref().unwrap().clone(), committed: raw.committed },
            evidence: FilingAvailabilityEvidence {
                witness: RetainedFilingSource { raw: witness.raw.as_ref().unwrap().clone(), committed: witness.committed },
                available_to_decider: AvailabilityTime::at(at(seconds + 29)),
                public_at: Some(SupportedTime::at(at(filing.published))),
            }, replaces: None,
        };
        visible(self.node.admit_captured_filing(&self.credential, 501, &self.scope, &write,
            FilingMaterial { source: &material[0], witness: &material[1] }, &registry(),
            &self.fixture.context()).unwrap()).anchor
    }
    fn slot(&self, filing: &Filing, anchor: &str, seconds: i64) -> FilingQuarterSource {
        let fact = visible(filing.extraction.fact().project(&self.fixture.context()).unwrap()).unwrap();
        let selected = visible(self.node.read_admitted_filing(&self.credential, 501, &self.scope, &FilingRead {
            anchor: anchor.into(), cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(seconds))), decided_at: at(seconds),
            mode: FilingReadMode::Operational, require_fact: None,
        }, &registry(), &self.fixture.context()).unwrap()).unwrap();
        FilingQuarterSource { binding: FilingQuarterBinding {
            cell: fact.key().cell.clone(), extraction: fact.extraction().clone(),
            source_sha256s: selected.material_source_sha256s().clone(), expected_fact: Some(fact.id().clone()),
        }, selected: None }
    }
    fn compute(&self, input: &KeystoneInput, anchor: &str) -> Result<Projected<ResolvedKeystone>, KeystoneInputError> {
        self.node.resolve_keystone_input(&self.credential, 501, &self.scope, input, anchor,
            &registry(), &self.fixture.context())
    }
    fn reopen(self) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = credential(&mut node);
        Self { dir, node, credential, fixture, plan, scope, clock }
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [72; 32], None, Box::new(clock.clone())).unwrap()
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", [ServiceRoleCap::PublicRead, ServiceRoleCap::FilingWrite,
        ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501)
}

struct Setup { rig: Rig, input: KeystoneInput, anchor: String, csv_roots: Vec<Digest> }
fn setup(csvs: Vec<Vec<u8>>) -> Setup {
    let publications = (0..csvs.len()).map(|index| AvailabilityTime::at(at(index as i64 + 1))).collect();
    setup_with_publications(csvs, publications)
}
fn setup_with_publications(csvs: Vec<Vec<u8>>, publications: Vec<AvailabilityTime>) -> Setup {
    setup_with_filings(csvs, publications, (2020..=2025).map(Filing::new).collect())
}
fn setup_with_filings(csvs: Vec<Vec<u8>>, publications: Vec<AvailabilityTime>, filings: Vec<Filing>) -> Setup {
    setup_with_support(csvs, publications, filings, &[])
}

fn setup_with_support(csvs: Vec<Vec<u8>>, publications: Vec<AvailabilityTime>, filings: Vec<Filing>, supporting: &[Vec<u8>]) -> Setup {
    assert_eq!(csvs.len(), publications.len());
    assert_eq!(filings.iter().map(|filing| filing.year).collect::<Vec<_>>(), vec![2020, 2021, 2022, 2023, 2024, 2025]);
    let mut rig = Rig::new(&filings, &csvs, supporting);
    let mapping = rig.capture(MAPPING, 0); let metadata = rig.capture(METADATA, 10);
    let raws: Vec<_> = csvs.iter().enumerate().map(|(index, bytes)| rig.capture(bytes, 20 + index as i64 * 10)).collect();
    let extras: Vec<_> = supporting.iter().enumerate().map(|(i, bytes)|
        rig.capture(bytes, 20 + (csvs.len() + i) as i64 * 10)).collect();
    let receipts: Vec<_> = [&mapping, &metadata].into_iter().chain(&raws).chain(&extras).collect();
    let material = rig.material(&receipts, 60);
    let mut anchor = String::new();
    for (index, filing) in filings.iter().enumerate() { anchor = rig.admit(filing, 100 + index as i64 * 60); }
    let seconds = rig.clock.0.load(Ordering::SeqCst);
    let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(), rig.node.ledger().head(ContextId::CellFil).seq, at(seconds)).unwrap();
    let admission = FilingAdmission {
        sequence: cut.sequence(), ordinal: 0, available_to_decider: AvailabilityTime::at(at(seconds)),
        witness: hash(MAPPING), restrictions: SourceRestrictions {
            label: Label::public(), rights: RightsManifest::new(rig.fixture.current_rights.iter().map(|grant| grant.source)).unwrap(),
        },
    };
    let spec = KeystoneSpec {
        scope: rig.scope.clone(), cut, policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)), admission,
        mapping_source: sha(MAPPING), schema: CerOilSchema::new(id("synthetic.keystone.monthly"), sha(METADATA),
            HEADER.trim_end().split(',').map(str::to_owned).collect(), CerMonthlyDateConvention::MonthStart).unwrap(),
        reporting_utc_offset_seconds: 0, filed_basis: basis(),
        years: filings.iter().map(|filing| (filing.year, KeystoneYearSpec {
            heavy_key: key_for("Heavy"), light_key: key_for("Light"),
            coordinate: if filing.year == 2020 { InterstateLine::LegacyDbf {
                table: "f6_annual_cost_serv".into(), respondent: 286, row: 110, column: "current".into(),
            } } else { InterstateLine::Xbrl { taxonomy_namespace: NS.into() } },
            filing: Some(rig.slot(filing, &anchor, seconds)),
        })).collect(),
    };
    let captures: Vec<_> = material[2..2 + csvs.len()].iter().enumerate().map(|(index, capture)| KeystoneCapture {
        capture, revision: index as u64 + 1, revision_source: sha(METADATA),
        publication: publications[index], publication_source: sha(METADATA),
    }).collect();
    let supporting: Vec<_> = std::iter::once(&material[1]).chain(&material[2 + csvs.len()..]).collect();
    let input = KeystoneInput::from_captured(spec, Label::public(), &material[0], &captures, &supporting).unwrap();
    let csv_roots = raws.iter().map(|receipt| receipt.raw.as_ref().unwrap().cas_root).collect();
    rig.time(seconds + 10);
    Setup { rig, input, anchor, csv_roots }
}
