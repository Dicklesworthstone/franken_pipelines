//! The supplied calendar contains synthetic examples, including a linked
//! complaint/filing pair. Monetary oracles below are independent of the reader.
use fpline_formats::json::{self, Value as J};
use fpline_tariff::{RefundExposureClaim, reghazard::portfolio::from_json};

const EXAMPLE: &[u8] = include_bytes!("../../../fixtures/tariff/reghazard/calendar_bd127.json");

fn cases() -> Vec<J> {
    match json::parse(EXAMPLE).unwrap().get("cases").unwrap() {
        J::Array(rows) => rows.clone(),
        _ => panic!("expected cases"),
    }
}

fn bytes(rows: Vec<J>) -> Vec<u8> {
    json::encode_sorted(&J::Object(vec![
        ("schema".into(), J::string("fpline.reghazard.calendar/1")),
        ("cases".into(), J::Array(rows)),
    ]))
    .unwrap()
}

fn field<'a>(row: &'a mut J, name: &str) -> &'a mut J {
    let J::Object(entries) = row else {
        panic!("expected a record")
    };
    &mut entries.iter_mut().find(|(k, _)| k == name).unwrap().1
}

#[test]
fn signed_cash_bounds_follow_principal_in_reverse_order_and_reconcile_to_the_cent() {
    let p = from_json(EXAMPLE, None, Some("8000000.01")).unwrap();
    assert_eq!(
        (
            p.calendar_cases,
            p.quantified,
            p.prospective_only,
            p.withheld
        ),
        (10, 2, 8, 0)
    );
    // 50M × [6,14] cents and 20M × [10,20] cents.
    let total = p.total().unwrap();
    assert_eq!(
        (total.low.minor(), total.high.minor()),
        (500_000_000, 1_100_000_000)
    );
    assert_eq!(p.cases[0].case_id, "RC-SYS-GAS-1-RP23-0001");
    assert_eq!(p.cases[1].case_id, "RC-SYNTH-SEC4-01");
    let cash = p.cash_comparison().unwrap();
    assert_eq!(
        (cash.headroom.low.minor(), cash.headroom.high.minor()),
        (-299_999_999, 300_000_001)
    );
    assert_eq!(
        (cash.shortfall.low.minor(), cash.shortfall.high.minor()),
        (0, 299_999_999)
    );
    let p = from_json(EXAMPLE, Some("C900001"), Some("0")).unwrap();
    assert_eq!((p.cases.len(), p.prospective_only), (3, 2));
    assert_eq!(p.cash_comparison().unwrap().shortfall, p.total().unwrap());
    let p = from_json(EXAMPLE, Some("C000411"), None).unwrap();
    assert_eq!(p.total().unwrap().high.minor(), 0);
    assert!(p.cash_comparison().is_none());
    for amount in ["11000000", "11000000.0", "11000000.00", "20000000.10"] {
        let p = from_json(EXAMPLE, None, Some(amount)).unwrap();
        assert_eq!(p.cash_comparison().unwrap().shortfall.high.minor(), 0);
    }
}

#[test]
fn one_cent_sensitivity_matches_repricing_even_when_the_refund_hits_zero() {
    for collected in 0..=10 {
        for low in 0..=12 {
            for dth in [0, 1, 2, 20_000_000, 50_000_000] {
                let price = |rate| {
                    RefundExposureClaim::new_section4_exposure(
                        "rfd_rate",
                        "RC-rate",
                        "lf_test",
                        "test",
                        collected,
                        rate,
                        rate + 3,
                        dth,
                        "Effective",
                        false,
                        "anc_0000000000000001",
                    )
                    .unwrap()
                    .kind
                };
                let original = price(low);
                let repriced = price(low + 1);
                let before = original.principal_bounds().unwrap().high.minor();
                let after = repriced.principal_bounds().unwrap().high.minor();
                assert_eq!(
                    original.high_reduction_for_one_cent().unwrap().minor(),
                    before - after
                );
                assert_eq!(
                    before,
                    i128::from((collected - low).max(0)) * i128::from(dth)
                );
            }
        }
    }
}

#[test]
fn every_input_rotation_and_tied_claims_have_the_same_priority_order() {
    let mut rows = cases();
    let base = bytes(rows.clone());
    let p = from_json(&base, None, None).unwrap();
    for _ in 0..rows.len() {
        rows.rotate_left(1);
        let q = from_json(&bytes(rows.clone()), None, None).unwrap();
        assert_eq!(p.cases, q.cases);
        assert_eq!(p.total(), q.total());
        assert_eq!(p.calendar_digest, q.calendar_digest);
    }
    *field(field(&mut rows[7], "exposure"), "billing_determinants_dth") = J::unsigned(35_000_000);
    rows.reverse();
    let p = from_json(&bytes(rows), None, None).unwrap();
    assert!(p.cases[0].case_id < p.cases[1].case_id);
    assert_eq!(p.total().unwrap().high.minor(), 1_400_000_000);
}

#[test]
fn an_unknown_case_blocks_the_total_and_cash_comparison_but_keeps_the_supported_subtotal() {
    let mut rows = cases();
    *field(&mut rows[7], "exposure") = json::parse(
        br#"{
        "claim_id":"rfd_unquantified","kind":"withheld","reason":"missing determinants",
        "anchor_id":"anc_0000000000000001","legal_status":"Pending"
    }"#,
    )
    .unwrap();
    let data = bytes(rows);
    let p = from_json(&data, None, Some("12000000.00")).unwrap();
    assert_eq!(p.withheld, 1);
    assert_eq!(p.supported.high.minor(), 700_000_000);
    assert!(p.total().is_none() && p.cash_comparison().is_none());
    let selected = from_json(&data, Some("C000118"), Some("12000000.00")).unwrap();
    assert_eq!(selected.total(), Some(p.supported));
    assert_eq!(
        selected.cash_comparison().unwrap().headroom.low.minor(),
        500_000_000
    );
}

#[test]
fn duplicate_and_linked_claims_cannot_inflate_principal() {
    for name in ["case_id", "legal_fact_id", "lineage_id", "docket"] {
        let mut rows = cases();
        let alias = rows[0].get(name).unwrap().clone();
        *field(&mut rows[7], name) = alias;
        assert!(from_json(&bytes(rows), None, None).is_err(), "{name}");
    }
    let mut rows = cases();
    *field(field(&mut rows[7], "exposure"), "claim_id") = J::string("rfd_sys_gas_1_rp23_0001");
    assert!(from_json(&bytes(rows), None, None).is_err());
    let mut rows = cases();
    // A zero-principal complaint connects both priced dockets transitively.
    *field(&mut rows[8], "consolidated_dockets") = J::Array(vec![J::string("rp23-1001-000")]);
    assert!(from_json(&bytes(rows), None, None).is_err());
    let mut rows = cases();
    *field(field(&mut rows[7], "exposure"), "anchor_id") = J::string("anc_0000000000000002");
    assert!(from_json(&bytes(rows), None, None).is_err());
}

#[test]
fn contradictory_claim_fields_cannot_change_the_proceeding_or_hide_pricing() {
    for (index, name, value) in [
        (0, "rate_case_id", J::string("RC-other")),
        (0, "case_id", J::string("RC-other")),
        (0, "docket", J::string("RP-OTHER")),
        (0, "legal_fact_id", J::string("lf_other")),
        (1, "billing_determinants_dth", J::unsigned(1)),
        (1, "collected_rate_cents_per_dth", J::unsigned(0)),
        (1, "open_due_to_vacatur_or_rehearing", J::string("false")),
        (1, "open_due_to_vacatur_or_rehearing", J::Bool(true)),
    ] {
        let mut rows = cases();
        let J::Object(entries) = field(&mut rows[index], "exposure") else {
            panic!("claim object")
        };
        entries.push((name.into(), value));
        assert!(from_json(&bytes(rows), None, None).is_err(), "{name}");
    }
}

#[test]
fn reject_malformed_amounts_scope_currency_and_overflow() {
    for bad in [
        "-1",
        "+1",
        "01",
        "",
        ".01",
        "1.",
        "1.234",
        "1,000",
        " 7",
        "3e6",
        "1.2.3",
        "1701411834604692317316873037158841057.28",
    ] {
        assert!(from_json(EXAMPLE, None, Some(bad)).is_err(), "{bad}");
    }
    assert!(
        from_json(
            EXAMPLE,
            None,
            Some("1701411834604692317316873037158841057.27")
        )
        .is_ok()
    );
    for cid in ["SYS-GAS-1", "C999999", "C000118 "] {
        assert!(from_json(EXAMPLE, Some(cid), None).is_err());
    }
    assert!(from_json(&bytes(vec![]), None, None).is_err());
    let mut rows = cases();
    let J::Object(entries) = field(&mut rows[0], "exposure") else {
        panic!("claim object")
    };
    entries.push(("currency".into(), J::string("CAD")));
    assert!(from_json(&bytes(rows), None, None).is_err());

    let range = |dth| {
        RefundExposureClaim::new_section4_exposure(
            "rfd_boundary",
            "RC-boundary",
            "lf_test",
            "test",
            i64::MAX,
            i64::MIN,
            i64::MIN,
            dth,
            "Effective",
            false,
            "anc_0000000000000001",
        )
    };
    assert_eq!(
        range(1).unwrap().max_retroactive_refund_cents(),
        Some(i128::from(u64::MAX))
    );
    assert!(range(u64::MAX).is_err());
    let mut rows = cases();
    for i in [0, 7] {
        let e = field(&mut rows[i], "exposure");
        *field(e, "collected_rate_cents_per_dth") = J::Number(i64::MAX.to_string());
        *field(e, "billing_determinants_dth") = J::unsigned(u64::MAX);
    }
    assert!(from_json(&bytes(rows.clone()), Some("C000118"), None).is_ok());
    assert!(from_json(&bytes(rows), None, None).is_err());
}
