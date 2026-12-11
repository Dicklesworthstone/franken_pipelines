//! Synthetic Form 6 owner handoffs over the real capture, batch and COS paths.
//! These fixture bytes and policy grants do not qualify an official row oracle.
#![allow(dead_code)]

#[path = "../filing_batch_common/mod.rs"]
mod base;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}},
};

use fpline_claim::*;
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_cos::{Page700Binding, Page700Line, Page700Rules, Page700RulesSpec, annual_period};
use fpline_filing::{
    admission::{AdmittedExtraction, FilingAdmissionContext, admit_xbrl_observation},
    extract::{CellStatus, ExtractionRequest, extract_xbrl},
    mapping::ConceptMap,
};
use fpline_harvest::{
    AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec, SourceOperation,
    response::ReceivedResponse,
};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock,
    cos_compute::Page700InputSet,
    filing_access::{FilingReadConfig, FilingReader},
    filing_store::{FilingAvailabilityEvidence, FilingBatchCommit, RetainedFilingSource, XbrlBatchWrite},
    harvest_store::{CapturedBytes, GovernedCaptureStore, PrepareOutcome},
};
use fpline_time::{
    AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use fpline_units::RuntimeId;
use fpline_xbrl::taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256,
};

pub use base::{at, digest, id, registry, sha, world};

const ENTRY: &str = "https://example.invalid/page700.xsd";
const NAMESPACE: &str = "urn:synthetic:page700";
pub const CELLS: [(Page700Line, &str, &str, &str); 7] = [
    (Page700Line::OperatingExpense, "OperatingExpense", "10", "1000"),
    (Page700Line::Depreciation, "Depreciation", "20", "2000"),
    (Page700Line::AfudcDepreciation, "AfudcDepreciation", "3", "300"),
    (Page700Line::DeferredEarningsAmortisation, "DeferredEarningsAmortisation", "-2", "-200"),
    (Page700Line::Return, "Return", "30", "3000"),
    (Page700Line::IncomeTax, "IncomeTax", "4", "400"),
    (Page700Line::FiledTotal, "FiledTotal", "66", "6600"),
];

fn source(missing_return: bool) -> String {
    let mut xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="{NAMESPACE}" xmlns:iso="http://www.xbrl.org/2003/iso4217">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>
"#);
    for (line, concept, token, _) in CELLS {
        if missing_return && line == Page700Line::Return { continue; }
        xml.push_str(&format!(
            "<t:{concept} contextRef=\"c\" unitRef=\"usd\" decimals=\"INF\">{token}</t:{concept}>\n",
        ));
    }
    xml.push_str("</xbrli:xbrl>");
    xml
}

fn request() -> ExtractionRequest {
    let mut request = base::request();
    request.form = FilingForm::Form6;
    request
}

fn with_parser<T>(run: impl FnOnce(&TaxonomySet<'_>, &ConceptMap) -> T) -> T {
    let mut schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NAMESPACE}">"#);
    for (_, concept, _, _) in CELLS {
        schema.push_str(&format!(r#"<xs:element name="{concept}" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#));
    }
    schema.push_str("</xs:schema>");
    let resources = [PinnedResource {
        uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()),
    }];
    let mut package = PinnedTaxonomyPackage {
        package_id: "synthetic-page700", version: "1", entrypoint: ENTRY,
        resources: &resources, package_sha256: [0; 32],
    };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let mut mapping = format!(r#"schema_version = 1
id = "synthetic-page700-map"
package_id = "synthetic-page700"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
    for (line, concept, _, _) in CELLS {
        let printed_line = line.printed_line();
        mapping.push_str(&format!(r#"
[[concepts]]
id = "{concept}"
form = "6"
page = "700"
line = "{printed_line}"
column = "current"
period = "current"
required = true
collected = true
concept = "{{{NAMESPACE}}}{concept}"
declared_type = "{{http://www.xbrl.org/2003/instance}}monetaryItemType"
transform = "decimal"
unit = {{ measures = ["{{http://www.xbrl.org/2003/iso4217}}USD"], output = "USD", currency = "USD" }}
dimensions = []
authority = "synthetic:reviewed-page700-map"
"#));
    }
    let mapping = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
    run(&taxonomy, &mapping)
}

fn handoff(bytes: &[u8], restrictions: SourceRestrictions) -> (FilingAdmissionContext, LegalFact) {
    let raw = sha(bytes);
    let filing_id = id("synthetic-page700-filing");
    let act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("C001060"), role: id("synthetic-filer"), world: world(), at: at(-20),
        receipt: digest("synthetic Page 700 issuer act"), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(at(-20))).unwrap();
    let legal = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(id("C001060")),
        instrument: LegalInstrument {
            identity: filing_id.clone(), version: id("v1"), locator: "synthetic Page 700 source".into(),
        },
        act, payload: LegalPayload::clause("synthetic Form 6 filing act".into(), raw).unwrap(),
        time: LegalTime::new(
            SupportedTime::at(at(-20)), annual_period(2025, 0).unwrap(),
            AvailabilityTime::at(at(-15)), evidence(-10, 0),
        ),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([raw]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(raw), restrictions)]),
        confidentiality: Label::public(), rights: RightsManifest::default(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    (FilingAdmissionContext {
        world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(-15)), confidentiality: Label::public(),
        rights: RightsManifest::default(), existence: Existence::ContentOnly,
    }, legal)
}

fn scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: digest("synthetic Page 700 original-decider policy"),
    }
}
pub fn visible<T: std::fmt::Debug>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, other => panic!("visible synthetic owner result required: {other:?}") }
}
fn evidence(seconds: i64, bound: u64) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(bound)).unwrap()
}
#[derive(Clone)]
struct Clock { seconds: Arc<AtomicI64>, bound: Arc<AtomicU64> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        Ok(evidence(self.seconds.load(Ordering::SeqCst), self.bound.load(Ordering::SeqCst)))
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(
        ProcessRole::Harvester, path, world(), [93; 32], None, Box::new(clock.clone()),
    ).unwrap()
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead,
    ]), CallerSurface::Service, "fplined", 501)
}

fn capture(store: &mut GovernedCaptureStore<'_>, fixture: &base::Fixture, bytes: &[u8]) -> CapturedBytes {
    let req = fixture.request();
    let mut usage = fixture.usage.clone();
    usage.sources.retain(|source, _| req.manifest().sources().contains(source));
    let context = ViewContext { usage: &usage, ..fixture.context() };
    let plan = base::source_common::visible(HarvestPlan::prepare(HarvestPlanSpec {
        dataset: id("page700-fixture"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10),
        coordinate: "2026-11-30".into(), generation: 1, client: "fpline-source".into(),
        governor_config: base::config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
        requests: vec![req.clone()],
    }, &fixture.catalog, &fixture.policy(), &context));
    let request = visible(store.prepare(
        &plan, &req, 0, 0, None, &fixture.catalog, &fixture.policy(),
        &context, evidence(0, 0),
    ).unwrap());
    let PrepareOutcome::Dispatch(request) = request else { panic!("fresh durable capture required"); };
    let length = bytes.len().to_string();
    let receipt = visible(store.finish_response(&request, ReceivedResponse {
        endpoint: &fixture.endpoint(), status: 200,
        headers: &[("Content-Type", "application/xbrl+xml"), ("Content-Length", &length)],
        body: bytes, transfer_complete: true, retrieved_at: at(0),
    }, &fixture.catalog, &fixture.policy(), &context, evidence(0, 0)).unwrap());
    let mut reader = fixture.clone();
    reader.set_operation(SourceOperation::ReplayOpen);
    let reader_req = reader.request();
    let mut reader_usage = reader.usage.clone();
    reader_usage.sources.retain(|source, _| reader_req.manifest().sources().contains(source));
    let reader_context = ViewContext { usage: &reader_usage, ..reader.context() };
    visible(store.read_raw(
        receipt.raw.as_ref().unwrap(), &reader_req, &reader.catalog, &reader.policy(), &reader_context,
    ).unwrap())
}

pub struct Rig {
    pub dir: PathBuf,
    pub node: ServiceNode,
    pub credential: SessionCredential,
    pub fixture: base::Fixture,
    pub xml: String,
    pub raw: CapturedBytes,
    pub commit: FilingBatchCommit,
    pub rules: Page700Rules,
    pub views: BTreeMap<Page700Line, FilingFactView>,
    pub raw_source: Digest,
    pub mapping_source: Digest,
    clock: Clock,
}
impl Rig {
    pub fn new(missing_return: bool) -> Self { Self::with_record_bound(missing_return, 0) }

    pub fn with_record_bound(missing_return: bool, record_bound: u64) -> Self {
        Self::with_forecast_setup(missing_return, record_bound, 0, None, |_, _, _, _, _, _| {})
    }

    /// Register against an earlier empty information cut, then publish and admit
    /// the real synthetic XBRL through the unchanged governed capture path.
    pub fn with_forecast_setup(
        missing_return: bool, record_bound: u64, initial_seconds: i64,
        public_at: Option<SupportedTime>,
        setup: impl FnOnce(&mut ServiceNode, &SessionCredential, &base::Fixture,
            &FilingDecisionScope, &FilingFactView, Digest),
    ) -> Self {
        let xml = source(missing_return);
        let mut fixture = base::fixture(xml.as_bytes());
        let raw_rights = fixture.sources[0].rights();
        let restrictions = SourceRestrictions {
            label: Label::public(), rights: fixture.request_spec.material_rights.clone(),
        };
        let (admission, act) = handoff(xml.as_bytes(), restrictions.clone());
        let (rows, mapping_source): (Vec<(Page700Line, AdmittedExtraction)>, Digest) = with_parser(|taxonomy, mapping| {
            let extracted = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, mapping, &request()).unwrap();
            let mut rows = Vec::new();
            for (line, concept, _, _) in CELLS {
                let cell = extracted.cell(concept).unwrap();
                if cell.status() == CellStatus::Absent {
                    assert!(missing_return && line == Page700Line::Return);
                    continue;
                }
                assert_eq!(cell.facts().len(), 1);
                rows.push((line, admit_xbrl_observation(
                    &extracted, concept, 0, &base::respondent(), &admission,
                    base::convention(), &registry(), &act, &restrictions, &Label::public(),
                ).unwrap()));
            }
            (rows, Digest::from_bytes(mapping.sha256()))
        });
        let mut objects: BTreeSet<_> = rows.iter().map(|(_, row)| row.fact().digest()).collect();
        objects.insert(act.id().digest());
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }

        // A separately revocable synthetic owner grant covers the pinned map.
        // Installing a Page700InputSet itself grants no disclosure permission.
        let mut mapping_rights = raw_rights.clone();
        mapping_rights.source = mapping_source;
        let mut mapping_use = fixture.usage.sources[&raw_rights].clone();
        mapping_use.byte_objects = BTreeSet::from([mapping_source]);
        mapping_use.reconstruction_inputs.clear();
        mapping_use.conditions.clear();
        fixture.usage.sources.insert(mapping_rights.clone(), mapping_use);
        let mut mapping_grant = fixture.current_rights[0].clone();
        mapping_grant.id = id("synthetic.page700.mapping.right");
        mapping_grant.source = mapping_rights.clone();
        mapping_grant.byte_objects = BTreeSet::from([mapping_source]);
        mapping_grant.reconstruction_inputs.clear();
        mapping_grant.required_conditions.clear();
        fixture.current_rights.push(mapping_grant);
        fixture.entitlements.push(EntitlementGrant {
            id: id("synthetic-page700-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
            validity: base::source_common::validity(),
        });
        fixture.refresh_disclosure(1);
        fixture.usage.form = DisclosureForm::TypedValue;
        let views: BTreeMap<_, _> = rows.iter().map(|(line, row)| {
            (*line, visible(row.fact().project(&fixture.context()).unwrap()).unwrap())
        }).collect();

        let clock = Clock { seconds: Arc::new(AtomicI64::new(initial_seconds)), bound: Arc::new(AtomicU64::new(0)) };
        let dir = base::scratch("page700-rpc");
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        setup(&mut node, &credential, &fixture, &scope(), &views[&Page700Line::FiledTotal], mapping_source);
        clock.seconds.store(0, Ordering::SeqCst);
        fixture.usage.form = DisclosureForm::Artifact;
        let raw = node.with_governed_capture(id("reader"), base::config(), at(0),
            |store| Ok(capture(store, &fixture, xml.as_bytes()))).unwrap();
        fixture.usage.form = DisclosureForm::TypedValue;
        fixture.set_time(10);
        clock.seconds.store(10, Ordering::SeqCst);
        clock.bound.store(record_bound, Ordering::SeqCst);
        // The synthetic owner explicitly interprets this retained source as its
        // delivery witness; no acquisition timestamp invents availability.
        let availability = FilingAvailabilityEvidence {
            witness: RetainedFilingSource {
                raw: raw.receipt().raw.clone().unwrap(), committed: raw.receipt().committed,
            },
            available_to_decider: AvailabilityTime::at(at(5)), public_at,
        };
        let commit = visible(with_parser(|taxonomy, mapping| node.admit_captured_xbrl(
            &credential, 501, &scope(), &XbrlBatchWrite {
                key: "page700-observations", capture: &raw, taxonomy, mapping, request: &request(),
                respondent: &base::respondent(), admission: &admission, convention: base::convention(),
                filing_act: &act, sender_taint: &Label::public(), evidence: availability,
            }, &registry(), &fixture.context(),
        )).unwrap());
        assert_eq!(commit.receipts.len(), if missing_return { 6 } else { 7 });
        assert!(commit.receipts.iter().all(|row| row.committed == commit.receipts[0].committed));
        assert_eq!(
            commit.receipts.iter().map(|row| row.fact.clone()).collect::<BTreeSet<_>>(),
            views.values().map(|view| view.id().clone()).collect::<BTreeSet<_>>(),
        );
        assert_eq!(commit.cells.iter().find(|cell| cell.rule_id == "Return").unwrap().status,
            if missing_return { CellStatus::Absent } else { CellStatus::Present });

        let extraction = views[&Page700Line::OperatingExpense].extraction().clone();
        let bindings = CELLS.iter().map(|(line, concept, _, _)| {
            let cell = FilingCell {
                respondent: FilingRespondent::Cid(id("C001060")), form: FilingForm::Form6,
                period: FilingPeriod::Duration(annual_period(2025, 0).unwrap()),
                locator: FilingLocator::Xbrl {
                    element: FilingQName { namespace: NAMESPACE.into(), local_name: (*concept).into() },
                    context: "c".into(), dimensions: BTreeMap::new(),
                },
            };
            if let Some(view) = views.get(line) {
                assert_eq!(view.key().cell, cell);
                assert_eq!(view.extraction(), &extraction);
            }
            Page700Binding { line: *line, cell, extraction: extraction.clone() }
        }).collect();
        let cut = QueryCut::new(
            RuntimeId::parse(&commit.anchor).unwrap(), commit.receipts[0].committed.seq, at(10),
        ).unwrap();
        let rules = Page700Rules::from_admitted(Page700RulesSpec {
            rules_version: id("p700-v1"), construction: id("signed-filed-components"),
            mapping_digest: mapping_source, scope: scope(), cut,
            vintage_policy: FilingVintagePolicy::LatestAsKnownAt(at(10)),
            respondent: FilingRespondent::Cid(id("C001060")), calendar_year: 2025,
            reporting_utc_offset_seconds: 0,
            // This explicit synthetic owner handoff pins the real batch's
            // mapping commitment. It is not authentication of an official map.
            admission: FilingAdmission {
                sequence: commit.receipts[0].committed.seq, ordinal: 0,
                available_to_decider: AvailabilityTime::at(at(5)), witness: commit.input_digest,
                restrictions: SourceRestrictions {
                    label: Label::public(), rights: RightsManifest::new([mapping_rights]).unwrap(),
                },
            },
            bindings, blank_zero_rules: vec![],
        }).unwrap();
        Self {
            dir, node, credential, fixture, xml, raw, commit, rules, views,
            raw_source: raw_rights.source, mapping_source, clock,
        }
    }

    pub fn configure(&mut self) {
        let mut usage = self.fixture.usage.clone();
        usage.form = DisclosureForm::TypedValue;
        let config = FilingReadConfig::new(registry(), self.fixture.disclosure.clone(), BTreeMap::from([
            (id("reader"), FilingReader { scope: scope(), purpose: id("analysis"), usage }),
        ])).unwrap().with_page700_inputs(vec![Page700InputSet {
            rules: self.rules.clone(),
            fact_ids: self.views.values().map(|view| view.id().clone()).collect(),
            sender_taint: Label::public(),
        }]).unwrap();
        self.node.configure_filing_reads(config).unwrap();
    }

    pub fn set_time(&mut self, seconds: i64) {
        self.clock.seconds.store(seconds, Ordering::SeqCst);
        self.fixture.set_time(seconds);
    }

    pub fn reopen(self) -> Self {
        let Self { dir, node, fixture, xml, raw, commit, rules, views, raw_source, mapping_source, clock, .. } = self;
        drop(node);
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        Self { dir, node, credential, fixture, xml, raw, commit, rules, views, raw_source, mapping_source, clock }
    }

    pub fn durable_tree(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let relative = path.strip_prefix(root).unwrap().to_owned();
                if path.is_dir() { out.insert(relative, None); visit(root, &path, out); }
                else { out.insert(relative, Some(fs::read(path).unwrap())); }
            }
        }
        let mut files = BTreeMap::new();
        visit(&self.dir, &self.dir, &mut files);
        files
    }
}
