#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! Comprehensive unit, property, golden, negative, crash-pack, CLI-dispatch, JSON Schema,
//! and `evaluate_gates` first-citation test suite for `BD-042` (`fpline.testlog/1`, `§57.2`).
//!
//! Batch the 100,000 canonical record round trips to bound peak memory.

use fpline_claim::{Label, Restriction};
use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    CRASH_PACK_KEYS, CrashPack, ExecOutcome, RuleId, RunnerManifest, Seed, StepInput, TestLog,
    TestlogError, TypedValue, ValidationContext, build_record, canonical_f64_parts,
    append_validated_log, classify_exec_output, cli_dispatch, first_divergence, hash_binary_file, inputs_digest,
    is_secret_hit, replay_crash_pack, run_binary, testlog_json_schema, trace_digest_bytes,
    trace_digest_records, validate_log_bytes, write_value_json,
};
use fpline_envelope::{Envelope, Mode, Refusal};
use fpline_formats::testlog::{KEYS, Record, Value, decode, encode, parse_source_json};
use fpline_object::CasStore;
use fpline_registry::gate_eval::{
    AcceptanceClass, CandidateCut, ClaimKind, GateCatalogue, GateStageSpec, LogValidationState,
    OutcomeKind, StageKey, WitnessCandidate, WitnessOutcome, evaluate_gates,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FAULT_LIB_HEX: &str = "e8f9438c7c46d8dcf437f369450d7f6e80d26d61add358c4437264c4c729e8eb";
const TS0: &str = "2026-12-08T12:00:00.000Z";
const TS1: &str = "2026-12-08T12:00:00.125Z";
const TS2: &str = "2026-12-08T12:00:00.250Z";
const RUN_ID: &str = "BD-042.20261208T120000Z.a1b2c3d4";

struct GoldenFaultLib {
    digest: Digest,
    torn: Vec<ControlId>,
    cas: Vec<ControlId>,
}

impl GoldenFaultLib {
    fn new() -> Self {
        Self {
            digest: Digest::parse_hex(FAULT_LIB_HEX).expect("valid fault library digest"),
            torn: vec![ControlId("CTRL-TORN-01".to_owned())],
            cas: vec![ControlId("CTRL-CAS-01".to_owned())],
        }
    }
}

impl FaultLibrary for GoldenFaultLib {
    fn library_digest(&self) -> Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        matches!(class_id, "torn_segment" | "lost_cas_chunk")
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        match class_id {
            "torn_segment" => &self.torn,
            "lost_cas_chunk" => &self.cas,
            _ => &[],
        }
    }
    fn trials(&self, _class_id: &str) -> u32 {
        4
    }
    fn kind(&self, _class_id: &str) -> Option<MutationKind> {
        Some(MutationKind::Deterministic)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd042-unit-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Puts an executable script at `path`. This process must not open the script for writing itself: a process that
/// another test thread starts at that moment inherits the handle, and Linux then refuses to run the script with
/// "text file busy". So `cp` writes it.
fn place_script(path: &Path, text: &str) {
    let draft = path.with_extension("draft");
    std::fs::write(&draft, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&draft, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(std::process::Command::new("cp").arg(&draft).arg(path).status().unwrap().success());
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn default_runner() -> RunnerManifest {
    RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    }
}

fn default_inputs() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("commit".into(), b3(b"bd042.unit.commit")),
        ("fixtures".into(), b3(b"bd042.unit.fixtures")),
        ("mutation_library".into(), format!("blake3:{FAULT_LIB_HEX}")),
        ("registry".into(), b3(b"bd042.unit.registry")),
        ("stack_lock".into(), b3(b"bd042.unit.stack_lock")),
    ])
}

fn make_ctx(flib: &GoldenFaultLib) -> ValidationContext<'_> {
    ValidationContext {
        extra_tolerance_ids: BTreeSet::from(["TOL-TEST-01".to_owned()]),
        fault_library: Some(flib),
        canaries: BTreeSet::from(["CANARY_RESTRICTED_BD042_TOKEN".to_owned()]),
        ungated_not_run_reasons: BTreeSet::from(["scheduled-window-closed".to_owned()]),
        known_fixture_bins: BTreeSet::from(["testlog-fixture-bin".to_owned()]),
        ..ValidationContext::default()
    }
}

fn split_lines(raw: &[u8]) -> Vec<String> {
    std::str::from_utf8(raw)
        .expect("utf8")
        .strip_suffix('\n')
        .expect("trailing LF")
        .split('\n')
        .map(ToOwned::to_owned)
        .collect()
}

fn encode_value_line(v: &Value) -> String {
    let mut s = String::new();
    write_value_json(&mut s, v);
    s
}

fn obj_get_mut<'a>(obj: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    if let Value::Object(entries) = obj {
        for (k, v) in entries.iter_mut() {
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn replace_obj_key(obj: &mut Value, key: &str, new_val: Value) {
    if let Value::Object(entries) = obj {
        for (k, v) in entries.iter_mut() {
            if k == key {
                *v = new_val;
                return;
            }
        }
    }
    panic!("missing key `{key}`");
}

fn remove_obj_key(obj: &mut Value, key: &str) {
    if let Value::Object(entries) = obj {
        let before = entries.len();
        entries.retain(|(k, _)| k != key);
        assert_eq!(entries.len() + 1, before, "expected to drop key `{key}`");
        return;
    }
    panic!("expected JSON object");
}

fn build_minimal_bytes(cas: &mut CasStore, flib: &GoldenFaultLib) -> Vec<u8> {
    let mut log = TestLog::start(
        TS0,
        RUN_ID,
        "BD-042",
        default_inputs(),
        "unit-host-a",
        "x86_64-linux",
        "m0",
        &b3(b"harness.code.v1"),
        &default_runner(),
        None,
    )
    .expect("start");
    log.push_step(StepInput {
        ts: TS1.into(),
        gate: None,
        stage: None,
        step: "check.scalar".into(),
        seed: Seed::None,
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_i128(7), "spec:BD-042".into())),
        observed: Some(TypedValue::from_i128(7)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: "PASS".into(),
        decision: "accepted".into(),
        reason: None,
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: None,
        elapsed_ms: "1.25".into(),
    })
    .expect("push step");
    let ctx = make_ctx(flib);
    let (bytes, rcpt) = log
        .finish(TS2, Some("2.5"), None, "replay", cas, &ctx)
        .expect("finish");
    assert!(rcpt.crash_pack.is_none());
    bytes
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

// ---------------------------------------------------------------------------
// 1. Unit tests explicitly named in BD-042
// ---------------------------------------------------------------------------

#[test]
fn testlog_schema_file_matches_generator_and_parses() {
    let generated = testlog_json_schema();
    let on_disk = include_str!("../schema/testlog-1.json");
    assert_eq!(generated, on_disk, "schema/testlog-1.json drifted from schema.rs");
    let parsed = parse_source_json(on_disk.as_bytes()).expect("schema is valid JSON");
    assert_eq!(
        parsed.get("$schema").and_then(Value::as_str),
        Some("https://json-schema.org/draft/2020-12/schema")
    );
    let req = parsed
        .get("required")
        .and_then(|v| match v {
            Value::Array(arr) => Some(
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .expect("required key array");
    assert_eq!(req.as_slice(), KEYS.as_slice(), "JSON Schema required keys must match KEYS");
}

#[test]
fn testlog_minimal_valid_and_brackets_only() {
    let work = fresh_scratch("minimal");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let bytes = build_minimal_bytes(&mut cas, &flib);
    let mut ctx = make_ctx(&flib);
    let rep = validate_log_bytes(&bytes, &mut ctx);
    assert!(rep.valid, "minimal valid failed: {:?}", rep.failures);
    assert_eq!(rep.exit_code(), 0);
    assert_eq!(rep.counts, (1, 1, 0, 0));

    // testlog_brackets_only: drop interior step, recompute seq=1 and counts n=0 -> still V-05.
    let lines = split_lines(&bytes);
    let mut end_v = parse_source_json(lines[2].as_bytes()).expect("parse end");
    replace_obj_key(&mut end_v, "seq", Value::Number("1".into()));
    replace_obj_key(
        &mut end_v,
        "observed",
        TypedValue::Counts { n: 0, pass: 0, fail: 0, not_run: 0 }.to_value(),
    );
    let brackets_only = format!("{}\n{}\n", lines[0], encode_value_line(&end_v));
    let rep_b = validate_log_bytes(brackets_only.as_bytes(), &mut ctx);
    assert!(!rep_b.valid);
    assert_eq!(rep_b.exit_code(), 8);
    assert!(
        rep_b.failures.iter().any(|f| f.rule == RuleId::V05),
        "brackets-only log must trigger V-05, got {:?}",
        rep_b.failures
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn testlog_missing_key_all_24_keys_fail_v01() {
    let work = fresh_scratch("missing24");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let bytes = build_minimal_bytes(&mut cas, &flib);
    let base_lines = split_lines(&bytes);
    assert_eq!(KEYS.len(), 24);

    for &missing in &KEYS {
        let mut step_v = parse_source_json(base_lines[1].as_bytes()).expect("parse step");
        remove_obj_key(&mut step_v, missing);
        let mutated = format!("{}\n{}\n{}\n", base_lines[0], encode_value_line(&step_v), base_lines[2]);
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(mutated.as_bytes(), &mut ctx);
        assert!(!rep.valid, "missing key `{missing}` should fail");
        assert_eq!(rep.exit_code(), 8, "missing key `{missing}` exit code");
        assert!(
            rep.failures.iter().any(|f| f.rule == RuleId::V01 && f.key == missing),
            "missing key `{missing}` must report V-01 with key=`{missing}`, got {:?}",
            rep.failures
        );
    }
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn testlog_null_rules() {
    let work = fresh_scratch("nulls");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let bytes = build_minimal_bytes(&mut cas, &flib);
    let base = split_lines(&bytes);
    let mut ctx = make_ctx(&flib);

    // 1. tolerance_id null with cmp = tol -> V-08 (FPLINE-REF-187).
    let mut s1 = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s1, "cmp", Value::string("tol"));
    let raw1 = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s1), base[2]);
    let r1 = validate_log_bytes(raw1.as_bytes(), &mut ctx);
    assert!(!r1.valid && r1.failures.iter().any(|f| f.rule == RuleId::V08 && f.refusal_code == Some(187)), "{:?}", r1.failures);

    // 2. observed null with PASS -> V-02.
    let mut s2 = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s2, "observed", Value::Null);
    let raw2 = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s2), base[2]);
    let r2 = validate_log_bytes(raw2.as_bytes(), &mut ctx);
    assert!(!r2.valid && r2.failures.iter().any(|f| f.rule == RuleId::V02 && f.key == "observed"), "{:?}", r2.failures);

    // 3. crash_pack null on FAIL run.end -> V-21.
    let mut s3 = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s3, "verdict", Value::string("FAIL"));
    replace_obj_key(&mut s3, "reason", Value::string("mismatch"));
    let mut e3 = parse_source_json(base[2].as_bytes()).unwrap();
    replace_obj_key(&mut e3, "verdict", Value::string("FAIL"));
    replace_obj_key(&mut e3, "reason", Value::string("one_or_more_steps_failed"));
    replace_obj_key(&mut e3, "observed", TypedValue::Counts { n: 1, pass: 0, fail: 1, not_run: 0 }.to_value());
    let raw3 = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s3), encode_value_line(&e3));
    let r3 = validate_log_bytes(raw3.as_bytes(), &mut ctx);
    assert!(!r3.valid && r3.failures.iter().any(|f| f.rule == RuleId::V21 && f.key == "crash_pack"), "{:?}", r3.failures);

    // 4. literal tolerance object inside expected/observed -> V-08 (187).
    let mut s4 = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(
        &mut s4,
        "observed",
        TypedValue::Map(BTreeMap::from([("tolerance".into(), TypedValue::Str("0.01".into()))])).to_value(),
    );
    let raw4 = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s4), base[2]);
    let r4 = validate_log_bytes(raw4.as_bytes(), &mut ctx);
    assert!(!r4.valid && r4.failures.iter().any(|f| f.rule == RuleId::V08 && f.refusal_code == Some(187)), "{:?}", r4.failures);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn typed_value_roundtrip_and_nan_negzero_rejected() {
    let work = fresh_scratch("typed");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let ctx = make_ctx(&flib);

    let (dec, bits) = canonical_f64_parts(0.1_f64).expect("0.1 parts");
    assert_eq!(dec, "0.1");
    assert_eq!(bits, "3fb999999999999a");
    assert!(canonical_f64_parts(f64::NAN).is_err());
    assert!(canonical_f64_parts(-0.0_f64).is_err());
    assert!(canonical_f64_parts(f64::INFINITY).is_err());

    let mut log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
    ).unwrap();
    let samples = [
        ("val.i128_max", TypedValue::from_i128(i128::MAX)),
        ("val.exact_money", TypedValue::exact(123_456_789, 2, "USD", "nominal")),
        ("val.f64_tenth", TypedValue::from_f64(0.1_f64).unwrap()),
        ("val.pos_inf", TypedValue::Inf { positive: true }),
        ("val.neg_inf", TypedValue::Inf { positive: false }),
    ];
    for (name, tv) in &samples {
        log.push_step(StepInput {
            ts: TS1.into(), gate: None, stage: None, step: (*name).into(), seed: Seed::None,
            inputs: BTreeMap::new(), expected: Some((tv.clone(), "spec:BD-042".into())),
            observed: Some(tv.clone()), cmp: "eq".into(), tolerance_id: None,
            verdict: "PASS".into(), decision: "measured".into(), reason: None,
            refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0.5".into(),
        }).unwrap();
    }
    let (bytes, _) = log.finish(TS2, Some("1"), None, "replay", &mut cas, &ctx).unwrap();
    let recs = decode(&bytes).expect("decode");
    assert_eq!(recs[1].get("observed").and_then(|v| v.get("v")).and_then(Value::as_str), Some("170141183460469231731687303715884105727"));
    assert_eq!(recs[2].get("observed").and_then(|v| v.get("scale")), Some(&Value::Number("2".into())));
    assert_eq!(recs[3].get("observed").and_then(|v| v.get("bits")).and_then(Value::as_str), Some("3fb999999999999a"));
    assert_eq!(recs[4].get("observed").and_then(|v| v.get("sign")).and_then(Value::as_str), Some("+"));
    assert_eq!(recs[5].get("observed").and_then(|v| v.get("sign")).and_then(Value::as_str), Some("-"));

    // Mutate f64 observed into NaN and -0.0 -> both fail V-17.
    let base = split_lines(&bytes);
    let mut vctx = make_ctx(&flib);
    for (bad_v, bad_bits) in [("NaN", "7ff8000000000000"), ("-0.0", "8000000000000000")] {
        let mut s = parse_source_json(base[3].as_bytes()).unwrap();
        replace_obj_key(
            &mut s,
            "observed",
            Value::Object(vec![
                ("t".into(), Value::string("f64")),
                ("v".into(), Value::string(bad_v)),
                ("bits".into(), Value::string(bad_bits)),
            ]),
        );
        let mut lines = base.clone();
        lines[3] = encode_value_line(&s);
        let raw = format!("{}\n", lines.join("\n"));
        let rep = validate_log_bytes(raw.as_bytes(), &mut vctx);
        assert!(rep.failures.iter().any(|f| f.rule == RuleId::V17), "expected V-17 for {bad_v}, got {:?}", rep.failures);
    }

    // Bare numeric quantity in observed -> fails V-17.
    let mut s_num = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_num, "observed", Value::Number("42".into()));
    let mut lines_num = base.clone();
    lines_num[1] = encode_value_line(&s_num);
    let rep_num = validate_log_bytes(format!("{}\n", lines_num.join("\n")).as_bytes(), &mut vctx);
    assert!(rep_num.failures.iter().any(|f| f.rule == RuleId::V17), "{:?}", rep_num.failures);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn refusal_check_live_tombstoned_and_wrong_title() {
    let work = fresh_scratch("refusal");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let ctx = make_ctx(&flib);

    let mut log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
    ).unwrap();
    log.push_step(StepInput {
        ts: TS1.into(), gate: None, stage: None, step: "check.refusal_221".into(), seed: Seed::None,
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::Refusal { code: "FPLINE-REF-221".into(), title: "VintageUnspecified".into() }, "spec:BD-042".into())),
        observed: Some(TypedValue::Refusal { code: "FPLINE-REF-221".into(), title: "VintageUnspecified".into() }),
        cmp: "eq".into(), tolerance_id: None, verdict: "PASS".into(), decision: "refused".into(),
        reason: None, refusal: Some(("FPLINE-REF-221".into(), "VintageUnspecified".into())),
        fault: None, exec: None, vt_ns: None, elapsed_ms: "0.2".into(),
    }).unwrap();
    let (bytes, _) = log.finish(TS2, Some("1"), None, "replay", &mut cas, &ctx).unwrap();
    let base = split_lines(&bytes);
    let mut vctx = make_ctx(&flib);

    for (code, title) in [("FPLINE-REF-243", "Tombstoned"), ("FPLINE-REF-221", "WrongTitle")] {
        let mut s = parse_source_json(base[1].as_bytes()).unwrap();
        replace_obj_key(&mut s, "refusal", Value::Object(vec![("code".into(), Value::string(code)), ("title".into(), Value::string(title))]));
        let raw = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s), base[2]);
        let rep = validate_log_bytes(raw.as_bytes(), &mut vctx);
        assert!(rep.failures.iter().any(|f| f.rule == RuleId::V09), "expected V-09 for ({code}, {title}), got {:?}", rep.failures);
    }
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn exec_classify_all_five_section_44_2_outcomes_on_real_subprocesses() {
    let work = fresh_scratch("exec5");
    let ok_env = Envelope::result("anchor.show", Some("anc_0001".into()), Mode::Shadow, BTreeMap::new())
        .unwrap()
        .encode_line()
        .unwrap();
    let rf = Refusal::new(221, "VintageUnspecified", "missing vintage", vec![], vec![]).unwrap();
    let ref_env = Envelope::from_outcome("filing.show", None, Mode::Shadow, Err(rf))
        .unwrap()
        .encode_line()
        .unwrap();
    let ok_file = work.join("ok.env");
    let ref_file = work.join("ref.env");
    std::fs::write(&ok_file, &ok_env).unwrap();
    std::fs::write(&ref_file, &ref_env).unwrap();

    let helper = work.join("fixture_bin.sh");
    let body = format!(
        "#!/bin/sh\ncase \"$1\" in\n  ok) cat '{}'; exit 0 ;;\n  ref221) cat '{}'; exit 3 ;;\n  empty0) exit 0 ;;\n  panic101) exit 101 ;;\n  sigkill) kill -9 $$ ;;\n  trunc) printf '{{\"v\":1,\"event\":'; exit 0 ;;\nesac\nexit 2\n",
        ok_file.display(),
        ref_file.display()
    );
    place_script(&helper, &body);
    let env_allow = BTreeMap::from([("TZ".into(), "UTC".into())]);

    let c_ok = run_binary("testlog-fixture-bin", &helper, &["ok"], &env_allow, false, Some("anc_0000".into()), None).unwrap();
    assert_eq!(c_ok.record.outcome, ExecOutcome::Envelope);
    assert_eq!(c_ok.record.envelope_event.as_deref(), Some("result"));
    assert_eq!(c_ok.record.exit, Some(0));
    assert_eq!(c_ok.record.anchor_after.as_deref(), Some("anc_0001"));

    let c_ref = run_binary("testlog-fixture-bin", &helper, &["ref221"], &env_allow, false, None, None).unwrap();
    assert_eq!(c_ref.record.outcome, ExecOutcome::Envelope);
    assert_eq!(c_ref.record.envelope_event.as_deref(), Some("refusal"));
    assert_eq!(c_ref.record.exit, Some(3));
    assert_eq!(c_ref.refusal, Some(("FPLINE-REF-221".into(), "VintageUnspecified".into())));

    let c_e0 = run_binary("testlog-fixture-bin", &helper, &["empty0"], &env_allow, false, None, None).unwrap();
    assert_eq!(c_e0.record.outcome, ExecOutcome::ExitNoEnvelope);
    assert_eq!(c_e0.record.exit, Some(0));

    let c_p = run_binary("testlog-fixture-bin", &helper, &["panic101"], &env_allow, false, None, None).unwrap();
    assert_eq!(c_p.record.outcome, ExecOutcome::ExitNoEnvelope);
    assert_eq!(c_p.record.exit, Some(101));

    #[cfg(unix)]
    {
        let c_sig = run_binary("testlog-fixture-bin", &helper, &["sigkill"], &env_allow, false, None, None).unwrap();
        assert_eq!(c_sig.record.outcome, ExecOutcome::Signal);
        assert_eq!(c_sig.record.signal, Some(9));
        assert_eq!(c_sig.suggested_decision, "indeterminate");
    }

    let c_tr = run_binary("testlog-fixture-bin", &helper, &["trunc"], &env_allow, false, None, None).unwrap();
    assert_eq!(c_tr.record.outcome, ExecOutcome::TransportLoss);
    assert_eq!(c_tr.suggested_decision, "indeterminate");

    // Keyed write dropped mid-stream -> IndeterminateWrite, never decision="none".
    let c_ind = run_binary("testlog-fixture-bin", &helper, &["trunc"], &env_allow, true, None, None).unwrap();
    assert_eq!(c_ind.record.outcome, ExecOutcome::IndeterminateWrite);
    assert_eq!(c_ind.suggested_decision, "indeterminate");

    // Pure classifier sanity check for exit 1 with envelope payload -> never valid designed exit.
    let (rec_x1, _, dec_x1) = classify_exec_output(
        "fpline",
        &b3(b"fake"),
        vec![],
        BTreeMap::new(),
        Some(1),
        None,
        &ok_env,
        true,
        None,
    );
    assert_ne!(rec_x1.outcome, ExecOutcome::Envelope);
    assert_eq!(dec_x1, "indeterminate");

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn balanced_counts_cannot_hide_missing_evidence_at_append_restore_or_cli_validation() {
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let mut cas = CasStore::open(fresh_scratch("required-steps")).unwrap();
    let raw = include_bytes!("../../../data/fixtures/testlog/valid/exec.ndjson");
    ctx.require_exec_steps.insert("exec.indeterminate_write".into());
    let full = append_validated_log(raw, &mut cas, &ctx).unwrap();
    assert_eq!(full.restore_verified(&cas, &ctx).unwrap().as_slice(), raw);

    // Drop the last execution, then repair sequence and counts. Without the
    // verifier's requirements this is still a valid five-step PASS citation.
    let mut lines = split_lines(raw);
    let mut end = parse_source_json(lines.pop().unwrap().as_bytes()).unwrap();
    assert!(lines.pop().unwrap().contains("exec.indeterminate_write"));
    replace_obj_key(&mut end, "seq", Value::unsigned(6));
    let counts = obj_get_mut(&mut end, "observed").unwrap();
    for key in ["n", "pass"] {
        replace_obj_key(counts, key, Value::string("5"));
    }
    lines.push(encode_value_line(&end));
    let shortened = format!("{}\n", lines.join("\n")).into_bytes();
    let short = append_validated_log(&shortened, &mut cas, &make_ctx(&flib)).unwrap();
    let check_error = |err: TestlogError, seq, rule, key: &str| {
        let TestlogError::ValidationFailed(report) = err else { panic!("expected validation failure") };
        assert_eq!(report.exit_code(), 8);
        assert!(report.trace_digest.is_none());
        assert_eq!(report.failures.len(), 1, "{:?}", report.failures);
        let fail = &report.failures[0];
        assert_eq!((fail.seq, fail.rule, fail.key.as_str()), (seq, rule, key));
    };
    check_error(append_validated_log(&shortened, &mut cas, &ctx).unwrap_err(), 6, RuleId::V11, "exec");
    check_error(short.restore_verified(&cas, &ctx).unwrap_err(), 6, RuleId::V11, "exec");
    let (rc, report) = cli_dispatch(
        &["validate".into(), short.log_digest.clone()], Some(&cas), &BTreeMap::new(), &ctx,
    );
    assert_eq!(rc, 8);
    assert!(report.contains("V-11") && report.contains("exec.indeterminate_write"), "{report}");

    let mut missing = make_ctx(&flib);
    missing.require_fault_steps.insert("trial.injected".into());
    check_error(full.restore_verified(&cas, &missing).unwrap_err(), 7, RuleId::V10, "fault");
    for name in ["fplined", "testlog-fixture-bin"] {
        let mut wrong = make_ctx(&flib);
        wrong.expected_bin_digests.insert(name.into(), b3(b"other build"));
        check_error(full.restore_verified(&cas, &wrong).unwrap_err(), 0, RuleId::V12, &format!("inputs.bin:{name}"));
    }
}

#[test]
fn fault_membership_is_required_for_writing_and_citation_even_without_a_step_prefix() {
    let flib = GoldenFaultLib::new();
    let make_trial = || {
        let mut log = TestLog::start(
            TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0",
            &b3(b"h"), &default_runner(), None,
        ).unwrap();
        log.push_step(StepInput {
            ts: TS1.into(), gate: None, stage: None, step: "trial.check".into(), seed: Seed::None,
            inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
            observed: Some(TypedValue::Bool(true)), cmp: "eq".into(), tolerance_id: None,
            verdict: "PASS".into(), decision: "caught".into(), reason: None, refusal: None,
            fault: Some(("torn_segment".into(), format!("blake3:{FAULT_LIB_HEX}"), 0, "CTRL-TORN-01".into())),
            exec: None, vt_ns: None, elapsed_ms: "1".into(),
        }).unwrap();
        log
    };
    let mut cas = CasStore::open(fresh_scratch("fault-membership")).unwrap();
    let mut ctx = make_ctx(&flib);
    ctx.require_fault_steps.insert("trial.check".into());
    let mut unregistered = ValidationContext::default();
    let check_error = |err| {
        let TestlogError::ValidationFailed(report) = err else { panic!("expected V-10") };
        assert_eq!(report.exit_code(), 8);
        assert_eq!(report.failures.len(), 1, "{:?}", report.failures);
        let fail = &report.failures[0];
        assert_eq!((fail.seq, fail.rule, fail.key.as_str()), (1, RuleId::V10, "fault.library"));
    };
    check_error(make_trial().finish(TS2, Some("1"), None, "replay", &mut cas, &unregistered).unwrap_err());
    let (bytes, receipt) = make_trial().finish(TS2, Some("1"), None, "replay", &mut cas, &ctx).unwrap();
    assert!(validate_log_bytes(&bytes, &mut unregistered).valid);
    check_error(append_validated_log(&bytes, &mut cas, &unregistered).unwrap_err());
    check_error(receipt.restore_verified(&cas, &unregistered).unwrap_err());
    assert_eq!(receipt.restore_verified(&cas, &ctx).unwrap(), bytes);
}

/// No refusal is registered at exit 2, so the command line reports a usage error as a result, `faceplate.diagnostic`.
/// No other binary may, no other nonzero exit may carry a result, and none may carry a refusal code.
#[test]
fn a_usage_diagnostic_at_exit_2_is_the_only_nonzero_result() {
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let raw = include_bytes!("../../../data/fixtures/testlog/valid/exec.ndjson");
    let lines = split_lines(raw);
    let refusal = parse_source_json(lines[2].as_bytes()).unwrap().get("refusal").unwrap().clone();
    let mut check = |step: usize, exit: u64, bin: &str, refused: bool| {
        let mut record = parse_source_json(lines[step].as_bytes()).unwrap();
        let exec = obj_get_mut(&mut record, "exec").unwrap();
        replace_obj_key(exec, "exit", Value::unsigned(exit));
        if bin != "fpline" {
            replace_obj_key(exec, "bin", Value::string(bin));
        }
        if refused {
            replace_obj_key(&mut record, "refusal", refusal.clone());
        }
        let mut all = lines.clone();
        all[step] = encode_value_line(&record);
        let report = validate_log_bytes(format!("{}\n", all.join("\n")).as_bytes(), &mut ctx);
        report.failures.iter().map(|f| f.rule).collect::<Vec<_>>()
    };
    // Line 1 is a result, and line 2 a refusal registered at exit 3.
    for exit in 0..=10 {
        assert_eq!(check(1, exit, "fpline", false).is_empty(), matches!(exit, 0 | 2), "result at {exit}");
        assert_eq!(check(2, exit, "fpline", false).is_empty(), exit == 3, "refusal at {exit}");
    }
    assert_eq!(check(1, 3, "fpline", false), [RuleId::V13]);
    assert_eq!(check(2, 2, "fpline", false), [RuleId::V13]);
    assert!(check(1, 2, "fpline", true).contains(&RuleId::V13), "a result at exit 2 with a refusal code");
    assert!(check(1, 2, "fplined", false).contains(&RuleId::V13), "a result at exit 2 from the service");

    let classify = |bin: &str, verb: &str, exit: u64| {
        let line = Envelope::result(verb, None, Mode::Shadow, BTreeMap::new()).unwrap().encode_line().unwrap();
        let (record, refusal, decision) =
            classify_exec_output(bin, &b3(b"bin"), vec![], BTreeMap::new(), Some(exit), None, &line, false, None);
        assert!(refusal.is_none());
        (record.outcome, decision)
    };
    assert_eq!(classify("fpline", "faceplate.diagnostic", 2), (ExecOutcome::Envelope, "refused"));
    assert_eq!(classify("fplined", "anchor.show", 0), (ExecOutcome::Envelope, "accepted"));
    assert_ne!(classify("fplined", "faceplate.diagnostic", 2).0, ExecOutcome::Envelope);
    for (verb, exit) in [("anchor.show", 2), ("faceplate.diagnostic", 1), ("faceplate.diagnostic", 3), ("faceplate.diagnostic", 5)] {
        assert_ne!(classify("fpline", verb, exit).0, ExecOutcome::Envelope, "{verb} at {exit}");
    }
}

#[test]
fn stand_in_binary_v12_and_fault_missed_v10_and_multistage_gate_v07() {
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);

    // Stand-in binary: valid/exec.ndjson has bin:testlog-fixture-bin; swap bin_digest -> V-12.
    let exec_raw = include_bytes!("../../../data/fixtures/testlog/valid/exec.ndjson");
    assert!(validate_log_bytes(exec_raw, &mut ctx).valid);
    let mut el = split_lines(exec_raw);
    let mut st = parse_source_json(el[1].as_bytes()).unwrap();
    if let Some(ex) = obj_get_mut(&mut st, "exec") {
        replace_obj_key(ex, "bin_digest", Value::string(b3(b"stand-in-binary")));
    }
    el[1] = encode_value_line(&st);
    let r_standin = validate_log_bytes(format!("{}\n", el.join("\n")).as_bytes(), &mut ctx);
    assert!(r_standin.failures.iter().any(|f| f.rule == RuleId::V12), "{:?}", r_standin.failures);

    // Valid fault with control = "missed" retains failed detection and validates under V-10.
    let fault_raw = include_bytes!("../../../data/fixtures/testlog/valid/fault.ndjson");
    let r_fault = validate_log_bytes(fault_raw, &mut ctx);
    assert!(r_fault.valid, "valid/fault.ndjson failed: {:?}", r_fault.failures);
    assert_eq!(r_fault.counts, (2, 1, 1, 0));

    // Mutate fault control to unregistered name & mutate library digest -> V-10.
    let fl = split_lines(fault_raw);
    for (fk, fv) in [("control", "CTRL-UNKNOWN"), ("class", "bogus_class"), ("library", &b3(b"wrong-lib"))] {
        let mut s = parse_source_json(fl[1].as_bytes()).unwrap();
        if let Some(fo) = obj_get_mut(&mut s, "fault") {
            replace_obj_key(fo, fk, Value::string(fv));
        }
        let mut lines = fl.clone();
        lines[1] = encode_value_line(&s);
        let rep = validate_log_bytes(format!("{}\n", lines.join("\n")).as_bytes(), &mut ctx);
        assert!(rep.failures.iter().any(|f| f.rule == RuleId::V10), "expected V-10 for {fk}={fv}, got {:?}", rep.failures);
    }

    // Multi-stage gate without `stage` -> V-07 (`GATE-CORE-02` declares 3 stages in registries/gates.toml).
    let min_raw = include_bytes!("../../../data/fixtures/testlog/valid/minimal.ndjson");
    let mut ml = split_lines(min_raw);
    let mut ms = parse_source_json(ml[1].as_bytes()).unwrap();
    replace_obj_key(&mut ms, "gate", Value::string("GATE-CORE-02"));
    ml[1] = encode_value_line(&ms);
    let r_v07 = validate_log_bytes(format!("{}\n", ml.join("\n")).as_bytes(), &mut ctx);
    assert!(r_v07.failures.iter().any(|f| f.rule == RuleId::V07), "{:?}", r_v07.failures);
}

#[test]
fn redaction_and_randomized_po_core_02_soundness() {
    let public = Label::public();
    let secret_str = "NONPUBLIC_SHIPPER_NOMINATION_99887766";
    let kept = TypedValue::Str(secret_str.into()).redact_for_label(&public);
    assert_eq!(kept, TypedValue::Str(secret_str.into()));

    let restricted = Label::new(vec![Restriction::NonPublicTf]).unwrap();
    let redacted = TypedValue::Str(secret_str.into()).redact_for_label(&restricted);
    let enc = encode_value_line(&redacted.to_value());
    assert!(!enc.contains(secret_str), "restricted byte leaked: {enc}");
    assert!(enc.contains("\"t\":\"redacted\""));

    // 256 deterministic randomized multi-restriction samples (PO-CORE-02 soundness).
    let pool = [Restriction::Internal, Restriction::NonPublicTf, Restriction::Ssi];
    let mut rng = 0x5eed_cafe_1234_5678u64;
    for i in 0..256u32 {
        let mask = (splitmix64(&mut rng) % 8) as usize;
        let mut rs = Vec::new();
        for (bit, r) in pool.iter().enumerate() {
            if (mask & (1 << bit)) != 0 {
                rs.push(r.clone());
            }
        }
        let label = Label::new(rs).unwrap();
        let token = format!("PRIVATE_PAYLOAD_{i:04}_{:016x}", splitmix64(&mut rng));
        let tv = TypedValue::Str(token.clone()).redact_for_label(&label);
        let serialized = encode_value_line(&tv.to_value());
        if label.is_public() {
            assert!(serialized.contains(&token));
        } else {
            assert!(!serialized.contains(&token), "leak at sample {i}");
            assert!(serialized.contains("\"t\":\"redacted\""));
        }
    }
    let tok_ghp = ["ghp_", "1234567890abcdefghijklmnopqrstuvwxyz"].concat();
    assert!(is_secret_hit(&tok_ghp));
    assert!(!is_secret_hit("blake3:946b52fd82351fa3fbf5b09e0d8c57c38084e9aa94561480e25a198ba774e3f6"));
    // Multi-byte UTF-8 NFC text must never panic on char boundaries in `is_secret_hit`.
    assert!(!is_secret_hit("café — résumé €12.50 日本語テスト"));
    assert!(is_secret_hit(&format!("café {tok_ghp} €")));
}

#[test]
fn vt_ns_encoding_u64_max_and_json_number_rejected() {
    let work = fresh_scratch("vtns");
    let mut cas = CasStore::open(work.join("cas")).expect("cas");
    let flib = GoldenFaultLib::new();
    let ctx = make_ctx(&flib);

    let mut log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), Some(0),
    ).unwrap();
    log.push_step(StepInput {
        ts: TS1.into(), gate: None, stage: None, step: "lab.max_vt".into(), seed: Seed::Lab(u64::MAX),
        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
        observed: Some(TypedValue::Bool(true)), cmp: "eq".into(), tolerance_id: None,
        verdict: "PASS".into(), decision: "measured".into(), reason: None,
        refusal: None, fault: None, exec: None, vt_ns: Some(u64::MAX), elapsed_ms: "0.1".into(),
    }).unwrap();
    let (bytes, _) = log.finish(TS2, Some("0.5"), None, "replay", &mut cas, &ctx).unwrap();
    let recs = decode(&bytes).unwrap();
    assert_eq!(recs[1].get("vt_ns").and_then(Value::as_str), Some("18446744073709551615"));

    let base = split_lines(&bytes);
    let mut vctx = make_ctx(&flib);
    for num in ["18446744073709551615", "12"] {
        let mut s = parse_source_json(base[1].as_bytes()).unwrap();
        replace_obj_key(&mut s, "vt_ns", Value::Number(num.into()));
        let raw = format!("{}\n{}\n{}\n", base[0], encode_value_line(&s), base[2]);
        let rep = validate_log_bytes(raw.as_bytes(), &mut vctx);
        assert!(rep.failures.iter().any(|f| f.rule == RuleId::V17 && f.key == "vt_ns"), "vt_ns={num}: {:?}", rep.failures);
    }
    let _ = std::fs::remove_dir_all(&work);
}

// ---------------------------------------------------------------------------
// 2. Property & metamorphic invariants
// ---------------------------------------------------------------------------

#[test]
fn property_trace_identity_1000_seeds_and_first_divergence() {
    let base_in = default_inputs();
    let harness = b3(b"harness.v1");
    let runner_a = default_runner();
    let runner_b = RunnerManifest { operator: "other".into(), model_family: "alt".into(), odr: "odr_2".into() };

    for seed in 0u64..1_000 {
        let mut r_a = Vec::with_capacity(3);
        let mut r_b = Vec::with_capacity(3);
        for (out, ts_s, ts_m, ts_e, rid, host, runner, el) in [
            (&mut r_a, TS0, TS1, TS2, format!("BD-042.20261208T120000Z.{seed:08x}"), "host-a", &runner_a, "1"),
            (&mut r_b, "2026-12-09T01:02:03.456Z", "2026-12-09T01:02:04.789Z", "2026-12-09T01:02:05.999Z", format!("BD-042.20261209T010203Z.{:08x}", seed ^ 0x55aa), "host-b", &runner_b, "99.321"),
        ] {
            let obs0 = TypedValue::Map(BTreeMap::from([
                ("build_profile".into(), TypedValue::Str("m0".into())),
                ("determinism_lane".into(), TypedValue::Str("x86_64-linux".into())),
                ("harness".into(), TypedValue::Digest(harness.clone())),
                ("host".into(), TypedValue::Str(host.into())),
                ("runner".into(), TypedValue::Map(BTreeMap::from([
                    ("model_family".into(), TypedValue::Str(runner.model_family.clone())),
                    ("odr".into(), TypedValue::Str(runner.odr.clone())),
                    ("operator".into(), TypedValue::Str(runner.operator.clone())),
                ]))),
            ]));
            out.push(build_record(ts_s, &rid, 0, "BD-042", None, None, "run.start", &Seed::None, &base_in, None, Some(&obs0), "none", None, "PASS", "none", None, None, None, None, Some(0), "0", None).unwrap());
            let step_in = BTreeMap::from([("case".into(), b3(&seed.to_le_bytes()))]);
            let seed_tv = TypedValue::from_u64(seed);
            out.push(build_record(ts_m, &rid, 1, "BD-042", None, None, "lab.case", &Seed::Lab(seed), &step_in, Some((&seed_tv, "spec:BD-042")), Some(&seed_tv), "eq", None, "PASS", "measured", None, None, None, None, Some(seed * 100), el, None).unwrap());
            let cnt = TypedValue::Counts { n: 1, pass: 1, fail: 0, not_run: 0 };
            out.push(build_record(ts_e, &rid, 2, "BD-042", None, None, "run.end", &Seed::None, &base_in, None, Some(&cnt), "none", None, "PASS", "none", None, None, None, None, Some(seed * 100), el, None).unwrap());
        }
        assert_eq!(trace_digest_records(&r_a), trace_digest_records(&r_b), "seed {seed} timing leaked into trace_digest");

        if seed < 16 {
            let ba = encode(&r_a).unwrap();
            let mut r_vt = r_a.clone();
            let mut v1 = r_vt[1].as_value().clone();
            replace_obj_key(&mut v1, "vt_ns", Value::string((seed * 100 + 1).to_string()));
            r_vt[1] = Record::from_value(v1).unwrap();
            let b_vt = encode(&r_vt).unwrap();
            assert_ne!(trace_digest_bytes(&ba).unwrap(), trace_digest_bytes(&b_vt).unwrap());
            let div = first_divergence(&ba, &b_vt).unwrap().expect("divergence");
            assert_eq!(div.seq, 1);
            assert_eq!(div.key, "vt_ns");
        }
    }

    // One-byte input change moves inputs_digest.
    let i1 = BTreeMap::from([("a".into(), b3(b"x"))]);
    let i2 = BTreeMap::from([("a".into(), b3(b"y"))]);
    assert_ne!(inputs_digest(&i1).unwrap(), inputs_digest(&i2).unwrap());
}

#[test]
fn property_canonical_roundtrip_100000_records_and_whitespace_v20() {
    let mut rng = 0x1234_5678_9abc_def0u64;
    let empty = BTreeMap::new();
    let mut recs = Vec::with_capacity(2_000);
    let mut checked = 0;
    for seq in 0u64..100_000 {
        let v = splitmix64(&mut rng);
        let tv = TypedValue::from_i128(i128::from(v) - i128::from(u64::MAX / 2));
        let r = build_record(
            TS1, RUN_ID, seq, "BD-042", None, None, "prop.roundtrip",
            &Seed::Generator { value: v, range: None }, &empty,
            Some((&tv, "spec:BD-042")), Some(&tv), "eq", None,
            "PASS", "measured", None, None, None, None, None, "0.001", None,
        ).unwrap();
        recs.push(r);
        if recs.len() == 2_000 {
            let bytes = encode(&recs).unwrap();
            let decoded = decode(&bytes).unwrap();
            assert_eq!(decoded, recs);
            assert_eq!(encode(&decoded).unwrap(), bytes);
            checked += decoded.len();
            recs.clear();
        }
    }
    assert_eq!(checked, 100_000);

    // Extra whitespace -> V-20.
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let min_raw = std::str::from_utf8(include_bytes!("../../../data/fixtures/testlog/valid/minimal.ndjson")).unwrap();
    let spaced = min_raw.replacen(":\"", ": \"", 1);
    let rep = validate_log_bytes(spaced.as_bytes(), &mut ctx);
    assert!(rep.failures.iter().any(|f| f.rule == RuleId::V20), "{:?}", rep.failures);
}

#[test]
fn property_removal_monotonicity_and_count_conservation() {
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let fault_raw = include_bytes!("../../../data/fixtures/testlog/valid/fault.ndjson");
    let lines = split_lines(fault_raw);
    for drop_idx in 0..lines.len() {
        let kept: Vec<&str> = lines.iter().enumerate().filter(|(i, _)| *i != drop_idx).map(|(_, l)| l.as_str()).collect();
        let raw = format!("{}\n", kept.join("\n"));
        assert!(!validate_log_bytes(raw.as_bytes(), &mut ctx).valid, "dropping line {drop_idx} must stay invalid");
    }

    // Randomized count conservation check on generated logs.
    let work = fresh_scratch("counts");
    let mut cas = CasStore::open(work.join("cas")).unwrap();
    let mut rng = 0xfeed_face_0000_0042u64;
    for case in 0u32..16 {
        let mut log = TestLog::start(
            TS0, format!("BD-042.20261208T120000Z.{case:08x}"), "BD-042",
            default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
        ).unwrap();
        let n = 1 + (splitmix64(&mut rng) % 6);
        let (mut ep, mut ef, mut enr) = (0u64, 0u64, 0u64);
        for j in 0..n {
            match splitmix64(&mut rng) % 3 {
                0 => {
                    ep += 1;
                    log.push_step(StepInput {
                        ts: TS1.into(), gate: None, stage: None, step: format!("s.p_{j}"), seed: Seed::None,
                        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
                        observed: Some(TypedValue::Bool(true)), cmp: "eq".into(), tolerance_id: None,
                        verdict: "PASS".into(), decision: "accepted".into(), reason: None,
                        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0.1".into(),
                    }).unwrap();
                }
                1 => {
                    ef += 1;
                    log.push_step(StepInput {
                        ts: TS1.into(), gate: None, stage: None, step: format!("s.f_{j}"), seed: Seed::None,
                        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
                        observed: Some(TypedValue::Bool(false)), cmp: "eq".into(), tolerance_id: None,
                        verdict: "FAIL".into(), decision: "refused".into(), reason: Some("failed".into()),
                        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0.1".into(),
                    }).unwrap();
                }
                _ => {
                    enr += 1;
                    log.push_step(StepInput {
                        ts: TS1.into(), gate: None, stage: None, step: format!("s.nr_{j}"), seed: Seed::None,
                        inputs: BTreeMap::new(), expected: None,
                        observed: None, cmp: "none".into(), tolerance_id: None,
                        verdict: "NOT-RUN".into(), decision: "none".into(), reason: Some("scheduled-window-closed".into()),
                        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0.1".into(),
                    }).unwrap();
                }
            }
        }
        let (bytes, rcpt) = log.finish(TS2, Some("1"), Some("scheduled-window-closed"), "replay", &mut cas, &ctx).unwrap();
        assert_eq!(rcpt.crash_pack.is_some(), ef > 0);
        let mut cctx = make_ctx(&flib);
        cctx.cas = Some(&cas);
        let rep = validate_log_bytes(&bytes, &mut cctx);
        assert!(rep.valid, "case {case} failed: {:?}", rep.failures);
        assert_eq!(rep.counts, (n, ep, ef, enr));
    }
    let _ = std::fs::remove_dir_all(&work);
}

// ---------------------------------------------------------------------------
// 3. Full 39-file golden corpus + capture_records INV-COUP-02 reviewer check
// ---------------------------------------------------------------------------

#[test]
fn golden_corpus_all_valid_early_invalid_v01_to_v22_and_capture_records() {
    let root = repo_root();
    let flib = GoldenFaultLib::new();

    // 6 valid goldens + companion crash pack JSON check.
    for name in ["minimal", "batch", "fault", "exec", "lab", "gym_commitment"] {
        let p = root.join(format!("data/fixtures/testlog/valid/{name}.ndjson"));
        let raw = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(&raw, &mut ctx);
        assert!(rep.valid, "valid/{name}.ndjson failed: {:?}", rep.failures);
        assert_eq!(rep.exit_code(), 0);
    }
    let cp_path = root.join("data/fixtures/testlog/valid/fault.ndjson.BD-042.20261208T120000Z.a1b2c3d4.crash_pack.json");
    let cp_raw = std::fs::read(&cp_path).expect("read companion crash pack");
    let cp_obj = CrashPack::from_bytes(&cp_raw).expect("parse companion crash pack with all 9 keys");
    assert_eq!(cp_obj.log_prefix.len(), 3);
    assert_eq!(CRASH_PACK_KEYS.len(), 9);

    // 6 early-bead shape goldens (BD-276 qualifies real logs later).
    for bead in ["BD-010", "BD-021", "BD-030", "BD-031", "BD-039", "BD-040"] {
        let p = root.join(format!("data/fixtures/testlog/early/{bead}.ndjson"));
        let raw = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(&raw, &mut ctx);
        assert!(rep.valid, "early/{bead}.ndjson failed: {:?}", rep.failures);
    }

    // All 22 isolated one-defect invalid goldens V-01..V-22 with exact seq, key, and rule.
    assert_eq!(RuleId::ALL.len(), 22);
    for rule in RuleId::ALL {
        let nd_path = root.join(format!("data/fixtures/testlog/invalid/{}.ndjson", rule.as_str()));
        let exp_path = root.join(format!("data/fixtures/testlog/invalid/{}.expected.json", rule.as_str()));
        let raw = std::fs::read(&nd_path).expect("read invalid ndjson");
        let exp_v = parse_source_json(&std::fs::read(&exp_path).expect("read expected json")).expect("parse expected");
        let exp_seq: u64 = match exp_v.get("seq") {
            Some(Value::Number(n)) => n.parse().unwrap(),
            other => panic!("bad expected seq for {}: {other:?}", rule.as_str()),
        };
        let exp_key = exp_v.get("key").and_then(Value::as_str).expect("expected key");
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(&raw, &mut ctx);
        assert!(!rep.valid, "{} unexpectedly validated", rule.as_str());
        assert_eq!(rep.exit_code(), 8, "{} exit", rule.as_str());
        assert!(!rep.failures.is_empty(), "{} empty failures", rule.as_str());
        assert!(
            rep.failures.iter().all(|f| f.rule == rule),
            "{} must isolate exclusively to {}, got {:?}",
            rule.as_str(),
            rule.as_str(),
            rep.failures
        );
        assert_eq!(rep.failures[0].seq, exp_seq, "{} seq mismatch: {:?}", rule.as_str(), rep.failures);
        assert_eq!(rep.failures[0].key, exp_key, "{} key mismatch: {:?}", rule.as_str(), rep.failures);
    }

    // GATE-COUP-03 protocol fixture: invalid (V-08) vs valid + replay_inputs.
    let p_inv = std::fs::read(root.join("data/fixtures/testlog/protocol/invalid.ndjson")).unwrap();
    let p_val = std::fs::read(root.join("data/fixtures/testlog/protocol/valid.ndjson")).unwrap();
    let mut pctx = make_ctx(&flib);
    let r_inv = validate_log_bytes(&p_inv, &mut pctx);
    assert_eq!(r_inv.exit_code(), 8);
    assert_eq!(r_inv.failures[0].rule, RuleId::V08);
    assert_eq!(r_inv.failures[0].rule.log_invalid_reason(), "log_invalid:V-08");
    let r_val = validate_log_bytes(&p_val, &mut pctx);
    assert!(r_val.valid, "{:?}", r_val.failures);
    // Rust trace_digest matches Python testlog_v1.py's pinned replay_inputs.json digest bit-for-bit.
    let rep_in = parse_source_json(&std::fs::read(root.join("data/fixtures/testlog/protocol/replay_inputs.json")).unwrap()).unwrap();
    assert_eq!(
        r_val.trace_digest.as_deref(),
        rep_in.get("valid_trace_digest_py").and_then(Value::as_str),
        "Rust and Python trace_digest must agree bit-for-bit"
    );

    // INV-COUP-02 capture_records.json: every record has captured_by != reviewer and matching digest.
    let cap_v = parse_source_json(&std::fs::read(root.join("data/fixtures/testlog/capture_records.json")).unwrap()).unwrap();
    let records = match cap_v.get("records") {
        Some(Value::Array(arr)) => arr,
        other => panic!("bad capture_records: {other:?}"),
    };
    assert_eq!(records.len(), 39, "expected 39 golden capture records");
    for rec in records {
        let author = rec.get("captured_by").and_then(Value::as_str).expect("captured_by");
        let reviewer = rec.get("reviewer").and_then(Value::as_str).expect("reviewer");
        assert_ne!(author, reviewer, "INV-COUP-02 requires reviewer != captured_by");
        let rel = rec.get("path").and_then(Value::as_str).expect("path");
        let exp_dig = rec.get("outputs_digest").and_then(Value::as_str).expect("outputs_digest");
        let actual_dig = b3(&std::fs::read(root.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}")));
        assert_eq!(actual_dig, exp_dig, "digest drift on {rel}");
    }
}

// ---------------------------------------------------------------------------
// 4. CAS crash-pack incomplete member (V-21), replay, cli_dispatch, & BD-097 gate_eval citation
// ---------------------------------------------------------------------------

#[test]
fn crash_pack_cas_incomplete_v21_replay_and_cli_dispatch() {
    let work = fresh_scratch("cp");
    let mut cas = CasStore::open(work.join("cas")).unwrap();
    let flib = GoldenFaultLib::new();
    let ctx = make_ctx(&flib);

    let rf = Refusal::new(221, "VintageUnspecified", "missing vintage", vec![], vec![]).unwrap();
    let env_line = Envelope::from_outcome("filing.show", None, Mode::Shadow, Err(rf))
        .unwrap()
        .encode_line()
        .unwrap();
    let env_file = work.join("rf.env");
    std::fs::write(&env_file, &env_line).unwrap();
    let helper = work.join("fix.sh");
    place_script(&helper, &format!("#!/bin/sh\ncat '{}'\nexit 3\n", env_file.display()));

    let mut inputs = default_inputs();
    inputs.insert("bin:testlog-fixture-bin".into(), hash_binary_file(&helper).unwrap());
    let cap = run_binary("testlog-fixture-bin", &helper, &[], &BTreeMap::new(), false, None, None).unwrap();

    let mut log = TestLog::start(
        TS0, RUN_ID, "BD-042", inputs, "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
    ).unwrap();
    log.push_step(StepInput {
        ts: TS1.into(), gate: None, stage: None, step: "exec.planted_fail".into(), seed: Seed::None,
        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
        observed: Some(TypedValue::Bool(false)), cmp: "eq".into(), tolerance_id: None,
        verdict: "FAIL".into(), decision: cap.suggested_decision.into(), reason: Some("planted".into()),
        refusal: cap.refusal.clone(), fault: None, exec: Some(cap.record.clone()),
        vt_ns: None, elapsed_ms: cap.elapsed_ms.clone(),
    }).unwrap();
    let (bytes, rcpt) = log.finish(TS2, Some("1"), None, "testlog replay <cp>", &mut cas, &ctx).unwrap();
    let cp_dig = rcpt.crash_pack.expect("crash_pack emitted");

    let bins = BTreeMap::from([("testlog-fixture-bin".into(), helper)]);
    let loaded_pack = CrashPack::load_from_cas(&cas, &cp_dig).expect("load crash pack from CAS");
    let replayed = replay_crash_pack(&loaded_pack, &bins).expect("replay ok");
    assert!(replayed.matched, "replay did not match: {replayed:?}");

    // Incomplete crash pack (missing `reproduce` key) stored in CAS -> V-21 when ctx.cas = Some(&cas).
    let (bad_cm, _) = cas.put_bytes(b"{\"manifest\":{}}").unwrap();
    let bad_cp_dig = format!("blake3:{}", bad_cm.root.to_hex());
    let mut lines = split_lines(&bytes);
    let mut end_v = parse_source_json(lines[2].as_bytes()).unwrap();
    replace_obj_key(&mut end_v, "crash_pack", Value::string(bad_cp_dig));
    lines[2] = encode_value_line(&end_v);
    let mut cas_ctx = make_ctx(&flib);
    cas_ctx.cas = Some(&cas);
    let bad_rep = validate_log_bytes(format!("{}\n", lines.join("\n")).as_bytes(), &mut cas_ctx);
    assert!(bad_rep.failures.iter().any(|f| f.rule == RuleId::V21), "{:?}", bad_rep.failures);

    // cli_dispatch subcommands: validate, digest, diff, schema, replay.
    let log_file = work.join("fail.ndjson");
    std::fs::write(&log_file, &bytes).unwrap();
    let p_str = log_file.to_string_lossy().into_owned();
    let (rc_val, _) = cli_dispatch(&["validate".into(), p_str.clone()], Some(&cas), &bins, &ctx);
    assert_eq!(rc_val, 0);
    let (rc_dig, out_dig) = cli_dispatch(&["digest".into(), p_str.clone()], Some(&cas), &bins, &ctx);
    assert_eq!(rc_dig, 0);
    assert!(out_dig.contains(&rcpt.trace_digest));
    let (rc_diff, _) = cli_dispatch(&["diff".into(), p_str.clone(), p_str], Some(&cas), &bins, &ctx);
    assert_eq!(rc_diff, 0);
    let (rc_sch, out_sch) = cli_dispatch(&["schema".into()], None, &bins, &ctx);
    assert_eq!(rc_sch, 0);
    assert_eq!(out_sch, testlog_json_schema());
    let (rc_rep, _) = cli_dispatch(&["replay".into(), cp_dig], Some(&cas), &bins, &ctx);
    assert_eq!(rc_rep, 0);

    // Ensure finish rejects invalid step (e.g. candidate expectation source -> V-19).
    let mut bad_log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
    ).unwrap();
    bad_log.push_step(StepInput {
        ts: TS1.into(), gate: None, stage: None, step: "check.cand".into(), seed: Seed::None,
        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "candidate:self".into())),
        observed: Some(TypedValue::Bool(true)), cmp: "eq".into(), tolerance_id: None,
        verdict: "PASS".into(), decision: "accepted".into(), reason: None,
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0.1".into(),
    }).unwrap();
    let err = bad_log.finish(TS2, Some("1"), None, "r", &mut cas, &ctx).unwrap_err();
    assert!(matches!(err, TestlogError::ValidationFailed(rep) if rep.failures.iter().any(|f| f.rule == RuleId::V19)));

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn cas_receipts_and_replay_reject_swapped_runs_and_changed_pack_members() {
    let work = fresh_scratch("cross-run");
    let mut cas = CasStore::open(work.join("cas")).unwrap();
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    ctx.expected_inputs = default_inputs();
    let make_run = |id: &str, cas: &mut CasStore| {
        let mut log = TestLog::start(
            TS0, id, "BD-042", default_inputs(), "h", "x86_64-linux", "m0",
            &b3(b"h"), &default_runner(), None,
        ).unwrap();
        for step in ["check.first", "check.later"] {
            log.push_step(StepInput {
                ts: TS1.into(), gate: None, stage: None, step: step.into(), seed: Seed::None,
                inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
                observed: Some(TypedValue::Bool(false)), cmp: "eq".into(), tolerance_id: None,
                verdict: "FAIL".into(), decision: "refused".into(), reason: Some("planted".into()),
                refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "1".into(),
            }).unwrap();
        }
        log.finish(TS2, Some("2"), None, "testlog replay", cas, &ctx).unwrap()
    };
    let (bytes, receipt) = make_run(RUN_ID, &mut cas);
    let (_, other) = make_run("BD-042.20261208T120000Z.00000002", &mut cas);
    assert_eq!(receipt.trace_digest, other.trace_digest);
    assert_ne!(receipt.crash_pack, other.crash_pack);
    assert_eq!(receipt.restore_verified(&cas, &ctx).unwrap(), bytes);
    let pack = CrashPack::load_from_cas(&cas, receipt.crash_pack.as_ref().unwrap()).unwrap();
    assert_eq!(pack.log_prefix.len(), 2);
    let bins = BTreeMap::new();
    let replay = replay_crash_pack(&pack, &bins).unwrap();
    assert!(replay.matched && replay.canonical_only);
    assert_eq!(replay.step, "check.first");

    let replay_args = ["replay".into(), receipt.crash_pack.clone().unwrap()];
    let mut replay_ctx = make_ctx(&flib);
    replay_ctx.require_exec_steps.insert("exec.after_failure".into());
    assert_eq!(cli_dispatch(&replay_args, Some(&cas), &bins, &replay_ctx).0, 0);
    replay_ctx.expected_bin_digests.insert("fplined".into(), b3(b"required daemon"));
    let (rc, result) = cli_dispatch(&replay_args, Some(&cas), &bins, &replay_ctx);
    assert_eq!(rc, 8);
    assert!(result.contains("binary manifest differs"), "{result}");

    // Both runs are genuine CAS objects with identical trace digests. Neither
    // the log, report nor the pack can be substituted in the other's receipt.
    for i in 0..5 {
        let mut forged = receipt.clone();
        match i {
            0 => forged.log_digest.clone_from(&other.log_digest),
            1 => forged.raw_log_digest.clone_from(&other.raw_log_digest),
            2 => forged.trace_digest.clone_from(&receipt.raw_log_digest),
            3 => forged.validator_report_digest.clone_from(&other.validator_report_digest),
            _ => forged.crash_pack.clone_from(&other.crash_pack),
        }
        assert!(forged.restore_verified(&cas, &ctx).is_err(), "accepted changed field {i}");
    }
    let mut stale = make_ctx(&flib);
    stale.expected_inputs.insert("registry".into(), b3(b"different registry"));
    let err = receipt.restore_verified(&cas, &stale).unwrap_err();
    assert!(matches!(err, TestlogError::ValidationFailed(r)
        if r.failures.len() == 1 && r.failures[0].rule == RuleId::V18
            && r.failures[0].seq == 0 && r.failures[0].key == "inputs.registry"));

    let check_citation = |reference: &str, cas: &CasStore| {
        let mut lines = split_lines(&bytes);
        let mut end = parse_source_json(lines[3].as_bytes()).unwrap();
        replace_obj_key(&mut end, "crash_pack", Value::string(reference));
        lines[3] = encode_value_line(&end);
        let mut check = make_ctx(&flib);
        check.cas = Some(cas);
        let report = validate_log_bytes(format!("{}\n", lines.join("\n")).as_bytes(), &mut check);
        assert_eq!(report.exit_code(), 8);
        assert_eq!(report.failures.len(), 1, "{:?}", report.failures);
        let fail = &report.failures[0];
        assert_eq!((fail.seq, fail.rule, fail.key.as_str()), (3, RuleId::V21, "crash_pack"));
    };
    check_citation(other.crash_pack.as_ref().unwrap(), &cas);
    for i in 0..9 {
        let mut bad = pack.clone();
        match i {
            0 => bad.seeds[1] = r#"{"kind":"lab","value":"7"}"#.into(),
            1 => bad.fault_recipe = "{}".into(),
            2 => bad.registry_digest = b3(b"other"),
            3 => bad.argvs.push(vec!["extra".into()]),
            4 => { bad.binary_digests.insert("xtask".into(), b3(b"wrong")); }
            5 => { bad.manifest.insert("fixtures".into(), b3(b"wrong")); }
            6 => bad.log_prefix.push(split_lines(&bytes)[2].clone()),
            7 => bad.log_prefix[1] = bad.log_prefix[1].replace(RUN_ID, "BD-042.20261208T120000Z.00000002"),
            _ => bad.log_prefix[1].push(' '),
        }
        let root = bad.store_in_cas(&mut cas).unwrap();
        check_citation(&root, &cas);
        assert!(replay_crash_pack(&bad, &bins).is_err(), "accepted replay mutation {i}");
        let (rc, out) = cli_dispatch(&["replay".into(), root], Some(&cas), &bins, &ctx);
        assert_eq!(rc, 8, "{out}");
    }
    let path = work.join("run.ndjson");
    std::fs::write(&path, &bytes).unwrap();
    let args = ["validate".into(), path.to_string_lossy().into_owned()];
    let (rc, msg) = cli_dispatch(&args, None, &bins, &ctx);
    assert_eq!(rc, 8);
    assert!(msg.contains("V-21"));
    ctx.cas = Some(&cas);
    assert_eq!(cli_dispatch(&args, None, &bins, &ctx).0, 0);
    assert_eq!(cli_dispatch(&["validate".into(), receipt.log_digest], None, &bins, &ctx).0, 0);
}

#[test]
fn multi_record_crash_pack_can_exceed_a_single_record() {
    let mut cas = CasStore::open(fresh_scratch("long-pack")).unwrap();
    let flib = GoldenFaultLib::new();
    let ctx = make_ctx(&flib);
    let mut log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0",
        &b3(b"h"), &default_runner(), None,
    ).unwrap();
    for (step, fail) in [("check.first", false), ("check.second", true)] {
        log.push_step(StepInput {
            ts: TS1.into(), gate: None, stage: None, step: step.into(), seed: Seed::None,
            inputs: BTreeMap::new(), expected: None,
            // Each string respects the 4096-byte scalar limit. Both records fit
            // individually while their combined prefix exceeds one MiB.
            observed: Some(TypedValue::List(vec![TypedValue::Str("a".repeat(4096)); 128])),
            cmp: "none".into(), tolerance_id: None,
            verdict: if fail { "FAIL" } else { "PASS" }.into(), decision: "measured".into(),
            reason: fail.then(|| "planted".into()), refusal: None, fault: None,
            exec: None, vt_ns: None, elapsed_ms: "1".into(),
        }).unwrap();
    }
    let (bytes, receipt) = log.finish(TS2, Some("2"), None, "testlog replay", &mut cas, &ctx).unwrap();
    let pack = CrashPack::load_from_cas(&cas, receipt.crash_pack.as_ref().unwrap()).unwrap();
    assert!(pack.to_canonical_bytes().len() > fpline_formats::testlog::MAX_RECORD_BYTES);
    assert_eq!(receipt.restore_verified(&cas, &ctx).unwrap(), bytes);
    assert_eq!(replay_crash_pack(&pack, &BTreeMap::new()).unwrap().step, "check.second");
}

#[test]
fn first_citation_integration_with_gate_eval_surfaces_log_invalid_v08() {
    let flib = GoldenFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let inv_raw = include_bytes!("../../../data/fixtures/testlog/protocol/invalid.ndjson");
    let inv_rep = validate_log_bytes(inv_raw, &mut ctx);
    assert_eq!(inv_rep.exit_code(), 8);
    let v_id = inv_rep.failures[0].rule.as_str().to_owned();
    assert_eq!(v_id, "V-08");

    let reg_dig = hash(b"bd042.gate_eval.reg");
    let anc_dig = hash(b"bd042.gate_eval.anc");
    let stage_key = StageKey::new("GATE-COUP-03", "m0-sample");
    let cat = GateCatalogue::new(
        "rev-1",
        reg_dig,
        vec![GateStageSpec {
            gate_id: "GATE-COUP-03".into(),
            stage: "m0-sample".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Pass,
            claim_kind: ClaimKind::K,
            permitted_outcomes: BTreeSet::from([OutcomeKind::Pass, OutcomeKind::Fail]),
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: "candidate".into(),
            required_scope: "m0".into(),
            forbidden_scopes: BTreeSet::new(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: false,
        }],
    )
    .expect("catalogue");
    let cut = CandidateCut {
        commit: "abc1234".into(),
        build_profile: "m0".into(),
        subject: "candidate".into(),
        anchor_id: "anc_0001".into(),
        anchor_digest: anc_dig,
        registry_digest: reg_dig,
        cut_seq: 10,
        cut_unix_secs: 1_796_731_200,
        required_stages: BTreeSet::from([stage_key.clone()]),
        requested_scopes: BTreeMap::new(),
        target_record_id: None,
    };

    let bad_cand = WitnessCandidate {
        record_id: "gtr_invalid_01".into(),
        seq: 1,
        recorded_at_unix_secs: 1_796_731_100,
        gate_id: "GATE-COUP-03".into(),
        stage: "m0-sample".into(),
        commit: "abc1234".into(),
        build_profile: "m0".into(),
        subject: "candidate".into(),
        scope: "m0".into(),
        registry_digest: reg_dig,
        anchor_id: "anc_0001".into(),
        anchor_digest: anc_dig,
        witness_anchor_seq: 10,
        claim_kind: ClaimKind::K,
        outcome: WitnessOutcome::Pass,
        measured_denominators: 1,
        log_state: LogValidationState::Invalid {
            violation_id: v_id,
            detail: inv_rep.failures[0].detail.clone(),
        },
        witness_digest: hash(inv_raw),
        prerequisite_witnesses: BTreeMap::new(),
        prerequisite_equivalences: BTreeMap::new(),
        equivalence_proof: None,
        owner_decision_id: None,
        pre_exclusion: None,
    };
    let report_bad = evaluate_gates(&cat, &cut, std::slice::from_ref(&bad_cand), &[], &[]).expect("eval bad");
    assert!(!report_bad.all_satisfied);
    let st_bad = &report_bad.stages[&stage_key];
    assert!(!st_bad.satisfied);
    assert_eq!(
        st_bad.missing_reason.as_ref().map(|m| m.code_token()),
        Some("log_invalid:V-08".to_owned())
    );

    // Exercise every isolated diagnostic at the candidate boundary. No invalid
    // citation may create a CAS log or qualify the stage.
    let mut cas = CasStore::open(fresh_scratch("citation-cas")).unwrap();
    for rule in RuleId::ALL {
        let file = repo_root().join(format!("data/fixtures/testlog/invalid/{}.ndjson", rule.as_str()));
        let raw = std::fs::read(&file).unwrap();
        let TestlogError::ValidationFailed(rep) = append_validated_log(&raw, &mut cas, &ctx).unwrap_err() else {
            panic!("expected a validator report for {rule:?}");
        };
        assert_eq!(rep.exit_code(), 8);
        assert!(!rep.failures.is_empty() && rep.failures.iter().all(|f| f.rule == rule));
        assert!(cas.open_verified(fpline_object::build_merkle_layout(&raw).root).is_err());
        let rejected = WitnessCandidate {
            log_state: LogValidationState::Invalid {
                violation_id: rep.failures[0].rule.as_str().to_owned(),
                detail: rep.failures[0].detail.clone(),
            },
            witness_digest: hash(&raw),
            ..bad_cand.clone()
        };
        let eval = evaluate_gates(&cat, &cut, &[rejected], &[], &[]).unwrap();
        let stage = &eval.stages[&stage_key];
        assert!(!eval.all_satisfied && !stage.satisfied && stage.selected_record_id.is_none());
        assert_eq!(stage.missing_reason.as_ref().unwrap().code_token(), rule.log_invalid_reason());
    }

    // Independently validate the valid protocol sample and confirm stage qualifies.
    let val_raw = include_bytes!("../../../data/fixtures/testlog/protocol/valid.ndjson");
    let val_rep = validate_log_bytes(val_raw, &mut ctx);
    assert!(val_rep.valid);
    let receipt = append_validated_log(val_raw, &mut cas, &ctx).unwrap();
    let root = fpline_object::build_merkle_layout(val_raw).root;
    let state = receipt.verify_for_gate(&cas, &ctx).unwrap();
    assert_eq!(state, LogValidationState::Valid {
        log_digest: root,
        trace_digest: trace_digest_bytes(val_raw).unwrap(),
    });
    let good_cand = WitnessCandidate {
        record_id: "gtr_valid_02".into(),
        seq: 2,
        recorded_at_unix_secs: 1_796_731_150,
        gate_id: "GATE-COUP-03".into(),
        stage: "m0-sample".into(),
        commit: "abc1234".into(),
        build_profile: "m0".into(),
        subject: "candidate".into(),
        scope: "m0".into(),
        registry_digest: reg_dig,
        anchor_id: "anc_0001".into(),
        anchor_digest: anc_dig,
        witness_anchor_seq: 10,
        claim_kind: ClaimKind::K,
        outcome: WitnessOutcome::Pass,
        measured_denominators: 1,
        log_state: state,
        witness_digest: hash(val_raw),
        prerequisite_witnesses: BTreeMap::new(),
        prerequisite_equivalences: BTreeMap::new(),
        equivalence_proof: None,
        owner_decision_id: None,
        pre_exclusion: None,
    };
    let report_good = evaluate_gates(&cat, &cut, &[good_cand], &[], &[]).expect("eval good");
    assert!(report_good.all_satisfied);
    assert!(report_good.stages[&stage_key].witness_digests.contains(&root));
}

#[test]
fn wave16_audit_regressions_v01_to_v22_and_replay_security() {
    let work = fresh_scratch("w16_reg");
    let mut cas = CasStore::open(work.join("cas")).unwrap();
    let flib = GoldenFaultLib::new();
    let base_bytes = build_minimal_bytes(&mut cas, &flib);
    let base = split_lines(&base_bytes);
    let mut ctx = make_ctx(&flib);

    // W15-CP-1: ValidationReport carries both flat `log_digest` and `FMT-CAS-1` `cas_root`.
    let rep_base = validate_log_bytes(&base_bytes, &mut ctx);
    assert!(rep_base.valid);
    assert_eq!(rep_base.log_digest, b3(&base_bytes));
    let expected_cas = format!("blake3:{}", fpline_object::build_merkle_layout(&base_bytes).root.to_hex());
    assert_eq!(rep_base.cas_root, expected_cas);
    assert!(rep_base.to_ndjson_line().contains("\"cas_root\":\"blake3:"));

    // W15-CP-2: raw JSON `-0.0` & `-0e0` -> V-17; unquoted NaN -> V-17; quoted "Infinity" on malformed line -> V-02.
    let raw_neg0 = base[1].replace("\"elapsed_ms\":1.25", "\"elapsed_ms\":-0.0");
    let r_neg0 = validate_log_bytes(format!("{}\n{raw_neg0}\n{}\n", base[0], base[2]).as_bytes(), &mut ctx);
    assert!(r_neg0.failures.iter().any(|f| f.rule == RuleId::V17), "{:?}", r_neg0.failures);
    let mut f64_sci = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut f64_sci, "observed", Value::Object(vec![
        ("t".into(), Value::string("f64")), ("v".into(), Value::string("-0e0")), ("bits".into(), Value::string("0000000000000000")),
    ]));
    let r_sci = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&f64_sci), base[2]).as_bytes(), &mut ctx);
    assert!(r_sci.failures.iter().any(|f| f.rule == RuleId::V17), "{:?}", r_sci.failures);
    let malformed_quoted_inf = format!("{}\n{{\"note\":\"Infinity\" bad}}\n{}\n", base[0], base[2]);
    let r_qinf = validate_log_bytes(malformed_quoted_inf.as_bytes(), &mut ctx);
    assert!(r_qinf.failures.iter().any(|f| f.rule == RuleId::V02) && r_qinf.failures.iter().all(|f| f.rule != RuleId::V17), "{:?}", r_qinf.failures);

    // W15-CP-3: non-public blake3 lane digest & typed {"t":"str","v":"restricted"} lane fail V-15.
    let restricted = Label::new(vec![Restriction::NonPublicTf]).unwrap();
    let restricted_dig = format!("blake3:{}", restricted.digest().to_hex());
    for lane_val in [TypedValue::Str("restricted".into()), TypedValue::Str(restricted_dig)] {
        let mut s = parse_source_json(base[1].as_bytes()).unwrap();
        replace_obj_key(&mut s, "observed", TypedValue::Map(BTreeMap::from([("lane".into(), lane_val)])).to_value());
        let rep = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s), base[2]).as_bytes(), &mut ctx);
        assert!(rep.failures.iter().any(|f| f.rule == RuleId::V15), "{:?}", rep.failures);
    }

    // W15-CP-5: secret inside crash_pack reproduce_cmd fails BEFORE writing to CAS.
    let mut sec_log = TestLog::start(
        TS0, RUN_ID, "BD-042", default_inputs(), "h", "x86_64-linux", "m0", &b3(b"h"), &default_runner(), None,
    ).unwrap();
    sec_log.push_step(StepInput {
        ts: TS1.into(), gate: None, stage: None, step: "check.fail".into(), seed: Seed::None,
        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
        observed: Some(TypedValue::Bool(false)), cmp: "eq".into(), tolerance_id: None,
        verdict: "FAIL".into(), decision: "refused".into(), reason: Some("boom".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "1".into(),
    }).unwrap();
    let secret_cmd = ["export T=gho_", "1234567890abcdefghijklmnopqrstuvwxyz"].concat();
    let err = sec_log.finish(TS2, Some("2"), None, &secret_cmd, &mut cas, &ctx).unwrap_err();
    assert!(matches!(err, TestlogError::ValidationFailed(ref r) if r.failures.iter().any(|f| f.rule == RuleId::V14)), "{err:?}");

    // W15-CP-6: 0-stage gate rejects synthetic "default"; template stage matches concrete segment.
    let mut s_def = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_def, "gate", Value::string("GATE-COUP-03"));
    replace_obj_key(&mut s_def, "stage", Value::string("default"));
    let r_def = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_def), base[2]).as_bytes(), &mut ctx);
    assert!(r_def.failures.iter().any(|f| f.rule == RuleId::V07), "{:?}", r_def.failures);
    let mut s_tpl = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_tpl, "gate", Value::string("KILL-DONATE"));
    replace_obj_key(&mut s_tpl, "stage", Value::string("M6/cards/tranche-01"));
    let r_tpl = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_tpl), base[2]).as_bytes(), &mut ctx);
    assert!(r_tpl.valid, "template stage should validate: {:?}", r_tpl.failures);

    // W15-CP-7: non-exec replay explicitly sets canonical_only = true.
    let cp_raw = std::fs::read(repo_root().join("data/fixtures/testlog/valid/fault.ndjson.BD-042.20261208T120000Z.a1b2c3d4.crash_pack.json")).unwrap();
    let cp = CrashPack::from_bytes(&cp_raw).unwrap();
    let rr = replay_crash_pack(&cp, &BTreeMap::new()).unwrap();
    assert!(rr.matched && rr.canonical_only && rr.reproduced_outcome == "canonical_roundtrip_only");

    // W15-CP-9: progress-only NDJSON EOF classifies as TransportLoss.
    let prog = b"{\"v\":1,\"event\":\"progress\",\"verb\":\"filing.show\"}\n";
    let (prec, _, _) = classify_exec_output("fpline", &b3(b"b"), vec![], BTreeMap::new(), Some(0), None, prog, false, None);
    assert_eq!(prec.outcome, ExecOutcome::TransportLoss);

    // W15-CP-10: gho_/github_pat_ secrets detected; secret in map key triggers V-14.
    assert!(is_secret_hit(&["gho_", "1234567890abcdefghijklmnopqrstuvwxyz"].concat()));
    assert!(is_secret_hit(&["github_pat_", "11ABCDEFGH2233445566778899"].concat()));
    let mut s_key = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_key, "observed", TypedValue::Map(BTreeMap::from([
        (["ghs_", "1234567890abcdefghijklmnopqrstuvwxyz"].concat(), TypedValue::Bool(true)),
    ])).to_value());
    let r_key = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_key), base[2]).as_bytes(), &mut ctx);
    assert!(r_key.failures.iter().any(|f| f.rule == RuleId::V14), "{:?}", r_key.failures);

    // W15-CP-12: non-canonical elapsed_ms -> V-20; seed.range lo > hi -> V-02; run.start verdict FAIL -> V-05.
    let trailing_el = base[1].replace("\"elapsed_ms\":1.25", "\"elapsed_ms\":1.50");
    let r_el = validate_log_bytes(format!("{}\n{trailing_el}\n{}\n", base[0], base[2]).as_bytes(), &mut ctx);
    assert!(r_el.failures.iter().any(|f| f.rule == RuleId::V20), "{:?}", r_el.failures);
    let mut s_rng = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_rng, "seed", Seed::Generator { value: 5, range: Some((10, 2)) }.to_value());
    let r_rng = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_rng), base[2]).as_bytes(), &mut ctx);
    assert!(r_rng.failures.iter().any(|f| f.rule == RuleId::V02 && f.key == "seed.range"), "{:?}", r_rng.failures);
    let mut s_start = parse_source_json(base[0].as_bytes()).unwrap();
    replace_obj_key(&mut s_start, "verdict", Value::string("FAIL"));
    replace_obj_key(&mut s_start, "reason", Value::string("bad"));
    let r_st = validate_log_bytes(format!("{}\n{}\n{}\n", encode_value_line(&s_start), base[1], base[2]).as_bytes(), &mut ctx);
    assert!(r_st.failures.iter().any(|f| f.rule == RuleId::V05 && f.key == "verdict"), "{:?}", r_st.failures);

    // W15-CP-13: schema with extra arg -> exit 2; blake3: without CAS -> CAS error.
    let (rc_sch_bad, _) = cli_dispatch(&["schema".into(), "extra".into()], None, &BTreeMap::new(), &ctx);
    assert_eq!(rc_sch_bad, 2);
    let (rc_b3, out_b3) = cli_dispatch(&["validate".into(), b3(b"x")], None, &BTreeMap::new(), &ctx);
    assert_eq!(rc_b3, 8);
    assert!(out_b3.contains("CAS store required"), "{out_b3}");

    // W16-TL-2: left word boundary eliminates task-/disk- false positives; catches case-insensitive bearer + PEM headers.
    assert!(!fpline_coupon::testlog::is_secret_hit("task-graph-0123456789abcdef"));
    assert!(!fpline_coupon::testlog::is_secret_hit("disk-flush-0123456789abcdef"));
    assert!(fpline_coupon::testlog::is_secret_hit("sk-0123456789abcdef"));
    assert!(fpline_coupon::testlog::is_secret_hit("bearer AbCdEf0123456789+/==xyz"));
    assert!(fpline_coupon::testlog::is_secret_hit(&["-----BEGIN ", "ENCRYPTED PRIVATE KEY-----"].concat()));
    assert!(fpline_coupon::testlog::is_secret_hit(&["-----BEGIN ", "DSA PRIVATE KEY-----"].concat()));
    assert!(fpline_coupon::testlog::is_secret_hit(&["-----BEGIN ", "PGP PRIVATE KEY BLOCK-----"].concat()));

    // W16-TL-1: spoofed `t: "redacted"` with extra key cannot mask unredacted restricted lane.
    let mut s_red = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_red, "observed", Value::Object(vec![
        ("t".into(), Value::string("redacted")),
        ("digest".into(), Value::string(b3(b"x"))),
        ("lane".into(), Value::string("mnpi")),
        ("leak".into(), Value::string("clear")),
    ]));
    let r_red = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_red), base[2]).as_bytes(), &mut ctx);
    assert!(r_red.failures.iter().any(|f| f.rule == RuleId::V15), "{:?}", r_red.failures);

    // W16-TL-4: NOT-RUN on an unknown gate reports V-07 only (no duplicate V-22).
    let mut s_ug = parse_source_json(base[1].as_bytes()).unwrap();
    replace_obj_key(&mut s_ug, "gate", Value::string("GATE-DOES-NOT-EXIST-99"));
    replace_obj_key(&mut s_ug, "verdict", Value::string("NOT-RUN"));
    replace_obj_key(&mut s_ug, "reason", Value::string("some_reason"));
    let r_ug = validate_log_bytes(format!("{}\n{}\n{}\n", base[0], encode_value_line(&s_ug), base[2]).as_bytes(), &mut ctx);
    assert!(r_ug.failures.iter().any(|f| f.rule == RuleId::V07 && f.seq == 1), "{:?}", r_ug.failures);
    assert!(!r_ug.failures.iter().any(|f| f.rule == RuleId::V22 && f.seq == 1), "{:?}", r_ug.failures);

    // W16-TL-5: whitespace-only blank lines between progress frames still classify as truncated progress-only.
    let (ex_ws, _, _) = fpline_coupon::testlog::classify_exec_output(
        "fpline",
        &b3(b"bin"),
        vec!["fpline".into()],
        BTreeMap::new(),
        Some(0),
        None,
        b"{\"event\":\"progress\"}\n   \n",
        false,
        None,
    );
    assert_eq!(ex_ws.outcome, fpline_coupon::testlog::ExecOutcome::TransportLoss);

    let _ = std::fs::remove_dir_all(&work);
}
