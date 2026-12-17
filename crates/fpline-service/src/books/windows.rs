//! Join immutable provisional-close terms to duties at the requested meter cut.
//! A proposal changes the review queue without changing the approved bill.
use super::{J, Map};
use fpline_core::Digest;
use fpline_tariff::correction::{CorrectionWindow, Decision};
use fpline_time::{CivilDate, Instant};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

fn number<T: std::str::FromStr>(value: &J) -> Option<T> {
    let J::Number(n) = value else { return None };
    n.parse().ok()
}

#[derive(Default)]
struct Duties {
    pending: u64,
    disputes: u64,
}

impl Duties {
    fn add(&mut self, other: &Self) -> Option<()> {
        self.pending = self.pending.checked_add(other.pending)?;
        self.disputes = self.disputes.checked_add(other.disputes)?;
        Some(())
    }

    fn write(&self, out: &mut Map) {
        out.insert("open_corrections".into(), J::unsigned(self.pending));
        out.insert("commercial_disputes".into(), J::unsigned(self.disputes));
    }
}

#[derive(Default)]
struct Point {
    total: Duties,
    affected_days: Map,
}

pub(crate) struct Review<'a> {
    retained: &'a Map,
    duties: BTreeMap<&'a str, Point>,
    points: Map,
    first_day: Option<CivilDate>,
    total: Duties,
}

impl<'a> Review<'a> {
    pub(crate) fn read(retained: &'a J, tickets: &J, days: &[String]) -> Option<Self> {
        let (J::Object(pins), J::Array(rows)) = (retained, tickets) else {
            return None;
        };
        if rows.is_empty() || rows.len() != days.len().checked_mul(pins.len())? {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut duties = BTreeMap::new();
        for ticket in rows {
            let id = ticket.get("point")?.as_str()?.strip_prefix("pt_syn_")?;
            let (point, J::Object(pin)) = pins.get_key_value(id)? else {
                return None;
            };
            let day = ticket.get("day")?.as_str()?;
            let live = ticket.get("correction_window")?;
            let J::Object(terms) = live else { return None };
            // All terms must match, including the authority, clock and both
            // exclusive instants. Only the two duty counts may be different.
            if !days.iter().any(|d| d == day)
                || !seen.insert((point, day))
                || terms.len() != pin.len() + 2
                || pin.contains_key("open_corrections")
                || pin.contains_key("commercial_disputes")
                || pin.iter().any(|(k, v)| terms.get(k) != Some(v))
            {
                return None;
            }
            let counts = Duties {
                pending: number(live.get("open_corrections")?)?,
                disputes: number(live.get("commercial_disputes")?)?,
            };
            let entry = duties.entry(point.as_str()).or_insert_with(Point::default);
            entry.total.add(&counts)?;
            if counts.pending != 0 || counts.disputes != 0 {
                let mut detail = Map::new();
                counts.write(&mut detail);
                entry.affected_days.insert(day.into(), J::Object(detail));
            }
        }
        Some(Self {
            retained: pins,
            duties,
            points: Map::new(),
            first_day: None,
            total: Duties::default(),
        })
    }

    pub(crate) fn bind(&mut self, id: &str, window: &CorrectionWindow, at: Instant) -> Option<()> {
        let J::Object(pin) = self.retained.get(id)? else {
            return None;
        };
        let decision = match window.decision(at) {
            Decision::Open => "open",
            Decision::Late => "late",
            Decision::Held => return None,
        };
        let day = window.last_submission_day()?;
        self.first_day = Some(self.first_day.map_or(day, |previous| previous.min(day)));
        let mut point = pin.clone();
        point.remove("sensitivity_midnight");
        point.remove("sensitivity_gas_day");
        point.insert("submission".into(), J::string(decision));
        let duties = self.duties.remove(id)?;
        self.total.add(&duties.total)?;
        duties.total.write(&mut point);
        point.insert("affected_days".into(), J::Object(duties.affected_days));
        self.points.insert(id.into(), J::Object(point));
        Some(())
    }

    pub(crate) fn finish(
        self,
        deadline: &str,
        vintage: u32,
        root: Digest,
        balanced: bool,
    ) -> Option<J> {
        if !self.duties.is_empty() || self.first_day?.to_string() != deadline {
            return None;
        }
        let mut out = Map::from([
            ("close_root".into(), J::string(root.to_hex())),
            ("close_vintage".into(), J::unsigned(u64::from(vintage))),
            ("balanced_current_close".into(), J::Bool(balanced)),
            ("finality".into(), J::string("provisional")),
            ("points".into(), J::Object(self.points)),
        ]);
        self.total.write(&mut out);
        Some(J::Object(out))
    }
}

fn utc(value: &J) -> Option<String> {
    let local = Instant::from_unix_seconds(number(value)?).to_utc().ok()?;
    Some(format!("{} {} UTC", local.date(), local.time()))
}

pub(crate) fn describe(value: &J) -> Option<String> {
    let J::Object(boundaries) = value else {
        return None;
    };
    if boundaries.is_empty() {
        return Some("\nNo retained meter close for correction review.".into());
    }
    let mut out = String::new();
    for (name, boundary) in boundaries {
        let J::Object(points) = boundary.get("points")? else {
            return None;
        };
        let balance = match boundary.get("balanced_current_close")? {
            J::Bool(true) => "balanced",
            J::Bool(false) => "balance needs review",
            _ => return None,
        };
        let vintage = number::<u32>(boundary.get("close_vintage")?)?;
        let pending = number::<u64>(boundary.get("open_corrections")?)?;
        let disputes = number::<u64>(boundary.get("commercial_disputes")?)?;
        write!(out, "\n{name} · provisional meter close v{vintage} · {balance} · open corrections {pending} · commercial disputes {disputes}").ok()?;
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (id, p) in points {
            let limits = p.get("deadlines")?;
            let key = (
                p.get("submission")?.as_str()?,
                utc(p.get("as_of")?)?,
                utc(limits.get("submit_before")?)?,
                utc(limits.get("rebuttal_before")?)?,
            );
            groups.entry(key).or_default().push(id.as_str());
        }
        for ((state, at, submit, rebuttal), ids) in groups {
            let names = ids.join(", ");
            write!(out, "\n  {names} · submission {state} as of {at} · submit before {submit} · rebut before {rebuttal}").ok()?;
        }
        for (id, p) in points {
            let J::Object(days) = p.get("affected_days")? else {
                return None;
            };
            for (day, counts) in days {
                let pending = number::<u64>(counts.get("open_corrections")?)?;
                let disputes = number::<u64>(counts.get("commercial_disputes")?)?;
                write!(out, "\n  {id} · gas day {day} · open corrections {pending} · commercial disputes {disputes}").ok()?;
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_every_point_day_once_and_only_allow_duty_changes() {
        let days = ["2027-03-01".to_string(), "2027-03-02".to_string()];
        let pin = Map::from([
            ("window_pin".into(), J::string("march")),
            ("as_of".into(), J::unsigned(1807452000)),
        ]);
        let retained = J::Object(Map::from([("PT-100".into(), J::Object(pin.clone()))]));
        let ticket = |day: &str, at: u64, open: J| {
            let mut w = pin.clone();
            w.insert("as_of".into(), J::unsigned(at));
            w.insert("open_corrections".into(), open);
            w.insert("commercial_disputes".into(), J::unsigned(1));
            J::Object(Map::from([
                ("point".into(), J::string("pt_syn_PT-100")),
                ("day".into(), J::string(day)),
                ("correction_window".into(), J::Object(w)),
            ]))
        };
        let first = ticket(&days[0], 1807452000, J::unsigned(1));
        let second = ticket(&days[1], 1807452000, J::unsigned(2));
        let rows = J::Array(vec![second, first.clone()]);
        let review = Review::read(&retained, &rows, &days).unwrap();
        let point = &review.duties["PT-100"];
        let duties = &point.total;
        assert_eq!((duties.pending, duties.disputes), (3, 2));
        assert_eq!(point.affected_days.len(), 2);
        assert_eq!(
            point.affected_days[&days[1]].get("open_corrections"),
            Some(&J::unsigned(2))
        );
        assert!(Review::read(&retained, &J::Array(vec![first.clone()]), &days).is_none());
        for invalid in [
            first.clone(),
            ticket("2027-04-02", 1807452000, J::unsigned(2)),
            ticket(&days[1], 1807452001, J::unsigned(2)),
            ticket(&days[1], 1807452000, J::string("2")),
            ticket(&days[1], 1807452000, J::unsigned(u64::MAX)),
        ] {
            assert!(
                Review::read(&retained, &J::Array(vec![first.clone(), invalid]), &days).is_none()
            );
        }
    }
}
