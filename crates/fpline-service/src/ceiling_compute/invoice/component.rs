//! A source role called proposed_rate may contain just a filing. Require the
//! selected facts themselves to support the stricter component comparison.
use super::{Amounts, CeilingInput, J, Map, RANGE, ResolvedCeiling, Result, fields, string};
use crate::ceiling_inputs::CeilingPriceRole;
use fpline_claim::{
    Jurisdiction, LegalIntervalSelection, LegalPayloadView, LegalStatus, Retroactivity,
};
use std::cmp::Reverse;

const UNAVAILABLE: &str = "Component review requires an unconditional final current rate and basis for the entire movement. Check legal_inputs and basis_rows or use ceiling-only screening.";
const MISMATCH: &str = "Match rate_reference to the proposed_rate selection fingerprint, schedule and component at this cut.";

fn eligible(status: LegalStatus, retroactivity: &Retroactivity) -> bool {
    matches!(
        status,
        LegalStatus::Final {
            judicial_review_pending: false
        }
    ) && matches!(
        retroactivity,
        Retroactivity::None | Retroactivity::ProspectiveOnly
    )
}

fn unconditional(selection: &LegalIntervalSelection) -> bool {
    !selection.segments().is_empty()
        && selection.segments().iter().all(|segment| {
            let fact = segment.view();
            eligible(fact.status(), fact.retroactivity())
                && matches!(fact.jurisdiction(), Jurisdiction::Ica)
                && fact.conditions().is_empty()
                && fact.refund_conditions().is_empty()
                && fact.resolutions().is_empty()
        })
}

fn selected_units(input: &CeilingInput, resolved: &ResolvedCeiling, pin: &J) -> Result<i128> {
    let args = fields(pin, &["selection_digest", "schedule", "component"], None)?;
    let rate = &resolved
        .legal
        .get(&CeilingPriceRole::ProposedRate)
        .ok_or(UNAVAILABLE)?
        .selection;
    let basis = resolved
        .bases
        .get(&input.spec.basis.id)
        .ok_or(UNAVAILABLE)?;
    // The movement kernel already verifies a complete partition, the physical
    // denominator and one identical price across all selected segments.
    if !unconditional(rate)
        || basis.legal.is_empty()
        || basis.legal.values().any(|s| !unconditional(&s.selection))
    {
        return Err(UNAVAILABLE);
    }
    if string(args, "selection_digest")? != rate.fingerprint().to_hex() {
        return Err(MISMATCH);
    }
    for segment in rate.segments() {
        let LegalPayloadView::Rate {
            schedule,
            component,
            minimum: None,
            maximum: None,
            ..
        } = segment.view().payload()
        else {
            return Err(UNAVAILABLE);
        };
        if string(args, "schedule")? != schedule.as_str()
            || string(args, "component")? != component.as_str()
        {
            return Err(MISMATCH);
        }
    }
    Ok(resolved
        .view
        .proposed_rate
        .as_ref()
        .ok_or(UNAVAILABLE)?
        .units())
}

fn cents(n: i128) -> J {
    J::string(n.to_string())
}

#[derive(Default)]
struct Review {
    known: i128,
    additional: i128,
    missing: bool,
}

impl Review {
    fn add(&mut self, known: i128, previous: i128) -> Result<i128> {
        // The component may equal the ceiling but can never be higher.
        let additional = known
            .checked_sub(previous)
            .filter(|v| *v >= 0)
            .ok_or(RANGE)?;
        self.additional = self.additional.checked_add(additional).ok_or(RANGE)?;
        self.known = self.known.checked_add(known).ok_or(RANGE)?;
        Ok(additional)
    }
}

type Ranked<K> = Vec<((Reverse<i128>, K), J)>;

fn ranked<K: Ord>(mut rows: Ranked<K>) -> J {
    rows.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    J::Array(rows.into_iter().map(|(_, row)| row).collect())
}

pub(super) struct Screen {
    reference: J,
    units: i128,
    totals: Amounts,
    review: Review,
    lines: Ranked<(String, String)>,
    tickets: Option<Ranked<String>>,
}

impl Screen {
    pub(super) fn new(
        input: &CeilingInput,
        resolved: &ResolvedCeiling,
        pin: &J,
        ceiling: i128,
        tickets: bool,
    ) -> Result<Self> {
        let units = selected_units(input, resolved, pin)?;
        if units < 0 || units > ceiling {
            return Err(UNAVAILABLE);
        }
        Ok(Self {
            reference: pin.clone(),
            units,
            totals: Amounts::default(),
            review: Review::default(),
            lines: Vec::new(),
            tickets: tickets.then(Vec::new),
        })
    }

    pub(super) fn units(&self) -> i128 {
        self.units
    }

    pub(super) fn line(
        &mut self,
        invoice: &str,
        line: &str,
        quantity: i128,
        ceiling: &Amounts,
    ) -> Result<i128> {
        let amount = Amounts::compare(self.units, quantity, ceiling.charged)?;
        self.totals.add(&amount)?;
        // In ticket mode only ticket-level comparisons enter review totals.
        if self.tickets.is_none() {
            self.review.add(amount.above, ceiling.above)?;
        }
        let row = Map::from([
            ("invoice_id".into(), J::string(invoice)),
            ("line_id".into(), J::string(line)),
            ("rate_floor_cents".into(), cents(amount.floor)),
            ("rate_ceil_cents".into(), cents(amount.ceil)),
            ("above_cents".into(), cents(amount.above)),
            ("below_cents".into(), cents(amount.below)),
        ]);
        self.lines.push((
            (Reverse(amount.above), (invoice.into(), line.into())),
            J::Object(row),
        ));
        Ok(amount.above)
    }

    pub(super) fn ticket(
        &mut self,
        key: &str,
        previous: i128,
        price: i128,
        volume: Option<i128>,
    ) -> Result<()> {
        let known = price.checked_add(volume.unwrap_or(0)).ok_or(RANGE)?;
        self.review.missing |= volume.is_none();
        let additional = self.review.add(known, previous)?;
        let row = Map::from([
            ("ticket_id".into(), J::string(key)),
            ("price_above_cents".into(), cents(price)),
            ("volume_above_cents".into(), volume.map_or(J::Null, cents)),
            ("known_review_cents".into(), cents(known)),
            ("additional_review_cents".into(), cents(additional)),
        ]);
        self.tickets
            .as_mut()
            .ok_or(RANGE)?
            .push(((Reverse(known), key.into()), J::Object(row)));
        Ok(())
    }

    pub(super) fn finish(self) -> J {
        let scope = match &self.tickets {
            None => "price_only",
            Some(_) if self.review.missing => "tickets_incomplete",
            Some(_) => "tickets_complete",
        };
        J::Object(Map::from([
            ("rate_reference".into(), self.reference),
            ("rate_units_per_bbl".into(), cents(self.units)),
            ("scope".into(), J::string(scope)),
            ("above_cents".into(), cents(self.totals.above)),
            ("below_cents".into(), cents(self.totals.below)),
            ("known_review_cents".into(), cents(self.review.known)),
            (
                "additional_review_cents".into(),
                cents(self.review.additional),
            ),
            (
                "review_cents".into(),
                if self.review.missing {
                    J::Null
                } else {
                    cents(self.review.known)
                },
            ),
            ("lines".into(), ranked(self.lines)),
            ("tickets".into(), self.tickets.map_or(J::Null, ranked)),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filing_or_pending_review_is_never_a_final_component() {
        for status in [
            LegalStatus::Filed,
            LegalStatus::Suspended,
            LegalStatus::EffectiveSubjectToRefund,
            LegalStatus::Final {
                judicial_review_pending: true,
            },
            LegalStatus::VacatedOrRemanded { vacatur: false },
            LegalStatus::VacatedOrRemanded { vacatur: true },
            LegalStatus::Expired,
            LegalStatus::Superseded,
            LegalStatus::Withdrawn,
            LegalStatus::Rejected,
        ] {
            assert!(!eligible(status, &Retroactivity::None));
        }
        let status = LegalStatus::Final {
            judicial_review_pending: false,
        };
        assert!(eligible(status, &Retroactivity::None));
        assert!(eligible(status, &Retroactivity::ProspectiveOnly));
        assert!(!eligible(
            status,
            &Retroactivity::RefundWithInterest {
                rule: fpline_claim::ScopeId::parse("rule").unwrap()
            }
        ));
    }

    #[test]
    fn incremental_flags_are_checked_and_do_not_add_ceiling_review_twice() {
        let mut review = Review::default();
        assert_eq!(review.add(100, 80).unwrap(), 20);
        assert_eq!(review.add(100, 100).unwrap(), 0);
        assert_eq!((review.known, review.additional), (200, 20));
        assert!(review.add(99, 100).is_err());
        assert!(review.add(i128::MAX, 1).is_err());
    }
}
