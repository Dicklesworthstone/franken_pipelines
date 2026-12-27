#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper and compiled probe for `tests/e2e/bd090_shadow_ka_fa.sh` (`BD-090`).
//!
//! Optional M0 shadow harness behind the `D-12` firewall (dev-dependency only; never linked into
//! `BD-107` or `BD-240` product closures). Exercises imported FERC Part 201 and Part 352 charts,
//! `FMT-OUTBOX-1` writes and idempotent replay, deterministic `ShadowUncertified` folding and
//! trial-balance assertions, analytical `KA-FA-01`/`KA-FA-02`/`KA-FA-04` smoke vectors (tagged
//! `unsealed_m0_smoke_pending_bd303`), and all 4 injected fault controls, dual-validated by Rust
//! `validate_log_bytes` and `tests/e2e/testlog_v1.py`.

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    validate_log_bytes,
};
use fpline_fa_bridge::{
    AfudcInput, BasisState, BridgeError, ChartOfAccounts, EntryClass, ExpansionState,
    GroupMonthActivity, LmdiContract, OutboxBody, OutboxDocument, OutboxKey, OutboxLog, PostEntry,
    PostingLine, ProspectiveRate, ShadowExecutor, Side, WorkflowIntent, build_afudc_post_entry,
    build_depreciation_entry, compile_workflow_intent, compute_afudc, compute_lmdi_bridge,
    format_money_string, parse_civil_date_strict, run_group_schedule,
};
use fpline_money::{Ccy, Money};
use fpline_object::CasStore;
use fpline_units::Rational;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const SECRET: &str = "bd090-e2e-shadow-secret";
const PART_201_BYTES: &[u8] = include_bytes!("../../../registries/charts/ferc_part_201.toml");
const PART_352_BYTES: &[u8] = include_bytes!("../../../registries/charts/ferc_part_352.toml");
const VECTORS_BYTES: &[u8] = include_bytes!("../../../fixtures/fa_bridge/ka_fa_smoke_vectors.toml");
const FIXTURE_SRC: &str = "fixture:bd090.ka_fa_smoke_vectors.v1";

fn b3(bytes: &[u8]) -> String {
    format!("blake3:{}", hash(bytes).to_hex())
}

fn rat(n: i128, d: u128) -> Rational {
    Rational::new(n, d).expect("valid rational")
}

struct Bd090FaultLib {
    digest: Digest,
    ctrls: BTreeMap<&'static str, Vec<ControlId>>,
}

impl Bd090FaultLib {
    fn new() -> Self {
        let mut ctrls = BTreeMap::new();
        for (cls, ctrl) in [
            ("intent_outside_catalog_511", "inv_fa_02_catalog_guard"),
            ("key_conflict_560", "outbox_idempotency_conflict_guard"),
            ("unbalanced_entry", "shadow_entity_balance_law"),
            ("json_number_amount", "outbox_string_amount_encoder"),
        ] {
            ctrls.insert(cls, vec![ControlId(ctrl.to_owned())]);
        }
        Self {
            digest: hash(b"bd090.shadow_fault_library.v1"),
            ctrls,
        }
    }
}

impl FaultLibrary for Bd090FaultLib {
    fn library_digest(&self) -> Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        self.ctrls.contains_key(class_id)
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.ctrls.get(class_id).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, class_id: &str) -> u32 {
        u32::from(self.ctrls.contains_key(class_id))
    }
    fn kind(&self, class_id: &str) -> Option<MutationKind> {
        self.ctrls
            .contains_key(class_id)
            .then_some(MutationKind::Deterministic)
    }
}

fn make_key(slot: &str, pm: &str, generation: u64) -> OutboxKey {
    OutboxKey::parse(&format!(
        "fpline1:sim.w7kq2ma.3e81c0d9:fa.{slot}:BK-RC1-FERC:ENT-RC1.SYS-A:PM{pm}:g{generation}"
    ))
    .expect("valid key")
}

/// Minimal strict TOML table reader for `fixtures/fa_bridge/ka_fa_smoke_vectors.toml` so inputs
/// and expected values are parsed directly from the pinned fixture bytes.
fn parse_flat_toml(text: &str) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim().to_owned();
            continue;
        }
        let (k, v) = line.split_once('=').expect("fixture key=value");
        let val = v.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"')).expect("quoted fixture value");
        let prev = out.insert((section.clone(), k.trim().to_owned()), val.to_owned());
        assert!(prev.is_none(), "duplicate key in fixture: [{section}].{}", k.trim());
    }
    out
}

fn commit_digest_or_snapshot(fallback: &[&str]) -> String {
    if let Ok(out) = Command::new("git").args(["rev-parse", "HEAD"]).output()
        && out.status.success()
    {
        let head = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !head.is_empty() {
            return b3(head.as_bytes());
        }
    }
    b3(fallback.join("|").as_bytes())
}

fn seal(key: OutboxKey, date: &str, entry: PostEntry) -> OutboxDocument {
    OutboxDocument::seal(
        OutboxBody {
            key,
            principal_scope: "svc:bd090-e2e".into(),
            preparer: "preparer@example.invalid".into(),
            effective_date: parse_civil_date_strict(date).expect("civil date"),
            entry_class: EntryClass::Original,
            evidence_refs: vec![FIXTURE_SRC.into()],
            workpaper: None,
            entry: Some(entry),
        },
        SECRET,
    )
    .expect("seal outbox document")
}

#[allow(clippy::too_many_arguments)]
fn push_eq_str(
    log: &mut TestLog,
    ts: &str,
    vt: &mut u64,
    gate: Option<&str>,
    step: &str,
    expected: &str,
    src: &str,
    observed: &str,
    decision: &str,
    inputs: BTreeMap<String, String>,
) {
    let ok = expected == observed;
    log.push_step(StepInput {
        ts: ts.to_owned(),
        gate: gate.map(str::to_owned),
        stage: None,
        step: step.to_owned(),
        seed: Seed::None,
        inputs,
        expected: Some((TypedValue::Str(expected.to_owned()), src.to_owned())),
        observed: Some(TypedValue::Str(observed.to_owned())),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if ok { "PASS" } else { "FAIL" }.into(),
        decision: decision.to_owned(),
        reason: (!ok).then(|| format!("expected `{expected}`, got `{observed}`")),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: Some(*vt),
        elapsed_ms: "0.1".into(),
    })
    .expect("push testlog step");
    *vt += 1;
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd090_shadow_ka_fa.sh"]
fn bd090_probe_shadow_ka_fa() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD090_LOG_PATH").expect("LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD090_RUN_ID").expect("RUN_ID");
    let ts = std::env::var("FPLINE_BD090_TS").expect("TS");
    let scratch = log_path
        .parent()
        .expect("log parent")
        .join(format!(".bd090_cas_{}", std::process::id()));
    struct DirGuard(PathBuf);
    impl Drop for DirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = DirGuard(scratch.clone());
    let mut cas = CasStore::open(&scratch).expect("open CasStore");
    let lib = Bd090FaultLib::new();
    let lib_dig = format!("blake3:{}", lib.library_digest().to_hex());

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe");
    let p201_dig = b3(PART_201_BYTES);
    let p352_dig = b3(PART_352_BYTES);
    let vec_dig = b3(VECTORS_BYTES);
    let vecs = parse_flat_toml(std::str::from_utf8(VECTORS_BYTES).expect("fixture utf8"));
    let fv = |sec: &str, key: &str| -> &str {
        vecs.get(&(sec.to_owned(), key.to_owned()))
            .map(String::as_str)
            .unwrap_or_else(|| panic!("missing fixture key [{sec}].{key}"))
    };
    let fi128 = |sec: &str, key: &str| -> i128 { fv(sec, key).parse().expect("i128 fixture") };
    let fu128 = |sec: &str, key: &str| -> u128 { fv(sec, key).parse().expect("u128 fixture") };
    let ff64 = |sec: &str, key: &str| -> f64 { fv(sec, key).parse().expect("f64 fixture") };
    let seal_status = fv("meta", "seal_status");
    let commit_dig = commit_digest_or_snapshot(&[&self_dig, &p201_dig, &p352_dig, &vec_dig]);

    let start_inputs = BTreeMap::from([
        ("bin:fa_bridge_probe".into(), self_dig),
        ("chart:part201".into(), p201_dig.clone()),
        ("chart:part352".into(), p352_dig.clone()),
        ("commit".into(), commit_dig),
        ("fixtures".into(), vec_dig.clone()),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/gates.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let runner = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let mut log = TestLog::start(
        &ts,
        &run_id,
        "BD-090",
        start_inputs,
        "local-worker",
        &lane,
        "m0",
        &b3(include_bytes!("../schema/testlog-1.json")),
        &runner,
        Some(0),
    )
    .expect("start BD-090 TestLog");
    let mut vt = 1u64;

    // 1. Load imported FERC Part 201 and Part 352 charts.
    let chart201 = ChartOfAccounts::from_toml(std::str::from_utf8(PART_201_BYTES).unwrap())
        .expect("parse Part 201");
    let chart352 = ChartOfAccounts::from_toml(std::str::from_utf8(PART_352_BYTES).unwrap())
        .expect("parse Part 352");
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        None,
        "chart.load.part201",
        "ferc-usofa-part-201-v1",
        "spec:BD-090",
        &chart201.id,
        "accepted",
        BTreeMap::from([("chart".into(), p201_dig)]),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        None,
        "chart.load.part352",
        "ferc-usofa-part-352-v1",
        "spec:BD-090",
        &chart352.id,
        "accepted",
        BTreeMap::from([("chart".into(), p352_dig)]),
    );

    // 2. KA-FA-01 AFUDC cases loaded directly from the pinned smoke fixture file.
    let s_lt_w_in = AfudcInput {
        average_cwip_cents: fi128("ka_fa_01_s_lt_w", "average_cwip_cents"),
        ready_for_service_cents: 0,
        short_term_debt_cents: fi128("ka_fa_01_s_lt_w", "short_term_debt_cents"),
        short_term_rate: rat(
            fi128("ka_fa_01_s_lt_w", "short_term_rate_num"),
            fu128("ka_fa_01_s_lt_w", "short_term_rate_den"),
        ),
        long_term_debt_cents: fi128("ka_fa_01_s_lt_w", "long_term_debt_cents"),
        long_term_rate: rat(
            fi128("ka_fa_01_s_lt_w", "long_term_rate_num"),
            fu128("ka_fa_01_s_lt_w", "long_term_rate_den"),
        ),
        preferred_stock_cents: fi128("ka_fa_01_s_lt_w", "preferred_stock_cents"),
        preferred_rate: rat(
            fi128("ka_fa_01_s_lt_w", "preferred_rate_num"),
            fu128("ka_fa_01_s_lt_w", "preferred_rate_den"),
        ),
        common_equity_cents: fi128("ka_fa_01_s_lt_w", "common_equity_cents"),
        common_equity_rate: rat(
            fi128("ka_fa_01_s_lt_w", "common_equity_rate_num"),
            fu128("ka_fa_01_s_lt_w", "common_equity_rate_den"),
        ),
        expansion_state: ExpansionState::Active,
        months_since_milestone: 1,
        cessation_window_months: 6,
    };
    let s_lt_w = compute_afudc(&s_lt_w_in).expect("s < w");
    let s_gt_w = compute_afudc(&AfudcInput {
        average_cwip_cents: fi128("ka_fa_01_s_gt_w", "average_cwip_cents"),
        short_term_debt_cents: fi128("ka_fa_01_s_gt_w", "short_term_debt_cents"),
        short_term_rate: rat(
            fi128("ka_fa_01_s_gt_w", "short_term_rate_num"),
            fu128("ka_fa_01_s_gt_w", "short_term_rate_den"),
        ),
        ..s_lt_w_in
    })
    .expect("s > w");
    let s_eq_w = compute_afudc(&AfudcInput {
        short_term_debt_cents: 100_000_000 * 100,
        long_term_debt_cents: 0,
        preferred_stock_cents: 0,
        common_equity_cents: 0,
        ..s_lt_w_in
    })
    .expect("s == w");
    let w_zero = compute_afudc(&AfudcInput {
        average_cwip_cents: 0,
        long_term_debt_cents: 0,
        common_equity_cents: 0,
        ..s_lt_w_in
    })
    .expect("w == 0");

    let doc_lt = seal(
        make_key("close-afudc-lt", "2027-03", 0),
        "2027-03-31",
        build_afudc_post_entry("ENT-RC1", "AFE-101", "KA-FA-01 S<W", &s_lt_w)
            .unwrap()
            .unwrap(),
    );
    let doc_gt = seal(
        make_key("close-afudc-gt", "2027-03", 0),
        "2027-03-31",
        build_afudc_post_entry("ENT-RC1", "AFE-102", "KA-FA-01 S>W", &s_gt_w)
            .unwrap()
            .unwrap(),
    );

    // 3. KA-FA-02 3-year group depreciation schedule seeded from pinned month-1 fixture.
    let rates = [
        ProspectiveRate {
            effective_year: 2025,
            effective_month: 1,
            annual_rate: rat(
                fi128("ka_fa_02_mains_m1", "annual_rate_num"),
                fu128("ka_fa_02_mains_m1", "annual_rate_den"),
            ),
        },
        ProspectiveRate {
            effective_year: 2026,
            effective_month: 7,
            annual_rate: rat(30, 1000),
        },
    ];
    let months: Vec<GroupMonthActivity> = (0..36u16)
        .map(|i| {
            let year = 2025 + i / 12;
            let month = u8::try_from(i % 12 + 1).expect("month");
            GroupMonthActivity {
                year,
                month,
                additions_cents: if (year, month) == (2025, 6) { 4_000_000 * 100 } else { 0 },
                retirements_cents: if (year, month) == (2026, 3) { 2_000_000 * 100 } else { 0 },
                removal_cost_cents: if (year, month) == (2026, 3) { 300_000 * 100 } else { 0 },
                salvage_cents: if (year, month) == (2027, 1) { 100_000 * 100 } else { 0 },
            }
        })
        .collect();
    let sched = run_group_schedule(
        fi128("ka_fa_02_mains_m1", "opening_plant_cents"),
        100_000_000 * 100,
        &rates,
        &months,
    )
    .unwrap();
    let doc_dep = seal(
        make_key("close-dep-367", "2025-01", 0),
        "2025-01-31",
        build_depreciation_entry("ENT-RC1", "403", sched[0].depreciation.minor(), "KA-FA-02 M1")
            .unwrap(),
    );

    // 4. Write encoded FMT-OUTBOX-1 JSON documents into OutboxLog.
    let mut outbox = OutboxLog::new(SECRET).unwrap();
    for (step, gate, doc) in [
        ("outbox.write.afudc_s_lt_w", "KA-FA-01", &doc_lt),
        ("outbox.write.afudc_s_gt_w", "KA-FA-01", &doc_gt),
        ("outbox.write.dep_367_m01", "KA-FA-02", &doc_dep),
    ] {
        let encoded = doc.encode_json().unwrap();
        let outcome = outbox.append_json_bytes(&encoded).unwrap();
        push_eq_str(
            &mut log,
            &ts,
            &mut vt,
            Some(gate),
            step,
            "prepared",
            "spec:BD-090",
            if outcome.already_prepared() { "already_prepared" } else { "prepared" },
            "accepted",
            BTreeMap::from([("outbox_body".into(), outcome.receipt().body_digest.clone())]),
        );
    }

    // 5. Fold in the pure shadow executor and verify trial balance on 107 / 432 / 419.1 / 403 / 108.
    let exec = ShadowExecutor::new(&chart201, BTreeMap::new());
    let fold = exec.fold(outbox.documents(), SECRET).expect("shadow fold");
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        None,
        "shadow.fold",
        "ShadowUncertified",
        "spec:BD-090",
        fold.basis_state().as_str(),
        "measured",
        BTreeMap::from([("fold".into(), fold.fold_digest.clone())]),
    );
    let tb_obs = format!(
        "107:{}|432:{}|419.1:{}|403:{}|108:{}",
        format_money_string(Money::new(Ccy::Usd, fold.balance("ENT-RC1", "107", "USD").debit_minor)),
        format_money_string(Money::new(Ccy::Usd, fold.balance("ENT-RC1", "432", "USD").credit_minor)),
        format_money_string(Money::new(Ccy::Usd, fold.balance("ENT-RC1", "419.1", "USD").credit_minor)),
        format_money_string(Money::new(Ccy::Usd, fold.balance("ENT-RC1", "403", "USD").debit_minor)),
        format_money_string(Money::new(Ccy::Usd, fold.balance("ENT-RC1", "108", "USD").credit_minor)),
    );
    let exp_lt_b = fi128("ka_fa_01_s_lt_w", "expected_borrowed_cents");
    let exp_lt_e = fi128("ka_fa_01_s_lt_w", "expected_equity_cents");
    let exp_gt_b = fi128("ka_fa_01_s_gt_w", "expected_borrowed_cents");
    let exp_gt_e = fi128("ka_fa_01_s_gt_w", "expected_equity_cents");
    let exp_dep_m1 = fi128("ka_fa_02_mains_m1", "expected_depreciation_cents");
    let tb_exp = format!(
        "107:{}|432:{}|419.1:{}|403:{}|108:{}",
        format_money_string(Money::new(Ccy::Usd, exp_lt_b + exp_lt_e + exp_gt_b + exp_gt_e)),
        format_money_string(Money::new(Ccy::Usd, exp_lt_b + exp_gt_b)),
        format_money_string(Money::new(Ccy::Usd, exp_lt_e + exp_gt_e)),
        format_money_string(Money::new(Ccy::Usd, exp_dep_m1)),
        format_money_string(Money::new(Ccy::Usd, exp_dep_m1)),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        None,
        "shadow.tb.check",
        &tb_exp,
        FIXTURE_SRC,
        &tb_obs,
        "measured",
        BTreeMap::from([("fixtures".into(), vec_dig.clone())]),
    );

    // 6. Emit per-KA steps (KA-FA-01, KA-FA-02, KA-FA-04).
    let exp_lt_str = format!(
        "{}|{}",
        format_money_string(Money::new(Ccy::Usd, exp_lt_b)),
        format_money_string(Money::new(Ccy::Usd, exp_lt_e)),
    );
    let exp_gt_str = format!(
        "{}|{}",
        format_money_string(Money::new(Ccy::Usd, exp_gt_b)),
        format_money_string(Money::new(Ccy::Usd, exp_gt_e)),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-01"),
        "ka.fa01.s_lt_w",
        &exp_lt_str,
        FIXTURE_SRC,
        &format!(
            "{}|{}",
            format_money_string(s_lt_w.borrowed_accrual),
            format_money_string(s_lt_w.equity_accrual)
        ),
        "measured",
        BTreeMap::from([("fixtures".into(), vec_dig.clone())]),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-01"),
        "ka.fa01.s_gt_w",
        &exp_gt_str,
        FIXTURE_SRC,
        &format!(
            "{}|{}",
            format_money_string(s_gt_w.borrowed_accrual),
            format_money_string(s_gt_w.equity_accrual)
        ),
        "measured",
        BTreeMap::from([("fixtures".into(), vec_dig.clone())]),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-01"),
        "ka.fa01.s_eq_w",
        &exp_gt_str,
        "spec:BD-090",
        &format!(
            "{}|{}",
            format_money_string(s_eq_w.borrowed_accrual),
            format_money_string(s_eq_w.equity_accrual)
        ),
        "measured",
        BTreeMap::new(),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-01"),
        "ka.fa01.w_zero",
        "none|0.00 USD",
        "spec:BD-090",
        &format!(
            "{}|{}",
            if w_zero.rates.is_none() { "none" } else { "some" },
            format_money_string(w_zero.total_accrual)
        ),
        "measured",
        BTreeMap::new(),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-02"),
        "ka.fa02.367.2025_01",
        &format_money_string(Money::new(Ccy::Usd, exp_dep_m1)),
        FIXTURE_SRC,
        &format_money_string(sched[0].depreciation),
        "measured",
        BTreeMap::from([("fixtures".into(), vec_dig.clone())]),
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-02"),
        "ka.fa02.367.2026_07",
        "1255000.00 USD",
        "spec:BD-090",
        &format_money_string(sched[18].depreciation),
        "measured",
        BTreeMap::new(),
    );

    let lmdi_ex = compute_lmdi_bridge(
        &[LmdiContract {
            contract_id: "CTR-1".into(),
            base_revenue: ff64("ka_fa_04_example", "base_revenue_m"),
            current_revenue: ff64("ka_fa_04_example", "current_revenue_m"),
            factors: BTreeMap::from([
                ("rate".into(), (ff64("ka_fa_04_example", "rate_base"), ff64("ka_fa_04_example", "rate_current"))),
                ("mdq".into(), (ff64("ka_fa_04_example", "mdq_base"), ff64("ka_fa_04_example", "mdq_current"))),
                ("days".into(), (ff64("ka_fa_04_example", "days_base"), ff64("ka_fa_04_example", "days_current"))),
            ]),
        }],
        &[],
    )
    .unwrap();
    let lmdi_exp = format!(
        "L={}|rate={}|mdq={}|delta={}|closed=true",
        fv("ka_fa_04_example", "expected_log_mean_m_rounded3"),
        fv("ka_fa_04_example", "expected_rate_effect_m_rounded3"),
        fv("ka_fa_04_example", "expected_mdq_effect_m_rounded3"),
        fv("ka_fa_04_example", "expected_total_delta_m"),
    );
    let lmdi_obs = format!(
        "L={:.3}|rate={:.3}|mdq={:.3}|delta={:.3}|closed={}",
        lmdi_ex.contract_log_means["CTR-1"],
        lmdi_ex.factor_effects["rate"],
        lmdi_ex.factor_effects["mdq"],
        lmdi_ex.total_delta,
        lmdi_ex.residual.abs() < 1e-12
    );
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-04"),
        "ka.fa04.section_25_7",
        &lmdi_exp,
        FIXTURE_SRC,
        &lmdi_obs,
        "measured",
        BTreeMap::from([("fixtures".into(), vec_dig)]),
    );
    let mix = compute_lmdi_bridge(
        &[
            LmdiContract {
                contract_id: "C1".into(),
                base_revenue: 2.0,
                current_revenue: 1.0,
                factors: BTreeMap::from([("rate".into(), (1.0, 1.0)), ("volume".into(), (2.0, 1.0))]),
            },
            LmdiContract {
                contract_id: "C2".into(),
                base_revenue: 2.0,
                current_revenue: 4.0,
                factors: BTreeMap::from([("rate".into(), (2.0, 2.0)), ("volume".into(), (1.0, 2.0))]),
            },
        ],
        &[],
    )
    .unwrap();
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-04"),
        "ka.fa04.mix_shift",
        "rate=0.000|volume=1.000|closed=true",
        "spec:BD-090",
        &format!(
            "rate={:.3}|volume={:.3}|closed={}",
            mix.factor_effects["rate"],
            mix.factor_effects["volume"],
            mix.residual.abs() < 1e-12
        ),
        "measured",
        BTreeMap::new(),
    );
    let zfb = compute_lmdi_bridge(
        &[LmdiContract {
            contract_id: "C-ZERO".into(),
            base_revenue: 12.0,
            current_revenue: 0.0,
            factors: BTreeMap::from([("rate".into(), (0.5, 0.5)), ("mdq".into(), (24.0, 0.0))]),
        }],
        &[],
    )
    .unwrap();
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        Some("KA-FA-04"),
        "ka.fa04.zero_fallback",
        "fallbacks=1|delta=-12.000",
        "spec:BD-090",
        &format!("fallbacks={}|delta={:.3}", zfb.additive_fallbacks.len(), zfb.total_delta),
        "measured",
        BTreeMap::new(),
    );

    // 7. Replay outbox log idempotently and assert bitwise fold equality.
    let all_replay = outbox.append(doc_lt.clone()).unwrap().already_prepared()
        && outbox.append(doc_gt).unwrap().already_prepared()
        && outbox.append(doc_dep.clone()).unwrap().already_prepared();
    let fold2 = exec.fold(outbox.documents(), SECRET).unwrap();
    push_eq_str(
        &mut log,
        &ts,
        &mut vt,
        None,
        "outbox.replay",
        "already_prepared=true|bitwise=true",
        "spec:BD-090",
        &format!(
            "already_prepared={all_replay}|bitwise={}",
            fold.fold_digest == fold2.fold_digest && fold.basis_state() == BasisState::ShadowUncertified
        ),
        "already_prepared",
        BTreeMap::from([("fold".into(), fold2.fold_digest)]),
    );

    // 8. Injected fault controls required by BD-090.
    let f_511 = compile_workflow_intent(WorkflowIntent::Unsupported {
        intent_name: "UnsupportedMagicPost".into(),
    })
    .err()
    .and_then(|e| e.refusal())
    .is_some_and(|m| m.code == 511);

    let changed = seal(
        make_key("close-afudc-lt", "2027-03", 0),
        "2027-03-31",
        build_depreciation_entry("ENT-RC1", "403", 999 * 100, "mutated body").unwrap(),
    );
    let f_560 = outbox
        .append(changed)
        .err()
        .is_some_and(|e| e.is_alarm() && e.refusal().is_some_and(|m| m.code == 560));

    let unbal = seal(
        make_key("unbal", "2027-03", 0),
        "2027-03-31",
        PostEntry {
            description: "unbalanced fault".into(),
            source_workflow: None,
            lines: vec![
                PostingLine {
                    entity: "ENT-RC1".into(),
                    account: "403".into(),
                    side: Side::Debit,
                    amount: Money::new(Ccy::Usd, 100 * 100),
                    dimensions: BTreeMap::new(),
                    ecfr_citation: None,
                    memo: None,
                },
                PostingLine {
                    entity: "ENT-RC1".into(),
                    account: "108".into(),
                    side: Side::Credit,
                    amount: Money::new(Ccy::Usd, 90_00),
                    dimensions: BTreeMap::new(),
                    ecfr_citation: None,
                    memo: None,
                },
            ],
        },
    );
    let f_unbal = matches!(exec.fold(&[unbal], SECRET), Err(BridgeError::UnbalancedEntry { .. }));

    let raw_dep = String::from_utf8(doc_dep.encode_json().unwrap()).unwrap();
    let bad_num = raw_dep.replacen("\"1041666.67 USD\"", "1041666.67", 1);
    let f_num = matches!(
        OutboxDocument::decode_and_verify(bad_num.as_bytes(), SECRET),
        Err(BridgeError::InvalidAmount(_))
    );

    let mut faults_caught = 0u64;
    for (cls, ctrl, caught, refusal) in [
        (
            "intent_outside_catalog_511",
            "inv_fa_02_catalog_guard",
            f_511,
            Some(("FPLINE-REF-511".into(), "IntentOutsideCatalog".into())),
        ),
        (
            "key_conflict_560",
            "outbox_idempotency_conflict_guard",
            f_560,
            Some(("FPLINE-REF-560".into(), "KeyConflict".into())),
        ),
        ("unbalanced_entry", "shadow_entity_balance_law", f_unbal, None),
        ("json_number_amount", "outbox_string_amount_encoder", f_num, None),
    ] {
        if caught {
            faults_caught += 1;
        }
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: format!("shadow.fault.{cls}"),
            seed: Seed::Fixture(lib_dig.clone()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Str("caught".into()), "spec:BD-090".into())),
            observed: Some(TypedValue::Str(if caught { "caught" } else { "missed" }.into())),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if caught { "PASS" } else { "FAIL" }.into(),
            decision: if caught { "caught" } else { "missed" }.into(),
            reason: (!caught).then(|| format!("planted fault `{cls}` escaped")),
            refusal,
            fault: Some((cls.into(), lib_dig.clone(), 0, if caught { ctrl } else { "missed" }.into())),
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.1".into(),
        })
        .unwrap();
        vt += 1;
    }

    let mut vctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["fa_bridge_probe".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("1"), None, "tests/e2e/bd090_shadow_ka_fa.sh", &mut cas, &vctx)
        .expect("finish BD-090 log");
    let vres = validate_log_bytes(&bytes, &mut vctx);
    assert!(vres.valid, "Rust BD-042 validator failed on BD-090 log: {vres:?}");
    std::fs::write(&log_path, &bytes).expect("write BD-090 temp log");
    let verdict = if rcpt.crash_pack.is_none() { "PASS" } else { "FAIL" };
    println!(
        "FPLINE_BD090_SUMMARY:{{\"verdict\":\"{verdict}\",\"rust_validator_ok\":{},\"seal_status\":\"{seal_status}\",\"basis_state\":\"{}\",\"faults_caught\":{faults_caught},\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\"}}",
        vres.valid,
        fold.basis_state().as_str(),
        rcpt.raw_log_digest,
        rcpt.trace_digest,
    );
}

#[test]
fn e2e_bd_090_shadow_ka_fa_script() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf();
    let script = root.join("tests/e2e/bd090_shadow_ka_fa.sh");
    let scratch_dir = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&scratch_dir);
    let out_log = scratch_dir.join(format!("fpline_bd090_{}.ndjson", std::process::id()));
    struct FileGuard(PathBuf);
    impl Drop for FileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _out_guard = FileGuard(out_log.clone());
    let self_exe = std::env::current_exe().expect("current_exe");
    let output = Command::new("bash")
        .arg(&script)
        .arg(&out_log)
        .env("FPLINE_BD090_PROBE_BIN", &self_exe)
        .output()
        .expect("run bd090_shadow_ka_fa.sh");
    assert!(
        output.status.success(),
        "bd090_shadow_ka_fa.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_log.is_file(), "expected BD-090 testlog output file");
}
