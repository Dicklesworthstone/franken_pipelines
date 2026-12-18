//! Read-only allocation of gross component exceptions between cash and open AP.
//! The snapshot is caller evidence. Never infer payment from an invoice.
use super::{
    Amounts, BTreeMap, BTreeSet, INVALID, J, Map, RANGE, Result, document, document_hash, fields,
    id, seconds, string, tickets::Billing, whole,
};
use std::cmp::Reverse;

#[derive(Default, PartialEq, Eq, Debug)]
struct Balance {
    paid: i128,
    refunded: i128,
    credited: i128,
    open: i128,
}

impl Balance {
    fn read(row: &Map) -> Result<Self> {
        let amount = |key| whole(string(row, key)?);
        Ok(Self {
            paid: amount("paid_cents")?,
            refunded: amount("refunded_cents")?,
            credited: amount("credited_cents")?,
            open: amount("open_cents")?,
        })
    }

    fn add(&mut self, other: &Self) -> Result<()> {
        self.paid = self.paid.checked_add(other.paid).ok_or(RANGE)?;
        self.refunded = self.refunded.checked_add(other.refunded).ok_or(RANGE)?;
        self.credited = self.credited.checked_add(other.credited).ok_or(RANGE)?;
        self.open = self.open.checked_add(other.open).ok_or(RANGE)?;
        Ok(())
    }

    fn net(&self, charge: i128) -> Result<(i128, i128)> {
        // A cash return extinguishes paid freight. An applied credit extinguishes
        // unpaid freight. Never report the same adjustment in both fields.
        let gross = self
            .paid
            .checked_add(self.credited)
            .and_then(|n| n.checked_add(self.open))
            .ok_or(RANGE)?;
        if gross != charge || self.refunded > self.paid {
            return Err(
                "Reconcile paid plus credited plus open to the gross line and refunds to cash paid.",
            );
        }
        Ok((
            self.paid - self.refunded,
            gross - self.refunded - self.credited,
        ))
    }
}

#[derive(Default)]
struct Position {
    cash: Billing,
    net: Billing,
}

impl Position {
    fn apply(&mut self, units: i128, quantity: i128, gross: i128, balance: &Balance) -> Result<()> {
        let (paid, net) = balance.net(gross)?;
        // Keep every original split and its volume, including fully relieved
        // lines. This preserves the same rounding allowance at all three stages.
        self.cash
            .add(quantity, &Amounts::compare(units, quantity, paid)?)?;
        self.net
            .add(quantity, &Amounts::compare(units, quantity, net)?)
    }

    fn review(&self, units: i128, supported: i128, gross: i128) -> Result<Review> {
        let paid = self.cash.review(units, supported)?;
        let remaining = self.net.review(units, supported)?;
        if paid > remaining || remaining > gross {
            return Err(RANGE);
        }
        Ok(Review {
            gross,
            remaining,
            paid,
        })
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Review {
    gross: i128,
    remaining: i128,
    paid: i128,
}

impl Review {
    fn add(&mut self, other: &Self) -> Result<()> {
        self.gross = self.gross.checked_add(other.gross).ok_or(RANGE)?;
        self.remaining = self.remaining.checked_add(other.remaining).ok_or(RANGE)?;
        self.paid = self.paid.checked_add(other.paid).ok_or(RANGE)?;
        Ok(())
    }

    fn open(&self) -> i128 {
        self.remaining - self.paid
    }

    fn output(&self) -> Map {
        let cents = |n: i128| J::string(n.to_string());
        Map::from([
            ("gross_review_cents".into(), cents(self.gross)),
            (
                "relieved_review_cents".into(),
                cents(self.gross - self.remaining),
            ),
            ("remaining_review_cents".into(), cents(self.remaining)),
            ("paid_review_cents".into(), cents(self.paid)),
            ("open_review_cents".into(), cents(self.open())),
        ])
    }
}

pub(super) struct Screen<'a> {
    snapshot: &'a Map,
    source: &'a str,
    units: i128,
    allocations: BTreeMap<(&'a str, &'a str), &'a Map>,
    totals: Balance,
    groups: BTreeMap<String, Position>,
    review: Review,
    rows: Vec<(String, Review)>,
}

impl<'a> Screen<'a> {
    pub(super) fn new(snapshot: &'a J, registers: &J, count: usize, units: i128) -> Result<Self> {
        let row = fields(
            snapshot,
            &[
                "statement_sha256",
                "as_of_unix_seconds",
                "allocation_count",
                "paid_cents",
                "refunded_cents",
                "credited_cents",
                "open_cents",
                "allocations",
            ],
            None,
        )?;
        let J::Object(controls) = registers else {
            return Err(INVALID);
        };
        let source = document_hash(string(row, "statement_sha256")?)?;
        if source == string(controls, "invoice_register_sha256")?
            || source == string(controls, "ticket_register_sha256")?
            || seconds(row, "as_of_unix_seconds")? < seconds(controls, "until_unix_seconds")?
        {
            return Err(
                "Supply an independent payable statement at or after the service window close.",
            );
        }
        let Some(J::Array(items)) = row.get("allocations") else {
            return Err(INVALID);
        };
        if items.len() != count || row.get("allocation_count") != Some(&J::unsigned(count as u64)) {
            return Err("Supply one settlement allocation for every invoice line.");
        }
        let mut allocations = BTreeMap::new();
        let mut ids = BTreeSet::new();
        for item in items {
            let entry = fields(
                item,
                &[
                    "allocation_id",
                    "invoice_id",
                    "line_id",
                    "document_sha256",
                    "paid_cents",
                    "refunded_cents",
                    "credited_cents",
                    "open_cents",
                ],
                None,
            )?;
            let key = (id(entry, "invoice_id")?, id(entry, "line_id")?);
            if !ids.insert(id(entry, "allocation_id")?) || allocations.insert(key, entry).is_some()
            {
                return Err("Duplicate allocation ID or repeated settlement for one invoice line.");
            }
        }
        Ok(Self {
            snapshot: row,
            source,
            units,
            allocations,
            totals: Balance::default(),
            groups: BTreeMap::new(),
            review: Review::default(),
            rows: Vec::new(),
        })
    }

    pub(super) fn line(
        &mut self,
        ticket: &str,
        key: (&'a str, &'a str),
        sha: &str,
        quantity: i128,
        gross: i128,
    ) -> Result<()> {
        let entry = self
            .allocations
            .remove(&key)
            .ok_or("Missing settlement for this invoice line.")?;
        if sha == self.source || document(entry)? != sha {
            return Err(
                "Match each allocation to its exact invoice document and use a separate payable statement.",
            );
        }
        let balance = Balance::read(entry)?;
        self.totals.add(&balance)?;
        self.groups
            .entry(ticket.into())
            .or_default()
            .apply(self.units, quantity, gross, &balance)
    }

    pub(super) fn ticket(
        &mut self,
        key: &str,
        sha: &str,
        supported: i128,
        gross: i128,
    ) -> Result<()> {
        if sha == self.source {
            return Err("A payable statement cannot also be a shipment ticket.");
        }
        let position = self.groups.remove(key).unwrap_or_default();
        let review = position.review(self.units, supported, gross)?;
        self.review.add(&review)?;
        self.rows.push((key.into(), review));
        Ok(())
    }

    pub(super) fn finish(self) -> Result<J> {
        if !self.allocations.is_empty()
            || !self.groups.is_empty()
            || self.totals != Balance::read(self.snapshot)?
        {
            return Err("Reconcile all payable allocations to the statement and ticket totals.");
        }
        let priority = |value: fn(&Review) -> i128| {
            let mut rank: Vec<_> = self
                .rows
                .iter()
                .filter(|(_, review)| value(review) > 0)
                .map(|(key, review)| (Reverse(value(review)), key))
                .collect();
            rank.sort_unstable();
            J::Array(rank.into_iter().map(|(_, id)| J::string(id)).collect())
        };
        let mut result = Map::from([
            ("statement_source".into(), J::string("caller_unverified")),
            ("paid_priority".into(), priority(|r| r.paid)),
            ("open_priority".into(), priority(Review::open)),
            ("totals".into(), J::Object(self.review.output())),
        ]);
        for (key, value) in self.snapshot {
            if key != "allocations" {
                result.insert(key.clone(), value.clone());
            }
        }
        let rows = self
            .rows
            .into_iter()
            .map(|(key, review)| {
                let mut row = review.output();
                row.insert("ticket_id".into(), J::string(key));
                J::Object(row)
            })
            .collect();
        result.insert("rows".into(), J::Array(rows));
        Ok(J::Object(result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ceiling_compute::invoice::SCALE;

    #[test]
    fn paid_duplicate_and_credited_open_balance_share_one_ticket_cap() {
        let mut p = Position::default();
        let qty = 1_000_000_000_000;
        p.apply(
            12_500,
            qty,
            125_000_000,
            &Balance {
                paid: 125_000_000,
                ..Balance::default()
            },
        )
        .unwrap();
        p.apply(
            12_500,
            qty,
            125_000_000,
            &Balance {
                paid: 50_000_000,
                refunded: 10_000_000,
                credited: 25_000_000,
                open: 50_000_000,
            },
        )
        .unwrap();
        let r = p.review(12_500, qty, 124_999_999).unwrap();
        assert_eq!(
            r,
            Review {
                gross: 124_999_999,
                remaining: 89_999_999,
                paid: 39_999_999
            }
        );
        assert_eq!(r.open(), 50_000_000);
    }

    #[test]
    fn adjustments_cannot_create_exceptions_or_shift_relief_across_splits() {
        // Recompute independently with adjacent cent caps and one cent of
        // extra rounding room for the second split.
        for rate in [0, 1, 12_500, 14_184] {
            let cap = |q: i128| (q * rate + SCALE - 1) / SCALE;
            for (x, y) in [(1, 1), (200_000, 800_000), (1_000_000, 1_000_000)] {
                for supported in [1, x, x + y, 3_000_000] {
                    let flag = |a: i128, b: i128| {
                        ((a - cap(x)).max(0) + (b - cap(y)).max(0)).max(a + b - cap(supported) - 1)
                    };
                    for paid in [0, 1, 100, 175] {
                        for refunded in [0, paid / 2, paid] {
                            for credit in [0, (175 - paid) / 2, 175 - paid] {
                                let open = 175 - paid - credit;
                                let mut p = Position::default();
                                p.apply(
                                    rate,
                                    x,
                                    175,
                                    &Balance {
                                        paid,
                                        refunded,
                                        credited: credit,
                                        open,
                                    },
                                )
                                .unwrap();
                                p.apply(
                                    rate,
                                    y,
                                    140,
                                    &Balance {
                                        paid: 100,
                                        refunded: 10,
                                        credited: 5,
                                        open: 35,
                                    },
                                )
                                .unwrap();
                                let r = p.review(rate, supported, flag(175, 140)).unwrap();
                                assert_eq!(r.paid, flag(paid - refunded, 90));
                                assert_eq!(r.remaining, flag(175 - refunded - credit, 125));
                                assert!((0..=open + 35).contains(&r.open()));
                                assert!(
                                    (0..=refunded + credit + 15).contains(&(r.gross - r.remaining))
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bad_payment_balances_and_overflow_fail_before_output() {
        assert!(
            Balance {
                paid: 1,
                refunded: 2,
                ..Balance::default()
            }
            .net(1)
            .is_err()
        );
        assert!(
            Balance {
                paid: 1,
                open: 2,
                ..Balance::default()
            }
            .net(2)
            .is_err()
        );
        assert!(
            Balance {
                paid: i128::MAX,
                credited: 1,
                ..Balance::default()
            }
            .net(0)
            .is_err()
        );
        assert!(
            Balance {
                open: i128::MAX,
                ..Balance::default()
            }
            .add(&Balance {
                open: 1,
                ..Balance::default()
            })
            .is_err()
        );
        assert_eq!(
            Balance {
                paid: i128::MAX,
                refunded: i128::MAX,
                ..Balance::default()
            }
            .net(i128::MAX),
            Ok((0, 0))
        );
    }
}
