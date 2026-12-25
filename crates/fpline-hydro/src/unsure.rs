//! How well a day's change in stored gas can be known when the model's inputs are only known roughly (§13.9).
//!
//! A day's books need that change before they can tell lost gas from gas still in the pipe. The day is worked out many
//! times over with every input off at once, each independently of the others, and the range is the middle nine tenths of
//! what comes out. Moving one input at a time wouldn't do: near the point where a station runs out of power, how much one
//! input matters depends on the others. Those runs are made too, but only to say which input matters most.
//!
//! An error that stays the same all day moves the opening and the closing alike, and most of it cancels. A drift doesn't.

use crate::Refused;
use crate::math::ln;
use crate::model::num;
use crate::network::{Boundary, Network};
use crate::run::{Change, Day, Event, Moment, Plan, day};
use fpline_core::numeric::CanonicalF64;

const DAY: f64 = 86_400.0;
/// The widest the range of a day's change may be, as a share of the gas delivered, for lost gas to show (GATE-HYD-DLP).
const SEEN: f64 = 0.002;
/// A drift comes on evenly through the day in this many moves.
const MOVES: u32 = 12;
/// The days worked out with every input off at once. Held against 1,200 plain random days on two days of the trip line, the
/// range from this many was from 1% to 11% too wide, and held 90% to 92% of them.
const DRAWS: u32 = 100;
/// The most cells times steps times runs this answers with.
const MOST_WORK: f64 = 1e7;
/// The most threads that share those runs.
const HANDS: usize = 8;

/// Half the width of the range each kind of input lies in nine times out of ten. Zero for an input taken as exact.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Unsure {
    /// Every held pressure, the same all day, Pa.
    pub(crate) pressure: f64,
    /// How far every held pressure has moved away from the document's by the end of the day, Pa.
    pub(crate) drift: f64,
    /// What every customer takes, as a share.
    pub(crate) take: f64,
    /// Every pipe's efficiency, as a share.
    pub(crate) efficiency: f64,
    /// The gas temperature, K.
    pub(crate) temperature: f64,
}

/// One input that may be off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Input {
    Pressure(usize),
    Drift(usize),
    Take(usize),
    Efficiency(usize),
    Temperature,
}

/// The share of a drift that has come on `at` seconds into the day.
fn gone(at: f64) -> f64 {
    let moves = f64::from(MOVES);
    (at / DAY * moves + 0.5 + 1e-9).floor() / moves
}

/// Even draws, the same every time: splitmix64 (Steele, Lea and Flood, 2014).
pub(crate) struct Draws(pub(crate) u64);

impl Draws {
    /// From 0 up to 1.
    pub(crate) fn even(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        f64::from(u32::try_from((z ^ (z >> 31)) >> 32).unwrap_or(0)) / 4_294_967_296.0
    }

    /// How far off an input is on each of [`DRAWS`] days, where 1 is the end of its range. The days are spread evenly over a
    /// bell curve (the logistic one) and dealt out in a random order.
    fn spread(&mut self) -> Vec<f64> {
        let mut all: Vec<f64> = (0..DRAWS).map(|k| bell((f64::from(k) + 0.5) / f64::from(DRAWS))).collect();
        let mut left = f64::from(DRAWS);
        for i in (1..all.len()).rev() {
            // `even` is below 1, so the place picked is at most `i`.
            let pick = self.even() * left;
            let j = (0..i).find(|j| pick < f64::from(u32::try_from(j + 1).unwrap_or(u32::MAX))).unwrap_or(i);
            all.swap(i, j);
            left -= 1.0;
        }
        all
    }
}

/// The logistic curve's value that a share `u` of it lies below, scaled so that its middle nine tenths reach from -1 to 1.
pub(crate) fn bell(u: f64) -> f64 {
    ln(u / (1.0 - u)) / ln(19.0)
}

impl Unsure {
    /// Every input that may be off, with how far. A customer who takes nothing at the start of the day may begin during it.
    pub(crate) fn inputs(&self, net: &Network, events: &[Event]) -> Vec<(Input, f64)> {
        let begins = |i: usize| events.iter().any(|e| matches!(e.change, Change::Demand { place, flow } if place == i && flow != 0.0));
        let mut all = Vec::new();
        for (i, p) in net.places.iter().enumerate() {
            match p.boundary {
                Boundary::Pressure(_) => all.extend([(Input::Pressure(i), self.pressure), (Input::Drift(i), self.drift)]),
                Boundary::Flow(q) if q != 0.0 || begins(i) => all.push((Input::Take(i), self.take)),
                Boundary::Flow(_) => {}
            }
        }
        all.extend((0..net.pipes.len()).map(|i| (Input::Efficiency(i), self.efficiency)));
        all.push((Input::Temperature, self.temperature));
        all.retain(|(_, by)| *by > 0.0);
        all
    }

    /// The day's events with a place in the day for every move of a drift, each leaving the pressure as the document has it.
    /// Every run then takes the same steps, so what is left between two of them is the input's doing.
    pub(crate) fn events(&self, net: &Network, events: &[Event]) -> Vec<Event> {
        let mut all = events.to_vec();
        if self.drift > 0.0 {
            for (place, p) in net.places.iter().enumerate() {
                let Boundary::Pressure(first) = p.boundary else { continue };
                for k in 0..MOVES {
                    let at = (f64::from(k) + 0.5) / f64::from(MOVES) * DAY;
                    let latest = events.iter().rev().filter(|e| e.at <= at).find_map(|e| match e.change {
                        Change::Supply { place: i, pressure } if i == place => Some(pressure),
                        _ => None,
                    });
                    all.push(Event { at, change: Change::Supply { place, pressure: latest.unwrap_or(first) } });
                }
            }
            // A stable sort: the document's own events come first at any moment.
            all.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        all
    }
}

impl Input {
    /// Moves this input by `by`, in the network and in the day's events.
    pub(crate) fn shift(self, by: f64, net: &mut Network, events: &mut [Event]) {
        match self {
            Input::Pressure(i) | Input::Drift(i) => {
                let share = |at: f64| if matches!(self, Input::Drift(_)) { gone(at) } else { 1.0 };
                if let Boundary::Pressure(p) = &mut net.places[i].boundary {
                    *p += by * share(0.0);
                }
                for e in events {
                    match &mut e.change {
                        Change::Supply { place, pressure } if *place == i => *pressure += by * share(e.at),
                        _ => {}
                    }
                }
            }
            Input::Take(i) => {
                if let Boundary::Flow(q) = &mut net.places[i].boundary {
                    *q *= 1.0 + by;
                }
                for e in events {
                    match &mut e.change {
                        Change::Demand { place, flow } if *place == i => *flow *= 1.0 + by,
                        _ => {}
                    }
                }
            }
            Input::Efficiency(i) => net.pipes[i].efficiency *= 1.0 + by,
            Input::Temperature => net.gas.temperature += by,
        }
    }

    fn words(self, net: &Network) -> String {
        match self {
            Input::Pressure(i) => format!("the pressure held at {}", net.places[i].name),
            Input::Drift(i) => format!("the drift in the pressure held at {}", net.places[i].name),
            Input::Take(i) => format!("what {} takes", net.places[i].name),
            Input::Efficiency(i) => format!("the friction in {}", net.pipes[i].name),
            Input::Temperature => "the gas temperature".into(),
        }
    }
}

/// A day's change in stored gas and how well it is known.
#[derive(Clone, Debug, PartialEq)]
pub struct DailyChange {
    /// Gas in the pipes at the end of the day less that at the start, by the document as it is written.
    pub change_kg: CanonicalF64,
    /// The ends of the range it lies in nine times out of ten: the change above, and what the inputs being off adds to it.
    pub p05_kg: CanonicalF64,
    pub p95_kg: CanonicalF64,
    /// All the gas that left the network over the day.
    pub delivered_kg: CanonicalF64,
    /// The whole width of that range as a share of the gas delivered, and the widest at which lost gas still shows.
    pub width_percent: CanonicalF64,
    pub limit_percent: CanonicalF64,
    pub loss_shows: bool,
    /// How far each input moves the change at the far end of its own range with the others as written, largest first.
    pub from: Vec<(String, CanonicalF64)>,
    /// How many times the day was worked out.
    pub runs: usize,
}

/// The gas in the pipes at the end of a run less that at the start, kg.
pub(crate) fn change(day: &Day) -> f64 {
    day.last_moment().linepack - day.moments[0].linepack
}

/// All the gas that left the network over a run, kg.
fn delivered(day: &Day) -> f64 {
    let out = |m: &Moment| m.supply.iter().map(|v| (-v).max(0.0)).sum::<f64>();
    day.moments.windows(2).map(|w| 0.5 * (w[1].at - w[0].at) * (out(&w[0]) + out(&w[1]))).sum()
}

/// `work` on every item, in the items' order. Threads share it where the machine has them, and none does another's sums, so
/// the answers are the same bits on any number.
fn each<T: Sync, R: Send>(hands: usize, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let hands = hands.min(items.len());
    if hands < 2 {
        return items.iter().map(work).collect();
    }
    let work = &work;
    std::thread::scope(|s| {
        let all: Vec<_> = items.chunks(items.len().div_ceil(hands)).map(|part| s.spawn(move || part.iter().map(work).collect::<Vec<R>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_else(|why| std::panic::resume_unwind(why))).collect()
    })
}

pub(crate) fn judge(net: &Network, events: &[Event], plan: Plan, unsure: &Unsure) -> Result<DailyChange, Refused> {
    judge_on(std::thread::available_parallelism().map_or(1, usize::from).min(HANDS), net, events, plan, unsure)
}

pub(crate) fn judge_on(hands: usize, net: &Network, events: &[Event], plan: Plan, unsure: &Unsure) -> Result<DailyChange, Refused> {
    net.check()?;
    if plan.length != DAY {
        return Err(Refused::Model("a day's change needs a run of 24 hours".into()));
    }
    let inputs = unsure.inputs(net, events);
    if inputs.is_empty() {
        return Err(Refused::Model("nothing here is unsure, so there is no range to work out".into()));
    }
    let cells = net.pipes.iter().map(|p| f64::from(p.cells)).sum::<f64>();
    let draws = usize::try_from(DRAWS).unwrap_or(usize::MAX);
    let runs = 2 + draws + 2 * inputs.len();
    // A step that isn't positive is `day`'s to refuse.
    let work = f64::from(u32::try_from(runs).unwrap_or(u32::MAX)) * cells * DAY / plan.step;
    if plan.step > 0.0 && work > MOST_WORK {
        return Err(Refused::Unvalidated(format!(
            "with {} inputs unsure this takes {runs} runs of the day on {cells:.0} cells, more work than this answers with. Give longer steps, or fewer inputs",
            inputs.len()
        )));
    }
    let written = day(net, None, events, plan)?;
    let events = unsure.events(net, events);
    let middle = change(&day(net, None, &events, plan)?);
    let off = |by: &[(Input, f64)]| {
        let (mut net, mut events) = (net.clone(), events.clone());
        by.iter().for_each(|(input, by)| input.shift(*by, &mut net, &mut events));
        day(&net, None, &events, plan).map(|d| change(&d))
    };
    // First each input alone at both ends of its range, then the days with every input off at once.
    let mut dice = Draws(0);
    let columns: Vec<Vec<f64>> = inputs.iter().map(|_| dice.spread()).collect();
    let mut days: Vec<Vec<(Input, f64)>> = inputs.iter().flat_map(|&(input, by)| [vec![(input, by)], vec![(input, -by)]]).collect();
    days.extend((0..draws).map(|k| inputs.iter().zip(&columns).map(|((input, by), c)| (*input, by * c[k])).collect()));
    let mut moved = each(hands, &days, |by| off(by)).into_iter();
    let mut from = Vec::new();
    for ((input, _), ends) in inputs.iter().zip(moved.by_ref().take(2 * inputs.len()).collect::<Vec<_>>().chunks(2)) {
        let mut most = 0.0_f64;
        for end in ends {
            let moved = end
                .as_ref()
                .map_err(|why| Refused::Unvalidated(format!("with {} at one end of its range there is no day to compare: {why}", input.words(net))))?;
            most = most.max((moved - middle).abs());
        }
        from.push((input.words(net), most));
    }
    from.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut changes = moved
        .collect::<Result<Vec<f64>, Refused>>()
        .map_err(|why| Refused::Unvalidated(format!("with every input off at once there is a day that can't be worked out: {why}")))?;
    changes.sort_by(f64::total_cmp);
    // A twentieth of the days lie below the first cut, and a twentieth above the second.
    let cut = draws / 20;
    // The moves of a drift split some steps, so `middle` is a hair off the day as written, and the range is set about the latter.
    let about = change(&written) - middle;
    let (low, high) = (about + 0.5 * (changes[cut - 1] + changes[cut]), about + 0.5 * (changes[draws - cut - 1] + changes[draws - cut]));
    let delivered = delivered(&written);
    if delivered <= 0.0 {
        return Err(Refused::Model("no gas leaves this network, so there is nothing to hold its change against".into()));
    }
    let width = (high - low) / delivered;
    Ok(DailyChange {
        change_kg: num(change(&written))?,
        p05_kg: num(low)?,
        p95_kg: num(high)?,
        delivered_kg: num(delivered)?,
        width_percent: num(100.0 * width)?,
        limit_percent: num(100.0 * SEEN)?,
        loss_shows: width <= SEEN,
        from: from.into_iter().map(|(what, v)| Ok((what, num(v)?))).collect::<Result<_, Refused>>()?,
        runs,
    })
}
