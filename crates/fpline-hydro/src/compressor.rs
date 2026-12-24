//! The work of a compressor station (§13.7): polytropic head, shaft power and fuel.

use crate::gas::{Gas, R};
use crate::math::pow;

/// Watts in one mechanical horsepower: 550 ft·lbf/s.
pub(crate) const HORSEPOWER: f64 = 745.699_871_582_270_2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Machine {
    /// n/(n − 1) for the polytropic path. About 4 for pipeline gas.
    pub(crate) exponent: f64,
    /// Polytropic and mechanical efficiency, each above 0 and at most 1.
    pub(crate) efficiency: f64,
    pub(crate) mechanical: f64,
    /// For a gas-fired driver: Btu burnt per horsepower-hour on the lower heating value, and the gas's ratio of higher to
    /// lower.
    pub(crate) burns: Option<(f64, f64)>,
}

impl Machine {
    /// Head, J/kg, to raise gas at `suction` Pa by the ratio `ratio`.
    pub(crate) fn head(&self, gas: &Gas, suction: f64, ratio: f64) -> f64 {
        gas.z(suction).0 * R * gas.temperature / gas.molar_mass * self.exponent * (pow(ratio, 1.0 / self.exponent) - 1.0)
    }

    /// Shaft power, W, to move `flow` kg/s against `head`.
    pub(crate) fn shaft(&self, flow: f64, head: f64) -> f64 {
        flow * head / self.efficiency / self.mechanical
    }

    /// The ratio that `power` W gives `flow` kg/s, with its slopes against suction pressure and flow.
    pub(crate) fn ratio(&self, gas: &Gas, suction: f64, flow: f64, power: f64) -> (f64, f64, f64) {
        let (z, dz) = gas.z(suction);
        let part = power * self.efficiency * self.mechanical * gas.molar_mass / (z * R * gas.temperature * self.exponent * flow);
        let ratio = pow(1.0 + part, self.exponent);
        let slope = self.exponent * ratio / (1.0 + part) * part;
        (ratio, -slope * dz / z, -slope / flow)
    }
}

/// Fuel, in dekatherms on the lower and the higher heating value, for `shaft` W over `hours`. `heat_rate` is Btu per
/// horsepower-hour on the lower value and `higher` the gas's ratio of higher to lower.
pub(crate) fn fuel(shaft: f64, hours: f64, heat_rate: f64, higher: f64) -> (f64, f64) {
    let low = shaft / HORSEPOWER * heat_rate * hours / 1e6;
    (low, low * higher)
}
