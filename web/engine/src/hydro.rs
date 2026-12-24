//! Gas hydraulics: a network document in, the settled state, the day, or the most a place can take out.

use crate::{Answer, Args, Stop, json};
use fpline_core::numeric::CanonicalF64;
use fpline_hydro::{Model, Refused, Snapshot, Surge};

fn n(v: CanonicalF64) -> String {
    format!("{:?}", v.get())
}
fn maybe(v: Option<CanonicalF64>) -> String {
    v.map_or_else(|| "null".into(), n)
}
fn stop(why: Refused) -> Stop {
    Stop::refused(why.code(), why)
}
fn list<T>(items: &[T], each: impl Fn(&T) -> String) -> String {
    json::array(items.iter().map(each))
}

fn snapshot(s: &Snapshot) -> String {
    json::object([
        ("linepack_kg", n(s.linepack_kg)),
        ("places", list(&s.places, |p| json::object([("name", json::text(&p.name)), ("pressure_pa", n(p.pressure_pa)), ("enters_kg_s", n(p.enters_kg_s))]))),
        (
            "links",
            list(&s.links, |l| {
                json::object([("name", json::text(&l.name)), ("flow_kg_s", n(l.flow_kg_s)), ("shaft_w", n(l.shaft_w)), ("held_by", json::text(l.held_by))])
            }),
        ),
    ])
}

/// The first line says what to find: `steady`, `day`, `capacity PLACE` or `surge`. The rest is the document.
pub fn solve(mut args: Args) -> Answer {
    let what = args.text()?.to_owned();
    let text = args.lines().join("\n");
    if what == "surge" {
        let r = Surge::read(&text).and_then(|s| s.check()).map_err(stop)?;
        return Ok(json::object([
            ("before_pa", n(r.before_pa)),
            ("peak_pa", n(r.peak_pa)),
            ("limit_pa", n(r.limit_pa)),
            ("sudden_rise_pa", n(r.sudden_rise_pa)),
            ("echo_s", n(r.echo_s)),
        ]));
    }
    let model = Model::read(&text).map_err(stop)?;
    match what.split_once(' ').unwrap_or((&what, "")) {
        ("steady", "") => Ok(snapshot(&model.steady().map_err(stop)?)),
        ("day", "") => {
            let d = model.day().map_err(stop)?;
            let r = &d.receipt;
            Ok(json::object([
                ("start", snapshot(&d.start)),
                ("end", snapshot(&d.end)),
                ("swing_kg", n(d.swing_kg)),
                ("linepack_kg", list(&d.linepack_kg, |(hour, kg)| json::array([n(*hour), n(*kg)]))),
                ("pressures_pa", list(&d.pressures_pa, |(place, all)| json::array([json::text(place), list(all, |p| n(*p))]))),
                (
                    "lows",
                    list(&d.lows, |l| {
                        json::object([
                            ("place", json::text(&l.place)),
                            ("pressure_pa", n(l.pressure_pa)),
                            ("hour", n(l.hour)),
                            ("floor_pa", maybe(l.floor_pa)),
                            ("below_from_hour", maybe(l.below_from_hour)),
                        ])
                    }),
                ),
                ("stations", list(&d.stations, |s| json::object([("name", json::text(&s.name)), ("work_j", n(s.work_j)), ("fuel_dth", maybe(s.fuel_dth))]))),
                (
                    "excursions",
                    list(&d.excursions, |e| {
                        json::object([
                            ("place", json::text(&e.place)),
                            ("start_hour", n(e.start_hour)),
                            ("end_hour", maybe(e.end_hour)),
                            ("peak_pa", n(e.peak_pa)),
                            ("limit_pa", n(e.limit_pa)),
                            ("cause", json::text(&e.cause)),
                            ("response", list(&e.response, |r| json::text(r))),
                        ])
                    }),
                ),
                ("steps", r.steps.to_string()),
                ("iterations", r.iterations.to_string()),
                ("refined", r.refined.to_string()),
                ("halved", r.halved.to_string()),
                ("switches", list(&r.switches, |(hour, was, is)| json::array([n(*hour), list(was, |m| json::text(m)), list(is, |m| json::text(m))]))),
                ("worst_mass_error", n(r.worst_mass_error)),
                ("worst_residual", n(r.worst_residual)),
            ]))
        }
        ("capacity", place) if !place.is_empty() => {
            let c = model.capacity(place).map_err(stop)?;
            let binding = c.binding.iter().map(|b| {
                Ok(json::object([("at", json::text(&b.at)), ("limit", json::text(&b.limit)), ("needs", n(b.needs()?)), ("manages", n(b.manages()?))]))
            });
            let binding = json::array(binding.collect::<Result<Vec<_>, Refused>>().map_err(stop)?);
            Ok(json::object([("now_kg_s", n(c.now_kg_s)), ("most_kg_s", n(c.most_kg_s)), ("binding", binding), ("state", snapshot(&c.state))]))
        }
        _ => Err(Stop::bad(format!("unknown question {what}"))),
    }
}
