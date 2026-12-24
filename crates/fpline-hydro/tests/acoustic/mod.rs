//! R3, the acoustic reference of GATE-PHYS-ADEQ: the same day solved another way, following every sound wave.
//!
//! The crate drops the convective term and takes implicit steps of minutes. This keeps the term and takes explicit steps of
//! seconds: second-order finite volumes with a two-wave flux, and at each place the one pressure at which the waves leaving
//! the pipes there carry the right flow. It reads the document itself, has its own friction, gas and station laws, and finds
//! its own settled state to start the day from. It takes nothing from the crate.
//!
//! The start has to be its own. The convective term makes the settled pressures a little different, so from the crate's
//! start this solver drifts for a day by up to 0.04% of the gas in the pipes, and on a day with one small new load that is
//! half the swing.
//!
//! It knows what the made-up days need and stops at anything else: level pipes, one compressibility factor, a tree of
//! links fed from one held place or two, and stations that stop, start and change their outlet setting.

use fpline_core::det;
use std::collections::BTreeMap;
use std::f64::consts::{LN_10, PI};

const R: f64 = 8.314_462_618_153_24;
const DAY: f64 = 86_400.0;
/// The share of a cell a wave may cross in one step, and more speed than the gas ever has, m/s.
const COURANT: f64 = 0.45;
const FASTEST: f64 = 40.0;
/// The friction table's spacing, kg/s, and its size.
const RUNG: f64 = 0.25;
const RUNGS: u32 = 4_000;

/// What the contract is on: the day's swing in linepack, kg; each customer's lowest pressure, Pa; each station's work, J.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seen {
    pub(crate) swing: f64,
    pub(crate) lows: Vec<f64>,
    pub(crate) work: Vec<f64>,
}

struct Line {
    from: usize,
    to: usize,
    area: f64,
    bore: f64,
    cell: f64,
    cells: u32,
    /// Darcy's factor at each rung of flow.
    factors: Vec<f64>,
    /// Density and momentum per volume in each cell.
    rho: Vec<f64>,
    push: Vec<f64>,
}

struct Place {
    held: Option<f64>,
    take: f64,
    /// The pressure last found here, where the next search starts.
    pressure: f64,
}

struct Station {
    from: usize,
    to: usize,
    outlet: f64,
    ratio: f64,
    /// The power that reaches the gas, W, and the share of the shaft's that does.
    power: f64,
    efficiency: f64,
    on: bool,
    flow: f64,
}

/// The gas at the end of a pipe: density, speed, and 1 at its `to` end or -1 at its `from` end.
#[derive(Clone, Copy)]
struct End {
    rho: f64,
    speed: f64,
    side: f64,
    area: f64,
}

struct Net {
    /// The speed of sound squared, and the speed of sound.
    square: f64,
    sound: f64,
    lines: Vec<Line>,
    places: Vec<Place>,
    stations: Vec<Station>,
}

/// Where each place and station is in a [`Net`], by name.
type Seats = BTreeMap<String, usize>;

/// ln(y) for y near 1, by the series in (y − 1)/(y + 1).
fn ln_near_one(y: f64) -> f64 {
    let z = (y - 1.0) / (y + 1.0);
    let s = z * z;
    2.0 * z * (1.0 + s * (1.0 / 3.0 + s * (1.0 / 5.0 + s * (1.0 / 7.0 + s / 9.0))))
}

/// Colebrook–White by repeated substitution.
fn darcy(flow: f64, bore: f64, height: f64, viscosity: f64) -> f64 {
    let re = 4.0 * flow / (PI * bore * viscosity);
    assert!(re > 4_000.0, "the friction table starts in turbulent flow");
    let x = (0..16).fold(7.0, |x, _| -2.0 / LN_10 * det::ln(height / bore / 3.7 + 2.51 * x / re).unwrap());
    1.0 / (x * x)
}

/// The slope of a cell from the differences to its two neighbours, held back where they disagree.
fn limited(before: f64, after: f64) -> f64 {
    if before * after <= 0.0 {
        return 0.0;
    }
    (2.0 * before.abs()).min(2.0 * after.abs()).min(0.5 * (before + after).abs()).copysign(before)
}

impl Line {
    fn factor(&self, flow: f64) -> f64 {
        let at = (flow.abs() / RUNG).max(1.0);
        assert!(at < f64::from(RUNGS), "{flow} kg/s is past the end of the friction table");
        let low = at as usize;
        let share = at - at.floor();
        self.factors[low] * (1.0 - share) + self.factors[low + 1] * share
    }

    fn mass(&self) -> f64 {
        self.rho.iter().sum::<f64>() * self.cell * self.area
    }

    /// Density and speed at the near and the far face of every cell.
    fn faces(&self, out: &mut Vec<[f64; 4]>) {
        let last = self.rho.len() - 1;
        let state = |k: usize| [self.rho[k], self.push[k] / self.rho[k]];
        out.clear();
        out.extend((0..=last).map(|k| {
            let (here, before, after) = (state(k), state(k.max(1) - 1), state((k + 1).min(last)));
            let half = [0, 1].map(|i| {
                let (a, b) = (here[i] - before[i], after[i] - here[i]);
                0.5 * if k == 0 { b } else if k == last { a } else { limited(a, b) }
            });
            [here[0] - half[0], here[1] - half[1], here[0] + half[0], here[1] + half[1]]
        }));
    }
}

impl End {
    /// Gas moving towards the place when its pressure is `p`, kg/s, and its slope. The wave that leaves the pipe carries
    /// u ± c·ln ρ unchanged.
    fn brings(&self, net: &Net, p: f64) -> (f64, f64) {
        let rho = p / net.square;
        let speed = self.side * self.speed - net.sound * ln_near_one(rho / self.rho);
        (self.area * rho * speed, self.area / net.square * (speed - net.sound))
    }
}

impl Net {
    /// The network of `document`, settled.
    fn read(document: &str, spacing: f64) -> (Net, Seats, Seats) {
        let words = words(document);
        let value = |line: &[&str], name: &str| -> Option<f64> {
            line.iter().find_map(|w| w.strip_prefix(name)?.strip_prefix('=')).map(|v| v.parse().unwrap())
        };
        let gas = words.iter().find(|w| w[0] == "gas").unwrap();
        let of_gas = |name: &str| value(gas, name).unwrap();
        let square = of_gas("z") * R * of_gas("temperature_k") / of_gas("molar_mass_kg_mol");
        let (mut place_at, mut station_at) = (Seats::new(), Seats::new());
        let mut net = Net { square, sound: square.sqrt(), lines: Vec::new(), places: Vec::new(), stations: Vec::new() };
        for w in words.iter().filter(|w| w[0] == "place") {
            assert!(value(w, "height_m").is_none() && value(w, "relief_pa").is_none(), "{w:?}");
            place_at.insert(w[1].to_owned(), net.places.len());
            net.places.push(Place { held: value(w, "pressure_pa"), take: value(w, "take_kg_s").unwrap_or(0.0), pressure: 0.0 });
        }
        for w in &words {
            match w[0] {
                "pipe" => {
                    let (from, to) = (place_at[w[2]], place_at[w[3]]);
                    let [length, bore, height] = ["length_m", "bore_m", "roughness_m"].map(|name| value(w, name).unwrap());
                    let area = PI / 4.0 * bore * bore;
                    let cells = (3_u32..).find(|n| f64::from(*n) * spacing >= length).unwrap();
                    let factors = (0..=RUNGS).map(|k| darcy(RUNG * f64::from(k.max(1)), bore, height, of_gas("viscosity_pa_s"))).collect();
                    let cell = length / f64::from(cells);
                    net.lines.push(Line { from, to, area, bore, cell, cells, factors, rho: Vec::new(), push: Vec::new() });
                }
                "station" => {
                    assert!(value(w, "inlet_pa").is_none() && value(w, "polytropic").is_none(), "{w:?}");
                    let efficiency = value(w, "efficiency").unwrap_or(0.82) * value(w, "mechanical").unwrap_or(1.0);
                    station_at.insert(w[1].to_owned(), net.stations.len());
                    net.stations.push(Station {
                        from: place_at[w[2]],
                        to: place_at[w[3]],
                        outlet: value(w, "outlet_pa").unwrap_or(f64::INFINITY),
                        ratio: value(w, "ratio").unwrap_or(4.0),
                        power: value(w, "power_w").map_or(f64::INFINITY, |v| v * efficiency),
                        efficiency,
                        on: true,
                        flow: 0.0,
                    });
                }
                "system" | "gas" | "place" | "at" => {}
                _ => panic!("this reference doesn't know {w:?}"),
            }
        }
        net.settle();
        (net, place_at, station_at)
    }

    /// The pressure `length` m on from `p` along a settled pipe that carries `flow` kg/s. The convective term gives the ln.
    fn along(&self, line: &Line, p: f64, flow: f64, length: f64) -> f64 {
        let push = flow / line.area;
        let lost = line.factor(flow) * self.square * push * push * length / line.bore;
        (0..40).fold(p, |q, _| (p * p - lost - 2.0 * push * push * self.square * det::ln(p / q).unwrap()).sqrt())
    }

    /// Every link's ends: the pipes', then the stations'.
    fn links(&self) -> Vec<(usize, usize)> {
        self.lines.iter().map(|l| (l.from, l.to)).chain(self.stations.iter().map(|s| (s.from, s.to))).collect()
    }

    /// The flow in every link when every take is met and the first held place gives `first` kg/s, the second the rest.
    fn share(&self, links: &[(usize, usize)], held: &[usize], first: f64) -> Vec<f64> {
        let mut need: Vec<f64> = self.places.iter().map(|p| p.take).collect();
        let rest = need.iter().sum::<f64>() - first;
        need[held[0]] -= first;
        held.iter().skip(1).for_each(|v| need[*v] -= rest);
        let mut flow = vec![None; links.len()];
        // A place with one link left gets all it needs through that link.
        while let Some((v, i)) = (0..need.len()).find_map(|v| {
            let mut left = (0..links.len()).filter(|i| flow[*i].is_none() && (links[*i].0 == v || links[*i].1 == v));
            let only = left.next()?;
            left.next().is_none().then_some((v, only))
        }) {
            let (from, to) = links[i];
            let (far, through) = if to == v { (from, need[v]) } else { (to, -need[v]) };
            need[far] += need[v];
            flow[i] = Some(through);
        }
        flow.into_iter().collect::<Option<_>>().expect("a tree of links")
    }

    /// The pressures those flows need, following the gas, and by how much two flows disagree where they meet.
    fn follow(&self, links: &[(usize, usize)], flow: &[f64]) -> (Vec<f64>, f64) {
        let mut at: Vec<Option<f64>> = self.places.iter().map(|p| p.held).collect();
        let mut gap = 0.0;
        let ends = |i: usize| if flow[i] < 0.0 { (links[i].1, links[i].0) } else { links[i] };
        let mut left: Vec<usize> = (0..links.len()).collect();
        while !left.is_empty() {
            let ready = |i: &usize| at[ends(*i).0].is_some() && left.iter().all(|j| ends(*j).1 != ends(*i).0);
            let i = left.remove(left.iter().position(ready).expect("gas from a held place"));
            let (up, down) = ends(i);
            let inlet = at[up].unwrap();
            let outlet = if let Some(line) = self.lines.get(i) {
                self.along(line, inlet, flow[i].abs(), line.cell * f64::from(line.cells))
            } else {
                assert!(flow[i] > 0.0, "a station starts the day passing gas");
                self.reach(&self.stations[i - self.lines.len()], inlet, flow[i])
            };
            if let Some(p) = at[down] { gap = p - outlet } else { at[down] = Some(outlet) }
        }
        (at.into_iter().map(Option::unwrap).collect(), gap)
    }

    /// Puts the network at rest. With two held places, the split between them is the one at which their flows agree on the
    /// pressure where they meet.
    fn settle(&mut self) {
        let links = self.links();
        let held: Vec<usize> = (0..self.places.len()).filter(|v| self.places[*v].held.is_some()).collect();
        let total: f64 = self.places.iter().map(|p| p.take).sum();
        let first = match held.len() {
            1 => total,
            2 => {
                let gap = |first: f64| self.follow(&links, &self.share(&links, &held, first)).1;
                let mut last = (0.5 * total, gap(0.5 * total));
                let mut now = (0.5 * total + 1.0, gap(0.5 * total + 1.0));
                for _ in 0..60 {
                    if now.1.abs() < 1e-3 {
                        break;
                    }
                    let next = now.0 - now.1 * (now.0 - last.0) / (now.1 - last.1);
                    (last, now) = (now, (next, gap(next)));
                }
                assert!(now.1.abs() < 1e-3, "the two flows are {} Pa apart where they meet", now.1);
                now.0
            }
            n => panic!("this reference settles one held place or two, not {n}"),
        };
        let flow = self.share(&links, &held, first);
        let (pressure, _) = self.follow(&links, &flow);
        let inside: Vec<Vec<f64>> = self
            .lines
            .iter()
            .zip(&flow)
            .map(|(line, m)| {
                let from = pressure[if *m < 0.0 { line.to } else { line.from }];
                let cell = |k: u32| self.along(line, from, m.abs(), line.cell * (f64::from(k) + 0.5)) / self.square;
                if *m < 0.0 { (0..line.cells).rev().map(cell).collect() } else { (0..line.cells).map(cell).collect() }
            })
            .collect();
        for ((line, rho), m) in self.lines.iter_mut().zip(inside).zip(&flow) {
            line.push = vec![m / line.area; rho.len()];
            line.rho = rho;
        }
        for (s, m) in self.stations.iter_mut().zip(&flow[self.lines.len()..]) {
            s.flow = *m;
        }
        for (place, p) in self.places.iter_mut().zip(pressure) {
            place.pressure = p;
        }
    }

    /// The pressure at which the pipes at a place bring `need` kg/s to it.
    fn meet(&self, ends: &[End], need: f64, from: f64) -> f64 {
        let mut p = from;
        for _ in 0..60 {
            let (sum, slope) = ends.iter().map(|e| e.brings(self, p)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            let step = (need - sum) / slope;
            p = (p + step).max(0.2 * p);
            if step.abs() < 1e-4 {
                return p;
            }
        }
        panic!("no pressure brings {need} kg/s");
    }

    /// The outlet pressure a station's limits allow, for a polytropic exponent of 4.
    fn reach(&self, s: &Station, inlet: f64, flow: f64) -> f64 {
        if !s.on {
            return inlet;
        }
        let part = 1.0 + s.power / (self.square * 4.0 * flow);
        s.outlet.min(s.ratio * inlet).min(part * part * part * part * inlet).max(inlet)
    }

    /// The flow through a station and the pressures either side of it, with the waves now leaving the pipes there.
    fn pass(&self, s: &Station, before: &[End], after: &[End]) -> (f64, f64, f64) {
        let (a, b) = (&self.places[s.from], &self.places[s.to]);
        let sides = |m: f64| (self.meet(before, a.take + m, a.pressure), self.meet(after, b.take - m, b.pressure));
        // How far the outlet stands above what the station can reach. It rises with the flow, and the check valve shuts
        // where it stands above with hardly any.
        let over = |m: f64| {
            let (inlet, outlet) = sides(m);
            outlet - self.reach(s, inlet, m)
        };
        let (mut low, mut high) = (1e-9, 1.02 * s.flow + 1.0);
        let mut below = over(low);
        let flow = if below >= 0.0 {
            0.0
        } else {
            let mut above = over(high);
            while above < 0.0 {
                (low, below) = (high, above);
                high *= 1.5;
                above = over(high);
            }
            let search = |turn: u32| {
                let m = if turn % 3 == 2 { 0.5 * (low + high) } else { high - above * (high - low) / (above - below) };
                let gap = over(m);
                if gap > 0.0 { (high, above) = (m, gap) } else { (low, below) = (m, gap) }
                (gap.abs() < 0.1).then_some(m)
            };
            (0..200).find_map(search).expect("a station's flow")
        };
        let (inlet, outlet) = sides(flow);
        (flow, inlet, outlet)
    }

    /// Finds the pressure at every place and every station's flow.
    fn join(&mut self, faces: &[Vec<[f64; 4]>]) {
        let mut ends: Vec<Vec<End>> = self.places.iter().map(|_| Vec::new()).collect();
        for (line, f) in self.lines.iter().zip(faces) {
            ends[line.from].push(line.end(f, -1.0));
            ends[line.to].push(line.end(f, 1.0));
        }
        let mut linked = vec![false; self.places.len()];
        for i in 0..self.stations.len() {
            let s = &self.stations[i];
            let (a, b) = (s.from, s.to);
            for v in [a, b] {
                assert!(self.places[v].held.is_none() && !linked[v], "a station needs two plain places of its own");
                linked[v] = true;
            }
            let (flow, inlet, outlet) = self.pass(s, &ends[a], &ends[b]);
            self.stations[i].flow = flow;
            self.places[a].pressure = inlet;
            self.places[b].pressure = outlet;
        }
        for v in (0..self.places.len()).filter(|v| !linked[*v]) {
            let p = &self.places[v];
            let pressure = p.held.unwrap_or_else(|| self.meet(&ends[v], p.take, p.pressure));
            self.places[v].pressure = pressure;
        }
    }

    /// How fast each cell's density and momentum change, once [`Net::join`] has found the pressures at the places.
    fn change(&self, line: &Line, f: &[[f64; 4]]) -> Vec<[f64; 2]> {
        let (square, c) = (self.square, self.sound);
        let through = |side: f64, place: usize| {
            let p = self.places[place].pressure;
            let mass = side * line.end(f, side).brings(self, p).0 / line.area;
            [mass, mass * mass * square / p + p]
        };
        // The two-wave (HLL) flux between cells: isothermal gas has no contact wave to keep.
        let between = |k: usize| {
            let ([_, _, rl, ul], [rr, ur, _, _]) = (f[k], f[k + 1]);
            let (sl, sr) = (ul.min(ur) - c, ul.max(ur) + c);
            let mix = |fl: f64, fr: f64, l: f64, r: f64| (sr * fl - sl * fr + sl * sr * (r - l)) / (sr - sl);
            [mix(rl * ul, rr * ur, rl, rr), mix(rl * (ul * ul + square), rr * (ur * ur + square), rl * ul, rr * ur)]
        };
        let mut before = through(-1.0, line.from);
        (0..f.len())
            .map(|k| {
                let after = if k + 1 == f.len() { through(1.0, line.to) } else { between(k) };
                let q = line.push[k];
                let friction = line.factor(q * line.area) * q * q.abs() / (2.0 * line.bore * line.rho[k]);
                let out = [(before[0] - after[0]) / line.cell, (before[1] - after[1]) / line.cell - friction];
                before = after;
                out
            })
            .collect()
    }

    fn rates(&mut self, faces: &mut [Vec<[f64; 4]>]) -> Vec<Vec<[f64; 2]>> {
        self.lines.iter().zip(faces.iter_mut()).for_each(|(l, f)| l.faces(f));
        self.join(faces);
        self.lines.iter().zip(faces.iter()).map(|(l, f)| self.change(l, f)).collect()
    }

    fn mass(&self) -> f64 {
        self.lines.iter().map(Line::mass).sum()
    }
}

impl Line {
    /// The gas at the `to` end when `side` is 1, or at the `from` end when it is -1.
    fn end(&self, faces: &[[f64; 4]], side: f64) -> End {
        let (first, last) = (faces[0], faces[faces.len() - 1]);
        let (rho, speed) = if side > 0.0 { (last[2], last[3]) } else { (first[0], first[1]) };
        End { rho, speed, side, area: self.area }
    }
}

/// The words of every line that has any, without comments.
fn words(document: &str) -> Vec<Vec<&str>> {
    document.lines().map(|l| l.split('#').next().unwrap().split_whitespace().collect()).filter(|w: &Vec<&str>| !w.is_empty()).collect()
}

/// Runs the 24 hours of `document` from its settled state, on cells of `spacing` m at most.
pub(crate) fn day(document: &str, spacing: f64) -> Seen {
    let (mut net, place_at, station_at) = Net::read(document, spacing);
    let mut events: Vec<(f64, Vec<&str>)> =
        words(document).iter().filter(|w| w[0] == "at").map(|w| (w[1].parse::<f64>().unwrap() * 3_600.0, w[2..].to_vec())).collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let customers: Vec<usize> = (0..net.places.len()).filter(|v| net.places[*v].take > 0.0).collect();
    let mut seen = Seen { swing: 0.0, lows: vec![f64::MAX; customers.len()], work: vec![0.0; net.stations.len()] };
    let (mut most, mut least) = (net.mass(), net.mass());
    let mut faces: Vec<Vec<[f64; 4]>> = net.lines.iter().map(|_| Vec::new()).collect();
    let longest = net.lines.iter().map(|l| l.cell).fold(f64::MAX, f64::min) * COURANT / (net.sound + FASTEST);
    let (mut at, mut next) = (0.0, 0);
    while at < DAY {
        while let Some((_, what)) = events.get(next).filter(|e| e.0 <= at) {
            match what.as_slice() {
                ["stop", name] => net.stations[station_at[*name]].on = false,
                ["start", name] => net.stations[station_at[*name]].on = true,
                ["outlet", name, v] => net.stations[station_at[*name]].outlet = v.parse().unwrap(),
                ["take", name, v] => net.places[place_at[*name]].take = v.parse().unwrap(),
                _ => panic!("this reference doesn't know {what:?}"),
            }
            next += 1;
        }
        let until = events.get(next).map_or(DAY, |e| e.0.min(DAY));
        let landing = until - at <= longest;
        let seconds = if landing { until - at } else { longest };
        let first = net.rates(&mut faces);
        for (low, v) in seen.lows.iter_mut().zip(&customers) {
            *low = low.min(net.places[*v].pressure);
        }
        for (work, s) in seen.work.iter_mut().zip(&net.stations) {
            let ratio = net.places[s.to].pressure / net.places[s.from].pressure;
            if s.on && ratio > 1.0 {
                *work += seconds * s.flow * net.square * 4.0 * (ratio.sqrt().sqrt() - 1.0) / s.efficiency;
            }
        }
        // Heun's method: a whole step, then the average of the slopes at its two ends.
        let old: Vec<(Vec<f64>, Vec<f64>)> = net.lines.iter().map(|l| (l.rho.clone(), l.push.clone())).collect();
        for (l, d) in net.lines.iter_mut().zip(&first) {
            for (k, d) in d.iter().enumerate() {
                l.rho[k] += seconds * d[0];
                l.push[k] += seconds * d[1];
            }
        }
        let second = net.rates(&mut faces);
        for ((l, d), (rho, push)) in net.lines.iter_mut().zip(&second).zip(&old) {
            for (k, d) in d.iter().enumerate() {
                l.rho[k] = 0.5 * (rho[k] + l.rho[k] + seconds * d[0]);
                l.push[k] = 0.5 * (push[k] + l.push[k] + seconds * d[1]);
                assert!(l.push[k].abs() < FASTEST * l.rho[k], "gas at {} m/s", l.push[k] / l.rho[k]);
            }
        }
        at = if landing { until } else { at + seconds };
        let mass = net.mass();
        (most, least) = (most.max(mass), least.min(mass));
    }
    seen.swing = most - least;
    seen
}
