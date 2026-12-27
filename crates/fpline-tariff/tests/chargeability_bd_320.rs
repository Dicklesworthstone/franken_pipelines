#![forbid(unsafe_code)]

//! BD-320 unit, property/metamorphic, golden, and negative tests for the anchored
//! bitemporal operative-rate and refund-scope selector (`fpline_tariff::chargeability`).

use std::fs;
use std::path::{Path, PathBuf};

use fpline_claim::{LegalStatus, Retroactivity, ScopeId};
use fpline_formats::json::{Value as JsonValue, parse as parse_json};
use fpline_tariff::{
    ChargeabilityChronology, ChargeabilityError, ChargeabilityEvent, ChargeabilityQuery,
    OperativeRoute, RefundScope, SelectionOutcome, StayRecord, SuspensionClock, SuspensionRecord,
    TariffFlags, UndecidableReason, select_chargeability,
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

fn make_event(
    event_id: &str,
    system_id: &str,
    agreement_id: &str,
    charge_code: &str,
    filing_ref: &str,
    filing_vintage: u32,
    anchor_seq: u64,
) -> ChargeabilityEvent {
    ChargeabilityEvent {
        event_id: event_id.into(),
        system_id: system_id.into(),
        agreement_id: agreement_id.into(),
        rate_schedule: "FT-1".into(),
        charge_code: charge_code.into(),
        filing_ref: filing_ref.into(),
        filing_vintage,
        docket: "RP25-101-000".into(),
        governing_rule_and_edition: "18-CFR-154.501@2025-04-01".into(),
        evidence_anchor: format!("anc_{anchor_seq:016x}"),
        anchor_seq,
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

// ============================================================================
// Unit tests named by BD-320
// ============================================================================

#[test]
fn operative_route_and_refund_scope() {
    let mut chron = ChargeabilityChronology::new();

    // 1. Notice-driven NGA §4 rate (30-day notice accepted).
    let ev1 = make_event("ev_nga4_notice", "SYS-GAS-1", "CTR-FT-001", "RESERVATION_FT", "TRF-GAS1-FT-V1", 1, 10);
    chron.append(ev1).unwrap();
    let sel1 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-001".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 2, 15),
            as_known_at_anchor: "anc_000000000000000a".into(),
            anchor_seq: 10,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap();
    assert_eq!(sel1.flags.entries().len(), 10);
    assert!(sel1.flags.entries().iter().all(|(_, f)| !f.value()));
    let SelectionOutcome::Operative(op1) = sel1.outcome else {
        panic!("expected Operative");
    };
    assert_eq!(op1.rate_minor_units, 4250);
    assert_eq!(op1.status, LegalStatus::Final { judicial_review_pending: false });
    assert_eq!(op1.refund_scope, RefundScope::None);

    // 2. NGA §4 <= 5-month suspension -> EffectiveSubjectToRefund with NL-18 refund exposure.
    let mut ev2 = make_event("ev_nga4_susp", "SYS-GAS-1", "CTR-FT-002", "RESERVATION_FT", "RC-2025-202", 2, 20);
    ev2.docket = "RP25-202-000".into();
    ev2.suspension = Some(SuspensionRecord {
        order_ref: "lf_order_susp_202".into(),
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

    // During suspension -> 705 ChangeBeforeNotice
    let err_during = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-002".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 4, 15),
            as_known_at_anchor: "anc_0000000000000014".into(),
            anchor_seq: 20,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_during.refusal_code(), Some(705));

    // After 5-month suspension lifts -> EffectiveSubjectToRefund + NL-18 exposure
    let sel2 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-002".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 7, 15),
            as_known_at_anchor: "anc_0000000000000014".into(),
            anchor_seq: 20,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap();
    let SelectionOutcome::Operative(op2) = sel2.outcome else {
        panic!("expected Operative after suspension lift");
    };
    assert_eq!(op2.status, LegalStatus::EffectiveSubjectToRefund);
    assert_eq!(op2.rate_minor_units, 5100);
    assert!(op2.refund_scope.has_nl18_exposure());
    assert!(matches!(op2.retroactivity, Retroactivity::RefundWithInterest { .. }));

    // 3. Superseding amendment replacing proposed filing.
    let mut ev3_prop = make_event("ev_amd_prop", "SYS-GAS-1", "CTR-FT-003", "COMMODITY_FT", "TRF-GAS1-PROP-V1", 1, 25);
    ev3_prop.status = LegalStatus::Filed;
    ev3_prop.authority_resolved = false;
    ev3_prop.proposed_effective_date = d(2025, 3, 1);
    ev3_prop.actual_effective_start = None;
    ev3_prop.rate_minor_units = 250;
    chron.append(ev3_prop).unwrap();

    let mut ev3_amd = make_event("ev_amd_order", "SYS-GAS-1", "CTR-FT-003", "COMMODITY_FT", "TRF-GAS1-AMD-V2", 2, 30);
    ev3_amd.route = OperativeRoute::CommissionOrder;
    ev3_amd.supersedes_event_id = Some("ev_amd_prop".into());
    ev3_amd.precedence_rank = 30;
    ev3_amd.actual_effective_start = Some(d(2025, 3, 15));
    ev3_amd.rate_minor_units = 185;
    ev3_amd.refund_scope = RefundScope::ProspectiveOnly;
    ev3_amd.retroactivity = Retroactivity::ProspectiveOnly;
    chron.append(ev3_amd).unwrap();

    let sel3 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-003".into(),
            charge_code: "COMMODITY_FT".into(),
            service_day: d(2025, 4, 1),
            as_known_at_anchor: "anc_000000000000001e".into(),
            anchor_seq: 30,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap();
    let SelectionOutcome::Operative(op3) = sel3.outcome else {
        panic!("expected Operative amendment");
    };
    assert_eq!(op3.filing_ref, "TRF-GAS1-AMD-V2");
    assert_eq!(op3.filing_vintage, 2);
    assert_eq!(op3.rate_minor_units, 185);
    assert_eq!(op3.refund_scope, RefundScope::ProspectiveOnly);

    // 4. ICA 18 CFR 342.3(a) oil index route keeping OPEN-TRF-2 suspension labelled `unknown`.
    let mut ev4 = make_event("ev_ica_oil", "SYS-OIL-EPPING", "CTR-LIQ-001", "LOCAL_TRUNK_BBL", "oic_epping_2025_v1", 1, 40);
    ev4.route = OperativeRoute::IcaIndex342_3a;
    ev4.docket = "IS25-404-000".into();
    ev4.governing_rule_and_edition = "18-CFR-342.3a@2025-04-01".into();
    ev4.notice_date = d(2025, 5, 28);
    ev4.proposed_effective_date = d(2025, 7, 1);
    ev4.actual_effective_start = Some(d(2025, 7, 1));
    ev4.rate_minor_units = 12450;
    ev4.rate_unit = "bbl".into();
    chron.append(ev4).unwrap();

    let sel4 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-OIL-EPPING".into(),
            agreement_id: "CTR-LIQ-001".into(),
            charge_code: "LOCAL_TRUNK_BBL".into(),
            service_day: d(2025, 7, 5),
            as_known_at_anchor: "anc_0000000000000028".into(),
            anchor_seq: 40,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap();
    let SelectionOutcome::Operative(op4) = sel4.outcome else {
        panic!("expected Operative oil index rate");
    };
    assert_eq!(op4.rate_minor_units, 12450);
    assert_eq!(op4.suspension_clock_label.as_deref(), Some("unknown"));
}

#[test]
fn remand_retains_exposure_vacated_refuses_222() {
    let mut chron = ChargeabilityChronology::new();

    // BD-098 GATE-CORE-06 operative remand without vacatur retains rate + NL-18 exposure.
    let mut remand = make_event("ev_remand_098", "SYS-GAS-2", "CTR-FT-098", "RESERVATION_FT", "TRF-GAS2-REMAND-V3", 3, 50);
    remand.route = OperativeRoute::CommissionOrder;
    remand.docket = "RP24-098-002".into();
    remand.notice_date = d(2024, 9, 1);
    remand.proposed_effective_date = d(2024, 10, 1);
    remand.actual_effective_start = Some(d(2024, 10, 1));
    remand.status = LegalStatus::VacatedOrRemanded { vacatur: false };
    remand.rate_minor_units = 4875;
    remand.refund_scope = RefundScope::OperativeRemandWithExposure {
        remand_order_ref: "lf_dc_cir_remand_098".into(),
        controlling_docket: "RP24-098-002".into(),
        nl18_exposure: true,
        rule: "18-CFR-154.501".into(),
    };
    remand.retroactivity = Retroactivity::RefundWithInterest { rule: scope("18-CFR-154.501") };
    chron.append(remand).unwrap();

    let sel_remand = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-2".into(),
            agreement_id: "CTR-FT-098".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 1, 15),
            as_known_at_anchor: "anc_0000000000000032".into(),
            anchor_seq: 50,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap();
    let SelectionOutcome::Operative(op) = sel_remand.outcome else {
        panic!("operative remand without vacatur must stay operative");
    };
    assert_eq!(op.rate_minor_units, 4875);
    assert_eq!(op.status, LegalStatus::VacatedOrRemanded { vacatur: false });
    assert!(op.refund_scope.has_nl18_exposure());

    // Vacated basis refuses FPLINE-REF-222 in billing mode and returns Undecidable in query mode.
    let mut vacated = make_event("ev_vacated", "SYS-GAS-2", "CTR-FT-099", "RESERVATION_FT", "TRF-GAS2-VAC-V1", 1, 60);
    vacated.route = OperativeRoute::CommissionOrder;
    vacated.status = LegalStatus::VacatedOrRemanded { vacatur: true };
    chron.append(vacated).unwrap();

    let err_bill = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-2".into(),
            agreement_id: "CTR-FT-099".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 3, 1),
            as_known_at_anchor: "anc_000000000000003c".into(),
            anchor_seq: 60,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_bill.refusal_code(), Some(222));

    let sel_query = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-2".into(),
            agreement_id: "CTR-FT-099".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 3, 1),
            as_known_at_anchor: "anc_000000000000003c".into(),
            anchor_seq: 60,
            required_vintage: None,
            billing_mode: false,
        },
    )
    .unwrap();
    assert!(matches!(
        sel_query.outcome,
        SelectionOutcome::Undecidable { reason: UndecidableReason::VacatedOrNonOperativeBasis, .. }
    ));
}

#[test]
fn proposed_date_not_auto_operative() {
    let mut chron = ChargeabilityChronology::new();
    let mut filed = make_event("ev_filed_only", "SYS-GAS-1", "CTR-FT-050", "RESERVATION_FT", "TRF-GAS1-PROP-050", 1, 10);
    filed.status = LegalStatus::Filed;
    filed.authority_resolved = false;
    filed.authorization_date = None;
    filed.actual_effective_start = None;
    chron.append(filed).unwrap();

    // Query mode returns Undecidable with filing visible and NO rate number.
    let sel = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-050".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 2, 15),
            as_known_at_anchor: "anc_000000000000000a".into(),
            anchor_seq: 10,
            required_vintage: None,
            billing_mode: false,
        },
    )
    .unwrap();
    match &sel.outcome {
        SelectionOutcome::Undecidable { reason, visible_filings } => {
            assert_eq!(*reason, UndecidableReason::MissingGoverningOrderOrNotice);
            assert_eq!(visible_filings, &vec!["TRF-GAS1-PROP-050".to_owned()]);
        }
        SelectionOutcome::Operative(_) => panic!("proposed date must NEVER become auto-operative"),
    }

    // Billing mode refuses 222 LegalStatusInsufficient.
    let err = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-FT-050".into(),
            charge_code: "RESERVATION_FT".into(),
            service_day: d(2025, 2, 15),
            as_known_at_anchor: "anc_000000000000000a".into(),
            anchor_seq: 10,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err.refusal_code(), Some(222));
}

// ============================================================================
// Property & metamorphic tests
// ============================================================================

#[test]
fn property_event_arrival_permutation_leaves_digest_identical() {
    let ev_a = make_event("ev_1", "SYS-GAS-1", "CTR-PERM", "RES", "TRF-PERM-V1", 1, 10);
    let mut ev_b = make_event("ev_2", "SYS-GAS-1", "CTR-PERM", "RES", "TRF-PERM-V2", 2, 20);
    ev_b.supersedes_event_id = Some("ev_1".into());
    ev_b.precedence_rank = 20;
    ev_b.rate_minor_units = 4400;
    let mut ev_c = make_event("ev_3", "SYS-GAS-1", "CTR-PERM", "RES", "TRF-PERM-V3", 3, 30);
    ev_c.route = OperativeRoute::CommissionOrder;
    ev_c.supersedes_event_id = Some("ev_2".into());
    ev_c.precedence_rank = 30;
    ev_c.rate_minor_units = 4310;
    let mut ev_d = make_event("ev_4", "SYS-GAS-1", "CTR-PERM", "RES", "TRF-PERM-V4", 4, 40);
    ev_d.route = OperativeRoute::CommissionOrder;
    ev_d.supersedes_event_id = Some("ev_3".into());
    ev_d.precedence_rank = 40;
    ev_d.rate_minor_units = 4295;

    let base = [ev_a, ev_b, ev_c, ev_d];
    // Generate all 24 permutations of 4 events.
    let mut perms = Vec::new();
    let mut idx = [0usize, 1, 2, 3];
    fn heap(k: usize, a: &mut [usize; 4], out: &mut Vec<[usize; 4]>) {
        if k == 1 {
            out.push(*a);
            return;
        }
        heap(k - 1, a, out);
        for i in 0..k - 1 {
            if k.is_multiple_of(2) {
                a.swap(i, k - 1);
            } else {
                a.swap(0, k - 1);
            }
            heap(k - 1, a, out);
        }
    }
    heap(4, &mut idx, &mut perms);
    assert_eq!(perms.len(), 24);

    let query = ChargeabilityQuery {
        system_id: "SYS-GAS-1".into(),
        agreement_id: "CTR-PERM".into(),
        charge_code: "RES".into(),
        service_day: d(2025, 4, 1),
        as_known_at_anchor: "anc_0000000000000028".into(),
        anchor_seq: 40,
        required_vintage: None,
        billing_mode: true,
    };

    let mut expected_bytes: Option<Vec<u8>> = None;
    let mut expected_digest = None;
    for perm in perms {
        let mut chron = ChargeabilityChronology::new();
        for &p in &perm {
            chron.append(base[p].clone()).unwrap();
        }
        let sel = select_chargeability(&chron, &query).unwrap();
        let bytes = sel.canonical_bytes().unwrap();
        let dig = sel.canonical_digest().unwrap();
        if let Some(ref exp_b) = expected_bytes {
            assert_eq!(&bytes, exp_b, "arrival order altered canonical selection bytes");
            assert_eq!(dig, expected_digest.unwrap());
        } else {
            expected_bytes = Some(bytes);
            expected_digest = Some(dig);
        }
    }
}

#[test]
fn property_later_supersession_never_alters_earlier_anchor() {
    let mut chron = ChargeabilityChronology::new();
    let ev1 = make_event("ev_anc_a", "SYS-GAS-1", "CTR-ANC", "RES", "TRF-ANC-V1", 1, 10);
    chron.append(ev1).unwrap();

    let query_at_a = ChargeabilityQuery {
        system_id: "SYS-GAS-1".into(),
        agreement_id: "CTR-ANC".into(),
        charge_code: "RES".into(),
        service_day: d(2025, 3, 1),
        as_known_at_anchor: "anc_000000000000000a".into(),
        anchor_seq: 10,
        required_vintage: None,
        billing_mode: true,
    };
    let before = select_chargeability(&chron, &query_at_a).unwrap();
    let before_digest = before.canonical_digest().unwrap();

    // Append a later superseding amendment at anchor_seq = 50 and a stay at anchor_seq = 60.
    let mut ev2 = make_event("ev_anc_b", "SYS-GAS-1", "CTR-ANC", "RES", "TRF-ANC-V2", 2, 50);
    ev2.route = OperativeRoute::CommissionOrder;
    ev2.supersedes_event_id = Some("ev_anc_a".into());
    ev2.precedence_rank = 25;
    ev2.rate_minor_units = 9999;
    chron.append(ev2).unwrap();

    let mut ev3 = make_event("ev_anc_c", "SYS-GAS-1", "CTR-ANC", "RES", "TRF-ANC-V3", 3, 60);
    ev3.route = OperativeRoute::CommissionOrder;
    ev3.supersedes_event_id = Some("ev_anc_b".into());
    ev3.precedence_rank = 35;
    ev3.stay = Some(StayRecord {
        order_ref: "lf_stay_60".into(),
        start_date: d(2025, 2, 1),
        end_date: None,
    });
    chron.append(ev3).unwrap();

    // Replay at anc_A MUST remain byte-identical!
    let after = select_chargeability(&chron, &query_at_a).unwrap();
    assert_eq!(after, before);
    assert_eq!(after.canonical_digest().unwrap(), before_digest);
}

// ============================================================================
// Golden fixture check & negative refusal matrix (700, 705, 221, 222, 108, 307)
// ============================================================================

#[test]
fn golden_chargeability_dockets_fixture_parses_all_five_cases() {
    let raw = fs::read(repo_root().join("fixtures/tariff/chargeability/dockets.json"))
        .expect("read fixtures/tariff/chargeability/dockets.json");
    let JsonValue::Object(top) = parse_json(&raw).expect("parse dockets.json") else {
        panic!("dockets.json must be object");
    };
    let JsonValue::Array(cases) = top
        .iter()
        .find(|(k, _)| k == "cases")
        .map(|(_, v)| v)
        .expect("cases")
    else {
        panic!("cases must be array");
    };
    assert_eq!(cases.len(), 5);
}

#[test]
fn negative_refusals_700_705_221_222_108_and_307() {
    let mut chron = ChargeabilityChronology::new();

    // 1. 700 ChargeNotOnFile
    let err_700 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-NONE".into(),
            agreement_id: "CTR-NONE".into(),
            charge_code: "UNKNOWN".into(),
            service_day: d(2025, 3, 1),
            as_known_at_anchor: "anc_0000000000000001".into(),
            anchor_seq: 1,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_700.refusal_code(), Some(700));

    // 2. 705 ChangeBeforeNotice (NGA §4 billed 15 days after notice < 30 days)
    let ev_nga = make_event("ev_705", "SYS-GAS-1", "CTR-705", "RES", "TRF-705-V1", 1, 10);
    chron.append(ev_nga.clone()).unwrap();
    let err_705 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-705".into(),
            charge_code: "RES".into(),
            service_day: d(2025, 1, 16),
            as_known_at_anchor: "anc_000000000000000a".into(),
            anchor_seq: 10,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_705.refusal_code(), Some(705));

    // 3. 108 EditNotSupersede (attempting to mutate existing event_id in place)
    let mut mutated = ev_nga;
    mutated.rate_minor_units = 9999;
    let err_108 = chron.append(mutated).unwrap_err();
    assert_eq!(err_108.refusal_code(), Some(108));

    // 4. 221 VintageUnspecified (two equal-precedence vintages active on same day)
    let ev_v1 = make_event("ev_mv_1", "SYS-GAS-1", "CTR-221", "RES", "TRF-221-V1", 1, 10);
    let ev_v2 = make_event("ev_mv_2", "SYS-GAS-1", "CTR-221", "RES", "TRF-221-V2", 2, 12);
    chron.append(ev_v1).unwrap();
    chron.append(ev_v2).unwrap();
    let err_221 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-221".into(),
            charge_code: "RES".into(),
            service_day: d(2025, 3, 1),
            as_known_at_anchor: "anc_000000000000000c".into(),
            anchor_seq: 12,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_221.refusal_code(), Some(221));

    // 5. 222 LegalStatusInsufficient on stayed rate in billing mode
    let mut ev_stay = make_event("ev_222_stay", "SYS-GAS-1", "CTR-222", "RES", "TRF-222-V1", 1, 15);
    ev_stay.stay = Some(StayRecord {
        order_ref: "lf_stay_order".into(),
        start_date: d(2025, 2, 1),
        end_date: Some(d(2025, 6, 1)),
    });
    chron.append(ev_stay).unwrap();
    let err_222 = select_chargeability(
        &chron,
        &ChargeabilityQuery {
            system_id: "SYS-GAS-1".into(),
            agreement_id: "CTR-222".into(),
            charge_code: "RES".into(),
            service_day: d(2025, 3, 1),
            as_known_at_anchor: "anc_000000000000000f".into(),
            anchor_seq: 15,
            required_vintage: None,
            billing_mode: true,
        },
    )
    .unwrap_err();
    assert_eq!(err_222.refusal_code(), Some(222));

    // 6. 307 FlagAssertion across ALL ten canonical D-02 hard-false flags (loaded dynamically)
    let flags = TariffFlags::new();
    assert_eq!(flags.entries().len(), 10);
    for (flag_name, hf) in flags.entries() {
        assert!(!hf.value());
        let err_307 = TariffFlags::refuse_flag_assertion(flag_name).unwrap_err();
        assert_eq!(err_307.refusal_code(), Some(307));
    }

    // 7. NGA §4 suspension > 5 months rejected at admission
    let mut bad_susp = make_event("ev_bad_susp", "SYS-GAS-1", "CTR-BAD", "RES", "TRF-BAD-V1", 1, 20);
    bad_susp.suspension = Some(SuspensionRecord {
        order_ref: "lf_bad_susp".into(),
        start_date: d(2025, 2, 1),
        end_date: d(2025, 9, 1),
        clock: SuspensionClock::NgaFiveMonthMax { months: 7 },
    });
    assert!(matches!(
        chron.append(bad_susp),
        Err(ChargeabilityError::InvalidInput { field: "suspension", .. })
    ));
}
