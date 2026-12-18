#![forbid(unsafe_code)]
use fpline_fa_bridge::{native::*, *};
use fpline_formats::testlog::Value;
use fpline_money::{Ccy, Money};

const KEY: &str = "fpline1:sim.w7kq2ma.3e81c0d9:fa.dep:RC:ENT-RC1.A:PM2026-03:g0";

#[test]
fn full_slot_keys_and_native_byte_boundaries() {
    let (_, dest, _) = sample();
    let vid = |key: &str| entry_vid(dest.book_id, dest.principal_vid, key);
    let compact = "fpline1:sim.w7kq2ma.00000000:fa.rev:RC:ENT-RC1.A:PM2026-03:g0";
    // Independent b3sum over FA's length-prefixed binary book, principal and key.
    for (slot, bytes, expected) in [
        ("rev", 61, "b59eaacdd10003d7d4316c440ed64901"),
        ("xxxxx", 63, "afd5840c7dde17eb5fb45b1a5ba65fc3"),
        ("xxxxxx", 64, "83b6c6437735ce0e19294a4348801932"),
    ] {
        let raw = compact.replace(".rev:", &format!(".{slot}:"));
        let parsed = OutboxKey::parse(&raw).unwrap();
        assert_eq!(parsed.as_str().as_bytes(), raw.as_bytes());
        assert_eq!(raw.len(), bytes);
        assert_eq!(vid(&raw).unwrap(), expected);
    }
    for (key, bytes) in [
        (compact.replace(".rev:", ".xxxxxxx:"), 65),
        (compact.replace(".rev:", ".rev-firm:"), 66),
        (compact.replace(".rev:", ".rev-usage:"), 67),
        (compact.replace(".rev:", ".close-refund:"), 70),
        (compact.replace(".rev:", ".close-tracker:"), 71),
        (
            "fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0"
                .to_owned(),
            82,
        ),
    ] {
        let parsed = OutboxKey::parse(&key).unwrap();
        assert_eq!(parsed.as_str().len(), bytes);
        let err = vid(parsed.as_str()).unwrap_err().to_string();
        assert!(err.contains(&format!("bytes={bytes} PostEntry.idempotency_key limit=64")));
        assert!(!err.contains(&key));
    }
    assert!(vid(&"é".repeat(32)).is_ok());
    assert!(vid(&format!("{}x", "é".repeat(32))).is_err());
    assert!(OutboxKey::parse(&compact.replace("rev", "rév")).is_err());
    assert!(OutboxKey::parse(&compact.replace("g0", "g00")).is_err());
    for alternate in [
        compact.replace("g0", "g1"),
        compact.replace("00000000", "00000001"),
        compact.replace(".A:", ".B:"),
        compact.replace("2026-03", "2026-04"),
        compact.replace("ENT-RC1", "ENT-RC2"),
    ] {
        assert_ne!(
            vid(OutboxKey::parse(&alternate).unwrap().as_str()),
            vid(compact)
        );
    }
}

#[test]
fn preflight_checks_signed_members_before_emitting_a_month() {
    let (first, dest, chart) = sample();
    let compile = |docs: &[OutboxDocument]| {
        compile_month(
            docs,
            "fixture",
            &chart,
            "2026-03",
            PeriodStatus::Open,
            &dest,
        )
    };
    let mut previous_failure = None;
    // Cover every length from 59 through 185, including long common prefixes.
    for width in 1usize..=127 {
        let slot = "x".repeat(width.min(64));
        let scope = "y".repeat(1 + width.saturating_sub(64));
        let raw = KEY
            .replace("dep", &slot)
            .replace(".A:", &format!(".{scope}:"));
        let mut body = first.body.clone();
        body.key = OutboxKey::parse(&raw).unwrap();
        let doc = OutboxDocument::seal(body, "fixture").unwrap();
        let bytes = doc.encode_json().unwrap();
        let verified = OutboxDocument::decode_and_verify(&bytes, "fixture").unwrap();
        assert_eq!(verified.encode_json().unwrap(), bytes);
        assert_eq!(verified.body.key.as_str(), raw);
        let result = compile(&[first.clone(), first.clone(), verified]);
        if raw.len() <= 64 {
            let (_, requests) = result.unwrap();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[1].key, raw);
        } else {
            let err = result.unwrap_err().to_string();
            assert!(err.contains(&format!(
                "bytes={} member=3 PostEntry.idempotency_key limit=64",
                raw.len()
            )));
            assert_eq!(err.contains("feed.batch_key limit=128"), raw.len() > 128);
            let digest = fpline_core::hash::hash(raw.as_bytes()).to_hex();
            assert!(err.ends_with(&digest));
            assert!(!err.contains(&raw));
            assert_ne!(previous_failure.as_ref(), Some(&digest));
            previous_failure = Some(digest);
        }
    }
    let mut changed = first.body.clone();
    changed.preparer.push('2');
    let second = OutboxDocument::seal(changed, "fixture").unwrap();
    assert!(matches!(
        compile(&[first, second]),
        Err(BridgeError::KeyConflict { .. })
    ));
}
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
