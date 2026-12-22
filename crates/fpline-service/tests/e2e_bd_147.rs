//! Local scorer-host acceptance for BD-147. No integrated gate receipt.
#![forbid(unsafe_code)]
#[path = "gym_world/campaign.rs"]
mod campaign;
#[path = "gym_world/controls.rs"]
mod controls;
#[path = "../../fpline-coupon/tests/rule9/faults.rs"]
mod faults;
#[path = "gym_world/station.rs"]
mod station;

use fpline_core::{Digest, hash::hash};
use fpline_coupon::{
    mutation::FaultLibrary,
    testlog::{
        RunnerManifest, Seed, StepInput, TestLog, TypedValue as V, ValidationContext,
        format_elapsed_ms, validate_log_bytes,
    },
};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::{Instant, SystemTime},
};

const SCRIPT: &str = "tests/e2e/bd_147.sh";
const GATE: &str = "GATE-GYM-RESUME-01";
type Pins = BTreeMap<String, String>;

fn scratch(label: &str) -> PathBuf {
    let base = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let ns = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = base.join(format!("bd147-{label}-{}-{ns}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}
fn required(name: &str) -> String {
    env::var(format!("FPLINE_BD147_{name}")).expect(name)
}
fn digest(value: Digest) -> String {
    format!("blake3:{value}")
}

fn inputs(library: &impl FaultLibrary) -> Pins {
    Pins::from([
        (
            "commit".into(),
            digest(hash(required("REVISION").as_bytes())),
        ),
        ("mutation_library".into(), digest(library.library_digest())),
        (
            "registry".into(),
            digest(hash(include_bytes!("../../../registries/refusals.toml"))),
        ),
        (
            "gates".into(),
            digest(hash(include_bytes!("../../../registries/gates.toml"))),
        ),
        (
            "stack_lock".into(),
            digest(hash(include_bytes!("../../../franken-stack.lock"))),
        ),
        (
            "fixtures".into(),
            digest(hash(include_bytes!(
                "../../../fixtures/gym/world/discovery.tsv"
            ))),
        ),
        (
            "reference".into(),
            digest(hash(include_bytes!("../../../tests/e2e/bd_147_golden.py"))),
        ),
        (
            "catalog".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-coupon/tests/rule9/faults.rs"
            ))),
        ),
        (
            "probe".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-service/tests/e2e_bd_147.rs"
            ))),
        ),
        (
            "driver".into(),
            digest(hash(include_bytes!("../../../tests/e2e/bd_147.py"))),
        ),
        (
            "script".into(),
            digest(hash(include_bytes!("../../../tests/e2e/bd_147.sh"))),
        ),
        (
            "harness".into(),
            digest(hash(include_bytes!("../../../tests/e2e/testlog_v1.py"))),
        ),
        (
            "oracle_cas".into(),
            digest(hash(include_bytes!("../../../tests/e2e/bd_031.py"))),
        ),
        (
            "lab".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-lab/src/runner.rs"
            ))),
        ),
        (
            "storage".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-service/src/gym_storage.rs"
            ))),
        ),
        (
            "campaign".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-service/tests/gym_world/campaign.rs"
            ))),
        ),
        (
            "station".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-service/tests/gym_world/station.rs"
            ))),
        ),
        (
            "controls".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-service/tests/gym_world/controls.rs"
            ))),
        ),
        (
            "episode".into(),
            digest(hash(include_bytes!(
                "../../../fixtures/gym/episode_spec/v0/discovery_episode.bin"
            ))),
        ),
        (
            "envelope".into(),
            digest(hash(include_bytes!(
                "../../../fixtures/gym/action_envelope/v0/prepare_action.bin"
            ))),
        ),
        (
            "observation".into(),
            digest(hash(include_bytes!(
                "../../../fixtures/gym/observation/v0/actor_claim_with_untrusted.bin"
            ))),
        ),
        (
            "step_result".into(),
            digest(hash(include_bytes!(
                "../../../fixtures/gym/step_result/v0/evaluation_committed.bin"
            ))),
        ),
        (
            "lib".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/lib.rs"
            ))),
        ),
        (
            "model".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/model.rs"
            ))),
        ),
        (
            "journal".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/journal.rs"
            ))),
        ),
        (
            "session".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/session.rs"
            ))),
        ),
        (
            "engine".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/engine.rs"
            ))),
        ),
        (
            "clock".into(),
            digest(hash(include_bytes!(
                "../../../crates/fpline-gym-world/src/clock.rs"
            ))),
        ),
    ])
}

fn value(snapshot: &campaign::Snapshot, same_cut: bool) -> V {
    let state = &snapshot.state;
    let mut map = BTreeMap::from([
        ("time".into(), V::from_i128(i128::from(state.at))),
        ("decision".into(), V::from_u64(state.decisions)),
        ("effects".into(), V::from_u64(state.effects as u64)),
        ("open".into(), V::from_u64(state.open_obligations as u64)),
        (
            "settled".into(),
            V::from_u64(state.settled_obligations as u64),
        ),
        ("log".into(), V::Digest(digest(state.log_root))),
        ("c0".into(), V::Digest(digest(state.c0))),
        ("c1".into(), V::Digest(digest(state.c1))),
        ("actions".into(), V::Digest(digest(state.action_root))),
        (
            "observations".into(),
            V::Digest(digest(state.observation_root)),
        ),
        ("ended".into(), V::Bool(state.ended)),
        ("invalid".into(), V::Bool(state.invalid)),
        ("same_cut".into(), V::Bool(same_cut)),
        ("integrated".into(), V::Bool(false)),
    ]);
    for (&principal, bytes) in [station::TF, station::MF].iter().zip(&snapshot.replies) {
        map.insert(
            principal.into(),
            bytes.as_ref().map_or_else(
                || V::Str("registered_timeout".into()),
                |b| V::Digest(digest(hash(b))),
            ),
        );
    }
    V::Map(map)
}

fn step(
    ts: &str,
    label: String,
    seed: u64,
    inputs: Pins,
    expected: V,
    observed: V,
    elapsed_ms: String,
) -> StepInput {
    let equal = expected == observed;
    StepInput {
        ts: ts.into(),
        gate: Some(GATE.into()),
        stage: None,
        step: label,
        seed: Seed::Lab(seed),
        inputs,
        expected: Some((expected, "spec:BD-147".into())),
        observed: Some(observed),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if equal { "PASS" } else { "FAIL" }.into(),
        decision: if equal { "verified" } else { "rejected" }.into(),
        reason: (!equal).then(|| "episode mismatch".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: None,
        elapsed_ms,
    }
}

fn exercise(
    log: &mut TestLog,
    ctx: &mut ValidationContext<'_>,
    library: &impl FaultLibrary,
    work: &Path,
    ts: &str,
) {
    let fixture = ctx.expected_inputs["fixtures"].clone();
    for seed in 0..1_000 {
        let (reference, resumed) = campaign::paired(work, seed);
        let case = Pins::from([
            ("fixtures".into(), fixture.clone()),
            (
                "initial".into(),
                digest(station::registration(seed, true).seed_commitment),
            ),
            ("first_schedule".into(), digest(reference.schedule)),
            ("second_schedule".into(), digest(resumed.schedule)),
        ]);
        for i in 0..4 {
            let class = campaign::point(seed, i).name();
            let label = format!("fault.local.{seed:04}.{i}.{class}");
            ctx.require_fault_steps.insert(label.clone());
            let mut row = step(
                ts,
                label,
                seed,
                case.clone(),
                value(&reference.steps[i], true),
                value(&resumed.steps[i], reference.same_cut(&resumed, i)),
                format_elapsed_ms(resumed.elapsed[i]),
            );
            let caught = row.verdict == "PASS";
            let control = if caught {
                library.controls(class)[0].as_str()
            } else {
                "missed"
            };
            row.decision = if caught { "caught" } else { "missed" }.into();
            row.fault = Some((
                class.into(),
                digest(library.library_digest()),
                seed,
                control.into(),
            ));
            log.push_step(row).unwrap();
        }
    }
    for &(case, title) in controls::REFUSALS {
        let code = case as u16;
        let start = Instant::now();
        let actual = controls::exercise(work, case).code().unwrap();
        let mut row = step(
            ts,
            format!("refusal.{code}"),
            u64::from(code),
            Pins::from([("fixtures".into(), fixture.clone())]),
            V::from_u64(u64::from(code)),
            V::from_u64(u64::from(actual)),
            format_elapsed_ms(start.elapsed()),
        );
        row.refusal = Some((format!("FPLINE-REF-{actual}"), title.into()));
        row.decision = "refused".into();
        log.push_step(row).unwrap();
    }
}

#[test]
#[ignore = "executed by tests/e2e/bd_147.sh with the Cargo-built integration binary"]
fn bd147_local_probe() {
    use fpline_object::CasStore;
    let start = Instant::now();
    let ts = required("TS");
    let lane = required("LANE");
    let store = PathBuf::from(required("STORE"));
    fs::create_dir(&store).unwrap();
    let mut cas = CasStore::open(&store).unwrap();
    let library = faults::registered("BD-147").unwrap();
    let pins = inputs(&library);
    let runner = RunnerManifest {
        operator: required("OPERATOR"),
        model_family: required("MODEL_FAMILY"),
        odr: required("ODR"),
    };
    let schema = digest(hash(include_bytes!(
        "../../fpline-coupon/schema/testlog-1.json"
    )));
    let mut log = TestLog::start(
        &ts,
        required("RUN_ID"),
        "BD-147",
        pins.clone(),
        &lane,
        &lane,
        "m1",
        &schema,
        &runner,
        None,
    )
    .unwrap();
    let mut ctx = ValidationContext {
        fault_library: Some(&library),
        expected_inputs: pins,
        ..ValidationContext::default()
    };
    exercise(&mut log, &mut ctx, &library, &scratch("episodes"), &ts);
    assert_eq!(ctx.require_fault_steps.len(), 4_000);
    let elapsed = format_elapsed_ms(start.elapsed());
    let (data, receipt) = log
        .finish(&ts, Some(&elapsed), None, SCRIPT, &mut cas, &ctx)
        .unwrap();
    // Include CAS when validating a failed row so the failure pack itself
    // is checked. Persist the per-seed verdicts before failing this probe.
    let report = validate_log_bytes(
        &data,
        &mut ValidationContext {
            fault_library: Some(&library),
            expected_inputs: ctx.expected_inputs.clone(),
            require_fault_steps: ctx.require_fault_steps.clone(),
            cas: Some(&cas),
            ..ValidationContext::default()
        },
    );
    assert!(report.valid, "{:?}", report.failures);
    assert_eq!(receipt.log_digest, report.cas_root);
    assert_eq!(receipt.raw_log_digest, digest(hash(&data)));
    drop(cas);
    let restored = CasStore::inspect_existing(&store, |s| receipt.restore_verified(s, &ctx))
        .unwrap()
        .unwrap();
    assert_eq!(restored, data);
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(required("LOG_PATH"))
        .unwrap();
    out.write_all(&data).unwrap();
    out.sync_all().unwrap();
    // FMT-TESTLOG-1 has no released predecessor. Enforce the actual
    // shipped reader window, including refusal of v0 and future schemas.
    let versions = fpline_formats::frame::VersionPolicy::initial();
    assert_eq!((versions.oldest_live(), versions.current()), (1, 1));
    let line = data.split_inclusive(|b| *b == b'\n').next().unwrap();
    let start_row = fpline_formats::testlog::Record::decode_line(line).unwrap();
    assert_eq!(start_row.encode_line().unwrap(), line);
    for version in [0, 2] {
        let changed = std::str::from_utf8(line).unwrap().replacen(
            "fpline.testlog/1",
            &format!("fpline.testlog/{version}"),
            1,
        );
        assert!(fpline_formats::testlog::Record::decode_line(changed.as_bytes()).is_err());
    }
    if report.counts.2 > 0 {
        eprintln!(
            "BD-147 failed local replay. CAS log {} and crash pack {}",
            receipt.log_digest,
            receipt
                .crash_pack
                .as_deref()
                .expect("missing episode failure pack")
        );
    }
    assert_eq!(report.counts, (4009, 4009, 0, 0));
    assert!(receipt.crash_pack.is_none());
    println!(
        concat!(
            "FPLINE_BD147_SUMMARY:{{\"scope\":\"local_staging\",\"integrated\":false,",
            "\"episodes\":1000,\"crashes\":4000,\"timeouts\":250,\"log_digest\":\"{}\",",
            "\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"validator_report\":\"{}\"}}"
        ),
        receipt.log_digest,
        receipt.raw_log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest
    );
}

#[test]
fn e2e_bd_147_crash_campaign() {
    let dir = scratch("evidence");
    let log = dir.join("bd147.ndjson");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let output = Command::new("bash")
        .arg(root.join(SCRIPT))
        .arg(&log)
        .env("FPLINE_BD147_PROBE_BIN", env::current_exe().unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "BD-147 failed in {} ({:?})\n{}\n{}",
        dir.display(),
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(log.is_file() && dir.join("bd147.ndjson.cas").is_dir());
    println!("{}", String::from_utf8_lossy(&output.stdout));
}
