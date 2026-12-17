//! Synthetic Keystone control with a separate grant for the exact packet.
//! Authorize, restart, submit, replay and inspect the durable bytes.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]

#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "filing_capture_plan/mod.rs"]
mod filing_capture_plan;
#[path = "filing_keystone/filings.rs"]
mod filings;
#[path = "filing_config_common/mod.rs"]
mod owner_config;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

include!("filing_keystone/setup.rs");
include!("filing_keystone/packet_fixture.rs");

mod movement {
    use super::{common, filing_capture_plan, records_common, source_common};
    include!("filing_ceiling/setup.rs");
    use fpline_envelope::{ExitCode, JsonValue, json};
    use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest};
    type Args = BTreeMap<String, JsonValue>;
    include!("filing_ceiling/packet_fixture.rs");

    pub(super) fn controls() -> (ServiceNode, Vec<String>) {
        let (s, _, screens) = movement_pair();
        (s.rig.node, screens)
    }
}

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::JsonValue as J;
use std::{
    fs,
    io::Write,
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt},
        net::UnixListener,
    },
    process::{Command, Stdio},
    time::Duration,
};

fn reader(node: &mut ServiceNode, path: &Path) {
    let uid = fpline_runtime::current_euid().unwrap();
    let cred = node.sessions_mut().issue(
        "reader",
        [
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ]
        .into_iter()
        .collect(),
        CallerSurface::Service,
        "fplined",
        uid,
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    writeln!(
        file,
        r#"{{"credential_id":"{}","token":"{}","peer_uid":{}}}"#,
        cred.credential_id, cred.token, uid
    )
    .unwrap();
}
#[test]
fn one_internal_packet_after_preview_and_restart() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = PathBuf::from("/tmp").join(format!(
        "fpl977-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let log = dir.join("packet.ndjson");
    let (rig, input, screen, expected) = registered_control();
    let mut rig = permit_and_deploy(rig, &input, &expected);
    let before = rig.node.ledger().head(ContextId::CellScr).seq;
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let credential = dir.join("reader");
    reader(&mut rig.node, &credential);
    let (mut movements, screens) = movement::controls();
    reader(&mut movements, &dir.join("movement-reader"));
    let movement_heads = movements.ledger().all_heads();
    let movement_roots = movements.cas().published_roots().clone();
    let pct = UnixListener::bind(dir.join("movements")).unwrap();
    pct.set_nonblocking(true).unwrap();
    let listener = UnixListener::bind(dir.join("initial")).unwrap();
    listener.set_nonblocking(true).unwrap();
    let resume = UnixListener::bind(dir.join("reopen")).unwrap();
    resume.set_nonblocking(true).unwrap();
    let mut ctx = ValidationContext::default();
    for (name, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(path).unwrap());
    }
    let mut child = Command::new("bash")
        .arg(root.join("tests/e2e/bd-977.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("PACKET_CLI_DIGEST", &ctx.expected_bin_digests["fpline"])
        .env("PACKET_DAEMON_DIGEST", &ctx.expected_bin_digests["fplined"])
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("PACKET_FIXTURE_DIR", &dir)
        .env("PACKET_SCREEN", &screen)
        .env("PACKET_KEY", key("pkt", &screen))
        .env("MOVEMENT_SCREEN", &screens[0])
        .env("OTHER_SCREEN", &screens[1])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    let mut restarted = false;
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("packet driver deadline");
        }
        for (socket, phase) in [
            (&pct, None),
            (&listener, Some(false)),
            (&resume, Some(true)),
        ] {
            let stream = match socket.accept() {
                Ok((stream, _)) => stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) => panic!("fixture socket failed: {e}"),
            };
            let Some(next) = phase else {
                fpline_service::handle_connection_with_timeout(
                    &mut movements,
                    stream,
                    Duration::from_secs(12),
                )
                .unwrap();
                continue;
            };
            if next && !restarted {
                assert_eq!(rig.node.ledger().all_heads(), heads);
                assert_eq!(rig.node.cas().published_roots(), &roots);
                rig = deploy(rig, &input);
                // New process sessions have independent credentials.
                reader(&mut rig.node, &dir.join("new-reader"));
                restarted = true;
            }
            assert_eq!(next, restarted);
            fpline_service::handle_connection_with_timeout(
                &mut rig.node,
                stream,
                Duration::from_secs(12),
            )
            .unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = child.wait_with_output().unwrap();
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(restored, raw);
    for (name, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        assert_eq!(
            ctx.expected_bin_digests[name],
            hash_binary_file(path).unwrap()
        );
    }
    for (key, path) in [
        ("fixtures", "tests/e2e/bd_977.py"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        (
            "joint",
            "crates/fpline-service/tests/filing_ceiling/packet_fixture.rs",
        ),
        (
            "movement_setup",
            "crates/fpline-service/tests/filing_ceiling/setup.rs",
        ),
        (
            "movement_inputs",
            "crates/fpline-service/tests/filing_ceiling/fixture.rs",
        ),
        (
            "tariff",
            "crates/fpline-service/tests/filing_ceiling/tariff.rs",
        ),
        (
            "notice",
            "crates/fpline-service/tests/filing_ceiling/notice.rs",
        ),
        (
            "filings",
            "crates/fpline-service/tests/filing_pct/sources.rs",
        ),
        ("registry", "registries/questions.toml"),
        ("stack_lock", "franken-stack.lock"),
        (
            "setup",
            "crates/fpline-service/tests/filing_keystone/setup.rs",
        ),
        (
            "sources",
            "crates/fpline-service/tests/filing_keystone/filings.rs",
        ),
        (
            "grants",
            "crates/fpline-service/tests/filing_keystone/packet_fixture.rs",
        ),
        ("carrier", "crates/fpline-service/tests/e2e_bd_977.rs"),
        ("mutation_library", "tests/e2e/bd_977.py"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    let report = validate_log_bytes(&restored, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        out.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(restarted);
    assert_eq!(movements.ledger().all_heads(), movement_heads);
    assert_eq!(movements.cas().published_roots(), &movement_roots);
    assert!(
        !movements
            .ledger()
            .batches_for(ContextId::CellScr)
            .iter()
            .flat_map(|batch| &batch.deltas)
            .any(|delta| delta.kind == "packet.ratebase")
    );
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, before + 1);
    let packets: Vec<_> = rig
        .node
        .ledger()
        .batches_for(ContextId::CellScr)
        .iter()
        .flat_map(|batch| &batch.deltas)
        .filter(|delta| delta.kind == "packet.ratebase")
        .map(|delta| delta.cas_root.unwrap())
        .collect();
    assert_eq!(packets.len(), 1);
    let mut allowed = roots;
    assert!(allowed.insert(packets[0]));
    assert_eq!(rig.node.cas().published_roots(), &allowed);
    assert_eq!(
        rig.node.cas().get_verified(packets[0]).unwrap().1,
        json::encode(&JsonValue::Object(expected)).unwrap()
    );
    let result = fpline_envelope::json::parse(&out.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(report.log_digest.as_str())
    );
    assert!(report.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        report.trace_digest.as_deref()
    );
    let expected = [
        "run.start",
        "missing.check",
        "missing.prepare",
        "unknown.check",
        "unknown.prepare",
        "empty.unchanged",
        "question.missing",
        "question.swapped",
        "question.tie",
        "pct.check",
        "pct.prepare",
        "other.check",
        "other.prepare",
        "question.no_basis",
        "keyless",
        "wrong_year.check",
        "wrong_year.prepare",
        "preview",
        "reopen",
        "prepare",
        "replay.check",
        "replay",
        "conflict.check",
        "conflict.prepare",
        "unchanged",
        "run.end",
    ];
    assert_eq!(report.counts, (24, 24, 0, 0));
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, name) in rows.iter().zip(expected) {
        for (k, v) in [("step", name), ("bead", "BD-977"), ("verdict", "PASS")] {
            assert_eq!(row.get(k).and_then(|v| v.as_str()), Some(v));
        }
    }
}
