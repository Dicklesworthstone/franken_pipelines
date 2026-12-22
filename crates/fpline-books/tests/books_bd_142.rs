use fpline_books::{metrics::*, tax::*, *};
use fpline_claim::ScopeId;
use fpline_core::hash::hash;
use fpline_money::{Rational, UsdMoney};
use fpline_time::Month;

fn usd(n: i128) -> UsdMoney {
    UsdMoney::new(n)
}
fn id(v: &str) -> ScopeId {
    ScopeId::parse(v).unwrap()
}
fn month(m: u8) -> Month {
    Month::new(2024, m).unwrap()
}

#[test]
fn adit_remeasure_400m() {
    let r = remeasure(
        usd(40_000_000_000),
        usd(0),
        3500,
        2100,
        Amortization::Protected(vec![
            usd(10_000_000_000),
            usd(10_000_000_000),
            usd(20_000_000_000),
        ]),
    )
    .unwrap();
    assert_eq!(
        (r.old.minor(), r.revised.minor(), r.liability_254.minor()),
        (14_000_000_000, 8_400_000_000, 5_600_000_000)
    );
    assert_eq!(
        r.installments,
        [usd(1_400_000_000), usd(1_400_000_000), usd(2_800_000_000)]
    );
    assert_eq!(deferred(usd(-100), 2100).unwrap(), usd(-21));
}
#[test]
fn aram_schedule_exact() {
    for n in 2..=200 {
        let r = remeasure(
            usd(n),
            usd(0),
            3500,
            2100,
            Amortization::Protected(vec![usd(1); n as usize]),
        )
        .unwrap();
        assert_eq!(
            r.installments.iter().map(|v| v.minor()).sum::<i128>(),
            r.liability_254.minor()
        );
    }
    let r = remeasure(
        usd(2),
        usd(0),
        5000,
        0,
        Amortization::Protected(vec![usd(1), usd(1)]),
    )
    .unwrap();
    assert_eq!(r.installments, [usd(0), usd(1)]);
    for v in [vec![], vec![usd(1)], vec![usd(3)], vec![usd(-1), usd(3)]] {
        assert!(remeasure(usd(2), usd(0), 5000, 0, Amortization::Protected(v)).is_err());
    }
}
#[test]
fn unprotected_per_order() {
    let calc = |n| {
        remeasure(
            usd(100),
            usd(0),
            3500,
            2100,
            Amortization::Ordered {
                order: id("pol_order"),
                installments: vec![usd(3), usd(0), usd(n)],
            },
        )
    };
    assert_eq!(calc(11).unwrap().installments, [usd(3), usd(0), usd(11)]);
    assert!(calc(10).is_err());
    assert!(calc(12).is_err());
}

#[test]
fn tax_regime_switch() {
    let p = [
        (month(2), Regime::Corporate),
        (month(3), Regime::PassThroughNoAllowance),
        (
            month(4),
            Regime::PassThroughWithAddendum(id("pol_addendum")),
        ),
    ];
    assert!(cos_adit(month(1), &p, usd(5)).is_err());
    assert_eq!(cos_adit(month(2), &p, usd(5)).unwrap(), Some(usd(5)));
    assert_eq!(cos_adit(month(3), &p, usd(5)).unwrap(), None);
    assert_eq!(cos_adit(month(4), &p, usd(5)).unwrap(), Some(usd(5)));
}
fn drivers() -> Drivers {
    Drivers {
        returns: ReturnInputs {
            income: usd(1000),
            rate_base: usd(10000),
            equity_bps: 5000,
            debt_return: usd(250),
        },
        operating_income: usd(1000),
        depreciation_amortization: usd(200),
        adjustments: vec![(id("non_cash"), usd(50))],
        capex: vec![
            (
                Some(Project::ExistingService {
                    work_order: id("integrity"),
                }),
                usd(100),
            ),
            (
                Some(Project::IncrementalCapacity {
                    certificate: id("cert_1"),
                }),
                usd(200),
            ),
        ],
        cash_interest: usd(50),
        cash_taxes: usd(75),
        preferred_distributions: usd(10),
        distributions_to_nci: usd(15),
        dcf_items: vec![],
        declared: usd(500),
        debt: usd(6000),
        ltm_adjusted: usd(3000),
        ebit: usd(1000),
        tax_bps: 2000,
        average_invested: usd(8000),
    }
}
fn run(d: &Drivers, m: Metric, expected: Option<Rational>) -> Result<Value> {
    metric(m, VERSION, m.definition()?, d, expected)
}
#[test]
fn ror_vs_eer_ka_fa_08() {
    let d = drivers();
    for (id, (num, den)) in Metric::ALL.into_iter().zip([
        (1200, 1),
        (1250, 1),
        (1000, 1),
        (2, 1),
        (2, 1),
        (1, 10),
        (1, 10),
        (3, 20),
    ]) {
        let result = run(&d, id, None).unwrap();
        assert_eq!(
            result.for_basis(id).unwrap(),
            Rational::new(num, den).unwrap()
        );
    }
    assert_eq!(
        run(&d, Metric::ReturnOnRateBase, None)
            .unwrap()
            .for_basis(Metric::EarnedEquityReturn),
        Err(Error::MixedBasis)
    );
    let mut bad = drivers();
    bad.returns.equity_bps = 0;
    assert!(run(&bad, Metric::EarnedEquityReturn, None).is_err());
}
#[test]
fn metric_unnamed_definition_refused() {
    assert_eq!(
        metric(Metric::Ebitda, VERSION, "", &drivers(), None),
        Err(Error::UnnamedDefinition)
    );
    assert_eq!(
        metric(
            Metric::EarnedEquityReturn,
            VERSION,
            Metric::ReturnOnRateBase.definition().unwrap(),
            &drivers(),
            None
        ),
        Err(Error::UnnamedDefinition)
    );
}
#[test]
fn dcf_untagged_capex_521() {
    let mut d = drivers();
    d.capex[0].0 = None;
    assert_eq!(run(&d, Metric::Dcf, None).unwrap_err().code(), Some(521));
    assert!(run(&d, Metric::Ebitda, None).is_ok());
}
#[test]
fn maintenance_cost_is_deducted_once_and_returns_cannot_change_ebitda() {
    let mut d = drivers();
    d.returns.income = usd(800);
    let amount = |d: &Drivers, id: Metric| run(d, id, None).unwrap().for_basis(id).unwrap();
    assert_eq!(amount(&d, Metric::Ebitda), Rational::from_integer(1200));
    assert_eq!(
        amount(&d, Metric::ReturnOnRateBase),
        Rational::new(2, 25).unwrap()
    );
    for project in [
        Project::NewService {
            binding_agreement: id("contract"),
        },
        Project::Acquisition {
            transaction: id("merger"),
        },
        Project::IncrementalCapacity {
            certificate: id("certificate"),
        },
    ] {
        d.capex[1].0 = Some(project);
        assert_eq!(amount(&d, Metric::Dcf), Rational::from_integer(1000));
    }
    d.capex[1].0 = Some(Project::ExistingService {
        work_order: id("replacement"),
    });
    assert_eq!(amount(&d, Metric::Dcf), Rational::from_integer(800));
    d.capex[1].1 = usd(-1);
    assert!(run(&d, Metric::Coverage, None).is_err());
}

#[test]
fn metric_gap_520() {
    for id in [Metric::Dcf, Metric::Coverage] {
        let call = |reported| {
            financial_metric(
                id,
                VERSION,
                id.definition().unwrap(),
                &drivers(),
                Some(Rational::from_integer(reported)),
            )
        };
        assert!(call(1000).is_ok());
        assert_eq!(call(1001), Err(Error::MetricGap));
    }
    let mut duplicate = drivers();
    duplicate.adjustments.push((id("non_cash"), usd(-50)));
    assert_eq!(
        run(&duplicate, Metric::Adjusted, None),
        Err(Error::MetricGap)
    );
    assert_eq!(
        run(
            &drivers(),
            Metric::Adjusted,
            Some(Rational::from_integer(1251))
        )
        .unwrap_err()
        .code(),
        Some(520)
    );
}
#[test]
fn named_cash_flow_shows_signed_subtotals_and_the_unreduced_coverage_inputs() {
    let mut d = drivers();
    d.adjustments.push((id("remove_gain"), usd(-25)));
    d.dcf_items = vec![(id("settlement"), usd(15)), (id("reserve"), usd(-10))];
    let calculate = |d: &Drivers, m: Metric, reported| {
        financial_calculation(m, VERSION, m.definition().unwrap(), d, reported)
    };
    let report = Some(Rational::from_integer(980));
    let (value, mut steps) = calculate(&d, Metric::Coverage, report).unwrap();
    assert_eq!(
        value.for_basis(Metric::Coverage).unwrap(),
        Rational::new(49, 25).unwrap()
    );
    assert_eq!(
        steps.pop(),
        Some(CalculationStep::Divide {
            numerator: "dcf_cents",
            numerator_cents: Rational::from_integer(980),
            denominator: "declared_cents",
            denominator_cents: 500,
        })
    );
    let (dcf, cash) = calculate(&d, Metric::Dcf, report).unwrap();
    assert_eq!(dcf, run(&d, Metric::Dcf, report).unwrap());
    assert_eq!(steps, cash);
    use Operation::{Add, Exclude, Subtract};
    let expected = [
        ("operating_income_cents", None, Add, 1000, 1000),
        ("da_cents", None, Add, 200, 1200),
        ("adjustments", Some(0), Add, 50, 1250),
        ("adjustments", Some(1), Add, -25, 1225),
        ("capex", Some(0), Subtract, 100, 1125),
        ("capex", Some(1), Exclude, 200, 1125),
        ("cash_interest_cents", None, Subtract, 50, 1075),
        ("cash_taxes_cents", None, Subtract, 75, 1000),
        ("preferred_cents", None, Subtract, 10, 990),
        ("nci_cents", None, Subtract, 15, 975),
        ("dcf_items", Some(0), Add, 15, 990),
        ("dcf_items", Some(1), Add, -10, 980),
    ]
    .map(
        |(input, index, operation, amount_cents, subtotal_cents)| CalculationStep::Cash {
            input,
            index,
            operation,
            amount_cents,
            subtotal_cents,
        },
    );
    assert_eq!(steps, expected);
    assert_eq!(
        calculate(&d, Metric::Ebitda, report).unwrap().1,
        expected[..2]
    );
    assert_eq!(
        calculate(&d, Metric::Adjusted, report).unwrap().1,
        expected[..4]
    );
    d.declared = usd(0);
    assert_eq!(
        calculate(&d, Metric::Coverage, report),
        Err(Error::Invalid("nonpositive denominator"))
    );
    // Reported DCF must reconcile even when the denominator is unusable.
    assert_eq!(
        calculate(&d, Metric::Coverage, Some(Rational::from_integer(981))),
        Err(Error::MetricGap)
    );
    d.capex[1].0 = None;
    assert_eq!(
        calculate(&d, Metric::Coverage, report),
        Err(Error::CapexClassMissing)
    );
    assert!(calculate(&d, Metric::Ebitda, report).is_ok());
}

#[test]
fn exact_ratio_steps_do_not_round_nopat_or_substitute_monthly_ebitda() {
    let mut d = drivers();
    d.ebit = usd(1001);
    for (m, n, den, top, bottom) in [
        (
            Metric::Roic,
            Rational::new(4004, 5).unwrap(),
            8000,
            "nopat_cents",
            "average_invested_cents",
        ),
        (
            Metric::Leverage,
            Rational::from_integer(6000),
            3000,
            "debt_cents",
            "ltm_adjusted_cents",
        ),
    ] {
        let (v, steps) =
            financial_calculation(m, VERSION, m.definition().unwrap(), &d, None).unwrap();
        assert_eq!(v, run(&d, m, None).unwrap());
        assert_eq!(
            steps,
            [CalculationStep::Divide {
                numerator: top,
                numerator_cents: n,
                denominator: bottom,
                denominator_cents: den,
            }]
        );
    }
}

#[test]
fn ferc_gaap_unreasoned_514() {
    assert_eq!(
        reconcile(usd(10), usd(20), &[]).unwrap_err().code(),
        Some(514)
    );
    assert!(reconcile(usd(10), usd(20), &[(id("basis_delta"), usd(10))]).is_ok());
}
#[test]
fn slot_check_budget_516() {
    assert!(check_budget(20).is_ok());
    assert_eq!(check_budget(21).unwrap_err().code(), Some(516));
}
#[test]
fn correction_requires_current_vintage() {
    let b = books().unwrap();
    let orig = Workpaper {
        locator: id("wkp_first"),
        policy: id("pol_tax"),
        approval: id("approved"),
        ledger: hash(b"old"),
        book: b[0],
        period: month(2),
        source_digest: hash(b"page"),
        generation: 0,
        replaces: None,
    };
    assert!(orig.check(None).is_ok());
    let next = Workpaper {
        locator: id("wkp_next"),
        approval: id("approved2"),
        ledger: hash(b"new"),
        source_digest: hash(b"page2"),
        generation: 1,
        replaces: Some(orig.source_digest),
        ..orig.clone()
    };
    assert!(next.check(Some(&orig)).is_ok());
    for bad in [
        Workpaper {
            book: b[1],
            ..next.clone()
        },
        Workpaper {
            ledger: orig.ledger,
            ..next.clone()
        },
        Workpaper {
            replaces: None,
            ..next.clone()
        },
        Workpaper {
            period: month(3),
            ..next.clone()
        },
    ] {
        assert!(bad.check(Some(&orig)).is_err())
    }
}

#[test]
fn close_requires_current_vintages_and_explicit_deferrals() {
    use fpline_books::close::*;
    use std::collections::BTreeMap;
    let b = books().unwrap()[0];
    let paper = Workpaper {
        locator: id("wkp_tax"),
        policy: id("pol_tax"),
        approval: id("approved"),
        ledger: hash(b"ledger"),
        book: b,
        period: month(2),
        source_digest: hash(b"page"),
        generation: 0,
        replaces: None,
    };
    let mut receipts = BTreeMap::new();
    for task in Task::ORDER {
        if !matches!(task, Task::Aro | Task::Gaap | Task::Stamp) {
            receipts.insert(
                task,
                Receipt {
                    ledger: paper.ledger,
                    book: b.id.into(),
                    period: paper.period,
                    evidence: hash(task.name().as_bytes()),
                },
            );
        }
    }
    let result = evaluate(&paper, Stage::Provisional, &receipts).unwrap();
    assert!(result.ready());
    assert_eq!(result.tasks().len(), 16);
    assert_eq!(result.tasks()[7], (Task::Aro, State::Deferred("M4")));
    assert_eq!(result.tasks()[12], (Task::Gaap, State::Deferred("M3")));
    assert_eq!(result.tasks()[15], (Task::Stamp, State::Deferred("M2")));
    assert!(result.id().starts_with("clr_"));
    assert_eq!(
        result,
        evaluate(&paper, Stage::Provisional, &receipts).unwrap()
    );
    let mut changed = receipts.clone();
    changed.get_mut(&Task::Prover).unwrap().evidence = hash(b"replacement claim");
    assert_ne!(
        result.id(),
        evaluate(&paper, Stage::Provisional, &changed).unwrap().id()
    );
    let stage = Stage::Final {
        window: hash(b"window"),
        dispute_clearance: hash(b"clearance"),
    };
    assert_ne!(
        result.id(),
        evaluate(&paper, stage, &receipts).unwrap().id()
    );
    let corrected = Workpaper {
        generation: 1,
        replaces: Some(paper.source_digest),
        source_digest: hash(b"new"),
        locator: id("wkp_new"),
        approval: id("new_approval"),
        ledger: hash(b"new_ledger"),
        ..paper.clone()
    };
    corrected.check(Some(&paper)).unwrap();
    let adjustment = |previous| Stage::Adjustment {
        previous,
        delta: hash(b"delta"),
    };
    assert!(evaluate(&corrected, adjustment(hash(b"wrong")), &BTreeMap::new()).is_err());
    assert!(
        !evaluate(
            &corrected,
            adjustment(paper.source_digest),
            &BTreeMap::new()
        )
        .unwrap()
        .ready()
    );
    assert!(evaluate(&corrected, adjustment(paper.source_digest), &receipts).is_err());
    assert!(
        evaluate(
            &paper,
            Stage::Final {
                window: hash(b"order"),
                dispute_clearance: fpline_core::Digest::from_bytes([0; 32])
            },
            &receipts
        )
        .is_err()
    );
    for key in receipts.keys() {
        let mut omitted = receipts.clone();
        omitted.remove(key);
        assert!(
            !evaluate(&paper, Stage::Provisional, &omitted)
                .unwrap()
                .ready()
        );
        let mut stale = receipts.clone();
        stale.get_mut(key).unwrap().ledger = hash(b"other");
        assert!(evaluate(&paper, Stage::Provisional, &stale).is_err());
    }
    receipts.remove(&Task::Prover);
    let pending = evaluate(&paper, Stage::Provisional, &receipts).unwrap();
    assert!(matches!(
        pending.tasks()[10],
        (
            Task::Tax,
            State::Waiting {
                on: Task::Prover,
                ..
            }
        )
    ));
}

fn retained_bill() -> refund::SubjectToRefund {
    refund::SubjectToRefund {
        world: fpline_core::WorldId::parse("shp.books").unwrap(),
        system: "SYS-A".into(),
        period: month(3),
        agreement: "sa_A".into(),
        shipper: "ship_one".into(),
        filing: "TRF-FT-1".into(),
        bill: id(&format!("bil_{}", hash(b"bill record").to_hex())),
        bill_root: hash(b"original retained preparation"),
    }
}

#[test]
fn refund_filing_without_order_is_an_exposure_even_without_an_amount() {
    use refund::Uncertainty::*;
    let bill = retained_bill();
    let claim = bill.clone().unresolved().unwrap();
    assert_eq!(claim.subject(), &bill);
    assert_eq!(claim.review_cut(), None);
    assert_eq!(claim.metadata().vintage(), bill.bill_root.to_hex());
    assert_eq!(
        claim.metadata().uncertainty(),
        "governing_order,day_count,payment_trigger,calendar,synthetic_convention"
    );
    assert_eq!(
        claim.uncertainty(),
        &std::collections::BTreeSet::from([
            GoverningOrder,
            DayCount,
            PaymentTrigger,
            Calendar,
            SyntheticConvention,
        ])
    );
    let mut different = bill.clone();
    different.shipper = "ship_two".into();
    assert_ne!(claim, different.unresolved().unwrap());
    assert_eq!(claim, bill.unresolved().unwrap());
}

#[test]
fn original_refund_evidence_cannot_be_a_missing_root_or_adjustment_reference() {
    let mut bill = retained_bill();
    bill.bill_root = fpline_core::Digest::from_bytes([0; 32]);
    assert!(bill.unresolved().is_err());
    for wrong in ["bil_missing", "ppa_approval", "bil_0"] {
        let mut bill = retained_bill();
        bill.bill = id(wrong);
        assert!(bill.unresolved().is_err());
    }
    let mut bill = retained_bill();
    bill.filing.clear();
    assert!(bill.unresolved().is_err());
    let mut bill = retained_bill();
    bill.filing = ".FT-1".into();
    assert_eq!(bill.unresolved().unwrap().subject().filing, ".FT-1");
}
