//! BD-056: Owner-gated `ferc.data_api` client boundary and offline response parsers.
//!
//! Covers `api.data.ferc.gov/v1/dataset/{id}/details` datasets 26 (CIDs), 27 (NEPA),
//! 28/29 (Form 549D), 34 (Form 549B Index of Customers), 45 (Form 6 Page 700),
//! and optional Form 552 datasets 0 and 1. Form 1 datasets 42–44 and 46 stay
//! catalogue-only and never alias to dataset 45.
//!
//! Under the OPEN-008 (`OPEN-DATA-KEY`) / B7 FINAL D-12 default:
//! - Zero requests are planned or sent without an active owner decision (`odr_`)
//!   and credential.
//! - Default checks return `FPLINE-REF-342 AccessControlPresent` (exit 7) with
//!   per-dataset ranked keyless repairs.
//! - Form 552 (datasets 0 and 1) additionally requires dataset-specific
//!   owner-approved `AccessTerms` (`FPLINE-REF-340` if key-approved without terms).
//! - Frozen responses replay deterministically offline with zero key bytes
//!   (INV-SUB-33), and dataset 45 never substitutes for B3's archived `KA-RB-05` oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_claim::SourceSha256;
use fpline_core::hash::{Hasher, sha256_bytes};
use fpline_core::{Digest, WorldId};
use fpline_formats::json::{Value, parse as parse_json};
use fpline_time::{Instant, TimeInterval};

use crate::{bounded, nonzero};

pub const DATA_API_SOURCE_KEY: &str = "ferc.data_api";
pub const DATA_API_BASE_URL: &str = "https://api.data.ferc.gov/v1/dataset";
pub const DATA_API_KEY_HEADER: &str = "x-api-key";
pub const DATA_API_PARSER_ID: &str = "ferc.data_api@1";
/// D-12 firewall: no M0–M2 acceptance gate may depend on `ferc.data_api`.
pub const M0_TO_M2_ACCEPTANCE_DEPENDENCY: bool = false;
pub const MAX_API_RESPONSE_BYTES: usize = 16 * 1_024 * 1_024;
pub const MAX_API_ROWS: usize = 65_536;

/// Supported `data.ferc.gov` datasets (Form 1 datasets 42–44 and 46 are explicitly excluded).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DataApiDataset {
    /// Dataset 0: Form 552 annual natural gas purchase/sales (optional, two-gate).
    Form552PurchaseSales,
    /// Dataset 1: Form 552 annual index-reporting transactions (optional, two-gate).
    Form552IndexReporting,
    /// Dataset 26: FERC Company Identifiers (CIDs).
    CompanyIdentifiers,
    /// Dataset 27: NEPA environmental review schedules.
    NepaSchedules,
    /// Dataset 28: Form 549D intrastate §311 volumes & Q4 revenues.
    Form549dIntrastate,
    /// Dataset 29: Form 549D Hinshaw §311 volumes & Q4 revenues.
    Form549dHinshaw,
    /// Dataset 34: Form 549B Index of Customers (distinct from keyless `ebb.ioc`).
    Form549bIndexOfCustomers,
    /// Dataset 45: Form 6 Page 700 (never Form 1; never `KA-RB-05` oracle).
    Form6Page700,
}

impl DataApiDataset {
    pub const fn id(self) -> u16 {
        match self {
            Self::Form552PurchaseSales => 0,
            Self::Form552IndexReporting => 1,
            Self::CompanyIdentifiers => 26,
            Self::NepaSchedules => 27,
            Self::Form549dIntrastate => 28,
            Self::Form549dHinshaw => 29,
            Self::Form549bIndexOfCustomers => 34,
            Self::Form6Page700 => 45,
        }
    }

    pub const fn source_key_qualified(self) -> &'static str {
        match self {
            Self::Form552PurchaseSales => "ferc.data_api.0",
            Self::Form552IndexReporting => "ferc.data_api.1",
            Self::CompanyIdentifiers => "ferc.data_api.26",
            Self::NepaSchedules => "ferc.data_api.27",
            Self::Form549dIntrastate => "ferc.data_api.28",
            Self::Form549dHinshaw => "ferc.data_api.29",
            Self::Form549bIndexOfCustomers => "ferc.data_api.34",
            Self::Form6Page700 => "ferc.data_api.45",
        }
    }

    pub const fn cadence(self) -> &'static str {
        match self {
            Self::Form552PurchaseSales | Self::Form552IndexReporting => "annual",
            Self::Form549bIndexOfCustomers => "quarterly",
            Self::CompanyIdentifiers
            | Self::NepaSchedules
            | Self::Form549dIntrastate
            | Self::Form549dHinshaw
            | Self::Form6Page700 => "weekly",
        }
    }

    pub const fn form_label(self) -> &'static str {
        match self {
            Self::Form552PurchaseSales | Self::Form552IndexReporting => "FERC Form 552",
            Self::CompanyIdentifiers => "FERC CID Directory",
            Self::NepaSchedules => "FERC NEPA Schedules",
            Self::Form549dIntrastate | Self::Form549dHinshaw => "FERC Form 549D",
            Self::Form549bIndexOfCustomers => "FERC Form 549B",
            Self::Form6Page700 => "FERC Form 6 Page 700",
        }
    }

    pub const fn requires_dataset_specific_terms(self) -> bool {
        matches!(self, Self::Form552PurchaseSales | Self::Form552IndexReporting)
    }

    /// Resolve a numeric dataset id, explicitly rejecting Form 1 catalogue-only ids (42–44, 46).
    pub fn from_id(dataset_id: u16) -> Result<Self, DataApiError> {
        match dataset_id {
            0 => Ok(Self::Form552PurchaseSales),
            1 => Ok(Self::Form552IndexReporting),
            26 => Ok(Self::CompanyIdentifiers),
            27 => Ok(Self::NepaSchedules),
            28 => Ok(Self::Form549dIntrastate),
            29 => Ok(Self::Form549dHinshaw),
            34 => Ok(Self::Form549bIndexOfCustomers),
            45 => Ok(Self::Form6Page700),
            42 | 43 | 44 | 46 => Err(DataApiError::CatalogueOnlyForm1 { dataset_id }),
            _ => Err(DataApiError::UnknownDataset { dataset_id }),
        }
    }

    /// Parse a qualified key such as `"ferc.data_api.34"`. Refuses EBB archive routes (`340`)
    /// while keeping the keyless posted `ebb.ioc` route distinct.
    pub fn from_source_key(key: &str) -> Result<Self, DataApiError> {
        let lower = key.trim().to_ascii_lowercase();
        if lower == "ebb.archive" || lower.starts_with("ebb.archive.") || lower.contains(".ebb.archive") {
            return Err(DataApiError::EbbArchiveRouteRefused);
        }
        if lower == "ebb.ioc" || lower.starts_with("ebb.ioc.") {
            return Err(DataApiError::Invalid {
                field: "source_key",
                reason: "ebb.ioc is the distinct keyless 284.13(c) customer-index route, not ferc.data_api",
            });
        }
        let Some(suffix) = lower.strip_prefix("ferc.data_api.") else {
            return Err(DataApiError::Invalid {
                field: "source_key",
                reason: "expected `ferc.data_api.<dataset_id>`",
            });
        };
        let id: u16 = suffix.parse().map_err(|_| DataApiError::Invalid {
            field: "source_key",
            reason: "dataset id suffix must be an integer",
        })?;
        Self::from_id(id)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataApiFormat {
    Json,
    Csv,
    Xlsx,
}

impl DataApiFormat {
    pub const fn as_query_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
        }
    }
}

/// Ranked keyless repair alternative returned inside `FPLINE-REF-342` `fix[]` (§47.11).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RankedRepair {
    pub rank: u8,
    pub target_source: &'static str,
    pub summary: &'static str,
    pub keyless: bool,
}

/// Canonical ranked keyless repairs per dataset under the OPEN-DATA-KEY default.
pub fn ranked_repairs(dataset: DataApiDataset) -> Vec<RankedRepair> {
    match dataset {
        DataApiDataset::CompanyIdentifiers => vec![
            RankedRepair {
                rank: 1,
                target_source: "ferc.ecollection",
                summary: "Use keyless FERC eCollection CID index (BD-052)",
                keyless: true,
            },
            RankedRepair {
                rank: 2,
                target_source: "ferc.pudl",
                summary: "Use keyless release-pinned PUDL CID tables (BD-054)",
                keyless: true,
            },
        ],
        DataApiDataset::Form549bIndexOfCustomers => vec![RankedRepair {
            rank: 1,
            target_source: "ebb.ioc",
            summary: "Use keyless pipeline-posted 18 CFR 284.13(c) Index of Customers (e.g. GTN / Northern Natural C000060)",
            keyless: true,
        }],
        DataApiDataset::Form6Page700 => vec![
            RankedRepair {
                rank: 1,
                target_source: "ferc.ecollection",
                summary: "Use keyless FERC eCollection Form 6 XBRL filings (BD-052)",
                keyless: true,
            },
            RankedRepair {
                rank: 2,
                target_source: "ferc.pudl",
                summary: "Use keyless release-pinned PUDL ferc6_xbrl staging, verified against official filings (BD-054)",
                keyless: true,
            },
            RankedRepair {
                rank: 3,
                target_source: "KA-RB-05/official",
                summary: "For KA-RB-05 use archived B3 export or D-11 official fallback KA-RB-05/official (never a fresh keyed dataset-45 pull)",
                keyless: true,
            },
        ],
        DataApiDataset::NepaSchedules => vec![RankedRepair {
            rank: 1,
            target_source: "ferc.nepa.manual",
            summary: "Use manual keyless FERC NEPA project pages",
            keyless: true,
        }],
        DataApiDataset::Form549dIntrastate | DataApiDataset::Form549dHinshaw => Vec::new(),
        DataApiDataset::Form552PurchaseSales | DataApiDataset::Form552IndexReporting => Vec::new(),
    }
}

/// Typed errors and refusals for `ferc.data_api`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataApiError {
    /// `FPLINE-REF-342` (exit 7): key required / default off / revoked / HTTP 403 `API_KEY_MISSING`.
    AccessControlPresent {
        dataset: DataApiDataset,
        repairs: Vec<RankedRepair>,
        reason: &'static str,
    },
    /// `FPLINE-REF-340` (exit 7): dataset-specific terms unresolved (e.g. Form 552 without terms).
    TermsUnresolved {
        dataset: DataApiDataset,
        reason: &'static str,
    },
    /// `FPLINE-REF-340` (exit 7): EBB archive traffic attempted through `ferc.data_api`.
    EbbArchiveRouteRefused,
    /// `FPLINE-REF-341` (exit 7): robots.txt disallowed.
    RobotsDisallowed,
    /// `FPLINE-REF-344` (exit 7): requested dataset or time window is outside the owner grant.
    GrantConditionsExceeded {
        dataset: DataApiDataset,
        reason: &'static str,
    },
    /// `FPLINE-REF-345` (exit 7): host politeness budget exceeded / HTTP 429.
    HostBudgetExceeded,
    /// `FPLINE-REF-305` (exit 7): Gym/Sim world cannot execute live/harvester data API plans.
    WorldMismatch,
    /// `FPLINE-REF-246` (exit 3): missing or mismatched provenance digest.
    NoProvenanceChain(&'static str),
    /// `FPLINE-REF-270` (exit 3): fresh dataset-45 pull offered as `KA-RB-05` historical oracle.
    OracleSubstituted,
    /// Form 1 datasets 42–44 and 46 remain catalogue-only and never route through this client.
    CatalogueOnlyForm1 { dataset_id: u16 },
    /// Dataset id is not in the registered `data.ferc.gov` catalogue.
    UnknownDataset { dataset_id: u16 },
    /// Malformed payload or request parameter.
    Invalid { field: &'static str, reason: &'static str },
}

impl DataApiError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::AccessControlPresent { .. } => Some(342),
            Self::TermsUnresolved { .. } | Self::EbbArchiveRouteRefused => Some(340),
            Self::RobotsDisallowed => Some(341),
            Self::GrantConditionsExceeded { .. } => Some(344),
            Self::HostBudgetExceeded => Some(345),
            Self::WorldMismatch => Some(305),
            Self::NoProvenanceChain(_) => Some(246),
            Self::OracleSubstituted => Some(270),
            Self::CatalogueOnlyForm1 { .. } | Self::UnknownDataset { .. } => Some(240),
            Self::Invalid { .. } => None,
        }
    }

    pub const fn refusal_title(&self) -> Option<&'static str> {
        match self {
            Self::AccessControlPresent { .. } => Some("AccessControlPresent"),
            Self::TermsUnresolved { .. } | Self::EbbArchiveRouteRefused => Some("TermsUnresolved"),
            Self::RobotsDisallowed => Some("RobotsDisallowed"),
            Self::GrantConditionsExceeded { .. } => Some("GrantConditionsExceeded"),
            Self::HostBudgetExceeded => Some("HostBudgetExceeded"),
            Self::WorldMismatch => Some("WorldMismatch"),
            Self::NoProvenanceChain(_) => Some("NoProvenanceChain"),
            Self::OracleSubstituted => Some("IndependentReceiptRequired"),
            Self::CatalogueOnlyForm1 { .. } | Self::UnknownDataset { .. } => Some("NoSourceCard"),
            Self::Invalid { .. } => None,
        }
    }

    pub const fn exit_code(&self) -> u8 {
        match self.refusal_code() {
            Some(305 | 340 | 341 | 342 | 344 | 345) => 7,
            Some(_) => 3,
            None => 2,
        }
    }
}

impl fmt::Display for DataApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessControlPresent { dataset, reason, .. } => write!(
                f,
                "FPLINE-REF-342 AccessControlPresent ({}): {reason}",
                dataset.source_key_qualified()
            ),
            Self::TermsUnresolved { dataset, reason } => write!(
                f,
                "FPLINE-REF-340 TermsUnresolved ({}): {reason}",
                dataset.source_key_qualified()
            ),
            Self::EbbArchiveRouteRefused => write!(
                f,
                "FPLINE-REF-340 TermsUnresolved: EBB archive routes cannot execute through ferc.data_api"
            ),
            Self::RobotsDisallowed => write!(f, "FPLINE-REF-341 RobotsDisallowed"),
            Self::GrantConditionsExceeded { dataset, reason } => write!(
                f,
                "FPLINE-REF-344 GrantConditionsExceeded ({}): {reason}",
                dataset.source_key_qualified()
            ),
            Self::HostBudgetExceeded => write!(f, "FPLINE-REF-345 HostBudgetExceeded"),
            Self::WorldMismatch => write!(
                f,
                "FPLINE-REF-305 WorldMismatch: ferc.data_api requires Shadow or Live world"
            ),
            Self::NoProvenanceChain(msg) => write!(f, "FPLINE-REF-246 NoProvenanceChain: {msg}"),
            Self::OracleSubstituted => write!(
                f,
                "FPLINE-REF-270 IndependentReceiptRequired: fresh dataset-45 pull may never substitute for B3's archived KA-RB-05 oracle"
            ),
            Self::CatalogueOnlyForm1 { dataset_id } => write!(
                f,
                "FPLINE-REF-240 NoSourceCard: data.ferc.gov Form 1 dataset {dataset_id} is catalogue-only"
            ),
            Self::UnknownDataset { dataset_id } => write!(
                f,
                "FPLINE-REF-240 NoSourceCard: unknown data.ferc.gov dataset {dataset_id}"
            ),
            Self::Invalid { field, reason } => write!(f, "invalid ferc.data_api {field}: {reason}"),
        }
    }
}

impl std::error::Error for DataApiError {}

/// Opaque credential holder enforcing INV-SUB-33 (secret bytes never rendered in Debug or Display).
#[derive(Clone, Eq, PartialEq)]
pub struct ApiKeySecret {
    raw: String,
}

impl ApiKeySecret {
    pub fn new(raw: impl Into<String>) -> Result<Self, DataApiError> {
        let raw = raw.into();
        if raw.trim().is_empty() || raw.len() > 256 || raw.chars().any(char::is_control) {
            return Err(DataApiError::Invalid {
                field: "api_key",
                reason: "API key must be bounded non-empty text without control characters",
            });
        }
        Ok(Self { raw })
    }

    /// Expose secret bytes strictly at the HTTPS transport dispatch boundary.
    pub fn expose_for_dispatch_header(&self) -> &str {
        &self.raw
    }

    /// Scan any log/record/envelope byte buffer to assert INV-SUB-33 (zero key leakage).
    pub fn appears_in(&self, bytes: &[u8]) -> bool {
        let needle = self.raw.as_bytes();
        !needle.is_empty() && bytes.windows(needle.len()).any(|w| w == needle)
    }
}

impl fmt::Debug for ApiKeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKeySecret([REDACTED])")
    }
}

impl fmt::Display for ApiKeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Dataset-scoped owner decision (`odr_`) gating `ferc.data_api` (OPEN-008).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DataApiApproval {
    pub owner_decision_id: String,
    pub decision_digest: Digest,
    pub world: WorldId,
    pub valid_window: TimeInterval,
    pub approved_datasets: BTreeSet<DataApiDataset>,
    /// Required for Form 552 datasets `0` and `1`: dataset-specific owner-approved `AccessTerms` witness.
    pub form552_terms_witnesses: BTreeMap<DataApiDataset, Digest>,
    pub revoked: bool,
}

impl DataApiApproval {
    pub fn new(
        owner_decision_id: impl Into<String>,
        decision_digest: Digest,
        world: WorldId,
        valid_window: TimeInterval,
        approved_datasets: BTreeSet<DataApiDataset>,
        form552_terms_witnesses: BTreeMap<DataApiDataset, Digest>,
    ) -> Result<Self, DataApiError> {
        let owner_decision_id = owner_decision_id.into();
        if !owner_decision_id.starts_with("odr_") || owner_decision_id.len() <= 4 || owner_decision_id.len() > 128 {
            return Err(DataApiError::Invalid {
                field: "owner_decision_id",
                reason: "owner decision id must begin with `odr_`",
            });
        }
        if !nonzero(decision_digest) {
            return Err(DataApiError::NoProvenanceChain(
                "owner decision digest must be non-zero",
            ));
        }
        if matches!(world, WorldId::Sim { .. }) {
            return Err(DataApiError::WorldMismatch);
        }
        for (&ds, &dig) in &form552_terms_witnesses {
            if !ds.requires_dataset_specific_terms() || !nonzero(dig) {
                return Err(DataApiError::Invalid {
                    field: "form552_terms_witnesses",
                    reason: "Form 552 terms witnesses must bind dataset 0 or 1 with a non-zero digest",
                });
            }
        }
        Ok(Self {
            owner_decision_id,
            decision_digest,
            world,
            valid_window,
            approved_datasets,
            form552_terms_witnesses,
            revoked: false,
        })
    }

    /// Revoke the owner grant immediately; fences all new requests, redirects, and retries.
    pub fn revoke(&mut self) {
        self.revoked = true;
    }

    /// Narrow the owner grant to a subset of datasets; fences excluded datasets immediately.
    pub fn narrow_to(&mut self, datasets: BTreeSet<DataApiDataset>) {
        self.approved_datasets.retain(|d| datasets.contains(d));
    }
}

/// Key-stripped request descriptor produced ONLY when all owner, world, scope, and terms gates pass.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedDataApiRequest {
    pub dataset: DataApiDataset,
    pub format: DataApiFormat,
    /// Key-stripped URL template recorded in `RawObject` / `HarvestRun` (never carries API key).
    pub recorded_url: String,
    pub auth_header_name: &'static str,
    pub owner_decision_id: String,
    pub decision_digest: Digest,
    pub terms_witness: Option<Digest>,
}

/// Check authorization and build a key-stripped `PlannedDataApiRequest` (or refuse with 342/340/344/305).
///
/// Must be called before every initial request, redirect, and retry so revocations and
/// grant narrowings fence work immediately.
pub fn plan_request(
    dataset: DataApiDataset,
    format: DataApiFormat,
    world: &WorldId,
    now: Instant,
    approval: Option<&DataApiApproval>,
    key: Option<&ApiKeySecret>,
    robots_allowed: bool,
) -> Result<PlannedDataApiRequest, DataApiError> {
    if matches!(world, WorldId::Sim { .. }) {
        return Err(DataApiError::WorldMismatch);
    }
    if !robots_allowed {
        return Err(DataApiError::RobotsDisallowed);
    }
    let Some(grant) = approval else {
        return Err(DataApiError::AccessControlPresent {
            dataset,
            repairs: ranked_repairs(dataset),
            reason: "OPEN-DATA-KEY default is keyless; owner odr_ decision and API key required",
        });
    };
    if grant.revoked {
        return Err(DataApiError::AccessControlPresent {
            dataset,
            repairs: ranked_repairs(dataset),
            reason: "owner OPEN-DATA-KEY decision has been revoked",
        });
    }
    if !grant.owner_decision_id.starts_with("odr_")
        || grant.owner_decision_id.len() <= 4
        || bounded(&grant.owner_decision_id, "owner_decision_id").is_err()
        || !nonzero(grant.decision_digest)
    {
        return Err(DataApiError::Invalid {
            field: "owner_decision_id",
            reason: "owner decision grant requires valid odr_* id and non-zero decision_digest",
        });
    }
    if &grant.world != world {
        return Err(DataApiError::WorldMismatch);
    }
    if key.is_none() {
        return Err(DataApiError::AccessControlPresent {
            dataset,
            repairs: ranked_repairs(dataset),
            reason: "harvester keyring holds no API key for data.ferc.gov",
        });
    }
    if !grant.valid_window.contains(now) {
        return Err(DataApiError::GrantConditionsExceeded {
            dataset,
            reason: "request timestamp is outside owner decision validity interval",
        });
    }
    if !grant.approved_datasets.contains(&dataset) {
        if dataset.requires_dataset_specific_terms()
            && grant.approved_datasets.is_empty()
            && grant.form552_terms_witnesses.contains_key(&dataset)
        {
            return Err(DataApiError::AccessControlPresent {
                dataset,
                repairs: ranked_repairs(dataset),
                reason: "Form 552 terms alone do not authorize a keyed pull without dataset-scoped key approval",
            });
        }
        return Err(DataApiError::GrantConditionsExceeded {
            dataset,
            reason: "dataset is outside the owner decision's approved dataset scope",
        });
    }
    let terms_witness = if dataset.requires_dataset_specific_terms() {
        let Some(&witness) = grant.form552_terms_witnesses.get(&dataset) else {
            return Err(DataApiError::TermsUnresolved {
                dataset,
                reason: "Form 552 requires dataset-specific owner-approved AccessTerms in addition to key approval",
            });
        };
        if !nonzero(witness) {
            return Err(DataApiError::TermsUnresolved {
                dataset,
                reason: "Form 552 AccessTerms witness digest must be non-zero",
            });
        }
        Some(witness)
    } else {
        None
    };

    let recorded_url = format!(
        "{DATA_API_BASE_URL}/{}/details?format={}",
        dataset.id(),
        format.as_query_str()
    );
    Ok(PlannedDataApiRequest {
        dataset,
        format,
        recorded_url,
        auth_header_name: DATA_API_KEY_HEADER,
        owner_decision_id: grant.owner_decision_id.clone(),
        decision_digest: grant.decision_digest,
        terms_witness,
    })
}

/// Classify an HTTP response status/body from `api.data.ferc.gov` (maps captured 403 `API_KEY_MISSING` to 342).
pub fn classify_http_status(
    dataset: DataApiDataset,
    status: u16,
    body: &[u8],
) -> Result<(), DataApiError> {
    if status == 200 {
        return Ok(());
    }
    if status == 401 || status == 403 {
        let text = std::str::from_utf8(body).unwrap_or("");
        let reason = if text.contains("API_KEY_MISSING") {
            "HTTP 403 API_KEY_MISSING returned by api.data.ferc.gov"
        } else {
            "HTTP 401/403 access control challenge returned by api.data.ferc.gov"
        };
        return Err(DataApiError::AccessControlPresent {
            dataset,
            repairs: ranked_repairs(dataset),
            reason,
        });
    }
    if status == 429 {
        return Err(DataApiError::HostBudgetExceeded);
    }
    Err(DataApiError::Invalid {
        field: "http_status",
        reason: "unexpected non-200 HTTP response from data.ferc.gov",
    })
}

/// B7 FINAL D-11 guard: a fresh dataset-45 pull may NEVER substitute for B3's archived `KA-RB-05` oracle.
pub fn forbid_dataset45_as_karb05_oracle(dataset: DataApiDataset) -> Result<(), DataApiError> {
    if dataset == DataApiDataset::Form6Page700 {
        return Err(DataApiError::OracleSubstituted);
    }
    Err(DataApiError::Invalid {
        field: "dataset",
        reason: "data.ferc.gov pulls are never KA-RB-05 historical oracles",
    })
}

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn req_str(obj: &Value, key: &'static str) -> Result<String, DataApiError> {
    let s = obj
        .get(key)
        .and_then(Value::as_str)
        .ok_or(DataApiError::Invalid {
            field: key,
            reason: "missing required string field",
        })?;
    if s.trim().is_empty() || bounded(s, key).is_err() {
        return Err(DataApiError::Invalid {
            field: key,
            reason: "field must be bounded non-blank text",
        });
    }
    Ok(s.to_owned())
}

fn req_token(obj: &Value, key: &'static str) -> Result<String, DataApiError> {
    match obj.get(key) {
        Some(Value::String(s)) | Some(Value::Number(s)) => {
            if s.trim().is_empty() || bounded(s, key).is_err() {
                return Err(DataApiError::Invalid {
                    field: key,
                    reason: "token must be bounded non-blank text",
                });
            }
            Ok(s.clone())
        }
        _ => Err(DataApiError::Invalid {
            field: key,
            reason: "missing required numeric/string token",
        }),
    }
}

fn req_bool(obj: &Value, key: &'static str) -> Result<bool, DataApiError> {
    match obj.get(key) {
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(DataApiError::Invalid {
            field: key,
            reason: "missing required boolean field",
        }),
    }
}

fn req_str_list(obj: &Value, key: &'static str) -> Result<Vec<String>, DataApiError> {
    let Some(Value::Array(arr)) = obj.get(key) else {
        return Err(DataApiError::Invalid {
            field: key,
            reason: "missing required string array",
        });
    };
    if arr.len() > 1_024 {
        return Err(DataApiError::Invalid {
            field: key,
            reason: "string array exceeds 1024-entry bound",
        });
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(s) = item.as_str() else {
            return Err(DataApiError::Invalid {
                field: key,
                reason: "array elements must be strings",
            });
        };
        if s.trim().is_empty() || bounded(s, key).is_err() {
            return Err(DataApiError::Invalid {
                field: key,
                reason: "array element must be bounded non-blank text",
            });
        }
        out.push(s.to_owned());
    }
    out.sort();
    Ok(out)
}

/// Complete typed Form 549B Index of Customers row (dataset 34).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Form549bRow {
    pub cid: String,
    pub shipper: String,
    pub rate_schedule: String,
    pub contract_number: String,
    pub effective_date: String,
    pub expiration_date: String,
    pub mdq: String,
    pub msq: String,
    pub receipt_points: Vec<String>,
    pub delivery_points: Vec<String>,
    pub negotiated_rate: bool,
    pub agent_or_asset_manager: Option<String>,
    pub affiliate: bool,
    pub reporting_period: String,
    pub vintage: String,
    pub locator: String,
}

impl Form549bRow {
    pub fn canonical_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.data_api.549b_row.v1\0");
        for s in [
            &self.cid,
            &self.shipper,
            &self.rate_schedule,
            &self.contract_number,
            &self.effective_date,
            &self.expiration_date,
            &self.mdq,
            &self.msq,
        ] {
            put_str(&mut h, s);
        }
        h.update(&(self.receipt_points.len() as u64).to_le_bytes());
        for p in &self.receipt_points {
            put_str(&mut h, p);
        }
        h.update(&(self.delivery_points.len() as u64).to_le_bytes());
        for p in &self.delivery_points {
            put_str(&mut h, p);
        }
        h.update(&[u8::from(self.negotiated_rate), u8::from(self.affiliate)]);
        match &self.agent_or_asset_manager {
            Some(a) => {
                h.update(&[1]);
                put_str(&mut h, a);
            }
            None => {
                h.update(&[0]);
            }
        }
        put_str(&mut h, &self.reporting_period);
        put_str(&mut h, &self.vintage);
        put_str(&mut h, &self.locator);
        h.finalize()
    }
}

/// Typed Form 552 annual purchase/sales or index-reporting row (datasets 0 and 1).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Form552Row {
    pub dataset: DataApiDataset,
    pub cid: String,
    pub respondent_name: String,
    pub reporting_year: i32,
    pub fact_kind: String,
    pub quantity_token: String,
    pub unit: String,
    pub vintage: String,
    pub locator: String,
}

impl Form552Row {
    pub fn canonical_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.harvest.data_api.552_row.v1\0");
        h.update(&self.dataset.id().to_le_bytes());
        put_str(&mut h, &self.cid);
        put_str(&mut h, &self.respondent_name);
        h.update(&self.reporting_year.to_le_bytes());
        put_str(&mut h, &self.fact_kind);
        put_str(&mut h, &self.quantity_token);
        put_str(&mut h, &self.unit);
        put_str(&mut h, &self.vintage);
        put_str(&mut h, &self.locator);
        h.finalize()
    }
}

/// Order-invariant parsed dataset replay result (replays offline with zero key).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedDatasetSet<T> {
    pub dataset: DataApiDataset,
    pub raw_sha256: SourceSha256,
    pub rows: Vec<T>,
    pub set_digest: Digest,
}

fn verify_raw_bytes(
    raw: &[u8],
    expected_sha256: Option<SourceSha256>,
) -> Result<SourceSha256, DataApiError> {
    if raw.is_empty() || raw.len() > MAX_API_RESPONSE_BYTES {
        return Err(DataApiError::Invalid {
            field: "raw_bytes",
            reason: "response bytes must be non-empty and within size limit",
        });
    }
    let observed = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(raw)).to_hex())
        .map_err(|_| DataApiError::NoProvenanceChain("computed response sha256 invalid"))?;
    if let Some(exp) = expected_sha256 {
        if exp != observed {
            return Err(DataApiError::NoProvenanceChain(
                "frozen response bytes disagree with pinned SHA-256",
            ));
        }
    }
    Ok(observed)
}

/// Deterministically parse frozen Form 549B JSON bytes offline (no API key, no network).
/// Reordering input rows yields an identical sorted `rows` set and `set_digest`.
pub fn parse_549b_json(
    raw: &[u8],
    expected_sha256: Option<SourceSha256>,
) -> Result<ParsedDatasetSet<Form549bRow>, DataApiError> {
    let raw_sha256 = verify_raw_bytes(raw, expected_sha256)?;
    let root = parse_json(raw).map_err(|_| DataApiError::Invalid {
        field: "json",
        reason: "malformed Form 549B JSON response",
    })?;
    let Some(Value::Array(items)) = root.get("rows") else {
        return Err(DataApiError::Invalid {
            field: "rows",
            reason: "Form 549B response requires `rows` array",
        });
    };
    if items.len() > MAX_API_ROWS {
        return Err(DataApiError::Invalid {
            field: "rows",
            reason: "Form 549B row count exceeds bound",
        });
    }
    let mut by_digest = BTreeMap::new();
    for item in items {
        if !matches!(item, Value::Object(_)) {
            return Err(DataApiError::Invalid {
                field: "rows",
                reason: "Form 549B row entry must be a JSON object",
            });
        }
        let agent = match item.get("agent_or_asset_manager") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.trim().is_empty() => None,
            Some(Value::String(s)) => {
                bounded(s, "agent_or_asset_manager").map_err(|_| DataApiError::Invalid {
                    field: "agent_or_asset_manager",
                    reason: "invalid agent string",
                })?;
                Some(s.clone())
            }
            Some(_) => {
                return Err(DataApiError::Invalid {
                    field: "agent_or_asset_manager",
                    reason: "agent_or_asset_manager must be string or null",
                });
            }
        };
        let row = Form549bRow {
            cid: req_str(item, "cid")?,
            shipper: req_str(item, "shipper")?,
            rate_schedule: req_str(item, "rate_schedule")?,
            contract_number: req_str(item, "contract_number")?,
            effective_date: req_str(item, "effective_date")?,
            expiration_date: req_str(item, "expiration_date")?,
            mdq: req_token(item, "mdq")?,
            msq: req_token(item, "msq")?,
            receipt_points: req_str_list(item, "receipt_points")?,
            delivery_points: req_str_list(item, "delivery_points")?,
            negotiated_rate: req_bool(item, "negotiated_rate")?,
            agent_or_asset_manager: agent,
            affiliate: req_bool(item, "affiliate")?,
            reporting_period: req_str(item, "reporting_period")?,
            vintage: req_str(item, "vintage")?,
            locator: req_str(item, "locator")?,
        };
        by_digest.insert(row.canonical_digest(), row);
    }
    let mut h = Hasher::new();
    h.update(b"fpline.harvest.data_api.549b_set.v1\0");
    h.update(&(by_digest.len() as u64).to_le_bytes());
    let mut rows = Vec::with_capacity(by_digest.len());
    for (dig, row) in by_digest {
        h.update(dig.as_bytes());
        rows.push(row);
    }
    Ok(ParsedDatasetSet {
        dataset: DataApiDataset::Form549bIndexOfCustomers,
        raw_sha256,
        rows,
        set_digest: h.finalize(),
    })
}

/// Deterministically parse frozen Form 552 JSON bytes (dataset 0 or 1) offline without any key.
pub fn parse_552_json(
    dataset: DataApiDataset,
    raw: &[u8],
    expected_sha256: Option<SourceSha256>,
) -> Result<ParsedDatasetSet<Form552Row>, DataApiError> {
    if !dataset.requires_dataset_specific_terms() {
        return Err(DataApiError::Invalid {
            field: "dataset",
            reason: "parse_552_json accepts only Form 552 datasets 0 or 1",
        });
    }
    let raw_sha256 = verify_raw_bytes(raw, expected_sha256)?;
    let root = parse_json(raw).map_err(|_| DataApiError::Invalid {
        field: "json",
        reason: "malformed Form 552 JSON response",
    })?;
    let Some(Value::Array(items)) = root.get("rows") else {
        return Err(DataApiError::Invalid {
            field: "rows",
            reason: "Form 552 response requires `rows` array",
        });
    };
    if items.len() > MAX_API_ROWS {
        return Err(DataApiError::Invalid {
            field: "rows",
            reason: "Form 552 row count exceeds bound",
        });
    }
    let mut by_digest = BTreeMap::new();
    for item in items {
        if !matches!(item, Value::Object(_)) {
            return Err(DataApiError::Invalid {
                field: "rows",
                reason: "Form 552 row entry must be a JSON object",
            });
        }
        let year_str = req_token(item, "reporting_year")?;
        let reporting_year: i32 = year_str.parse().map_err(|_| DataApiError::Invalid {
            field: "reporting_year",
            reason: "reporting_year must be an integer year",
        })?;
        if !(2008..=2100).contains(&reporting_year) {
            return Err(DataApiError::Invalid {
                field: "reporting_year",
                reason: "Form 552 reporting_year out of valid range",
            });
        }
        let row = Form552Row {
            dataset,
            cid: req_str(item, "cid")?,
            respondent_name: req_str(item, "respondent_name")?,
            reporting_year,
            fact_kind: req_str(item, "fact_kind")?,
            quantity_token: req_token(item, "quantity")?,
            unit: req_str(item, "unit")?,
            vintage: req_str(item, "vintage")?,
            locator: req_str(item, "locator")?,
        };
        by_digest.insert(row.canonical_digest(), row);
    }
    let mut h = Hasher::new();
    h.update(b"fpline.harvest.data_api.552_set.v1\0");
    h.update(&dataset.id().to_le_bytes());
    h.update(&(by_digest.len() as u64).to_le_bytes());
    let mut rows = Vec::with_capacity(by_digest.len());
    for (dig, row) in by_digest {
        h.update(dig.as_bytes());
        rows.push(row);
    }
    Ok(ParsedDatasetSet {
        dataset,
        raw_sha256,
        rows,
        set_digest: h.finalize(),
    })
}
