//! Lowering-in: four sidebooms walk along a welded pipeline, lift it off its skids and lay it in the trench.
//!
//! The pipe is 24-inch steel, 610 x 12.7 mm, and it bends. It is solved every step as an elastic beam 240 m long, in
//! cubic elements 1.5 m long, once for its height and once for its line. It rests where it touches: on timber skids two
//! to a joint, on the trench's floor, on the ground. It hangs where a sling holds it, and a sling can only pull. Which of
//! those are touching is part of the answer, so the solve repeats until the set of contacts stops changing.
//!
//! FrankenSim has no beam on contacts, so the beam here is this crate's own; its tests hold it to the textbook results.
//! The sidebooms are Cat PL87s with 7.3 m booms: eight parts of line to the hook, 267 mm drum.
//!
//! x runs along the trench the way the crew walks, y up from the ground, z from the trench towards the working side.

use std::f64::consts::PI;

use crate::{Board, Machine, Refused};

pub const OD: f64 = 0.6096;
const WALL: f64 = 0.0127;
/// Steel's stiffness and density, and three-layer coating's extra weight.
const STEEL: f64 = 2.07e11;
const WEIGHT: f64 = 187.0 * 1.03 * 9.81;

/// The modelled length: elements, and metres in each.
pub const ELEMENTS: usize = 160;
pub const SIZE: f64 = 1.5;
/// How far along the modelled length each sideboom stands, leader first.
pub const STATIONS: [f64; 4] = [152.0, 132.0, 112.0, 92.0];
/// The bottom of the pipe over the ground at each sling, and its line from the trench's.
const HOLD: [[f64; 2]; 4] = [[1.20, 2.75], [1.00, 1.95], [0.15, 0.55], [-0.75, 0.02]];
/// Skids: apart, height, and their line.
pub const SKIDS: [f64; 3] = [6.1, 0.50, 3.0];
/// Trench: depth, and half its width at the bottom.
pub const TRENCH: [f64; 2] = [1.55, 0.62];
/// Sideboom: its centre line from the trench's, the boom's foot from its own centre line and over the ground, boom.
pub const TRACTOR: [f64; 4] = [6.3, 1.92, 1.25, 7.3];
/// How far from its own centre line a sideboom would tip over the outside of its track.
const EDGE: f64 = 1.65;
const DRUM: f64 = 0.133_35;
const PARTS: f64 = 8.0;
const WALK: f64 = 0.28;
const STEP: f64 = 1.0 / 30.0;

/// The ground's gentle roll: height, wavelength over a turn, and phase of a long swell and a short one.
const ROLL: [[f64; 3]; 2] = [[0.30, 23.0, 0.0], [0.12, 9.1, 1.0]];
fn swell([high, long, phase]: [f64; 3], x: f64) -> f64 {
    high * (x / long + phase).sin()
}
/// Height of the ground.
pub fn ground(x: f64) -> f64 {
    swell(ROLL[0], x) + swell(ROLL[1], x)
}
/// The trench's floor: the ground's own shape with the short bumps graded out.
fn floor(x: f64) -> f64 {
    swell(ROLL[0], x) + 0.05 / 0.12 * swell(ROLL[1], x) - TRENCH[0]
}

/// A spring to ground at a point along the beam: where, how stiff, and where it is slack.
#[derive(Clone, Copy)]
struct Spring {
    at: f64,
    stiff: f64,
    rest: f64,
}

/// A straight elastic beam in cubic elements. Each node has a deflection and a slope.
struct Beam {
    elements: usize,
    size: f64,
    /// Bending stiffness E I.
    stiff: f64,
}
impl Beam {
    /// The element a point lies in and the four shape functions there.
    fn shape(&self, at: f64) -> (usize, [f64; 4]) {
        let e = ((at / self.size).floor().max(0.0) as usize).min(self.elements - 1);
        let t = (at / self.size - e as f64).clamp(0.0, 1.0);
        let l = self.size;
        (
            e,
            [
                1.0 - 3.0 * t * t + 2.0 * t * t * t,
                l * t * (1.0 - t) * (1.0 - t),
                3.0 * t * t - 2.0 * t * t * t,
                l * t * t * (t - 1.0),
            ],
        )
    }
    fn deflection(&self, q: &[f64], at: f64) -> f64 {
        let (e, n) = self.shape(at);
        (0..4).map(|i| n[i] * q[2 * e + i]).sum()
    }
    /// Bending moment at the middle of an element.
    fn moment(&self, q: &[f64], e: usize) -> f64 {
        self.stiff * (q[2 * e + 3] - q[2 * e + 1]) / self.size
    }
    /// Solves for the beam under an even load (N/m, positive up) and springs, by banded Cholesky.
    fn solve(&self, load: f64, springs: &[Spring]) -> Result<Vec<f64>, Refused> {
        const BAND: usize = 4;
        let n = 2 * (self.elements + 1);
        let l = self.size;
        let k = self.stiff / (l * l * l);
        let one = [
            [12.0, 6.0 * l, -12.0, 6.0 * l],
            [6.0 * l, 4.0 * l * l, -6.0 * l, 2.0 * l * l],
            [-12.0, -6.0 * l, 12.0, -6.0 * l],
            [6.0 * l, 2.0 * l * l, -6.0 * l, 4.0 * l * l],
        ];
        let push = [
            0.5 * load * l,
            load * l * l / 12.0,
            0.5 * load * l,
            -load * l * l / 12.0,
        ];
        // Row i holds the entries (i, i-3) to (i, i).
        let mut a = vec![[0.0; BAND]; n];
        let mut f = vec![0.0; n];
        for e in 0..self.elements {
            for i in 0..4 {
                f[2 * e + i] += push[i];
                for j in 0..=i {
                    a[2 * e + i][BAND - 1 - (i - j)] += k * one[i][j];
                }
            }
        }
        for s in springs {
            let (e, shape) = self.shape(s.at);
            for i in 0..4 {
                f[2 * e + i] += s.stiff * s.rest * shape[i];
                for j in 0..=i {
                    a[2 * e + i][BAND - 1 - (i - j)] += s.stiff * shape[i] * shape[j];
                }
            }
        }
        for i in 0..n {
            for j in i.saturating_sub(BAND - 1)..=i {
                let mut sum = a[i][BAND - 1 - (i - j)];
                for m in i.saturating_sub(BAND - 1).max(j.saturating_sub(BAND - 1))..j {
                    sum -= a[i][BAND - 1 - (i - m)] * a[j][BAND - 1 - (j - m)];
                }
                if i == j {
                    if sum <= 0.0 {
                        return Err("the pipe has nothing to rest on".into());
                    }
                    a[i][BAND - 1] = sum.sqrt();
                } else {
                    a[i][BAND - 1 - (i - j)] = sum / a[j][BAND - 1];
                }
            }
        }
        for i in 0..n {
            let mut sum = f[i];
            for j in i.saturating_sub(BAND - 1)..i {
                sum -= a[i][BAND - 1 - (i - j)] * f[j];
            }
            f[i] = sum / a[i][BAND - 1];
        }
        for i in (0..n).rev() {
            let mut sum = f[i];
            for j in i + 1..(i + BAND).min(n) {
                sum -= a[j][BAND - 1 - (j - i)] * f[j];
            }
            f[i] = sum / a[i][BAND - 1];
        }
        Ok(f)
    }
}

fn pipe() -> Beam {
    let bore = OD - 2.0 * WALL;
    Beam {
        elements: ELEMENTS,
        size: SIZE,
        stiff: STEEL * PI / 64.0 * (OD.powi(4) - bore.powi(4)),
    }
}

#[derive(Clone, Copy, Default)]
struct Rig {
    /// Boom's tip: its line from the trench's, and its height.
    tip: [f64; 2],
    boom: f64,
    /// Sling's pull, N, and the height of the pipe's bottom under it.
    pull: f64,
    under: f64,
    line: f64,
    hook: f64,
    boomed: f64,
    pitch: f64,
    counterweight: f64,
}

pub struct Lowering {
    beam: Beam,
    /// How far the crew has walked.
    walked: f64,
    speed: f64,
    want: f64,
    high: Vec<f64>,
    side: Vec<f64>,
    touching: Vec<bool>,
    /// The line each metre-and-a-half of pipe came to rest on, by its place in the world.
    laid: std::collections::BTreeMap<i64, f64>,
    rigs: [Rig; 4],
    bend: f64,
    left: f64,
    board: Board,
}

const CONTROLS: [&str; 1] = ["speed"];

impl Lowering {
    pub fn new() -> Result<Self, Refused> {
        let nodes = ELEMENTS + 1;
        let mut l = Self {
            beam: pipe(),
            walked: 0.0,
            speed: 0.0,
            want: 1.0,
            high: vec![0.0; 2 * nodes],
            side: vec![0.0; 2 * nodes],
            touching: Vec::new(),
            laid: std::collections::BTreeMap::new(),
            rigs: [Rig::default(); 4],
            bend: 0.0,
            left: 0.0,
            board: Board::default(),
        };
        // Begin with the pipe on its way down: on the skids ahead, in the trench behind.
        for i in 0..nodes {
            let s = i as f64 * SIZE;
            let t = ((s - STATIONS[3] + 6.0) / (STATIONS[0] - STATIONS[3] + 12.0)).clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            l.side[2 * i] = SKIDS[2] * ease;
            l.high[2 * i] = floor(s) * (1.0 - ease) + (ground(s) + SKIDS[1]) * ease;
        }
        for (rig, [_, line]) in l.rigs.iter_mut().zip(HOLD) {
            rig.pull = 5.0e4;
            rig.tip = [line, 7.0];
            rig.line = 4.0;
        }
        for _ in 0..900 {
            l.tick(STEP)?;
        }
        for rig in &mut l.rigs {
            rig.hook = 0.0;
            rig.boomed = 0.0;
        }
        l.report();
        Ok(l)
    }

    fn tick(&mut self, dt: f64) -> Result<(), Refused> {
        self.speed += (self.want * WALK - self.speed) * (dt / 1.5).min(1.0);
        self.walked += self.speed * dt;
        let nodes = ELEMENTS + 1;

        // Everything the pipe could rest on or hang from, in height.
        let mut could: Vec<(Spring, bool)> = Vec::with_capacity(nodes + 48);
        for i in 0..nodes {
            let s = i as f64 * SIZE;
            let x = self.walked + s;
            let rest = if self.side[2 * i].abs() < TRENCH[1] {
                floor(x)
            } else {
                ground(x)
            };
            could.push((
                Spring {
                    at: s,
                    stiff: 4.0e6,
                    rest,
                },
                true,
            ));
        }
        let first = (self.walked / SKIDS[0]).ceil();
        let mut skids = Vec::new();
        for n in 0.. {
            let x = (first + f64::from(n)) * SKIDS[0];
            let s = x - self.walked;
            if s >= ELEMENTS as f64 * SIZE {
                break;
            }
            if (self.beam.deflection(&self.side, s) - SKIDS[2]).abs() < 0.45 {
                skids.push(could.len());
                could.push((
                    Spring {
                        at: s,
                        stiff: 1.2e7,
                        rest: ground(x) + SKIDS[1],
                    },
                    true,
                ));
            }
        }
        let slings = could.len();
        for (at, [height, _]) in STATIONS.iter().zip(HOLD) {
            could.push((
                Spring {
                    at: *at,
                    stiff: 5.0e6,
                    rest: ground(self.walked + at) + height,
                },
                false,
            ));
        }
        // A support pushes only up from below; a sling pulls only up from above. Both are one-sided the same way: they
        // act while the pipe is lower than their own slack height.
        if self.touching.len() != could.len() {
            self.touching = could
                .iter()
                .map(|(s, _)| self.beam.deflection(&self.high, s.at) < s.rest + 0.01)
                .collect();
        }
        for _ in 0..40 {
            let acting: Vec<Spring> = could
                .iter()
                .zip(&self.touching)
                .filter(|(_, on)| **on)
                .map(|((s, _), _)| *s)
                .collect();
            self.high = self.beam.solve(-WEIGHT, &acting)?;
            let now: Vec<bool> = could
                .iter()
                .map(|(s, _)| self.beam.deflection(&self.high, s.at) < s.rest)
                .collect();
            if now == self.touching {
                break;
            }
            self.touching = now;
        }

        // Its line. Friction holds it on the skids and where it has been laid; each sling draws it towards the tip of its
        // boom as a pendulum does, by its pull over its length.
        let mut holds = Vec::with_capacity(nodes);
        for k in skids {
            if self.touching[k] {
                holds.push(Spring {
                    at: could[k].0.at,
                    stiff: 2.0e5,
                    rest: SKIDS[2],
                });
            }
        }
        for i in 0..nodes {
            let place = ((self.walked + i as f64 * SIZE) / SIZE).round() as i64;
            if self.touching[i] {
                let line = self.side[2 * i];
                // Laid pipe keeps its line for good; pipe that only brushes the ground beside the trench drags along it.
                let rest = if line.abs() < TRENCH[1] {
                    *self.laid.entry(place).or_insert(line.clamp(-0.25, 0.25))
                } else {
                    line
                };
                holds.push(Spring {
                    at: i as f64 * SIZE,
                    stiff: 6.0e4,
                    rest,
                });
            }
        }
        for (rig, at) in self.rigs.iter().zip(STATIONS) {
            holds.push(Spring {
                at,
                stiff: rig.pull.max(2.0e3) / rig.line.max(0.8),
                rest: rig.tip[0],
            });
        }
        self.side = self.beam.solve(0.0, &holds)?;
        let gone = ((self.walked - 3.0) / SIZE).floor() as i64;
        self.laid.retain(|place, _| *place >= gone);

        for (i, rig) in self.rigs.iter_mut().enumerate() {
            let at = STATIONS[i];
            let x = self.walked + at;
            let hold = could[slings + i].0;
            rig.under = self.beam.deflection(&self.high, at);
            rig.pull = (hold.stiff * (hold.rest - rig.under)).max(0.0);
            // The operator booms in or out until the pipe is on its line.
            let line = self.beam.deflection(&self.side, at);
            let was = *rig;
            rig.tip[0] += ((HOLD[i][1] - line) * 0.8).clamp(-0.25, 0.25) * dt;
            let [centre, foot, over, boom] = TRACTOR;
            let out = (centre - foot - rig.tip[0]).clamp(0.4, boom - 0.3);
            rig.tip[0] = centre - foot - out;
            rig.boom = (out / boom).acos();
            rig.tip[1] = ground(x) + over + boom * rig.boom.sin();
            // Sling and blocks take up 1.6 m over the top of the pipe.
            rig.line = (rig.tip[1] - rig.under - OD).max(0.8);
            if was.boom > 0.0 {
                rig.hook += (rig.line - was.line) * PARTS / DRUM;
                rig.boomed += (rig.boom - was.boom) * boom * 6.0 / 0.127;
            }
            rig.pitch = ((ground(x + 1.86) - ground(x - 1.86)) / 3.72).atan();
            // Enough counterweight out to stand the load's moment about the track on its own side.
            let need = (rig.pull * (out + foot - EDGE) / 9.81 - 38_000.0 * 1.15) / 10_844.0;
            rig.counterweight += (need.clamp(0.0, 2.02) - rig.counterweight) * (dt / 3.0).min(1.0);
        }
        self.bend = (0..ELEMENTS)
            .map(|e| {
                self.beam
                    .moment(&self.high, e)
                    .hypot(self.beam.moment(&self.side, e))
            })
            .fold(0.0, f64::max);
        Ok(())
    }

    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        b.put("walked", self.walked);
        b.put("speed", self.speed);
        // Greatest bending stress in the pipe's skin, MPa.
        b.put(
            "stress",
            self.bend * 0.5 * OD * STEEL / self.beam.stiff / 1.0e6,
        );
        for (i, rig) in self.rigs.iter().enumerate() {
            let n = i + 1;
            b.put(format_args!("r{n}.tip"), rig.tip[0]);
            b.put(format_args!("r{n}.high"), rig.tip[1]);
            b.put(format_args!("r{n}.boom"), rig.boom);
            b.put(format_args!("r{n}.pull"), rig.pull / 1.0e3);
            b.put(format_args!("r{n}.under"), rig.under);
            b.put(format_args!("r{n}.hook"), rig.hook);
            b.put(format_args!("r{n}.boomed"), rig.boomed);
            b.put(format_args!("r{n}.pitch"), rig.pitch);
            b.put(format_args!("r{n}.weight"), rig.counterweight);
        }
        for i in 0..=ELEMENTS {
            b.put(format_args!("p{i}.y"), self.high[2 * i]);
            b.put(format_args!("p{i}.z"), self.side[2 * i]);
        }
        self.board = b;
    }
}

impl Machine for Lowering {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        if control == 0 {
            self.want = value.clamp(0.0, 2.0);
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        self.left += dt.clamp(0.0, 0.25);
        while self.left >= STEP {
            self.tick(STEP)?;
            self.left -= STEP;
        }
        self.report();
        Ok(())
    }
    fn out(&self) -> &[f64] {
        self.board.values()
    }
}

/// Pipe, elements, stations, skids, trench and sideboom, in the order the page's plan lists them.
pub fn layout() -> Vec<f64> {
    let mut out = vec![OD, ELEMENTS as f64, SIZE];
    out.extend(STATIONS);
    out.extend(SKIDS);
    out.extend(TRENCH);
    out.extend(TRACTOR);
    out.extend(ROLL.iter().flatten());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beam_matches_the_textbook() {
        // Simply supported under its own weight: 5 w L4 / 384 E I at the middle, w L2 / 8 of moment.
        let beam = Beam {
            elements: 20,
            size: 1.5,
            stiff: 2.0e8,
        };
        let (w, l) = (1_800.0, 30.0);
        let q = beam
            .solve(
                -w,
                &[
                    Spring {
                        at: 0.0,
                        stiff: 1.0e12,
                        rest: 0.0,
                    },
                    Spring {
                        at: l,
                        stiff: 1.0e12,
                        rest: 0.0,
                    },
                ],
            )
            .unwrap();
        let sag = 5.0 * w * l.powi(4) / (384.0 * 2.0e8);
        assert!(
            (beam.deflection(&q, 15.0) + sag).abs() < 1.0e-4 * sag,
            "{} against {sag}",
            beam.deflection(&q, 15.0)
        );
        let moment = beam.moment(&q, 10);
        assert!(
            (moment - w * l * l / 8.0).abs() < 0.01 * w * l * l / 8.0,
            "{moment}"
        );
    }

    #[test]
    fn a_propped_cantilever_carries_three_eighths_at_its_prop() {
        let beam = Beam {
            elements: 24,
            size: 1.0,
            stiff: 1.0e8,
        };
        let w = 1_000.0;
        let prop = Spring {
            at: 24.0,
            stiff: 1.0e11,
            rest: 0.0,
        };
        // Two stiff springs a hand apart hold the other end level.
        let q = beam
            .solve(
                -w,
                &[
                    Spring {
                        at: 0.0,
                        stiff: 1.0e12,
                        rest: 0.0,
                    },
                    Spring {
                        at: 0.05,
                        stiff: 1.0e12,
                        rest: 0.0,
                    },
                    prop,
                ],
            )
            .unwrap();
        let reaction = prop.stiff * (prop.rest - beam.deflection(&q, 24.0));
        assert!(
            (reaction / (w * 24.0) - 0.375).abs() < 0.01,
            "{}",
            reaction / (w * 24.0)
        );
    }

    #[test]
    fn four_sidebooms_carry_the_lift_and_the_pipe_stays_elastic() {
        let mut l = Lowering::new().unwrap();
        for _ in 0..600 {
            l.step(1.0 / 10.0).unwrap();
            let pulls = l.rigs.map(|r| r.pull / 1.0e3);
            let whole: f64 = pulls.iter().sum();
            // The four hold between them the pipe that is off the ground: 60 to 130 m of it.
            assert!((100.0..280.0).contains(&whole), "{pulls:?} kN");
            assert!(pulls.iter().all(|p| *p < 260.0), "{pulls:?} kN");
            let stress = l.bend * 0.5 * OD * STEEL / l.beam.stiff / 1.0e6;
            // X70 yields at 483 MPa.
            assert!(stress < 330.0, "{stress} MPa");
        }
        // It ends up on the trench's floor behind and on the skids ahead.
        let x = l.walked;
        assert!((l.beam.deflection(&l.high, 40.0) - floor(x + 40.0)).abs() < 0.05);
        assert!(l.beam.deflection(&l.side, 40.0).abs() < 0.3);
        assert!((l.beam.deflection(&l.side, 215.0) - SKIDS[2]).abs() < 0.1);
        assert!(l.beam.deflection(&l.high, 215.0) > ground(x + 215.0) + SKIDS[1] - 0.12);
    }

    #[test]
    fn nothing_pushes_down_on_the_pipe() {
        let l = Lowering::new().unwrap();
        assert!(l.rigs.iter().all(|r| r.pull >= 0.0));
        // Lifted clear between the last skid and the trench: nowhere there does it touch the ground.
        for s in [112.0, 122.0, 132.0, 142.0] {
            let y = l.beam.deflection(&l.high, s);
            assert!(y > ground(l.walked + s) - 0.05, "{y} at {s}");
        }
    }
}
