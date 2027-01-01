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
///
/// Every round works this out for every run, and a power takes wasm many times as long as a root. So Churchill's
/// (A + B)^(−3/2) is worked out with one root, and the twelfth root of it, (A + B)^(−1/8), with three.
#[must_use]
pub fn friction(re: f64, rough: f64) -> (f64, f64) {
    if re < 1.0 {
        return (64.0 / re.max(1e-12), -1.0);
    }
    let lam = (8.0 / re).powi(12);
    let sevenths = (0.9 * (7.0 / re).ln()).exp();
    let g = sevenths + 0.27 * rough;
    let l = -2.457 * g.ln();
    let dl = 2.457 * 0.9 * sevenths / g;
    let a = l.powi(16);
    let da = 16.0 * l.powi(15) * dl;
    let b = (37530.0 / re).powi(16);
    let s = a + b;
    let w = 1.0 / (s * s.sqrt());
    let dw = -1.5 * w / s * (da - 16.0 * b);
    // What laminar flow adds is less than the last digit in all but the slowest lines.
    let more = lam / w;
    let more = if more > 1e-17 { (1.0 + more).powf(1.0 / 12.0) } else { 1.0 };
    (8.0 * more / s.sqrt().sqrt().sqrt(), (dw - 12.0 * lam) / (12.0 * (lam + w)))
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

    /// [`Drag::head`] for one flow.
    #[must_use]
    pub fn head(&self, gas: &Gas, q: f64) -> (f64, f64) {
        self.drag(gas).head(q)
    }

    /// All of this run's friction that doesn't go by the flow.
    #[must_use]
    pub fn drag(&self, gas: &Gas) -> Drag {
        let rough = gas.rough / self.bore;
        Drag { rough, rate: self.reynolds(gas, 1.0), base: self.k / fully_rough(rough) }
    }
}

/// What one run's friction goes by, but for the flow: roughness over diameter, Reynolds number at a flow of 1, and [`Run::k`] at a
/// friction factor of 1.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    rough: f64,
    rate: f64,
    base: f64,
}

impl Drag {
    /// The fall in squared pressure from a to b that drives `q`, and its slope with q. Both rise with q for every q, so a
    /// network of these has one solution.
    #[must_use]
    pub fn head(&self, q: f64) -> (f64, f64) {
        let re = self.rate * q.abs();
        if re < 1.0 {
            let slope = self.base * 64.0 / self.rate;
            return (slope * q, slope);
        }
        let (f, bend) = friction(re, self.rough);
        let h = self.base * f * q * q.abs();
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

/// The ratio that `watts` gives a station in a step that the pipe before it fills or empties in, and how fast what follows falls as that grows.
/// `came` is the gas that came into the pipe or stood in it, for each second of the step, and `stays` over the ratio is what stands there at
/// its end. The power works on the rest, W/(r^H − 1), so that W/(r^H − 1) + `stays`/r = `came`. At `most`, the highest ratio, nothing
/// changes it. `near` is a guess at what goes through, which the answer doesn't hang on.
///
/// It is worked out for x = r^H, which takes one power a round. The left side falls as x grows and bends upward, so Newton's method closes in on
/// the one answer from below. From above its first stride may end anywhere below, and is stopped where all the gas that came goes through.
#[must_use]
pub fn ratio_while_packing(gas: &Gas, watts: f64, came: f64, stays: f64, most: f64, near: f64) -> (f64, f64) {
    const UP: f64 = 1.0 / HEATS;
    if came <= 0.0 {
        return (most, f64::NEG_INFINITY);
    }
    let w = watts * EFFICIENCY * HEATS / (gas.rho * gas.zrt);
    let least = 1.0 + w / came;
    let mut x = if near > 0.0 { least.max(1.0 + w / near) } else { least };
    let mut low = x.powf(-UP); // 1/r
    for _ in 0..40 {
        let falls = -w / (x - 1.0).powi(2) - stays * UP * low / x;
        let next = (x + (came - w / (x - 1.0) - stays * low) / falls).max(least);
        let by = (next - x) / x;
        // Each stride squares what is left to go. After one as short as this nothing is, and the power changes by its first two terms.
        let last = by.abs() * x < 1e-6 * (x - 1.0);
        low = if last { low * (1.0 - UP * by * (1.0 - 0.5 * (UP + 1.0) * by)) } else { next.powf(-UP) };
        x = next;
        if last {
            break;
        }
    }
    let r = low.recip();
    if r >= most {
        return (most, f64::NEG_INFINITY);
    }
    (r, -w * HEATS * x * low / (x - 1.0).powi(2) - stays * low * low)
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
