//! Length-framed in-process identities, not a new persisted format or receipt.
use super::input::*;
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{Digest, Rational, RoundingMode, hash};
use fpline_units::rate_basis::{RateBasisAuthorityStatus, RateBasisKnowledgeCut};

pub(super) struct Fingerprint(Vec<u8>);
impl Fingerprint {
    pub(super) fn new(domain: &[u8]) -> Self {
        let mut value = Self(Vec::new());
        value.bytes(domain);
        value
    }
    pub(super) fn finish(self) -> Digest { hash(&self.0) }
    fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        self.0.extend_from_slice(bytes);
    }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn tag(&mut self, value: u8) { self.0.push(value); }
    fn i64(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    pub(super) fn i128(&mut self, value: i128) { self.0.extend_from_slice(&value.to_le_bytes()); }
    pub(super) fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    pub(super) fn source_cut(&mut self, value: &RateBasisKnowledgeCut) {
        self.text(value.anchor.as_str());
        self.u64(value.sequence);
        self.i64(value.at_unix_seconds);
    }
    pub(super) fn rational(&mut self, value: Rational) {
        self.i128(value.numerator());
        self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    fn interval(&mut self, value: TimeInterval) {
        self.i64(value.start().unix_seconds());
        self.i64(value.end().unix_seconds());
    }
    fn mode(&mut self, mode: RoundingMode) {
        self.tag(match mode {
            RoundingMode::Exact => 0, RoundingMode::TowardZero => 1,
            RoundingMode::AwayFromZero => 2, RoundingMode::Floor => 3,
            RoundingMode::Ceiling => 4, RoundingMode::HalfUp => 5,
            RoundingMode::HalfDown => 6, RoundingMode::HalfEven => 7,
            RoundingMode::HalfAwayFromZero => 8, RoundingMode::HalfTowardZero => 9,
        });
    }
    pub(super) fn source_spec(&mut self, value: &SourcePinSpec) {
        self.bytes(&value.world.to_canonical_bytes());
        self.text(value.receipt.as_str());
        self.digest(value.receipt_digest);
        self.0.extend_from_slice(&value.source_sha256);
        self.text(&value.locator);
        self.text(&value.vintage);
        self.i64(value.publication_time.earliest().unix_seconds());
        self.i64(value.publication_time.latest().unix_seconds());
        match value.available_to_decider {
            AvailabilityTime::Unknown => self.tag(0),
            AvailabilityTime::Supported(time) => {
                self.tag(1);
                self.i64(time.earliest().unix_seconds());
                self.i64(time.latest().unix_seconds());
            }
        }
        self.u64(value.sequence);
    }
    pub(super) fn monthly_spec(&mut self, value: &MonthlySetSpec) {
        self.text(&value.series_id);
        self.i64(i64::from(value.calendar_year));
        self.text(&value.release_vintage);
        self.digest(value.source.fingerprint());
        self.u64(value.observations.len() as u64);
        for row in &value.observations {
            self.text(&row.series_id);
            self.i64(i64::from(row.period.year()));
            self.tag(row.period.month());
            self.text(&row.release_vintage);
            self.text(&row.raw_token);
            self.tag(match row.status {
                ObservationStatus::Preliminary => 0, ObservationStatus::Final => 1,
                ObservationStatus::Unmarked => 2,
            });
            self.digest(row.source.fingerprint());
        }
    }
    fn rounding(&mut self, value: &PinnedRounding) {
        self.text(&value.id);
        self.mode(value.mode);
        self.digest(value.source.fingerprint());
    }
    pub(super) fn notice_spec(&mut self, value: &NoticeBasisSpec) {
        let context = &value.context;
        self.bytes(&context.world.to_canonical_bytes());
        self.text(context.cut.anchor.as_str());
        self.u64(context.cut.sequence);
        self.i64(context.cut.at_unix_seconds);
        self.i64(i64::from(context.index_year));
        self.text(&context.notice_version);
        self.text(&context.accession);
        self.text(&context.docket);
        self.interval(context.effective);
        self.i64(i64::from(context.reporting_utc_offset_seconds));
        self.digest(context.notice_source.fingerprint());
        self.digest(context.selection_source.fingerprint());
        self.text(context.authority.fact.as_str());
        self.text(context.authority.clause.as_str());
        self.tag(match context.authority.status {
            RateBasisAuthorityStatus::Proposed => 0,
            RateBasisAuthorityStatus::Filed => 1,
            RateBasisAuthorityStatus::Operative => 2,
        });
        self.u64(context.history.len() as u64);
        for row in &context.history {
            self.tag(match row.role {
                NoticeHistoryRole::Order => 0, NoticeHistoryRole::Erratum => 1,
                NoticeHistoryRole::Reinstatement => 2, NoticeHistoryRole::Supersession => 3,
            });
            self.text(&row.accession);
            self.interval(row.effective);
            self.digest(row.source.fingerprint());
        }
        self.text(&value.series_id);
        self.tag(match value.monthly_calendar { MonthlyCalendar::CalendarYear => 0 });
        self.digest(value.prior_monthly_set);
        self.digest(value.recent_monthly_set);
        match &value.annual_precision {
            AnnualPrecision::PublishedFigures { decimal_places, prior, recent } => {
                self.tag(0);
                self.tag(*decimal_places);
                for figure in [prior, recent] {
                    self.i64(i64::from(figure.year));
                    self.text(&figure.raw_token);
                    self.digest(figure.source.fingerprint());
                }
            }
            AnnualPrecision::RoundedMonthlyMean { decimal_places, rounding } => {
                self.tag(1);
                self.tag(*decimal_places);
                self.rounding(rounding);
            }
            AnnualPrecision::Unstated => self.tag(2),
        }
        self.text(&value.adjustment_token);
        self.rational(value.signed_adjustment);
        self.digest(value.adjustment_source.fingerprint());
        self.rounding(&value.multiplier_rounding);
        self.text(&value.published_multiplier_token);
        self.digest(value.published_multiplier_source.fingerprint());
    }
}
