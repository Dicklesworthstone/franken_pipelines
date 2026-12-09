//! `§28.10` three-prerequisite assurance status guard (`C-31` split) and dynamic
//! hard-false flag vector loaded from `registries/flags.toml` (`GATE-FILE-04`).
//!
//! No protected flag identifier appears literally in this crate.

use crate::StampError;
use fpline_registry::profile::{self, Value};
use std::collections::BTreeSet;
use std::sync::OnceLock;

const EMBEDDED_FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");

struct FlagCatalog {
    canonical: Vec<String>,
    normalized_all: BTreeSet<String>,
}

fn normalize_flag_token(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}'
            ) && c.is_ascii_alphanumeric()
        })
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn flag_catalog() -> &'static FlagCatalog {
    static CATALOG: OnceLock<FlagCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let root = profile::parse(EMBEDDED_FLAGS_TOML)
            .expect("embedded registries/flags.toml must parse cleanly");
        let mut names = BTreeSet::new();
        let mut normalized_all = BTreeSet::new();
        if let Some(Value::Array(rows)) = root.get("flag") {
            for item in rows {
                if let Value::Table(t) = item {
                    if let Some(Value::Str(name)) = t.get("name")
                        && !name.trim().is_empty()
                    {
                        normalized_all.insert(normalize_flag_token(name));
                        names.insert(name.clone());
                    }
                    if let Some(Value::Array(aliases)) = t.get("retired_aliases") {
                        for a in aliases {
                            if let Value::Str(alias) = a
                                && !alias.trim().is_empty()
                            {
                                normalized_all.insert(normalize_flag_token(alias));
                            }
                        }
                    }
                }
            }
        }
        if let Some(Value::Array(rows)) = root.get("retired_flag") {
            for item in rows {
                if let Value::Table(t) = item
                    && let Some(Value::Str(alias)) = t.get("alias")
                    && !alias.trim().is_empty()
                {
                    normalized_all.insert(normalize_flag_token(alias));
                }
            }
        }
        assert_eq!(
            names.len(),
            10,
            "registries/flags.toml must declare exactly 10 D-02 flags"
        );
        FlagCatalog {
            canonical: names.into_iter().collect(),
            normalized_all,
        }
    })
}

/// Validate a canonical prefixed ASCII token (`gtr_`, `fsp_`, `dsa_`) with no whitespace or controls.
#[must_use]
pub(crate) fn is_valid_prefixed_id(s: &str, prefix: &str) -> bool {
    s.strip_prefix(prefix).is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 252
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            && rest.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
    })
}

fn is_valid_gate_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s == s.trim()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'/' | b'.'))
}

/// Load all ten canonical D-02 hard-false flag names dynamically from `registries/flags.toml`.
#[must_use]
pub fn hard_false_flag_names() -> &'static [String] {
    &flag_catalog().canonical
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

    /// Guard (`G-FILE-1`): any caller request to assert or raise a D-02 flag or retired alias
    /// (including CamelCase, hyphenated, dotted, spaced, or zero-width variants) refuses `307`.
    pub fn refuse_flag_assertion(requested_name: &str) -> Result<(), StampError> {
        let compact = normalize_flag_token(requested_name);
        if !compact.is_empty() && flag_catalog().normalized_all.contains(&compact) {
            return Err(StampError::FlagAssertion {
                detail: format!("attempted assertion of hard-false flag `{compact}`"),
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
        let gid = gate_id.into();
        if !is_valid_gate_id(&gid) {
            return Err(StampError::InvalidInput("gate citation gate_id must be canonical ASCII"));
        }
        let rid = record_id.into();
        if !is_valid_prefixed_id(&rid, "gtr_") {
            return Err(StampError::InvalidInput(
                "gate citation record_id must carry canonical `gtr_` ASCII identifier",
            ));
        }
        Ok(Self {
            gate_id: gid,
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
    /// Returns [`AssuranceDisposition::Assured`] **only** when:
    /// - `ka_file_01.gate_id == "KA-FILE-01"`,
    /// - `row_oracle.gate_id` is `"KA-RB-05"` or `"KA-RB-05/official"`,
    /// - `gate_trf_01.gate_id` is `"GATE-TRF-01"` or `"GATE-TRF-COS"`,
    /// - all three records have `state == Pass` with canonical ASCII `gtr_*` ids, and
    /// - all three `gtr_*` record ids are pairwise distinct (`P7 C-31`).
    #[must_use]
    pub fn evaluate(
        ka_file_01: GateRecordCitation,
        row_oracle: GateRecordCitation,
        gate_trf_01: GateRecordCitation,
    ) -> Self {
        fn valid_pass_id(c: &GateRecordCitation) -> Option<&str> {
            if c.state != GateRecordState::Pass {
                return None;
            }
            c.record_id
                .as_deref()
                .filter(|r| is_valid_prefixed_id(r, "gtr_"))
        }
        let all_pass = ka_file_01.gate_id == "KA-FILE-01"
            && matches!(row_oracle.gate_id.as_str(), "KA-RB-05" | "KA-RB-05/official")
            && matches!(gate_trf_01.gate_id.as_str(), "GATE-TRF-01" | "GATE-TRF-COS")
            && match (
                valid_pass_id(&ka_file_01),
                valid_pass_id(&row_oracle),
                valid_pass_id(&gate_trf_01),
            ) {
                (Some(rf), Some(rr), Some(rt)) => rf != rr && rf != rt && rr != rt,
                _ => false,
            };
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
