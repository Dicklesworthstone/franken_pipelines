//! Regulatory clocks and quantity-class guards for `OB-PIN`, `OB-OAC`, and
//! `OB-NONOTICE` (`BD-028`, `§9.3`, `§17.4`, `§40.5`, 18 CFR 284.13(d)(1),
//! Order No. 720 ¶160, MOR C079/C080).
//!
//! Uses `fpline-time` directly; carries zero second calendar implementation.

use std::fmt;

use fpline_core::Digest;
use fpline_time::business::{
    BusinessCalendarRegistry, BusinessDate, CalendarError, CalendarRequest,
    CalendarUnavailableCause,
};
use fpline_time::{CivilDate, Cycle, GasDay, Instant, Month, TimeError, ZoneDatabase};

/// Refusal `FPLINE-REF-507 FoundationStale` emitted when an `OB-PIN` row expires.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinRefusal {
    pub row_id: String,
    pub age_days: i64,
    pub cadence_days: i64,
    pub freshness_required: bool,
}

impl PinRefusal {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        507
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        "FoundationStale"
    }

    /// Exit `0` as a warning when freshness is not required, or exit `8` when a gate requires freshness.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        if self.freshness_required { 8 } else { 0 }
    }

    #[must_use]
    pub const fn certificate_tag(&self) -> &'static str {
        "stale_foundation"
    }
}

/// Evaluation of one `OB-PIN` stack-lock row against an explicit `as_of` date.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinEvaluation {
    pub row_id: String,
    pub age_days: i64,
    pub cadence_days: i64,
    pub reserve_ob_pin: bool,
    pub stale: bool,
    pub refusal: Option<PinRefusal>,
}

/// Evaluate `OB-PIN` drift cadence (`age_days > cadence_days` -> reserve `OB-PIN`, mark `stale`, emit `507`).
#[must_use]
pub fn evaluate_pin_cadence(
    row_id: &str,
    last_verified: CivilDate,
    cadence_days: i64,
    as_of: CivilDate,
    freshness_required: bool,
) -> PinEvaluation {
    let age_days = as_of.unix_days() - last_verified.unix_days();
    let effective_cadence = cadence_days.max(0);
    // Negative age (future-dated verification timestamp) or age beyond cadence both fail freshness.
    let stale = age_days < 0 || age_days > effective_cadence;
    let refusal = stale.then(|| PinRefusal {
        row_id: row_id.to_owned(),
        age_days,
        cadence_days: effective_cadence,
        freshness_required,
    });
    PinEvaluation {
        row_id: row_id.to_owned(),
        age_days,
        cadence_days: effective_cadence,
        reserve_ob_pin: stale,
        stale,
        refusal,
    }
}

/// Error rejecting illegal `D + 3` attachment to `OB-OAC` (`§9.3`, MOR C079/C080).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OacClockError {
    DPlus3ForbiddenForOac { gas_day: CivilDate, cycle: Cycle },
}

impl fmt::Display for OacClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DPlus3ForbiddenForOac { gas_day, cycle } => write!(
                f,
                "§9.3 / MOR C079: D+3 clock is strictly forbidden on OB-OAC for ({gas_day}, {cycle:?}); OAC posts per cycle"
            ),
        }
    }
}

impl std::error::Error for OacClockError {}

/// Per-cycle `OB-OAC` schedule bound to `(gas_day, cycle)` with NO D+3 deadline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OacSchedule {
    pub gas_day: CivilDate,
    pub cycle: Cycle,
    pub gas_day_duration_seconds: i64,
    pub calendar_id: String,
    pub vintage_key: String,
}

impl OacSchedule {
    /// Rejects any caller attempt to attach a D+3 deadline to an `OB-OAC` posting schedule.
    pub fn attach_d_plus_3_deadline(&self, _cutoff: Instant) -> Result<(), OacClockError> {
        Err(OacClockError::DPlus3ForbiddenForOac {
            gas_day: self.gas_day,
            cycle: self.cycle,
        })
    }
}

/// Reserve a per-cycle `OB-OAC` schedule from `fpline-time`'s `GasDay` and NAESB `Cycle`.
#[must_use]
pub fn schedule_oac_obligation(gas_day: &GasDay, cycle: Cycle) -> OacSchedule {
    let date = gas_day.date();
    let cycle_code = cycle.code();
    OacSchedule {
        gas_day: date,
        cycle,
        gas_day_duration_seconds: gas_day.duration_seconds(),
        calendar_id: gas_day.calendar().id().as_str().to_owned(),
        vintage_key: format!("oac:{date}:{cycle_code}"),
    }
}

/// Derived 10-business-day post-month-end revision deadline for `OB-NONOTICE`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MonthlyRevisionDeadline {
    Resolved(BusinessDate),
    Unavailable {
        reason: &'static str,
        cause: Option<CalendarUnavailableCause>,
        detail: String,
        preserved_obligation: bool,
    },
}

/// Independent estimate (D+3 strictly before 11:30 CCT) and monthly revision
/// (10 business days after flow month end) deadlines for `OB-NONOTICE`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoNoticeDeadlines {
    pub gas_day: CivilDate,
    pub gas_day_duration_seconds: i64,
    pub estimate_cutoff_exclusive: Instant,
    pub estimate_vintage_key: String,
    pub revision_vintage_key: String,
    pub monthly_revision: MonthlyRevisionDeadline,
}

// The service decodes the request and the edition from one source. A match
// between those two alone does not establish applicability to this duty.
fn inapplicable_calendar(req: &CalendarRequest, zone: &str) -> Option<CalendarUnavailableCause> {
    let scope = req.scope();
    if !matches!(scope.jurisdiction(), "US" | "US-FED")
        || scope.authority() != "FERC"
        || !matches!(scope.rule(), "18-CFR-284.13" | "18-CFR-284.13(d)(1)")
    {
        Some(CalendarUnavailableCause::WrongScope)
    } else if req.zone() != zone {
        Some(CalendarUnavailableCause::WrongZone)
    } else {
        None
    }
}

/// Compute `OB-NONOTICE` deadlines using `fpline-time` directly.
///
/// - Best estimate cutoff: strictly before `11:30:00` in `gas_day`'s CCT zone on `D + 3`
///   (exact across 23 h, 24 h, and 25 h DST gas days).
/// - Monthly revision: 10 business days after the end of `gas_day`'s month using the
///   pinned `BusinessCalendarRegistry`. If the calendar is missing, wrong-scope, wrong-zone,
///   or outside its effective interval, returns `Unavailable { reason: "missing_business_day_calendar" }`
///   while preserving the D+3 estimate deadline and open obligation.
pub fn compute_nonotice_deadlines(
    gas_day: &GasDay,
    zones: &ZoneDatabase,
    business_calendars: Option<&BusinessCalendarRegistry>,
    business_request: Option<&CalendarRequest>,
) -> Result<NoNoticeDeadlines, TimeError> {
    let date = gas_day.date();
    let d_plus_3 = date.checked_add_days(3)?;
    let cutoff = zones.resolve_local(gas_day.calendar().zone(), d_plus_3, 11, 30, 0)?;

    let month_end = Month::new(date.year(), date.month())?.end_inclusive();
    let applicability = business_request.and_then(|req| inapplicable_calendar(req, gas_day.calendar().zone()));
    let monthly_revision = match (business_calendars, business_request, applicability) {
        (Some(_), Some(_), Some(cause)) => MonthlyRevisionDeadline::Unavailable {
            reason: "missing_business_day_calendar",
            cause: Some(cause),
            detail: "calendar does not govern this no-notice posting".into(),
            preserved_obligation: true,
        },
        (Some(reg), Some(req), None) => match reg.add_business_days(req, month_end, 10) {
            Ok(bdate) => MonthlyRevisionDeadline::Resolved(bdate),
            Err(CalendarError::Unavailable(u)) => MonthlyRevisionDeadline::Unavailable {
                reason: u.reason(),
                cause: Some(u.cause()),
                detail: format!("{u:?}"),
                preserved_obligation: true,
            },
            Err(other) => MonthlyRevisionDeadline::Unavailable {
                reason: "missing_business_day_calendar",
                cause: None,
                detail: other.to_string(),
                preserved_obligation: true,
            },
        },
        _ => MonthlyRevisionDeadline::Unavailable {
            reason: "missing_business_day_calendar",
            cause: Some(CalendarUnavailableCause::Missing),
            detail: "no business-day calendar bound at registration".into(),
            preserved_obligation: true,
        },
    };

    Ok(NoNoticeDeadlines {
        gas_day: date,
        gas_day_duration_seconds: gas_day.duration_seconds(),
        estimate_cutoff_exclusive: cutoff,
        estimate_vintage_key: format!("nonotice:estimate:{date}"),
        revision_vintage_key: format!("nonotice:revision:{:04}-{:02}", date.year(), date.month()),
        monthly_revision,
    })
}

/// Timeliness check for an evidenced `OB-NONOTICE` publication against the exclusive D+3 11:30 CCT cutoff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoNoticeTimeliness {
    pub timely: bool,
    pub published_at: Instant,
    pub cutoff_exclusive: Instant,
    pub availability_time: Instant,
    pub receipt_digest: Digest,
}

/// Exclusive cutoff rule: ONLY `published_at < cutoff_exclusive` is timely; preserves actual
/// publication receipt and independent availability time in all cases (before, at, or after cutoff).
#[must_use]
pub fn evaluate_nonotice_timeliness(
    published_at: Instant,
    availability_time: Instant,
    cutoff_exclusive: Instant,
    receipt_digest: Digest,
) -> NoNoticeTimeliness {
    NoNoticeTimeliness {
        timely: published_at < cutoff_exclusive,
        published_at,
        cutoff_exclusive,
        availability_time,
        receipt_digest,
    }
}

/// Refusal `FPLINE-REF-748 PostingMissed` (exit 3) when a deadline passes with no evidenced posting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostingMissedRefusal {
    pub obligation_id: String,
    pub cutoff: Instant,
    pub observed_at: Instant,
}

impl PostingMissedRefusal {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        748
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        "PostingMissed"
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }
}

/// Refusal `FPLINE-REF-245 ScheduledAsMeasured` (exit 3) when a scheduled posting is offered as measured.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledAsMeasuredRefusal {
    pub fact_id: String,
    pub actual_class: QuantityClass,
}

impl ScheduledAsMeasuredRefusal {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        245
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        "ScheduledAsMeasured"
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }
}

/// Separated public posting quantity classes (`B7 D-10`, `BD-028`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum QuantityClass {
    Capacity,
    Scheduled,
    NoNotice,
    Measured,
}

/// Evidenced public posting record preserving its quantity class and independent availability time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostingFact {
    pub fact_id: String,
    pub gas_day: CivilDate,
    pub vintage_key: String,
    pub quantity_class: QuantityClass,
    pub availability_time: Instant,
    pub source_digest: Digest,
}

impl PostingFact {
    /// Enforce `B7 D-10`: reading a scheduled posting where a measured quantity is required
    /// refuses with `245 ScheduledAsMeasured` (exit 3).
    pub fn require_measured(&self) -> Result<&Self, ScheduledAsMeasuredRefusal> {
        if self.quantity_class == QuantityClass::Measured {
            Ok(self)
        } else {
            Err(ScheduledAsMeasuredRefusal {
                fact_id: self.fact_id.clone(),
                actual_class: self.quantity_class,
            })
        }
    }
}
