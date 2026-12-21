//! Runtime-fed oracle pinning and strict extraction (`R2 §1.5`, `BD-029`).
//!
//! Only the 12 oracles actually fed by `asupersync =0.7.0`'s `LabRuntime` count as
//! valid oracle evidence. Any missing observation fails closed with `oracle_missing`.

use asupersync::lab::oracle::OracleReport;
use asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES;
use std::collections::BTreeSet;

/// Pinned `asupersync` crate version matching `franken-stack.lock` (`FD-AS-00`).
pub const ASUPERSYNC_PINNED_VERSION: &str = "0.7.0";

/// Exact count of runtime-fed `asupersync` lab oracles (`R2 §1.5`).
pub const RUNTIME_FED_ORACLE_COUNT: usize = 12;

/// Canonical pinned list of the 12 runtime-fed `asupersync =0.7.0` lab oracles.
pub const PINNED_RUNTIME_FED_ORACLES: [&str; RUNTIME_FED_ORACLE_COUNT] = [
    "task_leak",
    "obligation_leak",
    "quiescence",
    "loser_drain",
    "finalizer",
    "region_tree",
    "deadline_monotone",
    "cancellation_protocol",
    "cancel_correctness",
    "down_order",
    "supervision",
    "reply_linearity",
];

/// Single oracle observation extracted strictly from `LabRunReport::oracle_report`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleObservation {
    pub name: String,
    pub passed: bool,
    pub violation: Option<String>,
    pub entities_tracked: usize,
    pub events_recorded: usize,
}

/// Extraction walks the pinned order. Repeated names cannot stand in for a
/// missing observation even if there are twelve successful entries.
pub(crate) fn all_observed_and_passed(rows: &[OracleObservation]) -> bool {
    rows.len() == RUNTIME_FED_ORACLE_COUNT
        && rows.iter().zip(PINNED_RUNTIME_FED_ORACLES).all(|(row, name)| {
            row.name == name && row.passed && row.violation.is_none()
        })
}

/// Errors produced when validating or extracting runtime-fed oracle evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OracleEvidenceError {
    /// Upstream `asupersync` runtime-fed oracle registry drifted from the pinned 12 names.
    PinnedListDrift {
        expected: Vec<String>,
        actual: Vec<String>,
    },
    /// One or more of the 12 required runtime-fed oracles were missing from the run report.
    OracleMissing { missing: Vec<String> },
}

impl std::fmt::Display for OracleEvidenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PinnedListDrift { expected, actual } => write!(
                f,
                "asupersync runtime-fed oracle drift: expected {expected:?}, got {actual:?}"
            ),
            Self::OracleMissing { missing } => {
                write!(f, "oracle_missing: {}", missing.join(","))
            }
        }
    }
}

/// Verify that `asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES`
/// matches the exact 12 pinned runtime-fed oracle names for `asupersync =0.7.0`.
pub fn verify_pinned_oracle_registry() -> Result<(), OracleEvidenceError> {
    let expected: BTreeSet<&str> = PINNED_RUNTIME_FED_ORACLES.iter().copied().collect();
    let actual: BTreeSet<&str> = LAB_RUNTIME_FED_ORACLE_NAMES.iter().copied().collect();
    if expected != actual || LAB_RUNTIME_FED_ORACLE_NAMES.len() != RUNTIME_FED_ORACLE_COUNT {
        return Err(OracleEvidenceError::PinnedListDrift {
            expected: PINNED_RUNTIME_FED_ORACLES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            actual: LAB_RUNTIME_FED_ORACLE_NAMES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
        });
    }
    Ok(())
}

/// Extract observations for ONLY the 12 runtime-fed oracles from a live `LabRuntime` report.
///
/// If `report` is `None` (disconnected oracle feed) or omits any of the 12 pinned names,
/// returns `Err(OracleEvidenceError::OracleMissing { .. })` so no case can pass vacuously.
pub fn extract_runtime_fed_observations(
    report: Option<&OracleReport>,
) -> Result<Vec<OracleObservation>, OracleEvidenceError> {
    verify_pinned_oracle_registry()?;
    let Some(oracle_report) = report else {
        return Err(OracleEvidenceError::OracleMissing {
            missing: PINNED_RUNTIME_FED_ORACLES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
        });
    };
    let mut out = Vec::with_capacity(RUNTIME_FED_ORACLE_COUNT);
    let mut missing = Vec::new();
    for &name in &PINNED_RUNTIME_FED_ORACLES {
        let mut entries = oracle_report.entries.iter().filter(|e| e.invariant == name);
        if let Some(entry) = entries.next() {
            if entries.next().is_some() {
                return Err(OracleEvidenceError::PinnedListDrift {
                    expected: PINNED_RUNTIME_FED_ORACLES.iter().map(|s| (*s).to_owned()).collect(),
                    actual: oracle_report.entries.iter().map(|e| e.invariant.clone()).collect(),
                });
            }
            out.push(OracleObservation {
                name: name.to_owned(),
                passed: entry.passed,
                violation: entry.violation.clone(),
                entities_tracked: entry.stats.entities_tracked,
                events_recorded: entry.stats.events_recorded,
            });
        } else {
            missing.push(name.to_owned());
        }
    }
    if !missing.is_empty() {
        return Err(OracleEvidenceError::OracleMissing { missing });
    }
    Ok(out)
}
