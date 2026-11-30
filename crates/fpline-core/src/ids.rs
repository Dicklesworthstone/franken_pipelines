//! Typed identities, §0.3 prefix contract, and non-renumbering tombstones.
//!
//! IDs are never renumbered. Retired IDs are tombstoned and still parse, resolving
//! to their [`Tombstone`] record (for example, refusal `FPLINE-REF-381` resolves to
//! `FPLINE-REF-301`; BD-018 renders the full register `registries/ids.toml`).

use core::fmt;
use std::collections::BTreeMap;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Top-level §0.3 identifier family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IdKind {
    /// Plan/governance/gate/specification prefix (`BD-`, `INV-`, `GATE-`, `FPLINE-REF-`, etc.).
    Plan(PlanIdKind),
    /// Pipeline domain object prefix (`SEG-`, `MTR-`, `CTR-`, `ILI-`, `ALM-`, etc.).
    Domain(DomainIdKind),
    /// Runtime record object prefix (`clm_`, `lf_`, `eff_`, `rcpt_`, `gtr_`, etc.).
    Runtime(RuntimeIdKind),
}

/// Complete §0.3 plan, governance, verification, and MOR identifier prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlanIdKind {
    Goal,
    NonGoal,
    AntiGoal,
    NorthStar,
    Bet,
    Invariant,
    ProofObligation,
    NoLaundering,
    Guard,
    Gate,
    GateData,
    IntegrationGate,
    KillGate,
    Adr,
    Format,
    RefusalCode,
    Risk,
    OpenQuestion,
    ObligationKind,
    DecisionRecord,
    EffectSpec,
    Slo,
    KeyFamily,
    CostRow,
    FoundationDep,
    WorkPackage,
    Milestone,
    Bead,
    KnownAnswer,
    SystemSlot,
    MorEvidence,
    BrennerHypothesis,
    AuthorityCell,
    RefClass,
    ScenarioFamily,
    GymTrack,
    WorkflowCard,
    QuestionCard,
    LawHydFriction,
    ClosePolicy,
    EquationSet,
    BudgetAmend,
    AuditedClaim,
}

/// Complete §0.3 pipeline domain object prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DomainIdKind {
    // Network
    Segment,
    Node,
    Station,
    Meter,
    Point,
    Valve,
    // Commercial
    Contract,
    Nomination,
    Allocation,
    TariffSheet,
    RateCase,
    // Integrity
    InspectionRun,
    Anomaly,
    Excavation,
    // Operations
    Alarm,
}

/// Complete §0.3 runtime object prefixes (all 35 lowercase-underscore prefixes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeIdKind {
    // Epistemic records
    Claim,
    LegalFact,
    Forecast,
    HypothesisSet,
    Decision,
    Anchor,
    DecisionSufficiency,
    AmbiguityContract,
    // Effects
    Effect,
    AuthorityToken,
    Receipt,
    // Gym
    Episode,
    Campaign,
    ScenarioDraw,
    DefenseContract,
    InterventionQualification,
    ObservationOperator,
    WorldChallenge,
    AdvisoryTrial,
    // Filings and screens
    FilingFact,
    ChallengePacket,
    Draft,
    DisclosureAct,
    // Commercial claims and authority
    DeliverabilityEnvelope,
    MakeupCreditLot,
    LegalProposition,
    StorageAccountBridge,
    // Billing and trackers
    Bill,
    TrackerTrueUp,
    // Workflows and recovery
    WorkflowRun,
    RecoveryLink,
    EvidenceRecoveryBundle,
    // Validation packs
    ValidationPack,
    // Reader trials
    ReaderTrial,
    // Verification
    GateRecord,
}

/// Tombstone metadata attached to a retired §0.3 identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tombstone {
    /// The retired identifier string (never renumbered).
    pub retired_id: String,
    /// The canonical replacement identifier, if superseded by one.
    pub resolved_to: Option<String>,
    /// Short provenance / reason for retirement.
    pub reason: String,
}

impl ClassifiedOutput for Tombstone {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::ids::Tombstone",
            authoritative: true,
            fields: vec![
                FieldClass::classified("retired_id", OutputClass::Exact),
                FieldClass::classified("resolved_to", OutputClass::Exact),
                FieldClass::classified("reason", OutputClass::Exact),
            ],
        }
    }
}

/// Registry of retired tombstoned IDs (seeded with §0.3/BD-012 defaults; extensible by BD-018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TombstoneRegistry {
    entries: BTreeMap<String, Tombstone>,
}

impl TombstoneRegistry {
    /// Creates an empty tombstone registry.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Creates the default registry seeded with §0.3's retired IDs (including `FPLINE-REF-381 -> FPLINE-REF-301`).
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut reg = Self::empty();
        reg.insert(Tombstone {
            retired_id: "FPLINE-REF-381".to_owned(),
            resolved_to: Some("FPLINE-REF-301".to_owned()),
            reason: "Retired refusal code 381 resolves to 301 (§0.3, BD-018)".to_owned(),
        });
        reg
    }

    /// Registers a retired ID tombstone.
    pub fn insert(&mut self, tombstone: Tombstone) {
        self.entries
            .insert(tombstone.retired_id.clone(), tombstone);
    }

    /// Looks up a tombstone by exact ID string.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Tombstone> {
        self.entries.get(id)
    }

    /// Returns the number of registered tombstones.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if no tombstones are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for TombstoneRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// Typed parsing errors for §0.3 identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// Input string was empty.
    Empty,
    /// Input contained whitespace, control bytes, or non-ASCII characters.
    InvalidCharacter { byte: u8 },
    /// Prefix did not match any registered §0.3 plan, domain, or runtime prefix.
    UnknownPrefix { input: String },
    /// Prefix matched, but the body after the prefix was missing or malformed.
    MalformedBody {
        prefix: &'static str,
        input: String,
        detail: &'static str,
    },
    /// Typed wrapper expected a different §0.3 prefix or kind.
    WrongKind {
        expected: &'static str,
        actual: String,
    },
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("identifier is empty"),
            Self::InvalidCharacter { byte } => {
                write!(f, "identifier contains forbidden byte 0x{byte:02x}")
            }
            Self::UnknownPrefix { input } => {
                write!(f, "unknown §0.3 identifier prefix in `{input}`")
            }
            Self::MalformedBody {
                prefix,
                input,
                detail,
            } => write!(f, "malformed `{prefix}` identifier `{input}`: {detail}"),
            Self::WrongKind { expected, actual } => {
                write!(f, "expected {expected} identifier, got `{actual}`")
            }
        }
    }
}

impl std::error::Error for IdError {}

/// Parsed §0.3 identifier carrying its family, matched prefix, optional area code,
/// body, and optional [`Tombstone`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParsedId {
    raw: String,
    kind: IdKind,
    prefix: &'static str,
    area: Option<String>,
    body: String,
    tombstone: Option<Tombstone>,
}

impl ParsedId {
    /// Parses a §0.3 identifier using the default [`TombstoneRegistry`].
    pub fn parse(input: &str) -> Result<Self, IdError> {
        Self::parse_with_tombstones(input, &TombstoneRegistry::with_defaults())
    }

    /// Parses a §0.3 identifier against an explicit [`TombstoneRegistry`].
    pub fn parse_with_tombstones(
        input: &str,
        tombstones: &TombstoneRegistry,
    ) -> Result<Self, IdError> {
        validate_id_ascii(input)?;
        let (kind, prefix, area, body) = classify_id(input)?;
        let tombstone = tombstones.get(input).cloned();
        Ok(Self {
            raw: input.to_owned(),
            kind,
            prefix,
            area,
            body,
            tombstone,
        })
    }

    /// Original canonical identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Matched [`IdKind`].
    #[must_use]
    pub const fn kind(&self) -> IdKind {
        self.kind
    }

    /// Matched §0.3 prefix string.
    #[must_use]
    pub const fn prefix(&self) -> &'static str {
        self.prefix
    }

    /// Extracted area code for area-coded IDs such as `INV-RB-03` (`Some("RB")`)
    /// or `GATE-DATA-01` (`Some("DATA")`).
    #[must_use]
    pub fn area(&self) -> Option<&str> {
        self.area.as_deref()
    }

    /// Suffix/body after the prefix (or sequence token after `<AREA>-` for area-coded IDs).
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Returns the attached [`Tombstone`] if this ID has been retired.
    #[must_use]
    pub fn tombstone(&self) -> Option<&Tombstone> {
        self.tombstone.as_ref()
    }

    /// True if this ID is retired/tombstoned.
    #[must_use]
    pub fn is_tombstoned(&self) -> bool {
        self.tombstone.is_some()
    }
}

impl fmt::Display for ParsedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl ClassifiedOutput for ParsedId {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::ids::ParsedId",
            authoritative: true,
            fields: vec![
                FieldClass::classified("raw", OutputClass::Exact),
                FieldClass::classified("kind", OutputClass::Exact),
                FieldClass::classified("prefix", OutputClass::Exact),
                FieldClass::classified("area", OutputClass::Exact),
                FieldClass::classified("body", OutputClass::Exact),
                FieldClass::classified("tombstone", OutputClass::Exact),
            ],
        }
    }
}

fn validate_id_ascii(input: &str) -> Result<(), IdError> {
    if input.is_empty() {
        return Err(IdError::Empty);
    }
    for &b in input.as_bytes() {
        if !b.is_ascii() || b.is_ascii_whitespace() || b.is_ascii_control() || b == b':' {
            return Err(IdError::InvalidCharacter { byte: b });
        }
    }
    Ok(())
}

fn valid_token_body(body: &str) -> bool {
    !body.is_empty()
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn valid_upper_area(area: &str) -> bool {
    !area.is_empty()
        && area
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

const RUNTIME_PREFIXES: &[(&str, RuntimeIdKind)] = &[
    // Longest prefixes first where any prefix could share an initial substring.
    ("rcpt_", RuntimeIdKind::Receipt),
    ("clm_", RuntimeIdKind::Claim),
    ("hyp_", RuntimeIdKind::HypothesisSet),
    ("dec_", RuntimeIdKind::Decision),
    ("anc_", RuntimeIdKind::Anchor),
    ("dsc_", RuntimeIdKind::DecisionSufficiency),
    ("amb_", RuntimeIdKind::AmbiguityContract),
    ("eff_", RuntimeIdKind::Effect),
    ("tok_", RuntimeIdKind::AuthorityToken),
    ("cmp_", RuntimeIdKind::Campaign),
    ("dfc_", RuntimeIdKind::DefenseContract),
    ("ivq_", RuntimeIdKind::InterventionQualification),
    ("obo_", RuntimeIdKind::ObservationOperator),
    ("wcx_", RuntimeIdKind::WorldChallenge),
    ("avt_", RuntimeIdKind::AdvisoryTrial),
    ("pkt_", RuntimeIdKind::ChallengePacket),
    ("drf_", RuntimeIdKind::Draft),
    ("dsa_", RuntimeIdKind::DisclosureAct),
    ("dve_", RuntimeIdKind::DeliverabilityEnvelope),
    ("mkc_", RuntimeIdKind::MakeupCreditLot),
    ("lpr_", RuntimeIdKind::LegalProposition),
    ("sab_", RuntimeIdKind::StorageAccountBridge),
    ("bil_", RuntimeIdKind::Bill),
    ("tup_", RuntimeIdKind::TrackerTrueUp),
    ("wfr_", RuntimeIdKind::WorkflowRun),
    ("rcl_", RuntimeIdKind::RecoveryLink),
    ("erb_", RuntimeIdKind::EvidenceRecoveryBundle),
    ("vpk_", RuntimeIdKind::ValidationPack),
    ("rdt_", RuntimeIdKind::ReaderTrial),
    ("gtr_", RuntimeIdKind::GateRecord),
    ("lf_", RuntimeIdKind::LegalFact),
    ("fc_", RuntimeIdKind::Forecast),
    ("ep_", RuntimeIdKind::Episode),
    ("sc_", RuntimeIdKind::ScenarioDraw),
    ("ff_", RuntimeIdKind::FilingFact),
];

const DOMAIN_PREFIXES: &[(&str, DomainIdKind)] = &[
    ("NODE-", DomainIdKind::Node),
    ("ANOM-", DomainIdKind::Anomaly),
    ("SEG-", DomainIdKind::Segment),
    ("STA-", DomainIdKind::Station),
    ("MTR-", DomainIdKind::Meter),
    ("PT-", DomainIdKind::Point),
    ("VLV-", DomainIdKind::Valve),
    ("CTR-", DomainIdKind::Contract),
    ("NOM-", DomainIdKind::Nomination),
    ("ALC-", DomainIdKind::Allocation),
    ("TRF-", DomainIdKind::TariffSheet),
    ("RC-", DomainIdKind::RateCase),
    ("ILI-", DomainIdKind::InspectionRun),
    ("DIG-", DomainIdKind::Excavation),
    ("ALM-", DomainIdKind::Alarm),
];

const PLAN_PREFIXES: &[(&str, PlanIdKind)] = &[
    ("BUDGET-AMEND-", PlanIdKind::BudgetAmend),
    ("REFCLASS-", PlanIdKind::RefClass),
    ("CLOSEPOL-", PlanIdKind::ClosePolicy),
    ("ANTIGOAL-", PlanIdKind::AntiGoal),
    ("NONGOAL-", PlanIdKind::NonGoal),
    ("EFFECT-", PlanIdKind::EffectSpec),
    ("EQSET-", PlanIdKind::EquationSet),
    ("GOAL-", PlanIdKind::Goal),
    ("KILL-", PlanIdKind::KillGate),
    ("RISK-", PlanIdKind::Risk),
    ("OPEN-", PlanIdKind::OpenQuestion),
    ("COST-", PlanIdKind::CostRow),
    ("CELL-", PlanIdKind::AuthorityCell),
    ("BET-", PlanIdKind::Bet),
    ("INT-", PlanIdKind::IntegrationGate),
    ("ADR-", PlanIdKind::Adr),
    ("FMT-", PlanIdKind::Format),
    ("DEC-", PlanIdKind::DecisionRecord),
    ("SLO-", PlanIdKind::Slo),
    ("KEY-", PlanIdKind::KeyFamily),
    ("SYS-", PlanIdKind::SystemSlot),
    ("SCN-", PlanIdKind::ScenarioFamily),
    ("TRK-", PlanIdKind::GymTrack),
    ("NS-", PlanIdKind::NorthStar),
    ("PO-", PlanIdKind::ProofObligation),
    ("NL-", PlanIdKind::NoLaundering),
    ("OB-", PlanIdKind::ObligationKind),
    ("FD-", PlanIdKind::FoundationDep),
    ("WP-", PlanIdKind::WorkPackage),
    ("BD-", PlanIdKind::Bead),
    ("KA-", PlanIdKind::KnownAnswer),
    ("WF-", PlanIdKind::WorkflowCard),
    ("G-", PlanIdKind::Guard),
    ("Q-", PlanIdKind::QuestionCard),
];

fn classify_id(
    input: &str,
) -> Result<(IdKind, &'static str, Option<String>, String), IdError> {
    // 1. Exact singleton / structured plan IDs.
    if input == "LAW-HYD-FRICTION" {
        return Ok((
            IdKind::Plan(PlanIdKind::LawHydFriction),
            "LAW-HYD-FRICTION",
            None,
            String::new(),
        ));
    }
    if let Some(rest) = input.strip_prefix("LAW-HYD-FRICTION-") {
        if !valid_token_body(rest) {
            return Err(IdError::MalformedBody {
                prefix: "LAW-HYD-FRICTION",
                input: input.to_owned(),
                detail: "invalid LAW-HYD-FRICTION suffix",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::LawHydFriction),
            "LAW-HYD-FRICTION",
            None,
            rest.to_owned(),
        ));
    }

    if let Some(rest) = input.strip_prefix("FPLINE-REF-") {
        if rest.len() != 3 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return Err(IdError::MalformedBody {
                prefix: "FPLINE-REF-",
                input: input.to_owned(),
                detail: "expected exactly 3 ASCII digits (`FPLINE-REF-nnn`)",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::RefusalCode),
            "FPLINE-REF-",
            None,
            rest.to_owned(),
        ));
    }

    // Area-coded INV-<AREA>-<num>
    if let Some(rest) = input.strip_prefix("INV-") {
        let Some((area, seq)) = rest.split_once('-') else {
            return Err(IdError::MalformedBody {
                prefix: "INV-",
                input: input.to_owned(),
                detail: "expected `INV-<AREA>-nn`",
            });
        };
        if !valid_upper_area(area) || !valid_token_body(seq) {
            return Err(IdError::MalformedBody {
                prefix: "INV-",
                input: input.to_owned(),
                detail: "invalid area or sequence in `INV-<AREA>-nn`",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::Invariant),
            "INV-",
            Some(area.to_owned()),
            seq.to_owned(),
        ));
    }

    // Area-coded GATE-DATA-nn vs GATE-<AREA>-nn
    if let Some(rest) = input.strip_prefix("GATE-DATA-") {
        if !valid_token_body(rest) {
            return Err(IdError::MalformedBody {
                prefix: "GATE-DATA-",
                input: input.to_owned(),
                detail: "expected non-empty suffix after `GATE-DATA-`",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::GateData),
            "GATE-DATA-",
            Some("DATA".to_owned()),
            rest.to_owned(),
        ));
    }
    if let Some(rest) = input.strip_prefix("GATE-") {
        let Some((area, seq)) = rest.split_once('-') else {
            return Err(IdError::MalformedBody {
                prefix: "GATE-",
                input: input.to_owned(),
                detail: "expected `GATE-<AREA>-nn`",
            });
        };
        if !valid_upper_area(area) || !valid_token_body(seq) {
            return Err(IdError::MalformedBody {
                prefix: "GATE-",
                input: input.to_owned(),
                detail: "invalid area or sequence in `GATE-<AREA>-nn`",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::Gate),
            "GATE-",
            Some(area.to_owned()),
            seq.to_owned(),
        ));
    }

    // Brenner hypotheses: H-B<n>-<k> or H-P<p>-<k>
    if let Some(rest) = input.strip_prefix("H-") {
        let bytes = rest.as_bytes();
        let valid_bp = bytes.len() >= 4
            && matches!(bytes[0], b'B' | b'P')
            && rest[1..].split_once('-').is_some_and(|(n, k)| {
                !n.is_empty()
                    && n.bytes().all(|b| b.is_ascii_digit())
                    && !k.is_empty()
                    && k.bytes().all(|b| b.is_ascii_alphanumeric())
            });
        if !valid_bp {
            return Err(IdError::MalformedBody {
                prefix: "H-",
                input: input.to_owned(),
                detail: "expected `H-B<n>-<k>` or `H-P<p>-<k>`",
            });
        }
        return Ok((
            IdKind::Plan(PlanIdKind::BrennerHypothesis),
            "H-",
            None,
            rest.to_owned(),
        ));
    }

    // Milestones M0..M6
    if input.len() == 2 && input.as_bytes()[0] == b'M' && matches!(input.as_bytes()[1], b'0'..=b'6')
    {
        return Ok((
            IdKind::Plan(PlanIdKind::Milestone),
            "M",
            None,
            input[1..].to_owned(),
        ));
    }

    // MOR evidence E### and audited claim C###
    if let Some(rest) = input.strip_prefix('E') {
        if rest.len() >= 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Ok((
                IdKind::Plan(PlanIdKind::MorEvidence),
                "E",
                None,
                rest.to_owned(),
            ));
        }
    }
    if let Some(rest) = input.strip_prefix('C') {
        if rest.len() >= 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Ok((
                IdKind::Plan(PlanIdKind::AuditedClaim),
                "C",
                None,
                rest.to_owned(),
            ));
        }
    }

    // 2. Runtime prefixes (lowercase with underscore)
    for &(prefix, rkind) in RUNTIME_PREFIXES {
        if let Some(rest) = input.strip_prefix(prefix) {
            if !valid_token_body(rest) {
                return Err(IdError::MalformedBody {
                    prefix,
                    input: input.to_owned(),
                    detail: "empty or invalid runtime id suffix",
                });
            }
            return Ok((IdKind::Runtime(rkind), prefix, None, rest.to_owned()));
        }
    }

    // 3. Domain object prefixes
    for &(prefix, dkind) in DOMAIN_PREFIXES {
        if let Some(rest) = input.strip_prefix(prefix) {
            if !valid_token_body(rest) {
                return Err(IdError::MalformedBody {
                    prefix,
                    input: input.to_owned(),
                    detail: "empty or invalid domain id suffix",
                });
            }
            return Ok((IdKind::Domain(dkind), prefix, None, rest.to_owned()));
        }
    }

    // 4. Plan prefixes
    for &(prefix, pkind) in PLAN_PREFIXES {
        if let Some(rest) = input.strip_prefix(prefix) {
            if !valid_token_body(rest) {
                return Err(IdError::MalformedBody {
                    prefix,
                    input: input.to_owned(),
                    detail: "empty or invalid plan id suffix",
                });
            }
            return Ok((IdKind::Plan(pkind), prefix, None, rest.to_owned()));
        }
    }

    Err(IdError::UnknownPrefix {
        input: input.to_owned(),
    })
}

/// Typed physical/accounting unit basis identifier consumed by `fpline-units` (BD-014)
/// and `fpline-formats` (BD-013), e.g., `BTU-IT`, `BTU-59F`, `STD-60F-14.73`, `STD-15C-101.325`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BasisId(String);

impl BasisId {
    /// Validates and constructs a [`BasisId`] (non-empty ASCII uppercase/digit/`-`/`_`/`.`).
    pub fn new(raw: &str) -> Result<Self, IdError> {
        validate_id_ascii(raw)?;
        if !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(IdError::MalformedBody {
                prefix: "BasisId",
                input: raw.to_owned(),
                detail: "BasisId must contain ASCII alphanumeric, `-`, `_`, or `.` only",
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the canonical basis identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BasisId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl ClassifiedOutput for BasisId {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::ids::BasisId",
            authoritative: true,
            fields: vec![FieldClass::classified("raw", OutputClass::Exact)],
        }
    }
}

macro_rules! define_typed_id {
    ($name:ident, $doc:literal, $expected_kind:expr, $expected_label:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Parses and validates the expected §0.3 prefix.
            pub fn parse(input: &str) -> Result<Self, IdError> {
                let parsed = ParsedId::parse(input)?;
                if parsed.kind() != $expected_kind {
                    return Err(IdError::WrongKind {
                        expected: $expected_label,
                        actual: input.to_owned(),
                    });
                }
                Ok(Self(parsed.as_str().to_owned()))
            }

            /// Returns the canonical identifier string.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl ClassifiedOutput for $name {
            fn output_schema() -> OutputSchema {
                OutputSchema {
                    type_name: concat!("fpline_core::ids::", stringify!($name)),
                    authoritative: true,
                    fields: vec![FieldClass::classified("raw", OutputClass::Exact)],
                }
            }
        }
    };
}

define_typed_id!(SegmentId, "Typed pipeline segment ID (`SEG-`).", IdKind::Domain(DomainIdKind::Segment), "SEG-");
define_typed_id!(NodeId, "Typed pipeline node ID (`NODE-`).", IdKind::Domain(DomainIdKind::Node), "NODE-");
define_typed_id!(StationId, "Typed pipeline station ID (`STA-`).", IdKind::Domain(DomainIdKind::Station), "STA-");
define_typed_id!(MeterId, "Typed pipeline meter ID (`MTR-`).", IdKind::Domain(DomainIdKind::Meter), "MTR-");
define_typed_id!(PointId, "Typed pipeline point/location ID (`PT-`).", IdKind::Domain(DomainIdKind::Point), "PT-");
define_typed_id!(ValveId, "Typed pipeline valve ID (`VLV-`).", IdKind::Domain(DomainIdKind::Valve), "VLV-");
define_typed_id!(ContractId, "Typed commercial contract ID (`CTR-`).", IdKind::Domain(DomainIdKind::Contract), "CTR-");
define_typed_id!(SystemId, "Typed real system slot ID (`SYS-`).", IdKind::Plan(PlanIdKind::SystemSlot), "SYS-");
define_typed_id!(ClaimId, "Typed runtime claim ID (`clm_`).", IdKind::Runtime(RuntimeIdKind::Claim), "clm_");
define_typed_id!(LegalFactId, "Typed runtime legal fact ID (`lf_`).", IdKind::Runtime(RuntimeIdKind::LegalFact), "lf_");
define_typed_id!(EffectId, "Typed runtime effect ID (`eff_`).", IdKind::Runtime(RuntimeIdKind::Effect), "eff_");
define_typed_id!(ReceiptId, "Typed runtime receipt ID (`rcpt_`).", IdKind::Runtime(RuntimeIdKind::Receipt), "rcpt_");
define_typed_id!(TokenId, "Typed runtime authority token ID (`tok_`).", IdKind::Runtime(RuntimeIdKind::AuthorityToken), "tok_");
define_typed_id!(GateRecordId, "Typed verification gate record ID (`gtr_`).", IdKind::Runtime(RuntimeIdKind::GateRecord), "gtr_");
