#![forbid(unsafe_code)]
use fpline_fa_bridge::{native::*, *};
use fpline_formats::testlog::Value;
use fpline_money::{Ccy, Money};

const KEY: &str = "fpline1:sim.w7kq2ma.3e81c0d9:fa.dep:RC:ENT-RC1.A:PM2026-03:g0";
fn sample() -> (OutboxDocument, Destination, ChartOfAccounts) {
    let dest = Destination {
        book: "RC".into(),
        book_id: 0x21f59c5e45cebdaefa0a125d1a7e1067u128.to_be_bytes(),
        principal_scope: "operator".into(),
        principal_vid: named_principal("operator").unwrap(),
    };
    let doc = OutboxDocument::seal(
        OutboxBody {
            key: OutboxKey::parse(KEY).unwrap(),
            principal_scope: "operator".into(),
            preparer: "upstream".into(),
            effective_date: parse_civil_date_strict("2026-03-31").unwrap(),
            entry_class: EntryClass::Original,
            evidence_refs: vec!["ev:march".into()],
            workpaper: Some(WorkpaperBinding {
                workpaper_digest: format!("blake3:{}", "ab".repeat(32)),
                expected_predecessor: "genesis".into(),
                compat_version: "1".into(),
            }),
            entry: Some(build_depreciation_entry("ENT-RC1", "403", 2500000, "March").unwrap()),
        },
        "fixture",
    )
    .unwrap();
    (
        doc,
        dest,
        ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap(),
    )
}
#[test]
fn native_id_matches_retained_fa_commit() {
    let id = 0x83c2ec14dcbb7a23bf9bc34093cd1b51u128.to_be_bytes();
    let principal = named_principal("operator").unwrap();
    assert_eq!(
        entry_vid(id, principal, KEY).unwrap(),
        "07dc24c3209436568bc01b7f8953f1f5"
    );
    assert!(entry_vid(id, principal, &"x".repeat(64)).is_ok());
    assert!(entry_vid(id, principal, &"x".repeat(65)).is_err());
}
#[test]
fn fa_transcript_and_dual_encoding_keep_one_entry() {
    let (doc, dest, chart) = sample();
    let (fold, req) = compile_month(
        &[doc.clone(), doc.clone()],
        "fixture",
        &chart,
        "2026-03",
        PeriodStatus::Open,
        &dest,
    )
    .unwrap();
    assert_eq!(req.len(), 1);
    assert_eq!(fold.register.len(), 2);
    let row = &req[0];
    // Independently computed from the binary book and operator using b3sum.
    assert_eq!(row.expected_vid, "52617ccb15f14b5eb39abb31550c4d01");
    assert_ne!(row.expected_vid, doc.fa_entry_identity);
    assert_eq!(row.intent.get("idempotency_key"), Some(&Value::string(KEY)));
    assert_eq!(row.detail.get("batch_key"), Some(&Value::string(KEY)));
    let Some(Value::Array(legs)) = row.intent.get("legs") else {
        panic!("missing legs")
    };
    let Some(Value::Array(rows)) = row.detail.get("rows") else {
        panic!("missing source detail")
    };
    assert_eq!(legs.len(), 2);
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].get("source_digest"), rows[1].get("source_digest"));
    for (leg, line) in legs.iter().zip(rows) {
        for field in ["amount", "account", "side", "entity", "dimensions"] {
            assert_eq!(leg.get(field), line.get(field));
        }
        assert_eq!(leg.get("amount"), Some(&Value::string("25000.00 USD")));
    }
    for (book, principal) in [([1; 16], dest.principal_vid), (dest.book_id, 1)] {
        let other = Destination {
            book_id: book,
            principal_vid: principal,
            ..dest.clone()
        };
        let (_, next) = compile_month(
            std::slice::from_ref(&doc),
            "fixture",
            &chart,
            "2026-03",
            PeriodStatus::Open,
            &other,
        )
        .unwrap();
        assert_ne!(
            row.dispatch_digest().unwrap(),
            next[0].dispatch_digest().unwrap()
        );
    }
}
#[test]
fn native_refuses_substituted_outbox_even_with_balanced_totals() {
    let (doc, dest, chart) = sample();
    let run = |d| {
        compile_month(
            &[d],
            "fixture",
            &chart,
            "2026-03",
            PeriodStatus::Open,
            &dest,
        )
    };
    let mut bad = doc.clone();
    bad.body.preparer.push('X');
    assert!(run(bad).is_err());
    for change in 0..7 {
        let mut b = doc.body.clone();
        match change {
            0 => b.principal_scope = "reviewer".into(),
            1 => b.key = OutboxKey::parse(&KEY.replace(":RC:", ":RC2:")).unwrap(),
            2 => b.key = OutboxKey::parse(&KEY.replace(".dep:", ".depreciation:")).unwrap(),
            3 => b.workpaper = None,
            4 => b.key = OutboxKey::parse(&KEY.replace("ENT-RC1", "E")).unwrap(),
            5 => b.evidence_refs.clear(),
            _ => {
                for leg in &mut b.entry.as_mut().unwrap().lines {
                    leg.amount = Money::new(Ccy::Cad, 2500000);
                }
            }
        }
        assert!(run(OutboxDocument::seal(b, "fixture").unwrap()).is_err());
    }
    assert!(
        compile_month(
            &[doc],
            "fixture",
            &chart,
            "2026-03",
            PeriodStatus::Closed,
            &dest
        )
        .is_err()
    );
}
