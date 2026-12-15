//! Real governed acquisition and deployment, following the existing filing
//! integration harness. No source handle, ledger event or CAS object is mocked.
use super::*;
use std::{path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}},
    time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone)]
struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        Ok(evidence(self.0.load(Ordering::SeqCst)))
    }
}
fn evidence(seconds: i64) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap()
}
fn governor() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig {
        host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
    }], hash(b"synthetic RM26-6 capture host budget")).unwrap()
}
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

fn open(path: &Path, clock: &Clock, role: ProcessRole) -> ServiceNode {
    ServiceNode::open_with_clock(role, path, world(), [68; 32], None, Box::new(clock.clone())).unwrap()
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester,
    ]), CallerSurface::Service, "fplined", 501)
}

pub(super) struct Rig {
    pub dir: PathBuf,
    pub node: ServiceNode,
    pub credential: SessionCredential,
    pub fixture: Fixture,
    pub scope: FilingDecisionScope,
    plan: HarvestPlanSpec,
    clock: Clock,
}

impl Rig {
    fn new(bytes: &[Vec<u8>], source_key: &str) -> Self {
        let catalog = source_common::registry(&[source_key], source_common::ROBOTS)
            .replace("format = \"csv\"", "format = \"txt\"");
        let mut fixture = Fixture::from_text(catalog, source_common::ROBOTS);
        let objects: BTreeSet<_> = bytes.iter().map(|bytes| hash(bytes)).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(&objects); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(&objects); }
        fixture.entitlements.push(EntitlementGrant {
            id: id("workpaper-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
            validity: source_common::validity(),
        });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec {
            dataset: id("synthetic-rm26-panel"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(),
            cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
            generation: 1, client: "fpline-source".into(), governor_config: governor().fingerprint(),
            conditional_get: ConditionalGet::IfAvailable, requests: vec![fixture.request()],
        };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = trusted_temp_dir(&format!("fpline-workpaper-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)));
        let clock = Clock(Arc::new(AtomicI64::new(0)));
        let mut node = open(&dir, &clock, ProcessRole::Harvester);
        let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope {
            world: world(), context: id("CELL-FIL"), principal: id("reader"),
            observation_policy: hash(b"synthetic frozen RM26-6 observation policy"),
        } }
    }

    pub fn time(&mut self, seconds: i64) {
        self.fixture.set_time(seconds);
        self.clock.0.store(seconds, Ordering::SeqCst);
    }

    fn capture(&mut self, bytes: &[u8], seconds: i64) -> CaptureReceipt {
        self.time(seconds);
        self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let request = fixture.request();
        let slot = u64::try_from(seconds).unwrap() / 10;
        let (plan, usage) = filing_capture_plan::for_slot(fixture, &self.plan, &request, slot);
        let context = ViewContext { usage: &usage, ..fixture.context() };
        let result = self.node.with_governed_capture(id("reader"), governor(), at(0), |store| {
            let prepared = visible(store.prepare(&plan, &request, slot, 0, None,
                &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?);
            let PrepareOutcome::Dispatch(request) = prepared else { panic!("fresh capture expected") };
            let length = bytes.len().to_string();
            let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse {
                endpoint: &fixture.endpoint(), status: 200, headers: &headers, body: bytes,
                transfer_complete: true, retrieved_at: at(seconds),
            }, &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }

    fn material(&mut self, receipts: &[CaptureReceipt], seconds: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap();
        let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let raw = receipt.raw.as_ref().unwrap();
            let source = self.fixture.catalog.bind_source(original.source_key(), original.artifact_scope(),
                Digest::from_bytes(*raw.source_sha256.as_bytes())).unwrap();
            let mut permission = self.fixture.spec.permissions.iter().find(|permission|
                permission.operation == SourceOperation::ReplayOpen && permission.source == original)
                .unwrap().clone();
            permission.source = source.clone();
            permission.rights.source = source.rights();
            permission.rights.id = id(&format!("workpaper.material.{}", source.rights().source));
            self.fixture.current_rights.push(permission.rights.clone());
            self.fixture.spec.permissions.push(permission);
            self.fixture.usage.sources.insert(source.rights(), self.fixture.usage.sources[&original.rights()].clone());
            requests.push(replay.replay_material(source).unwrap());
        }
        self.fixture.spec.epoch += 1;
        self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
        self.time(seconds);
        self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), governor(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(seconds)))
            .unwrap();
        self.time(seconds);
        let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"), governor(), at(0), |store|
            receipts.iter().zip(&requests).map(|(receipt, request)| store.read_material(
                receipt.raw.as_ref().unwrap(), &replay, request, &fixture.catalog,
                &fixture.policy(), &fixture.context()).map(visible)).collect()).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }

    pub fn call(&mut self, verb: &str, args: Args) -> ServiceReply {
        self.node.dispatch(ServiceRequest {
            credential: self.credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: None,
        })
    }

    pub fn latest_anchor(&mut self) -> String {
        let reply = self.call("anchor.show", BTreeMap::new()); ok(&reply);
        reply.envelope.anchor().unwrap().to_owned()
    }

    pub fn deploy(self, review: Workpaper, input: Option<&WorkpaperKnownAnswer>) -> Self {
        let mut owner = owner_config::bundle(&world(), self.fixture.disclosure.epoch(), &Label::public(),
            &self.fixture.entitlements, &self.fixture.current_rights, &self.scope, &self.fixture.usage);
        let fields = owner_config::map(&mut owner);
        fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/9"));
        for key in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs",
            "page520_panels", "rev_cos_inputs", "ceiling_inputs"] {
            fields.insert(key.into(), JsonValue::Array(Vec::new()));
        }
        fields.insert("workpaper_inputs".into(), JsonValue::Array(input.into_iter().map(|input| object([
            ("reader", JsonValue::string("reader")), ("oracle", JsonValue::string(oracle_name(review))),
            ("captures", input.capture_handles().unwrap()),
        ])).collect()));
        let owner = FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap();
        let Rig { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock, ProcessRole::Daemon);
        node.install_filing_deployment(owner).unwrap();
        let credential = credential(&mut node);
        Self { dir, node, fixture, plan, scope, clock, credential }
    }
}

pub(super) struct Setup {
    pub rig: Rig,
    pub input: WorkpaperKnownAnswer,
    pub anchor: String,
    pub before_anchor: String,
    pub materials: Vec<CapturedBytes>,
    pub cut: QueryCut,
    pub workpaper_pin: Digest,
    pub oracle_pin: Digest,
}

impl Setup {
    pub fn new(review: Workpaper, bytes: Vec<Vec<u8>>) -> Self {
        Self::try_new(review, bytes).unwrap()
    }

    pub fn try_new(review: Workpaper, bytes: Vec<Vec<u8>>)
        -> Result<Self, fpline_service::harvest_store::CaptureError> {
        assert_eq!(bytes.len(), 5);
        Self::prepare(review, bytes, "fixture.rm26")
    }

    pub fn with_releases(review: Workpaper, pair: [Vec<u8>; 2]) -> Self {
        let mut bytes = panel::bytes(review, panel::Fault::None);
        bytes.extend(pair);
        // As in the five-source rig, the registry and all bytes are local
        // synthetic inputs. Use the BLS catalog key for the paired reader.
        Self::prepare(review, bytes, "bls.ppi_fg").unwrap()
    }

    fn prepare(review: Workpaper, bytes: Vec<Vec<u8>>, source_key: &str)
        -> Result<Self, fpline_service::harvest_store::CaptureError> {
        let decision = (bytes.len() as i64 + 1) * 10;
        let mut rig = Rig::new(&bytes, source_key);
        let before_anchor = rig.latest_anchor();
        let receipts: Vec<_> = bytes.iter().enumerate()
            .map(|(index, bytes)| rig.capture(bytes, index as i64 * 10)).collect();
        let materials = rig.material(&receipts, decision);
        let anchor = rig.latest_anchor();
        let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(),
            rig.node.ledger().head(ContextId::CellSrc).seq, at(decision)).unwrap();
        // This owner-side binding freezes original capture/admission metadata.
        // It reads independently authored expected operands and does not run
        // the Kahn candidate or derive a target from its answer.
        let (workpaper_pin, oracle_pin) = WorkpaperKnownAnswer::binding_pins(
            &rig.scope, review, &cut, &materials[0], &materials[1], &materials[2],
            &materials[3], &materials[4])?;
        let input = WorkpaperKnownAnswer::from_captured(rig.scope.clone(), review, cut.clone(),
            workpaper_pin, oracle_pin, &materials[0], &materials[1], &materials[2], &materials[3], &materials[4])
            ?;
        rig.time(decision + 10);
        Ok(Self { rig, input, anchor, before_anchor, materials, cut, workpaper_pin, oracle_pin })
    }
}
