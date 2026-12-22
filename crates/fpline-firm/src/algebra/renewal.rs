//! What happens at the end of a contract (284.221(d)). A continuation clause
//! and the regulatory right of first refusal are separate routes, each with
//! its own evidence and its own operation.
use super::*;

/// 284.221(d)(2)(ii): twelve consecutive months or more at the maximum rate,
/// or more than one year for a service not offered for twelve months running.
pub(crate) fn long_term(
    start: CivilDate,
    end: CivilDate,
    all_year: bool,
    rate: &Rate,
) -> Result<bool> {
    let anniversary = add_months(start, 12)?;
    Ok(if all_year {
        end >= anniversary && matches!(rate, Rate::Maximum { .. })
    } else {
        end > anniversary
    })
}

/// What the controlling agreement says about the right of first refusal.
#[derive(Clone, Eq, PartialEq)]
pub enum FirstRefusal {
    /// The agreement's rate, seasonality or clause is not in evidence. A
    /// public flag or a long term does not fill the gap.
    Unknown,
    Ineligible,
    Eligible {
        clause: ClauseId,
        window: Notice,
    },
}

/// An outside offer for the expiring capacity, or the shipper's match of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Renewal {
    pub term: Term,
    pub rate: Charge,
}

/// The shipper's exercise of its right of first refusal.
#[derive(Clone, Eq, PartialEq)]
pub struct Match {
    pub notice: CivilDate,
    /// Offers the pipeline received in the tariff's window.
    pub offers: Vec<Renewal>,
    pub matching: Renewal,
    pub agreement: Agreement,
    pub executed: Option<LegalFactId>,
}

/// The shipper's exercise of its contract's own continuation clause.
#[derive(Clone, Eq, PartialEq)]
pub struct Continuation {
    pub clause: ClauseId,
    pub notice: CivilDate,
    /// The last day the clause accepts notice.
    pub notice_by: CivilDate,
    pub term: Term,
}

impl Rights {
    pub fn first_refusal(&self, id: &RuntimeId) -> Result<FirstRefusal> {
        let h = self.get(id)?;
        if h.parent.is_some() {
            return Ok(FirstRefusal::Ineligible);
        }
        let a = &h.agreement;
        let (Some(clause), Some(rate), Some(all_year)) =
            (&a.rofr_clause, &a.rate, a.service_all_year)
        else {
            return Ok(FirstRefusal::Unknown);
        };
        if !long_term(h.term.from(), h.term.until(), all_year, rate)? {
            return Ok(FirstRefusal::Ineligible);
        }
        Ok(match &a.window {
            Some(window) => FirstRefusal::Eligible {
                clause: clause.clone(),
                window: window.clone(),
            },
            None => FirstRefusal::Unknown,
        })
    }

    /// Whether a match earns renewal, before anything is signed.
    fn matched(&self, id: &RuntimeId, m: &Match, filed: &[MaximumRate]) -> Result<()> {
        let window = match self.first_refusal(id)? {
            FirstRefusal::Unknown => return Err(Error::Unavailable),
            FirstRefusal::Ineligible => return Err(Error::RofrIneligible),
            FirstRefusal::Eligible { window, .. } => window,
        };
        if m.notice < window.opens || m.notice >= window.closes_exclusive {
            return Err(Error::RofrIneligible);
        }
        let h = self.get(id)?;
        for offer in m.offers.iter().chain([&m.matching]) {
            self.follows(h, &offer.term)?;
        }
        let most = &maximum(filed, &h.schedule, h.term.over().end())?.charge;
        if m.matching.rate.against(most)? == Ordering::Greater {
            return Err(Error::RofrRefused);
        }
        // The highest rate offered, but never more than the maximum. With no
        // other offer the shipper keeps its capacity at the maximum rate.
        let mut needed: Option<&Charge> = None;
        let mut until = m.matching.term.until();
        for offer in &m.offers {
            until = until.max(offer.term.until());
            if needed.is_none_or(|n| n.against(&offer.rate) != Ok(Ordering::Greater)) {
                needed = Some(&offer.rate);
            }
        }
        let needed = match needed {
            Some(n) if n.against(most)? == Ordering::Less => n,
            _ => most,
        };
        if m.matching.term.until() < until || m.matching.rate.against(needed)? == Ordering::Less {
            return Err(Error::NotHighestBid);
        }
        Ok(())
    }

    fn follows(&self, h: &Holding, term: &Term) -> Result<()> {
        if term.calendar() != self.system().calendar.id() {
            return Err(Error::DayBoundary);
        }
        if term.over().start() == h.term.over().end() {
            Ok(())
        } else {
            Err(Error::Support)
        }
    }

    /// `rofr`: renew on a valid match, as a new root (284.221(d)(2)(ii)).
    pub fn rofr(
        &self,
        id: &RuntimeId,
        m: &Match,
        filed: &[MaximumRate],
    ) -> Result<(Self, RuntimeId)> {
        self.matched(id, m, filed)?;
        let agreement = m.executed.ok_or(Error::Authority)?;
        let h = self.get(id)?;
        m.agreement.grammar(h.jurisdiction)?;
        self.renewed(
            h,
            &m.matching.term,
            m.agreement.clone(),
            Origin::Matched {
                former: id.clone(),
                agreement,
            },
        )
    }

    /// The pipeline may turn a match down only for a reason the match itself
    /// gives. Refusing a valid one is refused (724).
    pub fn deny_match(&self, id: &RuntimeId, m: &Match, filed: &[MaximumRate]) -> Result<Error> {
        match self.matched(id, m, filed) {
            Ok(()) => Err(Error::RofrRefused),
            Err(reason) => Ok(reason),
        }
    }

    /// The contract's own evergreen or rollover clause, on that clause's terms
    /// (284.221(d)(2)(i)). No competing offer or maximum-rate test applies.
    pub fn continue_contract(&self, id: &RuntimeId, c: &Continuation) -> Result<(Self, RuntimeId)> {
        let h = self.get(id)?;
        if h.parent.is_some()
            || h.agreement.rollover.as_ref() != Some(&c.clause)
            || c.notice > c.notice_by
        {
            return Err(Error::Authority);
        }
        self.follows(h, &c.term)?;
        self.renewed(
            h,
            &c.term,
            h.agreement.clone(),
            Origin::Continued {
                former: id.clone(),
                clause: c.clause.clone(),
            },
        )
    }

    /// The quantity in force when the old contract ends, for the new term.
    fn renewed(
        &self,
        h: &Holding,
        term: &Term,
        agreement: Agreement,
        origin: Origin,
    ) -> Result<(Self, RuntimeId)> {
        if self.held.values().any(|other| match &other.origin {
            Origin::Continued { former, .. } | Origin::Matched { former, .. } => {
                self.held.get(former) == Some(h)
            }
            _ => false,
        }) {
            return Err(Error::Supersession);
        }
        let last = h.term.over().end().checked_add_seconds(-1).map_err(clock)?;
        let entitlement: BTreeMap<Directed, Steps> = h
            .entitlement
            .iter()
            .map(|(s, e)| (s.clone(), Steps::flat(term.over(), e.at(last))))
            .collect();
        if entitlement.values().any(|e| e.pieces().is_empty()) {
            return Err(Error::Support);
        }
        let recorded = h.envelope.is_none();
        self.root(
            Holding {
                parent: None,
                origin,
                agreement,
                term: term.clone(),
                entitlement,
                recall: None,
                release: None,
                ended: None,
                ..h.clone()
            },
            recorded,
        )
    }
}
