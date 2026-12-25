// Shared, synthetic posted-index ingestion, authorization, restart and
// socket machinery for the BD-138 and BD-141 integration targets.
use common::{
    Pilot,
    Pilot::{North, West},
};
use fpline_claim::{FilingDecisionScope, FilingVintage, Label, Projected};
use fpline_core::{
    ClauseId, Digest,
    hash::{hash, sha256_bytes},
};
use fpline_firm::{Error, Gap, PostedUnit, Route, Service};
use fpline_formats::json::{Value as V, encode_sorted, parse as json};
use fpline_object::CasStore;
use fpline_service::{
    CallerSurface, FilingReadConfig, FilingReader, ProcessRole, ServiceNode, ServiceRoleCap,
    clock::RecordClock,
    firm::{IndexEdition, Pilot as Portfolio, PostingMap},
    handle_connection,
};
use fpline_time::{TimeEvidence, TimeSource};
use proof::Proof;
use source_common::{Fixture, at, digest, id, world};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    time::{Duration, Instant as Timer},
};

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;
struct FixtureClock;
fn clock() -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, at(0), Some(0)).unwrap()
}
impl RecordClock for FixtureClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        Ok(clock())
    }
}

fn private(parent: &Path, name: &str) -> PathBuf {
    let dir = parent.join(name);
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    dir
}
fn fresh() -> PathBuf {
    let root = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("cr-{}-{ns}", std::process::id());
    let mut root = root.canonicalize().unwrap();
    // A Unix socket's path holds 107 bytes on Linux and 103 on a Mac. The
    // temporary folder of an rch worker alone is 80, so it uses /tmp.
    let longest = root.join(&name).join("s00/withheld");
    if longest.as_os_str().len() > 103 {
        root = Path::new("/tmp").canonicalize().unwrap();
    }
    private(&root, &name)
}

#[derive(Default)]
struct Trace {
    steps: Vec<(String, u64, u64)>,
    facts: BTreeSet<String>,
    snapshot: Option<Digest>,
    resubmission: Option<(String, Digest)>,
}
impl Trace {
    fn observe(&mut self, step: &str, value: usize, began: Timer) {
        self.steps.push((
            step.into(),
            u64::try_from(value).unwrap(),
            u64::try_from(began.elapsed().as_micros()).unwrap(),
        ));
    }
    fn fact(&mut self, id: &str) {
        let hex = id.strip_prefix("ff_").unwrap();
        let parsed = Digest::parse_hex(hex).unwrap();
        self.facts.insert(parsed.to_hex());
    }
    fn value(&self) -> V {
        let mut record = vec![
            (
                "snapshot".into(),
                V::string(self.snapshot.unwrap().to_hex()),
            ),
            (
                "ff".into(),
                V::Array(self.facts.iter().map(V::string).collect()),
            ),
            (
                "steps".into(),
                V::Array(
                    self.steps
                        .iter()
                        .map(|(name, n, elapsed)| {
                            V::Array(vec![
                                V::string(name),
                                V::unsigned(*n),
                                V::unsigned(*elapsed),
                            ])
                        })
                        .collect(),
                ),
            ),
        ];
        if let Some((anchor, snapshot)) = &self.resubmission {
            record.push((
                "resubmission".into(),
                V::Object(vec![
                    ("anchor".into(), V::string(anchor)),
                    ("snapshot".into(), V::string(snapshot.to_hex())),
                ]),
            ));
        }
        V::Object(record)
    }
}

enum ReadGrant {
    Full,
    NoDisclosure,
    ValueOnly,
    Revoked,
}
fn reader(proof: &Proof, access: ReadGrant) -> FilingReadConfig {
    let mut f = proof.owner.clone();
    let mut usage = proof.typed.clone();
    if matches!(access, ReadGrant::NoDisclosure) {
        let rights = f
            .spec
            .permissions
            .iter()
            .find(|p| p.source.source_key() == captures::PARENT)
            .unwrap()
            .source
            .rights();
        assert!(usage.sources.remove(&rights).is_some());
        let before = f.current_rights.len();
        f.current_rights.retain(|r| r.source != rights);
        assert!(f.current_rights.len() < before);
        // Proof::new already installed epoch 2. The live reader forbids
        // changing the grant digest without advancing the policy epoch.
        f.refresh_disclosure(3);
    } else if matches!(access, ReadGrant::ValueOnly) {
        // The p.313 source still permits the original scalar. Both the
        // new grant and the declared use omit just the derived right.
        let source = f
            .spec
            .permissions
            .iter()
            .find(|p| p.source.source_key() == captures::FORM)
            .unwrap()
            .source
            .rights();
        let field = id(fpline_firm::FIRM_RIGHT_FIELD);
        let fields = &mut usage.sources.get_mut(&source).unwrap().fields;
        assert!(fields.remove(&field));
        assert_eq!(fields, &BTreeSet::from([id("value")]));
        let mut changed = 0;
        for grant in f.current_rights.iter_mut().filter(|g| g.source == source) {
            assert!(grant.fields.remove(&field));
            changed += 1;
        }
        assert!(changed > 0);
        f.refresh_disclosure(4);
    } else if matches!(access, ReadGrant::Revoked) {
        // This independent change removes the crosswalk grant and use.
        // An unrelated stale request must not cause the refusal.
        let revoked = f
            .current_rights
            .iter()
            .find(|r| r.id.as_str() == "tariff-export")
            .unwrap()
            .source;
        assert!(usage.sources.remove(&revoked).is_some());
        let before = f.current_rights.len();
        f.current_rights
            .retain(|r| r.id.as_str() != "tariff-export");
        assert_eq!(before, f.current_rights.len() + 1);
        f.refresh_disclosure(5);
    }
    let config = FilingReader {
        scope: FilingDecisionScope {
            context: id("CELL-FIL"),
            ..proof.decision.clone()
        },
        purpose: id("analysis"),
        usage,
    };
    FilingReadConfig::new(
        fpline_units::Registry::new([], []).unwrap(),
        f.disclosure,
        BTreeMap::from([(id("reader"), config)]),
    )
    .unwrap()
}

struct Host {
    node: ServiceNode,
    listener: UnixListener,
    without_parent: Option<(UnixListener, Option<FilingReadConfig>)>,
    narrow: UnixListener,
    value_only: Option<FilingReadConfig>,
    revoke: UnixListener,
    policy: Option<FilingReadConfig>,
    early: String,
    anchor: String,
    trace: Trace,
}
impl Host {
    fn new(
        p: Pilot,
        dir: &Path,
        parent: Option<(&[u8], fpline_service::firm::ParentSelection)>,
    ) -> Self {
        let mut key = [0_u8; 32];
        fs::File::open("/dev/urandom")
            .unwrap()
            .read_exact(&mut key)
            .unwrap();
        let open = |role| {
            ServiceNode::open_with_clock(
                role,
                &dir.join("state"),
                world(),
                key,
                None,
                Box::new(FixtureClock),
            )
            .unwrap()
        };
        let mut trace = Trace::default();
        let source = captures::Sources::new(p, parent.as_ref().map(|(bytes, _)| *bytes));
        let begin = Timer::now();
        let mut worker = open(ProcessRole::Harvester);
        let (receipts, early) = source.capture(&mut worker);
        let anchor = captures::published(&mut worker);
        assert_ne!(anchor, early);
        trace.observe("capture", receipts.len(), begin);
        drop(worker);

        let mut book = Portfolio::new(world()).unwrap();
        let cid = p.scope().cid().to_owned();
        for (route, reason, expected, step) in [
            (Route::Dataset34, Gap::Access, Error::Wall, "key"),
            (
                Route::OperationalArchive,
                Gap::Unresolved,
                Error::Terms,
                "archive",
            ),
        ] {
            let began = Timer::now();
            let rejected = source
                .refused_plan(route)
                .expect("withheld route must refuse before dispatch");
            book.record_gap(&cid, route, reason).unwrap();
            let error = book.gap(&cid, route).unwrap();
            assert_eq!(error, expected);
            assert_eq!(rejected, error.code());
            trace.observe(step, usize::from(rejected), began);
        }
        assert_eq!(
            source.refused_plan(Route::PostedIndex),
            Some(Error::Terms.code())
        );
        // Unresolved terms (including Trellis) and an unavailable index
        // exercise distinct classifications. Neither can seed zero MDQ.
        book.record_gap("C900998", Route::PostedIndex, Gap::Unresolved)
            .unwrap();
        book.record_gap("C900999", Route::PostedIndex, Gap::Missing)
            .unwrap();
        book.record_gap("C900999", Route::OperationalArchive, Gap::Unresolved)
            .unwrap();
        assert_eq!(
            book.gap("C900999", Route::OperationalArchive),
            Some(Error::Terms)
        );
        assert_eq!(
            book.gap("C900999", Route::PostedIndex),
            Some(Error::Unavailable)
        );
        let posting_map = |schema: Digest| PostingMap {
            cid: id(&cid),
            system: id(if p == West { "SYS-GAS-1" } else { "SYS-GAS-2" }),
            schema,
            schedules: BTreeMap::from([
                ("FT".into(), Service::FirmTransport),
                ("TF".into(), Service::FirmTransport),
                ("TF-B".into(), Service::FirmTransport),
                ("FS".into(), Service::FirmStorage),
            ]),
            units: BTreeMap::from([
                ("Dth".into(), PostedUnit::Dth),
                ("Mcf".into(), PostedUnit::Mcf),
                ("T".into(), PostedUnit::Dth),
                ("F".into(), PostedUnit::Mcf),
            ]),
            contract_day: ClauseId::parse("CLAUSE-design-day").unwrap(),
        };
        for pass in 0..2 {
            let start = Timer::now();
            let mut worker = open(ProcessRole::Harvester);
            let captures::Opened {
                index,
                tariff,
                page,
                parent: document,
            } = source.replay(
                &mut worker,
                &receipts,
                &anchor,
                (pass == 0).then_some(&mut trace),
            );
            drop(worker);
            let map = posting_map(index.schema().structure_hash);
            let count = index.reported().rows().len();
            for row in index.reported().rows() {
                trace.fact(row.fact().id().as_str())
            }
            let view = source.proof.view();
            let edition = IndexEdition::from_snapshot(index, &map, &view).unwrap();
            if pass == 0 {
                trace.observe("index", count, start);
                assert_eq!(count, if p == West { 4 } else { 11 });
                assert_eq!(edition.refusals().len(), usize::from(p == West));
                if p == West {
                    let error = edition.refusals().values().next().unwrap();
                    assert_eq!(*error, Error::Orphan);
                    trace.observe("expiry", usize::from(error.code()), start);
                }
            }
            let began = Timer::now();
            let joins = filings::joins(&edition, &tariff, &page, &source.proof);
            let mut ids = BTreeSet::new();
            for f in joins.values().flat_map(fpline_firm::Joins::sources) {
                trace.fact(f.id().as_str());
                ids.insert(f.id());
            }
            if pass == 0 {
                trace.observe("join", ids.len(), began);
                assert_eq!(ids.len(), 4);
                // Substitution must fail before anything is appended.
                let began = Timer::now();
                let error = book
                    .append(edition, &joins, &[&page, &page], &view)
                    .unwrap_err();
                assert_eq!(error, Error::Replay);
                trace.observe("substitution", usize::from(error.code()), began);
                let mut worker = open(ProcessRole::Harvester);
                let rebuilt = source.replay(&mut worker, &receipts, &anchor, None);
                let edition = IndexEdition::from_snapshot(rebuilt.index, &map, &view).unwrap();
                let began = Timer::now();
                let kept = edition.rows().len();
                let digest = book
                    .append(edition, &joins, &[&tariff, &page], &view)
                    .unwrap();
                trace.snapshot = Some(digest);
                trace.observe("load", kept, began);
            } else {
                let kept = edition.rows().len();
                let digest = book
                    .append(edition, &joins, &[&tariff, &page], &view)
                    .unwrap();
                assert_eq!(trace.snapshot, Some(digest));
                trace.observe("replay", kept, start);
            }
            if let Some((_, review)) = &parent {
                let began = Timer::now();
                let doc = document.as_ref().expect("governed parent capture");
                let snapshot = trace.snapshot.unwrap();
                let catalog = &source.proof.owner.catalog;
                let mut wrong = review.clone();
                wrong.document = proof::sha(b"other filing");
                let error = book
                    .attach_parent_disclosure(snapshot, doc, catalog, wrong, &view)
                    .unwrap_err();
                assert_eq!(error, Error::Replay);
                if pass == 0 {
                    trace.observe("wrong_document", usize::from(error.code()), began);
                }
                book.attach_parent_disclosure(snapshot, doc, catalog, review.clone(), &view)
                    .unwrap();
                if pass == 0 {
                    trace.observe("parent", 1, began);
                }
            } else {
                assert!(document.is_none());
            }
        }
        if p == West && parent.is_some() {
            let start = Timer::now();
            let mut worker = open(ProcessRole::Harvester);
            let (index, second) = source.resubmission(&mut worker, &receipts);
            drop(worker);
            assert_ne!(second, anchor);
            let map = posting_map(index.schema().structure_hash);
            let before = trace.facts.len();
            for row in index.reported().rows() {
                trace.fact(row.fact().id().as_str());
            }
            assert_eq!(trace.facts.len() - before, 4);
            let view = source.proof.view();
            let edition = IndexEdition::from_snapshot(index, &map, &view).unwrap();
            let kept = edition.rows().len();
            assert_eq!(kept, 3);
            assert_eq!(
                edition.refusals().values().copied().collect::<Vec<_>>(),
                [Error::Orphan]
            );
            // The original document and joins were pinned to the first
            // source cut. A new admission cannot silently inherit them.
            let snapshot = book.append(edition, &BTreeMap::new(), &[], &view).unwrap();
            assert_ne!(trace.snapshot, Some(snapshot));
            trace.resubmission = Some((second, snapshot));
            trace.observe("resubmission", kept, start);
        }
        assert_eq!(book.gap(&cid, Route::PostedIndex), None);
        let mut node = open(ProcessRole::Daemon);
        node.configure_filing_reads(reader(&source.proof, ReadGrant::Full))
            .unwrap();
        node.configure_firm(book).unwrap();
        let began = Timer::now();
        let pins = node.firm_replay_digests(&source.proof.view()).unwrap();
        assert_eq!(pins.len(), 1 + usize::from(trace.resubmission.is_some()));
        let key = pins[&trace.snapshot.unwrap()];
        if let Some((_, snapshot)) = &trace.resubmission {
            assert_ne!(key, pins[snapshot]);
        }
        assert_eq!(
            node.save_firm_replay(&source.proof.view()),
            Err(Error::Grant)
        );
        let mut publisher = source.proof.owner.clone();
        for grant in &mut publisher.current_rights {
            grant.byte_objects.extend(pins.values().copied());
        }
        publisher.refresh_disclosure(3);
        let store_view = fpline_claim::ViewContext {
            viewer: &publisher.viewer,
            policy: &publisher.disclosure,
            usage: &source.proof.typed,
        };
        let replay = node.save_firm_replay(&store_view).unwrap();
        assert_eq!(node.save_firm_replay(&store_view).unwrap(), replay);
        let (_, mut envelope) = node.cas().get_verified(replay).unwrap();
        drop(node);
        // Both objects have a valid CAS manifest and reference the actual
        // retained index. Only the service's original envelope may open it.
        let (wrong_receipt, alternate_encoding) = {
            let mut cas = CasStore::open(dir.join("state/cas")).unwrap();
            let original = json(&envelope).unwrap();
            let replacement = V::Object(vec![
                ("index".into(), original.get("index").unwrap().clone()),
                ("receipt".into(), V::string(digest("unissued").to_hex())),
            ]);
            let wrong = cas
                .put_bytes(&encode_sorted(&replacement).unwrap())
                .unwrap()
                .0
                .root;
            envelope.push(b'\n');
            let alias = cas.put_bytes(&envelope).unwrap().0.root;
            assert_ne!(wrong, replay);
            assert_ne!(alias, replay);
            (wrong, alias)
        };
        let mut node = open(ProcessRole::Daemon);
        node.configure_filing_reads(reader(&source.proof, ReadGrant::Full))
            .unwrap();
        for root in [digest("missing root"), wrong_receipt, alternate_encoding] {
            assert_eq!(node.install_firm_replay(root), Err(Error::Replay));
        }
        node.install_firm_replay(replay).unwrap();
        assert_eq!(node.install_firm_replay(wrong_receipt), Err(Error::Replay));
        trace.observe("restart", pins.len(), began);
        let uid = dir.metadata().unwrap().uid();
        let session = node.sessions_mut().issue(
            "reader",
            BTreeSet::from([ServiceRoleCap::OperatorRead]),
            CallerSurface::Service,
            "fplined",
            uid,
        );
        let cred = V::Object(vec![
            ("credential_id".into(), V::string(session.credential_id)),
            ("token".into(), V::string(session.token)),
            ("peer_uid".into(), V::unsigned(uid.into())),
        ]);
        let mut out = fs::OpenOptions::new()
            .mode(0o600)
            .write(true)
            .create_new(true)
            .open(dir.join("auth"))
            .unwrap();
        out.write_all(&encode_sorted(&cred).unwrap()).unwrap();
        let socket = |name: &str| {
            let s = UnixListener::bind(dir.join(name)).unwrap();
            s.set_nonblocking(true).unwrap();
            s
        };
        Self {
            node,
            listener: socket("service"),
            without_parent: parent.map(|_| {
                (
                    socket("withheld"),
                    Some(reader(&source.proof, ReadGrant::NoDisclosure)),
                )
            }),
            narrow: socket("narrow"),
            value_only: Some(reader(&source.proof, ReadGrant::ValueOnly)),
            revoke: socket("revoke"),
            policy: Some(reader(&source.proof, ReadGrant::Revoked)),
            early,
            anchor,
            trace,
        }
    }
    fn serve(&mut self) -> Check {
        let optional = self
            .without_parent
            .as_mut()
            .map(|(listener, state)| (&*listener, Some(state)));
        for (listener, change) in [
            (&self.listener, None),
            (&self.narrow, Some(&mut self.value_only)),
            (&self.revoke, Some(&mut self.policy)),
        ]
        .into_iter()
        .chain(optional)
        {
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Some(state) = change {
                        self.node.configure_filing_reads(
                            state.take().ok_or("repeated policy change")?,
                        )?;
                    }
                    stream.set_nonblocking(false)?;
                    handle_connection(&mut self.node, stream)?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}
