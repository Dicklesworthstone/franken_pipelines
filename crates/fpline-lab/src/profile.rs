//! Seed profiles, chaos profiles, and deterministic case identities (`BD-029`).

use fpline_core::Digest;
use fpline_core::hash::Hasher;

/// First inclusive seed in the mandatory CI lab matrix (`0..=999`).
pub const CI_SEED_START: u64 = 0;
/// Last inclusive seed in the mandatory CI lab matrix (`0..=999`).
pub const CI_SEED_END_INCLUSIVE: u64 = 999;
/// Exact count of CI seeds (`1_000`).
pub const CI_SEED_COUNT: usize = 1_000;
/// Configured nightly DPOR exploration case count (`10^4`).
pub const NIGHTLY_DPOR_CASES: usize = 10_000;

/// Lab execution profile (`§57.3`, `BD-029`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LabProfile {
    /// Mandatory CI profile: seeds `0..=999` inclusive with no-fault and every applicable boundary fault.
    Ci,
    /// Nightly profile: `10_000` DPOR-guided schedule explorations.
    Nightly,
    /// Bounded DPOR exploration sample (e.g. `100` cases in CI e2e verification).
    DporSample { base_seed: u64, cases: usize },
}

impl LabProfile {
    /// Canonical profile label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ci => "ci",
            Self::Nightly => "nightly",
            Self::DporSample { .. } => "dpor_sample",
        }
    }

    /// Enumerate every deterministic seed covered by the CI matrix (`0..=999`).
    #[must_use]
    pub fn ci_seeds() -> Vec<u64> {
        (CI_SEED_START..=CI_SEED_END_INCLUSIVE).collect()
    }

    /// Configured DPOR case budget for this profile (`0` for fixed-seed CI).
    #[must_use]
    pub const fn dpor_case_count(self) -> usize {
        match self {
            Self::Ci => 0,
            Self::Nightly => NIGHTLY_DPOR_CASES,
            Self::DporSample { cases, .. } => cases,
        }
    }
}

/// Optional `asupersync` chaos intensity attached to a `LabConfig`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChaosProfile {
    /// Zero ambient chaos (exact pinned schedule + explicit fault recipe only).
    #[default]
    Off,
    /// `LabConfig::with_light_chaos()` deterministic chaos keyed by the case seed.
    Light,
    /// `LabConfig::with_heavy_chaos()` deterministic chaos keyed by the case seed.
    Heavy,
}

impl ChaosProfile {
    /// Canonical label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Light => "light",
            Self::Heavy => "heavy",
        }
    }
}

/// Protocol suite family declared by a `lab_test!` manifest (`BD-029`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LabSuiteKind {
    Commit,
    Posting,
    Harvest,
    Episode,
    Effect,
}

impl LabSuiteKind {
    /// Canonical suite name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::Posting => "posting",
            Self::Harvest => "harvest",
            Self::Episode => "episode",
            Self::Effect => "effect",
        }
    }
}

/// Full reproducible identity for one lab execution case (`PO-TRENCH-6`, `BD-029`).
///
/// Repeating a run with an equal `CaseIdentity` (and equal `FaultRecipe` and schedule)
/// MUST produce an identical canonical BLAKE3 `trace_digest`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaseIdentity {
    pub seed: u64,
    pub protocol_id: String,
    pub suite: LabSuiteKind,
    pub build_profile: String,
    pub schedule_id: String,
    pub fault_recipe_id: String,
    pub input_digest: Digest,
    pub state_digest: Digest,
    pub code_digest: Digest,
    pub stack_lock_digest: Digest,
    pub chaos: ChaosProfile,
}

impl CaseIdentity {
    /// Construct a deterministic case identity with length-prefixed framing on hashing.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        seed: u64,
        protocol_id: impl Into<String>,
        suite: LabSuiteKind,
        build_profile: impl Into<String>,
        schedule_id: impl Into<String>,
        fault_recipe_id: impl Into<String>,
        input_digest: Digest,
        state_digest: Digest,
        code_digest: Digest,
        stack_lock_digest: Digest,
        chaos: ChaosProfile,
    ) -> Self {
        Self {
            seed,
            protocol_id: protocol_id.into(),
            suite,
            build_profile: build_profile.into(),
            schedule_id: schedule_id.into(),
            fault_recipe_id: fault_recipe_id.into(),
            input_digest,
            state_digest,
            code_digest,
            stack_lock_digest,
            chaos,
        }
    }

    /// Canonical BLAKE3 digest binding all reproducibility inputs (`PO-TRENCH-6`).
    #[must_use]
    pub fn identity_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.lab.case_identity.v1\0");
        h.update(&self.seed.to_le_bytes());
        for s in [
            self.protocol_id.as_str(),
            self.suite.as_str(),
            self.build_profile.as_str(),
            self.schedule_id.as_str(),
            self.fault_recipe_id.as_str(),
            self.chaos.as_str(),
        ] {
            let b = s.as_bytes();
            h.update(&(b.len() as u64).to_le_bytes());
            h.update(b);
        }
        h.update(self.input_digest.as_bytes());
        h.update(self.state_digest.as_bytes());
        h.update(self.code_digest.as_bytes());
        h.update(self.stack_lock_digest.as_bytes());
        h.finalize()
    }
}
