use super::*;

#[derive(Clone)]
pub(super) struct Clock {
    seconds: Arc<AtomicI64>,
    bound: Arc<AtomicU64>,
}
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Ntp, at(self.seconds.load(Ordering::SeqCst)),
            Some(self.bound.load(Ordering::SeqCst))).map_err(|error| error.to_string())
    }
}
pub(super) struct Rig {
    pub dir: PathBuf,
    pub node: ServiceNode,
    pub credential: SessionCredential,
    pub fixture: Fixture,
    pub plan: HarvestPlanSpec,
    pub scope: FilingDecisionScope,
    pub clock: Clock,
}
impl Rig {
    pub fn new(bytes: &[&[u8]]) -> Self {
        let mut fixture = Fixture::from_text(source_common::registry(
            &["fixture.legal-history"], source_common::ROBOTS)
            .replace("format = \"csv\"", "format = \"txt\""), source_common::ROBOTS);
        let objects: Vec<_> = bytes.iter().map(|bytes| hash(bytes)).collect();
        for grant in &mut fixture.current_rights { grant.byte_objects.extend(objects.iter().copied()); }
        for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(objects.iter().copied()); }
        fixture.entitlements.push(EntitlementGrant {
            id: id("legal-internal"), principal: id("reader"), world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: BTreeSet::from([id("analysis")]),
            access: EntitlementAccess::Content, validity: source_common::validity(),
        });
        fixture.refresh_disclosure(1);
        let plan = HarvestPlanSpec {
            dataset: id("synthetic-legal-history"), action: AcquisitionAction::Fetch,
            window: span(0, 3600), cadence: HarvestCadence::EverySeconds(10),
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
        let dir = base.join(format!("fpline-legal-store-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        }
        let clock = Clock { seconds: Arc::new(AtomicI64::new(0)), bound: Arc::new(AtomicU64::new(0)) };
        let mut node = open(&dir, &clock, ProcessRole::Harvester);
        let credential = credential(&mut node);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock, scope: FilingDecisionScope {
            world: world(), context: id("CELL-REG"), principal: id("reader"),
            observation_policy: hash(b"synthetic frozen legal-history observation policy"),
        } }
    }
    pub fn time(&mut self, seconds: i64) {
        self.fixture.set_time(seconds); self.clock.seconds.store(seconds, Ordering::SeqCst);
    }
    pub fn record_bound(&mut self, bound: u64) { self.clock.bound.store(bound, Ordering::SeqCst); }
    pub fn capture(&mut self, bytes: &[u8], seconds: i64) -> CaptureReceipt {
        self.capture_with_bounds(bytes, seconds, 0, 0)
    }
    pub fn capture_with_bounds(&mut self, bytes: &[u8], seconds: i64,
        dispatch_bound: u64, completion_bound: u64) -> CaptureReceipt {
        self.time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let request = fixture.request();
        let slot = u64::try_from(seconds).unwrap() / 10;
        let (plan, usage) = filing_capture_plan::for_slot(fixture, &self.plan, &request, slot);
        let context = ViewContext { usage: &usage, ..fixture.context() };
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store| {
            let pending = visible(store.prepare(&plan, &request, slot, 0, None,
                &fixture.catalog, &fixture.policy(), &context,
                TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(dispatch_bound)).unwrap())?);
            let PrepareOutcome::Dispatch(request) = pending else { panic!("fresh synthetic legal capture expected") };
            let length = bytes.len().to_string();
            let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse {
                endpoint: &fixture.endpoint(), status: 200, headers: &headers, body: bytes,
                transfer_complete: true, retrieved_at: at(seconds),
            }, &fixture.catalog, &fixture.policy(), &context,
                TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(completion_bound)).unwrap())?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }
    pub fn material(&mut self, receipts: &[&CaptureReceipt], seconds: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap();
        let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let raw = receipt.raw.as_ref().unwrap();
            let source = self.fixture.catalog.bind_source(original.source_key(), original.artifact_scope(),
                Digest::from_bytes(*raw.source_sha256.as_bytes())).unwrap();
            let mut permission = self.fixture.spec.permissions.iter().find(|permission|
                permission.operation == SourceOperation::ReplayOpen && permission.source == original).unwrap().clone();
            permission.source = source.clone(); permission.rights.source = source.rights();
            permission.rights.id = id(&format!("legal.material.{}", source.rights().source));
            self.fixture.current_rights.push(permission.rights.clone());
            self.fixture.spec.permissions.push(permission);
            self.fixture.usage.sources.insert(source.rights(), self.fixture.usage.sources[&original.rights()].clone());
            requests.push(replay.replay_material(source).unwrap());
        }
        self.fixture.spec.epoch += 1;
        self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
        self.time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(seconds))).unwrap();
        self.time(seconds + 1);
        let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            receipts.iter().zip(&requests).map(|(receipt, request)|
                store.read_material(receipt.raw.as_ref().unwrap(), &replay, request,
                    &fixture.catalog, &fixture.policy(), &fixture.context()).map(visible)).collect()).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }
    pub fn inputs(&mut self, bytes: &[&[u8]]) -> Vec<CapturedBytes> {
        let receipts: Vec<_> = bytes.iter().enumerate().map(|(index, bytes)|
            self.capture(bytes, index as i64 * 10)).collect();
        let references: Vec<_> = receipts.iter().collect();
        self.material(&references, bytes.len() as i64 * 10)
    }
    pub fn grant_archive(&mut self, fact: &LegalFact) {
        for grant in &mut self.fixture.current_rights { grant.byte_objects.insert(fact.id().digest()); }
        for permission in &mut self.fixture.spec.permissions { permission.rights.byte_objects.insert(fact.id().digest()); }
        self.fixture.spec.epoch += 1;
        self.fixture.refresh_disclosure(self.fixture.disclosure.epoch() + 1);
    }
    pub fn write(&mut self, fact: &LegalFact, sources: Vec<&CapturedBytes>, witness: &CapturedBytes,
        key: &str, availability: AvailabilityTime) -> Result<Projected<LegalCommit>, LegalStoreError> {
        self.node.admit_legal_fact(&self.credential, 501, &self.scope, &LegalWrite {
            key, fact, sources, evidence: witness, available_to_decider: availability,
        }, &registry(), &self.fixture.context())
    }
    pub fn admit(&mut self, fact: &LegalFact, sources: Vec<&CapturedBytes>, witness: &CapturedBytes,
        key: &str, seconds: i64) -> LegalCommit {
        self.grant_archive(fact); self.time(seconds);
        visible(self.write(fact, sources, witness, key, AvailabilityTime::at(at(seconds))).unwrap())
    }
    pub fn read(&self, anchor: &str, decided_at: i64, effective: TimeInterval)
        -> Result<Projected<Result<StoredLegalSelection, RecordError>>, LegalStoreError> {
        self.node.read_admitted_legal(&self.credential, 501, &self.scope, &LegalRead {
            anchor: anchor.into(), decided_at: at(decided_at), instrument: id("synthetic-rate"), effective,
        }, &registry(), &self.fixture.context())
    }
    pub fn source_refs(&self) -> BTreeSet<ContextRef> {
        self.node.ledger().batches_for(ContextId::CellSrc).iter().map(|batch|
            ContextRef { context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() }).collect()
    }
    pub fn reopen(self) -> Self { self.reopen_as(ProcessRole::Harvester) }
    pub fn reopen_as(self, role: ProcessRole) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock, role); let credential = credential(&mut node);
        Self { dir, node, credential, fixture, plan, scope, clock }
    }
}
fn open(path: &Path, clock: &Clock, role: ProcessRole) -> ServiceNode {
    ServiceNode::open_with_clock(role, path, world(), [73; 32], None, Box::new(clock.clone())).unwrap()
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester].into_iter().collect(),
        CallerSurface::Service, "fplined", 501)
}

pub(super) fn rate_spec(sources: &[&CapturedBytes], witness: &CapturedBytes, version: u64,
    amount: i128, effective: TimeInterval, status: LegalStatus) -> LegalFactSpec {
    let act_at = at(-30 + i64::try_from(version).unwrap());
    let mut spec = records_common::legal_spec(&world(), act_at.unix_seconds(), status);
    spec.kind = LegalKind::TariffRecord;
    spec.instrument = LegalInstrument { identity: id("synthetic-rate"), version: id(&format!("v{version}")),
        locator: format!("synthetic source-owner rate interpretation {version}") };
    spec.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("synthetic-regulator"), role: id("synthetic-tariff-officer"), world: world(),
        at: act_at, receipt: hash(witness.bytes()), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(act_at)).unwrap();
    spec.payload = LegalPayload::rate(id("FT"), id("usage"),
        Price::new(Ccy::Usd, amount, 4, common::energy(1).kind_and_basis()).unwrap(), None, None).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(act_at), effective,
        AvailabilityTime::at(at(-10)), evidence(-10));
    spec.jurisdiction = Jurisdiction::Nga4;
    spec.provenance = RecordProvenance::default(); spec.input_restrictions = BTreeMap::new();
    spec.confidentiality = Label::public(); spec.rights = RightsManifest::new([]).unwrap();
    for capture in sources.iter().copied().chain(std::iter::once(witness)) {
        let source = capture.metadata().source_sha256;
        let restrictions = capture.admission().restrictions.clone();
        spec.provenance.sources.insert(source);
        spec.confidentiality = spec.confidentiality.join(&restrictions.label).unwrap();
        spec.rights = spec.rights.join(&restrictions.rights).unwrap();
        spec.input_restrictions.insert(RecordInputId::Source(source), restrictions);
    }
    spec
}
