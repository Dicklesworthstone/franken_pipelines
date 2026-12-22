//! A filing can remain subject to refund even when there is no provision.
//! These are nonnumeric exposure Claims. The only monetary projection of a
//! synthetic bill is the separate shadow reserve in `transport`.
use crate::{Digest, Error, Month, Result, ScopeId};
use fpline_claim::{
    QueryCut, RefundProductionPrerequisites, RefundQualificationEvidence, RefundUnresolved,
    RenderMetadata,
};
use fpline_core::WorldId;
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::collections::BTreeSet;

/// Retain the original preparation, including when a later bill adjusts it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubjectToRefund {
    pub world: WorldId,
    pub system: String,
    pub period: Month,
    pub agreement: String,
    pub shipper: String,
    pub filing: String,
    pub bill: ScopeId,
    pub bill_root: Digest,
}

/// A cited case for the specific trigger named in the order. BD-033's
/// independent oracle covers day count. It cannot double as this receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TriggerCase {
    pub trigger: ScopeId,
    pub evidence: RefundQualificationEvidence,
}

/// Handoff from the authority owner. The scope of applicability and the
/// independent witnesses must be resolved at the caller's cut before use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrderReview {
    pub applies_to: SubjectToRefund,
    pub prerequisites: RefundProductionPrerequisites,
    pub payment_trigger: ScopeId,
    pub trigger_case: Option<TriggerCase>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Uncertainty {
    GoverningOrder,
    DayCount,
    PaymentTrigger,
    Calendar,
    SyntheticConvention,
}

impl Uncertainty {
    pub const fn code(self) -> &'static str {
        match self {
            Self::GoverningOrder => "governing_order",
            Self::DayCount => "day_count",
            Self::PaymentTrigger => "payment_trigger",
            Self::Calendar => "calendar",
            Self::SyntheticConvention => "synthetic_convention",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExposureClaim {
    subject: SubjectToRefund,
    review_cut: Option<(QueryCut, CivilDate)>,
    uncertainty: BTreeSet<Uncertainty>,
    metadata: RenderMetadata,
}

impl SubjectToRefund {
    /// The billing journal carries neither a dated order nor reviewed cases.
    /// Do not infer them from a filing reference, illustration or balance.
    pub fn unresolved(self) -> Result<ExposureClaim> {
        use Uncertainty::*;
        self.retain(BTreeSet::from([
            GoverningOrder,
            DayCount,
            PaymentTrigger,
            Calendar,
            SyntheticConvention,
        ]))
    }

    /// Reassess this exact preparation at a given knowledge cut. Require
    /// evidence for the service month and the entire proposed payment horizon.
    /// A later review cannot update the original Claim or turn the synthetic
    /// convention into an operative amount or due date.
    pub fn review(
        &self,
        cut: &QueryCut,
        through: CivilDate,
        review: &OrderReview,
    ) -> Result<ExposureClaim> {
        use RefundUnresolved::{DatedGoverningOrder, IndependentOracle, QualifiedCalendar};
        use Uncertainty::*;
        let mut claim = self.clone().unresolved()?;
        claim.review_cut = Some((cut.clone(), through));
        if self != &review.applies_to || through < self.period.end_inclusive() {
            return Ok(claim);
        }
        let midnight = |day| Instant::from_utc(day, 0, 0, 0).map_err(|_| Error::Arithmetic);
        let end = through.checked_add_days(1).map_err(|_| Error::Arithmetic)?;
        let domain = TimeInterval::new(midnight(self.period.start())?, midnight(end)?)
            .map_err(|_| Error::Arithmetic)?;
        let terms = &review.prerequisites;
        let missing = terms.missing_evidence(&self.world, domain, cut);
        if missing.contains(&DatedGoverningOrder) {
            return Ok(claim);
        }
        let mut gaps = BTreeSet::from([SyntheticConvention]);
        if missing.contains(&IndependentOracle) {
            gaps.insert(DayCount);
        }
        if missing.contains(&QualifiedCalendar)
            || terms
                .qualified_calendar
                .as_ref()
                .zip(terms.dated_governing_order.as_ref())
                .is_some_and(|(calendar, order)| {
                    calendar.source.digest() == order.source.digest()
                        || calendar.qualification_receipt == order.qualification_receipt
                        || calendar.reviewed_by == order.reviewed_by
                })
        {
            gaps.insert(Calendar);
        }
        let trigger = review.trigger_case.as_ref().filter(|case| {
            case.trigger == review.payment_trigger
                && terms.independent_oracle.as_ref().is_none_or(|day| {
                    day.qualification_receipt != case.evidence.qualification_receipt
                })
        });
        let mut payment = terms.clone();
        payment.independent_oracle = trigger.map(|case| case.evidence.clone());
        if payment
            .missing_evidence(&self.world, domain, cut)
            .contains(&IndependentOracle)
        {
            gaps.insert(PaymentTrigger);
        }
        let mut reviewed = claim.subject.retain(gaps)?;
        reviewed.review_cut = claim.review_cut;
        Ok(reviewed)
    }

    fn retain(self, uncertainty: BTreeSet<Uncertainty>) -> Result<ExposureClaim> {
        // Meter plan tokens permit leading punctuation, unlike ScopeId.
        for label in [&self.system, &self.agreement, &self.shipper, &self.filing] {
            if label.is_empty()
                || label.len() > 96
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            {
                return Err(Error::Invalid("refund subject outside billing vocabulary"));
            }
        }
        if self.bill_root.as_bytes() == &[0; 32]
            || self
                .bill
                .as_str()
                .strip_prefix("bil_")
                .and_then(|s| {
                    Digest::parse_hex(s)
                        .ok()
                        .filter(|d| d.as_bytes() != &[0; 32] && d.to_hex() == s)
                })
                .is_none()
        {
            return Err(Error::Invalid("expected original refund bill and root"));
        }
        let metadata = RenderMetadata::new(
            self.bill_root.to_hex(),
            uncertainty
                .iter()
                .map(|reason| reason.code())
                .collect::<Vec<_>>()
                .join(","),
        )
        .map_err(|_| Error::Invalid("refund exposure metadata"))?;
        Ok(ExposureClaim {
            subject: self,
            review_cut: None,
            uncertainty,
            metadata,
        })
    }
}

impl ExposureClaim {
    pub fn review_cut(&self) -> Option<&(QueryCut, CivilDate)> {
        self.review_cut.as_ref()
    }
    pub fn subject(&self) -> &SubjectToRefund {
        &self.subject
    }
    pub fn uncertainty(&self) -> &BTreeSet<Uncertainty> {
        &self.uncertainty
    }
    pub fn metadata(&self) -> &RenderMetadata {
        &self.metadata
    }
}
