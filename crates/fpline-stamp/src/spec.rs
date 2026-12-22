//! `FilingSpec` (`fsp_*`) and `EditCheck` (`edc_*`) records (`§28.8`, `G-FILE-3`).

use crate::StampError;

/// Edition-dated rule specification required by `G-FILE-3` before rendering a draft.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingSpec {
    pub id: String,
    pub form: String,
    pub form_year: i32,
    pub rule_citation: String,
    pub edition_date: String,
    pub filer_test: String,
    pub due_date_rule: String,
    pub renderer_version: String,
    pub concept_map_version: String,
    pub concept_map_sha256: [u8; 32],
}

impl FilingSpec {
    /// Validate `fsp_*` identity and `G-FILE-3` edition-dated rule citation.
    pub fn validate(&self) -> Result<(), StampError> {
        if !crate::guard::is_valid_prefixed_id(&self.id, "fsp_") {
            return Err(StampError::MissingRuleCitation("FilingSpec id must be canonical ASCII starting with `fsp_`"));
        }
        if !matches!(self.form.as_str(), "2" | "6") {
            return Err(StampError::MissingRuleCitation("Stamp supports FERC Forms `2` and `6`"));
        }
        if self.rule_citation.trim().is_empty() {
            return Err(StampError::MissingRuleCitation("G-FILE-3 requires non-empty rule_citation"));
        }
        if !is_valid_iso_date(&self.edition_date) {
            return Err(StampError::MissingRuleCitation(
                "G-FILE-3 requires an explicit YYYY-MM-DD edition_date on the rule citation",
            ));
        }
        if self.filer_test.trim().is_empty()
            || self.due_date_rule.trim().is_empty()
            || self.renderer_version.trim().is_empty()
            || self.concept_map_version.trim().is_empty()
        {
            return Err(StampError::MissingRuleCitation("FilingSpec metadata fields must be non-empty"));
        }
        if self.concept_map_sha256 == [0u8; 32] {
            return Err(StampError::MissingRuleCitation("FilingSpec concept_map_sha256 must be non-zero"));
        }
        Ok(())
    }
}

fn is_valid_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && s.parse::<fpline_time::CivilDate>().is_ok()
}

/// Deterministic result of one edit check or cross-schedule check (`edc_*`, `§28.8`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditCheckOutcome {
    Pass,
    Fail,
    SkippedMissingInput,
}

impl EditCheckOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::SkippedMissingInput => "skipped_missing_input",
        }
    }
}

/// One `EditCheck` (`edc_*`) record emitted and cited by a rendered `Draft`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditCheck {
    pub id: String,
    pub rule_source: String,
    pub lines: Vec<String>,
    pub outcome: EditCheckOutcome,
    pub detail: String,
}
