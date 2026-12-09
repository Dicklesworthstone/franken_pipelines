//! Typed errors and canonical refusal codes for `fpline-fa-bridge` (`BD-090`).

use std::fmt;

/// Canonical exit codes aligned with `registries/refusals.toml`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefusalExit {
    DomainLaw = 3,
    Conflict = 6,
    Invariant = 8,
}

/// Canonical refusal metadata attached when an error maps to `registries/refusals.toml`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefusalMeta {
    pub code: u16,
    pub id: &'static str,
    pub title: &'static str,
    pub exit: RefusalExit,
    pub alarm: bool,
}

/// Errors returned by outbox admission, chart parsing, shadow folding, and KA-FA evaluators.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BridgeError {
    /// `FPLINE-REF-182 CurrencyMismatch` (exit 3).
    CurrencyMismatch(String),
    /// `FPLINE-REF-511 IntentOutsideCatalog` (exit 8, `INV-FA-02`).
    IntentOutsideCatalog(String),
    /// `FPLINE-REF-517 AfudcOnCancelledCwip` (exit 8).
    AfudcOnCancelledCwip(String),
    /// `FPLINE-REF-560 KeyConflict` (exit 6, raises ALARM).
    KeyConflict {
        key: String,
        existing_digest: String,
        observed_digest: String,
    },
    InvalidKey(String),
    InvalidGenTransition(String),
    DuplicateSlotOriginal(String),
    InvalidAmount(String),
    PhysicalQuantityRejected(String),
    InvalidEffectiveDate(String),
    InvalidSignature(String),
    DigestMismatch {
        expected: String,
        observed: String,
    },
    StaleWorkpaper(String),
    InvalidChart(String),
    UnbalancedEntry {
        entity: String,
        currency: String,
        debit_minor: i128,
        credit_minor: i128,
    },
    UnknownAccount(String),
    NonLeafAccount(String),
    MissingRequiredDimension {
        account: String,
        dimension: String,
    },
    ForbiddenDimension(String),
    UnverifiedAccountWithoutCitation(String),
    ClosedPeriodOriginal {
        period: String,
    },
    ApprovalRequiredForAdjusting {
        period: String,
    },
    Arithmetic(String),
    InvalidInput(String),
    Codec(String),
}

impl BridgeError {
    /// Returns the registered `registries/refusals.toml` metadata, if this error carries one.
    #[must_use]
    pub const fn refusal(&self) -> Option<RefusalMeta> {
        match self {
            Self::CurrencyMismatch(_) => Some(RefusalMeta {
                code: 182,
                id: "FPLINE-REF-182",
                title: "CurrencyMismatch",
                exit: RefusalExit::DomainLaw,
                alarm: false,
            }),
            Self::IntentOutsideCatalog(_) => Some(RefusalMeta {
                code: 511,
                id: "FPLINE-REF-511",
                title: "IntentOutsideCatalog",
                exit: RefusalExit::Invariant,
                alarm: false,
            }),
            Self::AfudcOnCancelledCwip(_) => Some(RefusalMeta {
                code: 517,
                id: "FPLINE-REF-517",
                title: "AfudcOnCancelledCwip",
                exit: RefusalExit::Invariant,
                alarm: false,
            }),
            Self::KeyConflict { .. } => Some(RefusalMeta {
                code: 560,
                id: "FPLINE-REF-560",
                title: "KeyConflict",
                exit: RefusalExit::Conflict,
                alarm: true,
            }),
            _ => None,
        }
    }

    /// True if this error triggers an operational ALARM (`FPLINE-REF-560`).
    #[must_use]
    pub const fn is_alarm(&self) -> bool {
        matches!(self, Self::KeyConflict { .. })
    }
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CurrencyMismatch(m) => write!(f, "FPLINE-REF-182 CurrencyMismatch: {m}"),
            Self::IntentOutsideCatalog(m) => write!(f, "FPLINE-REF-511 IntentOutsideCatalog: {m}"),
            Self::AfudcOnCancelledCwip(m) => write!(f, "FPLINE-REF-517 AfudcOnCancelledCwip: {m}"),
            Self::KeyConflict {
                key,
                existing_digest,
                observed_digest,
            } => write!(
                f,
                "FPLINE-REF-560 KeyConflict [ALARM] for `{key}`: existing={existing_digest}, observed={observed_digest}"
            ),
            Self::InvalidKey(m) => write!(f, "invalid FMT-OUTBOX-1 key: {m}"),
            Self::InvalidGenTransition(m) => write!(f, "invalid outbox generation transition: {m}"),
            Self::DuplicateSlotOriginal(m) => write!(f, "duplicate live Original for slot: {m}"),
            Self::InvalidAmount(m) => write!(f, "invalid money amount string: {m}"),
            Self::PhysicalQuantityRejected(m) => {
                write!(f, "physical quantity rejected in money-only outbox: {m}")
            }
            Self::InvalidEffectiveDate(m) => write!(f, "invalid civil effective_date: {m}"),
            Self::InvalidSignature(m) => write!(f, "invalid preparer signature: {m}"),
            Self::DigestMismatch { expected, observed } => {
                write!(f, "outbox digest mismatch: expected={expected}, observed={observed}")
            }
            Self::StaleWorkpaper(m) => write!(f, "stale or incompatible workpaper binding: {m}"),
            Self::InvalidChart(m) => write!(f, "invalid FERC chart: {m}"),
            Self::UnbalancedEntry {
                entity,
                currency,
                debit_minor,
                credit_minor,
            } => write!(
                f,
                "unbalanced entry for entity `{entity}` ({currency}): debit={debit_minor} != credit={credit_minor}"
            ),
            Self::UnknownAccount(a) => write!(f, "unknown chart account `{a}`"),
            Self::NonLeafAccount(a) => write!(f, "cannot post to non-leaf header account `{a}`"),
            Self::MissingRequiredDimension { account, dimension } => {
                write!(f, "account `{account}` requires dimension `{dimension}`")
            }
            Self::ForbiddenDimension(d) => write!(f, "forbidden FA dimension `{d}`"),
            Self::UnverifiedAccountWithoutCitation(a) => write!(
                f,
                "G-FA-6: account `{a}` is marked (verify) and requires an eCFR paragraph citation"
            ),
            Self::ClosedPeriodOriginal { period } => {
                write!(f, "Original entry refused into Closed period `{period}`")
            }
            Self::ApprovalRequiredForAdjusting { period } => {
                write!(f, "Adjusting entry into Closed period `{period}` requires >= 1 approval")
            }
            Self::Arithmetic(m) => write!(f, "arithmetic error: {m}"),
            Self::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Self::Codec(m) => write!(f, "codec error: {m}"),
        }
    }
}

impl std::error::Error for BridgeError {}
