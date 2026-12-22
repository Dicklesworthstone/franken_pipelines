//! A necessary oversubscription check. It cannot establish deliverability.
use super::*;
use fpline_units::rational::cmp_rational;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Measure {
    SegmentEntitlement,
    SystemCapacity,
    Throughput,
}

/// Exact limit supplied by the design filing owner. It must address one
/// directed segment, one unit and the same contract-day convention.
pub struct DesignLimit {
    pub segment: Directed,
    pub day: CivilDate,
    pub amount: Daily,
    pub source: Filed,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentScreen {
    pub limit_ff: FilingFactId,
    pub included: Vec<RuntimeId>,
    pub unresolved: Vec<RuntimeId>,
    /// A known excess survives incomplete coverage. In the absence of an
    /// excess, missing data cannot give a passing result.
    pub exceeds: Option<bool>,
}

impl Book {
    pub fn screen(
        &self,
        measure: Measure,
        limit: &DesignLimit,
        cut: &QueryCut,
        vintage: Option<Vintage>,
        view: &ViewContext<'_>,
    ) -> Result<SegmentScreen> {
        if measure != Measure::SegmentEntitlement {
            return Err(Error::Support);
        }
        let f = &limit.source;
        access(f.scope.world(), &f.restrictions, f.fact.digest(), view)?;
        check_cut(&f.known, cut)?;
        let fpline_claim::FilingLocator::PageLine {
            page,
            line,
            column: Some(col),
        } = &f.fact.key().cell.locator
        else {
            return Err(Error::Support);
        };
        let direction = match limit.segment.direction {
            Direction::Forward => "forward",
            Direction::Reverse => "reverse",
        };
        let basis = format!(
            "{direction}.{}.{}",
            limit.amount.amount.unit().name(),
            limit.amount.clause.as_str()
        );
        if f.route != Route::Design
            || page != "segment-design"
            || line != limit.segment.segment.as_str()
            || col != &basis
            || f.fact.raw_token() != limit.amount.amount.token()
            || !f.scope.period().contains(date_instant(limit.day)?)
        {
            return Err(Error::Support);
        }
        let mut included = Vec::new();
        let mut unresolved = Vec::new();
        let mut sold = Rational::from_integer(0);
        for r in self.selected(cut, vintage, view)?.values() {
            if r.scope != f.scope {
                return Err(Error::Support);
            }
            if r.terms.service != Service::FirmTransport
                || limit.day < r.terms.start
                || limit.day >= r.end
            {
                continue;
            }
            if r.finding.path.is_empty() {
                unresolved.push(r.id.clone());
                continue;
            }
            if !r.finding.path.contains(&limit.segment) {
                continue;
            }
            let Some(q) = &r.terms.mdq else {
                unresolved.push(r.id.clone());
                continue;
            };
            if q.basis() != limit.amount.basis() || q.amount.unit() != limit.amount.amount.unit() {
                return Err(Error::Support);
            }
            sold = sold
                .checked_add(q.amount.value())
                .map_err(|_| Error::Support)?;
            included.push(r.id.clone());
        }
        let over = cmp_rational(sold, limit.amount.amount.value()).is_gt();
        let exceeds = if over || (unresolved.is_empty() && !included.is_empty()) {
            Some(over)
        } else {
            None
        };
        Ok(SegmentScreen {
            limit_ff: f.id().clone(),
            included,
            unresolved,
            exceeds,
        })
    }
}
