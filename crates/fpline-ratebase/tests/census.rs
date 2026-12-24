use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_ratebase::census::*;
use fpline_time::Instant;
use fpline_units::Rational;

fn at(second: i64) -> Instant { Instant::from_unix_seconds(second) }
fn pins() -> CensusPins {
    let digest = |byte: &str| SourceSha256::parse_hex(&byte.repeat(32)).unwrap();
    CensusPins { snapshot: digest("11"), linkbase: digest("22"), tolerance_row: digest("33") }
}
fn line(amount: i128, number: u8) -> FiledDth {
    FiledDth::Value { dth: Rational::from_integer(amount), fact: hash(&[number]) }
}
fn row(member: &str) -> Page520Filing {
    Page520Filing {
        key: CensusKey { cid: ScopeId::parse("C000118").unwrap(), year: 2024,
            system: FilingDimensionValue::Typed(member.into()) },
        filing_id: ScopeId::parse("a").unwrap(), published: at(20), source: pins().snapshot,
        total_or_default_member: false, receipts_16: line(1_000, 16),
        deliveries_30: line(1_010, 30), lauf_32: line(-10, 32), filed_total_34: line(1_000, 34),
    }
}

#[test]
fn signed_lauf_and_missing_lines_keep_separate_denominators() {
    let complete = row("alpha");
    let mut missing = row("beta");
    missing.lauf_32 = FiledDth::Nil { fact: hash(b"filed-nil") };
    missing.deliveries_30 = line(1001, 30);
    let mut both = row("gamma");
    both.lauf_32 = FiledDth::Absent;
    both.deliveries_30 = FiledDth::Absent;
    let mut no_total = row("delta");
    no_total.filed_total_34 = FiledDth::Absent;
    let mut excluded = row("epsilon");
    excluded.receipts_16 = line(0, 16);
    let mut aggregate = row("all");
    aggregate.total_or_default_member = true;
    let result = run_page520(&[complete.clone(), missing.clone(), both.clone(), no_total.clone(),
        excluded.clone(), aggregate.clone()], at(20), pins()).unwrap();
    assert_eq!(result.rows.len(), 5);
    assert_eq!(result.filed_arithmetic.denominator, [complete.key.clone()].into());
    assert_eq!(result.complete_receipts.matched, [complete.key.clone(), no_total.key.clone()].into());
    assert_eq!(result.zero_fill_receipts.denominator.len(), 4);
    assert_eq!(result.zero_fill_receipts.matched.len(), 3);
    assert_eq!(result.missing_line_30, [both.key.clone()].into());
    assert_eq!(result.missing_line_32, [both.key.clone(), missing.key.clone()].into());
    assert_eq!(result.rows[&excluded.key].receipts_state, ReceiptsState::Nonpositive);
    assert_eq!(result.rows[&excluded.key].zero_fill_receipts, None);
    assert_eq!(result.presence[&(false, false, true)], [both.key].into());
    assert!(!result.rows.contains_key(&aggregate.key));
}

#[test]
fn a_whole_vintage_wins_at_the_cut_and_ties_use_filing_id() {
    let first = row("system");
    let mut second = first.clone();
    second.filing_id = ScopeId::parse("b").unwrap();
    second.lauf_32 = FiledDth::Absent;
    let mut future = first.clone();
    future.filing_id = ScopeId::parse("c").unwrap();
    future.published = at(21);
    let a = [first.clone(), second.clone(), future.clone(), first.clone()];
    let mut b = a.clone();
    b.reverse();
    let old = run_page520(&a, at(20), pins()).unwrap();
    assert_eq!(old, run_page520(&b, at(20), pins()).unwrap());
    assert_eq!(old.rows[&first.key].filing, second);
    assert!(old.complete_receipts.denominator.is_empty());
    assert_eq!(run_page520(&b, at(21), pins()).unwrap().rows[&first.key].filing, future);
    let mut corrupt = first.clone();
    corrupt.receipts_16 = line(99, 16);
    assert_eq!(run_page520(&[second, first, corrupt], at(20), pins()),
        Err(CensusError::ConflictingVintage));
}

#[test]
fn relative_tolerance_is_inclusive_and_a_missing_total_only_affects_filed_arithmetic() {
    let mut edge = row("edge");
    edge.receipts_16 = line(2_000_000, 16);
    edge.deliveries_30 = line(2_000_002, 30);
    edge.lauf_32 = line(0, 32);
    edge.filed_total_34 = FiledDth::Absent;
    let mut outside = edge.clone();
    outside.key.system = FilingDimensionValue::Typed("outside".into());
    outside.deliveries_30 = FiledDth::Value {
        dth: Rational::new(20_000_021, 10).unwrap(), fact: hash(b"slightly-over"),
    };
    let r = run_page520(&[edge.clone(), outside.clone()], at(20), pins()).unwrap();
    assert_eq!(r.rows[&edge.key].tolerance_dth, Some(Rational::from_integer(2)));
    assert_eq!(r.rows[&edge.key].complete_receipts, Some(true));
    assert_eq!(r.rows[&outside.key].complete_receipts, Some(false));
    assert!(r.filed_arithmetic.denominator.is_empty());
}

#[test]
fn one_fact_cannot_satisfy_two_schedule_lines() {
    let mut row = row("system");
    row.deliveries_30 = row.receipts_16;
    assert_eq!(run_page520(&[row], at(20), pins()), Err(CensusError::InvalidFactWitness));
}

#[test]
fn frozen_targets_catch_compensating_key_and_vintage_changes() {
    use fpline_ratebase::census::comparison::*;
    use std::collections::BTreeMap;
    let mut filings = Vec::new();
    let mut expected = BTreeMap::new();
    // Independently specified membership: 508 complete, 29 missing line 32
    // (three of those also lack 30); only the first 491 complete rows match.
    for i in 0..537 {
        let mut filing = row(&format!("member-{i}"));
        filing.key.year = 2021 + i % 5;
        filing.receipts_16 = line(1000, 16);
        let complete = i < 508;
        let matches = i < 491 || (508..529).contains(&i);
        let has_deliveries = i < 534;
        filing.deliveries_30 = if has_deliveries { line(if matches { 1000 } else { 900 }, 30) }
            else { FiledDth::Absent };
        filing.lauf_32 = if complete { line(0, 32) } else { FiledDth::Absent };
        filing.filed_total_34 = line(if matches { 1000 } else { 900 }, 34);
        expected.insert(filing.key.clone(), ExpectedCensusRow {
            filing_id: filing.filing_id.clone(), published: filing.published, source: filing.source,
            receipts_state: ReceiptsState::Positive, present_30_32_34: (has_deliveries, complete, true),
            filed_arithmetic: complete.then_some(true), complete_receipts: complete.then_some(matches),
            zero_fill_receipts: Some(matches),
        });
        filings.push(filing);
    }
    let panel = FrozenCensusPanel { manifest: pins().snapshot, pins: pins(), cut: at(20), rows: expected };
    assert!(compare_frozen_census(&filings, at(20), pins(), &panel).unwrap().agrees());
    filings[0].filing_id = ScopeId::parse("changed-vintage").unwrap();
    let old = filings[1].key.clone();
    filings[1].key.system = FilingDimensionValue::Typed("substitution".into());
    let report = compare_frozen_census(&filings, at(20), pins(), &panel).unwrap();
    assert_eq!(report.measured, FROZEN_2021_2025);
    assert_eq!(report.missing, [old].into());
    assert_eq!(report.unexpected, [filings[1].key.clone()].into());
    assert_eq!(report.changed, [filings[0].key.clone()].into());
    assert!(!report.agrees());
    let mut replacement = pins();
    replacement.linkbase = replacement.snapshot;
    assert!(!compare_frozen_census(&filings, at(20), replacement, &panel).unwrap().same_inputs);
}

#[test]
fn one_key_cannot_switch_between_total_and_named_member_across_vintages() {
    let named = row("system");
    let mut total = named.clone();
    total.filing_id = ScopeId::parse("b").unwrap();
    total.published = at(30);
    total.total_or_default_member = true;
    // Either order, and whichever vintage would win the cut.
    for filings in [[named.clone(), total.clone()], [total.clone(), named.clone()]] {
        assert_eq!(run_page520(&filings, at(40), pins()), Err(CensusError::InconsistentMemberRole));
    }
    // A vintage published after the cut is not read at all, so it cannot conflict.
    let result = run_page520(&[named.clone(), total], at(25), pins()).unwrap();
    assert_eq!(result.rows.keys().collect::<Vec<_>>(), [&named.key]);
}

#[test]
fn a_year_outside_one_to_9999_is_refused_and_the_bounds_are_read() {
    for year in [1, 9999] {
        let mut filing = row("system");
        filing.key.year = year;
        assert!(run_page520(&[filing], at(20), pins()).is_ok(), "{year}");
    }
    for year in [0, -1, 10_000] {
        let mut filing = row("system");
        filing.key.year = year;
        assert_eq!(run_page520(&[filing], at(20), pins()), Err(CensusError::InvalidYear), "{year}");
    }
    // MAX_CENSUS_FILINGS (census.rs) is 100,000; one more refuses before anything is read.
    let mut many = vec![row("system"); 100_001];
    assert_eq!(run_page520(&many, at(20), pins()), Err(CensusError::ResourceLimit));
    many.pop();
    assert!(run_page520(&many, at(20), pins()).is_ok());
}
