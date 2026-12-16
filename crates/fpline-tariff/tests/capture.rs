mod movement_common;
use fpline_claim::*;
use fpline_money::Rational as Q;
use fpline_tariff::capture::*;
use movement_common::*;

fn q(amount: i128) -> Q {
    Q::from_integer(amount)
}

#[test]
fn complete_amended_year_allocates_only_period_matched_savings() {
    let boundary = due().checked_add_seconds(30 * DAY).unwrap();
    let early = interval(due(), boundary);
    let late = interval(boundary, period().end());
    let versions = [early, late]
        .into_iter()
        .enumerate()
        .map(|(index, effective)| {
            legal_version(
                "tariff",
                (
                    LegalKind::TariffRecord,
                    Issuer::Transporter(scope("C001060")),
                ),
                LegalPayload::clause(format!("synthetic/clause/{index}"), source()).unwrap(),
                effective,
                LegalStatus::Final {
                    judicial_review_pending: false,
                },
                RightsManifest::default(),
                index as u64 + 1,
            )
        })
        .collect();
    let history = LegalHistory::from_admitted(versions).unwrap();
    let selection = visible(
        history
            .project_interval(&world(), period(), &cut(), &reader(true, &[]).context())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(selection.segments().len(), 2);
    let specs = |second| {
        let mut late = spec(second, &selection);
        late.fact = selection.segments()[1].view().id();
        vec![spec(Rule::FixedRetention, &selection), late]
    };
    for mutation in 0..4 {
        let mut invalid = specs(Rule::Tracker);
        match mutation {
            0 => invalid.truncate(1),
            1 => invalid.reverse(),
            2 => invalid[1].term = scope("other"),
            _ => invalid[1].mapping = SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
        }
        assert_eq!(
            CaptureSchedule::from_selection(invalid, &selection),
            Err(Error::InsufficientStatus)
        );
    }
    let schedule = |rule| CaptureSchedule::from_selection(specs(rule), &selection).unwrap();
    let mixed = schedule(Rule::Tracker);
    assert_eq!(mixed, schedule(Rule::Tracker));
    assert_ne!(mixed.periods()[0].id(), mixed.periods()[1].id());
    let energy = |n| Benefit {
        unit: Unit::Dth,
        amount: q(n),
    };
    let term = || scope("fuel");
    let mut objective = Objective::default();
    let amounts = [(early, energy(50)), (late, energy(-9))];
    assert_eq!(
        objective.record(term(), energy(41), Some(&mixed.periods()[0]), false),
        Err(Error::MissingCapture)
    );
    assert_eq!(
        objective.record_schedule(term(), &mixed, &[(period(), energy(41))], false),
        Err(Error::MissingCapture)
    );
    assert_eq!(
        objective.record_schedule(term(), &mixed, &[amounts[1], amounts[0]], false),
        Err(Error::Incompatible)
    );
    assert_eq!(
        objective.record_schedule(term(), &mixed, &amounts, true),
        Err(Error::MissingCapture)
    );
    assert_eq!(
        objective.totals(Unit::Dth).unwrap().total().unwrap(),
        Q::ZERO
    );
    for _ in 0..2 {
        let result = objective
            .record_schedule(term(), &mixed, &amounts, false)
            .unwrap();
        assert_eq!(
            (result.owner, result.holder, result.total().unwrap()),
            (q(50), q(-9), q(41))
        );
        assert_eq!(objective.totals(Unit::Dth).unwrap(), result);
    }
    let mut fixed = Objective::default();
    let both = schedule(Rule::FixedRetention);
    assert_eq!(
        fixed
            .record_schedule(term(), &both, &amounts, true)
            .unwrap()
            .owner,
        q(41)
    );
    assert_eq!(
        fixed.record_schedule(
            term(),
            &both,
            &[(early, energy(40)), (late, energy(1))],
            true
        ),
        Err(Error::Edit)
    );
    assert_eq!(fixed.totals(Unit::Dth).unwrap().owner, q(41));
}

fn selected(status: LegalStatus) -> LegalIntervalSelection {
    legal_selection(
        "tariff",
        (
            LegalKind::TariffRecord,
            Issuer::Transporter(scope("C001060")),
        ),
        LegalPayload::clause("synthetic/clause".into(), source()).unwrap(),
        (period(), period()),
        status,
        RightsManifest::default(),
        &reader(true, &[]),
    )
}
fn spec(rule: Rule, selected: &LegalIntervalSelection) -> Interpretation {
    Interpretation {
        term: scope("fuel"),
        rule,
        fact: selected.segments()[0].view().id(),
        instrument: scope("tariff"),
        source: source(),
        span: source(),
        mapping: source(),
    }
}
fn claim(rule: Rule) -> CaptureAttribution {
    let selected = selected(LegalStatus::Final {
        judicial_review_pending: false,
    });
    CaptureAttribution::from_selection(spec(rule, &selected), &selected, None).unwrap()
}

#[test]
fn principal_and_holding_on_each_class_and_signed_draw() {
    let saving = Benefit::fixed_fuel(Q::new(1, 40).unwrap(), q(100_000), q(1800), q(-30)).unwrap();
    assert_eq!(saving.amount, q(730));
    for (rule, owner, holding, unit) in [
        (
            Rule::FixedRetention,
            true,
            "until_next_rate_case",
            Unit::Dth,
        ),
        (
            Rule::Tracker,
            false,
            "until_authorized_settlement",
            Unit::Dth,
        ),
        (Rule::CosEmbedded, true, "until_reset", Unit::UsdMinor),
        (Rule::ContractFixed, true, "contract_term", Unit::UsdMinor),
        (Rule::PassThrough, false, "none", Unit::CadMinor),
    ] {
        let cat = claim(rule);
        assert_eq!(cat.rule().holding(), holding);
        assert_eq!(cat, claim(rule));
        assert_eq!(
            cat.id(),
            format!("cat_{}", fpline_core::hash::hash(cat.body()))
        );
        assert_eq!(cat.decision_reference().cat_id, cat.id());
        for amount in [-630_000, -1, 0, 1, 730, 460_000, 604_000_000] {
            let benefit = Benefit {
                unit,
                amount: q(amount),
            };
            let result = Objective::default()
                .record(scope("fuel"), benefit, Some(&cat), false)
                .unwrap();
            assert_eq!(result.total().unwrap(), benefit.amount);
            assert_eq!(result.owner, if owner { benefit.amount } else { Q::ZERO });
            assert_eq!(result.holder, if owner { Q::ZERO } else { benefit.amount });
            assert_eq!(result.system, Q::ZERO);
        }
    }
    assert_eq!(Rule::Tracker.split(saving).unwrap().owner, Q::ZERO);
    assert_eq!(Rule::FixedRetention.split(saving).unwrap().owner, q(730));
    assert_eq!(Rule::CosEmbedded.split(saving), Err(Error::Incompatible));
    assert!(Benefit::fixed_fuel(q(2), q(1), q(1), Q::ZERO).is_err());
}

#[test]
fn tracker_principal_zero_even_when_timing_changes_sign() {
    let period = TrackerPeriod {
        opening_credit: q(10),
        recovery: q(90),
        eligible_cost: q(100),
        separately_settled: q(0),
    };
    assert_eq!(period.closing_credit().unwrap(), Q::ZERO);
    assert_eq!(
        TrackerPeriod {
            recovery: q(80),
            ..period
        }
        .closing_credit()
        .unwrap(),
        q(-10)
    );
    assert_eq!(
        TrackerPeriod {
            separately_settled: q(-10),
            recovery: q(80),
            ..period
        }
        .closing_credit(),
        Err(Error::Incompatible)
    );
    assert_eq!(
        TrackerPeriod {
            recovery: q(-10),
            ..period
        }
        .closing_credit()
        .unwrap(),
        q(-100)
    );
    let terms = TrackerCash {
        timing_now: q(9),
        interest_at_settlement: q(-10),
        deferred_credit: q(100),
        provisional_factor: Q::new(19, 20).unwrap(),
        settlement_factors: [q(1), Q::new(9, 10).unwrap(), Q::new(4, 5).unwrap()],
    };
    let cash = terms.provisional(&claim(Rule::Tracker)).unwrap();
    assert_eq!(cash.provisional_owner, Q::new(-1, 2).unwrap());
    assert_eq!(cash.provisional_liability, q(95));
    assert_eq!(cash.owner_effects, [q(-1), q(0), q(1)]);
    assert_eq!(cash.balance_liability, [q(100), q(90), q(80)]);
    assert!(!cash.stable_sign());
    assert_eq!(
        terms.provisional(&claim(Rule::FixedRetention)),
        Err(Error::MissingCapture)
    );
}

#[test]
fn contract_fixed_formula_draws_are_lab_only_and_conserve_the_same_surplus() {
    let draw = MarketDraw {
        basis_minor_per_unit: q(100),
        eligible_quantity: q(700_000),
        recourse_floor_minor: Some(q(75_000_000)),
        total_surplus: Benefit {
            unit: Unit::UsdMinor,
            amount: q(145_000_000),
        },
    };
    for (alpha, expected) in [
        (q(0), 0),
        (Q::new(1, 2).unwrap(), 35_000_000),
        (q(1), 70_000_000),
    ] {
        let formula = BasisFormula {
            alpha,
            threshold_minor_per_unit: Q::ZERO,
            cap_minor_per_unit: q(100),
        };
        let split = formula.illustrate(draw).unwrap();
        for unavailable in [None, Some(q(145_000_001))] {
            let error = formula
                .illustrate(MarketDraw {
                    recourse_floor_minor: unavailable,
                    ..draw
                })
                .unwrap_err();
            assert_eq!(error.refusal(), 704);
        }
        assert_eq!(split.owner, q(expected));
        assert_eq!(split.holder, q(145_000_000 - expected));
        for basis in -20..=250 {
            let split = formula
                .illustrate(MarketDraw {
                    basis_minor_per_unit: q(basis),
                    ..draw
                })
                .unwrap();
            assert_eq!(split.total().unwrap(), draw.total_surplus.amount);
            assert_eq!(
                split.owner,
                q((basis.max(0) * expected / 100).min(70_000_000))
            );
        }
    }
}

#[test]
fn no_cross_term_reuse_or_edit_and_no_owner_value_without_capture() {
    let mut objective = Objective::default();
    let benefit = Benefit {
        unit: Unit::UsdMinor,
        amount: q(10),
    };
    let cat = claim(Rule::ContractFixed);
    assert_eq!(
        objective.record(
            scope("fuel"),
            benefit,
            Some(&claim(Rule::PassThrough)),
            true
        ),
        Err(Error::MissingCapture)
    );
    assert_eq!(
        objective
            .record(scope("power"), benefit, None, true)
            .unwrap_err()
            .refusal(),
        286
    );
    assert_eq!(
        objective.record(scope("power"), benefit, Some(&cat), false),
        Err(Error::MissingCapture)
    );
    assert_eq!(
        objective
            .record(scope("power"), benefit, None, false)
            .unwrap()
            .system,
        q(10)
    );
    for _ in 0..2 {
        objective
            .record(scope("fuel"), benefit, Some(&cat), true)
            .unwrap();
    }
    assert_eq!(
        objective
            .record(
                scope("fuel"),
                Benefit {
                    amount: q(90),
                    ..benefit
                },
                Some(&cat),
                true
            )
            .unwrap_err()
            .refusal(),
        108
    );
    let totals = objective.totals(Unit::UsdMinor).unwrap();
    assert_eq!((totals.owner, totals.system), (q(10), q(10)));
    assert_eq!(
        objective.totals(Unit::Dth).unwrap().total().unwrap(),
        Q::ZERO
    );
    let filed = selected(LegalStatus::Filed);
    assert_eq!(
        CaptureAttribution::from_selection(spec(Rule::Tracker, &filed), &filed, None)
            .unwrap_err()
            .refusal(),
        222
    );
    let final_view = selected(LegalStatus::Final {
        judicial_review_pending: false,
    });
    assert_eq!(
        CaptureAttribution::from_selection(
            spec(Rule::Tracker, &final_view),
            &final_view,
            Some(&cat)
        ),
        Err(Error::Edit)
    );
    let mut bad = spec(Rule::Tracker, &final_view);
    bad.instrument = scope("different");
    assert_eq!(
        CaptureAttribution::from_selection(bad, &final_view, None),
        Err(Error::InsufficientStatus)
    );
}
