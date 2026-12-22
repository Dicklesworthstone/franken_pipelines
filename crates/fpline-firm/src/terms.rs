//! Facts preserved at the index's own contract/path/detail grain. Opaque
//! party and point handles keep the original free text behind its ff_.
use super::*;

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub enum JurisdictionalBasis {
    Part284,
    CrossBorderLiquids,
}
impl JurisdictionalBasis {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Part284 => "Part284",
            Self::CrossBorderLiquids => "CrossBorderLiquids",
        }
    }
}
#[derive(Clone, Copy, Eq, PartialEq, Debug, Ord, PartialOrd)]
pub enum Service {
    FirmTransport,
    FirmStorage,
}
impl Service {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::FirmTransport => "firm_transport",
            Self::FirmStorage => "firm_storage",
        }
    }
}
/// Daily contract amounts retain their supporting clause. The algebra
/// exposes no path sum, conversion to a flow rate, or injection right
/// inferred from a maximum stored quantity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PostedUnit {
    Dth,
    Mcf,
    MMBtu,
}
impl PostedUnit {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dth => "Dth",
            Self::Mcf => "Mcf",
            Self::MMBtu => "MMBtu",
        }
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct Amount {
    value: Rational,
    token: String,
    unit: PostedUnit,
}
impl Amount {
    pub fn reported(raw: &str, unit: PostedUnit) -> Result<Self> {
        Ok(Self {
            value: decimal(raw)?,
            token: raw.into(),
            unit,
        })
    }
    pub fn value(&self) -> Rational {
        self.value
    }
    pub fn token(&self) -> &str {
        &self.token
    }
    pub fn unit(&self) -> PostedUnit {
        self.unit
    }
    pub(crate) fn canonical(&self) -> V {
        object([
            ("value", number(self.value)),
            ("token", text(&self.token)),
            ("unit", text(self.unit.name())),
        ])
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct Daily {
    pub amount: Amount,
    pub clause: ClauseId,
}
impl Daily {
    pub fn basis(&self) -> TimeBasis {
        TimeBasis::ContractDay(self.clause.clone())
    }
    pub(crate) fn canonical(&self) -> V {
        object([
            ("amount", self.amount.canonical()),
            ("basis", text("ContractDay")),
            ("clause", text(self.clause.as_str())),
        ])
    }
}
#[derive(Clone, Default, Eq, PartialEq)]
pub struct Holder {
    pub party: Option<Digest>,
    pub affiliate: Option<bool>,
    pub agents: BTreeSet<Digest>,
    pub function: Option<ScopeId>,
}
impl Holder {
    fn value(&self) -> V {
        object([
            ("party", opt(self.party, text)),
            ("affiliate", opt(self.affiliate, V::Bool)),
            (
                "agent",
                if self.agents.is_empty() {
                    unknown()
                } else {
                    V::Array(self.agents.iter().map(text).collect())
                },
            ),
            (
                "function",
                opt(self.function.as_ref(), |f| text(f.as_str())),
            ),
        ])
    }
}
#[derive(Clone, Copy, Eq, PartialEq, Debug, Ord, PartialOrd)]
pub enum Direction {
    Forward,
    Reverse,
}
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct Directed {
    pub segment: SegmentId,
    pub direction: Direction,
}
impl Directed {
    pub(crate) fn value(&self) -> V {
        object([
            ("segment", text(self.segment.as_str())),
            (
                "direction",
                text(match self.direction {
                    Direction::Forward => "forward",
                    Direction::Reverse => "reverse",
                }),
            ),
        ])
    }
}
#[derive(Clone, Default, Eq, PartialEq)]
pub struct PostedPath {
    pub receipts: BTreeSet<PointId>,
    pub deliveries: BTreeSet<PointId>,
    /// Segment, pool, interconnect and other codes have no implied direction.
    pub other: BTreeSet<PointId>,
}
fn points(ids: &BTreeSet<PointId>) -> V {
    if ids.is_empty() {
        unknown()
    } else {
        V::Array(ids.iter().map(|p| text(p.as_str())).collect())
    }
}
impl PostedPath {
    pub(crate) fn value(&self) -> V {
        object([
            ("receipts", points(&self.receipts)),
            ("deliveries", points(&self.deliveries)),
            ("other", points(&self.other)),
        ])
    }
}
/// The normalized source-owner handoff. Header, agent and point ff_ rows
/// stay with their parent. A P quantity never replaces a D quantity.
#[derive(Clone)]
pub struct IndexLine {
    pub detail: Filed,
    pub related: Vec<Filed>,
    pub terms: PostedTerms,
}
#[derive(Clone, Eq, PartialEq)]
pub struct PostedTerms {
    pub contract: ContractId,
    pub schedule: ScopeId,
    pub service: Service,
    pub holder: Holder,
    pub path: PostedPath,
    pub start: CivilDate,
    /// Last service date (inclusive) as supplied by the posting owner.
    pub expiry: Option<CivilDate>,
    pub evergreen_days: Option<u32>,
    pub negotiated: Option<bool>,
    pub mdq: Option<Daily>,
    pub msq: Option<Amount>,
}
impl PostedTerms {
    pub(crate) fn term(&self) -> Result<(CivilDate, TimeInterval)> {
        let expiry = self.expiry.ok_or(Error::Orphan)?;
        let end = expiry.checked_add_days(1).map_err(|_| Error::Support)?;
        let span = period(self.start, end)?;
        if self.service == Service::FirmTransport && self.msq.is_some() {
            return Err(Error::Support);
        }
        if let Some(party) = self.holder.party {
            nonzero(party)?
        }
        for agent in &self.holder.agents {
            nonzero(*agent)?
        }
        Ok((end, span))
    }
    pub(crate) fn identity(&self, scope: &FilingScope) -> Result<Digest> {
        // Admission clock, quantity, parties, rate, and dates are facts
        // about the instrument, never components of its durable path key.
        pin(&object([
            ("world", text(&scope.world)),
            ("system", text(scope.system.as_str())),
            ("entity", text(scope.entity())),
            ("contract", text(self.contract.as_str())),
            ("service", text(self.service.name())),
            ("schedule", text(self.schedule.as_str())),
            ("path", self.path.value()),
        ]))
    }
    pub(crate) fn value(&self, end: CivilDate) -> V {
        object([
            ("contract", text(self.contract.as_str())),
            ("schedule", text(self.schedule.as_str())),
            ("kind", text(self.service.name())),
            ("holder", self.holder.value()),
            ("path", self.path.value()),
            (
                "term",
                object([
                    ("start", text(self.start)),
                    ("end_exclusive", text(end)),
                    ("last_service_date", opt(self.expiry, text)),
                    ("basis", text("posted_civil_day")),
                ]),
            ),
            ("mdq", opt(self.mdq.as_ref(), Daily::canonical)),
            ("msq", opt(self.msq.as_ref(), Amount::canonical)),
            ("mdiq", unknown()),
            ("mdwq", unknown()),
            (
                "evergreen_days",
                opt(self.evergreen_days, |d| V::unsigned(u64::from(d))),
            ),
            ("negotiated_flag", opt(self.negotiated, V::Bool)),
            ("continuation_exercised", unknown()),
            ("recall", unknown()),
            ("disposition", unknown()),
            ("operating_status", unknown()),
        ])
    }
}

impl IndexLine {
    pub(crate) fn validate(&self, first: &Filed) -> Result<()> {
        self.terms.term()?;
        let mut seen = BTreeSet::new();
        for (index, row) in std::iter::once(&self.detail)
            .chain(&self.related)
            .enumerate()
        {
            row.compatible(first, Route::PostedIndex)?;
            if row.known != first.known
                || row.raw != first.raw
                || row.admitted != first.admitted
                || row.act.id() != first.act.id()
                || !seen.insert(row.id())
            {
                return Err(Error::Replay);
            }
            let fpline_claim::FilingLocator::PageLine {
                page,
                column: Some(kind),
                ..
            } = &row.fact.key().cell.locator
            else {
                return Err(Error::Schema);
            };
            if page != "284.13.c"
                || !matches!(
                    (index == 0, kind.as_str()),
                    (true, "D" | "flat") | (false, "P" | "H" | "A" | "F")
                )
            {
                return Err(Error::Schema);
            }
        }
        Ok(())
    }
    pub(crate) fn value(&self) -> V {
        let mut rows = self
            .related
            .iter()
            .map(|r| r.id().as_str())
            .collect::<Vec<_>>();
        rows.sort_unstable();
        object([
            ("evidence", text("Reported")),
            ("grain", text("contract_path_detail")),
            ("ff", text(self.detail.id().as_str())),
            ("related", V::Array(rows.into_iter().map(text).collect())),
            ("mdq", opt(self.terms.mdq.as_ref(), Daily::canonical)),
            ("msq", opt(self.terms.msq.as_ref(), Amount::canonical)),
        ])
    }
}
