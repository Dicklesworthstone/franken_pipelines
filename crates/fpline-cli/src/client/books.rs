//! Reconcile the public projections of a Books discovery reply. The CLI has
//! no signing key. Authentication of the selected month stays with the reader.
use super::{JsonValue as J, books_pin, canonical_anchor_id};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

type Fields = BTreeMap<String, J>;

// Use the same bounded spelling as the signed month's approval IDs.
fn scope_id(id: &str) -> bool {
    id.len() <= 256
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

pub(super) fn identity(row: &Fields) -> Option<(&str, &str, &str)> {
    let locator = row.get("workpaper")?.as_str()?;
    let approval = row.get("approval")?.as_str()?;
    let ledger = row.get("ledger")?.as_str()?;
    (locator.starts_with("wkp_") && scope_id(locator) && scope_id(approval) && books_pin(ledger))
        .then_some((locator, approval, ledger))
}

fn civil_month(period: &str) -> bool {
    let Some((year, month)) = period.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year != "0000"
        && year.bytes().all(|b| b.is_ascii_digit())
        && matches!(month.as_bytes(), [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'])
}

// The initial approval has no correction row. Each subsequent one has
// exactly one, even if it changes no accounts and emits no receipts.
pub(super) fn check_history(
    data: &Fields,
    cuts: &[J],
    book: &str,
    entity: &str,
    period: &str,
) -> Option<String> {
    // These two values enter a copyable command. Even matching request
    // and reply text must use the canonical, single-word spelling.
    if !scope_id(book) || !civil_month(period) {
        return None;
    }
    let J::Array(corrections) = data.get("corrections")? else {
        return None;
    };
    let J::Array(receipts) = data.get("receipts")? else {
        return None;
    };
    let J::Array(active) = data.get("active_keys")? else {
        return None;
    };
    // Books applies its twenty-entry budget to approvals and receipts
    // separately. A correction may cover many slots or none at all.
    if cuts.len() != corrections.len() + 1 || cuts.len() > 20 || receipts.len() > 20 {
        return None;
    }
    let world = data.get("world")?.as_str()?;
    let mut journal = Journal::default();
    let mut pending = receipts.iter().peekable();
    let mut previous = None;
    let mut locators = BTreeSet::new();
    let mut approvals = BTreeSet::new();
    let mut ledgers = BTreeSet::new();
    let mut papers = BTreeSet::new();
    let mut exports = BTreeSet::new();
    let mut guide =
        format!("\nApproved exports · {world} · use the same connection and credentials");
    for (generation, cut) in cuts.iter().enumerate() {
        if !matches!(cut, J::Object(fields) if fields.len() == 3) {
            return None;
        }
        let digest = cut.get("approved_digest")?;
        let pin = digest.as_str()?;
        let recorded = cut.get("outbox_at")?.as_str()?;
        let export = cut.get("outbox_digest")?.as_str()?;
        // A new price can reuse the same anchor, but it needs its own paper.
        if !(canonical_anchor_id(recorded) || books_pin(recorded))
            || !books_pin(pin)
            || !books_pin(export)
            || !papers.insert(pin)
            || !exports.insert(export)
        {
            return None;
        }
        let mut paper = None;
        let mut postings = None;
        let mut accounts = None;
        if let Some(prior) = previous {
            let J::Object(change) = corrections.get(generation.checked_sub(1)?)? else {
                return None;
            };
            if change.get("generation")? != &J::unsigned(u64::try_from(generation).ok()?)
                || change.get("replaces")? != prior
                || change.get("workpaper_digest")? != digest
            {
                return None;
            }
            paper = Some(identity(change)?);
            let J::Array(rows) = change.get("postings")? else {
                return None;
            };
            postings = Some(rows.iter());
            let J::Array(rows) = change.get("accounts")? else {
                return None;
            };
            accounts = Some(rows.as_slice());
        }
        if generation + 1 == cuts.len() {
            let latest = identity(data)?;
            if *paper.get_or_insert(latest) != latest {
                return None;
            }
        }
        let before = pending.len();
        while let Some(receipt) = pending.next_if(|r| r.get("workpaper_digest") == Some(digest)) {
            let J::Object(row) = receipt else { return None };
            let issuer = identity(row)?;
            if *paper.get_or_insert(issuer) != issuer {
                return None;
            }
            let posting = match &mut postings {
                None => None,
                Some(rows) => Some(rows.next()?),
            };
            journal.apply(row, posting, world, book, entity, period)?;
        }
        if postings.is_some_and(|mut rows| rows.next().is_some()) {
            return None;
        }
        if generation == 0 {
            guide.push_str("\nOriginal");
        } else {
            write!(guide, "\nCorrection {generation}").ok()?;
        }
        if let Some((locator, approval, ledger)) = paper {
            if !locators.insert(locator)
                || !approvals.insert(approval)
                || !ledgers.insert(ledger)
                || (books_pin(recorded) && recorded != ledger)
            {
                return None;
            }
            write!(guide, " · workpaper {locator} · approval {approval}").ok()?;
        } else if books_pin(recorded) {
            // An initial zero-posting cut can still expose its ledger.
            ledgers.insert(recorded);
        }
        let added = before - pending.len();
        let live = journal.slots.values().filter(|s| s.key.is_some()).count();
        write!(guide, " · new receipts {added} · active {live}").ok()?;
        journal.finish_approval(accounts, &mut guide)?;
        write!(
            guide,
            "\n  fpline books slot show \
            --book {book} --period {period} --outbox-at {recorded} \
            --approved-digest {pin} --outbox-digest {export} --human"
        )
        .ok()?;
        previous = Some(digest);
    }
    let live: BTreeSet<_> = journal.slots.values().filter_map(|s| s.key).collect();
    (pending.next().is_none() && live.into_iter().map(Some).eq(active.iter().map(J::as_str)))
        .then_some(guide)
}

#[derive(Default)]
struct Journal<'a> {
    head: Option<&'a str>,
    bodies: BTreeSet<&'a str>,
    // A withdrawal clears the live key but still consumes a generation.
    slots: BTreeMap<&'a str, Slot<'a>>,
    balances: BTreeMap<&'a str, Balance<'a>>,
}

#[derive(Default)]
struct Slot<'a> {
    next: usize,
    key: Option<&'a str>,
    legs: Vec<Leg<'a>>,
}

type Dimensions<'a> = BTreeMap<&'static str, &'a str>;

struct Leg<'a> {
    account: &'a str,
    dimensions: Dimensions<'a>,
    net: i128,
}

#[derive(Default)]
struct Balance<'a> {
    before: i128,
    change: i128,
    allocations: BTreeMap<Dimensions<'a>, i128>,
}

fn unsigned(value: &J) -> Option<i128> {
    let text = value.as_str()?;
    let n = text.parse::<i128>().ok()?;
    (n >= 0 && text == n.to_string()).then_some(n)
}

fn name(value: &J) -> Option<&str> {
    value.as_str().filter(|s| scope_id(s))
}

// A simple transfer exposes two accounts. Capital and operating receipts
// expose individual legs. Refunds group several agreements by shipper.
fn receipt_legs<'a>(row: &'a Fields, kind: &str, cents: i128) -> Option<Vec<Leg<'a>>> {
    let mut legs = Vec::new();
    if matches!(kind, "rev-usage" | "rev-firm") {
        let J::Object(split) = row.get("by_agreement_cents")? else {
            return None;
        };
        if split.is_empty()
            || split
                .values()
                .try_fold(0_i128, |n, v| n.checked_add(unsigned(v)?))?
                != cents
        {
            return None;
        }
    }
    if cents == 0 {
        return ["debit", "credit", "legs", "refund_provision"]
            .iter()
            .all(|k| !row.contains_key(*k))
            .then_some(legs);
    }
    let dimensions: &[&str] = match kind {
        "capex" | "inservice" | "close-afudc" => &["project"],
        "om-transmission" | "om-ag" | "payroll-accrual" | "close-advalorem" => {
            &["cost_center", "party"]
        }
        "close-depr" => &[],
        _ => return transfer_legs(row, kind, cents),
    };
    let J::Array(lines) = row.get("legs")? else {
        return None;
    };
    if lines.len() > 32
        || ["debit", "credit", "refund_provision"]
            .iter()
            .any(|k| row.contains_key(*k))
    {
        return None;
    }
    let (mut debit, mut credit) = (0_i128, 0_i128);
    for line in lines {
        let amount = unsigned(line.get("amount_cents")?).filter(|n| *n > 0)?;
        let net = match line.get("side")?.as_str()? {
            "debit" => {
                debit = debit.checked_add(amount)?;
                amount
            }
            "credit" => {
                credit = credit.checked_add(amount)?;
                -amount
            }
            _ => return None,
        };
        let mut split = Dimensions::new();
        for key in ["cost_center", "party", "project"] {
            if dimensions.contains(&key) {
                split.insert(key, name(line.get(key)?)?);
            } else if line.get(key).is_some() {
                return None;
            }
        }
        legs.push(Leg {
            account: name(line.get("account")?)?,
            dimensions: split,
            net,
        });
    }
    (debit == cents && credit == cents).then_some(legs)
}

fn transfer_legs<'a>(row: &'a Fields, kind: &str, cents: i128) -> Option<Vec<Leg<'a>>> {
    let mut legs = Vec::new();
    let debit = name(row.get("debit")?)?;
    let credit = name(row.get("credit")?)?;
    if row.contains_key("legs")
        || debit == credit
        || row.contains_key("refund_provision") != (kind == "close-refund")
    {
        return None;
    }
    let mut pair = |amount: i128, dimensions: Dimensions<'a>| {
        legs.push(Leg {
            account: debit,
            dimensions: dimensions.clone(),
            net: amount,
        });
        legs.push(Leg {
            account: credit,
            dimensions,
            net: -amount,
        });
    };
    if let Some(provision) = row.get("refund_provision") {
        let J::Object(items) = provision.get("items")? else {
            return None;
        };
        let mut total = 0_i128;
        for item in items.values() {
            let amount = unsigned(item.get("total_cents")?).filter(|n| *n > 0)?;
            total = total.checked_add(amount)?;
            pair(
                amount,
                Dimensions::from([("party", name(item.get("shipper")?)?)]),
            );
        }
        if total != cents {
            return None;
        }
    } else {
        pair(cents, Dimensions::new());
    }
    Some(legs)
}

impl<'a> Journal<'a> {
    fn apply(
        &mut self,
        row: &'a Fields,
        posting: Option<&J>,
        world: &str,
        book: &str,
        entity: &str,
        period: &str,
    ) -> Option<()> {
        let key = row.get("key")?.as_str()?;
        let (slot, generation) = key.rsplit_once(":g")?;
        let mut parts = slot.split(':');
        if parts.next()? != "fpline1" || parts.next()? != world {
            return None;
        }
        let kind = parts.next()?.strip_prefix("fa.")?;
        if kind.is_empty()
            || parts.next()? != book
            || parts
                .next()?
                .strip_prefix(entity)?
                .strip_prefix('.')?
                .is_empty()
            || parts.next()?.strip_prefix("PM")? != period
            || parts.next().is_some()
        {
            return None;
        }
        let Slot {
            next,
            key: live,
            legs,
        } = self.slots.entry(slot).or_default();
        let body = row.get("body_digest")?.as_str()?;
        if generation != next.to_string()
            || !books_pin(body.strip_prefix("blake3:")?)
            || !self.bodies.insert(body)
            || row.get("predecessor")?.as_str()? != self.head.unwrap_or("genesis")
        {
            return None;
        }
        let cents = unsigned(row.get("amount_cents")?)?;
        if row
            .get("supersedes")
            .is_some_and(|target| live.is_none() || target.as_str() != *live)
        {
            return None;
        }
        let action = match (live.as_ref(), row.get("withdraws"), cents) {
            (Some(old), Some(target), 0) if target.as_str()? == *old => "withdraw",
            (_, _, 0) | (_, Some(_), _) => return None,
            (Some(_), None, _) => "replace",
            (None, None, _) => "post",
        };
        if let Some(event) = posting {
            if event.get("key")?.as_str()? != key
                || event.get("action")?.as_str()? != action
                || match event.get("prior_key")? {
                    J::Null => live.is_some(),
                    value => Some(value.as_str()?) != *live,
                }
            {
                return None;
            }
        }
        // Reverse the exact old allocation, even if the new gross amount
        // is unchanged. A withdrawal contributes only the reversal.
        let fresh = receipt_legs(row, kind, cents)?;
        let old = std::mem::replace(legs, fresh);
        let reversals = old.iter().map(|leg| (leg, -leg.net));
        let additions = legs.iter().map(|leg| (leg, leg.net));
        for (leg, net) in reversals.chain(additions) {
            let balance = self.balances.entry(leg.account).or_default();
            balance.change = balance.change.checked_add(net)?;
            if !leg.dimensions.is_empty() {
                let n = balance
                    .allocations
                    .entry(leg.dimensions.clone())
                    .or_default();
                *n = n.checked_add(net)?;
            }
        }
        *live = (cents != 0).then_some(key);
        *next += 1;
        self.head = Some(body);
        Some(())
    }

    // Only print the independently reconstructed amounts, and only when
    // every row in the public projection agrees, in canonical order.
    fn finish_approval(&mut self, accounts: Option<&[J]>, guide: &mut String) -> Option<()> {
        let mut rows = accounts.unwrap_or_default().iter();
        if let Some(changes) = accounts {
            guide.push_str(if changes.is_empty() {
                " · no account changes"
            } else {
                "\n  Net debit changes in USD cents"
            });
        }
        for (account, balance) in &mut self.balances {
            let before = balance.before;
            let change = std::mem::take(&mut balance.change);
            let after = before.checked_add(change)?;
            balance.before = after;
            let mut allocations = std::mem::take(&mut balance.allocations);
            allocations.retain(|_, n| *n != 0);
            if accounts.is_none() || (change == 0 && allocations.is_empty()) {
                continue;
            }
            let row = rows.next()?;
            let J::Array(split) = row.get("allocations")? else {
                return None;
            };
            if row.get("account")?.as_str()? != *account
                || row.get("before_cents")?.as_str()? != before.to_string()
                || row.get("change_cents")?.as_str()? != change.to_string()
                || row.get("after_cents")?.as_str()? != after.to_string()
                || split.len() != allocations.len()
            {
                return None;
            }
            write!(
                guide,
                "\n    {account} · {before} to {after} (change {change})"
            )
            .ok()?;
            for (allocation, (dims, delta)) in split.iter().zip(allocations) {
                let J::Object(fields) = allocation.get("dimensions")? else {
                    return None;
                };
                if fields.len() != dims.len()
                    || allocation.get("change_cents")?.as_str()? != delta.to_string()
                {
                    return None;
                }
                guide.push_str(" ·");
                for (key, value) in dims {
                    if fields.get(key)?.as_str()? != value {
                        return None;
                    }
                    write!(guide, " {key} {value}").ok()?;
                }
                write!(guide, " {delta}").ok()?;
            }
        }
        rows.next().is_none().then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLD: &str = "sim.w7kq2ma.3e81c0d9";

    fn key(n: usize) -> String {
        format!("fpline1:{WORLD}:fa.rev-usage:bk_gas:GasCo.gas:PM2026-02:g{n}")
    }

    fn movement(account: &str, before: i128, after: i128, allocations: Vec<J>) -> J {
        J::Object(Fields::from([
            ("account".into(), J::string(account)),
            ("before_cents".into(), J::string(before.to_string())),
            (
                "change_cents".into(),
                J::string((after - before).to_string()),
            ),
            ("after_cents".into(), J::string(after.to_string())),
            ("allocations".into(), J::Array(allocations)),
        ]))
    }

    fn revenue(before: i128, after: i128) -> J {
        J::Array(vec![
            movement("131", before, after, vec![]),
            movement("489.2", -before, -after, vec![]),
        ])
    }

    // The workpaper and receipt counters deliberately diverge at the
    // zero carry. The reissued quantity has its own approval and key.
    fn history(count: usize) -> (Fields, Vec<J>) {
        let pin = |i: usize| J::string(format!("{i:064x}"));
        let mut cuts = Vec::new();
        let mut receipts = Vec::new();
        let mut corrections = Vec::new();
        let mut data = Fields::new();
        let mut head = J::string("genesis");
        for i in 0..count {
            data = Fields::from([
                ("workpaper_digest".into(), pin(i + 1)),
                ("workpaper".into(), J::string(format!("wkp_{i}"))),
                ("approval".into(), J::string(format!("approved_{i}"))),
                ("ledger".into(), pin(i + 11)),
            ]);
            cuts.push(J::Object(Fields::from([
                ("approved_digest".into(), pin(i + 1)),
                ("outbox_at".into(), pin(i + 11)),
                ("outbox_digest".into(), pin(i + 21)),
            ])));
            let mut postings = Vec::new();
            if i != 2 {
                let n = receipts.len();
                let body = J::string(format!("blake3:{:064x}", n + 31));
                let mut row = data.clone();
                row.extend([
                    ("key".into(), J::string(key(n))),
                    (
                        "by_agreement_cents".into(),
                        J::Object(Fields::from([(
                            "sa_A".into(),
                            J::string(if i == 1 { "0" } else { "1" }),
                        )])),
                    ),
                    (
                        "amount_cents".into(),
                        J::string(if i == 1 { "0" } else { "1" }),
                    ),
                    ("body_digest".into(), body.clone()),
                    ("predecessor".into(), head),
                ]);
                head = body;
                if i == 1 {
                    row.insert("withdraws".into(), J::string(key(0)));
                } else {
                    row.insert("debit".into(), J::string("131"));
                    row.insert("credit".into(), J::string("489.2"));
                }
                receipts.push(J::Object(row));
                let (action, target) = match i {
                    1 => ("withdraw", J::string(key(0))),
                    4 => ("replace", J::string(key(2))),
                    _ => ("post", J::Null),
                };
                postings.push(J::Object(Fields::from([
                    ("key".into(), J::string(key(n))),
                    ("action".into(), J::string(action)),
                    ("prior_key".into(), target),
                ])));
            }
            if i > 0 {
                let mut change = data.clone();
                change.extend([
                    ("generation".into(), J::unsigned(i as u64)),
                    ("replaces".into(), pin(i)),
                    ("postings".into(), J::Array(postings)),
                    (
                        "accounts".into(),
                        match i {
                            1 => revenue(1, 0),
                            3 => revenue(0, 1),
                            _ => J::Array(vec![]),
                        },
                    ),
                ]);
                corrections.push(J::Object(change));
            }
        }
        let live = match count {
            1 => vec![J::string(key(0))],
            2 | 3 => vec![],
            4 => vec![J::string(key(2))],
            5 => vec![J::string(key(3))],
            _ => panic!("unknown approval"),
        };
        data.extend([
            ("world".into(), J::string(WORLD)),
            ("receipts".into(), J::Array(receipts)),
            ("corrections".into(), J::Array(corrections)),
            ("active_keys".into(), J::Array(live)),
        ]);
        (data, cuts)
    }

    fn valid(data: &Fields, cuts: &[J]) -> bool {
        check_history(data, cuts, "bk_gas", "GasCo", "2026-02").is_some()
    }

    fn receipt(kind: &str, generation: usize, amount: i128) -> Fields {
        Fields::from([
            (
                "key".into(),
                J::string(key(generation).replace("rev-usage", kind)),
            ),
            ("amount_cents".into(), J::string(amount.to_string())),
            (
                "body_digest".into(),
                J::string(format!("blake3:{:064x}", generation + 1)),
            ),
            (
                "predecessor".into(),
                J::string(if generation == 0 {
                    "genesis".into()
                } else {
                    format!("blake3:{generation:064x}")
                }),
            ),
        ])
    }

    fn reconcile(receipts: &[Fields], changes: &[J]) -> Option<String> {
        let mut journal = Journal::default();
        let mut guide = String::new();
        for (index, receipt) in receipts.iter().enumerate() {
            journal.apply(receipt, None, WORLD, "bk_gas", "GasCo", "2026-02")?;
            let accounts = if index == 0 {
                None
            } else {
                let J::Array(rows) = changes.get(index - 1)? else {
                    return None;
                };
                Some(rows.as_slice())
            };
            journal.finish_approval(accounts, &mut guide)?;
        }
        Some(guide)
    }

    #[test]
    fn every_intermediate_change_matters_even_when_the_final_balance_is_unchanged() {
        for original in [1_i128, 4_200_000_000, 1 << 80] {
            for revised in [2_i128, 5_600_000_000, 1 << 81] {
                let receipts = [original, revised, original]
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let mut row = receipt("rev-usage", i, n);
                        row.extend([
                            ("debit".into(), J::string("131")),
                            ("credit".into(), J::string("489.2")),
                            (
                                "by_agreement_cents".into(),
                                J::Object(Fields::from([(
                                    "sa_A".into(),
                                    J::string(n.to_string()),
                                )])),
                            ),
                        ]);
                        row
                    })
                    .collect::<Vec<_>>();
                let changes = [revenue(original, revised), revenue(revised, original)];
                let guide = reconcile(&receipts, &changes).unwrap();
                let first = guide
                    .find(&format!("131 · {original} to {revised}"))
                    .unwrap();
                let second = guide
                    .find(&format!("131 · {revised} to {original}"))
                    .unwrap();
                assert!(first < second);
                for field in [
                    "account",
                    "before_cents",
                    "change_cents",
                    "after_cents",
                    "allocations",
                ] {
                    let mut tampered = changes.clone();
                    let J::Array(accounts) = &mut tampered[0] else {
                        panic!()
                    };
                    let J::Object(first) = &mut accounts[0] else {
                        panic!()
                    };
                    first.insert(field.into(), J::string("0"));
                    assert!(reconcile(&receipts, &tampered).is_none(), "{field}");
                }
            }
        }
    }

    fn allocation(key: &str, id: &str, delta: i128) -> J {
        J::Object(Fields::from([
            (
                "dimensions".into(),
                J::Object(Fields::from([(key.into(), J::string(id))])),
            ),
            ("change_cents".into(), J::string(delta.to_string())),
        ]))
    }

    #[test]
    fn flat_capital_totals_still_show_both_projects_and_refuse_a_swapped_split() {
        let capex = |i, project: &str, credit: &str| {
            let mut row = receipt("capex", i, 50);
            let leg = |account, side, cents| {
                J::Object(Fields::from([
                    ("account".into(), J::string(account)),
                    ("side".into(), J::string(side)),
                    ("project".into(), J::string(project)),
                    ("amount_cents".into(), J::string(cents)),
                ]))
            };
            row.insert(
                "legs".into(),
                J::Array(vec![
                    leg("107", "debit", "50"),
                    leg("131", "credit", credit),
                ]),
            );
            row
        };
        let split = |n: i128| {
            vec![
                allocation("project", "extension", n),
                allocation("project", "mains", -n),
            ]
        };
        let correct = [J::Array(vec![
            movement("107", 50, 50, split(50)),
            movement("131", -50, -50, split(-50)),
        ])];
        let receipts = [capex(0, "mains", "50"), capex(1, "extension", "50")];
        let guide = reconcile(&receipts, &correct).unwrap();
        assert!(
            guide.contains("107 · 50 to 50 (change 0) · project extension 50 · project mains -50")
        );
        assert!(
            guide
                .contains("131 · -50 to -50 (change 0) · project extension -50 · project mains 50")
        );
        assert!(reconcile(&receipts, &[J::Array(vec![])]).is_none());
        let swapped = [capex(0, "extension", "50"), capex(1, "mains", "50")];
        assert!(reconcile(&swapped, &correct).is_none());
        for amount in [
            "49",
            "050",
            "+50",
            "-50",
            "0",
            "170141183460469231731687303715884105728",
        ] {
            assert!(reconcile(&[capex(0, "mains", amount)], &[]).is_none());
        }
        assert!(reconcile(&[capex(0, "mains\n", "50")], &[]).is_none());
    }

    #[test]
    fn a_refund_withdrawal_reverses_all_agreements_of_the_original_shipper() {
        let mut reserve = receipt("close-refund", 0, 708);
        let bill = |n| {
            J::Object(Fields::from([
                ("shipper".into(), J::string("ship_one")),
                ("total_cents".into(), J::string(n)),
            ]))
        };
        let items = J::Object(Fields::from([
            ("sa_A".into(), bill("608")),
            ("sa_B".into(), bill("100")),
        ]));
        reserve.extend([
            ("debit".into(), J::string("496")),
            ("credit".into(), J::string("229")),
            (
                "refund_provision".into(),
                J::Object(Fields::from([("items".into(), items)])),
            ),
        ]);
        let mut withdrawal = receipt("close-refund", 1, 0);
        withdrawal.insert("withdraws".into(), reserve["key"].clone());
        let correct = [J::Array(vec![
            movement("229", -708, 0, vec![allocation("party", "ship_one", 708)]),
            movement("496", 708, 0, vec![allocation("party", "ship_one", -708)]),
        ])];
        let mut receipts = [reserve, withdrawal];
        let guide = reconcile(&receipts, &correct).unwrap();
        assert!(guide.contains("229 · -708 to 0 (change 708) · party ship_one 708"));
        receipts[0].insert("amount_cents".into(), J::string("707"));
        assert!(reconcile(&receipts, &correct).is_none());
    }

    #[test]
    fn each_command_names_its_approval_and_counts_only_its_new_receipts() {
        let (data, cuts) = history(5);
        let guide = check_history(&data, &cuts, "bk_gas", "GasCo", "2026-02").unwrap();
        let mut lines = guide.lines().skip(2);
        for (i, (new, live)) in [(1, 1), (1, 0), (0, 0), (1, 1), (1, 1)]
            .into_iter()
            .enumerate()
        {
            let label = if i == 0 {
                "Original".to_owned()
            } else {
                format!("Correction {i}")
            };
            let unchanged = if matches!(i, 2 | 4) {
                " · no account changes"
            } else {
                ""
            };
            assert_eq!(
                lines.next().unwrap(),
                format!(
                    "{label} · workpaper wkp_{i} · approval approved_{i} · new receipts {new} · active {live}{unchanged}"
                )
            );
            if matches!(i, 1 | 3) {
                let (before, after) = if i == 1 { (1, 0) } else { (0, 1) };
                assert_eq!(lines.next(), Some("  Net debit changes in USD cents"));
                for (account, sign) in [("131", 1), ("489.2", -1)] {
                    assert_eq!(
                        lines.next().unwrap(),
                        format!(
                            "    {account} · {} to {} (change {})",
                            before * sign,
                            after * sign,
                            (after - before) * sign
                        )
                    );
                }
            }
            assert_eq!(
                lines.next().unwrap(),
                format!(
                    "  fpline books slot show --book bk_gas --period 2026-02 --outbox-at {:064x} \
                 --approved-digest {:064x} --outbox-digest {:064x} --human",
                    i + 11,
                    i + 1,
                    i + 21
                )
            );
        }
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn empty_month_does_not_let_unchecked_words_into_a_command() {
        let (mut data, cuts) = history(1);
        data.insert("receipts".into(), J::Array(vec![]));
        data.insert("active_keys".into(), J::Array(vec![]));
        let guide = |book: &str, period: &str| check_history(&data, &cuts, book, "GasCo", period);
        assert!(guide("bk_gas", "0001-01").is_some());
        assert!(guide("bk_gas", "9999-12").is_some());
        for bad in [
            "2026-02 --token bad",
            "2026-01\n",
            "2026-00",
            "2026-13",
            "0000-01",
            "+026-02",
        ] {
            assert!(guide("bk_gas", bad).is_none());
        }
        assert!(guide("bk_gas;echo", "2026-02").is_none());
        for bad in ["bad\ncommand", "bad\u{1b}[A", &"a".repeat(257)] {
            data.insert("approval".into(), J::string(bad));
            assert!(!valid(&data, &cuts));
        }
    }

    #[test]
    fn withdrawal_carry_reinstatement_and_replacement_have_distinct_inventories() {
        for count in 1..=5 {
            let (mut data, cuts) = history(count);
            assert!(valid(&data, &cuts), "approval {count}");
            for omitted in 0..count {
                let mut incomplete = cuts.clone();
                incomplete.remove(omitted);
                assert!(!valid(&data, &incomplete));
            }
            let expected = data["active_keys"].clone();
            for n in 0..=4 {
                let live = J::Array(vec![J::string(key(n))]);
                data.insert("active_keys".into(), live.clone());
                assert_eq!(valid(&data, &cuts), live == expected);
            }
            data.insert("active_keys".into(), J::Array(vec![J::string(key(0)); 2]));
            assert!(!valid(&data, &cuts));
        }
    }

    #[test]
    fn independent_slots_follow_receipt_order_even_when_the_live_keys_sort_differently() {
        let (mut data, cuts) = history(1);
        let usage = key(0);
        let firm = usage.replace("rev-usage", "rev-firm");
        let Some(J::Array(rows)) = data.get_mut("receipts") else {
            panic!()
        };
        let J::Object(mut first) = rows[0].clone() else {
            panic!()
        };
        let prior = J::string(format!("blake3:{:064x}", 30));
        first.insert("body_digest".into(), prior.clone());
        let J::Object(second) = &mut rows[0] else {
            panic!()
        };
        second.insert("key".into(), J::string(&firm));
        second.insert("predecessor".into(), prior);
        rows.insert(0, J::Object(first));
        data.insert(
            "active_keys".into(),
            J::Array(vec![J::string(&firm), J::string(&usage)]),
        );
        assert!(valid(&data, &cuts));
        let Some(J::Array(rows)) = data.get_mut("receipts") else {
            panic!()
        };
        rows.reverse();
        assert!(!valid(&data, &cuts));
    }

    #[test]
    fn a_correct_last_selector_cannot_hide_a_broken_prefix() {
        let (data, cuts) = history(5);
        for (list, index, field, value) in [
            ("receipts", 0, "workpaper_digest", J::string("e".repeat(64))),
            (
                "receipts",
                0,
                "key",
                J::string(key(0).replace("bk_gas", "bk_oil")),
            ),
            ("receipts", 0, "ledger", J::string("f".repeat(64))),
            ("receipts", 0, "credit", J::string("489.1")),
            (
                "receipts",
                0,
                "by_agreement_cents",
                J::Object(Fields::new()),
            ),
            ("receipts", 1, "withdraws", J::string(key(2))),
            ("receipts", 1, "amount_cents", J::string("1")),
            ("receipts", 2, "predecessor", J::string("genesis")),
            ("receipts", 2, "key", J::string(key(0))),
            ("receipts", 3, "approval", J::string("another")),
            ("corrections", 0, "postings", J::Array(vec![])),
            ("corrections", 0, "accounts", J::Array(vec![])),
            ("corrections", 0, "accounts", revenue(2, 1)),
            ("corrections", 1, "accounts", revenue(1, 0)),
            ("corrections", 2, "accounts", revenue(0, 2)),
            ("corrections", 3, "accounts", revenue(1, 2)),
            ("corrections", 1, "generation", J::unsigned(1)),
            ("corrections", 1, "replaces", J::string("e".repeat(64))),
            ("corrections", 1, "ledger", J::string("e".repeat(64))),
            ("corrections", 2, "approval", J::string("approved_1")),
        ] {
            let mut changed = data.clone();
            let Some(J::Array(rows)) = changed.get_mut(list) else {
                panic!()
            };
            let J::Object(row) = &mut rows[index] else {
                panic!()
            };
            assert_ne!(row.insert(field.into(), value.clone()).unwrap(), value);
            assert!(!valid(&changed, &cuts), "{list} {index} {field}");
        }
        for field in ["action", "prior_key", "key"] {
            let mut changed = data.clone();
            let Some(J::Array(rows)) = changed.get_mut("corrections") else {
                panic!()
            };
            let J::Object(row) = rows.last_mut().unwrap() else {
                panic!()
            };
            let Some(J::Array(events)) = row.get_mut("postings") else {
                panic!()
            };
            let J::Object(event) = &mut events[0] else {
                panic!()
            };
            let wrong = J::string(if field == "action" {
                "post".to_string()
            } else {
                key(0)
            });
            assert_ne!(event.insert(field.into(), wrong.clone()).unwrap(), wrong);
            assert!(!valid(&changed, &cuts), "{field}");
        }
    }
}
