//! Operator-only, read-only comparison of two retained M1 closes. The same
//! physical pair can be priced under different authorized interpretations.
//! No hypothetical bill or deferral is posted to the source books.
use super::{Checked, FuelArm};
use crate::station_capture::check_split;
use fpline_books::transport::{FuelDeferral, value_fuel};
use fpline_claim::{Ceiling, Label};
use fpline_core::Digest;
use fpline_tariff::capture::{
    CaptureAttribution, Error, Rule,
    compressor::GasDay,
    recovery::{Change, Flow, Outcome, Terms},
};
use fpline_time::{Instant, TimeInterval};
use fpline_units::Rational as Q;

/// Both the closed positions and the source-backed explanations survive
/// restatement of the rule. A credit is a liability, a debit is an asset.
#[derive(Debug)]
#[non_exhaustive]
pub struct RecoveryComparison {
    pub physical_digest: Digest,
    pub revisions: [Digest; 2],
    pub months: [Digest; 2],
    pub windows: [Digest; 2],
    pub clause: fpline_formats::decision_header::CaptureAttribution,
    pub version: String,
    pub interval: TimeInterval,
    pub at: Instant,
    pub rule: Rule,
    pub label: Label,
    pub ceiling: Ceiling,
    pub inputs: Change,
    pub booked_saving_cents: i128,
    pub invoice_carry_cents: Q,
    pub outcome: Outcome,
    pub deferrals: Option<[FuelDeferral; 2]>,
}

fn flow(day: GasDay<'_>) -> Flow {
    Flow {
        receipts: day.receipts,
        fuel: day.fuel,
        signed_lauf: day.other_loss,
    }
}

fn tariff_failure(error: Error) -> &'static str {
    match error {
        Error::UnauthorizedFormula => "fuel interpretation",
        Error::MissingCapture | Error::InsufficientStatus | Error::Edit => "fuel authority",
        Error::Incompatible => "fuel settlement",
        Error::Arithmetic => "fuel arithmetic",
    }
}

impl FuelArm {
    /// Compare a completed gas day at a settlement or reset horizon. Provide
    /// the dated legal selection and its approved interpretation independently
    /// of both allocations. Absence never implies owner capture or zero price.
    pub fn compare_recovery(
        &self,
        intervention: &Self,
        authority: Option<&CaptureAttribution>,
        terms: Option<Terms>,
        at: Instant,
        uncertainty_cents: Q,
    ) -> Checked<RecoveryComparison> {
        let authority = authority.ok_or("fuel authority")?;
        self.check_fuel_pair(intervention, authority)?;
        // The fixed delivery charge ends with the first expiring agreement.
        // A separately authorized tracker can settle after service ends.
        if authority.rule() == Rule::ContractFixed {
            let last = self
                .decision
                .rows
                .iter()
                .map(|row| row.until)
                .min()
                .ok_or("fuel agreements")?;
            let (_, expiry) =
                fpline_time::chicago::resolve_chicago_gas_day(last).map_err(|_| "gas_day")?;
            if authority.interval().end() > expiry.span().start() {
                return Err("fuel authority");
            }
        }
        let terms = terms.ok_or("fuel price")?;
        let invoices = [self.day.fuel_invoice(), intervention.day.fuel_invoice()];
        if invoices
            .iter()
            .any(|i| i.quote != terms.quote || i.cents_per_dth != terms.cents_per_dth)
            || !terms.cents_per_dth.is_positive()
        {
            return Err("fuel price");
        }
        let close = self
            .day
            .close_change(&intervention.day, terms.cents_per_dth)?;
        let (base, action) = (&self.decision, &intervention.decision);
        let inputs = Change {
            baseline: flow(close.before),
            action: flow(close.after),
            cost_cents: close.exact_cost_cents,
            uncertainty_cents,
        };
        let outcome = inputs
            .price(&base.world, base.day.span(), authority, terms, at)
            .map_err(tariff_failure)?;

        // Independent bridge from the posted account changes and exact
        // invoice remainders to principal. Financing is outside the O&M close.
        let net = outcome
            .saved_dth
            .checked_mul(terms.cents_per_dth)
            .and_then(|q| q.checked_sub(inputs.cost_cents))
            .map_err(|_| "fuel arithmetic")?;
        let owner = outcome
            .owner_net_cents
            .checked_sub(outcome.carry.value_cents)
            .map_err(|_| "fuel arithmetic")?;
        check_split(net, close.booked, close.carry, owner, outcome.shipper_cents)?;

        // Price each closing balance once, separately, before differencing.
        // Rounding the net would lose two independent Part 201 boundaries.
        let deferrals = outcome
            .tracker
            .map(|positions| {
                let value =
                    |credit| value_fuel(credit, terms.cents_per_dth).map_err(|_| "fuel valuation");
                Ok::<_, &'static str>([
                    value(positions.baseline.closing_credit)?,
                    value(positions.action.closing_credit)?,
                ])
            })
            .transpose()?;
        Ok(RecoveryComparison {
            physical_digest: self.day.physical_pair(&intervention.day),
            revisions: [base.revision_digest, action.revision_digest],
            months: close.months,
            windows: [self.window_digest(), intervention.window_digest()],
            clause: authority.decision_reference(),
            version: authority.version().as_str().to_owned(),
            interval: authority.interval(),
            at,
            rule: authority.rule(),
            label: base.label.join(&action.label).map_err(|_| "label")?,
            ceiling: base.ceiling.min(action.ceiling),
            inputs,
            booked_saving_cents: close.booked,
            invoice_carry_cents: close.carry,
            outcome,
            deferrals,
        })
    }
}
