//! BD-320 (§19.6, §19.3, §8.4–§8.8, §19.9): Anchored bitemporal operative-rate and
//! refund-scope chargeability selector consumed by billing (`BD-126`) and rate-event
//! calendars (`BD-127`).
//!
//! - Separate chronology state citing existing `TRF-`, `RC-`, `oic_`, and `lf_` LegalFacts
//!   (no new prefix or storage type invented).
//! - Resolves strictly by authoritative legal precedence and bitemporal effective/knowledge
//!   intervals — NEVER by event arrival or ingestion order.
//! - Fail-closed on ambiguity, missing governing order, or vacated basis (`Undecidable` or
//!   `FPLINE-REF-222`); never treats a filed proposed date as automatically operative.
//! - Preserves `NL-18` refund exposure on `EffectiveSubjectToRefund` and operative remands
//!   without vacatur (`BD-098` `GATE-CORE-06` shape), and preserves `OPEN-TRF-2` `unknown`
//!   oil suspension label on ICA 18 CFR 342.3(a) routes.
//! - Carries all ten D-02 hard-false flags loaded dynamically from `registries/flags.toml`
//!   (zero literal flag names in source) and zero bare floating-point types.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::OnceLock;

use fpline_claim::{LegalStatus, Retroactivity};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, hash};
use fpline_formats::json::{Value as JsonValue, encode_sorted};
use fpline_registry::profile::{self, Value as TomlValue};
use fpline_time::CivilDate;

const EMBEDDED_FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");
const MAX_NGA_SUSPENSION_DAYS: i64 = 155; // Statutory NGA §4(e) maximum 5-month suspension window.

// ============================================================================
// Dynamic D-02 HardFalse witness (`registries/flags.toml`, zero literal names)
// ============================================================================

struct FlagCatalog {
    canonical: Vec<String>,
    normalized_all: BTreeSet<String>,
}

fn normalize_flag_token(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}')
                && c.is_ascii_alphanumeric()
        })
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn flag_catalog() -> &'static FlagCatalog {
    static CATALOG: OnceLock<FlagCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let root = profile::parse(EMBEDDED_FLAGS_TOML)
            .expect("embedded registries/flags.toml must parse cleanly");
        let mut names = BTreeSet::new();
        let mut normalized_all = BTreeSet::new();
        if let Some(TomlValue::Array(rows)) = root.get("flag") {
            for item in rows {
                if let TomlValue::Table(t) = item {
                    if let Some(TomlValue::Str(name)) = t.get("name")
                        && !name.trim().is_empty()
                    {
                        normalized_all.insert(normalize_flag_token(name));
                        names.insert(name.clone());
                    }
                    if let Some(TomlValue::Array(aliases)) = t.get("retired_aliases") {
                        for a in aliases {
                            if let TomlValue::Str(alias) = a
                                && !alias.trim().is_empty()
                            {
                                normalized_all.insert(normalize_flag_token(alias));
                            }
                        }
                    }
                }
            }
        }
        if let Some(TomlValue::Array(rows)) = root.get("retired_flag") {
            for item in rows {
                if let TomlValue::Table(t) = item
                    && let Some(TomlValue::Str(alias)) = t.get("alias")
                    && !alias.trim().is_empty()
                {
                    normalized_all.insert(normalize_flag_token(alias));
                }
            }
        }
        assert_eq!(names.len(), 10, "registries/flags.toml must declare exactly 10 D-02 flags");
        FlagCatalog { canonical: names.into_iter().collect(), normalized_all }
    })
}

/// Zero-sized un-settable hard-false witness (`§19.9`, `D-02`). Has no `bool` constructor.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TariffHardFalse;

impl TariffHardFalse {
    #[must_use]
    pub const fn value(self) -> bool {
        false
    }
}

/// All ten canonical D-02 hard-false flags attached to every chargeability selector output.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TariffFlags {
    _witness: TariffHardFalse,
}

impl TariffFlags {
    #[must_use]
    pub const fn new() -> Self {
        Self { _witness: TariffHardFalse }
    }

    #[must_use]
    pub fn entries(&self) -> Vec<(&'static str, TariffHardFalse)> {
        flag_catalog()
            .canonical
            .iter()
            .map(|n| (n.as_str(), TariffHardFalse))
            .collect()
    }

    /// Guard (`FPLINE-REF-307`): refuses any attempt to assert a D-02 flag or retired alias.
    pub fn refuse_flag_assertion(requested_name: &str) -> Result<(), ChargeabilityError> {
        let norm = normalize_flag_token(requested_name);
        if !norm.is_empty() && flag_catalog().normalized_all.contains(&norm) {
            return Err(ChargeabilityError::FlagAssertion {
                detail: format!("D-02 flag assertion `{norm}` is permanently forbidden"),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(
            flag_catalog()
                .canonical
                .iter()
                .map(|n| (n.clone(), JsonValue::Bool(TariffHardFalse.value())))
                .collect(),
        )
    }
}

// ============================================================================
// Refusals & Error types (`108`, `221`, `222`, `307`, `700`, `705`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChargeabilityError {
    /// `FPLINE-REF-108 EditNotSupersede`: attempt to overwrite an existing immutable event id.
    EditNotSupersede { event_id: String },
    /// `FPLINE-REF-221 VintageUnspecified`: multiple active vintages match without disambiguation.
    VintageUnspecified { vintages: Vec<u32> },
    /// `FPLINE-REF-222 LegalStatusInsufficient`: absent, vacated, stayed, or conflicted basis in billing.
    LegalStatusInsufficient { detail: String },
    /// `FPLINE-REF-307 FlagAssertion`: attempted assertion of a hard-false D-02 flag.
    FlagAssertion { detail: String },
    /// `FPLINE-REF-700 ChargeNotOnFile`: no filed rate record on file at anchor for query key.
    ChargeNotOnFile { system_id: String, agreement_id: String, charge_code: String },
    /// `FPLINE-REF-705 ChangeBeforeNotice`: §4 change applied before 30-day notice or during suspension.
    ChangeBeforeNotice { detail: String },
    /// Malformed or internally inconsistent chronology event input.
    InvalidInput { field: &'static str, detail: String },
}

impl ChargeabilityError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::EditNotSupersede { .. } => Some(108),
            Self::VintageUnspecified { .. } => Some(221),
            Self::LegalStatusInsufficient { .. } => Some(222),
            Self::FlagAssertion { .. } => Some(307),
            Self::ChargeNotOnFile { .. } => Some(700),
            Self::ChangeBeforeNotice { .. } => Some(705),
            Self::InvalidInput { .. } => None,
        }
    }

    #[must_use]
    pub const fn refusal_title(&self) -> Option<&'static str> {
        match self {
            Self::EditNotSupersede { .. } => Some("EditNotSupersede"),
            Self::VintageUnspecified { .. } => Some("VintageUnspecified"),
            Self::LegalStatusInsufficient { .. } => Some("LegalStatusInsufficient"),
            Self::FlagAssertion { .. } => Some("FlagAssertion"),
            Self::ChargeNotOnFile { .. } => Some("ChargeNotOnFile"),
            Self::ChangeBeforeNotice { .. } => Some("ChangeBeforeNotice"),
            Self::InvalidInput { .. } => None,
        }
    }
}

impl fmt::Display for ChargeabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EditNotSupersede { event_id } => {
                write!(f, "FPLINE-REF-108 EditNotSupersede: event `{event_id}` already exists with different content")
            }
            Self::VintageUnspecified { vintages } => {
                write!(f, "FPLINE-REF-221 VintageUnspecified: multiple active vintages {vintages:?} require explicit selection")
            }
            Self::LegalStatusInsufficient { detail } => {
                write!(f, "FPLINE-REF-222 LegalStatusInsufficient: {detail}")
            }
            Self::FlagAssertion { detail } => write!(f, "FPLINE-REF-307 FlagAssertion: {detail}"),
            Self::ChargeNotOnFile { system_id, agreement_id, charge_code } => write!(
                f,
                "FPLINE-REF-700 ChargeNotOnFile: no filing for ({system_id}, {agreement_id}, {charge_code})"
            ),
            Self::ChangeBeforeNotice { detail } => {
                write!(f, "FPLINE-REF-705 ChangeBeforeNotice: {detail}")
            }
            Self::InvalidInput { field, detail } => write!(f, "invalid `{field}`: {detail}"),
        }
    }
}

impl std::error::Error for ChargeabilityError {}

// ============================================================================
// §19.6 Chronology types
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum OperativeRoute {
    /// NGA §4(d)-(e): 30-day statutory notice; optional <= 5-month suspension -> EffectiveSubjectToRefund (NL-18).
    NgaSection4Notice,
    /// ICA 18 CFR 342.3(a) oil index route; ICA §15(7) suspension clock remains OPEN-TRF-2 `unknown`.
    IcaIndex342_3a,
    /// Explicit Commission order, stay, superseding amendment, vacatur, or operative remand without vacatur.
    CommissionOrder,
}

impl OperativeRoute {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NgaSection4Notice => "nga_section_4_notice",
            Self::IcaIndex342_3a => "ica_18cfr_342_3a",
            Self::CommissionOrder => "commission_order",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SuspensionClock {
    /// Verified NGA §4(e) suspension period (1..=5 months).
    NgaFiveMonthMax { months: u8 },
    /// OPEN-TRF-2: ICA §15(7) seven-month oil suspension details remain unverified and labelled `unknown`.
    UnknownIca15_7,
}

impl SuspensionClock {
    #[must_use]
    pub fn as_label(self) -> String {
        match self {
            Self::NgaFiveMonthMax { months } => format!("nga_4e_{months}m"),
            Self::UnknownIca15_7 => "unknown".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SuspensionRecord {
    pub order_ref: String,
    pub start_date: CivilDate,
    pub end_date: CivilDate,
    pub clock: SuspensionClock,
}

impl SuspensionRecord {
    pub fn validate(&self, route: OperativeRoute) -> Result<(), ChargeabilityError> {
        validate_token(&self.order_ref, "suspension.order_ref")?;
        if self.end_date <= self.start_date {
            return Err(ChargeabilityError::InvalidInput {
                field: "suspension",
                detail: "end_date must be strictly after start_date".into(),
            });
        }
        let span_days = days_between(self.start_date, self.end_date);
        match (route, self.clock) {
            (OperativeRoute::IcaIndex342_3a, SuspensionClock::UnknownIca15_7) => Ok(()),
            (OperativeRoute::IcaIndex342_3a, SuspensionClock::NgaFiveMonthMax { .. }) => {
                Err(ChargeabilityError::InvalidInput {
                    field: "suspension.clock",
                    detail: "OPEN-TRF-2 requires UnknownIca15_7 (`unknown`) on ICA 342.3(a) routes".into(),
                })
            }
            (_, SuspensionClock::NgaFiveMonthMax { months }) => {
                if months == 0 || months > 5 || span_days > MAX_NGA_SUSPENSION_DAYS {
                    return Err(ChargeabilityError::InvalidInput {
                        field: "suspension",
                        detail: "NGA §4(e) suspension cannot exceed 5 months".into(),
                    });
                }
                Ok(())
            }
            (_, SuspensionClock::UnknownIca15_7) => Ok(()),
        }
    }

    #[must_use]
    pub fn covers(&self, day: CivilDate) -> bool {
        day >= self.start_date && day < self.end_date
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StayRecord {
    pub order_ref: String,
    pub start_date: CivilDate,
    pub end_date: Option<CivilDate>,
}

impl StayRecord {
    pub fn validate(&self) -> Result<(), ChargeabilityError> {
        validate_token(&self.order_ref, "stay.order_ref")?;
        if let Some(end) = self.end_date
            && end <= self.start_date
        {
            return Err(ChargeabilityError::InvalidInput {
                field: "stay.end_date",
                detail: "end_date must be after start_date".into(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn covers(&self, day: CivilDate) -> bool {
        day >= self.start_date && self.end_date.is_none_or(|end| day < end)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RefundScope {
    None,
    SubjectToRefund {
        rc_id: String,
        nl18_exposure: bool,
        rule: String,
    },
    OperativeRemandWithExposure {
        remand_order_ref: String,
        controlling_docket: String,
        nl18_exposure: bool,
        rule: String,
    },
    ProspectiveOnly,
}

impl RefundScope {
    #[must_use]
    pub const fn kind_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::SubjectToRefund { .. } => "subject_to_refund",
            Self::OperativeRemandWithExposure { .. } => "operative_remand_with_exposure",
            Self::ProspectiveOnly => "prospective_only",
        }
    }

    #[must_use]
    pub const fn has_nl18_exposure(&self) -> bool {
        match self {
            Self::SubjectToRefund { nl18_exposure, .. }
            | Self::OperativeRemandWithExposure { nl18_exposure, .. } => *nl18_exposure,
            Self::None | Self::ProspectiveOnly => false,
        }
    }

    pub fn validate(&self, retroactivity: &Retroactivity) -> Result<(), ChargeabilityError> {
        match self {
            Self::None => Ok(()),
            Self::SubjectToRefund { rc_id, rule, .. } => {
                validate_token(rc_id, "refund_scope.rc_id")?;
                validate_token(rule, "refund_scope.rule")?;
                if !matches!(retroactivity, Retroactivity::RefundWithInterest { .. }) {
                    return Err(ChargeabilityError::InvalidInput {
                        field: "retroactivity",
                        detail: "subject_to_refund requires Retroactivity::RefundWithInterest".into(),
                    });
                }
                Ok(())
            }
            Self::OperativeRemandWithExposure { remand_order_ref, controlling_docket, rule, .. } => {
                validate_token(remand_order_ref, "refund_scope.remand_order_ref")?;
                validate_token(controlling_docket, "refund_scope.controlling_docket")?;
                validate_token(rule, "refund_scope.rule")?;
                if !matches!(retroactivity, Retroactivity::RefundWithInterest { .. }) {
                    return Err(ChargeabilityError::InvalidInput {
                        field: "retroactivity",
                        detail: "operative_remand_with_exposure requires Retroactivity::RefundWithInterest".into(),
                    });
                }
                Ok(())
            }
            Self::ProspectiveOnly => {
                if !matches!(retroactivity, Retroactivity::ProspectiveOnly) {
                    return Err(ChargeabilityError::InvalidInput {
                        field: "retroactivity",
                        detail: "prospective_only requires Retroactivity::ProspectiveOnly".into(),
                    });
                }
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        match self {
            Self::None => JsonValue::Object(vec![("kind".into(), JsonValue::string("none"))]),
            Self::SubjectToRefund { rc_id, nl18_exposure, rule } => JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("subject_to_refund")),
                ("nl18_exposure".into(), JsonValue::Bool(*nl18_exposure)),
                ("rc_id".into(), JsonValue::string(rc_id)),
                ("rule".into(), JsonValue::string(rule)),
            ]),
            Self::OperativeRemandWithExposure {
                remand_order_ref,
                controlling_docket,
                nl18_exposure,
                rule,
            } => JsonValue::Object(vec![
                ("controlling_docket".into(), JsonValue::string(controlling_docket)),
                ("kind".into(), JsonValue::string("operative_remand_with_exposure")),
                ("nl18_exposure".into(), JsonValue::Bool(*nl18_exposure)),
                ("remand_order_ref".into(), JsonValue::string(remand_order_ref)),
                ("rule".into(), JsonValue::string(rule)),
            ]),
            Self::ProspectiveOnly => {
                JsonValue::Object(vec![("kind".into(), JsonValue::string("prospective_only"))])
            }
        }
    }
}

/// One immutable bitemporal chargeability chronology record citing existing `TRF-`/`RC-`/`oic_`/`lf_` LegalFacts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChargeabilityEvent {
    pub event_id: String,
    pub system_id: String,
    pub agreement_id: String,
    pub rate_schedule: String,
    pub charge_code: String,
    pub filing_ref: String,
    pub filing_vintage: u32,
    pub docket: String,
    pub governing_rule_and_edition: String,
    pub evidence_anchor: String,
    pub anchor_seq: u64,
    pub date_basis: String,
    pub route: OperativeRoute,
    pub notice_date: CivilDate,
    pub proposed_effective_date: CivilDate,
    pub authorization_date: Option<CivilDate>,
    pub actual_effective_start: Option<CivilDate>,
    pub actual_effective_end: Option<CivilDate>,
    pub status: LegalStatus,
    pub stay: Option<StayRecord>,
    pub suspension: Option<SuspensionRecord>,
    pub supersedes_event_id: Option<String>,
    /// Authoritative legal precedence (higher wins; independent of event ingestion order).
    pub precedence_rank: u32,
    pub rate_minor_units: i128,
    pub rate_scale: u8,
    pub rate_unit: String,
    pub currency: String,
    pub refund_scope: RefundScope,
    pub retroactivity: Retroactivity,
    /// True only when notice completion or an explicit governing order resolves operability.
    pub authority_resolved: bool,
}

impl ChargeabilityEvent {
    pub fn validate(&self) -> Result<(), ChargeabilityError> {
        validate_token(&self.event_id, "event_id")?;
        validate_token(&self.system_id, "system_id")?;
        validate_token(&self.agreement_id, "agreement_id")?;
        validate_token(&self.rate_schedule, "rate_schedule")?;
        validate_token(&self.charge_code, "charge_code")?;
        if !(self.filing_ref.starts_with("TRF-")
            || self.filing_ref.starts_with("RC-")
            || self.filing_ref.starts_with("oic_")
            || self.filing_ref.starts_with("lf_"))
        {
            return Err(ChargeabilityError::InvalidInput {
                field: "filing_ref",
                detail: "must cite existing TRF-, RC-, oic_, or lf_ LegalFact identity".into(),
            });
        }
        if self.filing_vintage == 0 {
            return Err(ChargeabilityError::InvalidInput {
                field: "filing_vintage",
                detail: "must be >= 1".into(),
            });
        }
        validate_token(&self.docket, "docket")?;
        validate_token(&self.governing_rule_and_edition, "governing_rule_and_edition")?;
        if !self.evidence_anchor.starts_with("anc_") {
            return Err(ChargeabilityError::InvalidInput {
                field: "evidence_anchor",
                detail: "must start with `anc_`".into(),
            });
        }
        validate_token(&self.date_basis, "date_basis")?;
        if let (Some(start), Some(end)) = (self.actual_effective_start, self.actual_effective_end)
            && end <= start
        {
            return Err(ChargeabilityError::InvalidInput {
                field: "actual_effective_end",
                detail: "must be strictly after actual_effective_start".into(),
            });
        }
        if let Some(stay) = &self.stay {
            stay.validate()?;
        }
        if let Some(susp) = &self.suspension {
            susp.validate(self.route)?;
        }
        if let Some(sup) = &self.supersedes_event_id {
            validate_token(sup, "supersedes_event_id")?;
            if sup == &self.event_id {
                return Err(ChargeabilityError::InvalidInput {
                    field: "supersedes_event_id",
                    detail: "event cannot supersede itself".into(),
                });
            }
        }
        if self.rate_scale > 18 {
            return Err(ChargeabilityError::InvalidInput {
                field: "rate_scale",
                detail: "must be <= 18".into(),
            });
        }
        validate_token(&self.rate_unit, "rate_unit")?;
        if self.currency.len() != 3 || !self.currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(ChargeabilityError::InvalidInput {
                field: "currency",
                detail: "must be 3-letter ISO currency code".into(),
            });
        }
        self.refund_scope.validate(&self.retroactivity)?;
        Ok(())
    }

    #[must_use]
    pub fn covers_service_day(&self, day: CivilDate) -> bool {
        let start = self.actual_effective_start.unwrap_or(self.proposed_effective_date);
        if let Some(susp) = &self.suspension
            && susp.covers(day)
        {
            return true;
        }
        if day < start {
            // Still match filed events whose proposed date is on/before day, or pre-notice billing attempts.
            return day >= self.notice_date && self.route == OperativeRoute::NgaSection4Notice;
        }
        self.actual_effective_end.is_none_or(|end| day < end)
    }
}

/// Append-only bitemporal chronology store. Order of insertion NEVER affects resolution.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChargeabilityChronology {
    events: BTreeMap<String, ChargeabilityEvent>,
}

impl ChargeabilityChronology {
    #[must_use]
    pub fn new() -> Self {
        Self { events: BTreeMap::new() }
    }

    /// Append an immutable event. Re-inserting an identical event is idempotent;
    /// modifying an existing `event_id` refuses `FPLINE-REF-108 EditNotSupersede`.
    pub fn append(&mut self, event: ChargeabilityEvent) -> Result<(), ChargeabilityError> {
        event.validate()?;
        if let Some(existing) = self.events.get(&event.event_id) {
            if existing == &event {
                return Ok(());
            }
            return Err(ChargeabilityError::EditNotSupersede { event_id: event.event_id });
        }
        self.events.insert(event.event_id.clone(), event);
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

// ============================================================================
// §19.3 Selector Query & Output Types
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChargeabilityQuery {
    pub system_id: String,
    pub agreement_id: String,
    pub charge_code: String,
    pub service_day: CivilDate,
    pub as_known_at_anchor: String,
    pub anchor_seq: u64,
    pub required_vintage: Option<u32>,
    /// When `true` (billing call from BD-126), non-operative/undecidable states refuse `FPLINE-REF-222`.
    pub billing_mode: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum UndecidableReason {
    MissingGoverningOrderOrNotice,
    UnresolvedPrecedenceConflict,
    VacatedOrNonOperativeBasis,
    Stayed,
}

impl UndecidableReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingGoverningOrderOrNotice => "missing_governing_order_or_notice",
            Self::UnresolvedPrecedenceConflict => "unresolved_precedence_conflict",
            Self::VacatedOrNonOperativeBasis => "vacated_or_non_operative_basis",
            Self::Stayed => "stayed",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperativeRateView {
    pub event_id: String,
    pub filing_ref: String,
    pub filing_vintage: u32,
    pub rate_schedule: String,
    pub docket: String,
    pub governing_rule_and_edition: String,
    pub route: OperativeRoute,
    pub status: LegalStatus,
    pub suspension_clock_label: Option<String>,
    pub rate_minor_units: i128,
    pub rate_scale: u8,
    pub rate_unit: String,
    pub currency: String,
    pub refund_scope: RefundScope,
    pub retroactivity: Retroactivity,
    pub effective_start: CivilDate,
    pub effective_end: Option<CivilDate>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum SelectionOutcome {
    Operative(OperativeRateView),
    Undecidable {
        reason: UndecidableReason,
        visible_filings: Vec<String>,
    },
}

/// Anchored bitemporal selector Claim citing its LegalFacts + ten D-02 hard-false flags.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChargeabilitySelection {
    pub system_id: String,
    pub agreement_id: String,
    pub charge_code: String,
    pub service_day: CivilDate,
    pub as_known_at_anchor: String,
    pub anchor_seq: u64,
    pub outcome: SelectionOutcome,
    pub flags: TariffFlags,
}

impl ClassifiedOutput for ChargeabilitySelection {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ChargeabilitySelection {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let outcome_json = match &self.outcome {
            SelectionOutcome::Operative(op) => JsonValue::Object(vec![
                ("currency".into(), JsonValue::string(&op.currency)),
                ("docket".into(), JsonValue::string(&op.docket)),
                (
                    "effective_end".into(),
                    op.effective_end.map_or(JsonValue::Null, |d| JsonValue::string(d.to_string())),
                ),
                ("effective_start".into(), JsonValue::string(op.effective_start.to_string())),
                ("event_id".into(), JsonValue::string(&op.event_id)),
                ("filing_ref".into(), JsonValue::string(&op.filing_ref)),
                ("filing_vintage".into(), JsonValue::unsigned(u64::from(op.filing_vintage))),
                ("governing_rule_and_edition".into(), JsonValue::string(&op.governing_rule_and_edition)),
                ("kind".into(), JsonValue::string("operative")),
                ("rate_minor_units".into(), JsonValue::Number(op.rate_minor_units.to_string())),
                ("rate_scale".into(), JsonValue::unsigned(u64::from(op.rate_scale))),
                ("rate_schedule".into(), JsonValue::string(&op.rate_schedule)),
                ("rate_unit".into(), JsonValue::string(&op.rate_unit)),
                ("refund_scope".into(), op.refund_scope.to_json()),
                ("retroactivity".into(), JsonValue::string(retroactivity_label(&op.retroactivity))),
                ("route".into(), JsonValue::string(op.route.as_str())),
                ("status".into(), JsonValue::string(status_label(op.status))),
                (
                    "suspension_clock_label".into(),
                    op.suspension_clock_label
                        .as_deref()
                        .map_or(JsonValue::Null, JsonValue::string),
                ),
            ]),
            SelectionOutcome::Undecidable { reason, visible_filings } => JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("undecidable")),
                ("reason".into(), JsonValue::string(reason.as_str())),
                (
                    "visible_filings".into(),
                    JsonValue::Array(visible_filings.iter().map(JsonValue::string).collect()),
                ),
            ]),
        };
        JsonValue::Object(vec![
            ("agreement_id".into(), JsonValue::string(&self.agreement_id)),
            ("anchor_seq".into(), JsonValue::unsigned(self.anchor_seq)),
            ("as_known_at_anchor".into(), JsonValue::string(&self.as_known_at_anchor)),
            ("charge_code".into(), JsonValue::string(&self.charge_code)),
            ("flags".into(), self.flags.to_json()),
            ("outcome".into(), outcome_json),
            ("schema".into(), JsonValue::string("fpline.tariff.chargeability_selection.v1")),
            ("service_day".into(), JsonValue::string(self.service_day.to_string())),
            ("system_id".into(), JsonValue::string(&self.system_id)),
        ])
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>, ChargeabilityError> {
        encode_sorted(&self.to_json()).map_err(|e| ChargeabilityError::InvalidInput {
            field: "selection",
            detail: e.to_string(),
        })
    }

    pub fn canonical_digest(&self) -> Result<Digest, ChargeabilityError> {
        Ok(hash(&self.canonical_bytes()?))
    }
}

// ============================================================================
// Core anchored bitemporal resolver (`select_chargeability`)
// ============================================================================

pub fn select_chargeability(
    chronology: &ChargeabilityChronology,
    query: &ChargeabilityQuery,
) -> Result<ChargeabilitySelection, ChargeabilityError> {
    if !query.as_known_at_anchor.starts_with("anc_") {
        return Err(ChargeabilityError::InvalidInput {
            field: "as_known_at_anchor",
            detail: "must start with `anc_`".into(),
        });
    }

    // 1. Collect all events for (system, agreement, charge_code) known at <= anchor_seq.
    let visible: Vec<&ChargeabilityEvent> = chronology
        .events
        .values()
        .filter(|e| {
            e.system_id == query.system_id
                && e.agreement_id == query.agreement_id
                && e.charge_code == query.charge_code
                && e.anchor_seq <= query.anchor_seq
        })
        .collect();

    if visible.is_empty() {
        return Err(ChargeabilityError::ChargeNotOnFile {
            system_id: query.system_id.clone(),
            agreement_id: query.agreement_id.clone(),
            charge_code: query.charge_code.clone(),
        });
    }

    // 2. Apply supersession chains strictly within events visible at this anchor.
    let superseded_ids: BTreeSet<&str> = visible
        .iter()
        .filter_map(|e| e.supersedes_event_id.as_deref())
        .collect();

    let active_for_day: Vec<&ChargeabilityEvent> = visible
        .iter()
        .copied()
        .filter(|e| !superseded_ids.contains(e.event_id.as_str()) && e.covers_service_day(query.service_day))
        .collect();

    let mut visible_filings: Vec<String> = visible.iter().map(|e| e.filing_ref.clone()).collect();
    visible_filings.sort();
    visible_filings.dedup();

    if active_for_day.is_empty() {
        return Err(ChargeabilityError::ChargeNotOnFile {
            system_id: query.system_id.clone(),
            agreement_id: query.agreement_id.clone(),
            charge_code: query.charge_code.clone(),
        });
    }

    // 3. Apply explicit vintage filter if supplied.
    let candidates: Vec<&ChargeabilityEvent> = if let Some(req_v) = query.required_vintage {
        active_for_day
            .into_iter()
            .filter(|e| e.filing_vintage == req_v)
            .collect()
    } else {
        active_for_day
    };

    if candidates.is_empty() {
        return Err(ChargeabilityError::ChargeNotOnFile {
            system_id: query.system_id.clone(),
            agreement_id: query.agreement_id.clone(),
            charge_code: query.charge_code.clone(),
        });
    }

    // 4. Pick highest legal precedence rank (never ingestion order).
    let max_prec = candidates.iter().map(|e| e.precedence_rank).max().unwrap_or(0);
    let top: Vec<&ChargeabilityEvent> = candidates
        .into_iter()
        .filter(|e| e.precedence_rank == max_prec)
        .collect();

    if top.len() > 1 {
        let vintages: BTreeSet<u32> = top.iter().map(|e| e.filing_vintage).collect();
        if vintages.len() > 1 && query.required_vintage.is_none() {
            return Err(ChargeabilityError::VintageUnspecified {
                vintages: vintages.into_iter().collect(),
            });
        }
        return finish_undecidable(
            query,
            UndecidableReason::UnresolvedPrecedenceConflict,
            visible_filings,
            "multiple equal-precedence chargeability events conflict at service_day",
        );
    }

    let winner = top[0];

    // 5. Enforce NGA §4 30-day statutory notice & active suspension window (`FPLINE-REF-705`).
    if let Some(susp) = &winner.suspension
        && susp.covers(query.service_day)
    {
        return Err(ChargeabilityError::ChangeBeforeNotice {
            detail: format!(
                "service_day {} falls inside suspension window {}..{} ({})",
                query.service_day, susp.start_date, susp.end_date, susp.order_ref
            ),
        });
    }
    if winner.route == OperativeRoute::NgaSection4Notice {
        let elapsed_days = days_between(winner.notice_date, query.service_day);
        if elapsed_days < 30 {
            return Err(ChargeabilityError::ChangeBeforeNotice {
                detail: format!(
                    "NGA §4(d) requires 30-day notice: only {elapsed_days} days elapsed between notice {} and service_day {}",
                    winner.notice_date, query.service_day
                ),
            });
        }
    }

    // 6. Active stay check.
    if let Some(stay) = &winner.stay
        && stay.covers(query.service_day)
    {
        return finish_undecidable(
            query,
            UndecidableReason::Stayed,
            visible_filings,
            &format!("rate stayed under {}", stay.order_ref),
        );
    }

    // 7. Legal status & operability evaluation (never promote Filed proposals automatically).
    match winner.status {
        LegalStatus::Suspended => Err(ChargeabilityError::ChangeBeforeNotice {
            detail: format!("filing `{}` remains in Suspended status at {}", winner.filing_ref, query.service_day),
        }),
        LegalStatus::Filed => finish_undecidable(
            query,
            UndecidableReason::MissingGoverningOrderOrNotice,
            visible_filings,
            &format!("filed proposal `{}` lacks operative authority resolution", winner.filing_ref),
        ),
        LegalStatus::VacatedOrRemanded { vacatur: true }
        | LegalStatus::Rejected
        | LegalStatus::Withdrawn
        | LegalStatus::Superseded
        | LegalStatus::Expired => finish_undecidable(
            query,
            UndecidableReason::VacatedOrNonOperativeBasis,
            visible_filings,
            &format!("filing `{}` has non-operative status {}", winner.filing_ref, status_label(winner.status)),
        ),
        LegalStatus::EffectiveSubjectToRefund
        | LegalStatus::Final { .. }
        | LegalStatus::VacatedOrRemanded { vacatur: false } => {
            if !winner.authority_resolved {
                return finish_undecidable(
                    query,
                    UndecidableReason::MissingGoverningOrderOrNotice,
                    visible_filings,
                    &format!("filing `{}` missing governing order/notice witness", winner.filing_ref),
                );
            }
            let effective_start = match winner.actual_effective_start {
                Some(d) if query.service_day >= d => d,
                _ => {
                    return finish_undecidable(
                        query,
                        UndecidableReason::MissingGoverningOrderOrNotice,
                        visible_filings,
                        "actual_effective_start missing or after service_day",
                    );
                }
            };
            let suspension_clock_label = match (winner.route, &winner.suspension) {
                (_, Some(s)) => Some(s.clock.as_label()),
                (OperativeRoute::IcaIndex342_3a, None) => Some(SuspensionClock::UnknownIca15_7.as_label()),
                _ => None,
            };
            Ok(ChargeabilitySelection {
                system_id: query.system_id.clone(),
                agreement_id: query.agreement_id.clone(),
                charge_code: query.charge_code.clone(),
                service_day: query.service_day,
                as_known_at_anchor: query.as_known_at_anchor.clone(),
                anchor_seq: query.anchor_seq,
                outcome: SelectionOutcome::Operative(OperativeRateView {
                    event_id: winner.event_id.clone(),
                    filing_ref: winner.filing_ref.clone(),
                    filing_vintage: winner.filing_vintage,
                    rate_schedule: winner.rate_schedule.clone(),
                    docket: winner.docket.clone(),
                    governing_rule_and_edition: winner.governing_rule_and_edition.clone(),
                    route: winner.route,
                    status: winner.status,
                    suspension_clock_label,
                    rate_minor_units: winner.rate_minor_units,
                    rate_scale: winner.rate_scale,
                    rate_unit: winner.rate_unit.clone(),
                    currency: winner.currency.clone(),
                    refund_scope: winner.refund_scope.clone(),
                    retroactivity: winner.retroactivity.clone(),
                    effective_start,
                    effective_end: winner.actual_effective_end,
                }),
                flags: TariffFlags::new(),
            })
        }
    }
}

fn finish_undecidable(
    query: &ChargeabilityQuery,
    reason: UndecidableReason,
    visible_filings: Vec<String>,
    detail: &str,
) -> Result<ChargeabilitySelection, ChargeabilityError> {
    if query.billing_mode {
        return Err(ChargeabilityError::LegalStatusInsufficient {
            detail: detail.to_owned(),
        });
    }
    Ok(ChargeabilitySelection {
        system_id: query.system_id.clone(),
        agreement_id: query.agreement_id.clone(),
        charge_code: query.charge_code.clone(),
        service_day: query.service_day,
        as_known_at_anchor: query.as_known_at_anchor.clone(),
        anchor_seq: query.anchor_seq,
        outcome: SelectionOutcome::Undecidable { reason, visible_filings },
        flags: TariffFlags::new(),
    })
}

// ============================================================================
// Pure helpers
// ============================================================================

fn validate_token(s: &str, field: &'static str) -> Result<(), ChargeabilityError> {
    if s.is_empty() || s.len() > 256 || s.chars().any(char::is_control) || s.trim() != s {
        return Err(ChargeabilityError::InvalidInput {
            field,
            detail: "must be non-empty trimmed text without controls".into(),
        });
    }
    Ok(())
}

fn days_between(a: CivilDate, b: CivilDate) -> i64 {
    b.unix_days() - a.unix_days()
}

fn status_label(status: LegalStatus) -> &'static str {
    match status {
        LegalStatus::Filed => "filed",
        LegalStatus::Suspended => "suspended",
        LegalStatus::EffectiveSubjectToRefund => "effective_subject_to_refund",
        LegalStatus::Final { judicial_review_pending: false } => "final",
        LegalStatus::Final { judicial_review_pending: true } => "final_judicial_review_pending",
        LegalStatus::VacatedOrRemanded { vacatur: false } => "operative_remand_without_vacatur",
        LegalStatus::VacatedOrRemanded { vacatur: true } => "vacated",
        LegalStatus::Rejected => "rejected",
        LegalStatus::Withdrawn => "withdrawn",
        LegalStatus::Superseded => "superseded",
        LegalStatus::Expired => "expired",
    }
}

fn retroactivity_label(r: &Retroactivity) -> String {
    match r {
        Retroactivity::RefundWithInterest { rule } => format!("refund_with_interest:{}", rule.as_str()),
        Retroactivity::ProspectiveOnly => "prospective_only".to_owned(),
        Retroactivity::PpaToProductionMonth { clause } => format!("ppa:{}", clause.as_str()),
        Retroactivity::TrueUp { period } => format!("true_up:{}", period.as_str()),
        Retroactivity::None => "none".to_owned(),
    }
}
