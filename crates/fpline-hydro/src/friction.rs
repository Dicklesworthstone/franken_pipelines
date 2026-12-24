//! LAW-HYD-FRICTION: the one friction law of the solver and its worked cases (§13.6, P-03).
//!
//! The law gives φ(ṁ) = f·ṁ|ṁ| as one signed product. In laminar flow that is a straight line through zero, so its slope
//! never vanishes and a pipe at rest, or one whose flow turns round, is an ordinary point for the solver.

use crate::math::ln;
use std::f64::consts::{LN_10, PI};

/// Laminar below this Reynolds number, Colebrook–White above [`ROUGH`], and a smooth blend between.
pub(crate) const LAMINAR: f64 = 2_300.0;
pub(crate) const ROUGH: f64 = 4_000.0;
/// The largest Reynolds number the law covers.
pub(crate) const HIGHEST: f64 = 1e8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Drag {
    /// One Darcy friction factor, down to the slow flow where laminar friction, 64/Re, is larger.
    Constant(f64),
    /// The height of the wall's roughness, m.
    Roughness(f64),
}

/// Reynolds number of `flow` kg/s.
pub(crate) fn reynolds(flow: f64, bore: f64, viscosity: f64) -> f64 {
    4.0 * flow.abs() / (PI * bore * viscosity)
}

/// Colebrook–White's Darcy factor and its slope with the Reynolds number. `relative` is roughness over bore.
pub(crate) fn colebrook(re: f64, relative: f64) -> (f64, f64) {
    let (e, c, k) = (relative / 3.7, 2.51 / re, 2.0 / LN_10);
    let mut x = 7.0;
    for _ in 0..10 {
        x -= (x + k * ln(e + c * x)) / (1.0 + k * c / (e + c * x));
    }
    let share = k * c / (e + c * x);
    let slope = share * x / re / (1.0 + share);
    (1.0 / (x * x), -2.0 * slope / (x * x * x))
}

/// φ(ṁ) = f·ṁ|ṁ| and its slope, kg²/s² and kg/s. `efficiency` E divides the factor by E².
pub(crate) fn signed(drag: Drag, flow: f64, bore: f64, viscosity: f64, efficiency: f64) -> (f64, f64) {
    let ease = 1.0 / (efficiency * efficiency);
    let (size, re) = (flow.abs(), reynolds(flow, bore, viscosity));
    let laminar = match drag {
        Drag::Constant(f) => f * re <= 64.0,
        Drag::Roughness(_) => re <= LAMINAR,
    };
    if laminar {
        let slope = 16.0 * PI * bore * viscosity * ease;
        return (slope * flow, slope);
    }
    let (f, bend) = match drag {
        Drag::Constant(f) => (f, 0.0),
        Drag::Roughness(height) => {
            let (turbulent, dt) = colebrook(re, height / bore);
            if re >= ROUGH {
                (turbulent, re * dt)
            } else {
                let (laminar, dl) = (64.0 / re, -64.0 / (re * re));
                let s = (re - LAMINAR) / (ROUGH - LAMINAR);
                let (w, dw) = (s * s * (3.0 - 2.0 * s), 6.0 * s * (1.0 - s) / (ROUGH - LAMINAR));
                (laminar + w * (turbulent - laminar), re * (dl + w * (dt - dl) + dw * (turbulent - laminar)))
            }
        }
    };
    (ease * f * flow * size, ease * size * (2.0 * f + bend))
}
