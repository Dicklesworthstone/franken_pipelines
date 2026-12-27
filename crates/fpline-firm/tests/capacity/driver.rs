//! Execute the production operations and collect exactly one result per call.
use super::{corridor::*, oracle::{self, Probe}, scenario::*};
use fpline_core::hash::{Digest, hash};
use fpline_firm::{Error, algebra::Rights};
use std::time::Instant;

#[derive(Clone, Debug)]
#[allow(dead_code)] // step, seed, arguments and before are recorded with every sample, but no check reads them.
pub struct Sample {
    pub step: String,
    pub seed: u64,
    pub arguments: String,
    pub before: Digest,
    pub after: Digest,
    pub expected: String,
    pub observed: String,
    pub refusal: Option<u16>,
    pub elapsed_ms: u128,
    pub fault: Option<(&'static str, &'static str)>,
}

impl Sample {
    pub fn pass(&self) -> bool { self.expected == self.observed }
    pub(super) fn measured(
        step: impl Into<String>, seed: u64, input: impl Into<String>,
        before: &[u8], after: &[u8], started: Instant,
    ) -> Self {
        Self {
            step: step.into(), seed, arguments: input.into(),
            before: hash(before), after: hash(after),
            expected: "accepted".into(), observed: "accepted".into(),
            refusal: None, elapsed_ms: started.elapsed().as_millis(), fault: None,
        }
    }
    pub(super) fn check_codes(&mut self, want: Option<u16>, got: Option<u16>) {
        self.expected = outcome(want);
        self.observed = outcome(got);
        self.refusal = got;
    }
}

fn outcome(code: Option<u16>) -> String {
    match code { Some(n) => format!("FPLINE-REF-{n}"), None => "accepted".into() }
}

pub(super) struct Run {
    pub tree: Rights,
    pub keys: Keys,
    pub events: Vec<Action>,
    pub samples: Vec<Sample>,
}

impl Run {
    pub(super) fn new(c: &Corridor, overlap: bool) -> Self {
        Self {
            tree: Rights::new(c.system(overlap)), keys: Keys::new(), events: Vec::new(), samples: Vec::new(),
        }
    }

    pub(super) fn append(&mut self, c: &Corridor, seed: u64, label: &str, command: Command) {
        let started = Instant::now();
        let action = command.action;
        let step = format!("{label}.{:02}.{}", self.samples.len(), action.name());
        let before = self.tree.canonical().unwrap();
        let result = apply(c, &self.tree, &self.keys, action);
        let refusal = result.as_ref().err().copied().map(Error::code);
        let after = result.as_ref().map_or(&self.tree, |next| &next.tree).canonical().unwrap();
        let arguments = format!("day={}s overlap={} {action:?}", c.days[1].duration_seconds(),
            self.tree.system().overlap.as_ref().unwrap().allowed);
        let mut sample = Sample::measured(step, seed, arguments, &before, &after, started);
        sample.check_codes(command.refusal, refusal);
        if let Ok(commit) = result {
            if command.refusal.is_none() {
                self.events.push(action);
                self.keys.extend(commit.created.iter().cloned());
                if let Err(guard) = oracle::compare(c, &self.keys, &self.events, &commit, Probe::Clean) {
                    sample.observed = guard.into();
                }
            }
            self.tree = commit.tree;
        } else if before != after {
            sample.observed = "refusal-changed-state".into();
        }
        sample.elapsed_ms = started.elapsed().as_millis();
        self.samples.push(sample);
    }

    pub(super) fn pass(&self) -> bool { self.samples.iter().all(Sample::pass) }
}

pub(super) fn execute(
    c: &Corridor, seed: u64, overlap: bool, label: &str, commands: &[Command],
) -> Run {
    let mut run = Run::new(c, overlap);
    for &command in commands {
        run.append(c, seed, label, command);
        if !run.samples.last().unwrap().pass() { break; }
    }
    run
}

pub fn assert_pass(samples: &[Sample]) {
    assert!(!samples.is_empty(), "no capacity observations");
    if let Some(first) = samples.iter().find(|s| !s.pass()) {
        panic!("capacity check failed: {first:?}");
    }
}
