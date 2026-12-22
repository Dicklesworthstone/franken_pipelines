//! Physical time in integer seconds. The laboratory schedules deliveries to
//! the protocol and never supplies the episode's time coordinate.
use crate::{Bytes, Error, Result, present, token};
use fpline_core::{CanonicalF64, Digest, det};
use fpline_gym_contract::{EpisodeSpec, Tier};
use fpline_time::{CivilDate, Cycle, CycleRegistry, chicago::resolve_chicago_gas_day};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Included};

/// The scorer supplies a draw commitment for each stable component/event
/// identity. There is no arm, execution number or mutable draw cursor here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    pub component: String,
    pub id: String,
    pub at: i64,
    pub tier: Tier,
    pub class: String,
    pub draw: Digest,
}

impl Event {
    pub(crate) fn bind(&self, b: &mut Bytes) {
        b.text(&self.component);
        b.text(&self.id);
        b.time(self.at);
        b.text(self.tier.as_str());
        b.text(&self.class);
        b.digest(self.draw);
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Tick {
    pub decisions: BTreeMap<Tier, BTreeSet<String>>,
    pub events: Vec<Event>,
}

impl Tick {
    fn due(&mut self, tier: Tier, reason: &str) {
        self.decisions
            .entry(tier)
            .or_default()
            .insert(reason.to_owned());
    }
}

/// At equal instants, events are ordered by component and ID, and all
/// simultaneous decision causes are presented as a single point.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clock {
    start: i64,
    end: i64,
    ticks: BTreeMap<i64, Tick>,
    regular: BTreeMap<Tier, Vec<i64>>,
    spec_pin: Digest,
}

const BAD_TIME: Error = Error::Invalid("unavailable episode calendar");
const MAX_POINTS: usize = 1_000_000;

impl Clock {
    fn build(
        spec: &EpisodeSpec,
        mut ticks: BTreeMap<i64, Tick>,
        end: i64,
        events: Vec<Event>,
    ) -> Result<Self> {
        let start = *ticks.first_key_value().ok_or(BAD_TIME)?.0;
        if start >= end
            || end.checked_sub(start).is_none()
            || ticks.len() > MAX_POINTS
            || ticks.keys().any(|&at| at >= end)
            || events.len() > MAX_POINTS
        {
            return Err(BAD_TIME);
        }
        let mut regular = BTreeMap::<Tier, Vec<i64>>::new();
        for (&at, tick) in &ticks {
            for &tier in tick.decisions.keys() {
                regular.entry(tier).or_default().push(at);
            }
        }
        let mut identities = BTreeSet::new();
        for event in events {
            if !(start..=end).contains(&event.at)
                || !present(event.draw)
                || !token(&event.id)
                || !token(&event.class)
                || !token(&event.component)
                || !identities.insert((event.component.clone(), event.id.clone()))
            {
                return Err(Error::Invalid("invalid or repeated exogenous event"));
            }
            let tick = ticks.entry(event.at).or_default();
            if event.at < end
                && spec
                    .interrupts
                    .get(&event.tier)
                    .is_some_and(|classes| classes.contains(&event.class))
            {
                tick.due(event.tier, &event.class);
            }
            tick.events.push(event);
        }
        ticks.entry(end).or_default();
        for tick in ticks.values_mut() {
            tick.events
                .sort_by(|a, b| (&a.component, &a.id).cmp(&(&b.component, &b.id)));
        }
        Ok(Self {
            start,
            end,
            ticks,
            regular,
            spec_pin: fpline_core::hash::hash(&spec.encode()?),
        })
    }

    /// Compile exact declared second intervals for prescribed envelopes.
    /// Each tier's cadence is anchored to start, never to its last interrupt.
    pub fn prescribed(
        spec: &EpisodeSpec,
        start: i64,
        end: i64,
        events: Vec<Event>,
    ) -> Result<Self> {
        let duration = end.checked_sub(start).filter(|d| *d > 0).ok_or(BAD_TIME)?;
        let mut ticks = BTreeMap::<_, Tick>::new();
        for (&tier, &seconds) in &spec.decision_cadence {
            let step = i64::try_from(seconds).map_err(|_| BAD_TIME)?;
            if step == 0 || (duration - 1) / step >= MAX_POINTS as i64 {
                return Err(BAD_TIME);
            }
            let mut t = start;
            while t < end {
                ticks.entry(t).or_default().due(tier, "scheduled");
                if end - t <= step {
                    break;
                }
                t = t.checked_add(step).ok_or(BAD_TIME)?;
            }
        }
        Self::build(spec, ticks, end, events)
    }

    /// D-22 civil cadence on the pinned Central Clock Time calendar. For
    /// operations, include the prior-day deadlines for the first gas day.
    /// Other tiers start on that gas day's opening boundary. Month-end
    /// close, billing and cash-out share the next month's first boundary.
    pub fn management(spec: &EpisodeSpec, events: Vec<Event>) -> Result<Self> {
        let first: CivilDate = spec.horizon.start_gas_day.parse().map_err(|_| BAD_TIME)?;
        let last: CivilDate = spec
            .horizon
            .end_gas_day
            .as_deref()
            .ok_or(BAD_TIME)?
            .parse()
            .map_err(|_| BAD_TIME)?;
        let days = last.unix_days() - first.unix_days();
        if !(0..MAX_POINTS as i64).contains(&days) {
            return Err(BAD_TIME);
        }
        let (zones, origin) = resolve_chicago_gas_day(first).map_err(|_| BAD_TIME)?;
        let calendar = origin.calendar();
        let cycles = CycleRegistry::naesb_reference(calendar).map_err(|_| BAD_TIME)?;
        let registered = |tier: Tier| spec.decision_cadence.contains_key(&tier);
        let mut ticks = BTreeMap::<_, Tick>::new();
        let mut end = origin.span().end().unix_seconds();
        for offset in 0..=days {
            let date = first.checked_add_days(offset).map_err(|_| BAD_TIME)?;
            let day = calendar.day(date, &zones).map_err(|_| BAD_TIME)?;
            let boundary = day.span().start().unix_seconds();
            end = day.span().end().unix_seconds();
            if registered(Tier::O) {
                for cycle in Cycle::ALL {
                    let point = cycles.schedule(&day, cycle, &zones).map_err(|_| BAD_TIME)?;
                    ticks
                        .entry(point.nominations().unix_seconds())
                        .or_default()
                        .due(Tier::O, cycle.code());
                }
            }
            if registered(Tier::C) {
                if offset % 7 == 0 {
                    ticks.entry(boundary).or_default().due(Tier::C, "weekly");
                }
                if offset != 0 && date.day() == 1 {
                    for cause in ["month_close", "billing", "cash_out"] {
                        ticks.entry(boundary).or_default().due(Tier::C, cause);
                    }
                }
            }
            let annual = date.month() == 1 && date.day() == 1;
            if registered(Tier::R)
                && (offset == 0 || (date.day() == 1 && matches!(date.month(), 1 | 4 | 7 | 10)))
            {
                ticks.entry(boundary).or_default().due(Tier::R, "quarterly");
                if annual {
                    ticks.entry(boundary).or_default().due(Tier::R, "annual");
                }
            }
            if registered(Tier::L) && (offset == 0 || annual) {
                ticks.entry(boundary).or_default().due(Tier::L, "annual");
            }
            if ticks.len() > MAX_POINTS {
                return Err(BAD_TIME);
            }
        }
        Self::build(spec, ticks, end, events)
    }

    pub fn start(&self) -> i64 {
        self.start
    }
    pub fn end(&self) -> i64 {
        self.end
    }
    /// Budget preparation must not disclose a future interrupt count.
    pub fn remaining_scheduled(&self, tier: Tier, at: i64) -> u64 {
        self.regular.get(&tier).map_or(0, |times| {
            (times.len() - times.partition_point(|&t| t < at)) as u64
        })
    }
    /// Reserve the current visible interrupt exactly once, including when
    /// it coincides with a regular decision. Future interrupts stay hidden.
    pub(crate) fn remaining_known(&self, tier: Tier, at: i64, due_now: bool) -> u64 {
        let regular_now = self
            .regular
            .get(&tier)
            .is_some_and(|times| times.binary_search(&at).is_ok());
        self.remaining_scheduled(tier, at) + u64::from(due_now && !regular_now)
    }
    pub fn tick(&self, at: i64) -> Option<&Tick> {
        self.ticks.get(&at)
    }

    pub fn after(&self, now: i64) -> impl Iterator<Item = (i64, &Tick)> {
        self.ticks
            .range((Excluded(now.min(self.end)), Included(self.end)))
            .map(|(&t, tick)| (t, tick))
    }

    pub fn next_decision(&self, now: i64, controlled: &BTreeSet<Tier>) -> Option<i64> {
        self.after(now).find_map(|(at, tick)| {
            tick.decisions
                .keys()
                .any(|tier| controlled.contains(tier))
                .then_some(at)
        })
    }

    pub(crate) fn pin(&self, episode: &EpisodeSpec) -> Result<Digest> {
        if self.spec_pin != fpline_core::hash::hash(&episode.encode()?) {
            return Err(Error::EngineChanged);
        }
        let mut b = Bytes::default();
        b.digest(self.spec_pin);
        b.time(self.start);
        b.time(self.end);
        b.count(self.ticks.len());
        for (&at, tick) in &self.ticks {
            b.time(at);
            b.count(tick.decisions.len());
            for (tier, causes) in &tick.decisions {
                b.text(tier.as_str());
                b.count(causes.len());
                for cause in causes {
                    b.text(cause);
                }
            }
            b.count(tick.events.len());
            for event in &tick.events {
                event.bind(&mut b);
            }
        }
        Ok(b.root())
    }
}

/// The year convention is an explicit, registered input. Do not substitute
/// the number of agent calls for elapsed physical time.
pub fn discount_gamma(rate_bps: u64, seconds: u64, year_seconds: u64) -> Result<CanonicalF64> {
    if year_seconds == 0 {
        return Err(BAD_TIME);
    }
    if rate_bps == 0 || seconds == 0 {
        return CanonicalF64::new(1.0).map_err(|_| BAD_TIME);
    }
    // As in fpline-forecast's count conversion, admit only integer inputs
    // representable exactly in the calculation lane. Do not round a tick.
    let exact = |n: u64| {
        if n > (1u64 << 53) {
            return Err(BAD_TIME);
        }
        let hi = u32::try_from(n >> 32).map_err(|_| BAD_TIME)?;
        let lo = u32::try_from(n & u64::from(u32::MAX)).map_err(|_| BAD_TIME)?;
        Ok(f64::from(hi) * 4_294_967_296.0 + f64::from(lo))
    };
    let beta = det::ln_1p(exact(rate_bps)? / 10_000.0).map_err(|_| BAD_TIME)?;
    let gamma = det::exp(-beta * (exact(seconds)? / exact(year_seconds)?)).map_err(|_| BAD_TIME)?;
    CanonicalF64::new(gamma).map_err(|_| BAD_TIME)
}
