//! Synthetic BD-033 fixtures. These are arithmetic/status handoff contracts,
//! not evidence of real tariff qualification or a production refund convention.
use fpline_claim::*;
use fpline_money::{Ccy, Money, Price};
use fpline_time::{AccountingPeriod, AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence,
    TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisId, BasisRow, BtuDef, ClaimId, Digest, EnergyKind,
    ExactQty, Rational, Registry, RoundingMode, RoundingRule, RuleId, RuntimeId, Source, Unit, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn d(text: &str) -> CivilDate { text.parse().unwrap() }
fn at(text: &str) -> Instant { Instant::from_utc(d(text), 0, 0, 0).unwrap() }
fn span(a: &str, b: &str) -> TimeInterval { TimeInterval::new(at(a), at(b)).unwrap() }
fn digest(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn scope(text: &str) -> ScopeId { ScopeId::parse(text).unwrap() }
fn world() -> WorldId { WorldId::parse("shp.chargefixture").unwrap() }
fn cut(text: &str, seq: u64) -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_charge_fixture").unwrap(), seq, at(text)).unwrap()
}
fn fact(text: &str) -> LegalFactRef { LegalFactRef::new(RuntimeId::parse(text).unwrap()).unwrap() }
fn source(byte: u8) -> Source { Source::new("spec:BD-033 synthetic fixture", digest(byte)).unwrap() }
fn rounding() -> RoundingRule {
    RoundingRule::new(RuleId::parse("ROUND-CHARGE-FIXTURE").unwrap(), RoundingMode::HalfEven, source(1)).unwrap()
}
fn quantity(mantissa: i128, scale: u8) -> ExactQty<EnergyKind> {
    let basis = BasisId::parse("BTU-IT").unwrap();
    let row = BasisRow::new(basis.clone(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() }, source(2)).unwrap();
    ExactQty::new(mantissa, scale, scale, scale, basis, &Registry::new([row], []).unwrap()).unwrap()
}
fn price(mantissa: i128, scale: u8) -> Price {
    Price::new(Ccy::Usd, mantissa, scale, quantity(1, 0).kind_and_basis()).unwrap()
}
fn context() -> ChargeContext {
    ChargeContext::new(world(), span("2027-03-01", "2027-04-01"), cut("2028-10-01", 100),
        PropositionBasis::Regulatory { rule: scope("RULE-NGA4"), edition: scope("edition-2026") }).unwrap()
}
fn period(context: &ChargeContext) -> AccountingPeriod {
    let rule = match context.basis() { PropositionBasis::Regulatory { rule, .. } => rule, _ => unreachable!() };
    AccountingPeriod::new(context.effective().start().to_utc().unwrap().date(), context.effective().end().to_utc().unwrap().date(),
        RuleId::parse(rule.as_str()).unwrap(), digest(15)).unwrap()
}
fn legal(id: &str, context: &ChargeContext, operand: LegalChargeOperand, status: ChargeLegalStatus) -> AdmittedLegalChargeInput {
    let fact = fact(id);
    let act = at("2027-01-01");
    let exposure = ClaimId::parse("clm_refund_exposure").unwrap();
    let conditional = status == ChargeLegalStatus::EffectiveSubjectToRefund;
    let remand = status == (ChargeLegalStatus::VacatedOrRemanded { vacatur: false });
    let exposure_witness = AdmittedExposureRef { claim: exposure.clone(), source: digest(31), world: context.world().clone(),
        cut: context.known().clone(), support: context.effective(), available: AvailabilityTime::at(act), admitted_sequence: 1 };
    AdmittedLegalChargeInput::from_admitted(LegalChargeInputSpec {
        fact: fact.clone(), source: digest(3), instrument: scope("instrument-fixture"),
        act: IssuerAct { actor: scope("issuer-fixture"), role: scope("issuer-role"), world: context.world().clone(),
            at: act, receipt: digest(4), origin: IssuerActOrigin::Ingested },
        time: LegalTime::new(SupportedTime::at(act), context.effective(), AvailabilityTime::at(act),
            TimeEvidence::new(TimeSource::Filing, act, Some(0)).unwrap()),
        admitted_sequence: 1, basis: context.basis().clone(),
        witness: LegalStatusWitness { fact, source: digest(3), status, cut: context.known().clone(), receipt: digest(5), state: LegalWitnessState::Admitted },
        restrictions: BTreeSet::from([scope("tariff-restriction")]),
        refund_conditions: if conditional { BTreeSet::from([RefundCondition { condition: scope("docket-refund"), exposure: exposure.clone() }]) } else { BTreeSet::new() },
        review_exposure: remand.then_some(exposure.clone()),
        exposure_witnesses: BTreeMap::from([(exposure, exposure_witness)]), operand,
    }).unwrap()
}
fn rate(context: &ChargeContext, kind: ChargeRateKind, mantissa: i128, scale: u8, status: ChargeLegalStatus) -> AdmittedLegalChargeInput {
    legal("lf_rate", context, LegalChargeOperand::Rate { kind, price: price(mantissa, scale) }, status)
}
fn mdq(context: &ChargeContext) -> AdmittedLegalChargeInput {
    legal("lf_mdq", context, LegalChargeOperand::Mdq { quantity_per_civil_day: quantity(500_000, 0) },
        ChargeLegalStatus::Final { judicial_review_pending: false })
}
fn receipt(context: &ChargeContext, id: &str, amount: i128) -> AdmittedReceipt {
    AdmittedReceipt::from_admitted(ClaimId::parse(id).unwrap(), digest(6), context.world().clone(),
        context.known().clone(), context.effective(), quantity(amount, 0)).unwrap()
}
fn money(charge: &ComputedCharge) -> Money {
    match charge.amount() { ChargeAmount::Money(amount) => *amount, _ => panic!("expected monetary charge") }
}
fn energy(charge: &ComputedCharge) -> i128 {
    match charge.amount() { ChargeAmount::Energy { mantissa, scale: 0, .. } => *mantissa, _ => panic!("expected whole Dth") }
}
fn change(input: &AdmittedLegalChargeInput, mutate: impl FnOnce(&mut LegalChargeInputSpec)) -> AdmittedLegalChargeInput {
    let mut spec = input.spec().clone(); mutate(&mut spec); AdmittedLegalChargeInput::from_admitted(spec).unwrap()
}

#[test]
fn charges_8c_preserve_vintages_refund_conditions_and_fixed_reservation() {
    let context = context();
    let final_status = ChargeLegalStatus::Final { judicial_review_pending: false };
    let reservation = rate(&context, ChargeRateKind::ReservationPerCivilDay, 40, 2, final_status);
    let usage = rate(&context, ChargeRateKind::Usage, 100, 4, ChargeLegalStatus::EffectiveSubjectToRefund);
    let fuel = legal("lf_fuel", &context, LegalChargeOperand::Fuel {
        fraction: Rational::new(12, 1000).unwrap(), per: quantity(1, 0).kind_and_basis() }, final_status);
    let v1 = receipt(&context, "clm_receipts_v1", 14_880_000);
    let reservation_v1 = reservation_charge(&context, &reservation, &mdq(&context), &period(&context), &rounding()).unwrap();
    let usage_v1 = usage_charge(&context, &usage, &v1, &rounding()).unwrap();
    assert_eq!(money(&reservation_v1).minor(), 620_000_000);
    assert_eq!(reservation_v1.accounting_period(), Some(&period(&context)));
    assert_eq!(money(&usage_v1).minor(), 14_880_000);
    assert_eq!(energy(&fuel_charge(&context, &fuel, &v1, 0, &rounding()).unwrap()), 178_560);

    // The measurement owner admits v2 after verification. Calculation here does
    // not create the required allocation act or decide its correction window.
    let corrected = Rational::from_integer(14_880_000).checked_div(Rational::new(10_035, 10_000).unwrap()).unwrap();
    assert_eq!(corrected, Rational::new(9_920_000_000, 669).unwrap());
    let posted = corrected.round(rounding().mode()).unwrap().value;
    assert_eq!(posted, 14_828_102);
    let v2 = receipt(&context, "clm_receipts_v2", posted);
    let usage_v2 = usage_charge(&context, &usage, &v2, &rounding()).unwrap();
    assert_eq!(money(&usage_v2).minor(), 14_828_102);
    assert_eq!(energy(&fuel_charge(&context, &fuel, &v2, 0, &rounding()).unwrap()), 177_937);
    assert_eq!(v1.quantity().checked_sub(v2.quantity()).unwrap().mantissa(), 51_898);
    assert_eq!(reservation_charge(&context, &reservation, &mdq(&context), &period(&context), &rounding()).unwrap(), reservation_v1);
    assert_eq!(usage_v1.refund_conditions(), usage_v2.refund_conditions());
    assert_eq!(usage_v2.refund_conditions(), &usage.spec().refund_conditions);
    assert_eq!(usage_v2.restrictions(), &usage.spec().restrictions);
    assert_eq!(usage_v1.measurement().unwrap().claim().as_str(), "clm_receipts_v1");
    assert_eq!(usage_v2.measurement().unwrap().claim().as_str(), "clm_receipts_v2");
    assert_eq!(usage_v2.inputs()[0].spec().witness.status, ChargeLegalStatus::EffectiveSubjectToRefund);
    usage_v2.check_earned_revenue().unwrap();
}

#[test]
fn status_facets_refuse_nonoperative_sources_and_preserve_operative_remand() {
    let context = context(); let receipt = receipt(&context, "clm_receipts", 1_000);
    for status in [ChargeLegalStatus::Filed, ChargeLegalStatus::Suspended,
        ChargeLegalStatus::VacatedOrRemanded { vacatur: true }, ChargeLegalStatus::Rejected,
        ChargeLegalStatus::Withdrawn, ChargeLegalStatus::Superseded, ChargeLegalStatus::Expired] {
        let input = rate(&context, ChargeRateKind::Usage, 1, 2, status);
        assert_eq!(usage_charge(&context, &input, &receipt, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
    }
    let remand = rate(&context, ChargeRateKind::Usage, 1, 2, ChargeLegalStatus::VacatedOrRemanded { vacatur: false });
    let output = usage_charge(&context, &remand, &receipt, &rounding()).unwrap();
    assert_eq!(money(&output).minor(), 1_000);
    assert_eq!(output.inputs()[0].spec().witness.status, ChargeLegalStatus::VacatedOrRemanded { vacatur: false });
    assert!(!output.exposures().is_empty());
    let missing = change(&remand, |s| s.review_exposure = None);
    assert_eq!(usage_charge(&context, &missing, &receipt, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
}

#[test]
fn judicial_review_never_silently_becomes_earned_revenue() {
    let context = context(); let receipt = receipt(&context, "clm_receipts", 1);
    let input = rate(&context, ChargeRateKind::Usage, 1, 0, ChargeLegalStatus::Final { judicial_review_pending: true });
    let output = usage_charge(&context, &input, &receipt, &rounding()).unwrap();
    assert_eq!(output.check_earned_revenue().unwrap_err().code(), Some("FPLINE-REF-222"));
    let with_exposure = change(&input, |s| s.review_exposure = Some(ClaimId::parse("clm_refund_exposure").unwrap()));
    usage_charge(&context, &with_exposure, &receipt, &rounding()).unwrap().check_earned_revenue().unwrap();
}

#[test]
fn bare_wrong_world_future_or_wrong_support_exposure_is_insufficient() {
    let context = context(); let receipt = receipt(&context, "clm_receipts", 1);
    let input = rate(&context, ChargeRateKind::Usage, 1, 0, ChargeLegalStatus::EffectiveSubjectToRefund);
    for mutation in 0..5 {
        let changed = change(&input, |s| {
            if mutation == 0 { s.exposure_witnesses.clear(); }
            else { let witness = s.exposure_witnesses.values_mut().next().unwrap();
                match mutation {
                    1 => witness.world = WorldId::parse("shp.other").unwrap(),
                    2 => witness.available = AvailabilityTime::at(at("2029-01-01")),
                    3 => witness.support = span("2027-03-01", "2027-03-31"),
                    _ => witness.cut = cut("2028-10-01", 101),
                }
            }
        });
        assert_eq!(usage_charge(&context, &changed, &receipt, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
    }
}

#[test]
fn invalidated_witness_conflict_and_foreign_cut_fail_before_arithmetic() {
    let context = context(); let receipt = receipt(&context, "clm_receipts", 1);
    let input = rate(&context, ChargeRateKind::Usage, 1, 0, ChargeLegalStatus::Final { judicial_review_pending: false });
    let invalid = change(&input, |s| s.witness.state = LegalWitnessState::Invalidated);
    let error = usage_charge(&context, &invalid, &receipt, &rounding()).unwrap_err();
    assert_eq!(error.code(), Some("FPLINE-REF-561")); assert_eq!(error.exit_code(), 6);
    let conflict = change(&input, |s| s.witness.state = LegalWitnessState::Conflicted);
    assert_eq!(usage_charge(&context, &conflict, &receipt, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
    let foreign = change(&input, |s| s.witness.cut = cut("2028-10-01", 99));
    assert_eq!(usage_charge(&context, &foreign, &receipt, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
}

#[test]
fn effective_time_and_known_time_are_independent_and_old_answers_remain_stable() {
    let early = ChargeContext::new(world(), span("2027-09-01", "2027-09-02"), cut("2027-10-01", 10), context().basis().clone()).unwrap();
    let late = ChargeContext::new(world(), early.effective(), cut("2028-09-01", 30), early.basis().clone()).unwrap();
    let old_rate = rate(&early, ChargeRateKind::Usage, 46, 2, ChargeLegalStatus::EffectiveSubjectToRefund);
    let v1 = receipt(&early, "clm_receipts", 500_000);
    let old_answer = usage_charge(&early, &old_rate, &v1, &rounding()).unwrap();
    let new_rate = rate(&late, ChargeRateKind::Usage, 43, 2, ChargeLegalStatus::Final { judicial_review_pending: false });
    let new_rate = change(&new_rate, |s| {
        let issued = at("2028-07-31"); s.act.at = issued; s.admitted_sequence = 20;
        s.time = LegalTime::new(SupportedTime::at(issued), late.effective(), AvailabilityTime::at(issued),
            TimeEvidence::new(TimeSource::Filing, issued, Some(0)).unwrap());
    });
    let new_answer = usage_charge(&late, &new_rate, &receipt(&late, "clm_receipts", 500_000), &rounding()).unwrap();
    assert_eq!(money(&old_answer).minor(), 23_000_000); assert_eq!(money(&new_answer).minor(), 21_500_000);
    let forged_early_lookup = change(&new_rate, |s| s.witness.cut = early.known().clone());
    assert_eq!(usage_charge(&early, &forged_early_lookup, &v1, &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
    assert_eq!(usage_charge(&early, &old_rate, &v1, &rounding()).unwrap(), old_answer);
    let wrong_effective = change(&new_rate, |s| s.time = LegalTime::new(s.time.act_time(),
        span("2028-08-01", "2028-09-01"), s.time.publication_time(), s.time.record_time()));
    assert_eq!(usage_charge(&late, &wrong_effective, &receipt(&late, "clm_receipts", 500_000), &rounding()).unwrap_err().code(), Some("FPLINE-REF-222"));
}

#[test]
fn quantity_role_governing_basis_world_and_civil_day_boundaries_cannot_be_substituted() {
    let context = context(); let measured = receipt(&context, "clm_receipts", 500_000);
    let input = rate(&context, ChargeRateKind::Usage, 1, 2, ChargeLegalStatus::Final { judicial_review_pending: false });
    assert!(reservation_charge(&context, &input, &mdq(&context), &period(&context), &rounding()).is_err());
    assert!(usage_charge(&context, &mdq(&context), &measured, &rounding()).is_err());
    let foreign = change(&input, |s| s.act.world = WorldId::parse("shp.other").unwrap());
    assert!(usage_charge(&context, &foreign, &measured, &rounding()).is_err());
    let wrong_law = change(&input, |s| s.basis = PropositionBasis::BestEstimate);
    assert!(usage_charge(&context, &wrong_law, &measured, &rounding()).is_err());
    let different_basis = change(&input, |s| s.operand = LegalChargeOperand::Rate {
        kind: ChargeRateKind::Usage, price: Price::new(Ccy::Usd, 1, 2,
            fpline_units::KindAndBasis { kind: "energy", basis: BasisId::parse("SI").unwrap() }).unwrap() });
    assert_eq!(usage_charge(&context, &different_basis, &measured, &rounding()).unwrap_err().code(), Some("FPLINE-REF-182"));
    let off_midnight = ChargeContext::new(world(), TimeInterval::new(at("2027-03-01").checked_add_seconds(1).unwrap(), at("2027-04-01")).unwrap(),
        context.known().clone(), context.basis().clone()).unwrap();
    let rate = rate(&off_midnight, ChargeRateKind::ReservationPerCivilDay, 40, 2, ChargeLegalStatus::Final { judicial_review_pending: false });
    assert!(reservation_charge(&off_midnight, &rate, &mdq(&off_midnight), &period(&off_midnight), &rounding()).is_err());
}

#[test]
fn reservation_period_dates_rule_and_source_are_required_and_retained() {
    let context = context();
    let rate = rate(&context, ChargeRateKind::ReservationPerCivilDay, 40, 2, ChargeLegalStatus::Final { judicial_review_pending: false });
    let correct = period(&context);
    for wrong in [
        AccountingPeriod::new(d("2027-03-01"), d("2027-03-31"), correct.rule().clone(), digest(15)).unwrap(),
        AccountingPeriod::new(correct.from(), correct.to_exclusive(), RuleId::parse("RULE-OTHER").unwrap(), digest(15)).unwrap(),
        AccountingPeriod::new(correct.from(), correct.to_exclusive(), correct.rule().clone(), digest(0)).unwrap(),
    ] {
        assert!(reservation_charge(&context, &rate, &mdq(&context), &wrong, &rounding()).is_err());
    }
}

fn reservation_segment(id: &str, context: &ChargeContext, interval: TimeInterval,
    rate_mantissa: i128, rate_scale: u8, capacity: i128) -> ReservationChargeSegment {
    let local = ChargeContext::new(context.world().clone(), interval,
        context.known().clone(), context.basis().clone()).unwrap();
    let status = ChargeLegalStatus::Final { judicial_review_pending: false };
    let rate = legal(&format!("lf_schedule_rate_{id}"), &local,
        LegalChargeOperand::Rate { kind: ChargeRateKind::ReservationPerCivilDay,
            price: price(rate_mantissa, rate_scale) }, status);
    let mdq = legal(&format!("lf_schedule_mdq_{id}"), &local,
        LegalChargeOperand::Mdq { quantity_per_civil_day: quantity(capacity, 0) }, status);
    ReservationChargeSegment::from_admitted(interval, rate, mdq)
}

#[test]
fn reservation_schedule_prices_actual_rate_and_mdq_changes() {
    let context = context();
    let old = reservation_segment("old", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    let new = reservation_segment("new", &context, span("2027-03-16", "2027-04-01"), 2, 1, 20);
    let result = reservation_charge_schedule(&context, &[old.clone(), new.clone()], &period(&context), &rounding()).unwrap();
    // Fifteen days at $0.10 * 10 Dth, then sixteen at $0.20 * 20 Dth.
    assert_eq!(result.exact(), Rational::from_integer(79));
    assert_eq!(money(&result).minor(), 7_900);
    assert_eq!(result.reservation_segments(), &[old.clone(), new.clone()]);
    assert_eq!(result.accounting_period(), Some(&period(&context)));
    assert!(result.measurement().is_none());
    assert_eq!(result, reservation_charge_schedule(&context, &[new, old], &period(&context), &rounding()).unwrap());
}

#[test]
fn reservation_schedule_rounds_only_once_after_exact_segment_sum() {
    let original = context();
    let context = ChargeContext::new(original.world().clone(), span("2027-03-01", "2027-03-03"),
        original.known().clone(), original.basis().clone()).unwrap();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-02"), 4, 3, 1);
    let second = reservation_segment("second", &context, span("2027-03-02", "2027-03-03"), 4, 3, 1);
    let result = reservation_charge_schedule(&context, &[first.clone(), second.clone()], &period(&context), &rounding()).unwrap();
    assert_eq!(result.exact(), Rational::new(8, 1000).unwrap());
    assert_eq!(money(&result).minor(), 1);
    for segment in [first, second] {
        let local = ChargeContext::new(context.world().clone(), segment.interval(),
            context.known().clone(), context.basis().clone()).unwrap();
        let individually = reservation_charge(&local, segment.rate(), segment.mdq(), &period(&local), &rounding()).unwrap();
        assert_eq!(money(&individually).minor(), 0);
    }
}

#[test]
fn reservation_schedule_requires_exact_complete_nonoverlapping_coverage() {
    let context = context();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    for intervals in [
        vec![span("2027-03-17", "2027-04-01")], // gap
        vec![span("2027-03-15", "2027-04-01")], // overlap
        vec![span("2027-03-16", "2027-03-31")], // missing last day
        vec![span("2027-03-16", "2027-04-02")], // outside period
        vec![span("2027-03-01", "2027-03-16"), span("2027-03-16", "2027-04-01")], // duplicate
    ] {
        let mut schedule = vec![first.clone()];
        for (i, interval) in intervals.into_iter().enumerate() {
            schedule.push(reservation_segment(&format!("invalid{i}"), &context, interval, 1, 1, 10));
        }
        assert_eq!(reservation_charge_schedule(&context, &schedule, &period(&context), &rounding())
            .unwrap_err().code(), Some("FPLINE-REF-222"));
    }
}

#[test]
fn reservation_schedule_refuses_intraday_proration() {
    let context = context();
    let midday = at("2027-03-16").checked_add_seconds(43_200).unwrap();
    let first = reservation_segment("first", &context,
        TimeInterval::new(context.effective().start(), midday).unwrap(), 1, 1, 10);
    let second = reservation_segment("second", &context,
        TimeInterval::new(midday, context.effective().end()).unwrap(), 2, 1, 10);
    assert!(matches!(reservation_charge_schedule(&context, &[first, second], &period(&context), &rounding()),
        Err(ChargeError::InputMismatch(_))));
}

#[test]
fn reservation_schedule_rechecks_every_status_cut_and_effective_span() {
    let context = context();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    let second = reservation_segment("second", &context, span("2027-03-16", "2027-04-01"), 2, 1, 10);
    for mutation in 0..4 {
        let changed = change(second.rate(), |s| match mutation {
            0 => s.witness.status = ChargeLegalStatus::Suspended,
            1 => s.witness.cut = cut("2028-10-01", 99),
            2 => s.admitted_sequence = 101,
            _ => s.time = LegalTime::new(s.time.act_time(), span("2027-03-17", "2027-04-01"),
                s.time.publication_time(), s.time.record_time()),
        });
        let bad = ReservationChargeSegment::from_admitted(second.interval(), changed, second.mdq().clone());
        assert_eq!(reservation_charge_schedule(&context, &[first.clone(), bad], &period(&context), &rounding())
            .unwrap_err().code(), Some("FPLINE-REF-222"));
    }
}

#[test]
fn reservation_schedule_invalidation_precedes_arithmetic_and_partition_errors() {
    let context = context();
    let huge = reservation_segment("huge", &context, span("2027-03-01", "2027-03-16"), i128::MAX, 0, i128::MAX);
    let later = reservation_segment("later", &context, span("2027-03-17", "2027-04-01"), 1, 0, 1);
    let invalid = change(later.rate(), |s| s.witness.state = LegalWitnessState::Invalidated);
    let invalid = ReservationChargeSegment::from_admitted(later.interval(), invalid, later.mdq().clone());
    for segments in [vec![huge.clone(), invalid.clone()], vec![invalid, huge]] {
        assert_eq!(reservation_charge_schedule(&context, &segments, &period(&context), &rounding())
            .unwrap_err(), ChargeError::InvalidatedWitness);
    }
}

#[test]
fn reservation_schedule_does_not_sum_currencies_or_conflicting_legal_identities() {
    let context = context();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    let second = reservation_segment("second", &context, span("2027-03-16", "2027-04-01"), 2, 1, 10);
    let cad = change(second.rate(), |s| s.operand = LegalChargeOperand::Rate {
        kind: ChargeRateKind::ReservationPerCivilDay,
        price: Price::new(Ccy::Cad, 2, 1, quantity(1, 0).kind_and_basis()).unwrap(),
    });
    let cad = ReservationChargeSegment::from_admitted(second.interval(), cad, second.mdq().clone());
    assert_eq!(reservation_charge_schedule(&context, &[first.clone(), cad], &period(&context), &rounding())
        .unwrap_err().code(), Some("FPLINE-REF-182"));
    let reused = change(second.rate(), |s| {
        s.fact = first.rate().spec().fact.clone();
        s.witness.fact = s.fact.clone();
    });
    let reused = ReservationChargeSegment::from_admitted(second.interval(), reused, second.mdq().clone());
    assert_eq!(reservation_charge_schedule(&context, &[first, reused], &period(&context), &rounding())
        .unwrap_err().code(), Some("FPLINE-REF-222"));
}

#[test]
fn reservation_schedule_retains_conditions_exposure_and_operand_bindings() {
    let context = context();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    let local = ChargeContext::new(context.world().clone(), first.interval(),
        context.known().clone(), context.basis().clone()).unwrap();
    let conditional = legal("lf_conditional", &local, first.rate().spec().operand.clone(), ChargeLegalStatus::EffectiveSubjectToRefund);
    let conditional = change(&conditional, |s| { s.restrictions.insert(scope("special-condition")); });
    let first = ReservationChargeSegment::from_admitted(first.interval(), conditional.clone(), first.mdq().clone());
    let second = reservation_segment("second", &context, span("2027-03-16", "2027-04-01"), 2, 1, 10);
    let output = reservation_charge_schedule(&context, &[first, second], &period(&context), &rounding()).unwrap();
    assert_eq!(output.refund_conditions(), &conditional.spec().refund_conditions);
    assert!(output.restrictions().contains(&scope("special-condition")));
    assert!(output.exposures().contains(&ClaimId::parse("clm_refund_exposure").unwrap()));
    assert_eq!(output.reservation_segments()[0].rate(), &conditional);
    assert_eq!(output.inputs().len(), 4);
    output.check_earned_revenue().unwrap();
}

#[test]
fn reservation_schedule_rejects_same_basis_id_with_different_registry_row() {
    let context = context();
    let first = reservation_segment("first", &context, span("2027-03-01", "2027-03-16"), 1, 1, 10);
    let second = reservation_segment("second", &context, span("2027-03-16", "2027-04-01"), 2, 1, 10);
    let id = BasisId::parse("BTU-IT").unwrap();
    let different = BasisRow::new(id.clone(), Unit::Mmbtu,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() }, source(99)).unwrap();
    let rebound = ExactQty::<EnergyKind>::new(10, 0, 0, 0, id, &Registry::new([different], []).unwrap()).unwrap();
    assert_eq!(rebound.kind_and_basis(), quantity(10, 0).kind_and_basis());
    assert_ne!(rebound.basis_row(), quantity(10, 0).basis_row());
    let mdq = change(second.mdq(), |s| s.operand = LegalChargeOperand::Mdq { quantity_per_civil_day: rebound });
    let second = ReservationChargeSegment::from_admitted(second.interval(), second.rate().clone(), mdq);
    assert_eq!(reservation_charge_schedule(&context, &[first, second], &period(&context), &rounding())
        .unwrap_err().code(), Some("FPLINE-REF-182"));
}

#[test]
fn reservation_schedule_single_span_preserves_existing_calculation() {
    let context = context();
    let segment = reservation_segment("whole", &context, context.effective(), 40, 2, 500_000);
    let single = reservation_charge(&context, segment.rate(), segment.mdq(), &period(&context), &rounding()).unwrap();
    let scheduled = reservation_charge_schedule(&context, &[segment], &period(&context), &rounding()).unwrap();
    assert_eq!(single.exact(), scheduled.exact());
    assert_eq!(single.amount(), scheduled.amount());
    assert_eq!(single.rounding_witness(), scheduled.rounding_witness());
    assert_eq!(single.inputs(), scheduled.inputs());
}

#[test]
fn reservation_schedule_empty_and_excessive_partitions_refuse() {
    let context = context();
    assert!(matches!(reservation_charge_schedule(&context, &[], &period(&context), &rounding()), Err(ChargeError::Invalid(_))));
    let segment = reservation_segment("whole", &context, context.effective(), 1, 0, 1);
    let oversized = vec![segment; MAX_RESERVATION_SEGMENTS + 1];
    assert!(matches!(reservation_charge_schedule(&context, &oversized, &period(&context), &rounding()), Err(ChargeError::Invalid(_))));
}

fn refund_request(start: &str, last_collection: &str, payment: &str) -> SyntheticRefundRequest {
    let start = d(start); let end = d(last_collection); let payment = d(payment); let cut = cut("2029-01-01", 100);
    let mut collections = Vec::new();
    for offset in 0..=end.unix_days() - start.unix_days() {
        let day = start.checked_add_days(offset).unwrap();
        let support = TimeInterval::new(Instant::from_utc(day, 0, 0, 0).unwrap(), Instant::from_utc(day.checked_add_days(1).unwrap(), 0, 0, 0).unwrap()).unwrap();
        let receipts = AdmittedReceipt::from_admitted(ClaimId::parse(&format!("clm_determinant_{offset}")).unwrap(), digest(7), world(), cut.clone(), support, quantity(500_000, 0)).unwrap();
        collections.push(RefundCollection::new(day, receipts, price(46, 2), price(43, 2), RefundRateBasis {
            collected_fact: fact("lf_collected_rate"), collected_source: digest(8), scenario_claim: ClaimId::parse("clm_scenario_final_rate").unwrap(),
            scenario_source: digest(9), world: world(), cut: cut.clone(),
        }).unwrap());
    }
    let mut quarterly_rates = Vec::new();
    let first = (start.year() * 4) + i32::from((start.month() - 1) / 3);
    let last = (payment.year() * 4) + i32::from((payment.month() - 1) / 3);
    for q in first..=last {
        quarterly_rates.push(QuarterRate::from_admitted(q / 4, (q % 4 + 1) as u8, Rational::new(7, 100).unwrap(), source(10),
            AvailabilityTime::at(at("2027-01-01")), 1).unwrap());
    }
    SyntheticRefundRequest { world: world(), cut, collection_start: start, collection_end_inclusive: end,
        scenario_payment_day: payment, collections, quarterly_rates, rounding: rounding() }
}

#[test]
fn refund_8a_rounds_once_and_includes_payment_day_uncompounded_interest() {
    let request = refund_request("2027-08-01", "2028-07-31", "2028-09-29");
    let result = synthetic_refund(&request).unwrap();
    assert_eq!(request.collections.len(), 366);
    assert_eq!(result.principal(), Rational::from_integer(5_490_000));
    assert_eq!(result.rounded_refund().minor(), 575_144_117);
    assert_eq!(result.exact_interest().unwrap().round_scaled(2, RoundingMode::HalfEven).unwrap().value, 26_144_117);
    assert_eq!(result.compounded_balance().round_scaled(2, RoundingMode::HalfEven).unwrap().value, 565_410_312);
    assert_ne!(result.rounded_refund().minor(), 575_144_125, "daily cent rounding is not the law");
    assert!(result.uncapitalized_interest().is_positive());
    assert_eq!(result.quarter_closes().iter().map(|q| q.closing_balance.round_scaled(2, RoundingMode::HalfEven).unwrap().value).collect::<Vec<_>>(),
        [92_043_986, 232_898_653, 374_667_405, 518_910_312]);
    result.verify(&request).unwrap();
    let mut reordered = request.clone(); reordered.collections.reverse(); reordered.quarterly_rates.reverse();
    assert_eq!(synthetic_refund(&reordered).unwrap(), result); result.verify(&reordered).unwrap();
}

#[test]
fn refund_receipt_is_bound_to_all_operands_and_rounding_law() {
    let request = refund_request("2028-03-30", "2028-03-31", "2028-04-02");
    let result = synthetic_refund(&request).unwrap();
    let mut changed = request.clone(); changed.scenario_payment_day = d("2028-04-01");
    assert!(result.verify(&changed).is_err());
    let mut changed = request.clone(); changed.rounding = RoundingRule::new(RuleId::parse("ROUND-OTHER").unwrap(), RoundingMode::HalfEven, source(11)).unwrap();
    assert!(result.verify(&changed).is_err());
    let mut changed = request.clone(); changed.quarterly_rates[1] = QuarterRate::from_admitted(2028, 2, Rational::new(8, 100).unwrap(), source(10), AvailabilityTime::at(at("2027-01-01")), 1).unwrap();
    assert!(result.verify(&changed).is_err());
}

#[test]
fn same_day_payment_accrues_and_leap_day_uses_the_explicit_synthetic_365() {
    let request = refund_request("2028-02-29", "2028-02-29", "2028-02-29");
    let result = synthetic_refund(&request).unwrap();
    let expected = Rational::from_integer(15_000).checked_add(Rational::new(1_050, 365).unwrap()).unwrap();
    assert_eq!(result.exact_refund(), expected);
    assert_ne!(result.exact_interest().unwrap(), Rational::new(1_050, 366).unwrap());
    let quarter_end = synthetic_refund(&refund_request("2028-03-31", "2028-03-31", "2028-03-31")).unwrap();
    assert_eq!(quarter_end.uncapitalized_interest(), Rational::ZERO);
    assert_eq!(quarter_end.compounded_balance(), expected);
}

#[test]
fn refund_refuses_gaps_duplicates_foreknowledge_mixed_currency_and_wrong_world() {
    let request = refund_request("2028-03-30", "2028-03-31", "2028-04-02");
    let mut missing = request.clone(); missing.collections.pop(); assert!(synthetic_refund(&missing).is_err());
    let mut duplicate = request.clone(); duplicate.collections.push(duplicate.collections[0].clone()); assert!(synthetic_refund(&duplicate).is_err());
    let mut missing_rate = request.clone(); missing_rate.quarterly_rates.pop(); assert!(synthetic_refund(&missing_rate).is_err());
    let mut duplicate_rate = request.clone(); duplicate_rate.quarterly_rates.push(duplicate_rate.quarterly_rates[0].clone()); assert!(synthetic_refund(&duplicate_rate).is_err());
    let mut future = request.clone(); future.quarterly_rates[0] = QuarterRate::from_admitted(2028, 1, Rational::new(7, 100).unwrap(), source(10),
        AvailabilityTime::at(at("2029-01-02")), 1).unwrap(); assert!(synthetic_refund(&future).is_err());
    let mut wrong_world = request.clone(); wrong_world.world = WorldId::parse("shp.other").unwrap(); assert!(synthetic_refund(&wrong_world).is_err());
    let mut currency = request.clone(); let original = &currency.collections[0];
    let per = quantity(1, 0).kind_and_basis();
    currency.collections[0] = RefundCollection::new(original.day(), original.receipts().clone(), Price::new(Ccy::Cad, 46, 2, per.clone()).unwrap(),
        Price::new(Ccy::Cad, 43, 2, per).unwrap(), original.rate_basis().clone()).unwrap();
    assert_eq!(synthetic_refund(&currency).unwrap_err().code(), Some("FPLINE-REF-182"));
}

fn prerequisites(request: &SyntheticRefundRequest) -> RefundProductionPrerequisites {
    let order = fact("lf_refund_order"); let convention = scope("order-day-count"); let calendar = scope("order-calendar");
    let domain = TimeInterval::new(Instant::from_utc(request.collection_start, 0, 0, 0).unwrap(),
        Instant::from_utc(request.scenario_payment_day.checked_add_days(1).unwrap(), 0, 0, 0).unwrap()).unwrap();
    let evidence = |role, byte, reviewer: &str| RefundQualificationEvidence {
        source: source(byte), role, reviewed_by: scope(reviewer), qualification_receipt: digest(byte + 10),
        world: request.world.clone(), order: order.clone(), convention: convention.clone(), calendar: calendar.clone(), domain,
        cut: request.cut.clone(), available: AvailabilityTime::at(at("2028-01-01")), admitted_sequence: 1,
    };
    RefundProductionPrerequisites { dated_governing_order: Some(evidence(RefundQualificationRole::GoverningOrder, 41, "order-reviewer")),
        qualified_calendar: Some(evidence(RefundQualificationRole::Calendar, 42, "calendar-reviewer")),
        independent_oracle: Some(evidence(RefundQualificationRole::IndependentOracle, 43, "independent-reviewer")), order, convention, calendar }
}

#[test]
fn production_prerequisites_are_independent_and_synthetic_amount_never_becomes_payment() {
    let request = refund_request("2028-03-31", "2028-03-31", "2028-04-01");
    let exposure = synthetic_refund(&request).unwrap();
    let ready_evidence = prerequisites(&request);
    let assessment = assess_refund_exposure(exposure.clone(), ready_evidence.clone()).unwrap();
    assert_eq!(assessment.unresolved(), &BTreeSet::from([RefundUnresolved::SyntheticConvention]));
    for reason in [RefundUnresolved::DatedGoverningOrder, RefundUnresolved::QualifiedCalendar, RefundUnresolved::IndependentOracle] {
        let mut missing = ready_evidence.clone();
        match reason {
            RefundUnresolved::DatedGoverningOrder => missing.dated_governing_order = None,
            RefundUnresolved::QualifiedCalendar => missing.qualified_calendar = None,
            RefundUnresolved::IndependentOracle => missing.independent_oracle = None,
            _ => unreachable!(),
        }
        let assessment = assess_refund_exposure(exposure.clone(), missing).unwrap();
        assert_eq!(assessment.unresolved(), &BTreeSet::from([RefundUnresolved::SyntheticConvention, reason]));
        assert_eq!(assessment.exposure(), &exposure);
    }
}

#[test]
fn one_receipt_claim_cannot_supply_two_refund_days() {
    let mut request = refund_request("2028-03-30", "2028-03-31", "2028-04-01");
    let honest = synthetic_refund(&request).unwrap();
    // Day two keeps its own exact civil-day support, quantity and rate basis but
    // reuses day one's receipt Claim identity.
    let reused = request.collections[0].receipts().claim().clone();
    let day = request.collections[1].day();
    let support = request.collections[1].receipts().support();
    let known = request.collections[1].receipts().cut().clone();
    let basis = request.collections[1].rate_basis().clone();
    let receipts = AdmittedReceipt::from_admitted(reused, digest(7), world(), known, support, quantity(500_000, 0)).unwrap();
    request.collections[1] = RefundCollection::new(day, receipts, price(46, 2), price(43, 2), basis).unwrap();
    assert!(matches!(synthetic_refund(&request), Err(ChargeError::InputMismatch(_))));
    assert_ne!(honest.exact_refund(), Rational::ZERO);
}

#[test]
fn production_proofs_bind_role_source_order_calendar_domain_world_and_known_cut() {
    let request = refund_request("2028-03-31", "2028-03-31", "2028-04-01");
    let exposure = synthetic_refund(&request).unwrap();
    for mutation in 0..10 {
        let mut proofs = prerequisites(&request); let oracle = proofs.independent_oracle.as_mut().unwrap();
        match mutation {
            0 => oracle.role = RefundQualificationRole::GoverningOrder,
            1 => oracle.order = fact("lf_other_order"),
            2 => oracle.calendar = scope("another-calendar"),
            3 => oracle.domain = span("2028-03-31", "2028-04-01"),
            4 => oracle.world = WorldId::parse("shp.other").unwrap(),
            5 => oracle.cut = cut("2029-01-01", 101),
            6 => oracle.available = AvailabilityTime::at(at("2029-01-02")),
            7 => oracle.reviewed_by = scope("order-reviewer"),
            8 => oracle.source = source(41),
            // Sequence 0 is never an admission; the usage bridge refuses it too.
            _ => oracle.admitted_sequence = 0,
        }
        assert!(assess_refund_exposure(exposure.clone(), proofs).unwrap().unresolved().contains(&RefundUnresolved::IndependentOracle));
    }
}

#[test]
fn later_qualification_does_not_rewrite_earlier_refund_assessment() {
    let early_request = refund_request("2028-03-31", "2028-03-31", "2028-04-01");
    let exposure = synthetic_refund(&early_request).unwrap();
    let mut proofs = prerequisites(&early_request);
    proofs.independent_oracle.as_mut().unwrap().available = AvailabilityTime::at(at("2029-02-01"));
    let earlier = assess_refund_exposure(exposure.clone(), proofs.clone()).unwrap();
    assert!(earlier.unresolved().contains(&RefundUnresolved::IndependentOracle));
    let mut later_request = early_request.clone(); later_request.cut = cut("2029-03-01", 200);
    // Re-admit the identical source values at the later cut explicitly; an old
    // request cannot acquire later evidence merely by changing its timestamp.
    later_request.collections = early_request.collections.iter().map(|flow| {
        let old = flow.receipts();
        let admitted = AdmittedReceipt::from_admitted(old.claim().clone(), old.source(), world(), later_request.cut.clone(),
            TimeInterval::new(Instant::from_utc(flow.day(), 0, 0, 0).unwrap(), Instant::from_utc(flow.day().checked_add_days(1).unwrap(), 0, 0, 0).unwrap()).unwrap(), old.quantity().clone()).unwrap();
        let mut basis = flow.rate_basis().clone(); basis.cut = later_request.cut.clone();
        RefundCollection::new(flow.day(), admitted, flow.collected_rate().clone(), flow.scenario_final_rate().clone(), basis).unwrap()
    }).collect();
    for evidence in [&mut proofs.dated_governing_order, &mut proofs.qualified_calendar, &mut proofs.independent_oracle] {
        evidence.as_mut().unwrap().cut = later_request.cut.clone();
    }
    let later = assess_refund_exposure(synthetic_refund(&later_request).unwrap(), proofs).unwrap();
    assert!(!later.unresolved().contains(&RefundUnresolved::IndependentOracle));
    assert!(earlier.unresolved().contains(&RefundUnresolved::IndependentOracle));
    assert_eq!(earlier.exposure().rounded_refund(), later.exposure().rounded_refund());
}

