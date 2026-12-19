//! Reconcile the regulatory, plant and operating summaries at each approval.
//! The generic shadow fold balances by entity. Books also balances by
//! project, or by the party and cost center that incurred the charge.
use super::{Checked, TRANSPORT, TRANSPORT_SLOTS, VerifiedApproval, approval_pin};
use crate::{ChartOfAccounts, EntryClass, OutboxDocument, PostEntry, PostingLine, Side};
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "inconsistent approved schedule";
const OPERATIONS: [&str; 3] = ["om-transmission", "om-ag", "payroll-accrual"];
const LEVY: &str = "close-advalorem";

// Books writes these slots in order within one approval. Trackers are
// the only repeated kind, one per boundary in ascending boundary order.
pub(super) const REPLAY_ORDER: [&str; 14] = {
    let [tracker, refund, firm, usage] = TRANSPORT_SLOTS;
    let [transmission, administrative, payroll] = OPERATIONS;
    [
        "close-adit",
        "close-regamort",
        tracker,
        refund,
        firm,
        usage,
        "capex",
        "inservice",
        "close-afudc",
        "close-depr",
        transmission,
        administrative,
        payroll,
        LEVY,
    ]
};

fn advance<'a>(
    last: &mut Option<(usize, &'a str)>,
    slot: &str,
    scope: &'a str,
    class: &EntryClass,
) -> Checked<()> {
    let rank = REPLAY_ORDER
        .iter()
        .position(|s| *s == slot)
        .ok_or(INVALID)?;
    let next = (rank, if slot == "close-tracker" { scope } else { "" });
    if last.is_some_and(|previous| previous >= next)
        || matches!(class, EntryClass::Adjusting { .. })
    {
        return Err(if TRANSPORT_SLOTS.contains(&slot) {
            TRANSPORT
        } else {
            INVALID
        });
    }
    *last = Some(next);
    Ok(())
}

pub(super) fn verify(
    chart: &ChartOfAccounts,
    approvals: &[VerifiedApproval],
    documents: &[OutboxDocument],
) -> Checked<()> {
    let operating = chart.id == "ferc-usofa-part-201-accruals-v1";
    let mut operating_scope = None;
    let mut due = BTreeSet::<&str>::new();
    for cut in approvals {
        let mut live = BTreeSet::new();
        let mut last = None;
        for doc in documents.get(cut.document_range.clone()).ok_or(INVALID)? {
            let body = &doc.body;
            let slot = body.key.slot_kind();
            // A post and reversal under one approval add register entries
            // even though the slot vanishes from the active inventory.
            advance(&mut last, slot, body.key.scope_unit(), &body.entry_class)?;
            if TRANSPORT_SLOTS.contains(&slot) || slot == "close-adit" {
                // Tax and billing have their own monetary reconciliation.
                continue;
            }
            // OutboxLog already checked the target and next generation.
            // Zero plant activity or a zero release can withdraw a live
            // slot. Subsequent zero approvals need no additional event.
            due.remove(slot);
            let Some(entry) = &body.entry else {
                continue;
            };
            if entry.lines.len() > 32
                || entry
                    .lines
                    .iter()
                    .any(|line| line.entity != body.key.entity())
            {
                return Err(INVALID);
            }
            if OPERATIONS.contains(&slot) || slot == LEVY {
                if !operating || usize::try_from(body.key.generation()).ok() != Some(cut.generation)
                {
                    return Err(INVALID);
                }
                check_charges(slot, entry)?;
            } else {
                check_plant_or_release(slot, entry)?;
            }
            live.insert(slot);
        }
        // Every previously live schedule must have a new receipt, including
        // unchanged expenses. A stale g0 can otherwise survive a g1 fold.
        let stations = cut.station_detail_digest.is_some();
        let scope = (stations, live.contains(LEVY));
        if !due.is_empty()
            || (!operating && stations)
            || (operating && OPERATIONS.iter().any(|slot| !live.contains(*slot)))
            || *operating_scope.get_or_insert(scope) != scope
        {
            return Err(INVALID);
        }
        due = live;
    }
    Ok(())
}

fn cited(line: &PostingLine, suffix: &str) -> bool {
    let citation = format!("18 CFR Part 201 Account {}{suffix}", line.account);
    line.ecfr_citation.as_deref() == Some(citation.as_str())
}

fn check_plant_or_release(slot: &str, entry: &PostEntry) -> Checked<()> {
    use Side::{Credit, Debit};
    let release = slot == "close-regamort";
    if entry.source_workflow.as_deref() != release.then_some("Reclass")
        || (release && entry.lines.len() != 2)
    {
        return Err(INVALID);
    }
    if slot == "close-afudc" {
        return check_allowance(entry);
    }
    let mut projects = BTreeSet::new();
    for pair in entry.lines.chunks(2) {
        let [dr, cr] = pair else { return Err(INVALID) };
        if dr.side != Debit
            || cr.side != Credit
            || dr.amount != cr.amount
            || dr.dimensions != cr.dimensions
            || !cited(dr, "")
            || !cited(cr, "")
        {
            return Err(INVALID);
        }
        match (slot, dr.account.as_str(), cr.account.as_str()) {
            ("capex", "107", "131") | ("inservice", "101", "107") => {
                let project = dr.dimensions.get("project").ok_or(INVALID)?;
                if dr.dimensions.len() != 1 || !projects.insert(project) {
                    return Err(INVALID);
                }
            }
            ("close-regamort", "254", "407.4")
            | ("close-depr", "403" | "131", "108")
            | ("close-depr", "108", "131" | "366" | "367" | "368" | "369")
                if dr.dimensions.is_empty() => {}
            _ => return Err(INVALID),
        }
    }
    Ok(())
}

// Every project capitalizes exactly its borrowed and equity credits.
// Either component may round to zero and be absent from the summary.
fn check_allowance(entry: &PostEntry) -> Checked<()> {
    let mut projects = BTreeMap::new();
    for line in &entry.lines {
        let project = line.dimensions.get("project").ok_or(INVALID)?;
        let (account, suffix) = match (line.side, line.account.as_str()) {
            (Side::Debit, "107") => (0, " / GPI 3(17)"),
            (Side::Credit, "432") => (1, ""),
            (Side::Credit, "419.1") => (2, ""),
            _ => return Err(INVALID),
        };
        let amounts = projects.entry(project).or_insert([0_i128; 3]);
        if line.dimensions.len() != 1 || !cited(line, suffix) || amounts[account] != 0 {
            return Err(INVALID);
        }
        amounts[account] = line.amount.minor();
    }
    for [total, borrowed, equity] in projects.into_values() {
        if borrowed.checked_add(equity) != Some(total) {
            return Err(INVALID);
        }
    }
    Ok(())
}

fn check_charges(slot: &str, entry: &PostEntry) -> Checked<()> {
    use Side::{Credit, Debit};
    let workflow = match slot {
        "om-transmission" | "om-ag" => "RecordBill",
        "payroll-accrual" | LEVY => "Accrue",
        _ => return Err(INVALID),
    };
    if entry.source_workflow.as_deref() != Some(workflow) {
        return Err(INVALID);
    }
    let mut groups = BTreeMap::new();
    let mut legs = BTreeSet::new();
    for line in &entry.lines {
        let suffix = match (slot, line.side, line.account.as_str()) {
            ("om-transmission", Debit, "854" | "855" | "864")
            | ("om-transmission" | "om-ag", Credit, "232")
            | ("payroll-accrual", Debit, "853") => "",
            ("om-ag", Debit, "923") => " A-B",
            ("payroll-accrual", Debit, "920") | ("payroll-accrual", Credit, "242") => " A",
            (LEVY, Debit, "408.1") => " A-C",
            (LEVY, Credit, "236") => " A-D",
            _ => return Err(INVALID),
        };
        let group = (
            line.dimensions.get("party").ok_or(INVALID)?,
            line.dimensions.get("cost_center").ok_or(INVALID)?,
        );
        let root = line
            .memo
            .as_deref()
            .and_then(|s| s.strip_prefix("mmr:blake3:"))
            .ok_or(INVALID)?;
        if line.dimensions.len() != 2
            || !legs.insert((group, &line.account))
            || !cited(line, suffix)
            || approval_pin(root).is_err()
        {
            return Err(INVALID);
        }
        let (balance, roots) = groups.entry(group).or_insert((0_i128, Vec::new()));
        let cents = line.amount.minor();
        *balance = match line.side {
            Debit => balance.checked_add(cents),
            Credit => balance.checked_sub(cents),
        }
        .ok_or(INVALID)?;
        roots.push(root);
    }
    for (balance, roots) in groups.into_values() {
        // With one debit account the same source leaves fund both legs.
        // Multiple expense accounts can share one consolidated payable.
        if balance != 0 || matches!(roots.as_slice(), [a, b] if a != b) {
            return Err(INVALID);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AfudcInput, ExpansionState, build_afudc_post_entry, compute_afudc};
    use fpline_core::hash::hash;
    use fpline_money::UsdMoney;
    use fpline_units::Rational;

    #[test]
    fn receipt_order_allows_gaps_and_distinct_sorted_boundaries() {
        // Any subsequence is in replay order. Equal positions, backwards
        // steps and adjusting entries are never produced by Books.
        let order = [
            ("close-adit", "gas"),
            ("close-regamort", "gas"),
            ("close-tracker", "sys_east"),
            ("close-tracker", "sys_west"),
            ("close-refund", "gas"),
            ("rev-firm", "gas"),
            ("rev-usage", "gas"),
            ("capex", "gas"),
            ("inservice", "gas"),
            ("close-afudc", "gas"),
            ("close-depr", "gas"),
            ("om-transmission", "gas"),
            ("om-ag", "gas"),
            ("payroll-accrual", "gas"),
            ("close-advalorem", "gas"),
        ];
        let adjusting = EntryClass::Adjusting {
            approvals: vec!["approval_a".into()],
        };
        for (i, &(first, a)) in order.iter().enumerate() {
            assert!(advance(&mut None, first, a, &adjusting).is_err());
            for (j, &(second, b)) in order.iter().enumerate() {
                let mut last = None;
                advance(&mut last, first, a, &EntryClass::Original).unwrap();
                assert_eq!(
                    advance(&mut last, second, b, &EntryClass::Original).is_ok(),
                    i < j,
                    "{first}/{a} then {second}/{b}"
                );
            }
        }
    }

    fn allowance(project: &str, borrowed: i128, equity: i128) -> Vec<PostingLine> {
        // At 120,000 cents of eligible plant, each annual basis point
        // earns one cent per month. Split that amount by funding weight.
        let rate = Rational::new(borrowed + equity, 10_000).unwrap();
        let result = compute_afudc(&AfudcInput {
            average_cwip_cents: 120_000,
            ready_for_service_cents: 0,
            short_term_debt_cents: 0,
            short_term_rate: Rational::ZERO,
            long_term_debt_cents: borrowed * 10_000,
            long_term_rate: rate,
            preferred_stock_cents: 0,
            preferred_rate: Rational::ZERO,
            common_equity_cents: equity * 10_000,
            common_equity_rate: rate,
            expansion_state: ExpansionState::Active,
            months_since_milestone: 0,
            cessation_window_months: 12,
        })
        .unwrap();
        assert_eq!(result.borrowed_accrual.minor(), borrowed);
        assert_eq!(result.equity_accrual.minor(), equity);
        build_afudc_post_entry("GasCo", project, "Construction allowance", &result)
            .unwrap()
            .unwrap()
            .lines
    }

    #[test]
    fn funding_components_must_balance_within_each_project() {
        for (borrowed, equity) in [(0, 50), (1, 49), (25, 25), (50, 0)] {
            let mut lines = allowance("proj_a", borrowed, equity);
            let second = lines.len();
            lines.extend(allowance("proj_b", 13, 38));
            let mut entry = PostEntry {
                description: "Synthetic construction allowance".into(),
                source_workflow: None,
                lines,
            };
            assert_eq!(check_plant_or_release("close-afudc", &entry), Ok(()));
            // Keep every credit and both project names. Swapping only the
            // two CWIP debits preserves the trial balance down to the cent.
            let other = entry.lines[second].amount;
            entry.lines[second].amount = entry.lines[0].amount;
            entry.lines[0].amount = other;
            assert_eq!(check_plant_or_release("close-afudc", &entry), Err(INVALID));
        }
    }

    fn charge(code: &str, side: Side, cents: i128, source: &[u8]) -> PostingLine {
        PostingLine {
            entity: "GasCo".into(),
            account: code.into(),
            side,
            amount: UsdMoney::new(cents).as_money(),
            dimensions: BTreeMap::from([
                ("cost_center".into(), "cc_station".into()),
                ("party".into(), "vendor".into()),
            ]),
            ecfr_citation: Some(format!("18 CFR Part 201 Account {code}")),
            memo: Some(format!("mmr:blake3:{}", hash(source))),
        }
    }

    #[test]
    fn consolidated_payable_accepts_distinct_expenses_but_not_split_payees() {
        let mut entry = PostEntry {
            description: "Approved synthetic gas om-transmission".into(),
            source_workflow: Some("RecordBill".into()),
            lines: vec![
                charge("232", Side::Credit, 50, b"total"),
                charge("854", Side::Debit, 30, b"gas"),
                charge("855", Side::Debit, 20, b"power"),
            ],
        };
        assert_eq!(check_charges("om-transmission", &entry), Ok(()));
        assert_eq!(check_charges("om-ag", &entry), Err(INVALID));
        for name in ["party", "cost_center"] {
            let mut moved = entry.clone();
            moved.lines[2]
                .dimensions
                .insert(name.into(), "other".into());
            assert_eq!(check_charges("om-transmission", &moved), Err(INVALID));
        }
        entry.lines[2].account = "854".into();
        entry.lines[2].ecfr_citation = entry.lines[1].ecfr_citation.clone();
        assert_eq!(check_charges("om-transmission", &entry), Err(INVALID));
        entry.lines.pop();
        entry.lines[1].amount = UsdMoney::new(50).as_money();
        assert_eq!(check_charges("om-transmission", &entry), Err(INVALID));
        entry.lines[1].memo = entry.lines[0].memo.clone();
        assert_eq!(check_charges("om-transmission", &entry), Ok(()));
    }
}
