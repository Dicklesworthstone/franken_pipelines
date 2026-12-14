//! Scheduling, cache and budget regressions use the production loopback transport.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]
mod loopback_policy;

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};
use fpline_harvest::{
    TERMS_REVIEW_SECONDS,
    governor::{HostClass, HostConfig},
};
use fpline_service::harvester::{
    HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport,
    parse_plan,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, SystemTime},
};

const START: i64 = 1_800_000_000;

fn directory(tag: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap();
    let path = std::env::temp_dir().join(format!(
        "bd963-{tag}-{}-{}",
        std::process::id(),
        stamp.as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn open(root: &Path, robots: bool) -> Result<HarvesterEngine, String> {
    open_at(root, robots, START)
}

fn open_at(root: &Path, robots: bool, at: i64) -> Result<HarvesterEngine, String> {
    let mut config = HarvesterConfig::new(root.to_owned());
    config.allow_loopback = true;
    config.outbox_mode = true;
    config.check_robots = robots;
    HarvesterEngine::open(
        config,
        vec![HostConfig {
            host: "localhost".into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 60,
        }],
        at,
    )
}

fn work(id: &str, endpoint: &str) -> HarvestWorkItem {
    HarvestWorkItem {
        request_id: id.into(),
        endpoint: endpoint.into(),
        source_key: "fixture".into(),
        feed: "test".into(),
        terms_resolved: true,
        terms_reviewed_at_unix: START,
        robots_disallowed: false,
        requires_api_key: false,
        host_class: HostClass::FederalBulk,
        expected_format: "text/plain".into(),
    }
}

fn fetch(
    engine: &mut HarvesterEngine,
    item: HarvestWorkItem,
    at: i64,
) -> Result<HarvestItemOutcome, String> {
    Ok(engine
        .execute_batch(&[item], &LoopbackHttpTransport, at)?
        .items
        .remove(0))
}

struct Server {
    endpoint: String,
    requests: Arc<Mutex<Vec<(String, bool)>>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!(
            "http://localhost:{}/data",
            listener.local_addr().unwrap().port()
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept() {
                    Ok(pair) => pair,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(e) => panic!("accept: {e}"),
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
                let path = lines
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .to_owned();
                let conditional = lines
                    .take_while(|l| !l.is_empty())
                    .any(|l| l == "If-None-Match: \"v1\"");
                seen.lock().unwrap().push((path.clone(), conditional));
                if path == "/robots.txt" {
                    let body = "User-agent: *\nAllow: /\n";
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                } else if conditional {
                    stream
                        .write_all(b"HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\n\r\n")
                        .unwrap();
                } else {
                    stream
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 2\r\n\r\nok",
                        )
                        .unwrap();
                }
            }
        });
        Self {
            endpoint,
            requests,
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn daemon_at(dir: &Path) -> ServiceNode {
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    ServiceNode::open(ProcessRole::Daemon, dir, world, [37; 32], None).unwrap()
}

#[test]
fn raw_hash_read_follows_the_committed_outbox_and_current_grant() {
    let server = Server::start();
    let dir = directory("raw-read");
    let mut node = daemon_at(&dir);
    let issue = |node: &mut ServiceNode, operator: bool| {
        let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead]);
        if operator { roles.insert(ServiceRoleCap::OperatorRead); }
        node.sessions_mut().issue(
            if operator { "operator" } else { "public" }, roles, CallerSurface::InteractiveHuman,
            "fplined", 501,
        )
    };
    let operator = issue(&mut node, true);
    let public = issue(&mut node, false);
    let sha = "2689367b205c16ce32ed4200942b8b8b1e262dfc70d9bc9fbc77c49699a4f1df";
    let call = |node: &mut ServiceNode, session: &SessionCredential, verb: &str, args| {
        node.dispatch(ServiceRequest {
            credential: session.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: None,
        })
    };
    let prior = call(&mut node, &operator, "anchor.show", BTreeMap::new());
    let before = prior.envelope.data()["anchor_id"].clone();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() as i64;
    let endpoint = server.endpoint.as_str();
    let routes = [("fixture", "test", endpoint)];
    loopback_policy::install(&dir, now, &routes);
    let mut engine = open_at(&dir, false, now).unwrap();
    let mut item = work("lookup", endpoint);
    item.terms_reviewed_at_unix = now;
    let HarvestItemOutcome::Stored { cas_root, raw_sha256, cell_src_seq, .. } =
        fetch(&mut engine, item, now).unwrap() else { panic!("missing real capture") };
    assert_eq!(raw_sha256, sha);
    assert_eq!(cell_src_seq, 0, "the outbox is not an authority commit");
    drop(engine);
    let root = fpline_core::Digest::parse_hex(&cas_root).unwrap();
    let manifest = node.cas().verify_object(root).unwrap();
    let chunk = node.cas().chunk_path(manifest.chunks[0].digest);
    let head = node.ledger().head(fpline_ledger::ContextId::CellSrc).seq;
    fs::write(&chunk, b"ox").unwrap();
    assert!(node.drain_harvester_outbox().unwrap_err().contains("unverified raw object"));
    assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellSrc).seq, head);
    assert_eq!(fs::read_dir(dir.join("harvester/outbox")).unwrap().count(), 1);
    fs::write(&chunk, b"ok").unwrap();
    assert_eq!(node.drain_harvester_outbox().unwrap(), 1);
    let read = |node: &mut ServiceNode, cred: &SessionCredential, cut: Option<JsonValue>| {
        let mut args = BTreeMap::from([("raw_id".to_owned(), JsonValue::string(sha))]);
        if let Some(anchor) = cut { args.insert("as_of".into(), anchor); }
        call(node, cred, "survey.raw.get", args)
    };
    let past = read(&mut node, &operator, Some(before));
    assert_eq!(past.envelope.refusal().unwrap().code(), 246);
    let hidden = read(&mut node, &public, None);
    assert_eq!(hidden.envelope.refusal().unwrap().code(), 246);
    assert!(!hidden.envelope.data().contains_key("raw_hex"));
    let fetched = read(&mut node, &operator, None);
    assert_eq!(fetched.exit, ExitCode::Ok, "{}", fetched.human);
    let data = fetched.envelope.data();
    assert_eq!(data["cas_blake3"], JsonValue::string(&cas_root));
    assert_eq!(data["raw_id"], JsonValue::string(format!("raw_{}", &cas_root[..16])));
    assert_eq!(data["raw_hex"], JsonValue::string("6f6b"));
    assert_eq!(data["locator"], JsonValue::string(endpoint));
    assert_eq!(data["request_id"], JsonValue::string("lookup"));
    assert_eq!(data["loopback_fixture"], JsonValue::Bool(true));
    let cut = JsonValue::string(fetched.envelope.anchor().unwrap());
    let provenance = call(&mut node, &operator, "survey.provenance.show",
        BTreeMap::from([("fact_id".into(), data["raw_id"].clone())]));
    assert_eq!(provenance.exit, ExitCode::Ok);
    assert_eq!(provenance.envelope.data()["batch_digest"], data["batch_digest"]);
    assert!(!provenance.envelope.data().contains_key("raw_hex"));
    drop(node);
    let mut node = daemon_at(&dir);
    let operator = issue(&mut node, true);
    assert_eq!(read(&mut node, &operator, Some(cut.clone())).exit, ExitCode::Ok);
    // A checksummed binding to the same route but another acquisition
    // cannot prove that this request produced the committed object.
    let req = fpline_core::hash::hash(b"fpline.harvest.req.v1:lookup");
    let binding = dir.join("harvester/bindings").join(format!("{}.json", req.to_hex()));
    let original = fs::read(&binding).unwrap();
    for digest in [None, Some(fpline_core::hash::hash(b"other payload"))] {
        let unbound = fpline_harvest::plan_codec::encode_capture_binding(
            "lookup", "fixture", "test", endpoint, digest,
        ).unwrap();
        assert!(fpline_harvest::plan_codec::verify_harvest_binding_envelope(
            &unbound, "test", "lookup", "fixture", "test", endpoint,
        ).unwrap());
        fs::write(&binding, unbound).unwrap();
        let refused = read(&mut node, &operator, Some(cut.clone()));
        assert_eq!(refused.envelope.refusal().unwrap().code(), 246);
        assert!(!refused.envelope.data().contains_key("raw_hex"));
    }
    fs::write(&binding, original).unwrap();
    assert_eq!(read(&mut node, &operator, Some(cut.clone())).exit, ExitCode::Ok);
    // Changing the policy invalidates the old receipt, even when the same
    // route remains present. A historical anchor cannot restore a grant.
    for routes in [&routes[..], &[][..]] {
        loopback_policy::install(&dir, now - 1, routes);
        let refused = read(&mut node, &operator, Some(cut.clone()));
        assert_eq!(refused.envelope.refusal().unwrap().code(), 344);
        assert!(!refused.envelope.data().contains_key("raw_hex"));
        assert!(!refused.envelope.data().contains_key("locator"));
    }
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[test]
fn warm_robots_expire_and_policy_loss_precedes_any_new_debit() {
    let server = Server::start();
    let dir = directory("robots");
    let ep = server.endpoint.as_str();
    let policy = dir.join("harvester/loopback-authority.json");
    loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
    let mut engine = open(&dir, true).unwrap();
    assert!(matches!(
        fetch(&mut engine, work("a", ep), START).unwrap(),
        HarvestItemOutcome::Stored { .. }
    ));
    assert!(open(&dir, true).err().unwrap().contains("already in use"));
    let initial = engine.governor().checkpoint().unwrap();
    fs::rename(&policy, policy.with_extension("held")).unwrap();
    assert!(matches!(
        fetch(&mut engine, work("b", ep), START + 10).unwrap(),
        HarvestItemOutcome::Refused {
            code: 340,
            network_attempted: false,
            ..
        }
    ));
    assert_eq!(initial, engine.governor().checkpoint().unwrap());
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    fs::rename(policy.with_extension("held"), &policy).unwrap();
    assert!(matches!(
        fetch(&mut engine, work("c", ep), START + 59).unwrap(),
        HarvestItemOutcome::NotModified { .. }
    ));
    assert!(matches!(
        fetch(&mut engine, work("d", ep), START + 61).unwrap(),
        HarvestItemOutcome::NotModified { .. }
    ));
    assert_eq!(
        *server.requests.lock().unwrap(),
        vec![
            ("/robots.txt".into(), false),
            ("/data".into(), false),
            ("/data".into(), true),
            ("/robots.txt".into(), false),
            ("/data".into(), true)
        ]
    );
}

#[test]
fn failed_validator_write_never_wedges_a_feed_or_crosses_sources() {
    let dir = directory("validators");
    let server = Server::start();
    let ep = server.endpoint.as_str();
    loopback_policy::install(
        &dir,
        START,
        &[("fixture", "test", ep), ("other", "test", ep)],
    );
    let mut engine = open(&dir, false).unwrap();
    assert!(matches!(
        fetch(&mut engine, work("a", ep), START).unwrap(),
        HarvestItemOutcome::Stored { .. }
    ));
    let cache = dir.join("harvester/validators.json");
    fs::rename(&cache, cache.with_extension("held")).unwrap();
    fs::create_dir(&cache).unwrap();
    let err = fetch(&mut engine, work("b", ep), START + 2).unwrap_err();
    assert!(err.contains("validators.json"), "{err}");
    drop(engine);
    fs::rename(&cache, cache.with_extension("obstacle")).unwrap();
    fs::rename(cache.with_extension("held"), &cache).unwrap();
    let mut restarted = open(&dir, false).unwrap();
    let mut other = work("c", ep);
    other.source_key = "other".into();
    assert!(matches!(
        fetch(&mut restarted, other, START + 4).unwrap(),
        HarvestItemOutcome::Stored { .. }
    ));
    assert_eq!(
        *server.requests.lock().unwrap(),
        vec![
            ("/data".into(), false),
            ("/data".into(), true),
            ("/data".into(), false)
        ]
    );
}

#[test]
fn both_queue_orders_and_restart_schedules_follow_current_policy() {
    let server = Server::start();
    let ep = server.endpoint.as_str();
    for reverse in [false, true] {
        for restart in [false, true] {
            let dir = directory("orders");
            let mut engine = open(&dir, true).unwrap();
            loopback_policy::install(
                &dir,
                START,
                &[("fixture", "test", ep), ("other", "test", ep)],
            );
            let mut queued = vec![work("allowed", ep), work("revoked", ep)];
            queued[1].source_key = "other".into();
            if reverse {
                queued.reverse();
            }
            let before = server.requests.lock().unwrap().len();
            loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
            if restart {
                drop(engine);
                engine = open(&dir, true).unwrap();
            }
            let report = engine
                .execute_batch(&queued, &LoopbackHttpTransport, START)
                .unwrap();
            assert_eq!((report.stored_count, report.refused_count), (1, 1));
            assert!(
                matches!(&report.items[usize::from(reverse)], HarvestItemOutcome::Stored{request_id,..} if request_id=="allowed")
            );
            assert!(
                matches!(&report.items[usize::from(!reverse)], HarvestItemOutcome::Refused{request_id,code:344,network_attempted:false,..} if request_id=="revoked")
            );
            assert_eq!(server.requests.lock().unwrap().len(), before + 2);
        }
    }
}

#[test]
fn expiry_during_checkpoint_rolls_back_unsent_debit() {
    let dir = directory("expiry");
    let server = Server::start();
    let ep = server.endpoint.as_str();
    let at = START + TERMS_REVIEW_SECONDS;
    loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
    let mut engine = open(&dir, false).unwrap();
    let before = engine.governor().checkpoint().unwrap();
    let clock = || {
        Ok(
            if fs::read(dir.join("harvester/governor.chk")).unwrap() == before {
                at
            } else {
                at + 1
            },
        )
    };
    let report = engine
        .execute_with_clock(&[work("boundary", ep)], &LoopbackHttpTransport, &clock)
        .unwrap();
    assert!(matches!(
        report.items[0],
        HarvestItemOutcome::Refused {
            code: 340,
            network_attempted: false,
            ..
        }
    ));
    assert_eq!(before, engine.governor().checkpoint().unwrap());
    assert!(server.requests.lock().unwrap().is_empty());
    assert!(matches!(
        fetch(&mut engine, work("boundary", ep), at).unwrap(),
        HarvestItemOutcome::Stored { .. }
    ));
}

#[test]
fn queued_flags_cannot_supply_authority() {
    for extra in [
        r#""allow_ebb":true"#,
        r#""policy_version":"forged""#,
        r#""allow_keyed":true"#,
    ] {
        let plan = format!(
            r#"{{"items":[{{"request_id":"r","source_key":"s","endpoint":"http://localhost/data",{extra}}}]}}"#
        );
        assert!(
            parse_plan(plan.as_bytes())
                .unwrap_err()
                .contains("unsupported")
        );
    }
}

#[test]
fn replacement_during_dispatch_cannot_receive_the_previous_workers_checkpoint() {
    use std::cell::Cell;
    for after_send in [false, true] {
        let dir = directory("replace");
        let server = Server::start();
        let ep = server.endpoint.as_str();
        loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
        let mut engine = open(&dir, false).unwrap();
        let initial = engine.governor().checkpoint().unwrap();
        let checkpoint = dir.join("harvester/governor.chk");
        let replacement = Cell::new(None);
        let clock = || {
            if !dir.join("held").exists()
                && fs::read(&checkpoint).unwrap() != initial
                && !server.requests.lock().unwrap().is_empty() == after_send
            {
                fs::rename(dir.join("harvester"), dir.join("held")).unwrap();
                loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
                let other = open(&dir, false).unwrap();
                assert_eq!(fs::read(&checkpoint).unwrap(), initial);
                replacement.set(Some(other));
            }
            Ok(START)
        };
        let error = engine
            .execute_with_clock(&[work("swap", ep)], &LoopbackHttpTransport, &clock)
            .unwrap_err();
        assert!(
            error.contains("locked harvester directory changed"),
            "{error}"
        );
        assert!(replacement.take().is_some());
        assert_eq!(fs::read(&checkpoint).unwrap(), initial);
        assert_ne!(fs::read(dir.join("held/governor.chk")).unwrap(), initial);
        assert_eq!(
            fs::read_dir(dir.join("harvester/outbox")).unwrap().count(),
            0
        );
        assert_eq!(
            server.requests.lock().unwrap().len(),
            usize::from(after_send)
        );
    }
}

fn worker(root: &Path) -> Command {
    worker_at(root, START)
}

fn worker_at(root: &Path, now: i64) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fplined"));
    cmd.args(["--role", "harvester", "--data-dir"])
        .arg(root)
        .args([
            "--outbox",
            "--loopback-allow",
            "--now-unix",
            &now.to_string(),
        ]);
    cmd
}

#[test]
fn keyed_harvest_replays_the_original_plan_after_worker_archive_and_restart() {
    let dir = directory("stage-replay");
    let server = Server::start();
    let ep = server.endpoint.as_str();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() as i64;
    let mut node = daemon_at(&dir);
    loopback_policy::install(&dir, now, &[("fixture", "test", ep)]);
    let issue = |node: &mut ServiceNode, surface| node.sessions_mut().issue(
        "harvest", BTreeSet::from([ServiceRoleCap::Harvester, ServiceRoleCap::OperatorRead]),
        surface, "fplined", 501,
    );
    let key = "fpline1:sho.deplocal.1:harvest:fixture:test:202601:g0";
    let stage = |cred: &SessionCredential| ServiceRequest {
        credential: cred.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "survey.source.harvest".into(), idempotency_key: Some(key.into()),
        args: BTreeMap::from([
            ("source_key".into(), JsonValue::string("fixture")),
            ("feed".into(), JsonValue::string("test")),
            ("endpoint".into(), JsonValue::string(ep)),
            ("terms_resolved".into(), JsonValue::Bool(true)),
        ]),
    };
    let pending = dir.join("harvester/pending_plans");
    let gym_dir = directory("gym-harvest");
    let gym = WorldId::Sim { alias: fpline_core::EpisodeAlias::new("w7kq2ma", [0, 15, 127, 255]).unwrap() };
    let mut gym_node = ServiceNode::open(ProcessRole::Daemon, &gym_dir, gym, [17; 32], None).unwrap();
    let gym_service = issue(&mut gym_node, CallerSurface::Service);
    let mut request = stage(&gym_service);
    request.idempotency_key = None;
    assert_eq!(gym_node.dispatch(request).envelope.refusal().unwrap().code(), 305);
    let mut status = stage(&gym_service);
    status.idempotency_key = None;
    status.args.clear();
    assert_eq!(gym_node.dispatch(status).envelope.refusal().unwrap().code(), 305);
    assert!(!gym_dir.join("harvester/pending_plans").exists());
    for surface in [CallerSurface::Mcp, CallerSurface::Agent] {
        let caller = issue(&mut node, surface);
        let mut request = stage(&caller);
        assert_eq!(node.dispatch(stage(&caller)).envelope.refusal().unwrap().code(), 309);
        request.args.clear();
        assert_eq!(node.dispatch(request).envelope.refusal().unwrap().code(), 309);
        let mut manual = stage(&caller);
        manual.verb = "survey.raw.register".into();
        assert_eq!(node.dispatch(manual).envelope.refusal().unwrap().code(), 309);
    }
    let service = issue(&mut node, CallerSurface::Service);
    for (bad, code) in [(key.replace(":harvest:", ":raw:"), 201), (key.replace("deplocal", "other"), 305)] {
        let mut request = stage(&service);
        request.idempotency_key = Some(bad);
        assert_eq!(node.dispatch(request).envelope.refusal().unwrap().code(), code);
    }
    assert!(!pending.exists());
    let original = node.dispatch(stage(&service));
    assert_eq!(original.exit, ExitCode::Ok, "{}", original.human);
    let data = original.envelope.data();
    assert_eq!(data["already_prepared"], JsonValue::Bool(false));
    let id = data["request_id"].as_str().unwrap();
    let plan = pending.join(format!("{id}.json"));
    let bytes = fs::read(&plan).unwrap();
    let check_replay = |node: &mut ServiceNode, caller: &SessionCredential| {
        let replay = node.dispatch(stage(caller));
        assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
        let prior = replay.envelope.data();
        assert_eq!(prior["already_prepared"], JsonValue::Bool(true));
        assert_eq!(prior["request_id"], data["request_id"]);
        assert_eq!(prior["plan_file"], data["plan_file"]);
        assert_eq!(json::parse(prior["outcome_json"].as_str().unwrap().as_bytes()).unwrap(),
            JsonValue::Object(data.clone()));
        let mut conflict = stage(caller);
        conflict.args.insert("feed".into(), JsonValue::string("different"));
        assert_eq!(node.dispatch(conflict).envelope.refusal().unwrap().code(), 560);
    };
    check_replay(&mut node, &service);
    assert_eq!(fs::read_dir(&pending).unwrap().count(), 1);
    assert!(server.requests.lock().unwrap().is_empty());
    let result = worker_at(&dir, now).output().unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(!plan.exists());
    assert_eq!(fs::read(dir.join(format!("harvester/processed_plans/{id}.json"))).unwrap(), bytes);
    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(requests.iter().filter(|(path, _)| path == "/data").count(), 1);
    drop(node);
    let mut node = daemon_at(&dir);
    let service = issue(&mut node, CallerSurface::Service);
    // A socket client retrying by request id alone also sees the archive.
    let mut unkeyed = stage(&service);
    unkeyed.idempotency_key = None;
    unkeyed.args.insert("request_id".into(), JsonValue::string(id));
    let archived = node.dispatch(unkeyed);
    assert_eq!(archived.envelope.data()["already_prepared"], JsonValue::Bool(true));
    loopback_policy::install(&dir, now, &[]);
    check_replay(&mut node, &service);
    let mcp = issue(&mut node, CallerSurface::Mcp);
    assert_eq!(node.dispatch(stage(&mcp)).envelope.refusal().unwrap().code(), 309);
    let mut fresh = stage(&service);
    fresh.idempotency_key = Some(key.replace(":g0", ":g1"));
    assert_eq!(node.dispatch(fresh).envelope.refusal().unwrap().code(), 344);
    assert_eq!(fs::read_dir(&pending).unwrap().count(), 0);
    assert_eq!(*server.requests.lock().unwrap(), requests);
}

#[test]
fn failed_stdout_keeps_the_exact_plan_and_retry_reuses_the_receipt() {
    let dir = directory("stdout");
    let server = Server::start();
    let ep = server.endpoint.as_str();
    loopback_policy::install(&dir, START, &[("fixture", "test", ep)]);
    let pending = dir.join("harvester/pending_plans");
    fs::create_dir(&pending).unwrap();
    let plan = pending.join("write.json");
    let bytes = format!(
        r#"{{"items":[{{"request_id":"write","source_key":"fixture","feed":"test","endpoint":"{ep}","terms_resolved":true,"terms_reviewed_at_unix":{START}}}]}}"#
    );
    fs::write(&plan, &bytes).unwrap();
    let failed = worker(&dir)
        .stdout(fs::File::open(&plan).unwrap())
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(5), "{failed:?}");
    assert!(String::from_utf8_lossy(&failed.stderr).contains("write harvester result"));
    assert_eq!(fs::read_to_string(&plan).unwrap(), bytes);
    let before = fs::read(dir.join("harvester/governor.chk")).unwrap();
    let retry = worker(&dir).output().unwrap();
    assert!(retry.status.success(), "{retry:?}");
    let doc = json::parse(&retry.stdout).unwrap();
    let Some(JsonValue::Array(rows)) = doc.get("reports") else {
        panic!("expected reports")
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].get("already_completed_count"),
        Some(&JsonValue::unsigned(1))
    );
    assert_eq!(
        fs::read(dir.join("harvester/governor.chk")).unwrap(),
        before
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    assert_eq!(
        fs::read_dir(dir.join("harvester/outbox")).unwrap().count(),
        1
    );
    let archived = dir.join("harvester/processed_plans/write.json");
    assert_eq!(fs::read_to_string(&archived).unwrap(), bytes);
    assert!(!plan.exists());
    let idle = worker(&dir)
        .stdout(fs::File::open(archived).unwrap())
        .output()
        .unwrap();
    assert_eq!(idle.status.code(), Some(5));
    assert!(String::from_utf8_lossy(&idle.stderr).contains("write harvester result"));
}

#[test]
fn oversized_reports_never_become_null_or_silently_archive_a_batch() {
    let source = "s".repeat(65_410);
    for plans in [1, 2] {
        let root = directory("size");
        let pending = root.join("harvester/pending_plans");
        fs::create_dir_all(&pending).unwrap();
        let n = 16 / plans;
        for plan in 0..plans {
            let rows = (plan*n..(plan+1)*n).map(|i| format!(
                r#"{{"source_key":"{source}","request_id":"id{i}","endpoint":"http://127.0.0.1/data"}}"#
            )).collect::<Vec<_>>();
            let bytes = format!(r#"{{"items":[{}]}}"#, rows.join(","));
            assert_eq!(parse_plan(bytes.as_bytes()).unwrap().1.len(), n);
            fs::write(pending.join(format!("{plan}.json")), bytes).unwrap();
        }
        let failed = worker(&root).output().unwrap();
        assert_eq!(failed.status.code(), Some(5), "{failed:?}");
        assert!(failed.stdout.is_empty());
        let err = String::from_utf8_lossy(&failed.stderr);
        assert!(
            err.contains(if plans == 1 {
                "encode harvest report"
            } else {
                "combined reports"
            }),
            "{err}"
        );
        assert_eq!(fs::read_dir(&pending).unwrap().count(), plans);
        assert_eq!(
            fs::read_dir(root.join("harvester/attempts"))
                .unwrap()
                .count(),
            16
        );
        if plans == 2 {
            for remaining in [1, 0] {
                let result = worker(&root).arg("--once").output().unwrap();
                assert_eq!(
                    result.status.code(),
                    Some(7),
                    "{}",
                    String::from_utf8_lossy(&result.stderr)
                );
                let doc = json::parse(&result.stdout).unwrap();
                let Some(JsonValue::Array(rows)) = doc.get("reports") else {
                    panic!("expected reports")
                };
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].get("refused_count"), Some(&JsonValue::unsigned(8)));
                assert_eq!(fs::read_dir(&pending).unwrap().count(), remaining);
            }
        }
    }
}
