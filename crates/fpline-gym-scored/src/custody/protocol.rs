//! Immutable plan supplied by the custodian. One journal owns an entire
//! paired ensemble. It cannot be reopened with a different run population,
//! clock, reviewer, reservation contract, or scoring binary.
use super::*;
use authority::{Clock, Stamp, agent_commitment, public_key, verify_statement};

#[derive(Clone)]
pub(super) struct Arm {
    pub principal: String,
    pub build: Digest,
    pub config: Digest,
    pub estimate: BudgetSpec,
    pub remaining: BudgetSpec,
    pub runs: u32,
}

impl Arm {
    /// §30.5 charges the entire registered attempt. Each admitted
    /// episode still gets only the individual envelope in its spec.
    pub fn check_budget(&self) -> Result<BudgetSpec> {
        let charge = |per_run: u64, remaining: u64| {
            per_run
                .checked_mul(u64::from(self.runs))
                .filter(|&all| all <= remaining)
                .ok_or(Error::OverBudget)
        };
        let per = &self.estimate;
        let cap = &self.remaining;
        Ok(BudgetSpec {
            max_steps: charge(per.max_steps, cap.max_steps)?,
            max_tokens: charge(per.max_tokens, cap.max_tokens)?,
            max_wall_secs: charge(per.max_wall_secs, cap.max_wall_secs)?,
            max_tool_calls: charge(per.max_tool_calls, cap.max_tool_calls)?,
        })
    }
}

pub(super) struct Funding {
    board: String,
    schedule: Digest,
    slot: u64,
    minimum: u64,
    pub public: [u8; 32],
}

pub struct Plan {
    pub(super) pin: Digest,
    pub(super) task: String,
    pub(super) track: String,
    pub(super) campaign: String,
    pub(super) lane: Lane,
    pub(super) window: String,
    pub(super) ensemble: Digest,
    pub(super) release: Digest,
    pub(super) scorer: Digest,
    pub(super) battery: Digest,
    pub(super) clock: Clock,
    pub(super) reviewer: [u8; 32],
    pub(super) recipient: String,
    pub(super) arms: BTreeMap<String, Arm>,
    gateways: BTreeMap<u32, String>,
    pub(super) events: BTreeSet<String>,
    pub(super) funding: Option<Funding>,
}

impl Plan {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let v = parse(bytes).map_err(|_| Error::Invalid)?;
        v.keys(&[
            "schema",
            "campaign",
            "task",
            "track",
            "lane",
            "window",
            "ensemble",
            "release",
            "scorer",
            "battery",
            "clock",
            "reviewer",
            "recipient",
            "arms",
            "events",
            "funding",
        ])?;
        check(v.text("schema")? == "fpline.scorer.plan/1", Error::Invalid)?;
        let lane = Lane::parse(v.text("lane")?)?;
        let funding = match v.field("funding")? {
            V::Null => None,
            f => {
                check(lane == Lane::Confirmation, Error::Lane)?;
                f.keys(&["key", "board", "schedule", "slot", "minimum"])?;
                let minimum = f.unsigned("minimum")?;
                check(minimum != 0, Error::Unfunded)?;
                Some(Funding {
                    board: f.id("board")?.into(),
                    public: public_key(f.text("key")?)?,
                    schedule: f.hash("schedule")?,
                    slot: f.unsigned("slot")?,
                    minimum,
                })
            }
        };
        let campaign = v.id("campaign")?;
        let track = v.id("track")?;
        check(
            campaign.starts_with("cmp_")
                && campaign.len() > 4
                && track.starts_with("TRK-")
                && track.len() > 4,
            Error::Invalid,
        )?;
        let mut arms = BTreeMap::new();
        let mut gateways = BTreeMap::new();
        let mut total = 0_u64;
        for a in v.rows("arms")? {
            a.keys(&[
                "principal",
                "gateway_uid",
                "agent",
                "config",
                "estimate",
                "remaining",
                "runs",
            ])?;
            let principal = a.id("principal")?.to_owned();
            let uid = u32::try_from(a.unsigned("gateway_uid")?).map_err(|_| Error::Invalid)?;
            check(
                uid > 0 && gateways.insert(uid, principal.clone()).is_none(),
                Error::Invalid,
            )?;
            let runs = a.unsigned("runs")?;
            check((1..=32).contains(&runs), Error::Invalid)?;
            total = total.checked_add(runs).ok_or(Error::Invalid)?;
            check(total <= 256, Error::Invalid)?;
            let arm = Arm {
                principal: principal.clone(),
                build: a.hash("agent")?,
                config: a.hash("config")?,
                estimate: BudgetSpec::from_json(a.field("estimate")?, "estimate")?,
                remaining: BudgetSpec::from_json(a.field("remaining")?, "remaining")?,
                runs: runs as u32,
            };
            check(
                arm.estimate.max_steps > 0
                    && arm.estimate.max_wall_secs > 0
                    && arms.insert(principal, arm).is_none(),
                Error::Invalid,
            )?;
        }
        // The comparison contract is common across confirmation arms.
        // Account balances may differ, allowances for an episode may not.
        if lane == Lane::Confirmation
            && let Some(first) = arms.values().next()
        {
            check(
                arms.values()
                    .all(|arm| arm.estimate == first.estimate && arm.runs == first.runs),
                Error::OverBudget,
            )?;
        }
        let mut events = BTreeSet::new();
        for e in v.rows("events")? {
            let id = e.as_str().ok_or(Error::Invalid)?;
            check(token(id) && events.insert(id.to_owned()), Error::Invalid)?;
        }
        check(
            !arms.is_empty() && (1..=1024).contains(&events.len()),
            Error::Invalid,
        )?;
        let clock = Clock::parse(v.field("clock")?)?;
        let reviewer = public_key(v.text("reviewer")?)?;
        check(
            clock.key != reviewer
                && funding
                    .as_ref()
                    .is_none_or(|f| f.public != clock.key && f.public != reviewer),
            Error::Invalid,
        )?;
        Ok(Self {
            pin: content(&v)?,
            task: v.id("task")?.into(),
            track: track.into(),
            campaign: campaign.into(),
            lane,
            window: v.id("window")?.into(),
            ensemble: v.hash("ensemble")?,
            release: v.hash("release")?,
            scorer: v.hash("scorer")?,
            battery: v.hash("battery")?,
            clock,
            reviewer,
            recipient: v.id("recipient")?.into(),
            arms,
            gateways,
            events,
            funding,
        })
    }

    pub fn scorer_build(&self) -> Digest {
        self.scorer
    }
    pub fn digest(&self) -> Digest {
        self.pin
    }
    /// A restarted host cannot rotate an arm's OS identity in arguments.
    pub fn verify_gateways(&self, supplied: &BTreeMap<u32, String>) -> Result<()> {
        check(supplied == &self.gateways, Error::Foreign)
    }

    pub(super) fn arm(&self, principal: &str) -> Result<&Arm> {
        self.arms.get(principal).ok_or(Error::Foreign)
    }

    pub(super) fn freeze(&self, principal: &str, args: &V) -> Result<FrozenArm> {
        let arm = self.arm(principal)?;
        args.keys(&["agent", "committed_at", "time_receipt"])?;
        check(args.hash("agent")? == arm.build, Error::Freeze)?;
        let at = args.unsigned("committed_at")?;
        let commitment = agent_commitment(arm.build, arm.config, at);
        let stamp = self.clock.verify(commitment, args.text("time_receipt")?)?;
        check(at > 0 && stamp.earliest >= at, Error::Clock)?;
        Ok(FrozenArm {
            commitment,
            stamp,
            request: content(args)?,
        })
    }

    pub(super) fn attempt(&self, frozen: &BTreeMap<String, FrozenArm>) -> Result<Digest> {
        check(frozen.len() == self.arms.len(), Error::Freeze)?;
        let mut rows = vec![];
        for name in self.arms.keys() {
            let f = frozen.get(name).ok_or(Error::Freeze)?;
            rows.push(obj([
                ("principal", V::string(name)),
                ("commitment", pin(f.commitment)),
                ("timestamp", pin(hash(&f.stamp.proof))),
            ]));
        }
        content(&obj([("plan", pin(self.pin)), ("arms", V::Array(rows))]))
    }

    /// No board writer or alpha arithmetic here. Require the independent
    /// signed, charged receipt for this exact attempt before accepting
    /// confirmation material. An unconfigured board cannot admit a draw.
    pub(super) fn funding(&self, attempt: Digest, r: &V, after: u64) -> Result<Reservation> {
        let contract = self.funding.as_ref().ok_or(Error::Unfunded)?;
        let verify = || -> Result<Reservation> {
            r.keys(&["body", "signature"])?;
            let b = r.field("body")?;
            b.keys(&[
                "board",
                "schedule",
                "slot",
                "attempt",
                "allowance",
                "minimum",
                "charged_at",
                "receipt",
            ])?;
            verify_statement(
                &contract.public,
                b"FPLINE-GYM-RESERVATION-V1\0",
                b,
                r.text("signature")?,
                Error::Unfunded,
            )?;
            let charged = b.unsigned("charged_at")?;
            check(
                b.id("board")? == contract.board
                    && b.hash("schedule")? == contract.schedule
                    && b.unsigned("slot")? == contract.slot
                    && b.hash("attempt")? == attempt
                    && b.unsigned("minimum")? == contract.minimum
                    && b.unsigned("allowance")? >= contract.minimum
                    && charged > after,
                Error::Unfunded,
            )?;
            b.hash("receipt")?;
            Ok(Reservation {
                digest: content(r)?,
                charged,
            })
        };
        verify().map_err(|_| Error::Unfunded)
    }
}

#[derive(Clone)]
pub(super) struct FrozenArm {
    pub request: Digest,
    pub commitment: Digest,
    pub stamp: Stamp,
}
#[derive(Clone, Copy)]
pub(super) struct Reservation {
    pub digest: Digest,
    pub charged: u64,
}
