//! Compare period movements with an independently supplied GAAP schedule.
//! The schedule sits beside the month so it can bind the approved digest
//! without changing the workpaper or any posting in the FERC fold.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::basis::{REASONS, gas_movements};
use fpline_envelope::json;
use fpline_fa_bridge::{OutboxKey, Side, TrialBalanceKey, TrialBalanceRow};
use fpline_money::UsdMoney;
use std::collections::BTreeSet;

const BAD_FOLD: &str = "513 trial balance does not match register";
const OVERFLOW: &str = "trial balance overflow";
const POLICY: &str = "pol_gas_presentation_v1";

pub(super) struct Comparison {
    pub(super) detail: J,
    pub(super) witness: Option<Digest>,
    pub(super) summary: String,
}

fn correction(diff: &fpline_books::basis::Difference) -> String {
    let account = diff
        .account
        .as_deref()
        .map(|a| format!(" for account {a}"))
        .unwrap_or_default();
    let action = match diff.kind {
        "missing_account" => "Supply the missing movement, including zero if applicable.",
        "unexpected_account" => "Remove the extra account or document its adjustment.",
        "unsupported_reason" => "Use a reason supported by the gas presentation policy.",
        "duplicate_reason" => "Supply one entry for each adjustment reason.",
        "source_credit_exceeded" => "Limit the transfer to the available net credit.",
        "nonpositive_amount" => "Supply a positive adjustment in cents.",
        _ => "Check the signed movement and its supporting adjustments.",
    };
    format!("FERC and GAAP movements disagree{account}. {action}")
}

fn fingerprint(v: &J) -> Checked<Digest> {
    Ok(hash(
        &json::encode(v).map_err(|_| "invalid basis comparison")?,
    ))
}

fn add(row: &mut TrialBalanceRow, side: Side, amount: i128) -> Checked<()> {
    let value = match side {
        Side::Debit => &mut row.debit_minor,
        Side::Credit => &mut row.credit_minor,
    };
    *value = value.checked_add(amount).ok_or(OVERFLOW)?;
    Ok(())
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Trial {
    pub(super) movements: BTreeMap<String, UsdMoney>,
    pub(super) gross: i128,
    // Applied posting index -> the original posting it actually reversed.
    pub(super) reversed: BTreeMap<usize, usize>,
}

/// Rebuild gross turnover, retaining zero-net accounts. Each reversal and
/// replacement must separately balance, even when they share a posting key.
pub(super) fn trial(p: &Workpaper, fold: &ShadowFold, receipts: &[J]) -> Checked<Trial> {
    let mut rows = BTreeMap::new();
    let mut groups = BTreeMap::new();
    let mut total = TrialBalanceRow::default();
    if fold.basis_state().as_str() != BASIS || receipts.len() != fold.applied_keys.len() {
        return Err(BAD_FOLD);
    }
    let mut legs = BTreeMap::new();
    for line in &fold.register {
        if line.entity != p.book.entity
            || line.currency != "USD"
            || line.minor <= 0
            || fold.applied_keys.get(line.log_index) != Some(&line.key)
        {
            return Err(BAD_FOLD);
        }
        let key = TrialBalanceKey {
            account: line.account.clone(),
            entity: line.entity.clone(),
            currency: line.currency.clone(),
        };
        add(rows.entry(key).or_default(), line.side, line.minor)?;
        add(
            groups.entry((line.log_index, line.reversed)).or_default(),
            line.side,
            line.minor,
        )?;
        legs.entry((line.log_index, line.reversed))
            .or_insert_with(Vec::new)
            .push((
                &line.account,
                &line.dimensions,
                (line.side == Side::Debit) != line.reversed,
                line.minor,
            ));
        add(&mut total, line.side, line.minor)?;
    }
    if rows != fold.trial_balance
        || total.debit_minor != total.credit_minor
        || groups.values().any(|r| r.debit_minor != r.credit_minor)
    {
        return Err(BAD_FOLD);
    }
    // Match reversal legs to the previous live slot, even if both accounts
    // would still net to the same amount under a wrong-party correction.
    let mut active = BTreeMap::new();
    let mut reversed = BTreeMap::new();
    for (i, (raw, receipt)) in fold.applied_keys.iter().zip(receipts).enumerate() {
        let key = OutboxKey::parse(raw).map_err(|_| BAD_FOLD)?;
        let slot = key.slot_id();
        let prior = active.remove(&slot);
        let original = groups.get(&(i, false)).map_or(0, |v| v.debit_minor);
        if key.entity() != p.book.entity
            || key.book() != p.book.id
            || key.period() != p.period.to_string()
            || receipt.get("key").and_then(J::as_str) != Some(raw.as_str())
            || cents(receipt.get("amount_cents").ok_or(BAD_FOLD)?)?.minor() != original
            || (original == 0 && prior.is_none())
            || legs.get(&(i, true)) != prior.and_then(|old| legs.get(&(old, false)))
        {
            return Err(BAD_FOLD);
        }
        if let Some(old) = prior {
            reversed.insert(i, old);
        }
        if original != 0 {
            active.insert(slot, i);
        }
    }
    if active.len() != fold.active_keys.len()
        || active
            .values()
            .any(|i| !fold.active_keys.contains(&fold.applied_keys[*i]))
    {
        return Err(BAD_FOLD);
    }
    let mut movements = BTreeMap::new();
    for (key, row) in &fold.trial_balance {
        movements.insert(
            key.account.clone(),
            UsdMoney::new(row.net_debit_minor().map_err(|_| OVERFLOW)?),
        );
    }
    Ok(Trial {
        movements,
        gross: total.debit_minor,
        reversed,
    })
}

pub(super) fn compare(
    input: &J,
    p: &Workpaper,
    fold: &ShadowFold,
    trial: &Trial,
) -> Checked<Comparison> {
    let wrapped = fields(input, &["document", "digest"])?;
    let document = &wrapped["document"];
    let pin = digest(&wrapped["digest"])?;
    if fingerprint(document)? != pin {
        return Err("basis comparison digest mismatch");
    }
    let doc = fields(
        document,
        &[
            "policy",
            "book",
            "period",
            "ledger",
            "workpaper_digest",
            "reviewer",
            "approval",
            "source_digest",
            "accounts",
            "adjustments",
        ],
    )?;
    let reviewer = id(&doc["reviewer"])?;
    let approval = id(&doc["approval"])?;
    let source = digest(&doc["source_digest"])?;
    if p.book.id != "bk_gas"
        || text(&doc["book"])? != p.book.id
        || text(&doc["period"])? != p.period.to_string()
        || text(&doc["policy"])? != POLICY
        || digest(&doc["ledger"])? != p.ledger
        || digest(&doc["workpaper_digest"])? != p.source_digest
        || source == p.source_digest
        || source == p.ledger
        || approval == p.approval
    {
        return Err("stale or mis-scoped basis comparison");
    }
    let reported = array(&doc["accounts"])?;
    let entries = array(&doc["adjustments"])?;
    if reported.len() > 128 || entries.len() > 128 {
        return Err("516 EntryBudgetExceeded");
    }
    let mut gaap = BTreeMap::new();
    for value in reported {
        let row = fields(value, &["account", "net_debit_cents"])?;
        let account = id(&row["account"])?;
        if gaap
            .insert(account.to_string(), cents(&row["net_debit_cents"])?)
            .is_some()
        {
            return Err("duplicate basis comparison account");
        }
    }
    let mut changes = Vec::new();
    let mut evidence = BTreeSet::from([source, p.source_digest, p.ledger]);
    for value in entries {
        let row = fields(value, &["reason", "amount_cents", "source_digest"])?;
        if !evidence.insert(digest(&row["source_digest"])?) {
            return Err("duplicate basis adjustment evidence");
        }
        changes.push((id(&row["reason"])?, cents(&row["amount_cents"])?));
    }
    // A preview can legitimately have no entries. It cannot supply a
    // trial-balance witness even if a comparison also reports zero.
    if trial.movements.is_empty() {
        return Err(BAD_FOLD);
    }
    let gross = trial.gross;
    let mut detail = Map::from([
        ("policy".into(), J::string(POLICY)),
        ("digest".into(), J::string(pin.to_hex())),
        (
            "reasons_digest".into(),
            J::string(hash(REASONS.as_bytes()).to_hex()),
        ),
        (
            "workpaper_digest".into(),
            J::string(p.source_digest.to_hex()),
        ),
        ("fold_digest".into(), J::string(&fold.fold_digest)),
        ("reviewer".into(), J::string(reviewer.to_string())),
        ("approval".into(), J::string(approval.to_string())),
        ("source_digest".into(), J::string(source.to_hex())),
    ]);
    let checked = match gas_movements(&trial.movements, &gaap, &changes) {
        Ok(rows) => rows,
        Err(diff) if diff.error == fpline_books::Error::UnreasonedBridge => {
            let summary = correction(&diff);
            // A well-formed comparison may disagree. Preserve the FERC fold
            // for diagnosis but withhold the comparison and the task witness.
            detail.insert("status".into(), J::string("unreconciled"));
            detail.insert("refusal".into(), J::string("FPLINE-REF-514"));
            detail.insert(
                "first_difference".into(),
                obj([
                    ("kind", J::string(diff.kind)),
                    ("account", diff.account.map_or(J::Null, J::string)),
                ]),
            );
            return Ok(Comparison {
                detail: J::Object(detail),
                witness: None,
                summary,
            });
        }
        Err(_) => return Err("invalid basis arithmetic or policy"),
    };
    let mut summary = format!(
        "FERC and GAAP movements reconciled · {} accounts · gross debits and credits {gross} USD cents each",
        checked.len()
    );
    let mut rows = Vec::new();
    for (account, movement) in checked {
        if !movement.reasons.is_empty() {
            let adjustments = movement
                .reasons
                .iter()
                .map(|(reason, value)| format!("{reason} {:+}", value.minor()))
                .collect::<Vec<_>>()
                .join(", ");
            summary.push_str(&format!(
                "\n  {account} · FERC {} · {adjustments} · GAAP {} USD cents",
                movement.ferc.minor(),
                movement.gaap.minor()
            ));
        }
        let reasons = movement
            .reasons
            .into_iter()
            .map(|(id, value)| (id.to_string(), money(value.minor())))
            .collect();
        rows.push(obj([
            ("account", J::string(account)),
            ("ferc_net_debit_cents", money(movement.ferc.minor())),
            ("adjustments", J::Object(reasons)),
            ("gaap_net_debit_cents", money(movement.gaap.minor())),
        ]));
    }
    detail.extend([
        ("status".into(), J::string("reconciled")),
        ("gross_debit_cents".into(), money(gross)),
        ("gross_credit_cents".into(), money(gross)),
        ("accounts".into(), J::Array(rows)),
        ("adjustments".into(), doc["adjustments"].clone()),
    ]);
    let detail = J::Object(detail);
    Ok(Comparison {
        witness: Some(fingerprint(&detail)?),
        detail,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::ScopeId;
    use fpline_fa_bridge::{ChartOfAccounts, OutboxLog, ShadowExecutor};
    use fpline_formats::outbox::UsdTransfer;
    use fpline_time::Month;

    #[test]
    fn replacement_turnover_must_match_both_receipts_and_the_reversed_party() {
        let secret = hash(b"synthetic comparison").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let p = Workpaper {
            locator: ScopeId::parse("wkp_march").unwrap(),
            policy: ScopeId::parse("pol_aram").unwrap(),
            approval: ScopeId::parse("approval_march").unwrap(),
            ledger: hash(b"march ledger"),
            period: Month::new(2027, 3).unwrap(),
            book: books()
                .unwrap()
                .into_iter()
                .find(|b| b.id == "bk_gas")
                .unwrap(),
            source_digest: hash(b"approved correction"),
            generation: 1,
            replaces: Some(hash(b"approved first")),
        };
        let first = Workpaper {
            locator: ScopeId::parse("wkp_original").unwrap(),
            approval: ScopeId::parse("approval_original").unwrap(),
            ledger: hash(b"original march ledger"),
            source_digest: p.replaces.unwrap(),
            generation: 0,
            replaces: None,
            ..p.clone()
        };
        p.check(Some(&first)).unwrap();
        let mut receipts = Vec::new();
        let mut prior = None;
        for (generation, cents) in [560, 580].into_iter().enumerate() {
            let paper = if generation == 0 { &first } else { &p };
            let t = UsdTransfer {
                key: format!(
                    "fpline1:sho.deplocal.1:fa.close-adit:{}:{}.{}:PM{}:g{generation}",
                    p.book.id, p.book.entity, p.book.system, p.period
                ),
                effective_date: p.period.end_inclusive().to_string(),
                locator: paper.locator.to_string(),
                workpaper: paper.source_digest,
                ledger_vintage: paper.ledger,
                approval: paper.approval.to_string(),
                policy: p.policy.to_string(),
                predecessor: log.head_digest().to_owned(),
                supersedes: prior,
                debit: "282".into(),
                credit: "254".into(),
                debit_citation: "18 CFR Part 201, account 282, paragraph A".into(),
                credit_citation: "18 CFR Part 201, account 254, paragraph A".into(),
                cents,
            };
            let (key, receipt) = replay::append(&mut log, &secret, t, Map::new(), None).unwrap();
            prior = Some(key);
            receipts.push(receipt);
        }
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let mut fold = ShadowExecutor::new(&chart, BTreeMap::new())
            .fold(log.documents(), &secret)
            .unwrap();
        let checked = trial(&p, &fold, &receipts).unwrap();
        let net = &checked.movements;
        assert_eq!(checked.reversed, BTreeMap::from([(1, 0)]));
        assert_eq!(
            (checked.gross, net["282"].minor(), net["254"].minor()),
            (1700, 580, -580)
        );
        let mut cuts = [(first.clone(), 1), (p.clone(), 2)];
        let history = history::History::from_fold(&cuts, &receipts, &fold, &checked).unwrap();
        assert_eq!(history.corrections.len(), 1);
        let change = &history.corrections[0];
        assert_eq!(
            change.get("replaces"),
            Some(&J::string(first.source_digest.to_hex()))
        );
        let accounts = array(change.get("accounts").unwrap()).unwrap();
        assert_eq!(accounts.len(), 2);
        for (row, (account, before, delta, after)) in accounts
            .iter()
            .zip([("254", -560, -20, -580), ("282", 560, 20, 580)])
        {
            assert_eq!(row.get("account"), Some(&J::string(account)));
            assert_eq!(row.get("before_cents"), Some(&money(before)));
            assert_eq!(row.get("change_cents"), Some(&money(delta)));
            assert_eq!(row.get("after_cents"), Some(&money(after)));
        }
        for line in fold.register.iter().filter(|r| r.log_index == 1) {
            let mut row = Map::new();
            history.explain(line, &receipts, &mut row).unwrap();
            let expected = if line.reversed { &first } else { &p };
            assert_eq!(
                row["source_workpaper_digest"],
                J::string(expected.source_digest.to_hex())
            );
        }
        // An otherwise valid posting stream cannot be shifted into a
        // different workpaper or attributed to a different reviewer.
        cuts[0].1 = 0;
        assert!(history::History::from_fold(&cuts, &receipts, &fold, &checked).is_err());
        cuts[0].1 = 1;
        cuts[1].0.approval = first.approval;
        assert!(history::History::from_fold(&cuts, &receipts, &fold, &checked).is_err());
        assert_eq!(trial(&p, &fold, &receipts[..1]), Err(BAD_FOLD));
        let reversed = fold.register.iter().position(|r| r.reversed).unwrap();
        let original = fold.register[reversed].clone();
        fold.register[reversed]
            .dimensions
            .insert("party".into(), "wrong".into());
        assert_eq!(trial(&p, &fold, &receipts), Err(BAD_FOLD));
        fold.register[reversed] = original;
        let row = fold.trial_balance.values_mut().next().unwrap();
        row.debit_minor += 1;
        row.credit_minor += 1;
        assert_eq!(trial(&p, &fold, &receipts), Err(BAD_FOLD));
        // Raising both new legs and their account totals keeps the register
        // balanced, but no longer matches the approved replacement amount.
        for row in fold.trial_balance.values_mut() {
            *row = TrialBalanceRow::default();
        }
        for line in &mut fold.register {
            if line.log_index == 1 && !line.reversed {
                line.minor += 1;
            }
            let key = TrialBalanceKey {
                account: line.account.clone(),
                entity: line.entity.clone(),
                currency: line.currency.clone(),
            };
            add(
                fold.trial_balance.get_mut(&key).unwrap(),
                line.side,
                line.minor,
            )
            .unwrap();
        }
        assert_eq!(trial(&p, &fold, &receipts), Err(BAD_FOLD));
    }
}
