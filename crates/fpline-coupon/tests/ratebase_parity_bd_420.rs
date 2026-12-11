//! BD-420: Unit, property, golden, and negative tests for the reusable Ratebase
//! runner and shipped CLI parity witness (`fpline_coupon::ratebase_parity`).
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_coupon::ratebase_parity::{
    CandidateCutPin, CaseManifest, CliReceipt, GateReadReceipt, ParityDecision, ParityError,
    RunnerReceipt, blake3_prefixed, canonicalize_volatile, join_parity_witness,
    load_and_verify_manifest,
};
use fpline_envelope::JsonValue;

static SEQ: AtomicU64 = AtomicU64::new(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn pack_dir() -> PathBuf {
    repo_root().join("data/fixtures/ratebase_parity")
}

fn scratch(label: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("fpline-bd420-{label}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).expect("create scratch dir");
    d
}

fn default_cut() -> CandidateCutPin {
    CandidateCutPin {
        commit: "4d036bc000000000000000000000000000000000".into(),
        build_profile: "m0".into(),
        filing_vintage_manifest_digest: blake3_prefixed(b"bd420:vintage_manifest:v1"),
        evidence_anchor_digest: blake3_prefixed(b"bd420:anchor:anc_100"),
    }
}

fn sample_receipts(
    manifest: &CaseManifest,
    cut: &CandidateCutPin,
) -> (Vec<RunnerReceipt>, Vec<CliReceipt>, Vec<GateReadReceipt>) {
    let mut runners = Vec::new();
    let mut clis = Vec::new();
    let mut gates = Vec::new();

    for spec in &manifest.cases {
        let is_gas = spec.gate.as_deref() == Some("KA-RB-GAS");
        let is_ror = spec.fixture_id == "FIX-ROR-C1-B5Q5";
        let is_fuel = spec.fixture_id == "FIX-XSCHED-FUEL";

        runners.push(RunnerReceipt {
            case_id: spec.case_id.clone(),
            subject: spec.subject.clone(),
            oracle_id: spec.oracle_id.clone(),
            oracle_digest: spec.oracle_digest.clone(),
            fixture_digest: spec.fixture_blake3.clone(),
            cut: cut.clone(),
            passed: !is_gas && !is_ror,
            record_only: is_gas,
            measured_denominators: if is_gas { 12 } else { 2 },
            unit: spec.unit.clone(),
            expected_refusal_code: if is_ror { Some(270) } else { None },
            observed_payload: spec.expected.clone(),
            log_digest: blake3_prefixed(format!("runner-log:{}", spec.case_id).as_bytes()),
            receipt_digest: blake3_prefixed(format!("runner-receipt:{}", spec.case_id).as_bytes()),
        });

        let env_obj = JsonValue::Object(BTreeMap::from([
            ("ts".into(), JsonValue::string("2026-12-11T17:30:00Z")),
            ("elapsed_ms".into(), JsonValue::unsigned(17)),
            ("run_id".into(), JsonValue::string("run-volatile-1")),
            ("anchor".into(), JsonValue::string("anc_volatile_1")),
            ("result".into(), spec.expected.clone()),
        ]));

        if is_gas {
            // BD-420 rule: known-answer run KA-RB-GAS has no M0 handler -> cli.replay logs non_shipped
            clis.push(CliReceipt {
                case_id: spec.case_id.clone(),
                subject: spec.subject.clone(),
                verb: spec.shipped_verb.clone(),
                handler_version: spec.handler_version.clone(),
                cut: cut.clone(),
                shipped: false,
                exit_code: 4,
                refusal_code: Some(270),
                refusal_title: Some("IndependentReceiptRequired".into()),
                raw_envelope: env_obj,
                receipt_digest: blake3_prefixed(format!("cli-receipt:{}", spec.case_id).as_bytes()),
            });
        } else if is_ror {
            clis.push(CliReceipt {
                case_id: spec.case_id.clone(),
                subject: spec.subject.clone(),
                verb: spec.shipped_verb.clone(),
                handler_version: spec.handler_version.clone(),
                cut: cut.clone(),
                shipped: true,
                exit_code: 4,
                refusal_code: Some(270),
                refusal_title: Some("FilingIncomplete".into()),
                raw_envelope: env_obj,
                receipt_digest: blake3_prefixed(format!("cli-receipt:{}", spec.case_id).as_bytes()),
            });
        } else if is_fuel {
            clis.push(CliReceipt {
                case_id: spec.case_id.clone(),
                subject: spec.subject.clone(),
                verb: spec.shipped_verb.clone(),
                handler_version: spec.handler_version.clone(),
                cut: cut.clone(),
                shipped: true,
                exit_code: 4,
                refusal_code: Some(104),
                refusal_title: Some("NonIdentifiable".into()),
                raw_envelope: env_obj,
                receipt_digest: blake3_prefixed(format!("cli-receipt:{}", spec.case_id).as_bytes()),
            });
        } else {
            clis.push(CliReceipt {
                case_id: spec.case_id.clone(),
                subject: spec.subject.clone(),
                verb: spec.shipped_verb.clone(),
                handler_version: spec.handler_version.clone(),
                cut: cut.clone(),
                shipped: true,
                exit_code: 0,
                refusal_code: None,
                refusal_title: None,
                raw_envelope: env_obj,
                receipt_digest: blake3_prefixed(format!("cli-receipt:{}", spec.case_id).as_bytes()),
            });
        }

        if let (Some(g), Some(s)) = (&spec.gate, &spec.stage) {
            gates.push(GateReadReceipt {
                gate_id: g.clone(),
                stage: s.clone(),
                acceptance_class: if g == "KA-RB-GAS" { "record".into() } else { "pass".into() },
                record_id: format!("gtr_{}", g.to_ascii_lowercase().replace('-', "_")),
                cut: cut.clone(),
                receipt_digest: blake3_prefixed(format!("gate-read:{g}:{s}").as_bytes()),
            });
        }
    }

    (runners, clis, gates)
}

#[test]
fn parity_receipt_joins_by_subject() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load BD-420 manifest");
    let cut = default_cut();
    let (runners, clis, gates) = sample_receipts(&manifest, &cut);

    let joined = join_parity_witness(&manifest, &cut, &runners, &clis, &gates)
        .expect("join parity witness");
    assert_eq!(joined.covered_count, 4);
    assert_eq!(joined.joined_count, 1);
    assert_eq!(joined.withheld_count, 1);
    assert_eq!(joined.refused_count, 1);
    assert_eq!(joined.non_shipped_count, 1);

    let census = &joined.cases["fix_ka_rb_04_keys"];
    assert_eq!(census.subject, "bd083:p520_census:synthetic_pair");
    assert_eq!(census.gate.as_deref(), Some("KA-RB-04"));
    assert_eq!(census.stage.as_deref(), Some("m0"));
    assert_eq!(census.decision, ParityDecision::Joined);

    // Subject mismatch fails the join.
    let mut bad_clis = clis;
    bad_clis[0].subject = "wrong-subject".into();
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &bad_clis, &gates),
        Err(ParityError::SubjectMismatch { .. })
    ));
}

#[test]
fn separate_receipts_survive_replay() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load manifest");
    let cut = default_cut();
    let (runners, mut clis, gates) = sample_receipts(&manifest, &cut);
    let w1 = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();

    // Mutating ONLY registry-declared volatile fields (`ts`, `elapsed_ms`, `run_id`, `anchor`)
    // preserves `canonical_cli_envelope_digest` while keeping separate `runner_receipt_digest` & `cli_receipt_digest`.
    for c in &mut clis {
        if let JsonValue::Object(ref mut m) = c.raw_envelope {
            m.insert("ts".into(), JsonValue::string("2026-12-12T00:00:00Z"));
            m.insert("elapsed_ms".into(), JsonValue::unsigned(999));
            m.insert("run_id".into(), JsonValue::string("run-volatile-2"));
            m.insert("anchor".into(), JsonValue::string("anc_volatile_2"));
        }
    }
    let w2 = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();
    assert_eq!(w1.witness_digest, w2.witness_digest);

    for cw in w2.cases.values() {
        assert!(!cw.runner_receipt_digest.is_empty());
        if let Some(ref cdig) = cw.cli_receipt_digest {
            assert_ne!(
                cdig, &cw.runner_receipt_digest,
                "runner and CLI receipt digests must stay distinct"
            );
        }
    }

    // Non-volatile domain field must NOT be stripped by volatile canonicalizer.
    let kept = canonicalize_volatile(&clis[0].raw_envelope, &manifest.volatile_fields);
    assert!(matches!(kept, JsonValue::Object(ref m) if m.contains_key("result") && !m.contains_key("ts")));
}

#[test]
fn record_only_staff_stays_record() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load manifest");
    let cut = default_cut();
    let (runners, clis, mut gates) = sample_receipts(&manifest, &cut);

    let joined = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();
    let gas = &joined.cases["fix_ka_rb_gas_cards"];
    assert_eq!(gas.gate.as_deref(), Some("KA-RB-GAS"));
    assert_eq!(gas.stage.as_deref(), Some("replay"));
    assert_eq!(gas.decision, ParityDecision::NonShipped);
    assert!(gas.record_class_preserved);
    assert!(gas.gate_read_digest.is_some());

    // Relabelling KA-RB-GAS as pass class in gate.read must be refused.
    for g in &mut gates {
        if g.gate_id == "KA-RB-GAS" {
            g.acceptance_class = "pass".into();
        }
    }
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &clis, &gates),
        Err(ParityError::GateReadMismatch { .. })
    ));
}

#[test]
fn property_case_order_invariance_and_single_fixture_digest_invalidation() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load manifest");
    let cut = default_cut();
    let (mut runners, mut clis, mut gates) = sample_receipts(&manifest, &cut);
    let base = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();

    // Property 1: Reversing case / receipt order yields identical witness_digest and per-slice digests.
    let mut rev_manifest = manifest.clone();
    rev_manifest.cases.reverse();
    runners.reverse();
    clis.reverse();
    gates.reverse();
    let rev = join_parity_witness(&rev_manifest, &cut, &runners, &clis, &gates).unwrap();
    assert_eq!(base.witness_digest, rev.witness_digest);
    assert_eq!(base.cases, rev.cases);

    // Property 2: Changing one fixture digest invalidates ONLY its matching slice digest.
    let mut mod_manifest = manifest;
    let new_dig = blake3_prefixed(b"bd420:edited-fixture:FIX-KA-RB-04-keys");
    mod_manifest.cases[0].fixture_blake3 = new_dig.clone();
    let mut mod_runners = sample_receipts(&mod_manifest, &cut).0;
    let (orig_clis, orig_gates) = {
        let (_, c, g) = sample_receipts(&mod_manifest, &cut);
        (c, g)
    };
    mod_runners[0].fixture_digest = new_dig;
    let after = join_parity_witness(&mod_manifest, &cut, &mod_runners, &orig_clis, &orig_gates).unwrap();
    assert_ne!(after.cases["fix_ka_rb_04_keys"].slice_digest, base.cases["fix_ka_rb_04_keys"].slice_digest);
    assert_eq!(after.cases["fix_xsched_fuel"].slice_digest, base.cases["fix_xsched_fuel"].slice_digest);
    assert_eq!(after.cases["fix_ror_c1_b5q5"].slice_digest, base.cases["fix_ror_c1_b5q5"].slice_digest);
    assert_eq!(after.cases["fix_ka_rb_gas_cards"].slice_digest, base.cases["fix_ka_rb_gas_cards"].slice_digest);
}

#[test]
fn golden_cases_preserve_registered_refusal_codes_270_and_271() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load manifest");
    let cut = default_cut();
    let (mut runners, mut clis, gates) = sample_receipts(&manifest, &cut);

    // Verify FPLINE-REF-270 FilingIncomplete on FIX-ROR-C1-B5Q5 (gate=None, stage=None).
    let w270 = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();
    let ror = &w270.cases["fix_ror_c1_b5q5"];
    assert_eq!(ror.gate, None);
    assert_eq!(ror.stage, None);
    assert_eq!(ror.decision, ParityDecision::Refused);
    assert_eq!(ror.refusal_code, Some(270));
    assert_eq!(ror.refusal_title.as_deref(), Some("FilingIncomplete"));

    // Verify FPLINE-REF-271 RankRefused on FIX-ROR-C1-B5Q5.
    runners[2].expected_refusal_code = Some(271);
    clis[2].refusal_code = Some(271);
    clis[2].refusal_title = Some("RankRefused".into());
    let w271 = join_parity_witness(&manifest, &cut, &runners, &clis, &gates).unwrap();
    assert_eq!(w271.cases["fix_ror_c1_b5q5"].refusal_code, Some(271));
    assert_eq!(w271.cases["fix_ror_c1_b5q5"].refusal_title.as_deref(), Some("RankRefused"));
}

#[test]
fn negative_cut_profile_forged_runner_absent_fixture_swap_and_missing_cli() {
    let manifest = load_and_verify_manifest(&pack_dir()).expect("load manifest");
    let cut = default_cut();
    let (runners, clis, gates) = sample_receipts(&manifest, &cut);

    // 1. Wrong build_profile on CLI receipt fails CutMismatch.
    let mut bad_prof = clis.clone();
    bad_prof[0].cut.build_profile = "m0-fsqlite".into();
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &bad_prof, &gates),
        Err(ParityError::CutMismatch { field: "build_profile", .. })
    ));

    // 2. Wrong anchor digest fails CutMismatch.
    let mut bad_anc = runners.clone();
    bad_anc[0].cut.evidence_anchor_digest = blake3_prefixed(b"wrong-anchor");
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &bad_anc, &clis, &gates),
        Err(ParityError::CutMismatch { field: "evidence_anchor_digest", .. })
    ));

    // 3. Forged runner pass (measured_denominators == 0 or payload disagreeing with expected) fails ForgedRunnerPass.
    let mut forged = runners.clone();
    forged[0].measured_denominators = 0;
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &forged, &clis, &gates),
        Err(ParityError::ForgedRunnerPass { .. })
    ));
    let mut forged_val = runners.clone();
    forged_val[0].observed_payload = JsonValue::Bool(false);
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &forged_val, &clis, &gates),
        Err(ParityError::ForgedRunnerPass { .. })
    ));

    // 4. Absent fixture fails load_and_verify_manifest with AbsentFixture.
    let d = scratch("absent_fixture");
    fs::copy(pack_dir().join("manifest.json"), d.join("manifest.json")).unwrap();
    assert!(matches!(
        load_and_verify_manifest(&d),
        Err(ParityError::AbsentFixture { .. })
    ));
    let _ = fs::remove_dir_all(&d);

    // 5. Unsupported covered-case swap (wrong CLI verb or swapped unit) fails.
    let mut swap = clis.clone();
    swap[0].verb = "tariff.search".into();
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &swap, &gates),
        Err(ParityError::UnsupportedCoveredCaseSwap { .. })
    ));

    // 6. Missing CLI producer on shipped case fails MissingCliProducer.
    let no_census_cli: Vec<CliReceipt> = clis.iter().filter(|c| c.case_id != "fix_ka_rb_04_keys").cloned().collect();
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &no_census_cli, &gates),
        Err(ParityError::MissingCliProducer { .. })
    ));

    // 7. Refusal-expected case unexpectedly returning exit 0 fails UnsupportedCoveredCaseSwap.
    let mut silent_ok = clis.clone();
    silent_ok[2].exit_code = 0;
    silent_ok[2].refusal_code = None;
    silent_ok[2].refusal_title = None;
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &runners, &silent_ok, &gates),
        Err(ParityError::UnsupportedCoveredCaseSwap { .. })
    ));

    // 8. Duplicate runner receipt fails Parse.
    let mut dup_runners = runners.clone();
    dup_runners.push(runners[0].clone());
    assert!(matches!(
        join_parity_witness(&manifest, &cut, &dup_runners, &clis, &gates),
        Err(ParityError::Parse(_))
    ));

    // 9. Path traversal in manifest `fixture_file` fails Parse.
    let td = scratch("path_traversal");
    let raw_m = fs::read_to_string(pack_dir().join("manifest.json")).unwrap();
    fs::write(td.join("manifest.json"), raw_m.replace("FIX-KA-RB-04-keys.json", "../escape.json")).unwrap();
    assert!(matches!(load_and_verify_manifest(&td), Err(ParityError::Parse(_))));
    let _ = fs::remove_dir_all(&td);

    // 10. Empty applicable roster refuses EmptyApplicableRoster.
    let mut empty_m = manifest;
    empty_m.cases.clear();
    assert!(matches!(
        join_parity_witness(&empty_m, &cut, &[], &[], &[]),
        Err(ParityError::EmptyApplicableRoster)
    ));
}
