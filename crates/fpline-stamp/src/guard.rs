//! `§28.10` three-prerequisite assurance status guard (`C-31` split) and dynamic
//! hard-false flag vector loaded from `registries/flags.toml` (`GATE-FILE-04`).
//!
//! No protected flag identifier appears literally in this crate.

use crate::StampError;
use std::collections::BTreeSet;
use std::sync::OnceLock;

const EMBEDDED_FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");

/// Load all ten canonical D-02 hard-false flag names dynamically from `registries/flags.toml`.
#[must_use]
pub fn hard_false_flag_names() -> &'static [String] {
    static FLAGS: OnceLock<Vec<String>> = OnceLock::new();
    FLAGS.get_or_init(|| {
        let mut names = BTreeSet::new();
        for line in EMBEDDED_FLAGS_TOML.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("name = \"")
                && let Some(name) = rest.strip_suffix('"')
                && !name.is_empty()
            {
                names.insert(name.to_owned());
            }
        }
        assert_eq!(names.len(), 10, "registries/flags.toml must declare exactly 10 D-02 flags");
        names.into_iter().collect()
    })
}

/// Load all retired D-02 flag alias names dynamically from `registries/flags.toml`.
fn retired_flag_aliases() -> &'static [String] {
    static ALIASES: OnceLock<Vec<String>> = OnceLock::new();
    ALIASES.get_or_init(|| {
        let mut names = BTreeSet::new();
        for line in EMBEDDED_FLAGS_TOML.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("alias = \"")
                && let Some(name) = rest.strip_suffix('"')
                && !name.is_empty()
            {
                names.insert(name.to_owned());
            }
        }
        names.into_iter().collect()
    })
}

/// Zero-sized un-settable hard-false witness (`§6.5`). Has NO constructor taking `bool`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HardFalse;

impl HardFalse {
    #[must_use]
    pub const fn value(self) -> bool {
        false
    }
}

/// Immutable ten-entry hard-false flag block carried by every rendered `Draft`.
/// No setter exists in any build profile or world.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DraftFlags {
    _marker: HardFalse,
}

impl DraftFlags {
    #[must_use]
    pub const fn new() -> Self {
        Self { _marker: HardFalse }
    }

    /// Return all ten `(flag_name, HardFalse)` pairs in canonical sorted order.
    #[must_use]
    pub fn entries(&self) -> Vec<(&'static str, HardFalse)> {
        hard_false_flag_names()
            .iter()
            .map(|n| (n.as_str(), HardFalse))
            .collect()
    }

    /// Guard (`G-FILE-1`): any caller request to assert or raise a D-02 flag or retired alias refuses `307`.
    pub fn refuse_flag_assertion(requested_name: &str) -> Result<(), StampError> {
        let norm = requested_name.trim().to_ascii_lowercase().replace('-', "_");
        if hard_false_flag_names().iter().any(|f| f == &norm)
            || retired_flag_aliases().iter().any(|a| a == &norm)
        {
            return Err(StampError::FlagAssertion {
                detail: format!("attempted assertion of hard-false flag `{norm}`"),
                guidance: "Remove the flag assertion; hard-false flags are permanently false on all drafts.".to_owned(),
            });
        }
        Ok(())
    }
}

/// Status of one cited prerequisite `gtr_*` gate record (`§28.10`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum GateRecordState {
    Pass,
    Fail,
    Pending,
    OracleBlocked,
}

impl GateRecordState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Pending => "pending",
            Self::OracleBlocked => "oracle-blocked",
        }
    }
}

/// Cited prerequisite gate record input (never a draft boolean flag!).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateRecordCitation {
    pub gate_id: String,
    pub record_id: Option<String>,
    pub state: GateRecordState,
}

impl GateRecordCitation {
    pub fn pending(gate_id: impl Into<String>) -> Self {
        Self {
            gate_id: gate_id.into(),
            record_id: None,
            state: GateRecordState::Pending,
        }
    }

    pub fn cited(
        gate_id: impl Into<String>,
        record_id: impl Into<String>,
        state: GateRecordState,
    ) -> Result<Self, StampError> {
        let rid = record_id.into();
        if !rid.starts_with("gtr_") || rid.len() <= 4 {
            return Err(StampError::InvalidInput("gate citation record_id must carry `gtr_` prefix"));
        }
        Ok(Self {
            gate_id: gate_id.into(),
            record_id: Some(rid),
            state,
        })
    }
}

/// Evaluated `§28.10` assurance disposition for CosShadow-based Page 700 figures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssuranceDisposition {
    ScreenOnly,
    Assured,
}

impl AssuranceDisposition {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ScreenOnly => "screen-only",
            Self::Assured => "assured",
        }
    }
}

/// Evaluated triple `(KA-FILE-01, row oracle, GATE-TRF-01)` and resulting disposition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssuranceGuard {
    pub ka_file_01: GateRecordCitation,
    pub row_oracle: GateRecordCitation,
    pub gate_trf_01: GateRecordCitation,
    pub disposition: AssuranceDisposition,
}

impl AssuranceGuard {
    /// Default M0 guard: all three prerequisites are unpassed (`pending`), so `screen-only`.
    #[must_use]
    pub fn m0_default() -> Self {
        Self::evaluate(
            GateRecordCitation::pending("KA-FILE-01"),
            GateRecordCitation::pending("KA-RB-05"),
            GateRecordCitation::pending("GATE-TRF-01"),
        )
    }

    /// Evaluate the `§28.10` guard from the three cited `gtr_*` records.
    ///
    /// Returns [`AssuranceDisposition::Assured`] **only** when all three records are `PASS`
    /// with explicit `gtr_` ids (including enforcing that a failed `KA-FILE-01` renderer
    /// after a passing row oracle stays `screen-only`, per `P7 C-31`).
    #[must_use]
    pub fn evaluate(
        ka_file_01: GateRecordCitation,
        row_oracle: GateRecordCitation,
        gate_trf_01: GateRecordCitation,
    ) -> Self {
        let id_ok = |c: &GateRecordCitation| {
            c.state == GateRecordState::Pass
                && c.record_id
                    .as_deref()
                    .is_some_and(|r| r.starts_with("gtr_") && r.len() > 4)
        };
        let all_pass = ka_file_01.gate_id == "KA-FILE-01"
            && gate_trf_01.gate_id == "GATE-TRF-01"
            && !row_oracle.gate_id.trim().is_empty()
            && id_ok(&ka_file_01)
            && id_ok(&row_oracle)
            && id_ok(&gate_trf_01);
        let disposition = if all_pass {
            AssuranceDisposition::Assured
        } else {
            AssuranceDisposition::ScreenOnly
        };
        Self {
            ka_file_01,
            row_oracle,
            gate_trf_01,
            disposition,
        }
    }
}
