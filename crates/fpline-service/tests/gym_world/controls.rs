//! Seeded controls reused verbatim by the local evidence campaign.
use super::{scratch, station::*};
use fpline_core::hash::hash;
use fpline_gym_contract::{StepResult, Tier};
use fpline_gym_world::clock::{Clock, Event};
use fpline_gym_world::*;
use fpline_object::CasStore;
use fpline_registry::Mode;
use fpline_service::gym_storage::{
    CheckpointLocation, EpisodeFiles, EpisodeJournal, EpisodeWriter,
};
use std::{collections::BTreeMap, path::Path};

fn error<T>(result: Result<T>) -> Error {
    result.err().expect("control unexpectedly accepted")
}

fn reject(case: RefusalCase, seed: u64, path: &Path) -> Error {
    let mut reg = registration(seed, false);
    if case == RefusalCase::Channel {
        reg.channels.clear();
    }
    if case == RefusalCase::OverBudget {
        reg.seats[0].budget.max_steps = 3;
    }
    let tf = caller(&reg, TF);
    let mut game = start(path, &reg, Station::Schedule);
    let view = game.cursor(tf).unwrap();
    let request = action(&view);
    let cp = game.checkpoint_register(tf).unwrap();
    match case {
        RefusalCase::OutsideGym => {
            for mode in [Mode::Live, Mode::Shadow] {
                let wrong = Caller { mode, ..tf };
                assert_eq!(game.cursor(wrong), Err(Error::OutsideGym));
                assert_eq!(
                    game.step(wrong, request.clone(), METER),
                    Err(Error::OutsideGym)
                );
                assert_eq!(game.close(wrong), Err(Error::OutsideGym));
            }
            assert_eq!(game.evidence().decisions, 0);
            error(game.step(
                Caller {
                    mode: Mode::Live,
                    ..tf
                },
                request,
                METER,
            ))
        }
        RefusalCase::KeyConflict => {
            let reply = game.step(tf, request.clone(), METER).unwrap();
            let before = game.evidence();
            let mut changed = request.clone();
            changed.refs.clear();
            let err = error(game.step(tf, changed, METER));
            assert_eq!(reply, game.step(tf, request, METER).unwrap());
            assert_eq!(before, game.evidence());
            err
        }
        RefusalCase::Stale => {
            // No key was admitted for the timed-out lane. This is a fresh
            // stale request, not a duplicate with an altered body.
            assert!(game.publish_due(&view.slot, 5, &mut |_| Ok(())).unwrap());
            let current = game.cursor(tf).unwrap();
            assert_ne!(view.slot, current.slot);
            let err = error(game.step(tf, request, METER));
            assert_eq!(
                err,
                Error::Stale {
                    cursor: current.slot
                }
            );
            err
        }
        RefusalCase::Ended => {
            let before = game.evidence();
            game.close(tf).unwrap();
            let closed = game.evidence();
            assert_ne!(before.log_root, closed.log_root);
            game.close(tf).unwrap();
            assert_eq!(closed, game.evidence());
            drop(game);
            let mut reopened = recover(path, &reg, Station::Schedule);
            assert_eq!(closed, reopened.evidence());
            error(reopened.step(tf, request, METER))
        }
        RefusalCase::Unknown => {
            let foreign = registration(seed, true);
            error(Game::resume(
                caller(&foreign, MF),
                foreign.clone(),
                Station::Schedule,
                game.into_journal(),
                &cp,
                cp.digest(),
            ))
        }
        RefusalCase::EngineChanged => {
            let mut changed = reg.clone();
            changed.spec.engine.dt_secs += 1;
            assert_eq!(
                error(Game::recover(
                    tf,
                    changed,
                    Station::Schedule,
                    EpisodeJournal::open(path).unwrap()
                )),
                Error::EngineChanged
            );
            error(Game::resume(
                tf,
                reg.clone(),
                Station::Limit,
                game.into_journal(),
                &cp,
                cp.digest(),
            ))
        }
        RefusalCase::OverBudget => {
            let before = game.evidence();
            let e =
                error(game.prepare_control(tf, &view.slot, Control::TakeOver { tier: Tier::C }));
            assert_eq!(game.cursor(tf).unwrap(), view);
            assert_eq!(before, game.evidence());
            e
        }
        RefusalCase::Channel => {
            let e = error(game.step(tf, request, METER));
            assert_eq!(game.evidence().decisions, 0);
            assert_eq!(game.into_journal().head().unwrap().sequence, 1);
            e
        }
        RefusalCase::Checkpoint => {
            let mut damaged = cp.encode();
            damaged[0] ^= 1;
            assert_eq!(
                error(Checkpoint::decode(&damaged, cp.digest())),
                Error::Checkpoint
            );
            let mut extended = reg.clone();
            extended.seats[0].budget.max_tokens += 1;
            assert_eq!(
                error(Game::resume(
                    tf,
                    extended,
                    Station::Schedule,
                    EpisodeJournal::open(path).unwrap(),
                    &cp,
                    cp.digest()
                )),
                Error::Checkpoint
            );
            error(Game::resume(
                tf,
                reg.clone(),
                Station::Schedule,
                game.into_journal(),
                &cp,
                hash(b"other"),
            ))
        }
    }
}

macro_rules! refusal_cases {
    ($($test:ident => ($case:ident, $code:literal, $title:literal)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(u16)]
        pub enum RefusalCase { $($case = $code),+ }
        pub const REFUSALS: &[(RefusalCase, &str)] = &[$((RefusalCase::$case, $title)),+];
        $(
            #[test]
            fn $test() {
                let dir=scratch(stringify!($test));
                assert_eq!(exercise(&dir, RefusalCase::$case).code(), Some($code));
            }
        )+
    };
}

refusal_cases! {
    fresh_step_outside_g_305 => (OutsideGym, 305, "WorldMismatch"),
    changed_body_560 => (KeyConflict, 560, "KeyConflict"),
    stale_slot_561_with_cursor => (Stale, 561, "StaleAnchor"),
    e1_step_after_close_603 => (Ended, 603, "EpisodeEnded"),
    unknown_or_foreign_handle_604 => (Unknown, 604, "UnknownEpisode"),
    e10_engine_change_605 => (EngineChanged, 605, "MidEpisodeEngineChange"),
    takeover_over_budget_606 => (OverBudget, 606, "BudgetExhausted"),
    unmodelled_channel_607 => (Channel, 607, "UnmodelledChannel"),
    resume_digest_mismatch_621 => (Checkpoint, 621, "CheckpointDigestMismatch"),
}

pub fn exercise(base: &Path, case: RefusalCase) -> Error {
    let code = case as u16;
    reject(case, u64::from(code), &base.join(format!("case-{code}")))
}

#[test]
fn replay_same_key_same_result() {
    let work = scratch("final");
    let dir = work.join("episode");
    let reg = registration(44, false);
    let tf = caller(&reg, TF);
    let mut game = start(&dir, &reg, Station::Schedule);
    let mut requests = vec![];
    for window in TIMES.windows(2) {
        let view = game.cursor(tf).unwrap();
        let req = action(&view);
        let reply = issued(game.step(tf, req.clone(), METER).unwrap());
        assert_eq!(
            (reply.sim_from_unix_secs, reply.sim_to_unix_secs),
            (window[0], window[1])
        );
        assert_eq!(reply.terminated, window[1] == 180);
        assert_eq!(reply.next_decision_point.is_none(), reply.terminated);
        assert!(
            reply.training_signal.is_none() && !reply.truncated && reply.invalid_mask.is_empty()
        );
        assert_eq!(reply.observations[0].stamp.recorded_unix_secs, window[1]);
        let bytes = reply.encode().unwrap();
        assert_eq!(StepResult::decode(&bytes).unwrap(), reply);
        requests.push((req, bytes));
    }
    game.close(tf).unwrap();
    let final_state = game.evidence();
    assert!(final_state.ended);
    assert_eq!(
        (final_state.effects, final_state.settled_obligations),
        (4, 5)
    );
    assert_eq!(final_state.open_obligations, 0);
    drop(game);
    let mut resumed = recover(&dir, &reg, Station::Schedule);
    for (req, result) in requests.into_iter().rev() {
        let huge = Meter {
            tokens: u64::MAX,
            turn_elapsed: u64::MAX,
            ..METER
        };
        assert_eq!(
            issued(resumed.step(tf, req, huge).unwrap())
                .encode()
                .unwrap(),
            result
        );
        assert_eq!(resumed.evidence(), final_state);
    }
    for class in [ComparisonClass::C3, ComparisonClass::C4] {
        assert_eq!(
            final_state.compare(&final_state, class),
            Err(Error::Comparison)
        );
    }
    assert_eq!(
        final_state.cite(EvidenceScope::IntegratedM1),
        Err(Error::Comparison)
    );
    assert_eq!(
        final_state.cite(EvidenceScope::LocalStaging).unwrap(),
        final_state.log_root
    );
}

#[test]
fn budget_exhausted_606_then_controllers_run() {
    let work = scratch("budget");
    let mut reg = registration(606, false);
    reg.seats[0].budget.max_tokens = 13;
    let tf = caller(&reg, TF);
    let dir = work.join("episode");
    let mut game = start(&dir, &reg, Station::Schedule);
    let request = action(&game.cursor(tf).unwrap());
    let first = issued(game.step(tf, request, METER).unwrap());
    assert_eq!(first.budget_remaining.max_tokens, 0);
    let next = action(&game.cursor(tf).unwrap());
    let last = issued(game.step(tf, next.clone(), METER).unwrap());
    assert!(last.truncated && !last.terminated && !last.needs_resume);
    assert_eq!(last.sim_to_unix_secs, 180);
    assert_eq!(last.refusals[0].code, "FPLINE-REF-606");
    assert_eq!(last.proposed_vs_applied.len(), 3);
    assert!(
        last.proposed_vs_applied
            .iter()
            .all(|x| x.disposition.starts_with("controller."))
    );
    assert_eq!(last.budget_remaining, first.budget_remaining);
    let end = game.evidence();
    assert_eq!(
        (end.effects, end.decisions, end.settled_obligations),
        (4, 2, 5)
    );
    drop(game);
    let mut replay = recover(&dir, &reg, Station::Schedule);
    assert_eq!(replay.cursor(tf), Err(Error::Ended));
    assert_eq!(issued(replay.step(tf, next, METER).unwrap()), last);
    assert_eq!(replay.evidence(), end);
}

#[test]
fn takeover_includes_the_current_interrupt_but_no_future_secret_events() {
    let work = scratch("takeover");
    for (steps, expected) in [(4, Err(Error::OverBudget)), (5, Ok(()))] {
        let mut reg = registration(71, false);
        reg.seats[0].budget.max_steps = steps;
        let tf = caller(&reg, TF);
        let dir = work.join(steps.to_string());
        let mut game = start(&dir, &reg, Station::Schedule);
        let first = action(&game.cursor(tf).unwrap());
        let result = issued(game.step(tf, first, METER).unwrap());
        assert_eq!(result.sim_to_unix_secs, 35);
        let now = game.cursor(tf).unwrap();
        // Remaining decisions O35, O60, O120 and C120.
        assert_eq!(
            game.prepare_control(tf, &now.slot, Control::TakeOver { tier: Tier::C }),
            expected
        );
        let restored = recover(&dir, &reg, Station::Schedule);
        assert_eq!(restored.cursor(tf).unwrap(), game.cursor(tf).unwrap());
        if steps == 4 {
            assert_eq!(restored.cursor(tf).unwrap(), now);
        } else {
            for at in [35, 60, 120] {
                let cursor = game.cursor(tf).unwrap();
                assert_eq!(cursor.at, at);
                let r = issued(game.step(tf, action(&cursor), METER).unwrap());
                assert!(!r.truncated);
                if at == 120 {
                    assert_eq!(r.budget_remaining.max_steps, 0);
                    assert!(r.terminated);
                }
            }
        }
    }
}

#[test]
fn funded_takeover_and_delegation_charge_the_original_budget() {
    let reg = registration(71, false);
    let tf = caller(&reg, TF);
    let dir = scratch("funded").join("episode");
    let mut game = start(&dir, &reg, Station::Band);
    let slot = game.cursor(tf).unwrap().slot;
    let change = Control::TakeOver { tier: Tier::C };
    game.prepare_control(tf, &slot, change.clone()).unwrap();
    game.prepare_control(tf, &slot, change).unwrap();
    let first = game.cursor(tf).unwrap();
    assert_eq!(first.tiers.len(), 2);
    let result = issued(game.step(tf, action(&first), METER).unwrap());
    let left = &result.budget_remaining;
    assert_eq!(
        (
            left.max_steps,
            left.max_tokens,
            left.max_tool_calls,
            left.max_wall_secs
        ),
        (8, 137, 28, 28)
    );
    let slot = game.cursor(tf).unwrap().slot;
    let delegate = Control::Delegate {
        tier: Tier::O,
        parameters: BTreeMap::from([("pressure_band".into(), "wide".into())]),
    };
    game.prepare_control(tf, &slot, delegate).unwrap();
    drop(game);
    let mut game = recover(&dir, &reg, Station::Band);
    assert!(game.cursor(tf).unwrap().tiers.is_empty());
    game.publish_due(&slot, 5, &mut |_| Ok(())).unwrap();
    assert_eq!(game.evidence().effects, 3);
    let next = game.cursor(tf).unwrap();
    assert_eq!(next.at, 120);
    assert_eq!(next.tiers.into_iter().collect::<Vec<_>>(), [Tier::C]);
    assert_eq!(&next.budget_remaining, left);
}

#[test]
fn single_chair_retry_finishes_original_meter_after_each_interruption() {
    let work = scratch("solo");
    for point in CrashPoint::ALL {
        let dir = work.join(point.name());
        let reg = registration(121, false);
        let tf = caller(&reg, TF);
        let mut game = start(&dir, &reg, Station::Schedule);
        let req = action(&game.cursor(tf).unwrap());
        let mut interrupt = |at| {
            if at == point {
                Err(Error::Interrupted(at))
            } else {
                Ok(())
            }
        };
        assert_eq!(
            game.step_with(tf, req.clone(), METER, &mut interrupt),
            Err(Error::Interrupted(point))
        );
        let committed = point == CrashPoint::AfterCut;
        assert_eq!(game.evidence().decisions, u64::from(committed));
        drop(game);
        let mut game = recover(&dir, &reg, Station::Schedule);
        let reply = issued(
            game.step(
                tf,
                req,
                Meter {
                    tokens: 999,
                    ..METER
                },
            )
            .unwrap(),
        );
        assert_eq!(reply.budget_remaining.max_tokens, 147);
        assert_eq!((game.evidence().effects, game.evidence().decisions), (1, 1));
        assert_eq!(game.into_journal().head().unwrap().sequence, 3);
    }
}

#[test]
fn only_the_handle_survives_a_restart_after_another_chair_submits() {
    let work = scratch("handle");
    let reg = registration(413, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let journal = work.join("journal");
    let checkpoints = work.join("checkpoints");
    let objects = work.join("cas");
    std::fs::create_dir(&journal).unwrap();
    std::fs::create_dir(&checkpoints).unwrap();
    let handle = {
        let mut cas = CasStore::open(&objects).unwrap();
        let mut files = EpisodeFiles {
            journal: &journal,
            checkpoints: &checkpoints,
            cas: &mut cas,
        };
        let mut game = files
            .start(tf, reg.clone(), Station::Schedule, None)
            .unwrap();
        let handle = files.checkpoint_register(tf, &game).unwrap();
        let anchor = files.checkpoint_anchors().unwrap();
        assert_eq!(anchor.len(), 1);
        let b = action(&game.cursor(mf).unwrap());
        assert_eq!(game.step(mf, b, METER).unwrap(), Reply::AwaitingStepCommit);
        assert_eq!(files.checkpoint_register(tf, &game).unwrap(), handle);
        assert_eq!(files.checkpoint_anchors().unwrap(), anchor);
        handle
    };
    let mut cas = CasStore::open(&objects).unwrap();
    let files = EpisodeFiles {
        journal: &journal,
        checkpoints: &checkpoints,
        cas: &mut cas,
    };
    let resume = |caller: Caller<'_>, handle: &str| {
        files.start(caller, reg.clone(), Station::Schedule, Some(handle))
    };
    assert_eq!(error(resume(mf, &handle)), Error::Unknown);
    assert_eq!(error(resume(tf, "../journal")), Error::Unknown);
    assert_eq!(
        error(resume(
            Caller {
                mode: Mode::Live,
                ..tf
            },
            "../journal"
        )),
        Error::OutsideGym
    );
    let mut game = resume(tf, &handle).unwrap();
    let b = action(&game.cursor(mf).unwrap());
    let a = action(&game.cursor(tf).unwrap());
    let mut conflict = b.clone();
    conflict.refs.clear();
    assert_eq!(game.step(mf, conflict, METER), Err(Error::KeyConflict));
    assert_eq!(
        game.step(mf, b.clone(), METER).unwrap(),
        Reply::AwaitingStepCommit
    );
    game.step(tf, a.clone(), METER).unwrap();
    game.publish_due(&a.slot, 5, &mut |_| Ok(())).unwrap();
    let saved = game.evidence();
    assert_eq!((saved.decisions, saved.effects, saved.at), (1, 2, 35));
    drop(game);
    let mut next = resume(tf, &handle).unwrap();
    let r = issued(next.step(mf, b, METER).unwrap());
    assert_eq!(r.budget_remaining.max_tokens, 147);
    assert_eq!(next.evidence(), saved);
    let pointer = checkpoints.join(&handle);
    let mut bytes = std::fs::read(&pointer).unwrap();
    bytes[31] ^= 1;
    std::fs::write(pointer, bytes).unwrap();
    assert_eq!(error(resume(tf, &handle)), Error::Checkpoint);
    assert_eq!(files.checkpoint_anchors(), Err(Error::Checkpoint));
}

#[test]
fn cas_checkpoint_binds_unchanged_seed_budget_and_durable_prefix() {
    let work = scratch("saved");
    let dir = work.join("episode");
    let reg = registration(411, false);
    let tf = caller(&reg, TF);
    let mut game = start(&dir, &reg, Station::Schedule);
    let current = game.cursor(tf).unwrap();
    let req = action(&current);
    let result = issued(game.step(tf, req.clone(), METER).unwrap());
    let cp = game.checkpoint_register(tf).unwrap();
    let cas_path = work.join("cas");
    let location =
        CheckpointLocation::publish(&mut CasStore::open(&cas_path).unwrap(), &cp).unwrap();
    let before = game.evidence();
    game.set_run_elapsed(3599).unwrap();
    assert_eq!(
        game.set_run_elapsed(3600),
        Err(Error::Interrupted(CrashPoint::BeforeRelease))
    );
    let next = action(&game.cursor(tf).unwrap());
    assert_eq!(
        game.step(tf, next.clone(), METER),
        Err(Error::Interrupted(CrashPoint::BeforeRelease))
    );
    assert_eq!(game.evidence(), before);
    drop(game);
    let cas = CasStore::open(&cas_path).unwrap();
    let saved = location.load(&cas, cp.handle()).unwrap();
    assert_eq!(saved.digest(), cp.digest());
    assert_eq!(error(location.load(&cas, "ckpt_other")), Error::Unknown);
    let other = registration(412, false);
    assert_eq!(
        error(Game::resume(
            caller(&other, TF),
            other.clone(),
            Station::Schedule,
            EpisodeJournal::open(&dir).unwrap(),
            &saved,
            location.digest
        )),
        Error::Checkpoint
    );
    let open = || {
        Game::resume(
            tf,
            reg.clone(),
            Station::Schedule,
            EpisodeJournal::open(&dir).unwrap(),
            &saved,
            location.digest,
        )
        .unwrap()
    };
    let mut game = open();
    assert_eq!(game.evidence(), before);
    assert_eq!(issued(game.step(tf, req, METER).unwrap()), result);
    let second = issued(game.step(tf, next.clone(), METER).unwrap());
    assert_eq!(second.budget_remaining.max_tokens, 134);
    let later = game.evidence();
    drop(game);
    let mut resumed = open();
    assert_eq!(resumed.evidence(), later);
    assert_eq!(issued(resumed.step(tf, next, METER).unwrap()), second);
    assert_eq!(resumed.evidence().decisions, 2);
}

#[test]
fn review_information_and_return_are_lane_local_and_settle_once() {
    let work = scratch("review");
    let dir = work.join("episode");
    let reg = registration(345, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let mut game = start(&dir, &reg, Station::Review);
    for n in 0..2 {
        let first = game.cursor(tf).unwrap();
        let second = game.cursor(mf).unwrap();
        let a = if n == 0 {
            action(&first)
        } else {
            first.request(vec![]).unwrap()
        };
        let b = second.request(vec![]).unwrap();
        assert_eq!(
            game.step(mf, b.clone(), METER).unwrap(),
            Reply::AwaitingStepCommit
        );
        assert_eq!(
            game.step(tf, a.clone(), METER).unwrap(),
            Reply::AwaitingStepCommit
        );
        assert!(game.publish_due(&first.slot, 5, &mut |_| Ok(())).unwrap());
        let mine = issued(game.step(tf, a, METER).unwrap());
        let theirs = issued(game.step(mf, b, METER).unwrap());
        assert!(theirs.effects.is_empty() && theirs.proposed_vs_applied.is_empty());
        assert!(!theirs.interrupts.iter().any(|s| s == "approval_returned"));
        if n == 0 {
            assert_eq!(mine.sim_to_unix_secs, 35);
            assert_eq!(
                mine.proposed_vs_applied
                    .iter()
                    .map(|r| r.disposition.as_str())
                    .collect::<Vec<_>>(),
                ["hold.planner", "information.meter"]
            );
            assert_eq!(
                (game.evidence().open_obligations, game.evidence().effects),
                (1, 0)
            );
            let staged = game.evidence();
            drop(game);
            game = recover(&dir, &reg, Station::Review);
            assert_eq!(game.evidence(), staged);
        } else {
            assert_eq!(mine.interrupts, ["approval_returned"]);
            assert_eq!(mine.sim_to_unix_secs, 42);
            assert_eq!(mine.effects.len(), 1);
            assert_eq!(game.evidence().settled_obligations, 1);
            assert_eq!(game.evidence().open_obligations, 5);
            assert_eq!(game.evidence().effects, 1);
            assert!(game.cursor(mf).unwrap().tiers.is_empty());
        }
    }
}

#[test]
fn refused_review_settles_once_without_dispatching() {
    let reg = registration(346, false);
    let tf = caller(&reg, TF);
    let dir = scratch("declined").join("world");
    let mut game = start(&dir, &reg, Station::ReviewDeclined);
    let first = action(&game.cursor(tf).unwrap());
    assert!(
        issued(game.step(tf, first, METER).unwrap())
            .effects
            .is_empty()
    );
    let at35 = game.cursor(tf).unwrap();
    assert_eq!(at35.at, 35);
    let next = at35.request(vec![]).unwrap();
    let result = issued(game.step(tf, next.clone(), METER).unwrap());
    assert_eq!(result.sim_to_unix_secs, 42);
    assert_eq!(result.interrupts, ["approval_returned"]);
    assert_eq!(result.refusals[0].title, "CapacityReserved");
    assert!(result.effects.is_empty());
    let saved = game.evidence();
    assert_eq!(
        (
            saved.effects,
            saved.open_obligations,
            saved.settled_obligations
        ),
        (0, 0, 1)
    );
    drop(game);
    let mut game = recover(&dir, &reg, Station::ReviewDeclined);
    assert_eq!(
        issued(game.step(tf, next, METER).unwrap())
            .encode()
            .unwrap(),
        result.encode().unwrap()
    );
    assert_eq!(game.evidence(), saved);
    for at in [42, 60, 120] {
        let cursor = game.cursor(tf).unwrap();
        assert_eq!(cursor.at, at);
        let empty = cursor.request(vec![]).unwrap();
        assert!(
            issued(game.step(tf, empty, METER).unwrap())
                .effects
                .is_empty()
        );
    }
    let end = game.evidence();
    assert!(end.ended);
    assert_eq!(
        (end.effects, end.open_obligations, end.settled_obligations),
        (0, 0, 1)
    );
}

#[test]
fn simultaneous_approvals_keep_registered_seat_priority() {
    let mut reg = registration(347, true);
    reg.seats.reverse();
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let dir = scratch("priority").join("world");
    let mut game = start(&dir, &reg, Station::ReviewContested);
    let a = action(&game.cursor(tf).unwrap());
    let b = action(&game.cursor(mf).unwrap());
    game.step(tf, a.clone(), METER).unwrap();
    game.step(mf, b.clone(), METER).unwrap();
    assert!(game.publish_due(&a.slot, 5, &mut |_| Ok(())).unwrap());
    drop(game);
    let mut game = recover(&dir, &reg, Station::ReviewContested);
    let denied = issued(game.step(tf, a, METER).unwrap());
    let accepted = issued(game.step(mf, b, METER).unwrap());
    assert_eq!(
        (denied.sim_to_unix_secs, accepted.sim_to_unix_secs),
        (12, 12)
    );
    assert_eq!(denied.refusals[0].title, "CapacityReserved");
    assert!(denied.effects.is_empty());
    assert_eq!(accepted.effects.len(), 1);
    assert!(accepted.refusals.is_empty());
    assert_eq!(
        (game.evidence().effects, game.evidence().settled_obligations),
        (1, 2)
    );
}

#[test]
fn invalid_at_horizon_is_never_a_successful_termination() {
    let mut reg = registration(349, false);
    let event = Event {
        at: 180,
        ..trip(349)
    };
    reg.clock = Clock::prescribed(&reg.spec, 0, 180, vec![event]).unwrap();
    let tf = caller(&reg, TF);
    let dir = scratch("invalid-horizon").join("world");
    let mut game = start(&dir, &reg, Station::Invalid);
    for at in [0, 60, 120] {
        let cursor = game.cursor(tf).unwrap();
        assert_eq!(cursor.at, at);
        let request = action(&cursor);
        let reply = issued(game.step(tf, request, METER).unwrap());
        assert!(!reply.truncated && !reply.terminated);
        if at == 120 {
            assert_eq!(reply.invalid_mask, ["outside_capacity_domain"]);
            assert!(reply.next_decision_point.is_none());
        }
    }
    assert!(game.evidence().invalid && game.evidence().ended);
    assert_eq!(
        recover(&dir, &reg, Station::Invalid).evidence(),
        game.evidence()
    );
}

#[test]
fn invalid_step_keeps_trace_and_limiter_records_the_applied_effect() {
    let work = scratch("limits");
    let reg = registration(659, false);
    let tf = caller(&reg, TF);
    let dir = work.join("invalid");
    let mut invalid = start(&dir, &reg, Station::Invalid);
    let req = action(&invalid.cursor(tf).unwrap());
    let result = issued(invalid.step(tf, req.clone(), METER).unwrap());
    assert!(!result.terminated && !result.truncated && result.next_decision_point.is_none());
    assert_eq!(result.invalid_mask, ["outside_capacity_domain"]);
    let saved = invalid.evidence();
    assert!(saved.ended && saved.invalid);
    assert_eq!(
        saved.cite(EvidenceScope::LocalStaging),
        Err(Error::Comparison)
    );
    assert_eq!(
        saved.compare(&saved, ComparisonClass::C0),
        Err(Error::Comparison)
    );
    let bytes = invalid.into_journal().read(3).unwrap();
    let trace = (960i128 - 7 - 35 - demand(659)).to_le_bytes();
    assert!(
        bytes
            .windows(trace.len() + 8)
            .any(|s| s[..8] == 16u64.to_le_bytes() && s[8..] == trace)
    );
    let mut again = recover(&dir, &reg, Station::Invalid);
    assert_eq!(issued(again.step(tf, req, METER).unwrap()), result);
    assert_eq!(saved, again.evidence());
    let mut limited = start(&work.join("limited"), &reg, Station::Limit);
    let next = action(&limited.cursor(tf).unwrap());
    let applied = issued(limited.step(tf, next, METER).unwrap());
    let change = &applied.proposed_vs_applied[0];
    assert_eq!(change.disposition, "limiter");
    assert_eq!(change.applied_digest.as_ref(), applied.effects.first());
    assert_ne!(
        change.applied_digest.as_ref(),
        Some(&change.proposed_digest)
    );
}

#[test]
fn wrong_lane_late_observations_and_stale_writers_do_not_change_the_head() {
    let work = scratch("admission");
    let reg = registration(560, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let dir = work.join("episode");
    let mut game = start(&dir, &reg, Station::Schedule);
    let mut concurrent = recover(&dir, &reg, Station::Schedule);
    let first = game.cursor(tf).unwrap();
    let second = game.cursor(mf).unwrap();
    let mut crossed = action(&second);
    crossed.refs = action(&first).refs;
    assert_eq!(game.step(mf, crossed, METER), Err(Error::Lane));
    assert_eq!(game.step(mf, action(&first), METER), Err(Error::Lane));
    let mut dup = action(&first);
    dup.refs.push(dup.refs[0].clone());
    assert_eq!(game.step(tf, dup, METER), Err(Error::KeyConflict));
    assert_eq!(
        game.step(tf, action(&first), METER).unwrap(),
        Reply::AwaitingStepCommit
    );
    assert_eq!(
        concurrent.step(mf, action(&second), METER),
        Err(Error::ConcurrentWriter)
    );
    assert_eq!(game.into_journal().head().unwrap().sequence, 2);
    let late = work.join("late");
    std::fs::create_dir(&late).unwrap();
    assert_eq!(
        error(Game::start(
            tf,
            reg.clone(),
            Station::Late,
            EpisodeJournal::open(&late).unwrap()
        )),
        Error::Lane
    );
    assert_eq!(
        EpisodeJournal::open(late).unwrap().head().unwrap(),
        Head::EMPTY
    );
}

#[test]
fn sibling_timeout_does_not_change_my_observation_or_meter() {
    let reg = registration(517, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let work = scratch("timeout");
    let run = |label: &str, submit: bool| {
        let mut game = start(&work.join(label), &reg, Station::Schedule);
        let a = game.cursor(tf).unwrap();
        let b = game.cursor(mf).unwrap();
        let req = action(&a);
        let idle = b.request(vec![]).unwrap();
        assert_eq!(
            game.step(tf, req.clone(), METER).unwrap(),
            Reply::AwaitingStepCommit
        );
        if submit {
            assert_eq!(
                game.step(mf, idle.clone(), METER).unwrap(),
                Reply::AwaitingStepCommit
            );
        }
        assert_eq!(game.cursor(tf).unwrap(), a);
        assert!(!game.publish_due(&a.slot, 4, &mut |_| Ok(())).unwrap());
        assert!(game.publish_due(&a.slot, 5, &mut |_| Ok(())).unwrap());
        let reply = issued(game.step(tf, req, METER).unwrap());
        if !submit {
            assert_eq!(
                game.step(mf, idle, METER),
                Err(Error::Stale {
                    cursor: game.cursor(mf).unwrap().slot
                })
            );
            assert_eq!(game.cursor(mf).unwrap().budget_remaining.max_wall_secs, 26);
        }
        (reply.encode().unwrap(), game.cursor(tf).unwrap())
    };
    assert_eq!(run("absent", false), run("empty", true));
}

#[test]
fn cutoff_survives_restart_and_cannot_be_replaced_by_a_late_turn() {
    let work = scratch("cutoff");
    let reg = registration(518, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let mut expected = None;
    for point in CrashPoint::ALL {
        let dir = work.join(point.name());
        let mut game = start(&dir, &reg, Station::Schedule);
        let a = action(&game.cursor(tf).unwrap());
        let late = action(&game.cursor(mf).unwrap());
        assert_eq!(
            game.step(tf, a.clone(), METER).unwrap(),
            Reply::AwaitingStepCommit
        );
        let before = game.evidence();
        let cp = game.checkpoint_register(tf).unwrap();
        assert!(!game.publish_due(&a.slot, 4, &mut |_| Ok(())).unwrap());
        assert_eq!(
            game.publish_due(&a.slot, 5, &mut |at| {
                if at == point {
                    Err(Error::Interrupted(at))
                } else {
                    Ok(())
                }
            }),
            Err(Error::Interrupted(point))
        );
        drop(game);
        let mut resumed = Game::resume(
            tf,
            reg.clone(),
            Station::Schedule,
            EpisodeJournal::open(&dir).unwrap(),
            &cp,
            cp.digest(),
        )
        .unwrap();
        let slot = resumed.cursor(mf).unwrap().slot;
        assert_eq!(
            resumed.step(mf, late, METER),
            Err(Error::Stale {
                cursor: slot.clone()
            })
        );
        if point != CrashPoint::AfterCut {
            assert_eq!(resumed.evidence(), before);
            assert_eq!(slot, a.slot);
            assert_eq!(
                resumed.step(tf, a.clone(), METER).unwrap(),
                Reply::AwaitingStepCommit
            );
            assert_eq!(
                resumed.prepare_control(mf, &slot, Control::TakeOver { tier: Tier::C }),
                Err(Error::Stale {
                    cursor: slot.clone()
                })
            );
            // The host timer reset. The original registered deadline has
            // already been reached and must not start a second waiting period.
            assert!(resumed.publish_due(&slot, 0, &mut |_| Ok(())).unwrap());
        }
        let reply = issued(resumed.step(tf, a, METER).unwrap());
        let committed = resumed.evidence();
        assert_eq!(
            (committed.decisions, committed.effects, committed.at),
            (1, 1, 35)
        );
        let remaining = resumed.cursor(mf).unwrap().budget_remaining;
        assert_eq!(
            (
                remaining.max_wall_secs,
                remaining.max_tokens,
                remaining.max_steps
            ),
            (26, 160, 9)
        );
        assert_eq!(resumed.into_journal().head().unwrap().sequence, 4);
        let pair = (committed, reply.encode().unwrap());
        assert_eq!(&pair, expected.get_or_insert_with(|| pair.clone()));
    }
}

#[test]
fn earlier_reservation_is_revalidated_in_registered_order() {
    let reg = registration(555, true);
    let tf = caller(&reg, TF);
    let mf = caller(&reg, MF);
    let mut game = start(
        &scratch("contested").join("episode"),
        &reg,
        Station::Contested,
    );
    let a = action(&game.cursor(tf).unwrap());
    let b = action(&game.cursor(mf).unwrap());
    game.step(mf, b.clone(), METER).unwrap();
    game.step(tf, a.clone(), METER).unwrap();
    game.publish_due(&a.slot, 5, &mut |_| Ok(())).unwrap();
    assert_eq!(issued(game.step(tf, a, METER).unwrap()).effects.len(), 1);
    let denied = issued(game.step(mf, b, METER).unwrap());
    assert_eq!(denied.refusals[0].title, "CapacityReserved");
    assert!(denied.effects.is_empty());
    assert_eq!(game.evidence().effects, 1);
}

#[test]
fn cell_ep_writer_accepts_only_the_observed_root_and_bound_scorer_output() {
    // Fixture-only BD-146 objects are not evidence of a BD-148 signature or score.
    use fpline_formats::trench_m1::EpisodeRootPublication;
    use fpline_gym_contract::{
        AccessView::{Actor, CustodySealed},
        DigestHex, ScoreRecord, SealReceipt,
    };
    use fpline_ledger::{ContextId, LedgerStore};
    use fpline_time::{Instant, TimeEvidence, TimeSource};
    let root = scratch("cell-ep");
    let reg = registration(114, false);
    let tf = caller(&reg, TF);
    let mut game = start(&root.join("world"), &reg, Station::Schedule);
    for _ in 0..4 {
        let req = action(&game.cursor(tf).unwrap());
        let reply = issued(game.step(tf, req, METER).unwrap());
        assert_eq!(reply.effects.len(), 1);
    }
    let state = game.evidence();
    let mut score = ScoreRecord::decode_for_view(
        include_bytes!("../../../../fixtures/gym/score_record/v0/pre_retirement_actor.bin"),
        Actor,
    )
    .unwrap();
    let mut seal = SealReceipt::decode_for_view(
        include_bytes!("../../../../fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin"),
        CustodySealed,
    )
    .unwrap();
    seal.seed_commitment = DigestHex::from_digest(reg.seed_commitment);
    score.seed_commitments = vec![seal.seed_commitment.clone()];
    seal.score_digest =
        DigestHex::from_digest(hash(&score.encode_for_view(CustodySealed).unwrap()));
    seal.log_root = DigestHex::from_digest(state.log_root);
    let receipt = seal.encode_for_view(CustodySealed).unwrap();
    let stack_lock = hash(b"test-stack");
    let local_bundle = game.episode_manifest(&seal, stack_lock).unwrap();
    let mut cas = CasStore::open(root.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&local_bundle).unwrap();
    let amount = &score.columns[0].estimate;
    let row = EpisodeRootPublication {
        episode_id: reg.spec.episode.as_str().into(),
        campaign_id: reg.spec.campaign.clone(),
        episode_bundle_root: manifest.root,
        campaign_manifest_digest: reg.campaign_manifest,
        scorer_receipt_id: seal.receipt.clone(),
        scorer_receipt_digest: hash(&receipt),
        scorer_principal: "fpline-scored".into(),
        seed_commitment: reg.seed_commitment,
        action_log_digest: state.action_root,
        observation_digest: state.observation_root,
        primary_score_mantissa: amount.mantissa,
        primary_score_scale: amount.scale,
        primary_score_unit: "USD".into(),
        aborted_reason: None,
        score_claim_id: None,
    };
    let bind = |publication: &EpisodeRootPublication, receipt: &SealReceipt| {
        game.bind_cell_ep(ScorerOutput {
            published_bundle_root: manifest.root,
            stack_lock,
            receipt,
            score: &score,
            primary_column: &score.columns[0].column_id,
            primary_unit: "USD",
            publication,
        })
    };
    let other = hash(b"another");
    for field in 0..8 {
        let mut bad = row.clone();
        match field {
            0 => bad.episode_bundle_root = other,
            1 => bad.observation_digest = other,
            2 => bad.action_log_digest = other,
            3 => bad.scorer_receipt_digest = other,
            4 => bad.seed_commitment = other,
            5 => bad.campaign_manifest_digest = other,
            6 => bad.aborted_reason = Some("cancelled".into()),
            _ => bad.primary_score_mantissa += 1,
        }
        assert_eq!(error(bind(&bad, &seal)), Error::Checkpoint);
    }
    let mut wrong = seal.clone();
    wrong.log_root = DigestHex::from_digest(other);
    let mut dishonest = row.clone();
    dishonest.scorer_receipt_digest = hash(&wrong.encode_for_view(CustodySealed).unwrap());
    assert_eq!(error(bind(&dishonest, &wrong)), Error::Checkpoint);
    let mut duplicate = score.clone();
    duplicate.columns.push(score.columns[0].clone());
    let mut resealed = seal.clone();
    resealed.score_digest =
        DigestHex::from_digest(hash(&duplicate.encode_for_view(CustodySealed).unwrap()));
    let mut ambiguous = row.clone();
    ambiguous.scorer_receipt_digest = hash(&resealed.encode_for_view(CustodySealed).unwrap());
    let (rebound, _) = cas
        .put_bytes(&game.episode_manifest(&resealed, stack_lock).unwrap())
        .unwrap();
    ambiguous.episode_bundle_root = rebound.root;
    assert_eq!(
        error(game.bind_cell_ep(ScorerOutput {
            published_bundle_root: rebound.root,
            stack_lock,
            receipt: &resealed,
            score: &duplicate,
            primary_column: &score.columns[0].column_id,
            primary_unit: "USD",
            publication: &ambiguous,
        })),
        Error::Checkpoint
    );
    let mut hidden = score.clone();
    hidden.member = Some("hidden_member".into());
    assert_eq!(
        error(game.bind_cell_ep(ScorerOutput {
            published_bundle_root: manifest.root,
            stack_lock,
            receipt: &seal,
            score: &hidden,
            primary_column: &score.columns[0].column_id,
            primary_unit: "USD",
            publication: &row,
        })),
        Error::Checkpoint
    );
    let bound = bind(&row, &seal).unwrap();
    let (unrelated, _) = cas.put_bytes(b"other episode").unwrap();
    let mut wrong_object = row.clone();
    wrong_object.episode_bundle_root = unrelated.root;
    let substituted = game
        .bind_cell_ep(ScorerOutput {
            published_bundle_root: unrelated.root,
            stack_lock,
            receipt: &seal,
            score: &score,
            primary_column: &score.columns[0].column_id,
            primary_unit: "USD",
            publication: &wrong_object,
        })
        .unwrap();
    let time = TimeEvidence::new(
        TimeSource::Ntp,
        Instant::from_unix_seconds(1768435200),
        Some(10),
    )
    .unwrap();
    let ledger_path = root.join("ledger");
    let publish = |store: &CasStore, candidate: &BoundPublication, stack_lock| {
        let mut ledger = LedgerStore::open(&ledger_path, "local-posix-fs").unwrap();
        ledger.register_writer(ContextId::CellEp, "episode-writer");
        let mut writer = EpisodeWriter {
            ledger: &mut ledger,
            cas: store,
            producer: "episode-writer",
            revision: "local-fixture",
            stack_lock,
        };
        writer.publish(candidate, time)
    };
    assert_eq!(
        publish(
            &CasStore::open(root.join("unrelated")).unwrap(),
            &bound,
            stack_lock
        ),
        Err(Error::Checkpoint)
    );
    assert_eq!(
        publish(&cas, &substituted, stack_lock),
        Err(Error::Checkpoint)
    );
    assert_eq!(
        publish(&cas, &bound, hash(b"other stack")),
        Err(Error::Checkpoint)
    );
    let accepted = publish(&cas, &bound, stack_lock).unwrap();
    assert_eq!(accepted.sequence, 1);
    assert_eq!(accepted.bundle_root, manifest.root);
    assert_eq!(accepted.record_digest, row.canonical_digest().unwrap());
    assert_eq!(publish(&cas, &bound, stack_lock).unwrap(), accepted);
    let reopened = LedgerStore::open(ledger_path, "local-posix-fs").unwrap();
    let batches = reopened.batches_for(ContextId::CellEp);
    assert_eq!(batches.len(), 1);
    let stored = &batches[0].deltas[0];
    assert_eq!(stored.cas_root, Some(accepted.bundle_root));
    assert_eq!(
        EpisodeRootPublication::decode_frame(&stored.payload)
            .unwrap()
            .0,
        row
    );
}
