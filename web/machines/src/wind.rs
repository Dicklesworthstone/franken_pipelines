//! Wind over a piece of country, and what it moves: trees, power lines and smoke.
//!
//! The air is fs-atmo's: a logarithmic mean profile carrying a divergence-free field of eddies whose strengths wander as
//! real ones do. It is sampled on a square grid at crown height. In every cell stand three trees, tall, middling and
//! small, and one limb of a tree. Each is a cantilever swaying in its first mode both ways, driven by the drag on its
//! leaves and slowed by its own damping. The page bends the trees near a cell by what the cell reports, and the limbs of
//! one tree by the limbs of the cells around it. The spans of a transmission line hang between grid points and swing as
//! pendulums under the drag on the wire.
//!
//! x is downwind, z across it, as the page has them. fs-atmo's (x, y, h) are (x, z, height).

use fs_atmo::evolving::{EvolvingAtmosphere, EvolvingTurbulenceField};
use fs_atmo::{AirScenario, FlatSiteLogLaw, TurbulenceField};
use std::f64::consts::TAU;

use crate::{Board, Machine, Refused};

/// The grid: cells a side, and metres between them.
pub const SIDE: usize = 14;
pub const CELL: f64 = 45.0;
/// A stand of trees: height (m), trunk at breast height (m), green modulus (Pa), green density (kg/m3), damping ratio,
/// crown area facing the wind (m2). Heights and trunks are the mature sizes in the Silvics of North America, stiffness
/// the Wood Handbook's green values, damping Jackson et al. 2019 for broadleaves in leaf. Crown areas are estimates.
pub const TREES: [[f64; 6]; 4] = [
    [25.0, 0.50, 9.3e9, 1_000.0, 0.086, 48.0],
    [17.0, 0.36, 9.6e9, 900.0, 0.086, 30.0],
    [9.0, 0.21, 7.4e9, 750.0, 0.070, 11.0],
    // A limb: its length and its thickness where it leaves the stem.
    [4.5, 0.075, 9.3e9, 1_000.0, 0.10, 2.2],
];
/// The line: span (m), sag (m), conductor diameter (m), mass (kg/m), height (m). ACSR "Drake" at a fifth of its strength.
pub const LINE: [f64; 5] = [270.0, 5.2, 0.028_1, 1.627, 24.0];
pub const SPANS: usize = 6;

const TICK: f64 = 1.0 / 120.0;
const AIR: f64 = 1.20;

#[derive(Clone, Copy, Default)]
struct Sway {
    at: [f64; 2],
    speed: [f64; 2],
}

/// First bending frequency of a tree, Hz: a tapered cantilever, f = 0.140 D / H2 sqrt(E / density).
fn pitch([height, trunk, modulus, density, ..]: [f64; 6]) -> f64 {
    0.140 * trunk / (height * height) * (modulus / density).sqrt()
}
/// The mass that moves with the crown, kg: a trunk tapering to nothing sways with about a fifth of its mass at the top;
/// the crown's own wood and leaf add half as much again as the trunk.
fn moving([height, trunk, _, density, ..]: [f64; 6]) -> f64 {
    let stem = TAU / 8.0 * trunk * trunk * height * density / 3.0;
    0.2 * stem + 0.5 * stem
}

pub struct Wind {
    air: EvolvingAtmosphere,
    trees: Vec<[Sway; 4]>,
    /// Gusts at every cell, m/s.
    gust: Vec<[f64; 2]>,
    /// Each span's swing from hanging straight down, and its rate.
    swing: [[f64; 2]; SPANS],
    speed: f64,
    tick: i64,
    left: f64,
    board: Board,
}

const CONTROLS: [&str; 1] = ["speed"];

fn atmosphere(speed: f64) -> Result<EvolvingAtmosphere, Refused> {
    let refused = |r: fs_atmo::Refusal| r.message;
    // Turbulence as strong as open farmland with woods makes it: a fifth of the mean speed.
    let basis = TurbulenceField::build(0x7065_6e6e, 48, 0.2 * speed.max(0.3), 60.0, speed)
        .map_err(refused)?;
    // An eddy holds together for about as long as it takes to blow past.
    let hold = vec![(60.0 / speed.max(0.5)).clamp(4.0, 60.0); basis.mode_count()];
    Ok(EvolvingAtmosphere {
        mean: FlatSiteLogLaw {
            scenario_effective_z0_m: 0.25,
            displacement_height_m: 0.0,
            reference_height_m: 10.0,
            reference_speed_mps: speed,
        },
        turbulence: EvolvingTurbulenceField::at_anchor(basis, 0x6c65_6964, hold)
            .map_err(refused)?,
        air: AirScenario {
            rho_kg_m3: AIR,
            mu_kg_m_s: 1.81e-5,
            temperature_k: 291.0,
            pressure_pa: 98_000.0,
            provenance: "a fair day in the Pennsylvania hills",
        },
    })
}

impl Wind {
    pub fn new() -> Result<Self, Refused> {
        let speed = 5.0;
        let air = atmosphere(speed)?;
        let tick = air.turbulence.tick();
        let mut w = Self {
            air,
            trees: vec![[Sway::default(); 4]; SIDE * SIDE],
            gust: vec![[0.0; 2]; SIDE * SIDE],
            swing: [[0.0; 2]; SPANS],
            speed,
            tick,
            left: 0.0,
            board: Board::default(),
        };
        // Let the trees and wires find their feet before anyone looks.
        for _ in 0..300 {
            w.advance(8)?;
        }
        w.report();
        Ok(w)
    }

    /// Runs `ticks` of 1/120 s, sampling the wind once and the trees every tick.
    fn advance(&mut self, ticks: i64) -> Result<(), Refused> {
        self.tick += ticks;
        self.air
            .turbulence
            .advance_to(self.tick)
            .map_err(|r| r.message)?;
        for i in 0..SIDE * SIDE {
            let (x, z) = ((i % SIDE) as f64 * CELL, (i / SIDE) as f64 * CELL);
            let flow = self.air.sample_flow(x, z, 18.0).map_err(|r| r.message)?;
            self.gust[i] = [flow.u[0], flow.u[1]];
            for (sway, tree) in self.trees[i].iter_mut().zip(TREES) {
                let omega = TAU * pitch(tree);
                let mass = moving(tree);
                for _ in 0..ticks {
                    let rel = [flow.u[0] - sway.speed[0], flow.u[1] - sway.speed[1]];
                    let past = rel[0].hypot(rel[1]);
                    // Leaves fold and twigs bend, so a crown's drag grows more slowly than the square of the wind.
                    let drag = 0.5 * AIR * 0.45 * tree[5] * past * (1.0 + past / 6.0).powf(-0.7);
                    for k in 0..2 {
                        let pull = drag * rel[k] / mass
                            - 2.0 * tree[4] * omega * sway.speed[k]
                            - omega * omega * sway.at[k];
                        sway.speed[k] += pull * TICK;
                        sway.at[k] += sway.speed[k] * TICK;
                    }
                }
            }
        }
        // The line runs across the wind, along z. A hanging wire swings about its supports with its mass two thirds of
        // the sag below them.
        let [span, sag, diameter, mass, height] = LINE;
        let arm = sag * 2.0 / 3.0;
        for (n, [angle, rate]) in self.swing.iter_mut().enumerate() {
            // The gust a span feels is the average along it.
            let mut u = 0.0;
            for k in 0..5 {
                let z = (n as f64 + (f64::from(k) + 0.5) / 5.0) * span;
                u += self
                    .air
                    .sample_flow(300.0, z, height)
                    .map_err(|r| r.message)?
                    .u[0]
                    / 5.0;
            }
            for _ in 0..ticks {
                let rel = u - *rate * arm * angle.cos();
                let push = 0.5 * AIR * 1.0 * diameter * rel * rel.abs();
                let pull =
                    (push * angle.cos() / mass - 9.81 * angle.sin()) / (arm * 1.2) - 0.08 * *rate;
                *rate += pull * TICK;
                *angle += *rate * TICK;
            }
        }
        Ok(())
    }

    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        b.put("time", self.tick as f64 * TICK);
        b.put("mean", self.speed);
        for (n, [angle, _]) in self.swing.iter().enumerate() {
            b.put(format_args!("span{n}"), *angle);
        }
        for (i, [u, w]) in self.gust.iter().enumerate() {
            b.put(format_args!("g{i}.u"), *u);
            b.put(format_args!("g{i}.w"), *w);
            for (k, sway) in self.trees[i].iter().enumerate() {
                b.put(format_args!("g{i}.t{k}.x"), sway.at[0]);
                b.put(format_args!("g{i}.t{k}.z"), sway.at[1]);
            }
        }
        self.board = b;
    }
}

impl Machine for Wind {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        if control == 0 && (value - self.speed).abs() > 1.0e-9 {
            let speed = value.clamp(0.5, 18.0);
            if let Ok(air) = atmosphere(speed) {
                self.speed = speed;
                self.air = air;
                self.tick = self.air.turbulence.tick();
            }
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        self.left += dt.clamp(0.0, 0.25);
        // Four ticks at a time: a thirtieth of a second between looks at the wind.
        while self.left >= 4.0 * TICK {
            self.advance(4)?;
            self.left -= 4.0 * TICK;
        }
        self.report();
        Ok(())
    }
    fn out(&self) -> &[f64] {
        self.board.values()
    }
}

/// Cells a side, metres between them, the three trees' heights and the limb's length, then the line's numbers.
pub fn layout() -> Vec<f64> {
    let mut out = vec![SIDE as f64, CELL];
    out.extend(TREES.map(|t| t[0]));
    out.extend(LINE);
    out.push(SPANS as f64);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(w: &Wind, name: &str) -> f64 {
        let at = w
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        w.out()[at]
    }

    #[test]
    fn trees_sway_at_the_pitch_of_trees() {
        // Full-grown broadleaves sway a few times in ten seconds, small ones faster.
        let f = TREES.map(pitch);
        assert!(
            (0.15..0.5).contains(&f[0]) && f[0] < f[1] && f[1] < f[2] && f[2] < 1.5,
            "{f:?} Hz"
        );
        // Limbs of temperate broadleaves have been timed at about one to three.
        assert!((1.0..3.0).contains(&f[3]), "{f:?} Hz");
    }

    #[test]
    fn a_breeze_moves_a_crown_by_decimetres_and_always_downwind_on_average() {
        let mut w = Wind::new().unwrap();
        let (mut sum, mut most, mut least) = (0.0, f64::MIN, f64::MAX);
        for _ in 0..1_800 {
            w.step(1.0 / 30.0).unwrap();
            let x = read(&w, "g45.t0.x");
            sum += x / 1_800.0;
            most = most.max(x);
            least = least.min(x);
        }
        assert!((0.01..1.2).contains(&sum), "mean lean {sum} m");
        assert!(
            most - least > 0.02 && most < 3.0,
            "from {least} to {most} m"
        );
    }

    #[test]
    fn neighbours_feel_different_gusts() {
        let w = Wind::new().unwrap();
        let spread = (0..SIDE)
            .map(|i| read(&w, &format!("g{i}.u")))
            .fold((f64::MAX, f64::MIN), |(a, b), u| (a.min(u), b.max(u)));
        assert!(spread.1 - spread.0 > 0.2, "{spread:?}");
    }

    #[test]
    fn the_line_blows_out_as_a_wire_does() {
        // In a steady wind the swing settles where drag and weight balance.
        let mut w = Wind::new().unwrap();
        w.set(0, 15.0);
        let mut mean = 0.0;
        for _ in 0..1_800 {
            w.step(1.0 / 30.0).unwrap();
            mean += read(&w, "span2") / 1_800.0;
        }
        let u = w.air.mean.speed(LINE[4]);
        let still = (0.5 * AIR * LINE[2] * u * u / (LINE[3] * 9.81)).atan();
        assert!(
            (mean - still).abs() < 0.35 * still,
            "{mean} rad against {still}"
        );
    }
}
