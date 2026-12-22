//! Time bases (C-03). A physical rate, a gas-day quantity, a calendar-day
//! statistic and a contract quantity are different quantities. Moving between
//! them is an operation with a citation, never a change of unit.
use super::*;
use fpline_units::{AdditiveKind, DailyQty, Refusal, UnitError};

/// Refuses to compare quantities on different temporal supports (103).
pub fn same_support(a: &TimeBasis, b: &TimeBasis) -> Result<()> {
    if a == b { Ok(()) } else { Err(Error::Support) }
}

/// Refuses to use a day's quantity against another day's boundaries (186).
pub fn same_day(a: &GasDay, b: &GasDay) -> Result<()> {
    if a.calendar() == b.calendar() && a.span() == b.span() {
        Ok(())
    } else {
        Err(Error::DayBoundary)
    }
}

/// Add two typed daily quantities. The units layer refuses quantities whose
/// time bases or physical bases differ (180); nothing here converts them.
pub fn typed_sum<K: AdditiveKind>(a: &DailyQty<K>, b: &DailyQty<K>) -> Result<DailyQty<K>> {
    a.checked_add(b).map_err(|e| match e {
        UnitError::Refused(Refusal::BasisMismatch) => Error::Basis,
        _ => Error::Support,
    })
}

/// A daily calendar statistic, such as an oil throughput, over one month. It
/// stays on its `CalendarDay` basis: gas days and contract days refuse (103).
pub fn month_total(per_day: Q, basis: &TimeBasis, month: Month) -> Result<(Q, TimeBasis)> {
    if !matches!(basis, TimeBasis::CalendarDay(_)) {
        return Err(Error::Support);
    }
    let days = month.end_inclusive().unix_days() - month.start().unix_days() + 1;
    Ok((times(per_day, whole(days))?, basis.clone()))
}

/// The hourly quantity a daily one allows. Without a cited profile there is no
/// such quantity, and dividing by the hours of the day is refused (180).
pub fn hourly(
    profile: Option<&Profile>,
    daily: Q,
    day: &GasDay,
    at: Instant,
    periods: &[TimeInterval],
) -> Result<Q> {
    profile
        .ok_or(Error::Basis)?
        .hour_limit(daily, day, at, periods)
}

/// The exact gas-day total of a fixed physical rate per 86,400 seconds.
pub fn physical_total(per_86400_s: Q, day: &GasDay) -> Result<Q> {
    ratio(
        times(per_86400_s, whole(day.duration_seconds()))?,
        whole(86_400),
    )
}

/// Why a daily total may be read as an hourly quantity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Citation {
    Clause(ClauseId),
    /// A labelled uniform-profile assumption, carried with the result.
    Assumption(ScopeId),
}

/// How a right's daily quantity may be taken within its day.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Profile {
    /// Equal quantities in every hour of the day, whatever the day's length.
    Uniform(Citation),
    /// No hour above `most` of the daily quantity.
    Capped { clause: ClauseId, most: Q },
    /// Higher takes in a few short periods, as in a swing-service exhibit.
    Swing(SwingClause),
}

/// A filed swing clause. Fractions are of the scheduled daily quantity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwingClause {
    pub clause: ClauseId,
    pub periods: u8,
    pub period_hours: u8,
    /// Hourly fraction inside a period.
    pub peak: Q,
    /// Hours that must separate two periods of one gas day.
    pub apart_hours: u8,
    /// Hours between one day's last period and the next day's first.
    pub overnight_hours: u8,
    /// Hourly fraction in the hours between two periods of one day.
    pub between: Q,
    /// The day-end average hourly take.
    pub average: Q,
    /// A cited reading of `average` for a day that is not 24 hours long.
    pub reading: Option<DayEnd>,
}

/// What a tariff says its day-end average means on a 23- or 25-hour day.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DayEnd {
    /// The scheduled quantity stands, spread over the day's actual hours.
    WholeSchedule(ClauseId),
    /// The printed fraction applies to every hour, up to the contract maximum.
    LiteralAverage(ClauseId),
}

impl SwingClause {
    /// The day's total, or `None` when the printed average does not restate the
    /// schedule on a day of this length and no reading is cited.
    pub fn day_total(&self, scheduled: Q, maximum: Q, day: &GasDay) -> Result<Option<Q>> {
        if less(maximum, scheduled) {
            return Err(Error::Oversubscribed);
        }
        let hours = whole(i64::from(day.hours().map_err(clock)?));
        let literal = times(times(scheduled, self.average)?, hours)?;
        if literal == scheduled {
            return Ok(Some(scheduled));
        }
        Ok(match &self.reading {
            None => None,
            Some(DayEnd::WholeSchedule(_)) => Some(scheduled),
            Some(DayEnd::LiteralAverage(_)) => Some(smaller(literal, maximum)),
        })
    }

    /// The hourly quantity left for the hours outside the periods and the gaps
    /// between them, once those run at their limits.
    pub fn remaining_hours(&self, scheduled: Q, maximum: Q, day: &GasDay) -> Result<Option<Q>> {
        let Some(total) = self.day_total(scheduled, maximum, day)? else {
            return Ok(None);
        };
        let peak = i64::from(self.periods) * i64::from(self.period_hours);
        let gaps = i64::from(self.periods.saturating_sub(1)) * i64::from(self.apart_hours);
        let rest = i64::from(day.hours().map_err(clock)?) - peak - gaps;
        if rest <= 0 {
            return Err(Error::Support);
        }
        let limits = plus(
            times(self.peak, whole(peak))?,
            times(self.between, whole(gaps))?,
        )?;
        Ok(Some(ratio(
            minus(total, times(scheduled, limits)?)?,
            whole(rest),
        )?))
    }

    /// Check chosen periods, in time order, against the clause: their number
    /// and length each day, the gap within a day, and the gap overnight, which
    /// crosses the gas-day boundary.
    pub fn check_periods(&self, days: &[(&GasDay, &[TimeInterval])]) -> Result<()> {
        let mut last: Option<(Instant, CivilDate)> = None;
        for (day, periods) in days {
            if periods.len() > usize::from(self.periods) {
                return Err(Error::OutsideEnvelope);
            }
            for period in *periods {
                if !day.span().contains_interval(*period)
                    || period.seconds() > i64::from(self.period_hours) * 3600
                {
                    return Err(Error::OutsideEnvelope);
                }
                if let Some((ended, date)) = last {
                    let gap = if date == day.date() {
                        self.apart_hours
                    } else {
                        self.overnight_hours
                    };
                    let waited = period.start().checked_seconds_since(ended).map_err(clock)?;
                    if waited < i64::from(gap) * 3600 {
                        return Err(Error::OutsideEnvelope);
                    }
                }
                last = Some((period.end(), day.date()));
            }
        }
        Ok(())
    }
}

impl Profile {
    /// The most that may be taken in the hour starting at `at`, from a daily
    /// quantity of `daily`. `periods` are the chosen swing periods of the day.
    fn hour_limit(
        &self,
        daily: Q,
        day: &GasDay,
        at: Instant,
        periods: &[TimeInterval],
    ) -> Result<Q> {
        match self {
            Self::Uniform(_) => ratio(times(daily, whole(3600))?, whole(day.duration_seconds())),
            Self::Capped { most, .. } => times(daily, *most),
            Self::Swing(c) => {
                let inside = periods.iter().any(|p| p.contains(at));
                let between =
                    periods.iter().any(|p| p.end() <= at) && periods.iter().any(|p| at < p.start());
                // The clause sets no separate limit for the other hours. Only
                // the highest authorized hour and the day's total bound them.
                times(
                    daily,
                    if between && !inside {
                        c.between
                    } else {
                        c.peak
                    },
                )
            }
        }
    }

    pub(crate) fn value(&self) -> V {
        let hours = |n: u8| V::unsigned(u64::from(n));
        match self {
            Self::Uniform(Citation::Clause(c)) => {
                object([("kind", text("uniform")), ("clause", text(c.as_str()))])
            }
            Self::Uniform(Citation::Assumption(a)) => {
                object([("kind", text("uniform")), ("assumption", text(a.as_str()))])
            }
            Self::Capped { clause, most } => object([
                ("kind", text("capped")),
                ("clause", text(clause.as_str())),
                ("most", number(*most)),
            ]),
            Self::Swing(c) => object([
                ("kind", text("swing")),
                ("clause", text(c.clause.as_str())),
                ("periods", hours(c.periods)),
                ("period_hours", hours(c.period_hours)),
                ("peak", number(c.peak)),
                ("apart_hours", hours(c.apart_hours)),
                ("overnight_hours", hours(c.overnight_hours)),
                ("between", number(c.between)),
                ("average", number(c.average)),
                (
                    "reading",
                    match &c.reading {
                        None => V::Null,
                        Some(DayEnd::WholeSchedule(r)) => object([
                            ("kind", text("whole_schedule")),
                            ("clause", text(r.as_str())),
                        ]),
                        Some(DayEnd::LiteralAverage(r)) => object([
                            ("kind", text("literal_average")),
                            ("clause", text(r.as_str())),
                        ]),
                    },
                ),
            ]),
        }
    }

    /// The total the day allows, or `None` when the clause leaves it undecided.
    pub fn day_limit(&self, daily: Q, day: &GasDay) -> Result<Option<Q>> {
        match self {
            Self::Swing(c) => c.day_total(daily, daily, day),
            _ => Ok(Some(daily)),
        }
    }
}

/// Elapsed prorated scheduled quantity (17.3.3): what the effective schedule
/// history would have flowed by an instant of the gas day. It never comes from
/// telemetry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Elapsed {
    day: GasDay,
    at: Instant,
    quantity: Q,
}
impl Elapsed {
    /// Nothing has flowed when the gas day opens.
    pub fn opening(day: &GasDay) -> Self {
        Self {
            day: day.clone(),
            at: day.span().start(),
            quantity: Q::ZERO,
        }
    }
    pub fn day(&self) -> &GasDay {
        &self.day
    }
    pub const fn at(&self) -> Instant {
        self.at
    }
    pub const fn quantity(&self) -> Q {
        self.quantity
    }
    fn left(&self) -> Result<Q> {
        let end = self.day.span().end();
        Ok(whole(end.checked_seconds_since(self.at).map_err(clock)?))
    }

    /// Flow until `next` under a gas-day total of `scheduled`:
    /// `E + (S - E) * elapsed / remaining`. A total below what has already
    /// flowed is refused (742).
    pub fn flow(&self, scheduled: Q, next: Instant) -> Result<Self> {
        if next <= self.at || next > self.day.span().end() {
            return Err(Error::DayBoundary);
        }
        if less(scheduled, self.quantity) {
            return Err(Error::BelowEpsq);
        }
        let run = whole(next.checked_seconds_since(self.at).map_err(clock)?);
        let flowed = ratio(times(minus(scheduled, self.quantity)?, run)?, self.left()?)?;
        Ok(Self {
            day: self.day.clone(),
            at: next,
            quantity: plus(self.quantity, flowed)?,
        })
    }

    /// The largest gas-day total uniform hourly service can still reach.
    pub fn reachable(&self, contract_daily: Q) -> Result<Q> {
        let rest = ratio(
            times(contract_daily, self.left()?)?,
            whole(self.day.duration_seconds()),
        )?;
        plus(self.quantity, rest)
    }
}

/// Whole gas days, or a start at a nomination cycle's flow instant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Term {
    from: CivilDate,
    until: CivilDate,
    over: TimeInterval,
    calendar: CalendarId,
}
impl Term {
    pub fn gas_days(
        calendar: &GasDayCalendar,
        zones: &ZoneDatabase,
        from: CivilDate,
        until: CivilDate,
    ) -> Result<Self> {
        let start = calendar.day(from, zones).map_err(clock)?.span().start();
        Self::starting(calendar, zones, from, start, until)
    }
    pub fn from_cycle(
        cycle: &CycleSchedule,
        zones: &ZoneDatabase,
        until: CivilDate,
    ) -> Result<Self> {
        let day = cycle.day();
        Self::starting(day.calendar(), zones, day.date(), cycle.flow_start(), until)
    }
    fn starting(
        calendar: &GasDayCalendar,
        zones: &ZoneDatabase,
        from: CivilDate,
        start: Instant,
        until: CivilDate,
    ) -> Result<Self> {
        let end = calendar.day(until, zones).map_err(clock)?.span().start();
        Ok(Self {
            from,
            until,
            over: span(start, end)?,
            calendar: calendar.id().clone(),
        })
    }
    pub const fn from(&self) -> CivilDate {
        self.from
    }
    /// The first gas day after the term.
    pub const fn until(&self) -> CivilDate {
        self.until
    }
    pub const fn over(&self) -> TimeInterval {
        self.over
    }
    pub fn calendar(&self) -> &CalendarId {
        &self.calendar
    }
    /// Gas days touched, a partial first day counting as one.
    pub fn days(&self) -> i64 {
        self.until.unix_days() - self.from.unix_days()
    }
    pub fn at_most_months(&self, months: i64) -> Result<bool> {
        Ok(self.until <= add_months(self.from, months)?)
    }
    pub(crate) fn value(&self) -> V {
        object([
            ("from", text(self.from)),
            ("until", text(self.until)),
            ("starts", instant(self.over.start())),
            ("ends", instant(self.over.end())),
            ("calendar", text(self.calendar.as_str())),
        ])
    }
}
