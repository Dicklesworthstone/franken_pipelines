//! One matched synthetic gas boundary, in Dth. The caller verifies the
//! point/day, basis and vintage of each observation before aggregation.
use super::{Error, Screen, Tracker, checked_rate, retention};
use fpline_units::Rational as Q;
use std::collections::BTreeSet;

/// Fixed coordinate order for the observation, estimate and both axes of
/// the covariance matrix. Inventory changes are signed.
pub const AXES: [&str; 4] = ["receipts", "deliveries", "fuel", "inventory_change"];
pub const UNIDENTIFIED: [&str; 5] = [
    "physical_loss",
    "receipt_bias",
    "delivery_bias",
    "fuel_bias",
    "inventory_error",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Parity {
    observed: [Q; 4],
    pub residual: Q,
    pub actual: Q,
    pub screen: Screen,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Estimate {
    pub adjustment: [Q; 4],
    pub reconciled: [Q; 4],
    pub covariance: [[Q; 4]; 4],
    pub balance_variance: Q,
    pub chi_square: Q,
}

fn residual([receipts, deliveries, fuel, inventory]: [Q; 4]) -> Result<Q, Error> {
    Ok(receipts
        .checked_sub(deliveries)?
        .checked_sub(fuel.checked_add(inventory)?)?)
}

impl Parity {
    pub fn measure(observed: [Q; 4]) -> Result<Self, Error> {
        if observed[..3].iter().any(|q| q.numerator() < 0) {
            return Err(Error::InvalidAmount);
        }
        let signed = residual(observed)?;
        Ok(Self {
            observed,
            residual: signed,
            actual: observed[2].checked_add(signed)?,
            screen: if signed.numerator() < 0 {
                Screen::MeasurementDominated
            } else {
                Screen::NonNegative
            },
        })
    }

    pub fn observed(&self) -> [Q; 4] {
        self.observed
    }

    /// Independent errors, one balance constraint. Keep the rank-one
    /// downdate exact. The estimates never replace the observed values.
    pub fn reconcile(&self, sigma: [Q; 4]) -> Result<Estimate, Error> {
        let mut variance = [Q::ZERO; 4];
        for (v, sd) in variance.iter_mut().zip(sigma) {
            if !sd.is_positive() {
                return Err(Error::InvalidAmount);
            }
            *v = sd.checked_mul(sd)?;
        }
        let sum = variance[0]
            .checked_add(variance[1])?
            .checked_add(variance[2].checked_add(variance[3])?)?;
        let mut estimate = Estimate {
            adjustment: [Q::ZERO; 4],
            reconciled: self.observed,
            covariance: [[Q::ZERO; 4]; 4],
            balance_variance: sum,
            chi_square: self.residual.checked_div(sum)?.checked_mul(self.residual)?,
        };
        for (i, vi) in variance.iter().enumerate() {
            let weight = vi.checked_div(sum)?;
            let change = weight.checked_mul(self.residual)?;
            estimate.adjustment[i] = if i == 0 {
                change.checked_neg()?
            } else {
                change
            };
            estimate.reconciled[i] = self.observed[i].checked_add(estimate.adjustment[i])?;
            for (j, vj) in variance.iter().enumerate() {
                let correction = weight.checked_mul(*vj)?;
                estimate.covariance[i][j] = if i == j {
                    vi.checked_sub(correction)?
                } else if (i == 0) != (j == 0) {
                    correction
                } else {
                    correction.checked_neg()?
                };
            }
        }
        if residual(estimate.reconciled)? != Q::ZERO {
            return Err(Error::Arithmetic);
        }
        Ok(estimate)
    }

    /// Apply a declared synthetic tariff scenario to measured quantities
    /// only. The posterior has no conversion into a ticket or an allocation.
    pub fn assess(
        &self,
        on_receipts: bool,
        zones: &[ZoneShare],
        position: Option<&Tracker>,
    ) -> Result<Assessment, Error> {
        let total = self.observed[usize::from(!on_receipts)];
        let mut seen = BTreeSet::new();
        let mut share = Q::ZERO;
        let mut retained = Q::ZERO;
        for zone in zones {
            if zone.id.is_empty() || !seen.insert(&zone.id) {
                return Err(Error::Duplicate);
            }
            share = share.checked_add(checked_rate(zone.share)?)?;
            let determinant = total.checked_mul(zone.share)?;
            retained = retained.checked_add(retention(checked_rate(zone.rate)?, determinant)?)?;
        }
        if share != Q::from_integer(1) {
            return Err(Error::MissingTerm);
        }
        let credit = match position {
            Some(t) if t.true_up_posted.is_some() => Some(t.close(retained, self.actual)?),
            _ => None,
        };
        Ok(Assessment {
            determinant: total,
            retained,
            difference: retained.checked_sub(self.actual)?,
            credit,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZoneShare {
    pub id: String,
    pub share: Q,
    pub rate: Q,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Assessment {
    pub determinant: Q,
    pub retained: Q,
    pub difference: Q,
    pub credit: Option<Q>,
}
