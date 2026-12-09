use super::{MultiplierError, fingerprint::Fingerprint};
use fpline_time::{AvailabilityTime, CivilDate, Instant, Month, SupportedTime, TimeInterval};
use fpline_units::{Digest, Rational, RoundingMode, RuntimeId, WorldId};
use fpline_units::rate_basis::{RateBasisAuthority, RateBasisKnowledgeCut};

pub const MAX_MULTIPLIER_TEXT_BYTES: usize = 4096;
pub const MAX_NOTICE_HISTORY: usize = 32;

/// A source owner's supplied reference. Construction checks structure, never
/// authenticates a receipt, retrieves bytes or admits a source to an authority cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePinSpec {
    pub world: WorldId,
    pub receipt: RuntimeId,
    pub receipt_digest: Digest,
    pub source_sha256: [u8; 32],
    pub locator: String,
    pub vintage: String,
    pub publication_time: SupportedTime,
    pub available_to_decider: AvailabilityTime,
    pub sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePin {
    pub(super) spec: SourcePinSpec,
    fingerprint: Digest,
}
impl SourcePin {
    pub fn from_supplied(spec: SourcePinSpec) -> Result<Self, MultiplierError> {
        if !spec.receipt.as_str().starts_with("rcpt_") || spec.sequence == 0 {
            return Err(MultiplierError::Invalid("source receipt or admission sequence"));
        }
        nonzero(spec.receipt_digest)?;
        if spec.source_sha256 == [0; 32] {
            return Err(MultiplierError::Invalid("zero source SHA-256"));
        }
        text(&spec.locator)?;
        text(&spec.vintage)?;
        let mut out = Fingerprint::new(b"fpline.regscreen.multiplier.source/1");
        out.source_spec(&spec);
        Ok(Self { spec, fingerprint: out.finish() })
    }
    pub fn spec(&self) -> &SourcePinSpec { &self.spec }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    pub(crate) fn require_known(&self, context: &NoticeContext) -> Result<(), MultiplierError> {
        if self.spec.world != context.world { return Err(MultiplierError::WorldMismatch); }
        let at = Instant::from_unix_seconds(context.cut.at_unix_seconds);
        if self.spec.sequence > context.cut.sequence
            || self.spec.publication_time.latest() > at {
            return Err(MultiplierError::AvailabilityLookahead);
        }
        match self.spec.available_to_decider {
            AvailabilityTime::Unknown => Err(MultiplierError::VintageUnspecified),
            AvailabilityTime::Supported(time) if !time.available_by(at) => {
                Err(MultiplierError::AvailabilityLookahead)
            }
            AvailabilityTime::Supported(_) => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NoticeHistoryRole { Order, Erratum, Reinstatement, Supersession }

/// History is retained as evidence supplied by the selecting owner. This module
/// does not rank competing orders or infer precedence from publication time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeHistoryEvidence {
    pub role: NoticeHistoryRole,
    pub accession: String,
    pub effective: TimeInterval,
    pub source: SourcePin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeContext {
    pub world: WorldId,
    pub cut: RateBasisKnowledgeCut,
    pub index_year: i32,
    pub notice_version: String,
    pub accession: String,
    pub docket: String,
    pub effective: TimeInterval,
    /// Explicit fixed offset defining the notice's July-to-June civil calendar.
    pub reporting_utc_offset_seconds: i32,
    pub notice_source: SourcePin,
    /// The owner's selection decision for this exact cut and effective interval.
    pub selection_source: SourcePin,
    pub authority: RateBasisAuthority,
    pub history: Vec<NoticeHistoryEvidence>,
}
impl NoticeContext {
    fn validate(&self) -> Result<(), MultiplierError> {
        if !(3..=9998).contains(&self.index_year)
            || !(-50_400..=50_400).contains(&self.reporting_utc_offset_seconds)
            || self.reporting_utc_offset_seconds % 60 != 0
            || !self.cut.anchor.as_str().starts_with("anc_") || self.cut.sequence == 0 {
            return Err(MultiplierError::Invalid("notice calendar or knowledge cut"));
        }
        for value in [&self.notice_version, &self.accession, &self.docket] { text(value)?; }
        if !self.authority.fact.as_str().starts_with("lf_") {
            return Err(MultiplierError::Invalid("notice authority must name a LegalFact"));
        }
        let july = |year| {
            CivilDate::new(year, 7, 1)
                .and_then(|date| Instant::from_utc(date, 0, 0, 0))
                .and_then(|at| at.checked_add_seconds(-i64::from(self.reporting_utc_offset_seconds)))
                .map_err(|_| MultiplierError::Invalid("index-year interval"))
        };
        let full_year = TimeInterval::new(july(self.index_year)?, july(self.index_year + 1)?)
            .map_err(|_| MultiplierError::Invalid("index-year interval"))?;
        if !full_year.contains_interval(self.effective) {
            return Err(MultiplierError::Invalid("notice interval outside its index year"));
        }
        self.notice_source.require_known(self)?;
        self.selection_source.require_known(self)?;
        if self.history.len() > MAX_NOTICE_HISTORY {
            return Err(MultiplierError::Invalid("notice history bound"));
        }
        for row in &self.history {
            text(&row.accession)?;
            row.source.require_known(self)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonthlyCalendar { CalendarYear }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservationStatus {
    Preliminary,
    Final,
    /// The captured release did not mark the observation as preliminary or final.
    Unmarked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonthlyObservation {
    pub series_id: String,
    pub period: Month,
    /// A frozen publisher release snapshot, distinct from the observation month.
    pub release_vintage: String,
    pub raw_token: String,
    pub status: ObservationStatus,
    pub source: SourcePin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonthlySetSpec {
    pub series_id: String,
    pub calendar_year: i32,
    pub release_vintage: String,
    pub source: SourcePin,
    pub observations: Vec<MonthlyObservation>,
}

/// One explicitly pinned annual release snapshot. Twelve ordinary months are
/// required. A pseudo-month, duplicate, interpolation or mixed snapshot is never
/// repaired. Independently assembled cross-release sets require a future profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonthlySet {
    pub(super) spec: MonthlySetSpec,
    pub(super) values: [Rational; 12],
    fingerprint: Digest,
}
impl MonthlySet {
    pub fn from_supplied(mut spec: MonthlySetSpec) -> Result<Self, MultiplierError> {
        text(&spec.series_id)?;
        text(&spec.release_vintage)?;
        if !(1..=9999).contains(&spec.calendar_year) || spec.observations.len() != 12 {
            return Err(MultiplierError::Invalid("exactly twelve monthly observations required"));
        }
        if spec.source.spec.vintage != spec.release_vintage {
            return Err(MultiplierError::MonthlyVintageMismatch);
        }
        spec.observations.sort_by_key(|row| row.period);
        let mut values = [Rational::ZERO; 12];
        for (index, row) in spec.observations.iter().enumerate() {
            if row.series_id != spec.series_id { return Err(MultiplierError::SeriesMismatch); }
            if row.period.year() != spec.calendar_year || usize::from(row.period.month()) != index + 1 {
                return Err(MultiplierError::Invalid("duplicate, missing or wrong-year month"));
            }
            if row.release_vintage != spec.release_vintage
                || row.source.spec.vintage != row.release_vintage
                || row.source.spec.world != spec.source.spec.world {
                return Err(MultiplierError::MonthlyVintageMismatch);
            }
            values[index] = decimal(&row.raw_token)?.value;
            if !values[index].is_positive() {
                return Err(MultiplierError::Invalid("PPI values must be positive"));
            }
        }
        let mut out = Fingerprint::new(b"fpline.regscreen.multiplier.monthly-set/1");
        out.monthly_spec(&spec);
        Ok(Self { spec, values, fingerprint: out.finish() })
    }
    pub fn spec(&self) -> &MonthlySetSpec { &self.spec }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    pub(super) fn require_known(&self, context: &NoticeContext) -> Result<(), MultiplierError> {
        self.spec.source.require_known(context)?;
        for row in &self.spec.observations { row.source.require_known(context)?; }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedRounding {
    pub id: String,
    pub mode: RoundingMode,
    pub source: SourcePin,
}
impl PinnedRounding {
    fn validate(&self, context: &NoticeContext) -> Result<(), MultiplierError> {
        text(&self.id)?;
        self.source.require_known(context)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublishedAnnualFigure {
    pub year: i32,
    pub raw_token: String,
    pub source: SourcePin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "Preserve the public PublishedFigures variant's by-value pair of source-pinned figures")]
pub enum AnnualPrecision {
    /// The notice's figures bind. Monthly means and their signed differences
    /// remain diagnostics, even when they differ from these published figures.
    PublishedFigures {
        decimal_places: u8,
        prior: PublishedAnnualFigure,
        recent: PublishedAnnualFigure,
    },
    /// Round each exact twelve-month mean once under this preselected rule.
    RoundedMonthlyMean { decimal_places: u8, rounding: PinnedRounding },
    /// Kept explicit in a supplied spec; it cannot construct a usable basis.
    Unstated,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeBasisSpec {
    pub context: NoticeContext,
    pub series_id: String,
    pub monthly_calendar: MonthlyCalendar,
    /// Exact fingerprints of the selected y-2 and y-1 monthly snapshots.
    pub prior_monthly_set: Digest,
    pub recent_monthly_set: Digest,
    pub annual_precision: AnnualPrecision,
    /// Retain the source token, e.g. `PPI-FG − 0.55%`, independently of the ratio.
    pub adjustment_token: String,
    pub signed_adjustment: Rational,
    pub adjustment_source: SourcePin,
    pub multiplier_rounding: PinnedRounding,
    /// The independent comparator, never an input to the reconstruction formula.
    pub published_multiplier_token: String,
    pub published_multiplier_source: SourcePin,
}

/// Opaque structural binding of an owner's selected notice and monthly pins.
/// This is not an authenticated NoticeBasis, recorded LegalFact or KA receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeBasis {
    pub(super) spec: NoticeBasisSpec,
    source_cut: RateBasisKnowledgeCut,
    pub(super) published_millionths: i128,
    fingerprint: Digest,
}
impl NoticeBasis {
    /// Compatibility profile for callers whose sources and authority share a
    /// single sequence space. Store-backed consumers use the explicit variant.
    pub fn from_supplied(spec: NoticeBasisSpec) -> Result<Self, MultiplierError> {
        let source_cut = spec.context.cut.clone();
        Self::from_supplied_at_source_cut(spec, source_cut)
    }

    /// Source receipts retain their native capture sequences. The source and
    /// legal cuts must identify the same whole anchor and decision time, but
    /// their sequence numbers are independent.
    pub fn from_supplied_at_source_cut(
        mut spec: NoticeBasisSpec, source_cut: RateBasisKnowledgeCut,
    ) -> Result<Self, MultiplierError> {
        if source_cut.anchor != spec.context.cut.anchor
            || source_cut.at_unix_seconds != spec.context.cut.at_unix_seconds
            || spec.context.cut.sequence == 0
        { return Err(MultiplierError::Invalid("source and legal cuts require one anchor and decision time")); }
        let mut source_context = spec.context.clone();
        source_context.cut = source_cut.clone();
        source_context.validate()?;
        // This is an evidence set, not a precedence chain. Import ordering must
        // not change identity, and sorting never resolves competing authorities.
        spec.context.history.sort_by(|left, right| {
            left.role.cmp(&right.role).then(left.accession.cmp(&right.accession))
                .then(left.effective.cmp(&right.effective))
                .then(left.source.fingerprint().cmp(&right.source.fingerprint()))
        });
        text(&spec.series_id)?;
        nonzero(spec.prior_monthly_set)?;
        nonzero(spec.recent_monthly_set)?;
        if spec.prior_monthly_set == spec.recent_monthly_set {
            return Err(MultiplierError::Invalid("two different annual monthly sets required"));
        }
        match &spec.annual_precision {
            AnnualPrecision::PublishedFigures { decimal_places, prior, recent } => {
                if *decimal_places > 38 || prior.year != spec.context.index_year - 2
                    || recent.year != spec.context.index_year - 1 {
                    return Err(MultiplierError::Invalid("published annual year or precision"));
                }
                for figure in [prior, recent] {
                    let parsed = decimal(&figure.raw_token)?;
                    if parsed.scale != *decimal_places || !parsed.value.is_positive() {
                        return Err(MultiplierError::Invalid("published annual figure or precision"));
                    }
                    figure.source.require_known(&source_context)?;
                }
            }
            AnnualPrecision::RoundedMonthlyMean { decimal_places, rounding } => {
                if *decimal_places > 38 { return Err(MultiplierError::Invalid("annual precision")); }
                rounding.validate(&source_context)?;
            }
            AnnualPrecision::Unstated => return Err(MultiplierError::PrecisionUnstated),
        }
        if adjustment(&spec.adjustment_token)? != spec.signed_adjustment {
            return Err(MultiplierError::AdjustmentMismatch);
        }
        spec.adjustment_source.require_known(&source_context)?;
        spec.multiplier_rounding.validate(&source_context)?;
        spec.published_multiplier_source.require_known(&source_context)?;
        let published = decimal(&spec.published_multiplier_token)?;
        if published.scale != 6 || !published.value.is_positive() {
            return Err(MultiplierError::Invalid("published multiplier must be positive with six decimals"));
        }
        let published_millionths = published.value.round_scaled(6, RoundingMode::Exact)?.value;
        let mut out = Fingerprint::new(b"fpline.regscreen.multiplier.notice-basis/2");
        out.notice_spec(&spec);
        out.source_cut(&source_cut);
        Ok(Self { spec, source_cut, published_millionths, fingerprint: out.finish() })
    }
    pub fn spec(&self) -> &NoticeBasisSpec { &self.spec }
    pub fn context(&self) -> &NoticeContext { &self.spec.context }
    pub fn source_cut(&self) -> &RateBasisKnowledgeCut { &self.source_cut }
    pub(crate) fn source_context(&self) -> NoticeContext {
        let mut context = self.spec.context.clone();
        context.cut = self.source_cut.clone();
        context
    }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub const fn published_millionths(&self) -> i128 { self.published_millionths }
    pub fn derived_offset(&self) -> Result<Rational, MultiplierError> {
        Ok(self.spec.signed_adjustment.checked_neg()?)
    }
}

pub(super) struct Decimal { pub value: Rational, pub scale: u8 }

/// Deliberately bounded source-number profile: plain signed decimal only. No
/// exponent, comma, locale, whitespace trimming or conversion through float.
pub(super) fn decimal(token: &str) -> Result<Decimal, MultiplierError> {
    if token.is_empty() || token.len() > 80 { return Err(MultiplierError::Invalid("decimal token bound")); }
    let (negative, unsigned) = if let Some(value) = token.strip_prefix('-') {
        (true, value)
    } else { (false, token.strip_prefix('+').unwrap_or(token)) };
    let (integer, fraction) = match unsigned.split_once('.') {
        Some((integer, fraction)) if !fraction.is_empty() => (integer, fraction),
        Some(_) => return Err(MultiplierError::Invalid("decimal token")),
        None => (unsigned, ""),
    };
    if integer.is_empty() || fraction.len() > 38
        || !integer.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(MultiplierError::Invalid("decimal token"));
    }
    let magnitude = integer.bytes().chain(fraction.bytes()).try_fold(0_u128, |value, b| {
        value.checked_mul(10).and_then(|value| value.checked_add(u128::from(b - b'0')))
            .ok_or(MultiplierError::Invalid("decimal coefficient overflow"))
    })?;
    let signed = if negative && magnitude == 1_u128 << 127 { i128::MIN }
        else {
            let value = i128::try_from(magnitude)
                .map_err(|_| MultiplierError::Invalid("decimal coefficient overflow"))?;
            if negative { -value } else { value }
        };
    let scale = fraction.len() as u8;
    Ok(Decimal { value: Rational::from_decimal(signed, scale)?, scale })
}

pub(super) fn adjustment(token: &str) -> Result<Rational, MultiplierError> {
    text(token)?;
    let suffix = token.strip_prefix("PPI-FG")
        .ok_or(MultiplierError::Invalid("adjustment token profile"))?.trim_start_matches(' ');
    let (negative, amount) = if let Some(value) = suffix.strip_prefix('-').or_else(|| suffix.strip_prefix('−')) {
        (true, value)
    } else if let Some(value) = suffix.strip_prefix('+') { (false, value) }
        else { return Err(MultiplierError::Invalid("explicit adjustment sign required")); };
    let amount = amount.trim_start_matches(' ').strip_suffix('%')
        .ok_or(MultiplierError::Invalid("adjustment percentage token"))?;
    if amount.starts_with('+') || amount.starts_with('-') {
        return Err(MultiplierError::Invalid("duplicate adjustment sign"));
    }
    let percent = decimal(amount)?.value;
    let ratio = percent.checked_div(Rational::from_integer(100))?;
    Ok(if negative { ratio.checked_neg()? } else { ratio })
}

pub(super) fn text(value: &str) -> Result<(), MultiplierError> {
    if value.trim().is_empty() || value.len() > MAX_MULTIPLIER_TEXT_BYTES
        || value.chars().any(char::is_control) {
        Err(MultiplierError::Invalid("empty, control-bearing or oversized source text"))
    } else { Ok(()) }
}
pub(super) fn nonzero(value: Digest) -> Result<(), MultiplierError> {
    if value.as_bytes() == &[0; 32] { Err(MultiplierError::Invalid("zero evidence digest")) }
    else { Ok(()) }
}
