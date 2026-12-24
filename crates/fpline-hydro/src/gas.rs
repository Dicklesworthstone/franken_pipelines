//! The gas in the lines: its density, and how density changes with pressure.

use crate::Refused;

/// The molar gas constant, J/(mol·K), exact since the 2019 SI.
pub(crate) const R: f64 = 8.314_462_618_153_24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Compressibility {
    /// One factor at every pressure.
    Constant(f64),
    /// The Peng–Robinson equation (1976) for one fluid, or a mixture treated as one.
    PengRobinson { critical_temperature: f64, critical_pressure: f64, acentric: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gas {
    /// kg/mol.
    pub(crate) molar_mass: f64,
    /// K. Buried lines run close to ground temperature, so one value serves the whole network.
    pub(crate) temperature: f64,
    /// Pa·s.
    pub(crate) viscosity: f64,
    pub(crate) compressibility: Compressibility,
}

impl Gas {
    pub(crate) fn check(&self) -> Result<(), Refused> {
        let mut sizes = vec![self.molar_mass, self.temperature, self.viscosity];
        match self.compressibility {
            Compressibility::Constant(z) => sizes.push(z),
            Compressibility::PengRobinson { critical_temperature, critical_pressure, .. } => {
                sizes.extend([critical_temperature, critical_pressure]);
                if self.temperature <= critical_temperature {
                    return Err(Refused::OutsideValidity(format!(
                        "at {} K this fluid can condense, and these equations are for a single gas",
                        self.temperature
                    )));
                }
            }
        }
        if sizes.iter().all(|v| v.is_finite() && *v > 0.0) {
            Ok(())
        } else {
            Err(Refused::Model("the gas needs a positive molar mass, temperature, viscosity and compressibility".into()))
        }
    }

    /// The compressibility factor at pressure `p`, and its slope with pressure.
    pub(crate) fn z(&self, p: f64) -> (f64, f64) {
        match self.compressibility {
            Compressibility::Constant(z) => (z, 0.0),
            Compressibility::PengRobinson { critical_temperature: tc, critical_pressure: pc, acentric: w } => {
                let rt = R * self.temperature;
                let kappa = 0.37464 + 1.54226 * w - 0.26992 * w * w;
                let bend = 1.0 + kappa * (1.0 - (self.temperature / tc).sqrt());
                let da = 0.45724 * R * R * tc * tc / pc * bend * bend / (rt * rt);
                let db = 0.07780 * R * tc / pc / rt;
                let (a, b) = (da * p, db * p);
                let (c2, c1, c0) = (b - 1.0, a - 3.0 * b * b - 2.0 * b, b * b + b * b * b - a * b);
                // At Z = 1 + B the cubic equals A > 0 and is convex, so Newton falls onto the gas root and never past it.
                let mut z = 1.0 + b;
                for _ in 0..40 {
                    let f = ((z + c2) * z + c1) * z + c0;
                    let slope = (3.0 * z + 2.0 * c2) * z + c1;
                    let next = z - f / slope;
                    if next >= z {
                        break;
                    }
                    z = next;
                }
                let slope = (3.0 * z + 2.0 * c2) * z + c1;
                let (d2, d1, d0) = (db, da - 6.0 * b * db - 2.0 * db, 2.0 * b * db + 3.0 * b * b * db - da * b - a * db);
                (z, -((d2 * z + d1) * z + d0) / slope)
            }
        }
    }

    /// Density at pressure `p`, kg/m³, and its slope with pressure. The slope includes the change in Z: leaving that out
    /// understates how much gas methane at 7 MPa stores by 12% (A-02).
    pub(crate) fn density(&self, p: f64) -> (f64, f64) {
        let (z, dz) = self.z(p);
        let per = self.molar_mass / (z * R * self.temperature);
        (p * per, per * (1.0 - p / z * dz))
    }
}
