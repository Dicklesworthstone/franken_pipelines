//! Contract tests for `fpline-coupon` (BD-041): CAS-pinned `FMT-ORACLE-1` oracles,
//! tamper rejection, tombstoning, Barlow 192.105 & manufactured-network KAs,
//! composite `K ∧ F` receipts (A-10), RM26-6 known-answer hook, and measured-only rendering.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_coupon::{
    ClaimKind, CompositeGateReceipt, CouponError, DEFAULT_FIXTURE_BUDGET_BYTES, GateChildReceipt,
    KaRunner, KaToleranceRow, OracleCaptureRecord, OracleError, OracleStore, ToleranceTable,
    barlow_192_105_micro_psi, manufactured_network_mass_residual, render_delivery_markdown,
};

fn scratch_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-coupon-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn base_capture(oracle_id: &str, version: u32, regulation_derived: bool) -> OracleCaptureRecord {
    OracleCaptureRecord {
        oracle_id: oracle_id.to_owned(),
        version,
        source: "https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-192/section-192.105".into(),
        retrieved_at: "2026-11-29T00:00:00Z".into(),
        publisher_version: "2026-11-01".into(),
        licence: "US-Federal-Public-Domain".into(),
        inputs_digest: [0u8; 32],
        outputs_digest: [0u8; 32],
        command: "python3 lab_oracles/barlow_exact.py --smys 52000 --wall 0.5 --od 24.0".into(),
        captured_by: "analyst-alice".into(),
        reviewer: "reviewer-bob".into(),
        cohort_ids: vec!["M0-KA".into()],
        cfr_edition: if regulation_derived {
            Some("49 CFR 192.105 (2026-10-01)".into())
        } else {
            None
        },
        regulation_derived,
        bead_ref: if version > 1 {
            Some("BD-041-ERR-1".into())
        } else {
            None
        },
        erratum_reason: if version > 1 {
            Some("Published CFR erratum clarification".into())
        } else {
            None
        },
        tombstoned_by_version: None,
        payload_bytes: 0,
    }
}

#[test]
fn a_rewritten_index_cannot_be_ignored_or_overwritten_by_a_cached_writer() {
    let dir = scratch_dir("stale-capture");
    let mut store = OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES).unwrap();
    let mut draft = base_capture("OR-A", 1, false);
    draft.reviewer = "  ANALYST-ALICE ".into();
    assert!(matches!(draft.validate(), Err(OracleError::SelfReviewed { .. })));
    draft.reviewer = "reviewer".into();
    draft.command = "python3 -m fpline_xbrl".into();
    assert!(matches!(draft.validate(), Err(OracleError::CandidateGenerated { .. })));
    draft.command = "independent --sum".into();
    draft.cohort_ids.push("M0-KA".into());
    assert!(matches!(draft.validate(), Err(OracleError::IncompleteCapture(_))));
    draft.cohort_ids.pop();
    let first = store.pin_oracle(draft, b"123", b"6").unwrap();
    let path = dir.join("oracles.fpln");
    let first_index = fs::read(&path).unwrap();
    store.pin_oracle(base_capture("OR-A", 2, false), b"124", b"7").unwrap();
    assert_eq!(store.get_record("OR-A", 1).unwrap().record_digest(), first.record_digest());
    let second_index = fs::read(&path).unwrap();
    fs::write(&path, &first_index).unwrap();
    assert!(store.verify_all_active().is_err());
    assert!(store.verify_and_read("OR-A", 1).is_err());
    assert!(store.pin_oracle(base_capture("OR-A", 3, false), b"125", b"8").is_err());
    assert_eq!(fs::read(&path).unwrap(), first_index);
    fs::write(&path, &second_index).unwrap();
    let mut tolerances = ToleranceTable::default();
    tolerances.register(KaToleranceRow {
        ka_id: "KA-A".into(), qoi: "sum".into(), max_abs_error_mantissa: 0, scale: 0,
        source_rule: "exact".into(),
    }).unwrap();
    let ka = KaRunner::new(&store, &tolerances);
    let result = ka.run_exact_scalar_ka("KA-A", "OR-A", 1, 1, 1, |input| {
        let mut changed = second_index.clone();
        changed[0] ^= 1;
        fs::write(&path, changed).unwrap();
        Ok(input.iter().map(|b| i128::from(*b - b'0')).sum())
    });
    assert!(matches!(result, Err(CouponError::Oracle(OracleError::Cas(_)))));
    drop(store);
    fs::write(&path, second_index).unwrap();
    assert!(matches!(OracleStore::open(&dir, 7),
        Err(OracleError::FixtureBudgetExceeded { used_bytes: 8, budget_bytes: 7 })));
}

#[test]
fn scalar_receipt_replay_binds_denominators_rules_and_versions() {
    let dir = scratch_dir("receipt-replay");
    let mut store = OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES).unwrap();
    for version in 1..=2 {
        store.pin_oracle(base_capture("OR-R", version, false), b"123", b"6").unwrap();
    }
    let table = |rule: &str| {
        let mut t = ToleranceTable::default();
        t.register(KaToleranceRow {
            ka_id: "KA-R".into(), qoi: "sum".into(), max_abs_error_mantissa: 0,
            scale: 2, source_rule: rule.into(),
        }).unwrap();
        t
    };
    let original = table("exact");
    let changed = table("different rule");
    let runner = KaRunner::new(&store, &original);
    let eval = |input: &[u8]| Ok(input.iter().map(|b| i128::from(*b - b'0')).sum());
    let k = runner.run_exact_scalar_ka("KA-R", "OR-R", 1, 1, 1, eval).unwrap();
    let other = runner.run_exact_scalar_ka("KA-R", "OR-R", 1, 1, 2, eval).unwrap();
    assert_ne!(k.gtr_id, other.gtr_id);
    let f = GateChildReceipt {
        gtr_id: "gtr_timing".into(), gate_id: "F".into(), claim_kind: ClaimKind::Performance,
        oracle_id: None, oracle_version: None, oracle_record_digest: None, passed: true,
        measured_display: "2ms".into(), expected_display: "<3ms".into(), max_error_display: "0".into(),
        denominator_passed: 1, denominator_total: 1, is_target_placeholder: false,
    };
    let compose = |child| CompositeGateReceipt::compose("GATE-R", vec![child, f.clone()]);
    let good = compose(k.clone()).unwrap();
    let render = |receipt| runner.render_verified_delivery_markdown(&[receipt]);
    assert!(render(good.clone()).unwrap().contains("0.06"));
    assert!(KaRunner::new(&store, &changed).render_verified_delivery_markdown(&[good.clone()]).is_err());
    for bad in [
        GateChildReceipt { oracle_version: None, ..k.clone() },
        GateChildReceipt { oracle_version: Some(0), ..k.clone() },
        GateChildReceipt { oracle_record_digest: Some([0; 32]), ..k.clone() },
        GateChildReceipt { gtr_id: f.gtr_id.clone(), ..k.clone() },
        GateChildReceipt { measured_display: "1 | PASS".into(), ..k.clone() },
    ] {
        assert!(compose(bad).is_err());
    }
    for bad in [
        GateChildReceipt { oracle_version: Some(2), ..k.clone() },
        GateChildReceipt { oracle_id: Some("OR-MISSING".into()), ..k.clone() },
        GateChildReceipt { measured_display: "0.07".into(), ..k.clone() },
        GateChildReceipt { expected_display: "0.05".into(), ..k.clone() },
        GateChildReceipt { denominator_total: 2, ..k.clone() },
    ] {
        let rebound = compose(bad).unwrap();
        assert_ne!(good.receipt_digest, rebound.receipt_digest);
        assert!(render(rebound).is_err());
    }
    let mut forged = good.clone();
    forged.children[0].passed = false;
    assert!(render_delivery_markdown(&[forged]).is_err());
    let mut forged = good.clone();
    forged.passed = false;
    assert!(render_delivery_markdown(&[forged]).is_err());
    let mut forged = good;
    forged.receipt_digest[0] ^= 1;
    assert!(render_delivery_markdown(&[forged]).is_err());
    let d = GateChildReceipt {
        gtr_id: "gtr_census".into(), gate_id: "D".into(), claim_kind: ClaimKind::Descriptive, ..f.clone()
    };
    let census = CompositeGateReceipt::compose("GATE-R", vec![k, f, d]).unwrap();
    assert!(render(census).unwrap().contains("**DESCRIPTIVE**"));
}

#[test]
fn oracle_store_enforces_provenance_tombstoning_and_tamper_rejection() {
    let dir = scratch_dir("oracle");
    let mut store = OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open store");

    // 0. Empty store MUST refuse verify_all_active (no vacuous Ok(0)!) and verify_manifest.
    assert!(matches!(store.verify_all_active(), Err(OracleError::EmptyStore)));
    assert!(matches!(
        store.verify_manifest(&[]),
        Err(OracleError::IncompleteCapture(_))
    ));
    assert!(matches!(
        store.verify_manifest(&["OR-BARLOW"]),
        Err(OracleError::OracleNotFound { .. })
    ));

    // 1. Self-reviewed capture (reviewer == captured_by) MUST be rejected.
    let mut self_rev = base_capture("OR-SELF", 1, false);
    self_rev.reviewer = self_rev.captured_by.clone();
    assert!(matches!(
        store.pin_oracle(self_rev, b"in", b"100"),
        Err(OracleError::SelfReviewed { .. })
    ));

    // 2. Candidate-generated oracle command (both bare and path-prefixed) MUST be rejected.
    let mut cand = base_capture("OR-CAND", 1, false);
    cand.command = "fpline ratebase screen --dump".into();
    assert!(matches!(
        store.pin_oracle(cand, b"in", b"100"),
        Err(OracleError::CandidateGenerated { .. })
    ));
    let mut cand_path = base_capture("OR-CAND-PATH", 1, false);
    cand_path.command = "/usr/local/bin/fpline".into();
    assert!(matches!(
        store.pin_oracle(cand_path, b"in", b"100"),
        Err(OracleError::CandidateGenerated { .. })
    ));

    // 3. Regulation-derived oracle without cfr_edition MUST be rejected (INV-COUP-07).
    let mut no_cfr = base_capture("OR-REG", 1, true);
    for undated in ["current", "49 CFR 192.105", "49 CFR 192.105 (2026-02-29)"] {
        no_cfr.cfr_edition = Some(undated.to_owned());
        assert!(matches!(no_cfr.validate(), Err(OracleError::MissingCfrEdition { .. })));
    }
    no_cfr.cfr_edition = Some("49 CFR 192.105 (2024-02-29)".into());
    no_cfr.validate().expect("valid leap day");

    no_cfr.cfr_edition = None;
    assert!(matches!(
        store.pin_oracle(no_cfr, b"in", b"100"),
        Err(OracleError::MissingCfrEdition { .. })
    ));

    // 3b. Oversized cohort_ids (> 4096) and caller-declared mismatched digests are rejected BEFORE touching CAS!
    let mut big_cohort = base_capture("OR-COHORT-TOO-BIG", 1, false);
    big_cohort.cohort_ids = (0..4097).map(|i| format!("C-{i}")).collect();
    assert!(matches!(
        store.pin_oracle(big_cohort, b"in", b"100"),
        Err(OracleError::IncompleteCapture(_))
    ));

    let roots_before_tamper = store.cas_store().published_roots().len();
    let mut bad_digest = base_capture("OR-BAD-DIGEST", 1, false);
    bad_digest.inputs_digest = [0xABu8; 32];
    assert!(matches!(
        store.pin_oracle(bad_digest, b"tamper-check-in", b"tamper-check-out"),
        Err(OracleError::TamperedPayload { .. })
    ));
    assert_eq!(
        store.cas_store().published_roots().len(),
        roots_before_tamper,
        "rejected tampered capture must not leave orphaned CAS roots"
    );

    // 4. Valid v1 pins cleanly, and v2 erratum tombstones v1 while preserving v1 bytes & record!
    let v1 = store
        .pin_oracle(base_capture("OR-BARLOW", 1, true), b"52000,500000,24000000,720000,1000000,1000000", b"1560000000")
        .expect("pin v1");
    let v2 = store
        .pin_oracle(base_capture("OR-BARLOW", 2, true), b"52000,500000,24000000,720000,1000000,1000000", b"1560000000")
        .expect("pin v2");
    assert_eq!(store.active_version("OR-BARLOW"), Some(2));
    assert_eq!(
        store.get_record("OR-BARLOW", 1).unwrap().tombstoned_by_version,
        Some(2)
    );
    assert_eq!(v2.version, 2);
    // Old version stays verifiable for historical evidence!
    store
        .verify_and_read("OR-BARLOW", 1)
        .expect("v1 historical bytes preserved");
    assert_eq!(store.verify_all_active().expect("verify active"), 1);
    assert_eq!(store.verify_manifest(&["OR-BARLOW"]).expect("verify manifest"), 1);
    assert!(matches!(
        store.verify_manifest(&["OR-BARLOW", "OR-BARLOW"]),
        Err(OracleError::IncompleteCapture(_))
    ));
    assert!(matches!(
        store.verify_manifest(&["OR-BARLOW", "OR-MISSING"]),
        Err(OracleError::OracleNotFound { .. })
    ));

    // 4a. Exclusive OS lock fences a second concurrent OracleStore handle on the same directory!
    assert!(matches!(
        OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES),
        Err(OracleError::StoreLocked { .. })
    ));

    // 4b. After dropping the first handle, reopening reloads pinned + tombstoned records, preserves historical bytes,
    //     and still refuses in-place overwrites of existing versions!
    drop(store);
    let mut reopened = OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("reopen oracle store");
    assert_eq!(reopened.active_version("OR-BARLOW"), Some(2));
    assert_eq!(
        reopened.get_record("OR-BARLOW", 1).unwrap().tombstoned_by_version,
        Some(2)
    );
    reopened
        .verify_and_read("OR-BARLOW", 1)
        .expect("v1 historical bytes still verifiable after reopen");
    assert!(matches!(
        reopened.pin_oracle(base_capture("OR-BARLOW", 1, true), b"overwrite", b"0"),
        Err(OracleError::VersionAlreadyExists { .. })
    ));
    assert_eq!(reopened.verify_all_active().expect("verify active after reload"), 1);

    // 5. Tampering with CAS chunk bytes after pinning MUST be caught by verify_and_read!
    let chunks_dir = dir.join("chunks");
    let mut tampered = 0usize;
    for entry in fs::read_dir(&chunks_dir).expect("read chunks dir") {
        let p = entry.expect("entry").path();
        if p.is_file() {
            let mut data = fs::read(&p).expect("read chunk");
            if let Some(first) = data.first_mut() {
                *first ^= 0xFF;
            }
            fs::write(&p, data).expect("write tampered chunk");
            tampered += 1;
        }
    }
    assert!(tampered > 0);
    assert!(matches!(
        reopened.verify_and_read("OR-BARLOW", v1.version),
        Err(OracleError::TamperedPayload { .. })
    ));
}

#[test]
fn ka_runner_barlow_manufactured_network_rm26_6_and_composite_k_and_f() {
    let dir = scratch_dir("ka");
    let mut store = OracleStore::open(&dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open store");

    // Pin Barlow 49 CFR 192.105 oracle: S=52000 psi, t=0.5 in, D=24 in, F=0.72, E=1.0, T=1.0
    // Exact: P = 2 * 52000 * 0.5 / 24 * 0.72 = 1560.000000 psi -> 1_560_000_000 micro-psi!
    store
        .pin_oracle(
            base_capture("OR-BARLOW-192-105", 1, true),
            b"52000,500000,24000000,720000,1000000,1000000",
            b"1560000000",
        )
        .expect("pin Barlow");

    // Pin manufactured 3-node loop network mass conservation oracle (residual = 0 micro-MMscfd).
    store
        .pin_oracle(
            base_capture("OR-MFG-NET-01", 1, false),
            b"receipts=100000000,50000000;deliveries=90000000,55000000;linepack=5000000",
            b"0",
        )
        .expect("pin manufactured network");

    // Pin RM26-6 FERC workpaper NOPR & Final expected values (scale 12 pp) to prove same runner handles them.
    let mut nopr_cap = base_capture("OR-RM26-6-NOPR", 1, true);
    nopr_cap.source = "FERC eLibrary 20251120-3018 'Exhibit 1'!C11".into();
    nopr_cap.cfr_edition = Some("18 CFR 342.3 (2025-11-20)".into());
    store
        .pin_oracle(nopr_cap, b"num=-222033871585344;den=156;total=196;included=156", b"-1423294048624")
        .expect("pin RM26-6 NOPR");

    let mut final_cap = base_capture("OR-RM26-6-FINAL", 1, true);
    final_cap.source = "FERC eLibrary 20260424-4000 Exh1!D12".into();
    final_cap.cfr_edition = Some("18 CFR 342.3 (2026-04-24)".into());
    store
        .pin_oracle(final_cap, b"num=-84937722671335;den=155;total=195;included=155", b"-547985307557")
        .expect("pin RM26-6 Final");

    let mut tol = ToleranceTable::default();
    tol.register(KaToleranceRow {
        ka_id: "KA-BARLOW-192-105".into(),
        qoi: "design_pressure_psig".into(),
        max_abs_error_mantissa: 0,
        scale: 6,
        source_rule: "49 CFR 192.105 exact".into(),
    })
    .unwrap();
    tol.register(KaToleranceRow {
        ka_id: "KA-MFG-NET-01".into(),
        qoi: "mass_residual_mmscfd".into(),
        max_abs_error_mantissa: 0,
        scale: 6,
        source_rule: "exact conservation".into(),
    })
    .unwrap();
    tol.register(KaToleranceRow {
        ka_id: "KA-RB-01-NOPR".into(),
        qoi: "index_adder_pp".into(),
        max_abs_error_mantissa: 1000, // 1e-9 pp
        scale: 12,
        source_rule: "RM26-6 NOPR".into(),
    })
    .unwrap();

    // Missing tolerance row refuses FPLINE-REF-187 (INV-COUP-05).
    let runner = KaRunner::new(&store, &tol);
    let missing_tol = runner
        .run_exact_scalar_ka("KA-UNREGISTERED", "OR-BARLOW-192-105", 1, 1, 1, |_| Ok(0))
        .expect_err("must refuse 187");
    assert_eq!(missing_tol.refusal_code(), Some("FPLINE-REF-187"));

    // Parse pinned oracle inputs directly (never ignore `&[u8]`!).
    let parse_barlow = |raw: &[u8]| -> Result<i128, String> {
        let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
        let vals: Vec<i128> = s
            .split(',')
            .map(|t| t.trim().parse::<i128>().map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        if vals.len() != 6 {
            return Err("expected 6 Barlow params".into());
        }
        barlow_192_105_micro_psi(vals[0], vals[1], vals[2], vals[3], vals[4], vals[5])
    };
    let barlow_rec = runner
        .run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 1, 1, parse_barlow)
        .expect("run Barlow KA");
    assert!(barlow_rec.passed);
    assert_eq!(barlow_rec.measured_display, "1560.000000");

    // Run Manufactured 3-node network KA parsing pinned input bytes.
    let parse_network = |raw: &[u8]| -> Result<i128, String> {
        let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
        let mut receipts: Option<Vec<i128>> = None;
        let mut deliveries: Option<Vec<i128>> = None;
        let mut linepack: Option<i128> = None;
        for part in s.split(';') {
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| format!("bad kv `{part}`"))?;
            let nums = || -> Result<Vec<i128>, String> {
                v.split(',')
                    .map(|t| t.trim().parse::<i128>().map_err(|e| e.to_string()))
                    .collect()
            };
            match k.trim() {
                "receipts" => receipts = Some(nums()?),
                "deliveries" => deliveries = Some(nums()?),
                "linepack" => {
                    linepack = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?);
                }
                other => return Err(format!("unknown key `{other}`")),
            }
        }
        let (Some(r), Some(d), Some(lp)) = (receipts, deliveries, linepack) else {
            return Err("missing receipts, deliveries, or linepack".into());
        };
        Ok(manufactured_network_mass_residual(&r, &d, lp))
    };
    assert!(parse_network(b"receipts=10;deliveries=10").is_err());
    let net_rec = runner
        .run_exact_scalar_ka("KA-MFG-NET-01", "OR-MFG-NET-01", 1, 3, 3, parse_network)
        .expect("run manufactured network KA");
    assert!(net_rec.passed);

    // Run RM26-6 NOPR hook (196/156 denominator), verifying non-trivial denominator and counts.
    let parse_ratio_adder = |exp_inc: u64, exp_tot: u64| {
        move |raw: &[u8]| -> Result<i128, String> {
            let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
            let (mut num, mut den, mut inc, mut tot) = (None, None, None, None);
            for part in s.split(';') {
                let (k, v) = part
                    .split_once('=')
                    .ok_or_else(|| format!("bad kv `{part}`"))?;
                match k.trim() {
                    "num" => num = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?),
                    "den" => den = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?),
                    "included" => inc = Some(v.trim().parse::<u64>().map_err(|e| e.to_string())?),
                    "total" => tot = Some(v.trim().parse::<u64>().map_err(|e| e.to_string())?),
                    other => return Err(format!("unknown key `{other}`")),
                }
            }
            let (Some(n), Some(d), Some(i), Some(t)) = (num, den, inc, tot) else {
                return Err("missing num/den/included/total".into());
            };
            if d <= 1 || i != exp_inc || t != exp_tot || d != i128::from(i) || n % d != 0 {
                return Err("ratio denominator/count mismatch".into());
            }
            Ok(n / d)
        }
    };
    let nopr_rec = runner
        .run_exact_scalar_ka("KA-RB-01-NOPR", "OR-RM26-6-NOPR", 1, 156, 196, parse_ratio_adder(156, 196))
        .expect("run RM26-6 NOPR hook");
    assert!(nopr_rec.passed);
    assert_eq!(nopr_rec.measured_display, "-1.423294048624");
    // Sensitivity check: different pinned input bytes produce a different computed value!
    assert_ne!(
        parse_barlow(b"60000,500000,24000000,720000,1000000,1000000").unwrap(),
        parse_barlow(b"52000,500000,24000000,720000,1000000,1000000").unwrap()
    );
    assert_ne!(
        parse_network(b"receipts=100000001,50000000;deliveries=90000000,55000000;linepack=5000000").unwrap(),
        0
    );
    assert_eq!(
        store
            .verify_manifest(&["OR-BARLOW-192-105", "OR-MFG-NET-01", "OR-RM26-6-NOPR", "OR-RM26-6-FINAL"])
            .expect("verify full 4-oracle manifest"),
        4
    );

    // Multi-item FAIL claiming 4/4 MUST refuse InvalidDenominator instead of fabricating 3/4!
    assert!(matches!(
        runner.run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 4, 4, |_| Ok(0)),
        Err(CouponError::InvalidDenominator { passed: 4, total: 4, .. })
    ));
    // Invalid denominators (2/1 or 0/0) are refused up front.
    assert!(matches!(
        runner.run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 2, 1, |_| Ok(1_560_000_000)),
        Err(CouponError::InvalidDenominator { passed: 2, total: 1, .. })
    ));
    assert!(matches!(
        runner.run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 0, 0, |_| Ok(1_560_000_000)),
        Err(CouponError::InvalidDenominator { passed: 0, total: 0, .. })
    ));
    // Single-item FAIL passed 1/1 deterministically records 0/1.
    let single_fail = runner
        .run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 1, 1, |_| Ok(0))
        .expect("single-item fail records 0/1");
    assert!(!single_fail.passed);
    assert_eq!(single_fail.denominator_passed, 0);
    assert_eq!(single_fail.denominator_total, 1);

    // Composite K ∧ F (A-10): a passing F child NEVER masks a failing K child,
    // and K-only, F-only, or duplicate (gate_id, claim_kind) composites MUST refuse!
    let failing_k = runner
        .run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 0, 1, |_| {
            Ok(1_550_000_000) // wrong answer!
        })
        .expect("failing K executes cleanly");
    assert!(!failing_k.passed);

    let passing_f = GateChildReceipt {
        gtr_id: "gtr_perf0001".into(),
        gate_id: "KA-BARLOW-192-105/F".into(),
        claim_kind: ClaimKind::Performance,
        oracle_id: None,
        oracle_version: None,
        oracle_record_digest: None,
        passed: true,
        measured_display: "0.4ms".into(),
        expected_display: "<= 10ms".into(),
        max_error_display: "0".into(),
        denominator_passed: 1,
        denominator_total: 1,
        is_target_placeholder: false,
    };

    assert!(matches!(
        CompositeGateReceipt::compose("GATE-K-ONLY", vec![barlow_rec.clone()]),
        Err(CouponError::MissingRequiredLeg { .. })
    ));
    assert!(matches!(
        CompositeGateReceipt::compose("GATE-F-ONLY", vec![passing_f.clone()]),
        Err(CouponError::MissingRequiredLeg { .. })
    ));
    assert!(matches!(
        CompositeGateReceipt::compose(
            "GATE-DUP-LEG",
            vec![barlow_rec.clone(), barlow_rec.clone(), passing_f.clone()]
        ),
        Err(CouponError::DuplicateChildLeg { .. })
    ));

    let comp =
        CompositeGateReceipt::compose("GATE-BARLOW-KF", vec![failing_k.clone(), passing_f.clone()])
            .expect("compose K && F");
    assert!(!comp.passed, "passing F must never mask failing K (A-10)");
    assert_eq!(comp.children.len(), 2);
    assert!(!comp.children[0].passed);
    assert!(comp.children[1].passed);

    // Render docs/delivery/ markdown from measured records (with paired F companion leg).
    let ok_comp = CompositeGateReceipt::compose(
        "GATE-M0-KA",
        vec![barlow_rec, net_rec, nopr_rec, passing_f],
    )
    .expect("compose passing M0 KA && F");
    assert!(ok_comp.passed);
    let md = render_delivery_markdown(&[ok_comp, comp]).expect("render markdown");
    assert!(md.contains("1560.000000"));
    assert!(md.contains("-1.423294048624"));
    assert!(md.contains("156/196"));

    // Attempting to render a target placeholder as a measurement MUST refuse!
    let fake_target = GateChildReceipt {
        is_target_placeholder: true,
        ..failing_k
    };
    assert!(matches!(
        CompositeGateReceipt::compose("GATE-FAKE", vec![fake_target]),
        Err(CouponError::TargetUsedAsMeasurement { .. })
    ));

    #[cfg(unix)]
    {
        let base = std::env::temp_dir().join(format!("fpline_oracle_sym_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let target = base.join("outside.bin");
        std::fs::write(&target, b"x").unwrap();
        // Wave-9 SD-MED #5: symlinked oracles.fpln fails closed on open.
        std::os::unix::fs::symlink(&target, base.join("oracles.fpln")).unwrap();
        let Err(e_idx) = OracleStore::open(&base, DEFAULT_FIXTURE_BUDGET_BYTES) else {
            panic!("symlinked oracles.fpln must fail closed");
        };
        assert!(format!("{e_idx:?}").contains("symlink"), "symlinked oracles.fpln must fail closed: {e_idx:?}");
        let _ = std::fs::remove_file(base.join("oracles.fpln"));
        // Symlinked .oracle.lock fails closed on open.
        let _ = std::fs::remove_file(base.join(".oracle.lock"));
        std::os::unix::fs::symlink(&target, base.join(".oracle.lock")).unwrap();
        let Err(e_lock) = OracleStore::open(&base, DEFAULT_FIXTURE_BUDGET_BYTES) else {
            panic!("symlinked .oracle.lock must fail closed");
        };
        assert!(format!("{e_lock:?}").contains("symlink"), "symlinked .oracle.lock must fail closed: {e_lock:?}");
        // Wave-11 SD-3/SD-7: trailing-slash symlink root and parent-traversal root fail closed.
        let sym_root = std::env::temp_dir().join(format!("fpline_oracle_sroot_{}", std::process::id()));
        let _ = std::fs::remove_file(&sym_root);
        std::os::unix::fs::symlink(&base, &sym_root).unwrap();
        let sym_slash = std::path::PathBuf::from(format!("{}/", sym_root.display()));
        let Err(e_sr) = OracleStore::open(&sym_slash, DEFAULT_FIXTURE_BUDGET_BYTES) else {
            panic!("trailing-slash symlink oracle root must fail closed");
        };
        assert!(format!("{e_sr:?}").contains("symlink"), "got {e_sr:?}");
        let Err(e_dd) = OracleStore::open(&sym_root.join("sub").join(".."), DEFAULT_FIXTURE_BUDGET_BYTES) else {
            panic!("parent-traversal oracle root must fail closed");
        };
        assert!(format!("{e_dd:?}").contains("parent-traversal"), "got {e_dd:?}");
        // Wave-12 SD-1: symlinked .oracle.lock must fail closed BEFORE CasStore creates subdirs.
        let lock_first = std::env::temp_dir().join(format!("fpline_oracle_lockfirst_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&lock_first);
        std::fs::create_dir_all(&lock_first).unwrap();
        std::os::unix::fs::symlink(&target, lock_first.join(".oracle.lock")).unwrap();
        let Err(e_lf) = OracleStore::open(&lock_first, DEFAULT_FIXTURE_BUDGET_BYTES) else {
            panic!("symlinked .oracle.lock must fail before CAS init");
        };
        assert!(format!("{e_lf:?}").contains("symlink"), "got {e_lf:?}");
        assert!(std::fs::symlink_metadata(lock_first.join("chunks")).is_err(), "CAS subdirs must not be created before .oracle.lock");
        let _ = std::fs::remove_dir_all(&lock_first);

        // Wave-12 SD-5: post-open swapped oracle root_dir fails pin_oracle with identity mismatch.
        let swap_root = std::env::temp_dir().join(format!("fpline_oracle_swap_{}", std::process::id()));
        let swap_old = std::env::temp_dir().join(format!("fpline_oracle_swap_old_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&swap_root);
        let _ = std::fs::remove_dir_all(&swap_old);
        let mut swap_store = OracleStore::open(&swap_root, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open swap");
        std::fs::rename(&swap_root, &swap_old).unwrap();
        std::fs::create_dir_all(&swap_root).unwrap();
        std::fs::write(swap_root.join(".oracle.lock"), b"").unwrap();
        let e_sw = swap_store
            .pin_oracle(base_capture("OR-SWAP", 1, true), b"in", b"out")
            .err()
            .expect("swapped root_dir must fail pin_oracle");
        assert!(format!("{e_sw:?}").contains("identity changed"), "got {e_sw:?}");
        // Wave-13 W12-SD-4: verify_all_active & verify_and_read must also reject swapped root and unlinked .oracle.lock.
        let e_va = swap_store.verify_all_active().expect_err("empty verify_all_active must reject swapped root");
        assert!(format!("{e_va:?}").contains("identity changed"), "got {e_va:?}");
        let e_vr = swap_store.verify_and_read("OR-SWAP", 1).expect_err("verify_and_read must reject swapped root");
        assert!(format!("{e_vr:?}").contains("identity changed"), "got {e_vr:?}");
        let lock_swap = std::env::temp_dir().join(format!("fpline_oracle_lockswap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&lock_swap);
        let mut lock_store = OracleStore::open(&lock_swap, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open lockswap");
        lock_store.pin_oracle(base_capture("OR-LS", 1, true), b"in", b"out").expect("pin");
        std::fs::remove_file(lock_swap.join(".oracle.lock")).unwrap();
        std::fs::write(lock_swap.join(".oracle.lock"), b"").unwrap();
        let e_lvr = lock_store.verify_and_read("OR-LS", 1).expect_err("replaced .oracle.lock must fail verify_and_read");
        assert!(matches!(e_lvr, OracleError::Cas(_)), "expected Cas error, got {e_lvr:?}");
        assert!(lock_store.verify_all_active().is_err(), "replaced .oracle.lock must fail verify_all_active");
        let _ = std::fs::remove_dir_all(&lock_swap);
        let _ = std::fs::remove_dir_all(&swap_root);
        let _ = std::fs::remove_dir_all(&swap_old);

        let _ = std::fs::remove_file(&sym_root);
        let _ = std::fs::remove_dir_all(&base);
    }
    let Err(e_empty) = OracleStore::open(std::path::Path::new(""), DEFAULT_FIXTURE_BUDGET_BYTES) else {
        panic!("empty oracle root must fail closed");
    };
    assert!(format!("{e_empty:?}").contains("empty"), "got {e_empty:?}");
}
