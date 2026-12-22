//! `BD-088` tests: append-only `PositionEvent` (`pev_`) dated calendar slice,
//! `FIX-PEV-M0` fixture scenarios (Epping `2025-08-01` under `IS25-634` vs `2025-07-01` index year,
//! `Withheld` route refusing imputed dates, `NBPL` `2024-07-01` moratorium end, `none_found`
//! coverage rows, unknown contract expiry), `INV-TRF-04` (`151`), `222`, `108`, `208`, and
//! deterministic point-in-time `canonical_digest_as_of`.

use std::collections::BTreeSet;

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_ratebase::position_event::{
    CalendarDate, EffectiveDateRoute, LegalStatusKind, PositionEvent, PositionEventCalendar,
    PositionEventError, PositionEventKind, SettlementCoverageRow,
};

fn zero_digest() -> Digest {
    Digest::from_bytes([0u8; 32])
}

fn d(y: u16, m: u8, day: u8) -> CalendarDate {
    CalendarDate::new(y, m, day).expect("valid calendar date")
}

#[test]
fn firm_dates_require_the_bound_legal_projection() {
    let mut calendar = PositionEventCalendar::new();
    let mut proposal = PositionEvent {
        event_id: String::new(),
        event_key: "general/expiry".into(),
        version: 1,
        supersedes: None,
        right_id: format!("cr_{}", hash(b"reported right")),
        system_key: "SYS-GAS-1".into(),
        kind: PositionEventKind::ContractExpiry {
            source_selection_rule: "ebb.ioc/284.13.c/last-service-date".into(),
        },
        event_date: Some(d(2028, 9, 30)),
        legal_fact_id: format!("lf_{}", hash(b"filing")),
        legal_fact_digest: hash(b"filing"),
        legal_status: LegalStatusKind::Filed,
        available_at_unix_secs: 1_796_000_000,
        digest: zero_digest(),
    };
    let at = proposal.available_at_unix_secs;
    let rights = BTreeSet::from([proposal.right_id.clone()]);
    assert_eq!(calendar.append_event(proposal.clone()).unwrap_err().refusal_code(), 222);
    proposal.legal_status = LegalStatusKind::Final;
    assert_eq!(calendar.append_event(proposal.clone()).unwrap_err().refusal_code(), 201);
    proposal.event_key = format!("firm/{}/expiry", proposal.right_id);
    assert_eq!(calendar.append_event(proposal.clone()).unwrap_err().refusal_code(), 201);
    proposal.event_key = "general/notice".into();
    proposal.kind = PositionEventKind::RofrWindow {
        clause: "CLAUSE-notice".into(),
        closes_exclusive: d(2028, 9, 1),
    };
    proposal.event_date = Some(d(2028, 6, 1));
    assert_eq!(calendar.append_event(proposal.clone()).unwrap_err().refusal_code(), 201);
    assert!(calendar.latest_events_as_of(at).is_empty());
    assert_eq!(calendar.check_inv_trf_04(&rights, at).unwrap_err().refusal_code(), 151);

    // The tariff event is admissible on its own. Its coincident right id
    // cannot fulfill the separate obligation to prove the last service day.
    proposal.kind = PositionEventKind::SettlementComeback { elibrary_accession: "DESIGN-01".into() };
    calendar.append_event(proposal).unwrap();
    assert_eq!(calendar.latest_events_as_of(at).len(), 1);
    assert_eq!(calendar.check_inv_trf_04(&rights, at).unwrap_err().refusal_code(), 151);
}

#[test]
fn fix_pev_m0_calendar_routes_none_found_and_deterministic_as_of_digest() {
    let mut cal = PositionEventCalendar::new();

    // 1. Epping oil-index ceiling effective 2025-08-01 under IS25-634, distinct from 2025-07-01 index year.
    let epping = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "SYS-LIQ-2:epping:index-2025".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_epping_ceiling_2025".to_owned(),
            system_key: "SYS-LIQ-2".to_owned(),
            kind: PositionEventKind::OilIndexCeilingEffective {
                index_year_start: d(2025, 7, 1),
                route: EffectiveDateRoute::OilNotice342_3a {
                    notice_ref: "IS25-634".to_owned(),
                },
            },
            event_date: Some(d(2025, 8, 1)),
            legal_fact_id: "lfc_is25_634".to_owned(),
            legal_fact_digest: hash(b"IS25-634"),
            legal_status: LegalStatusKind::Effective,
            available_at_unix_secs: 1_751_328_000,
            digest: zero_digest(),
        })
        .expect("epping event");
    assert!(epping.event_id.starts_with("pev_"));
    assert_eq!(epping.event_date, Some(d(2025, 8, 1)));

    // 2. Withheld oil-index route MUST have event_date = None (explicit unknown).
    let withheld_ok = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "SYS-LIQ-1:withheld:index-2025".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_liq1_withheld_2025".to_owned(),
            system_key: "SYS-LIQ-1".to_owned(),
            kind: PositionEventKind::OilIndexCeilingEffective {
                index_year_start: d(2025, 7, 1),
                route: EffectiveDateRoute::Withheld {
                    reason: "pending commission order".to_owned(),
                },
            },
            event_date: None,
            legal_fact_id: "lfc_liq1_withheld".to_owned(),
            legal_fact_digest: hash(b"liq1-withheld"),
            legal_status: LegalStatusKind::EffectiveSubjectToRefund,
            available_at_unix_secs: 1_751_400_000,
            digest: zero_digest(),
        })
        .expect("withheld with None date");
    assert_eq!(withheld_ok.event_date, None);

    // Imputed date on Withheld route is refused (201).
    let withheld_err = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "SYS-LIQ-1:withheld-bad".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_bad".to_owned(),
            system_key: "SYS-LIQ-1".to_owned(),
            kind: PositionEventKind::OilIndexCeilingEffective {
                index_year_start: d(2025, 7, 1),
                route: EffectiveDateRoute::Withheld {
                    reason: "pending".to_owned(),
                },
            },
            event_date: Some(d(2025, 7, 1)),
            legal_fact_id: "lfc_bad".to_owned(),
            legal_fact_digest: hash(b"bad"),
            legal_status: LegalStatusKind::Effective,
            available_at_unix_secs: 1_751_400_000,
            digest: zero_digest(),
        })
        .expect_err("must refuse imputed date on Withheld route");
    assert_eq!(withheld_err.refusal_code(), 201);

    // 3. NBPL settlement moratorium end 2024-07-01.
    let nbpl = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "NBPL:settlement:moratorium".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_nbpl_moratorium".to_owned(),
            system_key: "DEMOTED-NBPL".to_owned(),
            kind: PositionEventKind::SettlementMoratoriumEnd {
                elibrary_accession: "20180119-3012".to_owned(),
            },
            event_date: Some(d(2024, 7, 1)),
            legal_fact_id: "lfc_nbpl_settlement".to_owned(),
            legal_fact_digest: hash(b"nbpl-2024-07-01"),
            legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_719_792_000,
            digest: zero_digest(),
        })
        .expect("nbpl moratorium");

    // 4. SYS-GAS-1 none_found coverage row (BD-302): no fabricated event.
    cal.record_none_found_coverage(SettlementCoverageRow {
        system_key: "SYS-GAS-1".to_owned(),
        outcome: "none_found".to_owned(),
        search_record_digest: hash(b"elibrary-search-sys-gas-1"),
        available_at_unix_secs: 1_750_000_000,
    })
    .expect("none_found row");
    assert_eq!(cal.coverage_row("SYS-GAS-1").unwrap().outcome, "none_found");

    // 5. Public contract expiry with unsupported date -> None (unknown).
    let contract = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "SYS-GAS-2:contract:shipper-a".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_gas2_contract_a".to_owned(),
            system_key: "SYS-GAS-2".to_owned(),
            kind: PositionEventKind::ContractExpiry {
                source_selection_rule: "ioc-quarterly-public".to_owned(),
            },
            event_date: None,
            legal_fact_id: "lfc_ioc_q3".to_owned(),
            legal_fact_digest: hash(b"ioc-q3"),
            legal_status: LegalStatusKind::Effective,
            available_at_unix_secs: 1_760_000_000,
            digest: zero_digest(),
        })
        .expect("unknown contract expiry");
    assert_eq!(contract.event_date, None);

    // As-of point-in-time filtering and lookahead refusal (FPLINE-REF-208).
    let early_cut = 1_720_000_000;
    assert_eq!(cal.latest_events_as_of(early_cut).len(), 1);
    assert_eq!(cal.get_as_of(&nbpl.event_id, early_cut).unwrap().unwrap().event_id, nbpl.event_id);
    let lookahead = cal
        .get_as_of(&epping.event_id, early_cut)
        .expect_err("future-published event must refuse 208");
    assert_eq!(lookahead.refusal_code(), 208);

    // Deterministic digest stability at identical cut; changes when later cut sees new events.
    let d1 = cal.canonical_digest_as_of(early_cut);
    let d2 = cal.canonical_digest_as_of(early_cut);
    let d_later = cal.canonical_digest_as_of(1_770_000_000);
    assert_eq!(d1, d2);
    assert_ne!(d1, d_later);
}

#[test]
fn enforces_inv_trf_04_legal_status_222_and_edit_not_supersede_108() {
    let mut cal = PositionEventCalendar::new();

    // Non-admissible LegalStatusKind (Proposed, Draft, Suspended, Withdrawn, Vacated) -> 222.
    for status in [
        LegalStatusKind::Suspended,
        LegalStatusKind::Proposed,
        LegalStatusKind::Draft,
        LegalStatusKind::Withdrawn,
        LegalStatusKind::Vacated,
    ] {
        let err = cal
            .append_event(PositionEvent {
                event_id: String::new(),
                event_key: format!("k:{status:?}"),
                version: 1,
                supersedes: None,
                right_id: "rgt_1".to_owned(),
                system_key: "SYS-LIQ-2".to_owned(),
                kind: PositionEventKind::OilIndexCeilingEffective {
                    index_year_start: d(2025, 7, 1),
                    route: EffectiveDateRoute::Order {
                        docket: "OR25-1".to_owned(),
                    },
                },
                event_date: Some(d(2025, 7, 1)),
                legal_fact_id: "lfc_unadmitted".to_owned(),
                legal_fact_digest: hash(b"unadmitted"),
                legal_status: status,
                available_at_unix_secs: 1_750_000_000,
                digest: zero_digest(),
            })
            .expect_err("must reject non-admissible status");
        assert_eq!(err.refusal_code(), 222);
    }

    let v1 = cal
        .append_event(PositionEvent {
            event_id: String::new(),
            event_key: "SYS-LIQ-2:ev".to_owned(),
            version: 1,
            supersedes: None,
            right_id: "rgt_covered".to_owned(),
            system_key: "SYS-LIQ-2".to_owned(),
            kind: PositionEventKind::SettlementComeback {
                elibrary_accession: "20250101-1000".to_owned(),
            },
            event_date: Some(d(2026, 1, 1)),
            legal_fact_id: "lfc_ok".to_owned(),
            legal_fact_digest: hash(b"ok"),
            legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_750_000_000,
            digest: zero_digest(),
        })
        .expect("v1");

    // In-place edit (version <= existing) -> FPLINE-REF-108.
    let mut edit = v1.clone();
    edit.event_date = Some(d(2026, 6, 1));
    assert_eq!(cal.append_event(edit).unwrap_err().refusal_code(), 108);

    // Valid v2 supersession preserves point-in-time history across cuts.
    let mut v2 = v1.clone();
    v2.version = 2;
    v2.supersedes = Some(v1.event_id.clone());
    v2.event_date = Some(d(2026, 6, 1));
    v2.available_at_unix_secs = 1_760_000_000;
    let v2 = cal.append_event(v2).expect("v2");
    assert_eq!(cal.latest_events_as_of(1_755_000_000)[0].event_id, v1.event_id);
    assert_eq!(cal.latest_events_as_of(1_765_000_000)[0].event_id, v2.event_id);

    // INV-TRF-04: missing right_id -> FPLINE-REF-151 OrphanRight.
    let required: BTreeSet<String> = ["rgt_covered".to_owned(), "rgt_orphan".to_owned()]
        .into_iter()
        .collect();
    let orphan = cal
        .check_inv_trf_04(&required, 1_765_000_000)
        .expect_err("must detect orphan right");
    assert_eq!(orphan.refusal_code(), 151);
    assert_eq!(
        orphan,
        PositionEventError::OrphanRight {
            right_id: "rgt_orphan".to_owned()
        }
    );

    // Invalid Gregorian dates rejected (non-leap Feb 29, Apr 31), leap Feb 29 accepted.
    assert!(CalendarDate::new(2025, 2, 29).is_none());
    assert!(CalendarDate::new(2025, 2, 31).is_none());
    assert!(CalendarDate::new(2025, 4, 31).is_none());
    assert!(CalendarDate::new(2024, 2, 29).is_some());
    assert!(CalendarDate::new(2100, 2, 29).is_none());
    assert!(CalendarDate::new(2000, 2, 29).is_some());

    // Changing notice_ref or legal_status MUST change digest and pev_ id!
    let mut c1 = PositionEventCalendar::new();
    let mut c2 = PositionEventCalendar::new();
    let base_ev = PositionEvent {
        event_id: String::new(),
        event_key: "SYS-LIQ-2:diff".to_owned(),
        version: 1,
        supersedes: None,
        right_id: "rgt_diff".to_owned(),
        system_key: "SYS-LIQ-2".to_owned(),
        kind: PositionEventKind::OilIndexCeilingEffective {
            index_year_start: d(2025, 7, 1),
            route: EffectiveDateRoute::OilNotice342_3a { notice_ref: "IS25-634".to_owned() },
        },
        event_date: Some(d(2025, 8, 1)),
        legal_fact_id: "lfc_1".to_owned(),
        legal_fact_digest: hash(b"1"),
        legal_status: LegalStatusKind::Effective,
        available_at_unix_secs: 1_750_000_000,
        digest: zero_digest(),
    };
    let mut alt_ev = base_ev.clone();
    alt_ev.kind = PositionEventKind::OilIndexCeilingEffective {
        index_year_start: d(2025, 7, 1),
        route: EffectiveDateRoute::OilNotice342_3a { notice_ref: "IS25-999".to_owned() },
    };
    assert_ne!(c1.append_event(base_ev).unwrap().digest, c2.append_event(alt_ev).unwrap().digest);

    // Overwriting none_found coverage row with different search digest refuses 108; exact repeat is idempotent.
    let cov = SettlementCoverageRow {
        system_key: "SYS-GAS-1".to_owned(),
        outcome: "none_found".to_owned(),
        search_record_digest: hash(b"search-1"),
        available_at_unix_secs: 1_750_000_000,
    };
    c1.record_none_found_coverage(cov.clone()).expect("first coverage");
    c1.record_none_found_coverage(cov.clone()).expect("idempotent duplicate");
    let mut cov_diff = cov.clone();
    cov_diff.search_record_digest = hash(b"search-2");
    assert_eq!(c1.record_none_found_coverage(cov_diff).unwrap_err().refusal_code(), 108);

    // Direct struct-literal invalid Gregorian dates & year > 9999 rejected!
    assert!(CalendarDate::new(10_000, 1, 1).is_none());
    let mut bad_date = v2.clone();
    bad_date.version = 3;
    bad_date.supersedes = Some(v2.event_id.clone());
    bad_date.event_date = Some(CalendarDate { year: 2025, month: 2, day: 29 });
    assert_eq!(cal.append_event(bad_date).unwrap_err().refusal_code(), 201);

    // Non-monotone supersession available_at, version gap, or right_id drift rejected!
    let mut non_mono = v2.clone();
    non_mono.version = 3;
    non_mono.supersedes = Some(v2.event_id.clone());
    non_mono.available_at_unix_secs = v2.available_at_unix_secs - 1;
    assert_eq!(cal.append_event(non_mono).unwrap_err().refusal_code(), 201);
    let mut gap = v2.clone();
    gap.version = 9;
    gap.supersedes = Some(v2.event_id.clone());
    assert_eq!(cal.append_event(gap).unwrap_err().refusal_code(), 201);
    let mut drift = v2.clone();
    drift.version = 3;
    drift.supersedes = Some(v2.event_id.clone());
    drift.right_id = "rgt_other".into();
    assert_eq!(cal.append_event(drift).unwrap_err().refusal_code(), 201);

    // Coexistence of none_found coverage row and settlement event on same system_key rejected!
    let mut clash = v2.clone();
    clash.event_key = "SYS-GAS-1:clash".into();
    clash.version = 1;
    clash.supersedes = None;
    clash.system_key = "SYS-GAS-1".into();
    assert_eq!(c1.append_event(clash).unwrap_err().refusal_code(), 201);

    // coverage_row_as_of refuses 208 on future row; canonical_digest_as_of hashes available_at_unix_secs!
    assert_eq!(c1.coverage_row_as_of("SYS-GAS-1", 1_749_999_999).unwrap_err().refusal_code(), 208);
    let mut ca = PositionEventCalendar::new();
    let mut cb = PositionEventCalendar::new();
    ca.record_none_found_coverage(cov.clone()).unwrap();
    let mut cov_later = cov;
    cov_later.available_at_unix_secs = 1_755_000_000;
    cb.record_none_found_coverage(cov_later).unwrap();
    assert_ne!(ca.canonical_digest_as_of(1_800_000_000), cb.canonical_digest_as_of(1_800_000_000));

    // INV-TRF-04: SettlementMoratoriumEnd without paired SettlementComeback -> 151 OrphanRight!
    let mut mor_cal = PositionEventCalendar::new();
    let mor_ev = PositionEvent {
        event_id: String::new(),
        event_key: "NBPL:mor".into(),
        version: 1,
        supersedes: None,
        right_id: "rgt_nbpl".into(),
        system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2018-1".into() },
        event_date: Some(d(2024, 7, 1)),
        legal_fact_id: "lfc_m".into(),
        legal_fact_digest: hash(b"m"),
        legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_750_000_000,
        digest: zero_digest(),
    };
    // Undated active settlement rejected (201); untrimmed system_key rejected (201); non-July-1 index_year rejected (201)!
    let mut undated = mor_ev.clone();
    undated.event_date = None;
    assert_eq!(mor_cal.append_event(undated).unwrap_err().refusal_code(), 201);
    let mut untrimmed = mor_ev.clone();
    untrimmed.system_key = "DEMOTED-NBPL ".into();
    assert_eq!(mor_cal.append_event(untrimmed).unwrap_err().refusal_code(), 201);
    let m1 = mor_cal.append_event(mor_ev).expect("append moratorium");
    let req_nbpl: BTreeSet<String> = ["rgt_nbpl".to_owned()].into_iter().collect();
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);
    // Mutating PositionEventKind on v2 supersession rejected (201)!
    let mut mut_kind = m1.clone();
    mut_kind.version = 2;
    mut_kind.supersedes = Some(m1.event_id.clone());
    mut_kind.kind = PositionEventKind::ContractExpiry { source_selection_rule: "r".into() };
    assert_eq!(mor_cal.append_event(mut_kind).unwrap_err().refusal_code(), 201);
    // Adding paired SettlementComeback on same (system_key, right_id) satisfies INV-TRF-04!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(),
        event_key: "NBPL:comeback".into(),
        version: 1,
        supersedes: None,
        right_id: "rgt_nbpl".into(),
        system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2018-1".into() },
        event_date: Some(d(2024, 10, 1)),
        legal_fact_id: "lfc_cb".into(),
        legal_fact_digest: hash(b"cb"),
        legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_755_000_000,
        digest: zero_digest(),
    }).expect("append comeback");
    mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).expect("paired settlement passes INV-TRF-04");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_752_000_000).unwrap_err().refusal_code(), 151);

    // OilIndexCeilingEffective rejects non-July-1 index_year_start and event_date < index_year_start (201).
    let bad_july = PositionEvent {
        event_id: String::new(),
        event_key: "SYS-LIQ-2:bad-july".into(),
        version: 1,
        supersedes: None,
        right_id: "rgt_bj".into(),
        system_key: "SYS-LIQ-2".into(),
        kind: PositionEventKind::OilIndexCeilingEffective {
            index_year_start: d(2025, 3, 15),
            route: EffectiveDateRoute::OilNotice342_3a { notice_ref: "IS25-1".into() },
        },
        event_date: Some(d(2025, 8, 1)),
        legal_fact_id: "lfc_bj".into(),
        legal_fact_digest: hash(b"bj"),
        legal_status: LegalStatusKind::Effective,
        available_at_unix_secs: 1_750_000_000,
        digest: zero_digest(),
    };
    assert_eq!(mor_cal.append_event(bad_july.clone()).unwrap_err().refusal_code(), 201);
    let mut pre_start = bad_july;
    pre_start.kind = PositionEventKind::OilIndexCeilingEffective {
        index_year_start: d(2026, 7, 1),
        route: EffectiveDateRoute::OilNotice342_3a { notice_ref: "IS26-1".into() },
    };
    assert_eq!(mor_cal.append_event(pre_start).unwrap_err().refusal_code(), 201);

    // Unrelated required_right_id is not blocked by an unpaired moratorium on a DIFFERENT right_id,
    // while a second later moratorium on the same right_id requires its own >= dated comeback!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:mor2".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_m2".into(),
        legal_fact_digest: hash(b"m2"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_756_000_000, digest: zero_digest(),
    }).expect("append second moratorium");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);
    mor_cal.check_inv_trf_04(&BTreeSet::new(), 1_760_000_000).expect("scoped check ignores non-required rights");

    // Wave-6 B-#14: duplicate comeback (same date + legal_fact_id + legal_fact_digest) under a second event_key,
    // an earlier comeback (< 2027-07-01), or a cross-system_key comeback must NOT satisfy the 2nd moratorium!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:comeback-dup".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2018-1".into() },
        event_date: Some(d(2024, 10, 1)), legal_fact_id: "lfc_cb".into(),
        legal_fact_digest: hash(b"cb"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_757_000_000, digest: zero_digest(),
    }).expect("append duplicate comeback");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "OTHER:comeback".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "OTHER-SYS".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_cb_other".into(),
        legal_fact_digest: hash(b"cb_other"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_757_500_000, digest: zero_digest(),
    }).expect("append cross-system comeback");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);
    // Distinct earlier comeback (< 2027-07-01) still fails; same-date (== 2027-07-01) distinct comeback passes!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:comeback-early".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 6, 30)), legal_fact_id: "lfc_cb_early".into(),
        legal_fact_digest: hash(b"cb_early"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_757_800_000, digest: zero_digest(),
    }).expect("append early comeback");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);
    // Unrelated non-empty required right_id is unaffected by rgt_nbpl's unpaired moratorium.
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "SYS-LIQ-2:indep".into(), version: 1, supersedes: None,
        right_id: "rgt_indep".into(), system_key: "SYS-LIQ-2".into(),
        kind: PositionEventKind::ContractExpiry { source_selection_rule: "r".into() },
        event_date: Some(d(2027, 1, 1)), legal_fact_id: "lfc_ind".into(),
        legal_fact_digest: hash(b"ind"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_758_000_000, digest: zero_digest(),
    }).expect("append unrelated right");
    let req_indep: BTreeSet<String> = ["rgt_indep".to_owned()].into_iter().collect();
    mor_cal.check_inv_trf_04(&req_indep, 1_760_000_000).expect("unrelated right unaffected");
    // Same-date distinct comeback satisfies 2nd moratorium!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:comeback2".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_cb2".into(),
        legal_fact_digest: hash(b"cb2"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_758_500_000, digest: zero_digest(),
    }).expect("append 2nd same-date comeback");
    mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).expect("same-date distinct comeback satisfies");
    // Duplicate of a later comeback (2027-07-01) also cannot double-count for a 3rd moratorium!
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:mor3".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2024-10".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_m3".into(),
        legal_fact_digest: hash(b"m3"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).expect("append 3rd moratorium");
    mor_cal.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:comeback2-dup".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_cb2".into(),
        legal_fact_digest: hash(b"cb2"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_100_000, digest: zero_digest(),
    }).expect("append dup of 2nd comeback");
    assert_eq!(mor_cal.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);

    // Wave-7 M-4: conflicting comeback aliases (same legal_fact_id w/ shifted date or altered digest,
    // or same legal_fact_digest w/ aliased legal_fact_id) MUST fail with 151 OrphanRight!
    let mut shifted = mor_cal.clone();
    shifted.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:cb2-shifted".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 2)), legal_fact_id: "lfc_cb2".into(),
        legal_fact_digest: hash(b"cb2"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_200_000, digest: zero_digest(),
    }).unwrap();
    assert_eq!(shifted.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);

    let mut aliased_id = mor_cal.clone();
    aliased_id.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:cb2-alias".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_cb2_alias".into(),
        legal_fact_digest: hash(b"cb2"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_200_000, digest: zero_digest(),
    }).unwrap();
    assert_eq!(aliased_id.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);

    let mut altered_dig = mor_cal.clone();
    altered_dig.append_event(PositionEvent {
        event_id: String::new(), event_key: "NBPL:cb2-dig".into(), version: 1, supersedes: None,
        right_id: "rgt_nbpl".into(), system_key: "DEMOTED-NBPL".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2024-9".into() },
        event_date: Some(d(2027, 7, 1)), legal_fact_id: "lfc_cb2".into(),
        legal_fact_digest: hash(b"cb2-tampered"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_200_000, digest: zero_digest(),
    }).unwrap();
    assert_eq!(altered_dig.check_inv_trf_04(&req_nbpl, 1_760_000_000).unwrap_err().refusal_code(), 151);

    // Wave-7 L-6: symmetrically mirrored exact duplicate (moratorium, comeback) pair passes INV-TRF-04.
    let mut mirror = PositionEventCalendar::new();
    for suffix in ["a", "b"] {
        mirror.append_event(PositionEvent {
            event_id: String::new(), event_key: format!("SYM:mor-{suffix}"), version: 1, supersedes: None,
            right_id: "rgt_sym".into(), system_key: "SYS-SYM".into(),
            kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2025-1".into() },
            event_date: Some(d(2028, 1, 1)), legal_fact_id: "lfc_sym_m".into(),
            legal_fact_digest: hash(b"sym-m"), legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
        }).unwrap();
        mirror.append_event(PositionEvent {
            event_id: String::new(), event_key: format!("SYM:cb-{suffix}"), version: 1, supersedes: None,
            right_id: "rgt_sym".into(), system_key: "SYS-SYM".into(),
            kind: PositionEventKind::SettlementComeback { elibrary_accession: "2025-1".into() },
            event_date: Some(d(2028, 1, 1)), legal_fact_id: "lfc_sym_c".into(),
            legal_fact_digest: hash(b"sym-c"), legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
        }).unwrap();
    }
    mirror.check_inv_trf_04(&BTreeSet::from(["rgt_sym".to_owned()]), 1_760_000_000).expect("symmetric exact mirror passes");

    // Wave-8 D-LOW #8: conflicting moratorium aliases (same legal_fact_id w/ altered digest or shifted date)
    // and cross-kind same legal_fact_id w/ disagreeing digest fail with 151 OrphanRight, while one order ID
    // with the SAME digest governing both moratorium & comeback passes.
    let mut mor_conflict = PositionEventCalendar::new();
    for (k, dt_day, dig) in [("m1", 1, b"ord-a".as_slice()), ("m2", 1, b"ord-b".as_slice())] {
        mor_conflict.append_event(PositionEvent {
            event_id: String::new(), event_key: format!("MC:{k}"), version: 1, supersedes: None,
            right_id: "rgt_mc".into(), system_key: "SYS-MC".into(),
            kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2025-1".into() },
            event_date: Some(d(2028, 1, dt_day)), legal_fact_id: "lfc_ord".into(),
            legal_fact_digest: hash(dig), legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
        }).unwrap();
    }
    for k in ["c1", "c2"] {
        mor_conflict.append_event(PositionEvent {
            event_id: String::new(), event_key: format!("MC:{k}"), version: 1, supersedes: None,
            right_id: "rgt_mc".into(), system_key: "SYS-MC".into(),
            kind: PositionEventKind::SettlementComeback { elibrary_accession: "2025-1".into() },
            event_date: Some(d(2028, 1, 2)), legal_fact_id: format!("lfc_{k}"),
            legal_fact_digest: hash(k.as_bytes()), legal_status: LegalStatusKind::Final,
            available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
        }).unwrap();
    }
    assert_eq!(mor_conflict.check_inv_trf_04(&BTreeSet::from(["rgt_mc".to_owned()]), 1_760_000_000).unwrap_err().refusal_code(), 151);

    let mut shared_ord = PositionEventCalendar::new();
    shared_ord.append_event(PositionEvent {
        event_id: String::new(), event_key: "SO:m".into(), version: 1, supersedes: None,
        right_id: "rgt_so".into(), system_key: "SYS-SO".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 1, 1)), legal_fact_id: "lfc_shared".into(),
        legal_fact_digest: hash(b"shared-order"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    shared_ord.append_event(PositionEvent {
        event_id: String::new(), event_key: "SO:c".into(), version: 1, supersedes: None,
        right_id: "rgt_so".into(), system_key: "SYS-SO".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 6, 1)), legal_fact_id: "lfc_shared".into(),
        legal_fact_digest: hash(b"shared-order"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    shared_ord.check_inv_trf_04(&BTreeSet::from(["rgt_so".to_owned()]), 1_760_000_000).expect("shared order with matching digest passes");
    let mut bad_xkind = PositionEventCalendar::new();
    bad_xkind.append_event(PositionEvent {
        event_id: String::new(), event_key: "XK:m".into(), version: 1, supersedes: None,
        right_id: "rgt_xk".into(), system_key: "SYS-XK".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 1, 1)), legal_fact_id: "lfc_shared".into(),
        legal_fact_digest: hash(b"shared-order"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    bad_xkind.append_event(PositionEvent {
        event_id: String::new(), event_key: "XK:c".into(), version: 1, supersedes: None,
        right_id: "rgt_xk".into(), system_key: "SYS-XK".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 6, 1)), legal_fact_id: "lfc_shared".into(),
        legal_fact_digest: hash(b"tampered-order"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    assert_eq!(bad_xkind.check_inv_trf_04(&BTreeSet::from(["rgt_xk".to_owned()]), 1_760_000_000).unwrap_err().refusal_code(), 151);

    // Wave-9 SD-MED #6: cross-kind shared legal_fact_digest under aliased legal_fact_id fails with 151.
    let mut bad_xalias = PositionEventCalendar::new();
    bad_xalias.append_event(PositionEvent {
        event_id: String::new(), event_key: "XA:m".into(), version: 1, supersedes: None,
        right_id: "rgt_xa".into(), system_key: "SYS-XA".into(),
        kind: PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 1, 1)), legal_fact_id: "lfc_ord_a".into(),
        legal_fact_digest: hash(b"shared-order-xa"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    bad_xalias.append_event(PositionEvent {
        event_id: String::new(), event_key: "XA:c".into(), version: 1, supersedes: None,
        right_id: "rgt_xa".into(), system_key: "SYS-XA".into(),
        kind: PositionEventKind::SettlementComeback { elibrary_accession: "2025-9".into() },
        event_date: Some(d(2028, 6, 1)), legal_fact_id: "lfc_ord_b".into(),
        legal_fact_digest: hash(b"shared-order-xa"), legal_status: LegalStatusKind::Final,
        available_at_unix_secs: 1_759_000_000, digest: zero_digest(),
    }).unwrap();
    assert_eq!(bad_xalias.check_inv_trf_04(&BTreeSet::from(["rgt_xa".to_owned()]), 1_760_000_000).unwrap_err().refusal_code(), 151);
}
