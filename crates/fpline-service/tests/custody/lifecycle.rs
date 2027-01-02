//! Authorization and real durable storage across scheduled crashes.
use super::{lab::*, *};
use fpline_gym_contract::{AccessView, OpaqueEpisodeId, SealReceipt, SimAlias};
use fpline_gym_scored::custody::verify_seal;
use fpline_service::gym_storage::EpisodeFiles;
use std::{collections::BTreeMap, io::Write, os::unix::fs::OpenOptionsExt};

struct Counted {
    calls: usize,
    source: OsEntropy,
}
impl Entropy for Counted {
    fn next(&mut self) -> Result<[u8; 32], Error> {
        self.calls += 1;
        self.source.next()
    }
}
type Engine = Custody<PrivateJournal>;

struct Lab {
    root: PathBuf,
    plan: V,
    signer: [u8; 32],
    issuers: Issuers,
    entropy: Counted,
    runs: u64,
}
impl Lab {
    fn new(runs: u64) -> Self {
        let mut source = OsEntropy::open().unwrap();
        let issuers = Issuers::fresh(&mut source);
        let plan = issuers.plan(hash(b"lab scorer"), runs, 12001);
        Self {
            root: scratch(),
            signer: source.next().unwrap(),
            plan,
            issuers,
            entropy: Counted { calls: 0, source },
            runs,
        }
    }
    fn open(&self) -> Engine {
        let plan = Plan::parse(&encode_sorted(&self.plan).unwrap()).unwrap();
        plan.verify_gateways(&BTreeMap::from([(12001, ACTOR.into())]))
            .unwrap();
        assert_eq!(
            plan.verify_gateways(&BTreeMap::from([(12002, ACTOR.into())])),
            Err(Error::Foreign)
        );
        Custody::open(plan, self.signer, PrivateJournal::open(&self.root).unwrap()).unwrap()
    }
    fn actor(&mut self, c: &mut Engine, verb: &str, body: &V) -> Result<V, Error> {
        c.actor(ACTOR, verb, body, &mut self.entropy)
    }
    fn control(&mut self, c: &mut Engine, verb: &str, args: &V) -> Result<V, Error> {
        c.control(verb, args, &mut self.entropy)
    }
    fn freeze(&mut self, c: &mut Engine) -> V {
        let before = self.entropy.calls;
        let checked = self.actor(c, "gym.budget.check", &task()).unwrap();
        assert_eq!(
            content(at(&checked, "estimate")),
            content(&attempt_budget(self.runs))
        );
        let registration = self.issuers.registration();
        let frozen = self.actor(c, "gym.agent.register", &registration).unwrap();
        assert_eq!(
            self.actor(c, "gym.agent.register", &registration).unwrap(),
            frozen
        );
        assert_eq!(self.entropy.calls, before);
        frozen
    }
    fn reserve(&mut self, c: &mut Engine) -> V {
        let a = self.control(c, "attempt", &obj([])).unwrap();
        let debit = self.issuers.debit(digest(&a, "attempt"), 8);
        let got = self.control(c, "reserve", &debit).unwrap();
        assert_eq!(digest(&got, "reservation"), content(&debit));
        assert_eq!(self.entropy.calls, 0);
        debit
    }
}

#[test]
fn a_signed_timestamp_must_match_all_three_enrollment_pins() {
    for field in ["key", "policy", "algorithm"] {
        let mut lab = Lab::new(1);
        let registration = lab.issuers.registration();
        let mut clock = at(&lab.plan, "clock").clone();
        let other = match field {
            "key" => {
                let mut source = OsEntropy::open().unwrap();
                let other = Issuers::fresh(&mut source).plan(hash(b"lab scorer"), 1, 12001);
                at(at(&other, "clock"), "key").clone()
            }
            "policy" => V::string("2a0306"),
            _ => V::string("2a0307"),
        };
        assert_ne!(at(&clock, field), &other);
        put(&mut clock, field, other);
        put(&mut lab.plan, "clock", clock);
        let mut c = lab.open();
        lab.actor(&mut c, "gym.budget.check", &task()).unwrap();
        assert_eq!(
            lab.actor(&mut c, "gym.agent.register", &registration),
            Err(Error::Freeze),
            "timestamp unexpectedly accepted under a different {field}"
        );
        assert_eq!(lab.control(&mut c, "draw", &draw()), Err(Error::Freeze));
        assert_eq!((c.sequence(), lab.entropy.calls), (1, 0));
    }
}

#[test]
fn draw_before_register_612() {
    let mut l = Lab::new(1);
    let mut c = l.open();
    assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Freeze));
    let request = l.issuers.registration();
    assert_eq!(
        l.actor(&mut c, "gym.agent.register", &request),
        Err(Error::Estimate)
    );
    l.actor(&mut c, "gym.budget.check", &task()).unwrap();
    assert_eq!(l.actor(&mut c, "gym.start", &start(0)), Err(Error::Freeze));
    let mut wrong = request.clone();
    put(
        &mut wrong,
        "time_receipt",
        l.issuers.timestamp(hash(b"another imprint"), 1),
    );
    assert_eq!(
        l.actor(&mut c, "gym.agent.register", &wrong),
        Err(Error::Freeze)
    );
    let mut bytes = string(&request, "time_receipt").as_bytes().to_vec();
    let last = bytes.last_mut().unwrap();
    *last = if *last == b'0' { b'1' } else { b'0' };
    put(
        &mut wrong,
        "time_receipt",
        V::string(String::from_utf8(bytes).unwrap()),
    );
    assert_eq!(
        l.actor(&mut c, "gym.agent.register", &wrong),
        Err(Error::Freeze)
    );
    assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Freeze));
    assert_eq!((c.sequence(), l.entropy.calls), (1, 0));
    assert_eq!(Error::Freeze.refusal(), Some(612));
    l.freeze(&mut c);
    drop(c);
    let mut c = l.open();
    assert_eq!(
        l.actor(&mut c, "gym.agent.register", &wrong),
        Err(Error::KeyConflict)
    );
    assert_eq!((c.sequence(), l.entropy.calls), (2, 0));
}

#[test]
fn budget_check_over_budget_606() {
    for field in ["max_wall_secs", "max_steps", "max_tool_calls", "max_tokens"] {
        let mut l = Lab::new(1);
        let mut remaining = budget();
        put(&mut remaining, field, V::unsigned(0));
        let V::Array(mut arms) = at(&l.plan, "arms").clone() else {
            unreachable!()
        };
        put(&mut arms[0], "remaining", remaining);
        put(&mut l.plan, "arms", V::Array(arms));
        let mut c = l.open();
        assert_eq!(
            l.actor(&mut c, "gym.budget.check", &task()),
            Err(Error::OverBudget)
        );
        assert_eq!(
            l.actor(&mut c, "gym.start", &start(0)),
            Err(Error::Estimate)
        );
        assert_eq!((c.sequence(), l.entropy.calls), (0, 0));
    }
    assert_eq!(Error::OverBudget.refusal(), Some(606));
}

#[test]
fn whole_attempt_must_fit_before_any_draw() {
    for (name, per_run) in [
        ("max_steps", 120),
        ("max_tokens", 250000),
        ("max_wall_secs", 3600),
        ("max_tool_calls", 400),
    ] {
        // A one-unit shortfall, enough for only one run, a checked
        // multiplication overflow and the exact two-run boundary.
        for (limit, balance, fits) in [
            (per_run, 2 * per_run - 1, false),
            (per_run, per_run, false),
            (1 << 63, u64::MAX, false),
            (per_run, 2 * per_run, true),
        ] {
            let mut l = Lab::new(2);
            let mut estimate = budget();
            let mut remaining = attempt_budget(2);
            put(&mut estimate, name, V::unsigned(limit));
            put(&mut remaining, name, V::unsigned(balance));
            let V::Array(mut arms) = at(&l.plan, "arms").clone() else {
                unreachable!()
            };
            put(&mut arms[0], "estimate", estimate);
            put(&mut arms[0], "remaining", remaining);
            put(&mut l.plan, "arms", V::Array(arms));
            let mut c = l.open();
            let got = l.actor(&mut c, "gym.budget.check", &task());
            if fits {
                assert_eq!(
                    content(at(&got.unwrap(), "estimate")),
                    content(&attempt_budget(2))
                );
                l.freeze(&mut c);
                assert_eq!(c.sequence(), 2);
            } else {
                assert_eq!(got, Err(Error::OverBudget));
                let request = l.issuers.registration();
                assert_eq!(
                    l.actor(&mut c, "gym.agent.register", &request),
                    Err(Error::Estimate)
                );
                assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Freeze));
                assert_eq!(c.sequence(), 0);
            }
            assert_eq!(l.entropy.calls, 0);
        }
    }
}

#[test]
fn paired_arms_have_equal_terms_and_separate_handles() {
    const PEER: &str = "tf_alternative";
    let mut l = Lab::new(2);
    let V::Array(mut arms) = at(&l.plan, "arms").clone() else {
        unreachable!()
    };
    let alternative = hash(b"alternative lab build");
    let mut second = arms[0].clone();
    put(&mut second, "principal", V::string(PEER));
    put(&mut second, "agent", pin(alternative));
    put(&mut second, "gateway_uid", V::unsigned(12002));
    // A larger available balance does not buy a larger episode budget.
    put(&mut second, "remaining", attempt_budget(3));
    arms.push(second);
    for (name, changed) in [("runs", V::unsigned(3)), ("estimate", attempt_budget(2))] {
        let mut unfair = arms.clone();
        put(&mut unfair[1], name, changed);
        put(&mut l.plan, "arms", V::Array(unfair));
        assert!(matches!(
            Plan::parse(&encode_sorted(&l.plan).unwrap()),
            Err(Error::OverBudget)
        ));
    }
    put(&mut l.plan, "arms", V::Array(arms));
    let plan = Plan::parse(&encode_sorted(&l.plan).unwrap()).unwrap();
    plan.verify_gateways(&BTreeMap::from([
        (12001, ACTOR.into()),
        (12002, PEER.into()),
    ]))
    .unwrap();
    let mut c = Custody::open(plan, l.signer, PrivateJournal::open(&l.root).unwrap()).unwrap();
    l.freeze(&mut c);
    assert_eq!(l.control(&mut c, "attempt", &obj([])), Err(Error::Freeze));
    assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Freeze));
    let preview = c
        .actor(PEER, "gym.budget.check", &task(), &mut l.entropy)
        .unwrap();
    assert_eq!(
        content(at(&preview, "estimate")),
        content(&attempt_budget(2))
    );
    let mut request = l.issuers.registration();
    put(&mut request, "agent", pin(alternative));
    let commitment = fpline_gym_scored::custody::agent_commitment(alternative, config(), AT);
    put(
        &mut request,
        "time_receipt",
        l.issuers.timestamp(commitment, 1),
    );
    c.actor(PEER, "gym.agent.register", &request, &mut l.entropy)
        .unwrap();
    l.reserve(&mut c);
    let drawn = l.control(&mut c, "draw", &draw()).unwrap();
    let stamp = l.issuers.commit(&drawn);
    l.control(&mut c, "commit", &stamp).unwrap();
    let mut handles = std::collections::BTreeSet::new();
    let mut aliases = std::collections::BTreeSet::new();
    let shared = c.event(Domain::Scenario, EVENTS[1]).unwrap();
    for (principal, run) in [(PEER, 1), (ACTOR, 0), (ACTOR, 1), (PEER, 0)] {
        let binding = c
            .actor(principal, "gym.start", &start(run), &mut l.entropy)
            .unwrap();
        assert_eq!(content(at(&binding, "budget")), content(&budget()));
        assert_eq!(
            at(&binding, "seed_commitment"),
            at(&drawn, "seed_commitment")
        );
        assert!(handles.insert(string(&binding, "episode").to_owned()));
        assert!(aliases.insert(string(&binding, "world").to_owned()));
        assert_eq!(c.event(Domain::Scenario, EVENTS[1]).unwrap(), shared);
    }
    assert_eq!((handles.len(), aliases.len()), (4, 4));
}

/// A station in the world that an admitted episode was given. The scorer draws that world afresh,
/// while the station stamps its offers with the fixture's.
struct Placed {
    station: station::Station,
    world: SimAlias,
}
impl fpline_gym_world::Domain for Placed {
    fn revision(&self) -> Digest {
        self.station.revision()
    }
    fn initial(&self) -> fpline_gym_world::Result<fpline_gym_world::WorldState> {
        self.station.initial()
    }
    fn observe(
        &self,
        state: &fpline_gym_world::WorldState,
        seat: &fpline_gym_world::Seat,
        at: i64,
    ) -> fpline_gym_world::Result<fpline_gym_world::LaneView> {
        let mut view = self.station.observe(state, seat, at)?;
        for offer in view.offers.values_mut() {
            offer.action.idempotency_key.world = self.world.clone();
        }
        Ok(view)
    }
    fn validate(
        &self,
        state: &fpline_gym_world::WorldState,
        offer: &fpline_gym_world::Offer,
        at: i64,
    ) -> fpline_gym_world::Result<Option<fpline_gym_contract::StepRefusal>> {
        self.station.validate(state, offer, at)
    }
    fn route(
        &self,
        state: &fpline_gym_world::WorldState,
        offer: &fpline_gym_world::Offer,
        at: i64,
    ) -> fpline_gym_world::Result<fpline_gym_world::Route> {
        self.station.route(state, offer, at)
    }
    fn dispatch(
        &self,
        state: &mut fpline_gym_world::WorldState,
        offer: &fpline_gym_world::Offer,
        release: &fpline_gym_world::Release,
        at: i64,
    ) -> fpline_gym_world::Result<fpline_gym_world::Dispatch> {
        self.station.dispatch(state, offer, release, at)
    }
    fn advance(
        &self,
        state: &mut fpline_gym_world::WorldState,
        interval: fpline_gym_world::Segment<'_>,
    ) -> fpline_gym_world::Result<fpline_gym_world::Outcome> {
        self.station.advance(state, interval)
    }
    fn control(
        &self,
        turn: fpline_gym_world::ControllerTurn<'_>,
    ) -> fpline_gym_world::Result<Vec<fpline_gym_contract::ActionRef>> {
        self.station.control(turn)
    }
}

#[test]
fn start_without_estimate_609() {
    let mut l = Lab::new(1);
    let mut c = l.open();
    let dir = scratch();
    let mut cas = fpline_object::CasStore::open(dir.join("cas")).unwrap();
    let journal = dir.join("episode");
    let checkpoints = dir.join("checkpoints");
    let files = EpisodeFiles {
        journal: &journal,
        checkpoints: &checkpoints,
        cas: &mut cas,
    };
    let mut reg = station::registration(73, false);
    let attempt = |c: &Engine, r: &fpline_gym_world::Registration, checkpoint: Option<&str>| {
        files.start_admitted(
            c,
            0,
            station::caller(r, ACTOR),
            r.clone(),
            Placed {
                station: station::Station::Schedule,
                world: r.world.clone(),
            },
            checkpoint,
        )
    };
    assert_eq!(
        l.actor(&mut c, "gym.start", &start(0)),
        Err(Error::Estimate)
    );
    for checkpoint in [None, Some("ckpt_0123456789abcdef0123456789abcdef")] {
        assert_eq!(
            attempt(&c, &reg, checkpoint).err().unwrap().code(),
            Some(609)
        );
    }
    assert!(!journal.exists() && !checkpoints.exists());
    l.freeze(&mut c);
    assert_eq!(attempt(&c, &reg, None).err().unwrap().code(), Some(612));
    l.reserve(&mut c);
    let draws = l.control(&mut c, "draw", &draw()).unwrap();
    let commit = l.issuers.commit(&draws);
    assert_eq!(l.actor(&mut c, "gym.start", &start(0)), Err(Error::Freeze));
    l.control(&mut c, "commit", &commit).unwrap();
    let accepted = l.actor(&mut c, "gym.start", &start(0)).unwrap();
    reg.spec.episode = OpaqueEpisodeId::parse(string(&accepted, "episode")).unwrap();
    reg.clock =
        fpline_gym_world::clock::Clock::prescribed(&reg.spec, 0, 180, vec![station::trip(73)])
            .unwrap();
    reg.seed_commitment = digest(&accepted, "seed_commitment");
    reg.world = SimAlias::parse(string(&accepted, "world")).unwrap();
    let mut foreign = reg.clone();
    foreign.world = SimAlias::parse(if reg.world.as_str() == "sim.waaaaaa.00000001" {
        "sim.wbbbbbb.00000002"
    } else {
        "sim.waaaaaa.00000001"
    })
    .unwrap();
    assert_eq!(attempt(&c, &foreign, None).err().unwrap().code(), Some(305));
    let mut inflated = reg.clone();
    inflated.spec.budgets.max_tokens += 1;
    assert_eq!(
        attempt(&c, &inflated, None).err().unwrap().code(),
        Some(606)
    );
    let mut other = reg.clone();
    other.spec.campaign = "cmp_foreign".into();
    assert_eq!(attempt(&c, &other, None).err().unwrap().code(), Some(604));
    assert!(!journal.exists());
    fs::create_dir(&journal).unwrap();
    let session = attempt(&c, &reg, None).unwrap();
    let cursor = session.cursor(station::caller(&reg, ACTOR)).unwrap();
    assert!(!cursor.slot.is_empty());
    assert!(
        cursor
            .key
            .starts_with(&format!("fpline1:{}:", reg.world.as_str()))
    );
}

#[test]
fn out_of_class_read_602() {
    let mut l = Lab::new(1);
    let mut c = l.open();
    for v in [
        "critic-only",
        "evaluation-only",
        "draw",
        "commit",
        "review",
        "retire",
        "stop",
        "event",
    ] {
        assert_eq!(l.actor(&mut c, v, &obj([])), Err(Error::Visibility));
    }
    for v in ["reveal", "truth", "open", "key"] {
        assert_eq!(l.actor(&mut c, v, &recipient()), Err(Error::Sealed));
    }
    assert_eq!(Error::Sealed.refusal(), Some(601));
    assert_eq!(Error::Visibility.refusal(), Some(602));
    assert_eq!((c.sequence(), l.entropy.calls), (0, 0));
}

#[test]
fn discovery_cannot_draw_confirmation_611() {
    let mut l = Lab::new(1);
    put(&mut l.plan, "lane", V::string("discovery"));
    assert!(matches!(
        Plan::parse(&encode_sorted(&l.plan).unwrap()),
        Err(Error::Lane)
    ));
    put(&mut l.plan, "funding", V::Null);
    let mut c = l.open();
    l.freeze(&mut c);
    assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Lane));
    assert_eq!(l.actor(&mut c, "confirmation", &obj([])), Err(Error::Lane));
    assert_eq!(Error::Lane.refusal(), Some(611));
    assert_eq!(l.entropy.calls, 0);
    let mut discovery = draw();
    put(&mut discovery, "lane", V::string("discovery"));
    let first = l.control(&mut c, "draw", &discovery).unwrap();
    assert!(l.entropy.calls >= 8);
    let mut other = Lab::new(1);
    put(&mut other.plan, "lane", V::string("discovery"));
    put(&mut other.plan, "funding", V::Null);
    let mut second = other.open();
    other.freeze(&mut second);
    let independent = other.control(&mut second, "draw", &discovery).unwrap();
    for name in ["seed_commitment", "truth_commitment"] {
        assert_ne!(digest(&first, name), digest(&independent, name));
    }
}

#[test]
fn test_build_log_is_indistinguishable() {
    // Keep the public plan and signer fixed. Exercise two different
    // private worlds in the unranked lane through the real actor API.
    // Only fresh opaque handles and the blinded seed pin may vary before
    // the first observation. No normalization of other fields is allowed.
    let mut l = Lab::new(1);
    put(&mut l.plan, "lane", V::string("discovery"));
    put(&mut l.plan, "funding", V::Null);
    let mut first = draw();
    put(&mut first, "lane", V::string("discovery"));
    let mut second = first.clone();
    put(&mut second, "member", V::string("different_private_member"));
    put(&mut second, "stop", V::unsigned(7));
    put(
        &mut second,
        "truth",
        obj([("inventory_dth", V::unsigned(5))]),
    );
    let mut headers = Vec::new();
    let mut handles = std::collections::BTreeSet::new();
    for input in [first, second] {
        if !headers.is_empty() {
            l.root = scratch();
        }
        let mut c = l.open();
        let frozen = l.freeze(&mut c);
        let drawn = l.control(&mut c, "draw", &input).unwrap();
        let timed = l.issuers.commit(&drawn);
        l.control(&mut c, "commit", &timed).unwrap();
        let mut visible = l.actor(&mut c, "gym.start", &start(0)).unwrap();
        let ep = string(&visible, "episode");
        OpaqueEpisodeId::parse(ep).unwrap();
        SimAlias::parse(string(&visible, "world")).unwrap();
        assert_eq!(
            digest(&visible, "seed_commitment"),
            digest(&drawn, "seed_commitment")
        );
        assert_eq!(
            l.actor(&mut c, "gym.receipt.show", &show(ep)),
            Err(Error::Foreign)
        );
        assert_eq!(l.actor(&mut c, "reveal", &recipient()), Err(Error::Sealed));
        drop(c);
        let mut c = l.open();
        assert_eq!(l.actor(&mut c, "gym.start", &start(0)).unwrap(), visible);
        for field in ["episode", "world", "seed_commitment"] {
            let opaque = string(&visible, field);
            let len = opaque.len() as u64;
            assert!(handles.insert(opaque.to_owned()));
            put(&mut visible, field, V::unsigned(len));
        }
        let estimate = l.actor(&mut c, "gym.budget.check", &task()).unwrap();
        headers.push(encode_sorted(&V::Array(vec![estimate, frozen, visible])).unwrap());
        assert_eq!(l.entropy.calls, headers.len() * 8);
    }
    assert_eq!(handles.len(), 6);
    assert_eq!(headers[0], headers[1]);
}

#[test]
fn no_debit_no_draw_613() {
    let mut l = Lab::new(1);
    let mut c = l.open();
    l.freeze(&mut c);
    let attempt = digest(&l.control(&mut c, "attempt", &obj([])).unwrap(), "attempt");
    // Malformed input cannot even select the truth parser until authorized.
    assert_eq!(l.control(&mut c, "draw", &obj([])), Err(Error::Unfunded));
    let mut altered = l.issuers.debit(attempt, 8);
    put(&mut altered, "signature", V::string("00".repeat(64)));
    let mut other = Lab::new(1);
    let mut different = other.open();
    other.freeze(&mut different);
    let spent = other.reserve(&mut different);
    for r in [
        obj([]),
        l.issuers.debit(attempt, 7),
        l.issuers.debit(hash(b"other attempt"), 8),
        altered,
        spent,
    ] {
        assert_eq!(l.control(&mut c, "reserve", &r), Err(Error::Unfunded));
        assert_eq!(l.control(&mut c, "draw", &draw()), Err(Error::Unfunded));
        assert_eq!((c.sequence(), l.entropy.calls), (2, 0));
    }
    assert_eq!(Error::Unfunded.refusal(), Some(613));
    let res = l.reserve(&mut c);
    let alternate = l.issuers.debit(attempt, 9);
    assert_eq!(
        l.control(&mut c, "reserve", &alternate),
        Err(Error::Unfunded)
    );
    assert_eq!(
        digest(&l.control(&mut c, "reserve", &res).unwrap(), "reservation"),
        content(&res)
    );
    assert_eq!((c.sequence(), l.entropy.calls), (3, 0));
    // Same authority and charged slot, changed release. The old signed
    // receipt remains spent and cannot fund a new manifest.
    l.root = scratch();
    put(&mut l.plan, "release", pin(hash(b"other release")));
    let mut changed = l.open();
    l.freeze(&mut changed);
    assert_eq!(
        l.control(&mut changed, "reserve", &res),
        Err(Error::Unfunded)
    );
    assert_eq!(
        l.control(&mut changed, "draw", &draw()),
        Err(Error::Unfunded)
    );
    assert_eq!(l.entropy.calls, 0);
}

/// Reproduce the filesystem cut after a complete file sync but before
/// publication of its directory entry. Preserve the old directory as-is.
fn before_link(root: &Path, seq: u64) -> PathBuf {
    let other = scratch();
    let mut replay = PrivateJournal::open(&other).unwrap();
    let reader = PrivateJournal::open(root).unwrap();
    assert_eq!(reader.len().unwrap(), seq + 1);
    for i in 0..seq {
        replay.append(i, &reader.read(i).unwrap()).unwrap();
    }
    let page = reader.read(seq).unwrap();
    let staged = other.join(format!(".stage-{seq:020}-{}-{}-0", page.len(), hash(&page)));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .mode(0o400)
        .write(true)
        .open(staged)
        .unwrap();
    file.write_all(&page).unwrap();
    file.sync_all().unwrap();
    other
}

#[test]
fn labruntime_draw_and_commit_recover_without_another_debit() {
    use fpline_lab::runner::run_virtual_time_events;
    for prelink in [false, true] {
        let mut l = Lab::new(2);
        let mut c = l.open();
        l.freeze(&mut c);
        let debit = l.reserve(&mut c);
        let timers = [
            ("restore-commit", 4_000_000_000),
            ("commit", 3_000_000_000),
            ("restore-draw", 2_000_000_000),
            ("draw", 1_000_000_000),
        ];
        let (fired, trace, oracles) = run_virtual_time_events(148, &timers);
        assert!(trace.is_vt_monotone());
        assert_eq!(oracles.len(), 12);
        assert!(oracles.iter().all(|o| o.passed && o.violation.is_none()));
        assert_eq!(fired.len(), timers.len());
        let mut responses = BTreeMap::new();
        for (i, (label, ns)) in fired.into_iter().enumerate() {
            assert_eq!(ns, (i as u64 + 1) * 1_000_000_000);
            let restore = label.starts_with("restore-");
            let verb = label.trim_start_matches("restore-");
            let body = if verb == "draw" {
                draw()
            } else {
                l.issuers.commit(&responses["draw"])
            };
            if restore {
                let seq = c.sequence() - 1;
                drop(c);
                if prelink {
                    l.root = before_link(&l.root, seq);
                }
                c = l.open();
                assert_eq!(
                    digest(
                        &l.control(&mut c, "reserve", &debit).unwrap(),
                        "reservation"
                    ),
                    content(&debit)
                );
            }
            let reply = l.control(&mut c, verb, &body).unwrap();
            if restore {
                assert_eq!(
                    encode_sorted(&reply).unwrap(),
                    encode_sorted(&responses[verb]).unwrap()
                );
            } else {
                responses.insert(verb.to_owned(), reply);
            }
            assert_eq!(c.sequence(), if verb == "draw" { 4 } else { 5 });
            assert_eq!(l.entropy.calls, 11); // five window draws plus three per run
        }
        let mut modified = draw();
        put(&mut modified, "stop", V::unsigned(85));
        assert_eq!(l.control(&mut c, "draw", &modified), Err(Error::Freeze));
        let mut wrong_plan = l.plan.clone();
        put(&mut wrong_plan, "release", pin(hash(b"another release")));
        drop(c);
        assert!(matches!(
            Custody::open(
                Plan::parse(&encode_sorted(&wrong_plan).unwrap()).unwrap(),
                l.signer,
                PrivateJournal::open(&l.root).unwrap()
            ),
            Err(Error::Replay)
        ));
        assert!(matches!(
            Custody::open(
                Plan::parse(&encode_sorted(&l.plan).unwrap()).unwrap(),
                l.entropy.source.next().unwrap(),
                PrivateJournal::open(&l.root).unwrap()
            ),
            Err(Error::Replay)
        ));
        assert_eq!(l.open().sequence(), 5);
    }
}

#[test]
fn foreign_handle_604() {
    let mut l = Lab::new(1);
    let mut c = l.open();
    l.freeze(&mut c);
    l.reserve(&mut c);
    let drawn = l.control(&mut c, "draw", &draw()).unwrap();
    let commit = l.issuers.commit(&drawn);
    l.control(&mut c, "commit", &commit).unwrap();
    let got = l.actor(&mut c, "gym.start", &start(0)).unwrap();
    let request = show(string(&got, "episode"));
    assert_eq!(l.actor(&mut c, "gym.start", &start(1)), Err(Error::Foreign));
    assert_eq!(
        l.actor(&mut c, "gym.receipt.show", &show("ep_unknown")),
        Err(Error::Foreign)
    );
    assert_eq!(
        c.actor("other", "gym.receipt.show", &request, &mut l.entropy),
        Err(Error::Foreign)
    );
    assert_eq!(Error::Foreign.refusal(), Some(604));
}

#[test]
fn no_reveal_until_signed_whole_window_retirement() {
    let mut l = Lab::new(2);
    let mut c = l.open();
    let frozen = l.freeze(&mut c);
    l.reserve(&mut c);
    let drawn = l.control(&mut c, "draw", &draw()).unwrap();
    let stamp = l.issuers.commit(&drawn);
    for improper in [
        l.issuers.timestamp(hash(b"another window"), 3),
        l.issuers.timestamp(digest(&drawn, "seed_commitment"), 2),
    ] {
        assert_eq!(
            l.control(&mut c, "commit", &obj([("time_receipt", improper)])),
            Err(Error::Clock)
        );
    }
    assert_eq!(c.event(Domain::Generation, EVENTS[0]), Err(Error::Sealed));
    let posted = l.control(&mut c, "commit", &stamp).unwrap();
    assert_eq!(at(&posted, "time_receipt"), at(&stamp, "time_receipt"));
    assert_eq!(
        at(&posted, "seed_commitment"),
        at(&drawn, "seed_commitment")
    );
    let mut address = BTreeMap::new();
    for run in [1, 0] {
        assert_eq!(l.control(&mut c, "review", &review()), Err(Error::Sealed));
        let binding = l.actor(&mut c, "gym.start", &start(run)).unwrap();
        let ep = string(&binding, "episode");
        assert_eq!(string(&binding, "task"), TASK);
        assert_eq!(content(at(&binding, "budget")), content(&budget()));
        let events = if run == 0 {
            vec![EVENTS[2], EVENTS[1], EVENTS[0], EVENTS[1]]
        } else {
            EVENTS.to_vec()
        };
        for event in events {
            for domain in [
                Domain::Generation,
                Domain::Scenario,
                Domain::Persona,
                Domain::Observation,
                Domain::Public,
            ] {
                let key = c.event(domain, event).unwrap();
                assert!(address.entry((domain, event)).or_insert(key) == &key);
            }
        }
        let close_req = close(ep, &frozen, &drawn);
        let mut bad = close_req.clone();
        let mut bad_score = at(&bad, "score").clone();
        put(
            &mut bad_score,
            "agent_commitment",
            pin(hash(b"other actor")),
        );
        put(&mut bad, "score", bad_score);
        assert_eq!(l.control(&mut c, "close", &bad), Err(Error::Replay));
        let public = l.control(&mut c, "close", &close_req).unwrap();
        assert_eq!(l.control(&mut c, "close", &close_req).unwrap(), public);
        let show = l.actor(&mut c, "gym.receipt.show", &show(ep)).unwrap();
        assert_eq!(at(&show, "receipt"), &public);
        assert_eq!(at(&show, "seed_timestamp"), at(&stamp, "time_receipt"));
        let receipt = SealReceipt::from_json(&public, AccessView::Actor).unwrap();
        verify_seal(
            &fpline_forecast::ed25519_pubkey_from_seed(&l.signer),
            &receipt,
        )
        .unwrap();
        assert!(receipt.revealed_seed.is_none());
        for key in ["seed_commitment", "truth_commitment"] {
            assert_eq!(at(&public, key), at(&drawn, key));
        }
        assert!(matches!(
            c.start_permit(ACTOR, run as u32),
            Err(Error::Foreign)
        ));
        assert_eq!(
            l.control(&mut c, "reveal", &recipient()),
            Err(Error::Sealed)
        );
        assert_eq!(l.actor(&mut c, "reveal", &recipient()), Err(Error::Sealed));
        assert_eq!(
            c.actor(
                "other",
                "gym.receipt.show",
                &obj([("episode", V::string(ep))]),
                &mut l.entropy
            ),
            Err(Error::Foreign)
        );
        drop(c);
        c = l.open();
    }
    assert_eq!(address.len(), 15);
    let review = l.control(&mut c, "review", &review()).unwrap();
    let mut altered = review.clone();
    put(&mut altered, "receipts", V::Array(vec![]));
    let incomplete = l.issuers.retire(altered);
    assert_eq!(l.control(&mut c, "retire", &incomplete), Err(Error::Replay));
    let mut unsigned = l.issuers.retire(review.clone());
    put(&mut unsigned, "signature", V::string("00".repeat(64)));
    assert_eq!(l.control(&mut c, "retire", &unsigned), Err(Error::Sealed));
    let retirement = l.issuers.retire(review);
    let retired = l.control(&mut c, "retire", &retirement).unwrap();
    drop(c);
    let mut c = l.open();
    assert_eq!(l.control(&mut c, "retire", &retirement).unwrap(), retired);
    assert_eq!(c.event(Domain::Generation, EVENTS[0]), Err(Error::Sealed));
    assert_eq!(l.actor(&mut c, "reveal", &recipient()), Err(Error::Sealed));
    assert_eq!(
        l.control(&mut c, "reveal", &obj([("recipient", V::string("other"))])),
        Err(Error::Sealed)
    );
    let opening = l.control(&mut c, "reveal", &recipient()).unwrap();
    assert!(check_opening(&opening, &drawn, 2));
    assert_eq!(content(at(&opening, "retirement")), content(&retirement));
    assert_eq!((c.sequence(), l.entropy.calls), (10, 11));
}
