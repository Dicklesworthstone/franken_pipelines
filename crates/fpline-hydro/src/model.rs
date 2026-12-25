//! The network document, and the answers a caller reads.
//!
//! A document has one item to a line. The first word says what the item is, the next words name it and what it joins, and
//! the rest are `name=value` pairs, each naming its unit. `#` starts a comment.
//!
//! ```text
//! system SYS-EXAMPLE
//! gas molar_mass_kg_mol=0.0174 temperature_k=288.15 viscosity_pa_s=1.1e-5 z=0.88
//! place inlet pressure_pa=7.0e6
//! place town take_kg_s=60 floor_pa=4.0e6 limit_pa=7.2e6
//! place suction
//! place outlet
//! pipe west inlet suction length_m=80000 bore_m=0.8763 roughness_m=1.5e-5
//! station midway suction outlet outlet_pa=7.0e6 power_w=8.0e6
//! pipe east outlet town length_m=80000 bore_m=0.8763 roughness_m=1.5e-5
//! run hours=24
//! at 2 stop midway
//! at 4 start midway
//! ```

use crate::compressor::{Machine, fuel};
use crate::friction::Drag;
use crate::gas::{Compressibility, Gas};
use crate::moc::{Line, Window};
use crate::network::{Boundary, Device, Link, Network, Pipe, Place, Relief, Station};
use crate::run::{Change, Plan, day};
use crate::solve::{Mode, Solver, State};
use crate::{Binding, Refused, capacity, choice, run, unsure};
use fpline_core::numeric::CanonicalF64;
use std::collections::BTreeMap;

const HOUR: f64 = 3_600.0;
/// The longest cell a pipe is cut into when its line doesn't say, m.
const CELL: f64 = 5_000.0;
/// The most lines a document may have.
const MOST_LINES: usize = 20_000;

fn bad(why: impl Into<String>) -> Refused {
    Refused::Model(why.into())
}

/// A finite number for a caller. Adding zero turns −0 into 0.
pub(crate) fn num(v: f64) -> Result<CanonicalF64, Refused> {
    CanonicalF64::new(v + 0.0).map_err(|e| Refused::OutsideValidity(format!("an answer isn't a number: {e}")))
}

/// The `name=value` pairs of one line. Every pair must be used, so a misspelt name is an error and not a default.
struct Pairs<'a> {
    line: &'a str,
    all: BTreeMap<&'a str, &'a str>,
}

impl<'a> Pairs<'a> {
    fn of(line: &'a str, words: &[&'a str]) -> Result<Pairs<'a>, Refused> {
        let mut all = BTreeMap::new();
        for w in words {
            let (name, value) = w.split_once('=').ok_or_else(|| bad(format!("`{w}` should be name=value in: {line}")))?;
            if all.insert(name, value).is_some() {
                return Err(bad(format!("{name} is given twice in: {line}")));
            }
        }
        Ok(Pairs { line, all })
    }
    fn maybe(&mut self, name: &str) -> Result<Option<f64>, Refused> {
        self.all.remove(name).map(|v| number(v, self.line)).transpose()
    }
    fn or(&mut self, name: &str, usual: f64) -> Result<f64, Refused> {
        Ok(self.maybe(name)?.unwrap_or(usual))
    }
    fn need(&mut self, name: &str) -> Result<f64, Refused> {
        self.maybe(name)?.ok_or_else(|| bad(format!("{name} is missing in: {}", self.line)))
    }
    fn count(&mut self, name: &str) -> Result<Option<u32>, Refused> {
        let line = self.line;
        self.all.remove(name).map(|v| v.parse().map_err(|_| bad(format!("{name} should be a whole number in: {line}")))).transpose()
    }
    fn done(self) -> Result<(), Refused> {
        match self.all.keys().next() {
            Some(name) => Err(bad(format!("{name} isn't something this line takes: {}", self.line))),
            None => Ok(()),
        }
    }
}

fn number(word: &str, line: &str) -> Result<f64, Refused> {
    word.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| bad(format!("`{word}` should be a number in: {line}")))
}

/// The document's lines, split into words, without comments and blanks.
fn lines(text: &str) -> Result<Vec<(&str, Vec<&str>)>, Refused> {
    let all: Vec<_> = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter(|l| !l.is_empty())
        .map(|l| (l, l.split_whitespace().collect()))
        .collect();
    if all.len() > MOST_LINES { Err(bad(format!("a document has at most {MOST_LINES} lines"))) } else { Ok(all) }
}

fn machine(p: &mut Pairs<'_>) -> Result<Machine, Refused> {
    let burns = match (p.maybe("heat_rate_btu_hp_h")?, p.maybe("higher_to_lower")?) {
        (Some(rate), Some(higher)) => Some((rate, higher)),
        (None, None) => None,
        _ => return Err(bad(format!("fuel needs heat_rate_btu_hp_h and higher_to_lower: {}", p.line))),
    };
    Ok(Machine { exponent: p.or("polytropic", 4.0)?, efficiency: p.or("efficiency", 0.82)?, mechanical: p.or("mechanical", 1.0)?, burns })
}

/// Something that happens during the run, as the document writes it: `at 2 stop midway`.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Hours from the start.
    pub hour: CanonicalF64,
    pub what: String,
    inner: run::Event,
}

/// A network and the day planned for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    system: String,
    net: Network,
    plan: Plan,
    events: Vec<Event>,
}

impl Model {
    /// Reads a document and checks everything in it.
    pub fn read(text: &str) -> Result<Model, Refused> {
        let all = lines(text)?;
        let (mut system, mut gas, mut plan) = (None, None, None);
        let (mut places, mut pipes, mut links): (Vec<Place>, _, _) = (Vec::new(), Vec::new(), Vec::new());
        let mut seat = BTreeMap::new();
        for (line, words) in all.iter().filter(|(_, w)| w[0] == "place") {
            let name = *words.get(1).ok_or_else(|| bad(format!("a place needs a name: {line}")))?;
            let mut p = Pairs::of(line, &words[2..])?;
            let boundary = match (p.maybe("pressure_pa")?, p.maybe("take_kg_s")?) {
                (Some(_), Some(_)) => return Err(bad(format!("a place has a pressure or a flow, not both: {line}"))),
                (Some(v), None) => Boundary::Pressure(v),
                (None, v) => Boundary::Flow(v.unwrap_or(0.0)),
            };
            let relief = match (p.maybe("relief_pa")?, p.maybe("relief_kg_s_per_pa")?) {
                (Some(set), Some(rate)) => Some(Relief { set, rate, failed: false }),
                (None, None) => None,
                _ => return Err(bad(format!("a relief valve needs relief_pa and relief_kg_s_per_pa: {line}"))),
            };
            let place = Place { name: name.into(), height: p.or("height_m", 0.0)?, boundary, floor: p.maybe("floor_pa")?, limit: p.maybe("limit_pa")?, relief };
            p.done()?;
            if seat.insert(name, places.len()).is_some() {
                return Err(bad(format!("two places are called {name}")));
            }
            places.push(place);
        }
        for (line, words) in &all {
            if matches!(words[0], "pipe" | "station" | "regulator" | "valve") {
                let [_, name, from, to, rest @ ..] = words.as_slice() else {
                    return Err(bad(format!("this line needs a name and the two places it joins: {line}")));
                };
                let end = |w: &str| seat.get(w).copied().ok_or_else(|| bad(format!("no place is called {w}: {line}")));
                let (name, from, to, mut p) = ((*name).to_owned(), end(from)?, end(to)?, Pairs::of(line, rest)?);
                let device = match words[0] {
                    "pipe" => {
                        let length = p.need("length_m")?;
                        let drag = match (p.maybe("roughness_m")?, p.maybe("friction")?) {
                            (Some(v), None) => Drag::Roughness(v),
                            (None, Some(v)) => Drag::Constant(v),
                            _ => return Err(bad(format!("a pipe needs roughness_m or friction, and not both: {line}"))),
                        };
                        // Whole numbers of cells no longer than `CELL`; the checks that follow refuse a length out of range.
                        let cells = p.count("cells")?.unwrap_or_else(|| (1..=crate::network::MOST_CELLS).find(|n| f64::from(*n) * CELL >= length).unwrap_or(u32::MAX));
                        pipes.push(Pipe { name, from, to, length, bore: p.need("bore_m")?, drag, efficiency: p.or("efficiency", 1.0)?, cells });
                        p.done()?;
                        continue;
                    }
                    "station" => Device::Station(Station {
                        machine: machine(&mut p)?,
                        outlet: p.maybe("outlet_pa")?,
                        ratio: p.maybe("ratio")?,
                        power: p.maybe("power_w")?,
                        inlet: p.maybe("inlet_pa")?,
                        running: true,
                    }),
                    "regulator" => Device::Regulator { outlet: p.need("outlet_pa")?, stuck: false },
                    _ => {
                        let open = match p.all.remove("open") {
                            None | Some("yes") => true,
                            Some("no") => false,
                            Some(_) => return Err(bad(format!("open should be yes or no: {line}"))),
                        };
                        Device::Valve { open, loss: p.or("loss", 0.0)? }
                    }
                };
                p.done()?;
                links.push(Link { name, from, to, device });
                continue;
            }
            match words[0] {
                "place" | "at" => {}
                "system" if system.is_none() && words.len() == 2 => system = Some(words[1].to_owned()),
                "gas" if gas.is_none() => {
                    let mut p = Pairs::of(line, &words[1..])?;
                    let compressibility = match p.maybe("z")? {
                        Some(z) => Compressibility::Constant(z),
                        None => Compressibility::PengRobinson {
                            critical_temperature: p.need("critical_temperature_k")?,
                            critical_pressure: p.need("critical_pressure_pa")?,
                            acentric: p.need("acentric")?,
                        },
                    };
                    gas = Some(Gas {
                        molar_mass: p.need("molar_mass_kg_mol")?,
                        temperature: p.need("temperature_k")?,
                        viscosity: p.need("viscosity_pa_s")?,
                        compressibility,
                    });
                    p.done()?;
                }
                "run" if plan.is_none() => {
                    let (mut p, usual) = (Pairs::of(line, &words[1..])?, Plan::default());
                    plan = Some(Plan {
                        length: p.or("hours", 24.0)? * HOUR,
                        step: p.or("step_s", usual.step)?,
                        event_step: p.or("event_step_s", usual.event_step)?,
                        theta: p.or("theta", usual.theta)?,
                    });
                    p.done()?;
                }
                _ => return Err(bad(format!("this line isn't understood, or repeats one that may appear once: {line}"))),
            }
        }
        let net = Network { gas: gas.ok_or_else(|| bad("the document needs a gas line"))?, places, pipes, links };
        net.check()?;
        let system = system.ok_or_else(|| bad("the document needs a system line"))?;
        let mut model = Model { system, net, plan: plan.unwrap_or_default(), events: Vec::new() };
        for (line, _) in all.iter().filter(|(_, w)| w[0] == "at") {
            model.add(line)?;
        }
        Ok(model)
    }

    /// Adds one more event, written as the document writes it.
    pub fn add(&mut self, line: &str) -> Result<(), Refused> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let ["at", hour, what, name, rest @ ..] = words.as_slice() else {
            return Err(bad(format!("an event reads `at HOUR WHAT NAME`: {line}")));
        };
        let (hour, rest) = (number(hour, line)?, rest.iter().map(|w| number(w, line)).collect::<Result<Vec<f64>, _>>()?);
        let place = || self.net.place(name).ok_or_else(|| bad(format!("no place is called {name}: {line}")));
        let link = || self.net.link(name).ok_or_else(|| bad(format!("no station, regulator or valve is called {name}: {line}")));
        let change = match (*what, rest.as_slice()) {
            ("take", [flow]) => Change::Demand { place: place()?, flow: *flow },
            ("pressure", [pressure]) => Change::Supply { place: place()?, pressure: *pressure },
            ("limit", [pressure]) => Change::Limit { place: place()?, pressure: *pressure },
            ("jam-relief", []) => Change::ReliefFails { place: place()? },
            ("outlet", [pressure]) => Change::Outlet { link: link()?, pressure: *pressure },
            ("stop", []) => Change::Running { link: link()?, on: false },
            ("start", []) => Change::Running { link: link()?, on: true },
            ("open", []) => Change::Valve { link: link()?, open: true },
            ("shut", []) => Change::Valve { link: link()?, open: false },
            ("jam-open", []) => Change::StuckOpen { link: link()? },
            _ => return Err(bad(format!("this event isn't understood: {line}"))),
        };
        let event = Event { hour: num(hour)?, what: words[2..].join(" "), inner: run::Event { at: hour * HOUR, change } };
        // Events at the same moment keep the order they were given in.
        let at = self.events.partition_point(|e| e.inner.at <= event.inner.at);
        self.events.insert(at, event);
        Ok(())
    }

    #[must_use]
    pub fn system(&self) -> &str {
        &self.system
    }

    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The names of the places that take gas out.
    pub fn customers(&self) -> impl Iterator<Item = &str> {
        self.net.places.iter().filter(|p| matches!(p.boundary, Boundary::Flow(q) if q > 0.0)).map(|p| p.name.as_str())
    }

    /// The network settled, before any event. A customer left below their floor is a refusal that names them.
    pub fn steady(&self) -> Result<Snapshot, Refused> {
        let solver = Solver::new(&self.net);
        let (state, _) = solver.steady(None)?;
        let short = solver.short(&state);
        if short.is_empty() { self.snapshot(&solver, &state) } else { Err(Refused::Infeasible(short)) }
    }

    fn snapshot(&self, solver: &Solver<'_>, state: &State) -> Result<Snapshot, Refused> {
        let (modes, shafts) = (solver.modes(state), solver.shafts(state));
        let place = |(p, (pressure, supply)): (&Place, (&f64, &f64))| {
            Ok(PlaceReading { name: p.name.clone(), pressure_pa: num(*pressure)?, enters_kg_s: num(*supply)? })
        };
        let link = |(i, l): (usize, &Link)| {
            Ok(LinkReading {
                name: l.name.clone(),
                flow_kg_s: num(state.through[i])?,
                shaft_w: num(shafts[i])?,
                held_by: modes[i].word(),
            })
        };
        let all = |(p, m): (&Pipe, f64)| Ok((p.name.clone(), num(m)?));
        Ok(Snapshot {
            places: self.net.places.iter().zip(state.pressure.iter().zip(&state.supply)).map(place).collect::<Result<_, Refused>>()?,
            links: self.net.links.iter().enumerate().map(link).collect::<Result<_, Refused>>()?,
            linepack_kg: num(solver.linepack(state))?,
            pipes_kg: self.net.pipes.iter().zip(solver.each(state)).map(all).collect::<Result<_, Refused>>()?,
        })
    }

    /// Runs the planned day from the settled network.
    pub fn day(&self) -> Result<DayReport, Refused> {
        let events: Vec<run::Event> = self.events.iter().map(|e| e.inner).collect();
        let d = day(&self.net, None, &events, self.plan)?;
        let r = &d.receipt;
        let short = d.short();
        let low = |(i, p): (usize, &Place)| -> Result<Low, Refused> {
            let (pressure, at) = d.lowest(i);
            let below = p.floor.and_then(|floor| d.moments.iter().find(|m| m.pressure[i] < floor * (1.0 - 1e-9)).map(|m| m.at / HOUR));
            Ok(Low {
                place: p.name.clone(),
                pressure_pa: num(pressure)?,
                hour: num(at / HOUR)?,
                floor_pa: p.floor.map(num).transpose()?,
                below_from_hour: below.map(num).transpose()?,
            })
        };
        let excursion = |e: &run::Excursion| -> Result<Excursion, Refused> {
            Ok(Excursion {
                place: e.place.clone(),
                start_hour: num(e.start / HOUR)?,
                end_hour: e.end.map(|t| num(t / HOUR)).transpose()?,
                peak_pa: num(e.peak)?,
                limit_pa: num(e.limit)?,
                cause: e.cause.clone(),
                response: e.response.clone(),
            })
        };
        let work = |(l, joules): (&Link, &f64)| {
            let Device::Station(s) = l.device else { return None };
            // `fuel` takes a power over hours: a day's work is one watt-hour for every 3,600 J.
            let burnt = s.machine.burns.map(|(rate, higher)| num(fuel(joules / HOUR, 1.0, rate, higher).1)).transpose();
            Some(num(*joules).and_then(|work_j| Ok(StationDay { name: l.name.clone(), work_j, fuel_dth: burnt? })))
        };
        let customer = |(_, p): &(usize, &Place)| matches!(p.boundary, Boundary::Flow(q) if q > 0.0);
        let through = |(i, p): (usize, &Place)| -> Result<(String, Vec<CanonicalF64>), Refused> {
            Ok((p.name.clone(), d.moments.iter().map(|m| num(m.pressure[i])).collect::<Result<_, _>>()?))
        };
        let words = |m: &[Mode]| m.iter().map(|m| m.word()).collect();
        Ok(DayReport {
            start: self.snapshot(&Solver::new(&self.net), &d.first)?,
            end: self.snapshot(&Solver::new(&d.network), &d.last)?,
            swing_kg: num(d.swing())?,
            linepack_kg: d.moments.iter().map(|m| Ok((num(m.at / HOUR)?, num(m.linepack)?))).collect::<Result<_, Refused>>()?,
            pressures_pa: d.network.places.iter().enumerate().map(through).collect::<Result<_, _>>()?,
            lows: d.network.places.iter().enumerate().filter(customer).map(low).collect::<Result<_, _>>()?,
            all_met: short.is_empty(),
            stations: d.network.links.iter().zip(&d.energy).filter_map(work).collect::<Result<_, _>>()?,
            excursions: d.excursions.iter().map(excursion).collect::<Result<_, _>>()?,
            receipt: Receipt {
                network_digest: r.network.clone(),
                theta: num(r.plan.theta)?,
                step_s: num(r.plan.step)?,
                event_step_s: num(r.plan.event_step)?,
                steps: r.steps,
                iterations: r.iterations,
                refined: r.refined,
                halved: r.halved,
                switches: r.switches.iter().map(|s| Ok((num(s.at / HOUR)?, words(&s.before), words(&s.after)))).collect::<Result<_, Refused>>()?,
                worst_mass_error: num(r.leak)?,
                worst_residual: num(r.gap)?,
            },
        })
    }

    /// The cheapest way to work out the planned run that is accurate enough, and why every other way was passed over.
    ///
    /// `within` says how far off an answer may be, as `swing_percent=1 pressure_pa=50000 work_percent=1`: the swing in stored
    /// gas, any customer's lowest pressure and any station's work. Those are D-15's values, kept for any it leaves out. The
    /// choice is measured on this network and these events, so other events need their own.
    pub fn choose(&self, within: &str) -> Result<choice::Choice, Refused> {
        let words: Vec<&str> = within.split_whitespace().collect();
        let (mut p, usual) = (Pairs::of(within, &words)?, choice::Off::default());
        let mut most = |name: &str, usual: f64, scale: f64| -> Result<f64, Refused> {
            match p.maybe(name)? {
                Some(v) if v > 0.0 => Ok(v / scale),
                Some(_) => Err(bad(format!("{name} has to be more than nothing in: {within}"))),
                None => Ok(usual),
            }
        };
        let allowed = choice::Off {
            swing: most("swing_percent", usual.swing, 100.0)?,
            low: most("pressure_pa", usual.low, 1.0)?,
            work: most("work_percent", usual.work, 100.0)?,
        };
        p.done()?;
        let events: Vec<run::Event> = self.events.iter().map(|e| e.inner).collect();
        choice::choose(&self.net, &events, self.plan, allowed)
    }

    /// How well the day's change in stored gas is known, and whether a day's lost gas would show in it.
    ///
    /// `how` gives half the width of the range each kind of input lies in nine times out of ten, as `pressure_pa=20000
    /// drift_pa=50000 take_percent=1 efficiency_percent=5 temperature_k=2`: every held pressure all day, how far it has moved
    /// by the end of the day, what every customer takes, every pipe's efficiency and the gas temperature. One left out is
    /// taken as exact. The range is of this model's inputs alone. It leaves out what the model itself gets wrong.
    pub fn daily_change(&self, how: &str) -> Result<unsure::DailyChange, Refused> {
        let words: Vec<&str> = how.split_whitespace().collect();
        let mut p = Pairs::of(how, &words)?;
        let mut half = |name: &str, scale: f64| -> Result<f64, Refused> {
            match p.maybe(name)? {
                Some(v) if v < 0.0 => Err(bad(format!("{name} can't be less than nothing in: {how}"))),
                v => Ok(v.unwrap_or(0.0) / scale),
            }
        };
        let unsure = unsure::Unsure {
            pressure: half("pressure_pa", 1.0)?,
            drift: half("drift_pa", 1.0)?,
            take: half("take_percent", 100.0)?,
            efficiency: half("efficiency_percent", 100.0)?,
            temperature: half("temperature_k", 1.0)?,
        };
        p.done()?;
        let events: Vec<run::Event> = self.events.iter().map(|e| e.inner).collect();
        unsure::judge(&self.net, &events, self.plan, &unsure)
    }

    /// The most `place` can take while every customer keeps their floor, and what stops it taking more.
    pub fn capacity(&self, place: &str) -> Result<CapacityReport, Refused> {
        let at = self.net.place(place).ok_or_else(|| bad(format!("no place is called {place}")))?;
        let c = capacity::most(&self.net, at)?;
        let mut most = self.net.clone();
        most.places[at].boundary = Boundary::Flow(c.most);
        let mut binding: Vec<Binding> = c.binding;
        binding.dedup();
        Ok(CapacityReport {
            place: place.to_owned(),
            now_kg_s: num(c.asked)?,
            most_kg_s: num(c.most)?,
            binding,
            state: self.snapshot(&Solver::new(&most), &c.state)?,
        })
    }
}

impl Binding {
    /// The limit's value, SI.
    pub fn needs(&self) -> Result<CanonicalF64, Refused> {
        num(self.wants)
    }
    /// The value the network manages, SI.
    pub fn manages(&self) -> Result<CanonicalF64, Refused> {
        num(self.gets)
    }
}

impl Mode {
    /// What holds a link, in the words of the answer.
    fn word(self) -> &'static str {
        match self {
            Mode::Open => "open",
            Mode::Shut => "shut",
            Mode::Outlet => "outlet-pressure",
            Mode::Ratio => "pressure-ratio",
            Mode::Power => "shaft-power",
            Mode::Inlet => "inlet-pressure",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceReading {
    pub name: String,
    pub pressure_pa: CanonicalF64,
    /// Gas entering the network here. Negative where it leaves.
    pub enters_kg_s: CanonicalF64,
}

/// A station, regulator or valve.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkReading {
    pub name: String,
    pub flow_kg_s: CanonicalF64,
    /// Zero for anything but a working station.
    pub shaft_w: CanonicalF64,
    /// The limit that sets its flow: `outlet-pressure`, `pressure-ratio`, `shaft-power`, `inlet-pressure`, `open` or `shut`.
    pub held_by: &'static str,
}

/// The whole network at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub places: Vec<PlaceReading>,
    pub links: Vec<LinkReading>,
    pub linepack_kg: CanonicalF64,
    /// The gas inside each pipe.
    pub pipes_kg: Vec<(String, CanonicalF64)>,
}

/// The lowest pressure one customer saw.
#[derive(Clone, Debug, PartialEq)]
pub struct Low {
    pub place: String,
    pub pressure_pa: CanonicalF64,
    pub hour: CanonicalF64,
    /// The least they accept, and the hour they first got less.
    pub floor_pa: Option<CanonicalF64>,
    pub below_from_hour: Option<CanonicalF64>,
}

/// A time a place stood above its operating limit. The pressure is solved as it is, never held down to the limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Excursion {
    pub place: String,
    pub start_hour: CanonicalF64,
    /// `None` when it had not ended by the end of the run.
    pub end_hour: Option<CanonicalF64>,
    pub peak_pa: CanonicalF64,
    pub limit_pa: CanonicalF64,
    pub cause: String,
    pub response: Vec<String>,
}

/// How a run was reached: enough to repeat it and to judge it.
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub network_digest: String,
    pub theta: CanonicalF64,
    pub step_s: CanonicalF64,
    pub event_step_s: CanonicalF64,
    pub steps: usize,
    pub iterations: usize,
    /// Steps shortened because an event had just happened, and steps halved because the solver had not settled.
    pub refined: usize,
    pub halved: usize,
    /// Each event's hour, with what held every link just before it and just after.
    pub switches: Vec<(CanonicalF64, Vec<&'static str>, Vec<&'static str>)>,
    /// The worst share of the network's gas that one step gained or lost, and the worst equation left, scaled to 1.
    pub worst_mass_error: CanonicalF64,
    pub worst_residual: CanonicalF64,
}

/// What one station did over the run.
#[derive(Clone, Debug, PartialEq)]
pub struct StationDay {
    pub name: String,
    /// The work at its shaft.
    pub work_j: CanonicalF64,
    /// The gas its driver burnt, on the higher heating value, when the document gives its heat rate.
    pub fuel_dth: Option<CanonicalF64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayReport {
    pub start: Snapshot,
    pub end: Snapshot,
    /// The most gas in the pipes during the run, less the least.
    pub swing_kg: CanonicalF64,
    /// The gas in the pipes at the end of every step, by hour.
    pub linepack_kg: Vec<(CanonicalF64, CanonicalF64)>,
    /// Every place's pressure at those same hours.
    pub pressures_pa: Vec<(String, Vec<CanonicalF64>)>,
    /// Every customer's lowest pressure.
    pub lows: Vec<Low>,
    /// Whether every customer kept their floor all day.
    pub all_met: bool,
    pub stations: Vec<StationDay>,
    pub excursions: Vec<Excursion>,
    pub receipt: Receipt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CapacityReport {
    pub place: String,
    pub now_kg_s: CanonicalF64,
    pub most_kg_s: CanonicalF64,
    pub binding: Vec<Binding>,
    pub state: Snapshot,
}

/// A valve closing at the end of one liquid line that a tank feeds (§13.10). It is written on one line:
///
/// `surge length_m=10500 bore_m=0.5 wave_m_s=1050 density_kg_m3=850 friction=0.02 head_m=400 speed_m_s=2 shut_s=30
/// limit_pa=5.0e6 vapour_pa=5.0e4`
///
/// `limit_pa` is above the pressure of the air, as a gauge reads it. `vapour_pa` is the pressure at which the liquid boils
/// as warm as it is, counted from a vacuum: under 1e5 for crude and motor fuels, and 7e5 or more for propane.
#[derive(Clone, Debug, PartialEq)]
pub struct Surge {
    line: Line,
    shut: f64,
    limit: f64,
    vapour: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurgeReport {
    /// The pressure at the valve before it moves, and the highest it reaches.
    pub before_pa: CanonicalF64,
    pub peak_pa: CanonicalF64,
    pub limit_pa: CanonicalF64,
    /// The rise if the valve shut at once, ρ·a·v.
    pub sudden_rise_pa: CanonicalF64,
    /// The time a wave takes to reach the tank and come back. A valve that shuts faster feels the whole sudden rise.
    pub echo_s: CanonicalF64,
    pub shut_s: CanonicalF64,
    pub steps: u32,
}

impl Surge {
    pub fn read(text: &str) -> Result<Surge, Refused> {
        let all = lines(text)?;
        let [(line, words)] = all.as_slice() else { return Err(bad("a surge is written on one line")) };
        if words[0] != "surge" {
            return Err(bad(format!("a surge line starts with `surge`: {line}")));
        }
        let mut p = Pairs::of(line, &words[1..])?;
        let surge = Surge {
            line: Line {
                length: p.need("length_m")?,
                bore: p.need("bore_m")?,
                wave: p.need("wave_m_s")?,
                density: p.need("density_kg_m3")?,
                friction: p.need("friction")?,
                head: p.need("head_m")?,
                speed: p.need("speed_m_s")?,
            },
            shut: p.need("shut_s")?,
            limit: p.need("limit_pa")?,
            vapour: p.need("vapour_pa")?,
        };
        p.done()?;
        if surge.shut < 0.0 || surge.limit <= 0.0 || surge.vapour <= 0.0 {
            return Err(bad(format!("shut_s can't be negative, and limit_pa and vapour_pa must be positive: {line}")));
        }
        Ok(surge)
    }

    /// Follows the wave, the valve closing evenly over its time. A peak above the limit is refused (FPLINE-REF-490), and so
    /// is a wave that would take the line below the pressure of the air, or below the pressure at which the liquid boils if
    /// that is higher, as it is for propane (FPLINE-REF-230). The liquid can part there, and the blow when it closes up again
    /// can pass any peak found here.
    pub fn check(&self) -> Result<SurgeReport, Refused> {
        const CELLS: u32 = 200;
        const AIR: f64 = 101_325.0;
        let line = &self.line;
        let echo = 2.0 * line.length / line.wave;
        // The pressure peaks while the valve closes or within the next echo.
        let window = Window {
            trigger: "a valve closing".into(),
            cells: CELLS,
            step: line.length / f64::from(CELLS) / line.wave,
            length: self.shut + 2.0 * echo,
            budget: 2_000_000,
        };
        let h = window.run(line, |t| if self.shut > 0.0 { 1.0 - t / self.shut } else { 0.0 })?;
        // Heads count from the pressure of the air. A liquid that boils above it parts while a gauge still reads a pressure.
        let boils = (self.vapour - AIR) / (line.density * crate::GRAVITY);
        let (floor, what) = if boils > 0.0 { (boils, "at which it boils") } else { (0.0, "of the air") };
        if h.valve[0] < floor {
            return Err(bad("the liquid would already boil at the valve before it shuts"));
        }
        let before = h.valve[0] * line.density * crate::GRAVITY;
        let peak = before + h.rise;
        if peak > self.limit {
            return Err(Refused::AboveLimit(Binding { at: "the valve".into(), limit: "surge pressure".into(), wants: self.limit, gets: peak }));
        }
        if h.low < floor {
            return Err(Refused::Unvalidated(format!(
                "the wave coming back would pull the line {:.0} m below the pressure {what}, where the liquid can boil and part. The blow when it closes up isn't worked out here",
                floor - h.low
            )));
        }
        Ok(SurgeReport {
            before_pa: num(before)?,
            peak_pa: num(peak)?,
            limit_pa: num(self.limit)?,
            sudden_rise_pa: num(crate::moc::joukowsky(line.density, line.wave, line.speed))?,
            echo_s: num(echo)?,
            shut_s: num(self.shut)?,
            steps: h.steps,
        })
    }
}
