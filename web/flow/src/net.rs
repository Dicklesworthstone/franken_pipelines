//! A network of gas pipelines: the flow that balances it, the pressure along it, and how both change with time.
//!
//! Places hold gas in, gas out and height; runs join them. Three steps, each resting on the one before:
//!
//! 1. [`Net::balance`] finds the flow in every run that balances every place and spends the least against friction, less
//!    whatever work [`Net::drive`] puts in along the way.
//! 2. [`Net::pressurise`] walks that flow downstream and sets pressures: friction and height lower or raise them, listed
//!    compressor stations bring them back to the most that each place may hold, or as near as their horsepower and the highest
//!    ratio that one station works across allow, so long as that takes the gas on. Where a place would fall below half of its
//!    most with no station listed, the model supposes one, or as many in a row as a long run needs, and counts them. One
//!    supposed at a place takes the gas no further than the next listed station needs, where that one can do the rest. It
//!    supposes one too where a side stream reaches a place below the pressure the main stream has there. Where gas passes from
//!    a line that may hold more to one that may hold less, a regulator takes the difference.
//! 3. [`Net::step`] moves the network through time. Gas in a pipe is stored as pressure, so shutting a line shows first as
//!    pressure falling downstream, hours before anyone goes short. A station holds its delivery pressure as its suction
//!    falls, working harder up to its listed horsepower, so stopping one shows first as the next one's work.
//!
//! What one company's lines over one border may carry between them is a limit too, a [`Border`]. Where they are full, each loses as much
//! more head as it takes to send the rest of the gas another way, in the balance and in every step. Where there is no other way, the gas
//! goes over all the same. In a step a full border can hold a line still, but it doesn't turn one round, or it would pump gas out of a pipe
//! and back to where it came from. Where some of the lines run back at rest already, the pipe weaves over the border, and the net is what counts.
//!
//! What a station adds, and what a place takes, turn at corners: at its horsepower, at the pressure it holds, at a check valve.
//! Each round of a step solves for straight lines, which say nothing of what lies past a corner, so no round leaps one.
//!
//! The balance's first round, from flows that may be far off and don't add up, is FrankenSim's `fs-sparse` factorization of a sparse symmetric
//! system, ordered once for the network. The rounds after it use the same order in an elimination of their own. A
//! step's are lopsided, since a station answers the pressure it delivers at and moves gas at both its ends. They are
//! eliminated here, in the same order, on a pattern that has room for everything the elimination fills in.

use crate::pipe::{Drag, GRAVITY, Gas, Run, compression, ratio, ratio_while_packing};
use fs_sparse::Csr;
use fs_sparse::direct::{DirectOrdering, LdltOptions, SymbolicLdlt};
use std::collections::BTreeMap;

pub const PSI: f64 = 6_894.757;
/// The most that a place holds, where [`Net::top`] isn't told otherwise: 1,000 lb/in², typical of long lines. Stations bring
/// the pressure back to it.
pub const TOP: f64 = 1_000.0 * PSI;
/// How far under its most a line is let fall before a station: to one part in this many.
pub const RATIO: f64 = 2.0;
/// The least, then, of a line that may hold [`TOP`].
pub const BOTTOM: f64 = TOP / RATIO;
/// Deliveries are full above the first pressure and stop at the second. Where a place may hold less than [`TOP`], both are
/// less by as much.
const FULL: f64 = 300.0 * PSI;
const NONE: f64 = 150.0 * PSI;
/// Wells and terminals push gas in freely up to the most that their place may hold, ever less over it, and not at all at this
/// share of it. A real line's supply is throttled at its limit, and its relief valves open within a tenth of it.
const HELD: f64 = 1.03;
/// How far into the pressures between those two a round may go in one move, as a share of the way. The answer is all in there:
/// outside of them a straight line sees none of it.
const EASE: f64 = 0.1;
/// Where a step takes the place after a regulator over its limit by more than twice this share of it, and by more than once this
/// share in that step alone, it is taken again. A real regulator settles in seconds. These correct the most of their error in a step
/// and the rest in the next ones, which is too slow for one whose line falls still: it has to take off at once what friction did.
const LEAPS: f64 = 0.01;
/// How many times over, at most.
const AGAIN: usize = 2;
/// Where a station lifts gas from a lower line, gas that comes along its own line goes by it, if its squared pressure is
/// short by no more than this share. Otherwise two stations close together would each work to undo the other's friction,
/// with a check valve between them that no flow settles.
const CLOSE: f64 = 0.01;
/// How much harder gas finds it to pass a station backwards: the station's check valve.
const CHECK: f64 = 1e6;
/// The least that a check valve resists between two levels of pressure, Pa²·s²/m⁶. The metering run it stands on is only yards
/// long, and a million times next to nothing would let gas through.
const TIGHT: f64 = 1e18;
/// How much less a station or a regulator between two levels of pressure holds at full flow than at none, as a share of the
/// squared pressure. Real regulators sag by 2 to 5% of their pressure when a pilot works them, and this is 2.5%. Two that stand
/// side by side share their load by it: without it no split between them would be likelier than another.
const SAG: f64 = 0.05;
/// The same for a listed station that gas reaches by several lines, each with compressors of its own here where a real one has one hall
/// for all. Long lines share the load by their friction, and short ones have next to none, so a line counts as sagging by as much of
/// this as its friction lacks. A station soon makes up most of it, as [`GAIN`] says, and is left at most 5% under the pressure it aims
/// for. With nothing to share the load by, gas went round and round through a small station near Beaumont on a day of high demand, in by
/// one of its lines and out by the next, and no step settled.
const SHARING: f64 = 0.5;
/// The most that such a station's sag may let its place rise when nothing flows, as a share of its squared limit and before
/// [`GAIN`] takes its part: 4% of the pressure. At 0.25, two such stations a few miles apart went round in circles.
const RISES: f64 = 0.4;
/// How fast gas moves at full flow through a metering run, m/s.
const BRISK: f64 = 10.0;
/// Pipe that carries less than this share of all the gas moving carries none: the balance is no surer of a flow than this.
const STILL: f64 = 1e-8;
/// Rounds a step may take to settle. An ordinary one takes about ten, and the first after a great change up to forty.
const ROUNDS: usize = 40;
/// How many times the whole network is gone over for pressures that depend on one another all the way round. Where that isn't enough,
/// as where the only station on a loop is too weak to keep gas going round it, a stream that comes round no longer decides anything:
/// the place it comes to stays as it is, or goes by its other streams. After that nothing depends on itself.
const AROUND: usize = 8;
/// How many times over a step that circles may be halved.
const HALVINGS: u32 = 6;
/// A step has settled when a round asks no flow to change by more than this share of all the gas moving, and no pressure by
/// this share of [`TOP`].
const SETTLED: f64 = 1e-7;
/// Or when one asks for less than this, and it and the one before came no nearer. It then asks about the last digits of the pressures, which
/// at the two ends of a short wide pipe say no more of its flow than that. Rounds went on over those for as long as they were let.
const FAINT: f64 = 1e-6;
/// The most gas a solve may lose track of at any one place, as a share of all the gas moving. Past it there is no answer.
const LOST: f64 = 1e-4;
/// Or when every law holds this closely where a round has come to, by [`Net::astray`]. A round that asks for much may still get all the way,
/// and the next would only say so. It would ask for a few times as much as this at most, which is well under [`SETTLED`].
const SURE: f64 = 1e-8;
/// How close what every station adds must come to what its pressures and flow call for, in squared pressure over that of
/// [`TOP`], before a step has settled.
const NEAR: f64 = 1e-6;
/// Rounds that may bring a step no nearer its end before its strides shorten.
const STALL: usize = 4;
/// The most a settled step may have mislaid of the gas passing any place, as a share of all the gas moving.
const MISLAID: f64 = 1e-6;
/// Streams into a place within this share of the largest are as large as it is.
const EQUAL: f64 = 1e-6;
/// How far above the pressure that it reaches a station with no power to spare aims, in squared pressure.
const HAIR: f64 = 1e-9;
/// Set on a corner, a pressure is put this share of itself past it, so that the next round takes the law beyond.
const PAST: f64 = 1e-12;
/// How far past a corner a round stops a pressure, as a share of it, for the corner still moves a little with the flow, and would stop it
/// there again in the next. Once a round asks for no more than [`LATE`] it is well under [`SETTLED`], or the way back to the corner would take
/// one more round.
const BEYOND: f64 = 4e-8;
const WELL_BEYOND: f64 = 1e-6;
/// Corners within this share of each other are passed in one go then. Stations side by side have theirs within a hundredth of a pound of
/// one another, and rounds would stop at each in turn.
const ABREAST: f64 = 1e-5;
/// Until a round asks for less than this, as [`SETTLED`] counts it, what overshoots is held back.
const LATE: f64 = 1e-3;
/// Until it asks for less than this, a pressure or a flow that turns back goes only part of the way. A regulator right at its limit with next to
/// nothing through it can go from open to holding to shut and round again.
const TURNS: f64 = 1e-4;
/// A flow that a round asks to fall to a half of itself, give or take this share, is dying away.
const HALF: f64 = 0.1;
/// The least share of itself that a dying flow is taken to in one round.
const DYING: f64 = 0.125;
/// How much more a station adds within a step for what its delivery sags, both in squared pressure. The next step starts
/// from what it added in this one, so it soon holds its pressure in full. Holding it in full within each step would leave
/// two stations that deliver side by side with no one answer. One that adds a lot eases off faster, so that it adds nothing at
/// [`HELD`] times what it aims for, just as supplies stop there.
const GAIN: f64 = 5.0;
/// How stiff a full border is: this share over its room, its lines have lost as much squared pressure as a line can hold.
const SLACK: f64 = 0.002;
/// Its push begins this share under its room and grows smoothly, or the rounds would go back and forth over where it starts.
const SOFT: f64 = 0.01;
/// Rounds of the balance that may go straight to where they point. Borders can hand the gas over to each other for ever, so from here
/// on each round goes only as far as saves work.
const STRAIGHT: usize = 12;
/// A line over a border counts in full from this share of the room on. Under it a full border holds the line all but still.
const EDGE: f64 = 1e-3;
/// Where a border is on its curve and what its lines carry agree once they are this close, as a share of its room.
const PLACED: f64 = 1e-6;
/// The most that it pushes back, which is more than the stations along any line add. Gas that has no other way goes over against it.
const PUSH: f64 = 50.0 * TOP * TOP;

pub type Refused = String;

#[derive(Clone, Copy, Debug, Default)]
struct Fit {
    /// Squared pressure a station adds, signed toward b.
    boost: f64,
    /// Extra resistance of a part-shut valve, as a multiple of the pipe's own. Below nothing where stations along the run
    /// keep its gas dense, so that it loses less.
    valve: f64,
    /// What the stations add now: `boost`, or less where they have too little to draw on or nowhere to put it.
    now: f64,
    /// The share of the squared delivery pressure that is the stations' own work.
    keep: f64,
    /// Stations along the run, alike and evenly spaced.
    count: f64,
    /// Slope of the run as gas feels it: climbing it costs this times the sum of the squared pressures at its ends.
    tilt: f64,
    /// The one way a station lets gas pass: 1 toward b, −1 toward a, 0 for a plain pipe. For a regulator, the way down.
    way: f64,
    /// The highest ratio of pressures that one station here works across.
    lift: f64,
    /// Whether a regulator stands at the end of the run too, for the place it leads to may hold less than the one it comes from.
    regulates: bool,
    /// How much less squared pressure it holds for each m³/s beyond its usual flow, where it stands between two levels of pressure or
    /// shares its place with others.
    sag: f64,
    /// The flow it carries in the base state, m³/s, whichever way.
    usual: f64,
    /// Its check valve's resistance, as a multiple of the pipe's own, where that is more than [`CHECK`].
    tight: f64,
    /// The most shaft power the station may give this run, W. Zero where none is listed: it then never adds more than `boost`.
    watts: f64,
    /// How much more it adds in this step for what its delivery sags, and less for what it is over, both in squared pressure: [`GAIN`] or more.
    gain: f64,
    /// How fast `now` rises with the squared delivery pressure in the round at hand.
    part: f64,
    /// What stood in the half of the run before its stations when the step began, standard m³ for each second of it, and how much that is for each Pa.
    stood: f64,
    packs: f64,
    /// What that half took in over the last step, m³/s, so that it never went through the stations.
    packed: f64,
    shut: bool,
    off: bool,
}

/// Stations in a row along one run: how many, the ratio of squared pressures across each, and the share of the run's fall
/// that its start still sees.
struct Spans {
    count: u32,
    ratio: f64,
    left: f64,
}

/// The largest of these either way. One that is no number leaves no bound on it.
fn worst(all: &[f64]) -> f64 {
    all.iter().fold(0.0, |m: f64, v| if v.is_nan() { f64::INFINITY } else { m.max(v.abs()) })
}

/// The move to make where the last one was `was` and the next is asked to be `now`. One that asks to go back further than it just came
/// is going round: two straight lines, one for each side of a corner, have their common answer between the two.
fn turned(was: f64, now: f64) -> f64 {
    if was * now < 0.0 && now.abs() > was.abs() { now * was.abs() / (was.abs() + now.abs()) } else { now }
}

/// The move to make where a flow of `q` last moved by `was` and is now asked to move by `now`. Friction goes with the square of the
/// flow, so the straight line of one round takes a flow with little left to push it only halfway down, and the next one halfway
/// again. The square itself says where that ends: a line drawn at `q` that asks for `left` of it comes from a push that keeps the
/// root of 2·`left` − 1.
fn fades(was: f64, now: f64, q: f64) -> f64 {
    let left = (q + now) / q;
    if was * now > 0.0 && (left - 0.5).abs() < HALF { q * ((2.0 * left - 1.0).max(0.0).sqrt().max(DYING) - 1.0) } else { now }
}

/// The fewest stations, alike and evenly spaced, that take gas from squared pressure `start` to `end` against `fall`, none
/// of them working across a higher ratio of pressures than `lift`.
fn spans(start: f64, end: f64, fall: f64, lift: f64) -> Option<Spans> {
    (1..=400).find_map(|count: u32| {
        let part = fall / f64::from(count);
        let ends = |ratio: f64| (0..count).fold(start, |y, _| ratio * (y - part));
        let (mut low, mut high) = (1.0, lift.powi(2));
        if start <= part || ends(high) < end {
            return None;
        }
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if ends(mid) >= end { high = mid } else { low = mid }
        }
        let left = (0..count).fold((0.0, 1.0), |(sum, each), _| (sum + each, each / high)).0 / f64::from(count);
        Some(Spans { count, ratio: high, left })
    })
}

/// Where the network's numbers go in a step's matrix, with its places in the order they are eliminated.
struct Filled {
    /// The row of each place.
    row: Vec<usize>,
    rows: Vec<usize>,
    cols: Vec<usize>,
    /// Where each row's own column stands.
    middle: Vec<usize>,
    /// How many rows from each on, itself the first and four at most, meet the same places to their right but for one another.
    alike: Vec<usize>,
    /// For each run from a to b, where row a meets column b, and where row b meets column a.
    beside: Vec<(usize, usize)>,
}

impl Filled {
    /// `near` is what [`meets`] makes of the runs.
    fn new(order: &[usize], runs: &[Run], near: &[Vec<usize>]) -> Filled {
        let n = order.len();
        let mut row = vec![0; n];
        for (k, &i) in order.iter().enumerate() {
            row[i] = k;
        }
        // What each row still meets to its right once its turn comes. Eliminating it joins all of those to one another, so
        // it hands the rest of them to the first.
        let mut right: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, near) in near.iter().enumerate() {
            right[row[i]].extend(near.iter().map(|&j| row[j]).filter(|&k| k > row[i]));
        }
        let mut left: Vec<Vec<usize>> = vec![Vec::new(); n];
        for k in 0..n {
            right[k].sort_unstable();
            right[k].dedup();
            for at in 0..right[k].len() {
                let j = right[k][at];
                left[j].push(k);
                if at > 0 {
                    let first = right[k][0];
                    right[first].push(j);
                }
            }
        }
        let (mut rows, mut cols, mut middle) = (vec![0], Vec::new(), Vec::new());
        for (k, (left, right)) in left.iter().zip(&right).enumerate() {
            cols.extend_from_slice(left);
            middle.push(cols.len());
            cols.push(k);
            cols.extend_from_slice(right);
            rows.push(cols.len());
        }
        // A row hands all it meets to the next that it meets, so where that one meets just one fewer they are the same.
        let mut alike = vec![1; n];
        for k in (1..n).rev() {
            if right[k - 1].first() == Some(&k) && right[k - 1].len() == right[k].len() + 1 {
                alike[k - 1] = 4.min(alike[k] + 1);
            }
        }
        let beside = runs.iter().map(|r| (find(&rows, &cols, row[r.a], row[r.b]), find(&rows, &cols, row[r.b], row[r.a]))).collect();
        Filled { row, rows, cols, middle, alike, beside }
    }

    /// Solves for one number a place. The flow in run i is `across[i].0` times the number at its a, plus `across[i].1`
    /// times that at its b, and its ends feel `felt[i]` of it; `extra` leaves each place besides. Where both feel all of it,
    /// every column's diagonal outweighs the rest of it, as what leaves one end of a run reaches the other, so the elimination
    /// goes without pivoting. A few stations at full power feel less, and full borders tie runs to one another. Should that ever
    /// cost an answer its accuracy, the gas wouldn't add up and the step wouldn't settle.
    fn solve(&self, runs: &[Run], straight: &Straight, felt: &[(f64, f64)], extra: &[f64], right: &[f64]) -> Result<Vec<f64>, Refused> {
        let mut values = vec![0.0; self.cols.len()];
        for t in &straight.ties {
            let (on, of, (at_a, at_b)) = (&runs[t.on], &runs[t.of], felt[t.on]);
            for (end, v) in [(of.a, t.a), (of.b, t.b)] {
                values[find(&self.rows, &self.cols, self.row[on.a], self.row[end])] += v * at_a;
                values[find(&self.rows, &self.cols, self.row[on.b], self.row[end])] -= v * at_b;
            }
        }
        for (((r, &(a, b)), &(at_a, at_b)), &(ab, ba)) in runs.iter().zip(&straight.across).zip(felt).zip(&self.beside) {
            values[self.middle[self.row[r.a]]] += a * at_a;
            values[ab] += b * at_a;
            values[ba] -= a * at_b;
            values[self.middle[self.row[r.b]]] -= b * at_b;
        }
        let n = self.row.len();
        let mut x = vec![0.0; n];
        for ((&k, &e), &v) in self.row.iter().zip(extra).zip(right) {
            values[self.middle[k]] += e;
            x[k] = v;
        }
        // `fs-sparse` has an LU that would do this, but it fuses every multiplication with its addition. wasm32 has no
        // instruction for that, and doing it in software takes most of a round.
        let mut slot = vec![0; n]; // where this row keeps each column, counted from its first
        for i in 0..n {
            let (first, cols) = (self.rows[i], &self.cols[self.rows[i]..self.rows[i + 1]]);
            for (at, &k) in cols.iter().enumerate() {
                slot[k] = at;
            }
            let (above, row) = values.split_at_mut(first);
            let left = &cols[..self.middle[i] - first];
            let mut at = 0;
            while at < left.len() {
                // Rows alike stand next to one another, here too, as far as they come before this one.
                let k = left[at];
                at += match self.alike[k].min(left.len() - at) {
                    4 => self.takes_off::<4>(k, at, above, row, &slot, &mut x, i),
                    2 | 3 => self.takes_off::<2>(k, at, above, row, &slot, &mut x, i),
                    _ => self.takes_off::<1>(k, at, above, row, &slot, &mut x, i),
                };
            }
        }
        for i in (0..n).rev() {
            let (middle, end) = (self.middle[i], self.rows[i + 1]);
            let rest: f64 = values[middle + 1..end].iter().zip(&self.cols[middle + 1..end]).map(|(v, &col)| v * x[col]).sum();
            x[i] = (x[i] - rest) / values[middle];
        }
        if x.iter().any(|v| !v.is_finite()) {
            return Err("the step's equations have no finite answer".into());
        }
        Ok(self.row.iter().map(|&k| x[k]).collect())
    }
}

impl Filled {
    /// Takes the `N` rows alike from `k` on, finished and held in `above`, off `row`, which is row `i` and keeps column `k` at `at`. Each
    /// number goes through what it would if they were taken off one after another, and in that order, but is fetched and put back
    /// once. Returns `N`.
    #[allow(clippy::too_many_arguments)]
    fn takes_off<const N: usize>(&self, k: usize, at: usize, above: &[f64], row: &mut [f64], slot: &[usize], x: &mut [f64], i: usize) -> usize {
        let mut times = [0.0; N];
        for a in 0..N {
            let own = self.middle[k + a];
            times[a] = row[at + a] / above[own];
            for b in a + 1..N {
                row[at + b] -= times[a] * above[own + b - a];
            }
            x[i] -= times[a] * x[k + a];
        }
        // The rest of their columns are the last one's.
        let (from, end) = (self.middle[k + N - 1] + 1, self.rows[k + N]);
        let rests: [&[f64]; N] = std::array::from_fn(|a| &above[self.rows[k + a + 1] - (end - from)..self.rows[k + a + 1]]);
        for (j, &col) in self.cols[from..end].iter().enumerate() {
            let v = &mut row[slot[col]];
            for (times, rest) in times.iter().zip(&rests) {
                *v -= times * rest[j];
            }
        }
        N
    }
}

/// What one company's lines over one border may carry between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    /// Its runs, each with 1 where a to b is the way over the border that counts as forward, or −1 where that is the way back.
    pub runs: Vec<(usize, f64)>,
    /// Standard m³/s, either way.
    pub room: f64,
}
impl Border {
    /// What a run that carries `on` one way counts for that way, how much of the next that comes does, and how fast that grows. What runs
    /// the other way counts for nothing.
    fn counts(&self, on: f64) -> (f64, f64, f64) {
        let edge = EDGE * self.room;
        if on <= 0.0 {
            (0.0, 0.0, 0.0)
        } else if on < edge {
            (on * on / (2.0 * edge), on / edge, edge.recip())
        } else {
            (on - 0.5 * edge, 1.0, 0.0)
        }
    }
}
/// Borders that have a run in common, and all the runs over them. Their flows are solved together.
struct Knot {
    runs: Vec<usize>,
    borders: Vec<usize>,
}
/// What the squared pressures at the two ends of run `of` do to the flow in run `on`, where a full border ties the two.
struct Tie {
    on: usize,
    of: usize,
    a: f64,
    b: f64,
}
/// A round's straight lines: each run's flow at no pressure, how the squared pressures at its own ends move it, and how others' do.
struct Straight {
    still: Vec<f64>,
    across: Vec<(f64, f64)>,
    ties: Vec<Tie>,
}
impl Straight {
    /// The flow in every run at these numbers.
    fn flows(&self, runs: &[Run], x: &[f64]) -> Vec<f64> {
        let mut q: Vec<f64> = runs.iter().zip(&self.still).zip(&self.across).map(|((r, still), (a, b))| still + a * x[r.a] + b * x[r.b]).collect();
        for t in &self.ties {
            q[t.on] += t.a * x[runs[t.of].a] + t.b * x[runs[t.of].b];
        }
        q
    }
}

/// The places that the equations join, in the order they are solved in.
struct Shape {
    order: SymbolicLdlt,
    filled: Filled,
    rows: Vec<usize>,
    cols: Vec<usize>,
    diagonal: Vec<usize>,
    beside: Vec<(usize, usize)>,
}
/// The places that each place meets in the equations, itself among them, in order. A run joins its two ends, and runs that share a border
/// join all of theirs.
fn meets(n: usize, runs: &[Run], knots: &[Knot]) -> Vec<Vec<usize>> {
    let mut near: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    for r in runs {
        near[r.a].push(r.b);
        near[r.b].push(r.a);
    }
    for knot in knots.iter().filter(|k| k.runs.len() > 1) {
        let ends: Vec<usize> = knot.runs.iter().flat_map(|&i| [runs[i].a, runs[i].b]).collect();
        for &i in &ends {
            near[i].extend_from_slice(&ends);
        }
    }
    for row in &mut near {
        row.sort_unstable();
        row.dedup();
    }
    near
}

impl Shape {
    fn new(n: usize, runs: &[Run], knots: &[Knot]) -> Result<Shape, Refused> {
        let near = meets(n, runs, knots);
        let (mut rows, mut cols) = (vec![0], Vec::new());
        for row in &near {
            cols.extend_from_slice(row);
            rows.push(cols.len());
        }
        let diagonal = (0..n).map(|i| find(&rows, &cols, i, i)).collect();
        let beside = runs.iter().map(|r| (find(&rows, &cols, r.a, r.b), find(&rows, &cols, r.b, r.a))).collect();
        let pattern = Csr::from_parts(n, n, rows.clone(), cols.clone(), vec![1.0; cols.len()]);
        let order = SymbolicLdlt::analyze(&pattern, DirectOrdering::Amd).map_err(|e| format!("the network can't be ordered: {e:?}"))?;
        let filled = Filled::new(order.permutation(), runs, &near);
        Ok(Shape { order, filled, rows, cols, diagonal, beside })
    }
}

/// Where row `i` keeps column `j`.
fn find(rows: &[usize], cols: &[usize], i: usize, j: usize) -> usize {
    rows[i] + cols[rows[i]..rows[i + 1]].partition_point(|&c| c < j)
}

/// What a step came to that is taken again: what each run's stations added, the pressures and the flows.
struct Tried {
    adds: Vec<f64>,
    pressure: Vec<f64>,
    flow: Vec<f64>,
}

pub struct Net {
    /// For reading only, as the runs are: `drags` is worked out from both when the network is made.
    pub gas: Gas,
    pub runs: Vec<Run>,
    /// The friction of each run, which every round asks for.
    drags: Vec<Drag>,
    pub height: Vec<f64>,
    pub put: Vec<f64>,
    pub station: Vec<bool>,
    /// Listed shaft power of the stations at each place, W. Zero where no figure is given.
    pub listed: Vec<f64>,
    /// The most that each place may hold, Pa: [`TOP`], or what is published for its line.
    pub top: Vec<f64>,
    /// The most that wells, stations and regulators fill each place to, Pa, where that is less than it may hold: gas that stands still weighs on the
    /// low ground beyond it, which has to stay within its own limit. Without bound where nothing is said.
    pub brim: Vec<f64>,
    /// The squared pressure that the stations into each place hold it at.
    aim: Vec<f64>,
    /// Squared pressure that works on each run's gas toward b besides what balances the network, Pa². Gas goes where
    /// contracts and compressors send it, and not only where it's easiest; `scripts/national/fit.py` finds how much of
    /// that the reported flows between states call for.
    pub drive: Vec<f64>,
    fit: Vec<Fit>,
    /// Flow in each run, standard m³/s from a to b.
    pub flow: Vec<f64>,
    /// The flows it was opened with. [`Net::reset`] solves from these again, so that it ends exactly where it began.
    pub began: Vec<f64>,
    /// Pressure at each place, Pa.
    pub pressure: Vec<f64>,
    /// How much of what each place wants to put in or take out it got over the last step, 0 to 1.
    pub served: Vec<f64>,
    /// Multiplies every delivery; 1.3 is a cold day.
    pub need: f64,
    /// Room at each place, half of every run that ends there: standard m³ for each Pa. [`Net::stored`] says at what pressure.
    hold: Vec<f64>,
    potential: Vec<f64>,
    pub borders: Vec<Border>,
    knots: Vec<Knot>,
    /// What each border is held to: its room, or what it carries in the base state where that has no other way.
    bound: Vec<f64>,
    /// The borders that some of their lines cross against the rest at rest. Until there is a rest to go by, all of them.
    weaves: Vec<bool>,
    /// Where on its curve, [`Net::curve`], the balance has each border, m³/s.
    stands: Vec<f64>,
    shape: Shape,
    pub supposed: usize,
}

impl Fit {
    /// Whether there are stations here, that add to the pressure. A regulator alone takes from it.
    fn lifts(&self) -> bool {
        self.boost * self.way > 0.0
    }

    /// What the stations leave of their squared delivery pressure `p`² on the side they draw from, as a share of it, and what
    /// that leaves of the pressure itself before the last of them. No share where they would leave less than they can. Before
    /// a regulator there is more, and the share is over 1.
    fn before(&self, p: f64) -> (Option<f64>, f64) {
        let left = 1.0 - self.way * self.now / (p * p);
        // A little under what the highest ratio at each would leave. Most runs have one station or none, and a root for one is quicker.
        let one = self.count == 1.0;
        let least = 0.9 * if one { self.lift.powi(-2) } else { self.lift.recip().powf(2.0 * self.count) };
        let share = left.max(least);
        ((left > least).then_some(left), if one { share.sqrt() } else { share.powf(0.5 / self.count) })
    }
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
        Net::bounded(gas, runs, height, put, station, Vec::new())
    }

    /// A network where some borders have only so much room.
    pub fn bounded(gas: Gas, runs: Vec<Run>, height: Vec<f64>, put: Vec<f64>, station: Vec<bool>, borders: Vec<Border>) -> Result<Net, Refused> {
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
        let mut knots: Vec<Knot> = Vec::new();
        for (g, border) in borders.iter().enumerate() {
            let mut mine: Vec<usize> = border.runs.iter().map(|r| r.0).collect();
            mine.sort_unstable();
            let twice = mine.windows(2).any(|w| w[0] == w[1]);
            if mine.is_empty() || twice || border.runs.iter().any(|&(i, way)| i >= runs.len() || way.abs() != 1.0) {
                return Err(format!("border {g} has no usable list of runs"));
            }
            if !border.room.is_finite() || border.room <= 0.0 {
                return Err(format!("border {g} has no room"));
            }
            let (near, mut rest): (Vec<Knot>, Vec<Knot>) = knots.into_iter().partition(|k| k.runs.iter().any(|i| mine.contains(i)));
            let mut knot = Knot { runs: mine, borders: vec![g] };
            for k in near {
                knot.runs.extend(k.runs);
                knot.borders.extend(k.borders);
            }
            knot.runs.sort_unstable();
            knot.runs.dedup();
            rest.push(knot);
            knots = rest;
        }
        let shape = Shape::new(n, &runs, &knots)?;
        let mut hold = vec![0.0; n];
        for r in &runs {
            let half = r.volume / (gas.zrt * gas.rho) / 2.0;
            hold[r.a] += half;
            hold[r.b] += half;
        }
        Ok(Net {
            drive: vec![0.0; runs.len()],
            fit: vec![Fit::default(); runs.len()],
            flow: vec![0.0; runs.len()],
            began: vec![0.0; runs.len()],
            pressure: vec![TOP; n],
            served: vec![1.0; n],
            potential: vec![0.0; n],
            need: 1.0,
            supposed: 0,
            listed: vec![0.0; n],
            top: vec![TOP; n],
            brim: vec![f64::INFINITY; n],
            aim: vec![TOP * TOP; n],
            gas,
            drags: runs.iter().map(|r| r.drag(&gas)).collect(),
            runs,
            height,
            put,
            station,
            hold,
            bound: borders.iter().map(|b| b.room).collect(),
            weaves: vec![true; borders.len()],
            stands: Vec::new(),
            borders,
            knots,
            shape,
        })
    }

    /// All the gas entering the network, or leaving it if that is more, standard m³/s: the larger, so that a network cut off from
    /// its supply still has a measure. Never under a litre a second, for where nothing moves there is only rounding to measure.
    #[must_use]
    pub fn throughput(&self) -> f64 {
        let (come, go) = self.put.iter().fold((0.0, 0.0), |(come, go), v| (come + v.max(0.0), go - v.min(0.0)));
        f64::max(come, go).max(1e-3)
    }

    /// What the lines over border `g` carry between them at these flows, forward or, below nothing, back.
    #[must_use]
    pub fn over(&self, g: usize, q: &[f64]) -> f64 {
        self.borders[g].runs.iter().map(|&(i, way)| way * q[i]).sum()
    }

    /// The borders whose lines carry more than they have room for, for want of another way, and by how much, standard m³/s.
    #[must_use]
    pub fn past(&self) -> Vec<(usize, f64)> {
        (0..self.borders.len())
            .map(|g| (g, self.over(g, &self.flow).abs() - self.borders[g].room))
            .filter(|&(g, by)| by > SOFT * self.borders[g].room)
            .collect()
    }

    /// The head that border `g` takes off each line over it at these flows, signed forward, and how fast that rises with what they carry.
    fn push(&self, g: usize, q: &[f64]) -> (f64, f64) {
        self.curve(g, self.over(g, q))
    }

    /// What counts toward the room of border `g` at these flows, standard m³/s, signed forward: the net of what its lines carry if they
    /// weave over it, and otherwise all that goes one way, whichever is more, as what runs back makes no room.
    fn counted(&self, g: usize, q: &[f64]) -> f64 {
        if self.weaves[g] {
            return self.over(g, q);
        }
        let border = &self.borders[g];
        let goes = |turn: f64| border.runs.iter().map(|&(i, way)| border.counts(turn * way * q[i]).0).sum::<f64>();
        let (on, back) = (goes(1.0), goes(-1.0));
        if on >= back { on } else { -back }
    }

    /// The same for every border.
    fn carried(&self, q: &[f64]) -> Vec<f64> {
        (0..self.borders.len()).map(|g| self.counted(g, q)).collect()
    }

    /// How much of the head `push` that border `g` takes off its lines comes off one that carries `q`, where `way` is its way forward, and how
    /// fast that grows with what it carries. All of it, but for a line that a border would turn round.
    fn part(&self, g: usize, way: f64, push: f64, q: f64) -> (f64, f64) {
        if self.weaves[g] {
            return (1.0, 0.0);
        }
        let (_, part, bend) = self.borders[g].counts(way * q * push.signum());
        (part, bend)
    }

    /// The head that full borders take off each run at flows `q`, where each border `stands` on its curve.
    fn takes(&self, stands: &[f64], q: &[f64]) -> Vec<f64> {
        let mut takes = vec![0.0; self.runs.len()];
        for (g, border) in self.borders.iter().enumerate() {
            let (push, _) = self.curve(g, stands[g]);
            for &(i, way) in &border.runs {
                takes[i] += way * push * self.part(g, way, push, q[i]).0;
            }
        }
        takes
    }

    /// How fast that rises with a run's own flow, for the few that a full border holds all but still, by run.
    fn bends(&self, stands: &[f64], q: &[f64]) -> BTreeMap<usize, f64> {
        let mut bends = BTreeMap::new();
        for (g, border) in self.borders.iter().enumerate() {
            let (push, _) = self.curve(g, stands[g]);
            for &(i, way) in &border.runs {
                let (_, bend) = self.part(g, way, push, q[i]);
                if push != 0.0 && bend > 0.0 {
                    *bends.entry(i).or_insert(0.0) += push.abs() * bend;
                }
            }
        }
        bends
    }

    /// What each line over each border carries, border by border.
    fn lines(&self, q: &[f64]) -> Vec<f64> {
        self.borders.iter().flat_map(|b| &b.runs).map(|&(i, _)| q[i]).collect()
    }

    /// Stops a flow over a full border on its way to `q`, from what its [`Net::lines`] carried `was`, where it would turn round, or where the
    /// border would begin to hold it. A straight line from one side of there says nothing of the other.
    fn pause(&self, stands: &[f64], was: &[f64], q: &mut [f64]) {
        let mut was = was.iter();
        for (g, border) in self.borders.iter().enumerate() {
            let (push, _) = self.curve(g, stands[g]);
            let edge = EDGE * border.room;
            for (&(i, way), was) in border.runs.iter().zip(&mut was) {
                let way = way * push.signum();
                let (from, to) = (way * was, way * q[i]);
                if push != 0.0 && !self.weaves[g] && ((from >= edge && to < 0.0) || (from <= 0.0 && to > edge)) {
                    q[i] = way * 0.5 * edge;
                }
            }
        }
    }

    /// The same where its lines carry `over` between them. Nothing until they are nearly full.
    fn curve(&self, g: usize, over: f64) -> (f64, f64) {
        let most = self.bound[g];
        let (past, soft, stiff) = (over.abs() - most, SOFT * most, TOP * TOP / (SLACK * most));
        if past <= -soft {
            return (0.0, 0.0);
        }
        let (by, rate) = if past < soft { (stiff * (past + soft).powi(2) / (4.0 * soft), stiff * (past + soft) / (2.0 * soft)) } else { (stiff * past, stiff) };
        let levels = (-by / PUSH).exp(); // it levels off, and its rate never quite ends, so that no round loses sight of it
        ((PUSH * (1.0 - levels)).copysign(over), rate * levels)
    }

    /// Where every border goes on its curve from where it `stands`, once a round has its lines carry `carried`, and how far that is from
    /// either, as a share of its room.
    fn moves(&self, stands: &[f64], carried: &[f64]) -> (Vec<f64>, f64) {
        let next: Vec<f64> = (0..stands.len()).map(|g| self.goes(g, stands[g], carried[g])).collect();
        let far = next.iter().zip(stands).zip(carried).zip(&self.bound).map(|(((next, was), over), most)| (next - over).abs().max((next - was).abs()) / most);
        let most = far.fold(0.0, f64::max);
        (next, most)
    }

    /// Where border `g` goes on its curve from `at`, once a round that took the curve for a straight line there has its lines carry `over`. The
    /// curve is so steep that what a round makes of the push is a far better guide than what it makes of the flow.
    fn goes(&self, g: usize, at: f64, over: f64) -> f64 {
        let (most, way) = (self.bound[g], at.signum());
        let (soft, stiff) = (SOFT * most, TOP * TOP / (SLACK * most));
        let (push, rate) = self.curve(g, at);
        if push == 0.0 || over * way <= 0.0 {
            // It starts to push from the middle of the bend, and the next round finds how hard.
            return if over.abs() > most { most.copysign(over) } else { over };
        }
        let line = way * (push + rate * (over - at));
        if line <= 0.0 {
            return way * over.abs().min(most - soft);
        }
        if line >= 0.9 * PUSH {
            return over;
        }
        let by = -PUSH * (1.0 - line / PUSH).ln();
        way * (most + if by < stiff * soft { 2.0 * (soft * by / stiff).sqrt() - soft } else { by / stiff })
    }

    /// Each run's flow as a straight line in the squared pressures, from what it is at `q`. `gives` is the flow that a run gives for each
    /// unit of head, `spare` the head that it has left at `q`, and `feels` what each unit of squared pressure at its ends adds to
    /// that. Over a full border, a flow depends on the ends of all the lines there. `stands` is where each border is on its curve.
    fn straight(&self, q: &[f64], gives: &[f64], spare: &[f64], feels: &[(f64, f64)], stands: &[f64]) -> Straight {
        let mut still: Vec<f64> = q.iter().zip(gives).zip(spare).map(|((q, w), s)| if *w > 0.0 { q + s * w } else { 0.0 }).collect();
        let mut across: Vec<(f64, f64)> = gives.iter().zip(feels).map(|(w, (a, b))| (w * a, w * b)).collect();
        let mut ties = Vec::new();
        let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f64>();
        for knot in &self.knots {
            let pushes = |&g: &usize| {
                let (push, rate) = self.curve(g, stands[g]);
                (push != 0.0).then(|| (g, push, push + rate * (self.counted(g, q) - stands[g]), rate))
            };
            let full: Vec<(usize, f64, f64, f64)> = knot.borders.iter().filter_map(pushes).collect();
            let open: Vec<usize> = knot.runs.iter().copied().filter(|&i| gives[i] > 0.0).collect();
            let n = open.len();
            if full.is_empty() || n == 0 {
                continue;
            }
            // How each line's flow answers a unit of head on each of the others: with none full only its own. Each full border takes away
            // what would come over it (Sherman and Morrison).
            let mut answer = vec![0.0; n * n];
            // Which way each line goes over a full border, as far as that takes head off it, and how much stiffer it is for being held there.
            let on = |g: usize, push: f64, i: usize| {
                self.borders[g].runs.iter().find(|r| r.0 == i).map_or((0.0, 0.0), |&(_, way)| {
                    let (part, bend) = self.part(g, way, push, q[i]);
                    (way * part, push.abs() * bend)
                })
            };
            for (x, &i) in open.iter().enumerate() {
                let held: f64 = full.iter().map(|&(g, was, ..)| on(g, was, i).1).sum();
                answer[x * n + x] = gives[i] / (1.0 + gives[i] * held);
            }
            let mut head: Vec<f64> = open.iter().map(|&i| spare[i]).collect();
            for (g, was, push, rate) in full {
                let way: Vec<f64> = open.iter().map(|&i| on(g, was, i).0).collect();
                let told: Vec<f64> = answer.chunks(n).map(|row| dot(row, &way)).collect();
                let under = rate.recip() + dot(&told, &way);
                for (head, way) in head.iter_mut().zip(&way) {
                    *head -= way * push;
                }
                for (row, from) in answer.chunks_mut(n).zip(&told) {
                    for (answer, by) in row.iter_mut().zip(&told) {
                        *answer -= from * by / under;
                    }
                }
            }
            for (x, &on) in open.iter().enumerate() {
                let row = &answer[x * n..(x + 1) * n];
                still[on] = q[on] + dot(row, &head);
                across[on] = (row[x] * feels[on].0, row[x] * feels[on].1);
                ties.extend(open.iter().zip(row).filter(|(of, _)| **of != on).map(|(&of, by)| Tie { on, of, a: by * feels[of].0, b: by * feels[of].1 }));
            }
        }
        Straight { still, across, ties }
    }

    /// Solves for one number a place, given each run's conductance and an extra term on the diagonal. The flow in a run is what
    /// `straight` makes of the numbers, which here depends on nothing but their differences.
    fn solve(&self, straight: &Straight, extra: &[f64], right: &[f64]) -> Result<Vec<f64>, Refused> {
        let Shape { order, rows, cols, diagonal, beside, .. } = &self.shape;
        let mut values = vec![0.0; cols.len()];
        for ((r, &(w, _)), &(ab, ba)) in self.runs.iter().zip(&straight.across).zip(beside) {
            values[diagonal[r.a]] += w;
            values[diagonal[r.b]] += w;
            values[ab] -= w;
            values[ba] -= w;
        }
        for t in &straight.ties {
            let (on, of) = (&self.runs[t.on], &self.runs[t.of]);
            for (end, v) in [(of.a, t.a), (of.b, t.b)] {
                values[find(rows, cols, on.a, end)] += v;
                values[find(rows, cols, on.b, end)] -= v;
            }
        }
        for (&at, &v) in diagonal.iter().zip(extra) {
            values[at] += v;
        }
        // Scaled to a unit diagonal: conductances span fifteen orders of magnitude, and the factorization judges its
        // pivots against the largest entry.
        let scale: Vec<f64> = diagonal.iter().map(|&at| if values[at] > 0.0 { values[at].sqrt().recip() } else { 1.0 }).collect();
        for i in 0..rows.len() - 1 {
            for at in rows[i]..rows[i + 1] {
                values[at] *= scale[i] * scale[cols[at]];
            }
        }
        let matrix = Csr::from_parts(scale.len(), scale.len(), rows.clone(), cols.clone(), values);
        let factor = order.factor(&matrix, &LdltOptions::default()).map_err(|e| format!("the network can't be solved: {e:?}"))?;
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

    /// How much of the way from flows `q` to flows `to` spends the least, where a border on the way is full. `falls` is how fast the work
    /// falls at the start of it. The work is convex, so past the least it rises.
    fn along(&self, q: &[f64], to: &[f64], falls: f64) -> f64 {
        let slope = |t: f64| -> f64 {
            let at: Vec<f64> = q.iter().zip(to).map(|(q, to)| q + t * (to - q)).collect();
            let open = (0..q.len()).filter(|&i| !self.fit[i].shut);
            let lines: f64 = open.map(|i| (to[i] - q[i]) * (self.drags[i].head(at[i]).0 - self.drive[i])).sum();
            lines + (0..self.borders.len()).map(|g| self.push(g, &at).0 * (self.over(g, to) - self.over(g, q))).sum::<f64>()
        };
        if falls <= 0.0 {
            return 1.0; // the last digits of the answer no longer say which way is down
        }
        let (mut low, mut high) = ((0.0, -falls), (1.0, slope(1.0)));
        let near = |v: f64| v.abs() <= 0.1 * falls;
        for _ in 0..5 {
            if near(high.1) || high.0 >= 16.0 {
                return high.0;
            }
            if high.1 > 0.0 {
                break;
            }
            (low, high) = (high, (2.0 * high.0, slope(2.0 * high.0)));
        }
        for _ in 0..12 {
            // Where a straight line between the two would cross, but well inside, for one end may be far steeper than the other.
            let share = (low.1 / (low.1 - high.1)).clamp(0.1, 0.9);
            let t = low.0 + share * (high.0 - low.0);
            let here = (t, slope(t));
            if near(here.1) {
                return t;
            }
            if here.1 < 0.0 {
                low = here;
            } else {
                high = here;
            }
        }
        if low.0 > 0.0 { low.0 } else { high.0 }
    }

    /// The flow that balances every place at the least work against friction beyond what `drive` gives, ignoring heights,
    /// stations and valves, with no more over any border than it has room for, unless the gas has no other way.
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
        self.bound = self.borders.iter().map(|b| b.room).collect();
        self.weaves.fill(true);
        let every: Vec<usize> = (0..self.borders.len()).collect();
        // A network that was balanced before goes on from there. For a new one, no push is guessed from flows that may be far off.
        let mut stands = if self.stands.is_empty() {
            self.carried(&q).iter().zip(&self.bound).map(|(v, most)| v.clamp(-most, *most)).collect()
        } else {
            self.stands.clone()
        };
        let mut asked = vec![0.0; q.len()]; // how far the last round wanted each run's flow to move
        let mut asks = 1.0; // and all of them together, as a share of all that flows
        for round in 1..=80 {
            let down = round > STRAIGHT && !every.is_empty();
            if down {
                stands = self.carried(&q);
            }
            let mut w = vec![0.0; q.len()];
            let mut spare = vec![0.0; q.len()];
            let mut right = put.clone();
            for i in 0..q.len() {
                if self.fit[i].shut {
                    continue;
                }
                let (h, mut slope) = self.drags[i].head(q[i]);
                if down && 0.5 * asked[i] > q[i].abs() {
                    // Next to no flow has next to no friction to hold it back, and would be sent far past where it belongs.
                    slope = self.drags[i].head(0.5 * asked[i]).1;
                }
                (w[i], spare[i]) = (1.0 / slope, self.drive[i] - h);
            }
            let straight = self.straight(&q, &w, &spare, &vec![(1.0, -1.0); q.len()], &stands);
            for (r, still) in self.runs.iter().zip(&straight.still) {
                right[r.a] -= still;
                right[r.b] += still;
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
            self.potential = if round == 1 {
                self.solve(&straight, &extra, &right)?
            } else {
                self.shape.filled.solve(&self.runs, &straight, &vec![(1.0, 1.0); q.len()], &extra, &right)?
            };
            let new = straight.flows(&self.runs, &self.potential);
            let carried = self.carried(&new);
            let by = if down && asks > 1e-6 {
                let lines: f64 = (0..q.len()).map(|i| (new[i] - q[i]) * spare[i]).sum();
                let borders: f64 = every.iter().map(|&g| self.push(g, &q).0 * (carried[g] - stands[g])).sum();
                self.along(&q, &new, lines - borders)
            } else {
                1.0
            };
            let pushes = every.iter().any(|&g| self.curve(g, stands[g]).0 != 0.0);
            // The flows can be right before the push that they need is.
            let (next, moves) = self.moves(&stands, &carried);
            stands = next;
            let (mut change, mut total) = (0.0, 0.0);
            for ((q, new), asked) in q.iter_mut().zip(new).zip(&mut asked) {
                *asked = (new - *q).abs();
                change += *asked;
                total += new.abs();
                *q = if by == 1.0 { new } else { *q + by * (new - *q) };
            }
            asks = change / total.max(1e-30);
            report.rounds = round;
            // A full border is so stiff that rounding alone moves the flows by more than it does elsewhere.
            let enough = if pushes { 1e-7 } else { 1e-8 };
            if asks <= enough && (down || moves < PLACED) {
                break;
            }
            if round == 80 && asks > 1e-5 {
                return Err(format!("the flows hadn't settled after {round} rounds"));
            }
        }
        self.stands = stands;
        report.imbalance = self.accounted(&q, &put, scale)?;
        // What rests stays at rest, so where the gas had no other way a border is held to what it carries now.
        self.bound = (0..self.borders.len()).map(|g| self.borders[g].room.max(self.over(g, &q).abs() * (1.0 + 1e-9) / (1.0 - SOFT))).collect();
        for (border, weaves) in self.borders.iter().zip(&mut self.weaves) {
            let goes = |turn: f64| border.runs.iter().map(|&(i, way)| (turn * way * q[i]).max(0.0)).sum::<f64>();
            *weaves = goes(1.0).min(goes(-1.0)) > EDGE * border.room;
        }
        self.flow = q;
        Ok(report)
    }

    /// The largest gap at any place as a share of `scale`, all the gas moving. More than [`LOST`] is refused.
    fn accounted(&self, q: &[f64], put: &[f64], scale: f64) -> Result<f64, Refused> {
        let lost = self.gap(q, put) / scale;
        if lost > LOST { Err(format!("the solve lost track of {:.2}% of the gas", lost * 100.0)) } else { Ok(lost) }
    }

    /// The largest gap at any place between flows and what is put in.
    fn gap(&self, q: &[f64], put: &[f64]) -> f64 {
        worst(&self.short(q, put, None))
    }

    /// How far flows `q` and pressures `p` are from the law of every run, and from every place keeping its gas, when each place is `short` of
    /// so much and its store `grows` so fast with its squared pressure: what putting the worst of them right by itself would take, as
    /// a share of all the gas moving or of [`TOP`]. `does` is what each run's stations do there, and `laws` what its law is.
    fn astray(&self, p: &[f64], q: &[f64], (does, laws): (&[(f64, f64, f64)], &[(f64, f64)]), short: &[f64], grows: &[f64], dt: f64) -> f64 {
        let (scale, stands) = (self.throughput(), self.carried(q));
        let (takes, bends) = (self.takes(&stands, q), self.bends(&stands, q));
        let mut bends = bends.into_iter().peekable();
        let (mut off, mut eases) = (vec![0.0; q.len()], vec![0.0; p.len()]);
        for (i, r) in self.runs.iter().enumerate().filter(|(i, _)| !self.fit[*i].shut) {
            let (f, (add, _, falls), (h, slope)) = (&self.fit[i], does[i], laws[i]);
            while bends.next_if(|b| b.0 < i).is_some() {}
            let gives = 1.0 / (slope + falls + bends.next_if(|b| b.0 == i).map_or(0.0, |b| b.1));
            off[i] = (p[r.a].powi(2) * (1.0 - f.tilt) - p[r.b].powi(2) * (1.0 + f.tilt) + f.way * add - takes[i] - h) * gives / scale;
            eases[r.a] += gives;
            eases[r.b] += gives;
        }
        let rises = (0..p.len()).map(|i| {
            let bend = -self.wants(i) * self.share(i, p[i]).1 * 0.5 / p[i];
            short[i] / (eases[i] + grows[i] / dt + bend) / (2.0 * p[i] * TOP)
        });
        worst(&off).max(worst(&rises.collect::<Vec<f64>>()))
    }

    /// What each place is short of: what is put in, less what flows on and what the place stores.
    fn short(&self, q: &[f64], put: &[f64], stored: Option<&[f64]>) -> Vec<f64> {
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
        left
    }

    /// Every place once, each after the places its gas comes from. Where gas is driven round in a circle there is no such
    /// order, and the circle is entered at its place of highest potential.
    fn downstream(&self, into: &[Vec<usize>]) -> Vec<usize> {
        let n = into.len();
        let mut from: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut waiting: Vec<usize> = into.iter().map(Vec::len).collect();
        for (i, runs) in into.iter().enumerate() {
            for &x in runs {
                let r = &self.runs[x];
                from[if r.a == i { r.b } else { r.a }].push(i);
            }
        }
        let mut high: Vec<usize> = (0..n).collect();
        high.sort_by(|&i, &j| self.potential[j].total_cmp(&self.potential[i]).then(i.cmp(&j)));
        let mut spare = high.iter().copied();
        let mut order: Vec<usize> = high.iter().copied().filter(|&i| waiting[i] == 0).collect();
        let mut done = vec![false; n];
        for &i in &order {
            done[i] = true;
        }
        let mut next = 0;
        while next < n {
            if next == order.len() {
                let i = spare.find(|&i| !done[i]).expect("a place is left while the order is short");
                done[i] = true;
                order.push(i);
            }
            for &j in &from[order[next]] {
                waiting[j] -= 1;
                if waiting[j] == 0 && !done[j] {
                    done[j] = true;
                    order.push(j);
                }
            }
            next += 1;
        }
        order
    }

    /// Sets the pressures that go with the balanced flow, and the stations and valves that make them.
    pub fn pressurise(&mut self) -> Result<(), Refused> {
        let n = self.height.len();
        let (tiny, still) = (1e-9 * self.throughput(), STILL * self.throughput());
        let mut into: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, r) in self.runs.iter().enumerate() {
            if self.flow[i].abs() > tiny && !self.fit[i].shut {
                into[if self.flow[i] > 0.0 { r.b } else { r.a }].push(i);
            }
        }
        let order = self.downstream(&into);
        let mut turn = vec![0; n];
        for (k, &i) in order.iter().enumerate() {
            turn[i] = k;
        }
        // The largest stream into each place sets its pressure; the others are brought to it.
        let mains: Vec<Option<usize>> = into.iter().map(|runs| self.main(runs)).collect();
        let round = self.round(&mains);
        let ahead = self.ahead(&order, &into, &round);
        let mut square: Vec<f64> = (0..n).map(|i| self.fills(i).powi(2)).collect();
        self.aim.clone_from(&square);
        let mut stands = Vec::new(); // where there is a station, listed or supposed
        let arrives = |net: &Net, square: &[f64], i: usize| {
            let r = &net.runs[i];
            let (up, down) = if net.flow[i] > 0.0 { (r.a, r.b) } else { (r.b, r.a) };
            // Exact for gas at rest: (1 − tanh x) / (1 + tanh x) is e^−2x, the barometric law in squared pressure.
            let half = (GRAVITY * (net.height[down] - net.height[up]) / net.gas.zrt).tanh();
            (square[up] * (1.0 - half) - net.drags[i].head(net.flow[i]).0.abs()) / (1.0 + half)
        };
        // Gas that comes round to where it was meets places whose own pressure isn't worked out yet. So all of it is gone over again from
        // the pressures just found, until none of them moves.
        for pass in 0..2 * AROUND {
            let was = square.clone();
            self.supposed = 0;
            stands.clone_from(&self.station);
            for &i in &order {
                let Some(main) = mains[i] else { continue };
                let late = |x: usize| turn[self.runs[x].a + self.runs[x].b - i] > turn[i];
                if pass >= AROUND && late(main) {
                    self.aim[i] = square[i];
                    continue;
                }
                let most = self.top[i].powi(2);
                let full = self.fills(i).powi(2);
                let wanted = if ahead[i].1 { ahead[i].0 } else { full };
                let r = &self.runs[main];
                let p = arrives(self, &square, main).min(if self.top[r.a + r.b - i] > self.top[i] { full } else { most });
                self.aim[i] = full;
                square[i] = if self.station[i] {
                    let near: Vec<usize> = into[i].iter().copied().filter(|&x| pass < AROUND || !late(x)).collect();
                    let (at, aim) = self.reach(i, &near, (main, p), &square, ahead[i]).unwrap_or_else(|| {
                        self.supposed += 1;
                        (wanted, wanted)
                    });
                    self.aim[i] = aim; // the most would have the side streams push on past what the main one can follow
                    at
                } else if round[i] || p < most / RATIO.powi(2) {
                    self.supposed += 1;
                    stands[i] = true;
                    self.aim[i] = wanted;
                    wanted
                } else {
                    p
                };
                let (lifted, along): (Vec<usize>, Vec<usize>) = into[i].iter().partition(|&&x| self.top[self.runs[x].a + self.runs[x].b - i] < self.top[i]);
                if stands[i] && !lifted.is_empty() {
                    let close = along.iter().map(|&x| arrives(self, &square, x)).filter(|&v| v < square[i] && v > square[i] * (1.0 - CLOSE));
                    if let Some(v) = close.min_by(f64::total_cmp) {
                        (square[i], self.aim[i]) = (v, v);
                    }
                }
            }
            if square.iter().zip(&was).all(|(now, was)| (now - was).abs() <= 1e-9 * was) {
                break;
            }
        }
        for i in 0..self.runs.len() {
            let r = self.runs[i];
            let shut = self.fit[i].shut;
            let tilt = (GRAVITY * (self.height[r.b] - self.height[r.a]) / self.gas.zrt).tanh();
            let both = square[r.a] + square[r.b];
            let (h, slope) = self.drags[i].head(self.flow[i]);
            let along = if self.flow[i] < 0.0 { -1.0 } else { 1.0 };
            let (from, to) = if along > 0.0 { (r.a, r.b) } else { (r.b, r.a) };
            let (up, down) = (square[from], square[to]);
            // Friction and climb on the way down, and what must be added for the two pressures and the flow to agree.
            let fall = (h + tilt * both) * along;
            let rest = down - up + fall;
            let regulates = self.top[to] < self.top[from];
            let mut fit = Fit { tilt, shut, lift: self.lift(from, to), regulates, gain: GAIN, ..Fit::default() };
            if regulates {
                (fit.way, fit.count) = (along, 1.0);
            }
            let apart = self.top[to] != self.top[from];
            if apart || (self.station[to] && into[to].len() > 1) {
                let area = std::f64::consts::PI / 4.0 * r.bore * r.bore * r.pipes;
                let full = BRISK * area * self.top[to].min(self.top[from]) / (self.gas.zrt * self.gas.rho);
                let most = self.top[to].powi(2);
                let sag = if apart { SAG } else { SHARING } * most / full;
                (fit.sag, fit.usual) = (if apart { sag } else { (sag - slope).max(0.0).min(RISES * most / self.flow[i].abs()) }, self.flow[i].abs());
                fit.tight = if apart { TIGHT / r.k } else { 0.0 };
            }
            if self.flow[i].abs() <= still {
                fit.valve = 1e15; // nothing moves here: a closed valve between two pressures
            } else if rest > 1e-9 * TOP * TOP {
                let s = spans(up, down, fall, fit.lift).ok_or_else(|| format!("no number of stations takes run {i}'s gas along it"))?;
                fit.way = along;
                fit.count = f64::from(s.count);
                if s.count == 1 {
                    self.supposed += usize::from(!stands[to]);
                    stands[to] = true;
                    fit.boost = rest * along;
                    fit.keep = rest / down;
                } else {
                    fit.boost = (down - up + s.left * fall) * along;
                    fit.keep = 1.0 - s.ratio.powf(-fit.count);
                    fit.valve = s.left - 1.0;
                    fit.tilt *= s.left;
                    self.supposed += s.count as usize - 1;
                }
                fit.now = fit.boost;
            } else if regulates && down >= self.fills(to).powi(2) * (1.0 - 1e-9) {
                fit.boost = rest.min(0.0) * along; // it takes off what the lower line may not hold
                fit.now = fit.boost;
            } else {
                fit.valve = (-rest / h.abs()).max(0.0);
                if self.top[to] > self.top[from] {
                    fit.way = along; // nothing runs back into a line that couldn't hold it
                }
            }
            self.fit[i] = fit;
        }
        self.pressure = square.iter().map(|v| v.sqrt()).collect();
        self.served = vec![1.0; n];
        let mut asked = vec![0.0; n];
        for i in 0..self.runs.len() {
            asked[self.outlet(i)] += self.power(i) / self.fit[i].count.max(1.0);
        }
        for i in 0..self.runs.len() {
            let (to, power) = (self.outlet(i), self.power(i));
            if self.station[to] && self.listed[to] > 0.0 && power > 0.0 && self.fit[i].count == 1.0 {
                self.fit[i].watts = power * (self.listed[to] / asked[to]).max(1.0);
            }
        }
        Ok(())
    }

    /// The largest of the streams `runs` into a place, the one that sets its pressure. Where several are as large, each would bring the
    /// gas at a pressure of its own, and rounding would say which. The one that loses the most on its way is taken, so that the others
    /// need holding back, and no station that nobody has listed.
    fn main(&self, runs: &[usize]) -> Option<usize> {
        let most = runs.iter().map(|&x| self.flow[x].abs()).fold(0.0, f64::max);
        let loses = |x: usize| self.drags[x].head(self.flow[x]).0.abs();
        let equal = runs.iter().copied().filter(|&x| self.flow[x].abs() >= most * (1.0 - EQUAL));
        equal.max_by(|&x, &y| loses(x).total_cmp(&loses(y)))
    }

    /// Gas loses pressure all the way round a loop, so where the largest streams go round one with no station on it there must be one.
    /// This is the place of each such loop that gets it, the one of highest potential. `mains` is the largest stream into each place.
    fn round(&self, mains: &[Option<usize>]) -> Vec<bool> {
        let before = |i: usize| mains[i].map(|x| self.runs[x].a + self.runs[x].b - i);
        let (mut seen, mut found) = (vec![0; mains.len()], vec![false; mains.len()]);
        for i in 0..mains.len() {
            let mut at = Some(i);
            while let Some(j) = at.filter(|&j| seen[j] == 0) {
                seen[j] = i + 1;
                at = before(j);
            }
            // Come to a place that this walk was at already, it has gone round.
            let Some(first) = at.filter(|&j| seen[j] == i + 1) else { continue };
            let on: Vec<usize> = std::iter::successors(Some(first), |&j| before(j).filter(|&k| k != first)).collect();
            if on.iter().all(|&j| !self.station[j]) {
                found[on.into_iter().fold(first, |x, j| if self.potential[j] > self.potential[x] { j } else { x })] = true;
            }
        }
        found
    }

    /// The least squared pressure at each place from which its gas goes on without another station in between, and whether a listed
    /// one lies ahead within reach. That is left no more to do than it can. On the way nothing falls below half of what it may
    /// hold. Where the gas parts, it is enough for every way it takes but those that need another station whatever is done here.
    fn ahead(&self, order: &[usize], into: &[Vec<usize>], round: &[bool]) -> Vec<(f64, bool)> {
        let n = into.len();
        let mut least: Vec<f64> = self.top.iter().map(|t| (t / RATIO).powi(2)).collect();
        let (mut listed, mut brings, mut out) = (vec![false; n], vec![0.0; n], vec![Vec::new(); n]);
        for (to, runs) in into.iter().enumerate() {
            for &x in runs {
                out[self.runs[x].a + self.runs[x].b - to].push(x);
                brings[to] += self.flow[x].abs();
            }
        }
        for _ in 0..2 * AROUND {
            let was = (least.clone(), listed.clone());
            for &i in order.iter().rev() {
                for &x in &out[i] {
                    let r = &self.runs[x];
                    let to = r.a + r.b - i;
                    let arrive = if self.station[to] || round[to] {
                        let lift = self.lift(i, to);
                        let able = if self.listed[to] > 0.0 { lift.min(ratio(&self.gas, brings[to], self.listed[to])) } else { lift };
                        (self.top[to] / able).powi(2)
                    } else {
                        least[to]
                    };
                    let half = (GRAVITY * (self.height[to] - self.height[i]) / self.gas.zrt).tanh();
                    let from = (arrive * (1.0 + half) + self.drags[x].head(self.flow[x]).0.abs()) / (1.0 - half);
                    if from <= self.fills(i).powi(2) {
                        least[i] = least[i].max(from);
                        listed[i] |= self.station[to] || listed[to];
                    }
                }
            }
            if (&least, &listed) == (&was.0, &was.1) {
                break;
            }
        }
        // A hair more, or rounding would call for a second station before the listed one.
        (0..n).map(|i| ((least[i] * (1.0 + 1e-6)).min(self.fills(i).powi(2)), listed[i])).collect()
    }

    /// The highest ratio of pressures that one station works across between two places: from the least that the first is let
    /// fall to, to the most that the second may hold.
    fn lift(&self, from: usize, to: usize) -> f64 {
        RATIO * (self.top[to] / self.top[from]).max(1.0)
    }

    /// The squared pressure at which station `i` delivers what `runs` bring it with its listed horsepower, and the one it aims for. That is the
    /// same where it has power to spare, and the most that its place may hold where it needs others in a row with it and still falls short.
    /// Where it has no power left by itself it is a hair more: were both the same, its two limits would meet right where the network starts,
    /// and rounding would say which of them a step begins on. `main` is the largest stream and the squared pressure that it comes with, and
    /// `ahead` what gets the gas on from here.
    /// What the station can do by itself comes first, and is enough if the gas gets on from it. If not, the run needs several stations in a
    /// row, and `i` is the last of them and works for itself alone. The others are only supposed, so they lift the gas no further than it
    /// needs. None if even the least that a line is let fall to asks for more than the station has: another must then stand beside it.
    fn reach(&self, i: usize, runs: &[usize], main: (usize, f64), square: &[f64], ahead: (f64, bool)) -> Option<(f64, f64)> {
        let (most, least, listed) = (self.fills(i).powi(2), self.top[i].powi(2) / RATIO.powi(2), self.listed[i]);
        let needs = |down: f64, single: bool| -> f64 {
            let each = runs.iter().map(|&x| {
                let (r, q) = (&self.runs[x], self.flow[x]);
                let along = if q < 0.0 { -1.0 } else { 1.0 };
                let from = if q < 0.0 { r.b } else { r.a };
                let up = square[from];
                let tilt = (GRAVITY * (self.height[r.b] - self.height[r.a]) / self.gas.zrt).tanh();
                let fall = (self.drags[x].head(q).0 + tilt * (up + down)) * along;
                if down - up + fall <= 1e-9 * TOP * TOP {
                    return 0.0;
                }
                let row = spans(up, down, fall, self.lift(from, i)).filter(|s| !(single && x == main.0 && s.count > 1));
                row.map_or(f64::INFINITY, |s| compression(&self.gas, q, 1.0, s.ratio.sqrt()))
            });
            each.sum()
        };
        let highest = |mut low: f64, mut high: f64, single: bool| {
            if needs(high, single) <= listed {
                return high;
            }
            for _ in 0..60 {
                let mid = 0.5 * (low + high);
                if needs(mid, single) <= listed { low = mid } else { high = mid }
            }
            low
        };
        let enough = ahead.0.max(least);
        // Its highest ratio, a hair less so that rounding calls for no second station.
        let alone = most.min(self.lift(self.runs[main.0].a + self.runs[main.0].b - i, i).powi(2) * main.1 * (1.0 - 1e-9));
        if alone >= enough && (listed <= 0.0 || needs(enough, true) <= listed) {
            let at = if listed > 0.0 { highest(enough, alone, true) } else { alone };
            return Some((at, if at < alone { (at * (1.0 + HAIR)).min(most) } else { at }));
        }
        let high = if ahead.1 { enough } else { most };
        if listed <= 0.0 || needs(high, false) <= listed {
            return Some((high, high));
        }
        (needs(least, false) <= listed).then(|| (highest(least, high, false), most))
    }

    /// The place a run's stations deliver into; b for a plain pipe.
    fn outlet(&self, i: usize) -> usize {
        if self.fit[i].way < 0.0 { self.runs[i].a } else { self.runs[i].b }
    }

    /// The driving fall a run needs for flow `q`, with its valve and check valve, and the slope.
    fn law(&self, i: usize, q: f64) -> (f64, f64) {
        let f = &self.fit[i];
        let (h, s) = self.drags[i].head(q);
        let m = (1.0 + f.valve) * if f.way * q < 0.0 { CHECK.max(f.tight) } else { 1.0 };
        (h * m, s * m)
    }

    /// The slope for run `i`'s straight line where it carries `q`, `slope` is that of its law there, and `push` is the squared pressure at
    /// work on it toward b. With next to no flow there is next to no friction, and a line from there ties the pressures at its two ends
    /// together. A place between two such runs, one with a regulator and one with a check valve, went from one neighbour's pressure to the
    /// other's and back for ever. So where a run carries less than half of what its pressures push through it, the line goes from nothing to that.
    fn steep(&self, i: usize, q: f64, slope: f64, push: f64) -> f64 {
        let f = &self.fit[i];
        let k = self.runs[i].k * (1.0 + f.valve).max(1e-3) * if f.way * push < 0.0 { CHECK.max(f.tight) } else { 1.0 };
        let flow = (push.abs() / k).sqrt();
        if q.abs() < 0.5 * flow { slope.max(k * flow) } else { slope }
    }

    /// The most that the listed horsepower of run `i`'s station can add where it delivers at squared pressure `down` and `q` goes into the
    /// run, how fast that rises with `down`, and how fast it falls with the flow. It works on the gas that goes through the station and not on
    /// what stays in the pipe before it in the step. If it worked on both, more gas into a pipe that fills could bring less out of it.
    fn able(&self, i: usize, down: f64, q: f64) -> (f64, f64, f64) {
        let (f, p) = (&self.fit[i], down.sqrt());
        let (r, falls) = ratio_while_packing(&self.gas, f.watts, f.way * q + f.stood, f.packs * p, f.lift, f.way * q);
        let (share, bend) = (1.0 - r.powi(-2), r.powi(-3));
        (share * down, share - bend * p * f.packs / (r * falls), -2.0 * bend * down / falls)
    }

    /// What the stations of run `i` add at this squared delivery pressure and flow, when they began the step adding `began`.
    /// Then how fast that rises with the squared delivery pressure, and how fast it falls with the flow. They hold their
    /// delivery pressure, up to their listed horsepower and to the highest ratio they work across. With none listed they
    /// never add more than in the base state, nor work across a higher ratio, so they can't draw on nothing. A regulator
    /// adds less than nothing: it takes off whatever would bring its place over the most that may hold. While the run is shut
    /// it goes on holding back the gas that stands before it. Between two levels of pressure both sag a little as their flow
    /// grows.
    fn work(&self, i: usize, down: f64, q: f64, began: f64) -> (f64, f64, f64) {
        let f = &self.fit[i];
        let (top, full) = (self.top[self.outlet(i)].powi(2), self.fills(self.outlet(i)).powi(2));
        let sagged = f.sag * (f.way * q - f.usual);
        if f.regulates {
            if f.shut {
                return (began.min(0.0), 0.0, 0.0);
            }
            let hold = began - sagged + f.gain * (full - down);
            if hold < 0.0 {
                return (hold, -f.gain, f.sag);
            }
        }
        if !f.lifts() || f.off || f.shut {
            return (0.0, 0.0, 0.0);
        }
        let hold = began + f.gain * (self.aim[self.outlet(i)] - down);
        let (limit, part, falls) = if f.watts > 0.0 {
            self.able(i, down, q)
        } else if f.keep * down > f.boost.abs() * (1.0 - 1e-12) {
            (f.boost.abs(), 0.0, 0.0) // squaring a root loses the last digit, and a base state should stay where it is
        } else {
            (f.keep * down, f.keep, 0.0)
        };
        if f.sag > 0.0 && f.watts == 0.0 {
            // What it holds and the most it can do sag alike, so the delivery pressure alone says which of them rules. But it never
            // works across more than its highest ratio, or it could pump on from an empty pipe.
            let (add, slope) = if hold < limit { (hold, -f.gain) } else { (limit, part) };
            let (each, most) = (f.sag / top * down, f.keep.max(1.0 - f.lift.powi(-2)));
            let add = add - sagged / top * down;
            return if add <= 0.0 {
                (0.0, 0.0, 0.0)
            } else if add > most * down {
                (most * down, most, 0.0)
            } else {
                (add, slope - sagged / top, each)
            };
        }
        // With less than its usual flow it holds a little more, but never beyond its horsepower.
        let (less, more) = (sagged.max(0.0), (-sagged).max(0.0));
        let hold = hold + more;
        if hold.min(limit) - less <= 0.0 {
            (0.0, 0.0, 0.0)
        } else if hold < limit {
            (hold - less, -f.gain, f.sag)
        } else {
            (limit - less, part, if less > 0.0 { falls + f.sag } else { falls })
        }
    }

    /// The squared delivery pressures between which run `i`'s stations hold: under the first they are at their limit, and over
    /// the second they add nothing. A regulator with no station beside it holds over the first, however high. So does one whose
    /// station holds the same pressure: the two share one straight line, and nothing turns where one hands over to the other.
    ///
    /// The first stops a place only as it rises past. So for a listed station it is worked out only where the squared pressure, which goes from
    /// `goes.0` to `goes.1`, gets there. It is nothing where the pressure was past it already or falls, and without bound where it falls short.
    fn band(&self, i: usize, q: f64, began: f64, goes: (f64, f64)) -> (f64, f64) {
        let f = &self.fit[i];
        let to = self.outlet(i);
        let sags = began - f.sag * (f.way * q - f.usual);
        if f.regulates && (f.off || !f.lifts()) {
            return ((self.fills(to).powi(2) + sags / f.gain).max(0.0), f64::INFINITY);
        }
        let aim = self.aim[to];
        let from = if f.watts > 0.0 { sags.max(began) } else { began };
        let flat = aim + (from - f.boost.abs()) / f.gain; // where one with no figure listed does its work in the base state
        let low = if f.watts > 0.0 {
            // How far what it can do at a pressure is over what it would hold there, and how fast that rises: by `gain` to `gain` + 1, as what its
            // horsepower comes to goes by that very pressure, if only a little.
            let over = |at: f64| {
                let (limit, part, _) = self.able(i, at, q);
                (f.gain * (at - aim) + limit - from, f.gain + part)
            };
            let (was, now) = goes;
            if now <= was || f.gain * (was - aim) >= from {
                0.0
            } else {
                let (by, rises) = over(was);
                if by >= 0.0 {
                    0.0
                } else if -by > (f.gain + 1.0) * (now - was) {
                    f64::INFINITY
                } else {
                    (0..2).fold(was - by / rises, |at, _| {
                        let (by, rises) = over(at);
                        at - by / rises
                    })
                }
            }
        } else if f.keep * flat >= f.boost.abs() {
            flat
        } else {
            (from + f.gain * aim) / (f.gain + f.keep)
        };
        (low, if f.regulates && aim >= self.fills(to).powi(2) { f64::INFINITY } else { aim + sags / f.gain })
    }

    /// The flow at which a listed station's horsepower gives just what it would hold at this squared delivery pressure, or the
    /// highest ratio. Without bound where it would hold nothing, or lists no figure.
    fn corner(&self, i: usize, down: f64, began: f64) -> f64 {
        let f = &self.fit[i];
        if f.watts <= 0.0 {
            return f64::INFINITY;
        }
        let part = ((began + f.gain * (self.aim[self.outlet(i)] - down)) / down).clamp(0.0, 1.0 - f.lift.powi(-2));
        if part <= 0.0 {
            return f64::INFINITY;
        }
        let r = (1.0 - part).sqrt().recip();
        // What goes through it then, and what stays in the pipe before it.
        (f.watts / compression(&self.gas, 1.0, 1.0, r) + f.packs * down.sqrt() / r - f.stood).max(0.0)
    }

    /// The same for one that sags. Under its usual flow it holds more the less comes, so its corner is looked for at the corner's own flow.
    fn sagging(&self, i: usize, down: f64, began: f64) -> f64 {
        let f = &self.fit[i];
        let last = self.corner(i, down, began);
        if f.sag <= 0.0 || last >= f.usual {
            return last;
        }
        let (mut low, mut high) = (0.0, f.usual);
        for _ in 0..50 {
            let q = 0.5 * (low + high);
            if q < self.corner(i, down, began + f.sag * (f.usual - q)) { low = q } else { high = q }
        }
        high
    }

    /// Stops each pressure on its way from `p` to `new` at the first corner beyond which its place answers more steeply: where
    /// a station there begins to hold, coming from either side, and halfway up the ramp of what the place takes or gives. A
    /// straight line drawn from one side of a corner says nothing of the other, and rounds that leap it can leap back for ever.
    ///
    /// Where a station begins to hold depends on its flow, which goes from `q` to `flows` in this round. The further of the two
    /// places counts, or the pressure would trail behind it. `late` says that the round asks for little.
    fn land(&self, p: &[f64], new: &mut [f64], (q, flows): (&[f64], &[f64]), began: &[f64], late: bool) {
        let mut reach: Vec<(f64, f64)> = vec![(f64::NEG_INFINITY, f64::INFINITY); p.len()];
        let holds = |f: &Fit| !f.shut && (f.regulates || (f.boost != 0.0 && !f.off));
        let corners: Vec<(usize, f64, f64)> = (0..q.len())
            .filter(|&i| holds(&self.fit[i]))
            .map(|i| {
                let to = self.outlet(i);
                let goes = (p[to].powi(2), new[to].powi(2));
                // The more goes through a station the less it can do, so of the two flows the greater has the higher corner. But one that sags
                // holds less with more, too.
                let f = &self.fit[i];
                let most = if f.sag > 0.0 { q[i] } else { f.way * (f.way * q[i]).max(f.way * flows[i]) };
                let (low, high) = self.band(i, most, began[i], goes);
                let low = if f.sag > 0.0 { low.max(self.band(i, flows[i], began[i], goes).0) } else { low };
                (to, low.sqrt() * (1.0 + PAST), high.sqrt() * (1.0 - PAST))
            })
            .collect();
        for &(at, low, high) in &corners {
            if p[at] < low && new[at] > low {
                reach[at].1 = reach[at].1.min(low);
            }
            if p[at] > high && new[at] < high {
                reach[at].0 = reach[at].0.max(high);
            }
        }
        if late {
            let first = reach.clone();
            for &(at, low, high) in &corners {
                if p[at] < low && new[at] > low && low < first[at].1 * (1.0 + ABREAST) {
                    reach[at].1 = reach[at].1.max(low);
                }
                if p[at] > high && new[at] < high && high > first[at].0 * (1.0 - ABREAST) {
                    reach[at].0 = reach[at].0.min(high);
                }
            }
        }
        let beyond = if late { BEYOND } else { WELL_BEYOND };
        for (i, (least, most)) in reach.into_iter().enumerate() {
            let (low, high) = self.ramp(i);
            let (rises, sinks) = (p[i] < low && new[i] > high, p[i] > high && new[i] < low);
            let half = 0.5 * (low + high);
            let (least, most) = (least * (1.0 - beyond), most * (1.0 + beyond));
            let most = if self.put[i] != 0.0 && rises { most.min(half) } else { most };
            let least = if self.put[i] != 0.0 && sinks { least.max(half) } else { least };
            // What a supply gives is a straight line between two corners, so it is enough to come in over either.
            let (first, last) = (low + EASE * (high - low), high - EASE * (high - low));
            let most = if self.put[i] > 0.0 && p[i] < first && new[i] > first { most.min(first) } else { most };
            let least = if self.put[i] > 0.0 && p[i] > high && new[i] < last { least.max(last) } else { least };
            new[i] = new[i].max(least).min(most);
        }
    }

    /// Whether the step from pressures `was` took the place after a regulator far past what it may hold.
    fn leaps(&self, was: &[f64]) -> bool {
        (0..self.fit.len()).filter(|&i| self.fit[i].regulates).any(|i| {
            let (at, top) = (self.outlet(i), self.top[self.outlet(i)]);
            self.pressure[at] > (1.0 + 2.0 * LEAPS) * top && self.pressure[at] > was[at] + LEAPS * top
        })
    }

    /// How far run `i`'s flow goes on its way from `q` to `new`, when `push` is the squared pressure at work on it toward b and
    /// its station's corner lies at `corners`, at the pressures it comes from and those it goes to.
    fn halt(&self, i: usize, q: f64, new: f64, push: f64, corners: (f64, f64)) -> f64 {
        let (f, k) = (&self.fit[i], self.runs[i].k * (1.0 + self.fit[i].valve).max(1e-3));
        let mut new = new;
        // No more runs back through a check valve than the pressures on it push through.
        let leak = 2.0 * ((-f.way * push).max(0.0) / (CHECK.max(f.tight) * k)).sqrt();
        if f.way * new < -leak {
            new = -f.way * leak;
        }
        // With next to no flow there is next to no friction, and a straight line from there would send any amount through.
        // Friction is never less than fully rough, so the pressures at its ends can't push more than this.
        let most = (2.0 * (push.abs() / k).sqrt()).max(2.0 * q.abs());
        if push * new > 0.0 && new.abs() > most {
            new = most.copysign(new);
        }
        let (from, to) = corners;
        let (was, now) = (f.way * q, f.way * new);
        // One that sags can have a corner on either side of its usual flow, and going from one to the other is no leap over either.
        let same = f.sag <= 0.0 || (from < f.usual) == (to < f.usual);
        let leaps = same && ((was < from * (1.0 - 1e-9) && now > to) || (was > from * (1.0 + 1e-9) && now < to));
        // The corner moves with the pressures. Where it has passed the flow by itself, going to it is no stop.
        let between = was.min(now) <= to && to <= was.max(now);
        if from.is_finite() && to.is_finite() && leaps && between { f.way * to } else { new }
    }

    /// Gas held at each place at pressures `p`, standard m³, and how fast it grows with the squared pressure. The half of a
    /// run before a station stands at the station's suction, and not at the pressure it delivers.
    fn stored(&self, p: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut gas: Vec<f64> = self.hold.iter().zip(p).map(|(h, p)| h * p).collect();
        let mut slope: Vec<f64> = self.hold.iter().zip(p).map(|(h, p)| 0.5 * h / p).collect();
        for (i, f) in self.fit.iter().enumerate().filter(|(_, f)| f.now != 0.0) {
            let (to, half) = (self.outlet(i), self.runs[i].volume / (self.gas.zrt * self.gas.rho) / 2.0);
            let p = p[to];
            let (left, share) = f.before(p);
            gas[to] -= half * p * (1.0 - share);
            let steep = left.map_or(1.0, |left| 1.0 + (1.0 - left - f.part) / (left * f.count));
            slope[to] += 0.5 * half / p * (share * steep - 1.0);
        }
        (gas, slope)
    }

    /// The gas in the half of run `i` before its stations at delivery pressure `p`, standard m³, when that half holds `half` at 1 Pa.
    fn upstream(&self, i: usize, half: f64, p: f64) -> f64 {
        let f = &self.fit[i];
        half * p * if f.now == 0.0 { 1.0 } else { f.before(p).1 }
    }

    /// How fast the gas in the half of run `i` before its stations grows with its flow, when what they add falls this fast with
    /// it. A station at full power adds more to less, and draws the pipe before it down to do so.
    fn swells(&self, i: usize, p: f64, falls: f64) -> f64 {
        if falls <= 0.0 {
            return 0.0; // as in nearly every run, and what stands before a station is long to work out
        }
        let (f, half) = (&self.fit[i], self.runs[i].volume / (self.gas.zrt * self.gas.rho) / 2.0);
        match f.before(p) {
            (Some(left), share) => f.way * falls * half * share / (2.0 * f.count * left * p),
            _ => 0.0,
        }
    }

    /// The pressures between which a place comes to take all it wants, or to put in nothing.
    fn ramp(&self, i: usize) -> (f64, f64) {
        let top = self.top[i];
        let less = (top / TOP).min(1.0);
        if self.put[i] < 0.0 { (NONE * less, FULL * less) } else { (self.fills(i), HELD * self.fills(i)) }
    }

    /// What wells, stations and regulators fill a place to.
    fn fills(&self, i: usize) -> f64 {
        self.top[i].min(self.brim[i])
    }

    /// How much of its amount a place gets at pressure `p`, and the slope with pressure.
    fn share(&self, i: usize, p: f64) -> (f64, f64) {
        let (low, high) = self.ramp(i);
        if self.put[i] < 0.0 {
            let x = ((p - low) / (high - low)).clamp(0.0, 1.0);
            (x * x * (3.0 - 2.0 * x), 6.0 * x * (1.0 - x) / (high - low))
        } else {
            (((high - p) / (high - low)).clamp(0.0, 1.0), if p > low && p < high { -1.0 / (high - low) } else { 0.0 })
        }
    }

    /// What run `i` adds, when a straight line says it adds this much: stations never less than nothing, and a regulator never
    /// more.
    fn kept(&self, i: usize, add: f64) -> f64 {
        let f = &self.fit[i];
        let (least, most) = (if f.regulates { f64::NEG_INFINITY } else { 0.0 }, if f.regulates && (f.off || !f.lifts()) { 0.0 } else { f64::INFINITY });
        add.max(least).min(most)
    }

    fn wants(&self, i: usize) -> f64 {
        if self.put[i] < 0.0 { self.put[i] * self.need } else { self.put[i] }
    }

    /// Moves the network `dt` seconds on (backward Euler: stable at any step, exact at rest).
    pub fn step(&mut self, dt: f64) -> Result<Report, Refused> {
        if !(dt > 0.0 && dt.is_finite()) {
            return Err("a step needs a positive length of time".into());
        }
        let kept = (self.fit.clone(), self.pressure.clone(), self.flow.clone(), self.served.clone());
        let done = self.halved(dt, HALVINGS);
        if done.is_err() {
            (self.fit, self.pressure, self.flow, self.served) = kept; // a step refused moves nothing, not even by its first half
        }
        done
    }

    /// A step, or where its rounds circle, two of half its length: they start nearer their ends, and lose nothing by it, for the
    /// shorter a step the truer it is. Where a place after a regulator [`leaps`](Net::leaps), the same step is taken again, and the
    /// regulators start it with what they learned.
    fn halved(&mut self, dt: f64, more: u32) -> Result<Report, Refused> {
        let (fit, stood) = (self.fit.clone(), (self.pressure.clone(), self.flow.clone(), self.served.clone()));
        let (mut done, mut spent) = (self.whole(dt, None)?, 0);
        for _ in 0..AGAIN {
            let Some(report) = done.filter(|_| self.leaps(&stood.0)) else { break };
            spent += report.rounds;
            let adds = self.fit.iter().map(|f| f.now).collect();
            let tried = Tried { adds, pressure: self.pressure.clone(), flow: self.flow.clone() };
            (self.pressure, self.flow, self.served) = stood.clone();
            self.fit.clone_from(&fit);
            done = self.whole(dt, Some(&tried))?;
        }
        if let Some(report) = done {
            return Ok(Report { rounds: spent + report.rounds, ..report });
        }
        self.fit = fit;
        if more == 0 {
            return Err(format!("a step of {dt} s hadn't settled after {ROUNDS} rounds"));
        }
        let first = self.halved(dt / 2.0, more - 1)?;
        let served = self.served.clone();
        let second = self.halved(dt / 2.0, more - 1)?;
        for (now, before) in self.served.iter_mut().zip(served) {
            *now = 0.5 * (*now + before); // over the whole of the step
        }
        Ok(Report { rounds: spent + ROUNDS + first.rounds + second.rounds, imbalance: first.imbalance.max(second.imbalance) })
    }

    /// One step of `dt` seconds. None, with nothing moved, where it hasn't settled in [`ROUNDS`]. `tried` is what this same step came to
    /// when it was taken before, if it was. Its regulators start from what they added then, and its rounds from that answer.
    fn whole(&mut self, dt: f64, tried: Option<&Tried>) -> Result<Option<Report>, Refused> {
        let n = self.height.len();
        let floor = 0.01 * PSI; // only so that no root or division meets a zero
        let held = self.stored(&self.pressure).0;
        for i in 0..self.fit.len() {
            let packs = self.runs[i].volume / (self.gas.zrt * self.gas.rho) / 2.0 / dt;
            let stood = self.upstream(i, packs, self.pressure[self.outlet(i)]);
            (self.fit[i].packs, self.fit[i].stood) = (packs, stood);
        }
        for f in self.fit.iter_mut().filter(|f| f.off || f.shut) {
            f.now = f.way * (f.way * f.now).min(0.0); // the gas on the two sides of a stopped station meets, and of a shut regulator doesn't
        }
        // Only now that the gas is counted: what a run holds goes by what its regulator takes off.
        for (f, now) in self.fit.iter_mut().zip(tried.map_or(&[][..], |t| &t.adds)).filter(|(f, _)| f.regulates && !f.shut) {
            f.now = *now;
        }
        let began: Vec<f64> = self.fit.iter().map(|f| f.way * f.now).collect();
        for (i, adds) in began.iter().enumerate() {
            self.fit[i].gain = GAIN.max(adds / ((HELD * HELD - 1.0) * self.aim[self.outlet(i)]));
        }
        let (mut p, mut q) = tried.map_or_else(|| (self.pressure.clone(), self.flow.clone()), |t| (t.pressure.clone(), t.flow.clone()));
        let scale = self.throughput();
        let (mut stride, mut least, mut stalled): (f64, f64, usize) = (1.0, f64::INFINITY, 0);
        let mut asked = f64::INFINITY; // what the last round asked for
        let (mut went, mut ran) = (vec![0.0; n], vec![0.0; q.len()]); // how the last round moved each pressure and each flow
        // Where each border is on its curve. Taken from the flows of every round, one that fills in a step went from no push to far too much
        // and back, for ever.
        let mut stands = self.carried(&q);
        // What each run's stations add at `p` and `q`, and the flow at which they come to their corner. A round works both out at its end,
        // and the next starts from there.
        let mut does: Vec<(f64, f64, f64)> = (0..q.len()).map(|i| self.work(i, p[self.outlet(i)].powi(2), q[i], began[i])).collect();
        let mut turns: Vec<f64> = (0..q.len()).map(|i| self.sagging(i, p[self.outlet(i)].powi(2), began[i])).collect();
        let mut laws: Option<Vec<(f64, f64)>> = None; // that of each run at `q`, where the round before had to work it out
        for round in 1..=ROUNDS {
            let known = laws.take();
            let (mut gives, mut spare, mut feels) = (vec![0.0; q.len()], vec![0.0; q.len()], vec![(0.0, 0.0); q.len()]);
            let mut felt = vec![(1.0, 1.0); q.len()]; // how much of a change in a run's flow each of its ends feels
            let mut stays = vec![0.0; q.len()]; // how much of one never comes out of its end
            let mut adds = vec![0.0; q.len()]; // what each station adds at no delivery pressure, on this round's straight line
            let mut right = vec![0.0; n];
            let mut extra = vec![0.0; n];
            for i in 0..q.len() {
                let down = p[self.outlet(i)].powi(2);
                let (add, part, falls) = does[i];
                (self.fit[i].part, self.fit[i].now) = (part, self.fit[i].way * add);
                adds[i] = add - part * down;
                if self.fit[i].shut {
                    continue;
                }
                let (r, f, (h, mut slope)) = (&self.runs[i], self.fit[i], known.as_ref().map_or_else(|| self.law(i, q[i]), |laws| laws[i]));
                // Early in a step, when a flow has far to go, this would hold it back.
                if asked <= LATE {
                    let push = p[r.a].powi(2) * (1.0 - f.tilt) - p[r.b].powi(2) * (1.0 + f.tilt) + f.way * add;
                    slope = self.steep(i, q[i], slope, push);
                }
                (gives[i], spare[i]) = (1.0 / (slope + falls), f.way * adds[i] - h);
                let (at_a, at_b) = if f.way > 0.0 { (1.0, 1.0 - part) } else { (1.0 - part, 1.0) };
                feels[i] = (at_a - f.tilt, -(at_b + f.tilt));
                // Gas that a change in flow leaves in the pipe before a station never comes out of its end.
                stays[i] = self.swells(i, down.sqrt(), falls) / dt;
                felt[i] = if f.way > 0.0 { (1.0, 1.0 - stays[i]) } else { (1.0 + stays[i], 1.0) };
            }
            let straight = self.straight(&q, &gives, &spare, &feels, &stands);
            for (i, (r, still)) in self.runs.iter().zip(&straight.still).enumerate().filter(|(i, _)| !self.fit[*i].shut) {
                right[r.a] -= still;
                right[r.b] += still;
                right[self.outlet(i)] += stays[i] * (q[i] - still);
            }
            let (gas, grows) = self.stored(&p);
            for i in 0..n {
                let (v, s) = self.share(i, p[i]);
                let (want, half) = (self.wants(i), 0.5 / p[i]);
                let bend = -want * s * half; // never negative: deliveries fall with pressure, supplies rise as it drops
                extra[i] = grows[i] / dt + bend;
                right[i] += want * v + bend * p[i] * p[i] - (gas[i] - grows[i] * p[i] * p[i] - held[i]) / dt;
            }
            let square = self.shape.filled.solve(&self.runs, &straight, &felt, &extra, &right)?;
            let flows = straight.flows(&self.runs, &square);
            let (next, moves) = self.moves(&stands, &self.carried(&flows));
            stands = next;
            let takes = self.takes(&stands, &q);
            let was = self.lines(&q);
            let mut new: Vec<f64> = square.iter().map(|s| s.max(floor * floor).sqrt()).collect();
            // What this round asks for, the whole of it. When several rounds running ask for no less, they are going round in a
            // circle, and shorter strides end it. Strides lengthen again while rounds close in.
            let far = |new: &[f64], old: &[f64]| new.iter().zip(old).map(|(new, old)| (new - old).abs()).fold(0.0, f64::max);
            let asks = (far(&flows, &q) / scale).max(far(&new, &p) / TOP);
            asked = asks;
            if asks < 0.9 * least {
                (least, stalled, stride) = (asks, 0, (1.2 * stride).min(1.0));
            } else if stalled + 1 < STALL {
                stalled += 1;
            } else {
                (least, stalled, stride) = (asks, 0, (0.5 * stride).max(1.0 / 16.0));
            }
            let goes = |was: f64, now: f64| stride * if asks > TURNS { turned(was, now) } else { now };
            for ((new, p), went) in new.iter_mut().zip(&p).zip(&went) {
                *new = p + goes(*went, *new - p);
            }
            self.land(&p, &mut new, (&q, &flows), &began, asks <= LATE);
            for ((went, new), p) in went.iter_mut().zip(&new).zip(&p) {
                *went = new - p;
            }
            for (i, r) in self.runs.iter().enumerate().filter(|(i, _)| !self.fit[*i].shut) {
                let (f, to) = (&self.fit[i], self.outlet(i));
                let push = square[r.a] * (1.0 - f.tilt) - square[r.b] * (1.0 + f.tilt) + f.way * self.kept(i, adds[i] + f.part * square[to]) - takes[i];
                let corners = (turns[i], self.sagging(i, new[to] * new[to], began[i]));
                turns[i] = corners.1;
                // Where a station adds more the higher its delivery, the push isn't settled yet and the square says nothing.
                let asked = if f.part > 0.0 { flows[i] - q[i] } else { fades(ran[i], flows[i] - q[i], q[i]) };
                let next = self.halt(i, q[i], q[i] + goes(ran[i], asked), push, corners);
                (ran[i], q[i]) = (next - q[i], next);
            }
            self.pause(&stands, &was, &mut q);
            p = new;
            // Each station adds what these pressures and flows call for, and `off` is how far the round's straight line was from that.
            let mut off: f64 = 0.0;
            for i in 0..q.len() {
                let down = p[self.outlet(i)].powi(2);
                does[i] = self.work(i, down, q[i], began[i]);
                let calls = does[i].0;
                off = off.max((calls - self.kept(i, adds[i] + self.fit[i].part * down)).abs());
                self.fit[i].now = self.fit[i].way * calls;
            }
            // What is asked for, and not what was done of it: a run held at a corner may stand still with far to go.
            if asks > LATE {
                continue;
            }
            let served: Vec<f64> = (0..n).map(|i| self.share(i, p[i]).0).collect();
            let put: Vec<f64> = (0..n).map(|i| self.wants(i) * served[i]).collect();
            let (gas, grows) = self.stored(&p);
            let stored: Vec<f64> = gas.iter().zip(&held).map(|(now, was)| (now - was) / dt).collect();
            let short = self.short(&q, &put, Some(&stored));
            let imbalance = worst(&short) / scale;
            // Either nothing moves any more, or every equation holds, those of the stations and of the borders with the rest.
            let rests = (asks < SETTLED || (asks < FAINT && stalled > 1)) && off < NEAR * TOP * TOP && moves <= PLACED;
            let mut holds = || {
                let now: Vec<(f64, f64)> = (0..q.len()).map(|i| if self.fit[i].shut { (0.0, 0.0) } else { self.law(i, q[i]) }).collect();
                let astray = self.astray(&p, &q, (&does, &now), &short, &grows, dt);
                laws = Some(now);
                astray < SURE
            };
            if (rests && imbalance < MISLAID) || (imbalance < SURE && holds()) {
                for i in 0..q.len() {
                    self.fit[i].packed = self.upstream(i, self.fit[i].packs, p[self.outlet(i)]) - self.fit[i].stood;
                }
                (self.pressure, self.flow, self.served) = (p, q, served);
                return Ok(Some(Report { rounds: round, imbalance }));
            }
        }
        Ok(None)
    }

    /// Back to the base state, with everything open and running and every delivery at its average. It takes the very steps that opened
    /// the network: a flow that ends one part in ten million elsewhere can call for a station that the base state doesn't have.
    pub fn reset(&mut self) -> Result<Report, Refused> {
        self.fit.fill(Fit::default());
        self.served.fill(1.0);
        self.need = 1.0;
        self.flow.copy_from_slice(&self.began);
        self.stands.clear();
        let r = self.balance()?;
        self.pressurise()?;
        Ok(r)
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
            if f.lifts() && (if f.boost > 0.0 { r.b } else { r.a }) == place {
                f.off = off;
                count += 1;
            }
        }
        count
    }

    /// Gas held in the pipes, standard m³.
    #[must_use]
    pub fn pack(&self) -> f64 {
        self.stored(&self.pressure).0.iter().sum()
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

    /// Shaft power of a run's compressors now, W.
    #[must_use]
    pub fn power(&self, i: usize) -> f64 {
        let f = &self.fit[i];
        let through = f.way * self.flow[i] - f.packed;
        if through <= 0.0 || f.way * f.now <= 0.0 {
            return 0.0;
        }
        let high = self.pressure[if f.way > 0.0 { self.runs[i].b } else { self.runs[i].a }];
        let ratio = (1.0 - f.now.abs() / (high * high)).max(1e-6).powf(-0.5 / f.count);
        f.count * compression(&self.gas, through, high / ratio, high)
    }

    /// Shaft power of the station at each place now, W. Of several in a row on one run, only the last stands at its end. Power
    /// past the listed horsepower is another station's, supposed to stand beside it.
    #[must_use]
    pub fn working(&self) -> Vec<f64> {
        let mut at = vec![0.0; self.height.len()];
        for i in 0..self.runs.len() {
            at[self.outlet(i)] += self.power(i) / self.fit[i].count.max(1.0);
        }
        for (w, &most) in at.iter_mut().zip(&self.listed) {
            if most > 0.0 {
                *w = w.min(most);
            }
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lopsided_solve_answers_every_equation_it_was_given() {
        // Two rings that share a place, with a tail, eliminated in an order that fills in as much as it can.
        let gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
        let runs: Vec<Run> =
            [(0, 1), (1, 2), (2, 3), (3, 0), (3, 4), (4, 5), (5, 3), (5, 6), (0, 1)].map(|(a, b)| Run::pipe(&gas, a, b, 1e5, 0.8, 1.0)).to_vec();
        let across: Vec<(f64, f64)> = (0..runs.len()).map(|i| 10f64.powi(i as i32 - 4)).map(|w| (w, -6.0 * w)).collect();
        let (extra, right) = ([0.3, 0.1, 2.0, 0.7, 1e-3, 0.4, 5.0], [1.0, -2.0, 3.0, 0.5, -0.25, 4.0, 1e3]);
        // Every end feels all of a change in its run's flow, and then some feel less of it, or the opposite.
        let whole = vec![(1.0, 1.0); runs.len()];
        let mut some = whole.clone();
        (some[1], some[4], some[6]) = ((1.0, 0.4), (-0.3, 1.0), (1.0, -5.5));
        // Runs 1 and 7 share a border and have no place in common. Full, each one's flow answers the other's ends too.
        let knots = [Knot { runs: vec![1, 7], borders: vec![0] }];
        let ties = || vec![Tie { on: 1, of: 7, a: -0.4, b: 0.9 }, Tie { on: 7, of: 1, a: -0.2, b: 0.3 }];
        let apart: &[Knot] = &[];
        for (felt, knots, ties) in [(&whole, apart, vec![]), (&some, apart, vec![]), (&whole, &knots[..], ties()), (&some, &knots[..], ties())] {
            let straight = Straight { still: vec![0.0; runs.len()], across: across.clone(), ties };
            let x = Filled::new(&[3, 0, 5, 1, 6, 2, 4], &runs, &meets(7, &runs, knots)).solve(&runs, &straight, felt, &extra, &right).unwrap();
            let mut left: Vec<f64> = x.iter().zip(&extra).map(|(x, e)| x * e).collect();
            for ((r, q), (at_a, at_b)) in runs.iter().zip(straight.flows(&runs, &x)).zip(felt) {
                left[r.a] += q * at_a;
                left[r.b] -= q * at_b;
            }
            for (l, r) in left.iter().zip(&right) {
                assert!((l - r).abs() < 1e-9, "{l} against {r}");
            }
        }
    }

    #[test]
    fn a_flow_stops_at_a_stations_corner_only_on_its_way() {
        let gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
        let mut n = Net::new(gas, vec![Run::pipe(&gas, 0, 1, 1e5, 0.8, 1.0)], vec![0.0; 2], vec![0.0; 2], vec![false, true]).unwrap();
        for way in [1.0, -1.0] {
            n.fit[0].way = way;
            let halts = |q: f64, new: f64, corners| way * n.halt(0, way * q, way * new, way * TOP * TOP, corners);
            // Over its corner and then under it, and the other way about, with the corner between.
            assert_eq!(halts(131.0, 110.0, (120.0, 118.0)), 118.0);
            assert_eq!(halts(100.0, 150.0, (120.0, 125.0)), 125.0);
            // The corner went past the flow, and not the flow past the corner. These once ended on 180 and on 15.7.
            assert_eq!(halts(131.0, 127.0, (120.0, 180.0)), 127.0);
            assert_eq!(halts(72.7, 75.0, (90.0, 15.7)), 75.0);
        }
    }

    #[test]
    fn a_balance_keeps_the_law_of_every_line_whatever_borders_are_full() {
        // Networks drawn at random, with borders over runs drawn at random too, some of which run out of room.
        let gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
        let mut state = 1_u32;
        let mut random = || {
            state = state.wrapping_add(0x6d2b_79f5);
            let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
            t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
            f64::from(t ^ (t >> 14)) / 2f64.powi(32)
        };
        let (mut full, mut past, mut slow) = (0, 0, 0);
        for k in 0..400 {
            let n = 4 + (random() * 20.0) as usize;
            let mut some = |n: usize| (random() * n as f64) as usize;
            let mut ends: Vec<(usize, usize)> = (1..n).map(|i| (some(i), i)).collect();
            for _ in 0..some(n) {
                ends.push((some(n), some(n)));
            }
            ends.retain(|(a, b)| a != b);
            let runs: Vec<Run> = ends.iter().map(|&(a, b)| Run::pipe(&gas, a, b, 1609.344 * (0.5 + 80.0 * random().powi(3)), 0.2 + random(), 1.0)).collect();
            let mut put: Vec<f64> = (0..n).map(|_| if random() < 0.5 { 0.0 } else { 200.0 * (random() - 0.5) }).collect();
            let mean = put.iter().sum::<f64>() / n as f64;
            put.iter_mut().for_each(|v| *v -= mean);
            let build = |borders| Net::bounded(gas, runs.clone(), vec![0.0; n], put.clone(), vec![false; n], borders).unwrap();
            let mut free = build(Vec::new());
            free.balance().unwrap();
            let mut borders = Vec::new();
            for _ in 0..1 + (random() * 6.0) as usize {
                let mut over: Vec<(usize, f64)> = Vec::new();
                for _ in 0..1 + (random() * 3.0) as usize {
                    let (i, way) = ((random() * runs.len() as f64) as usize, if random() < 0.5 { 1.0 } else { -1.0 });
                    if over.iter().all(|r| r.0 != i) {
                        over.push((i, way));
                    }
                }
                let usual: f64 = over.iter().map(|&(i, way)| way * free.flow[i]).sum();
                borders.push(Border { runs: over, room: (usual.abs() * (0.2 + 1.2 * random())).max(0.5) });
            }
            let mut net = build(borders);
            let report = net.balance().unwrap_or_else(|e| panic!("network {k}: {e}"));
            assert!(report.rounds <= 60 && report.imbalance < 1e-6, "network {k}: {report:?}");
            // What it held them to in the end is so that it rests. The answer itself is for the room they have.
            net.bound = net.borders.iter().map(|b| b.room).collect();
            let mut held = vec![0.0; runs.len()];
            for (g, border) in net.borders.iter().enumerate() {
                let (push, _) = net.push(g, &net.flow);
                border.runs.iter().for_each(|&(i, way)| held[i] += way * push);
            }
            let deepest = net.potential.iter().fold(TOP * TOP, |m, v| m.max(v.abs()));
            for (i, r) in runs.iter().enumerate() {
                let off = r.head(&gas, net.flow[i]).0 - (net.potential[r.a] - net.potential[r.b]) + held[i];
                assert!(off.abs() < 1e-3 * deepest, "network {k}, run {i}: {off:e} against {deepest:e}");
            }
            full += usize::from(held.iter().any(|v| *v != 0.0));
            past += usize::from(!net.past().is_empty());
            slow += usize::from(report.rounds > STRAIGHT);
        }
        // All the kinds came up: borders that are full, borders that the gas had to go over all the same, and rounds that went in circles.
        assert!(full > 200 && past > 80 && slow > 5, "{full} full, {past} past, {slow} slow");
    }

    #[test]
    fn a_step_leaves_every_station_with_what_its_law_gives_at_the_answer() {
        // Eight lengths of 80 km with a station after each second one, of which the third lists too little power. Then the sixth is shut.
        let gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
        let runs: Vec<Run> = (0..8).map(|i| Run::pipe(&gas, i, i + 1, 8e4, 0.9, 1.0)).collect();
        let mut put = vec![0.0; 9];
        (put[0], put[3], put[8]) = (380.0, -80.0, -300.0);
        let mut net = Net::new(gas, runs, vec![0.0; 9], put, (0..9).map(|i| [2, 4, 6].contains(&i)).collect()).unwrap();
        net.listed[6] = 2e6;
        net.balance().unwrap();
        net.pressurise().unwrap();
        let (mut worst, mut busy) = (0.0_f64, 0);
        for shut in [false, true] {
            net.shut(5, shut);
            for _ in 0..12 {
                let began: Vec<f64> = net.fit.iter().map(|f| if f.shut { (f.way * f.now).min(0.0) } else { f.way * f.now }).collect();
                net.step(1_800.0).unwrap();
                for i in 0..8 {
                    let calls = net.work(i, net.pressure[net.outlet(i)].powi(2), net.flow[i], began[i]).0;
                    worst = worst.max((net.fit[i].way * net.fit[i].now - calls).abs() / (TOP * TOP));
                    busy += usize::from(calls > 0.01 * TOP * TOP);
                }
            }
        }
        assert!(busy > 40, "{busy}");
        assert!(worst < 1e-14, "{worst:e}");
    }

    #[test]
    fn an_answer_that_loses_gas_or_is_no_number_is_refused() {
        let gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
        let put = [100.0, -100.0];
        let net = Net::new(gas, vec![Run::pipe(&gas, 0, 1, 1e5, 0.8, 1.0)], vec![0.0; 2], put.to_vec(), vec![false; 2]).unwrap();
        let accounted = |q: f64| net.accounted(&[q], &put, 100.0);
        assert_eq!(accounted(100.0), Ok(0.0));
        // A hundredth inside the limit and a hundredth past it, so that neither a looser nor a tighter one passes.
        assert!(accounted(100.0 - 0.0099).is_ok());
        assert!(accounted(100.0 - 0.0101).is_err());
        assert!(accounted(f64::NAN).is_err());
    }
}
