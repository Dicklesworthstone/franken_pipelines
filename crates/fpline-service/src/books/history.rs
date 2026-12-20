//! Changes between approved workpapers, computed solely from the shadow
//! register. A workpaper can replace several slots, or post nothing at all.
use super::*;
use fpline_fa_bridge::{EntryClass, RegisterRow, Side, month};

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

// Both the live workpaper and the authenticated export supply these
// boundaries. The register is the only source of monetary movements.
struct Cut {
    generation: u64,
    locator: J,
    digest: J,
    ledger: J,
    approval: J,
    replaces: Option<Digest>,
    end: usize,
}

fn posting(key: &str, prior: Option<&str>, withdrawal: bool) -> J {
    let action = if withdrawal {
        "withdraw"
    } else if prior.is_some() {
        "replace"
    } else {
        "post"
    };
    obj([
        ("key", J::string(key)),
        ("action", J::string(action)),
        ("prior_key", prior.map_or(J::Null, J::string)),
    ])
}

/// Replay even the earlier approvals to carry forward their account balances.
/// OutboxLog and ShadowExecutor have already checked each reversal target.
pub(crate) fn signed_corrections(verified: &month::Verified) -> Checked<Vec<J>> {
    let cuts = verified.approvals.iter().map(|cut| Cut {
        generation: cut.generation as u64,
        locator: J::string(&cut.workpaper),
        digest: J::string(cut.workpaper_digest.to_hex()),
        ledger: J::string(cut.ledger.to_hex()),
        approval: J::string(&cut.approval),
        replaces: cut.replaces,
        end: cut.document_range.end,
    });
    let (rows, _) = History::project(
        cuts,
        &verified.fold,
        &mut BTreeMap::new(),
        |_, index, key| {
            let body = &verified.documents.get(index).ok_or(MISMATCH)?.body;
            if body.key.as_str() != key {
                return Err(MISMATCH);
            }
            Ok(match &body.entry_class {
                EntryClass::Original => posting(key, None, false),
                EntryClass::Withdrawal { target_key, .. } => posting(key, Some(target_key), true),
                EntryClass::Supersession { supersedes_key, .. } => {
                    posting(key, Some(supersedes_key), false)
                }
                EntryClass::Adjusting { .. } => return Err(MISMATCH),
            })
        },
    )?;
    Ok(rows)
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
        if receipts.len() != fold.applied_keys.len() {
            return Err(MISMATCH);
        }
        let cuts = cuts.iter().map(|(paper, end)| Cut {
            generation: paper.generation,
            locator: J::string(paper.locator.as_str()),
            digest: J::string(paper.source_digest.to_hex()),
            ledger: J::string(paper.ledger.to_hex()),
            approval: J::string(paper.approval.as_str()),
            replaces: paper.replaces,
            end: *end,
        });
        let mut running = BTreeMap::<&str, i128>::new();
        let (corrections, latest_summary) =
            Self::project(cuts, fold, &mut running, |paper, index, key| {
                let receipt = receipts.get(index).ok_or(MISMATCH)?;
                if receipt.get("workpaper_digest") != Some(&paper.digest)
                    || receipt.get("ledger") != Some(&paper.ledger)
                    || receipt.get("approval") != Some(&paper.approval)
                    || receipt.get("workpaper") != Some(&paper.locator)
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
                Ok(posting(key, prior, withdrawal))
            })?;
        if running.len() != trial.movements.len()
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

    fn project<'a>(
        cuts: impl Iterator<Item = Cut>,
        fold: &'a ShadowFold,
        running: &mut BTreeMap<&'a str, i128>,
        mut receipt: impl FnMut(&Cut, usize, &str) -> Checked<J>,
    ) -> Checked<(Vec<J>, String)> {
        let mut start = 0;
        let mut corrections = Vec::new();
        let mut latest_summary = String::new();
        let mut lines = fold.register.iter().peekable();
        for paper in cuts {
            let mut postings = Vec::new();
            let mut accounts = BTreeMap::<&str, Change<'_>>::new();
            let keys = fold.applied_keys.get(start..paper.end).ok_or(MISMATCH)?;
            for (offset, key) in keys.iter().enumerate() {
                let index = start + offset;
                postings.push(receipt(&paper, index, key)?);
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
            start = paper.end;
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
                    ("workpaper", paper.locator),
                    ("workpaper_digest", paper.digest),
                    ("replaces", J::string(replaced.to_hex())),
                    ("approval", paper.approval),
                    ("ledger", paper.ledger),
                    ("postings", J::Array(postings)),
                    ("accounts", J::Array(changes)),
                ]));
            }
        }
        if start != fold.applied_keys.len() || lines.next().is_some() {
            return Err(MISMATCH);
        }
        Ok((corrections, latest_summary))
    }

    pub(super) fn explain(&self, line: &RegisterRow, receipts: &[J], row: &mut Map) -> Checked<()> {
        let index = if line.reversed {
            *self.reversed.get(&line.log_index).ok_or(MISMATCH)?
        } else {
            line.log_index
        };
        // Trial reconstructed the live slots independently of the executor.
        if line.source_log_index != index {
            return Err(MISMATCH);
        }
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
