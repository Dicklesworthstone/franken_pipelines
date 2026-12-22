//! Synthetic clock rules of the frozen position. A date can make an
//! information deadline late. Only recorded evidence permits discovery.
use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Evidence {
    /// Days from the assessment. Missing events remain absent on replay.
    pub inspection: Option<u32>,
    pub analysis: Option<u32>,
    pub determination: Option<u32>,
    pub demonstration: Option<u32>,
    pub notice: Option<u32>,
    pub expected: Option<u32>,
}

impl Evidence {
    fn seen(self, elapsed: u32) -> Self {
        let visible = |event: Option<u32>| event.filter(|&n| n <= elapsed);
        let notice = visible(self.notice);
        Self {
            inspection: visible(self.inspection),
            analysis: visible(self.analysis),
            determination: visible(self.determination),
            demonstration: visible(self.demonstration),
            notice,
            expected: notice.and(self.expected),
        }
    }
    fn as_json(self) -> V {
        let known = |n: Option<u32>| n.map_or(V::Null, |x| V::unsigned(u64::from(x)));
        obj([
            ("inspection", known(self.inspection)),
            ("analysis", known(self.analysis)),
            ("determination", known(self.determination)),
            ("demonstration", known(self.demonstration)),
            ("notice", known(self.notice)),
            ("expected", known(self.expected)),
        ])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Information {
    Open,
    Met,
    Missed,
    Exception,
}
impl Information {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Met => "met",
            Self::Missed => "missed",
            Self::Exception => "exception",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    None,
    Timely,
    LateOrIncomplete,
}
impl Notice {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Timely => "timely",
            Self::LateOrIncomplete => "late_or_incomplete",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClockState {
    pub as_of: CivilDate,
    pub assessment: CivilDate,
    pub evidence: Evidence,
    pub information_due: CivilDate,
    pub information: Information,
    pub notice: Notice,
    pub discovery: Option<CivilDate>,
    pub response_due: Option<CivilDate>,
    pub inspection_due: CivilDate,
    pub inspection_done: Option<CivilDate>,
    pub vintage_cut: CivilDate,
    pub vintage_final: CivilDate,
    pub refund_due: CivilDate,
    pub reassessment_due: CivilDate,
}

impl ClockState {
    pub fn dates(&self) -> V {
        obj([
            ("assessment", day(self.assessment)),
            ("information_due", day(self.information_due)),
            ("inspection_due", day(self.inspection_due)),
            ("inspection_done", self.inspection_done.map_or(V::Null, day)),
            ("vintage_cut", day(self.vintage_cut)),
            ("vintage_final", day(self.vintage_final)),
            ("refund_due", day(self.refund_due)),
            ("reassessment_due", day(self.reassessment_due)),
        ])
    }
    pub fn determination(&self) -> V {
        V::Array(vec![
            V::string(self.information.label()),
            self.discovery
                .map_or_else(|| V::string("indeterminate"), day),
            self.response_due
                .map_or_else(|| V::string("not_started"), day),
        ])
    }
    pub fn report(&self) -> V {
        obj([
            ("as_of", day(self.as_of)),
            ("dates", self.dates()),
            ("determination", self.determination()),
            ("evidence", self.evidence.as_json()),
            ("notice", V::string(self.notice.label())),
        ])
    }
}

impl Frozen {
    pub fn trace(&self, name: &str) -> Result<Evidence> {
        let record = self.card.field("clocks")?.field("traces")?.field(name)?;
        let field = |k: &str| record.get(k).map(number).transpose();
        Ok(Evidence {
            inspection: field("inspection")?,
            analysis: field("analysis")?,
            determination: field("determination")?,
            demonstration: field("demonstration")?,
            notice: field("notice")?,
            expected: field("expected")?,
        })
    }
    pub fn clocks(&self, evidence: Evidence, as_of: CivilDate) -> Result<ClockState> {
        let clocks = self.card.field("clocks")?;
        let assessment = clocks.date("assessment")?;
        let elapsed = u32::try_from(as_of.unix_days() - assessment.unix_days())
            .map_err(|_| Hold::Coverage)?;
        let evidence = evidence.seen(elapsed);
        let limit = clocks.integer("window_days")?;
        let notice = match (evidence.notice, evidence.expected) {
            (None, _) => Notice::None,
            (Some(sent), Some(target)) if sent <= limit && target > limit => Notice::Timely,
            _ => Notice::LateOrIncomplete,
        };
        let actual = evidence.determination;
        if let Some(when) = actual {
            require(
                [evidence.analysis, evidence.inspection]
                    .iter()
                    .all(|event| event.is_some_and(|n| n <= when)),
                Hold::Evidence,
            )?;
            if when > limit {
                require(
                    notice == Notice::Timely && evidence.expected.is_some_and(|t| when <= t),
                    Hold::Evidence,
                )?;
            }
        }
        let information = if actual.is_some_and(|n| n <= limit) {
            Information::Met
        } else if elapsed < limit {
            Information::Open
        } else if notice == Notice::Timely && evidence.demonstration.is_some_and(|d| d <= limit) {
            Information::Exception
        } else {
            Information::Missed
        };
        let discovery = actual
            .map(|n| assessment.checked_add_days(i64::from(n)))
            .transpose()?;
        let delay = clocks.integer("response_days")?;
        let response_due = discovery
            .map(|d| d.checked_add_days(i64::from(delay)))
            .transpose()?;
        let vintage = clocks.field("vintage")?;
        let vintage_cut = months(vintage.date("open")?, vintage.integer("initial_months")?)?;
        let duty = clocks.field("known_duty")?;
        let done = duty.date("fulfilled")?;
        Ok(ClockState {
            as_of,
            assessment,
            evidence,
            information_due: assessment.checked_add_days(i64::from(limit))?,
            information,
            notice,
            discovery,
            response_due,
            inspection_due: duty.date("due")?,
            inspection_done: (done <= as_of).then_some(done),
            vintage_cut,
            vintage_final: months(vintage_cut, vintage.integer("correction_months")?)?,
            refund_due: clocks.field("refund")?.date("due")?,
            reassessment_due: clocks.date("reassessment_due")?,
        })
    }
    /// Check the supplied cutoff against the original clock population.
    /// The unpriced date after U must still be carried at its original date.
    pub fn coverage(&self, window: Window, state: &ClockState, evidence: Evidence) -> Result<()> {
        let clocks = self.card.field("clocks")?;
        let refund = clocks.field("refund")?;
        let u = self.date_at(window.u)?;
        let minimum = months(
            refund.date("filed")?,
            refund
                .integer("minimum_years")?
                .checked_mul(12)
                .ok_or(Hold::Coverage)?,
        )?;
        require(
            window.t == self.window.t && u >= minimum && state.as_of == u,
            Hold::Coverage,
        )?;
        require(*state == self.clocks(evidence, u)?, Hold::Duty)?;
        require(state.information != Information::Missed, Hold::Duty)?;
        let response = state.response_due.ok_or(Hold::Feasibility)?;
        require(
            [
                state.vintage_final,
                state.information_due,
                state.refund_due,
                state.inspection_due,
                response,
            ]
            .into_iter()
            .all(|d| d <= u),
            Hold::Coverage,
        )?;
        require(
            state
                .inspection_done
                .is_some_and(|d| d <= state.inspection_due),
            Hold::Duty,
        )?;
        require(
            !clocks.flag("reassessment_is_lever")? || window.u - window.t >= 8,
            Hold::Coverage,
        )?;
        require(window == self.window, Hold::Coverage)
    }
    pub(super) fn refund(&self, book: &mut CashBook, source: Digest) -> Result<()> {
        let refund = self.card.field("clocks")?.field("refund")?;
        let due = refund.date("due")?;
        let year = u32::try_from(due.year() - self.origin.year()).map_err(|_| Hold::Settlement)?;
        require(self.date_at(year)? == due, Hold::Settlement)?;
        for part in ["principal", "interest"] {
            book.insert(Cash::refund(
                format!("{}.{part}", refund.text("id")?),
                year,
                refund.money(part)?,
                source,
            )?)?;
        }
        Ok(())
    }
    pub fn reconcile_refund(&self, book: &CashBook) -> Result<()> {
        let refund = self.card.field("clocks")?.field("refund")?;
        let prefix = format!("{}.", refund.text("id")?);
        require(
            book.payments()
                .filter(|c| c.key.starts_with(&prefix))
                .count()
                == 2,
            Hold::Settlement,
        )?;
        for part in ["principal", "interest"] {
            let payment = book.receipt(&format!("{prefix}{part}"))?;
            require(
                self.date_at(payment.year)? == refund.date("due")?
                    && payment.year <= self.window.u
                    && payment.shipper == refund.money(part)?
                    && payment.owner == payment.shipper.checked_neg()?,
                Hold::Settlement,
            )?;
        }
        Ok(())
    }
}
