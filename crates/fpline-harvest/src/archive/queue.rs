use crate::{
    HarvestError, HarvestPlan, PlannedDispatch, SourceCatalog, SourcePolicy, SourceRequest,
    governor::{Governor, MAX_PENDING, PipelineDay},
};
use fpline_claim::{ClaimError, Projected, ViewContext};
use fpline_core::Digest;
use fpline_time::Instant;
use std::collections::BTreeSet;

pub const FORWARD_RESERVE: u16 = 20;
pub const BACKFILL_LIMIT: u16 = fpline_registry::EBB_PIPELINE_GAS_DAY_CAP - FORWARD_RESERVE;

/// Classification from the service's approved schedule. A forward slot needs
/// both a short-lived vintage and a receipt for the expiry. Neither grants rights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Backfill,
    Forward,
}

pub struct DuePage<'a> {
    pub plan: &'a HarvestPlan,
    pub request: &'a SourceRequest,
    pub slot: u64,
    pub attempt: u32,
    pub day: &'a PipelineDay,
    pub purpose: Purpose,
    pub expires: Option<(Instant, Digest)>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExpiredPage {
    pub request: Digest,
    pub expired_at: Instant,
    pub evidence: Digest,
}

/// An ephemeral choice. Restore the governor and rescan committed work after
/// restart. Pending reservations require reconciliation, never an automatic retry.
pub struct Selection<'a> {
    page: &'a DuePage<'a>,
    request: Digest,
    at: Instant,
}

pub struct Scan<'a> {
    pub next: Option<Selection<'a>>,
    pub expired: Vec<ExpiredPage>,
    pub reserved: Vec<Digest>,
}

fn priority(source: &str) -> Result<u8, HarvestError> {
    match source {
        "ebb.alliance" => Ok(0),
        "ebb.viking" => Ok(1),
        "ebb.gtn" => Ok(2),
        "ebb.nbpl" => Ok(3),
        _ => Err(HarvestError::invalid("archive", "not an archive source")),
    }
}

/// Only inspect the service's own approved queue, never arbitrary request keys.
/// Proven expiry precedes unknown expiry. Resolve equal expiry deterministically.
pub fn scan_due<'a>(
    pages: &'a [DuePage<'a>],
    governor: &Governor,
    now: Instant,
) -> Result<Scan<'a>, HarvestError> {
    if pages.len() > MAX_PENDING {
        return Err(HarvestError::invalid("archive", "too many queued pages"));
    }
    let mut expired = vec![];
    let mut reserved = vec![];
    let mut seen = BTreeSet::new();
    let mut eligible = vec![];
    for page in pages {
        let rank = priority(page.request.primary().source_key())?;
        let request = page.plan.request_id(page.slot, page.attempt)?;
        if !seen.insert(request)
            || page
                .expires
                .is_some_and(|(_, proof)| !crate::nonzero(proof))
            || (page.purpose == Purpose::Forward && page.expires.is_none())
        {
            return Err(HarvestError::invalid(
                "archive",
                "ambiguous queue identity or missing expiry evidence",
            ));
        }
        if governor.completed(request)
            || governor.pending(request).is_some()
            || page.plan.scheduled_at(page.slot)? > now
        {
            continue;
        }
        if let Some((until, evidence)) = page.expires
            && until <= now
        {
            expired.push(ExpiredPage {
                request,
                expired_at: until,
                evidence,
            });
            continue;
        }
        let spent = governor.archive_spent(page.day);
        if spent >= fpline_registry::EBB_PIPELINE_GAS_DAY_CAP
            || (page.purpose == Purpose::Backfill && spent >= BACKFILL_LIMIT)
        {
            reserved.push(request);
            continue;
        }
        let expiry = page.expires.map(|(instant, _)| instant);
        let order = (
            expiry.is_none(),
            expiry,
            rank,
            page.purpose == Purpose::Backfill,
            request,
        );
        eligible.push((
            order,
            Selection {
                page,
                request,
                at: now,
            },
        ));
    }
    expired.sort_by_key(|gap| (gap.expired_at, gap.request));
    reserved.sort();
    Ok(Scan {
        next: eligible
            .into_iter()
            .min_by_key(|(order, _)| *order)
            .map(|(_, item)| item),
        expired,
        reserved,
    })
}

impl<'a> Selection<'a> {
    pub fn page(&self) -> &'a DuePage<'a> {
        self.page
    }

    pub fn request_id(&self) -> Digest {
        self.request
    }
    pub(crate) fn forward_for(&self, id: Digest) -> bool {
        self.request == id && self.page.purpose == Purpose::Forward
    }

    /// Under the caller's epoch lock, use exactly the selected plan/request.
    /// Standard policy, disclosure, retry, host and daily checks still run.
    pub fn dispatch(
        self,
        governor: &mut Governor,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
        if context.viewer.at() != self.at {
            return Ok(Projected::Visible(Err(HarvestError::invalid(
                "archive",
                "rescan expired choice",
            ))));
        }
        let p = self.page;
        p.plan.dispatch_scoped(
            p.request,
            p.slot,
            p.attempt,
            Some(p.day.clone()),
            governor,
            catalog,
            policy,
            context,
            Some(&self),
        )
    }
}
