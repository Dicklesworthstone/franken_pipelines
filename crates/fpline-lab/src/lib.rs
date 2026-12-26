//! Deterministic `LabRuntime` protocol harness, fault recipes, and 12-oracle evidence
//! verification (`BD-029`, Layer `T`, confined to `asupersync` 0.7.0 at FD-AS-00's git revision, with
//! `full-runtime` and `native-runtime`; BD-950).
//!
//! Separate from the Cx-free integer-tick discrete-event episode clock (`§39.9`).
//! See `crates/fpline-lab/CONTRACT.md` for invariants, oracle pinning, and the honest
//! `lab_test!` declarative macro note (deferring attribute `#[lab_test]` proc-macro under
//! the 75-crate budget map and `FD-AS-00` `features = []` rules).
#![forbid(unsafe_code)]

#[path = "main.rs"]
pub mod e2e;
pub mod faults;
pub mod oracles;
pub mod profile;
pub mod runner;
pub mod testlog_emit;
pub mod trace;

pub use faults::{
    DiskFaultMode, FaultClass, FaultDurableFs, FaultRecipe, ProtocolBoundary,
    reference_fault_library_digest,
};
pub use oracles::{
    ASUPERSYNC_PINNED_VERSION, OracleEvidenceError, OracleObservation, PINNED_RUNTIME_FED_ORACLES,
    RUNTIME_FED_ORACLE_COUNT, extract_runtime_fed_observations, verify_pinned_oracle_registry,
};
pub use profile::{
    CI_SEED_COUNT, CI_SEED_END_INCLUSIVE, CI_SEED_START, CaseIdentity, ChaosProfile, LabProfile,
    LabSuiteKind, NIGHTLY_DPOR_CASES,
};
pub use runner::{
    BasicScheduleKind, CaseEvidence, CaseFailureReason, CaseVerdict, DporSummary, MatrixSummary,
    PropagatedRefusal, REF_PROTOCOL_ID, RunOptions, format_elapsed_ms, run_basic_schedule,
    run_ci_matrix, run_dpor_exploration, run_racy_pinned_schedule, run_reference_protocol,
    run_virtual_time_events,
};
pub use testlog_emit::{
    SeedTag, TestlogStep, build_verified_record, compute_inputs_digest, encode_log_with_digest,
    record_from_case,
};
pub use trace::{
    AuthorityEvent, LabTrace, ReplayMismatchError, TRACE_FORMAT_HEADER, TraceDecodeError,
    TraceDivergence, verify_replay,
};

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use std::collections::BTreeSet;

/// Metadata row registered by a [`lab_test!`] protocol suite declaration (`BD-029`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LabTestEntry {
    pub id: &'static str,
    pub suite: LabSuiteKind,
    pub protocol_id: &'static str,
    pub build_profile: &'static str,
    pub boundaries: &'static [ProtocolBoundary],
    pub ci_seed_count: usize,
    pub nightly_dpor_cases: usize,
}

/// Validated registry of declared `lab_test!` entries for a protocol suite.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabTestManifest {
    entries: Vec<LabTestEntry>,
}

impl LabTestManifest {
    /// Validate and construct a canonical manifest (rejects empty manifest, empty IDs,
    /// duplicate test IDs, zero boundaries, or non-canonical CI/nightly counts).
    pub fn new(entries: Vec<LabTestEntry>) -> Result<Self, String> {
        if entries.is_empty() {
            return Err("lab test manifest must declare at least one entry".to_owned());
        }
        let mut seen = BTreeSet::new();
        for e in &entries {
            if e.id.trim().is_empty()
                || e.protocol_id.trim().is_empty()
                || e.build_profile.trim().is_empty()
            {
                return Err(
                    "lab test entry id, protocol_id, and build_profile must be non-empty"
                        .to_owned(),
                );
            }
            if !seen.insert(e.id) {
                return Err(format!("duplicate lab test entry id '{}'", e.id));
            }
            if e.boundaries.is_empty() {
                return Err(format!("lab test '{}' must declare >= 1 boundary", e.id));
            }
            let mut seen_b = BTreeSet::new();
            for &b in e.boundaries {
                if !seen_b.insert(b) {
                    return Err(format!(
                        "lab test '{}' declares duplicate boundary '{}'",
                        e.id,
                        b.as_str()
                    ));
                }
            }
            if e.ci_seed_count != CI_SEED_COUNT {
                return Err(format!(
                    "lab test '{}' ci_seed_count must equal {CI_SEED_COUNT}, got {}",
                    e.id, e.ci_seed_count
                ));
            }
            if e.nightly_dpor_cases != NIGHTLY_DPOR_CASES {
                return Err(format!(
                    "lab test '{}' nightly_dpor_cases must equal {NIGHTLY_DPOR_CASES}, got {}",
                    e.id, e.nightly_dpor_cases
                ));
            }
        }
        Ok(Self { entries })
    }

    /// Borrow registered entries in declaration order.
    #[must_use]
    pub fn entries(&self) -> &[LabTestEntry] {
        &self.entries
    }

    /// Canonical BLAKE3 digest over the manifest entries sorted by `id`.
    #[must_use]
    pub fn digest(&self) -> Digest {
        let mut sorted = self.entries.clone();
        sorted.sort_by_key(|e| e.id);
        let mut h = Hasher::new();
        h.update(b"fpline.lab.manifest.v1\0");
        h.update(&(sorted.len() as u64).to_le_bytes());
        for e in sorted {
            for s in [e.id, e.suite.as_str(), e.protocol_id, e.build_profile] {
                h.update(&(s.len() as u64).to_le_bytes());
                h.update(s.as_bytes());
            }
            h.update(&(e.boundaries.len() as u64).to_le_bytes());
            for b in e.boundaries {
                h.update(b.as_str().as_bytes());
                h.update(&[0]);
            }
            h.update(&(e.ci_seed_count as u64).to_le_bytes());
            h.update(&(e.nightly_dpor_cases as u64).to_le_bytes());
        }
        h.finalize()
    }
}

/// Declarative `lab_test!` macro registering a [`LabTestEntry`] constant and generating a
/// standard `#[test]` function bound to the pinned `BD-029` CI (`1_000`) and nightly
/// (`10_000`) profiles.
///
/// See `crates/fpline-lab/CONTRACT.md` `## Known gaps` for why the attribute proc-macro
/// spelling `#[lab_test]` is deferred under `check_budgets` (`== 75` crates) and
/// `FD-AS-00` (`features = []`).
#[macro_export]
macro_rules! lab_test {
    (
        $vis:vis const $manifest_const:ident;
        suite: $suite:expr,
        protocol: $protocol:expr,
        boundaries: [$($boundary:expr),+ $(,)?],
        fn $name:ident() $body:block
    ) => {
        $vis const $manifest_const: $crate::LabTestEntry = $crate::LabTestEntry {
            id: ::core::stringify!($name),
            suite: $suite,
            protocol_id: $protocol,
            build_profile: "lab-only",
            boundaries: &[$($boundary),+],
            ci_seed_count: $crate::CI_SEED_COUNT,
            nightly_dpor_cases: $crate::NIGHTLY_DPOR_CASES,
        };

        #[test]
        fn $name() {
            $crate::LabTestManifest::new(::std::vec![$manifest_const])
                .expect("valid lab_test! manifest");
            $body
        }
    };
}
