#![forbid(unsafe_code)]
#![allow(clippy::inconsistent_digit_grouping)]

//! Comprehensive unit, property, metamorphic, negative, chart, workpaper-binding, and D-12
//! manifest firewall tests for `fpline-fa-bridge` (`BD-090`).

use fpline_fa_bridge::{
    AdditiveKind, AdditiveLine, AfudcInput, BasisState, BridgeError, ChartOfAccounts, EntryClass,
    ExpansionState, GroupMonthActivity, LmdiContract, NormalBalance, OutboxBody, OutboxDocument,
    OutboxKey, OutboxLog, PeriodStatus, PostEntry, PostingLine, ProspectiveRate, RefusalExit,
    ShadowExecutor, Side,
    WorkflowIntent, WorkpaperBinding, build_afudc_post_entry, build_depreciation_entry,
    build_removal_cost_entry, build_retirement_entry, build_salvage_entry, compile_workflow_intent,
    compute_afudc, compute_lmdi_bridge, compute_monthly_depreciation, format_money_string,
    log_mean, parse_civil_date_strict, parse_money_string, run_group_schedule,
};
use fpline_money::{Ccy, Money};
use fpline_units::Rational;
use std::collections::BTreeMap;

const SECRET: &str = "bd090-test-preparer-secret";
const PART_201_TOML: &str = include_str!("../../../registries/charts/ferc_part_201.toml");
const PART_352_TOML: &str = include_str!("../../../registries/charts/ferc_part_352.toml");
const CARGO_TOML: &str = include_str!("../Cargo.toml");

fn rat(n: i128, d: u128) -> Rational {
    Rational::new(n, d).expect("valid rational")
}

fn usd(cents: i128) -> Money {
    Money::new(Ccy::Usd, cents)
}

fn part201() -> ChartOfAccounts {
    ChartOfAccounts::from_toml(PART_201_TOML).expect("load Part 201 chart")
}

fn base_afudc_s_lt_w() -> AfudcInput {
    AfudcInput {
        average_cwip_cents: 100_000_000_00,
        ready_for_service_cents: 0,
        short_term_debt_cents: 20_000_000_00,
        short_term_rate: rat(5, 100),
        long_term_debt_cents: 600_000_000_00,
        long_term_rate: rat(55, 1000),
        preferred_stock_cents: 0,
        preferred_rate: rat(0, 1),
        common_equity_cents: 400_000_000_00,
        common_equity_rate: rat(12, 100),
        expansion_state: ExpansionState::Active,
        months_since_milestone: 1,
        cessation_window_months: 6,
    }
}

fn sample_key(slot: &str, pm: &str, generation: u64) -> OutboxKey {
    let raw = format!("fpline1:sim.w7kq2ma.3e81c0d9:fa.{slot}:BK-RC1-FERC:ENT-RC1.SYS-A:PM{pm}:g{generation}");
    OutboxKey::parse(&raw).expect("valid outbox key")
}

fn seal_original(key: OutboxKey, date: &str, entry: PostEntry) -> OutboxDocument {
    let body = OutboxBody {
        key,
        principal_scope: "svc:shadow-runner".into(),
        preparer: "alice@example.invalid".into(),
        effective_date: parse_civil_date_strict(date).expect("date"),
        entry_class: EntryClass::Original,
        evidence_refs: vec!["ev:wp-001".into()],
        workpaper: None,
        entry: Some(entry),
    };
    OutboxDocument::seal(body, SECRET).expect("seal doc")
}

#[test]
fn afudc_s_lt_w() {
    let res = compute_afudc(&base_afudc_s_lt_w()).expect("afudc s < w");
    let rates = res.rates.expect("rates present when W > 0");
    assert_eq!(rates.sigma, rat(1, 5));
    assert_eq!(rates.borrowed_rate, rat(364, 10_000));
    assert_eq!(rates.equity_rate, rat(384, 10_000));
    assert_eq!(res.borrowed_accrual, usd(303_333_33));
    assert_eq!(res.equity_accrual, usd(320_000_00));
    assert_eq!(res.total_accrual, usd(623_333_33));

    let entry = build_afudc_post_entry("ENT-RC1", "AFE-101", "AFUDC S<W", &res)
        .expect("build")
        .expect("non-zero entry");
    let doc = seal_original(sample_key("close-afudc", "2027-03", 0), "2027-03-31", entry);
    let chart = part201();
    let fold = ShadowExecutor::new(&chart, BTreeMap::new())
        .fold(&[doc], SECRET)
        .expect("shadow fold");
    assert_eq!(fold.basis_state(), BasisState::ShadowUncertified);
    assert_eq!(fold.balance("ENT-RC1", "107", "USD").debit_minor, 623_333_33);
    assert_eq!(fold.balance("ENT-RC1", "432", "USD").credit_minor, 303_333_33);
    assert_eq!(fold.balance("ENT-RC1", "419.1", "USD").credit_minor, 320_000_00);
}

#[test]
fn afudc_s_gt_w() {
    let mut input = base_afudc_s_lt_w();
    input.short_term_debt_cents = 120_000_000_00;
    let res = compute_afudc(&input).expect("afudc s > w");
    let rates = res.rates.expect("rates present");
    assert_eq!(rates.sigma, Rational::ONE);
    assert_eq!(rates.borrowed_rate, rat(5, 100));
    assert_eq!(rates.equity_rate, Rational::ZERO);
    assert_eq!(res.borrowed_accrual, usd(416_666_67));
    assert_eq!(res.equity_accrual, usd(0));
    assert_eq!(res.total_accrual, usd(416_666_67));
}

#[test]
fn afudc_s_equals_w() {
    let input = AfudcInput {
        average_cwip_cents: 100_000_000_00,
        ready_for_service_cents: 0,
        short_term_debt_cents: 100_000_000_00,
        short_term_rate: rat(5, 100),
        // D + P + C == 0 must be unreachable (never evaluated when S == W > 0).
        long_term_debt_cents: 0,
        long_term_rate: rat(0, 1),
        preferred_stock_cents: 0,
        preferred_rate: rat(0, 1),
        common_equity_cents: 0,
        common_equity_rate: rat(0, 1),
        expansion_state: ExpansionState::Active,
        months_since_milestone: 0,
        cessation_window_months: 6,
    };
    let res = compute_afudc(&input).expect("S == W must not divide by D+P+C=0");
    let rates = res.rates.expect("rates present");
    assert_eq!(rates.sigma, Rational::ONE);
    assert_eq!(rates.borrowed_rate, rat(5, 100));
    assert_eq!(rates.equity_rate, Rational::ZERO);
    assert_eq!(res.borrowed_accrual, usd(416_666_67));
    assert_eq!(res.equity_accrual, usd(0));
}

#[test]
fn afudc_w_zero() {
    let mut input = base_afudc_s_lt_w();
    input.average_cwip_cents = 0;
    input.long_term_debt_cents = 0;
    input.common_equity_cents = 0;
    let res = compute_afudc(&input).expect("W == 0 returns zero without rate");
    assert!(res.rates.is_none());
    assert_eq!(res.borrowed_accrual, usd(0));
    assert_eq!(res.equity_accrual, usd(0));
    assert_eq!(res.total_accrual, usd(0));
    assert!(
        build_afudc_post_entry("ENT-RC1", "AFE-101", "zero", &res)
            .expect("ok")
            .is_none()
    );
}

#[test]
fn afudc_cancelled_cwip() {
    let mut input = base_afudc_s_lt_w();
    input.expansion_state = ExpansionState::Cancelled;
    let err = compute_afudc(&input).expect_err("cancelled CWIP refuses 517");
    let meta = err.refusal().expect("refusal meta");
    assert_eq!(meta.code, 517);
    assert_eq!(meta.title, "AfudcOnCancelledCwip");
    assert_eq!(meta.exit, RefusalExit::Invariant);
}

#[test]
fn afudc_ready_for_service_stop() {
    let mut partial = base_afudc_s_lt_w();
    partial.ready_for_service_cents = 40_000_000_00; // $60M remains eligible; S=$20M -> sigma=1/3
    let r_part = compute_afudc(&partial).expect("partial ready for service");
    assert_eq!(r_part.eligible_cwip_cents, 60_000_000_00);
    assert_eq!(r_part.rates.expect("rates").sigma, rat(1, 3));

    let mut full = base_afudc_s_lt_w();
    full.ready_for_service_cents = full.average_cwip_cents;
    let r_full = compute_afudc(&full).expect("fully in service stops accrual");
    assert!(r_full.rates.is_none());
    assert_eq!(r_full.total_accrual, usd(0));
}

#[test]
fn afudc_no_milestone_window() {
    let mut input = base_afudc_s_lt_w();
    input.months_since_milestone = 7;
    input.cessation_window_months = 6;
    let err = compute_afudc(&input).expect_err("stalled CWIP refuses 517");
    assert_eq!(err.refusal().expect("meta").code, 517);
}

#[test]
fn dep_mains_example() {
    let dep = compute_monthly_depreciation(500_000_000_00, 500_000_000_00, rat(25, 1000))
        .expect("mains dep");
    assert_eq!(dep, usd(1_041_666_67));
}

#[test]
fn retirement_no_gain_loss() {
    let ret = build_retirement_entry("ENT-RC1", "367", 2_000_000_00, "Retire mains segment")
        .expect("ret");
    let rem = build_removal_cost_entry("ENT-RC1", "131", 300_000_00, "Removal cost").expect("rem");
    let sal = build_salvage_entry("ENT-RC1", "131", 50_000_00, "Scrap salvage").expect("sal");
    let d1 = seal_original(sample_key("retire", "2027-06", 0), "2027-06-30", ret);
    let d2 = seal_original(sample_key("removal", "2027-06", 0), "2027-06-30", rem);
    let d3 = seal_original(sample_key("salvage", "2027-06", 0), "2027-06-30", sal);
    let chart = part201();
    let fold = ShadowExecutor::new(&chart, BTreeMap::new())
        .fold(&[d1, d2, d3], SECRET)
        .expect("fold");
    // Dr 108 $2.3M, Cr 108 $0.05M; Cr 367 $2.0M; net cash Cr $0.25M; zero gain/loss lines.
    assert_eq!(fold.balance("ENT-RC1", "108", "USD").debit_minor, 2_300_000_00);
    assert_eq!(fold.balance("ENT-RC1", "108", "USD").credit_minor, 50_000_00);
    assert_eq!(fold.balance("ENT-RC1", "367", "USD").credit_minor, 2_000_000_00);
    assert_eq!(fold.balance("ENT-RC1", "131", "USD").net_debit_minor().unwrap(), -250_000_00);
}

#[test]
fn dep_rate_change_prospective() {
    let base_rates = vec![ProspectiveRate {
        effective_year: 2025,
        effective_month: 1,
        annual_rate: rat(25, 1000),
    }];
    let changed_rates = vec![
        base_rates[0],
        ProspectiveRate {
            effective_year: 2026,
            effective_month: 7,
            annual_rate: rat(30, 1000),
        },
    ];
    let mut months = Vec::new();
    for i in 0..36u16 {
        let year = 2025 + i / 12;
        let month = (i % 12 + 1) as u8;
        months.push(GroupMonthActivity {
            year,
            month,
            additions_cents: if (year, month) == (2025, 6) { 4_000_000_00 } else { 0 },
            retirements_cents: if (year, month) == (2026, 3) { 2_000_000_00 } else { 0 },
            removal_cost_cents: if (year, month) == (2026, 3) { 300_000_00 } else { 0 },
            salvage_cents: if (year, month) == (2027, 1) { 100_000_00 } else { 0 },
        });
    }
    let s_base = run_group_schedule(500_000_000_00, 100_000_000_00, &base_rates, &months).unwrap();
    let s_chg = run_group_schedule(500_000_000_00, 100_000_000_00, &changed_rates, &months).unwrap();
    assert_eq!(s_chg[0].depreciation, usd(1_041_666_67));
    // Months 0..18 (2025-01 through 2026-06) MUST NOT be restated.
    assert_eq!(&s_base[..18], &s_chg[..18]);
    // Month 18 (2026-07) picks up 3.0% on $502M = $1,255,000.00.
    assert_eq!(s_chg[18].applied_annual_rate, rat(30, 1000));
    assert_eq!(s_chg[18].depreciation, usd(1_255_000_00));
    // Fold month-1 depreciation into shadow book.
    let entry = build_depreciation_entry("ENT-RC1", "403", s_chg[0].depreciation.minor(), "M1 dep")
        .unwrap();
    let doc = seal_original(sample_key("close-dep", "2025-01", 0), "2025-01-31", entry);
    let chart = part201();
    let fold = ShadowExecutor::new(&chart, BTreeMap::new()).fold(&[doc], SECRET).unwrap();
    assert_eq!(fold.balance("ENT-RC1", "403", "USD").debit_minor, 1_041_666_67);
    assert_eq!(fold.balance("ENT-RC1", "108", "USD").credit_minor, 1_041_666_67);
}

#[test]
fn lmdi_example() {
    let c = LmdiContract {
        contract_id: "CTR-1".into(),
        base_revenue: 292.00,
        current_revenue: 291.27,
        factors: BTreeMap::from([
            ("rate".into(), (0.40, 0.42)),
            ("mdq".into(), (2.0, 1.9)),
            ("days".into(), (365.0, 365.0)),
        ]),
    };
    let rep = compute_lmdi_bridge(&[c], &[]).expect("lmdi §25.7 example");
    let lm = rep.contract_log_means["CTR-1"];
    assert!((lm - 291.635).abs() < 0.001, "L={lm}");
    assert!((rep.factor_effects["rate"] - 14.229).abs() < 0.001);
    assert!((rep.factor_effects["mdq"] + 14.959).abs() < 0.001);
    assert_eq!(rep.factor_effects["days"], 0.0);
    assert!((rep.total_delta + 0.730).abs() < 1e-12);
    assert!(rep.residual.abs() < 1e-12);
    assert!(rep.additive_fallbacks.is_empty());
}

#[test]
fn lmdi_mix_shift() {
    let contracts = vec![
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
    ];
    let rep = compute_lmdi_bridge(&contracts, &[]).expect("mix shift");
    assert_eq!(rep.factor_effects["rate"], 0.0);
    assert!((rep.factor_effects["volume"] - 1.0).abs() < 1e-12);
    assert!(rep.residual.abs() < 1e-12);

    // Same-revenue + expiry line.
    assert_eq!(log_mean(42.5, 42.5).unwrap(), 42.5);
    let same = LmdiContract {
        contract_id: "C-SAME".into(),
        base_revenue: 10.0,
        current_revenue: 10.0,
        factors: BTreeMap::from([("rate".into(), (2.0, 2.0)), ("volume".into(), (5.0, 5.0))]),
    };
    let expiry = AdditiveLine {
        id: "C-EXP".into(),
        kind: AdditiveKind::Expiry,
        base_amount: 7.5,
        current_amount: 0.0,
    };
    let rep2 = compute_lmdi_bridge(&[same], &[expiry]).expect("same + expiry");
    assert_eq!(rep2.factor_effects["rate"], 0.0);
    assert_eq!(rep2.additive_lines, vec![("C-EXP".into(), AdditiveKind::Expiry, -7.5)]);
    assert!(rep2.residual.abs() < 1e-12);
}

#[test]
fn lmdi_zero_factor_fallback() {
    let zero_c = LmdiContract {
        contract_id: "C-ZERO".into(),
        base_revenue: 12.0,
        current_revenue: 0.0,
        factors: BTreeMap::from([("rate".into(), (0.5, 0.5)), ("mdq".into(), (24.0, 0.0))]),
    };
    let neg_c = LmdiContract {
        contract_id: "C-NEG".into(),
        base_revenue: 5.0,
        current_revenue: -2.0,
        factors: BTreeMap::from([("rate".into(), (1.0, -0.4)), ("mdq".into(), (5.0, 5.0))]),
    };
    let rep = compute_lmdi_bridge(&[zero_c, neg_c], &[]).expect("fallback");
    assert_eq!(rep.additive_fallbacks.len(), 2);
    assert!(rep.contract_log_means.is_empty());
    assert!((rep.total_delta + 19.0).abs() < 1e-12);
    assert!(rep.residual.abs() < 1e-12);
}

#[test]
fn outbox_amount_string() {
    assert_eq!(format_money_string(usd(303_333_33)), "303333.33 USD");
    assert_eq!(parse_money_string("303333.33 USD").unwrap(), usd(303_333_33));
    assert!(matches!(
        parse_money_string("100.00 Dth"),
        Err(BridgeError::PhysicalQuantityRejected(_))
    ));
    assert!(matches!(
        parse_money_string("100.00 EUR"),
        Err(BridgeError::CurrencyMismatch(_))
    ));
    assert!(matches!(
        parse_civil_date_strict("2027-03-31T00:00:00Z"),
        Err(BridgeError::InvalidEffectiveDate(_))
    ));

    let entry = build_depreciation_entry("ENT-RC1", "403", 100_00, "dep").unwrap();
    let doc = seal_original(sample_key("close-dep", "2027-03", 0), "2027-03-31", entry);
    let raw = String::from_utf8(doc.encode_json().unwrap()).unwrap();
    let mut_num = raw.replacen("\"100.00 USD\"", "100.00", 1);
    assert!(matches!(
        OutboxDocument::decode_and_verify(mut_num.as_bytes(), SECRET),
        Err(BridgeError::InvalidAmount(_))
    ));
    let mut_inst = raw.replace("\"2027-03-31\"", "\"2027-03-31T12:00:00Z\"");
    assert!(matches!(
        OutboxDocument::decode_and_verify(mut_inst.as_bytes(), SECRET),
        Err(BridgeError::InvalidEffectiveDate(_))
    ));
    let mut_intent = raw.replace("\"PostEntry\"", "\"InventedLedgerOp\"");
    let err = OutboxDocument::decode_and_verify(mut_intent.as_bytes(), SECRET).unwrap_err();
    assert_eq!(err.refusal().expect("511").code, 511);

    let rt = OutboxDocument::decode_and_verify(raw.as_bytes(), SECRET).expect("roundtrip");
    assert_eq!(rt, doc);
}

#[test]
fn key_replay() {
    let mut log = OutboxLog::new(SECRET).unwrap();
    let k = sample_key("close-dep", "2027-03", 0);
    let d1 = seal_original(k.clone(), "2027-03-31", build_depreciation_entry("ENT-RC1", "403", 500_00, "dep").unwrap());
    let first = log.append(d1.clone()).unwrap();
    assert!(!first.already_prepared());
    let replay = log.append(d1.clone()).unwrap();
    assert!(replay.already_prepared());
    assert_eq!(replay.receipt().body_digest, first.receipt().body_digest);
    assert_eq!(log.documents().len(), 1);

    let d_diff = seal_original(k, "2027-03-31", build_depreciation_entry("ENT-RC1", "403", 600_00, "dep").unwrap());
    let err = log.append(d_diff).unwrap_err();
    assert!(err.is_alarm());
    let meta = err.refusal().expect("560");
    assert_eq!(meta.code, 560);
    assert_eq!(meta.title, "KeyConflict");
    assert_eq!(meta.exit, RefusalExit::Conflict);
}

#[test]
fn outbox_gen_supersession() {
    let mut log = OutboxLog::new(SECRET).unwrap();
    let k0 = sample_key("close-dep", "2027-03", 0);
    let k1 = sample_key("close-dep", "2027-03", 1);
    let k2 = sample_key("close-dep", "2027-03", 2);
    let d0 = seal_original(k0.clone(), "2027-03-31", build_depreciation_entry("ENT-RC1", "403", 500_00, "v0").unwrap());
    log.append(d0).unwrap();

    // A second live Original in the same slot (even at g1) is refused.
    let bad_orig = seal_original(k1.clone(), "2027-03-31", build_depreciation_entry("ENT-RC1", "403", 550_00, "v1").unwrap());
    assert!(matches!(log.append(bad_orig), Err(BridgeError::DuplicateSlotOriginal(_))));

    // Supersede g0 with g1 cleanly.
    let sup = OutboxDocument::seal(
        OutboxBody {
            key: k1.clone(),
            principal_scope: "svc:shadow-runner".into(),
            preparer: "alice@example.invalid".into(),
            effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
            entry_class: EntryClass::Supersession {
                supersedes_key: k0.as_str().into(),
                reason: "revised balance".into(),
            },
            evidence_refs: vec!["ev:wp-002".into()],
            workpaper: None,
            entry: Some(build_depreciation_entry("ENT-RC1", "403", 700_00, "v1").unwrap()),
        },
        SECRET,
    )
    .unwrap();
    log.append(sup).unwrap();
    assert_eq!(log.live_key_for_slot(&k0.slot_id()), Some(k1.as_str()));

    let chart = part201();
    let fold = ShadowExecutor::new(&chart, BTreeMap::new()).fold(log.documents(), SECRET).unwrap();
    assert_eq!(fold.balance("ENT-RC1", "403", "USD").net_debit_minor().unwrap(), 700_00);

    // Withdraw g1 -> slot has no live entry and net TB is zero.
    let wd = OutboxDocument::seal(
        OutboxBody {
            key: k2,
            principal_scope: "svc:shadow-runner".into(),
            preparer: "alice@example.invalid".into(),
            effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
            entry_class: EntryClass::Withdrawal {
                target_key: k1.as_str().into(),
                reason: "cancelled run".into(),
            },
            evidence_refs: vec!["ev:wp-003".into()],
            workpaper: None,
            entry: None,
        },
        SECRET,
    )
    .unwrap();
    log.append(wd).unwrap();
    assert_eq!(log.live_key_for_slot(&k0.slot_id()), None);
    let fold2 = ShadowExecutor::new(&chart, BTreeMap::new()).fold(log.documents(), SECRET).unwrap();
    assert_eq!(fold2.balance("ENT-RC1", "403", "USD").net_debit_minor().unwrap(), 0);
}

#[test]
fn closed_period_original_refused() {
    let chart = part201();
    let periods = BTreeMap::from([("2027-03".into(), PeriodStatus::Closed)]);
    let doc = seal_original(
        sample_key("close-dep", "2027-03", 0),
        "2027-03-31",
        build_depreciation_entry("ENT-RC1", "403", 100_00, "dep").unwrap(),
    );
    assert!(matches!(
        ShadowExecutor::new(&chart, periods).fold(&[doc], SECRET),
        Err(BridgeError::ClosedPeriodOriginal { .. })
    ));
}

#[test]
fn adjusting_closed_needs_approval() {
    let chart = part201();
    let periods = BTreeMap::from([("2027-03".into(), PeriodStatus::Closed)]);
    let mk = |approvals: Vec<String>| {
        OutboxDocument::seal(
            OutboxBody {
                key: sample_key("adj-dep", "2027-03", 0),
                principal_scope: "svc:shadow-runner".into(),
                preparer: "alice@example.invalid".into(),
                effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
                entry_class: EntryClass::Adjusting { approvals },
                evidence_refs: vec!["ev:adj-1".into()],
                workpaper: None,
                entry: Some(build_depreciation_entry("ENT-RC1", "403", 100_00, "adj").unwrap()),
            },
            SECRET,
        )
        .unwrap()
    };
    assert!(matches!(
        ShadowExecutor::new(&chart, periods.clone()).fold(&[mk(vec![])], SECRET),
        Err(BridgeError::ApprovalRequiredForAdjusting { .. })
    ));
    let fold = ShadowExecutor::new(&chart, periods)
        .fold(&[mk(vec!["apr:controller-1".into()])], SECRET)
        .expect("approved adjusting entry accepted");
    assert_eq!(fold.basis_state(), BasisState::ShadowUncertified);
}

#[test]
fn entity_balance() {
    let entry = PostEntry {
        description: "cross-entity unbalanced".into(),
        source_workflow: None,
        lines: vec![
            PostingLine {
                entity: "ENT-A".into(),
                account: "403".into(),
                side: Side::Debit,
                amount: usd(100_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
            PostingLine {
                entity: "ENT-B".into(),
                account: "108".into(),
                side: Side::Credit,
                amount: usd(100_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
        ],
    };
    let doc = seal_original(sample_key("xent", "2027-03", 0), "2027-03-31", entry);
    let chart = part201();
    assert!(matches!(
        ShadowExecutor::new(&chart, BTreeMap::new()).fold(&[doc], SECRET),
        Err(BridgeError::UnbalancedEntry { .. })
    ));
}

#[test]
fn shadow_and_catalog_negative_controls() {
    let chart = part201();
    assert_eq!(chart.get("108").unwrap().normal_balance, NormalBalance::Credit);
    let exec = ShadowExecutor::new(&chart, BTreeMap::new());

    // 511 out-of-catalog workflow intent.
    let err_511 = compile_workflow_intent(WorkflowIntent::Unsupported {
        intent_name: "CloseYearArbitrary".into(),
    })
    .unwrap_err();
    assert_eq!(err_511.refusal().unwrap().code, 511);

    // Non-leaf posting refused.
    let non_leaf = build_depreciation_entry("ENT-RC1", "100-HDR", 50_00, "bad header").unwrap();
    assert!(matches!(
        exec.fold(&[seal_original(sample_key("nl", "2027-03", 0), "2027-03-31", non_leaf)], SECRET),
        Err(BridgeError::NonLeafAccount(_))
    ));

    // Missing required `project` dimension on account 107 refused.
    let no_proj = build_depreciation_entry("ENT-RC1", "107", 50_00, "missing project").unwrap();
    assert!(matches!(
        exec.fold(&[seal_original(sample_key("np", "2027-03", 0), "2027-03-31", no_proj)], SECRET),
        Err(BridgeError::MissingRequiredDimension { ref account, ref dimension })
            if account == "107" && dimension == "project"
    ));

    // Forbidden dimension `fund` rejected.
    let mut bad_dim = build_depreciation_entry("ENT-RC1", "403", 50_00, "bad dim").unwrap();
    bad_dim.lines[0].dimensions.insert("fund".into(), "F1".into());
    assert!(matches!(
        compile_workflow_intent(WorkflowIntent::PostEntry(bad_dim)),
        Err(BridgeError::ForbiddenDimension(_))
    ));

    // CAD leg in USD book refused with 182 CurrencyMismatch.
    let cad = PostEntry {
        description: "cad leg".into(),
        source_workflow: None,
        lines: vec![
            PostingLine {
                entity: "ENT-RC1".into(),
                account: "403".into(),
                side: Side::Debit,
                amount: Money::new(Ccy::Cad, 50_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
            PostingLine {
                entity: "ENT-RC1".into(),
                account: "108".into(),
                side: Side::Credit,
                amount: Money::new(Ccy::Cad, 50_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
        ],
    };
    let err_182 = exec
        .fold(&[seal_original(sample_key("cad", "2027-03", 0), "2027-03-31", cad)], SECRET)
        .unwrap_err();
    assert_eq!(err_182.refusal().unwrap().code, 182);

    // G-FA-6: Part 352 and (verify) Part 201 rows require an eCFR citation to post.
    let chart352 = ChartOfAccounts::from_toml(PART_352_TOML).expect("load Part 352 chart");
    assert_eq!(chart352.len(), 9);
    let oil_unverified = PostEntry {
        description: "oil entry".into(),
        source_workflow: None,
        lines: vec![
            PostingLine {
                entity: "ENT-OIL".into(),
                account: "610".into(),
                side: Side::Debit,
                amount: usd(25_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
            PostingLine {
                entity: "ENT-OIL".into(),
                account: "31".into(),
                side: Side::Credit,
                amount: usd(25_00),
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
        ],
    };
    assert!(matches!(
        ShadowExecutor::new(&chart352, BTreeMap::new())
            .fold(&[seal_original(sample_key("oil", "2027-03", 0), "2027-03-31", oil_unverified)], SECRET),
        Err(BridgeError::UnverifiedAccountWithoutCitation(_))
    ));

    // Partition lint refuses leaf account without a statement bucket.
    let bad_chart = "id = \"x\"\ntitle = \"x\"\nauthority = \"x\"\ndefault_currency = \"USD\"\n[[account]]\ncode = \"999\"\nname = \"Unmapped\"\nleaf = true\nnormal_balance = \"debit\"\necfr_citation = \"18 CFR Part 201 Account 999\"\n";
    let pc_err = ChartOfAccounts::from_toml(bad_chart).unwrap_err().to_string();
    assert!(pc_err.contains("partition lint"), "unexpected err: {pc_err}");

    // Strict chart TOML quote & comma guards.
    let bad_quote = "id = \"x\"\ntitle = \"a\" junk \"b\"\nauthority = \"x\"\ndefault_currency = \"USD\"\n";
    assert!(matches!(ChartOfAccounts::from_toml(bad_quote), Err(BridgeError::InvalidChart(_))));
    let bad_comma = "id = \"x\"\ntitle = \"x\"\nauthority = \"x\"\ndefault_currency = \"USD\"\n[[account]]\ncode = \"107\"\nname = \"CWIP\"\nleaf = true\nnormal_balance = \"debit\"\nstatement = \"asset\"\nrequired_dimensions = [\"project\",, \"region\"]\necfr_citation = \"18 CFR Part 201 Account 107\"\n";
    assert!(matches!(ChartOfAccounts::from_toml(bad_comma), Err(BridgeError::InvalidChart(_))));

    // Leading `+` civil date, unknown JSON key, and bad source_workflow refused.
    assert!(matches!(parse_civil_date_strict("+202-+3-+1"), Err(BridgeError::InvalidEffectiveDate(_))));
    let ok_doc = seal_original(
        sample_key("extra", "2027-03", 0),
        "2027-03-31",
        build_depreciation_entry("ENT-RC1", "403", 25_00, "ok").unwrap(),
    );
    let ok_raw = String::from_utf8(ok_doc.encode_json().unwrap()).unwrap();
    let with_extra = ok_raw.replacen("\"schema\":", "\"quantity\":\"100 Dth\",\"schema\":", 1);
    assert!(matches!(OutboxDocument::decode_and_verify(with_extra.as_bytes(), SECRET), Err(BridgeError::Codec(_))));
    let mut bad_wf = build_depreciation_entry("ENT-RC1", "403", 25_00, "bad wf").unwrap();
    bad_wf.source_workflow = Some("InventedWorkflow".into());
    assert_eq!(
        compile_workflow_intent(WorkflowIntent::PostEntry(bad_wf)).unwrap_err().refusal().unwrap().code,
        511
    );

    // Effective-date month mismatch and Closed-period Withdrawal refused.
    let cross_month = seal_original(
        sample_key("cm", "2027-04", 0),
        "2027-03-31",
        build_depreciation_entry("ENT-RC1", "403", 25_00, "cross month").unwrap(),
    );
    assert!(matches!(exec.fold(&[cross_month], SECRET), Err(BridgeError::InvalidEffectiveDate(_))));
    let wd_k0 = sample_key("cwd", "2027-03", 0);
    let wd_d0 = OutboxDocument::seal(
        OutboxBody {
            key: wd_k0.clone(),
            principal_scope: "svc:shadow-runner".into(),
            preparer: "alice@example.invalid".into(),
            effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
            entry_class: EntryClass::Adjusting { approvals: vec!["apr:controller-1".into()] },
            evidence_refs: vec!["ev:adj".into()],
            workpaper: None,
            entry: Some(build_depreciation_entry("ENT-RC1", "403", 25_00, "approved adj").unwrap()),
        },
        SECRET,
    )
    .unwrap();
    let wd_d1 = OutboxDocument::seal(
        OutboxBody {
            key: sample_key("cwd", "2027-03", 1),
            principal_scope: "svc:shadow-runner".into(),
            preparer: "alice@example.invalid".into(),
            effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
            entry_class: EntryClass::Withdrawal { target_key: wd_k0.as_str().into(), reason: "late".into() },
            evidence_refs: vec!["ev:wd".into()],
            workpaper: None,
            entry: None,
        },
        SECRET,
    )
    .unwrap();
    let closed_mar = BTreeMap::from([("2027-03".into(), PeriodStatus::Closed)]);
    assert!(ShadowExecutor::new(&chart, closed_mar.clone()).fold(std::slice::from_ref(&wd_d0), SECRET).is_ok());
    assert!(matches!(ShadowExecutor::new(&chart, closed_mar).fold(&[wd_d0, wd_d1], SECRET), Err(BridgeError::ClosedPeriodOriginal { .. })));

    // Extreme finite positive log_mean stays finite and strictly positive (no ratio overflow).
    let lm_ext = log_mean(1.0e300, 1.0e-20).expect("extreme log_mean");
    assert!(lm_ext.is_finite() && lm_ext > 1.0e290);
}

#[test]
fn workpaper_binding_mutations_and_firewall() {
    // D-12 / §42.3: Cargo.toml must never carry an edge to fpline-books.
    assert!(
        !CARGO_TOML.contains("fpline-books"),
        "forbidden fpline-books edge detected in fpline-fa-bridge/Cargo.toml"
    );
    let wp_dig = format!("blake3:{}", "a".repeat(64));
    let other_dig = format!("blake3:{}", "b".repeat(64));
    let mut log = OutboxLog::new(SECRET).unwrap().with_compat_version("fa-intent/1");
    let mk_wp = |d: &str, pred: &str, ver: &str, generation: u64| {
        OutboxDocument::seal(
            OutboxBody {
                key: sample_key("wp", "2027-03", generation),
                principal_scope: "svc:coordinator".into(),
                preparer: "alice@example.invalid".into(),
                effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
                entry_class: EntryClass::Original,
                evidence_refs: vec!["ev:wp".into()],
                workpaper: Some(WorkpaperBinding {
                    workpaper_digest: d.into(),
                    expected_predecessor: pred.into(),
                    compat_version: ver.into(),
                }),
                entry: Some(build_depreciation_entry("ENT-RC1", "403", 10_00, "wp").unwrap()),
            },
            SECRET,
        )
        .unwrap()
    };
    assert!(matches!(
        log.append_bound(mk_wp(&other_dig, "genesis", "fa-intent/1", 0), &wp_dig, "genesis"),
        Err(BridgeError::StaleWorkpaper(_))
    ));
    assert!(matches!(
        log.append_bound(mk_wp(&wp_dig, "wrong-pred", "fa-intent/1", 0), &wp_dig, "genesis"),
        Err(BridgeError::StaleWorkpaper(_))
    ));
    assert!(matches!(
        log.append_bound(mk_wp(&wp_dig, "genesis", "fa-intent/2", 0), &wp_dig, "genesis"),
        Err(BridgeError::StaleWorkpaper(_))
    ));
    let ok_doc = mk_wp(&wp_dig, "genesis", "fa-intent/1", 0);
    let ok = log
        .append_bound(ok_doc.clone(), &wp_dig, "genesis")
        .unwrap();
    assert_eq!(ok.receipt().workpaper.as_ref().unwrap().workpaper_digest, wp_dig);
    // Replay remains AlreadyPrepared even after expected_predecessor advances; differing body fires 560.
    assert!(log.append_bound(ok_doc, &wp_dig, "newer-pred").unwrap().already_prepared());
    let conflict_wp = mk_wp(&other_dig, "newer-pred", "fa-intent/1", 0);
    assert_eq!(log.append_bound(conflict_wp, &wp_dig, "newer-pred").unwrap_err().refusal().unwrap().code, 560);
}

#[test]
fn property_and_metamorphic_invariants() {
    // 1. Scaling all AFUDC capital inputs by exact k leaves A_i, A_e unchanged.
    let base = base_afudc_s_lt_w();
    let r1 = compute_afudc(&base).unwrap();
    for k in [3_i128, 12, 100] {
        let mut scaled = base;
        scaled.average_cwip_cents *= k;
        scaled.short_term_debt_cents *= k;
        scaled.long_term_debt_cents *= k;
        scaled.preferred_stock_cents *= k;
        scaled.common_equity_cents *= k;
        let rk = compute_afudc(&scaled).unwrap();
        assert_eq!(rk.rates, r1.rates);
        assert_eq!(rk.equity_accrual.minor(), r1.equity_accrual.minor() * k);
        assert!((rk.borrowed_accrual.minor() - r1.borrowed_accrual.minor() * k).abs() <= k);
    }

    // 2. Splitting one month's entry across two slots with the same total matches TB balances.
    let chart = part201();
    let exec = ShadowExecutor::new(&chart, BTreeMap::new());
    let whole = seal_original(
        sample_key("dep-all", "2027-04", 0),
        "2027-04-30",
        build_depreciation_entry("ENT-RC1", "403", 1_000_00, "whole").unwrap(),
    );
    let p1 = seal_original(
        sample_key("dep-a", "2027-04", 0),
        "2027-04-30",
        build_depreciation_entry("ENT-RC1", "403", 400_00, "part a").unwrap(),
    );
    let p2 = seal_original(
        sample_key("dep-b", "2027-04", 0),
        "2027-04-30",
        build_depreciation_entry("ENT-RC1", "403", 600_00, "part b").unwrap(),
    );
    assert_eq!(
        exec.fold(&[whole], SECRET).unwrap().trial_balance,
        exec.fold(&[p1.clone(), p2.clone()], SECRET).unwrap().trial_balance
    );

    // 3. Replaying an outbox log twice returns AlreadyPrepared and bitwise-identical fold_digest.
    let mut log = OutboxLog::new(SECRET).unwrap();
    log.append(p1.clone()).unwrap();
    log.append(p2.clone()).unwrap();
    let f1 = exec.fold(log.documents(), SECRET).unwrap();
    assert!(log.append(p1.clone()).unwrap().already_prepared());
    assert!(log.append(p2.clone()).unwrap().already_prepared());
    let f2 = exec.fold(log.documents(), SECRET).unwrap();
    let f_dup = exec.fold(&[p1.clone(), p1, p2], SECRET).unwrap();
    assert_eq!(f1.fold_digest, f2.fold_digest);
    assert_eq!(f1.fold_digest, f_dup.fold_digest);

    // 4. Deterministic pseudo-random positive LMDI factor sets sum to R1 - R0, order-independent.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next_pos = || -> f64 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let bucket = (state >> 40) % 900 + 100; // 100..=999
        format!("{bucket}").parse::<f64>().unwrap() / 100.0
    };
    let mut fwd = Vec::new();
    for i in 0..24 {
        let (r0, r1, q0, q1, d0, d1) = (next_pos(), next_pos(), next_pos(), next_pos(), next_pos(), next_pos());
        fwd.push(LmdiContract {
            contract_id: format!("CTR-{i:02}"),
            base_revenue: r0 * q0 * d0,
            current_revenue: r1 * q1 * d1,
            factors: BTreeMap::from([
                ("rate".into(), (r0, r1)),
                ("mdq".into(), (q0, q1)),
                ("days".into(), (d0, d1)),
            ]),
        });
    }
    let mut rev = fwd.clone();
    rev.reverse();
    let rf = compute_lmdi_bridge(&fwd, &[]).unwrap();
    let rr = compute_lmdi_bridge(&rev, &[]).unwrap();
    assert!(rf.residual.abs() < 1e-9, "residual={}", rf.residual);
    assert_eq!(rf.factor_effects, rr.factor_effects);
}
