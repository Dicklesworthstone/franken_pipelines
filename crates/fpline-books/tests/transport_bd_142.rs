use fpline_books::{
    Error,
    transport::{
        Charge, Collection, FuelDeferral, RefundExposure, Revenue, reconcile, reconcile_refunds,
        value_fuel,
    },
};
use fpline_claim::ScopeId;
use fpline_money::{Rational as Q, UsdMoney};

#[test]
fn price_each_true_up_once_at_exact_precision_before_deferring() {
    use FuelDeferral::{Over, Under, Zero};
    let price = Q::new(15, 4).unwrap();
    for (n, expected) in [
        (-6, Under(UsdMoney::new(8))),
        (-2, Under(UsdMoney::new(2))),
        (0, Zero),
        (2, Over(UsdMoney::new(2))),
        (6, Over(UsdMoney::new(8))),
    ] {
        assert_eq!(value_fuel(Q::new(n, 3).unwrap(), price), Ok(expected));
    }
    assert_eq!(value_fuel(Q::new(-1, 10).unwrap(), price), Ok(Zero));
    for n in [0, -1] {
        assert!(value_fuel(Q::ZERO, Q::from_integer(n)).is_err());
    }
    for (n, rate) in [(i128::MIN, 1), (i128::MAX, 2)] {
        assert_eq!(
            value_fuel(Q::from_integer(n), Q::from_integer(rate)),
            Err(Error::Arithmetic)
        );
    }
}

fn bill(id: &str, firm: i128, usage: i128, total: i128) -> Charge {
    Charge {
        agreement: ScopeId::parse(id).unwrap(),
        firm: UsdMoney::new(firm),
        usage: UsdMoney::new(usage),
        revenue: UsdMoney::new(total),
    }
}
fn cash(id: &str, receipt: &str, amount: i128) -> Collection {
    Collection {
        agreement: ScopeId::parse(id).unwrap(),
        receipt: ScopeId::parse(receipt).unwrap(),
        amount: UsdMoney::new(amount),
    }
}

fn exposure(
    agreement: &str,
    shipper: &str,
    principal: i128,
    interest: i128,
    total: i128,
) -> RefundExposure {
    RefundExposure {
        agreement: ScopeId::parse(agreement).unwrap(),
        shipper: ScopeId::parse(shipper).unwrap(),
        principal: UsdMoney::new(principal),
        interest: UsdMoney::new(interest),
        total: UsdMoney::new(total),
    }
}

#[test]
fn refund_limits_are_per_agreement_but_open_items_are_per_party() {
    let bills = [
        bill("sa_A", 60, 10, 70),
        bill("sa_B", 50, 0, 50),
        bill("sa_C", 80, 0, 80),
        bill("sa_final", 50, 0, 50),
    ];
    let mut rows = [
        exposure("sa_A", "ship_one", 70, 2, 72),
        exposure("sa_B", "ship_one", 30, 1, 31),
        exposure("sa_C", "ship_two", 50, 0, 50),
    ];
    let result = reconcile_refunds(&bills, &rows).unwrap();
    assert_eq!(result.total.minor(), 153);
    assert_eq!(result.by_shipper.len(), 2);
    assert_eq!(result.by_shipper[&rows[0].shipper].minor(), 103);
    assert_eq!(result.by_shipper[&rows[2].shipper].minor(), 50);
    rows.reverse();
    assert_eq!(reconcile_refunds(&bills, &rows).unwrap(), result);
    assert!(reconcile_refunds(&bills, &[]).is_err());
    for invalid in [
        exposure("sa_A", "ship_one", 71, 1, 72),
        exposure("sa_A", "ship_one", 70, 2, 71),
        exposure("sa_A", "ship_one", 70, -1, 69),
        exposure("sa_A", "ship_one", 0, 1, 1),
        exposure("sa_X", "ship_one", 1, 0, 1),
        rows[1].clone(),
    ] {
        rows[2] = invalid;
        assert!(reconcile_refunds(&bills, &rows).is_err());
    }
}

#[test]
fn refund_summary_checks_gross_overflow_and_party_budget() {
    let bills: Vec<_> = (0..17).map(|i| bill(&format!("sa_{i}"), 1, 0, 1)).collect();
    let mut rows: Vec<_> = (0..17)
        .map(|i| exposure(&format!("sa_{i}"), &format!("ship_{i}"), 1, 0, 1))
        .collect();
    assert_eq!(
        reconcile_refunds(&bills, &rows),
        Err(Error::EntryBudgetExceeded)
    );
    assert_eq!(
        reconcile_refunds(&bills, &rows[..16])
            .unwrap()
            .total
            .minor(),
        16
    );
    rows[16].shipper = rows[0].shipper.clone();
    assert_eq!(reconcile_refunds(&bills, &rows).unwrap().total.minor(), 17);
    rows[0] = exposure("sa_0", "ship_0", 1, i128::MAX - 1, i128::MAX);
    assert_eq!(reconcile_refunds(&bills, &rows), Err(Error::Arithmetic));
    rows[0].interest = UsdMoney::new(i128::MAX);
    assert_eq!(
        reconcile_refunds(&bills, &rows[..1]),
        Err(Error::Arithmetic)
    );
}

#[test]
fn split_receipts_are_order_independent_and_cannot_cross_agreements() {
    let mut bills = [
        bill("sa_A", 620000000, 14830000, 634830000),
        bill("sa_B", 0, 75, 75),
    ];
    let mut receipts = [
        cash("sa_B", "cash_B", 75),
        cash("sa_A", "cash_A", 634829999),
        cash("sa_A", "cash_C", 1),
    ];
    let expected = Revenue {
        firm: UsdMoney::new(620000000),
        usage: UsdMoney::new(14830075),
    };
    assert_eq!(reconcile(&bills, &receipts), Ok(expected));
    bills.reverse();
    receipts.reverse();
    assert_eq!(reconcile(&bills, &receipts), Ok(expected));
    assert!(reconcile(&bills, &receipts[1..]).is_err());
    receipts[0].agreement = ScopeId::parse("sa_B").unwrap();
    assert!(reconcile(&bills, &receipts).is_err());
}

#[test]
fn refuse_duplicate_ids_unclassified_charges_and_overflow() {
    let a = bill("sa_A", 4, 1, 5);
    let r = cash("sa_A", "cash_A", 5);
    assert!(reconcile(&[], &[]).is_err());
    assert!(
        reconcile(
            &[a.clone(), a.clone()],
            &[r.clone(), cash("sa_A", "cash_B", 5)]
        )
        .is_err()
    );
    assert!(
        reconcile(
            &[a],
            &[cash("sa_A", "cash_A", 3), cash("sa_A", "cash_A", 2)]
        )
        .is_err()
    );
    for bad in [
        bill("sa_A", 4, 0, 5),
        bill("sa_A", -1, 6, 5),
        bill("sa_B", 4, 1, 5),
    ] {
        assert!(reconcile(&[bad], std::slice::from_ref(&r)).is_err());
    }
    assert_eq!(
        reconcile(&[bill("sa_A", i128::MAX, 1, 5)], &[r]),
        Err(Error::Arithmetic)
    );
    assert_eq!(
        reconcile(
            &[bill("sa_A", i128::MAX, 0, i128::MAX), bill("sa_B", 0, 1, 1)],
            &[]
        ),
        Err(Error::Arithmetic)
    );
}
