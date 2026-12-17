//! Changes between approved workpapers, computed solely from the shadow
//! register. A workpaper can replace several slots, or post nothing at all.
use super::*;
use fpline_fa_bridge::{RegisterRow, Side};

const MISMATCH: &str = "513 correction does not match approved posting history";
const OVERFLOW: &str = "correction amount overflow";

pub(super) struct History {
    pub(super) corrections: Vec<J>,
    pub(super) latest_summary: String,
    reversed: BTreeMap<usize, usize>,
}

#[derive(Default)]
struct Change<'a> {
    net: i128,
    allocations: BTreeMap<&'a BTreeMap<String, String>, i128>,
}

impl History {
    /// Each boundary is the exclusive end of the workpaper's receipts in
    /// applied order. Slot generations advance independently of workpapers.
    pub(super) fn from_fold(
        cuts: &[(Workpaper, usize)],
        receipts: &[J],
        fold: &ShadowFold,
        trial: &basis::Trial,
    ) -> Checked<Self> {
        let mut start = 0;
        let mut corrections = Vec::new();
        let mut latest_summary = String::new();
        let mut running = BTreeMap::<&str, i128>::new();
        let mut lines = fold.register.iter().peekable();
        for (paper, end) in cuts {
            let mut postings = Vec::new();
            let digest = J::string(paper.source_digest.to_hex());
            let ledger = J::string(paper.ledger.to_hex());
            let approval = J::string(paper.approval.to_string());
            let locator = J::string(paper.locator.to_string());
            let mut accounts = BTreeMap::<&str, Change<'_>>::new();
            for (offset, receipt) in receipts
                .get(start..*end)
                .ok_or(MISMATCH)?
                .iter()
                .enumerate()
            {
                let index = start + offset;
                let key = fold.applied_keys.get(index).ok_or(MISMATCH)?;
                if receipt.get("workpaper_digest") != Some(&digest)
                    || receipt.get("ledger") != Some(&ledger)
                    || receipt.get("approval") != Some(&approval)
                    || receipt.get("workpaper") != Some(&locator)
                {
                    return Err(MISMATCH);
                }
                let prior = trial
                    .reversed
                    .get(&index)
                    .map(|i| {
                        fold.applied_keys
                            .get(*i)
                            .map(String::as_str)
                            .ok_or(MISMATCH)
                    })
                    .transpose()?;
                let withdrawal = receipt.get("amount_cents") == Some(&money(0));
                if withdrawal != receipt.get("withdraws").is_some()
                    || withdrawal && receipt.get("withdraws").and_then(J::as_str) != prior
                    || receipt
                        .get("supersedes")
                        .is_some_and(|v| v.as_str() != prior)
                {
                    return Err(MISMATCH);
                }
                let action = if withdrawal {
                    "withdraw"
                } else if prior.is_some() {
                    "replace"
                } else {
                    "post"
                };
                postings.push(obj([
                    ("key", J::string(key)),
                    ("action", J::string(action)),
                    ("prior_key", prior.map_or(J::Null, J::string)),
                ]));
                // The shadow already flips the side of a reversal.
                while let Some(line) = lines.next_if(|l| l.log_index == index) {
                    let amount = match line.side {
                        Side::Debit => line.minor,
                        Side::Credit => line.minor.checked_neg().ok_or(OVERFLOW)?,
                    };
                    let change = accounts.entry(&line.account).or_default();
                    change.net = change.net.checked_add(amount).ok_or(OVERFLOW)?;
                    if !line.dimensions.is_empty() {
                        let n = change.allocations.entry(&line.dimensions).or_default();
                        *n = n.checked_add(amount).ok_or(OVERFLOW)?;
                    }
                }
            }
            start = *end;
            let mut changes = Vec::new();
            if paper.generation > 0 {
                latest_summary = format!(
                    "\nWorkpaper correction {} · net debit changes in USD cents",
                    paper.generation
                );
            }
            for (account, change) in accounts {
                let balance = running.entry(account).or_default();
                let before = *balance;
                *balance = before.checked_add(change.net).ok_or(OVERFLOW)?;
                if paper.generation == 0
                    || change.net == 0 && change.allocations.values().all(|v| *v == 0)
                {
                    continue;
                }
                latest_summary.push_str(&format!(
                    "\n  {account} · {before} to {balance} (change {})",
                    change.net
                ));
                // A flat account can conceal a transfer between projects,
                // counterparties or cost centers. Preserve both changes.
                let allocations: Vec<_> = change
                    .allocations
                    .into_iter()
                    .filter(|(_, n)| *n != 0)
                    .map(|(dims, n)| {
                        latest_summary.push_str(" ·");
                        for (key, value) in dims {
                            latest_summary.push_str(&format!(" {key} {value}"));
                        }
                        latest_summary.push_str(&format!(" {n}"));
                        obj([
                            (
                                "dimensions",
                                J::Object(
                                    dims.iter()
                                        .map(|(k, v)| (k.clone(), J::string(v)))
                                        .collect(),
                                ),
                            ),
                            ("change_cents", money(n)),
                        ])
                    })
                    .collect();
                changes.push(obj([
                    ("account", J::string(account)),
                    ("before_cents", money(before)),
                    ("change_cents", money(change.net)),
                    ("after_cents", money(*balance)),
                    ("allocations", J::Array(allocations)),
                ]));
            }
            if let Some(replaced) = paper.replaces {
                if changes.is_empty() {
                    latest_summary.push_str(" · no changes");
                }
                corrections.push(obj([
                    ("generation", J::unsigned(paper.generation)),
                    ("workpaper", locator),
                    ("workpaper_digest", digest),
                    ("replaces", J::string(replaced.to_hex())),
                    ("approval", approval),
                    ("ledger", ledger),
                    ("postings", J::Array(postings)),
                    ("accounts", J::Array(changes)),
                ]));
            }
        }
        if start != receipts.len()
            || lines.next().is_some()
            || running.len() != trial.movements.len()
            || running
                .iter()
                .any(|(k, n)| trial.movements.get(*k).map(|m| m.minor()) != Some(*n))
        {
            return Err(MISMATCH);
        }
        Ok(Self {
            corrections,
            latest_summary,
            reversed: trial.reversed.clone(),
        })
    }

    pub(super) fn explain(&self, line: &RegisterRow, receipts: &[J], row: &mut Map) -> Checked<()> {
        let index = if line.reversed {
            *self.reversed.get(&line.log_index).ok_or(MISMATCH)?
        } else {
            line.log_index
        };
        let source = receipts.get(index).ok_or(MISMATCH)?;
        if let Some(split) = source.get("by_agreement_cents") {
            row.insert("by_agreement_cents".into(), split.clone());
        }
        for (name, field) in [
            ("source_key", "key"),
            ("source_workpaper_digest", "workpaper_digest"),
        ] {
            let value = source.get(field).ok_or(MISMATCH)?;
            if row.get(name).is_some_and(|v| v != value) {
                return Err(MISMATCH);
            }
            row.insert(name.into(), value.clone());
        }
        Ok(())
    }
}
