//! Pure FERC Form 6 Page 700 and source-bound Form 2 gas/station renderers,
//! shared concept maps, `FilingSpec` (`fsp_*`),
//! `EditCheck` (`edc_*`), `§28.10` three-prerequisite `screen-only` guard, separate PCT
//! screen, unified wording lint integration, and zero-setter hard-false flags (`BD-091`).
//!
//! Sans-I/O Layer K crate: zero filesystem, network, clock, RNG, `unsafe`, or external
//! dependencies. Uses `fpline_cos::cos` exclusively for cost-of-service computation
//! (`INV-TRF-06`, `INV-RB-06`). Excluded from `BD-240` (`GATE-RB-05`) product closure (`BDF-056`).
#![forbid(unsafe_code)]

pub mod concept_map;
pub mod guard;
pub mod form2;
pub mod pct;
pub mod render;
pub mod spec;

pub use concept_map::{CONCEPT_MAP_SCHEMA_VERSION, ConceptDimension, ConceptEntry, ConceptMap, ConceptMember, ConceptQName};
pub use form2::{
    Form2Calculation, Form2DraftEvidence, Form2LineEvidence, Form2Observation, Form2RenderRequest,
    Form2Rules, Form2Snapshot, Form2SnapshotInput, Form2Source, Form2Value, StationDimension,
    StationIdentity, StationMember, SubtotalEvidence, parse_operating_duration,
    render_form2_p508, render_form2_p520,
    Form2XbrlFactBinding, Form2XbrlInstance, GYM_XBRL_MARKER, serialize_form2_gym_xbrl,
};
pub use guard::{
    AssuranceDisposition, AssuranceGuard, DraftFlags, GateRecordCitation, GateRecordState,
    HardFalse, hard_false_flag_names,
};
pub use pct::{
    CeilingComparison, PctInput, PctOutcome, PctScreen, evaluate_pct_screen,
    try_evaluate_usd_pct_screen,
};
pub use render::{
    Audience, CrossScheduleInputs, Draft, DraftDiff, DraftGap, DraftLine, DraftPage,
    RenderRequest, present_draft_as_filed, render_form6_p700,
};
pub use spec::{EditCheck, EditCheckOutcome, FilingSpec};

use fpline_claim::ClaimError;
use fpline_cos::CosError;
use std::fmt;

/// Exact watermark stamped on every rendered Stamp draft page (`§28.1`, `BD-091`).
pub const DRAFT_WATERMARK: &str =
    "DRAFT \u{2014} prepared by franken_pipelines for a human filer; not filed; not a certification";

/// Typed refusal errors emitted by `fpline-stamp`, pinned to canonical `registries/refusals.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StampError {
    /// `FPLINE-REF-107` (`PlugAttempt`, exit 3): attempted plug of a missing Page 700 input.
    PlugAttempt { line: String, detail: &'static str },
    /// `FPLINE-REF-301` (`SocWall`, exit 7): restricted / MNPI input reaching a public venue (`G-FILE-2`).
    SocWall(&'static str),
    /// `FPLINE-REF-307` (`FlagAssertion`, exit 7): wording lint hit or hard-false flag assertion (`G-FILE-1`).
    FlagAssertion { detail: String, guidance: String },
    /// `FPLINE-REF-618` (`BannedWording`, exit 7): non-flag banned wording rule hit in `filing_draft`.
    BannedWording { detail: String, guidance: String },
    /// `FPLINE-REF-346` (`RealPipelineNamed`, exit 7): public-audience render naming a real pipeline.
    RealPipelineNamed { pipeline_label: String },
    /// `FPLINE-REF-795` (`DraftAsFiled`, exit 3): draft presented as filed without a `DisclosureAct` (`dsa_*`).
    DraftAsFiled(&'static str),
    /// `FPLINE-REF-796` (`NonGaapUnreconciled`, exit 3): seeded non-GAAP figure on Page 700.
    NonGaapUnreconciled { label: String },
    /// `FPLINE-REF-797` (`TaxonomyUnmapped`, exit 3): unmapped form year or taxonomy version.
    TaxonomyUnmapped(&'static str),
    /// `FPLINE-REF-798` (`Page700IdentityUnexplained`, exit 3): line 9 != sum of components without listed edit failure.
    Page700IdentityUnexplained { computed_minor: i128, filed_minor: i128, residual_minor: i128 },
    /// `G-FILE-3` refusal (exit 3): missing `fsp_*` or rule citation without edition date.
    MissingRuleCitation(&'static str),
    /// `INV-FILE-04` shared concept-map SHA-256 mismatch between caller pin and loaded bytes (`242 SchemaDrift`).
    ConceptMapDigestMismatch { expected: String, actual: String },
    /// Invalid caller input (exit 2).
    InvalidInput(&'static str),
    /// Propagated `fpline-cos` error.
    Cos(CosError),
    /// Propagated `fpline-claim` disclosure/taint error.
    Claim(ClaimError),
}

impl StampError {
    /// Canonical numeric refusal code from `registries/refusals.toml` (when applicable).
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::PlugAttempt { .. } => Some(107),
            Self::SocWall(_) => Some(301),
            Self::FlagAssertion { .. } => Some(307),
            Self::BannedWording { .. } => Some(618),
            Self::RealPipelineNamed { .. } => Some(346),
            Self::DraftAsFiled(_) => Some(795),
            Self::NonGaapUnreconciled { .. } => Some(796),
            Self::TaxonomyUnmapped(_) => Some(797),
            Self::Page700IdentityUnexplained { .. } => Some(798),
            Self::ConceptMapDigestMismatch { .. } => Some(242),
            Self::MissingRuleCitation(_) => None,
            Self::InvalidInput(_) => None,
            Self::Cos(e) => e.refusal_code(),
            Self::Claim(ClaimError::Refused(r)) => Some(r.code.number()),
            Self::Claim(_) => None,
        }
    }

    /// Canonical `FPLINE-REF-nnn` identifier.
    #[must_use]
    pub fn code_id(&self) -> Option<String> {
        self.refusal_code().map(|c| format!("FPLINE-REF-{c:03}"))
    }

    /// Canonical CLI exit code per `registries/refusals.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::SocWall(_)
            | Self::FlagAssertion { .. }
            | Self::BannedWording { .. }
            | Self::RealPipelineNamed { .. } => 7,
            Self::PlugAttempt { .. }
            | Self::DraftAsFiled(_)
            | Self::NonGaapUnreconciled { .. }
            | Self::TaxonomyUnmapped(_)
            | Self::Page700IdentityUnexplained { .. }
            | Self::ConceptMapDigestMismatch { .. }
            | Self::MissingRuleCitation(_) => 3,
            Self::InvalidInput(_) => 2,
            Self::Cos(e) => e.exit_code(),
            Self::Claim(ClaimError::Refused(r)) => r.code.exit_code(),
            Self::Claim(_) => 2,
        }
    }
}

impl fmt::Display for StampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlugAttempt { line, detail } => {
                write!(f, "FPLINE-REF-107 PlugAttempt on line {line}: {detail}")
            }
            Self::SocWall(msg) => write!(f, "FPLINE-REF-301 SocWall: {msg}"),
            Self::FlagAssertion { detail, guidance } => {
                write!(f, "FPLINE-REF-307 FlagAssertion: {detail} (guidance: {guidance})")
            }
            Self::BannedWording { detail, guidance } => {
                write!(f, "FPLINE-REF-618 BannedWording: {detail} (guidance: {guidance})")
            }
            Self::RealPipelineNamed { pipeline_label } => {
                write!(f, "FPLINE-REF-346 RealPipelineNamed: public audience forbids naming `{pipeline_label}`")
            }
            Self::DraftAsFiled(msg) => write!(f, "FPLINE-REF-795 DraftAsFiled: {msg}"),
            Self::NonGaapUnreconciled { label } => {
                write!(f, "FPLINE-REF-796 NonGaapUnreconciled: non-GAAP item `{label}` forbidden on Page 700")
            }
            Self::TaxonomyUnmapped(msg) => write!(f, "FPLINE-REF-797 TaxonomyUnmapped: {msg}"),
            Self::Page700IdentityUnexplained { computed_minor, filed_minor, residual_minor } => write!(
                f,
                "FPLINE-REF-798 Page700IdentityUnexplained: computed={computed_minor} filed={filed_minor} residual={residual_minor}"
            ),
            Self::MissingRuleCitation(msg) => write!(f, "G-FILE-3 missing edition-dated rule citation: {msg}"),
            Self::ConceptMapDigestMismatch { expected, actual } => write!(
                f,
                "FPLINE-REF-242 SchemaDrift: concept map SHA-256 mismatch (expected {expected}, actual {actual})"
            ),
            Self::InvalidInput(msg) => write!(f, "invalid stamp input: {msg}"),
            Self::Cos(e) => write!(f, "{e}"),
            Self::Claim(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StampError {}
