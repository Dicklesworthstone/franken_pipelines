//! Manufactured solutions: a whole line, marched against an answer known exactly at every point and instant (KA-SUB-10).
//!
//! The density and flow below are chosen so that mass balances everywhere. Peng–Robinson gives pressure from density
//! directly, so every term of the momentum balance is exact too, and what is left over is the push the ground would have to
//! give. The line gets that push as a slope that changes along it and through time, so the solver runs as it ships, with
//! storage, inertia, friction, weight and real-gas compressibility all at work. Nothing here calls the crate's own gas or
//! friction law.
//!
//! A separate solution in Python gives the same orders. In pressure, for the last halving: 2.00 settled, and 1.97, 1.19 and
//! 1.02 through time at θ = 0.5, 0.55 and 1. Without the inertia term in the push, θ = 0.5 gives 0.02.

use super::fixtures::{METHANE, pipe};
use crate::GRAVITY;
use crate::friction::Drag;
use crate::gas::{Compressibility, R};
use crate::math::ln;
use crate::network::{Boundary, Network, Pipe, Place};
use crate::solve::{Solver, State, Step};
use fpline_core::det;
use std::f64::consts::{LN_2, PI};

const LENGTH: f64 = 100e3;
const BORE: f64 = 0.8763;
const AREA: f64 = PI / 4.0 * BORE * BORE;
const FACTOR: f64 = 0.0095;
/// Cells in each pipe. More than one, so that folding a pipe's cells together is part of what is tested.
const CELLS: u32 = 2;
/// How long the moving case runs, s: three quarters of its hour-long swing.
const RUN: f64 = 2_700.0;

/// Pressure from density, and its slope.
fn peng_robinson(density: f64) -> (f64, f64) {
    let Compressibility::PengRobinson { critical_temperature: tc, critical_pressure: pc, acentric: w } = METHANE.compressibility else {
        unreachable!()
    };
    let rt = R * METHANE.temperature;
    let kappa = 0.37464 + 1.54226 * w - 0.26992 * w * w;
    let alpha = 1.0 + kappa * (1.0 - (METHANE.temperature / tc).sqrt());
    let (a, b) = (0.45724 * R * R * tc * tc / pc * alpha * alpha, 0.07780 * R * tc / pc);
    let v = METHANE.molar_mass / density;
    let q = v * v + 2.0 * b * v - b * b;
    let by_volume = -rt / ((v - b) * (v - b)) + 2.0 * a * (v + b) / (q * q);
    (rt / (v - b) - a / q, -by_volume * v / density)
}

/// The chosen answer: 55 kg/m³ falling to 43 along the line with a swing on top, and a flow that swings with it.
#[derive(Clone, Copy)]
struct Answer {
    /// The average flow, kg/s.
    mean: f64,
    /// Size of the swing in density, kg/m³, and its angular speed, 1/s.
    swing: f64,
    beat: f64,
    /// The share of the inertia term in the push. 1, except where a test leaves it out.
    inertia: f64,
}

impl Answer {
    fn wave(&self, x: f64, t: f64) -> [f64; 4] {
        let (along, turn) = (PI * x / LENGTH, self.beat * t);
        [det::sin(along), det::cos(along), det::sin(turn), det::cos(turn)].map(Result::unwrap)
    }

    fn density(&self, x: f64, t: f64) -> f64 {
        let [sin, _, _, turn] = self.wave(x, t);
        55.0 - 12.0 * x / LENGTH + self.swing * sin * turn
    }

    /// The flow that density needs: A·∂ρ/∂t + ∂ṁ/∂x = 0.
    fn flow(&self, x: f64, t: f64) -> f64 {
        let [_, cos, turn, _] = self.wave(x, t);
        self.mean - AREA * self.swing * LENGTH / PI * self.beat * cos * turn
    }

    fn pressure(&self, x: f64, t: f64) -> f64 {
        peng_robinson(self.density(x, t)).0
    }

    /// The slope that supplies what the other terms of the momentum balance leave over.
    fn slope(&self, x: f64, t: f64) -> f64 {
        let [_, cos, _, turn] = self.wave(x, t);
        let (rho, flow) = (self.density(x, t), self.flow(x, t));
        let fall = peng_robinson(rho).1 * (-12.0 / LENGTH + self.swing * PI / LENGTH * cos * turn);
        let inertia = -self.swing * LENGTH / PI * self.beat * self.beat * cos * turn;
        let friction = FACTOR * flow * flow.abs() / (2.0 * BORE * AREA * AREA * rho);
        -(self.inertia * inertia + fall + friction) / (rho * GRAVITY)
    }

    /// The line cut into `pipes`, its ground at time `ground` and its ends held to the answer at time `ends`.
    fn line(&self, pipes: u32, ground: f64, ends: f64) -> Network {
        let step = LENGTH / f64::from(pipes);
        let mut places: Vec<Place> = (0..=pipes).map(|i| Place::junction(&format!("P{i}"))).collect();
        let mut height = 0.0;
        for (i, place) in (1..=pipes).zip(&mut places[1..]) {
            // Three-point Gauss: its error here is far below the scheme's.
            let middle = step * (f64::from(i) - 0.5);
            let at = |z: f64| self.slope(middle + 0.5 * step * z, ground);
            let far = 0.6_f64.sqrt();
            height += step / 18.0 * (5.0 * at(-far) + 8.0 * at(0.0) + 5.0 * at(far));
            place.height = height;
        }
        places[0].boundary = Boundary::Pressure(self.pressure(0.0, ends));
        places[pipes as usize].boundary = Boundary::Flow(self.flow(LENGTH, ends));
        let cut = |i: u32| Pipe { drag: Drag::Constant(FACTOR), ..pipe(&format!("L{i}"), i as usize, i as usize + 1, step, BORE, CELLS) };
        Network { gas: METHANE, places, pipes: (0..pipes).map(cut).collect(), links: Vec::new() }
    }

    fn state(&self, pipes: u32, t: f64) -> State {
        let spot = |node: u32| LENGTH * f64::from(node) / f64::from(pipes * CELLS);
        let inside = |value: &dyn Fn(f64) -> f64| (0..pipes).map(|i| (0..=CELLS).map(|k| value(spot(i * CELLS + k))).collect()).collect();
        State {
            pressure: (0..=pipes).map(|i| self.pressure(spot(i * CELLS), t)).collect(),
            inside: inside(&|x| self.pressure(x, t)),
            flow: inside(&|x| self.flow(x, t)),
            through: Vec::new(),
            supply: vec![0.0; pipes as usize + 1],
        }
    }

    /// The largest errors in pressure and flow anywhere on the line, as shares of the largest there: at the end of the run
    /// in four steps a pipe, or once settled when there is no `theta`.
    fn errors(&self, pipes: u32, theta: Option<f64>) -> [f64; 2] {
        let (got, want) = match theta {
            None => {
                let net = self.line(pipes, 0.0, 0.0);
                net.check().unwrap();
                (Solver::new(&net).steady(None).unwrap().0, self.state(pipes, 0.0))
            }
            Some(theta) => {
                let steps = 4 * pipes;
                let seconds = RUN / f64::from(steps);
                let march = |old: State, n: u32| {
                    let start = seconds * f64::from(n);
                    let net = self.line(pipes, start + theta * seconds, start + seconds);
                    Solver::new(&net).settle(Some(Step { old: &old, seconds, theta }), &old).unwrap().0
                };
                ((0..steps).fold(self.state(pipes, 0.0), march), self.state(pipes, RUN))
            }
        };
        let worst = |a: &[Vec<f64>], b: &[Vec<f64>]| {
            let most = b.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
            a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| (a - b).abs() / most).fold(0.0, f64::max)
        };
        [worst(&got.inside, &want.inside), worst(&got.flow, &want.flow)]
    }

    /// The errors on 16, 32 and 64 pipes, and the order each halving shows, in pressure and in flow.
    fn orders(&self, theta: Option<f64>) -> ([[f64; 2]; 3], [[f64; 2]; 2]) {
        let e = [16, 32, 64].map(|pipes| self.errors(pipes, theta));
        (e, [0, 1].map(|i| [0, 1].map(|what| ln(e[i][what] / e[i + 1][what]) / LN_2)))
    }
}

const STILL: Answer = Answer { mean: 150.0, swing: 3.0, beat: 0.0, inertia: 1.0 };
/// From 100 to 200 kg/s.
const MOVING: Answer = Answer { mean: 150.0, swing: 1.5, beat: 2.0 * PI / 3_600.0, inertia: 1.0 };
/// From -30 to 70 kg/s: gas runs back through part of the line for part of the run.
const TURNING: Answer = Answer { mean: 20.0, ..MOVING };

/// The answer has to solve the equations before it can judge the solver: mass by differences, and the gas law against the
/// crate's own, which finds density from pressure and not the other way round.
#[test]
fn the_chosen_answer_balances_mass_and_its_gas_law_is_the_crates() {
    for (x, t) in [(10e3, 300.0), (42e3, 1_000.0), (90e3, 2_500.0)] {
        let gained = AREA * (MOVING.density(x, t + 1.0) - MOVING.density(x, t - 1.0)) / 2.0;
        let left = (MOVING.flow(x + 100.0, t) - MOVING.flow(x - 100.0, t)) / 200.0;
        assert!((gained + left).abs() < 1e-5 * left.abs(), "{gained} against {left} at {x} m, {t} s");
        let rho = MOVING.density(x, t);
        let (p, slope) = peng_robinson(rho);
        let (back, inverse) = METHANE.density(p);
        assert!((back / rho - 1.0).abs() < 1e-12 && (slope * inverse - 1.0).abs() < 1e-10, "{rho} kg/m³ came back as {back}");
    }
}

/// Second order along the line, and at θ = 0.5 through time as well; first order above θ = 0.5. GATE-PHYS-VER asks for 0.95
/// of each.
#[test]
fn a_made_up_line_converges_at_the_order_the_scheme_promises() {
    let (errors, seen) = STILL.orders(None);
    assert!(seen.iter().all(|o| o[0] >= 0.95 * 2.0), "settled: orders {seen:?} from {errors:?}");
    // Settled flow is the demand all along the line, whatever the mesh.
    assert!(errors.iter().all(|e| e[1] < 1e-9), "{errors:?}");
    for (answer, (theta, order)) in [MOVING, TURNING].into_iter().flat_map(|a| [(0.5, 2.0), (0.55, 1.0), (1.0, 1.0)].map(|t| (a, t))) {
        let (errors, seen) = answer.orders(Some(theta));
        assert!(seen.iter().flatten().all(|o| *o >= 0.95 * order), "{} kg/s, θ = {theta}: orders {seen:?} from {errors:?}", answer.mean);
        assert!(errors[2][0] < 1e-3 && errors[2][1] < 1e-2, "{} kg/s, θ = {theta}: {errors:?}", answer.mean);
    }
}

/// The measure above has to notice a small mistake. Inertia is a few hundredths of friction here, and a push worked out
/// without it leaves an error that no finer mesh removes.
#[test]
fn leaving_one_small_force_out_stops_the_convergence() {
    let (errors, seen) = Answer { inertia: 0.0, ..MOVING }.orders(Some(0.5));
    assert!(seen[1][0] < 0.5, "orders {seen:?} from {errors:?}");
}
