//! Scheduling, cache and budget regressions use the production loopback transport.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]
mod loopback_policy;

use fpline_harvest::{
    TERMS_REVIEW_SECONDS,
    governor::{HostClass, HostConfig},
};
use fpline_service::harvester::{
    HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport,
    parse_plan,
};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::{Path, PathBuf},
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
        START,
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
