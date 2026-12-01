mod common;
mod records_common;
use common::*;
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_units::{ClaimId, Rational, WorldId};

const DAILY: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn cell(subject: &str, start: i64, end: i64) -> SupportCell {
    SupportCell::new(scope(subject), interval(start, end))
}
fn metadata() -> RenderMetadata {
    RenderMetadata::new("synthetic admitted money vintage", "source uncertainty retained").unwrap()
}
fn source_input(dimension: Dimension, coverage: Coverage, view: ViewDecision) -> ClaimInput {
    let evidence = reported();
    let facts = facts();
    let state = ClaimState::evaluate(&evidence, &facts, &cut(10), view);
    ClaimInput::new(ClaimInputParts {
        evidence, state, coverage, validity: facts.validity, dimension, role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: DAILY,
    }).unwrap()
}
fn money_source(
    id: &str, currency: Ccy, subject: &str, bounds: (i64, i64),
    amounts: &[(i64, i64, Money)], view: ViewDecision,
) -> Result<NumericClaim, ClaimError> {
    let values: Vec<_> = amounts.iter()
        .map(|(start, end, amount)| (cell(subject, *start, *end), *amount)).collect();
    let observed = Support::new(values.iter().map(|(cell, _)| cell.clone()).collect()).unwrap();
    let coverage = Coverage::measured(domain(subject, bounds.0, bounds.1), observed).unwrap();
    NumericClaim::from_admitted_money(
        source_input(Dimension::money(currency), coverage, view), values,
        ClaimId::parse(&format!("clm_{id}")).unwrap(), metadata(),
    )
}
fn money(id: &str, currency: Ccy, bounds: (i64, i64), minor: i128) -> NumericClaim {
    money_source(id, currency, "account", bounds,
        &[(bounds.0, bounds.1, Money::new(currency, minor))], ViewDecision::Visible).unwrap()
}
fn scalar(id: &str, dimension: Dimension, value: Rational) -> NumericClaim {
    NumericClaim::from_admitted(
        source_input(dimension, Coverage::complete(domain("account", 0, 10)).unwrap(), ViewDecision::Visible),
        ScalarSemantics::IntervalTotal, vec![(cell("account", 0, 10), value)],
        ClaimId::parse(&format!("clm_{id}")).unwrap(), metadata(),
    ).unwrap()
}
fn shown(claim: &NumericClaim, scope: TotalScope) -> Result<NumericTotal, ClaimError> {
    match render_numeric_total(Some(claim), &request(Meaning::Other, Meaning::Other), scope)? {
        Rendered::Value { value, .. } => Ok(value),
        other => panic!("expected a visible numeric total: {other:?}"),
    }
}

#[test]
fn typed_money_uses_major_units_and_preserves_signed_minor_unit_extremes() {
    for currency in [Ccy::Usd, Ccy::Cad] {
        let dimension = Dimension::money(currency);
        assert!(dimension.additive());
        assert_eq!(dimension.money_currency(), Some(currency));
        assert!(dimension.quantity_kind_and_basis().is_none());
        assert!(dimension.rate_kind_and_basis().is_none());
        assert!(dimension.heating_bases().is_none());
        for minor in [i128::MIN, -123_456, -1, 0, 1, 123_456, i128::MAX] {
            let source = money("amount", currency, (0, 10), minor);
            let total = shown(&source, TotalScope::Complete).unwrap();
            assert_eq!(total.value(), Rational::new(minor, 100).unwrap());
            assert_eq!(total.exact_money().unwrap(), Money::new(currency, minor));
            assert_eq!(total.metadata().dimension(), &dimension);
            assert_eq!(total.metadata().admission().ceiling(), Ceiling::Reported);
        }
    }
}

#[test]
fn wire_precision_is_not_mistaken_for_the_minor_unit_scale() {
    let amount = Money::with_precision(Ccy::Cad, 150,
        MoneyPrecision { scale: 3, source_scale: 3, reporting_scale: 1 }).unwrap();
    assert_eq!(amount.to_parts().mantissa, 1500);
    let source = money_source("precision", Ccy::Cad, "account", (0, 10),
        &[(0, 10, amount)], ViewDecision::Visible).unwrap();
    let total = shown(&source, TotalScope::Complete).unwrap();
    assert_eq!(total.value(), rat(3, 2));
    assert_eq!(total.exact_money().unwrap(), Money::new(Ccy::Cad, 150));
    assert_eq!(amount.to_parts().mantissa, 1500);
    assert_eq!(amount.wire_scale(), 3);
}

#[test]
fn admission_validates_every_actual_currency_and_rejects_physical_relabelling() {
    for amounts in [
        vec![(0, 5, Money::new(Ccy::Usd, 100)), (5, 10, Money::new(Ccy::Cad, 0))],
        vec![(0, 5, Money::new(Ccy::Cad, -100)), (5, 10, Money::new(Ccy::Usd, 100))],
    ] {
        let error = money_source("mixed", Ccy::Usd, "account", (0, 10),
            &amounts, ViewDecision::Visible).unwrap_err();
        let error = refusal(error);
        assert_eq!(error.code, RefusalCode::CurrencyMismatch);
        assert_eq!(error.code.number(), 182);
        assert_eq!(error.code.title(), "CurrencyMismatch");
        assert_eq!(error.code.exit_code(), 3);
    }
    let error = NumericClaim::from_admitted_money(
        source_input(energy_dimension(), Coverage::complete(domain("account", 0, 10)).unwrap(), ViewDecision::Visible),
        vec![(cell("account", 0, 10), Money::new(Ccy::Usd, 100))],
        ClaimId::parse("clm_physical").unwrap(), metadata(),
    ).unwrap_err();
    assert_eq!(refusal(error).code, RefusalCode::BasisMismatch);
}

#[test]
fn money_cannot_be_declared_a_physical_proposition_or_a_rate() {
    let input = source_input(Dimension::money(Ccy::Usd),
        Coverage::complete(domain("account", 0, 10)).unwrap(), ViewDecision::Visible);
    let error = NumericClaim::from_admitted_money_proposition(input.clone(),
        vec![(cell("account", 0, 10), Money::new(Ccy::Usd, 100))],
        ClaimId::parse("clm_wrong_meaning").unwrap(), metadata(),
        NumericProposition::new(Meaning::Energy, PropositionBasis::NotApplicable)).unwrap_err();
    assert_eq!(refusal(error).code, RefusalCode::BasisMismatch);
    let error = NumericClaim::from_admitted(input, ScalarSemantics::ConstantRatePerSecond,
        vec![(cell("account", 0, 10), Rational::ONE)],
        ClaimId::parse("clm_wrong_rate").unwrap(), metadata()).unwrap_err();
    assert!(matches!(error, ClaimError::Invalid { .. }));
    let source = money("total", Ccy::Usd, (0, 10), 100);
    let error = source.integrate(domain("account", 0, 10), &qualified("transform.integrate"), DAILY).unwrap_err();
    assert_eq!(refusal(error).code, RefusalCode::BasisMismatch);
}

#[test]
fn same_currency_union_retains_sources_and_counts_overlapping_cells_once() {
    let first = money_source("first", Ccy::Usd, "account", (0, 2),
        &[(0, 1, Money::new(Ccy::Usd, 10_001)), (1, 2, Money::new(Ccy::Usd, 20_002))],
        ViewDecision::Visible).unwrap();
    let second = money_source("second", Ccy::Usd, "account", (1, 3),
        &[(1, 2, Money::new(Ccy::Usd, 20_002)), (2, 3, Money::new(Ccy::Usd, -5_000))],
        ViewDecision::Visible).unwrap();
    let transform = qualified("transform.additive_union");
    let combined = NumericClaim::additive_union(&[&first, &second], &transform, DAILY).unwrap();
    let total = shown(&combined, TotalScope::Complete).unwrap();
    assert_eq!(total.exact_money().unwrap(), Money::new(Ccy::Usd, 25_003));
    assert_eq!(total.metadata().coverage().measured_fraction().unwrap(), Rational::ONE);
    assert_eq!(total.metadata().sources().len(), 2);
    assert_eq!(total.metadata().transforms().len(), 1);
    let reversed = NumericClaim::additive_union(&[&second, &first], &transform, DAILY).unwrap();
    assert_eq!(shown(&reversed, TotalScope::Complete).unwrap(), total);
    let disputed = money("disputed", Ccy::Usd, (1, 2), 20_003);
    assert_eq!(refusal(NumericClaim::additive_union(&[&first, &disputed], &transform, DAILY)
        .unwrap_err()).code, RefusalCode::Conflicted);
}

#[test]
fn currency_disagreement_has_no_implicit_exchange_or_physical_conversion() {
    let usd = money("usd", Ccy::Usd, (0, 10), 100);
    let cad = money("cad", Ccy::Cad, (0, 10), 100);
    let physical = scalar("energy", energy_dimension(), Rational::ONE);
    let transform = qualified("transform.additive_union");
    for inputs in [[&usd, &cad], [&cad, &usd]] {
        assert_eq!(refusal(NumericClaim::additive_union(&inputs, &transform, DAILY)
            .unwrap_err()).code, RefusalCode::CurrencyMismatch);
    }
    for inputs in [[&usd, &physical], [&physical, &usd]] {
        assert_eq!(refusal(NumericClaim::additive_union(&inputs, &transform, DAILY)
            .unwrap_err()).code, RefusalCode::BasisMismatch);
    }
    for inputs in [[&usd, &cad, &physical], [&physical, &cad, &usd], [&cad, &physical, &usd]] {
        assert_eq!(refusal(NumericClaim::additive_union(&inputs, &transform, DAILY)
            .unwrap_err()).code, RefusalCode::BasisMismatch);
    }
    assert_eq!(refusal(shown(&physical, TotalScope::Complete).unwrap()
        .exact_money().unwrap_err()).code, RefusalCode::BasisMismatch);
}

#[test]
fn monetary_spatial_aggregation_and_pushforward_retain_currency_and_qualification() {
    let left = money_source("left", Ccy::Cad, "left", (0, 10),
        &[(0, 10, Money::new(Ccy::Cad, 7_501))], ViewDecision::Visible).unwrap();
    let right = money_source("right", Ccy::Cad, "right", (0, 10),
        &[(0, 10, Money::new(Ccy::Cad, 2_499))], ViewDecision::Visible).unwrap();
    let combined = NumericClaim::spatial_aggregate(&[&left, &right],
        &qualified("transform.spatial_aggregate"), DAILY).unwrap();
    let map = digest("synthetic qualified monetary time map");
    let moved = combined.pushforward(20, map, &qualified("transform.pushforward"), DAILY).unwrap();
    let total = shown(&moved, TotalScope::Complete).unwrap();
    assert_eq!(total.exact_money().unwrap(), Money::new(Ccy::Cad, 10_000));
    assert_eq!(total.metadata().dimension(), &Dimension::money(Ccy::Cad));
    assert_eq!(total.metadata().sources().len(), 2);
    assert_eq!(total.metadata().transforms().len(), 2);
    assert!(total.metadata().transforms().iter().any(|step| step.shift() == Some((20, map))));
    assert_eq!(total.metadata().coverage().domain(),
        &domain("left", 20, 30).union(&domain("right", 20, 30)).unwrap());
}

#[test]
fn money_join_rejects_currency_mismatch_and_cannot_split_interval_totals() {
    let left = money("join_left", Ccy::Usd, (0, 10), 100);
    let foreign = money("join_foreign", Ccy::Cad, (0, 10), 100);
    let transform = qualified("transform.identity_join");
    assert_eq!(refusal(left.identity_join(&foreign, domain("account", 0, 10),
        &transform, DAILY).unwrap_err()).code, RefusalCode::CurrencyMismatch);
    let partial = money("join_partial", Ccy::Usd, (5, 10), 50);
    assert_eq!(refusal(left.identity_join(&partial, domain("account", 0, 10),
        &transform, DAILY).unwrap_err()).code, RefusalCode::SupportMismatch);
}

#[test]
fn exact_extraction_refuses_fractional_minor_units_and_range_overflow() {
    for value in [rat(1, 200), rat(-1, 200), rat(1, 3)] {
        let source = scalar("fractional", Dimension::money(Ccy::Usd), value);
        let total = shown(&source, TotalScope::Complete).unwrap();
        assert_eq!(total.value(), value);
        assert!(matches!(total.exact_money(), Err(ClaimError::Invalid { field, .. })
            if field == "money_precision"));
    }
    for value in [i128::MIN, i128::MAX] {
        let source = scalar("range", Dimension::money(Ccy::Cad), Rational::from_integer(value));
        assert_eq!(shown(&source, TotalScope::Complete).unwrap().exact_money().unwrap_err(),
            ClaimError::Arithmetic);
    }
    // Full precision survives until extraction; two half-cents form one cent.
    let coverage = Coverage::complete(domain("account", 0, 10)).unwrap();
    let source = NumericClaim::from_admitted(
        source_input(Dimension::money(Ccy::Usd), coverage, ViewDecision::Visible),
        ScalarSemantics::IntervalTotal,
        vec![(cell("account", 0, 5), rat(1, 200)), (cell("account", 5, 10), rat(1, 200))],
        ClaimId::parse("clm_exact_combined_minor").unwrap(), metadata(),
    ).unwrap();
    assert_eq!(shown(&source, TotalScope::Complete).unwrap().exact_money().unwrap(),
        Money::new(Ccy::Usd, 1));
}

#[test]
fn monetary_gaps_require_an_explicit_covered_subtotal() {
    let source = money_source("gap", Ccy::Cad, "account", (0, 3),
        &[(0, 1, Money::new(Ccy::Cad, 100)), (2, 3, Money::new(Ccy::Cad, 200))],
        ViewDecision::Visible).unwrap();
    assert_eq!(refusal(shown(&source, TotalScope::Complete).unwrap_err()).code,
        RefusalCode::SupportMismatch);
    let subtotal = shown(&source, TotalScope::Covered).unwrap();
    assert_eq!(subtotal.exact_money().unwrap(), Money::new(Ccy::Cad, 300));
    assert_eq!(subtotal.scope(), TotalScope::Covered);
    assert_eq!(subtotal.metadata().coverage().missing(), &domain("account", 1, 2));
    assert_eq!(subtotal.metadata().coverage().measured_fraction().unwrap(), rat(2, 3));
}

#[test]
fn visibility_precedes_money_currency_diagnostics_and_arithmetic() {
    let hidden = money_source("hidden", Ccy::Cad, "account", (0, 10),
        &[(0, 10, Money::new(Ccy::Cad, i128::MAX))], ViewDecision::HideExistence).unwrap();
    let public = money("public", Ccy::Usd, (0, 10), 1);
    let request = request(Meaning::Other, Meaning::Other);
    assert_eq!(render_numeric_total(Some(&hidden), &request, TotalScope::Complete).unwrap(),
        render_numeric_total(None, &request, TotalScope::Complete).unwrap());
    let redacted = money_source("redacted", Ccy::Cad, "account", (0, 10),
        &[(0, 10, Money::new(Ccy::Cad, i128::MAX))],
        ViewDecision::Redacted { lane: scope("private") }).unwrap();
    assert!(matches!(render_numeric_total(Some(&redacted), &request, TotalScope::Complete).unwrap(),
        Rendered::State { blocking: BlockingAxis::Visibility(_) }));
    let transform = qualified("transform.additive_union");
    let forward = NumericClaim::additive_union(&[&hidden, &public], &transform, DAILY).unwrap_err();
    let reverse = NumericClaim::additive_union(&[&public, &hidden], &transform, DAILY).unwrap_err();
    assert_eq!(forward, reverse);
    let refusal = refusal(forward);
    assert_eq!(refusal.code, RefusalCode::Laundering);
    assert_eq!(refusal.rule, "G-EXEC");
    assert!(!format!("{hidden:?}").contains(&i128::MAX.to_string()));
}

#[test]
fn currency_is_part_of_the_immutable_claim_body() {
    let make = |currency| {
        let numeric = money("source", currency, (0, 10), 100);
        let mut descriptor = records_common::descriptor();
        descriptor.subject = RecordSubject { kind: RecordSubjectKind::Company, identity: scope("account") };
        Claim::from_numeric(numeric, descriptor,
            records_common::source_restrictions(Label::public()), &Label::public()).unwrap()
    };
    let usd = make(Ccy::Usd);
    let cad = make(Ccy::Cad);
    assert_ne!(usd.id(), cad.id());
    assert_eq!(usd.id(), make(Ccy::Usd).id());
}
