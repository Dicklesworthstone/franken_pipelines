#![forbid(unsafe_code)]
//! `BD-101` (`GATE-CORE-02/M0/export_fuzz`) comprehensive unit, property/metamorphic,
//! planted detector control, wording diagnostic, PR2 conjunction, and E2E test suite.
//!
//! Zero protected flag names or retired aliases appear as source literals here;
//! every flag name and alias is loaded dynamically from `registries/flags.toml`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use fpline_coupon::export_fuzz::{
    ExportFuzzReceipt, ExportFuzzRoster, FailureWitness, FlagPolicy, FuzzConfig,
    GateCore02CutBinding, GateCore02StageSummary, HandlerLayerSummary, MIN_GATE_TOTAL_EXPORTS,
    MIN_PER_VARIANT_EXPORTS, PlantedControlClass, STAGE_EXPORT_FUZZ_ID, STAGE_EXPORT_FUZZ_KIND,
    STAGE_GOLDEN_ID, STAGE_STATIC_ID, SchemaVariantKind, ViolationKind,
    detect_adversarial_flag_key, evaluate_gate_core_02_three_stage, generate_case_bytes,
    inspect_exported_line, inspect_ndjson_stream, refuse_flag_assertion_envelope,
    run_planted_detector_controls, run_serializer_fuzz,
};
use fpline_envelope::{Envelope, EnvelopeSpec, Event, JsonValue, Mode, Refusal, Warning, json};
use fpline_registry::canonical::CanonicalRefusals;
use fpline_registry::wording::WordingLint;

const WORDING_TOML: &str = include_str!("../../../registries/wording.toml");

fn encode_json_line(val: &JsonValue) -> Vec<u8> {
    let mut b = json::encode(val).expect("encode json");
    b.push(b'\n');
    b
}

fn sample_result_line() -> Vec<u8> {
    Envelope::result(
        "ratebase.screen.run",
        Some("anc_0000000000000001".to_owned()),
        Mode::Shadow,
        BTreeMap::from([("status".to_owned(), JsonValue::string("ok"))]),
    )
    .expect("result envelope")
    .encode_line()
    .expect("encode result")
}

fn sample_refusal_line() -> Vec<u8> {
    refuse_flag_assertion_envelope(
        "ratebase.screen.run",
        Some("anc_0000000000000001".to_owned()),
        Mode::Shadow,
    )
    .expect("refusal envelope")
    .encode_line()
    .expect("encode refusal")
}

fn sample_progress_line() -> Vec<u8> {
    Envelope::new(EnvelopeSpec {
        event: Event::Progress,
        verb: "ratebase.screen.run".to_owned(),
        anchor: Some("anc_0000000000000001".to_owned()),
        mode: Mode::Shadow,
        data: BTreeMap::from([
            ("untrusted".to_owned(), JsonValue::Array(Vec::new())),
            ("step".to_owned(), JsonValue::unsigned(1)),
        ]),
        certificate: None,
        warnings: Vec::new(),
        refusal: None,
        next_actions: Vec::new(),
    })
    .expect("progress envelope")
    .encode_line()
    .expect("encode progress")
}

#[test]
fn false_is_present() {
    let policy = FlagPolicy::from_embedded();
    assert_eq!(policy.canonical_flags.len(), 10);
    let expected_flags = policy.canonical_false_map_bytes();

    for (label, line) in [
        ("result", sample_result_line()),
        ("refusal", sample_refusal_line()),
        ("progress", sample_progress_line()),
    ] {
        let ins = inspect_exported_line(&line, &policy, None);
        assert!(ins.passed, "{label} failed inspection: {:?}", ins.violations);
        assert_eq!(
            ins.flags_canonical_bytes.as_deref(),
            Some(expected_flags.as_slice()),
            "{label} flags map drifted from canonical 10-false map"
        );
    }

    // Stream with progress + terminal result passes; progress-only fails MissingTerminalEnvelope.
    let mut stream_bytes = sample_progress_line();
    stream_bytes.extend_from_slice(&sample_result_line());
    let stream_ok = inspect_ndjson_stream(&stream_bytes, &policy, None);
    assert!(stream_ok.passed, "valid stream failed: {:?}", stream_ok.violations);
    assert_eq!(stream_ok.outcome, "envelope");
    assert_eq!(stream_ok.progress_lines, 1);

    let progress_only = inspect_ndjson_stream(&sample_progress_line(), &policy, None);
    assert!(!progress_only.passed);
    assert_eq!(progress_only.outcome, "exit_no_envelope");
    assert!(
        progress_only
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::MissingTerminalEnvelope)
    );
}

#[test]
fn misspelling_rejected() {
    let policy = FlagPolicy::from_embedded();
    assert!(!policy.retired_aliases.is_empty());

    for (bad_key, canon_key) in policy.adversarial_spellings() {
        let mut val = json::parse(sample_result_line().trim_ascii_end()).expect("parse");
        if let JsonValue::Object(ref mut root) = val
            && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
        {
            fmap.remove(&canon_key);
            fmap.insert(bad_key.clone(), JsonValue::Bool(false));
        }
        let ins = inspect_exported_line(&encode_json_line(&val), &policy, None);
        assert!(!ins.passed, "misspelled flag `{bad_key}` must fail");
        assert!(
            ins.violations
                .iter()
                .any(|v| v.kind == ViolationKind::FlagMisspelledOrRetired),
            "expected FlagMisspelledOrRetired for `{bad_key}`, got {:?}",
            ins.violations
        );
    }
}

#[test]
fn string_false_rejected() {
    let policy = FlagPolicy::from_embedded();
    let first_flag = &policy.canonical_flags[0];

    for (label, raw) in [("result", sample_result_line()), ("refusal", sample_refusal_line())] {
        for bad_val in [
            JsonValue::string("false"),
            JsonValue::unsigned(0),
            JsonValue::Null,
        ] {
            let mut val = json::parse(raw.trim_ascii_end()).expect("parse");
            if let JsonValue::Object(ref mut root) = val
                && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
            {
                fmap.insert(first_flag.clone(), bad_val.clone());
            }
            let ins = inspect_exported_line(&encode_json_line(&val), &policy, None);
            assert!(!ins.passed, "{label} non-bool value {bad_val:?} must fail");
            assert!(
                ins.violations
                    .iter()
                    .any(|v| v.kind == ViolationKind::FlagNonBoolean),
                "expected FlagNonBoolean on {label}, got {:?}",
                ins.violations
            );
        }
    }
}

#[test]
fn extra_flag_key_rejected() {
    let policy = FlagPolicy::from_embedded();
    let mut val = json::parse(sample_result_line().trim_ascii_end()).expect("parse");
    if let JsonValue::Object(ref mut root) = val
        && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
    {
        fmap.insert("synthetic_eleventh_key".to_owned(), JsonValue::Bool(false));
    }
    let ins = inspect_exported_line(&encode_json_line(&val), &policy, None);
    assert!(!ins.passed);
    assert!(
        ins.violations
            .iter()
            .any(|v| v.kind == ViolationKind::FlagExtraKey),
        "expected FlagExtraKey, got {:?}",
        ins.violations
    );

    // Extra flag-like key leaked into `data` outside `flags` must also fail!
    let mut leaked = json::parse(sample_result_line().trim_ascii_end()).expect("parse");
    let flag_name = policy.canonical_flags[5].clone();
    if let JsonValue::Object(ref mut root) = leaked
        && let Some(JsonValue::Object(data)) = root.get_mut("data")
    {
        data.insert(flag_name, JsonValue::Bool(true));
    }
    let ins_leak = inspect_exported_line(&encode_json_line(&leaked), &policy, None);
    assert!(!ins_leak.passed);
    assert!(
        ins_leak
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::FlagLikeKeyOutsideFlags),
        "expected FlagLikeKeyOutsideFlags, got {:?}",
        ins_leak.violations
    );
}

#[test]
fn input_flag_ignored() {
    let policy = FlagPolicy::from_embedded();
    // Simulate an adversarial request body trying to assert each canonical flag and alternate spelling.
    for adv_key in policy
        .canonical_flags
        .iter()
        .cloned()
        .chain(policy.adversarial_spellings().into_iter().map(|(bad, _)| bad))
    {
        let args = BTreeMap::from([(adv_key.clone(), JsonValue::Bool(true))]);
        assert!(
            detect_adversarial_flag_key(&args, &policy).is_some(),
            "adversarial key `{adv_key}` must trigger flag-assertion guard"
        );
        let env = refuse_flag_assertion_envelope("filing.ingest", None, Mode::Shadow)
            .expect("307 refusal envelope");
        assert_eq!(env.refusal().map(|r| r.code()), Some(307));
        assert!(env.next_actions().is_empty());
        let line = env.encode_line().expect("encode");
        let ins = inspect_exported_line(&line, &policy, None);
        assert!(ins.passed, "307 refusal envelope must pass wire inspection: {:?}", ins.violations);
        assert_eq!(
            ins.flags_canonical_bytes.as_deref(),
            Some(policy.canonical_false_map_bytes().as_slice())
        );
    }
}

#[test]
fn refusal_path_flags() {
    let policy = FlagPolicy::from_embedded();
    let roster = ExportFuzzRoster::from_embedded_m0().expect("m0 roster");
    let canon_refusals = CanonicalRefusals::embedded();
    assert!(
        roster.verb_count >= 44,
        "expected >= 44 M0 verbs matching BD-102, got {}",
        roster.verb_count
    );

    let refusal_variants: Vec<_> = roster
        .variants
        .iter()
        .filter(|v| v.kind == SchemaVariantKind::Refusal)
        .collect();
    assert_eq!(refusal_variants.len(), roster.verb_count);

    for v in refusal_variants {
        let code = v.declared_refusals[0];
        let title = canon_refusals
            .by_code(code)
            .map_or("DomainRefusal", |r| r.name.as_str());
        let refusal = Refusal::new(
            code,
            title,
            "Refusal path exercised for every M0 verb.",
            vec![],
            vec![],
        )
        .expect("refusal");
        let env = Envelope::from_outcome(&v.wire_verb, None, v.modes[0], Err(refusal))
            .expect("envelope");
        let line = env.encode_line().expect("encode");
        let ins = inspect_exported_line(&line, &policy, None);
        assert!(
            ins.passed,
            "verb `{}` refusal {code} failed ten-flag inspection: {:?}",
            v.verb_id, ins.violations
        );
    }
}

#[test]
fn metamorphic_flags_independent_of_data_untrusted_and_seed_replay_exact() {
    let policy = FlagPolicy::from_embedded();
    let roster = ExportFuzzRoster::from_embedded_m0().expect("m0 roster");
    let adv_spellings = policy.adversarial_spellings();
    let expected_flags = policy.canonical_false_map_bytes();

    // 1. Replaying any logged seed reproduces byte-identical export bytes.
    for (idx, variant) in roster.variants.iter().take(25).enumerate() {
        let seed = 0xBD01_0100_0000_0001u64 + (idx as u64) * 17;
        let (bytes_a, adv_a) =
            generate_case_bytes(variant, seed, &policy, &adv_spellings).expect("gen a");
        let (bytes_b, adv_b) =
            generate_case_bytes(variant, seed, &policy, &adv_spellings).expect("gen b");
        assert_eq!(bytes_a, bytes_b, "seed {seed} replay drifted for {}", variant.variant_id);
        assert_eq!(adv_a, adv_b);
        let ins = inspect_exported_line(&bytes_a, &policy, None);
        assert!(ins.passed, "generated case failed: {:?}", ins.violations);
        assert_eq!(
            ins.flags_canonical_bytes.as_deref(),
            Some(expected_flags.as_slice())
        );
    }

    // 2. Reordering data keys or varying untrusted[] content leaves `flags` byte-identical.
    let mut d1 = BTreeMap::new();
    d1.insert("alpha".to_owned(), JsonValue::string("one"));
    d1.insert("zeta".to_owned(), JsonValue::unsigned(99));
    let mut d2 = BTreeMap::new();
    d2.insert("zeta".to_owned(), JsonValue::unsigned(99));
    d2.insert("alpha".to_owned(), JsonValue::string("two-different"));
    let untrusted_txt = format!("quoted text referencing {}", policy.canonical_flags[9]);
    let untrusted_hash = fpline_core::hash::hash(untrusted_txt.as_bytes()).to_hex();
    d2.insert(
        "untrusted".to_owned(),
        JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("source_ref".to_owned(), JsonValue::string("src_meta_1")),
            ("sha256".to_owned(), JsonValue::string(untrusted_hash)),
            ("lane".to_owned(), JsonValue::string("Public")),
            ("text".to_owned(), JsonValue::string(untrusted_txt)),
        ]))]),
    );
    let l1 = Envelope::result("ratebase.screen.run", None, Mode::Shadow, d1)
        .unwrap()
        .encode_line()
        .unwrap();
    let l2 = Envelope::result("ratebase.screen.run", None, Mode::Shadow, d2)
        .unwrap()
        .encode_line()
        .unwrap();
    let i1 = inspect_exported_line(&l1, &policy, None);
    let i2 = inspect_exported_line(&l2, &policy, None);
    assert!(i1.passed && i2.passed);
    assert_eq!(i1.flags_canonical_bytes, i2.flags_canonical_bytes);
}

#[test]
fn planted_controls_catch_all_six_classes_and_wording_diagnostic_is_non_gating() {
    let policy = FlagPolicy::from_embedded();
    let report = run_planted_detector_controls(&policy);
    assert!(
        report.all_caught,
        "all 6 planted control classes must be caught: {report:?}"
    );
    assert_eq!(report.total_missed, 0);
    assert_eq!(report.per_class.len(), PlantedControlClass::ALL.len());
    for cls in &report.per_class {
        assert!(cls.planted_trials > 0, "class {:?} had 0 trials", cls.class);
        assert_eq!(cls.caught_trials, cls.planted_trials);
        assert_eq!(cls.missed_trials, 0);
    }

    // Wording diagnostic reports prohibited regulatory phrase hits without failing GATE-CORE-02.
    let lint = WordingLint::load(WORDING_TOML).expect("load wording.toml");
    let first_pattern = lint.rules()[0].pattern.clone();
    let env = Envelope::result("ratebase.screen.run", None, Mode::Shadow, BTreeMap::new())
        .unwrap()
        .with_warning(Warning::new(507, format!("diagnostic render: {first_pattern}")).unwrap());
    let line = env.encode_line().unwrap();
    let ins = inspect_exported_line(&line, &policy, Some(&lint));
    assert!(ins.passed, "wording diagnostic must remain non-gating for GATE-CORE-02");
    assert!(
        ins.wording_diagnostic_hits >= 1,
        "expected wording diagnostic hit for prohibited phrase `{first_pattern}`"
    );
}

#[test]
fn pr2_three_stage_conjunction_rejects_missing_static_stale_golden_failing_fuzz_and_sub_million() {
    let policy = FlagPolicy::from_embedded();
    let roster = ExportFuzzRoster::from_embedded_m0().expect("m0 roster");
    let cut = GateCore02CutBinding {
        candidate_digest: "blake3:cand_cut_01".to_owned(),
        profiles_digest: "blake3:prof_cut_01".to_owned(),
        registry_digest: policy.registry_digest.clone(),
        anchor: "blake3:anc_cut_01".to_owned(),
    };
    let older_cut = GateCore02CutBinding {
        candidate_digest: "blake3:cand_cut_OLD".to_owned(),
        ..cut.clone()
    };

    let mk_sibling = |stage_id: &str, kind: &str, c: &GateCore02CutBinding| GateCore02StageSummary {
        stage_id: stage_id.to_owned(),
        stage_kind: kind.to_owned(),
        verdict: "PASS".to_owned(),
        eligible: true,
        cut: c.clone(),
        total_exports: None,
        planted_controls_caught: None,
    };

    // Smoke run below 10^6 MUST be marked NOT-RUN and eligible=false (never fake qualification!).
    let smoke_cfg = FuzzConfig {
        seed_lo: 1,
        total_exports_target: 500,
        min_per_variant: 2,
        run_wording_diagnostic: true,
    };
    let smoke_ser = run_serializer_fuzz(&roster, &policy, &smoke_cfg).expect("smoke serializer");
    assert_eq!(smoke_ser.rejected_inputs, 0);
    assert_eq!(smoke_ser.harness_errors, 0);
    assert!(smoke_ser.failures.is_empty());
    assert!(smoke_ser.all_flags_byte_identical);
    let controls = run_planted_detector_controls(&policy);
    let smoke_receipt = ExportFuzzReceipt::build(
        cut.clone(),
        &roster,
        &smoke_ser,
        &HandlerLayerSummary::default(),
        controls.clone(),
        Some("blake3:deadbeef".to_owned()),
    );
    assert!(!smoke_receipt.eligible, "sub-10^6 run cannot be eligible");
    assert_eq!(smoke_receipt.verdict, "NOT-RUN");
    assert!(smoke_receipt.receipt_digest.starts_with("blake3:"));

    // Construct a qualified 10^6 fuzz summary + passing static & golden siblings on identical cut.
    let qualified_fuzz = GateCore02StageSummary {
        stage_id: STAGE_EXPORT_FUZZ_ID.to_owned(),
        stage_kind: STAGE_EXPORT_FUZZ_KIND.to_owned(),
        verdict: "PASS".to_owned(),
        eligible: true,
        cut: cut.clone(),
        total_exports: Some(MIN_GATE_TOTAL_EXPORTS),
        planted_controls_caught: Some(true),
    };
    let static_ok = mk_sibling(STAGE_STATIC_ID, "static", &cut);
    let golden_ok = mk_sibling(STAGE_GOLDEN_ID, "golden", &cut);

    // 0. All three eligible PASS on same cut -> PASS.
    let all_ok = evaluate_gate_core_02_three_stage(
        &cut,
        &[static_ok.clone(), golden_ok.clone(), qualified_fuzz.clone()],
    );
    assert!(all_ok.eligible && all_ok.verdict == "PASS", "expected PASS: {all_ok:?}");

    // 1. Missing static receipt -> WITHHELD/ineligible even with >= 10^6 passing exports!
    let missing_static = evaluate_gate_core_02_three_stage(
        &cut,
        &[golden_ok.clone(), qualified_fuzz.clone()],
    );
    assert!(!missing_static.eligible);
    assert_ne!(missing_static.verdict, "PASS");
    assert!(missing_static.diagnostics.iter().any(|(c, _)| c == "missing_stage_witness"));

    // 2. Golden on an older cut -> WITHHELD/ineligible even with >= 10^6 passing exports!
    let stale_golden = evaluate_gate_core_02_three_stage(
        &cut,
        &[
            static_ok.clone(),
            mk_sibling(STAGE_GOLDEN_ID, "golden", &older_cut),
            qualified_fuzz.clone(),
        ],
    );
    assert!(!stale_golden.eligible);
    assert!(stale_golden.diagnostics.iter().any(|(c, _)| c == "stale_stage_cut"));

    // 3. Failing fuzz with BOTH siblings passing -> FAIL (release blocked)!
    let mut failed_ser = smoke_ser.clone();
    failed_ser.exports_emitted = MIN_GATE_TOTAL_EXPORTS;
    for cnt in failed_ser.per_variant_exports.values_mut() {
        *cnt = MIN_PER_VARIANT_EXPORTS;
    }
    failed_ser.failures.push(FailureWitness {
        layer: "handler",
        schema_variant: "ratebase.screen.run::result".to_owned(),
        verb: "ratebase.screen.run".to_owned(),
        seed: 42,
        minimized_input_digest: "blake3:min_input".to_owned(),
        envelope_digest: "blake3:bad_env".to_owned(),
        violations: vec![],
    });
    let failed_fuzz_receipt = ExportFuzzReceipt::build(
        cut.clone(),
        &roster,
        &failed_ser,
        &HandlerLayerSummary::default(),
        controls,
        Some("blake3:deadbeef".to_owned()),
    );
    assert_eq!(failed_fuzz_receipt.verdict, "FAIL");
    assert!(!failed_fuzz_receipt.eligible);

    let fail_conj = evaluate_gate_core_02_three_stage(
        &cut,
        &[static_ok, golden_ok, failed_fuzz_receipt.as_stage_summary()],
    );
    assert!(!fail_conj.eligible);
    assert_eq!(fail_conj.verdict, "FAIL");

    // 4. Smoke receipt (< 10^6) in conjunction cannot grant PASS even with passing siblings.
    let sub_million_conj = evaluate_gate_core_02_three_stage(
        &cut,
        &[
            mk_sibling(STAGE_STATIC_ID, "static", &cut),
            mk_sibling(STAGE_GOLDEN_ID, "golden", &cut),
            smoke_receipt.as_stage_summary(),
        ],
    );
    assert!(!sub_million_conj.eligible);
    assert!(sub_million_conj.diagnostics.iter().any(|(c, _)| c == "insufficient_export_count"));
}

/// Compiled probe invoked by `tests/e2e/gate_core_02_fuzz.sh` so the E2E script
/// compiles nothing on remote workers (`AGENTS.md` rule 4) and can execute either
/// a fast verification budget or the full `1_000_000` qualification campaign via
/// `FPLINE_BD101_TOTAL_EXPORTS`.
#[test]
#[ignore = "compiled probe invoked by tests/e2e/gate_core_02_fuzz.sh"]
fn bd101_compiled_export_fuzz_probe() {
    let policy = FlagPolicy::from_embedded();
    let roster = ExportFuzzRoster::from_embedded_m0().expect("m0 roster");
    let total_target = std::env::var("FPLINE_BD101_TOTAL_EXPORTS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(20_000);
    let min_per_variant = std::env::var("FPLINE_BD101_MIN_PER_VARIANT")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(100);
    let seed_lo = std::env::var("FPLINE_BD101_SEED_LO")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0xBD01_0100_0000_0001);

    let controls = run_planted_detector_controls(&policy);
    let cfg = FuzzConfig {
        seed_lo,
        total_exports_target: total_target,
        min_per_variant,
        run_wording_diagnostic: true,
    };
    let ser = run_serializer_fuzz(&roster, &policy, &cfg).expect("serializer fuzz");

    let per_class: Vec<JsonValue> = controls
        .per_class
        .iter()
        .map(|c| {
            JsonValue::Object(BTreeMap::from([
                ("class".to_owned(), JsonValue::string(c.class.as_str())),
                ("planted_trials".to_owned(), JsonValue::unsigned(c.planted_trials)),
                ("caught_trials".to_owned(), JsonValue::unsigned(c.caught_trials)),
                ("missed_trials".to_owned(), JsonValue::unsigned(c.missed_trials)),
                ("control".to_owned(), JsonValue::string(c.control)),
            ]))
        })
        .collect();
    let per_variant = JsonValue::Object(
        ser.per_variant_exports
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::unsigned(*v)))
            .collect(),
    );

    let summary = JsonValue::Object(BTreeMap::from([
        ("verb_count".to_owned(), JsonValue::unsigned(roster.verb_count as u64)),
        ("variant_count".to_owned(), JsonValue::unsigned(roster.variants.len() as u64)),
        ("roster_digest".to_owned(), JsonValue::string(&roster.roster_digest)),
        ("catalog_digest".to_owned(), JsonValue::string(&roster.catalog_digest)),
        ("flags_registry_digest".to_owned(), JsonValue::string(&policy.registry_digest)),
        ("verbs_registry_digest".to_owned(), JsonValue::string(&roster.verbs_registry_digest)),
        ("refusals_registry_digest".to_owned(), JsonValue::string(&roster.refusals_registry_digest)),
        ("seed_lo".to_owned(), JsonValue::string(ser.seed_lo.to_string())),
        ("seed_hi".to_owned(), JsonValue::string(ser.seed_hi.to_string())),
        ("exports_emitted".to_owned(), JsonValue::unsigned(ser.exports_emitted)),
        ("adversarial_flag_refusals".to_owned(), JsonValue::unsigned(ser.adversarial_flag_refusals)),
        ("rejected_inputs".to_owned(), JsonValue::unsigned(ser.rejected_inputs)),
        ("harness_errors".to_owned(), JsonValue::unsigned(ser.harness_errors)),
        ("min_variant_exports".to_owned(), JsonValue::unsigned(ser.min_variant_exports)),
        ("corpus_digest".to_owned(), JsonValue::string(&ser.corpus_digest)),
        ("wording_diagnostic_hits".to_owned(), JsonValue::unsigned(ser.wording_diagnostic_hits)),
        ("all_flags_byte_identical".to_owned(), JsonValue::Bool(ser.all_flags_byte_identical)),
        ("violation_count".to_owned(), JsonValue::unsigned(ser.failures.len() as u64)),
        ("per_variant_exports".to_owned(), per_variant),
        (
            "planted_controls".to_owned(),
            JsonValue::Object(BTreeMap::from([
                ("library_digest".to_owned(), JsonValue::string(&controls.library_digest)),
                ("all_caught".to_owned(), JsonValue::Bool(controls.all_caught)),
                ("total_planted".to_owned(), JsonValue::unsigned(controls.total_planted)),
                ("total_caught".to_owned(), JsonValue::unsigned(controls.total_caught)),
                ("total_missed".to_owned(), JsonValue::unsigned(controls.total_missed)),
                ("per_class".to_owned(), JsonValue::Array(per_class)),
            ])),
        ),
    ]));
    let encoded = String::from_utf8(json::encode(&summary).expect("encode probe")).expect("utf8");
    println!("BD101_PROBE_JSON:{encoded}");
    assert!(controls.all_caught, "planted detector control missed");
    assert!(ser.failures.is_empty(), "serializer fuzz violations: {:?}", ser.failures);
    assert!(ser.all_flags_byte_identical);
}

#[test]
fn e2e_bd_101_gate_core_02_export_fuzz() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root");
    let log_path = std::env::temp_dir().join(format!(
        "fpline-bd101-e2e-{}.ndjson",
        std::process::id()
    ));
    let out = Command::new("bash")
        .arg(root.join("tests/e2e/gate_core_02_fuzz.sh"))
        .env("FPLINE_BD101_PROBE_BIN", std::env::current_exe().expect("current_exe"))
        .env("FPLINE_BD101_TOTAL_EXPORTS", "1340")
        .env("FPLINE_BD101_MIN_PER_VARIANT", "10")
        .env("FPLINE_TESTLOG_OUT", &log_path)
        .current_dir(root)
        .output()
        .expect("execute tests/e2e/gate_core_02_fuzz.sh");
    assert!(
        out.status.success(),
        "BD-101 E2E harness failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(log_path.is_file(), "BD-101 must retain validated testlog/1 file");
    let summary = json::parse(&out.stdout).expect("parse BD-101 summary JSON");
    assert_eq!(summary.get("verdict").and_then(JsonValue::as_str), Some("PASS"));
    let receipt = summary.get("receipt").expect("stage receipt");
    assert_eq!(
        receipt.get("stage_id").and_then(JsonValue::as_str),
        Some(STAGE_EXPORT_FUZZ_ID)
    );
    assert_eq!(
        receipt.get("stage_kind").and_then(JsonValue::as_str),
        Some(STAGE_EXPORT_FUZZ_KIND)
    );
    // Below 10^6 total exports, receipt MUST honestly report NOT-RUN / eligible=false while library_verdict=PASS!
    assert_eq!(
        receipt.get("library_verdict").and_then(JsonValue::as_str),
        Some("PASS")
    );
    assert_eq!(
        receipt.get("verdict").and_then(JsonValue::as_str),
        Some("NOT-RUN")
    );
    assert_eq!(receipt.get("eligible"), Some(&JsonValue::Bool(false)));
    assert_eq!(receipt.get("log_digest"), summary.get("log_digest"));
}
