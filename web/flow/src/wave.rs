//! The pressure wave of a valve shutting on a line full of oil, fuel or gas liquids.
//!
//! Stop a moving liquid and its pressure jumps by ρ·c·v on the side it comes from, and drops by as much on the other
//! (Joukowsky). The jump runs off along the pipe at c, the speed of sound in a liquid held by steel (Korteweg). It splits
//! where lines join, turns back at tanks, and loses height to the friction of the liquid still moving ahead of it.
//!
//! The method of characteristics follows it: one time step for the whole network, and each pipe's cells a step long. A
//! pipe is a whole number of cells, so its speed of sound is adjusted to fit. Everything here is a change from the steady
//! flow before the valve moved.

use crate::net::Refused;
use crate::pipe::friction;

/// Stiffness of steel, Pa, and a pipe's inside diameter over its wall, for the wall of 1.25% of the outside that the map takes.
const STEEL: f64 = 207e9;
const OVER_WALL: f64 = 0.975 / 0.0125;
/// Most cells times steps: about a second's work in a browser.
const MOST: f64 = 4e8;

#[derive(Clone, Copy, Debug)]
pub struct Liquid {
    /// kg/m³, Pa·s, and the speed of sound in the liquid alone, m/s.
    pub rho: f64,
    pub mu: f64,
    pub sound: f64,
}

impl Liquid {
    /// The speed of sound in this liquid inside a steel pipe, m/s.
    #[must_use]
    pub fn in_steel(&self) -> f64 {
        self.sound / (1.0 + self.rho * self.sound * self.sound * OVER_WALL / STEEL).sqrt()
    }
}

/// A length of line between two places, with the speed of what it carries, m/s. The film shows it at `marks` + 1 points.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub a: usize,
    pub b: usize,
    pub length: f64,
    pub bore: f64,
    pub pipes: f64,
    pub speed: f64,
    pub marks: usize,
}

/// What stands at a place.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub enum Place {
    /// Lines meet.
    Joint,
    /// The line goes on, and no echo comes back.
    On,
    /// A tank holds the pressure.
    Tank,
    /// The shut valve, seen from the side the liquid comes from and from the side it goes to.
    Before,
    After,
}

/// How the valve shuts and what is wanted, s.
#[derive(Clone, Copy, Debug)]
pub struct Take {
    /// The time the valve takes, stopping the liquid evenly.
    pub shut: f64,
    pub step: f64,
    pub length: f64,
    /// Between the pictures of the film.
    pub frame: f64,
}

#[derive(Clone, Debug)]
pub struct Wave {
    /// The jump before the valve once it has shut, Pa, and the speed of the wave, m/s.
    pub jump: f64,
    pub sound: f64,
    /// How far the front goes before it has lost half its height, m. None if it never does here.
    pub half: Option<f64>,
    pub frames: usize,
    /// The change in pressure, Pa: every mark of every piece in turn, for each frame.
    pub film: Vec<f64>,
}

/// One piece on the grid, laid out from the end nearer the valve.
struct Laid {
    near: usize,
    far: usize,
    back: bool,
    start: f64,
    cells: usize,
    /// ρ·c, and area over ρ·c.
    hard: f64,
    gives: f64,
    /// The steady speed, away from the valve, and f/(2·bore).
    speed: f64,
    drag: f64,
    p: Vec<f64>,
    u: Vec<f64>,
}

impl Laid {
    /// What friction adds to or takes from the change in speed at a point, m/s².
    fn eases(&self, k: usize) -> f64 {
        let v = self.speed + self.u[k];
        self.drag * (v * v.abs() - self.speed * self.speed.abs())
    }
    /// What arrives at a point from the cell nearer the valve, and from the one past it.
    fn out(&self, k: usize, step: f64) -> f64 {
        self.p[k - 1] + self.hard * (self.u[k - 1] - step * self.eases(k - 1))
    }
    fn home(&self, k: usize, step: f64) -> f64 {
        self.p[k + 1] - self.hard * (self.u[k + 1] - step * self.eases(k + 1))
    }
}

/// Follows the wave through `pieces`, whose ends are places in `places`.
///
/// # Errors
/// When the pieces don't describe lines with a valve on them, or would take too long to follow.
pub fn follow(liquid: &Liquid, rough: f64, pieces: &[Piece], places: &[Place], take: &Take) -> Result<Wave, Refused> {
    let good = |v: f64| v.is_finite() && v > 0.0;
    if ![liquid.rho, liquid.mu, liquid.sound, rough, take.step, take.length, take.frame].into_iter().all(good) || !take.shut.is_finite() || take.shut < 0.0 {
        return Err("the liquid or the times can't be used".into());
    }
    for p in pieces {
        if p.a.max(p.b) >= places.len() || ![p.length, p.bore, p.pipes, p.speed].into_iter().all(good) || p.marks == 0 {
            return Err("a piece of the line can't be used".into());
        }
    }
    let sound = liquid.in_steel();
    let cell = sound * take.step;
    let (steps, every) = ((take.length / take.step).ceil() as usize, ((take.frame / take.step).round() as usize).max(1));
    let work = pieces.iter().map(|p| p.length / cell + 1.0).sum::<f64>() * steps as f64;
    if work > MOST {
        return Err(format!("{work:.0} cells and steps are more than can be followed"));
    }

    // A piece shorter than half a cell is no more than a place where its neighbours meet.
    let mut same: Vec<usize> = (0..places.len()).collect();
    fn root(same: &[usize], mut i: usize) -> usize {
        while same[i] != i {
            i = same[i];
        }
        i
    }
    let mut kind = places.to_vec();
    for p in pieces.iter().filter(|p| p.length < cell / 2.0) {
        let (a, b) = (root(&same, p.a), root(&same, p.b));
        if a != b {
            if kind[a].min(kind[b]) >= Place::Before {
                return Err("the valve's two sides are the same place".into());
            }
            same[b] = a;
            kind[a] = kind[a].max(kind[b]);
        }
    }
    let at = |i: usize| root(&same, i);

    // The way from the valve to every place, which side of it that place is on, and so which way the liquid was going.
    let mut far = vec![f64::INFINITY; places.len()];
    let mut before = vec![false; places.len()];
    for i in 0..places.len() {
        if at(i) == i && kind[i] >= Place::Before {
            (far[i], before[i]) = (0.0, kind[i] == Place::Before);
        }
    }
    if ![true, false].into_iter().all(|side| (0..places.len()).any(|i| far[i] == 0.0 && before[i] == side)) {
        return Err("the valve needs a side the liquid comes from and a side it goes to".into());
    }
    loop {
        let mut moved = false;
        for p in pieces {
            let (a, b) = (at(p.a), at(p.b));
            for (i, j) in [(a, b), (b, a)] {
                if far[i] + p.length < far[j] {
                    (far[j], before[j], moved) = (far[i] + p.length, before[i], true);
                }
            }
        }
        if !moved {
            break;
        }
    }

    let mut laid: Vec<Option<Laid>> = pieces
        .iter()
        .map(|p| {
            let (a, b) = (at(p.a), at(p.b));
            if p.length < cell / 2.0 || !far[a].is_finite() {
                return None;
            }
            let back = far[b] < far[a];
            let (near, end) = if back { (b, a) } else { (a, b) };
            let cells = (p.length / cell).round().max(1.0) as usize;
            let hard = liquid.rho * p.length / (cells as f64 * take.step);
            let (f, _) = friction(liquid.rho * p.speed * p.bore / liquid.mu, rough / p.bore);
            let speed = if before[near] { -p.speed } else { p.speed };
            let gives = std::f64::consts::PI / 4.0 * p.bore * p.bore * p.pipes / hard;
            Some(Laid { near, far: end, back, start: far[near], cells, hard, gives, speed, drag: f / (2.0 * p.bore), p: vec![0.0; cells + 1], u: vec![0.0; cells + 1] })
        })
        .collect();

    // Σ of area over ρ·c at each place, with a line like the largest there where one goes on, and what the valve stops.
    let (mut takes, mut largest, mut stops) = (vec![0.0; places.len()], vec![0.0_f64; places.len()], vec![0.0; places.len()]);
    for l in laid.iter().flatten() {
        for i in [l.near, l.far] {
            takes[i] += l.gives;
            largest[i] = largest[i].max(l.gives);
        }
        stops[l.near] -= l.speed * l.gives * l.hard;
        if l.far == l.near || kind[l.far] >= Place::Before {
            return Err("a line runs from the valve straight back to it".into());
        }
    }
    for i in 0..places.len() {
        if at(i) == i && kind[i] >= Place::Before && takes[i] == 0.0 {
            return Err("the line stops at the valve".into());
        }
        if kind[i] == Place::On {
            takes[i] += largest[i];
        }
    }

    let mut pressure = vec![0.0; places.len()];
    let mut film = Vec::new();
    let (mut frames, mut jump, mut half) = (0, 0.0, None::<f64>);
    for n in 0..=steps {
        if n % every == 0 {
            frames += 1;
            for (p, l) in pieces.iter().zip(&laid) {
                for m in 0..=p.marks {
                    let way = m as f64 / p.marks as f64;
                    film.push(l.as_ref().map_or_else(
                        || pressure[at(if m == 0 { p.a } else { p.b })],
                        |l| {
                            let x = if l.back { 1.0 - way } else { way } * l.cells as f64;
                            let k = (x as usize).min(l.cells - 1);
                            l.p[k] + (x - k as f64) * (l.p[k + 1] - l.p[k])
                        },
                    ));
                }
            }
        }
        if n == steps {
            break;
        }
        let now = (n + 1) as f64 * take.step;
        let shut = if take.shut > 0.0 { (now / take.shut).min(1.0) } else { 1.0 };
        let mut push = vec![0.0; places.len()];
        for l in laid.iter().flatten() {
            push[l.near] += l.gives * l.home(0, take.step);
            push[l.far] += l.gives * l.out(l.cells, take.step);
        }
        for i in 0..places.len() {
            pressure[i] = match kind[i] {
                Place::Tank => 0.0,
                Place::Before | Place::After => (push[i] + shut * stops[i]) / takes[i],
                _ if takes[i] > 0.0 => push[i] / takes[i],
                _ => 0.0,
            };
        }
        for l in laid.iter_mut().flatten() {
            let (last, step) = (l.cells, take.step);
            let ends = [(0, pressure[l.near], (pressure[l.near] - l.home(0, step)) / l.hard), (last, pressure[l.far], (l.out(last, step) - pressure[l.far]) / l.hard)];
            let (mut p, mut u) = (vec![0.0; last + 1], vec![0.0; last + 1]);
            for k in 1..last {
                let (o, h) = (l.out(k, step), l.home(k, step));
                (p[k], u[k]) = (0.5 * (o + h), 0.5 * (o - h) / l.hard);
            }
            for (k, pk, uk) in ends {
                (p[k], u[k]) = (pk, uk);
            }
            (l.p, l.u) = (p, u);
        }
        if jump == 0.0 && shut >= 1.0 {
            jump = (0..places.len()).filter(|i| at(*i) == *i && kind[*i] == Place::Before).map(|i| pressure[i]).fold(0.0, f64::max);
        }
        // The top of the front is now where a sound that left when the valve had shut would be.
        let gone = (now - take.shut.max(take.step)) * sound;
        if jump > 0.0 && half.is_none() && gone >= 0.0 {
            let mut here = None::<f64>;
            for l in laid.iter().flatten() {
                let x = (gone - l.start) / (l.hard / liquid.rho * take.step);
                if x >= 0.0 && x <= l.cells as f64 {
                    here = Some(here.unwrap_or(0.0).max(l.p[x.round() as usize].abs()));
                }
            }
            half = here.is_some_and(|h| h < 0.5 * jump).then_some(gone);
        }
    }
    Ok(Wave { jump, sound, half, frames, film })
}
