//! Reconcile each billable ticket once across the whole batch. The ticket
//! and invoice hashes identify caller evidence, never a verified payment.
use super::component::Screen;
use super::{
    Amounts, BTreeMap, BTreeSet, INVALID, J, Map, RANGE, RateBasisInterval, Result, document,
    fields, id, interval, microbarrels, string,
};
use super::{revenue, settlement};
use std::cmp::Reverse;

pub(super) struct Manifest<'a> {
    groups: BTreeMap<&'a str, Group<'a>>,
    documents: BTreeSet<&'a str>,
}

struct Group<'a> {
    service: (i64, i64),
    ticket: Option<(&'a str, i128)>,
    billing: Billing,
    component: Amounts,
}

#[derive(Default)]
pub(super) struct Billing {
    lines: u64,
    quantity: i128,
    charged: i128,
    price_above: i128,
}

impl Billing {
    pub(super) fn add(&mut self, quantity: i128, amount: &Amounts) -> Result<()> {
        self.quantity = self.quantity.checked_add(quantity).ok_or(RANGE)?;
        self.charged = self.charged.checked_add(amount.charged).ok_or(RANGE)?;
        self.price_above = self.price_above.checked_add(amount.above).ok_or(RANGE)?;
        self.lines += 1;
        Ok(())
    }

    fn compare(&self, units: i128, supported: i128) -> Result<(i128, i128)> {
        // For n split lines, sum(ceil(x_i)) <= ceil(sum(x_i)) + n - 1.
        // Remove every price exception before testing the remaining charge
        // against that upper bound. Never monetize excess barrels on their
        // own: discounted freight may still be below the supported bound.
        let bound = Amounts::compare(units, supported, 0)?
            .ceil
            .checked_add(i128::from(self.lines.saturating_sub(1)))
            .ok_or(RANGE)?;
        let incremental = if self.quantity > supported {
            (self.charged - self.price_above - bound).max(0)
        } else {
            0
        };
        Ok((bound, incremental))
    }

    pub(super) fn review(&self, units: i128, supported: i128) -> Result<i128> {
        let (_, extra) = self.compare(units, supported)?;
        self.price_above.checked_add(extra).ok_or(RANGE)
    }
}

fn decimal(n: i128) -> J {
    J::string(n.to_string())
}

impl<'a> Manifest<'a> {
    pub(super) fn new(request: &'a Map, period: RateBasisInterval) -> Result<Self> {
        let Some(J::Array(items)) = request.get("tickets") else {
            return Err(INVALID);
        };
        if items.len() > 256 {
            return Err("Supply at most 256 distinct billable tickets.");
        }
        let mut groups = BTreeMap::new();
        let mut documents = BTreeSet::new();
        for item in items {
            let row = fields(
                item,
                &[
                    "ticket_id",
                    "document_sha256",
                    "company_id",
                    "movement_id",
                    "basis_id",
                    "from_unix_seconds",
                    "until_unix_seconds",
                    "quantity_bbl",
                ],
                None,
            )?;
            if ["company_id", "movement_id", "basis_id"]
                .iter()
                .any(|k| row.get(*k) != request.get(*k))
            {
                return Err(
                    "Ticket does not match the authorized carrier, movement or barrel basis.",
                );
            }
            let key = id(row, "ticket_id")?;
            let sha = document(row)?;
            let quantity = microbarrels(string(row, "quantity_bbl")?)?;
            let group = Group {
                service: interval(row, period)?,
                ticket: Some((sha, quantity)),
                billing: Billing::default(),
                component: Amounts::default(),
            };
            if !documents.insert(sha) || groups.insert(key, group).is_some() {
                return Err("Supply one independent document per unique ticket.");
            }
        }
        Ok(Self { groups, documents })
    }

    pub(super) fn bill(
        &mut self,
        key: &'a str,
        invoice_sha: &str,
        service: (i64, i64),
        quantity: i128,
        amount: &Amounts,
        at_rate: Option<&Amounts>,
    ) -> Result<()> {
        if self.documents.contains(invoice_sha) {
            return Err("A ticket cannot reuse an invoice document.");
        }
        let group = self.groups.entry(key).or_insert_with(|| Group {
            service,
            ticket: None,
            billing: Billing::default(),
            component: Amounts::default(),
        });
        if group.service != service {
            return Err("All lines for a ticket must match its exact service interval.");
        }
        if let Some(amount) = at_rate {
            group.component.add(amount)?;
        }
        group.billing.add(quantity, amount)
    }

    pub(super) fn finish(
        self,
        units: i128,
        mut rate: Option<&mut Screen>,
        mut revenue: Option<&mut revenue::Screen>,
        mut settlement: Option<&mut settlement::Screen<'_>>,
    ) -> Result<J> {
        let mut ranked = Vec::with_capacity(self.groups.len());
        let mut missing = 0;
        let mut excess = 0;
        let mut unbilled = 0;
        let mut part = 0;
        let mut supported_volume = 0i128;
        let mut excess_volume = 0i128;
        let mut unbilled_volume = 0i128;
        let mut price = 0i128;
        let mut volume = 0i128;
        for (
            key,
            Group {
                service,
                ticket,
                billing,
                component,
            },
        ) in self.groups
        {
            price = price.checked_add(billing.price_above).ok_or(RANGE)?;
            let mut row = Map::from([
                ("ticket_id".into(), J::string(key)),
                ("from_unix_seconds".into(), J::Number(service.0.to_string())),
                (
                    "until_unix_seconds".into(),
                    J::Number(service.1.to_string()),
                ),
                ("line_count".into(), J::unsigned(billing.lines)),
                ("billed_microbbl".into(), decimal(billing.quantity)),
                ("base_transport_cents".into(), decimal(billing.charged)),
                ("price_above_cents".into(), decimal(billing.price_above)),
            ]);
            let status;
            let mut known = billing.price_above;
            if let Some((sha, q)) = ticket {
                let over = (billing.quantity - q).max(0);
                let under = (q - billing.quantity).max(0);
                supported_volume = supported_volume.checked_add(q).ok_or(RANGE)?;
                excess_volume = excess_volume.checked_add(over).ok_or(RANGE)?;
                unbilled_volume = unbilled_volume.checked_add(under).ok_or(RANGE)?;
                let (bound, incremental) = billing.compare(units, q)?;
                volume = volume.checked_add(incremental).ok_or(RANGE)?;
                known = known.checked_add(incremental).ok_or(RANGE)?;
                status = if over > 0 {
                    excess += 1;
                    "excess_volume"
                } else if billing.lines == 0 {
                    unbilled += 1;
                    "unbilled"
                } else if under > 0 {
                    part += 1;
                    "part_billed"
                } else {
                    "matched"
                };
                row.extend([
                    ("ticket_sha256".into(), J::string(sha)),
                    ("supported_microbbl".into(), decimal(q)),
                    ("excess_microbbl".into(), decimal(over)),
                    ("unbilled_microbbl".into(), decimal(under)),
                    ("split_ceiling_cents".into(), decimal(bound)),
                    ("volume_above_cents".into(), decimal(incremental)),
                    ("review_cents".into(), decimal(known)),
                ]);
            } else {
                missing += 1;
                status = "missing_ticket";
                for name in [
                    "ticket_sha256",
                    "supported_microbbl",
                    "excess_microbbl",
                    "unbilled_microbbl",
                    "split_ceiling_cents",
                    "volume_above_cents",
                    "review_cents",
                ] {
                    row.insert(name.into(), J::Null);
                }
            }
            if let Some(screen) = revenue.as_deref_mut() {
                let (_, supported) = ticket
                    .ok_or("A closed register needs a billable ticket for every invoice line.")?;
                screen.ticket(key, service, supported, billing.quantity, &component)?;
            }
            if let Some(screen) = rate.as_deref_mut() {
                // Reconcile the same quantity and splits independently at both
                // prices. One dollar can move from volume to price on repricing.
                let at_rate = Billing {
                    price_above: component.above,
                    ..billing
                };
                let extra = ticket
                    .map(|(_, q)| at_rate.compare(screen.units(), q).map(|(_, v)| v))
                    .transpose()?;
                if let Some(snapshot) = settlement.as_deref_mut() {
                    let (sha, supported) = ticket.ok_or(INVALID)?;
                    let gross = component
                        .above
                        .checked_add(extra.ok_or(INVALID)?)
                        .ok_or(RANGE)?;
                    snapshot.ticket(key, sha, supported, gross)?;
                }
                screen.ticket(key, known, component.above, extra)?;
            }
            row.insert("status".into(), J::string(status));
            row.insert("known_review_cents".into(), decimal(known));
            ranked.push(((Reverse(known), key), J::Object(row)));
        }
        ranked.sort_unstable_by_key(|(order, _)| *order);
        let known = price.checked_add(volume).ok_or(RANGE)?;
        Ok(J::Object(Map::from([
            ("ticket_source".into(), J::string("caller_unverified")),
            ("complete".into(), J::Bool(missing == 0)),
            (
                "ticket_count".into(),
                J::unsigned(self.documents.len() as u64),
            ),
            ("missing_count".into(), J::unsigned(missing)),
            ("excess_count".into(), J::unsigned(excess)),
            ("part_billed_count".into(), J::unsigned(part)),
            ("unbilled_count".into(), J::unsigned(unbilled)),
            ("supported_microbbl".into(), decimal(supported_volume)),
            ("known_excess_microbbl".into(), decimal(excess_volume)),
            ("unbilled_microbbl".into(), decimal(unbilled_volume)),
            ("price_above_cents".into(), decimal(price)),
            ("known_volume_above_cents".into(), decimal(volume)),
            ("known_review_cents".into(), decimal(known)),
            (
                "review_cents".into(),
                if missing == 0 {
                    decimal(known)
                } else {
                    J::Null
                },
            ),
            (
                "rows".into(),
                J::Array(ranked.into_iter().map(|(_, row)| row).collect()),
            ),
        ])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ceiling_compute::invoice::SCALE;

    #[test]
    fn every_legal_split_fits_even_when_each_line_rounds_up() {
        for rate in [0, 1, 100, 14_184, 999_999] {
            let mut billing = Billing::default();
            for n in 1..=256 {
                let q = (n * 1_234_567) % 1_000_000 + 1;
                let rounded_up = (rate * q + SCALE - 1) / SCALE;
                billing
                    .add(q, &Amounts::compare(rate, q, rounded_up).unwrap())
                    .unwrap();
                let (cap, volume) = billing.compare(rate, billing.quantity).unwrap();
                assert!(billing.charged <= cap);
                assert_eq!((billing.price_above, volume), (0, 0));
                assert_eq!(billing.compare(rate, billing.quantity + 1).unwrap().1, 0);
            }
        }
    }

    #[test]
    fn repricing_cannot_stack_duplicate_ticket_dollars_on_top_of_price_flags() {
        for quantity in [1, 250_000, 1_000_000, 1_999_999] {
            for supported in [1, quantity, quantity * 2, quantity * 3] {
                for lower in [0, 1, 12_500, 14_183, 14_184] {
                    for charges in [[0, 0], [1, 1], [140, 140], [142, 0], [170, 280]] {
                        let review = |units| {
                            let mut bill = Billing::default();
                            for charge in charges {
                                bill.add(
                                    quantity,
                                    &Amounts::compare(units, quantity, charge).unwrap(),
                                )
                                .unwrap();
                            }
                            let known =
                                bill.price_above + bill.compare(units, supported).unwrap().1;
                            let ceil = |q| (units * q + SCALE - 1) / SCALE;
                            let price = charges
                                .into_iter()
                                .map(|c| (c - ceil(quantity)).max(0))
                                .sum::<i128>();
                            assert_eq!(
                                known,
                                price.max(charges.iter().sum::<i128>() - ceil(supported) - 1)
                            );
                            known
                        };
                        let old = review(14_184);
                        let new = review(lower);
                        assert!(old <= new && new <= charges.iter().sum::<i128>());
                    }
                }
            }
        }
    }

    #[test]
    fn price_and_volume_never_count_the_same_cent() {
        for rate in [0, 1, 14_184] {
            for supported in [1, 500_000, 1_000_000, 1_999_999, 2_000_000] {
                for a in [0, 1, 141, 142, 143, 1_000_000] {
                    for b in [0, 1, 142, 999] {
                        let mut billing = Billing::default();
                        for paid in [a, b] {
                            billing
                                .add(1_000_000, &Amounts::compare(rate, 1_000_000, paid).unwrap())
                                .unwrap();
                        }
                        let (cap, extra) = billing.compare(rate, supported).unwrap();
                        let review = billing.price_above + extra;
                        assert_eq!(review, billing.price_above.max(a + b - cap));
                        assert!(review <= a + b);
                    }
                }
            }
        }
        let mut one = Billing::default();
        one.add(
            2_000_000_000_000,
            &Amounts::compare(14_184, 2_000_000_000_000, 300_000_000).unwrap(),
        )
        .unwrap();
        assert_eq!(one.price_above, 16_320_000);
        assert_eq!(
            one.compare(14_184, 1_000_000_000_000).unwrap(),
            (141_840_000, 141_840_000)
        );
        assert!(one.compare(14_184, i128::MAX).is_err());
    }
}
