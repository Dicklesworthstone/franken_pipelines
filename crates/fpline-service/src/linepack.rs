//! BD-209, §13.16. Gas hydraulics over one pinned network document. The document gives pipes, stations, demands and the
//! day's events; `fpline-hydro` works out every pressure and flow. Nothing here is a measurement, and no answer binds.
use crate::daemon::{ServiceNode, ServiceReply};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_core::{Digest, WorldId, hash::hash, numeric::CanonicalF64};
use fpline_envelope::{JsonValue as J, json};
use fpline_hydro::{Accuracy, Binding, Choice, DailyChange, DayReport, EVIDENCE, Model, Refused, Snapshot, Surge, Way};
use std::collections::BTreeMap;

type Map = BTreeMap<String, J>;

pub(crate) struct Linepack {
    model: Model,
    digest: Digest,
}

/// Why a question has no answer: the engine's refusal, or a question this node cannot take.
enum Stop {
    Engine(Refused),
    Question(String),
}
impl From<Refused> for Stop {
    fn from(why: Refused) -> Self {
        Self::Engine(why)
    }
}

fn n(v: CanonicalF64) -> J {
    J::Number(v.get().to_string())
}
fn maybe(v: Option<CanonicalF64>) -> J {
    v.map_or(J::Null, n)
}
fn count(v: usize) -> J {
    J::Number(v.to_string())
}
fn object<const N: usize>(fields: [(&str, J); N]) -> J {
    J::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn list<T>(items: &[T], each: impl Fn(&T) -> J) -> J {
    J::Array(items.iter().map(each).collect())
}
/// Megapascals, for the line a person reads.
fn mpa(v: CanonicalF64) -> String {
    format!("{:.2} MPa", v.get() / 1e6)
}

fn snapshot(s: &Snapshot) -> J {
    object([
        ("linepack_kg", n(s.linepack_kg)),
        ("places", list(&s.places, |p| object([("place", J::string(&p.name)), ("pressure_pa", n(p.pressure_pa)), ("enters_kg_s", n(p.enters_kg_s))]))),
        (
            "links",
            list(&s.links, |l| {
                object([("link", J::string(&l.name)), ("flow_kg_s", n(l.flow_kg_s)), ("shaft_w", n(l.shaft_w)), ("held_by", J::string(l.held_by))])
            }),
        ),
    ])
}

fn bindings(all: &[Binding]) -> Result<J, Refused> {
    let each = |b: &Binding| {
        Ok(object([("at", J::string(&b.at)), ("limit", J::string(&b.limit)), ("needs", n(b.needs()?)), ("manages", n(b.manages()?))]))
    };
    all.iter().map(each).collect::<Result<_, Refused>>().map(J::Array)
}

fn day(d: &DayReport) -> Map {
    let r = &d.receipt;
    let words = |all: &[&str]| J::Array(all.iter().map(|w| J::string(*w)).collect());
    Map::from([
        ("start".into(), snapshot(&d.start)),
        ("end".into(), snapshot(&d.end)),
        ("swing_kg".into(), n(d.swing_kg)),
        ("all_floors_met".into(), J::Bool(d.all_met)),
        (
            "customers".into(),
            list(&d.lows, |l| {
                object([
                    ("place", J::string(&l.place)),
                    ("lowest_pressure_pa", n(l.pressure_pa)),
                    ("at_hour", n(l.hour)),
                    ("floor_pa", maybe(l.floor_pa)),
                    ("below_floor_from_hour", maybe(l.below_from_hour)),
                ])
            }),
        ),
        (
            "stations".into(),
            list(&d.stations, |s| object([("station", J::string(&s.name)), ("shaft_work_j", n(s.work_j)), ("fuel_dth", maybe(s.fuel_dth))])),
        ),
        (
            "excursions".into(),
            list(&d.excursions, |e| {
                object([
                    ("place", J::string(&e.place)),
                    ("start_hour", n(e.start_hour)),
                    ("end_hour", maybe(e.end_hour)),
                    ("peak_pa", n(e.peak_pa)),
                    ("limit_pa", n(e.limit_pa)),
                    ("cause", J::string(&e.cause)),
                    ("response", J::Array(e.response.iter().map(J::string).collect())),
                ])
            }),
        ),
        (
            "receipt".into(),
            object([
                ("network_digest", J::string(&r.network_digest)),
                ("theta", n(r.theta)),
                ("step_s", n(r.step_s)),
                ("event_step_s", n(r.event_step_s)),
                ("steps", count(r.steps)),
                ("newton_iterations", count(r.iterations)),
                ("steps_shortened_after_events", count(r.refined)),
                ("steps_halved_to_settle", count(r.halved)),
                (
                    "events",
                    list(&r.switches, |(hour, before, after)| object([("hour", n(*hour)), ("held_before", words(before)), ("held_after", words(after))])),
                ),
                ("worst_mass_error", n(r.worst_mass_error)),
                ("worst_residual", n(r.worst_residual)),
            ]),
        ),
    ])
}

fn accuracy(a: &Accuracy) -> J {
    object([
        ("swing_percent", maybe(a.swing_percent)),
        ("lowest_pressure_pa", n(a.lowest_pressure_pa)),
        ("work_percent", maybe(a.work_percent)),
    ])
}

fn way(w: &Way) -> J {
    object([
        ("rung", J::string(w.rung)),
        ("step_s", maybe(w.step_s)),
        ("event_step_s", maybe(w.event_step_s)),
        ("asked_for_by_document", J::Bool(w.own)),
        ("steps", count(w.steps)),
        ("newton_iterations", count(w.iterations)),
        ("error", w.error.as_ref().map_or(J::Null, accuracy)),
        ("passed_over_because", w.why_not.as_ref().map_or(J::Null, J::string)),
    ])
}

/// What to do about a choice, in a sentence or two.
fn advice(c: &Choice) -> String {
    let best = &c.ways[c.chosen];
    let Some((step, event_step)) = best.step_s.zip(best.event_step_s) else {
        return "nothing in this run moves the gas enough to matter, so its settled state is accurate enough.".into();
    };
    let own = c.ways.iter().find(|w| w.own).filter(|w| w.error.is_some()).map(|w| w.iterations);
    let steps = format!("steps of {} s, cut to {} s after an event,", step.get(), event_step.get());
    if best.own {
        return format!("the document's own {steps} are the cheapest that are accurate enough.");
    }
    let saved = own.map_or(String::new(), |own| format!(" against {own} for the document's own"));
    format!(
        "{steps} are the cheapest that are accurate enough: {} iterations{saved}. Its run line takes `step_s={} event_step_s={}`.",
        best.iterations,
        step.get(),
        event_step.get()
    )
}

fn daily_change(c: &DailyChange) -> J {
    object([
        ("change_kg", n(c.change_kg)),
        ("p05_kg", n(c.p05_kg)),
        ("p95_kg", n(c.p95_kg)),
        ("delivered_kg", n(c.delivered_kg)),
        ("p90_width_percent_of_delivered", n(c.width_percent)),
        ("detection_limit_percent", n(c.limit_percent)),
        ("daily_lauf", J::string(if c.loss_shows { "observable" } else { "not_observable" })),
        ("reason", if c.loss_shows { J::Null } else { J::string("below_detection") }),
        ("from", list(&c.from, |(what, kg)| object([("input", J::string(what)), ("moves_kg", n(*kg))]))),
        ("runs", count(c.runs)),
    ])
}

/// The day's change, how well it is known, and what that means for lost gas.
fn range(c: &DailyChange) -> String {
    let verdict = if c.loss_shows { "so a day's lost gas could show" } else { "so a day's lost gas can't be seen in it" };
    let most = c.from.first().map_or(String::new(), |(what, _)| format!(" The largest part of it is {what}."));
    format!(
        "Over the day that changes by {:.1} t, or anything from {:.1} to {:.1} t given what isn't known. That range is {:.2}% of the gas delivered, against a limit of {}%, {verdict}.{most}",
        c.change_kg.get() / 1e3,
        c.p05_kg.get() / 1e3,
        c.p95_kg.get() / 1e3,
        c.width_percent.get(),
        c.limit_percent.get()
    )
}

/// What a day meant for the customers, in a sentence.
fn customers(d: &DayReport) -> String {
    let short: Vec<String> = d
        .lows
        .iter()
        .filter_map(|l| {
            let (hour, floor) = (l.below_from_hour?, l.floor_pa?);
            Some(format!("{} falls below {} at hour {:.1} and reaches {}", l.place, mpa(floor), hour.get(), mpa(l.pressure_pa)))
        })
        .collect();
    if short.is_empty() { "Every customer keeps the pressure they need.".into() } else { format!("{}.", short.join("; ")) }
}

impl Linepack {
    fn text<'a>(args: &'a Map, key: &str) -> Result<&'a str, Stop> {
        args.get(key).and_then(J::as_str).filter(|s| !s.is_empty()).ok_or_else(|| Stop::Question(format!("Give --{key}.")))
    }

    fn answer(&self, verb: &str, args: &Map) -> Result<(Map, String), Stop> {
        let system = self.model.system();
        Ok(match verb {
            "linepack.solve.run" => {
                let d = self.model.day()?;
                let tonnes = |v: CanonicalF64| v.get() / 1e3;
                let human = format!(
                    "{system}: the line holds {:.0} t of gas and swings by {:.0} t over the run. {}",
                    tonnes(d.start.linepack_kg),
                    tonnes(d.swing_kg),
                    customers(&d)
                );
                (day(&d), human)
            }
            "linepack.whatif.run" => {
                let events = Self::text(args, "events")?;
                let mut changed = self.model.clone();
                for event in events.split(';').map(str::trim).filter(|e| !e.is_empty()) {
                    changed.add(&format!("at {event}"))?;
                }
                if changed == self.model {
                    return Err(Stop::Question("Give at least one event, such as `2 stop midway`.".into()));
                }
                let (planned, d) = (self.model.day()?, changed.day()?);
                // By name: the events may bring in a customer the plan doesn't have.
                let change = |b: &fpline_hydro::Low| {
                    let a = planned.lows.iter().find(|a| a.place == b.place);
                    let there = planned.pressures_pa.iter().filter(|(place, _)| *place == b.place).flat_map(|(_, all)| all);
                    object([
                        ("place", J::string(&b.place)),
                        ("planned_lowest_pa", maybe(there.copied().min_by(|x, y| x.get().total_cmp(&y.get())))),
                        ("changed_lowest_pa", n(b.pressure_pa)),
                        ("planned_below_floor_from_hour", maybe(a.and_then(|a| a.below_from_hour))),
                        ("changed_below_floor_from_hour", maybe(b.below_from_hour)),
                    ])
                };
                let mut data = day(&d);
                data.insert("events".into(), list(changed.events(), |e| object([("hour", n(e.hour)), ("event", J::string(&e.what))])));
                data.insert("against_plan".into(), list(&d.lows, change));
                (data, format!("{system} with {events}: {}", customers(&d)))
            }
            "linepack.inventory.get" => {
                let s = self.model.steady()?;
                let mut human = format!("{system} holds {:.0} t of gas when settled.", s.linepack_kg.get() / 1e3);
                let pipes = list(&s.pipes_kg, |(name, kg)| object([("pipe", J::string(name)), ("mass_kg", n(*kg))]));
                let mut data = Map::from([("linepack_kg".into(), n(s.linepack_kg)), ("pipes".into(), pipes)]);
                if args.contains_key("unsure") {
                    let c = self.model.daily_change(Self::text(args, "unsure")?)?;
                    human = format!("{human} {}", range(&c));
                    data.insert("daily_change".into(), daily_change(&c));
                }
                (data, human)
            }
            "linepack.contract.explain" => {
                let within = if args.contains_key("within") { Self::text(args, "within")? } else { "" };
                let c = self.model.choose(within)?;
                let data = Map::from([
                    ("allowed".into(), accuracy(&c.allowed)),
                    ("chosen".into(), way(&c.ways[c.chosen])),
                    ("passed_over".into(), J::Array(c.ways.iter().enumerate().filter(|(i, _)| *i != c.chosen).map(|(_, w)| way(w)).collect())),
                    (
                        "judged_against".into(),
                        object([
                            ("step_s", n(c.finer_step_s)),
                            ("event_step_s", n(c.finer_event_step_s)),
                            ("cells_to_one", J::unsigned(c.finer_cells.into())),
                            ("newton_iterations", count(c.finer_iterations)),
                            ("settled_to", accuracy(&c.finer_settled_to)),
                        ]),
                    ),
                ]);
                (data, format!("{system}: {}", advice(&c)))
            }
            "linepack.capacity.run" => {
                let place = Self::text(args, "place")?;
                let c = self.model.capacity(place)?;
                let mut held: Vec<String> = c.binding.iter().map(|b| format!("{} at {}", b.limit, b.at)).collect();
                held.dedup();
                let human = format!(
                    "{place} can take {:.1} kg/s, against {:.1} now. What stops it taking more: {}.",
                    c.most_kg_s.get(),
                    c.now_kg_s.get(),
                    held.join(", ")
                );
                let data = Map::from([
                    ("place".into(), J::string(place)),
                    ("now_kg_s".into(), n(c.now_kg_s)),
                    ("most_kg_s".into(), n(c.most_kg_s)),
                    ("binding_limits".into(), bindings(&c.binding)?),
                    ("state".into(), snapshot(&c.state)),
                ]);
                (data, human)
            }
            _ => {
                let r = Surge::read(&format!("surge {}", Self::text(args, "line")?))?.check()?;
                let human = format!(
                    "The valve sees {} at most, within its limit of {}. Shut at once it would add {}.",
                    mpa(r.peak_pa),
                    mpa(r.limit_pa),
                    mpa(r.sudden_rise_pa)
                );
                let data = Map::from([
                    ("before_pa".into(), n(r.before_pa)),
                    ("peak_pa".into(), n(r.peak_pa)),
                    ("limit_pa".into(), n(r.limit_pa)),
                    ("sudden_rise_pa".into(), n(r.sudden_rise_pa)),
                    ("echo_s".into(), n(r.echo_s)),
                    ("shut_s".into(), n(r.shut_s)),
                    ("steps".into(), J::unsigned(r.steps.into())),
                ]);
                (data, human)
            }
        })
    }
}

impl ServiceNode {
    /// Installs the network this node answers `linepack` questions about.
    pub fn install_linepack(&mut self, raw: &[u8], pin: Digest) -> Result<(), String> {
        if self.linepack.is_some() || raw.len() > json::MAX_BYTES || hash(raw) != pin {
            return Err("expected one network document that matches its digest".into());
        }
        if !matches!(self.sessions.active_world(), WorldId::Sim { .. } | WorldId::ShadowOperator { .. }) {
            return Err("a network document is for a simulation or an operator's shadow".into());
        }
        let text = std::str::from_utf8(raw).map_err(|_| "the network document isn't text".to_owned())?;
        self.linepack = Some(Linepack { model: Model::read(text).map_err(|e| e.to_string())?, digest: pin });
        Ok(())
    }

    pub(crate) fn run_linepack(&self, session: &VerifiedSession, verb: &str, args: &Map) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &e);
        }
        let takes: &[&str] = match verb {
            "linepack.whatif.run" => &["events"],
            "linepack.capacity.run" => &["place"],
            "linepack.surge.check" => &["line"],
            "linepack.contract.explain" => &["within"],
            "linepack.inventory.get" => &["unsure"],
            _ => &[],
        };
        if let Some(k) = args.keys().find(|k| !takes.contains(&k.as_str())) {
            return self.refuse(verb, 201, &format!("This question does not take --{k}."));
        }
        let Some(linepack) = &self.linepack else {
            return self.refuse(verb, 201, "No network document is installed on this node. Start the daemon with --linepack-network.");
        };
        match linepack.answer(verb, args) {
            Ok((mut data, human)) => {
                data.extend([
                    ("system".into(), J::string(linepack.model.system())),
                    ("world".into(), J::string(session.world.to_string())),
                    ("document_digest".into(), J::string(linepack.digest.to_hex())),
                    ("evidence_class".into(), J::string(EVIDENCE)),
                    ("binding".into(), J::Bool(false)),
                ]);
                self.reply_ok_latest(verb, data, human)
            }
            Err(Stop::Question(why)) => self.refuse(verb, 201, &why),
            Err(Stop::Engine(why)) => self.refuse(verb, why.code().unwrap_or(201), &why.to_string()),
        }
    }
}
