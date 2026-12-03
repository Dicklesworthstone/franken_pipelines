//! One observed redirect hop, bound to its original plan and next attempt.

use super::{CompletedResponse, ResponseDisposition, revalidate_retained};
use crate::{
    AcquisitionAction, EndpointTarget, HarvestError, HarvestPlan, PlannedDispatch, SourceCatalog,
    SourceOperation, SourcePolicy, SourceRequest,
    governor::{Governor, PipelineDay},
};
use fpline_claim::{ClaimError, Projected, ViewContext};

impl CompletedResponse<'_> {
    /// Follow only the exact resolved Location of this completed response.
    /// The service still holds its epoch/state lock through this transition
    /// and transport; automatic HTTP-client redirects remain disabled.
    #[allow(clippy::too_many_arguments)]
    pub fn follow_redirect(
        &self,
        plan: &HarvestPlan,
        request: &SourceRequest,
        pipeline_day: Option<PipelineDay>,
        governor: &mut Governor,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
        match revalidate_retained(&self.dispatch, &self.label, catalog, policy, context)? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(_)) => {}
        }
        let checked = (|| {
            let ResponseDisposition::Redirect { location } = &self.disposition else {
                return Err(invalid("completion is not an observed redirect"));
            };
            if plan.fingerprint() != self.dispatch.plan_fingerprint() {
                return Err(invalid("redirect must retain its original exact plan"));
            }
            if request.operation() != SourceOperation::Acquire
                || request.spec.action != Some(AcquisitionAction::Redirect)
                || request.spec.target != EndpointTarget::Data
            {
                return Err(invalid(
                    "redirect follow requires an explicit Data redirect request",
                ));
            }
            if request.primary() != self.dispatch.source_request().primary()
                || &request.spec.world != self.dispatch.world()
            {
                return Err(invalid(
                    "redirect cannot change its primary source or world",
                ));
            }
            let endpoint = catalog.endpoint(
                request.primary(),
                request.spec.target,
                &request.spec.parameters,
            )?;
            if endpoint.text != *location {
                return Err(invalid(
                    "requested target differs from the observed resolved Location",
                ));
            }
            self.dispatch
                .attempt()
                .checked_add(1)
                .ok_or_else(|| invalid("redirect attempt ordinal overflow"))
        })();
        let attempt = match checked {
            Ok(value) => value,
            Err(error) => return Ok(Projected::Visible(Err(error))),
        };
        // Retained response inputs can be stricter than the original plan.
        // Preserve that taint on the new request, atomically with its budget.
        let mut next = governor.clone();
        match plan.dispatch(
            request,
            self.dispatch.slot(),
            attempt,
            pipeline_day,
            &mut next,
            catalog,
            policy,
            context,
        )? {
            Projected::NotFound | Projected::Redacted { .. } => Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(mut dispatch)) => {
                dispatch.retain_label(&self.label)?;
                *governor = next;
                Ok(Projected::Visible(Ok(dispatch)))
            }
        }
    }
}

fn invalid(reason: &'static str) -> HarvestError {
    HarvestError::invalid("harvest_redirect", reason)
}
