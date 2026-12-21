//! BD-028 posting evidence, derived by the same fold on write and replay.
//! Only reviewed field names flow into public reads. The source calendar
//! stays in the durable transition, including editions that do not apply.

use std::collections::{BTreeMap, BTreeSet};

use fpline_automata::clocks::{
    MonthlyRevisionDeadline, compute_nonotice_deadlines, evaluate_nonotice_timeliness,
    schedule_oac_obligation,
};
use fpline_automata::{ObligationKind as Kind, ObligationTransition as Change};
use fpline_core::hash::hash;
use fpline_envelope::wire_args::parse_strict_i64_field;
use fpline_envelope::{JsonValue as V, json};
use fpline_time::chicago::{parse_naesb_cycle, resolve_chicago_gas_day};
use fpline_time::{CivilDate, Cycle, CycleRegistry, GasDay, Instant, ZoneDatabase};

use crate::daemon::parse_business_calendar_arg;

type Fields = BTreeMap<String, V>;

#[derive(Debug)]
pub(super) enum Error {
    Invalid(&'static str),
    Missed(&'static str),
}

use Error::{Invalid, Missed};

/// The keyed writer also stores routing fields. Keep them out of the clock projection.
pub(super) fn inputs(args: &Fields) -> Fields {
    [
        "gas_day",
        "cycle",
        "business_calendar",
        "quantity_class",
        "evidence_digest",
        "published_at_unix",
        "available_at_unix",
        "observed_at_unix",
    ]
    .into_iter()
    .filter_map(|key| {
        args.get(key)
            .filter(|v| !matches!(v, V::Null))
            .map(|v| (key.into(), v.clone()))
    })
    .collect()
}

#[derive(Clone, Default)]
struct State {
    day: Option<CivilDate>,
    cycle: Option<Cycle>,
    calendar: Option<V>,
    visible: Fields,
}

#[derive(Default)]
pub(super) struct Book {
    by_id: BTreeMap<String, State>,
    reserved: BTreeSet<(String, String)>,
}

impl Book {
    pub(super) fn visible(&self, id: &str) -> Option<&Fields> {
        self.by_id.get(id).map(|s| &s.visible)
    }

    pub(super) fn apply(&mut self, tx: &Change, input: &Fields) -> Result<(), Error> {
        let id = &tx.obligation_id;
        let mut state = self.by_id.get(id).cloned().unwrap_or_default();
        let first = tx.event == "reserve";
        if first {
            state.visible.insert(
                "reservation_digest".into(),
                V::string(tx.evidence_digest.to_hex()),
            );
        }
        if let Some(value) = input.get("quantity_class") {
            let class = value
                .as_str()
                .ok_or(Invalid("Missing quantity class."))?
                .trim()
                .to_ascii_lowercase();
            if !matches!(
                (tx.kind, class.as_str()),
                (Kind::ObOac, "capacity" | "scheduled") | (Kind::ObNoNotice, "nonotice")
            ) {
                return Err(Invalid(
                    "The reported quantity class does not match this duty.",
                ));
            }
            if state
                .visible
                .get("quantity_class")
                .is_some_and(|v| v.as_str() != Some(&class))
            {
                return Err(Invalid(
                    "A posting cannot change its original quantity class.",
                ));
            }
            state
                .visible
                .insert("quantity_class".into(), V::string(class));
        }
        if let Some(date) = input.get("gas_day") {
            let day: CivilDate = date
                .as_str()
                .and_then(|s| s.trim().parse().ok())
                .ok_or(Invalid("gas_day must be YYYY-MM-DD."))?;
            if !first && self.by_id.contains_key(id) && state.day != Some(day) {
                return Err(Invalid("A posting cannot move to a different gas day."));
            }
            state.day = Some(day);
        }
        if let Some(value) = input.get("cycle") {
            let cycle = value
                .as_str()
                .and_then(parse_naesb_cycle)
                .ok_or(Invalid("Invalid NAESB cycle."))?;
            if tx.kind != Kind::ObOac || (!first && state.cycle != Some(cycle)) {
                return Err(Invalid(
                    "Cycle does not match the reserved capacity posting.",
                ));
            }
            state.cycle = Some(cycle);
        }
        let vintage = if let Some(date) = state.day {
            let (zones, day) =
                resolve_chicago_gas_day(date).map_err(|_| Invalid("Invalid CCT gas day."))?;
            state
                .visible
                .insert("gas_day".into(), V::string(date.to_string()));
            state
                .visible
                .insert("gas_day_seconds".into(), number(day.duration_seconds()));
            state.visible.insert(
                "gas_day_calendar_digest".into(),
                V::string(day.calendar().evidence().source_digest().to_hex()),
            );
            let key = match tx.kind {
                Kind::ObOac => state.capacity(tx, input, &day, &zones)?,
                Kind::ObNoNotice => state.no_notice(tx, input, &day, &zones)?,
                _ => return Err(Invalid("Unsupported posting kind.")),
            };
            Some(key)
        } else {
            // Historical unqualified OAC reservations have only a subject
            // and a due label. Never infer a gas-day clock from either.
            if tx.kind != Kind::ObOac
                || state.cycle.is_some()
                || input
                    .keys()
                    .any(|k| !matches!(k.as_str(), "quantity_class" | "evidence_digest"))
            {
                return Err(Invalid("A dated posting requires its original gas day."));
            }
            None
        };
        if first
            && let Some(key) = vintage
            && !self.reserved.insert((tx.subject.clone(), key))
        {
            return Err(Invalid("The subject already has this posting vintage."));
        }
        self.by_id.insert(id.clone(), state);
        Ok(())
    }
}

fn number(n: i64) -> V {
    V::Number(n.to_string())
}

fn instant(input: &Fields, key: &str) -> Result<Instant, Error> {
    parse_strict_i64_field(input, key)
        .map(Instant::from_unix_seconds)
        .ok_or(Invalid("Missing or invalid posting timestamp."))
}

fn require_receipt(tx: &Change, input: &Fields) -> Result<(), Error> {
    let pin = tx.evidence_digest.to_hex();
    if input
        .get("evidence_digest")
        .and_then(V::as_str)
        .map(str::trim)
        != Some(pin.as_str())
    {
        return Err(Invalid(
            "An independent receipt is required for this transition.",
        ));
    }
    Ok(())
}

fn publication(tx: &Change, input: &Fields, at: Instant) -> Result<V, Error> {
    require_receipt(tx, input)?;
    let available = instant(input, "available_at_unix")?;
    if available < at {
        return Err(Invalid("Posting availability cannot precede publication."));
    }
    Ok(V::Object(Fields::from([
        ("published_at_unix".into(), number(at.unix_seconds())),
        ("available_at_unix".into(), number(available.unix_seconds())),
        (
            "receipt_digest".into(),
            V::string(tx.evidence_digest.to_hex()),
        ),
    ])))
}

fn check_times(input: &Fields, publishing: bool, missed: bool) -> Result<(), Error> {
    if (!publishing
        && (input.contains_key("published_at_unix") || input.contains_key("available_at_unix")))
        || (!missed && input.contains_key("observed_at_unix"))
    {
        return Err(Invalid(
            "These timestamps do not belong to this posting event.",
        ));
    }
    Ok(())
}

impl State {
    fn capacity(
        &mut self,
        tx: &Change,
        input: &Fields,
        day: &GasDay,
        zones: &ZoneDatabase,
    ) -> Result<String, Error> {
        if input.contains_key("business_calendar") {
            return Err(Invalid(
                "Capacity postings cannot carry a monthly revision calendar.",
            ));
        }
        let cycle = self
            .cycle
            .ok_or(Invalid("A dated capacity posting requires a cycle."))?;
        let schedule = schedule_oac_obligation(day, cycle);
        let cycles = CycleRegistry::naesb_reference(day.calendar())
            .map_err(|_| Invalid("Missing NAESB table."))?;
        let row = cycles
            .schedule(day, cycle, zones)
            .map_err(|_| Invalid("Invalid cycle date."))?;
        self.visible.insert("cycle".into(), V::string(cycle.code()));
        self.visible.insert(
            "cycle_digest".into(),
            V::string(cycles.evidence().source_digest().to_hex()),
        );
        self.visible.insert(
            "scheduled_at_unix".into(),
            number(row.scheduled().unix_seconds()),
        );
        self.visible
            .insert("oac_vintage_key".into(), V::string(&schedule.vintage_key));
        let publishing = matches!(tx.event.as_str(), "post_timely" | "post_late");
        let missed = tx.event == "deadline_passed";
        check_times(input, publishing, missed)?;
        if publishing {
            let at = instant(input, "published_at_unix")?;
            self.visible
                .insert("cycle_posting".into(), publication(tx, input, at)?);
        } else if missed {
            require_receipt(tx, input)?;
            let at = instant(input, "observed_at_unix")?;
            if at < row.scheduled() {
                return Err(Invalid("Cycle has not reached its scheduled posting."));
            }
            self.visible
                .insert("cycle_missed_at_unix".into(), number(at.unix_seconds()));
        } else if tx.event != "reserve" {
            require_receipt(tx, input)?;
        }
        Ok(schedule.vintage_key)
    }

    fn no_notice(
        &mut self,
        tx: &Change,
        input: &Fields,
        day: &GasDay,
        zones: &ZoneDatabase,
    ) -> Result<String, Error> {
        let binding = tx.event == "bind_calendar";
        if binding {
            require_receipt(tx, input)?;
            if self.visible.contains_key("monthly_revision_date")
                || !input.contains_key("business_calendar")
            {
                return Err(Invalid("Only a missing calendar edition can be supplied."));
            }
        }
        if let Some(raw) = input.get("business_calendar") {
            if tx.event != "reserve" && !binding {
                return Err(Invalid("The revision must use its bound calendar."));
            }
            self.calendar = Some(raw.clone());
            let bytes = json::encode(raw).map_err(|_| Invalid("Invalid calendar bytes."))?;
            let pin = V::string(hash(&bytes).to_hex());
            self.visible
                .entry("original_calendar_digest".into())
                .or_insert_with(|| pin.clone());
            self.visible.insert("calendar_input_digest".into(), pin);
        } else if tx.event == "reserve" {
            self.visible
                .insert("original_calendar_digest".into(), V::Null);
        }
        let raw: Fields = self
            .calendar
            .iter()
            .map(|v| ("business_calendar".into(), v.clone()))
            .collect();
        let calendar = parse_business_calendar_arg(&raw, day.calendar().zone())
            .map_err(|_| Invalid("Invalid business calendar."))?;
        let dl = compute_nonotice_deadlines(
            day,
            zones,
            calendar.as_ref().map(|c| &c.0),
            calendar.as_ref().map(|c| &c.1),
        )
        .map_err(|_| Invalid("Invalid no-notice gas day."))?;
        let cutoff = dl.estimate_cutoff_exclusive;
        self.visible
            .insert("nonotice_cutoff_unix".into(), number(cutoff.unix_seconds()));
        self.visible.insert(
            "estimate_vintage_key".into(),
            V::string(&dl.estimate_vintage_key),
        );
        self.visible.insert(
            "revision_vintage_key".into(),
            V::string(&dl.revision_vintage_key),
        );
        let monthly = self.monthly(&dl.monthly_revision);
        let event = tx.event.as_str();
        let publication_event = matches!(
            event,
            "estimate_timely" | "estimate_late" | "post_revision" | "post_revision_late"
        );
        check_times(
            input,
            publication_event,
            matches!(event, "deadline_passed" | "revision_deadline_passed"),
        )?;
        match event {
            "reserve" => {}
            "bind_calendar" => {
                if monthly.is_none() {
                    return Err(Invalid(
                        "The proposed calendar cannot determine this monthly cutoff.",
                    ));
                }
                self.visible.insert(
                    "calendar_binding_digest".into(),
                    V::string(tx.evidence_digest.to_hex()),
                );
            }
            "estimate_timely" | "estimate_late" => {
                let at = instant(input, "published_at_unix")?;
                if event == "estimate_timely" && at >= cutoff {
                    return Err(Missed(
                        "Estimate was not posted strictly before the D+3 cutoff.",
                    ));
                }
                if at < day.span().end() || (event == "estimate_late" && at < cutoff) {
                    return Err(Invalid(
                        "Estimate does not match the flow day and publication event.",
                    ));
                }
                let receipt = publication(tx, input, at)?;
                let available = instant(input, "available_at_unix")?;
                let result =
                    evaluate_nonotice_timeliness(at, available, cutoff, tx.evidence_digest);
                self.visible
                    .insert("nonotice_timely".into(), V::Bool(result.timely));
                self.visible.insert("estimate".into(), receipt);
            }
            "deadline_passed" | "revision_deadline_passed" => {
                require_receipt(tx, input)?;
                let at = instant(input, "observed_at_unix")?;
                let (field, elapsed) = if event == "deadline_passed" {
                    ("estimate_missed_at_unix", at >= cutoff)
                } else {
                    let (_, due) =
                        monthly.ok_or(Invalid("The revision has no qualified deadline."))?;
                    ("revision_missed_at_unix", local_date(zones, day, at)? > due)
                };
                if !elapsed {
                    return Err(Invalid("Cannot mark an unelapsed deadline overdue."));
                }
                self.visible.insert(field.into(), number(at.unix_seconds()));
            }
            "post_revision" | "post_revision_late" => {
                let (month_end, due) =
                    monthly.ok_or(Invalid("The revision has no qualified deadline."))?;
                let at = instant(input, "published_at_unix")?;
                let date = local_date(zones, day, at)?;
                let Some(V::Object(estimate)) = self.visible.get("estimate") else {
                    return Err(Invalid("No evidenced estimate to revise."));
                };
                if date <= month_end
                    || at < instant(estimate, "published_at_unix")?
                    || estimate.get("receipt_digest")
                        == Some(&V::string(tx.evidence_digest.to_hex()))
                {
                    return Err(Invalid(
                        "A revision requires its own receipt after the flow month and estimate.",
                    ));
                }
                if event == "post_revision" && date > due {
                    return Err(Missed("Revision was not posted by the tenth business day."));
                }
                if event == "post_revision_late" && date <= due {
                    return Err(Invalid("A timely revision cannot be recorded as late."));
                }
                self.visible
                    .insert("revision".into(), publication(tx, input, at)?);
                self.visible
                    .insert("monthly_revision_timely".into(), V::Bool(date <= due));
            }
            "abort" | "reconcile_abort" => {
                require_receipt(tx, input)?;
                if monthly.is_none() {
                    return Err(Invalid(
                        "A missing calendar cannot discharge a monthly duty.",
                    ));
                }
            }
            _ => return Err(Invalid("Unknown no-notice posting transition.")),
        }
        Ok(dl.estimate_vintage_key)
    }

    fn monthly(&mut self, deadline: &MonthlyRevisionDeadline) -> Option<(CivilDate, CivilDate)> {
        match deadline {
            MonthlyRevisionDeadline::Unavailable { reason, cause, .. } => {
                self.visible
                    .insert("monthly_revision_reason".into(), V::string(*reason));
                self.visible.insert(
                    "monthly_revision_cause".into(),
                    cause.map_or(V::Null, |c| V::string(format!("{c:?}"))),
                );
                None
            }
            MonthlyRevisionDeadline::Resolved(date) => {
                self.visible
                    .insert("monthly_revision_reason".into(), V::string("resolved"));
                self.visible.remove("monthly_revision_cause");
                self.visible.insert(
                    "monthly_revision_date".into(),
                    V::string(date.date().to_string()),
                );
                self.visible.insert(
                    "monthly_revision_nominal_date".into(),
                    V::string(date.nominal().to_string()),
                );
                self.visible.insert(
                    "monthly_revision_calendar_digests".into(),
                    V::Array(
                        date.calendars()
                            .iter()
                            .map(|row| V::string(row.digest().to_hex()))
                            .collect(),
                    ),
                );
                self.visible.insert(
                    "calendar_editions".into(),
                    V::Array(
                        date.calendars()
                            .iter()
                            .map(|row| {
                                let scope = row.request().scope();
                                V::Object(Fields::from([
                                    ("id".into(), V::string(row.request().id().as_str())),
                                    ("jurisdiction".into(), V::string(scope.jurisdiction())),
                                    ("rule".into(), V::string(scope.rule())),
                                    ("authority".into(), V::string(scope.authority())),
                                    ("zone".into(), V::string(row.request().zone())),
                                    ("epoch".into(), V::unsigned(row.epoch())),
                                    (
                                        "effective_from".into(),
                                        V::string(row.effective().from().to_string()),
                                    ),
                                    (
                                        "effective_to".into(),
                                        V::string(row.effective().to().to_string()),
                                    ),
                                    ("digest".into(), V::string(row.digest().to_hex())),
                                    (
                                        "source_digests".into(),
                                        V::Array(
                                            row.sources()
                                                .iter()
                                                .map(|s| V::string(s.digest().to_hex()))
                                                .collect(),
                                        ),
                                    ),
                                ]))
                            })
                            .collect(),
                    ),
                );
                Some((date.nominal(), date.date()))
            }
        }
    }
}

fn local_date(zones: &ZoneDatabase, day: &GasDay, at: Instant) -> Result<CivilDate, Error> {
    zones
        .local_at(day.calendar().zone(), at)
        .map(|v| v.date())
        .map_err(|_| Invalid("Invalid CCT timestamp."))
}
