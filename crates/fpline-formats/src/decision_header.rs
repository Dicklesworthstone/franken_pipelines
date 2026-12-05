//! M0 Manifold common decision header schema (`BD-396`, `§§26.2–26.3`, `D-40`, `BDF-094`).
//!
//! Neutral structural schema shared by `BD-131` (M1 packet reader) and later Manifold
//! record writers (`BD-132`). Depends strictly on substrate value types (`fpline-core` +
//! `fpline-formats`), defines no new public `FMT-*` identifier, creates no valuation
//! authority, and runs no statistical estimator in M0.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::Hasher;

use crate::CodecError;
use crate::testlog::{Value, parse_source_json};

/// Eight canonical Manifold decision record families and prefixes (`§26.2`, `BD-396`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DecisionFamily {
    RecontractDecision,
    RateEventDecision,
    OpenSeasonStage,
    ExpansionFid,
    AcquisitionBid,
    AbandonmentFiling,
    IntegrityProgram,
    ShortTermProduct,
}

impl DecisionFamily {
    pub const ALL: [Self; 8] = [
        Self::RecontractDecision,
        Self::RateEventDecision,
        Self::OpenSeasonStage,
        Self::ExpansionFid,
        Self::AcquisitionBid,
        Self::AbandonmentFiling,
        Self::IntegrityProgram,
        Self::ShortTermProduct,
    ];

    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::RecontractDecision => "rcd_",
            Self::RateEventDecision => "red_",
            Self::OpenSeasonStage => "oss_",
            Self::ExpansionFid => "fid_",
            Self::AcquisitionBid => "acq_",
            Self::AbandonmentFiling => "abn_",
            Self::IntegrityProgram => "igp_",
            Self::ShortTermProduct => "stp_",
        }
    }

    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::RecontractDecision => "RecontractDecision",
            Self::RateEventDecision => "RateEventDecision",
            Self::OpenSeasonStage => "OpenSeasonStage",
            Self::ExpansionFid => "ExpansionFID",
            Self::AcquisitionBid => "AcquisitionBid",
            Self::AbandonmentFiling => "AbandonmentFiling",
            Self::IntegrityProgram => "IntegrityProgram",
            Self::ShortTermProduct => "ShortTermProduct",
        }
    }

    #[must_use]
    pub fn parse_wire(s: &str) -> Option<Self> {
        match s {
            "RecontractDecision" => Some(Self::RecontractDecision),
            "RateEventDecision" => Some(Self::RateEventDecision),
            "OpenSeasonStage" => Some(Self::OpenSeasonStage),
            "ExpansionFID" => Some(Self::ExpansionFid),
            "AcquisitionBid" => Some(Self::AcquisitionBid),
            "AbandonmentFiling" => Some(Self::AbandonmentFiling),
            "IntegrityProgram" => Some(Self::IntegrityProgram),
            "ShortTermProduct" => Some(Self::ShortTermProduct),
            _ => None,
        }
    }
}

/// Kind of alternative listed on a decision header (`§26.2`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AlternativeKind {
    DoNothing,
    BuyInformation,
    Action,
}

impl AlternativeKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DoNothing => "DoNothing",
            Self::BuyInformation => "BuyInformation",
            Self::Action => "Action",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "DoNothing" => Some(Self::DoNothing),
            "BuyInformation" => Some(Self::BuyInformation),
            "Action" => Some(Self::Action),
            _ => None,
        }
    }
}

/// Structural per-alternative statistics slot on the shared scenario set (`§26.2`, `D-40`).
/// No estimator runs in M0; all numeric slots preserve exact decimal lexical spelling.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlternativeStatsSlot {
    pub scenario_set_id: String,
    pub owner_pv_mean: Option<String>,
    pub owner_pv_p10: Option<String>,
    pub owner_pv_p50: Option<String>,
    pub owner_pv_p90: Option<String>,
    /// Default CVaR tail level is 9500 bps (alpha = 0.95 per §26.2).
    pub cvar_alpha_bps: u16,
    pub cvar_owner_pv: Option<String>,
    pub regret_mean: Option<String>,
    pub regret_max: Option<String>,
    pub selection_frequency: Option<String>,
    pub tail_loss_summary: Option<String>,
    /// System value kept strictly separate from owner-captured value (`D-40`).
    pub system_value_pv: Option<String>,
    pub bootstrap_resamples_target: u32,
}

impl AlternativeStatsSlot {
    #[must_use]
    pub fn empty_for_scenario(scenario_set_id: impl Into<String>) -> Self {
        Self {
            scenario_set_id: scenario_set_id.into(),
            owner_pv_mean: None,
            owner_pv_p10: None,
            owner_pv_p50: None,
            owner_pv_p90: None,
            cvar_alpha_bps: 9500,
            cvar_owner_pv: None,
            regret_mean: None,
            regret_max: None,
            selection_frequency: None,
            tail_loss_summary: None,
            system_value_pv: None,
            bootstrap_resamples_target: 200,
        }
    }
}

/// One candidate alternative in `alternatives`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecisionAlternative {
    pub id: String,
    pub kind: AlternativeKind,
    pub label: String,
    pub stats: AlternativeStatsSlot,
}

/// Capture attribution (`cat_...`) linking an owner-captured value term to tariff/legal authority (`D-40`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureAttribution {
    pub cat_id: String,
    pub authority_citation: String,
}

/// D-40 value class: without a valid `cat_` attribution, a term is ALWAYS `System`, never `OwnerCaptured`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ValueClass {
    OwnerCaptured,
    System,
}

impl ValueClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OwnerCaptured => "owner_captured",
            Self::System => "system",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "owner_captured" => Some(Self::OwnerCaptured),
            "system" => Some(Self::System),
            _ => None,
        }
    }
}

/// One value term in `value_terms` (`D-40`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueTerm {
    pub term_id: String,
    pub alternative_id: String,
    pub scenario_set_id: String,
    pub amount_decimal: String,
    pub currency: String,
    pub capture_attribution: Option<CaptureAttribution>,
    /// Explicit declared class (`OwnerCaptured` without valid `cat_` refuses `FPLINE-REF-286`).
    pub declared_class: ValueClass,
}

impl ValueTerm {
    /// Construct an owner-captured value term carrying required `cat_` attribution.
    #[must_use]
    pub fn owner_captured(
        term_id: impl Into<String>,
        alternative_id: impl Into<String>,
        scenario_set_id: impl Into<String>,
        amount_decimal: impl Into<String>,
        currency: impl Into<String>,
        attribution: CaptureAttribution,
    ) -> Self {
        Self {
            term_id: term_id.into(),
            alternative_id: alternative_id.into(),
            scenario_set_id: scenario_set_id.into(),
            amount_decimal: amount_decimal.into(),
            currency: currency.into(),
            capture_attribution: Some(attribution),
            declared_class: ValueClass::OwnerCaptured,
        }
    }

    /// Construct an unattributed term; serialized strictly as `ValueClass::System` (`D-40`).
    #[must_use]
    pub fn system_unattributed(
        term_id: impl Into<String>,
        alternative_id: impl Into<String>,
        scenario_set_id: impl Into<String>,
        amount_decimal: impl Into<String>,
        currency: impl Into<String>,
    ) -> Self {
        Self {
            term_id: term_id.into(),
            alternative_id: alternative_id.into(),
            scenario_set_id: scenario_set_id.into(),
            amount_decimal: amount_decimal.into(),
            currency: currency.into(),
            capture_attribution: None,
            declared_class: ValueClass::System,
        }
    }

    /// Effective serialized value class (`D-40`): missing `cat_` can NEVER serialize as owner value.
    #[must_use]
    pub fn effective_class(&self) -> ValueClass {
        if self.capture_attribution.is_some() && self.declared_class == ValueClass::OwnerCaptured {
            ValueClass::OwnerCaptured
        } else {
            ValueClass::System
        }
    }
}

/// Removed illegal alternative recorded on `legality` (`lgl_`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemovedAlternative {
    pub alternative_id: String,
    pub refusal_code: u16,
    pub reason: String,
}

/// Legality record (`lgl_...`) attached to the header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalitySummary {
    pub lgl_id: String,
    pub removed_alternatives: Vec<RemovedAlternative>,
}

/// Flip sensitivity entry bound to the shared scenario set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlipEntry {
    pub flip_id: String,
    pub scenario_set_id: String,
    pub driver: String,
    pub threshold_decimal: String,
    pub dsc_ref: Option<String>,
}

/// Value-of-information slot (`§26.2`): `NotApplicable` permitted ONLY when no discrete info option exists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VoiEntry {
    Measured {
        amount_decimal: String,
        currency: String,
        dsc_ref: Option<String>,
    },
    NotApplicable {
        reason: String,
    },
}

/// Unmodelled-event flip margin (`uu`, required on every header) with optional `amb_` / `dsc_` refs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnmodelledFlipMargin {
    pub margin_decimal: String,
    pub unit: String,
    pub ambiguity_contract: Option<String>, // amb_... when epsilon present
    pub epsilon_decimal: Option<String>,
    pub dsc_ref: Option<String>,
}

/// Pre-anchor registered forecast reference (`fc_...`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisteredForecastRef {
    pub fc_id: String,
    pub registered_unix_secs: i64,
}

/// Weakest-material-input knowledge state (`§26.2`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum KnowledgeState {
    Verified,
    Provisional,
    ScreenOnly,
    Unqualified,
}

impl KnowledgeState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Provisional => "provisional",
            Self::ScreenOnly => "screen_only",
            Self::Unqualified => "unqualified",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "verified" => Some(Self::Verified),
            "provisional" => Some(Self::Provisional),
            "screen_only" => Some(Self::ScreenOnly),
            "unqualified" => Some(Self::Unqualified),
            _ => None,
        }
    }
}

/// Itemized refusal recorded on the decision header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderRefusalItem {
    pub code: u16,
    pub title: String,
    pub detail: String,
}

/// Complete M0 Manifold common decision header (`BD-396`, `§§26.2–26.3`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifoldDecisionHeader {
    pub schema_version: u16,
    /// Optional explicit record id (`<family.prefix()><hex>`); when `Some`, validated against family prefix
    /// and canonical content digest.
    pub record_id: Option<String>,
    pub family: DecisionFamily,
    pub question: String,
    pub owner_role: String,
    pub position_event: String, // pev_...
    pub as_known_at: String,    // anc_...
    pub anchor_unix_secs: i64,
    pub as_of_cut_unix_secs: i64,
    pub scenario_set_id: String,
    pub has_discrete_info_option: bool,
    pub alternatives: Vec<DecisionAlternative>,
    pub value_terms: Vec<ValueTerm>,
    pub legality: LegalitySummary,
    pub flips: Vec<FlipEntry>,
    /// Ways it could matter (`wcm`, non-empty!).
    pub wcm: Vec<String>,
    pub registered_forecasts: Vec<RegisteredForecastRef>,
    pub voi: VoiEntry,
    pub uu: Option<UnmodelledFlipMargin>,
    pub knowledge_state: KnowledgeState,
    pub monitors: Vec<String>,
    pub kill_gates: Vec<String>,
    pub signoffs_required: Vec<String>,
    pub null_policy: String,
    pub refusals: Vec<HeaderRefusalItem>,
    /// Free-form structured metadata map (canonicalized by BTreeMap key order).
    pub metadata: BTreeMap<String, String>,
}

impl ClassifiedOutput for ManifoldDecisionHeader {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Structural validation errors mapped to registered `§26` refusal codes (`BD-396`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecisionHeaderError {
    /// `FPLINE-REF-282 Hindsight` (exit 3): anchor after cut, or forecast registered at/after anchor.
    Hindsight { detail: String },
    /// `FPLINE-REF-283 MissingDoNothing` (exit 3): `alternatives` omits `DoNothing`.
    MissingDoNothing,
    /// `FPLINE-REF-285 ScenarioSetMismatch` (exit 3): alternative, value term, or flip cites another scenario set.
    ScenarioSetMismatch { expected: String, observed: String },
    /// `FPLINE-REF-286 ValueWithoutCapture` (exit 3): `OwnerCaptured` claimed without `cat_` attribution.
    ValueWithoutCapture { term_id: String },
    /// Structural schema violation (`201`, exit 3).
    InvalidStructure { field: &'static str, detail: String },
    /// Wire decode error.
    Codec(CodecError),
}

impl DecisionHeaderError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::Hindsight { .. } => 282,
            Self::MissingDoNothing => 283,
            Self::ScenarioSetMismatch { .. } => 285,
            Self::ValueWithoutCapture { .. } => 286,
            Self::InvalidStructure { .. } | Self::Codec(_) => 201,
        }
    }

    #[must_use]
    pub const fn refusal_title(&self) -> &'static str {
        match self {
            Self::Hindsight { .. } => "Hindsight",
            Self::MissingDoNothing => "MissingDoNothing",
            Self::ScenarioSetMismatch { .. } => "ScenarioSetMismatch",
            Self::ValueWithoutCapture { .. } => "ValueWithoutCapture",
            Self::InvalidStructure { .. } => "InvalidDecisionHeader",
            Self::Codec(_) => "MalformedDecisionHeaderWire",
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }
}

impl fmt::Display for DecisionHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FPLINE-REF-{} {}: {self:?}", self.refusal_code(), self.refusal_title())
    }
}
impl std::error::Error for DecisionHeaderError {}

impl ManifoldDecisionHeader {
    /// Validate all `BD-396` structural invariants, refusal codes (`282`/`283`/`285`/`286`),
    /// prefix bindings, pre-anchor forecast timing, and D-40 owner/system value separation.
    pub fn validate(&self) -> Result<(), DecisionHeaderError> {
        let bad = |field: &'static str, msg: &str| DecisionHeaderError::InvalidStructure {
            field,
            detail: msg.to_owned(),
        };
        if self.schema_version != 1 {
            return Err(bad("schema_version", "only schema_version 1 is supported in M0"));
        }
        if let Some(ref rid) = self.record_id
            && !has_prefixed_id(rid, self.family.prefix())
        {
            return Err(bad(
                "record_id",
                &format!("record_id `{rid}` does not match family prefix `{}`", self.family.prefix()),
            ));
        }
        if self.question.trim().is_empty() {
            return Err(bad("question", "question must be a non-empty sentence naming asset and event"));
        }
        if self.owner_role.trim().is_empty() {
            return Err(bad("owner_role", "accountable human owner_role must be non-empty"));
        }
        if !has_prefixed_id(&self.position_event, "pev_") {
            return Err(bad("position_event", "position_event must carry a non-empty `pev_` id"));
        }
        if !has_prefixed_id(&self.as_known_at, "anc_") {
            return Err(bad("as_known_at", "as_known_at must carry a non-empty `anc_` id"));
        }
        if self.anchor_unix_secs > self.as_of_cut_unix_secs {
            return Err(DecisionHeaderError::Hindsight {
                detail: format!(
                    "anchor_unix_secs {} exceeds as_of_cut_unix_secs {}",
                    self.anchor_unix_secs, self.as_of_cut_unix_secs
                ),
            });
        }
        if self.scenario_set_id.trim().is_empty() {
            return Err(bad("scenario_set_id", "shared scenario_set_id must be non-empty"));
        }
        if !has_prefixed_id(&self.legality.lgl_id, "lgl_") {
            return Err(bad("legality.lgl_id", "legality must carry a non-empty `lgl_` id"));
        }

        let mut removed_ids = BTreeSet::new();
        for rem in &self.legality.removed_alternatives {
            if rem.alternative_id.trim().is_empty()
                || !removed_ids.insert(rem.alternative_id.as_str())
                || rem.refusal_code == 0
                || rem.reason.trim().is_empty()
            {
                return Err(bad(
                    "legality.removed_alternatives",
                    "removed alternatives must carry unique non-empty id, non-zero refusal_code, and reason",
                ));
            }
        }

        // Alternatives: require DoNothing (283), unique IDs, shared scenario set (285),
        // valid CVaR alpha, no legality-removed alternative masquerading as active,
        // and BuyInformation when a discrete information option exists.
        let mut alt_ids = BTreeSet::new();
        let mut has_do_nothing = false;
        let mut has_buy_info = false;
        for alt in &self.alternatives {
            if alt.id.trim().is_empty() || !alt_ids.insert(alt.id.as_str()) {
                return Err(bad("alternatives", "alternative ids must be non-empty and unique"));
            }
            if alt.label.trim().is_empty() {
                return Err(bad("alternatives.label", "alternative label must be non-empty"));
            }
            if removed_ids.contains(alt.id.as_str()) {
                return Err(bad(
                    "alternatives",
                    "legality-removed alternative cannot remain in active alternatives",
                ));
            }
            if alt.stats.cvar_alpha_bps == 0 || alt.stats.cvar_alpha_bps > 10_000 {
                return Err(bad(
                    "alternatives.stats.cvar_alpha_bps",
                    "cvar_alpha_bps must be in 1..=10000",
                ));
            }
            if alt.stats.bootstrap_resamples_target < 200 {
                return Err(bad(
                    "alternatives.stats.bootstrap_resamples_target",
                    "bootstrap_resamples_target must be at least 200 per §26.2",
                ));
            }
            if alt.stats.scenario_set_id != self.scenario_set_id {
                return Err(DecisionHeaderError::ScenarioSetMismatch {
                    expected: self.scenario_set_id.clone(),
                    observed: alt.stats.scenario_set_id.clone(),
                });
            }
            if alt.kind == AlternativeKind::DoNothing {
                has_do_nothing = true;
            }
            if alt.kind == AlternativeKind::BuyInformation {
                has_buy_info = true;
            }
        }
        if !has_do_nothing {
            return Err(DecisionHeaderError::MissingDoNothing);
        }
        if self.has_discrete_info_option && !has_buy_info {
            return Err(bad(
                "alternatives",
                "BuyInformation alternative is required when a discrete information option exists",
            ));
        }
        match &self.voi {
            VoiEntry::NotApplicable { reason } => {
                if self.has_discrete_info_option {
                    return Err(bad(
                        "voi",
                        "VoiEntry::NotApplicable is invalid when a discrete information option exists",
                    ));
                }
                if reason.trim().is_empty() {
                    return Err(bad("voi", "VoiEntry::NotApplicable requires a non-empty reason"));
                }
            }
            VoiEntry::Measured { amount_decimal, currency, dsc_ref } => {
                if amount_decimal.trim().is_empty() || currency.trim().is_empty() {
                    return Err(bad("voi", "measured VOI requires non-empty amount and currency"));
                }
                if let Some(d) = dsc_ref
                    && !has_prefixed_id(d, "dsc_")
                {
                    return Err(bad("voi.dsc_ref", "dsc_ref must use a non-empty `dsc_` id"));
                }
            }
        }

        // Value terms: D-40 owner vs system separation + scenario_set binding (285) + legality check.
        let mut term_ids = BTreeSet::new();
        for term in &self.value_terms {
            if term.term_id.trim().is_empty()
                || !term_ids.insert(term.term_id.as_str())
                || term.alternative_id.trim().is_empty()
                || term.amount_decimal.trim().is_empty()
                || term.currency.trim().is_empty()
            {
                return Err(bad(
                    "value_terms",
                    "value term id (unique), alternative_id, amount, and currency must be non-empty",
                ));
            }
            if term.scenario_set_id != self.scenario_set_id {
                return Err(DecisionHeaderError::ScenarioSetMismatch {
                    expected: self.scenario_set_id.clone(),
                    observed: term.scenario_set_id.clone(),
                });
            }
            if let Some(ref cat) = term.capture_attribution
                && (!has_prefixed_id(&cat.cat_id, "cat_")
                    || cat.authority_citation.trim().is_empty())
            {
                return Err(DecisionHeaderError::ValueWithoutCapture {
                    term_id: term.term_id.clone(),
                });
            }
            if term.declared_class == ValueClass::OwnerCaptured {
                if term.capture_attribution.is_none() {
                    return Err(DecisionHeaderError::ValueWithoutCapture {
                        term_id: term.term_id.clone(),
                    });
                }
                if removed_ids.contains(term.alternative_id.as_str())
                    || !alt_ids.contains(term.alternative_id.as_str())
                {
                    return Err(bad(
                        "value_terms",
                        "owner-captured value must cite an active legal alternative (never a removed or unknown alternative)",
                    ));
                }
            }
        }

        // Flips (scenario-bound, unique ids) & wcm (non-empty).
        let mut flip_ids = BTreeSet::new();
        for fl in &self.flips {
            if fl.flip_id.trim().is_empty()
                || !flip_ids.insert(fl.flip_id.as_str())
                || fl.driver.trim().is_empty()
                || fl.threshold_decimal.trim().is_empty()
            {
                return Err(bad(
                    "flips",
                    "flip_id (unique), driver, and threshold_decimal must be non-empty",
                ));
            }
            if fl.scenario_set_id != self.scenario_set_id {
                return Err(DecisionHeaderError::ScenarioSetMismatch {
                    expected: self.scenario_set_id.clone(),
                    observed: fl.scenario_set_id.clone(),
                });
            }
            if let Some(ref d) = fl.dsc_ref
                && !has_prefixed_id(d, "dsc_")
            {
                return Err(bad("flips.dsc_ref", "flip dsc_ref must use a non-empty `dsc_` id"));
            }
        }
        if self.wcm.is_empty() || self.wcm.iter().any(|w| w.trim().is_empty()) {
            return Err(bad("wcm", "at least one non-empty way-it-could-matter (wcm) is required"));
        }

        // Registered forecasts must use unique `fc_` ids and strictly precede `anchor_unix_secs` (282).
        let mut fc_ids = BTreeSet::new();
        for fc in &self.registered_forecasts {
            if !has_prefixed_id(&fc.fc_id, "fc_") || !fc_ids.insert(fc.fc_id.as_str()) {
                return Err(bad(
                    "registered_forecasts",
                    "forecast reference must carry a unique non-empty `fc_` id",
                ));
            }
            if fc.registered_unix_secs >= self.anchor_unix_secs {
                return Err(DecisionHeaderError::Hindsight {
                    detail: format!(
                        "forecast `{}` registered at {} does not precede anchor {}",
                        fc.fc_id, fc.registered_unix_secs, self.anchor_unix_secs
                    ),
                });
            }
        }

        // Required unmodelled-event flip margin `uu` + `amb_` requirement when epsilon present.
        let Some(ref uu) = self.uu else {
            return Err(bad("uu", "unmodelled-event flip margin `uu` is required"));
        };
        if uu.margin_decimal.trim().is_empty() || uu.unit.trim().is_empty() {
            return Err(bad("uu", "uu requires non-empty margin_decimal and unit"));
        }
        if let Some(ref eps) = uu.epsilon_decimal {
            if eps.trim().is_empty() {
                return Err(bad("uu.epsilon_decimal", "epsilon_decimal must not be blank when present"));
            }
            match &uu.ambiguity_contract {
                Some(amb) if has_prefixed_id(amb, "amb_") => {}
                _ => {
                    return Err(bad(
                        "uu.ambiguity_contract",
                        "an epsilon term must cite an `amb_` AmbiguityContract",
                    ));
                }
            }
        } else if let Some(ref amb) = uu.ambiguity_contract
            && !has_prefixed_id(amb, "amb_")
        {
            return Err(bad("uu.ambiguity_contract", "ambiguity_contract must use a non-empty `amb_` id"));
        }
        if let Some(ref d) = uu.dsc_ref
            && !has_prefixed_id(d, "dsc_")
        {
            return Err(bad("uu.dsc_ref", "uu dsc_ref must use a non-empty `dsc_` id"));
        }
        if self.monitors.iter().any(|m| m.trim().is_empty()) {
            return Err(bad("monitors", "monitor entries must be non-empty"));
        }
        if self.kill_gates.iter().any(|k| k.trim().is_empty()) {
            return Err(bad("kill_gates", "kill_gate entries must be non-empty"));
        }
        if self.signoffs_required.iter().any(|s| s.trim().is_empty()) {
            return Err(bad("signoffs_required", "signoff entries must be non-empty"));
        }
        if self.null_policy.trim().is_empty() {
            return Err(bad("null_policy", "position-matched null_policy must be non-empty"));
        }
        for r in &self.refusals {
            if r.code == 0 || r.title.trim().is_empty() || r.detail.trim().is_empty() {
                return Err(bad(
                    "refusals",
                    "header refusal items require non-zero code, non-empty title, and detail",
                ));
            }
        }
        Ok(())
    }

    /// Canonical content digest (`BLAKE3`) over all structural fields (excluding `record_id` so the
    /// content ID binds the header body cleanly, invariant to `metadata` insertion order).
    pub fn content_digest(&self) -> Result<[u8; 32], DecisionHeaderError> {
        self.validate()?;
        let body = self.encode_body_json(false);
        let mut h = Hasher::new();
        h.update(b"fpline.manifold.decision-header.v1\0");
        h.update(&body);
        Ok(*h.finalize().as_bytes())
    }

    /// Canonical family-prefixed content identifier (`<family.prefix()><16-hex>`).
    pub fn content_id(&self) -> Result<String, DecisionHeaderError> {
        let dig = self.content_digest()?;
        let mut hex = String::with_capacity(16);
        for b in &dig[..8] {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        Ok(format!("{}{hex}", self.family.prefix()))
    }

    /// Encode canonical deterministic JSON bytes after running full structural validation.
    pub fn to_canonical_json_bytes(&self) -> Result<Vec<u8>, DecisionHeaderError> {
        self.validate()?;
        if let Some(ref rid) = self.record_id {
            let expected = self.content_id()?;
            if rid != &expected {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "record_id",
                    detail: format!("record_id `{rid}` does not match canonical content_id `{expected}`"),
                });
            }
        }
        Ok(self.encode_body_json(true))
    }

    fn encode_body_json(&self, include_record_id: bool) -> Vec<u8> {
        let mut out = String::new();
        out.push('{');
        let mut first = true;
        let mut field = |out: &mut String, k: &str, v: &str| {
            if !first {
                out.push(',');
            }
            first = false;
            push_json_str(out, k);
            out.push(':');
            out.push_str(v);
        };
        field(&mut out, "schema_version", &self.schema_version.to_string());
        if include_record_id {
            let rid = self.record_id.as_deref().map_or_else(|| "null".into(), json_str);
            field(&mut out, "record_id", &rid);
        }
        field(&mut out, "family", &json_str(self.family.wire_name()));
        field(&mut out, "question", &json_str(&self.question));
        field(&mut out, "owner_role", &json_str(&self.owner_role));
        field(&mut out, "position_event", &json_str(&self.position_event));
        field(&mut out, "as_known_at", &json_str(&self.as_known_at));
        field(&mut out, "anchor_unix_secs", &self.anchor_unix_secs.to_string());
        field(&mut out, "as_of_cut_unix_secs", &self.as_of_cut_unix_secs.to_string());
        field(&mut out, "scenario_set_id", &json_str(&self.scenario_set_id));
        field(
            &mut out,
            "has_discrete_info_option",
            if self.has_discrete_info_option { "true" } else { "false" },
        );

        let alts: Vec<String> = self
            .alternatives
            .iter()
            .map(|a| {
                let st = &a.stats;
                format!(
                    "{{\"id\":{},\"kind\":{},\"label\":{},\"stats\":{{\"scenario_set_id\":{},\"owner_pv_mean\":{},\"owner_pv_p10\":{},\"owner_pv_p50\":{},\"owner_pv_p90\":{},\"cvar_alpha_bps\":{},\"cvar_owner_pv\":{},\"regret_mean\":{},\"regret_max\":{},\"selection_frequency\":{},\"tail_loss_summary\":{},\"system_value_pv\":{},\"bootstrap_resamples_target\":{}}}}}",
                    json_str(&a.id),
                    json_str(a.kind.as_str()),
                    json_str(&a.label),
                    json_str(&st.scenario_set_id),
                    opt_json_str(st.owner_pv_mean.as_deref()),
                    opt_json_str(st.owner_pv_p10.as_deref()),
                    opt_json_str(st.owner_pv_p50.as_deref()),
                    opt_json_str(st.owner_pv_p90.as_deref()),
                    st.cvar_alpha_bps,
                    opt_json_str(st.cvar_owner_pv.as_deref()),
                    opt_json_str(st.regret_mean.as_deref()),
                    opt_json_str(st.regret_max.as_deref()),
                    opt_json_str(st.selection_frequency.as_deref()),
                    opt_json_str(st.tail_loss_summary.as_deref()),
                    opt_json_str(st.system_value_pv.as_deref()),
                    st.bootstrap_resamples_target,
                )
            })
            .collect();
        field(&mut out, "alternatives", &format!("[{}]", alts.join(",")));

        let terms: Vec<String> = self
            .value_terms
            .iter()
            .map(|t| {
                let cat = match &t.capture_attribution {
                    Some(c) => format!(
                        "{{\"cat_id\":{},\"authority_citation\":{}}}",
                        json_str(&c.cat_id),
                        json_str(&c.authority_citation)
                    ),
                    None => "null".into(),
                };
                format!(
                    "{{\"term_id\":{},\"alternative_id\":{},\"scenario_set_id\":{},\"amount_decimal\":{},\"currency\":{},\"value_class\":{},\"capture_attribution\":{}}}",
                    json_str(&t.term_id),
                    json_str(&t.alternative_id),
                    json_str(&t.scenario_set_id),
                    json_str(&t.amount_decimal),
                    json_str(&t.currency),
                    json_str(t.effective_class().as_str()),
                    cat,
                )
            })
            .collect();
        field(&mut out, "value_terms", &format!("[{}]", terms.join(",")));

        let rem: Vec<String> = self
            .legality
            .removed_alternatives
            .iter()
            .map(|r| {
                format!(
                    "{{\"alternative_id\":{},\"refusal_code\":{},\"reason\":{}}}",
                    json_str(&r.alternative_id),
                    r.refusal_code,
                    json_str(&r.reason)
                )
            })
            .collect();
        field(
            &mut out,
            "legality",
            &format!(
                "{{\"lgl_id\":{},\"removed_alternatives\":[{}]}}",
                json_str(&self.legality.lgl_id),
                rem.join(",")
            ),
        );

        let flips: Vec<String> = self
            .flips
            .iter()
            .map(|f| {
                format!(
                    "{{\"flip_id\":{},\"scenario_set_id\":{},\"driver\":{},\"threshold_decimal\":{},\"dsc_ref\":{}}}",
                    json_str(&f.flip_id),
                    json_str(&f.scenario_set_id),
                    json_str(&f.driver),
                    json_str(&f.threshold_decimal),
                    opt_json_str(f.dsc_ref.as_deref())
                )
            })
            .collect();
        field(&mut out, "flips", &format!("[{}]", flips.join(",")));
        field(&mut out, "wcm", &str_list_json(&self.wcm));

        let fcs: Vec<String> = self
            .registered_forecasts
            .iter()
            .map(|fc| {
                format!(
                    "{{\"fc_id\":{},\"registered_unix_secs\":{}}}",
                    json_str(&fc.fc_id),
                    fc.registered_unix_secs
                )
            })
            .collect();
        field(&mut out, "registered_forecasts", &format!("[{}]", fcs.join(",")));

        let voi_s = match &self.voi {
            VoiEntry::Measured { amount_decimal, currency, dsc_ref } => format!(
                "{{\"kind\":\"measured\",\"amount_decimal\":{},\"currency\":{},\"dsc_ref\":{}}}",
                json_str(amount_decimal),
                json_str(currency),
                opt_json_str(dsc_ref.as_deref())
            ),
            VoiEntry::NotApplicable { reason } => format!(
                "{{\"kind\":\"not_applicable\",\"reason\":{}}}",
                json_str(reason)
            ),
        };
        field(&mut out, "voi", &voi_s);

        let uu_s = match &self.uu {
            Some(u) => format!(
                "{{\"margin_decimal\":{},\"unit\":{},\"ambiguity_contract\":{},\"epsilon_decimal\":{},\"dsc_ref\":{}}}",
                json_str(&u.margin_decimal),
                json_str(&u.unit),
                opt_json_str(u.ambiguity_contract.as_deref()),
                opt_json_str(u.epsilon_decimal.as_deref()),
                opt_json_str(u.dsc_ref.as_deref())
            ),
            None => "null".into(),
        };
        field(&mut out, "uu", &uu_s);
        field(&mut out, "knowledge_state", &json_str(self.knowledge_state.as_str()));
        field(&mut out, "monitors", &str_list_json(&self.monitors));
        field(&mut out, "kill_gates", &str_list_json(&self.kill_gates));
        field(&mut out, "signoffs_required", &str_list_json(&self.signoffs_required));
        field(&mut out, "null_policy", &json_str(&self.null_policy));

        let refs: Vec<String> = self
            .refusals
            .iter()
            .map(|r| {
                format!(
                    "{{\"code\":{},\"title\":{},\"detail\":{}}}",
                    r.code,
                    json_str(&r.title),
                    json_str(&r.detail)
                )
            })
            .collect();
        field(&mut out, "refusals", &format!("[{}]", refs.join(",")));

        let meta_entries: Vec<String> = self
            .metadata
            .iter()
            .map(|(k, v)| format!("{}:{}", json_str(k), json_str(v)))
            .collect();
        field(&mut out, "metadata", &format!("{{{}}}", meta_entries.join(",")));

        out.push('}');
        out.into_bytes()
    }

    /// Decode and strictly validate a `ManifoldDecisionHeader` from JSON bytes.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, DecisionHeaderError> {
        let val = parse_source_json(bytes).map_err(DecisionHeaderError::Codec)?;
        if !matches!(val, Value::Object(_)) {
            return Err(DecisionHeaderError::InvalidStructure {
                field: "root",
                detail: "decision header JSON root must be an object".into(),
            });
        }
        let req_str = |obj: &Value, k: &'static str| -> Result<String, DecisionHeaderError> {
            obj.get(k)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .ok_or_else(|| DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing string field `{k}`"),
                })
        };
        let opt_str = |obj: &Value, k: &'static str| -> Result<Option<String>, DecisionHeaderError> {
            match obj.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(s)) => Ok(Some(s.clone())),
                Some(_) => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("optional field `{k}` must be string or null"),
                }),
            }
        };
        let req_bool = |obj: &Value, k: &'static str| -> Result<bool, DecisionHeaderError> {
            match obj.get(k) {
                Some(Value::Bool(b)) => Ok(*b),
                _ => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing boolean field `{k}`"),
                }),
            }
        };
        let req_i64 = |obj: &Value, k: &'static str| -> Result<i64, DecisionHeaderError> {
            match obj.get(k) {
                Some(Value::Number(s)) => s.parse::<i64>().map_err(|_| DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("invalid i64 `{s}`"),
                }),
                _ => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing integer field `{k}`"),
                }),
            }
        };
        let req_u16 = |obj: &Value, k: &'static str| -> Result<u16, DecisionHeaderError> {
            match obj.get(k) {
                Some(Value::Number(s)) => s.parse::<u16>().map_err(|_| DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("invalid u16 `{s}`"),
                }),
                _ => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing u16 field `{k}`"),
                }),
            }
        };
        let req_u32 = |obj: &Value, k: &'static str| -> Result<u32, DecisionHeaderError> {
            match obj.get(k) {
                Some(Value::Number(s)) => s.parse::<u32>().map_err(|_| DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("invalid u32 `{s}`"),
                }),
                _ => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing u32 field `{k}`"),
                }),
            }
        };
        fn req_arr<'a>(obj: &'a Value, k: &'static str) -> Result<&'a [Value], DecisionHeaderError> {
            match obj.get(k) {
                Some(Value::Array(a)) => Ok(a.as_slice()),
                _ => Err(DecisionHeaderError::InvalidStructure {
                    field: k,
                    detail: format!("missing array field `{k}`"),
                }),
            }
        }
        let str_vec = |obj: &Value, k: &'static str| -> Result<Vec<String>, DecisionHeaderError> {
            let arr = req_arr(obj, k)?;
            arr.iter()
                .map(|x| {
                    x.as_str().map(ToOwned::to_owned).ok_or_else(|| {
                        DecisionHeaderError::InvalidStructure {
                            field: k,
                            detail: format!("non-string entry in `{k}`"),
                        }
                    })
                })
                .collect()
        };

        let schema_version = req_u16(&val, "schema_version")?;
        let record_id = opt_str(&val, "record_id")?;
        let fam_s = req_str(&val, "family")?;
        let family = DecisionFamily::parse_wire(&fam_s).ok_or_else(|| {
            DecisionHeaderError::InvalidStructure {
                field: "family",
                detail: format!("unknown family `{fam_s}`"),
            }
        })?;
        let question = req_str(&val, "question")?;
        let owner_role = req_str(&val, "owner_role")?;
        let position_event = req_str(&val, "position_event")?;
        let as_known_at = req_str(&val, "as_known_at")?;
        let anchor_unix_secs = req_i64(&val, "anchor_unix_secs")?;
        let as_of_cut_unix_secs = req_i64(&val, "as_of_cut_unix_secs")?;
        let scenario_set_id = req_str(&val, "scenario_set_id")?;
        let has_discrete_info_option = req_bool(&val, "has_discrete_info_option")?;

        let mut alternatives = Vec::new();
        for a in req_arr(&val, "alternatives")? {
            let kind_s = req_str(a, "kind")?;
            let kind = AlternativeKind::parse(&kind_s).ok_or_else(|| {
                DecisionHeaderError::InvalidStructure {
                    field: "alternatives.kind",
                    detail: format!("unknown alternative kind `{kind_s}`"),
                }
            })?;
            let st_v = match a.get("stats") {
                Some(v @ Value::Object(_)) => v,
                _ => {
                    return Err(DecisionHeaderError::InvalidStructure {
                        field: "alternatives.stats",
                        detail: "missing stats object".into(),
                    });
                }
            };
            let boot = req_u32(st_v, "bootstrap_resamples_target")?;
            alternatives.push(DecisionAlternative {
                id: req_str(a, "id")?,
                kind,
                label: req_str(a, "label")?,
                stats: AlternativeStatsSlot {
                    scenario_set_id: req_str(st_v, "scenario_set_id")?,
                    owner_pv_mean: opt_str(st_v, "owner_pv_mean")?,
                    owner_pv_p10: opt_str(st_v, "owner_pv_p10")?,
                    owner_pv_p50: opt_str(st_v, "owner_pv_p50")?,
                    owner_pv_p90: opt_str(st_v, "owner_pv_p90")?,
                    cvar_alpha_bps: req_u16(st_v, "cvar_alpha_bps")?,
                    cvar_owner_pv: opt_str(st_v, "cvar_owner_pv")?,
                    regret_mean: opt_str(st_v, "regret_mean")?,
                    regret_max: opt_str(st_v, "regret_max")?,
                    selection_frequency: opt_str(st_v, "selection_frequency")?,
                    tail_loss_summary: opt_str(st_v, "tail_loss_summary")?,
                    system_value_pv: opt_str(st_v, "system_value_pv")?,
                    bootstrap_resamples_target: boot,
                },
            });
        }

        let mut value_terms = Vec::new();
        for t in req_arr(&val, "value_terms")? {
            let cls_s = req_str(t, "value_class")?;
            let declared_class = ValueClass::parse(&cls_s).ok_or_else(|| {
                DecisionHeaderError::InvalidStructure {
                    field: "value_terms.value_class",
                    detail: format!("unknown value_class `{cls_s}`"),
                }
            })?;
            let capture_attribution = match t.get("capture_attribution") {
                None | Some(Value::Null) => None,
                Some(c @ Value::Object(_)) => Some(CaptureAttribution {
                    cat_id: req_str(c, "cat_id")?,
                    authority_citation: req_str(c, "authority_citation")?,
                }),
                Some(_) => {
                    return Err(DecisionHeaderError::InvalidStructure {
                        field: "value_terms.capture_attribution",
                        detail: "capture_attribution must be an object or null".into(),
                    });
                }
            };
            value_terms.push(ValueTerm {
                term_id: req_str(t, "term_id")?,
                alternative_id: req_str(t, "alternative_id")?,
                scenario_set_id: req_str(t, "scenario_set_id")?,
                amount_decimal: req_str(t, "amount_decimal")?,
                currency: req_str(t, "currency")?,
                capture_attribution,
                declared_class,
            });
        }

        let leg_v = match val.get("legality") {
            Some(v @ Value::Object(_)) => v,
            _ => {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "legality",
                    detail: "missing legality object".into(),
                });
            }
        };
        let mut removed_alternatives = Vec::new();
        for r in req_arr(leg_v, "removed_alternatives")? {
            removed_alternatives.push(RemovedAlternative {
                alternative_id: req_str(r, "alternative_id")?,
                refusal_code: req_u16(r, "refusal_code")?,
                reason: req_str(r, "reason")?,
            });
        }
        let legality = LegalitySummary {
            lgl_id: req_str(leg_v, "lgl_id")?,
            removed_alternatives,
        };

        let mut flips = Vec::new();
        for f in req_arr(&val, "flips")? {
            flips.push(FlipEntry {
                flip_id: req_str(f, "flip_id")?,
                scenario_set_id: req_str(f, "scenario_set_id")?,
                driver: req_str(f, "driver")?,
                threshold_decimal: req_str(f, "threshold_decimal")?,
                dsc_ref: opt_str(f, "dsc_ref")?,
            });
        }
        let wcm = str_vec(&val, "wcm")?;

        let mut registered_forecasts = Vec::new();
        for fc in req_arr(&val, "registered_forecasts")? {
            registered_forecasts.push(RegisteredForecastRef {
                fc_id: req_str(fc, "fc_id")?,
                registered_unix_secs: req_i64(fc, "registered_unix_secs")?,
            });
        }

        let voi_v = match val.get("voi") {
            Some(v @ Value::Object(_)) => v,
            _ => {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "voi",
                    detail: "missing voi object".into(),
                });
            }
        };
        let voi = match req_str(voi_v, "kind")?.as_str() {
            "measured" => VoiEntry::Measured {
                amount_decimal: req_str(voi_v, "amount_decimal")?,
                currency: req_str(voi_v, "currency")?,
                dsc_ref: opt_str(voi_v, "dsc_ref")?,
            },
            "not_applicable" => VoiEntry::NotApplicable {
                reason: req_str(voi_v, "reason")?,
            },
            other => {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "voi.kind",
                    detail: format!("unknown voi kind `{other}`"),
                });
            }
        };

        let uu = match val.get("uu") {
            None | Some(Value::Null) => None,
            Some(u @ Value::Object(_)) => Some(UnmodelledFlipMargin {
                margin_decimal: req_str(u, "margin_decimal")?,
                unit: req_str(u, "unit")?,
                ambiguity_contract: opt_str(u, "ambiguity_contract")?,
                epsilon_decimal: opt_str(u, "epsilon_decimal")?,
                dsc_ref: opt_str(u, "dsc_ref")?,
            }),
            Some(_) => {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "uu",
                    detail: "uu must be an object or null".into(),
                });
            }
        };

        let ks_s = req_str(&val, "knowledge_state")?;
        let knowledge_state = KnowledgeState::parse(&ks_s).ok_or_else(|| {
            DecisionHeaderError::InvalidStructure {
                field: "knowledge_state",
                detail: format!("unknown knowledge_state `{ks_s}`"),
            }
        })?;

        let monitors = str_vec(&val, "monitors")?;
        let kill_gates = str_vec(&val, "kill_gates")?;
        let signoffs_required = str_vec(&val, "signoffs_required")?;
        let null_policy = req_str(&val, "null_policy")?;

        let mut refusals = Vec::new();
        for r in req_arr(&val, "refusals")? {
            refusals.push(HeaderRefusalItem {
                code: req_u16(r, "code")?,
                title: req_str(r, "title")?,
                detail: req_str(r, "detail")?,
            });
        }

        let mut metadata = BTreeMap::new();
        match val.get("metadata") {
            None | Some(Value::Null) => {}
            Some(Value::Object(entries)) => {
                for (k, v) in entries {
                    let Some(s) = v.as_str() else {
                        return Err(DecisionHeaderError::InvalidStructure {
                            field: "metadata",
                            detail: "metadata values must be strings".into(),
                        });
                    };
                    if metadata.insert(k.clone(), s.to_owned()).is_some() {
                        return Err(DecisionHeaderError::InvalidStructure {
                            field: "metadata",
                            detail: format!("duplicate metadata key `{k}`"),
                        });
                    }
                }
            }
            Some(_) => {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "metadata",
                    detail: "metadata must be an object".into(),
                });
            }
        }

        let header = Self {
            schema_version,
            record_id,
            family,
            question,
            owner_role,
            position_event,
            as_known_at,
            anchor_unix_secs,
            as_of_cut_unix_secs,
            scenario_set_id,
            has_discrete_info_option,
            alternatives,
            value_terms,
            legality,
            flips,
            wcm,
            registered_forecasts,
            voi,
            uu,
            knowledge_state,
            monitors,
            kill_gates,
            signoffs_required,
            null_policy,
            refusals,
            metadata,
        };
        header.validate()?;
        if let Some(ref rid) = header.record_id {
            let expected = header.content_id()?;
            if rid != &expected {
                return Err(DecisionHeaderError::InvalidStructure {
                    field: "record_id",
                    detail: format!("record_id `{rid}` does not match canonical content_id `{expected}`"),
                });
            }
        }
        Ok(header)
    }
}

fn has_prefixed_id(s: &str, prefix: &str) -> bool {
    s.starts_with(prefix)
        && !s[prefix.len()..].trim().is_empty()
        && !s.chars().any(char::is_whitespace)
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    push_json_str(&mut out, s);
    out
}

fn opt_json_str(v: Option<&str>) -> String {
    v.map_or_else(|| "null".into(), json_str)
}

fn str_list_json(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|s| json_str(s)).collect();
    format!("[{}]", parts.join(","))
}
