//! Eligibility after authorization and replay. Only an independently verified
//! resolution can enter the prospective denominator. Clock verification by
//! itself distinguishes unresolved cases without admitting an outcome.

use crate::{ResolutionDisposition, resolved_score::{VerifiedForecastScore, VerifiedReceiptWindow}};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TargetTiming { Before, Overlaps, InPeriod }

impl VerifiedReceiptWindow {
    /// Both bounds are inclusive. Neither the nominal instant nor the
    /// earliest supported time suffices to prove strict precedence.
    pub fn target_timing(self, start: i64) -> TargetTiming {
        if self.latest_unix_secs < start { TargetTiming::Before }
        else if self.earliest_unix_secs >= start { TargetTiming::InPeriod }
        else { TargetTiming::Overlaps }
    }

    pub fn supports_after(self, nominal: i64, cutoff: i64) -> bool {
        cutoff < self.earliest_unix_secs && self.earliest_unix_secs <= nominal
            && nominal <= self.latest_unix_secs
    }

    pub fn within_t1_period(self, commit_latest: i64) -> bool {
        commit_latest <= self.earliest_unix_secs && self.earliest_unix_secs <= self.latest_unix_secs
            && self.latest_unix_secs < crate::m0_register::M0_END_CUTOFF_2027_02_26_UTC
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiptStatus { Missing, Unverified, Verified(TargetTiming) }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State { Counted, Pending, Nowcast, Excluded }

impl State {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Counted => "counted", Self::Pending => "pending",
            Self::Nowcast => "nowcast", Self::Excluded => "excluded",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Eligibility {
    state: State,
    reason: Option<&'static str>,
    effective: Option<&'static str>,
    timing_verified: bool,
    admissible: bool,
    verification_failed: bool,
}

impl Eligibility {
    pub fn unresolved(issued_nowcast: bool, receipt: ReceiptStatus) -> Self {
        let (state, reason) = match (issued_nowcast, receipt) {
            (true, _) => (State::Nowcast, "nowcast_at_issue"),
            (_, ReceiptStatus::Missing) => (State::Pending, "missing_receipt"),
            (_, ReceiptStatus::Unverified) => (State::Excluded, "receipt_unverified"),
            (_, ReceiptStatus::Verified(TargetTiming::Before)) => (State::Pending, "awaiting_outcome"),
            (_, ReceiptStatus::Verified(TargetTiming::InPeriod)) => (State::Nowcast, "in_period_receipt"),
            (_, ReceiptStatus::Verified(TargetTiming::Overlaps)) => (State::Excluded, "receipt_not_before_target"),
        };
        Self { state, reason: Some(reason), effective: None, admissible: false,
            timing_verified: matches!(receipt, ReceiptStatus::Verified(_)),
            verification_failed: receipt == ReceiptStatus::Unverified }
    }

    /// A failed outcome verification can still have an authenticated receipt.
    pub fn unverifiable(issued_nowcast: bool, timing_verified: bool, unavailable: bool) -> Self {
        let (state, reason) = if issued_nowcast { (State::Nowcast, "nowcast_at_issue") }
            else if unavailable { (State::Excluded, "verification_unavailable") }
            else { (State::Excluded, "verification_failed") };
        Self { state, reason: Some(reason), timing_verified, effective: None,
            admissible: false, verification_failed: true }
    }

    pub const fn state(&self) -> State { self.state }
    pub const fn reason(&self) -> Option<&'static str> { self.reason }
    pub const fn effective(&self) -> Option<&'static str> { self.effective }
    pub const fn admissible(&self) -> bool { self.admissible }
    pub const fn refusal_code(&self) -> Option<u64> { if self.verification_failed { Some(608) } else { None } }
    pub const fn authentication(&self) -> &'static str {
        if self.effective.is_some() { "independently_verified" }
        else if self.timing_verified { "timing_verified" }
        else { "not_verified" }
    }
}

impl VerifiedForecastScore {
    pub fn prospective(&self) -> bool {
        matches!(self.effective_disposition(), ResolutionDisposition::Counted)
            && !self.registration().is_nowcast_at_issue
            && self.receipt_latest_unix_secs() < self.registration().target_start_unix_secs
    }

    pub fn eligibility(&self) -> Eligibility {
        let disposition = self.effective_disposition();
        let (state, reason) = if self.prospective() { (State::Counted, None) }
            else if self.registration().is_nowcast_at_issue || matches!(disposition, ResolutionDisposition::Nowcast) {
                (State::Nowcast, Some("nowcast"))
            } else { (State::Excluded, Some(disposition.as_str())) };
        Eligibility { state, reason, effective: Some(disposition.as_str()), timing_verified: true,
            admissible: matches!(disposition, ResolutionDisposition::Counted | ResolutionDisposition::Nowcast),
            verification_failed: false }
    }
}

#[derive(Default, Debug, Eq, PartialEq)]
pub struct PopulationCounts {
    pub counted: u64,
    pub pending: u64,
    pub excluded: u64,
    pub nowcast: u64,
    pub authenticated: u64,
    pub admissible: u64,
    pub first_exclusion: Option<&'static str>,
}

impl PopulationCounts {
    /// Callers iterate deduplicated registration IDs in canonical order.
    pub fn record(&mut self, entry: Eligibility) {
        self.authenticated += u64::from(entry.timing_verified);
        self.admissible += u64::from(entry.admissible);
        self.first_exclusion = self.first_exclusion.or(entry.reason);
        match entry.state {
            State::Counted => self.counted += 1,
            State::Pending => self.pending += 1,
            State::Nowcast => self.nowcast += 1,
            State::Excluded => self.excluded += 1,
        }
    }
}
