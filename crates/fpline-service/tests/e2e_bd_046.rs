#![forbid(unsafe_code)]

//! E2E Cargo integration test wrapper for `tests/e2e/fplined_doctor_repair` (`BD-046`).
//!
//! Spawns the real compiled `fplined` binary (auto-discovering sibling executable `fpline` or
//! honoring `FPLINE_BIN` / `FPLINE_REQUIRE_CLI_BIN=1`), runs the doctor/repair, cross-role,
//! same-UID credential isolation, cut-pinned `log.show` pagination, F1 public snapshot export,
//! and daemon-down exit-4 checks, and verifies the emitted `FMT-TESTLOG-1` NDJSON records.

use fpline_core::hash::{Digest, Hasher, hash};
use fpline_coupon::mutation::{LibraryRegistry, MutationLibrary, RegisteredLibrary, pr3_consumer_extension_entries};
use fpline_formats::testlog::{Value, parse_source_json};
use fpline_object::CasStore;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

fn file_digest(path: &Path) -> Digest {
    let mut file = std::fs::File::open(path).unwrap();
    let mut hasher = Hasher::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = file.read(&mut buffer).unwrap();
        if n == 0 {
            return hasher.finalize();
        }
        hasher.update(&buffer[..n]);
    }
}

// Register the consumer entries before starting either the daemon or a trial.
// Pin the actual service executable, verb registry and fault-producing driver.
fn register_faults(root: &Path, binary: &Path, log: &Path) -> RegisteredLibrary {
    let fixture = file_digest(&root.join("tests/e2e/fplined_doctor_repair.py"));
    let entries = pr3_consumer_extension_entries(fixture)
        .into_iter()
        .filter(|entry| entry.owner_bead == "BD-046")
        .collect();
    let library = MutationLibrary::build(
        "bd046-service-ledger-v1",
        file_digest(binary),
        file_digest(&root.join("registries/verbs.toml")),
        entries,
    )
    .unwrap();
    let mut cas = CasStore::open(log.with_extension("faults.cas")).unwrap();
    let registered = LibraryRegistry::new().register_in_cas(&mut cas, library).unwrap();
    assert_eq!(registered.entry_count, 2);
    registered
}

#[cfg(unix)]
#[test]
fn early_process_exit_publishes_failed_start_and_matching_replay_pack() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/fplined_doctor_repair");
    let log = std::env::temp_dir().join(format!("fpline_bd046_start_{}.ndjson", std::process::id()));
    let output = Command::new("bash")
        .arg(script)
        .arg(&log)
        .env("FPLINED_BIN", "/usr/bin/false")
        .env_remove("FPLINE_BIN")
        .env_remove("FPLINE_REQUIRE_CLI_BIN")
        .output()
        .expect("run startup failure case");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let raw = std::fs::read(&log).expect("published failure log");
    let records: Vec<_> = raw
        .split(|&b| b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse_source_json(line).unwrap())
        .collect();
    assert_eq!(records.len(), 3);
    for (record, (step, verdict)) in records.iter().zip([
        ("run.start", "PASS"),
        ("daemon.start_daemon", "FAIL"),
        ("run.end", "FAIL"),
    ]) {
        assert_eq!(record.get("step").unwrap().as_str(), Some(step));
        assert_eq!(record.get("verdict").unwrap().as_str(), Some(verdict));
    }
    let end = &records[2];
    let run = end.get("run_id").unwrap().as_str().unwrap();
    let pack = std::fs::read(format!("{}.{run}.crash_pack.json", log.display())).unwrap();
    let digest = format!("blake3:{}", hash(&pack).to_hex());
    assert_eq!(end.get("crash_pack").unwrap().as_str(), Some(digest.as_str()));
}

#[test]
fn e2e_bd_046_fplined_doctor_repair() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/fplined_doctor_repair");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd046_{}.ndjson", std::process::id()));
    let registered = register_faults(repo_root, &fplined_bin, &out_log);

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin)
        .env("FPLINE_BD046_FAULTS", registered.library.to_v10_json())
        .env("FPLINE_BD046_CAS", registered.cas_root.to_hex())
        .env("FPLINE_EXPECT_M0", if cfg!(feature = "m0") { "1" } else { "0" });

    if std::env::var_os("FPLINE_BIN").is_none()
        && let Some(sibling) = fplined_bin
            .ancestors()
            .skip(1)
            .take(6)
            .map(|d| d.join("fpline"))
            .find(|cand| {
                cand.is_file() && {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        cand.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
                    }
                    #[cfg(not(unix))]
                    {
                        true
                    }
                }
            })
    {
        cmd.env("FPLINE_BIN", sibling);
    }

    let output = cmd.output().expect("execute tests/e2e/fplined_doctor_repair");
    assert!(
        output.status.success(),
        "fplined_doctor_repair failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-046 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout summary missing log digest {digest}: {stdout}"
    );
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 18, "expected >= 18 BD-046 testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let records: Vec<_> = lines.iter().map(|line| parse_source_json(line).unwrap()).collect();
    let step = |name: &str| {
        let mut matches = records.iter().filter(|r| r.get("step").and_then(Value::as_str) == Some(name));
        let record = matches.next().unwrap_or_else(|| panic!("missing {name}"));
        assert!(matches.next().is_none(), "duplicate {name}");
        assert_eq!(record.get("verdict").and_then(Value::as_str), Some("PASS"), "{name}");
        record
    };
    step("daemon.peer_deadline");
    let pins = step("run.start").get("inputs").unwrap();
    let library = Value::string(registered.library.digest_prefixed());
    assert_eq!(pins.get("mutation_library"), Some(&library));
    for (pin, digest) in [
        ("mutation_cas", registered.cas_root),
        ("bin:fplined", registered.library.candidate_digest),
        ("registry", registered.library.registry_digest),
        ("repair_fixture", registered.library.get("torn_tail").unwrap().fixture_digest),
    ] {
        assert_eq!(pins.get(pin), Some(&Value::string(format!("blake3:{}", digest.to_hex()))));
    }
    for (name, class, control) in [
        ("fault.tear_tail", "torn_tail", "f2a_quarantine"),
        ("fault.corrupt_committed", "corrupt_range_b", "publication_stop"),
    ] {
        let row = step(name);
        assert_eq!(row.get("decision").and_then(Value::as_str), Some("caught"));
        let fault = row.get("fault").unwrap();
        assert_eq!(fault.get("class").and_then(Value::as_str), Some(class));
        assert_eq!(fault.get("control").and_then(Value::as_str), Some(control));
        assert_eq!(fault.get("library"), Some(&library));
        assert_eq!(fault.get("trial"), Some(&Value::unsigned(0)));
        let inputs = row.get("inputs").unwrap();
        assert_eq!(inputs.get("backend_manifest"), step("daemon.doctor").get("inputs").unwrap().get("backend_manifest"));
        assert_ne!(inputs.get("source_segment"), inputs.get("damaged_segment"));
    }
    step("daemon.repair_retained");
    step("daemon.repair_replay");
    step("daemon.snapshot_auto");
    step("daemon.page_restart");
    let question = step("daemon.question_cut");
    if stdout.contains("\"client_transport\":\"fpline-cli\"") {
        let first = step("daemon.page1").get("exec").unwrap();
        let second = step("daemon.page2").get("exec").unwrap();
        let page_cut = first.get("anchor_after").and_then(Value::as_str).unwrap();
        assert_ne!(second.get("anchor_before").and_then(Value::as_str).unwrap(), page_cut);
        assert_eq!(second.get("anchor_after").and_then(Value::as_str), Some(page_cut));
        let execution = question.get("exec").unwrap();
        assert_eq!(execution.get("exit"), Some(&Value::unsigned(0)));
        assert_eq!(execution.get("anchor_before"), second.get("anchor_before"));
        assert_eq!(execution.get("anchor_after").and_then(Value::as_str), Some(page_cut));
        assert!(!raw.windows(b"cur_fpline-page1.".len()).any(|w| w == b"cur_fpline-page1."));
        step("daemon.fix_revision");
        let refused = step("daemon.fix_refusal");
        assert_eq!(refused.get("refusal").unwrap().get("code").and_then(Value::as_str), Some("FPLINE-REF-221"));
        let original = refused.get("exec").unwrap();
        assert_eq!(original.get("exit"), Some(&Value::unsigned(3)));
        let pinned = original.get("anchor_after").and_then(Value::as_str).unwrap();
        let human = step("daemon.fix_human").get("exec").unwrap();
        assert_eq!(human.get("exit"), Some(&Value::unsigned(3)));
        assert_eq!(human.get("envelope_digest"), original.get("envelope_digest"));
        let advanced = step("daemon.fix_advance").get("exec").unwrap().get("anchor_after").and_then(Value::as_str).unwrap();
        assert_ne!(advanced, pinned);
        let retry = step("daemon.fix_retry").get("exec").unwrap();
        assert_eq!(retry.get("exit"), Some(&Value::unsigned(0)));
        assert_eq!(retry.get("anchor_before").and_then(Value::as_str), Some(advanced));
        assert_eq!(retry.get("anchor_after").and_then(Value::as_str), Some(pinned));
        let export = step("daemon.snapshot_export").get("exec").unwrap();
        let cut = export.get("anchor_after").and_then(Value::as_str).expect("warm export cut");
        for (name, exit) in [
            ("daemon.daemon_down.public", 0), ("daemon.daemon_down", 4),
            ("daemon.daemon_down.other_cut", 4), ("daemon.daemon_down.latest", 4),
            ("daemon.daemon_down.write", 4),
        ] {
            let record = step(name);
            let exec = record.get("exec").unwrap();
            assert_eq!(exec.get("bin").and_then(Value::as_str), Some("fpline"));
            assert_eq!(exec.get("exit"), Some(&Value::unsigned(exit)), "{name}");
            assert_eq!(exec.get("anchor_before").and_then(Value::as_str), Some(cut));
            if exit == 0 {
                assert_eq!(exec.get("anchor_after").and_then(Value::as_str), Some(cut));
                assert_eq!(exec.get("envelope_event").and_then(Value::as_str), Some("result"));
            } else {
                assert_eq!(exec.get("envelope_event").and_then(Value::as_str), Some("refusal"));
                assert_eq!(record.get("refusal").unwrap().get("code").and_then(Value::as_str), Some("FPLINE-REF-542"));
            }
        }
        assert!(!raw.windows(b"fpline1:".len()).any(|w| w == b"fpline1:"), "raw key in testlog");
    }
    let _ = std::fs::remove_file(&out_log);
}
