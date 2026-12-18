//! Conditional base freight gap on closed, caller-supplied registers. No
//! inference from a ceiling, a missing invoice export or an unmatched line.
use super::{
    Amounts, INVALID, J, Map, RANGE, RateBasisInterval, Result, document_hash, fields, interval,
    microbarrels, register_volume, string, whole,
};
use std::cmp::Reverse;

#[derive(Debug, Eq, PartialEq)]
struct Gap {
    remaining_floor: i128,
    billed_rate: i128,
    unbilled: i128,
    total: i128,
}

fn compare(units: i128, supported: i128, billed: i128, amounts: &Amounts) -> Result<Option<Gap>> {
    if billed > supported {
        // Reconcile duplicates or a bad ticket first. Do not extrapolate from
        // a discounted price on barrels that may never have been delivered.
        return Ok(None);
    }
    // Retain the lower cent for each observed split and treat the remaining
    // quantity as one extension. Count ALL charges on this ticket, so a high
    // price on a partial bill reduces the residual gap before it is flagged.
    let remaining_floor = Amounts::compare(units, supported - billed, 0)?.floor;
    let benchmark = amounts.floor.checked_add(remaining_floor).ok_or(RANGE)?;
    let total = (benchmark - amounts.charged).max(0);
    let billed_rate = (amounts.floor - amounts.charged).max(0);
    Ok(Some(Gap {
        remaining_floor,
        billed_rate,
        unbilled: total - billed_rate,
        total,
    }))
}

fn cents(n: i128) -> J {
    J::string(n.to_string())
}

pub(super) struct Screen {
    controls: J,
    window: (i64, i64),
    expected_count: usize,
    expected_volume: i128,
    units: i128,
    volume: i128,
    rate_gap: i128,
    unbilled_gap: i128,
    conflicts: u64,
    rows: Vec<((Reverse<Option<i128>>, String), J)>,
}

impl Screen {
    pub(super) fn new(
        controls: &J,
        period: RateBasisInterval,
        lines: usize,
        billed: i128,
        charged: i128,
        units: i128,
    ) -> Result<Self> {
        let row = fields(
            controls,
            &[
                "from_unix_seconds",
                "until_unix_seconds",
                "ticket_register_sha256",
                "invoice_register_sha256",
                "ticket_count",
                "ticket_quantity_bbl",
                "line_count",
                "billed_quantity_bbl",
                "base_transport_cents",
            ],
            None,
        )?;
        let window = interval(row, period)?;
        if document_hash(string(row, "ticket_register_sha256")?)?
            == document_hash(string(row, "invoice_register_sha256")?)?
        {
            return Err("Supply distinct shipment and invoice register hashes.");
        }
        let Some(J::Number(count)) = row.get("ticket_count") else {
            return Err(INVALID);
        };
        let expected_count = count.parse::<usize>().map_err(|_| INVALID)?;
        if !(1..=256).contains(&expected_count) {
            return Err("Supply 1 to 256 billable tickets in the closed register.");
        }
        let expected_volume = microbarrels(string(row, "ticket_quantity_bbl")?)?;
        if row.get("line_count") != Some(&J::unsigned(lines as u64))
            || register_volume(string(row, "billed_quantity_bbl")?)? != billed
            || whole(string(row, "base_transport_cents")?)? != charged
        {
            return Err(
                "Invoice lines do not reconcile to the register count, barrels and base freight cents.",
            );
        }
        Ok(Self {
            controls: controls.clone(),
            window,
            expected_count,
            expected_volume,
            units,
            volume: 0,
            rate_gap: 0,
            unbilled_gap: 0,
            conflicts: 0,
            rows: Vec::with_capacity(expected_count),
        })
    }

    pub(super) fn ticket(
        &mut self,
        key: &str,
        service: (i64, i64),
        supported: i128,
        billed: i128,
        amounts: &Amounts,
    ) -> Result<()> {
        if service.0 < self.window.0 || service.1 > self.window.1 {
            return Err("Ticket service falls outside the closed register window.");
        }
        self.volume = self.volume.checked_add(supported).ok_or(RANGE)?;
        let gap = compare(self.units, supported, billed, amounts)?;
        let reason = if let Some(g) = &gap {
            self.rate_gap = self.rate_gap.checked_add(g.billed_rate).ok_or(RANGE)?;
            self.unbilled_gap = self.unbilled_gap.checked_add(g.unbilled).ok_or(RANGE)?;
            match (g.billed_rate > 0, g.unbilled > 0) {
                (true, true) => "rate_and_volume",
                (true, false) => "billed_rate",
                (false, true) if billed == 0 => "unbilled",
                (false, true) => "partial_volume",
                (false, false) => "no_gap",
            }
        } else {
            self.conflicts += 1;
            "excess_volume"
        };
        let row = Map::from([
            ("ticket_id".into(), J::string(key)),
            ("reason".into(), J::string(reason)),
            (
                "billed_floor_cents".into(),
                gap.as_ref().map_or(J::Null, |_| cents(amounts.floor)),
            ),
            (
                "unbilled_floor_cents".into(),
                gap.as_ref().map_or(J::Null, |g| cents(g.remaining_floor)),
            ),
            (
                "billed_rate_gap_cents".into(),
                gap.as_ref().map_or(J::Null, |g| cents(g.billed_rate)),
            ),
            (
                "unbilled_gap_cents".into(),
                gap.as_ref().map_or(J::Null, |g| cents(g.unbilled)),
            ),
            (
                "gap_cents".into(),
                gap.as_ref().map_or(J::Null, |g| cents(g.total)),
            ),
        ]);
        self.rows
            .push(((Reverse(gap.map(|g| g.total)), key.into()), J::Object(row)));
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<J> {
        if self.rows.len() != self.expected_count || self.volume != self.expected_volume {
            return Err(
                "Tickets do not reconcile to the declared shipment count and billable barrels.",
            );
        }
        self.rows.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let total = self.rate_gap.checked_add(self.unbilled_gap).ok_or(RANGE)?;
        Ok(J::Object(Map::from([
            ("registers".into(), self.controls),
            ("register_source".into(), J::string("caller_unverified")),
            ("complete".into(), J::Bool(self.conflicts == 0)),
            ("conflict_count".into(), J::unsigned(self.conflicts)),
            ("known_billed_rate_gap_cents".into(), cents(self.rate_gap)),
            ("known_unbilled_gap_cents".into(), cents(self.unbilled_gap)),
            ("known_gap_cents".into(), cents(total)),
            (
                "gap_cents".into(),
                if self.conflicts == 0 {
                    cents(total)
                } else {
                    J::Null
                },
            ),
            (
                "rows".into(),
                J::Array(self.rows.into_iter().map(|(_, row)| row).collect()),
            ),
        ])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ceiling_compute::invoice::SCALE;

    #[test]
    fn existing_charges_cover_the_billed_component_then_missing_barrels() {
        let amount = |charged| Amounts::compare(12500, 600_000_000_000, charged).unwrap();
        let gap = |charged| {
            compare(12500, 1_000_000_000_000, 600_000_000_000, &amount(charged))
                .unwrap()
                .unwrap()
        };
        assert_eq!(
            gap(70_000_000),
            Gap {
                remaining_floor: 50_000_000,
                billed_rate: 5_000_000,
                unbilled: 50_000_000,
                total: 55_000_000
            }
        );
        assert_eq!(gap(80_000_000).unbilled, 45_000_000);
        assert_eq!(gap(125_000_000).total, 0);
        assert_eq!(gap(150_000_000).total, 0);
        assert_eq!(
            compare(12500, 1, 600_000_000_000, &amount(1)).unwrap(),
            None
        );
    }

    #[test]
    fn conservative_splits_and_residual_reconcile_without_double_counting() {
        for rate in [0, 1, 97, 12_500, 14_184] {
            let floor = |qty: i128| qty * rate / SCALE;
            for x in [1, 125_000, 1_000_000, 2_000_000] {
                for y in [1, 999_999, 3_000_000] {
                    for z in [0, 1, 1_000_000, 5_000_000] {
                        for (a, b) in [
                            (0, 0),
                            (floor(x), floor(y)),
                            (floor(x) + 1, floor(y) + 1),
                            (500, 0),
                            (1, 9999),
                        ] {
                            let mut amounts = Amounts::compare(rate, x, a).unwrap();
                            amounts.add(&Amounts::compare(rate, y, b).unwrap()).unwrap();
                            let g = compare(rate, x + y + z, x + y, &amounts).unwrap().unwrap();
                            assert_eq!(g.total, (floor(x) + floor(y) + floor(z) - a - b).max(0));
                            assert_eq!(g.total, g.billed_rate + g.unbilled);
                            assert!((0..=floor(z)).contains(&g.unbilled));
                            assert!(g.total <= (floor(x + y + z) - a - b).max(0));
                            if z == 0 && a >= floor(x) && b >= floor(y) {
                                assert_eq!(g.total, 0);
                            }
                        }
                    }
                }
            }
        }
        assert!(compare(i128::MAX, 2, 0, &Amounts::default()).is_err());
        assert!(
            compare(
                10000,
                10000,
                0,
                &Amounts {
                    floor: i128::MAX,
                    ..Amounts::default()
                }
            )
            .is_err()
        );
    }
}
