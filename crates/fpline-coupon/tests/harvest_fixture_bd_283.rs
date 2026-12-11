//! BD-283: Harvest fixture hosts, 30-day reference token-bucket oracle,
//! BD-232 bootstrap capturelog fixtures, and `tests/e2e/harvest_fixture_selftest`.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use fpline_coupon::harvest_fixture::{
    EphemeralCa, ExactRat, FixtureError, LoopbackFixtureHost, ReferenceTokenBucket, Scenario,
    blake3_prefixed, parse_retry_after_secs, run_fixture_host_cli, verify_bootstrap_log,
    verify_capture_file_digest, verify_fixture_pack_digests, verify_replay_30d,
};
use fpline_coupon::oracle::{
    DEFAULT_FIXTURE_BUDGET_BYTES, OracleCaptureRecord, OracleError, OracleStore,
};
use fpline_envelope::{JsonValue, json};
use fpline_object::build_merkle_layout;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(label: &str) -> PathBuf {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("fpline-bd283-{label}-{}-{seq}", std::process::id()));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn raw_http_get(port: u16, path: &str, extra_headers: &[(&str, &str)]) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect loopback fixture host");
    let mut req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: bd283-test/1\r\n");
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("Connection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write request");
    let mut out = Vec::new();
    stream.read_to_end(&mut out).expect("read response");
    out
}

#[test]
fn scenario_parse_and_non_loopback_and_unknown_key_refusals() {
    let scenarios_dir = repo_root().join("data/fixtures/harvest/scenarios");
    let expected = [
        "access_control",
        "archive_and_ioc_one_host",
        "cease",
        "partial_and_invalid",
        "redirect_chain",
        "retry_after",
        "revocation_fence",
        "slow_inflight",
        "stale_304",
        "terms_change",
    ];
    for id in expected {
        let sc = Scenario::load_file(&scenarios_dir.join(format!("{id}.toml")))
            .unwrap_or_else(|e| panic!("scenario `{id}` failed to load: {e}"));
        assert_eq!(sc.scenario_id, id);
        assert_eq!(sc.bind_host, "127.0.0.1");
        assert!(!sc.hosts.is_empty());
    }

    // Negative: unknown key refuses
    let bad_key = r#"
schema = "fpline.harvest_scenario/1"
scenario_id = "bad"
bind_host = "127.0.0.1"
description = "unknown key"
bogus_key = "nope"
[[hosts]]
alias = "a.fixture"
host_class = "federal_bulk"
robots_txt = ""
terms_path = "/terms"
terms_body = ""
"#;
    assert!(matches!(Scenario::parse(bad_key), Err(FixtureError::UnknownKey(_))));

    // Negative: non-loopback bind_host refuses
    let bad_bind = r#"
schema = "fpline.harvest_scenario/1"
scenario_id = "bad-bind"
bind_host = "0.0.0.0"
description = "non-loopback bind"
[[hosts]]
alias = "a.fixture"
host_class = "federal_bulk"
robots_txt = ""
terms_path = "/terms"
terms_body = ""
"#;
    assert!(matches!(Scenario::parse(bad_bind), Err(FixtureError::NonLoopbackAddress(_))));

    // Negative: non-loopback redirect location refuses
    let bad_loc = r#"
schema = "fpline.harvest_scenario/1"
scenario_id = "bad-loc"
bind_host = "127.0.0.1"
description = "non-loopback redirect"
[[hosts]]
alias = "a.fixture"
host_class = "federal_bulk"
robots_txt = ""
terms_path = "/terms"
terms_body = ""
[[responses]]
host_alias = "a.fixture"
path = "/go"
ordinal = 1
status = 302
location = "https://example.com/offsite"
"#;
    assert!(matches!(Scenario::parse(bad_loc), Err(FixtureError::NonLoopbackAddress(_))));

    // Negative: protocol-relative and userinfo-spoofed redirect locations also refuse
    let proto_rel = bad_loc.replace("https://example.com/offsite", "//evil.example/offsite");
    assert!(matches!(Scenario::parse(&proto_rel), Err(FixtureError::NonLoopbackAddress(_))));
    let userinfo = bad_loc.replace("https://example.com/offsite", "http://127.0.0.1@evil.example/offsite");
    assert!(matches!(Scenario::parse(&userinfo), Err(FixtureError::NonLoopbackAddress(_))));
}

#[test]
fn response_selection_and_http_date_retry_after() {
    let sc = Scenario::load_file(&repo_root().join("data/fixtures/harvest/scenarios/retry_after.toml"))
        .expect("load retry_after");
    // BD-283 unit requirement: ordinal 3 of /oac in retry_after returns 503 with Retry-After: 120
    let r3 = sc.select_response("ebb-onehost.fixture", "/oac", 3);
    assert_eq!(r3.status, 503);
    assert!(
        r3.headers
            .iter()
            .any(|(k, v)| k == "Retry-After" && v == "120"),
        "expected Retry-After: 120 on ordinal 3 of /oac, got {:?}",
        r3.headers
    );
    // Ordinal 1 carries HTTP-date Retry-After
    let r1 = sc.select_response("ebb-onehost.fixture", "/oac", 1);
    assert_eq!(r1.status, 429);
    let date_hdr = r1
        .headers
        .iter()
        .find(|(k, _)| k == "Retry-After")
        .map(|(_, v)| v.as_str())
        .expect("Retry-After header on ordinal 1");
    // 2026-10-21T07:28:00Z = 1792567680
    assert_eq!(parse_retry_after_secs(date_hdr, 1_792_567_560).unwrap(), 120);
    assert_eq!(parse_retry_after_secs("120", 1_792_567_560).unwrap(), 120);
    assert_eq!(parse_retry_after_secs(date_hdr, 1_792_568_000).unwrap(), 0);
    assert!(parse_retry_after_secs("not-a-date", 0).is_err());
}

#[test]
fn ca_ephemeral_creates_outside_repo_and_deletes_on_drop() {
    let root = repo_root();
    // Negative control (INV-SUB-33): attempting to place ephemeral CA inside repo must refuse.
    assert!(
        EphemeralCa::generate_in_base_outside_repo(&root, &root).is_err(),
        "ephemeral CA inside repo must be refused (INV-SUB-33)"
    );
    let (ca_dir, ca_key, ca_cert) = {
        let ca = EphemeralCa::generate_outside_repo(&root).expect("generate ephemeral CA");
        let canon_repo = fs::canonicalize(&root).unwrap();
        let canon_ca = fs::canonicalize(ca.dir()).unwrap();
        assert!(!canon_ca.starts_with(&canon_repo), "CA must never live under repo (INV-SUB-33)");
        assert!(ca.ca_cert_path().exists());
        assert!(ca.ca_key_path().exists());
        assert!(ca.leaf_cert_path().exists());
        assert!(ca.leaf_key_path().exists());
        (
            ca.dir().to_path_buf(),
            ca.ca_key_path().to_path_buf(),
            ca.ca_cert_path().to_path_buf(),
        )
    };
    assert!(!ca_key.exists(), "CA key must be absent after shutdown");
    assert!(!ca_cert.exists(), "CA cert must be absent after shutdown");
    assert!(!ca_dir.exists(), "ephemeral CA dir must be removed on Drop");
}

#[test]
fn record_completeness_determinism_and_host_alias_isolation() {
    let root = repo_root();
    let sc_retry = Scenario::load_file(&root.join("data/fixtures/harvest/scenarios/retry_after.toml")).unwrap();
    let dir = scratch("det");

    // Two independent runs with the identical scenario & request sequence -> byte-identical responses & records
    let mut run_outputs = Vec::new();
    let mut record_bytes = Vec::new();
    for run_idx in 0..2 {
        let rec_path = dir.join(format!("run{run_idx}.ndjson"));
        let mut host = LoopbackFixtureHost::bind(sc_retry.clone(), 0, rec_path.clone()).unwrap();
        let port = host.local_addr().unwrap().port();
        let srv = thread::spawn(move || host.serve_n(5).unwrap());

        let mut resps = Vec::new();
        resps.push(raw_http_get(port, "/robots.txt", &[]));
        resps.push(raw_http_get(port, "/terms", &[]));
        resps.push(raw_http_get(port, "/oac", &[("If-None-Match", "\"v1\"")]));
        resps.push(raw_http_get(port, "/oac", &[]));
        resps.push(raw_http_get(port, "/oac", &[]));
        let recs = srv.join().unwrap();
        assert_eq!(recs.len(), 5, "every request must appear exactly once in request record");
        assert_eq!(recs[4].status, 503);
        assert_eq!(recs[4].ordinal, 3);
        run_outputs.push(resps);
        record_bytes.push(fs::read(&rec_path).unwrap());
    }
    assert_eq!(run_outputs[0], run_outputs[1], "two runs must return byte-identical responses");
    assert_eq!(record_bytes[0], record_bytes[1], "two runs must emit byte-identical request records");

    // Host-alias isolation: traffic to alt-host.fixture must not perturb federal-bulk.fixture
    let sc_redir = Scenario::load_file(&root.join("data/fixtures/harvest/scenarios/redirect_chain.toml")).unwrap();
    let rec_a = dir.join("iso_a.ndjson");
    let rec_b = dir.join("iso_b.ndjson");

    let mut h_a = LoopbackFixtureHost::bind(sc_redir.clone(), 0, rec_a).unwrap();
    let pa = h_a.local_addr().unwrap().port();
    let sa = thread::spawn(move || h_a.serve_n(2).unwrap());
    let ra1 = raw_http_get(pa, "/allowed/start", &[("X-Fixture-Host", "federal-bulk.fixture")]);
    let ra2 = raw_http_get(pa, "/allowed/final", &[("X-Fixture-Host", "federal-bulk.fixture")]);
    sa.join().unwrap();

    let mut h_b = LoopbackFixtureHost::bind(sc_redir, 0, rec_b).unwrap();
    let pb = h_b.local_addr().unwrap().port();
    let sb = thread::spawn(move || h_b.serve_n(4).unwrap());
    let _other1 = raw_http_get(pb, "/cross-host", &[("X-Fixture-Host", "alt-host.fixture")]);
    let rb1 = raw_http_get(pb, "/allowed/start", &[("X-Fixture-Host", "federal-bulk.fixture")]);
    let _other2 = raw_http_get(pb, "/robots.txt", &[("X-Fixture-Host", "alt-host.fixture")]);
    let rb2 = raw_http_get(pb, "/allowed/final", &[("X-Fixture-Host", "federal-bulk.fixture")]);
    sb.join().unwrap();

    assert_eq!(ra1, rb1, "interleaved traffic to another host alias must not change responses");
    assert_eq!(ra2, rb2, "interleaved traffic to another host alias must not change responses");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reference_token_bucket_soundness_property_and_30d_replay() {
    // Property test: across 200 deterministic splitmix64 schedules and 3 host-class (r_h, b_h) specs,
    // admitted count in ANY window [t1, t2] never exceeds b_h + r_h * (t2 - t1).
    let mut state: u64 = 0x2026_1211_cafe_babe;
    let mut next_u64 = || -> u64 {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    for &(r_num, r_den, burst) in &[(1_i128, 2_i128, 2_i128), (1, 10, 3), (3, 4, 5)] {
        for _ in 0..60 {
            let mut bucket = ReferenceTokenBucket::new(r_num, r_den, burst);
            let mut t_ms: i64 = 0;
            let mut admitted_times = Vec::new();
            for _ in 0..40 {
                t_ms += (next_u64() % 4_500) as i64;
                let (ok, _, _) = bucket.try_take(t_ms);
                if ok {
                    admitted_times.push(t_ms);
                }
            }
            for i in 0..admitted_times.len() {
                for j in i..admitted_times.len() {
                    let count = (j - i + 1) as i128;
                    let dt_ms = (admitted_times[j] - admitted_times[i]) as i128;
                    // Exact check: count <= burst + (r_num / r_den) * (dt_ms / 1000)
                    let bound = ExactRat::from_int(burst)
                        .add(ExactRat::new(r_num, r_den).mul(ExactRat::new(dt_ms, 1000)));
                    assert!(
                        ExactRat::from_int(count).le(bound),
                        "token bucket exceeded b_h + r_h*dt: count={count} bound={}/{} dt_ms={dt_ms}",
                        bound.num,
                        bound.den
                    );
                }
            }
        }
    }

    // Golden 30-day replay corpus verification
    let replay_dir = repo_root().join("data/fixtures/harvest/replay-30d");
    let res = verify_replay_30d(&replay_dir).expect("30-day replay must match recorded trajectory exactly");
    assert_eq!(res.over_budget, 0, "30-day replay must have 0 over-budget requests");
    assert_eq!(res.total_requests, 210);
    assert_eq!(res.admitted, 193);
    assert_eq!(res.refused_policy_or_cooldown, 17);
    assert_eq!(res.coverage_advances, 192);
}

#[test]
fn bootstrap_fixtures_and_pack_digests_and_oracle_tamper_controls() {
    let root = repo_root();
    let boot_dir = root.join("data/fixtures/harvest/bootstrap");
    let obj_dir = boot_dir.join("objects");
    let manifest_raw = fs::read(boot_dir.join("manifest.json")).expect("read bootstrap manifest");
    let manifest_v = json::parse(&manifest_raw).expect("parse bootstrap manifest");
    let JsonValue::Array(fixtures) = manifest_v.get("fixtures").expect("fixtures array") else {
        panic!("fixtures must be array");
    };
    assert_eq!(fixtures.len(), 10, "expected all 10 BD-283/PR2 bootstrap fixtures");

    for item in fixtures {
        let fid = item.get("fixture_id").and_then(JsonValue::as_str).unwrap();
        let expected_dec = item.get("expected_decision").and_then(JsonValue::as_str).unwrap();
        let path = boot_dir.join(format!("{fid}.ndjson"));
        let outcome = verify_bootstrap_log(&path, &obj_dir);
        if expected_dec == "accepted" {
            let rep = outcome.unwrap_or_else(|e| panic!("fixture `{fid}` expected accepted, got {e}"));
            assert!(rep.entries > 0);
            if fid == "cooldown_residual_budget" {
                assert!(rep.final_cooldown_until.is_some());
                assert_eq!(rep.final_budget_after, Some(47));
            }
        } else {
            let exp_seq = match item.get("expected_fail_seq") {
                Some(JsonValue::Number(s)) => s.parse::<u64>().unwrap(),
                other => panic!("missing expected_fail_seq for {fid}: {other:?}"),
            };
            let exp_code = item.get("expected_error_code").and_then(JsonValue::as_str).unwrap();
            match outcome {
                Err(FixtureError::BootstrapVerify { seq, code, .. }) => {
                    assert_eq!(seq, exp_seq, "fixture `{fid}` failed at wrong seq");
                    assert_eq!(code, exp_code, "fixture `{fid}` failed with wrong code");
                }
                other => panic!("fixture `{fid}` expected BootstrapVerify refusal, got {other:?}"),
            }
        }
    }

    // Master manifest & capture-record digest verification
    let summary = verify_fixture_pack_digests(&root).expect("all BD-283 fixture pack digests must match");
    assert_eq!(summary.scenarios_verified, 10);
    assert_eq!(summary.bootstrap_verified, 10);
    assert_eq!(
        summary.pending_independent_review, 21,
        "all 21 capture records must honestly remain pending_independent_review until a distinct reviewer signs them"
    );

    // Negative control: edited fixture fails capture-record verifier AND OracleStore::verify
    let dir = scratch("tamper");
    let fake_repo = dir.join("repo");
    fs::create_dir_all(fake_repo.join("data/fixtures/harvest/scenarios")).unwrap();
    let orig_bytes = fs::read(root.join("data/fixtures/harvest/scenarios/cease.toml")).unwrap();
    let mut edited = orig_bytes.clone();
    edited.push(b'\n');
    fs::write(fake_repo.join("data/fixtures/harvest/scenarios/cease.toml"), &edited).unwrap();
    let cap_src = root.join("data/fixtures/harvest/scenarios/cease.capture.json");
    let cap_dst = fake_repo.join("data/fixtures/harvest/scenarios/cease.capture.json");
    fs::copy(&cap_src, &cap_dst).unwrap();
    assert!(
        matches!(verify_capture_file_digest(&fake_repo, &cap_dst), Err(FixtureError::DigestMismatch { .. })),
        "1-byte edit to scenario fixture must fail capture-record verification"
    );

    // Negative control via BD-041 compiled OracleStore: reviewer == captured_by refuses; valid distinct reviewer pins and verifies!
    let mut store = OracleStore::open(&dir.join("oracles"), DEFAULT_FIXTURE_BUDGET_BYTES)
        .expect("open OracleStore");
    let merkle_root = *build_merkle_layout(&orig_bytes).root.as_bytes();
    let self_rev = OracleCaptureRecord {
        oracle_id: "BD-283-SCENARIO-cease".into(),
        version: 1,
        source: "synthetic:loopback-fixture:cease.toml".into(),
        retrieved_at: "2026-12-11T00:00:00Z".into(),
        publisher_version: "bd-283-fixture-pack/1".into(),
        licence: "synthetic-test-fixture-cc0".into(),
        inputs_digest: merkle_root,
        outputs_digest: merkle_root,
        command: "python3 -I generate_bd283_fixtures.py --seed 20261211".into(),
        captured_by: "agy-build-1".into(),
        reviewer: "agy-build-1".into(),
        cohort_ids: vec![],
        cfr_edition: None,
        regulation_derived: false,
        bead_ref: Some("BD-283".into()),
        erratum_reason: None,
        tombstoned_by_version: None,
        payload_bytes: orig_bytes.len() as u64,
    };
    assert!(
        matches!(
            store.pin_oracle(self_rev.clone(), &orig_bytes, &orig_bytes),
            Err(OracleError::SelfReviewed { .. })
        ),
        "OracleStore must refuse self-reviewed fixture capture record"
    );
    let mut peer_rev = self_rev;
    peer_rev.reviewer = "codex-build-1".into();
    assert!(
        matches!(
            store.pin_oracle(peer_rev.clone(), &edited, &orig_bytes),
            Err(OracleError::TamperedPayload { .. })
        ),
        "OracleStore must refuse tampered bytes whose Merkle digest disagrees with capture record"
    );
    let pinned = store
        .pin_oracle(peer_rev, &orig_bytes, &orig_bytes)
        .expect("pin distinct-reviewer oracle");
    let verified = store
        .verify_and_read("BD-283-SCENARIO-cease", 1)
        .expect("verify pinned oracle");
    assert_eq!(verified.record.inputs_digest, pinned.inputs_digest);
    assert_eq!(blake3_prefixed(&verified.inputs), blake3_prefixed(&orig_bytes));
    let _ = fs::remove_dir_all(&dir);
}

/// Compiled `fixture-host` dev probe invoked by `tests/e2e/harvest_fixture_selftest`.
#[test]
#[ignore = "compiled fixture-host probe invoked by tests/e2e/harvest_fixture_selftest"]
fn bd283_fixture_host_probe() {
    let raw = std::env::var("FPLINE_BD283_PROBE_ARGS")
        .expect("FPLINE_BD283_PROBE_ARGS must be set by harness");
    let args: Vec<String> = raw
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let code = run_fixture_host_cli(&args).expect("fixture-host probe failed");
    assert_eq!(code, 0);
}

#[test]
fn e2e_bd_283_harvest_fixture_selftest() {
    let root = repo_root();
    let dir = scratch("e2e");
    let log_out = dir.join("bd283.testlog.ndjson");
    let exe = std::env::current_exe().expect("current test binary");
    let out = Command::new("bash")
        .arg(root.join("tests/e2e/harvest_fixture_selftest"))
        .current_dir(&root)
        .env("FIXTURE_HOST_PROBE_BIN", &exe)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .output()
        .expect("run tests/e2e/harvest_fixture_selftest");
    assert!(
        out.status.success(),
        "harvest_fixture_selftest failed (exit {:?}):\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let log_bytes = fs::read(&log_out).expect("testlog file written");
    assert!(!log_bytes.is_empty());
    let mut step_ids = BTreeMap::new();
    for line in String::from_utf8_lossy(&log_bytes).lines() {
        let v = json::parse(line.as_bytes()).expect("valid NDJSON line");
        if let Some(sid) = v.get("step").and_then(JsonValue::as_str) {
            *step_ids.entry(sid.to_owned()).or_insert(0usize) += 1;
        }
    }
    assert!(step_ids.contains_key("run.start"));
    assert!(step_ids.contains_key("corpus.reference_replay"));
    assert!(step_ids.contains_key("isolation.check"));
    assert!(step_ids.contains_key("run.end"));
    assert!(step_ids.contains_key("host.retry_after.serve"));
    assert!(step_ids.contains_key("bootstrap.verify.truncated_tail"));
    let _ = fs::remove_dir_all(&dir);
}
