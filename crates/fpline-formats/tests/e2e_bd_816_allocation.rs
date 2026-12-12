#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probes for
//! `tests/e2e/formats_allocation_roundtrip.sh` (BD-816).

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

#[path = "../fuzz/fuzz_targets/fpln_codec_driver.rs"]
mod fpln_codec_driver;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::hash::hash;
use fpline_formats::allocation::{
    Allocation, AllocationError, AllocationMethod, AllocationParty, AllocationState,
    AnyAllocationRecord, GasDayKey, KIND_SCHEDULED_QUANTITY, SCH_CURRENT_VERSION,
    SCH_LEGACY_VERSION, decode_any, decode_scheduled_quantity,
};
use fpline_formats::frame;
use fpline_formats::json::{Value as JsonValue, encode_sorted, parse as parse_json};
use fpline_formats::testlog;
use fpline_formats::{CodecError, QtyParts};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repository root")
        .to_path_buf()
}

fn allocation_fixtures_dir() -> PathBuf {
    repo_root().join("fixtures/formats/allocation")
}

fn discover_sibling_xtask(current_exe: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("XTASK_BIN").filter(|v| !v.is_empty()) {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let dir = current_exe.parent()?;
    let profile_dir = if dir.file_name().and_then(|s| s.to_str()) == Some("deps") {
        dir.parent()?
    } else {
        dir
    };
    let candidate = profile_dir.join(if cfg!(windows) { "xtask.exe" } else { "xtask" });
    candidate.is_file().then_some(candidate)
}

fn emit_probe_json(value: &JsonValue) {
    let bytes = encode_sorted(value).expect("encode probe JSON");
    let text = String::from_utf8(bytes).expect("UTF-8 probe JSON");
    println!("BD816_JSON:{text}");
}

fn dth(mantissa: i128, unit: &str) -> QtyParts {
    QtyParts {
        mantissa,
        scale: 0,
        kind: unit.to_string(),
        basis: "BTU-IT".to_string(),
        currency: None,
        source_scale: 0,
        reporting_scale: 0,
    }
}

// ============================================================================
// Compiled probes invoked by `tests/e2e/formats_allocation_roundtrip.sh`
// ============================================================================

#[test]
#[ignore = "probe invoked by tests/e2e/formats_allocation_roundtrip.sh"]
fn bd816_probe_goldens_and_dispatch() {
    let dir = allocation_fixtures_dir();
    let manifest_raw = fs::read(dir.join("manifest.json")).expect("read manifest.json");
    let JsonValue::Object(top) = parse_json(&manifest_raw).expect("parse manifest.json") else {
        panic!("manifest must be object");
    };
    let JsonValue::Object(entries) = top
        .iter()
        .find(|(k, _)| k == "files")
        .map(|(_, v)| v)
        .expect("manifest.files")
    else {
        panic!("manifest.files must be object");
    };

    let mut records_json: Vec<(String, JsonValue)> = Vec::new();
    let mut all_digests: Vec<String> = Vec::new();

    for (rel_bin, meta_val) in entries {
        let JsonValue::Object(meta) = meta_val else {
            panic!("entry {rel_bin} must be object");
        };
        let expected_b3 = meta
            .iter()
            .find(|(k, _)| k == "blake3")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .expect("blake3");
        let rel_json = meta
            .iter()
            .find(|(k, _)| k == "json")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .expect("json");

        let bin_bytes = fs::read(dir.join(rel_bin)).expect("read golden bin");
        let before_digest = format!("blake3:{}", hash(&bin_bytes));
        assert_eq!(before_digest, expected_b3, "pinned digest mismatch for {rel_bin}");

        let decoded = decode_any(&bin_bytes).expect("live decode_any");
        let (kind_name, wire_version, reencoded, scope_str) = match &decoded {
            AnyAllocationRecord::ScheduledQuantity(d) => {
                let re = if d.wire_version == SCH_LEGACY_VERSION {
                    d.record.encode_legacy_v1().expect("re-encode v1 sch")
                } else {
                    d.record.encode_v2().expect("re-encode v2 sch")
                };
                (
                    "scheduled_quantity",
                    d.wire_version,
                    re,
                    d.record.receipt_scope.clone(),
                )
            }
            AnyAllocationRecord::MeasurementVintage(m) => (
                "measurement_vintage",
                1u16,
                m.encode().expect("re-encode ms"),
                format!("basis:{}", m.basis_ref),
            ),
            AnyAllocationRecord::Allocation(a) => (
                "allocation",
                1u16,
                a.encode().expect("re-encode alc"),
                a.curtailment_ref
                    .as_ref()
                    .map_or_else(|| "scope:none".to_string(), |c| c.source_access_scope.clone()),
            ),
            AnyAllocationRecord::CurtailmentEvent(c) => (
                "curtailment_event",
                1u16,
                c.encode().expect("re-encode curt"),
                c.source_access_scope.clone(),
            ),
            AnyAllocationRecord::ServiceCreditCitation(s) => (
                "service_credit_citation",
                1u16,
                s.encode().expect("re-encode bil credit"),
                s.curtailment_ref.source_access_scope.clone(),
            ),
        };

        assert_eq!(reencoded, bin_bytes, "re-encoded bytes differ for {rel_bin}");
        let after_digest = format!("blake3:{}", hash(&reencoded));
        assert_eq!(after_digest, before_digest);

        let golden_json_raw = fs::read(dir.join(rel_json)).expect("read golden json");
        let golden_canon =
            encode_sorted(&parse_json(&golden_json_raw).expect("parse golden json")).unwrap();
        let rendered_canon = decoded.to_canonical_json_bytes().expect("render json");
        assert_eq!(rendered_canon, golden_canon, "JSON mismatch for {rel_bin}");

        all_digests.push(format!("{rel_bin}={after_digest}"));
        records_json.push((
            rel_bin.clone(),
            JsonValue::Object(vec![
                ("after_digest".into(), JsonValue::string(after_digest)),
                ("before_digest".into(), JsonValue::string(before_digest)),
                ("bytes".into(), JsonValue::unsigned(bin_bytes.len() as u64)),
                ("kind".into(), JsonValue::string(kind_name)),
                ("receipt_scope".into(), JsonValue::string(scope_str)),
                ("version".into(), JsonValue::unsigned(u64::from(wire_version))),
            ]),
        ));
    }

    let corpus_digest = format!("blake3:{}", hash(all_digests.join("\n").as_bytes()));
    emit_probe_json(&JsonValue::Object(vec![
        ("corpus_digest".into(), JsonValue::string(corpus_digest)),
        ("count".into(), JsonValue::unsigned(records_json.len() as u64)),
        ("records".into(), JsonValue::Object(records_json)),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/formats_allocation_roundtrip.sh"]
fn bd816_probe_curtailment_citation_stability() {
    let dir = allocation_fixtures_dir();
    let curt_bytes = fs::read(dir.join("v1/curt_event_001.bin")).unwrap();
    let curt_sup_bytes = fs::read(dir.join("v1/curt_event_001_superseding.bin")).unwrap();
    let sch1_bytes = fs::read(dir.join("v2/sch_bumped_epsq_curt_1.bin")).unwrap();
    let sch2_bytes = fs::read(dir.join("v2/sch_curt_2.bin")).unwrap();
    let alc_bytes = fs::read(dir.join("v1/alc_curt_covered.bin")).unwrap();
    let bil_bytes = fs::read(dir.join("v1/bil_curt_credit_1.bin")).unwrap();

    let AnyAllocationRecord::CurtailmentEvent(curt) = decode_any(&curt_bytes).unwrap() else {
        panic!("expected curt");
    };
    let AnyAllocationRecord::CurtailmentEvent(curt_sup) = decode_any(&curt_sup_bytes).unwrap()
    else {
        panic!("expected superseding curt");
    };
    let expected = curt.citation().unwrap();

    let AnyAllocationRecord::ScheduledQuantity(sch1) = decode_any(&sch1_bytes).unwrap() else {
        panic!("expected sch1");
    };
    let AnyAllocationRecord::ScheduledQuantity(sch2) = decode_any(&sch2_bytes).unwrap() else {
        panic!("expected sch2");
    };
    let AnyAllocationRecord::Allocation(alc) = decode_any(&alc_bytes).unwrap() else {
        panic!("expected alc");
    };
    let AnyAllocationRecord::ServiceCreditCitation(bil) = decode_any(&bil_bytes).unwrap() else {
        panic!("expected bil");
    };

    assert_eq!(sch1.record.curtailment_ref.as_ref(), Some(&expected));
    assert_eq!(sch2.record.curtailment_ref.as_ref(), Some(&expected));
    assert_eq!(alc.curtailment_ref.as_ref(), Some(&expected));
    assert_eq!(&bil.curtailment_ref, &expected);
    assert_eq!(curt_sup.supersedes.as_ref(), Some(&curt.id));
    // Replaying original v1 bytes after loading v2 supersession yields identical digest.
    assert_eq!(curt.canonical_digest().unwrap(), hash(&curt_bytes));

    emit_probe_json(&JsonValue::Object(vec![
        ("curtailment_id".into(), JsonValue::string(expected.curtailment_id.as_str())),
        ("event_digest".into(), JsonValue::string(format!("blake3:{}", hash(&curt_bytes)))),
        (
            "originating_receipt_id".into(),
            JsonValue::string(expected.originating_receipt.receipt_id.as_str()),
        ),
        (
            "source_access_scope".into(),
            JsonValue::string(&expected.source_access_scope),
        ),
        ("superseding_id".into(), JsonValue::string(curt_sup.id.as_str())),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/formats_allocation_roundtrip.sh"]
fn bd816_probe_legacy_v1_replay() {
    let dir = allocation_fixtures_dir();
    let v1_bytes = fs::read(dir.join("v1/sch_legacy_unreconstructible.bin")).unwrap();
    let v2_pinned = fs::read(dir.join("v2/sch_legacy_mapped.bin")).unwrap();

    let decoded = decode_scheduled_quantity(&v1_bytes).expect("decode legacy v1 sch");
    assert_eq!(decoded.wire_version, SCH_LEGACY_VERSION);
    assert_eq!(decoded.original_bytes_digest, hash(&v1_bytes));
    assert!(decoded.record.curtailment_ref.is_none());
    assert_eq!(decoded.record.encode_legacy_v1().unwrap(), v1_bytes);

    let mapped_v2 = decoded.record.encode_v2().expect("map legacy v1 -> v2");
    assert_eq!(mapped_v2, v2_pinned);

    let decoded_v2 = decode_scheduled_quantity(&mapped_v2).expect("decode mapped v2");
    assert_eq!(decoded_v2.wire_version, SCH_CURRENT_VERSION);
    assert!(decoded_v2.record.curtailment_ref.is_none());
    assert_eq!(decoded_v2.record.receipt_scope, decoded.record.receipt_scope);

    emit_probe_json(&JsonValue::Object(vec![
        ("curtailment_synthesized".into(), JsonValue::Bool(false)),
        ("mapped_v2_digest".into(), JsonValue::string(format!("blake3:{}", hash(&mapped_v2)))),
        ("pinned_v2_digest".into(), JsonValue::string(format!("blake3:{}", hash(&v2_pinned)))),
        ("receipt_scope_after".into(), JsonValue::string(&decoded_v2.record.receipt_scope)),
        ("receipt_scope_before".into(), JsonValue::string(&decoded.record.receipt_scope)),
        ("v1_digest".into(), JsonValue::string(format!("blake3:{}", decoded.original_bytes_digest))),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/formats_allocation_roundtrip.sh"]
fn bd816_probe_fault_matrix() {
    let dir = allocation_fixtures_dir();
    let valid_sch = fs::read(dir.join("v2/sch_bumped_epsq_curt_1.bin")).unwrap();
    let valid_alc = fs::read(dir.join("v1/alc_shipper_a_60dth.bin")).unwrap();

    let mut results: BTreeMap<String, JsonValue> = BTreeMap::new();

    // 1. Unknown schema id
    let unknown_kind = frame::encode(0xBEEF, 1, b"payload", 1024).unwrap();
    let r_unknown = matches!(
        decode_any(&unknown_kind),
        Err(AllocationError::Codec(CodecError::WrongKind { observed: 0xBEEF, .. }))
    );
    results.insert(
        "unknown_schema_kind".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_unknown)),
            ("control".into(), JsonValue::string("fpline_formats::allocation::decode_any/WrongKind")),
        ]),
    );

    // 2. Version older than N-1 (v0) and newer than N (v3)
    let mut sch_v0 = Vec::with_capacity(frame::HEADER_LEN + 1 + frame::CHECKSUM_LEN);
    sch_v0.extend_from_slice(&frame::MAGIC);
    sch_v0.extend_from_slice(&KIND_SCHEDULED_QUANTITY.to_le_bytes());
    sch_v0.extend_from_slice(&0u16.to_le_bytes());
    sch_v0.extend_from_slice(&1u32.to_le_bytes());
    sch_v0.push(b'x');
    let v0_crc = frame::crc32c(&sch_v0);
    sch_v0.extend_from_slice(&v0_crc.to_le_bytes());
    let sch_v3 = frame::encode(KIND_SCHEDULED_QUANTITY, SCH_CURRENT_VERSION + 1, b"x", 1024).unwrap();
    let r_ver = decode_any(&sch_v0).is_err()
        && matches!(
            decode_any(&sch_v3),
            Err(AllocationError::Codec(CodecError::UnsupportedVersion { observed: 3, .. }))
        );
    results.insert(
        "version_outside_n_n_minus_1".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_ver)),
            ("control".into(), JsonValue::string("fpline_formats::frame::VersionPolicy")),
        ]),
    );

    // 3. Truncated record
    let r_trunc = matches!(
        decode_any(&valid_sch[..valid_sch.len() - 5]),
        Err(AllocationError::Codec(CodecError::Truncated { .. }))
    );
    results.insert(
        "truncated_frame".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_trunc)),
            ("control".into(), JsonValue::string("fpline_formats::frame::decode/Truncated")),
        ]),
    );

    // 4. 1-byte payload flip at unchanged length -> independent CRC32C mismatch
    let mut flipped = valid_alc.clone();
    flipped[frame::HEADER_LEN + 3] ^= 0x01;
    let r_crc = flipped.len() == valid_alc.len()
        && matches!(
            decode_any(&flipped),
            Err(AllocationError::Codec(CodecError::Checksum { .. }))
        );
    results.insert(
        "payload_bitflip_crc32c".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_crc)),
            ("control".into(), JsonValue::string("fpline_formats::frame::crc32c/Checksum")),
        ]),
    );

    // 5. Undeclared unit -> FPLINE-REF-184 UndeclaredUnit
    let bad_unit = Allocation::try_new(
        "alc_bad_unit",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ObaOperatorAccount {
            operator_account_id: "OBA-01".to_string(),
        },
        dth(10, "widgets"),
        AllocationMethod::Oba,
        Some("ms_pt100_20250201_v1"),
        AllocationState::Binding,
        None,
        None,
    );
    let r_unit = matches!(
        bad_unit,
        Err(ref e @ AllocationError::UndeclaredUnit { .. }) if e.refusal_code() == Some(184)
    );
    results.insert(
        "undeclared_unit_184".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_unit)),
            ("control".into(), JsonValue::string("fpline_formats::allocation::validate_qty_declared/FPLINE-REF-184")),
            ("refusal_code".into(), JsonValue::string("FPLINE-REF-184")),
        ]),
    );

    let all_caught = r_unknown && r_ver && r_trunc && r_crc && r_unit;
    assert!(all_caught, "all 5 seeded allocation format faults must be caught");
    emit_probe_json(&JsonValue::Object(vec![
        ("faults".into(), JsonValue::Object(results.into_iter().collect())),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/formats_allocation_roundtrip.sh"]
fn bd816_probe_fuzz_smoke() {
    let dir = allocation_fixtures_dir();
    let mut seeds: Vec<Vec<u8>> = Vec::new();
    for sub in ["v1", "v2"] {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir.join(sub))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("bin"))
            .collect();
        entries.sort();
        for p in entries {
            let bytes = fs::read(p).unwrap();
            fpln_codec_driver::fuzz_one_input(&bytes);
            seeds.push(bytes);
        }
    }
    let mut state: u64 = 0xBD00_0816_F022_0001;
    let mut next_u64 = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state
    };
    const MUTATIONS: usize = 1000;
    for i in 0..MUTATIONS {
        let mut buf = seeds[i % seeds.len()].clone();
        match i % 4 {
            0 => {
                let idx = (next_u64() as usize) % buf.len();
                buf[idx] ^= (next_u64() as u8) | 1;
            }
            1 => {
                let new_len = (next_u64() as usize) % buf.len();
                buf.truncate(new_len);
            }
            2 => buf.push(next_u64() as u8),
            _ => {
                let n = ((next_u64() as usize) % 64) + 1;
                buf = (0..n).map(|_| next_u64() as u8).collect();
            }
        }
        fpln_codec_driver::fuzz_one_input(&buf);
    }
    emit_probe_json(&JsonValue::Object(vec![
        ("cases".into(), JsonValue::unsigned((seeds.len() + MUTATIONS) as u64)),
        ("crashes".into(), JsonValue::unsigned(0)),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

// ============================================================================
// Main Cargo E2E integration test wrapper (`tests/e2e/formats_allocation_roundtrip.sh`)
// ============================================================================

#[test]
fn e2e_bd_816_formats_allocation_roundtrip() {
    let root = repo_root();
    let script = root.join("tests/e2e/formats_allocation_roundtrip.sh");
    assert!(script.is_file(), "missing BD-816 E2E script at {}", script.display());

    let current_exe = std::env::current_exe().expect("resolve e2e_bd_816_allocation test binary");
    let retained_log = std::env::var_os("FPLINE_TESTLOG_OUT").filter(|p| !p.is_empty());
    let log_path = retained_log.as_ref().map_or_else(
        || std::env::temp_dir().join(format!("fpline-e2e-bd-816-{}.ndjson", std::process::id())),
        PathBuf::from,
    );

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg("--log-out")
        .arg(&log_path)
        .current_dir(&root)
        .env("BD816_PROBE_BIN", &current_exe);
    if let Some(xtask_bin) = discover_sibling_xtask(&current_exe) {
        cmd.env("XTASK_BIN", xtask_bin);
    }

    let output = cmd
        .output()
        .expect("failed to execute tests/e2e/formats_allocation_roundtrip.sh");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        if retained_log.is_none() {
            let _ = fs::remove_file(&log_path);
        }
        panic!(
            "BD-816 E2E script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }

    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-816 E2E summary must cite log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 12 && total_lines >= 14,
        "expected >= 12 passed BD-816 steps (>= 14 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    // Cross-check emitted NDJSON log through upstream `fpline_formats::testlog`.
    let log_bytes = fs::read(&log_path).expect("read emitted BD-816 NDJSON log");
    let decoded = testlog::decode(&log_bytes)
        .expect("emitted BD-816 NDJSON log must decode cleanly via fpline_formats::testlog");
    assert_eq!(decoded.len(), total_lines);
    assert_eq!(testlog::encode(&decoded).unwrap(), log_bytes);

    if retained_log.is_none() {
        let _ = fs::remove_file(&log_path);
    }
}
