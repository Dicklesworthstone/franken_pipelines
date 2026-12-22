//! Public local staging fixture for BD-147. Each second costs one Dth of
//! base load. A seeded compressor trip adds demand once. An approved action
//! transfers a metered quantity from inventory to the requesting chair.
//! This is neither the BD-149 automaton nor a certified BD-156 controller.
use fpline_core::{CanonicalF64, Digest, EffectDigest, hash::hash};
use fpline_formats::json::Value;
use fpline_gym_contract::{
    ActionEnvelope, BudgetSpec, DigestHex, EpisodeSpec, Observation, OpaqueObsId, PrincipalScope,
    SimAlias, StepRefusal, Tier,
};
use fpline_gym_world::{
    clock::{Clock, Event},
    *,
};
use fpline_registry::Mode;
use fpline_service::gym_storage::EpisodeJournal;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::OnceLock,
};

pub const TF: &str = "tf_scheduler";
pub const MF: &str = "mf_ops_lead";
pub const METER: Meter = Meter {
    turn_elapsed: 1,
    tokens: 13,
    tool_calls: 1,
    wall_secs: 1,
};
pub const TIMES: [i64; 5] = [0, 35, 60, 120, 180];
pub type Game = Session<Station, EpisodeJournal>;

pub fn caller<'a>(reg: &'a Registration, principal: &'a str) -> Caller<'a> {
    Caller {
        mode: Mode::Gym,
        world: &reg.world,
        episode: &reg.spec.episode,
        principal,
    }
}

pub fn start(dir: &Path, reg: &Registration, station: Station) -> Game {
    std::fs::create_dir(dir).unwrap();
    let store = EpisodeJournal::open(dir).unwrap();
    Game::start(caller(reg, TF), reg.clone(), station, store).unwrap()
}

pub fn recover(dir: &Path, reg: &Registration, station: Station) -> Game {
    Game::recover(
        caller(reg, TF),
        reg.clone(),
        station,
        EpisodeJournal::open(dir).unwrap(),
    )
    .unwrap()
}

pub fn action(view: &Cursor) -> StepRequest {
    assert_eq!(view.view.offers.len(), 1);
    let offer = view.view.offers.values().next().unwrap();
    view.request(vec![offer.reference().unwrap()]).unwrap()
}

pub fn issued(reply: Reply) -> fpline_gym_contract::StepResult {
    match reply {
        Reply::Committed(result) => Some(*result),
        Reply::AwaitingStepCommit => None,
    }
    .expect("expected a published cut, received an opaque pending acknowledgement")
}

pub fn spec() -> EpisodeSpec {
    static S: OnceLock<EpisodeSpec> = OnceLock::new();
    S.get_or_init(|| {
        EpisodeSpec::decode(include_bytes!(
            "../../../../fixtures/gym/episode_spec/v0/discovery_episode.bin"
        ))
        .unwrap()
    })
    .clone()
}

fn proposal() -> ActionEnvelope {
    static A: OnceLock<ActionEnvelope> = OnceLock::new();
    A.get_or_init(|| {
        ActionEnvelope::decode(include_bytes!(
            "../../../../fixtures/gym/action_envelope/v0/prepare_action.bin"
        ))
        .unwrap()
    })
    .clone()
}
fn reading() -> Observation {
    static O: OnceLock<Observation> = OnceLock::new();
    O.get_or_init(|| {
        Observation::decode_actor(include_bytes!(
            "../../../../fixtures/gym/observation/v0/actor_claim_with_untrusted.bin"
        ))
        .unwrap()
    })
    .clone()
}

pub fn trip(seed: u64) -> Event {
    Event {
        component: "inlet".into(),
        id: "trip_1".into(),
        at: 35,
        tier: Tier::O,
        class: "compressor_trip".into(),
        draw: hash(format!("feed:{seed}:inlet:trip_1").as_bytes()),
    }
}
pub fn demand(seed: u64) -> i128 {
    i128::from(trip(seed).draw.as_bytes()[0] % 11) + 1
}

pub fn registration(seed: u64, two: bool) -> Registration {
    let mut s = spec();
    s.tiers_controlled = BTreeSet::from([Tier::O]);
    s.decision_cadence = BTreeMap::from([(Tier::O, 60), (Tier::C, 120)]);
    s.controllers.insert(Tier::C, "close".into());
    s.interrupts
        .get_mut(&Tier::O)
        .unwrap()
        .push("approval_returned".into());
    s.observation_catalogue.push("Claim".into());
    s.engine.dt_secs = 1;
    s.verb_scope.insert(MF.into(), vec![proposal().verb]);
    if !two {
        s.principals.retain(|p| p == TF);
        s.verb_scope.remove(MF);
    }
    let spec = s.canonicalized().unwrap();
    let seat = |principal: &str, scope| Seat {
        principal: principal.into(),
        scope,
        submit_by: 4,
        budget: BudgetSpec {
            max_steps: 10,
            max_wall_secs: 30,
            max_tokens: 160,
            max_tool_calls: 30,
        },
        timeout: Fallback::NoActions,
    };
    let mut seats = vec![seat(TF, PrincipalScope::Tf)];
    if two {
        seats.push(seat(MF, PrincipalScope::Mf));
    }
    let clock = Clock::prescribed(&spec, 0, 180, vec![trip(seed)]).unwrap();
    Registration {
        spec,
        world: SimAlias::parse("sim.wabcdef.0123abcd").unwrap(),
        seats,
        publish_at: 5,
        channels: BTreeSet::from(["netedit.planned".into()]),
        takeover_costs: BTreeMap::from([(
            Tier::C,
            BudgetSpec {
                max_steps: 1,
                max_tokens: 23,
                max_wall_secs: 2,
                max_tool_calls: 2,
            },
        )]),
        seed_commitment: hash(format!("local-trip-{seed}").as_bytes()),
        campaign_manifest: hash(b"discovery-campaign"),
        numerics_policy: hash(b"integer-Dth/dyadic-16"),
        clock,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Station {
    #[default]
    Schedule,
    Review,
    ReviewDeclined,
    ReviewContested,
    Invalid,
    Contested,
    Limit,
    Late,
    Band,
}

const DUTIES: [Duty; 5] = [
    Duty::Nomination,
    Duty::Dig,
    Duty::FilingDraft,
    Duty::FilingAct,
    Duty::Effect,
];

fn transfer(offer: &Offer, dth: i128) -> EffectDigest {
    EffectDigest::of(format!("PT-100:{}:{dth}", offer.action.action_id).as_bytes())
}
fn volume(offer: &Offer) -> i128 {
    if offer.action.principal == TF { 7 } else { 5 }
}

fn record_inventory(stock: i128) -> CanonicalF64 {
    CanonicalF64::new(stock as f64 / 16.0).unwrap()
}

impl Domain for Station {
    fn revision(&self) -> Digest {
        hash(format!("meter-v1/{self:?}").as_bytes())
    }
    fn initial(&self) -> Result<WorldState> {
        Ok(WorldState {
            // inventory, transfers, base demand, outage demand, count, TF, MF
            exact: vec![960, 0, 0, 0, 0, 0, 0],
            trajectory: vec![record_inventory(960)],
            private: vec![0],
        })
    }
    fn observe(&self, state: &WorldState, seat: &Seat, at: i64) -> Result<LaneView> {
        let who = if seat.principal == TF { 1 } else { 2 };
        let mut obs = reading();
        obs.obs_id = OpaqueObsId::parse(&format!("obs_{:032x}", at * 10 + who))?;
        obs.principal_scope = seat.scope.clone();
        obs.untrusted = None;
        obs.stamp.effective_unix_secs = at;
        obs.stamp.availability_unix_secs = at + i64::from(*self == Self::Late);
        obs.stamp.recorded_unix_secs = at;
        obs.stamp.decision_cut_anchor = format!("anc_{at}");
        obs.valid_until_unix_secs = Some(at + 60);
        let delivered = state.exact[if who == 1 { 5 } else { 6 }];
        obs.payload = Value::Object(vec![(
            "delivered_dth".into(),
            Value::Number(delivered.to_string()),
        )]);
        let mut view = LaneView {
            observations: vec![obs],
            offers: BTreeMap::new(),
        };
        if at < 180 {
            let mut offer = Offer {
                tier: Tier::O,
                action: proposal(),
            };
            offer.action.action_id = format!("act_{who}_{at}");
            offer.action.principal = seat.principal.clone();
            offer.action.idempotency_key.key = format!("idem_{who}_{at}");
            offer.action.inputs =
                BTreeMap::from([("dth".into(), Value::Number(volume(&offer).to_string()))]);
            offer.action.effect_digest =
                DigestHex::from_digest(transfer(&offer, volume(&offer)).digest());
            view.offers.insert(offer.action.action_id.clone(), offer);
        }
        Ok(view)
    }
    fn validate(&self, state: &WorldState, offer: &Offer, at: i64) -> Result<Option<StepRefusal>> {
        let limit = match self {
            Self::Contested | Self::ReviewContested => 10,
            Self::ReviewDeclined if at >= 42 => 0,
            _ => 960,
        };
        Ok(
            (state.exact[1] + volume(offer) > limit).then(|| StepRefusal {
                code: "FPLINE-REF-560".into(),
                title: "CapacityReserved".into(),
                also_failing: vec![],
            }),
        )
    }
    fn route(&self, _state: &WorldState, offer: &Offer, at: i64) -> Result<Route> {
        if *self == Self::ReviewContested
            || (matches!(self, Self::Review | Self::ReviewDeclined)
                && offer.action.action_id == "act_1_0")
        {
            if at == 0 {
                return Ok(Route::Hold {
                    until: 12,
                    by: "planner".into(),
                });
            }
            if at == 12 && *self != Self::ReviewContested {
                return Ok(Route::Information {
                    until: 42,
                    by: "meter".into(),
                });
            }
        }
        let proposed = transfer(offer, volume(offer));
        let limited = *self == Self::Limit;
        Ok(Route::Release(Release {
            proposed,
            applied: if limited {
                transfer(offer, 3)
            } else {
                proposed
            },
            reference: format!("tok_{}", offer.action.action_id),
            by: if limited {
                "limiter".into()
            } else {
                "planner".into()
            },
        }))
    }
    fn dispatch(
        &self,
        state: &mut WorldState,
        offer: &Offer,
        release: &Release,
        at: i64,
    ) -> Result<Dispatch> {
        let dth = if release.applied == transfer(offer, 3) {
            3
        } else {
            volume(offer)
        };
        assert_eq!(release.applied, transfer(offer, dth));
        state.exact[0] -= dth;
        state.exact[1] += dth;
        state.exact[4] += 1;
        state.exact[if offer.action.principal == TF { 5 } else { 6 }] += dth;
        let mut out = Outcome::default();
        if state.private[0] == 0 && at < 120 {
            for duty in DUTIES {
                out.changes.push(Change::Open(Obligation {
                    duty,
                    id: duty.code().into(),
                    source: hash(duty.code().as_bytes()),
                    due: 120,
                }));
            }
            state.private[0] = 1;
        }
        Ok(Dispatch {
            receipt: hash(release.reference.as_bytes()),
            outcome: out,
        })
    }
    fn advance(&self, state: &mut WorldState, segment: Segment<'_>) -> Result<Outcome> {
        assert_eq!(segment.engine.dt_secs, 1);
        assert_eq!(i128::from(segment.from), state.exact[2]);
        let elapsed = i128::from(segment.to - segment.from);
        state.exact[0] -= elapsed;
        state.exact[2] += elapsed;
        for event in segment.events {
            let demand = i128::from(event.draw.as_bytes()[0] % 11) + 1;
            state.exact[0] -= demand;
            state.exact[3] += demand;
        }
        assert_eq!(state.exact[..4].iter().sum::<i128>(), 960);
        state.trajectory.push(record_inventory(state.exact[0]));
        let mut out = Outcome::default();
        if segment.to >= 120 && state.private[0] == 1 {
            for duty in DUTIES {
                out.changes.push(Change::Settle {
                    id: duty.code().into(),
                    source: hash(duty.code().as_bytes()),
                    receipt: hash(format!("settled:{}", duty.code()).as_bytes()),
                });
            }
            state.private[0] = 2;
        }
        if *self == Self::Invalid && !segment.events.is_empty() {
            out.invalid.push("outside_capacity_domain".into());
            out.trace = state.exact[0].to_le_bytes().to_vec();
        }
        Ok(out)
    }
    fn control(&self, turn: ControllerTurn<'_>) -> Result<Vec<ActionRef>> {
        if *self == Self::Band
            && turn
                .parameters
                .get("pressure_band")
                .is_none_or(|x| x != "wide")
        {
            return Ok(vec![]);
        }
        turn.view
            .offers
            .values()
            .filter(|o| o.tier == turn.tier)
            .map(Offer::reference)
            .collect()
    }
}
