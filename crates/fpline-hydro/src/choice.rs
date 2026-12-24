//! Which way of working out a run is the cheapest that is accurate enough for this network and these events (§13.13).
//!
//! Nothing is assumed about a way: the run is worked out far more finely, and each way is held against that. The finer run
//! is itself held against one half as fine, and where it hasn't settled there is a refusal and no choice. This judges the
//! steps and the cells. It can't judge the equations, which every run here shares; `tests/adequacy.rs` holds those against a
//! solver that follows every sound wave.

use crate::Refused;
use crate::model::num;
use crate::network::{Boundary, MOST_CELLS, Network};
use crate::run::{Day, Event, Plan, day};
use crate::solve::{STILL, Solver};
use fpline_core::numeric::CanonicalF64;

/// The finer run's cells to one of the document's, and its longest steps, s: the reference of `tests/adequacy.rs`.
const FINER: u32 = 4;
const STEP: f64 = 60.0;
const EVENT_STEP: f64 = 4.0;
/// The share of what is allowed that the finer run may itself still be off by.
const SETTLED: f64 = 0.2;
/// The most cells times steps the finer run may take: a few seconds' work.
const MOST_WORK: f64 = 2.5e6;
/// The steps to try, s: away from an event, and just after one.
const STEPS: [(f64, f64); 5] = [(1_800.0, 1_800.0), (1_800.0, 30.0), (900.0, 30.0), (300.0, 30.0), (120.0, 15.0)];

/// How far an answer is, or may be, from the truth: the gas the pipes gain and give up over the run and any station's work,
/// as shares, and any customer's lowest pressure, Pa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Off {
    pub(crate) swing: f64,
    pub(crate) low: f64,
    pub(crate) work: f64,
}

/// What D-15 allows.
impl Default for Off {
    fn default() -> Off {
        Off { swing: 0.01, low: 5e4, work: 0.01 }
    }
}

impl Off {
    /// Each of the three with its name, scale and unit for a reader.
    fn parts(&self) -> [(&'static str, f64, f64, &'static str); 3] {
        [("the swing in stored gas", self.swing, 100.0, "%"), ("a customer's lowest pressure", self.low, 1.0, " Pa"), ("a station's work", self.work, 100.0, "%")]
    }

    /// What is further off than `allowed`, in words. `slack` is what the run judged against may itself be off by.
    fn over(&self, slack: &Off, allowed: &Off) -> Vec<String> {
        let rows = self.parts().into_iter().zip(slack.parts()).zip(allowed.parts());
        rows.filter(|(((_, off, ..), (_, slack, ..)), (_, most, ..))| off + slack > *most)
            .map(|(((what, off, scale, unit), (_, slack, ..)), (_, most, ..))| {
                let within = if slack > 0.0 { format!(", give or take {}{unit}", short(slack * scale)) } else { String::new() };
                let by = if off.is_finite() { format!("{}{unit}{within}", short(off * scale)) } else { "all of it".into() };
                format!("{what} is off by {by}, and {}{unit} is allowed", short(most * scale))
            })
            .collect()
    }

    fn report(&self) -> Result<Accuracy, Refused> {
        let percent = |v: f64| if v.is_finite() { num(100.0 * v).map(Some) } else { Ok(None) };
        Ok(Accuracy { swing_percent: percent(self.swing)?, lowest_pressure_pa: num(self.low)?, work_percent: percent(self.work)? })
    }
}

/// Three figures or so, for a sentence.
fn short(v: f64) -> String {
    match v.abs() {
        a if a >= 100.0 => format!("{v:.0}"),
        a if a >= 1.0 || a == 0.0 => format!("{v:.1}"),
        a if a >= 0.001 => format!("{v:.3}"),
        _ => format!("{v:.1e}"),
    }
}

/// How far a way is from the finer run.
#[derive(Clone, Debug, PartialEq)]
pub struct Accuracy {
    /// The swing in stored gas. `None` when the finer run has no swing and this has one.
    pub swing_percent: Option<CanonicalF64>,
    /// The worst of the customers' lowest pressures.
    pub lowest_pressure_pa: CanonicalF64,
    /// The worst station. `None` when it works in one of the two and not at all in the other.
    pub work_percent: Option<CanonicalF64>,
}

/// One way of working out the run.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// `R1` holds the settled state throughout. `R2` steps through the run (§13.13).
    pub rung: &'static str,
    /// The steps away from an event and just after one. `None` for `R1`.
    pub step_s: Option<CanonicalF64>,
    pub event_step_s: Option<CanonicalF64>,
    /// Whether the document asks for this one.
    pub own: bool,
    /// The work it takes beyond settling the start, which every way does.
    pub steps: usize,
    pub iterations: usize,
    /// `None` when it gave no answer.
    pub error: Option<Accuracy>,
    /// Why it was passed over. `None` for the one to use.
    pub why_not: Option<String>,
}

/// The cheapest way that is accurate enough, and every other with the reason it was passed over.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub allowed: Accuracy,
    /// Every way tried. The one to use is `ways[chosen]`.
    pub ways: Vec<Way>,
    pub chosen: usize,
    /// The finer run they were held against, and how far it still moved when made twice as fine.
    pub finer_step_s: CanonicalF64,
    pub finer_event_step_s: CanonicalF64,
    pub finer_cells: u32,
    pub finer_iterations: usize,
    pub finer_settled_to: Accuracy,
}

/// What the contract is about, from one run.
struct Seen {
    gas: f64,
    swing: f64,
    lows: Vec<f64>,
    work: Vec<f64>,
}

impl Seen {
    fn of(day: &Day, who: &[usize]) -> Seen {
        let gas = day.moments.first().map_or(0.0, |m| m.linepack);
        Seen { gas, swing: day.swing(), lows: who.iter().map(|i| day.lowest(*i).0).collect(), work: day.energy.clone() }
    }

    /// The settled state, held for the whole run.
    fn held(net: &Network, seconds: f64, who: &[usize]) -> Result<Seen, Refused> {
        let solver = Solver::new(net);
        let (state, _) = solver.steady(None)?;
        let work = solver.shafts(&state).iter().map(|w| w * seconds).collect();
        Ok(Seen { gas: solver.linepack(&state), swing: 0.0, lows: who.iter().map(|i| state.pressure[*i]).collect(), work })
    }

    fn off(&self, truth: &Seen) -> Off {
        // Gas or work this small beside the network's own is where the solver stops, not something that happened.
        let share = |got: f64, want: f64, least: f64| match (got - want).abs() {
            apart if apart <= least => 0.0,
            _ if want == 0.0 => f64::INFINITY,
            apart => apart / want.abs(),
        };
        let most = truth.work.iter().copied().fold(0.0, f64::max);
        Off {
            swing: share(self.swing, truth.swing, STILL * truth.gas),
            low: self.lows.iter().zip(&truth.lows).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max),
            work: self.work.iter().zip(&truth.work).map(|(a, b)| share(*a, *b, STILL * most)).fold(0.0, f64::max),
        }
    }
}

/// The same network with every pipe cut into `times` as many cells.
fn finer(net: &Network, times: u32) -> Network {
    let mut net = net.clone();
    for p in &mut net.pipes {
        p.cells *= times;
    }
    net
}

/// Everyone who takes gas at the start or at the end.
fn customers(start: &Network, end: &Network) -> Vec<usize> {
    let takes = |net: &Network, i: usize| matches!(net.places[i].boundary, Boundary::Flow(q) if q > 0.0);
    (0..start.places.len()).filter(|i| takes(start, *i) || takes(end, *i)).collect()
}

/// Tries every way of working out `events` on `net`, `own` among them, and picks the cheapest that keeps to `allowed`.
pub(crate) fn choose(net: &Network, events: &[Event], own: Plan, allowed: Off) -> Result<Choice, Refused> {
    net.check()?;
    if let Some(p) = net.pipes.iter().find(|p| p.cells > MOST_CELLS / FINER) {
        return Err(Refused::Unvalidated(format!(
            "judging a run takes {FINER} times the cells, and pipe {} already has {} of the {MOST_CELLS} a pipe may have",
            p.name, p.cells
        )));
    }
    let plan = Plan { step: own.step.min(STEP), event_step: own.event_step.min(EVENT_STEP), ..own };
    let cells = net.pipes.iter().map(|p| f64::from(p.cells * FINER)).sum::<f64>();
    // A step that isn't positive is `day`'s to refuse.
    if plan.step > 0.0 && cells * plan.length / plan.step > MOST_WORK {
        return Err(Refused::Unvalidated(format!(
            "judging this run takes a finer one of {:.0} steps on {cells:.0} cells, more work than this answers with. Ask about fewer hours",
            plan.length / plan.step
        )));
    }
    let truth = day(&finer(net, FINER), None, events, plan)?;
    let who = customers(net, &truth.network);
    let (seen, taken) = (Seen::of(&truth, &who), truth.receipt.iterations);
    let half = day(&finer(net, FINER / 2), None, events, Plan { step: 2.0 * plan.step, event_step: 2.0 * plan.event_step, ..plan })?;
    let slack = Seen::of(&half, &who).off(&seen);
    let nothing = Off { swing: 0.0, low: 0.0, work: 0.0 };
    let unsettled = slack.over(&nothing, &Off { swing: SETTLED * allowed.swing, low: SETTLED * allowed.low, work: SETTLED * allowed.work });
    if !unsettled.is_empty() {
        return Err(Refused::Unvalidated(format!(
            "no run here is fine enough to judge the others by. Halving the steps and cells of the finest still moved it: {}. Cut the pipes into shorter cells, or allow more",
            unsettled.join("; ")
        )));
    }

    let mut plans: Vec<Option<Plan>> = vec![None];
    plans.extend(STEPS.map(|(step, event_step)| Some(Plan { step, event_step, ..own })));
    if !plans.contains(&Some(own)) {
        plans.push(Some(own));
    }
    let mut ways = Vec::new();
    // The cheapest so far that is accurate enough: its place in `ways` and its iterations.
    let mut best: Option<(usize, usize)> = None;
    for plan in plans {
        let tried = match plan {
            None => Seen::held(net, own.length, &who).map(|seen| (seen, 0, 0)),
            Some(plan) => day(net, None, events, plan).map(|d| (Seen::of(&d, &who), d.receipt.steps, d.receipt.iterations)),
        };
        let mut way = Way {
            rung: if plan.is_some() { "R2" } else { "R1" },
            step_s: plan.map(|p| num(p.step)).transpose()?,
            event_step_s: plan.map(|p| num(p.event_step)).transpose()?,
            own: plan == Some(own),
            steps: 0,
            iterations: 0,
            error: None,
            why_not: None,
        };
        match tried {
            Ok((tried, steps, iterations)) => {
                let off = tried.off(&seen);
                let misses = off.over(&slack, &allowed);
                (way.steps, way.iterations, way.error) = (steps, iterations, Some(off.report()?));
                if misses.is_empty() {
                    if best.is_none_or(|(_, least)| iterations < least) {
                        best = Some((ways.len(), iterations));
                    }
                } else {
                    way.why_not = Some(misses.join("; "));
                }
            }
            Err(why) => way.why_not = Some(why.to_string()),
        }
        ways.push(way);
    }
    let Some((chosen, least)) = best else {
        let closest = ways.iter().max_by_key(|w| w.iterations).and_then(|w| w.why_not.as_deref()).unwrap_or_default();
        return Err(Refused::Unvalidated(format!("no steps tried are accurate enough on these cells: {closest}. Cut the pipes into shorter cells")));
    };
    for (i, way) in ways.iter_mut().enumerate().filter(|(_, w)| w.why_not.is_none()) {
        if i != chosen {
            way.why_not = Some(format!("accurate enough, but it takes {} iterations against {least}", way.iterations));
        }
    }
    Ok(Choice {
        allowed: allowed.report()?,
        ways,
        chosen,
        finer_step_s: num(plan.step)?,
        finer_event_step_s: num(plan.event_step)?,
        finer_cells: FINER,
        finer_iterations: taken,
        finer_settled_to: slack.report()?,
    })
}
