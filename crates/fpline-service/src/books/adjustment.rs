//! An adjustment close covers only the newly adopted, compensated part of a
//! previously collected bill. A new workpaper alone is not a meter correction.
use super::replay::{array, cents, digest, text};
use super::*;
use fpline_books::close::Stage;
use fpline_core::hash::Hasher;
use fpline_envelope::json;
use fpline_fa_bridge::Side;
use std::collections::BTreeSet;
use std::fmt::Write;

const BAD: &str = "513 adjustment differs from approved bills or shadow postings";

struct Chain {
    bills: Vec<J>,
    total: i128,
}

struct Paid {
    workpaper: Digest,
    input: Digest,
    agreements: BTreeMap<String, Chain>,
}

struct Change {
    previous: Digest,
    evidence: Map,
    before: BTreeMap<String, i128>,
    after: BTreeMap<String, i128>,
}

#[derive(Default)]
pub(super) struct History {
    prior: Option<Paid>,
    changes: BTreeMap<Digest, Change>,
}

pub(super) struct Close {
    pub(super) stage: Stage,
    pub(super) detail: J,
}

fn amount(row: &J, key: &str) -> Checked<i128> {
    Ok(cents(row.get(key).ok_or(BAD)?)?.minor())
}

impl Paid {
    fn read(workpaper: Digest, input: Digest, data: &Map, admissions: &Map) -> Checked<Self> {
        let mut agreements = BTreeMap::new();
        for row in array(data.get("agreements").ok_or(BAD)?)? {
            let id = text(row.get("agreement").ok_or(BAD)?)?;
            let mut bills = array(row.get("bills").ok_or(BAD)?)?.to_vec();
            let mut seen = BTreeSet::new();
            let mut total = 0_i128;
            for (i, bill) in bills.iter_mut().enumerate() {
                total = total.checked_add(amount(bill, "delta_cents")?).ok_or(BAD)?;
                if i == 0 {
                    if bill.get("ppa_ref").is_some() {
                        return Err(BAD);
                    }
                    continue;
                }
                let reference = text(bill.get("ppa_ref").ok_or(BAD)?)?;
                let admission = admissions.get(reference).ok_or(BAD)?;
                if !seen.insert(reference.to_owned()) {
                    return Err(BAD);
                }
                let J::Object(bill) = bill else {
                    return Err(BAD);
                };
                bill.insert("admission".into(), admission.clone());
            }
            if total <= 0
                || agreements
                    .insert(id.to_owned(), Chain { bills, total })
                    .is_some()
            {
                return Err(BAD);
            }
        }
        Ok(Self {
            workpaper,
            input,
            agreements,
        })
    }

    fn since(&self, prior: &Self) -> Checked<Option<Change>> {
        if self.agreements.keys().ne(prior.agreements.keys()) {
            return Err(BAD);
        }
        let mut affected = Map::new();
        let mut before = BTreeMap::new();
        let mut after = BTreeMap::new();
        let (mut from, mut to) = (0_i128, 0_i128);
        for (id, current) in &self.agreements {
            let old = &prior.agreements[id];
            from = from.checked_add(old.total).ok_or(BAD)?;
            to = to.checked_add(current.total).ok_or(BAD)?;
            before.insert(id.clone(), old.total);
            after.insert(id.clone(), current.total);
            // A withdrawn preparation can be issued a new reference. It
            // does not make an unchanged set of paid meter events new.
            if current.bills.len() == old.bills.len()
                && current.bills.iter().zip(&old.bills).all(|(a, b)| {
                    ["ppa_ref", "admission", "delta_cents"]
                        .iter()
                        .all(|k| a.get(k) == b.get(k))
                })
            {
                continue;
            }
            let new = current
                .bills
                .strip_prefix(old.bills.as_slice())
                .ok_or(BAD)?;
            let previous = old.bills.last().ok_or(BAD)?;
            affected.insert(
                id.clone(),
                obj([
                    ("prior_bill", previous.get("reference").ok_or(BAD)?.clone()),
                    ("prior_root", previous.get("cas_root").ok_or(BAD)?.clone()),
                    ("before_cents", money(old.total)),
                    (
                        "delta_cents",
                        money(current.total.checked_sub(old.total).ok_or(BAD)?),
                    ),
                    ("after_cents", money(current.total)),
                    ("changes", J::Array(new.to_vec())),
                ]),
            );
        }
        if affected.is_empty() {
            return Ok(None);
        }
        if self.input == prior.input {
            return Err(BAD);
        }
        let evidence = Map::from([
            (
                "previous_workpaper_digest".into(),
                J::string(prior.workpaper.to_hex()),
            ),
            (
                "workpaper_digest".into(),
                J::string(self.workpaper.to_hex()),
            ),
            (
                "previous_input_digest".into(),
                J::string(prior.input.to_hex()),
            ),
            ("input_digest".into(), J::string(self.input.to_hex())),
            ("before_cents".into(), money(from)),
            (
                "delta_cents".into(),
                money(to.checked_sub(from).ok_or(BAD)?),
            ),
            ("after_cents".into(), money(to)),
            ("by_agreement".into(), J::Object(affected)),
        ]);
        Ok(Some(Change {
            previous: prior.workpaper,
            evidence,
            before,
            after,
        }))
    }
}

impl History {
    pub(super) fn record(
        &mut self,
        paper: &Workpaper,
        input: Digest,
        data: &Map,
        admissions: &Map,
    ) -> Checked<()> {
        let current = Paid::read(paper.source_digest, input, data, admissions)?;
        if let Some(prior) = &self.prior {
            if paper.replaces != Some(prior.workpaper) {
                return Err(BAD);
            }
            if let Some(change) = current.since(prior)? {
                self.changes.insert(paper.source_digest, change);
            }
        }
        self.prior = Some(current);
        Ok(())
    }

    // Check every historical adjustment too. An ordinary reapproval can
    // follow one without claiming the same PPA in another close run.
    pub(super) fn reconcile(
        mut self,
        cuts: &[(Workpaper, usize)],
        receipts: &[J],
        fold: &ShadowFold,
        trial: &basis::Trial,
        corrections: &mut [J],
    ) -> Checked<Option<Close>> {
        let mut latest = None;
        for (pair, correction) in cuts.windows(2).zip(corrections) {
            let [(prior, start), (paper, end)] = pair else {
                return Err(BAD);
            };
            latest = None;
            let Some(change) = self.changes.remove(&paper.source_digest) else {
                continue;
            };
            if change.previous != prior.source_digest || paper.replaces != Some(change.previous) {
                return Err(BAD);
            }
            let close = change.verify(*start..*end, receipts, fold, trial)?;
            let J::Object(row) = correction else {
                return Err(BAD);
            };
            row.insert(
                "adjustment_digest".into(),
                close.detail.get("delta_digest").ok_or(BAD)?.clone(),
            );
            latest = Some(close);
        }
        if !self.changes.is_empty() {
            return Err(BAD);
        }
        Ok(latest)
    }
}

// 'trial' has already proved the exact reversed legs and linked the
// receipt indices. Check the agreement splits on both sides of that link.
fn allocate(source: &J, expected: &mut BTreeMap<String, i128>) -> Checked<i128> {
    let J::Object(split) = source.get("by_agreement_cents").ok_or(BAD)? else {
        return Err(BAD);
    };
    if split.keys().ne(expected.keys()) {
        return Err(BAD);
    }
    let mut sum = 0_i128;
    for (id, n) in expected {
        let v = cents(&split[id])?.minor();
        if v < 0 || v > *n {
            return Err(BAD);
        }
        *n -= v;
        sum = sum.checked_add(v).ok_or(BAD)?;
    }
    if sum != amount(source, "amount_cents")? {
        return Err(BAD);
    }
    Ok(sum)
}

impl Change {
    fn verify(
        mut self,
        range: std::ops::Range<usize>,
        receipts: &[J],
        fold: &ShadowFold,
        trial: &basis::Trial,
    ) -> Checked<Close> {
        let mut postings = Map::new();
        let mut net = 0_i128;
        for i in range {
            let receipt = receipts.get(i).ok_or(BAD)?;
            let Some(slot @ ("rev-firm" | "rev-usage")) = receipt.get("slot").and_then(J::as_str)
            else {
                continue;
            };
            let after = allocate(receipt, &mut self.after)?;
            let (prior_key, before) = if let Some(index) = trial.reversed.get(&i) {
                let old = receipts.get(*index).ok_or(BAD)?;
                if old.get("workpaper_digest") != self.evidence.get("previous_workpaper_digest")
                    || old.get("slot") != receipt.get("slot")
                {
                    return Err(BAD);
                }
                (
                    old.get("key").ok_or(BAD)?.clone(),
                    allocate(old, &mut self.before)?,
                )
            } else {
                (J::Null, 0)
            };
            // Only the transportation pair contributes. Cash may also carry
            // unrelated capital payments on this same workpaper.
            let mut legs = BTreeMap::new();
            let start = fold.register.partition_point(|l| l.log_index < i);
            for line in fold.register[start..]
                .iter()
                .take_while(|l| l.log_index == i)
            {
                let debit = (line.side == Side::Debit) != line.reversed;
                let account = if debit { "131" } else { "489.2" };
                if line.account != account
                    || !line.dimensions.is_empty()
                    || legs.insert((line.reversed, debit), line.minor).is_some()
                {
                    return Err(BAD);
                }
            }
            for (reversed, n) in [(true, before), (false, after)] {
                for side in [false, true] {
                    if legs.get(&(reversed, side)).copied().unwrap_or(0) != n {
                        return Err(BAD);
                    }
                }
            }
            let delta = after.checked_sub(before).ok_or(BAD)?;
            net = net.checked_add(delta).ok_or(BAD)?;
            let posting = obj([
                ("key", receipt.get("key").ok_or(BAD)?.clone()),
                ("prior_key", prior_key),
                ("delta_cents", money(delta)),
            ]);
            if postings.insert(slot.into(), posting).is_some() {
                return Err(BAD);
            }
        }
        if self
            .before
            .values()
            .chain(self.after.values())
            .any(|n| *n != 0)
            || self.evidence.get("delta_cents") != Some(&money(net))
        {
            return Err(BAD);
        }
        self.evidence.insert("postings".into(), J::Object(postings));
        let evidence = J::Object(self.evidence);
        let delta = fingerprint(&evidence)?;
        Ok(Close {
            stage: Stage::Adjustment {
                previous: self.previous,
                delta,
            },
            detail: obj([
                ("delta_digest", J::string(delta.to_hex())),
                ("evidence", evidence),
            ]),
        })
    }
}

fn fingerprint(evidence: &J) -> Checked<Digest> {
    let mut hash = Hasher::new();
    hash.update(b"fpline.books.adjustment.v1\0")
        .update(&json::encode(evidence).map_err(|_| BAD)?);
    Ok(hash.finalize())
}

pub(crate) fn describe(detail: &J) -> Option<String> {
    let evidence = detail.get("evidence")?;
    if digest(detail.get("delta_digest")?).ok()? != fingerprint(evidence).ok()? {
        return None;
    }
    let mut out = format!(
        "\nTransport adjustment · {} to {} USD cents · signed change {}",
        evidence.get("before_cents")?.as_str()?,
        evidence.get("after_cents")?.as_str()?,
        evidence.get("delta_cents")?.as_str()?
    );
    let J::Object(rows) = evidence.get("by_agreement")? else {
        return None;
    };
    for (agreement, row) in rows {
        for bill in array(row.get("changes")?).ok()? {
            let event = bill.get("admission")?;
            write!(
                out,
                "\n{agreement} · {} · gas day {} · {} · change {} USD cents",
                event.get("point")?.as_str()?,
                event.get("gas_day")?.as_str()?,
                event.get("source_vintage")?.as_str()?,
                bill.get("delta_cents")?.as_str()?
            )
            .ok()?;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paid(id: &str, changes: &[(&str, i128)]) -> Checked<Paid> {
        let bill = |name: &str, amount| {
            obj([
                ("reference", J::string(name)),
                ("cas_root", J::string(hash(name.as_bytes()).to_hex())),
                ("delta_cents", money(amount)),
            ])
        };
        let mut bills = vec![bill("first", 100)];
        let mut admissions = Map::new();
        for &(reference, amount) in changes {
            let J::Object(mut row) = bill(reference, amount) else {
                unreachable!()
            };
            row.insert("ppa_ref".into(), J::string(reference));
            admissions.insert(
                reference.to_string(),
                obj([
                    ("source_vintage", J::string(reference)),
                    ("receipt", J::string(hash(reference.as_bytes()).to_hex())),
                    ("point", J::string("PT-100")),
                    ("gas_day", J::string("2027-03-01")),
                    ("window_pin", J::string(hash(b"policy").to_hex())),
                ]),
            );
            bills.push(J::Object(row));
        }
        let rows = vec![
            obj([("agreement", J::string("sa_A")), ("bills", J::Array(bills))]),
            obj([
                ("agreement", J::string("sa_B")),
                ("bills", J::Array(vec![bill("other", 300)])),
            ]),
        ];
        let input = Map::from([("agreements".into(), J::Array(rows))]);
        Paid::read(
            hash(id.as_bytes()),
            fingerprint(&J::Object(input.clone()))?,
            &input,
            &admissions,
        )
    }

    #[test]
    fn only_the_new_suffix_counts_even_if_the_monthly_total_does_not_move() {
        let base = paid("prior", &[("ppa_a", -25)]).unwrap();
        let next = paid("new", &[("ppa_a", -25), ("ppa_b", 8), ("ppa_c", -8)]).unwrap();
        let change = next.since(&base).unwrap().unwrap();
        assert_eq!(change.evidence["before_cents"], money(375));
        assert_eq!(change.evidence["after_cents"], money(375));
        assert_eq!(change.evidence["delta_cents"], money(0));
        let rows = &change.evidence["by_agreement"];
        assert!(rows.get("sa_B").is_none());
        let a = rows.get("sa_A").unwrap();
        assert_eq!(a.get("prior_bill"), Some(&J::string("ppa_a")));
        assert_eq!(a.get("before_cents"), Some(&money(75)));
        let suffix = array(a.get("changes").unwrap()).unwrap();
        assert_eq!(suffix.len(), 2);
        assert_eq!(suffix[0].get("delta_cents"), Some(&money(8)));
        assert_eq!(suffix[1].get("delta_cents"), Some(&money(-8)));
        assert!(base.since(&next).is_err());
        assert!(paid("duplicate", &[("ppa_a", -25), ("ppa_a", -25)]).is_err());
        let altered = paid("rewrite", &[("ppa_a", -24), ("ppa_b", -1)]).unwrap();
        assert!(altered.since(&base).is_err());
        let mut reissue = paid("reissue", &[("ppa_a", -25)]).unwrap();
        let first = &mut reissue.agreements.get_mut("sa_A").unwrap().bills[0];
        let J::Object(row) = first else {
            unreachable!()
        };
        row.insert("reference".into(), J::string("reissued"));
        assert!(reissue.since(&base).unwrap().is_none());
        assert!(next.since(&reissue).is_err());
    }
}
