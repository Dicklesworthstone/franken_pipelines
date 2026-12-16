use fpline_books::{
    Error,
    transport::{Charge, Collection, Revenue, reconcile},
};
use fpline_claim::ScopeId;
use fpline_money::UsdMoney;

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
