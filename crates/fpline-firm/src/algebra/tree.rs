//! Rights, their release trees, and the operations of section 16.3.2.
//!
//! `E` is what a right holds on each directed segment; what it may still
//! exercise is `E` less its active children's. Every operation returns a new
//! state only after that remainder is nonnegative everywhere (INV-CAP-01) and
//! each derived right has its one parent (INV-CAP-02).
use super::*;
use std::sync::Arc;

/// Scheduling priority (16.3.3). Interruptible and overrun service are listed
/// for the scheduler; neither is a capacity right, so no holding carries them.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Priority {
    PrimaryFirm,
    SecondaryInPath,
    SecondaryOutOfPath,
    Interruptible,
    AuthorizedOverrun,
}
impl Priority {
    pub const fn code(self) -> &'static str {
        match self {
            Self::PrimaryFirm => "PF",
            Self::SecondaryInPath => "SIP",
            Self::SecondaryOutOfPath => "SOP",
            Self::Interruptible => "IT",
            Self::AuthorizedOverrun => "AOT",
        }
    }
    pub const fn is_capacity_right(self) -> bool {
        !matches!(self, Self::Interruptible | Self::AuthorizedOverrun)
    }
}

/// One movement from a receipt point to a delivery point.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct Combination {
    pub receipt: PointId,
    pub delivery: PointId,
    pub path: Vec<Directed>,
}
impl Combination {
    fn value(&self) -> V {
        object([
            ("receipt", text(self.receipt.as_str())),
            ("delivery", text(self.delivery.as_str())),
            (
                "path",
                V::Array(self.path.iter().map(Directed::value).collect()),
            ),
        ])
    }
}

/// A segment between two neighbouring points, with the design capacity filed
/// for each direction. Forward runs from `from` to `to`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Segment {
    pub from: PointId,
    pub to: PointId,
    pub forward: Steps,
    pub reverse: Steps,
}

/// A limit several segments share, such as one compressor station's power:
/// the rights using any of them may not together exceed it.
#[derive(Clone, Eq, PartialEq)]
pub struct SharedLimit {
    pub across: BTreeSet<Directed>,
    pub most: Q,
}

/// A deliverability envelope (`dve_`): the movements qualified under stated
/// design conditions, and the limits they share.
#[derive(Clone, Eq, PartialEq)]
pub struct Envelope {
    pub effective: TimeInterval,
    pub conditions: ScopeId,
    pub combinations: BTreeSet<Combination>,
    pub shared: Vec<SharedLimit>,
}

/// Whether a forward haul and a back haul may together exceed the contract
/// quantity at the point where they meet (OPEN-CAP-2: the tariff decides).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Overlap {
    pub clause: ClauseId,
    pub allowed: bool,
}

/// One pipeline's segments, declared envelopes and tariff parameters.
#[derive(Clone, Eq, PartialEq)]
pub struct System {
    pub unit: PostedUnit,
    pub basis: TimeBasis,
    pub calendar: GasDayCalendar,
    pub segments: BTreeMap<SegmentId, Segment>,
    pub envelopes: BTreeMap<RuntimeId, Envelope>,
    /// Points where the tariff's operating conditions rule segmentation out.
    pub inseparable: BTreeMap<PointId, ClauseId>,
    pub overlap: Option<Overlap>,
}
impl System {
    pub fn design(&self, s: &Directed) -> Result<&Steps> {
        let segment = self.segments.get(&s.segment).ok_or(Error::Support)?;
        Ok(match s.direction {
            Direction::Forward => &segment.forward,
            Direction::Reverse => &segment.reverse,
        })
    }

    /// The points a movement visits, in order. Refuses a path that is not a
    /// connected run of known segments from the receipt to the delivery.
    pub fn points(&self, c: &Combination) -> Result<Vec<PointId>> {
        let mut points = vec![c.receipt.clone()];
        let mut seen = BTreeSet::new();
        for step in &c.path {
            let segment = self.segments.get(&step.segment).ok_or(Error::Support)?;
            let (from, to) = match step.direction {
                Direction::Forward => (&segment.from, &segment.to),
                Direction::Reverse => (&segment.to, &segment.from),
            };
            if points.last() != Some(from) || !seen.insert(&step.segment) {
                return Err(Error::Support);
            }
            points.push(to.clone());
        }
        if c.path.is_empty() || points.last() != Some(&c.delivery) {
            return Err(Error::Support);
        }
        Ok(points)
    }

    fn own_calendar(&self, term: &Term) -> Result<()> {
        if term.calendar() == self.calendar.id() {
            Ok(())
        } else {
            Err(Error::DayBoundary)
        }
    }
}

/// Authority to construct and serve (NGA section 7), with what it covers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Certificate {
    pub order: LegalFactId,
    pub in_force: TimeInterval,
    pub covers: BTreeSet<SegmentId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Standing {
    /// New firm service. Each missing element is its own refusal.
    New {
        executed: Option<LegalFactId>,
        certificate: Option<Certificate>,
        envelope: Option<RuntimeId>,
    },
    /// A right read from a filing. It records what was sold and asserts no
    /// deliverability, so it is not screened and cites no envelope.
    Recorded(LegalFactId),
}

/// Everything `issue` needs to know about one contract path.
#[derive(Clone, Eq, PartialEq)]
pub struct Grant {
    pub contract: ContractId,
    pub schedule: ScopeId,
    pub holder: ScopeId,
    pub jurisdiction: JurisdictionalBasis,
    pub agreement: Agreement,
    pub unit: PostedUnit,
    pub basis: TimeBasis,
    pub term: Term,
    /// Daily quantity by season, inside `term`.
    pub daily: Vec<(Term, Q)>,
    pub primary: Combination,
    pub secondary: BTreeSet<Combination>,
    pub profile: Profile,
    pub standing: Standing,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Origin {
    Issued {
        agreement: LegalFactId,
    },
    Recorded(LegalFactId),
    Segmented {
        at: PointId,
    },
    Released,
    Rereleased,
    Permanent {
        former: RuntimeId,
        consent: LegalFactId,
    },
    Continued {
        former: RuntimeId,
        clause: ClauseId,
    },
    Matched {
        former: RuntimeId,
        agreement: LegalFactId,
    },
}

/// The recall rights a release reserves. A right released onward keeps them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecallTerms {
    pub clause: ClauseId,
    pub cycles: BTreeSet<Cycle>,
    /// How long before the nomination deadline the holder must be told.
    pub notice_seconds: i64,
}
impl RecallTerms {
    pub(super) fn value(&self) -> V {
        object([
            ("clause", text(self.clause.as_str())),
            (
                "cycles",
                V::Array(self.cycles.iter().map(|c| text(c.code())).collect()),
            ),
            ("notice_seconds", text(self.notice_seconds)),
        ])
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Holding {
    pub(super) parent: Option<RuntimeId>,
    pub(super) origin: Origin,
    pub(super) contract: ContractId,
    pub(super) schedule: ScopeId,
    pub(super) holder: ScopeId,
    pub(super) jurisdiction: JurisdictionalBasis,
    pub(super) agreement: Agreement,
    pub(super) term: Term,
    pub(super) path: Combination,
    pub(super) entitlement: BTreeMap<Directed, Steps>,
    pub(super) uses: BTreeMap<Combination, Priority>,
    pub(super) envelope: Option<RuntimeId>,
    pub(super) profile: Profile,
    pub(super) recall: Option<RecallTerms>,
    /// The release that made this right, by its key and its content.
    pub(super) release: Option<(ScopeId, Digest)>,
    pub(super) ended: Option<Instant>,
}
impl Holding {
    pub fn parent(&self) -> Option<&RuntimeId> {
        self.parent.as_ref()
    }
    pub fn origin(&self) -> &Origin {
        &self.origin
    }
    pub fn contract(&self) -> &ContractId {
        &self.contract
    }
    pub fn schedule(&self) -> &ScopeId {
        &self.schedule
    }
    pub fn holder(&self) -> &ScopeId {
        &self.holder
    }
    pub fn agreement(&self) -> &Agreement {
        &self.agreement
    }
    pub fn term(&self) -> &Term {
        &self.term
    }
    pub fn path(&self) -> &Combination {
        &self.path
    }
    pub fn uses(&self) -> &BTreeMap<Combination, Priority> {
        &self.uses
    }
    pub fn envelope(&self) -> Option<&RuntimeId> {
        self.envelope.as_ref()
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn recall(&self) -> Option<&RecallTerms> {
        self.recall.as_ref()
    }
    /// When service ended under pregranted abandonment (284.221(d)(1)).
    pub const fn ended(&self) -> Option<Instant> {
        self.ended
    }
    pub fn entitlement(&self) -> &BTreeMap<Directed, Steps> {
        &self.entitlement
    }
    fn is_released(&self) -> bool {
        matches!(self.origin, Origin::Released | Origin::Rereleased)
    }

    fn value(&self) -> V {
        let origin = match &self.origin {
            Origin::Issued { agreement } => {
                object([("kind", text("issued")), ("agreement", text(agreement))])
            }
            Origin::Recorded(fact) => object([("kind", text("recorded")), ("fact", text(fact))]),
            Origin::Segmented { at } => {
                object([("kind", text("segmented")), ("at", text(at.as_str()))])
            }
            Origin::Released => object([("kind", text("released"))]),
            Origin::Rereleased => object([("kind", text("rereleased"))]),
            Origin::Permanent { former, consent } => object([
                ("kind", text("permanent")),
                ("former", text(former.as_str())),
                ("consent", text(consent)),
            ]),
            Origin::Continued { former, clause } => object([
                ("kind", text("continued")),
                ("former", text(former.as_str())),
                ("clause", text(clause.as_str())),
            ]),
            Origin::Matched { former, agreement } => object([
                ("kind", text("matched")),
                ("former", text(former.as_str())),
                ("agreement", text(agreement)),
            ]),
        };
        object([
            (
                "parent",
                self.parent.as_ref().map_or(V::Null, |p| text(p.as_str())),
            ),
            ("origin", origin),
            ("contract", text(self.contract.as_str())),
            ("schedule", text(self.schedule.as_str())),
            ("holder", text(self.holder.as_str())),
            ("jurisdictional_basis", text(self.jurisdiction.name())),
            ("agreement", self.agreement.value()),
            ("term", self.term.value()),
            ("path", self.path.value()),
            (
                "entitlement",
                V::Array(
                    self.entitlement
                        .iter()
                        .map(|(s, e)| object([("on", s.value()), ("daily", e.value())]))
                        .collect(),
                ),
            ),
            (
                "uses",
                V::Array(
                    self.uses
                        .iter()
                        .map(|(c, p)| object([("movement", c.value()), ("class", text(p.code()))]))
                        .collect(),
                ),
            ),
            (
                "envelope",
                self.envelope.as_ref().map_or(V::Null, |e| text(e.as_str())),
            ),
            ("profile", self.profile.value()),
            (
                "recall",
                self.recall.as_ref().map_or(V::Null, RecallTerms::value),
            ),
            (
                "release",
                self.release.as_ref().map_or(V::Null, |(key, digest)| {
                    object([("key", text(key.as_str())), ("identity", text(digest))])
                }),
            ),
            ("ended", self.ended.map_or(V::Null, instant)),
        ])
    }
}

/// A recall quantity. The two readings differ on the day of an intraday recall.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cut {
    /// The daily rate falls by this much from the cycle's flow instant.
    Rate(Q),
    /// Each gas day's total falls by this much. On the recall day the whole
    /// amount comes out of the hours that remain.
    DayTotal(Q),
}

/// A recall at one nomination opportunity (284.12(b)(1)(ii)(B)).
pub struct Recall<'a> {
    pub right: &'a RuntimeId,
    pub cycle: &'a CycleSchedule,
    pub told: Instant,
    pub cut: Cut,
    /// What the holder's schedule has already flowed by the flow instant.
    pub elapsed: &'a Elapsed,
    /// The gas-day total the holder has scheduled now.
    pub scheduled: Q,
    pub penalties: bool,
}

/// What the replacement shipper is told about a recall.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecallNotice {
    pub right: RuntimeId,
    pub holder: ScopeId,
    pub cycle: Cycle,
    pub effective: Instant,
    /// What the holder may still move on the recall day, and what went back.
    pub retained: Q,
    pub returned: Q,
    /// The current schedule no longer fits, so the holder must renominate.
    pub renominate: bool,
    pub penalties: bool,
}

/// The pipeline's agreement to a permanent release (284.8(f)).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Consent {
    pub agreed: Option<LegalFactId>,
    pub creditworthy: Option<LegalFactId>,
}

/// Why the pipeline may turn a request down.
#[derive(Clone, Eq, PartialEq)]
pub enum Denial {
    Sold { on: Directed, available: Q },
    NotQualified,
}

/// All rights on one system. Operations return the changed copy.
#[derive(Clone, Eq, PartialEq)]
pub struct Rights {
    pub(super) system: Arc<System>,
    pub(super) held: BTreeMap<RuntimeId, Holding>,
    /// Rights made so far, so two identical grants get different identities.
    made: u64,
}

type Exercisable = BTreeMap<Directed, Steps>;

impl Rights {
    pub fn new(system: System) -> Self {
        Self {
            system: Arc::new(system),
            held: BTreeMap::new(),
            made: 0,
        }
    }
    pub fn system(&self) -> &System {
        &self.system
    }
    pub fn iter(&self) -> impl Iterator<Item = (&RuntimeId, &Holding)> {
        self.held.iter()
    }
    pub fn get(&self, id: &RuntimeId) -> Result<&Holding> {
        self.held.get(id).ok_or(Error::Orphan)
    }
    pub fn canonical(&self) -> Result<Vec<u8>> {
        bytes(&object([
            ("schema", text("fpline.capacity-rights/1")),
            ("made", V::unsigned(self.made)),
            (
                "rights",
                V::Object(
                    self.held
                        .iter()
                        .map(|(id, h)| (id.as_str().to_owned(), h.value()))
                        .collect(),
                ),
            ),
        ]))
    }

    pub(super) fn add(&mut self, holding: Holding) -> Result<RuntimeId> {
        let digest = pin(&object([
            ("schema", text("fpline.capacity-position/1")),
            ("ordinal", V::unsigned(self.made)),
            ("right", holding.value()),
        ]))?;
        let id = RuntimeId::parse(&format!("cr_{digest}")).map_err(|_| Error::Replay)?;
        self.made = self.made.checked_add(1).ok_or(Error::Support)?;
        if self.held.insert(id.clone(), holding).is_some() {
            return Err(Error::Replay);
        }
        Ok(id)
    }

    fn children<'a>(&'a self, id: &'a RuntimeId) -> impl Iterator<Item = &'a Holding> {
        self.held
            .values()
            .filter(move |h| h.parent.as_ref() == Some(id))
    }

    /// `X_r`: what a right may still exercise or pass on, by segment.
    pub fn exercisable(&self, id: &RuntimeId) -> Result<Exercisable> {
        let mut left = self.get(id)?.entitlement.clone();
        for child in self.children(id) {
            take(&mut left, &child.entitlement)?;
        }
        Ok(left)
    }

    /// The gas-day totals a right may still move, or `None` where its hourly
    /// clause leaves the total of a day this long undecided.
    pub fn on(&self, id: &RuntimeId, day: &GasDay) -> Result<BTreeMap<Directed, Option<Q>>> {
        if day.calendar() != &self.system.calendar {
            return Err(Error::DayBoundary);
        }
        let profile = &self.get(id)?.profile;
        self.exercisable(id)?
            .into_iter()
            .map(|(s, x)| Ok((s, profile.day_limit(x.on(day)?, day)?)))
            .collect()
    }

    /// `X_r` for every right, in one pass.
    fn remaining(&self) -> Result<BTreeMap<&RuntimeId, Exercisable>> {
        let mut left: BTreeMap<&RuntimeId, Exercisable> = self
            .held
            .iter()
            .map(|(id, h)| (id, h.entitlement.clone()))
            .collect();
        for h in self.held.values() {
            if let Some(parent) = &h.parent {
                take(left.get_mut(parent).ok_or(Error::Orphan)?, &h.entitlement)?;
            }
        }
        Ok(left)
    }

    /// INV-CAP-01 and INV-CAP-02 over the whole state.
    pub fn verify(&self) -> Result<()> {
        if self
            .remaining()?
            .values()
            .any(|x| x.values().any(Steps::is_negative_anywhere))
        {
            return Err(Error::Oversubscribed);
        }
        Ok(())
    }

    /// Root entitlements on one directed segment.
    pub fn sold(&self, s: &Directed) -> Result<Steps> {
        self.held
            .values()
            .filter(|h| h.parent.is_none())
            .filter_map(|h| h.entitlement.get(s))
            .try_fold(Steps::default(), |sum, e| sum.plus(e))
    }

    /// Design capacity not yet sold. Negative where filed rights exceed it.
    pub fn available(&self, s: &Directed) -> Result<Steps> {
        self.system.design(s)?.minus(&self.sold(s)?)
    }

    /// INV-CAP-04: per directed segment, never a sum of path quantities.
    pub(super) fn screen(&self, path: &Combination) -> Result<()> {
        for s in &path.path {
            if self.available(s)?.is_negative_anywhere() {
                return Err(Error::Oversubscribed);
            }
        }
        Ok(())
    }

    /// INV-CAP-09: every authorized movement lies in the cited envelope, for
    /// the whole term, inside the limits its segments share.
    pub(super) fn qualified(&self, h: &Holding) -> Result<()> {
        let Some(id) = &h.envelope else {
            return Ok(());
        };
        let envelope = self.system.envelopes.get(id).ok_or(Error::Unavailable)?;
        if !envelope.effective.contains_interval(h.term.over())
            || h.uses.keys().any(|c| !envelope.combinations.contains(c))
        {
            return Err(Error::OutsideEnvelope);
        }
        self.shared(envelope)
    }

    fn shared(&self, envelope: &Envelope) -> Result<()> {
        for limit in &envelope.shared {
            if less(
                limit.most,
                self.load(limit)?.within(envelope.effective).most(),
            ) {
                return Err(Error::OutsideEnvelope);
            }
        }
        Ok(())
    }

    /// The most the held rights may together send through a shared limit.
    /// Gas on a contract's own path crosses its segments in series, so it
    /// counts once. A right that can also reach the limit by a secondary route
    /// may send everything it has left that way.
    fn load(&self, limit: &SharedLimit) -> Result<Steps> {
        let most = |x: Vec<&Steps>| {
            x.into_iter()
                .try_fold(Steps::default(), |most, q| most.larger(q))
        };
        let mut total = Steps::default();
        let mut along: BTreeMap<&RuntimeId, Exercisable> = BTreeMap::new();
        for (id, left) in self.remaining()? {
            let h = self.get(id)?;
            let strays = h
                .uses
                .keys()
                .flat_map(|c| &c.path)
                .any(|s| limit.across.contains(s) && !h.entitlement.contains_key(s));
            if strays {
                total = total.plus(&most(left.values().collect())?)?;
                continue;
            }
            let contract = along.entry(self.liable(id)?).or_default();
            for (s, q) in left {
                if limit.across.contains(&s) {
                    let flow = contract.entry(s).or_default();
                    *flow = flow.plus(&q)?;
                }
            }
        }
        for contract in along.values() {
            total = total.plus(&most(contract.values().collect())?)?;
        }
        Ok(total)
    }

    /// `issue`: a new root. The checks run in this order, and the first
    /// failure is the refusal.
    pub fn issue(&self, g: Grant) -> Result<(Self, RuntimeId)> {
        g.agreement.grammar(g.jurisdiction)?;
        if g.unit != self.system.unit {
            return Err(Error::Support);
        }
        same_support(&g.basis, &self.system.basis)?;
        self.system.own_calendar(&g.term)?;
        let mut pieces = Vec::with_capacity(g.daily.len());
        for (season, q) in &g.daily {
            self.system.own_calendar(season)?;
            if !q.is_positive() || !g.term.over().contains_interval(season.over()) {
                return Err(Error::Support);
            }
            pieces.push((season.over(), *q));
        }
        let daily = Steps::seasonal(pieces)?;
        self.system.points(&g.primary)?;
        let mut uses = BTreeMap::from([(g.primary.clone(), Priority::PrimaryFirm)]);
        for c in g.secondary {
            self.system.points(&c)?;
            let class = class_of(&g.primary, &c);
            uses.entry(c).or_insert(class);
        }
        let recorded = matches!(g.standing, Standing::Recorded(_));
        let (origin, envelope) = match g.standing {
            Standing::Recorded(fact) => (Origin::Recorded(fact), None),
            Standing::New {
                executed,
                certificate,
                envelope,
            } => {
                certificate
                    .filter(|c| {
                        c.in_force.contains_interval(g.term.over())
                            && uses
                                .keys()
                                .flat_map(|u| &u.path)
                                .all(|s| c.covers.contains(&s.segment))
                    })
                    .ok_or(Error::BeforeCertificate)?;
                let agreement = executed.ok_or(Error::Authority)?;
                let envelope = envelope
                    .filter(|e| self.system.envelopes.contains_key(e))
                    .ok_or(Error::Unavailable)?;
                (Origin::Issued { agreement }, Some(envelope))
            }
        };
        let holding = Holding {
            parent: None,
            origin,
            contract: g.contract,
            schedule: g.schedule,
            holder: g.holder,
            jurisdiction: g.jurisdiction,
            agreement: g.agreement,
            term: g.term,
            entitlement: g
                .primary
                .path
                .iter()
                .map(|s| (s.clone(), daily.clone()))
                .collect(),
            path: g.primary,
            uses,
            envelope,
            profile: g.profile,
            recall: None,
            release: None,
            ended: None,
        };
        self.root(holding, recorded)
    }

    /// Add a root, screened unless it only records a filing.
    pub(super) fn root(&self, holding: Holding, recorded: bool) -> Result<(Self, RuntimeId)> {
        let mut next = self.clone();
        let id = next.add(holding)?;
        let made = next.get(&id)?;
        if !recorded {
            next.screen(&made.path)?;
            next.qualified(made)?;
        }
        next.verify()?;
        Ok((next, id))
    }

    /// `segment`: split a path at an interior point (284.7(d)). The two parts
    /// share the remaining quantity's level, and nothing new is granted.
    pub fn segment(
        &self,
        id: &RuntimeId,
        at: &PointId,
        over: &Term,
    ) -> Result<(Self, [RuntimeId; 2])> {
        let whole = self.get(id)?;
        self.system.own_calendar(over)?;
        let cut = self.split(whole, at)?;
        if self.system.inseparable.contains_key(at) {
            return Err(Error::OutsideEnvelope);
        }
        let left = self.exercisable(id)?;
        let (first, second) = whole.path.path.split_at(cut);
        let part = |receipt: &PointId, delivery: &PointId, path: &[Directed]| -> Result<Holding> {
            let path = Combination {
                receipt: receipt.clone(),
                delivery: delivery.clone(),
                path: path.to_vec(),
            };
            let mut entitlement = BTreeMap::new();
            for s in &path.path {
                let x = left.get(s).ok_or(Error::Support)?;
                if !x.least(over.over()).is_positive() {
                    return Err(Error::Oversubscribed);
                }
                entitlement.insert(s.clone(), x.within(over.over()));
            }
            Ok(Holding {
                parent: Some(id.clone()),
                origin: Origin::Segmented { at: at.clone() },
                term: over.clone(),
                // One end is now the segmentation point, inside the old path.
                uses: BTreeMap::from([(path.clone(), Priority::SecondaryInPath)]),
                path,
                entitlement,
                release: None,
                ..whole.clone()
            })
        };
        let parts = [
            part(&whole.path.receipt, at, first)?,
            part(at, &whole.path.delivery, second)?,
        ];
        let mut next = self.clone();
        for p in &parts {
            next.qualified(p)?;
        }
        let [a, b] = parts;
        let ids = [next.add(a)?, next.add(b)?];
        next.verify()?;
        Ok((next, ids))
    }

    fn split(&self, h: &Holding, at: &PointId) -> Result<usize> {
        let points = self.system.points(&h.path)?;
        points
            .iter()
            .position(|p| p == at)
            .filter(|i| (1..points.len() - 1).contains(i))
            .ok_or(Error::Support)
    }

    /// Turning segmentation down is itself refused (726) unless the tariff's
    /// operating conditions rule it out at that point.
    pub fn deny_segmentation(&self, id: &RuntimeId, at: &PointId) -> Result<ClauseId> {
        self.split(self.get(id)?, at)?;
        self.system
            .inseparable
            .get(at)
            .cloned()
            .ok_or(Error::SegmentationRefused)
    }

    /// `flex`: authorize a secondary movement (284.221(g), (h)). `together` is
    /// the daily volume the holder plans over all its points.
    pub fn flex(&self, id: &RuntimeId, new: &Combination, together: Q) -> Result<(Self, Priority)> {
        let h = self.get(id)?;
        self.system.points(new)?;
        let left = self.exercisable(id)?;
        let most = left
            .values()
            .map(|x| x.least(h.term.over()))
            .reduce(smaller)
            .unwrap_or(Q::ZERO);
        if less(most, together) {
            return Err(Error::Oversubscribed);
        }
        if h.envelope.is_none() {
            return Err(Error::Unavailable);
        }
        self.overlap(id, h, new)?;
        let class = class_of(&h.path, new);
        let mut next = self.clone();
        let changed = next.held.get_mut(id).ok_or(Error::Orphan)?;
        let class = *changed.uses.entry(new.clone()).or_insert(class);
        next.qualified(next.get(id)?)?;
        next.verify()?;
        Ok((next, class))
    }

    /// Segments of one right never overlap in one direction. Two hauls that
    /// meet head-on at one delivery point are the tariff's question.
    fn overlap(&self, id: &RuntimeId, h: &Holding, new: &Combination) -> Result<()> {
        let (Origin::Segmented { .. }, Some(parent)) = (&h.origin, &h.parent) else {
            return Ok(());
        };
        let siblings = self.held.iter().filter(|(other, s)| {
            *other != id
                && s.parent.as_ref() == Some(parent)
                && matches!(s.origin, Origin::Segmented { .. })
                && s.term.over().intersection(h.term.over()).is_some()
        });
        for (_, sibling) in siblings {
            for used in sibling.uses.keys() {
                if used.path.iter().any(|s| new.path.contains(s)) {
                    return Err(Error::Oversubscribed);
                }
                if used.delivery == new.delivery {
                    let rule = self.system.overlap.as_ref().ok_or(Error::Unavailable)?;
                    if !rule.allowed {
                        return Err(Error::Oversubscribed);
                    }
                }
            }
        }
        Ok(())
    }

    /// `release`: pass capacity on through an acquired release. The releasing
    /// contract stays liable.
    pub fn release(&self, done: &Release) -> Result<(Self, RuntimeId)> {
        if self.under_release(&done.offer().right)? {
            return Err(Error::Orphan);
        }
        self.pass_on(done, Origin::Released)
    }

    /// `rerelease`: the replacement shipper passes on what it acquired, in
    /// whole or in part (284.8(b)(1)), still subject to any recall.
    pub fn rerelease(&self, done: &Release) -> Result<(Self, RuntimeId)> {
        if !self.under_release(&done.offer().right)? {
            return Err(Error::Orphan);
        }
        self.pass_on(done, Origin::Rereleased)
    }

    fn under_release(&self, id: &RuntimeId) -> Result<bool> {
        let mut h = self.get(id)?;
        loop {
            if h.is_released() {
                return Ok(true);
            }
            let Some(parent) = &h.parent else {
                return Ok(false);
            };
            h = self.get(parent)?;
        }
    }

    fn pass_on(&self, done: &Release, origin: Origin) -> Result<(Self, RuntimeId)> {
        let offer = done.offer();
        let from = self.get(&offer.right)?;
        self.system.own_calendar(&offer.term)?;
        if from.holder != offer.releasing || (from.recall.is_some() && offer.recall.is_none()) {
            return Err(Error::Authority);
        }
        if !offer.daily.is_positive() {
            return Err(Error::Support);
        }
        let holder = done.acquired_by()?.clone();
        let identity = done.identity()?;
        let same_key = self.held.iter().find_map(|(id, h)| {
            h.release
                .as_ref()
                .filter(|r| r.0 == offer.key)
                .map(|r| (id, r.1))
        });
        if let Some((id, before)) = same_key {
            return if before == identity {
                Ok((self.clone(), id.clone()))
            } else {
                Err(Error::KeyConflict)
            };
        }
        let flat = Steps::flat(offer.term.over(), offer.daily);
        let mut next = self.clone();
        let id = next.add(Holding {
            parent: Some(offer.right.clone()),
            origin,
            contract: done.contract().unwrap_or(&offer.contract).clone(),
            holder,
            term: offer.term.clone(),
            entitlement: from
                .path
                .path
                .iter()
                .map(|s| (s.clone(), flat.clone()))
                .collect(),
            recall: offer.recall.clone(),
            release: Some((offer.key.clone(), identity)),
            ended: None,
            ..from.clone()
        })?;
        next.verify()?;
        Ok((next, id))
    }

    /// `recall`: take released capacity back from one flow instant on. What
    /// was scheduled before that instant is untouched.
    pub fn recall(&self, r: &Recall<'_>) -> Result<(Self, RecallNotice)> {
        let h = self.get(r.right)?;
        if !self.under_release(r.right)? {
            return Err(Error::Orphan);
        }
        let day = r.cycle.day();
        if day.calendar() != &self.system.calendar {
            return Err(Error::DayBoundary);
        }
        same_day(r.elapsed.day(), day)?;
        let from = r.cycle.flow_start();
        if r.elapsed.at() != from {
            return Err(Error::DayBoundary);
        }
        let terms = h.recall.as_ref().ok_or(Error::Authority)?;
        let latest = r
            .cycle
            .nominations()
            .checked_add_seconds(-terms.notice_seconds)
            .map_err(clock)?;
        if !terms.cycles.contains(&r.cycle.cycle()) || r.told > latest {
            return Err(Error::Authority);
        }
        let end = h.term.over().end();
        if from < h.term.over().start() || from >= end {
            return Err(Error::Support);
        }
        let cut = r.cut.steps(from, end, day)?;
        let taken = cut.on(day)?;
        let mut retained: Option<Q> = None;
        for x in self.exercisable(r.right)?.values() {
            let left = minus(x.on(day)?, taken)?;
            retained = Some(retained.map_or(left, |q| smaller(q, left)));
        }
        let retained = retained.ok_or(Error::Support)?;
        if retained.numerator() < 0 {
            // More than the holder has left. What it passed on is recalled from
            // the next holder first.
            return Err(Error::Oversubscribed);
        }
        if less(retained, r.elapsed.quantity()) {
            return Err(Error::BelowEpsq);
        }
        let mut next = self.clone();
        let changed = next.held.get_mut(r.right).ok_or(Error::Orphan)?;
        for e in changed.entitlement.values_mut() {
            *e = e.minus(&cut)?;
        }
        next.verify()?;
        let notice = RecallNotice {
            right: r.right.clone(),
            holder: h.holder.clone(),
            cycle: r.cycle.cycle(),
            effective: from,
            retained,
            returned: taken,
            renominate: less(retained, r.scheduled),
            penalties: r.penalties,
        };
        Ok((next, notice))
    }

    /// `permanent`: the replacement shipper takes over the contract (284.8(f)).
    /// Every former ancestor gives the quantity up, so the roots' total on each
    /// segment is unchanged.
    pub fn permanent(&self, id: &RuntimeId, consent: &Consent) -> Result<Self> {
        let h = self.get(id)?;
        let Some(former) = h.parent.clone().filter(|_| h.is_released()) else {
            return Err(Error::Orphan);
        };
        let (Some(agreed), Some(_)) = (consent.agreed, consent.creditworthy) else {
            return Err(Error::Authority);
        };
        let moved = h.entitlement.clone();
        let mut next = self.clone();
        let mut above = Some(former.clone());
        while let Some(a) = above {
            let ancestor = next.held.get_mut(&a).ok_or(Error::Orphan)?;
            take(&mut ancestor.entitlement, &moved)?;
            above = ancestor.parent.clone();
        }
        let new = next.held.get_mut(id).ok_or(Error::Orphan)?;
        new.parent = None;
        new.recall = None;
        new.origin = Origin::Permanent {
            former,
            consent: agreed,
        };
        next.verify()?;
        Ok(next)
    }

    /// `expire`: service ends with the term, and abandonment is pregranted
    /// (284.221(d)(1)). A continuation is a new right, never a longer old one.
    pub fn expire(&self, id: &RuntimeId, now: Instant) -> Result<Self> {
        let end = self.get(id)?.term.over().end();
        if now < end {
            return Err(Error::Future);
        }
        let mut next = self.clone();
        let mut ending = vec![id.clone()];
        while let Some(one) = ending.pop() {
            ending.extend(
                self.held
                    .iter()
                    .filter(|(_, h)| h.parent.as_ref() == Some(&one))
                    .map(|(child, _)| child.clone()),
            );
            let h = next.held.get_mut(&one).ok_or(Error::Orphan)?;
            let stop = h.term.over().end();
            h.ended.get_or_insert(stop);
        }
        next.verify()?;
        Ok(next)
    }

    /// The right whose contract still answers to the pipeline for this one.
    pub fn liable(&self, id: &RuntimeId) -> Result<&RuntimeId> {
        let (mut id, mut h) = self.held.get_key_value(id).ok_or(Error::Orphan)?;
        while let Some(parent) = &h.parent {
            (id, h) = self.held.get_key_value(parent).ok_or(Error::Orphan)?;
        }
        Ok(id)
    }

    /// Posting less than what is available is withholding (284.13(d)(1)).
    pub fn post(&self, s: &Directed, over: TimeInterval, posted: Q) -> Result<()> {
        if less(posted, self.available(s)?.least(over)) {
            Err(Error::Withholding)
        } else {
            Ok(())
        }
    }

    /// Turning a request down is withholding (284.7(b)) unless the capacity is
    /// sold, or no envelope qualifies the movement.
    pub fn deny(&self, c: &Combination, over: TimeInterval, daily: Q) -> Result<Denial> {
        self.system.points(c)?;
        for s in &c.path {
            let available = larger(self.available(s)?.least(over), Q::ZERO);
            if less(available, daily) {
                return Ok(Denial::Sold {
                    on: s.clone(),
                    available,
                });
            }
        }
        for e in self.system.envelopes.values() {
            if e.effective.contains_interval(over)
                && e.combinations.contains(c)
                && self.fits(e, c, over, daily)?
            {
                return Err(Error::Withholding);
            }
        }
        Ok(Denial::NotQualified)
    }

    fn fits(&self, e: &Envelope, c: &Combination, over: TimeInterval, daily: Q) -> Result<bool> {
        for limit in e
            .shared
            .iter()
            .filter(|l| c.path.iter().any(|s| l.across.contains(s)))
        {
            let held = self.load(limit)?.within(over).most();
            if less(limit.most, plus(held, daily)?) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn take(from: &mut Exercisable, what: &BTreeMap<Directed, Steps>) -> Result<()> {
    for (s, q) in what {
        let left = from.get_mut(s).ok_or(Error::Oversubscribed)?;
        *left = left.minus(q)?;
    }
    Ok(())
}

/// Within the primary path when every directed step of the movement is.
fn class_of(primary: &Combination, c: &Combination) -> Priority {
    if c == primary {
        Priority::PrimaryFirm
    } else if c.path.iter().all(|s| primary.path.contains(s)) {
        Priority::SecondaryInPath
    } else {
        Priority::SecondaryOutOfPath
    }
}

impl Cut {
    fn steps(self, from: Instant, end: Instant, day: &GasDay) -> Result<Steps> {
        let (Self::Rate(q) | Self::DayTotal(q)) = self;
        if !q.is_positive() {
            return Err(Error::Support);
        }
        let midnight = day.span().end();
        match self {
            Self::DayTotal(_) if from > day.span().start() => {
                let today = span(from, midnight.min(end))?;
                let rate = ratio(
                    times(q, whole(day.duration_seconds()))?,
                    whole(today.seconds()),
                )?;
                let mut pieces = vec![(today, rate)];
                if midnight < end {
                    pieces.push((span(midnight, end)?, q));
                }
                Steps::seasonal(pieces)
            }
            _ => Ok(Steps::flat(span(from, end)?, q)),
        }
    }
}
