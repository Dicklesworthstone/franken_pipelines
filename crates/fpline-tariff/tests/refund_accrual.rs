//! Conditional exposure fixtures only. Expected cents use a separate
//! quarter-weighted calculation in tests/e2e/bd_1001.py.
use fpline_tariff::reghazard::RegHazardError;
use fpline_tariff::reghazard::portfolio::{Portfolio, from_json};

const CALENDAR: &str = include_str!("../../../fixtures/tariff/reghazard/calendar_bd127.json");
const INPUT: &str = include_str!("../../../fixtures/tariff/reghazard/accrual_bd1001.json");

fn select(calendar: &str, cash: &str) -> Portfolio {
    from_json(calendar.as_bytes(), Some("C000118"), Some(cash)).unwrap()
}

fn single(p: &Portfolio, first: &str, end: &str, cut: &str, daily: u64, rates: &str) -> String {
    format!(
        r#"{{
        "schema":"fpline.refund.accrual/1", "calendar_input_digest":"{}",
        "through":"{cut}", "prime":[{rates}],
        "collections":[{{"claim_id":"rfd_sys_gas_1_rp23_0001","from":"{first}","through":"{end}","daily_dth":{daily}}}]
    }}"#,
        p.input_digest.to_hex()
    )
}

#[test]
fn worked_8a_includes_the_partial_quarter_after_collections_stop() {
    let calendar = CALENDAR
        .replace(": 50000000,", ": 183000000,")
        .replace("per_dth\": 92", "per_dth\": 46")
        .replace("per_dth\": 78", "per_dth\": 43")
        .replace("per_dth\": 86", "per_dth\": 43");
    let p = select(&calendar, "5500000");
    let prime = [(2027, 3), (2027, 4), (2028, 1), (2028, 2), (2028, 3)]
        .iter()
        .map(|(y, q)| format!(r#"{{"year":{y},"quarter":{q},"annual_bps":700}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let input = single(&p, "2027-08-01", "2028-07-31", "2028-09-29", 500000, &prime);
    let a = p.accrue(input.as_bytes()).unwrap();
    assert_eq!(p.supported.low.minor(), 549_000_000);
    assert_eq!(a.interest.low.minor(), 26_144_117);
    assert_eq!(a.total.low.minor(), 575_144_117);
    assert_eq!(a.total.high, a.total.low);
    assert_eq!(a.first_shortfall_low.unwrap().to_string(), "2028-07-20");
    assert_eq!(a.first_shortfall_low, a.first_shortfall_high);
    assert_eq!(a.cash.unwrap().shortfall.high.minor(), 25_144_117);
}

#[test]
fn ten_year_unpaid_balance_uses_every_quarter_without_rounding_the_carry() {
    let p = select(CALENDAR, "10000000");
    // Independent quarter-weighted Fraction oracle, including both short end quarters.
    let rates = (0..42)
        .map(|i| {
            let (y, q, bps) = (2024 + i / 4, 1 + i % 4, 651 + (i + 1) % 19);
            format!(r#"{{"year":{y},"quarter":{q},"annual_bps":{bps}}}"#)
        })
        .collect::<Vec<_>>()
        .join(",");
    let schedule = single(
        &p,
        "2024-03-31",
        "2024-03-31",
        "2034-04-07",
        50_000_000,
        &rates,
    );
    let a = p.accrue(schedule.as_bytes()).unwrap();
    assert_eq!(
        (a.total.low.minor(), a.total.high.minor()),
        (578_167_795, 1_349_058_189)
    );
    assert_eq!(a.first_shortfall_high.unwrap().to_string(), "2029-09-11");
    assert_eq!(a.first_shortfall_low, None);
    assert!(
        p.accrue(schedule.replace("2034-04-07", "2034-04-08").as_bytes())
            .is_err()
    );
}

#[test]
fn interest_alone_crosses_cash_and_equality_is_covered() {
    let p = from_json(CALENDAR.as_bytes(), None, Some("11200000")).unwrap();
    let a = p.accrue(INPUT.as_bytes()).unwrap();
    assert_eq!(
        a.input_digest.to_hex(),
        "2718723c90477ae1642be62687bf14864f1afa8c542d2440e0945ccce4c60bbb"
    );
    assert_eq!(
        (a.total.low.minor(), a.total.high.minor()),
        (513_577_297, 1_130_142_703)
    );
    assert_eq!(
        (a.interest.low.minor(), a.interest.high.minor()),
        (13_577_297, 30_142_703)
    );
    assert_eq!(a.claims[0].interest.high.minor(), 20_916_756);
    assert_eq!(a.claims[1].interest.high.minor(), 9_225_947);
    assert_eq!(a.first_shortfall_low, None);
    assert_eq!(a.first_shortfall_high.unwrap().to_string(), "2028-05-10");
    assert_eq!(a.cash.unwrap().shortfall.high.minor(), 10_142_703);
    assert_eq!(a.cash.unwrap().headroom.low.minor(), -10_142_703);
    assert_eq!(
        p.cash_comparison().unwrap().headroom.low.minor(),
        20_000_000
    );
    for reserve in [None, Some("11301427.03"), Some("12000000")] {
        let p = from_json(CALENDAR.as_bytes(), None, reserve).unwrap();
        let b = p.accrue(INPUT.as_bytes()).unwrap();
        assert_eq!(b.total, a.total);
        assert_eq!(b.cash.is_some(), reserve.is_some());
        assert_eq!(
            (b.first_shortfall_low, b.first_shortfall_high),
            (None, None)
        );
    }
}

#[test]
fn splitting_windows_and_moving_rows_preserves_each_bound_and_breach() {
    let p = from_json(CALENDAR.as_bytes(), None, Some("5000000")).unwrap();
    let a = p.accrue(INPUT.as_bytes()).unwrap();
    assert_eq!(a.first_shortfall_low.unwrap().to_string(), "2028-03-08");
    assert_eq!(a.first_shortfall_high.unwrap().to_string(), "2028-02-09");
    for i in 1..100 {
        let start = "2027-12-01".parse::<fpline_time::CivilDate>().unwrap();
        let last = start.checked_add_days(i - 1).unwrap();
        let next = start.checked_add_days(i).unwrap();
        let split = INPUT
            .replace(
                r#""from": "2027-12-01""#,
                &format!(
                    r#""from":"{next}", "through":"2028-03-09","daily_dth":500000}},
            {{"claim_id":"rfd_sys_gas_1_rp23_0001","from":"2027-12-01""#
                ),
            )
            .replace(
                r#""through": "2028-03-09""#,
                &format!(r#""through":"{last}""#),
            );
        let b = p.accrue(split.as_bytes()).unwrap();
        assert_ne!(a.input_digest, b.input_digest);
        assert_eq!(a.claims, b.claims);
        assert_eq!(a.cash, b.cash);
        assert_eq!(
            (a.first_shortfall_low, a.first_shortfall_high),
            (b.first_shortfall_low, b.first_shortfall_high)
        );
    }
}

#[test]
fn leap_day_rounds_half_even_only_at_the_cut() {
    let calendar = CALENDAR
        .replace(": 50000000,", ": 5000,")
        .replace("per_dth\": 78", "per_dth\": 89")
        .replace("per_dth\": 86", "per_dth\": 91");
    let p = select(&calendar, "50");
    let rate = r#"{"year":2028,"quarter":1,"annual_bps":365}"#;
    for (cut, low, high) in [("2028-02-29", 0, 2), ("2028-03-01", 1, 3)] {
        let input = single(&p, "2028-02-29", "2028-02-29", cut, 5000, rate);
        let a = p.accrue(input.as_bytes()).unwrap();
        assert_eq!(
            (a.interest.low.minor(), a.interest.high.minor()),
            (low, high)
        );
        assert_eq!(a.first_shortfall_low.is_some(), low > 0);
    }
}

#[test]
fn incomplete_stale_conflicting_or_unrepresentable_inputs_refuse() {
    let p = from_json(CALENDAR.as_bytes(), None, None).unwrap();
    for (old, new) in [
        ("accrual/1", "accrual/2"),
        ("317aa9f", "317aa9e"),
        ("500000}", "499999}"),
        ("500000}", "0}"),
        ("500000}", "18446744073709551615}"),
        ("500000}", r#""500000"}"#),
        ("2027-12-01", "2028-07-01"),
        ("2028-06-30", "2028-03-08"),
        ("2028-06-30", "2028-07-01"),
        ("2028-03-05", "2028-02-30"),
        ("rfd_synth_sec4_01", "rfd_sys_gas_1_rp23_0001"),
        ("rfd_synth_sec4_01", "rfd_synth_sec5_01"),
        ("quarter\": 2", "quarter\": 1"),
        ("quarter\": 2", "quarter\": 3"),
        ("annual_bps\": 650", "annual_bps\": -1"),
        ("annual_bps\": 650", "annual_bps\": 650.0"),
        ("annual_bps\": 650", "annual_bps\": 650, \"unused\":1"),
        ("annual_bps\": 650", "annual_bps\": 650, \"annual_bps\":5"),
    ] {
        let variant = INPUT.replace(old, new);
        assert_ne!(variant, INPUT);
        assert!(p.accrue(variant.as_bytes()).is_err(), "{new}");
    }
    let huge = INPUT
        .replace("700}", "18446744073709551615}")
        .replace("675}", "18446744073709551615}")
        .replace("650}", "18446744073709551615}");
    assert!(p.accrue(huge.as_bytes()).is_err());
    for cid in ["C000118", "C000411", "C900001"] {
        assert!(
            from_json(CALENDAR.as_bytes(), Some(cid), None)
                .unwrap()
                .accrue(INPUT.as_bytes())
                .is_err()
        );
    }
    let extra = format!("{CALENDAR} ");
    assert!(
        from_json(extra.as_bytes(), None, None)
            .unwrap()
            .accrue(INPUT.as_bytes())
            .is_err()
    );
}

#[test]
fn collection_past_the_cut_refuses_even_when_its_quarter_is_priced() {
    let p = select(CALENDAR, "50");
    let rate = r#"{"year":2028,"quarter":1,"annual_bps":365}"#;
    // Both cuts need the same single rate, so only the cut itself tells them apart.
    let accrue = |cut: &str| {
        let input = single(&p, "2028-02-28", "2028-02-29", cut, 25_000_000, rate);
        p.accrue(input.as_bytes())
    };
    assert_eq!(accrue("2028-02-29").unwrap().claims.len(), 1);
    let refusal = accrue("2028-02-28").unwrap_err();
    assert!(
        matches!(
            &refusal,
            RegHazardError::InvalidInput { field: "collections", detail }
                if detail.contains("ending at the cut")
        ),
        "{refusal:?}"
    );
}

#[test]
fn collection_needs_one_effective_state_known_at_cut_even_with_a_fresh_pin() {
    let date = "2024-01-01";
    let source = |calendar: &str| {
        let p = select(calendar, "1");
        let input = single(
            &p,
            date,
            date,
            date,
            50_000_000,
            r#"{"year":2024,"quarter":1,"annual_bps":0}"#,
        );
        p.accrue(input.as_bytes())
    };
    let valid = source(CALENDAR).unwrap();
    assert_eq!(valid.interest.high.minor(), 0);
    assert_eq!(valid.first_shortfall_high.unwrap().to_string(), date);
    for oil in ["oil_index", "oil_cost_of_service"] {
        let calendar = CALENDAR
            .replacen(r#""sec4""#, &format!(r#""{oil}""#), 1)
            .replace(r#""clock_unknown": false"#, r#""clock_unknown": true"#);
        assert!(source(&calendar).is_err());
    }
    for (field, day) in [
        ("known_at", "2024-01-02"),
        ("effective_from", "2024-01-02"),
        ("effective_to", "2024-01-02"),
    ] {
        let changed = CALENDAR.replacen(
            &format!(r#""{field}": "{date}""#),
            &format!(r#""{field}": "{day}""#),
            1,
        );
        assert!(source(&changed).is_err(), "{field}");
    }
}
