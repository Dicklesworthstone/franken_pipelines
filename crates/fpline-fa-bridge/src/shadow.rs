//! Deterministic money-only shadow executor (`§25.5.2`, `INV-FA-10`).
//!
//! Every fold carries `BasisState::ShadowUncertified` unconditionally and is never authoritative.

use crate::chart::{ChartOfAccounts, validate_dimension_name};
use crate::error::BridgeError;
use crate::outbox::{EntryClass, OutboxDocument, PostEntry, Side};
use fpline_core::hash::hash;
use fpline_money::Ccy;
use std::collections::{BTreeMap, BTreeSet};

/// Non-authoritative basis tag carried on every shadow fold (`INV-FA-10`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BasisState {
    ShadowUncertified,
}

impl BasisState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ShadowUncertified => "ShadowUncertified",
        }
    }
}

/// Accounting period gate (`R5 §B.6`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeriodStatus {
    Open,
    Closed,
}

/// Trial-balance aggregation key `(entity, account, currency)`.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TrialBalanceKey {
    pub entity: String,
    pub account: String,
    pub currency: String,
}

/// Exact minor-unit totals accumulated for one `(entity, account, currency)` bucket.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TrialBalanceRow {
    pub debit_minor: i128,
    pub credit_minor: i128,
}

impl TrialBalanceRow {
    /// Signed net balance (`debit_minor - credit_minor`).
    pub fn net_debit_minor(self) -> Result<i128, BridgeError> {
        self.debit_minor
            .checked_sub(self.credit_minor)
            .ok_or_else(|| BridgeError::Arithmetic("trial-balance net overflow".into()))
    }
}

/// One ordered posting register row produced by `ShadowExecutor::fold`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisterRow {
    /// Applied document that made this row effective.
    pub log_index: usize,
    /// Applied document and zero-based posting line supplying the amount.
    /// On a reversal these refer to the prior live entry. Both indices are
    /// derived from the signed journal and do not change the v1 fold wire.
    pub source_log_index: usize,
    pub source_line_index: usize,
    pub outbox_id: String,
    pub key: String,
    pub entity: String,
    pub account: String,
    pub side: Side,
    pub currency: String,
    pub minor: i128,
    pub dimensions: BTreeMap<String, String>,
    pub reversed: bool,
}

/// Pure fold result of an ordered slice of `FMT-OUTBOX-1` documents.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShadowFold {
    basis_state: BasisState,
    pub chart_id: String,
    pub chart_digest: String,
    pub applied_keys: Vec<String>,
    pub active_keys: BTreeSet<String>,
    pub trial_balance: BTreeMap<TrialBalanceKey, TrialBalanceRow>,
    pub register: Vec<RegisterRow>,
    pub fold_digest: String,
}

impl ShadowFold {
    /// Unconditionally returns `BasisState::ShadowUncertified` (`INV-FA-10`).
    #[must_use]
    pub const fn basis_state(&self) -> BasisState {
        self.basis_state
    }

    #[must_use]
    pub fn balance(&self, entity: &str, account: &str, currency: &str) -> TrialBalanceRow {
        self.trial_balance
            .get(&TrialBalanceKey {
                entity: entity.to_owned(),
                account: account.to_owned(),
                currency: currency.to_owned(),
            })
            .copied()
            .unwrap_or_default()
    }
}

/// Stateless pure shadow executor parameterized by an imported chart and period statuses.
#[derive(Clone, Debug)]
pub struct ShadowExecutor<'a> {
    chart: &'a ChartOfAccounts,
    periods: BTreeMap<String, PeriodStatus>,
}

impl<'a> ShadowExecutor<'a> {
    #[must_use]
    pub fn new(chart: &'a ChartOfAccounts, periods: BTreeMap<String, PeriodStatus>) -> Self {
        Self { chart, periods }
    }

    /// Fold an ordered slice of `OutboxDocument` records strictly in log order.
    ///
    /// Duplicate identical keys are idempotent no-ops; reused keys with a differing body digest
    /// fail closed with `FPLINE-REF-560 KeyConflict` (`alarm = true`).
    pub fn fold(
        &self,
        docs: &[OutboxDocument],
        signing_secret: &str,
    ) -> Result<ShadowFold, BridgeError> {
        let mut seen_digests: BTreeMap<String, String> = BTreeMap::new();
        // Keep the original applied ordinal with the borrowed posting.
        // Duplicate documents do not advance that ordinal.
        let mut applied_entries: BTreeMap<&str, (usize, &PostEntry)> = BTreeMap::new();
        let mut applied_keys: Vec<String> = Vec::new();
        let mut applied_digests: Vec<String> = Vec::new();
        let mut active_keys: BTreeSet<String> = BTreeSet::new();
        let mut slots: BTreeMap<String, (u64, Option<String>)> = BTreeMap::new();
        let mut tb: BTreeMap<TrialBalanceKey, TrialBalanceRow> = BTreeMap::new();
        let mut register: Vec<RegisterRow> = Vec::new();

        for doc in docs {
            doc.verify(signing_secret)?;
            let key_str = doc.body.key.as_str().to_owned();
            if let Some(prev_digest) = seen_digests.get(&key_str) {
                if *prev_digest == doc.body_digest {
                    continue;
                }
                return Err(BridgeError::KeyConflict {
                    key: key_str,
                    existing_digest: prev_digest.clone(),
                    observed_digest: doc.body_digest.clone(),
                });
            }

            let period = doc.body.key.period();
            let eff_period = format!(
                "{:04}-{:02}",
                doc.body.effective_date.year(),
                doc.body.effective_date.month()
            );
            if eff_period != period {
                return Err(BridgeError::InvalidEffectiveDate(format!(
                    "effective_date period `{eff_period}` does not match key period `{period}`"
                )));
            }
            let period_status = self
                .periods
                .get(&period)
                .copied()
                .unwrap_or(PeriodStatus::Open);
            match &doc.body.entry_class {
                EntryClass::Original
                | EntryClass::Withdrawal { .. }
                | EntryClass::Supersession { .. }
                    if period_status == PeriodStatus::Closed =>
                {
                    return Err(BridgeError::ClosedPeriodOriginal { period });
                }
                EntryClass::Adjusting { approvals }
                    if period_status == PeriodStatus::Closed && approvals.is_empty() =>
                {
                    return Err(BridgeError::ApprovalRequiredForAdjusting { period });
                }
                _ => {}
            }

            let applied_ord = applied_keys.len();
            let slot = doc.body.key.slot_id();
            let generation = doc.body.key.generation();
            match (&doc.body.entry_class, slots.get(&slot).cloned()) {
                (EntryClass::Original | EntryClass::Adjusting { .. }, None) if generation == 0 => {
                    let entry = doc.body.entry.as_ref().ok_or_else(|| {
                        BridgeError::InvalidInput("missing PostEntry on Original/Adjusting".into())
                    })?;
                    self.validate_entry(entry)?;
                    let source = (applied_ord, entry);
                    apply_entry(applied_ord, doc, source, &mut tb, &mut register)?;
                    applied_entries.insert(doc.body.key.as_str(), source);
                    active_keys.insert(key_str.clone());
                    slots.insert(slot, (0, Some(key_str.clone())));
                }
                (EntryClass::Original | EntryClass::Adjusting { .. }, Some((prev_gen, None)))
                    if prev_gen.checked_add(1) == Some(generation) =>
                {
                    let entry = doc.body.entry.as_ref().ok_or_else(|| {
                        BridgeError::InvalidInput("missing PostEntry on Original/Adjusting".into())
                    })?;
                    self.validate_entry(entry)?;
                    let source = (applied_ord, entry);
                    apply_entry(applied_ord, doc, source, &mut tb, &mut register)?;
                    applied_entries.insert(doc.body.key.as_str(), source);
                    active_keys.insert(key_str.clone());
                    slots.insert(slot, (generation, Some(key_str.clone())));
                }
                (EntryClass::Original | EntryClass::Adjusting { .. }, Some((_, Some(live)))) => {
                    return Err(BridgeError::DuplicateSlotOriginal(format!(
                        "slot `{slot}` already has live entry `{live}`"
                    )));
                }
                (EntryClass::Withdrawal { target_key, .. }, Some((prev_gen, Some(live))))
                    if prev_gen.checked_add(1) == Some(generation) && live == *target_key =>
                {
                    let prev_entry = applied_entries.get(target_key.as_str()).ok_or_else(|| {
                        BridgeError::InvalidGenTransition(format!(
                            "withdrawal target `{target_key}` missing from fold"
                        ))
                    })?;
                    apply_entry(applied_ord, doc, *prev_entry, &mut tb, &mut register)?;
                    active_keys.remove(target_key);
                    slots.insert(slot, (generation, None));
                }
                (EntryClass::Supersession { supersedes_key, .. }, Some((prev_gen, Some(live))))
                    if prev_gen.checked_add(1) == Some(generation) && live == *supersedes_key =>
                {
                    let prev_entry =
                        applied_entries
                            .get(supersedes_key.as_str())
                            .ok_or_else(|| {
                                BridgeError::InvalidGenTransition(format!(
                                    "supersession target `{supersedes_key}` missing from fold"
                                ))
                            })?;
                    let replacement = doc.body.entry.as_ref().ok_or_else(|| {
                        BridgeError::InvalidInput("missing PostEntry on Supersession".into())
                    })?;
                    self.validate_entry(replacement)?;
                    apply_entry(applied_ord, doc, *prev_entry, &mut tb, &mut register)?;
                    active_keys.remove(supersedes_key);
                    let source = (applied_ord, replacement);
                    apply_entry(applied_ord, doc, source, &mut tb, &mut register)?;
                    applied_entries.insert(doc.body.key.as_str(), source);
                    active_keys.insert(key_str.clone());
                    slots.insert(slot, (generation, Some(key_str.clone())));
                }
                _ => {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "invalid slot/generation sequence at `{key_str}`"
                    )));
                }
            }

            seen_digests.insert(key_str.clone(), doc.body_digest.clone());
            applied_keys.push(key_str);
            applied_digests.push(doc.body_digest.clone());
        }

        let fold_digest = compute_fold_digest(
            self.chart,
            &applied_keys,
            &applied_digests,
            &active_keys,
            &tb,
            &register,
        )?;
        Ok(ShadowFold {
            basis_state: BasisState::ShadowUncertified,
            chart_id: self.chart.id.clone(),
            chart_digest: self.chart.digest.clone(),
            applied_keys,
            active_keys,
            trial_balance: tb,
            register,
            fold_digest,
        })
    }

    fn validate_entry(&self, entry: &PostEntry) -> Result<(), BridgeError> {
        let mut entity_totals: BTreeMap<(&str, &str), (i128, i128)> = BTreeMap::new();
        for line in &entry.lines {
            if line.amount.ccy() != Ccy::Usd {
                return Err(BridgeError::CurrencyMismatch(format!(
                    "M0 shadow executor accepts USD only; account `{}` received {:?}",
                    line.account,
                    line.amount.ccy()
                )));
            }
            let acct = self
                .chart
                .get(&line.account)
                .ok_or_else(|| BridgeError::UnknownAccount(line.account.clone()))?;
            if !acct.leaf {
                return Err(BridgeError::NonLeafAccount(acct.code.clone()));
            }
            if acct.verify {
                let cited = line
                    .ecfr_citation
                    .as_deref()
                    .is_some_and(|c| !c.trim().is_empty() && c.contains("18 CFR"));
                if !cited {
                    return Err(BridgeError::UnverifiedAccountWithoutCitation(
                        acct.code.clone(),
                    ));
                }
            }
            for dk in line.dimensions.keys() {
                validate_dimension_name(dk)?;
            }
            for req in &acct.required_dimensions {
                if !line
                    .dimensions
                    .get(req)
                    .is_some_and(|v| !v.trim().is_empty())
                {
                    return Err(BridgeError::MissingRequiredDimension {
                        account: acct.code.clone(),
                        dimension: req.clone(),
                    });
                }
            }
            let slot = entity_totals
                .entry((line.entity.as_str(), "USD"))
                .or_insert((0, 0));
            match line.side {
                Side::Debit => {
                    slot.0 = slot
                        .0
                        .checked_add(line.amount.minor())
                        .ok_or_else(|| BridgeError::Arithmetic("debit sum overflow".into()))?;
                }
                Side::Credit => {
                    slot.1 = slot
                        .1
                        .checked_add(line.amount.minor())
                        .ok_or_else(|| BridgeError::Arithmetic("credit sum overflow".into()))?;
                }
            }
        }
        for ((entity, ccy), (dr, cr)) in entity_totals {
            if dr != cr {
                return Err(BridgeError::UnbalancedEntry {
                    entity: entity.to_owned(),
                    currency: ccy.to_owned(),
                    debit_minor: dr,
                    credit_minor: cr,
                });
            }
        }
        Ok(())
    }
}

fn apply_entry(
    log_index: usize,
    doc: &OutboxDocument,
    (source_log_index, entry): (usize, &PostEntry),
    tb: &mut BTreeMap<TrialBalanceKey, TrialBalanceRow>,
    register: &mut Vec<RegisterRow>,
) -> Result<(), BridgeError> {
    let reversed = source_log_index != log_index;
    for (source_line_index, line) in entry.lines.iter().enumerate() {
        let effective_side = if reversed {
            match line.side {
                Side::Debit => Side::Credit,
                Side::Credit => Side::Debit,
            }
        } else {
            line.side
        };
        let key = TrialBalanceKey {
            entity: line.entity.clone(),
            account: line.account.clone(),
            currency: "USD".into(),
        };
        let row = tb.entry(key).or_default();
        match effective_side {
            Side::Debit => {
                row.debit_minor = row
                    .debit_minor
                    .checked_add(line.amount.minor())
                    .ok_or_else(|| {
                        BridgeError::Arithmetic("trial balance debit overflow".into())
                    })?;
            }
            Side::Credit => {
                row.credit_minor = row
                    .credit_minor
                    .checked_add(line.amount.minor())
                    .ok_or_else(|| {
                        BridgeError::Arithmetic("trial balance credit overflow".into())
                    })?;
            }
        }
        register.push(RegisterRow {
            log_index,
            source_log_index,
            source_line_index,
            outbox_id: doc.outbox_id.clone(),
            key: doc.body.key.as_str().to_owned(),
            entity: line.entity.clone(),
            account: line.account.clone(),
            side: effective_side,
            currency: "USD".into(),
            minor: line.amount.minor(),
            dimensions: line.dimensions.clone(),
            reversed,
        });
    }
    Ok(())
}

fn push_len(buf: &mut Vec<u8>, len: usize) -> Result<(), BridgeError> {
    let n = u64::try_from(len)
        .map_err(|_| BridgeError::Arithmetic("fold digest length overflow".into()))?;
    buf.extend_from_slice(&n.to_le_bytes());
    Ok(())
}

fn push_field(buf: &mut Vec<u8>, bytes: &[u8]) -> Result<(), BridgeError> {
    push_len(buf, bytes.len())?;
    buf.extend_from_slice(bytes);
    Ok(())
}

fn compute_fold_digest(
    chart: &ChartOfAccounts,
    applied_keys: &[String],
    applied_digests: &[String],
    active_keys: &BTreeSet<String>,
    tb: &BTreeMap<TrialBalanceKey, TrialBalanceRow>,
    register: &[RegisterRow],
) -> Result<String, BridgeError> {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"fpline.shadow_fold.v1\0");
    push_field(&mut buf, BasisState::ShadowUncertified.as_str().as_bytes())?;
    push_field(&mut buf, chart.id.as_bytes())?;
    push_field(&mut buf, chart.digest.as_bytes())?;
    push_len(&mut buf, applied_keys.len())?;
    for (k, d) in applied_keys.iter().zip(applied_digests.iter()) {
        push_field(&mut buf, k.as_bytes())?;
        push_field(&mut buf, d.as_bytes())?;
    }
    push_len(&mut buf, active_keys.len())?;
    for k in active_keys {
        push_field(&mut buf, k.as_bytes())?;
    }
    push_len(&mut buf, tb.len())?;
    for (k, v) in tb {
        push_field(&mut buf, k.entity.as_bytes())?;
        push_field(&mut buf, k.account.as_bytes())?;
        push_field(&mut buf, k.currency.as_bytes())?;
        buf.extend_from_slice(&v.debit_minor.to_le_bytes());
        buf.extend_from_slice(&v.credit_minor.to_le_bytes());
    }
    push_len(&mut buf, register.len())?;
    for r in register {
        push_len(&mut buf, r.log_index)?;
        push_field(&mut buf, r.outbox_id.as_bytes())?;
        push_field(&mut buf, r.key.as_bytes())?;
        push_field(&mut buf, r.entity.as_bytes())?;
        push_field(&mut buf, r.account.as_bytes())?;
        push_field(&mut buf, r.side.as_str().as_bytes())?;
        push_field(&mut buf, r.currency.as_bytes())?;
        buf.extend_from_slice(&r.minor.to_le_bytes());
        push_len(&mut buf, r.dimensions.len())?;
        for (dk, dv) in &r.dimensions {
            push_field(&mut buf, dk.as_bytes())?;
            push_field(&mut buf, dv.as_bytes())?;
        }
        buf.push(u8::from(r.reversed));
    }
    Ok(format!("blake3:{}", hash(&buf).to_hex()))
}
