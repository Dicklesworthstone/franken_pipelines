//! The most gas one place can take while every customer keeps the pressure they need.

use crate::network::{Boundary, Device, Network};
use crate::solve::{Mode, Solver, State};
use crate::{Binding, Refused};

/// The search stops once it has the answer to this share.
pub(crate) const CLOSE: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Capacity {
    /// The most the place can take, kg/s, and what it was asked to take before.
    pub(crate) most: f64,
    pub(crate) asked: f64,
    /// What stops it taking more: places at their floor, and stations at the limit of their machines.
    pub(crate) binding: Vec<Binding>,
    pub(crate) state: State,
    pub(crate) solves: usize,
}

/// Raises the demand at `place` until some customer's pressure would fall below its floor, or no steady flow exists. Every
/// other demand stays as it is. The network must be able to carry the demand it starts with.
pub(crate) fn most(net: &Network, place: usize) -> Result<Capacity, Refused> {
    net.check()?;
    let Some(p) = net.places.get(place) else {
        return Err(Refused::Model("capacity needs a place in the network".into()));
    };
    let Boundary::Flow(asked) = p.boundary else {
        return Err(Refused::Model(format!("{} is held at a pressure, so its flow is an answer, not a demand", p.name)));
    };
    if asked < 0.0 {
        return Err(Refused::Model(format!("{} puts gas in; capacity is for a place that takes it out", p.name)));
    }
    let mut trial = net.clone();
    let mut solves = 0;
    let mut meets = |flow: f64, near: Option<&State>| -> Result<Result<State, Vec<Binding>>, Refused> {
        trial.places[place].boundary = Boundary::Flow(flow);
        solves += 1;
        let solver = Solver::new(&trial);
        match solver.balanced(near) {
            Ok((state, _, None)) => {
                let short = solver.short(&state);
                Ok(if short.is_empty() { Ok(state) } else { Err(short) })
            }
            // Too fast or too rough: the binding names the pipe and the value the trial reached.
            Ok((_, _, Some(excess))) => Ok(Err(vec![excess.binding()])),
            Err(Refused::Infeasible(why)) => Ok(Err(why)),
            Err(why) => Err(why),
        }
    };
    let mut state = meets(asked, None)?.map_err(Refused::Infeasible)?;
    let total: f64 = net.places.iter().map(|p| if let Boundary::Flow(q) = p.boundary { q.max(0.0) } else { 0.0 }).sum();
    let (mut low, mut step) = (asked, (0.25 * asked).max(0.05 * total).max(1.0));
    let (mut high, mut why) = loop {
        match meets(low + step, Some(&state))? {
            Ok(next) => {
                state = next;
                low += step;
                step *= 2.0;
            }
            Err(why) => break (low + step, why),
        }
        if low > 1e7 {
            return Err(Refused::Model("nothing in this network limits the flow; give its customers a lowest pressure".into()));
        }
    };
    while high - low > CLOSE * high {
        let middle = 0.5 * (low + high);
        match meets(middle, Some(&state))? {
            Ok(next) => {
                state = next;
                low = middle;
            }
            Err(new) => {
                high = middle;
                why = new;
            }
        }
    }
    trial.places[place].boundary = Boundary::Flow(low);
    let solver = Solver::new(&trial);
    let mut binding = why;
    for (link, (mode, shaft)) in trial.links.iter().zip(solver.modes(&state).into_iter().zip(solver.shafts(&state))) {
        if let Device::Station(s) = link.device {
            let ratio = state.pressure[link.to] / state.pressure[link.from];
            let at = |limit: &str, wants: Option<f64>, gets: f64| Binding { at: link.name.clone(), limit: limit.into(), wants: wants.unwrap_or(gets), gets };
            match mode {
                Mode::Power => binding.push(at("shaft power", s.power, shaft)),
                Mode::Ratio => binding.push(at("pressure ratio", s.ratio, ratio)),
                Mode::Inlet => binding.push(at("inlet pressure", s.inlet, state.pressure[link.from])),
                Mode::Open | Mode::Shut | Mode::Outlet => {}
            }
        }
    }
    Ok(Capacity { most: low, asked, binding, state, solves })
}
