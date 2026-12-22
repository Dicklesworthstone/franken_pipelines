#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! M0 Trench rehearsal on two storage models. The Rust producer checks the
//! durable objects and restores its own log. The Python reader independently
//! checks the schedule, source pins, BDF-004 rows and result denominators.

#[path = "bd031/cases.rs"]
mod cases;
#[path = "bd031/evidence.rs"]
mod evidence;
#[path = "rule9/faults.rs"]
mod faults;
#[path = "bd031/repairs.rs"]
mod repairs;

use fpline_core::{Digest, hash::hash};
use fpline_coupon::{
    mutation::FaultLibrary,
    testlog::{RunnerManifest, TestLog, ValidationContext, format_elapsed_ms, validate_log_bytes},
};
use fpline_formats::testlog::decode;
use fpline_ledger::{ContextId, LedgerStore};
use fpline_object::CasStore;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::{Instant, SystemTime},
};

const SCRIPT: &str = "tests/e2e/bd-031-spine-faults.sh";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}

fn digest(d: Digest) -> String {
    format!("blake3:{d}")
}

fn required(key: &str) -> String {
    env::var(key).expect(key)
}

fn scratch(label: &str) -> PathBuf {
    let base = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let ns = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = base.join(format!("bd031-{label}-{}-{ns}", std::process::id()));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-031-spine-faults.sh"]
fn bd031_probe_emit_e2e_log() {
    let start = Instant::now();
    let out = PathBuf::from(required("FPLINE_BD031_LOG_PATH"));
    let storage = PathBuf::from(required("FPLINE_BD031_STORE"));
    let revision = required("FPLINE_BD031_REVISION");
    let ts = required("FPLINE_BD031_TS");
    let run_id = required("FPLINE_BD031_RUN_ID");
    let lane = required("FPLINE_BD031_LANE");
    let work = scratch("model");
    fs::create_dir(&storage).expect("fresh evidence store");
    let mut cas = CasStore::open(&storage).unwrap();
    let ledger = LedgerStore::open(work.join("observer"), "bd031-private").unwrap();
    let before = ledger.head(ContextId::CellGate);
    let library = faults::registered("BD-031").unwrap();
    let lock = hash(include_bytes!("../../../franken-stack.lock"));
    let mut pins = evidence::Pins::from([
        ("commit".into(), digest(hash(revision.as_bytes()))),
        ("stack_lock".into(), digest(lock)),
        (
            "registry".into(),
            digest(hash(include_bytes!("../../../registries/refusals.toml"))),
        ),
        ("posting".into(), digest(hash(cases::POSTING.as_bytes()))),
        (
            "fixtures".into(),
            digest(hash(evidence::SCHEDULE.as_bytes())),
        ),
        (
            "lab_library".into(),
            fpline_lab::reference_fault_library_digest(),
        ),
        ("mutation_library".into(), digest(library.library_digest())),
        (
            "driver".into(),
            digest(hash(include_bytes!("../../../tests/e2e/bd_031.py"))),
        ),
        (
            "probe".into(),
            digest(hash(include_bytes!("e2e_bd_031.rs"))),
        ),
        (
            "cases".into(),
            digest(hash(include_bytes!("bd031/cases.rs"))),
        ),
        (
            "evidence".into(),
            digest(hash(include_bytes!("bd031/evidence.rs"))),
        ),
        (
            "repairs".into(),
            digest(hash(include_bytes!("bd031/repairs.rs"))),
        ),
        (
            "catalog".into(),
            digest(hash(include_bytes!("rule9/faults.rs"))),
        ),
        (
            "runner_manifest".into(),
            digest(ledger.backend_manifest_digest()),
        ),
    ]);
    #[cfg(unix)]
    pins.insert(
        "runner_device".into(),
        digest(hash(
            &ledger.verified_backend_device().unwrap().to_le_bytes(),
        )),
    );
    let schedule = evidence::schedule(&mut pins);
    let runner = RunnerManifest {
        operator: required("FPLINE_BD031_OPERATOR"),
        model_family: required("FPLINE_BD031_MODEL_FAMILY"),
        odr: required("FPLINE_BD031_ODR"),
    };
    let mut log = TestLog::start(
        &ts,
        &run_id,
        "BD-031",
        pins.clone(),
        &lane,
        &lane,
        "m0",
        &digest(hash(include_bytes!("../schema/testlog-1.json"))),
        &runner,
        Some(0),
    )
    .unwrap();
    let run = evidence::Run {
        ts: &ts,
        revision: &revision,
        lock,
        work: &work,
        schedule: &schedule,
    };
    let mut counts = Vec::new();
    let mut ctx = ValidationContext {
        fault_library: Some(&library),
        expected_inputs: pins,
        ..ValidationContext::default()
    };
    let mut failures = evidence::Failures::default();
    for os in ["linux", "macos"] {
        let n = run.mode(&mut log, &mut cas, os, &mut failures);
        ctx.require_fault_steps
            .extend((0..n).map(|seed| format!("fault.{os}.{seed:04}")));
        counts.push(n);
    }
    let rewrites = run.damage(&mut log, &mut cas);
    ctx.require_fault_steps
        .insert("fault.ledger_flush_error".into());
    let unchanged = ledger.head(ContextId::CellGate) == before;
    let elapsed = format_elapsed_ms(start.elapsed());
    let (bytes, receipt) = log
        .finish(&ts, Some(&elapsed), None, SCRIPT, &mut cas, &ctx)
        .unwrap();
    drop(cas);
    let restored =
        CasStore::inspect_existing(&storage, |store| receipt.restore_verified(store, &ctx))
            .unwrap()
            .unwrap();
    assert_eq!(restored, bytes);
    let report = validate_log_bytes(&bytes, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert_eq!(receipt.raw_log_digest, digest(hash(&bytes)));
    assert_eq!(receipt.log_digest, report.cas_root);
    let records = decode(&bytes).unwrap();
    let verdict = records
        .last()
        .unwrap()
        .get("verdict")
        .unwrap()
        .as_str()
        .unwrap();
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&out)
        .unwrap();
    file.write_all(&bytes).unwrap();
    file.sync_all().unwrap();
    assert_eq!(counts, [1000, 1000]);
    assert_eq!(
        (failures.divergences, failures.duplicates, failures.leaks),
        (0, 0, 0)
    );
    assert_eq!(report.counts, (2006, 2006, 0, 0));
    assert_eq!(records.len(), 2008);
    assert_eq!(rewrites, 0);
    assert!(unchanged && receipt.crash_pack.is_none());
    assert_eq!(verdict, "PASS");
    println!(
        concat!(
            "FPLINE_BD031_SUMMARY:{{\"seeds_per_mode\":{},\"modes\":{},",
            "\"divergences\":{},\"duplicate_applies\":{},\"obligation_leaks\":{},",
            "\"source_rewrites\":{},\"cell_gate_unchanged\":{},\"rust_validator_ok\":{},",
            "\"support_status\":\"candidate_only_unsupported\",\"log_digest\":\"{}\",",
            "\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"validator_report\":\"{}\",",
            "\"records\":{},\"verdict\":\"{}\"}}"
        ),
        counts[0],
        counts.len(),
        failures.divergences,
        failures.duplicates,
        failures.leaks,
        rewrites,
        unchanged,
        report.valid,
        receipt.log_digest,
        receipt.raw_log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest,
        records.len(),
        verdict
    );
}

#[test]
fn e2e_bd_031_spine_faults_matrix() {
    let work = scratch("wrapper");
    let log = work.join("bd-031-spine-faults.ndjson");
    let result = Command::new("bash")
        .arg(repo_root().join(SCRIPT))
        .arg(&log)
        .env("FPLINE_BD031_PROBE_BIN", env::current_exe().unwrap())
        .output()
        .expect("BD-031 rehearsal");
    assert!(
        result.status.success(),
        "BD-031 in {} ({:?})\n{}\n{}",
        work.display(),
        result.status.code(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(log.is_file());
    assert!(work.join("bd-031-spine-faults.ndjson.cas").is_dir());
    println!("{}", String::from_utf8_lossy(&result.stdout));
}
