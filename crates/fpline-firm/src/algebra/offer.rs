//! Capacity release under 18 CFR 284.8, as an automaton with two branches.
//!
//! Which rule applies is settled first: whether an exemption from bidding is
//! proven, and whether the maximum rate caps this release. Only then are rates
//! compared. Offer notice, acquisition, contracting and first nomination are
//! separate instants.
use super::*;

/// An amount for a stated billing determinant, such as one Dth-day reserved.
/// Amounts for different determinants are never compared.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Charge {
    pub usd: Q,
    pub per: ScopeId,
}
impl Charge {
    pub(super) fn against(&self, other: &Self) -> Result<Ordering> {
        if self.per != other.per {
            return Err(Error::Support);
        }
        Ok(cmp_rational(self.usd, other.usd))
    }
    fn plus(&self, other: &Self) -> Result<Self> {
        if self.per != other.per {
            return Err(Error::Support);
        }
        Ok(Self {
            usd: plus(self.usd, other.usd)?,
            per: self.per.clone(),
        })
    }
    fn value(&self) -> V {
        object([("usd", number(self.usd)), ("per", text(self.per.as_str()))])
    }
}

/// The filed maximum recourse rate of one schedule, with its tariff source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MaximumRate {
    pub charge: Charge,
    pub schedule: ScopeId,
    pub clause: ClauseId,
    pub source: SourceIdentity,
    pub effective: TimeInterval,
}

/// The maximum in effect for a schedule at an instant. Without exactly one the
/// cap cannot be applied, so the caller's operation is refused (201).
pub fn maximum<'a>(
    filed: &'a [MaximumRate],
    schedule: &ScopeId,
    at: Instant,
) -> Result<&'a MaximumRate> {
    let mut found = filed
        .iter()
        .filter(|m| &m.schedule == schedule && m.effective.contains(at));
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one),
        _ => Err(Error::Unavailable),
    }
}

/// An asset manager's duty to deliver gas to, or buy it from, the releasing
/// shipper (284.8(h)(3)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetManagement {
    pub agreement: LegalFactId,
    /// The daily volume the releasing shipper may call on.
    pub daily_call: Q,
    /// Days the duty covers in each twelve-month period of the release, the
    /// last of which may be shorter.
    pub days_covered: Vec<i64>,
}
impl AssetManagement {
    /// At least 155 days of every twelve-month period, or the whole of a
    /// shorter release; a stub period after the first year needs 5/12 of it.
    fn proven(&self, daily: Q, term: &Term) -> Result<bool> {
        if less(self.daily_call, daily) {
            return Ok(false);
        }
        let mut start = term.from();
        let mut covered = self.days_covered.iter();
        while start < term.until() {
            let year = add_months(start, 12)?;
            let end = year.min(term.until());
            let days = end.unix_days() - start.unix_days();
            let needed = if end == year || start == term.from() {
                days.min(155)
            } else {
                (5 * days + 11) / 12
            };
            match covered.next() {
                Some(have) if *have >= needed && *have <= days => {}
                _ => return Ok(false),
            }
            start = end;
        }
        Ok(covered.next().is_none())
    }
}

/// A claimed exemption from bidding (284.8(h)(1)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Exemption {
    /// (i): to an asset manager.
    AssetManager(AssetManagement),
    /// (ii): to a marketer in a state-approved retail access program.
    RetailAccess {
        program: LegalFactId,
        participant: ScopeId,
    },
    /// (iii): for more than one year at the maximum rate.
    LongAtMaximum,
    /// (iv): for 31 days or less.
    Short,
}

/// The earlier release a short release would continue (284.8(h)(2)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Earlier {
    pub releasing: ScopeId,
    pub replacement: ScopeId,
    /// The first gas day after the earlier release.
    pub until: CivilDate,
    pub used_short_exemption: bool,
}

/// How the tariff ranks bids that differ in term or quantity (284.8(e)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AwardRule {
    /// Rate alone. Bids for other terms or quantities have no ranking here.
    HighestRate(ClauseId),
    /// Rate times quantity times days.
    TotalRevenue(ClauseId),
}

/// The releasing shipper's terms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    /// Names this release. Carrying it out twice makes one right.
    pub key: ScopeId,
    pub right: RuntimeId,
    pub contract: ContractId,
    pub releasing: ScopeId,
    pub designated: Option<ScopeId>,
    pub schedule: ScopeId,
    pub daily: Q,
    pub term: Term,
    pub recall: Option<RecallTerms>,
    /// The designated shipper's rate, or the least the releaser accepts.
    pub rate: Charge,
    /// Anything else of value passing between the two shippers.
    pub consideration: Option<Charge>,
    pub exemption: Option<Exemption>,
    pub earlier: Option<Earlier>,
    pub award: AwardRule,
    /// The shortest posting the tariff treats as a reasonable period.
    pub posting_seconds: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bid {
    pub bidder: ScopeId,
    pub rate: Charge,
    pub daily: Q,
    pub days: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Branch {
    Bidding,
    Exempt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Stage {
    Draft,
    Noticed,
    Posted,
    BidsClosed,
    NoBids,
    Awarded,
    Designated,
    Notified,
    Contracted,
    Active,
    Recalled,
    Expired,
    Withdrawn,
}
impl Stage {
    pub const fn is_final(self) -> bool {
        matches!(self, Self::NoBids | Self::Expired | Self::Withdrawn)
    }
    /// The replacement shipper holds the capacity.
    pub const fn is_acquired(self) -> bool {
        matches!(
            self,
            Self::Awarded | Self::Notified | Self::Contracted | Self::Active | Self::Recalled
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Step {
    Notice,
    Post,
    Close,
    Award,
    FindNoBids,
    Designate,
    Notify,
    Contract,
    Start,
    Recall,
    Expire,
    Withdraw,
}

/// Every permitted change of stage. Contracting is never a condition of
/// starting service (284.12(b)(1)(ii)(A)), so both routes to `Active` exist.
pub const RELEASE_EDGES: &[(Stage, Step, Stage)] = &[
    (Stage::Draft, Step::Notice, Stage::Noticed),
    (Stage::Noticed, Step::Post, Stage::Posted),
    (Stage::Posted, Step::Close, Stage::BidsClosed),
    (Stage::BidsClosed, Step::Award, Stage::Awarded),
    (Stage::BidsClosed, Step::FindNoBids, Stage::NoBids),
    (Stage::Draft, Step::Designate, Stage::Designated),
    (Stage::Designated, Step::Notify, Stage::Notified),
    (Stage::Awarded, Step::Contract, Stage::Contracted),
    (Stage::Notified, Step::Contract, Stage::Contracted),
    (Stage::Awarded, Step::Start, Stage::Active),
    (Stage::Notified, Step::Start, Stage::Active),
    (Stage::Contracted, Step::Start, Stage::Active),
    (Stage::Active, Step::Contract, Stage::Active),
    (Stage::Active, Step::Recall, Stage::Recalled),
    (Stage::Recalled, Step::Recall, Stage::Recalled),
    (Stage::Recalled, Step::Contract, Stage::Recalled),
    (Stage::Active, Step::Expire, Stage::Expired),
    (Stage::Recalled, Step::Expire, Stage::Expired),
    (Stage::Draft, Step::Withdraw, Stage::Withdrawn),
    (Stage::Noticed, Step::Withdraw, Stage::Withdrawn),
    (Stage::Posted, Step::Withdraw, Stage::Withdrawn),
    (Stage::BidsClosed, Step::Withdraw, Stage::Withdrawn),
    (Stage::Designated, Step::Withdraw, Stage::Withdrawn),
];

/// One release from draft to expiry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    offer: Offer,
    /// The cap, where one applies. `None` is a decided waiver.
    cap: Option<MaximumRate>,
    branch: Branch,
    stage: Stage,
    trail: Vec<(Step, Instant)>,
    closes: Option<Instant>,
    replacement: Option<ScopeId>,
    rate: Option<Charge>,
    contract: Option<ContractId>,
    posted: Option<Instant>,
}

impl Release {
    /// Settle which rules apply. `notified` is the day the pipeline is told.
    pub fn draft(offer: Offer, filed: &[MaximumRate], notified: CivilDate) -> Result<Self> {
        if !offer.daily.is_positive() || offer.rate.usd.numerator() < 0 {
            return Err(Error::Support);
        }
        // 284.8(b)(2): one year or less, starting within a year of the notice.
        let waived =
            offer.term.at_most_months(12)? && offer.term.from() <= add_months(notified, 12)?;
        let start = offer.term.over().start();
        let mut exempt = false;
        let mut managed = false;
        match &offer.exemption {
            None => {}
            Some(Exemption::AssetManager(duty)) => {
                managed = offer.designated.is_some() && duty.proven(offer.daily, &offer.term)?;
                exempt = managed;
            }
            Some(Exemption::RetailAccess { participant, .. }) => {
                exempt = offer.designated.as_ref() == Some(participant);
            }
            Some(Exemption::LongAtMaximum) => {
                exempt = offer.designated.is_some()
                    && !offer.term.at_most_months(12)?
                    && maximum(filed, &offer.schedule, start)?
                        .charge
                        .against(&offer.rate)?
                        == Ordering::Equal;
            }
            Some(Exemption::Short) => {
                exempt = offer.designated.is_some() && offer.term.days() <= 31;
                if let (true, Some(earlier)) = (exempt, &offer.earlier)
                    && earlier.used_short_exemption
                    && earlier.releasing == offer.releasing
                    && Some(&earlier.replacement) == offer.designated.as_ref()
                    && offer.term.from()
                        < earlier
                            .until
                            .checked_add_days(28)
                            .map_err(|_| Error::Support)?
                {
                    return Err(Error::Hiatus);
                }
            }
        }
        let cap = if waived {
            None
        } else {
            Some(maximum(filed, &offer.schedule, start)?.clone())
        };
        let release = Self {
            branch: if exempt {
                Branch::Exempt
            } else {
                Branch::Bidding
            },
            cap,
            stage: Stage::Draft,
            trail: Vec::new(),
            closes: None,
            replacement: None,
            rate: None,
            contract: None,
            posted: None,
            offer,
        };
        // Only a proven asset manager's other consideration sits outside the cap.
        let paid = match &release.offer.consideration {
            Some(other) if !managed => release.offer.rate.plus(other)?,
            _ => release.offer.rate.clone(),
        };
        release.within_cap(&paid)?;
        Ok(release)
    }

    pub fn offer(&self) -> &Offer {
        &self.offer
    }
    pub const fn branch(&self) -> Branch {
        self.branch
    }
    pub const fn stage(&self) -> Stage {
        self.stage
    }
    pub fn cap(&self) -> Option<&MaximumRate> {
        self.cap.as_ref()
    }
    pub fn rate(&self) -> Option<&Charge> {
        self.rate.as_ref()
    }
    pub fn trail(&self) -> &[(Step, Instant)] {
        &self.trail
    }

    fn within_cap(&self, rate: &Charge) -> Result<()> {
        match &self.cap {
            Some(cap) if rate.against(&cap.charge)? == Ordering::Greater => Err(Error::AboveCap),
            _ => Ok(()),
        }
    }

    fn step(&self, step: Step, at: Instant) -> Result<Self> {
        if self.trail.last().is_some_and(|(_, last)| at < *last) {
            return Err(Error::Future);
        }
        let to = RELEASE_EDGES
            .iter()
            .find(|(from, by, _)| *from == self.stage && *by == step)
            .map(|(_, _, to)| *to);
        let Some(to) = to else {
            return Err(match step {
                Step::Award | Step::Designate | Step::Notify if !self.stage.is_final() => {
                    Error::Unposted
                }
                Step::Withdraw => Error::Authority,
                _ => Error::Support,
            });
        };
        let mut next = self.clone();
        next.stage = to;
        next.trail.push((step, at));
        Ok(next)
    }

    /// The releasing shipper's notice of a biddable release (284.8(c)).
    pub fn notice(&self, at: Instant) -> Result<Self> {
        if self.branch == Branch::Exempt {
            return Err(Error::Support);
        }
        self.step(Step::Notice, at)
    }
    /// The pipeline posts the offer for a reasonable period (284.8(d)).
    pub fn post(&self, at: Instant, closes: Instant) -> Result<Self> {
        let mut next = self.step(Step::Post, at)?;
        let open = closes.checked_seconds_since(at).map_err(clock)?;
        if open <= 0 || open < self.offer.posting_seconds {
            return Err(Error::Unposted);
        }
        next.closes = Some(closes);
        next.posted = Some(at);
        Ok(next)
    }
    pub fn close(&self, at: Instant) -> Result<Self> {
        if self.closes.is_some_and(|c| at < c) {
            return Err(Error::Unposted);
        }
        self.step(Step::Close, at)
    }

    /// Award to the highest qualifying bid, or to the designated shipper when
    /// it offers as much (284.8(e)). The award is the acquisition.
    pub fn award(&self, at: Instant, bids: &[Bid], to: &ScopeId) -> Result<Self> {
        let mut next = self.step(Step::Award, at)?;
        let winner = bids
            .iter()
            .find(|b| &b.bidder == to)
            .ok_or(Error::NotHighestBid)?;
        self.within_cap(&winner.rate)?;
        if !self.qualifies(winner)? {
            return Err(Error::NotHighestBid);
        }
        let score = self.score(winner)?;
        for bid in bids {
            if !self.qualifies(bid)? || self.within_cap(&bid.rate).is_err() {
                continue;
            }
            let better = match cmp_rational(self.score(bid)?, score) {
                Ordering::Greater => true,
                Ordering::Equal => {
                    Some(&bid.bidder) == self.offer.designated.as_ref() && &bid.bidder != to
                }
                Ordering::Less => false,
            };
            if better {
                return Err(Error::NotHighestBid);
            }
        }
        next.replacement = Some(to.clone());
        next.rate = Some(winner.rate.clone());
        Ok(next)
    }
    fn qualifies(&self, bid: &Bid) -> Result<bool> {
        Ok(bid.rate.against(&self.offer.rate)? != Ordering::Less
            && bid.daily.is_positive()
            && !less(self.offer.daily, bid.daily)
            && (1..=self.offer.term.days()).contains(&bid.days))
    }
    fn score(&self, bid: &Bid) -> Result<Q> {
        match self.offer.award {
            AwardRule::HighestRate(_) => {
                if bid.daily != self.offer.daily || bid.days != self.offer.term.days() {
                    return Err(Error::Unavailable);
                }
                Ok(bid.rate.usd)
            }
            AwardRule::TotalRevenue(_) => times(times(bid.rate.usd, bid.daily)?, whole(bid.days)),
        }
    }
    /// The window closed without a bid that meets the terms.
    pub fn no_bids(&self, at: Instant, bids: &[Bid]) -> Result<Self> {
        for bid in bids {
            if self.qualifies(bid)? && self.within_cap(&bid.rate).is_ok() {
                return Err(Error::NotHighestBid);
            }
        }
        self.step(Step::FindNoBids, at)
    }

    /// The exempt branch: designation, then notice to the pipeline, which is
    /// the acquisition. A biddable release that tries it is unposted (722).
    pub fn designate(&self, at: Instant) -> Result<Self> {
        if self.branch == Branch::Bidding {
            return Err(Error::Unposted);
        }
        self.step(Step::Designate, at)
    }
    pub fn notify(&self, at: Instant) -> Result<Self> {
        let mut next = self.step(Step::Notify, at)?;
        next.replacement.clone_from(&self.offer.designated);
        next.rate = Some(self.offer.rate.clone());
        Ok(next)
    }

    /// The pipeline's contract with the replacement shipper.
    pub fn contracted(&self, at: Instant, contract: ContractId) -> Result<Self> {
        if self.contract.is_some() {
            return Err(Error::Supersession);
        }
        let mut next = self.step(Step::Contract, at)?;
        next.contract = Some(contract);
        Ok(next)
    }
    pub fn start(&self, at: Instant) -> Result<Self> {
        if at < self.offer.term.over().start() {
            return Err(Error::Future);
        }
        self.step(Step::Start, at)
    }
    pub fn recalled(&self, at: Instant) -> Result<Self> {
        if self.offer.recall.is_none() {
            return Err(Error::Authority);
        }
        self.step(Step::Recall, at)
    }
    pub fn expired(&self, at: Instant) -> Result<Self> {
        if at < self.offer.term.over().end() {
            return Err(Error::Future);
        }
        self.step(Step::Expire, at)
    }
    /// Possible from every stage before acquisition, and from none after it.
    pub fn withdraw(&self, at: Instant) -> Result<Self> {
        self.step(Step::Withdraw, at)
    }

    /// When the replacement shipper acquired the capacity.
    pub fn acquired(&self) -> Option<Instant> {
        self.trail
            .iter()
            .find(|(s, _)| matches!(s, Step::Award | Step::Notify))
            .map(|(_, at)| *at)
    }
    pub(super) fn acquired_by(&self) -> Result<&ScopeId> {
        self.replacement
            .as_ref()
            .filter(|_| self.stage.is_acquired())
            .ok_or(Error::Unposted)
    }
    pub fn contract(&self) -> Option<&ContractId> {
        self.contract.as_ref()
    }
    /// A required contract is due one hour after the pipeline is told.
    pub fn contract_due(&self) -> Result<Option<Instant>> {
        self.acquired()
            .map(|at| at.checked_add_seconds(3600).map_err(clock))
            .transpose()
    }
    /// The earliest cycle the replacement shipper may nominate in. It depends
    /// on the acquisition alone, whatever has become of the contract.
    pub fn first_nomination<'a>(&self, cycles: &'a [CycleSchedule]) -> Option<&'a CycleSchedule> {
        let acquired = self.acquired()?;
        cycles
            .iter()
            .filter(|c| {
                c.nominations() >= acquired
                    && c.flow_start() >= self.offer.term.over().start()
                    && c.flow_start() < self.offer.term.over().end()
            })
            .min_by_key(|c| (c.nominations(), c.flow_start()))
    }

    /// The first nomination deadline once the release has commenced. An exempt
    /// release has to be posted by then (284.8(h)(1)(v)).
    pub fn posting_due(&self, cycles: &[CycleSchedule]) -> Option<Instant> {
        cycles
            .iter()
            .map(CycleSchedule::nominations)
            .filter(|at| *at >= self.offer.term.over().start())
            .min()
    }
    pub fn post_exempt(&self, at: Instant, cycles: &[CycleSchedule]) -> Result<Self> {
        if self.branch == Branch::Bidding || !self.stage.is_acquired() {
            return Err(Error::Unposted);
        }
        let due = self.posting_due(cycles).ok_or(Error::Unavailable)?;
        if at > due {
            return Err(Error::Unposted);
        }
        let mut next = self.clone();
        next.posted = Some(at);
        Ok(next)
    }
    pub const fn posted(&self) -> Option<Instant> {
        self.posted
    }

    /// What the releasing shipper still owes for a billing period, after the
    /// replacement shipper's payments net of the marketing fee (284.8(f)).
    /// Its own contract, and the duty to pay under it, stay in force.
    pub fn owed(&self, reservation: &Charge, proceeds: &Charge, fee: &Charge) -> Result<Charge> {
        self.acquired_by()?;
        if fee.against(proceeds)? == Ordering::Greater || proceeds.per != reservation.per {
            return Err(Error::Support);
        }
        Ok(Charge {
            usd: minus(reservation.usd, minus(proceeds.usd, fee.usd)?)?,
            per: reservation.per.clone(),
        })
    }

    /// What this release does, apart from how far it has got. A repeated
    /// release with the same key must have the same identity.
    pub(super) fn identity(&self) -> Result<Digest> {
        let o = &self.offer;
        pin(&object([
            ("schema", text("fpline.capacity-release/1")),
            ("key", text(o.key.as_str())),
            ("right", text(o.right.as_str())),
            ("releasing", text(o.releasing.as_str())),
            ("replacement", text(self.acquired_by()?.as_str())),
            ("schedule", text(o.schedule.as_str())),
            ("daily", number(o.daily)),
            ("term", o.term.value()),
            (
                "recall",
                o.recall.as_ref().map_or(V::Null, RecallTerms::value),
            ),
            ("rate", self.rate.as_ref().map_or(V::Null, Charge::value)),
        ]))
    }
}
