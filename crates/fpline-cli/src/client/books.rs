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
        let live = journal
            .slots
            .values()
            .filter(|(_, key)| key.is_some())
            .count();
        write!(
            guide,
            " · new receipts {added} · active {live}\n  fpline books slot show \
            --book {book} --period {period} --outbox-at {recorded} \
            --approved-digest {pin} --outbox-digest {export} --human"
        )
        .ok()?;
        previous = Some(digest);
    }
    let live: BTreeSet<_> = journal.slots.values().filter_map(|(_, key)| *key).collect();
    (pending.next().is_none() && live.into_iter().map(Some).eq(active.iter().map(J::as_str)))
        .then_some(guide)
}

#[derive(Default)]
struct Journal<'a> {
    head: Option<&'a str>,
    bodies: BTreeSet<&'a str>,
    // A withdrawal clears the live key but still consumes a generation.
    slots: BTreeMap<&'a str, (usize, Option<&'a str>)>,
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
        if parts.next()? != "fpline1"
            || parts.next()? != world
            || parts.next()?.strip_prefix("fa.")?.is_empty()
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
        let (next, live) = self.slots.entry(slot).or_default();
        let body = row.get("body_digest")?.as_str()?;
        if generation != next.to_string()
            || !books_pin(body.strip_prefix("blake3:")?)
            || !self.bodies.insert(body)
            || row.get("predecessor")?.as_str()? != self.head.unwrap_or("genesis")
        {
            return None;
        }
        let amount = row.get("amount_cents")?.as_str()?;
        let cents = amount.parse::<i128>().ok()?;
        if cents < 0
            || amount != cents.to_string()
            || row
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
        *live = (cents != 0).then_some(key);
        *next += 1;
        self.head = Some(body);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLD: &str = "sim.w7kq2ma.3e81c0d9";

    fn key(n: usize) -> String {
        format!("fpline1:{WORLD}:fa.rev-usage:bk_gas:GasCo.gas:PM2026-02:g{n}")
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
                        "amount_cents".into(),
                        J::string(if i == 1 { "0" } else { "1" }),
                    ),
                    ("body_digest".into(), body.clone()),
                    ("predecessor".into(), head),
                ]);
                head = body;
                if i == 1 {
                    row.insert("withdraws".into(), J::string(key(0)));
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
            assert_eq!(
                lines.next().unwrap(),
                format!(
                    "{label} · workpaper wkp_{i} · approval approved_{i} · new receipts {new} · active {live}"
                )
            );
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
            ("receipts", 1, "withdraws", J::string(key(2))),
            ("receipts", 1, "amount_cents", J::string("1")),
            ("receipts", 2, "predecessor", J::string("genesis")),
            ("receipts", 2, "key", J::string(key(0))),
            ("receipts", 3, "approval", J::string("another")),
            ("corrections", 0, "postings", J::Array(vec![])),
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
