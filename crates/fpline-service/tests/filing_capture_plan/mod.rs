//! Prepare each scheduled test acquisition against the policy in effect for
//! its slot. Material reads add source-specific grants between filings.
use crate::source_common::{Fixture, visible};
use fpline_claim::{DisclosureUse, ViewContext};
use fpline_harvest::{HarvestPlan, HarvestPlanSpec, SourceRequest};

pub(super) fn for_slot(
    fixture: &Fixture, template: &HarvestPlanSpec, request: &SourceRequest, slot: u64,
) -> (HarvestPlan, DisclosureUse) {
    let mut usage = fixture.usage.clone();
    usage.sources.retain(|source, _| request.manifest().sources().contains(source));
    let context = ViewContext { usage: &usage, ..fixture.context() };
    let mut spec = template.clone();
    // Each fixture slot represents a distinct planned acquisition. Repeating
    // that slot under its original policy reproduces its exact request ID.
    spec.generation = slot.checked_add(1).unwrap();
    let plan = visible(HarvestPlan::prepare(spec, &fixture.catalog, &fixture.policy(), &context));
    (plan, usage)
}
