//! The physics of one run of pipe, in SI units, with gas flow in standard cubic metres a second.

/// The gas in the lines: one mixture at ground temperature, which is how long buried lines run.
#[derive(Clone, Copy, Debug)]
pub struct Gas {
    /// Z·R·T/M in the line, m²/s².
    pub zrt: f64,
    /// Density at standard conditions, kg/m³.
    pub rho: f64,
    /// Viscosity in the line, Pa·s.
    pub mu: f64,
    /// Height of the steel's roughness, m.
    pub rough: f64,
}

pub const GRAVITY: f64 = 9.806_65;

/// Darcy's friction factor for any Reynolds number and its slope d(ln f)/d(ln Re). Churchill (1977), Chemical
/// Engineering 84(24): one formula through laminar, transitional and turbulent flow. `rough` is roughness over diameter.
#[must_use]
pub fn friction(re: f64, rough: f64) -> (f64, f64) {
    if re < 1.0 {
        return (64.0 / re.max(1e-12), -1.0);
    }
    let lam = (8.0 / re).powi(12);
    let sevenths = (7.0 / re).powf(0.9);
    let g = sevenths + 0.27 * rough;
    let l = -2.457 * g.ln();
    let dl = 2.457 * 0.9 * sevenths / g;
    let a = l.powi(16);
    let da = 16.0 * l.powi(15) * dl;
    let b = (37530.0 / re).powi(16);
    let s = a + b;
    let w = s.powf(-1.5);
    let dw = -1.5 * w / s * (da - 16.0 * b);
    let sum = lam + w;
    (8.0 * sum.powf(1.0 / 12.0), (dw - 12.0 * lam) / (12.0 * sum))
}

/// The friction factor once roughness alone decides it (the limit of [`friction`] at high Reynolds number).
#[must_use]
pub fn fully_rough(rough: f64) -> f64 {
    8.0 * (-2.457 * (0.27 * rough).ln()).powi(-2)
}

/// A run of pipe between two places: its resistance once fully rough, bore and number of pipes side by side.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub a: usize,
    pub b: usize,
    /// K in p₁² − p₂² = K·q·|q|, Pa²·s²/m⁶, at the fully rough friction factor.
    pub k: f64,
    /// Inside volume of all the pipes, m³.
    pub volume: f64,
    pub bore: f64,
    pub pipes: f64,
}

impl Run {
    /// A plain pipe of the given length, for tests and single lines.
    #[must_use]
    pub fn pipe(gas: &Gas, a: usize, b: usize, length: f64, bore: f64, pipes: f64) -> Run {
        let f = fully_rough(gas.rough / bore);
        let pi2 = std::f64::consts::PI.powi(2);
        let k = 16.0 * f * gas.zrt * gas.rho * gas.rho * length / (pi2 * bore.powi(5) * pipes * pipes);
        let volume = std::f64::consts::PI / 4.0 * bore * bore * length * pipes;
        Run { a, b, k, volume, bore, pipes }
    }

    /// Reynolds number at flow `q`.
    #[must_use]
    pub fn reynolds(&self, gas: &Gas, q: f64) -> f64 {
        4.0 * gas.rho * q.abs() / (std::f64::consts::PI * self.bore * gas.mu * self.pipes)
    }

    /// The fall in squared pressure from a to b that drives `q`, and its slope with q. Both rise with q for every q, so a
    /// network of these has one solution.
    #[must_use]
    pub fn head(&self, gas: &Gas, q: f64) -> (f64, f64) {
        let rough = gas.rough / self.bore;
        let rate = self.reynolds(gas, 1.0);
        let re = rate * q.abs();
        let base = self.k / fully_rough(rough);
        if re < 1.0 {
            let slope = base * 64.0 / rate;
            return (slope * q, slope);
        }
        let (f, bend) = friction(re, rough);
        let h = base * f * q * q.abs();
        (h, h / q * (2.0 + bend))
    }
}

/// Gas speed in a run, m/s, at pressure `p` (Pa).
#[must_use]
pub fn speed(gas: &Gas, run: &Run, q: f64, p: f64) -> f64 {
    let area = std::f64::consts::PI / 4.0 * run.bore * run.bore * run.pipes;
    q * gas.rho * gas.zrt / (p * area)
}

/// Shaft power to raise `q` from `low` to `high` (Pa), W: an ideal single stage at the ratio of specific heats of
/// pipeline gas, over the efficiency of a good centrifugal unit.
#[must_use]
pub fn compression(gas: &Gas, q: f64, low: f64, high: f64) -> f64 {
    if high <= low {
        return 0.0;
    }
    q.abs() * gas.rho * gas.zrt / HEATS * ((high / low).powf(HEATS) - 1.0) / EFFICIENCY
}
const HEATS: f64 = 0.231; // (γ − 1)/γ for γ = 1.3
const EFFICIENCY: f64 = 0.8;

/// The pressure ratio that a shaft power `watts` gives `q`: [`compression`] the other way round. No bound at no flow.
#[must_use]
pub fn ratio(gas: &Gas, q: f64, watts: f64) -> f64 {
    if watts <= 0.0 {
        return 1.0;
    }
    (1.0 + watts * EFFICIENCY * HEATS / (q.abs() * gas.rho * gas.zrt)).powf(1.0 / HEATS)
}

/// How fast the ratio `r` that a given power allows falls as the flow `q` grows.
#[must_use]
pub fn ratio_falls(r: f64, q: f64) -> f64 {
    r * (1.0 - r.powf(-HEATS)) / (HEATS * q.abs())
}

/// Pressure lost by a liquid along one pipe, Pa: friction and the climb from `from` to `to` metres above the sea.
#[must_use]
pub fn liquid_loss(q: f64, bore: f64, rough: f64, length: f64, rho: f64, mu: f64, from: f64, to: f64) -> f64 {
    let v = 4.0 * q / (std::f64::consts::PI * bore * bore);
    let re = rho * v.abs() * bore / mu;
    let climb = rho * GRAVITY * (to - from);
    if re == 0.0 {
        return climb;
    }
    friction(re, rough / bore).0 * length / bore * rho * v * v.abs() / 2.0 + climb
}
