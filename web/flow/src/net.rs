//! A network of gas pipelines: the flow that balances it, the pressure along it, and how both change with time.
//!
//! Places hold gas in, gas out and height; runs join them. Three steps, each resting on the one before:
//!
//! 1. [`Net::balance`] finds the flow in every run that balances every place and spends the least against friction.
//! 2. [`Net::pressurise`] walks that flow downstream and sets pressures: friction and height lower or raise them, listed
//!    compressor stations bring them back to [`TOP`], and where one would fall below [`BOTTOM`] with no station listed,
//!    the model supposes one and counts it.
//! 3. [`Net::step`] moves the network through time. Gas in a pipe is stored as pressure, so shutting a line shows first as
//!    pressure falling downstream, hours before anyone goes short.
//!
//! Every step solves sparse symmetric systems with FrankenSim's `fs-sparse` factorization, analysed once for the network.

use crate::pipe::{GRAVITY, Gas, Run, compression};
use fs_sparse::Csr;
use fs_sparse::direct::{DirectOrdering, LdltOptions, SymbolicLdlt};

pub const PSI: f64 = 6_894.757;
/// The pressure stations restore, and the lowest a line is let fall to before one: 1,000 and 500 lb/in². Typical of long
/// lines; no public source gives each line's own.
pub const TOP: f64 = 1_000.0 * PSI;
pub const BOTTOM: f64 = 500.0 * PSI;
/// Deliveries are full above the first pressure and stop at the second.
const FULL: f64 = 300.0 * PSI;
const NONE: f64 = 150.0 * PSI;
/// Wells and terminals push gas in freely up to the first pressure and not at all at the second.
const FREE: f64 = 1.02 * TOP;
const HELD: f64 = 1.12 * TOP;
/// How much harder gas finds it to pass a station backwards: the station's check valve.
const CHECK: f64 = 1e6;

pub type Refused = String;

#[derive(Clone, Copy, Debug, Default)]
struct Fit {
    /// Squared pressure added toward b (Pa²) by height, at the base pressures.
    lift: f64,
    /// Squared pressure a station adds, signed toward b.
    boost: f64,
    /// Extra resistance of a part-shut valve, as a multiple of the pipe's own.
    valve: f64,
    /// The one way a station lets gas pass: 1 toward b, −1 toward a, 0 for a plain pipe.
    way: f64,
    shut: bool,
    off: bool,
}

pub struct Net {
    pub gas: Gas,
    pub runs: Vec<Run>,
    pub height: Vec<f64>,
    pub put: Vec<f64>,
    pub station: Vec<bool>,
    fit: Vec<Fit>,
    /// Flow in each run, standard m³/s from a to b.
    pub flow: Vec<f64>,
    /// Pressure at each place, Pa.
    pub pressure: Vec<f64>,
    /// How much of what each place wants to put in or take out it gets, 0 to 1.
    pub served: Vec<f64>,
    /// Multiplies every delivery; 1.3 is a cold day.
    pub need: f64,
    /// Storage at each place: standard m³ for each Pa.
    hold: Vec<f64>,
    potential: Vec<f64>,
    order: SymbolicLdlt,
    rows: Vec<usize>,
    cols: Vec<usize>,
    diagonal: Vec<usize>,
    beside: Vec<(usize, usize)>,
    pub supposed: usize,
}

/// What a step or balance came to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    pub rounds: usize,
    /// The largest gap between what enters and leaves any place, over all the gas moving through the network.
    pub imbalance: f64,
}

impl Net {
    pub fn new(gas: Gas, runs: Vec<Run>, height: Vec<f64>, put: Vec<f64>, station: Vec<bool>) -> Result<Net, Refused> {
        let n = height.len();
        if n == 0 || put.len() != n || station.len() != n {
            return Err("the network's places don't agree in number".into());
        }
        for (i, r) in runs.iter().enumerate() {
            if r.a >= n || r.b >= n || r.a == r.b {
                return Err(format!("run {i} doesn't join two places"));
            }
            if [r.k, r.volume, r.bore, r.pipes].iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return Err(format!("run {i} has no usable size"));
            }
        }
        if height.iter().chain(&put).any(|v| !v.is_finite()) {
            return Err("a height or an amount isn't a number".into());
        }
        let mut near: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
        for r in &runs {
            near[r.a].push(r.b);
            near[r.b].push(r.a);
        }
        let (mut rows, mut cols) = (vec![0], Vec::new());
        for row in &mut near {
            row.sort_unstable();
            row.dedup();
            cols.extend_from_slice(row);
            rows.push(cols.len());
        }
        let find = |i: usize, j: usize| rows[i] + cols[rows[i]..rows[i + 1]].partition_point(|&c| c < j);
        let diagonal = (0..n).map(|i| find(i, i)).collect();
        let beside = runs.iter().map(|r| (find(r.a, r.b), find(r.b, r.a))).collect();
        let pattern = Csr::from_parts(n, n, rows.clone(), cols.clone(), vec![1.0; cols.len()]);
        let order = SymbolicLdlt::analyze(&pattern, DirectOrdering::Amd).map_err(|e| format!("the network can't be ordered: {e:?}"))?;
        let mut hold = vec![0.0; n];
        for r in &runs {
            let half = r.volume / (gas.zrt * gas.rho) / 2.0;
            hold[r.a] += half;
            hold[r.b] += half;
        }
        Ok(Net {
            fit: vec![Fit::default(); runs.len()],
            flow: vec![0.0; runs.len()],
            pressure: vec![TOP; n],
            served: vec![1.0; n],
            potential: vec![0.0; n],
            need: 1.0,
            supposed: 0,
            gas,
            runs,
            height,
            put,
            station,
            hold,
            order,
            rows,
            cols,
            diagonal,
            beside,
        })
    }

    /// All the gas entering the network, standard m³/s.
    #[must_use]
    pub fn throughput(&self) -> f64 {
        self.put.iter().map(|v| v.max(0.0)).sum::<f64>().max(1e-9)
    }

    /// Solves for one number a place, given each run's conductance and an extra term on the diagonal.
    fn solve(&self, conductance: &[f64], extra: &[f64], right: &[f64]) -> Result<Vec<f64>, Refused> {
        let mut values = vec![0.0; self.cols.len()];
        for ((r, &w), &(ab, ba)) in self.runs.iter().zip(conductance).zip(&self.beside) {
            values[self.diagonal[r.a]] += w;
            values[self.diagonal[r.b]] += w;
            values[ab] -= w;
            values[ba] -= w;
        }
        for (&at, &v) in self.diagonal.iter().zip(extra) {
            values[at] += v;
        }
        // Scaled to a unit diagonal: conductances span fifteen orders of magnitude, and the factorization judges its
        // pivots against the largest entry.
        let scale: Vec<f64> = self.diagonal.iter().map(|&at| if values[at] > 0.0 { values[at].sqrt().recip() } else { 1.0 }).collect();
        for i in 0..self.rows.len() - 1 {
            for at in self.rows[i]..self.rows[i + 1] {
                values[at] *= scale[i] * scale[self.cols[at]];
            }
        }
        let matrix = Csr::from_parts(scale.len(), scale.len(), self.rows.clone(), self.cols.clone(), values);
        let factor = self.order.factor(&matrix, &LdltOptions::default()).map_err(|e| format!("the network can't be solved: {e:?}"))?;
        let mut x: Vec<f64> = right.iter().zip(&scale).map(|(v, s)| v * s).collect();
        factor.solve_in_place(&mut x);
        for (v, s) in x.iter_mut().zip(&scale) {
            *v *= s;
        }
        if x.iter().any(|v| !v.is_finite()) {
            return Err("the network's equations have no finite answer".into());
        }
        Ok(x)
    }

    /// One place of every connected piece, the piece each place is in, and how many places each has.
    fn pieces(&self) -> (Vec<usize>, Vec<usize>) {
        let mut up: Vec<usize> = (0..self.height.len()).collect();
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        for (r, f) in self.runs.iter().zip(&self.fit) {
            if !f.shut {
                let (a, b) = (root(&mut up, r.a), root(&mut up, r.b));
                up[a] = b;
            }
        }
        let piece: Vec<usize> = (0..up.len()).map(|i| root(&mut up, i)).collect();
        let roots = (0..up.len()).filter(|&i| piece[i] == i).collect();
        (roots, piece)
    }

    /// The flow that balances every place at the least work against friction, ignoring heights, stations and valves.
    /// Refuses a network with a piece where more is put in than taken out.
    pub fn balance(&mut self) -> Result<Report, Refused> {
        let scale = self.throughput();
        let (roots, piece) = self.pieces();
        let mut over = vec![0.0; piece.len()];
        let mut size = vec![0.0; piece.len()];
        for (i, &g) in piece.iter().enumerate() {
            over[g] += self.put[i];
            size[g] += 1.0;
        }
        for &g in &roots {
            if over[g].abs() > 1e-5 * scale {
                return Err(format!("a piece of the network takes in {:.3} m³/s more than it gives out", over[g]));
            }
        }
        let put: Vec<f64> = self.put.iter().zip(&piece).map(|(v, &g)| v - over[g] / size[g]).collect();
        let mut q: Vec<f64> = if self.flow.iter().any(|v| *v != 0.0) { self.flow.clone() } else { vec![1e-2 * scale; self.runs.len()] };
        let mut report = Report::default();
        for round in 1..=80 {
            let mut w = vec![0.0; q.len()];
            let mut still = vec![0.0; q.len()];
            let mut right = put.clone();
            for (i, r) in self.runs.iter().enumerate() {
                if self.fit[i].shut {
                    continue;
                }
                let (h, slope) = r.head(&self.gas, q[i]);
                w[i] = 1.0 / slope;
                still[i] = q[i] - h / slope;
                right[r.a] -= still[i];
                right[r.b] += still[i];
            }
            // Every piece balances, so holding one place of it to zero by any positive weight leaves the flows alone.
            let mut extra = vec![0.0; put.len()];
            for (r, &w) in self.runs.iter().zip(&w) {
                extra[piece[r.a]] += w;
            }
            for (i, e) in extra.iter_mut().enumerate() {
                if piece[i] != i {
                    *e = 0.0;
                } else {
                    *e = (*e).max(1e-30);
                }
            }
            self.potential = self.solve(&w, &extra, &right)?;
            let (mut change, mut total) = (0.0, 0.0);
            for (i, r) in self.runs.iter().enumerate() {
                let new = if self.fit[i].shut { 0.0 } else { still[i] + w[i] * (self.potential[r.a] - self.potential[r.b]) };
                change += (new - q[i]).abs();
                total += new.abs();
                q[i] = new;
            }
            report.rounds = round;
            if change <= 1e-8 * total.max(1e-30) {
                break;
            }
            if round == 80 && change > 1e-5 * total {
                return Err(format!("the flows hadn't settled after {round} rounds"));
            }
        }
        report.imbalance = self.gap(&q, &put, None) / scale;
        self.flow = q;
        Ok(report)
    }

    /// The largest gap at any place between flows and what is put in, less what the place stores.
    fn gap(&self, q: &[f64], put: &[f64], stored: Option<&[f64]>) -> f64 {
        let mut left = put.to_vec();
        for (r, q) in self.runs.iter().zip(q) {
            left[r.a] -= q;
            left[r.b] += q;
        }
        if let Some(stored) = stored {
            for (l, s) in left.iter_mut().zip(stored) {
                *l -= s;
            }
        }
        left.iter().fold(0.0, |m: f64, v| m.max(v.abs()))
    }

    /// Sets the pressures that go with the balanced flow, and the stations and valves that make them.
    pub fn pressurise(&mut self) {
        let n = self.height.len();
        let tiny = 1e-9 * self.throughput();
        let mut into: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, r) in self.runs.iter().enumerate() {
            if self.flow[i].abs() > tiny && !self.fit[i].shut {
                into[if self.flow[i] > 0.0 { r.b } else { r.a }].push(i);
            }
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&i, &j| self.potential[j].total_cmp(&self.potential[i]).then(i.cmp(&j)));
        let mut square = vec![TOP * TOP; n];
        self.supposed = 0;
        let arrives = |net: &Net, square: &[f64], i: usize| {
            let r = &net.runs[i];
            let (up, down) = if net.flow[i] > 0.0 { (r.a, r.b) } else { (r.b, r.a) };
            let half = GRAVITY * (net.height[down] - net.height[up]) / net.gas.zrt;
            (square[up] * (1.0 - half) - r.head(&net.gas, net.flow[i]).0.abs()) / (1.0 + half)
        };
        for &i in &order {
            // The largest stream coming in sets the pressure; the others are brought to it.
            let Some(&main) = into[i].iter().max_by(|&&x, &&y| self.flow[x].abs().total_cmp(&self.flow[y].abs())) else { continue };
            let p = arrives(self, &square, main).min(TOP * TOP);
            square[i] = if self.station[i] {
                TOP * TOP
            } else if p < BOTTOM * BOTTOM {
                self.supposed += 1;
                TOP * TOP
            } else {
                p
            };
        }
        for i in 0..self.runs.len() {
            let r = self.runs[i];
            let shut = self.fit[i].shut;
            let lift = -2.0 * GRAVITY * (self.height[r.b] - self.height[r.a]) / self.gas.zrt * (square[r.a] + square[r.b]) / 2.0;
            let (h, _) = r.head(&self.gas, self.flow[i]);
            // What must be added toward b, beyond friction and height, for the two pressures and the flow to agree.
            let rest = square[r.b] - square[r.a] + h - lift;
            let mut fit = Fit { lift, shut, ..Fit::default() };
            let along = if self.flow[i] < 0.0 { -1.0 } else { 1.0 };
            if self.flow[i].abs() <= tiny {
                fit.valve = 1e15; // nothing moves here: a closed valve between two pressures
            } else if rest * along > 1e-9 * TOP * TOP {
                fit.boost = rest;
                fit.way = along;
            } else {
                fit.valve = -rest * along / h.abs();
            }
            self.fit[i] = fit;
        }
        self.pressure = square.iter().map(|v| v.sqrt()).collect();
        self.served = vec![1.0; n];
    }

    /// The driving fall a run needs for flow `q`, with its valve and check valve, and the slope.
    fn law(&self, i: usize, q: f64) -> (f64, f64) {
        let f = &self.fit[i];
        let (h, s) = self.runs[i].head(&self.gas, q);
        let m = (1.0 + f.valve.max(0.0)) * if f.way * q < 0.0 { CHECK } else { 1.0 };
        (h * m, s * m)
    }

    fn push(&self, i: usize) -> f64 {
        let f = &self.fit[i];
        f.lift + if f.off { 0.0 } else { f.boost }
    }

    /// How much of its amount a place gets at pressure `p`, and the slope with pressure.
    fn share(&self, i: usize, p: f64) -> (f64, f64) {
        let ramp = |x: f64| (x * x * (3.0 - 2.0 * x), 6.0 * x * (1.0 - x));
        if self.put[i] < 0.0 {
            let (v, s) = ramp(((p - NONE) / (FULL - NONE)).clamp(0.0, 1.0));
            (v, s / (FULL - NONE))
        } else {
            let (v, s) = ramp(((HELD - p) / (HELD - FREE)).clamp(0.0, 1.0));
            (v, -s / (HELD - FREE))
        }
    }

    fn wants(&self, i: usize) -> f64 {
        if self.put[i] < 0.0 { self.put[i] * self.need } else { self.put[i] }
    }

    /// Moves the network `dt` seconds on (backward Euler: stable at any step, exact at rest).
    pub fn step(&mut self, dt: f64) -> Result<Report, Refused> {
        if !(dt > 0.0 && dt.is_finite()) {
            return Err("a step needs a positive length of time".into());
        }
        let n = self.height.len();
        let floor = 14.7 * PSI;
        let old = self.pressure.clone();
        let mut p = old.clone();
        let mut q = self.flow.clone();
        let scale = self.throughput();
        let mut report = Report::default();
        for round in 1..=60 {
            let mut w = vec![0.0; q.len()];
            let mut still = vec![0.0; q.len()];
            let mut right = vec![0.0; n];
            let mut extra = vec![0.0; n];
            for (i, r) in self.runs.iter().enumerate() {
                if self.fit[i].shut {
                    continue;
                }
                let (h, slope) = self.law(i, q[i]);
                w[i] = 1.0 / slope;
                still[i] = q[i] + (self.push(i) - h) / slope;
                right[r.a] -= still[i];
                right[r.b] += still[i];
            }
            for i in 0..n {
                let (v, s) = self.share(i, p[i]);
                let (want, half) = (self.wants(i), 0.5 / p[i]);
                let bend = -want * s * half; // never negative: deliveries fall with pressure, supplies rise as it drops
                extra[i] = self.hold[i] * half / dt + bend;
                right[i] += want * v + bend * p[i] * p[i] - self.hold[i] * (0.5 * p[i] - old[i]) / dt;
            }
            let square = self.solve(&w, &extra, &right)?;
            // Late rounds take shorter strides, for a delivery that flickers at the edge of its pressure.
            let stride = if round > 20 { 0.5 } else { 1.0 };
            let mut change: f64 = 0.0;
            for (i, r) in self.runs.iter().enumerate() {
                let new = if self.fit[i].shut { 0.0 } else { still[i] + w[i] * (square[r.a] - square[r.b]) };
                let new = q[i] + stride * (new - q[i]);
                change = change.max((new - q[i]).abs() / scale);
                q[i] = new;
            }
            for i in 0..n {
                let new = square[i].max(floor * floor).sqrt();
                let new = p[i] + stride * (new - p[i]);
                change = change.max((new - p[i]).abs() / TOP);
                p[i] = new;
            }
            report.rounds = round;
            if change < 1e-9 {
                break;
            }
            if round == 60 && change > 1e-5 {
                return Err(format!("a step of {dt} s hadn't settled after {round} rounds"));
            }
        }
        for i in 0..n {
            self.served[i] = self.share(i, p[i]).0;
        }
        let put: Vec<f64> = (0..n).map(|i| self.wants(i) * self.served[i]).collect();
        let stored: Vec<f64> = (0..n).map(|i| self.hold[i] * (p[i] - old[i]) / dt).collect();
        report.imbalance = self.gap(&q, &put, Some(&stored)) / scale;
        self.pressure = p;
        self.flow = q;
        Ok(report)
    }

    /// Shuts or opens a run.
    pub fn shut(&mut self, run: usize, shut: bool) {
        self.fit[run].shut = shut;
        if shut {
            self.flow[run] = 0.0;
        }
    }

    /// Stops or starts every compressor that delivers into a place.
    pub fn stop(&mut self, place: usize, off: bool) -> usize {
        let mut count = 0;
        for (r, f) in self.runs.iter().zip(&mut self.fit) {
            if f.boost != 0.0 && (if f.boost > 0.0 { r.b } else { r.a }) == place {
                f.off = off;
                count += 1;
            }
        }
        count
    }

    /// Gas held in the pipes, standard m³.
    #[must_use]
    pub fn pack(&self) -> f64 {
        self.hold.iter().zip(&self.pressure).map(|(h, p)| h * p).sum()
    }

    /// Gas delivered now over gas wanted.
    #[must_use]
    pub fn delivered(&self) -> f64 {
        let (mut got, mut want) = (0.0, 0.0);
        for i in 0..self.put.len() {
            if self.put[i] < 0.0 {
                want -= self.wants(i);
                got -= self.wants(i) * self.served[i];
            }
        }
        if want > 0.0 { got / want } else { 1.0 }
    }

    /// Shaft power of a run's compressor now, W.
    #[must_use]
    pub fn power(&self, i: usize) -> f64 {
        let f = &self.fit[i];
        if f.boost == 0.0 || f.off || self.flow[i] * f.way <= 0.0 {
            return 0.0;
        }
        let high = self.pressure[if f.boost > 0.0 { self.runs[i].b } else { self.runs[i].a }];
        compression(&self.gas, self.flow[i], (high * high - f.boost.abs()).max(PSI * PSI).sqrt(), high)
    }
}
