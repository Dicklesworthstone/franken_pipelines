//! Neutral handoff into FMT-OUTBOX-1. The bridge owns the wire document,
//! its key grammar and its signature. This type has no volume or price leg.
use fpline_core::Digest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsdTransfer {
    pub key: String,
    pub effective_date: String,
    pub locator: String,
    pub workpaper: Digest,
    pub ledger_vintage: Digest,
    pub approval: String,
    pub policy: String,
    pub predecessor: String,
    pub supersedes: Option<String>,
    pub debit: String,
    pub credit: String,
    pub debit_citation: String,
    pub credit_citation: String,
    pub cents: i128,
}
