//! Protocol scheduling is on LabRuntime. Numerical evolution uses only the
//! four registered DES intervals. Each seed has one uninterrupted episode
//! and one reopened from disk after a partial admission and four crashes.
use super::{scratch, station::*};
use fpline_core::{Digest, hash::hash};
use fpline_gym_contract::StepResult;
use fpline_gym_world::*;
use fpline_lab::runner::run_virtual_time_events;
use fpline_service::gym_storage::EpisodeJournal;
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub const GOLDEN: &str = include_str!("../../../../fixtures/gym/world/discovery.tsv");

#[derive(Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub state: LocalReplay,
    pub replies: [Option<Vec<u8>>; 2],
}
pub struct History {
    pub steps: Vec<Snapshot>,
    pub elapsed: Vec<Duration>,
    pub schedule: Digest,
    log: Vec<Vec<u8>>,
}

impl History {
    pub fn same_cut(&self, other: &Self, i: usize) -> bool {
        let a = self.steps[i].state;
        let b = other.steps[i].state;
        self.log[0] == other.log[0]
            && self.log[i + 1] == other.log[i + 1]
            && self.steps[i] == other.steps[i]
            && [ComparisonClass::C0, ComparisonClass::C1]
                .into_iter()
                .all(|class| a.compare(&b, class) == Ok(true))
            && (!b.ended
                || (b.cite(EvidenceScope::LocalStaging) == Ok(b.log_root)
                    && b.cite(EvidenceScope::IntegratedM1) == Err(Error::Comparison)))
    }
}

pub fn point(seed: u64, index: usize) -> CrashPoint {
    // Rotate across blocks too, so the registered timeouts (3 mod 4)
    // exercise all four crash sites instead of just the first one.
    CrashPoint::ALL[((seed % 4 + (seed / 4) % 4) as usize + index) % 4]
}

pub fn timeout(seed: u64, index: usize) -> bool {
    seed % 4 == 3 && index == 1
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Arrival {
    Original(usize),
    Duplicate(usize),
    Conflict(usize),
    Publish,
}

fn schedule(seed: u64, reverse: bool, conflict_first: bool) -> (Vec<(Arrival, u64)>, Digest) {
    use Arrival::*;
    // Queue all attempts before running the scheduler, including duplicates
    // and a second, independently valid empty envelope set for each key.
    let mut queued = [
        ("tf-original", Original(0), 1_000_000_000),
        ("mf-original", Original(1), 2_000_000_000),
        ("tf-retry", Duplicate(0), 1_500_000_000),
        ("mf-retry", Duplicate(1), 3_500_000_000),
        ("tf-empty", Conflict(0), 2_500_000_000),
        ("mf-empty", Conflict(1), 3_000_000_000),
        ("publish", Publish, 5_000_000_000),
    ];
    if reverse {
        // The retry is now the first admission for MF. TF's retry straddles
        // the loss of the process and the other chair's submission.
        for (entry, time) in queued.iter_mut().zip([3, 5, 6, 2, 7, 4, 10]) {
            entry.2 = time * 500_000_000;
        }
    }
    if conflict_first {
        queued[4].2 = 500_000_000;
    }
    let timers = queued
        .iter()
        .rev()
        .map(|&(label, _, ns)| (label, ns))
        .collect::<Vec<_>>();
    let (fired, trace, checks) = run_virtual_time_events(seed, &timers);
    assert_eq!(fired.len(), queued.len());
    assert_eq!(checks.len(), 12);
    assert!(checks.iter().all(|o| o.passed && o.violation.is_none()));
    assert!(trace.is_vt_monotone());
    queued.sort_by_key(|event| event.2);
    let turns = fired
        .into_iter()
        .zip(queued)
        .map(|((label, ns), (expected, attempt, time))| {
            assert_eq!((label.as_str(), ns), (expected, time));
            (attempt, ns.div_ceil(1_000_000_000))
        })
        .collect::<Vec<_>>();
    (turns, trace.trace_digest())
}

fn interrupt(
    game: Game,
    path: &Path,
    reg: &Registration,
    slot: &str,
    index: usize,
    at: CrashPoint,
) -> Game {
    let tf = caller(reg, TF);
    let checkpoint = game.checkpoint_register(tf).unwrap();
    let before = game.evidence();
    let mut current = game;
    let mut hit = false;
    let stop = current.publish_due(slot, 5, &mut |point| {
        if point == at {
            assert!(!hit);
            hit = true;
            return Err(Error::Interrupted(point));
        }
        Ok(())
    });
    assert_eq!(stop, Err(Error::Interrupted(at)));
    assert!(hit);
    let published = at == CrashPoint::AfterCut;
    if !published {
        assert_eq!(current.evidence(), before);
    }
    drop(current);
    let mut resumed = Game::resume(
        tf,
        reg.clone(),
        Station::Schedule,
        EpisodeJournal::open(path).unwrap(),
        &checkpoint,
        checkpoint.digest(),
    )
    .unwrap();
    if published {
        assert_eq!(resumed.evidence().decisions, index as u64 + 1);
        let again = resumed.publish_due(slot, 5, &mut |_| Ok(()));
        if index == 3 {
            assert_eq!(again, Err(Error::Ended));
        } else {
            assert!(matches!(again, Err(Error::Stale { .. })));
        }
    } else {
        assert_eq!(resumed.evidence(), before);
        assert!(resumed.publish_due(slot, 5, &mut |_| Ok(())).unwrap());
    }
    resumed
}

fn verify_balance(seed: u64, n: usize, state: LocalReplay) {
    let extra = demand(seed);
    let stock =
        |k: usize| 960 - i128::from(TIMES[k]) - 12 * k as i128 - if k == 0 { 0 } else { extra };
    let k = n as i128;
    let exact = [
        stock(n),
        12 * k,
        i128::from(TIMES[n]),
        extra,
        2 * k,
        7 * k,
        5 * k,
    ];
    let c0 = exact
        .into_iter()
        .flat_map(i128::to_le_bytes)
        .collect::<Vec<_>>();
    let c1 = (0..=n)
        .flat_map(|j| (stock(j) as f64 / 16.).to_le_bytes())
        .collect::<Vec<_>>();
    assert_eq!((state.c0, state.c1), (hash(&c0), hash(&c1)));
    assert_eq!(
        (state.decisions, state.at, state.effects),
        (n as u64, TIMES[n], n * 2)
    );
    assert_eq!(
        (state.open_obligations, state.settled_obligations),
        if n < 3 { (5, 0) } else { (0, 5) }
    );
    assert_eq!(state.ended, n == 4);
    assert!(!state.invalid);
}

fn verify_budget(seed: u64, n: usize, principal: &str, result: &StepResult) {
    let missed = u64::from(principal == MF && n >= 2 && timeout(seed, 1));
    let turns = n as u64;
    let paid = turns - missed;
    let remaining = &result.budget_remaining;
    assert_eq!(remaining.max_steps, 10 - turns);
    assert_eq!(remaining.max_tokens, 160 - 13 * paid);
    assert_eq!(remaining.max_wall_secs, 30 - paid - 4 * missed);
    assert_eq!(remaining.max_tool_calls, 30 - paid);
    assert_eq!(result.terminated, n == 4);
    assert!(!result.truncated && !result.needs_resume && result.training_signal.is_none());
    assert_eq!(result.effects.len(), 1);
    assert_eq!(result.observations.len(), 1);
    assert_eq!(
        result.observations[0].stamp.availability_unix_secs,
        TIMES[n]
    );
}

fn check_golden(state: LocalReplay, replies: &[Option<Vec<u8>>; 2]) {
    let row = GOLDEN.lines().nth(1 + state.decisions as usize).unwrap();
    let pin = |v: &Option<Vec<u8>>| v.as_ref().map_or_else(|| "-".into(), |b| hash(b).to_hex());
    let found = [
        state.decisions.to_string(),
        state.at.to_string(),
        state.log_root.to_hex(),
        state.action_root.to_hex(),
        state.observation_root.to_hex(),
        state.c0.to_hex(),
        state.c1.to_hex(),
        pin(&replies[0]),
        pin(&replies[1]),
    ];
    assert_eq!(found.join("\t"), row);
}

pub fn run(path: &Path, seed: u64, interrupted: bool) -> History {
    let mut reg = registration(seed, true);
    if timeout(seed, 1) {
        reg.seats[1].timeout = Fallback::Controllers;
    }
    let tf = caller(&reg, TF);
    let mut game = start(path, &reg, Station::Schedule);
    let mut steps = vec![];
    let mut elapsed = vec![];
    let mut saved = vec![];
    let (order, schedule) = schedule(seed, interrupted, false);
    if seed == 0 {
        check_golden(game.evidence(), &[None, None]);
    }
    for index in 0..4 {
        let started = Instant::now();
        let before = game.evidence();
        let cursors = [
            game.cursor(tf).unwrap(),
            game.cursor(caller(&reg, MF)).unwrap(),
        ];
        let requests = cursors.each_ref().map(action);
        let slot = &cursors[0].slot;
        assert_eq!(slot, &cursors[1].slot);
        let mut admitted = [false; 2];
        for &(attempt, turn_elapsed) in &order {
            if attempt == Arrival::Publish {
                assert_eq!(admitted, [true, !timeout(seed, index)]);
                assert!(!game.publish_due(slot, 4, &mut |_| Ok(())).unwrap());
                if interrupted {
                    game = interrupt(game, path, &reg, slot, index, point(seed, index));
                } else {
                    assert!(game.publish_due(slot, 5, &mut |_| Ok(())).unwrap());
                }
                break;
            }
            let j = match attempt {
                Arrival::Original(j) | Arrival::Duplicate(j) | Arrival::Conflict(j) => j,
                Arrival::Publish => unreachable!("publication handled above"),
            };
            if j == 1 && timeout(seed, index) {
                continue;
            }
            let actor = caller(&reg, [TF, MF][j]);
            let req = &requests[j];
            let meter = Meter {
                turn_elapsed,
                ..METER
            };
            if matches!(attempt, Arrival::Conflict(_)) {
                let mut changed = req.clone();
                changed.refs.clear();
                assert!(admitted[j]);
                assert_eq!(game.step(actor, changed, meter), Err(Error::KeyConflict));
            } else {
                assert_eq!(
                    game.step(actor, req.clone(), meter).unwrap(),
                    Reply::AwaitingStepCommit
                );
                if interrupted && index == 0 && admitted == [false, false] {
                    drop(game);
                    game = recover(path, &reg, Station::Schedule);
                }
                admitted[j] = true;
            }
            assert_eq!(game.evidence(), before);
            assert_eq!(game.cursor(actor).unwrap(), cursors[j]);
        }
        let mut replies = [None, None];
        for (j, who) in [TF, MF].into_iter().enumerate() {
            let actor = caller(&reg, who);
            let req = requests[j].clone();
            if timeout(seed, index) && who == MF {
                let current = game.cursor(actor).unwrap();
                assert_eq!(
                    game.step(actor, req, METER),
                    Err(Error::Stale {
                        cursor: current.slot
                    })
                );
                continue;
            }
            let step = issued(game.step(actor, req.clone(), METER).unwrap());
            verify_budget(seed, index + 1, who, &step);
            let bytes = step.encode().unwrap();
            saved.push((who, req, bytes.clone()));
            replies[j] = Some(bytes);
        }
        let state = game.evidence();
        verify_balance(seed, index + 1, state);
        if seed == 0 {
            check_golden(state, &replies);
        }
        steps.push(Snapshot { state, replies });
        elapsed.push(started.elapsed());
    }
    game.close(tf).unwrap();
    let before = game.evidence();
    for (who, req, bytes) in saved {
        let reply = issued(game.step(caller(&reg, who), req, METER).unwrap());
        assert_eq!(reply.encode().unwrap(), bytes);
    }
    assert_eq!(before, game.evidence());
    let mut log = vec![];
    game.visit_committed_log(|bytes| log.push(bytes.to_vec()))
        .unwrap();
    assert_eq!(log.len(), 5);
    for (cut, step) in log[1..].iter().zip(&steps) {
        assert_eq!(hash(cut), step.state.log_root);
    }
    let head = game.into_journal().head().unwrap();
    // One start, four cuts, and exactly eight turn dispositions. A cutoff
    // for a missing chair takes the place of that chair's submission.
    assert_eq!(head.sequence, 1 + 4 + 8);
    History {
        steps,
        elapsed,
        schedule,
        log,
    }
}

pub fn paired(work: &Path, seed: u64) -> (History, History) {
    let expected = run(&work.join(format!("{seed}-uninterrupted")), seed, false);
    let resumed = run(&work.join(format!("{seed}-interrupted")), seed, true);
    assert_ne!(expected.schedule, resumed.schedule);
    (expected, resumed)
}

fn assert_identical(work: &Path, seed: u64) {
    let (expected, resumed) = paired(work, seed);
    assert_eq!(
        expected.log, resumed.log,
        "seed {seed}: committed log differs"
    );
    assert_eq!(
        expected.steps, resumed.steps,
        "seed {seed}: state or reply differs"
    );
    let a = expected.steps.last().unwrap().state;
    let b = resumed.steps.last().unwrap().state;
    for class in [ComparisonClass::C0, ComparisonClass::C1] {
        assert!(a.compare(&b, class).unwrap());
    }
    assert!(b.cite(EvidenceScope::LocalStaging).is_ok());
    assert_eq!(b.cite(EvidenceScope::IntegratedM1), Err(Error::Comparison));
    for i in 0..4 {
        assert!(expected.same_cut(&resumed, i), "seed {seed}, cut {i}");
    }
}

#[test]
fn competing_valid_body_can_win_before_the_original_and_its_duplicate() {
    let work = scratch("race");
    for reverse in [false, true] {
        let path = work.join(reverse.to_string());
        let reg = registration(643, true);
        let tf = caller(&reg, TF);
        let mf = caller(&reg, MF);
        let mut game = start(&path, &reg, Station::Schedule);
        let first = game.cursor(tf).unwrap();
        let winner = first.request(vec![]).unwrap();
        let loser = action(&first);
        let sibling = action(&game.cursor(mf).unwrap());
        let mut denied = 0;
        for (attempt, turn_elapsed) in schedule(643, reverse, true).0 {
            use Arrival::*;
            let meter = Meter {
                turn_elapsed,
                ..METER
            };
            match attempt {
                Conflict(0) => {
                    assert_eq!(
                        game.step(tf, winner.clone(), meter).unwrap(),
                        Reply::AwaitingStepCommit
                    );
                    drop(game);
                    game = recover(&path, &reg, Station::Schedule);
                }
                Original(0) | Duplicate(0) => {
                    assert_eq!(game.step(tf, loser.clone(), meter), Err(Error::KeyConflict));
                    denied += 1;
                }
                Original(1) | Duplicate(1) => {
                    assert_eq!(
                        game.step(mf, sibling.clone(), meter).unwrap(),
                        Reply::AwaitingStepCommit
                    );
                }
                Conflict(1) => {
                    let mut other = sibling.clone();
                    other.refs.clear();
                    assert_eq!(game.step(mf, other, meter), Err(Error::KeyConflict));
                }
                Publish => assert!(
                    game.publish_due(&first.slot, turn_elapsed, &mut |_| Ok(()))
                        .unwrap()
                ),
                _ => panic!("unregistered chair"),
            }
        }
        assert_eq!(denied, 2);
        let result = issued(game.step(tf, winner, METER).unwrap());
        assert!(result.effects.is_empty());
        assert_eq!(result.budget_remaining.max_tokens, 147);
        assert_eq!(game.step(tf, loser, METER), Err(Error::KeyConflict));
        assert_eq!(
            issued(game.step(mf, sibling, METER).unwrap()).effects.len(),
            1
        );
        assert_eq!((game.evidence().decisions, game.evidence().effects), (1, 1));
        assert_eq!(game.into_journal().head().unwrap().sequence, 4);
    }
}

#[test]
fn golden_and_permuted_arrivals_include_each_timeout_and_resume_boundary() {
    let work = scratch("reference");
    let mut coverage = [0; 4];
    for seed in 0..16 {
        assert_identical(&work, seed);
        if timeout(seed, 1) {
            coverage[CrashPoint::ALL
                .iter()
                .position(|&p| p == point(seed, 1))
                .unwrap()] += 1;
        }
    }
    assert_eq!(coverage, [1; 4]);
}
