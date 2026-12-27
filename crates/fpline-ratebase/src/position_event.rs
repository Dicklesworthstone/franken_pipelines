//! `BD-088` — Append-only M0 `PositionEvent` (`pev_`) dated calendar slice (D-12 #3, D-38, D-39).
//!
//! Covers:
//! 1. `SYS-LIQ-2` oil-index ceiling effective dates distinct from `index_year_start` (e.g., Epping
//!    `2025-08-01` under `IS25-634` vs `2025-07-01` index-year start);
//! 2. Settlement moratoria and comeback dates for `SYS-GAS-1`/`SYS-GAS-2` (`none_found` recorded
//!    as a coverage row with search-record digest, never a fabricated event) plus `NBPL` `2024-07-01`;
//! 3. Public contract expiry events (unsupported dates remain `None` / `unknown`).
//!
//! Enforces `INV-TRF-04` (`FPLINE-REF-151` `OrphanRight`), `FPLINE-REF-222`
//! (`LegalStatusInsufficient`), `FPLINE-REF-108` (`EditNotSupersede`), and `FPLINE-REF-208`
//! (`AvailabilityLookahead`).

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_claim::{LegalKind, LegalPayloadView, LegalStatus, LegalView};
use fpline_time::{CivilDate, Instant};

mod firm;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CalendarDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    pub const fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        if year < 1900 || year > 9999 || month == 0 || month > 12 || day == 0 {
            return None;
        }
        let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
        let max_day = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }
    #[must_use]
    pub const fn is_valid(self) -> bool {
        Self::new(self.year, self.month, self.day).is_some()
    }
    #[must_use]
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectiveDateRoute {
    Order { docket: String },
    OilNotice342_3a { notice_ref: String },
    Withheld { reason: String },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalStatusKind {
    Effective,
    EffectiveSubjectToRefund,
    Final,
    Suspended,
    Proposed,
    Draft,
    Withdrawn,
    Vacated,
    /// A reported expiry can appear only via the issuer-bound read path.
    /// It cannot support a binding order or a generic event write.
    Filed,
}

impl LegalStatusKind {
    #[must_use]
    pub const fn is_admissible_for_position_event(self) -> bool {
        matches!(self, Self::Effective | Self::EffectiveSubjectToRefund | Self::Final)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PositionEventKind {
    OilIndexCeilingEffective {
        index_year_start: CalendarDate,
        route: EffectiveDateRoute,
    },
    SettlementMoratoriumEnd {
        elibrary_accession: String,
    },
    SettlementComeback {
        elibrary_accession: String,
    },
    ContractExpiry {
        source_selection_rule: String,
    },
    RofrWindow {
        clause: String,
        closes_exclusive: CalendarDate,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PositionEvent {
    pub event_id: String,
    pub event_key: String,
    pub version: u32,
    pub supersedes: Option<String>,
    pub right_id: String,
    pub system_key: String,
    pub kind: PositionEventKind,
    /// `None` encodes explicit `unknown` (required for `Withheld` routes or unsupported contract terms).
    pub event_date: Option<CalendarDate>,
    pub legal_fact_id: String,
    pub legal_fact_digest: Digest,
    pub legal_status: LegalStatusKind,
    /// Authoritative publication/disclosure instant (UTC Unix seconds) guarding as-of lookahead.
    pub available_at_unix_secs: i64,
    pub digest: Digest,
}

/// Recorded `none_found` search outcome (`BD-302`) — emits a coverage row, never a fabricated event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettlementCoverageRow {
    pub system_key: String,
    pub outcome: String,
    pub search_record_digest: Digest,
    pub available_at_unix_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PositionEventError {
    /// `FPLINE-REF-108`: in-place edit forbidden; append a superseding version instead.
    EditNotSupersede { event_key: String, existing_version: u32, attempted_version: u32 },
    /// `FPLINE-REF-151`: `INV-TRF-04` right lacks an admitted event at cut, or a settlement
    /// moratorium-end right lacks a paired `SettlementComeback` at cut.
    OrphanRight { right_id: String },
    /// `FPLINE-REF-208`: attempted as-of read includes future-published record (lookahead).
    AvailabilityLookahead { event_id: String, available_at: i64, query_cut: i64 },
    /// `FPLINE-REF-222`: underlying `LegalFact` status cannot ground a binding position event.
    LegalStatusInsufficient { legal_fact_id: String, status: LegalStatusKind },
    /// `FPLINE-REF-201`: malformed event input (e.g., missing `LegalFact` digest or imputed `Withheld` date).
    InvalidEvent(&'static str),
}

impl PositionEventError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::EditNotSupersede { .. } => 108,
            Self::OrphanRight { .. } => 151,
            Self::AvailabilityLookahead { .. } => 208,
            Self::LegalStatusInsufficient { .. } => 222,
            Self::InvalidEvent(_) => 201,
        }
    }
}

fn hash_len_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn legal_status_tag(s: LegalStatusKind) -> u8 {
    match s {
        LegalStatusKind::Effective => 1,
        LegalStatusKind::EffectiveSubjectToRefund => 2,
        LegalStatusKind::Final => 3,
        LegalStatusKind::Suspended => 4,
        LegalStatusKind::Proposed => 5,
        LegalStatusKind::Draft => 6,
        LegalStatusKind::Withdrawn => 7,
        LegalStatusKind::Vacated => 8,
        LegalStatusKind::Filed => 9,
    }
}

fn hash_event(ev: &PositionEvent) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.position_event.v3\0");
    hash_len_str(&mut h, &ev.event_key);
    h.update(&ev.version.to_le_bytes());
    if let Some(prev) = ev.supersedes.as_deref() {
        h.update(&[1]);
        hash_len_str(&mut h, prev);
    } else {
        h.update(&[0]);
    }
    hash_len_str(&mut h, &ev.right_id);
    hash_len_str(&mut h, &ev.system_key);
    match &ev.kind {
        PositionEventKind::OilIndexCeilingEffective { index_year_start, route } => {
            h.update(&[1]);
            hash_len_str(&mut h, &index_year_start.iso());
            match route {
                EffectiveDateRoute::Order { docket } => {
                    h.update(&[1]);
                    hash_len_str(&mut h, docket);
                }
                EffectiveDateRoute::OilNotice342_3a { notice_ref } => {
                    h.update(&[2]);
                    hash_len_str(&mut h, notice_ref);
                }
                EffectiveDateRoute::Withheld { reason } => {
                    h.update(&[3]);
                    hash_len_str(&mut h, reason);
                }
            }
        }
        PositionEventKind::SettlementMoratoriumEnd { elibrary_accession } => {
            h.update(&[2]);
            hash_len_str(&mut h, elibrary_accession);
        }
        PositionEventKind::SettlementComeback { elibrary_accession } => {
            h.update(&[3]);
            hash_len_str(&mut h, elibrary_accession);
        }
        PositionEventKind::ContractExpiry { source_selection_rule } => {
            h.update(&[4]);
            hash_len_str(&mut h, source_selection_rule);
        }
        PositionEventKind::RofrWindow { clause, closes_exclusive } => {
            h.update(&[5]);
            hash_len_str(&mut h, clause);
            hash_len_str(&mut h, &closes_exclusive.iso());
        }
    }
    if let Some(d) = ev.event_date {
        h.update(&[1]);
        hash_len_str(&mut h, &d.iso());
    } else {
        h.update(&[0]);
    }
    hash_len_str(&mut h, &ev.legal_fact_id);
    h.update(ev.legal_fact_digest.as_bytes());
    h.update(&[legal_status_tag(ev.legal_status)]);
    h.update(&ev.available_at_unix_secs.to_le_bytes());
    h.finalize()
}

/// Append-only `PositionEvent` calendar slice with `INV-TRF-04` completeness and as-of filtering.
#[derive(Clone, Debug, Default)]
pub struct PositionEventCalendar {
    chains: BTreeMap<String, Vec<PositionEvent>>,
    coverage_rows: BTreeMap<String, SettlementCoverageRow>,
}

impl PositionEventCalendar {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_event(&mut self, ev: PositionEvent) -> Result<PositionEvent, PositionEventError> {
        if matches!(ev.kind, PositionEventKind::RofrWindow { .. }) || ev.event_key.starts_with("firm/") {
            return Err(PositionEventError::InvalidEvent("Firm dates require the source LegalFact"));
        }
        self.append_checked(ev, false)
    }

    /// Project the BD-138 read model. Derive the expiry from the exclusive
    /// legal end, never from a status asserted in a wire payload. A notice
    /// window must cite the final agreement referenced by this very right.
    fn append_firm_date(
        &mut self, right: &LegalView, system: &str, available: Instant,
        notice: Option<(&LegalView, &fpline_core::ClauseId, CivilDate, CivilDate)>,
    ) -> Result<PositionEvent, PositionEventError> {
        let invalid = || PositionEventError::InvalidEvent("unbound capacity date");
        let LegalPayloadView::Right { subject, terms } = right.payload() else { return Err(invalid()) };
        let rid = right.instrument().version.as_str();
        if right.kind() != LegalKind::CapacityRight || right.status() != LegalStatus::Filed
            || rid != format!("cr_{terms}") || !system.starts_with("SYS-")
            || right.provenance().sources.is_empty() || right.provenance().legal_facts.is_empty()
        {
            return Err(invalid());
        }
        let calendar = |d: CivilDate| CalendarDate::new(d.year() as u16, d.month(), d.day()).ok_or_else(invalid);
        let effective = right.time().effective();
        let end = effective.end().to_utc().map_err(|_| invalid())?;
        if end.time().seconds_since_midnight() != 0 { return Err(invalid()); }
        let (role, kind, date, legal, status) = if let Some((agreement, clause, opens, closes)) = notice {
            if agreement.world() != right.world() || agreement.kind() != LegalKind::ContractTerm
                || !right.provenance().legal_facts.contains(&agreement.id())
                || !matches!(agreement.payload(), LegalPayloadView::Right { subject: contract, .. } if contract == subject)
                || !agreement.status().final_without_review() || !agreement.conditions().is_empty()
                || !agreement.refund_conditions().is_empty() || !agreement.time().effective().contains_interval(effective)
                || opens >= closes || closes > end.date()
                || Instant::from_utc(opens, 0, 0, 0).map_err(|_| invalid())? < effective.start()
            {
                return Err(PositionEventError::OrphanRight { right_id: rid.to_owned() });
            }
            ("rofr", PositionEventKind::RofrWindow {
                clause: clause.as_str().to_owned(), closes_exclusive: calendar(closes)?,
            }, calendar(opens)?, agreement, LegalStatusKind::Final)
        } else {
            let expiry = end.date().checked_add_days(-1).map_err(|_| invalid())?;
            ("expiry", PositionEventKind::ContractExpiry {
                source_selection_rule: "ebb.ioc/284.13.c/last-service-date".to_owned(),
            }, calendar(expiry)?, right, LegalStatusKind::Filed)
        };
        for fact in [right, legal] {
            if !fact.time().publication_time().available_by(available)
                || !fact.time().record_time().supported().available_by(available) {
                return Err(PositionEventError::AvailabilityLookahead {
                    event_id: fact.id().to_string(),
                    available_at: fact.time().record_time().supported().latest().unix_seconds(),
                    query_cut: available.unix_seconds(),
                });
            }
        }
        self.append_checked(PositionEvent {
            event_id: String::new(), event_key: format!("firm/{rid}/{role}"), version: 1,
            supersedes: None, right_id: rid.to_owned(), system_key: system.to_owned(), kind,
            event_date: Some(date), legal_fact_id: legal.id().to_string(), legal_fact_digest: legal.id().digest(),
            legal_status: status, available_at_unix_secs: available.unix_seconds(), digest: Digest::from_bytes([0; 32]),
        }, true)
    }

    fn append_checked(&mut self, mut ev: PositionEvent, firm: bool) -> Result<PositionEvent, PositionEventError> {
        let ok_tok = |s: &str| !s.trim().is_empty() && s == s.trim();
        if !ok_tok(&ev.event_key)
            || !ok_tok(&ev.right_id)
            || !ok_tok(&ev.system_key)
            || !ok_tok(&ev.legal_fact_id)
            || ev.legal_fact_digest.as_bytes() == &[0u8; 32]
            || ev.available_at_unix_secs <= 0
            || ev.version == 0
        {
            return Err(PositionEventError::InvalidEvent(
                "trimmed event_key, right_id, system_key, non-zero LegalFact binding, positive available_at, and version >= 1 required",
            ));
        }
        if let Some(dt) = ev.event_date
            && !dt.is_valid()
        {
            return Err(PositionEventError::InvalidEvent("invalid Gregorian event_date"));
        }
        let reported = firm && ev.legal_status == LegalStatusKind::Filed
            && matches!(ev.kind, PositionEventKind::ContractExpiry { .. }) && ev.event_date.is_some();
        if !reported && !ev.legal_status.is_admissible_for_position_event() {
            return Err(PositionEventError::LegalStatusInsufficient {
                legal_fact_id: ev.legal_fact_id,
                status: ev.legal_status,
            });
        }
        // Only append_firm_right may bind an expiry to a versioned
        // capacity right. A generic Final status or a different key must
        // not promote a caller's proposed date to a filed event.
        if !firm && ev.right_id.starts_with("cr_") && matches!(ev.kind, PositionEventKind::ContractExpiry { .. }) {
            return Err(PositionEventError::InvalidEvent("capacity expiry requires its bound right"));
        }
        let is_settlement = matches!(
            ev.kind,
            PositionEventKind::SettlementMoratoriumEnd { .. }
                | PositionEventKind::SettlementComeback { .. }
        );
        if is_settlement && self.coverage_rows.contains_key(&ev.system_key) {
            return Err(PositionEventError::InvalidEvent(
                "settlement event cannot coexist with none_found coverage row for same system_key",
            ));
        }
        match &ev.kind {
            PositionEventKind::OilIndexCeilingEffective { index_year_start, route } => {
                if !index_year_start.is_valid() || index_year_start.month != 7 || index_year_start.day != 1 {
                    return Err(PositionEventError::InvalidEvent("index_year_start must be a valid 1 July date (18 CFR 342.3)"));
                }
                if let Some(dt) = ev.event_date
                    && (dt.year, dt.month, dt.day) < (index_year_start.year, index_year_start.month, index_year_start.day)
                {
                    return Err(PositionEventError::InvalidEvent("oil index ceiling event_date must be on or after index_year_start"));
                }
                match route {
                    EffectiveDateRoute::Order { docket } => {
                        if docket.trim().is_empty() || ev.event_date.is_none() {
                            return Err(PositionEventError::InvalidEvent("order route requires non-empty docket and event_date"));
                        }
                    }
                    EffectiveDateRoute::OilNotice342_3a { notice_ref } => {
                        if notice_ref.trim().is_empty() || ev.event_date.is_none() {
                            return Err(PositionEventError::InvalidEvent("oil notice route requires non-empty notice_ref and event_date"));
                        }
                    }
                    EffectiveDateRoute::Withheld { reason } => {
                        if reason.trim().is_empty() {
                            return Err(PositionEventError::InvalidEvent("withheld route requires explicit reason"));
                        }
                        if ev.event_date.is_some() {
                            return Err(PositionEventError::InvalidEvent("withheld route must have event_date = None (never impute a date)"));
                        }
                    }
                }
            }
            PositionEventKind::SettlementMoratoriumEnd { elibrary_accession }
            | PositionEventKind::SettlementComeback { elibrary_accession }
                if elibrary_accession.trim().is_empty() || ev.event_date.is_none() =>
            {
                return Err(PositionEventError::InvalidEvent("active/final settlement event requires non-empty eLibrary accession and event_date"));
            }
            PositionEventKind::ContractExpiry { source_selection_rule }
                if source_selection_rule.trim().is_empty() =>
            {
                return Err(PositionEventError::InvalidEvent("contract expiry requires non-empty source_selection_rule"));
            }
            _ => {}
        }
        if let Some(prev) = self.chains.get(&ev.event_key).and_then(|c| c.last()) {
            if ev.version <= prev.version {
                return Err(PositionEventError::EditNotSupersede {
                    event_key: ev.event_key,
                    existing_version: prev.version,
                    attempted_version: ev.version,
                });
            }
            if prev.version.checked_add(1) != Some(ev.version) {
                return Err(PositionEventError::InvalidEvent("superseding version must increment by exactly 1"));
            }
            if ev.supersedes.as_deref() != Some(prev.event_id.as_str()) {
                return Err(PositionEventError::InvalidEvent("superseding event must cite exact predecessor pev_ id"));
            }
            if ev.right_id != prev.right_id || ev.system_key != prev.system_key || std::mem::discriminant(&ev.kind) != std::mem::discriminant(&prev.kind) {
                return Err(PositionEventError::InvalidEvent("superseding event must preserve right_id, system_key, and PositionEventKind"));
            }
            if ev.available_at_unix_secs < prev.available_at_unix_secs {
                return Err(PositionEventError::InvalidEvent("superseding available_at_unix_secs must be monotone non-decreasing"));
            }
        } else if ev.version != 1 || ev.supersedes.is_some() {
            return Err(PositionEventError::InvalidEvent("initial position event must have version 1 and no predecessor"));
        }
        ev.digest = hash_event(&ev);
        ev.event_id = format!("pev_{}", &ev.digest.to_hex()[..16]);
        self.chains.entry(ev.event_key.clone()).or_default().push(ev.clone());
        Ok(ev)
    }

    pub fn record_none_found_coverage(&mut self, row: SettlementCoverageRow) -> Result<(), PositionEventError> {
        if row.system_key.trim().is_empty()
            || row.system_key != row.system_key.trim()
            || row.outcome != "none_found"
            || row.available_at_unix_secs <= 0
            || row.search_record_digest.as_bytes() == &[0u8; 32]
        {
            return Err(PositionEventError::InvalidEvent(
                "none_found coverage row requires system_key, outcome=\"none_found\", positive available_at, and non-zero search_record_digest",
            ));
        }
        if self.chains.values().flatten().any(|e| {
            e.system_key == row.system_key
                && matches!(
                    e.kind,
                    PositionEventKind::SettlementMoratoriumEnd { .. }
                        | PositionEventKind::SettlementComeback { .. }
                )
        }) {
            return Err(PositionEventError::InvalidEvent(
                "cannot record none_found coverage when settlement event already exists for system_key",
            ));
        }
        if let Some(existing) = self.coverage_rows.get(&row.system_key) {
            if existing == &row {
                return Ok(());
            }
            return Err(PositionEventError::EditNotSupersede {
                event_key: format!("coverage:{}", row.system_key),
                existing_version: 1,
                attempted_version: 1,
            });
        }
        self.coverage_rows.insert(row.system_key.clone(), row);
        Ok(())
    }

    /// Strict point-in-time as-of lookup for one `event_id`; refuses `208` on future availability.
    pub fn get_as_of(&self, event_id: &str, cut_unix_secs: i64) -> Result<Option<&PositionEvent>, PositionEventError> {
        for chain in self.chains.values() {
            if let Some(ev) = chain.iter().find(|e| e.event_id == event_id) {
                if ev.available_at_unix_secs > cut_unix_secs {
                    return Err(PositionEventError::AvailabilityLookahead {
                        event_id: ev.event_id.clone(),
                        available_at: ev.available_at_unix_secs,
                        query_cut: cut_unix_secs,
                    });
                }
                return Ok(Some(ev));
            }
        }
        Ok(None)
    }

    /// Return the latest version of every event available at or before `cut_unix_secs`.
    #[must_use]
    pub fn latest_events_as_of(&self, cut_unix_secs: i64) -> Vec<&PositionEvent> {
        self.chains
            .values()
            .filter_map(|chain| chain.iter().rfind(|e| e.available_at_unix_secs <= cut_unix_secs))
            .collect()
    }

    /// Enforce `INV-TRF-04`: every required `right_id` has an admitted event at `cut_unix_secs`,
    /// and every in-scope `SettlementMoratoriumEnd` has a distinct paired `SettlementComeback`
    /// on the same `(system_key, right_id)` dated on or after the moratorium end.
    #[allow(clippy::type_complexity)]
    pub fn check_inv_trf_04(
        &self,
        required_right_ids: &BTreeSet<String>,
        cut_unix_secs: i64,
    ) -> Result<(), PositionEventError> {
        let visible = self.latest_events_as_of(cut_unix_secs);
        // An unrelated tariff event, even on the same right, cannot
        // satisfy the expiry requirement for a versioned capacity right.
        let covered: BTreeSet<&str> = visible.iter()
            .filter(|e| !e.right_id.starts_with("cr_") ||
                (matches!(e.kind, PositionEventKind::ContractExpiry { .. })
                    && e.event_date.is_some() && e.legal_status == LegalStatusKind::Filed
                    && e.event_key == format!("firm/{}/expiry", e.right_id)))
            .map(|e| e.right_id.as_str()).collect();
        for rid in required_right_ids {
            if !covered.contains(rid.as_str()) {
                return Err(PositionEventError::OrphanRight { right_id: rid.clone() });
            }
        }
        let mut mor_by_id: BTreeMap<(&str, &str, &str), ((u16, u8, u8), Digest)> = BTreeMap::new();
        let mut mor_by_dig: BTreeMap<(&str, &str, Digest), ((u16, u8, u8), &str)> = BTreeMap::new();
        let mut moratoria: BTreeMap<(&str, &str), BTreeSet<((u16, u8, u8), &str, Digest)>> = BTreeMap::new();
        let mut cb_by_id: BTreeMap<(&str, &str, &str), ((u16, u8, u8), Digest)> = BTreeMap::new();
        let mut cb_by_dig: BTreeMap<(&str, &str, Digest), ((u16, u8, u8), &str)> = BTreeMap::new();
        let mut comebacks: BTreeMap<(&str, &str), BTreeSet<((u16, u8, u8), &str, Digest)>> = BTreeMap::new();
        let mut order_digest: BTreeMap<&str, Digest> = BTreeMap::new();
        let mut order_id_by_dig: BTreeMap<Digest, &str> = BTreeMap::new();
        for ev in &visible {
            if !required_right_ids.contains(ev.right_id.as_str()) { continue; }
            let lf_id = ev.legal_fact_id.as_str();
            let lf_dig = ev.legal_fact_digest;
            if order_digest.get(lf_id).is_some_and(|prev| *prev != lf_dig)
                || order_id_by_dig.get(&lf_dig).is_some_and(|prev| *prev != lf_id)
            {
                return Err(PositionEventError::OrphanRight { right_id: ev.right_id.clone() });
            }
            order_digest.insert(lf_id, lf_dig);
            order_id_by_dig.insert(lf_dig, lf_id);
            let key = (ev.system_key.as_str(), ev.right_id.as_str());
            match ev.kind {
                PositionEventKind::SettlementMoratoriumEnd { .. } => {
                    let Some(dt) = ev.event_date else { return Err(PositionEventError::OrphanRight { right_id: ev.right_id.clone() }); };
                    let d_tup = (dt.year, dt.month, dt.day);
                    let id_k = (key.0, key.1, lf_id);
                    let dig_k = (key.0, key.1, lf_dig);
                    if mor_by_id.get(&id_k).is_some_and(|prev| *prev != (d_tup, lf_dig))
                        || mor_by_dig.get(&dig_k).is_some_and(|prev| *prev != (d_tup, lf_id))
                    {
                        return Err(PositionEventError::OrphanRight { right_id: ev.right_id.clone() });
                    }
                    mor_by_id.insert(id_k, (d_tup, lf_dig));
                    mor_by_dig.insert(dig_k, (d_tup, lf_id));
                    moratoria.entry(key).or_default().insert((d_tup, lf_id, lf_dig));
                }
                PositionEventKind::SettlementComeback { .. } => {
                    if let Some(dt) = ev.event_date {
                        let d_tup = (dt.year, dt.month, dt.day);
                        let id_k = (key.0, key.1, lf_id);
                        let dig_k = (key.0, key.1, lf_dig);
                        if cb_by_id.get(&id_k).is_some_and(|prev| *prev != (d_tup, lf_dig))
                            || cb_by_dig.get(&dig_k).is_some_and(|prev| *prev != (d_tup, lf_id))
                        {
                            return Err(PositionEventError::OrphanRight { right_id: ev.right_id.clone() });
                        }
                        cb_by_id.insert(id_k, (d_tup, lf_dig));
                        cb_by_dig.insert(dig_k, (d_tup, lf_id));
                        comebacks.entry(key).or_default().insert((d_tup, lf_id, lf_dig));
                    }
                }
                _ => {}
            }
        }
        for ((sys, rid), m_set) in moratoria {
            let c_dates: Vec<(u16, u8, u8)> = comebacks.remove(&(sys, rid)).map(|s| s.into_iter().map(|(d, _, _)| d).collect()).unwrap_or_default();
            let mut ci = 0usize;
            for (md, _, _) in m_set {
                while ci < c_dates.len() && c_dates[ci] < md {
                    ci += 1;
                }
                if ci == c_dates.len() {
                    return Err(PositionEventError::OrphanRight { right_id: rid.to_owned() });
                }
                ci += 1;
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn coverage_row(&self, system_key: &str) -> Option<&SettlementCoverageRow> {
        self.coverage_rows.get(system_key)
    }

    /// Point-in-time as-of coverage lookup; refuses `FPLINE-REF-208` if only available after `cut_unix_secs`.
    pub fn coverage_row_as_of(
        &self,
        system_key: &str,
        cut_unix_secs: i64,
    ) -> Result<Option<&SettlementCoverageRow>, PositionEventError> {
        let Some(row) = self.coverage_rows.get(system_key) else {
            return Ok(None);
        };
        if row.available_at_unix_secs > cut_unix_secs {
            return Err(PositionEventError::AvailabilityLookahead {
                event_id: format!("coverage:{system_key}"),
                available_at: row.available_at_unix_secs,
                query_cut: cut_unix_secs,
            });
        }
        Ok(Some(row))
    }

    /// Deterministic framed BLAKE3 fingerprint of the calendar state at `cut_unix_secs`.
    #[must_use]
    pub fn canonical_digest_as_of(&self, cut_unix_secs: i64) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.pev_calendar.v2\0");
        let events = self.latest_events_as_of(cut_unix_secs);
        h.update(&(events.len() as u64).to_le_bytes());
        for ev in events {
            h.update(ev.digest.as_bytes());
        }
        let rows: Vec<&SettlementCoverageRow> = self
            .coverage_rows
            .values()
            .filter(|r| r.available_at_unix_secs <= cut_unix_secs)
            .collect();
        h.update(&(rows.len() as u64).to_le_bytes());
        for row in rows {
            hash_len_str(&mut h, &row.system_key);
            hash_len_str(&mut h, &row.outcome);
            h.update(row.search_record_digest.as_bytes());
            h.update(&row.available_at_unix_secs.to_le_bytes());
        }
        h.finalize()
    }
}
