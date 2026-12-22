//! Fully specified event inputs for the service's BD-088 calendar. A filing
//! supports a reported date. An operative agreement supports a notice window.
use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecisionDate {
    Expiry {
        last_service: CivilDate,
    },
    Rofr {
        opens: CivilDate,
        closes_exclusive: CivilDate,
        clause: ClauseId,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecisionEvent {
    pub right: RuntimeId,
    pub system: ScopeId,
    pub legal: LegalFactId,
    pub available_at: Instant,
    pub date: DecisionDate,
}
impl DecisionEvent {
    pub fn starts(&self) -> CivilDate {
        match self.date {
            DecisionDate::Expiry { last_service } => last_service,
            DecisionDate::Rofr { opens, .. } => opens,
        }
    }
    /// Windows still open at the start of the requested interval matter.
    pub fn overlaps(&self, from: CivilDate, until: CivilDate) -> bool {
        self.starts() < until
            && match self.date {
                DecisionDate::Expiry { last_service } => last_service >= from,
                DecisionDate::Rofr {
                    closes_exclusive, ..
                } => closes_exclusive > from,
            }
    }
}

impl Right {
    pub(crate) fn dates(&self) -> Result<Vec<DecisionEvent>> {
        let expiry = self.terms.expiry.ok_or(Error::Orphan)?;
        let event = |legal, date| DecisionEvent {
            right: self.id.clone(),
            system: self.scope.system.clone(),
            legal,
            date,
            available_at: self.known.at(),
        };
        let mut rows = vec![event(
            self.legal.id(),
            DecisionDate::Expiry {
                last_service: expiry,
            },
        )];
        if let Some((window, clause, legal)) = &self.finding.eligible {
            if window.opens >= window.closes_exclusive || window.closes_exclusive > self.end {
                return Err(Error::Orphan);
            }
            rows.push(event(
                legal.id(),
                DecisionDate::Rofr {
                    opens: window.opens,
                    closes_exclusive: window.closes_exclusive,
                    clause: clause.clone(),
                },
            ));
        }
        Ok(rows)
    }
}

pub fn horizon_end(from: CivilDate, months: u16) -> Result<CivilDate> {
    if months == 0 {
        return Err(Error::Support);
    }
    add_months(from, i64::from(months))
}
