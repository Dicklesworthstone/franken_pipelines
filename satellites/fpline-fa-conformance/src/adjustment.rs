//! Cross-check the approved March catch-up in the closed-period shadow fold.
//! FA verifies the actual grant and approval. This compiler has no posting path.
use super::{ENTITY, Result, V, fold_packet, operation, transport};
use fpline_fa_bridge::*;
use std::collections::BTreeMap;

fn identifier(s: &str, digits: usize) -> bool {
    s.len() == digits
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && s.bytes().any(|b| b != b'0')
}

pub(super) fn compile(
    chart: &ChartOfAccounts,
    key: &str,
    cents: i128,
    approval: &str,
    proposal: &str,
    paper: &str,
    secret: &str,
) -> Result<V> {
    let key = OutboxKey::parse(key)?;
    if !key.as_str().starts_with("fpline1:sim.")
        || key.as_str().len() > 64
        || key.slot_kind() != "adj"
        || key.book() != "RC"
        || key.entity() != ENTITY
        || key.scope_unit() != "A"
        || key.period() != "2026-03"
        || key.generation() != 0
        || !(1..=1_000_000_000_000).contains(&cents)
    {
        return Err("invalid March simulation adjustment scope".into());
    }
    let entry = build_depreciation_entry(ENTITY, "403", cents, "March depreciation catch-up")?;
    approved(
        chart,
        key,
        entry,
        vec![],
        [approval, proposal, paper],
        secret,
    )
}

/// A reallocation may change every source row while leaving cash unchanged.
/// Recompute both totals from the actual receipts, never from a caller's delta.
pub(super) fn revenue(
    chart: &ChartOfAccounts,
    original: &transport::Summary,
    revised: &transport::Summary,
    authority: [&str; 3],
    secret: &str,
) -> Result<V> {
    let delta = i128::from(revised.cents) - i128::from(original.cents);
    if delta == 0 || original.root == revised.root {
        return Err("no monetary change to post".into());
    }
    let (dr, cr) = if delta > 0 {
        ("131", "489.2")
    } else {
        ("489.2", "131")
    };
    let key = OutboxKey::parse(&transport::KEY.replace(":fa.rev:", ":fa.revfix:"))?;
    let entry = operation(delta.abs(), dr, cr, "March transportation correction");
    approved(
        chart,
        key,
        entry,
        vec![
            format!("transport:0:{}", original.root),
            format!("transport:1:{}", revised.root),
        ],
        authority,
        secret,
    )
}

fn approved(
    chart: &ChartOfAccounts,
    key: OutboxKey,
    entry: PostEntry,
    mut sources: Vec<String>,
    [approval, proposal, paper]: [&str; 3],
    secret: &str,
) -> Result<V> {
    if !identifier(approval, 32) || !identifier(proposal, 64) || !identifier(paper, 64) {
        return Err("invalid March simulation approval binding".into());
    }
    sources.insert(0, format!("fa:proposal:{proposal}"));
    let executor = ShadowExecutor::new(
        chart,
        BTreeMap::from([(key.period(), PeriodStatus::Closed)]),
    );
    let body = OutboxBody {
        key,
        principal_scope: "operator".into(),
        preparer: "fixture".into(),
        effective_date: parse_civil_date_strict("2026-03-31")?,
        entry_class: EntryClass::Adjusting {
            approvals: vec![approval.into()],
        },
        evidence_refs: sources,
        entry: Some(entry),
        workpaper: Some(WorkpaperBinding {
            workpaper_digest: format!("blake3:{paper}"),
            expected_predecessor: "genesis".into(),
            compat_version: "1".into(),
        }),
    };
    let rejected = |entry_class| {
        let mut other = body.clone();
        other.entry_class = entry_class;
        let doc = OutboxDocument::seal(other, secret)?;
        executor.fold(&[doc], secret)
    };
    if !matches!(
        rejected(EntryClass::Original),
        Err(BridgeError::ClosedPeriodOriginal { .. })
    ) || !matches!(
        rejected(EntryClass::Adjusting { approvals: vec![] }),
        Err(BridgeError::ApprovalRequiredForAdjusting { .. })
    ) {
        return Err("closed-period shadow controls did not hold".into());
    }
    let doc = OutboxDocument::seal(body, secret)?;
    let mut log = OutboxLog::new(secret)?;
    log.append_json_bytes(&doc.encode_json()?)?;
    let fold = executor.fold(log.documents(), secret)?;
    // Native original feeds must never be used for an Adjusting entry.
    fold_packet(log.documents(), fold, vec![])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_totals_determine_the_only_closed_period_revenue_entry() -> Result<()> {
        let chart = ChartOfAccounts::from_toml(super::super::PART201)?;
        let source = |cents, tag: &str| transport::Summary {
            count: 2,
            cents,
            root: tag.repeat(64),
        };
        let original = source(300, "a");
        let compile = |n| {
            revenue(
                &chart,
                &original,
                &source(n, "b"),
                [&"c".repeat(32), &"d".repeat(64), &"e".repeat(64)],
                "test-only",
            )
        };
        assert!(compile(300).is_err());
        for (total, debit, credit) in [(277, "489.2", "131"), (323, "131", "489.2")] {
            let packet = compile(total)?;
            assert_eq!(packet.get("requests"), Some(&V::Array(vec![])));
            let Some(V::Array(rows)) = packet.get("register") else {
                return Err("missing revenue correction".into());
            };
            assert_eq!(rows.len(), 2);
            for (account, side) in [(debit, "debit"), (credit, "credit")] {
                assert!(
                    rows.iter()
                        .any(|r| r.get("account").and_then(V::as_str) == Some(account)
                            && r.get("side").and_then(V::as_str) == Some(side)
                            && r.get("minor").and_then(V::as_str) == Some("23"))
                );
            }
        }
        Ok(())
    }

    #[test]
    fn only_the_approved_delta_is_folded() -> Result<()> {
        let chart = ChartOfAccounts::from_toml(super::super::PART201)?;
        let key = "fpline1:sim.w7kq2ma.00000000:fa.adj:RC:ENT-RC1.A:PM2026-03:g0";
        let run = |k: &str, n, id: &str| {
            compile(
                &chart,
                k,
                n,
                id,
                &"b".repeat(64),
                &"c".repeat(64),
                "simulation-signing-key",
            )
        };
        let id = "a".repeat(32);
        let packet = run(key, 123, &id)?;
        assert_eq!(
            packet.get("basis_state").and_then(V::as_str),
            Some("ShadowUncertified")
        );
        assert_eq!(packet.get("requests"), Some(&V::Array(vec![])));
        let Some(V::Array(rows)) = packet.get("register") else {
            return Err("no register".into());
        };
        assert_eq!(rows.len(), 2);
        for (account, side) in [("403", "debit"), ("108", "credit")] {
            assert!(
                rows.iter()
                    .any(|r| r.get("account").and_then(V::as_str) == Some(account)
                        && r.get("side").and_then(V::as_str) == Some(side)
                        && r.get("minor").and_then(V::as_str) == Some("123"))
            );
        }
        assert!(run(key, 123, "").is_err());
        assert!(run(key, 0, &id).is_err());
        assert!(run(&key.replace("fa.adj", "fa.dep"), 123, &id).is_err());
        assert!(run(&key.replace(":g0", ":g1"), 123, &id).is_err());
        assert_ne!(
            packet.get("fold_digest"),
            run(key, 124, &id)?.get("fold_digest")
        );
        Ok(())
    }
}
