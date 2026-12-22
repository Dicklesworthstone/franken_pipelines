//! Source admission over pinned catalogue rows and explicitly admitted policy.
//!
//! This crate performs no network request, credential authentication, durable
//! admission or authority act. Its positive decisions are necessary checks for
//! the governed requester, which must revalidate immediately before dispatch
//! and admission. Constructors verify structure and supplied bytes, not their
//! publisher, a reviewer's appointment or a rights holder's signature.
#![forbid(unsafe_code)]

mod admission;
pub mod archive;
pub mod archive_monitor;
mod catalog;
pub mod cer;
pub mod data_api;
pub mod ebb_html;
pub mod ebb_ioc;
pub mod ecollection;
pub mod eia;
pub mod governor;
pub mod http_frame;
pub mod plan_codec;
pub mod pudl;
pub mod vintage;
mod error;
mod identity;
mod link_plan;
mod model;
pub mod plan;
mod policy;
pub mod response;
pub mod robots;
mod url;

pub use admission::{AdmissionData, AdmissionView, CheckedPermission, HistoricalAdmissionView, SourceAdmission};
pub use catalog::{BoundSource, DryRunCheckResult, DryRunLinkCheckResult, DryRunLinkEntry, SourceCatalog};
pub use error::{HarvestError, SourceRefusal};
pub use link_plan::{
    LinkAlert, LinkAlertReason, LinkCheckEntry, LinkCheckObservation, LinkCheckOutcome, LinkCheckPlan,
    LinkCheckPlanView, LinkCheckResult, LinkDisposition,
};
pub use model::*;
pub use plan::{ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec, PlannedDispatch};
pub use policy::{PolicyDocuments, SourcePolicy};

pub const MAX_CATALOG_SOURCES: usize = 2_048;
pub const MAX_OPERATION_INPUTS: usize = 128;
pub const MAX_POLICY_ROWS: usize = 4_096;
pub const MAX_PERMISSION_ROWS_PER_SOURCE: usize = 64;
pub const MAX_POLICY_BYTES: usize = 4 * 1_024 * 1_024;
pub const MAX_ROBOTS_BYTES: usize = 512 * 1_024;
pub const MAX_ROBOTS_RULES: usize = 2_048;
pub const TERMS_REVIEW_SECONDS: i64 = 90 * 86_400;

fn nonzero(value: fpline_core::Digest) -> bool {
    value.as_bytes().iter().any(|byte| *byte != 0)
}

fn bounded(value: &str, field: &'static str) -> Result<(), HarvestError> {
    if value.is_empty() || value.len() > 1_024 || value.chars().any(char::is_control) {
        Err(HarvestError::invalid(field, "expected bounded nonempty text without controls"))
    } else {
        Ok(())
    }
}
