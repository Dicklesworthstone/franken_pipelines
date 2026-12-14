//! Page 700 selection within an already authorized, pinned filing scope.
//! Installing a selector does not grant access to any of the selected facts.
use std::collections::BTreeSet;
use fpline_claim::{FilingDecisionScope, FilingFactId, FilingRespondent, FilingVintagePolicy, Label};
use crate::{Page700Line, Page700Rules};

pub const MAX_INPUT_SETS: usize = 1024;

/// An admitted owner mapping and its exact source selectors for a single cut.
/// The rules always bind all seven slots. An omitted observed identity stays
/// missing; a supplied identity must resolve to its actual operational selection.
/// Installing this handoff neither authenticates official mapping evidence nor
/// grants disclosure rights. Reinstall it with current policy after reopening.
#[derive(Clone, Debug)]
pub struct Page700InputSet {
    pub rules: Page700Rules,
    pub fact_ids: Vec<FilingFactId>,
    pub sender_taint: Label,
}

impl Page700InputSet {
    /// The mapping for an entire year must not shadow a cut-specific selection.
    pub fn covers(&self, scope: &FilingDecisionScope, cid: &str, year: i32) -> bool {
        let spec = self.rules.spec();
        &spec.scope == scope && spec.calendar_year == year
            && matches!(&spec.respondent, FilingRespondent::Cid(value) if value.as_str() == cid)
    }

    pub fn matches_cut(&self, scope: &FilingDecisionScope, cid: &str, year: i32,
        rules: &str, anchor: &str) -> bool {
        let spec = self.rules.spec();
        self.covers(scope, cid, year) && spec.rules_version.as_str() == rules
            && spec.cut.anchor().as_str() == anchor
    }
}

/// Apply caller-supplied scope membership before comparing routing keys.
/// No reads, mapping admission or calculation occur during validation.
pub fn validate_input_sets(
    inputs: &[Page700InputSet], configured: impl Fn(&FilingDecisionScope) -> bool,
) -> Result<(), &'static str> {
    if inputs.len() > MAX_INPUT_SETS {
        return Err("Page 700 configuration exceeds its row bound");
    }
    for (index, input) in inputs.iter().enumerate() {
        let spec = input.rules.spec();
        if input.fact_ids.len() > Page700Line::ALL.len()
            || input.fact_ids.iter().collect::<BTreeSet<_>>().len() != input.fact_ids.len()
        {
            return Err("Page 700 source selectors must contain at most seven distinct fact identities");
        }
        if !configured(&spec.scope)
            || spec.scope.context.as_str() != "CELL-FIL"
            || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
        {
            return Err("Page 700 rules require a configured reader scope and latest-at-cut operational policy");
        }
        if inputs[..index].iter().any(|previous| {
            let old = previous.rules.spec();
            old.scope == spec.scope && old.respondent == spec.respondent
                && old.calendar_year == spec.calendar_year && old.rules_version == spec.rules_version
                && old.cut.anchor() == spec.cut.anchor()
        }) {
            return Err("duplicate Page 700 mapping for one scope, respondent, year, rules and anchor");
        }
    }
    Ok(())
}
