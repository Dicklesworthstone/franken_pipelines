//! One implicit step of the box scheme, and the steady state as its limit (§13.4, §13.5).
//!
//! Each pipe is cut into cells, and each cell balances mass and momentum between its two ends. A pipe's cells are folded
//! into one relation between the pressures and flows at its ends. What remains is a small system for the places and the
//! links between them, solved whole. The answer for the inside of each pipe then follows by unfolding.

use crate::compressor::Machine;
use crate::friction::{HIGHEST, reynolds, signed};
use crate::gas::Gas;
use crate::network::{Boundary, Device, Network, Pipe, Station};
use crate::{AIR, Binding, GRAVITY, Gap, Refused, linear};
use std::f64::consts::PI;

/// The most Newton iterations one step may take, and the most times a station may change limits within them.
pub(crate) const MOST_ITERATIONS: usize = 60;
pub(crate) const MOST_FLIPS: usize = 4;
/// A step has settled when every equation is met to this share of the network's own pressure or flow, and the last change
/// was as small as `STILL`. Both are pure numbers, so the units a caller works in cannot change the decision (A-03).
pub(crate) const MET: f64 = 1e-11;
pub(crate) const STILL: f64 = 1e-8;
/// The ratio no station passes when it gives none of its own. Pipeline stations work well under it.
pub(crate) const MOST_RATIO: f64 = 4.0;
/// Faster than this share of the speed of sound the dropped convective term matters (G-HYD-2).
pub(crate) const FASTEST: f64 = 0.3;
/// The shortest step the search for a steady state tries before it gives up, s.
const SHORTEST: f64 = 1e-3;

/// Pressures (Pa) and flows (kg/s) everywhere at one instant.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    /// At each place.
    pub(crate) pressure: Vec<f64>,
    /// Along each pipe, at the ends of its cells: pressure, and flow from `from` to `to`.
    pub(crate) inside: Vec<Vec<f64>>,
    pub(crate) flow: Vec<Vec<f64>>,
    /// Through each link.
    pub(crate) through: Vec<f64>,
    /// Gas entering the network at each place: what a held pressure draws in, or minus the demand and the relief.
    pub(crate) supply: Vec<f64>,
}

/// Which limit sets a link's flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Passing gas at the pressure it arrives with: a station's bypass, an open valve, a regulator with nothing to do.
    Open,
    Shut,
    Outlet,
    Ratio,
    Power,
    Inlet,
}

/// What a step cost and how well it closed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Work {
    pub(crate) iterations: usize,
    /// The worst equation left, scaled to 1.
    pub(crate) gap: f64,
}

/// Where an answer leaves the range of the equations, and by how much.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Excess {
    /// The gas moves faster than [`FASTEST`] of the isothermal speed of sound; `mach` is the share it reaches.
    Fast { pipe: String, mach: f64 },
    /// The flow passes the Reynolds number where the friction law ends.
    Rough { pipe: String, flow: f64, reynolds: f64 },
}

impl Excess {
    pub(crate) fn refusal(&self) -> Refused {
        Refused::OutsideValidity(match self {
            Excess::Fast { pipe, mach } => format!("gas in {pipe} would move at {mach:.2} of the speed of sound"),
            Excess::Rough { pipe, flow, .. } => format!(
                "{pipe} would carry {flow:.0} kg/s, past a Reynolds number of 1e8 where the friction law ends. A station that starts with no power_w can ask for this"
            ),
        })
    }

    /// The limit it passes and the value the answer reaches, both pure numbers.
    pub(crate) fn binding(&self) -> Binding {
        match self {
            Excess::Fast { pipe, mach } => Binding { at: pipe.clone(), limit: "gas speed".into(), wants: FASTEST, gets: *mach },
            Excess::Rough { pipe, reynolds, .. } => Binding { at: pipe.clone(), limit: "Reynolds number".into(), wants: HIGHEST, gets: *reynolds },
        }
    }
}

/// The time part of a step: the state it starts from, its length in seconds, and θ.
#[derive(Clone, Copy)]
pub(crate) struct Step<'a> {
    pub(crate) old: &'a State,
    pub(crate) seconds: f64,
    pub(crate) theta: f64,
}

pub(crate) fn area(pipe: &Pipe) -> f64 {
    PI / 4.0 * pipe.bore * pipe.bore
}

/// The flow at a cell's two ends as a linear function of its end pressures: [m₀, m₁] = s·[p₀, p₁] + c.
#[derive(Clone, Copy, Default)]
struct Fold {
    s: [[f64; 2]; 2],
    c: [f64; 2],
}

/// How the pressure between two folded parts follows from the pressures at their far ends.
#[derive(Clone, Copy, Default)]
struct Unfold {
    left: f64,
    right: f64,
    fixed: f64,
}

struct Scale {
    pressure: f64,
    flow: f64,
}

/// Everything about one pipe that no iteration changes.
struct Cells {
    area: f64,
    length: f64,
    climb: f64,
    /// Friction: Δp = drag·φ/ρ̄ over one cell.
    drag: f64,
}

impl Cells {
    fn of(net: &Network, pipe: &Pipe) -> Cells {
        let (area, length) = (area(pipe), pipe.length / f64::from(pipe.cells));
        Cells {
            area,
            length,
            climb: GRAVITY * (net.places[pipe.to].height - net.places[pipe.from].height) / f64::from(pipe.cells),
            drag: length / (2.0 * pipe.bore * area * area),
        }
    }
}

/// The momentum balance of one cell without its inertia, and its slopes against p₀, p₁ and the mean flow.
fn momentum(pipe: &Pipe, cells: &Cells, gas: &Gas, p: [f64; 2], flow: f64) -> (f64, [f64; 3]) {
    let ((r0, d0), (r1, d1)) = (gas.density(p[0]), gas.density(p[1]));
    let mean = 0.5 * (r0 + r1);
    let (phi, bend) = signed(pipe.drag, flow, pipe.bore, gas.viscosity, pipe.efficiency);
    let loss = cells.drag * phi / mean;
    let by_density = cells.climb - loss / mean;
    (p[1] - p[0] + loss + cells.climb * mean, [0.5 * d0 * by_density - 1.0, 0.5 * d1 * by_density + 1.0, cells.drag * bend / mean])
}

/// A link's equation, zero when it holds, as value + slopes against inlet pressure, outlet pressure and flow. All scaled.
struct Law {
    value: f64,
    slope: [f64; 3],
    mode: Mode,
}

/// The highest outlet pressure a station's limits allow, with its slopes against inlet pressure and flow.
fn reach(gas: &Gas, s: &Station, inlet: f64, flow: f64) -> (f64, [f64; 2], Mode) {
    let most = s.ratio.unwrap_or(MOST_RATIO);
    let mut best = (most * inlet, [most, 0.0], Mode::Ratio);
    if let Some(v) = s.outlet.filter(|v| *v < best.0) {
        best = (v, [0.0, 0.0], Mode::Outlet);
    }
    if let (Some(w), true) = (s.power, flow > 0.0) {
        let (r, by_inlet, by_flow) = s.machine.ratio(gas, inlet, flow, w);
        if r * inlet < best.0 {
            best = (r * inlet, [r + inlet * by_inlet, inlet * by_flow], Mode::Power);
        }
    }
    if best.0 <= inlet { (inlet, [1.0, 0.0], Mode::Open) } else { best }
}

fn law(gas: &Gas, device: &Device, scale: &Scale, p: [f64; 2], flow: f64) -> Law {
    let (sp, sm) = (scale.pressure, scale.flow);
    let shut = Law { value: flow / sm, slope: [0.0, 0.0, 1.0 / sm], mode: Mode::Shut };
    let (target, slope, mode) = match device {
        Device::Valve { open: false, .. } => return shut,
        Device::Valve { open: true, loss } => {
            // By the mean density, as in a pipe's cell, so that a valve drawn the other way round is the same valve.
            let ((r0, d0), (r1, d1)) = (gas.density(p[0]), gas.density(p[1]));
            let rho = 0.5 * (r0 + r1);
            let drop = loss * flow * flow.abs() / rho;
            let by_density = -0.5 * drop / rho;
            return Law {
                value: (p[1] - p[0] + drop) / sp,
                slope: [(by_density * d0 - 1.0) / sp, (by_density * d1 + 1.0) / sp, 2.0 * loss * flow.abs() / rho / sp],
                mode: Mode::Open,
            };
        }
        Device::Regulator { stuck: true, .. } => (p[0], [1.0, 0.0], Mode::Open),
        Device::Regulator { outlet, .. } if *outlet < p[0] => (*outlet, [0.0, 0.0], Mode::Outlet),
        Device::Regulator { .. } => (p[0], [1.0, 0.0], Mode::Open),
        Device::Station(Station { running: false, .. }) => (p[0], [1.0, 0.0], Mode::Open),
        Device::Station(s) => {
            // A station that has drawn its inlet down to its floor passes only what keeps it there.
            if let Some(floor) = s.inlet {
                let (top, ..) = reach(gas, s, p[0], flow);
                let (over, under) = ((p[1] - top) / sp, (floor - p[0]) / sp);
                if under > over {
                    return if flow / sm <= under { shut } else { Law { value: under, slope: [-1.0 / sp, 0.0, 0.0], mode: Mode::Inlet } };
                }
            }
            reach(gas, s, p[0], flow)
        }
    };
    let value = (p[1] - target) / sp;
    // The check valve: gas never runs back, and nothing passes while the outlet stands above what the link can reach.
    if flow / sm <= value { shut } else { Law { value, slope: [-slope[0] / sp, 1.0 / sp, -slope[1] / sp], mode } }
}

/// Reusable room for one network's solves.
pub(crate) struct Solver<'a> {
    net: &'a Network,
    cells: Vec<Cells>,
    scale: Scale,
    /// A network with a pressure below this has run down, Pa: the pressure of the air, or half the lowest pressure the
    /// document names where that is less.
    dry: f64,
}

/// One evaluation of every equation at a trial state.
struct Gaps {
    mass: Vec<Vec<f64>>,
    push: Vec<Vec<f64>>,
    place: Vec<f64>,
    links: Vec<Law>,
    worst: f64,
    merit: f64,
}

impl<'a> Solver<'a> {
    /// `net` must have passed [`Network::check`].
    pub(crate) fn new(net: &'a Network) -> Solver<'a> {
        let held = net.places.iter().filter_map(|p| match p.boundary {
            Boundary::Pressure(v) => Some(v),
            Boundary::Flow(_) => None,
        });
        let set = net.links.iter().filter_map(|l| match l.device {
            Device::Station(s) => s.outlet,
            Device::Regulator { outlet, .. } => Some(outlet),
            Device::Valve { .. } => None,
        });
        let named: Vec<f64> = held.chain(set).collect();
        let pressure = named.iter().copied().fold(0.0, f64::max);
        let kept = net.links.iter().filter_map(|l| if let Device::Station(s) = l.device { s.inlet } else { None });
        let least = named.into_iter().chain(kept).chain(net.places.iter().filter_map(|p| p.floor)).fold(f64::MAX, f64::min);
        let moved: f64 = net.places.iter().map(|p| if let Boundary::Flow(q) = p.boundary { q.abs() } else { 0.0 }).sum();
        // Held pressures can drive far more gas than anyone takes. So a small flow is never judged on less than a tenth of what
        // a pipe would carry on a tenth of the pressure: a finer share than that is below what the arithmetic can hold.
        let drawn = net.pipes.iter().map(|p| {
            let rho = net.gas.density(pressure).0;
            area(p) * (0.1 * pressure * rho * p.bore / (0.01 * p.length)).sqrt()
        });
        let flow = moved.max(0.1 * drawn.fold(0.0, f64::max));
        let cells = net.pipes.iter().map(|p| Cells::of(net, p)).collect();
        Solver { net, cells, scale: Scale { pressure, flow }, dry: AIR.min(0.5 * least) }
    }

    /// Everything at one pressure and nearly at rest: where the search for a steady state starts.
    fn full(&self) -> State {
        let net = self.net;
        let pressure: Vec<f64> = net
            .places
            .iter()
            .map(|p| if let Boundary::Pressure(v) = p.boundary { v } else { self.scale.pressure })
            .collect();
        let line = |p: &Pipe| -> Vec<f64> {
            let (a, b) = (pressure[p.from], pressure[p.to]);
            (0..=p.cells).map(|k| a + (b - a) * f64::from(k) / f64::from(p.cells)).collect()
        };
        State {
            inside: net.pipes.iter().map(line).collect(),
            flow: net.pipes.iter().map(|p| vec![0.0; p.cells as usize + 1]).collect(),
            through: vec![0.0; net.links.len()],
            supply: vec![0.0; net.places.len()],
            pressure,
        }
    }

    fn gaps(&self, step: Option<Step<'_>>, now: &State) -> Gaps {
        let net = self.net;
        let theta = step.map_or(1.0, |s| s.theta);
        let mut place = vec![0.0; net.places.len()];
        let (mut worst, mut merit) = (0.0_f64, 0.0);
        let mut note = |gap: f64| {
            worst = worst.max(gap.abs());
            merit += gap * gap;
        };
        let (mut mass, mut push) = (Vec::with_capacity(net.pipes.len()), Vec::with_capacity(net.pipes.len()));
        for (i, (pipe, c)) in net.pipes.iter().zip(&self.cells).enumerate() {
            let (p, m) = (&now.inside[i], &now.flow[i]);
            place[pipe.from] -= m[0];
            place[pipe.to] += m[pipe.last()];
            let (mut mass_gaps, mut push_gaps) = (Vec::with_capacity(pipe.last()), Vec::with_capacity(pipe.last()));
            for k in 0..pipe.last() {
                let mut r = theta * (m[k + 1] - m[k]);
                let mut q = theta * momentum(pipe, c, &net.gas, [p[k], p[k + 1]], 0.5 * (m[k] + m[k + 1])).0;
                if let Some(s) = step {
                    let (o, w) = (&s.old.inside[i], &s.old.flow[i]);
                    let gained = (net.gas.density(p[k]).0 - net.gas.density(o[k]).0) + (net.gas.density(p[k + 1]).0 - net.gas.density(o[k + 1]).0);
                    r += c.area * c.length / (2.0 * s.seconds) * gained + (1.0 - theta) * (w[k + 1] - w[k]);
                    q += c.length / (2.0 * c.area * s.seconds) * ((m[k] - w[k]) + (m[k + 1] - w[k + 1]))
                        + (1.0 - theta) * momentum(pipe, c, &net.gas, [o[k], o[k + 1]], 0.5 * (w[k] + w[k + 1])).0;
                }
                note(r / self.scale.flow);
                note(q / self.scale.pressure);
                mass_gaps.push(r);
                push_gaps.push(q);
            }
            mass.push(mass_gaps);
            push.push(push_gaps);
        }
        for (link, m) in net.links.iter().zip(&now.through) {
            place[link.from] -= m;
            place[link.to] += m;
        }
        for (v, p) in net.places.iter().enumerate() {
            match p.boundary {
                Boundary::Pressure(held) => place[v] = now.pressure[v] - held,
                Boundary::Flow(out) => place[v] -= out + self.vent(v, now.pressure[v]).0,
            }
            note(place[v] / if matches!(p.boundary, Boundary::Pressure(_)) { self.scale.pressure } else { self.scale.flow });
        }
        let links: Vec<Law> = net
            .links
            .iter()
            .zip(&now.through)
            .map(|(l, m)| law(&net.gas, &l.device, &self.scale, [now.pressure[l.from], now.pressure[l.to]], *m))
            .collect();
        links.iter().for_each(|l| note(l.value));
        // `max` passes over NaN and the sum does not, so the sum says whether any equation could not be evaluated.
        if merit.is_nan() {
            worst = f64::NAN;
        }
        Gaps { mass, push, place, links, worst, merit }
    }

    /// Gas a relief valve lets out at pressure `p`, and its slope.
    fn vent(&self, place: usize, p: f64) -> (f64, f64) {
        match self.net.places[place].relief {
            Some(r) if !r.failed && p > r.set => (r.rate * (p - r.set), r.rate),
            _ => (0.0, 0.0),
        }
    }

    /// Folds one pipe's cells, left to right.
    fn fold(&self, i: usize, step: Option<Step<'_>>, now: &State, gaps: &Gaps) -> (Vec<Fold>, Vec<Unfold>, Fold) {
        let (pipe, c, gas) = (&self.net.pipes[i], &self.cells[i], &self.net.gas);
        let theta = step.map_or(1.0, |s| s.theta);
        let (p, m) = (&now.inside[i], &now.flow[i]);
        let mut cells = Vec::with_capacity(pipe.last());
        let mut joins = Vec::with_capacity(pipe.last());
        let mut whole = Fold::default();
        for k in 0..pipe.last() {
            let (_, d) = momentum(pipe, c, gas, [p[k], p[k + 1]], 0.5 * (m[k] + m[k + 1]));
            let inertia = step.map_or(0.0, |s| c.length / (2.0 * c.area * s.seconds));
            let stiff = inertia + theta * 0.5 * d[2];
            let store = |at: f64| step.map_or(0.0, |s| c.area * c.length / (2.0 * s.seconds) * gas.density(at).1 / theta);
            // The sum of the end flows from momentum, their difference from mass.
            let sum = [-theta * d[0] / stiff, -theta * d[1] / stiff, -gaps.push[i][k] / stiff];
            let gain = [-store(p[k]), -store(p[k + 1]), -gaps.mass[i][k] / theta];
            let half = |sign: f64, j: usize| 0.5 * (sum[j] + sign * gain[j]);
            let cell = Fold { s: [[half(-1.0, 0), half(-1.0, 1)], [half(1.0, 0), half(1.0, 1)]], c: [half(-1.0, 2), half(1.0, 2)] };
            cells.push(cell);
            if k == 0 {
                whole = cell;
                continue;
            }
            let (a, b) = (whole, cell);
            let gap = a.s[1][1] - b.s[0][0];
            let join = Unfold { left: -a.s[1][0] / gap, right: b.s[0][1] / gap, fixed: (b.c[0] - a.c[1]) / gap };
            whole = Fold {
                s: [[a.s[0][0] + a.s[0][1] * join.left, a.s[0][1] * join.right], [b.s[1][0] * join.left, b.s[1][1] + b.s[1][0] * join.right]],
                c: [a.c[0] + a.s[0][1] * join.fixed, b.c[1] + b.s[1][0] * join.fixed],
            };
            joins.push(join);
        }
        (cells, joins, whole)
    }

    /// Newton's change of state at `now`.
    fn change(&self, step: Option<Step<'_>>, now: &State, gaps: &Gaps) -> Result<State, Refused> {
        let net = self.net;
        let (places, links) = (net.places.len(), net.links.len());
        let size = places + links;
        let (sp, sm) = (self.scale.pressure, self.scale.flow);
        let mut a = vec![0.0; size * size];
        let mut b = vec![0.0; size];
        let folds: Vec<_> = (0..net.pipes.len()).map(|i| self.fold(i, step, now, gaps)).collect();
        let free = |v: usize| matches!(net.places[v].boundary, Boundary::Flow(_));
        for (v, gap) in gaps.place.iter().enumerate() {
            if free(v) {
                b[v] = -gap / sm;
                a[v * size + v] -= self.vent(v, now.pressure[v]).1 * sp / sm;
            } else {
                b[v] = -gap / sp;
                a[v * size + v] = 1.0;
            }
        }
        for (pipe, (_, _, w)) in net.pipes.iter().zip(&folds) {
            for (v, side, sign) in [(pipe.from, 0, -1.0), (pipe.to, 1, 1.0)] {
                if free(v) {
                    a[v * size + pipe.from] += sign * w.s[side][0] * sp / sm;
                    a[v * size + pipe.to] += sign * w.s[side][1] * sp / sm;
                    b[v] -= sign * w.c[side] / sm;
                }
            }
        }
        for (l, (link, law)) in net.links.iter().zip(&gaps.links).enumerate() {
            let row = places + l;
            if free(link.from) {
                a[link.from * size + row] -= 1.0;
            }
            if free(link.to) {
                a[link.to * size + row] += 1.0;
            }
            a[row * size + link.from] += law.slope[0] * sp;
            a[row * size + link.to] += law.slope[1] * sp;
            a[row * size + row] += law.slope[2] * sm;
            b[row] = -law.value;
        }
        if let Err(at) = linear::solve(&mut a, &mut b) {
            return Err(if a[at * size + at] != 0.0 {
                Refused::NoSolution(self.worst(gaps))
            } else if at < places {
                Refused::Undecided(format!(
                    "the solver can't find the pressure at {}: every link there is shut, and no open pipe ties it to a held pressure",
                    net.places[at].name
                ))
            } else {
                Refused::Undecided(format!(
                    "the solver can't tell how gas divides between {} and the links beside it. Draw links that share a job as one",
                    net.links[at - places].name
                ))
            });
        }
        let pressure: Vec<f64> = b[..places].iter().map(|v| v * sp).collect();
        let (mut inside, mut flow) = (Vec::with_capacity(net.pipes.len()), Vec::with_capacity(net.pipes.len()));
        for (pipe, (cells, joins, _)) in net.pipes.iter().zip(&folds) {
            let mut p = vec![0.0; pipe.last() + 1];
            p[0] = pressure[pipe.from];
            p[pipe.last()] = pressure[pipe.to];
            for (k, j) in joins.iter().enumerate().rev() {
                p[k + 1] = j.left * p[0] + j.right * p[k + 2] + j.fixed;
            }
            let end = |cell: &Fold, side: usize, k: usize| cell.s[side][0] * p[k] + cell.s[side][1] * p[k + 1] + cell.c[side];
            let mut m: Vec<f64> = cells.iter().enumerate().map(|(k, cell)| end(cell, 0, k)).collect();
            m.push(end(&cells[pipe.last() - 1], 1, pipe.last() - 1));
            inside.push(p);
            flow.push(m);
        }
        Ok(State { pressure, inside, flow, through: b[places..].iter().map(|v| v * sm).collect(), supply: Vec::new() })
    }

    fn moved(&self, now: &State, change: &State, share: f64) -> State {
        let add = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| a + share * b).collect() };
        let deep = |a: &[Vec<f64>], b: &[Vec<f64>]| a.iter().zip(b).map(|(a, b)| add(a, b)).collect();
        State {
            pressure: add(&now.pressure, &change.pressure),
            inside: deep(&now.inside, &change.inside),
            flow: deep(&now.flow, &change.flow),
            through: add(&now.through, &change.through),
            supply: now.supply.clone(),
        }
    }

    /// The names of the equations furthest from being met.
    fn worst(&self, gaps: &Gaps) -> Vec<Gap> {
        let net = self.net;
        let peak = |v: &[f64], s: f64| v.iter().fold(0.0_f64, |a, b| a.max((b / s).abs()));
        let mut all: Vec<Gap> = net
            .pipes
            .iter()
            .enumerate()
            .map(|(i, p)| Gap { at: p.name.clone(), off: peak(&gaps.mass[i], self.scale.flow).max(peak(&gaps.push[i], self.scale.pressure)) })
            .chain(net.places.iter().zip(&gaps.place).map(|(p, g)| {
                let s = if matches!(p.boundary, Boundary::Pressure(_)) { self.scale.pressure } else { self.scale.flow };
                Gap { at: p.name.clone(), off: (g / s).abs() }
            }))
            .chain(net.links.iter().zip(&gaps.links).map(|(l, g)| Gap { at: l.name.clone(), off: g.value.abs() }))
            .collect();
        all.sort_by(|a, b| b.off.total_cmp(&a.off));
        all.truncate(5);
        all
    }

    /// Solves one step, or the steady state when `step` is `None`, starting the search from `guess`.
    pub(crate) fn settle(&self, step: Option<Step<'_>>, guess: &State) -> Result<(State, Work), Refused> {
        let found = self.newton(step, guess)?;
        self.valid(&found.0)?;
        Ok(found)
    }

    /// [`Solver::settle`] without the last check: the search for a steady state passes through states that aren't answers.
    fn newton(&self, step: Option<Step<'_>>, guess: &State) -> Result<(State, Work), Refused> {
        let mut now = guess.clone();
        let mut gaps = self.gaps(step, &now);
        let mut flips = vec![0_usize; self.net.links.len()];
        for iteration in 1..=MOST_ITERATIONS {
            let change = self.change(step, &now, &gaps)?;
            // No pressure may fall by more than four fifths at once: the equations need it above zero.
            let mut share = 1.0_f64;
            for (p, d) in now.inside.iter().flatten().zip(change.inside.iter().flatten()).chain(now.pressure.iter().zip(&change.pressure)) {
                if -d > 0.8 * p {
                    share = share.min(0.8 * p / -d);
                }
            }
            let mut next = self.moved(&now, &change, share);
            let mut after = self.gaps(step, &next);
            let mut halvings = 0;
            while !(after.merit <= gaps.merit * (1.0 - 1e-4 * share) || after.worst <= MET) && halvings < 12 {
                share *= 0.5;
                halvings += 1;
                next = self.moved(&now, &change, share);
                after = self.gaps(step, &next);
            }
            let largest = |v: &[f64], s: f64| v.iter().fold(0.0_f64, |a, b| a.max((b / s).abs()));
            let size = share
                * largest(&change.pressure, self.scale.pressure)
                    .max(largest(&change.through, self.scale.flow))
                    .max(change.flow.iter().fold(0.0, |a, m| a.max(largest(m, self.scale.flow))));
            for (l, (was, is)) in gaps.links.iter().zip(&after.links).enumerate() {
                // The search from a cold start may cross several limits on its way; only turning back and forth late is chatter.
                if was.mode != is.mode && iteration > 20 {
                    flips[l] += 1;
                    if flips[l] > MOST_FLIPS {
                        return Err(Refused::Chatter { station: self.net.links[l].name.clone() });
                    }
                }
            }
            let stuck = halvings == 12 && after.merit >= gaps.merit;
            if after.worst.is_nan() || (stuck && gaps.worst > MET) {
                return Err(Refused::NoSolution(self.worst(&gaps)));
            }
            if !stuck {
                now = next;
                gaps = after;
            }
            if gaps.worst <= MET && size <= STILL {
                now.supply = self.supplied(&now);
                return Ok((now, Work { iterations: iteration, gap: gaps.worst }));
            }
        }
        Err(Refused::NoSolution(self.worst(&gaps)))
    }

    fn supplied(&self, now: &State) -> Vec<f64> {
        let net = self.net;
        let mut out = vec![0.0; net.places.len()];
        for (pipe, m) in net.pipes.iter().zip(&now.flow) {
            out[pipe.from] += m[0];
            out[pipe.to] -= m[pipe.last()];
        }
        for (link, m) in net.links.iter().zip(&now.through) {
            out[link.from] += m;
            out[link.to] -= m;
        }
        out
    }

    /// Refuses an answer outside the range of the equations: too fast, or beyond the friction law.
    fn valid(&self, now: &State) -> Result<(), Refused> {
        self.excess(now).map_or(Ok(()), |e| Err(e.refusal()))
    }

    /// The first place, pipe by pipe and end by end, where an answer leaves the range of the equations.
    fn excess(&self, now: &State) -> Option<Excess> {
        let gas = &self.net.gas;
        for (i, pipe) in self.net.pipes.iter().enumerate() {
            for (p, m) in now.inside[i].iter().zip(&now.flow[i]) {
                let (rho, slope) = gas.density(*p);
                // The isothermal speed of sound is √(∂p/∂ρ).
                let mach = m.abs() / (rho * area(pipe)) * slope.sqrt();
                // A Mach number that is no number is refused as too fast.
                if mach.is_nan() || mach > FASTEST {
                    return Some(Excess::Fast { pipe: pipe.name.clone(), mach });
                }
                let reynolds = reynolds(*m, pipe.bore, gas.viscosity);
                if reynolds > HIGHEST {
                    return Some(Excess::Rough { pipe: pipe.name.clone(), flow: m.abs(), reynolds });
                }
            }
        }
        None
    }

    /// The steady state, found by letting the network run from full to rest in ever longer steps, then dropping time.
    /// `near`, when given, is a state to try first.
    pub(crate) fn steady(&self, near: Option<&State>) -> Result<(State, Work), Refused> {
        match self.balanced(near)? {
            (_, _, Some(excess)) => Err(excess.refusal()),
            (state, work, None) => Ok((state, work)),
        }
    }

    /// [`Solver::steady`], with where its answer leaves the range of the equations instead of a refusal for it, so that a
    /// search for the most a network carries can say how far past the limit its last trial went.
    pub(crate) fn balanced(&self, near: Option<&State>) -> Result<(State, Work, Option<Excess>), Refused> {
        if let Some((state, work)) = near.and_then(|s| self.settle(None, s).ok()) {
            return Ok((state, work, None));
        }
        let mut now = self.full();
        let (mut seconds, mut iterations, mut elapsed) = (600.0, 0, 0.0);
        while elapsed < 200.0 * 86_400.0 {
            match self.newton(Some(Step { old: &now, seconds, theta: 1.0 }), &now) {
                Ok((next, work)) => {
                    now = next;
                    iterations += work.iterations;
                    elapsed += seconds;
                    if work.iterations <= 12 {
                        seconds *= 2.0;
                    }
                }
                Err(_) if seconds > SHORTEST => seconds *= 0.25,
                // Only a pressure that ran down shows that no flow is possible. This shows that none was found.
                Err(why) => return Err(why),
            }
            if self.lowest(&now).1 < self.dry {
                return Err(self.drained(&now));
            }
        }
        let (state, work) = self.newton(None, &now)?;
        let excess = self.excess(&state);
        Ok((state, Work { iterations: iterations + work.iterations, gap: work.gap }, excess))
    }

    fn lowest(&self, now: &State) -> (usize, f64) {
        now.pressure.iter().copied().enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0))
    }

    /// The network ran down before it could balance: name the place that ran out.
    fn drained(&self, now: &State) -> Refused {
        let (v, p) = self.lowest(now);
        let place = &self.net.places[v];
        let wants = place.floor.unwrap_or(self.dry);
        Refused::Infeasible(vec![Binding { at: place.name.clone(), limit: "pressure".into(), wants, gets: p }])
    }

    /// The places that get less pressure than their customers accept.
    pub(crate) fn short(&self, now: &State) -> Vec<Binding> {
        let gets = |(p, v): (&crate::network::Place, &f64)| {
            p.floor.filter(|f| *v < f * (1.0 - 1e-9)).map(|wants| Binding { at: p.name.clone(), limit: "delivery pressure".into(), wants, gets: *v })
        };
        self.net.places.iter().zip(&now.pressure).filter_map(gets).collect()
    }

    /// The gas inside every pipe, kg, by the same rule the step conserves.
    pub(crate) fn linepack(&self, now: &State) -> f64 {
        let mut sum = Exact::default();
        self.each(now).for_each(|m| sum.add(m));
        sum.total()
    }

    /// The gas inside each pipe, kg.
    pub(crate) fn each(&self, now: &State) -> impl Iterator<Item = f64> {
        self.cells.iter().zip(&now.inside).map(|(c, p)| {
            let mut sum = Exact::default();
            for w in p.windows(2) {
                sum.add(c.area * c.length / 2.0 * (self.net.gas.density(w[0]).0 + self.net.gas.density(w[1]).0));
            }
            sum.total()
        })
    }

    /// Which limit sets each link's flow.
    pub(crate) fn modes(&self, now: &State) -> Vec<Mode> {
        let each = |(l, m): (&crate::network::Link, &f64)| law(&self.net.gas, &l.device, &self.scale, [now.pressure[l.from], now.pressure[l.to]], *m).mode;
        self.net.links.iter().zip(&now.through).map(each).collect()
    }

    /// Each station's shaft power, W. Zero for other links, and for a station that is idle or bypassed.
    pub(crate) fn shafts(&self, now: &State) -> Vec<f64> {
        let work = |s: &Machine, a: f64, b: f64, m: f64| if b > a && m > 0.0 { s.shaft(m, s.head(&self.net.gas, a, b / a)) } else { 0.0 };
        self.net
            .links
            .iter()
            .zip(&now.through)
            .map(|(l, m)| match l.device {
                Device::Station(s) if s.running => work(&s.machine, now.pressure[l.from], now.pressure[l.to], *m),
                _ => 0.0,
            })
            .collect()
    }
}

/// A running sum that keeps the part ordinary addition rounds away (Neumaier).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Exact {
    sum: f64,
    lost: f64,
}

impl Exact {
    pub(crate) fn add(&mut self, v: f64) {
        let t = self.sum + v;
        self.lost += if self.sum.abs() >= v.abs() { (self.sum - t) + v } else { (v - t) + self.sum };
        self.sum = t;
    }
    pub(crate) fn total(self) -> f64 {
        self.sum + self.lost
    }
}
