//! A network's day: steps of the solver landed on every event, with a record of what happened and how it was reached.

use crate::network::{Boundary, Device, Network};
use crate::solve::{Exact, Mode, Solver, State, Step, area};
use crate::{Binding, Refused};

/// The longest step away from an event, s, and the range θ may take within a day (D-15).
pub(crate) const LONGEST: f64 = 1_800.0;
pub(crate) const THETA: std::ops::RangeInclusive<f64> = 0.50..=0.55;
/// The most times one step may be halved before the run gives up.
pub(crate) const MOST_HALVINGS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    /// Gas taken out at a place, kg/s; negative puts it in.
    Demand { place: usize, flow: f64 },
    /// The pressure a place is held at, Pa.
    Supply { place: usize, pressure: f64 },
    /// The outlet pressure a station or regulator aims for, Pa.
    Outlet { link: usize, pressure: f64 },
    /// Stops a station, whose gas then runs through its bypass, or starts it again.
    Running { link: usize, on: bool },
    Valve { link: usize, open: bool },
    /// A new operating limit at a place, as after a change of class location. It changes what is allowed, not the gas.
    Limit { place: usize, pressure: f64 },
    /// A fault: a regulator jams open.
    StuckOpen { link: usize },
    /// A fault: a relief valve fails to lift.
    ReliefFails { place: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Event {
    /// Seconds from the start.
    pub(crate) at: f64,
    pub(crate) change: Change,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    /// Seconds.
    pub(crate) length: f64,
    pub(crate) step: f64,
    /// The step taken just after an event. Later steps double until they are back to `step`.
    pub(crate) event_step: f64,
    pub(crate) theta: f64,
}

/// With steps of 5 minutes, all of 240 made-up days like those in `tests/adequacy.rs` kept D-15's contract. With 15, one in
/// fifteen of the days on the Y missed its 1% of the day's swing.
impl Default for Plan {
    fn default() -> Plan {
        Plan { length: 86_400.0, step: 300.0, event_step: 30.0, theta: 0.55 }
    }
}

/// The network at one instant of the run.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moment {
    pub(crate) at: f64,
    pub(crate) linepack: f64,
    pub(crate) pressure: Vec<f64>,
    pub(crate) through: Vec<f64>,
    pub(crate) supply: Vec<f64>,
    pub(crate) shaft: Vec<f64>,
    pub(crate) modes: Vec<Mode>,
}

/// A time a place stood above its operating limit. The state is solved as it is, never held down to the limit (INV-HYD-13).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Excursion {
    pub(crate) place: String,
    pub(crate) start: f64,
    /// `None` when it had not ended by the end of the run.
    pub(crate) end: Option<f64>,
    pub(crate) peak: f64,
    pub(crate) limit: f64,
    pub(crate) cause: String,
    pub(crate) response: Vec<String>,
}

/// An event as the solver met it: the limits in force just before it and after the first step past it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Switch {
    pub(crate) at: f64,
    pub(crate) before: Vec<Mode>,
    pub(crate) after: Vec<Mode>,
}

/// How a run was reached: enough to repeat it and to judge it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Receipt {
    /// Of the network as it stood before any event.
    pub(crate) network: String,
    pub(crate) plan: Plan,
    pub(crate) steps: usize,
    pub(crate) iterations: usize,
    /// Steps shortened because an event had just happened, and steps halved because Newton had not settled. Never mixed.
    pub(crate) refined: usize,
    pub(crate) halved: usize,
    pub(crate) switches: Vec<Switch>,
    /// The worst share of the network's gas that any one step gained or lost.
    pub(crate) leak: f64,
    /// The worst equation left by any step, scaled to 1.
    pub(crate) gap: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Day {
    pub(crate) moments: Vec<Moment>,
    pub(crate) excursions: Vec<Excursion>,
    pub(crate) receipt: Receipt,
    /// Work done by each link's machine, J.
    pub(crate) energy: Vec<f64>,
    pub(crate) first: State,
    pub(crate) last: State,
    /// The network after every event.
    pub(crate) network: Network,
}

impl Day {
    /// The network at the end of the run. A run starts with one moment and only adds more.
    pub(crate) fn last_moment(&self) -> &Moment {
        &self.moments[self.moments.len() - 1]
    }

    /// The most gas in the pipes less the least, kg.
    pub(crate) fn swing(&self) -> f64 {
        let packs = || self.moments.iter().map(|m| m.linepack);
        packs().fold(f64::MIN, f64::max) - packs().fold(f64::MAX, f64::min)
    }

    /// The lowest pressure a place saw, and when.
    pub(crate) fn lowest(&self, place: usize) -> (f64, f64) {
        self.moments.iter().map(|m| (m.pressure[place], m.at)).fold((f64::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a })
    }

    /// Every place that fell below what its customer accepts, at its worst.
    pub(crate) fn short(&self) -> Vec<Binding> {
        let worst = |(i, p): (usize, &crate::network::Place)| {
            let gets = self.lowest(i).0;
            p.floor.filter(|f| gets < f * (1.0 - 1e-9)).map(|wants| Binding { at: p.name.clone(), limit: "delivery pressure".into(), wants, gets })
        };
        self.network.places.iter().enumerate().filter_map(worst).collect()
    }
}

/// Everyone who takes gas at some time in the run, or has a pressure to keep. One who is cut off during it still counts.
pub(crate) fn customers(net: &Network, events: &[Event]) -> Vec<usize> {
    let begins = |i: usize| events.iter().any(|e| matches!(e.change, Change::Demand { place, flow } if place == i && flow > 0.0));
    let takes = |i: usize| matches!(net.places[i].boundary, Boundary::Flow(q) if q > 0.0) || begins(i);
    (0..net.places.len()).filter(|i| net.places[*i].floor.is_some() || takes(*i)).collect()
}

fn unknown(what: &str) -> Refused {
    Refused::Model(format!("an event names {what} this network doesn't have"))
}

/// Applies one change. Commands are held to the operating limits; faults are not.
fn apply(net: &mut Network, change: Change) -> Result<String, Refused> {
    let place = |net: &Network, i: usize| net.places.get(i).map(|p| p.name.clone()).ok_or_else(|| unknown("a place"));
    let link = |net: &Network, i: usize| net.links.get(i).map(|l| l.name.clone()).ok_or_else(|| unknown("a link"));
    let wrong = |name: &str| Refused::Model(format!("{name} can't take that change"));
    let usable = |v: f64| if v.is_finite() && v > 0.0 { Ok(v) } else { Err(Refused::Model("an event has a pressure that isn't usable".into())) };
    Ok(match change {
        Change::Demand { place: i, flow } => {
            let name = place(net, i)?;
            match &mut net.places[i].boundary {
                Boundary::Flow(q) if flow.is_finite() => *q = flow,
                _ => return Err(wrong(&name)),
            }
            format!("demand at {name}")
        }
        Change::Supply { place: i, pressure } => {
            let name = place(net, i)?;
            match &mut net.places[i].boundary {
                Boundary::Pressure(p) => *p = usable(pressure)?,
                Boundary::Flow(_) => return Err(wrong(&name)),
            }
            format!("supply at {name}")
        }
        Change::Outlet { link: i, pressure } => {
            let name = link(net, i)?;
            match &mut net.links[i].device {
                Device::Station(s) => s.outlet = Some(usable(pressure)?),
                Device::Regulator { outlet, .. } => *outlet = usable(pressure)?,
                Device::Valve { .. } => return Err(wrong(&name)),
            }
            net.within(&net.links[i])?;
            format!("setpoint of {name}")
        }
        Change::Running { link: i, on } => {
            let name = link(net, i)?;
            match &mut net.links[i].device {
                Device::Station(s) => s.running = on,
                _ => return Err(wrong(&name)),
            }
            net.within(&net.links[i])?;
            format!("{} of {name}", if on { "restart" } else { "trip" })
        }
        Change::Valve { link: i, open: now } => {
            let name = link(net, i)?;
            match &mut net.links[i].device {
                Device::Valve { open, .. } => *open = now,
                _ => return Err(wrong(&name)),
            }
            format!("{} {name}", if now { "opening" } else { "closing" })
        }
        Change::Limit { place: i, pressure } => {
            let name = place(net, i)?;
            net.places[i].limit = Some(usable(pressure)?);
            format!("a new limit at {name}")
        }
        Change::StuckOpen { link: i } => {
            let name = link(net, i)?;
            match &mut net.links[i].device {
                Device::Regulator { stuck, .. } => *stuck = true,
                _ => return Err(wrong(&name)),
            }
            format!("{name} stuck open")
        }
        Change::ReliefFails { place: i } => {
            let name = place(net, i)?;
            match &mut net.places[i].relief {
                Some(r) => r.failed = true,
                None => return Err(wrong(&name)),
            }
            format!("the relief valve at {name} failing")
        }
    })
}

/// The flows just after an event. Pressure and the flow inside each pipe carry on, but the flow at a junction must balance
/// at once. The wave that a sudden change sends into each pipe there has one pressure, so each takes a share of the change
/// in proportion to its area (Joukowsky).
fn after(net: &Network, state: &State) -> State {
    let mut now = state.clone();
    let mut gap: Vec<f64> = net.places.iter().map(|p| if let Boundary::Flow(q) = p.boundary { -q } else { 0.0 }).collect();
    for (l, m) in net.links.iter().zip(&mut now.through) {
        if matches!(l.device, Device::Valve { open: false, .. }) {
            *m = 0.0;
        }
        gap[l.from] -= *m;
        gap[l.to] += *m;
    }
    let mut room = vec![0.0; net.places.len()];
    for (p, m) in net.pipes.iter().zip(&now.flow) {
        gap[p.from] -= m[0];
        gap[p.to] += m[p.last()];
        room[p.from] += area(p);
        room[p.to] += area(p);
    }
    for (p, m) in net.pipes.iter().zip(&mut now.flow) {
        for (v, k, sign) in [(p.from, 0, 1.0), (p.to, p.last(), -1.0)] {
            if matches!(net.places[v].boundary, Boundary::Flow(_)) {
                m[k] += sign * gap[v] * area(p) / room[v];
            }
        }
    }
    now
}

fn moment(solver: &Solver<'_>, at: f64, state: &State) -> Moment {
    Moment {
        at,
        linepack: solver.linepack(state),
        pressure: state.pressure.clone(),
        through: state.through.clone(),
        supply: state.supply.clone(),
        shaft: solver.shafts(state),
        modes: solver.modes(state),
    }
}

/// Runs `net` for `plan.length` seconds from `start`, or from its own steady state.
pub(crate) fn day(net: &Network, start: Option<&State>, events: &[Event], plan: Plan) -> Result<Day, Refused> {
    net.check()?;
    let sizes = [plan.length, plan.step, plan.event_step];
    if sizes.iter().any(|v| !v.is_finite() || *v <= 0.0) || plan.length > 400.0 * 86_400.0 {
        return Err(Refused::Model("a run needs a positive length of up to 400 days, and positive steps".into()));
    }
    if plan.step > LONGEST {
        return Err(Refused::StepTooLong(format!("steps within a day go up to {LONGEST} s, and this asks for {} s", plan.step)));
    }
    if !THETA.contains(&plan.theta) {
        return Err(Refused::Model(format!("θ must be from {} to {} within a day", THETA.start(), THETA.end())));
    }
    if !events.iter().all(|e| (0.0..plan.length).contains(&e.at)) || events.windows(2).any(|w| w[1].at < w[0].at) {
        return Err(Refused::Model("events must fall within the run, in order of time".into()));
    }
    let mut now = net.clone();
    let mut state = match start {
        Some(s) => s.clone(),
        None => Solver::new(net).steady(None)?.0,
    };
    let mut receipt = Receipt {
        network: net.digest(), plan, steps: 0, iterations: 0, refined: 0, halved: 0, switches: Vec::new(), leak: 0.0, gap: 0.0,
    };
    let first = state.clone();
    let mut moments = vec![moment(&Solver::new(net), 0.0, &state)];
    let mut excursions: Vec<Excursion> = Vec::new();
    watch(net, &moments[0], "the starting state", &mut excursions);
    let mut energy = vec![Exact::default(); net.links.len()];
    let (mut at, mut next, mut cause, mut stride) = (0.0, 0, "the starting state".to_owned(), plan.step);
    while at < plan.length {
        let mut switched = false;
        while next < events.len() && events[next].at <= at {
            cause = apply(&mut now, events[next].change)?;
            // A new limit holds from this moment, not from the end of the step that follows.
            if let Some(m) = moments.last() {
                watch(&now, m, &cause, &mut excursions);
            }
            // One that fails below its set pressure isn't lifted, so `watch` doesn't record it.
            if let Change::ReliefFails { place } = events[next].change {
                let what = "relief valve failed";
                for e in excursions.iter_mut().filter(|e| e.end.is_none() && e.place == now.places[place].name && !e.response.iter().any(|r| r == what)) {
                    e.response.push(what.into());
                }
            }
            next += 1;
            switched = true;
        }
        let solver = Solver::new(&now);
        if switched {
            receipt.switches.push(Switch { at, before: moments.last().map(|m| m.modes.clone()).unwrap_or_default(), after: Vec::new() });
            state = after(&now, &state);
            stride = plan.event_step.min(plan.step);
        }
        let until = events.get(next).map_or(plan.length, |e| e.at.min(plan.length));
        let mut seconds = stride.min(until - at);
        // Never leave a sliver of a step before an event.
        if until - at - seconds < 1e-6 * plan.step {
            seconds = until - at;
        }
        let mut halvings = 0;
        let (reached, work) = loop {
            match solver.settle(Some(Step { old: &state, seconds, theta: plan.theta }), &state) {
                Ok(done) => break done,
                Err(why @ (Refused::NoSolution(_) | Refused::Undecided(_) | Refused::Chatter { .. })) => {
                    if halvings == MOST_HALVINGS {
                        return Err(why);
                    }
                    halvings += 1;
                    seconds *= 0.5;
                }
                Err(why) => return Err(why),
            }
        };
        let landed = halvings == 0 && seconds == until - at;
        let then = if landed { until } else { at + seconds };
        let m = moment(&solver, then, &reached);
        let entered = |s: &State| s.supply.iter().sum::<f64>();
        let through = seconds * (plan.theta * entered(&reached) + (1.0 - plan.theta) * entering(&now, &state));
        let before = moments.last().map_or(0.0, |m| m.linepack);
        receipt.leak = receipt.leak.max(((m.linepack - before - through) / m.linepack).abs());
        receipt.gap = receipt.gap.max(work.gap);
        receipt.steps += 1;
        receipt.iterations += work.iterations;
        receipt.halved += halvings;
        if stride < plan.step {
            receipt.refined += 1;
        }
        if let Some(s) = receipt.switches.last_mut().filter(|s| s.after.is_empty()) {
            s.after.clone_from(&m.modes);
        }
        let old = solver.shafts(&state);
        for (sum, (a, b)) in energy.iter_mut().zip(old.iter().zip(&m.shaft)) {
            sum.add(seconds * (plan.theta * b + (1.0 - plan.theta) * a));
        }
        watch(&now, &m, &cause, &mut excursions);
        moments.push(m);
        state = reached;
        at = then;
        stride = (stride * 2.0).min(plan.step);
    }
    Ok(Day { moments, excursions, receipt, energy: energy.into_iter().map(Exact::total).collect(), first, last: state, network: now })
}

/// Gas entering through every boundary in `state`, counted at the pipe ends and links so that it is what the step used.
fn entering(net: &Network, state: &State) -> f64 {
    let mut sum = Exact::default();
    for (p, m) in net.pipes.iter().zip(&state.flow) {
        sum.add(m[0]);
        sum.add(-m[p.last()]);
    }
    sum.total()
}

/// Opens, follows and closes the record of each place above its limit.
fn watch(net: &Network, m: &Moment, cause: &str, all: &mut Vec<Excursion>) {
    for (p, v) in net.places.iter().zip(&m.pressure) {
        let Some(limit) = p.limit else { continue };
        let open = all.iter_mut().find(|e| e.end.is_none() && e.place == p.name);
        let above = *v > limit * (1.0 + 1e-9);
        let lifted = p.relief.filter(|r| *v > r.set).map(|r| if r.failed { "relief valve failed" } else { "relief valve open" });
        match (open, above) {
            (Some(e), true) => {
                e.peak = e.peak.max(*v);
                if let Some(what) = lifted.filter(|w| !e.response.iter().any(|r| r == w)) {
                    e.response.push(what.into());
                }
            }
            (Some(e), false) => e.end = Some(m.at),
            (None, true) => all.push(Excursion {
                place: p.name.clone(),
                start: m.at,
                end: None,
                peak: *v,
                limit,
                cause: cause.into(),
                response: lifted.map(|w| vec![w.to_owned()]).unwrap_or_default(),
            }),
            (None, false) => {}
        }
    }
}
