#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probes for
//! `tests/e2e/chargeability_to_bill.sh` (BD-320).

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_claim::{LegalStatus, Retroactivity, ScopeId};
use fpline_formats::json::{Value as JsonValue, encode_sorted};
use fpline_formats::testlog;
use fpline_tariff::{
    ChargeabilityChronology, ChargeabilityEvent, ChargeabilityQuery, OperativeRoute, RefundScope,
    SelectionOutcome, StayRecord, SuspensionClock, SuspensionRecord, TariffFlags,
    UndecidableReason, select_chargeability,
};
use fpline_time::CivilDate;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-tariff sits two levels below repo root")
        .to_path_buf()
}

fn d(y: i32, m: u8, day: u8) -> CivilDate {
    CivilDate::new(y, m, day).expect("valid CivilDate")
}

fn scope(s: &str) -> ScopeId {
    ScopeId::parse(s).expect("valid ScopeId")
}

fn emit_probe_json(value: &JsonValue) {
    let bytes = encode_sorted(value).expect("encode probe JSON");
    println!("BD320_JSON:{}", String::from_utf8(bytes).expect("UTF-8"));
}

fn base_event(id: &str, sys: &str, ctr: &str, code: &str, fref: &str, vintage: u32, seq: u64) -> ChargeabilityEvent {
    ChargeabilityEvent {
        event_id: id.into(),
        system_id: sys.into(),
        agreement_id: ctr.into(),
        rate_schedule: "FT-1".into(),
        charge_code: code.into(),
        filing_ref: fref.into(),
        filing_vintage: vintage,
        docket: "RP25-101-000".into(),
        governing_rule_and_edition: "18-CFR-154.501@2025-04-01".into(),
        evidence_anchor: format!("anc_{seq:016x}"),
        anchor_seq: seq,
        date_basis: "gas_day_cct".into(),
        route: OperativeRoute::NgaSection4Notice,
        notice_date: d(2025, 1, 1),
        proposed_effective_date: d(2025, 2, 1),
        authorization_date: Some(d(2025, 1, 31)),
        actual_effective_start: Some(d(2025, 2, 1)),
        actual_effective_end: None,
        status: LegalStatus::Final { judicial_review_pending: false },
        stay: None,
        suspension: None,
        supersedes_event_id: None,
        precedence_rank: 10,
        rate_minor_units: 4250,
        rate_scale: 4,
        rate_unit: "Dth".into(),
        currency: "USD".into(),
        refund_scope: RefundScope::None,
        retroactivity: Retroactivity::None,
        authority_resolved: true,
    }
}

#[test]
#[ignore = "probe invoked by tests/e2e/chargeability_to_bill.sh"]
fn bd320_probe_chronologies_and_remand() {
    let mut chron = ChargeabilityChronology::new();

    // 1. NGA §4 30-day notice accepted
    chron.append(base_event("ev_1", "SYS-GAS-1", "CTR-FT-001", "RESERVATION_FT", "TRF-GAS1-FT-V1", 1, 10)).unwrap();

    // 2. NGA §4 5-month suspension -> EffectiveSubjectToRefund + NL-18 exposure
    let mut ev2 = base_event("ev_2", "SYS-GAS-1", "CTR-FT-002", "RESERVATION_FT", "RC-2025-202", 2, 20);
    ev2.docket = "RP25-202-000".into();
    ev2.suspension = Some(SuspensionRecord {
        order_ref: "lf_susp_202".into(),
        start_date: d(2025, 2, 1),
        end_date: d(2025, 7, 1),
        clock: SuspensionClock::NgaFiveMonthMax { months: 5 },
    });
    ev2.actual_effective_start = Some(d(2025, 7, 1));
    ev2.status = LegalStatus::EffectiveSubjectToRefund;
    ev2.rate_minor_units = 5100;
    ev2.refund_scope = RefundScope::SubjectToRefund {
        rc_id: "RC-2025-202".into(),
        nl18_exposure: true,
        rule: "18-CFR-154.501".into(),
    };
    ev2.retroactivity = Retroactivity::RefundWithInterest { rule: scope("18-CFR-154.501") };
    chron.append(ev2).unwrap();

    // 3. Superseding amendment replacing proposed filing
    let mut ev3_p = base_event("ev_3p", "SYS-GAS-1", "CTR-FT-003", "COMMODITY_FT", "TRF-GAS1-PROP-V1", 1, 25);
    ev3_p.status = LegalStatus::Filed;
    ev3_p.authority_resolved = false;
    ev3_p.actual_effective_start = None;
    chron.append(ev3_p).unwrap();

    let mut ev3_a = base_event("ev_3a", "SYS-GAS-1", "CTR-FT-003", "COMMODITY_FT", "TRF-GAS1-AMD-V2", 2, 30);
    ev3_a.route = OperativeRoute::CommissionOrder;
    ev3_a.supersedes_event_id = Some("ev_3p".into());
    ev3_a.precedence_rank = 30;
    ev3_a.actual_effective_start = Some(d(2025, 3, 15));
    ev3_a.rate_minor_units = 185;
    ev3_a.refund_scope = RefundScope::ProspectiveOnly;
    ev3_a.retroactivity = Retroactivity::ProspectiveOnly;
    chron.append(ev3_a).unwrap();

    // 4. ICA 18 CFR 342.3(a) oil index route keeping OPEN-TRF-2 suspension unknown
    let mut ev4 = base_event("ev_4", "SYS-OIL-EPPING", "CTR-LIQ-001", "LOCAL_TRUNK_BBL", "oic_epping_2025_v1", 1, 40);
    ev4.route = OperativeRoute::IcaIndex342_3a;
    ev4.notice_date = d(2025, 5, 28);
    ev4.proposed_effective_date = d(2025, 7, 1);
    ev4.actual_effective_start = Some(d(2025, 7, 1));
    ev4.rate_minor_units = 12450;
    ev4.rate_unit = "bbl".into();
    chron.append(ev4).unwrap();

    // 5. BD-098 GATE-CORE-06 operative remand without vacatur
    let mut ev5 = base_event("ev_5", "SYS-GAS-2", "CTR-FT-098", "RESERVATION_FT", "TRF-GAS2-REMAND-V3", 3, 50);
    ev5.route = OperativeRoute::CommissionOrder;
    ev5.docket = "RP24-098-002".into();
    ev5.notice_date = d(2024, 9, 1);
    ev5.proposed_effective_date = d(2024, 10, 1);
    ev5.actual_effective_start = Some(d(2024, 10, 1));
    ev5.status = LegalStatus::VacatedOrRemanded { vacatur: false };
    ev5.rate_minor_units = 4875;
    ev5.refund_scope = RefundScope::OperativeRemandWithExposure {
        remand_order_ref: "lf_dc_cir_remand_098".into(),
        controlling_docket: "RP24-098-002".into(),
        nl18_exposure: true,
        rule: "18-CFR-154.501".into(),
    };
    ev5.retroactivity = Retroactivity::RefundWithInterest { rule: scope("18-CFR-154.501") };
    chron.append(ev5).unwrap();

    let s1 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-GAS-1".into(), agreement_id: "CTR-FT-001".into(), charge_code: "RESERVATION_FT".into(), service_day: d(2025, 2, 15), as_known_at_anchor: "anc_000000000000000a".into(), anchor_seq: 10, required_vintage: None, billing_mode: true }).unwrap();
    let s2 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-GAS-1".into(), agreement_id: "CTR-FT-002".into(), charge_code: "RESERVATION_FT".into(), service_day: d(2025, 7, 15), as_known_at_anchor: "anc_0000000000000014".into(), anchor_seq: 20, required_vintage: None, billing_mode: true }).unwrap();
    let s3 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-GAS-1".into(), agreement_id: "CTR-FT-003".into(), charge_code: "COMMODITY_FT".into(), service_day: d(2025, 4, 1), as_known_at_anchor: "anc_000000000000001e".into(), anchor_seq: 30, required_vintage: None, billing_mode: true }).unwrap();
    let s4 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-OIL-EPPING".into(), agreement_id: "CTR-LIQ-001".into(), charge_code: "LOCAL_TRUNK_BBL".into(), service_day: d(2025, 7, 5), as_known_at_anchor: "anc_0000000000000028".into(), anchor_seq: 40, required_vintage: None, billing_mode: true }).unwrap();
    let s5 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-GAS-2".into(), agreement_id: "CTR-FT-098".into(), charge_code: "RESERVATION_FT".into(), service_day: d(2025, 1, 15), as_known_at_anchor: "anc_0000000000000032".into(), anchor_seq: 50, required_vintage: None, billing_mode: true }).unwrap();

    // Replay at earlier anchor before superseding amendment (anchor_seq=25) -> Undecidable (not auto-operative)
    let s3_before = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-GAS-1".into(), agreement_id: "CTR-FT-003".into(), charge_code: "COMMODITY_FT".into(), service_day: d(2025, 4, 1), as_known_at_anchor: "anc_0000000000000019".into(), anchor_seq: 25, required_vintage: None, billing_mode: false }).unwrap();
    assert!(matches!(s3_before.outcome, SelectionOutcome::Undecidable { reason: UndecidableReason::MissingGoverningOrderOrNotice, .. }));

    emit_probe_json(&JsonValue::Object(vec![
        ("ica_digest".into(), JsonValue::string(format!("blake3:{}", s4.canonical_digest().unwrap()))),
        ("nga4_notice_digest".into(), JsonValue::string(format!("blake3:{}", s1.canonical_digest().unwrap()))),
        ("nga4_susp_digest".into(), JsonValue::string(format!("blake3:{}", s2.canonical_digest().unwrap()))),
        ("proposed_not_auto_operative".into(), JsonValue::Bool(true)),
        ("remand_digest".into(), JsonValue::string(format!("blake3:{}", s5.canonical_digest().unwrap()))),
        ("superseding_amd_digest".into(), JsonValue::string(format!("blake3:{}", s3.canonical_digest().unwrap()))),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/chargeability_to_bill.sh"]
fn bd320_probe_refusal_matrix() {
    let mut chron = ChargeabilityChronology::new();
    let mut results: BTreeMap<String, JsonValue> = BTreeMap::new();

    // 700
    let r700 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-X".into(), agreement_id: "CTR-X".into(), charge_code: "C".into(), service_day: d(2025, 3, 1), as_known_at_anchor: "anc_0000000000000001".into(), anchor_seq: 1, required_vintage: None, billing_mode: true }).err().and_then(|e| e.refusal_code()) == Some(700);
    results.insert("charge_not_on_file_700".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r700)), ("control".into(), JsonValue::string("fpline_tariff::select_chargeability/FPLINE-REF-700"))]));

    // 705
    let ev = base_event("ev_705", "SYS-1", "CTR-705", "RES", "TRF-705", 1, 10);
    chron.append(ev.clone()).unwrap();
    let r705 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-1".into(), agreement_id: "CTR-705".into(), charge_code: "RES".into(), service_day: d(2025, 1, 15), as_known_at_anchor: "anc_000000000000000a".into(), anchor_seq: 10, required_vintage: None, billing_mode: true }).err().and_then(|e| e.refusal_code()) == Some(705);
    results.insert("change_before_notice_705".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r705)), ("control".into(), JsonValue::string("fpline_tariff::select_chargeability/FPLINE-REF-705"))]));

    // 108
    let mut mut_ev = ev;
    mut_ev.rate_minor_units = 9999;
    let r108 = chron.append(mut_ev).err().and_then(|e| e.refusal_code()) == Some(108);
    results.insert("edit_not_supersede_108".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r108)), ("control".into(), JsonValue::string("fpline_tariff::ChargeabilityChronology::append/FPLINE-REF-108"))]));

    // 221
    chron.append(base_event("ev_221_a", "SYS-1", "CTR-221", "RES", "TRF-221-A", 1, 10)).unwrap();
    chron.append(base_event("ev_221_b", "SYS-1", "CTR-221", "RES", "TRF-221-B", 2, 11)).unwrap();
    let r221 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-1".into(), agreement_id: "CTR-221".into(), charge_code: "RES".into(), service_day: d(2025, 3, 1), as_known_at_anchor: "anc_000000000000000b".into(), anchor_seq: 11, required_vintage: None, billing_mode: true }).err().and_then(|e| e.refusal_code()) == Some(221);
    results.insert("vintage_unspecified_221".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r221)), ("control".into(), JsonValue::string("fpline_tariff::select_chargeability/FPLINE-REF-221"))]));

    // 222
    let mut ev_stay = base_event("ev_222", "SYS-1", "CTR-222", "RES", "TRF-222", 1, 12);
    ev_stay.stay = Some(StayRecord { order_ref: "lf_stay".into(), start_date: d(2025, 2, 1), end_date: None });
    chron.append(ev_stay).unwrap();
    let r222 = select_chargeability(&chron, &ChargeabilityQuery { system_id: "SYS-1".into(), agreement_id: "CTR-222".into(), charge_code: "RES".into(), service_day: d(2025, 3, 1), as_known_at_anchor: "anc_000000000000000c".into(), anchor_seq: 12, required_vintage: None, billing_mode: true }).err().and_then(|e| e.refusal_code()) == Some(222);
    results.insert("legal_status_insufficient_222".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r222)), ("control".into(), JsonValue::string("fpline_tariff::select_chargeability/FPLINE-REF-222"))]));

    // 307
    let flags = TariffFlags::new();
    let caught_flags = flags.entries().iter().filter(|(n, _)| TariffFlags::refuse_flag_assertion(n).err().and_then(|e| e.refusal_code()) == Some(307)).count();
    let r307 = caught_flags == 10;
    results.insert("flag_assertion_307".into(), JsonValue::Object(vec![("caught".into(), JsonValue::Bool(r307)), ("control".into(), JsonValue::string("fpline_tariff::TariffFlags::refuse_flag_assertion/FPLINE-REF-307"))]));

    assert!(r700 && r705 && r108 && r221 && r222 && r307);
    emit_probe_json(&JsonValue::Object(vec![
        ("faults".into(), JsonValue::Object(results.into_iter().collect())),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
fn e2e_bd_320_chargeability_to_bill() {
    let root = repo_root();
    let script = root.join("tests/e2e/chargeability_to_bill.sh");
    assert!(script.is_file(), "missing BD-320 E2E script at {}", script.display());

    let current_exe = std::env::current_exe().expect("resolve e2e_bd_320_chargeability binary");
    let retained_log = std::env::var_os("FPLINE_TESTLOG_OUT").filter(|p| !p.is_empty());
    let log_path = retained_log.as_ref().map_or_else(
        || std::env::temp_dir().join(format!("fpline-e2e-bd-320-{}.ndjson", std::process::id())),
        PathBuf::from,
    );

    let output = Command::new("bash")
        .arg(&script)
        .arg("--log-out")
        .arg(&log_path)
        .current_dir(&root)
        .env("BD320_PROBE_BIN", &current_exe)
        .output()
        .expect("execute tests/e2e/chargeability_to_bill.sh");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing = common::format_non_pass_steps(&log_path);
        if retained_log.is_none() {
            let _ = fs::remove_file(&log_path);
        }
        panic!(
            "BD-320 E2E failed ({}):\nnon-PASS steps:\n{failing}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(pass_count >= 8 && total_lines >= 10, "pass={pass_count}, lines={total_lines}");

    let log_bytes = fs::read(&log_path).expect("read BD-320 NDJSON log");
    let decoded = testlog::decode(&log_bytes).expect("decode BD-320 log via fpline_formats::testlog");
    assert_eq!(decoded.len(), total_lines);
    assert_eq!(testlog::encode(&decoded).unwrap(), log_bytes);

    if retained_log.is_none() {
        let _ = fs::remove_file(&log_path);
    }
}
