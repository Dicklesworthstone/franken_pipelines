//! Follow each exposed original bill to its shipper's two reserve legs.
use super::{
    AgreementSettlement, BTreeMap, BTreeSet, Checked, Digest, OutboxDocument, PostEntry, Side,
    TRANSPORT, V, cents, encode_sorted, field, hash, settlement::Billing, verify_measured_close,
};
use crate::EntryClass;
use fpline_core::hash::Hasher;
use fpline_time::Month;

#[derive(Debug, Eq, PartialEq)]
pub enum RefundState {
    Unapproved,
    Accrued(VerifiedRefund),
    /// Keep the reversal receipt and its target through later reapprovals.
    Withdrawn {
        key: String,
        withdraws: String,
    },
}

#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedRefund {
    pub key: String,
    pub through: String,
    pub agreements: BTreeMap<String, RefundItem>,
    pub by_shipper_cents: BTreeMap<String, i128>,
    pub principal_cents: i128,
    pub interest_cents: i128,
    pub total_cents: i128,
}

#[derive(Debug, Eq, PartialEq)]
pub struct RefundItem {
    pub shipper: String,
    pub filing: String,
    pub bill_root: Digest,
    pub principal_cents: i128,
    pub interest_cents: i128,
    pub total_cents: i128,
}

// Every bill fits inside the bounded 1 MiB export, hence exactly one
// 4 MiB FMT-CAS-1 chunk. Its root is leaf zero, with no internal nodes.
fn bill_root(bill: &V) -> Checked<Digest> {
    let raw = encode_sorted(bill).map_err(|_| TRANSPORT)?;
    let size = u32::try_from(raw.len()).map_err(|_| TRANSPORT)?;
    if size > 4 * 1024 * 1024 {
        return Err(TRANSPORT);
    }
    Ok(Hasher::new()
        .update(b"fpline.cas.v1.leaf\0")
        .update(&0_u32.to_le_bytes())
        .update(&size.to_le_bytes())
        .update(hash(&raw).as_bytes())
        .finalize())
}

fn read_item(
    bill: &V,
    row: &V,
    billing: &Billing<'_>,
    paid: &AgreementSettlement,
    through: &str,
) -> Checked<RefundItem> {
    let [original] = paid.bills.as_slice() else {
        return Err(TRANSPORT);
    };
    let close = billing
        .source
        .get("boundaries")
        .and_then(|v| v.get(&paid.boundary))
        .ok_or(TRANSPORT)?;
    let money = bill.get("money_summary").ok_or(TRANSPORT)?;
    let tracker = row.get("true_up");
    if bill_root(bill)? != original.cas_root
        || field(bill, "reference")? != original.reference
        || field(bill, "agreement")? != field(row, "agreement")?
        || field(bill, "world")? != field(billing.source, "world")?
        || field(bill, "system")? != billing.system
        || field(bill, "production_month")? != field(billing.source, "production_month")?
        || field(bill, "plan_digest")? != billing.meter_plan.to_hex()
        || field(bill, "close_root")? != field(close, "billing_close_root")?
        || bill.get("true_up_root") != tracker.and_then(|v| v.get("cas_root"))
        || bill.get("true_up_ref") != tracker.and_then(|v| v.get("reference"))
        || field(bill, "evidence_class")? != "synthetic"
        || field(bill, "status")? != "prepared"
        || bill.get("issued") != Some(&V::Bool(false))
        || bill.get("posted") != Some(&V::Bool(false))
        || bill.get("adjustment_of").is_some()
        || field(money, "currency")? != "USD"
        || field(money, "component")? != "transport"
        || cents(money.get("minor").ok_or(TRANSPORT)?)? != original.delta_cents
        || bill.get("lines") != bill.get("cumulative")
        || bill.get("cumulative") != row.get("cumulative")
        || bill.get("refund_exposures") != row.get("refund_exposures")
    {
        return Err(TRANSPORT);
    }
    let Some(V::Array(exposures)) = bill.get("refund_exposures") else {
        return Err(TRANSPORT);
    };
    let [V::String(filing)] = exposures.as_slice() else {
        return Err(TRANSPORT);
    };
    let provision = bill.get("refund_provision").ok_or(TRANSPORT)?;
    let amount = |name| cents(provision.get(name).ok_or(TRANSPORT)?);
    let principal = amount("principal_cents")?;
    let interest = amount("interest_cents")?;
    let total = amount("total_cents")?;
    if filing.is_empty()
        || field(provision, "through")? != through
        || field(provision, "method")? != "synthetic_act_365_inclusive"
        || principal == 0
        || principal > original.delta_cents
        || principal.checked_add(interest) != Some(total)
    {
        return Err(TRANSPORT);
    }
    Ok(RefundItem {
        shipper: field(bill, "shipper")?.into(),
        filing: filing.clone(),
        bill_root: original.cas_root,
        principal_cents: principal,
        interest_cents: interest,
        total_cents: total,
    })
}

fn check_legs(entry: &PostEntry, parties: &BTreeMap<String, i128>) -> Checked<()> {
    if parties.is_empty() || parties.len() > 16 || entry.lines.len() != 2 * parties.len() {
        return Err(TRANSPORT);
    }
    for (party, amount) in parties {
        for (side, code) in [(Side::Debit, "496"), (Side::Credit, "229")] {
            let leg = entry
                .lines
                .iter()
                .find(|l| l.side == side && l.dimensions.get("party") == Some(party))
                .ok_or(TRANSPORT)?;
            let citation = format!("18 CFR Part 201 Account {code}");
            if leg.account != code
                || leg.amount.minor() != *amount
                || leg.dimensions.len() != 1
                || leg.ecfr_citation.as_deref() != Some(citation.as_str())
            {
                return Err(TRANSPORT);
            }
        }
    }
    Ok(())
}

fn shipper_totals(agreements: &BTreeMap<String, RefundItem>) -> Checked<BTreeMap<String, i128>> {
    let mut parties = BTreeMap::<String, i128>::new();
    for item in agreements.values() {
        let party = parties.entry(item.shipper.clone()).or_default();
        *party = party.checked_add(item.total_cents).ok_or(TRANSPORT)?;
    }
    Ok(parties)
}

fn accrue(
    bills: &V,
    billing: &Billing<'_>,
    paid: &BTreeMap<String, AgreementSettlement>,
    doc: &OutboxDocument,
    gross: i128,
) -> Checked<VerifiedRefund> {
    let V::Object(records) = bills else {
        return Err(TRANSPORT);
    };
    let Some(V::Array(rows)) = billing.source.get("agreements") else {
        return Err(TRANSPORT);
    };
    // The service requires a current balance for the whole population,
    // even for paid agreements with no exposure and no priced fuel.
    let Some(V::Object(boundaries)) = billing.source.get("boundaries") else {
        return Err(TRANSPORT);
    };
    let covered: BTreeSet<_> = paid.values().map(|a| a.boundary.as_str()).collect();
    if covered.len() != boundaries.len() {
        return Err(TRANSPORT);
    }
    for (id, close) in boundaries {
        if !covered.contains(id.as_str()) {
            return Err(TRANSPORT);
        }
        verify_measured_close(close)?;
    }
    let date = doc.body.effective_date;
    let month = Month::new(date.year(), date.month()).map_err(|_| TRANSPORT)?;
    if month.end_inclusive() != date || month.to_string() != doc.body.key.period() {
        return Err(TRANSPORT);
    }
    let through = date.to_string();
    let mut agreements = BTreeMap::new();
    let mut principal_cents = 0_i128;
    let mut interest_cents = 0_i128;
    for row in rows {
        let id = field(row, "agreement")?;
        let agreement = paid.get(id).ok_or(TRANSPORT)?;
        if agreement.bills.len() != 1 {
            return Err(TRANSPORT);
        }
        if matches!(row.get("refund_exposures"), Some(V::Array(items)) if items.is_empty()) {
            continue;
        }
        let item = read_item(
            bills.get(id).ok_or(TRANSPORT)?,
            row,
            billing,
            agreement,
            &through,
        )?;
        principal_cents = principal_cents
            .checked_add(item.principal_cents)
            .ok_or(TRANSPORT)?;
        interest_cents = interest_cents
            .checked_add(item.interest_cents)
            .ok_or(TRANSPORT)?;
        if agreements.insert(id.to_owned(), item).is_some() {
            return Err(TRANSPORT);
        }
    }
    if agreements.len() != records.len()
        || principal_cents.checked_add(interest_cents) != Some(gross)
    {
        return Err(TRANSPORT);
    }
    let by_shipper_cents = shipper_totals(&agreements)?;
    check_legs(doc.body.entry.as_ref().ok_or(TRANSPORT)?, &by_shipper_cents)?;
    Ok(VerifiedRefund {
        key: doc.body.key.as_str().into(),
        through,
        agreements,
        by_shipper_cents,
        principal_cents,
        interest_cents,
        total_cents: gross,
    })
}

pub(super) fn verify(
    vintage: &V,
    billing: &Billing<'_>,
    paid: &BTreeMap<String, AgreementSettlement>,
    previous: Option<&RefundState>,
    event: Option<&OutboxDocument>,
) -> Checked<RefundState> {
    use RefundState::{Accrued, Unapproved, Withdrawn};
    let state = vintage
        .get("transport")
        .and_then(|t| t.get("close-refund"))
        .ok_or(TRANSPORT)?;
    let bills = vintage.get("refund_bills");
    let prior = previous.unwrap_or(&Unapproved);
    let Some(doc) = event else {
        return match (prior, state.as_str(), bills) {
            (Unapproved, Some("unapproved"), None) => Ok(Unapproved),
            (Withdrawn { key, withdraws }, Some("withdrawn"), None) => Ok(Withdrawn {
                key: key.clone(),
                withdraws: withdraws.clone(),
            }),
            _ => Err(TRANSPORT),
        };
    };
    match (&doc.body.entry_class, prior) {
        (EntryClass::Withdrawal { target_key, .. }, Accrued(old))
            if old.key == *target_key
                && state.as_str() == Some("withdrawn")
                && doc.body.entry.is_none()
                && bills.is_none() =>
        {
            return Ok(Withdrawn {
                key: doc.body.key.as_str().into(),
                withdraws: target_key.clone(),
            });
        }
        (EntryClass::Original, Unapproved | Withdrawn { .. }) => {}
        (EntryClass::Supersession { supersedes_key, .. }, Accrued(old))
            if old.key == *supersedes_key => {}
        _ => return Err(TRANSPORT),
    }
    accrue(bills.ok_or(TRANSPORT)?, billing, paid, doc, cents(state)?).map(Accrued)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PostingLine, month::parse};
    use fpline_money::UsdMoney;

    #[test]
    fn original_refund_leaf_binds_the_split_even_with_unchanged_total() {
        let original = parse(
            br#"{"agreement":"sa_A","refund_provision":{
            "principal_cents":"2000000","interest_cents":"658","total_cents":"2000658"}}"#,
        )
        .unwrap();
        let shifted = parse(
            br#"{"agreement":"sa_A","refund_provision":{
            "principal_cents":"2000001","interest_cents":"657","total_cents":"2000658"}}"#,
        )
        .unwrap();
        // Independently encoded 116-byte canonical payload and FMT-CAS-1 leaf.
        assert_eq!(
            bill_root(&original).unwrap().to_hex(),
            "7e75fdd9997458bceedae50a1ef4c98cba62dbfd134217fc768f1ac14dc75f83"
        );
        assert_ne!(bill_root(&original).unwrap(), bill_root(&shifted).unwrap());
    }

    fn reserve_entry(amounts: &[(&str, i128)]) -> PostEntry {
        let mut lines = Vec::new();
        for &(party, total) in amounts {
            for (side, code) in [(Side::Credit, "229"), (Side::Debit, "496")] {
                lines.push(PostingLine {
                    entity: "GasCo".into(),
                    account: code.into(),
                    side,
                    amount: UsdMoney::new(total).as_money(),
                    dimensions: BTreeMap::from([("party".into(), party.into())]),
                    ecfr_citation: Some(format!("18 CFR Part 201 Account {code}")),
                    memo: None,
                });
            }
        }
        PostEntry {
            description: "Synthetic rate refund provision".into(),
            source_workflow: Some("Accrue".into()),
            lines,
        }
    }

    #[test]
    fn shared_party_counts_once_and_each_balanced_redistribution_fails() {
        let item = |party: &str, principal: i128, interest: i128| RefundItem {
            shipper: party.into(),
            filing: "TRF-FT-1".into(),
            bill_root: hash(&principal.to_le_bytes()),
            principal_cents: principal,
            interest_cents: interest,
            total_cents: principal + interest,
        };
        let mut agreements = BTreeMap::from([
            ("a".into(), item("one", 400, 5)),
            ("b".into(), item("one", 200, 3)),
            ("c".into(), item("two", 100, 0)),
        ]);
        let totals = shipper_totals(&agreements).unwrap();
        assert_eq!(
            totals,
            BTreeMap::from([("one".into(), 608), ("two".into(), 100)])
        );
        for one in 1..708 {
            let entry = reserve_entry(&[("two", 708 - one), ("one", one)]);
            assert_eq!(check_legs(&entry, &totals).is_ok(), one == 608);
        }
        let mut entry = reserve_entry(&[("one", 608), ("two", 100)]);
        entry.lines.reverse();
        assert_eq!(check_legs(&entry, &totals), Ok(()));
        for i in 0..4 {
            let mut wrong = entry.clone();
            wrong.lines[i]
                .dimensions
                .insert("party".into(), "other".into());
            assert_eq!(check_legs(&wrong, &totals), Err(TRANSPORT));
            let mut wrong = entry.clone();
            wrong.lines[i].ecfr_citation = None;
            assert_eq!(check_legs(&wrong, &totals), Err(TRANSPORT));
        }
        assert_eq!(
            check_legs(
                &reserve_entry(&[("one", 405), ("one", 203), ("two", 100)]),
                &totals
            ),
            Err(TRANSPORT)
        );
        agreements.insert("d".into(), item("one", i128::MAX, 0));
        assert_eq!(shipper_totals(&agreements), Err(TRANSPORT));
    }
}
