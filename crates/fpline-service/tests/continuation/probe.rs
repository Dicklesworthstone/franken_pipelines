//! Scorer-side production path. The independent cash oracle and expected
//! answers are only opened by the comparing process.
use super::{Check, V, controls};
use fpline_gym_scored::continuation::*;
use fpline_units::rational::format_rational as fmt;

fn items(values: impl IntoIterator<Item = Q>) -> V {
    V::Array(values.into_iter().map(|n| V::string(fmt(n))).collect())
}

fn stream(f: &Frozen, book: &CashBook, window: Window, years: u32) -> Check<V> {
    let mut values = vec![];
    for &rate in f.rates() {
        let (owner, shipper) = book.present(window, rate)?;
        values.push((
            fmt(rate),
            V::Object(vec![
                ("owner".into(), owner.as_json()),
                ("shipper".into(), shipper.as_json()),
            ]),
        ));
    }
    Ok(V::Object(vec![
        ("annual".into(), items(book.annual(years, false)?)),
        ("present".into(), V::Object(values)),
        ("payments".into(), book.reported(window)?),
    ]))
}

pub fn candidate(bytes: &[u8]) -> Check<V> {
    let f = Frozen::open(bytes)?;
    let controls = f.controls()?;
    let mut traces = vec![];
    let evaluate = |cut| -> Result<_> {
        let a = f.attain(cut, Action::Upgrade)?;
        let b = f.attain(cut, Action::Retain)?;
        let out = f.evaluate(cut, [&a, &b], &controls)?;
        Ok((a, b, out))
    };
    let (a, b, before) = evaluate(Cut::Before)?;
    let (c, d, after) = evaluate(Cut::Effective)?;
    let replay =
        Frozen::open(bytes)?.replay_both([([&a, &b], &before), ([&c, &d], &after)], &controls)?;
    for name in [
        "adequate",
        "on_time",
        "absent",
        "late",
        "exception",
        "resolved_exception",
        "notice_alone",
    ] {
        let observation = f.trace(name)?;
        let start = f.attain(Cut::Before, Action::Retain)?.clocks.assessment;
        let mut sequence = vec![];
        for day in [0, 39, 40, 179, 180, 181, 205, 209, 210, 730] {
            let now = start.checked_add_days(day)?;
            sequence.push((day.to_string(), f.clocks(observation, now)?.report()));
        }
        traces.push((name.to_owned(), V::Object(sequence)));
    }
    let mut checks = vec![];
    for (name, book) in [
        ("build.prudent", f.build(true)?),
        ("build.imprudent", f.build(false)?),
        ("latent.prevent", f.latent(true)?),
        ("latent.wait", f.latent(false)?),
    ] {
        checks.push((name.to_owned(), stream(&f, &book, f.window(), 5)?));
    }
    for (name, policy) in [
        ("early", None),
        ("scheduled", Some(Policy::Scheduled)),
        ("least_cost", Some(Policy::LeastCost)),
    ] {
        let (w, c) = f.tasks(policy)?;
        checks.push((format!("anomalies.{name}"), stream(&f, &c, w, 7)?));
    }
    for name in ["inside", "boundary", "after", "trigger"] {
        for (label, offer) in [("offer", true), ("stay", false)] {
            let r = f.reset(name, offer)?;
            let record = V::Object(vec![
                (
                    "trigger".into(),
                    r.triggered.map_or(V::Null, |n| V::unsigned(n.into())),
                ),
                ("gross".into(), items(r.gross)),
                ("changes".into(), items(r.reductions)),
                ("cash".into(), stream(&f, &r.net, f.window(), 5)?),
            ]);
            checks.push((format!("reset.{name}.{label}"), record));
        }
    }
    let market = f
        .rates()
        .iter()
        .map(|&q| Ok((fmt(q), f.renewal(q)?)))
        .collect::<Result<Vec<_>>>()?;
    let (faults, withheld, refusal) = controls::inject(&f, bytes, replay.comparisons())?;
    Ok(V::Object(vec![
        ("scope".into(), replay.scope().clone()),
        (
            "decision_digest".into(),
            V::string(format!("blake3:{}", replay.digest()?)),
        ),
        ("refusal".into(), refusal),
        ("decisions".into(), replay.decisions().clone()),
        ("clocks".into(), V::Object(traces)),
        ("streams".into(), V::Object(checks)),
        ("renewal".into(), V::Object(market)),
        ("conditional".into(), f.conditional()?),
        ("rate_stress".into(), items(f.rate_stress()?)),
        ("faults".into(), faults),
        ("withheld".into(), withheld),
    ]))
}
