//! BD-976. Actual CLI and daemon refusals, then an authorized service socket
//! over synthetic XML captures. No independent carrier or live data claim.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "filing_capture_plan/mod.rs"]
mod filing_capture_plan;
#[path = "legal_store/fixture.rs"]
#[allow(dead_code)]
mod legal_fixture;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
#[path = "filing_pct/sources.rs"]
mod sources;

include!("filing_pct/setup.rs");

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

fn reader(s: &mut Setup, path: &Path) {
    let uid = fpline_runtime::current_euid().unwrap();
    let cred = s.rig.node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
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
fn pct_cli_reads_replay_after_a_cold_service_restart() {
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
        "fpl976-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let log = dir.join("pct.ndjson");
    let mut s = setup(100, 112, 100, 100, EtariffRateUnit::CentsPerBarrel);
    assert_eq!(s.rates.len(), 2);
    assert_eq!(s.source_roots.len(), 11);
    assert_eq!(
        s.selected().view.arithmetic().disposition(),
        PctDisposition::AboveThreshold
    );
    let inputs = roster(&s.input);
    install_roster(&mut s, inputs.clone());
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let credential = dir.join("reader");
    reader(&mut s, &credential);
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
        .arg(root.join("tests/e2e/bd-976.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("PCT_CLI_DIGEST", &ctx.expected_bin_digests["fpline"])
        .env("PCT_DAEMON_DIGEST", &ctx.expected_bin_digests["fplined"])
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("PCT_FIXTURE_DIR", &dir)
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
            panic!("PCT driver deadline");
        }
        for (next, socket) in [(false, &listener), (true, &resume)] {
            let stream = match socket.accept() {
                Ok((stream, _)) => stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) => panic!("fixture socket failed: {e}"),
            };
            if next && !restarted {
                assert_eq!(s.rig.node.ledger().all_heads(), heads);
                assert_eq!(s.rig.node.cas().published_roots(), &roots);
                s = s.reopen();
                install_roster(&mut s, inputs.iter().rev().cloned().collect());
                // New process sessions have independent credentials.
                reader(&mut s, &dir.join("new-reader"));
                restarted = true;
            }
            assert_eq!(next, restarted);
            fpline_service::handle_connection_with_timeout(
                &mut s.rig.node,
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
        ("fixtures", "tests/e2e/bd_976.py"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("registry", "registries/questions.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("setup", "crates/fpline-service/tests/filing_pct/setup.rs"),
        (
            "sources",
            "crates/fpline-service/tests/filing_pct/sources.rs",
        ),
        ("carrier", "crates/fpline-service/tests/e2e_bd_976.rs"),
        ("mutation_library", "tests/e2e/bd_976.py"),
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
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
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
        "catalog",
        "list",
        "show",
        "no_roster",
        "vintage",
        "partial",
        "first",
        "full",
        "forged",
        "other_year",
        "reopen",
        "inspect.earlier",
        "inspect.later",
        "unrelated",
        "unchanged",
        "run.end",
    ];
    assert_eq!(report.counts, (15, 15, 0, 0));
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, name) in rows.iter().zip(expected) {
        for (k, v) in [("step", name), ("bead", "BD-976"), ("verdict", "PASS")] {
            assert_eq!(row.get(k).and_then(|v| v.as_str()), Some(v));
        }
    }
}
