//! What a network is made of, and the checks it passes before anything is solved.

use crate::compressor::Machine;
use crate::friction::Drag;
use crate::gas::Gas;
use crate::{Binding, Refused};
use fpline_core::hash::Hasher;
use std::collections::BTreeSet;

/// The most places one network may have. The junction system is dense, so its work grows with the cube of this.
pub(crate) const MOST_PLACES: usize = 1_500;
/// The most cells one pipe may be cut into.
pub(crate) const MOST_CELLS: u32 = 2_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Boundary {
    /// Held at this pressure, Pa; whatever flow that takes is the answer.
    Pressure(f64),
    /// This much gas leaves here, kg/s. Negative where gas enters, zero at a plain junction.
    Flow(f64),
}

/// A valve that lets gas out when pressure passes `set`, `rate` kg/s for each Pa above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Relief {
    pub(crate) set: f64,
    pub(crate) rate: f64,
    pub(crate) failed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) name: String,
    /// Height above the sea, m.
    pub(crate) height: f64,
    pub(crate) boundary: Boundary,
    /// The lowest pressure the customer here accepts, Pa.
    pub(crate) floor: Option<f64>,
    /// The highest pressure allowed here, Pa: the operating limit, never a clamp on the answer.
    pub(crate) limit: Option<f64>,
    pub(crate) relief: Option<Relief>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pipe {
    pub(crate) name: String,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) length: f64,
    pub(crate) bore: f64,
    pub(crate) drag: Drag,
    /// The pipeline efficiency factor: friction is divided by its square. 1 for the plain law.
    pub(crate) efficiency: f64,
    pub(crate) cells: u32,
}

/// A compressor station works as hard as the tightest of its limits allows, and at least one must be given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Station {
    pub(crate) machine: Machine,
    /// The outlet pressure it aims for, Pa.
    pub(crate) outlet: Option<f64>,
    /// The largest ratio of outlet to inlet pressure.
    pub(crate) ratio: Option<f64>,
    /// The shaft power it has, W.
    pub(crate) power: Option<f64>,
    /// The lowest inlet pressure it may draw down to, Pa.
    pub(crate) inlet: Option<f64>,
    /// Tripped stations let gas run through their bypass.
    pub(crate) running: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Device {
    Station(Station),
    /// Holds its outlet at or below `outlet`. Stuck open, it passes whatever pressure reaches it.
    Regulator { outlet: f64, stuck: bool },
    /// Open, it loses `loss`·ṁ|ṁ|/ρ Pa, with ρ the mean of its two ends; shut, it passes nothing.
    Valve { open: bool, loss: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    pub(crate) name: String,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) device: Device,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Network {
    pub(crate) gas: Gas,
    pub(crate) places: Vec<Place>,
    pub(crate) pipes: Vec<Pipe>,
    pub(crate) links: Vec<Link>,
}

impl Pipe {
    /// The index of its last cell's far end.
    pub(crate) fn last(&self) -> usize {
        self.cells as usize
    }
}

fn model(why: impl Into<String>) -> Refused {
    Refused::Model(why.into())
}

#[cfg(test)]
impl Place {
    pub(crate) fn junction(name: &str) -> Place {
        Place { name: name.into(), height: 0.0, boundary: Boundary::Flow(0.0), floor: None, limit: None, relief: None }
    }
}

impl Network {
    /// Checks sizes, names and connections, and that every part of the network has a place whose pressure is held.
    pub(crate) fn check(&self) -> Result<(), Refused> {
        self.gas.check()?;
        let n = self.places.len();
        if !(2..=MOST_PLACES).contains(&n) {
            return Err(model(format!("a network needs 2 to {MOST_PLACES} places, and this one has {n}")));
        }
        if self.pipes.is_empty() {
            return Err(model("a network needs at least one pipe"));
        }
        let mut names = BTreeSet::new();
        let all = self.places.iter().map(|p| &p.name).chain(self.pipes.iter().map(|p| &p.name)).chain(self.links.iter().map(|l| &l.name));
        for name in all {
            if name.is_empty() || !names.insert(name) {
                return Err(model(format!("every place and element needs a name of its own, and `{name}` isn't one")));
            }
        }
        let positive = |v: f64| v.is_finite() && v > 0.0;
        for p in &self.places {
            let fine = p.height.is_finite()
                && match p.boundary {
                    Boundary::Pressure(v) => positive(v),
                    Boundary::Flow(v) => v.is_finite(),
                }
                && [p.floor, p.limit].iter().flatten().all(|v| positive(*v))
                && p.relief.is_none_or(|r| positive(r.set) && positive(r.rate));
            if !fine {
                return Err(model(format!("place {} has a value that isn't usable", p.name)));
            }
        }
        let ends = self.pipes.iter().map(|p| (&p.name, p.from, p.to)).chain(self.links.iter().map(|l| (&l.name, l.from, l.to)));
        for (name, from, to) in ends {
            if from >= n || to >= n || from == to {
                return Err(model(format!("{name} doesn't join two places")));
            }
        }
        for p in &self.pipes {
            let drag = match p.drag {
                Drag::Constant(f) => positive(f),
                Drag::Roughness(h) => h.is_finite() && h >= 0.0 && h < 0.05 * p.bore,
            };
            if !(positive(p.length) && positive(p.bore) && positive(p.efficiency) && drag && (1..=MOST_CELLS).contains(&p.cells)) {
                return Err(model(format!("pipe {} has a size that isn't usable", p.name)));
            }
        }
        for l in &self.links {
            let fine = match l.device {
                Device::Station(s) => {
                    let part = |v: f64| positive(v) && v <= 1.0;
                    let any = s.outlet.is_some() || s.ratio.is_some() || s.power.is_some();
                    let sizes = [s.outlet, s.power, s.inlet].iter().flatten().all(|v| positive(*v));
                    any && sizes && s.ratio.is_none_or(|r| r.is_finite() && r >= 1.0) && positive(s.machine.exponent)
                        && part(s.machine.efficiency) && part(s.machine.mechanical)
                        && s.machine.burns.is_none_or(|(rate, higher)| positive(rate) && (1.0..1.3).contains(&higher))
                }
                Device::Regulator { outlet, .. } => positive(outlet),
                Device::Valve { loss, .. } => loss.is_finite() && loss >= 0.0,
            };
            if !fine {
                return Err(model(format!("{} has a setting that isn't usable", l.name)));
            }
            self.within(l)?;
        }
        self.held()
    }

    /// A command may not aim above the operating limit where it delivers (P-02). A stuck regulator is a fault, not a
    /// command, so its pressure is left to be solved and recorded.
    pub(crate) fn within(&self, link: &Link) -> Result<(), Refused> {
        let aim = match link.device {
            Device::Station(Station { outlet: Some(v), running: true, .. }) | Device::Regulator { outlet: v, stuck: false } => v,
            _ => return Ok(()),
        };
        match self.places[link.to].limit {
            Some(limit) if aim > limit => {
                Err(Refused::AboveLimit(Binding { at: link.name.clone(), limit: "outlet setpoint".into(), wants: limit, gets: aim }))
            }
            _ => Ok(()),
        }
    }

    /// Every connected part needs a held pressure: without one the balance fixes only differences of pressure.
    fn held(&self) -> Result<(), Refused> {
        let mut group: Vec<usize> = (0..self.places.len()).collect();
        fn top(group: &mut [usize], mut i: usize) -> usize {
            while group[i] != i {
                group[i] = group[group[i]];
                i = group[i];
            }
            i
        }
        let ends = self.pipes.iter().map(|p| (p.from, p.to)).chain(self.links.iter().map(|l| (l.from, l.to)));
        for (a, b) in ends.collect::<Vec<_>>() {
            let (a, b) = (top(&mut group, a), top(&mut group, b));
            group[a.max(b)] = a.min(b);
        }
        let held: BTreeSet<usize> = (0..self.places.len())
            .filter(|i| matches!(self.places[*i].boundary, Boundary::Pressure(_)))
            .map(|i| top(&mut group, i))
            .collect();
        match (0..self.places.len()).find(|i| !held.contains(&top(&mut group, *i))) {
            Some(i) => Err(model(format!("nothing holds a pressure in the part of the network with {}", self.places[i].name))),
            None => Ok(()),
        }
    }

    /// A digest of every input, for the receipt.
    pub(crate) fn digest(&self) -> String {
        // `Debug` for f64 prints the shortest text that reads back as the same number, so no two networks share a text.
        let mut h = Hasher::new();
        h.update(format!("fpline-hydro.network/1 {self:?}").as_bytes());
        h.finalize().to_hex()
    }

    pub(crate) fn place(&self, name: &str) -> Option<usize> {
        self.places.iter().position(|p| p.name == name)
    }

    pub(crate) fn link(&self, name: &str) -> Option<usize> {
        self.links.iter().position(|l| l.name == name)
    }
}
