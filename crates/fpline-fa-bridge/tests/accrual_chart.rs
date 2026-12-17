//! BD-090. Exercise the opt-in gas chart through the actual shadow executor.
#![forbid(unsafe_code)]

use fpline_fa_bridge::{
    BasisState, BridgeError, ChartOfAccounts, EntryClass, NormalBalance, OutboxBody,
    OutboxDocument, OutboxKey, PostingLine, ShadowExecutor, Side, StatementSection, WorkflowIntent,
    compile_workflow_intent, parse_civil_date_strict,
};
use fpline_money::{Ccy, Money};
use std::collections::BTreeMap;

const ORIGINAL: &str = include_str!("../../../registries/charts/ferc_part_201.toml");

#[test]
fn gas_accrual_partition_preserves_every_original_row() {
    let original = ChartOfAccounts::from_toml(ORIGINAL).unwrap();
    let operating = ChartOfAccounts::part201_accruals().unwrap();
    assert_ne!(original.id, operating.id);
    assert_ne!(original.digest, operating.digest);
    assert_eq!(operating.len(), original.len() + 5);
    for row in original.iter() {
        assert_eq!(operating.get(&row.code), Some(row));
    }
    for code in ["232", "236", "242", "408.1", "923"] {
        let row = operating.get(code).unwrap();
        let (side, section) = if matches!(code, "408.1" | "923") {
            (NormalBalance::Debit, StatementSection::Expense)
        } else {
            (NormalBalance::Credit, StatementSection::Liability)
        };
        assert_eq!((row.normal_balance, row.statement), (side, Some(section)));
        assert!(row.verify && row.leaf);
        assert_eq!(
            row.required_dimensions,
            ["cost_center".into(), "party".into()].into()
        );
    }
}

#[test]
fn only_cited_attributed_expense_and_liability_pairs_fold() {
    let chart = ChartOfAccounts::part201_accruals().unwrap();
    let old = ChartOfAccounts::from_toml(ORIGINAL).unwrap();
    let shadow = ShadowExecutor::new(&chart, BTreeMap::new());
    let old_shadow = ShadowExecutor::new(&old, BTreeMap::new());
    let seal = |slot, lines| {
        let entry = compile_workflow_intent(WorkflowIntent::Accrue {
            description: "Synthetic March accrual".into(),
            lines,
        })
        .unwrap();
        OutboxDocument::seal(
            OutboxBody {
                key: OutboxKey::parse(&format!(
                    "fpline1:sim.w7kq2ma.3e81c0d9:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g0"
                ))
                .unwrap(),
                principal_scope: "synthetic-books".into(),
                preparer: "controller".into(),
                effective_date: parse_civil_date_strict("2027-03-31").unwrap(),
                entry_class: EntryClass::Original,
                evidence_refs: vec!["wkp_march".into()],
                workpaper: None,
                entry: Some(entry),
            },
            "synthetic-march",
        )
        .unwrap()
    };
    for (slot, debit, credit) in [
        ("om-ag", "923", "232"),
        ("payroll-accrual", "920", "242"),
        ("close-advalorem", "408.1", "236"),
    ] {
        let line = |account: &str, side| PostingLine {
            entity: "GasCo".into(),
            account: account.into(),
            side,
            amount: Money::new(Ccy::Usd, 315),
            dimensions: BTreeMap::from([
                ("cost_center".into(), "cc_gas".into()),
                ("party".into(), "party_synthetic".into()),
            ]),
            ecfr_citation: Some(format!("18 CFR Part 201 Account {account}")),
            memo: None,
        };
        let lines = vec![line(debit, Side::Debit), line(credit, Side::Credit)];
        let docs = [seal(slot, lines.clone())];
        let fold = shadow.fold(&docs, "synthetic-march").unwrap();
        assert_eq!(fold.basis_state(), BasisState::ShadowUncertified);
        assert_eq!(fold.balance("GasCo", debit, "USD").debit_minor, 315);
        assert_eq!(fold.balance("GasCo", credit, "USD").credit_minor, 315);
        assert!(matches!(
            old_shadow.fold(&docs, "synthetic-march"),
            Err(BridgeError::UnknownAccount(_))
        ));
        for index in 0..2 {
            let mut bad = lines.clone();
            bad[index].ecfr_citation = None;
            assert!(matches!(
                shadow.fold(&[seal(slot, bad)], "synthetic-march"),
                Err(BridgeError::UnverifiedAccountWithoutCitation(_))
            ));
            for name in &chart
                .get(&lines[index].account)
                .unwrap()
                .required_dimensions
            {
                let mut bad = lines.clone();
                bad[index].dimensions.remove(name);
                assert!(matches!(
                    shadow.fold(&[seal(slot, bad)], "synthetic-march"),
                    Err(BridgeError::MissingRequiredDimension { .. })
                ));
            }
        }
    }
}
