//! Public lab campaign. Vary the shape of the tree as well as the amounts:
//! cut before lending, inside a release tree, or after an intraday recall.
use super::{
    corridor::*, driver::*, random::{COUNT, Draw}, scenario::*,
};
use fpline_core::hash::hash;
use std::{collections::{BTreeMap,BTreeSet}, fs::OpenOptions, io::Write};

struct Plan {
    day: usize,
    overlap: bool,
    commands: Vec<Command>,
}

fn split(commands: &mut Vec<Command>, parent: Slot, overlap: bool) {
    use Action::*;
    commands.push(Segment { parent, ab: 10, bc: 11 }.ok());
    // The sibling already owns BC in the same direction. Moving CB in the
    // opposite direction meets AB at B and is a distinct tariff question.
    commands.push(Flex(10, Route::Bc, 1).refuses(106));
    let meets = Flex(11, Route::Cb, 1);
    commands.push(if overlap { meets.ok() } else { meets.refuses(106) });
}

fn generate(seed: u64) -> Plan {
    use Action::*;
    use Filing::*;
    let d = Draw::new(seed);
    let day = d.below(0, 3) as usize;
    let overlap = d.below(1, 2) == 1;
    let daily = 4096 + i64::from(d.below(2, 5905));
    let levels = 2 + d.below(3, 4) as Slot;
    let split_after = d.below(4, u32::from(levels) + 1) as Slot;
    let branch = 10 + d.below(5, 2) as Slot;
    let (defect, refusal) = [
        (OtherSupport, 103), (OtherBoundary, 186), (Both, 103), (MinimumBill, 729),
        (NoCertificate, 730), (NoEnvelope, 201),
    ][d.below(6, 6) as usize];
    let mut commands = vec![
        Issue(0, daily, defect).refuses(refusal), Issue(0, daily, Valid).ok(),
        Issue(30, LIMIT - daily + 1, Valid).refuses(106),
        Flex(0, Route::Ba, daily).refuses(203),
        Flex(0, [Route::Ab, Route::Bc][d.below(7, 2) as usize], daily).ok(),
    ];
    if d.below(8, 2) == 1 {
        commands.push(Rerelease(0, 31, 1).refuses(151));
    }
    let mut held = daily;
    let mut parent = 0;
    let adversary = 1 + d.below(9, u32::from(levels)) as Slot;
    for id in 1..=levels {
        if id - 1 == split_after {
            split(&mut commands, parent, overlap);
            parent = branch;
        }
        let half = held / 2;
        let transfer = half + i64::from(d.below(20 + u32::from(id), half as u32));
        let lend = if id == 1 { Release } else { Rerelease };
        commands.push(lend(parent, id, transfer).ok());
        if id == adversary {
            // Fits E, exceeds X by exactly one on this interval.
            commands.push(lend(parent, 32, held - transfer + 1).refuses(106));
        }
        held = transfer;
        parent = id;
    }

    let amount = 1 + i64::from(d.below(10, (held / 2) as u32));
    let total = d.below(11, 2) == 0;
    let (clock, code) = if d.below(12, 2) == 0 { (Clock::Late, 222) } else { (Clock::OffCycle, 186) };
    commands.push(Recall { id: parent, amount, total, scheduled: held, clock }.refuses(code));
    commands.push(recall(parent, held + 1, true, held).refuses(106));
    commands.push(recall(parent, held, true, held).refuses(742));
    commands.push(recall(parent, amount, total, held).ok());
    if split_after == levels { split(&mut commands, parent, overlap); }

    let moved = 1 + d.below(13, u32::from(levels)) as Slot;
    let (price, late, code) = [(49,false,721), (51,false,724), (50,true,725)][d.below(14,3) as usize];
    commands.push(renew(price, late).refuses(code));
    let transfer = [Permanent(moved, false).refuses(222), Permanent(moved, true).ok()];
    if d.below(15, 2) == 0 {
        commands.extend(transfer);
        commands.push(renew(50, false).ok());
    } else {
        commands.push(renew(50, false).ok());
        commands.extend(transfer);
    }
    let ending = [0, moved, parent][d.below(16, 3) as usize];
    commands.push(Expire(ending, true).refuses(208));
    commands.push(Expire(ending, false).ok());
    Plan { day, overlap, commands }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Coverage {
    sequences: u64,
    hours: [u64; 3],
    overlap: [u64; 2],
    pub steps: u64,
    accepted: BTreeMap<&'static str, u64>,
    refused: BTreeMap<u16, u64>,
    max_depth: usize,
    intraday: [u64; 2],
}

impl Coverage {
    fn observe(&mut self, plan: &Plan, run: &Run) {
        self.sequences += 1;
        self.hours[plan.day] += 1;
        self.overlap[usize::from(plan.overlap)] += 1;
        self.steps += run.samples.len() as u64;
        let mut depth = BTreeMap::new();
        for &action in &run.events {
            *self.accepted.entry(action.name()).or_default() += 1;
            let mut link = |from, id| {
                let level = depth.get(&from).copied().unwrap_or(0_usize) + 1;
                depth.insert(id, level);
                self.max_depth = self.max_depth.max(level);
            };
            match action {
                Action::Release(p, c, _) | Action::Rerelease(p, c, _) => link(p, c),
                Action::Segment { parent, ab, bc } => { link(parent, ab); link(parent, bc); }
                Action::Recall { total, .. } => self.intraday[usize::from(total)] += 1,
                _ => {}
            }
        }
        for code in run.samples.iter().filter_map(|s| s.refusal) {
            *self.refused.entry(code).or_default() += 1;
        }
    }

    pub fn complete(&self) -> bool {
        self.sequences == COUNT && self.max_depth >= 6
            && self.hours.into_iter().all(|count| count > 2000)
            && self.overlap.into_iter().chain(self.intraday).all(|count| count > 3000)
            && ["issue","segment","flex","release","rerelease","recall","permanent","expire","rofr"]
                .into_iter().all(|op| self.accepted.get(op).is_some_and(|&n| n >= COUNT))
            && [103,106,151,186,201,203,208,222,721,724,725,729,730,742]
                .into_iter().all(|code| self.refused.contains_key(&code))
    }

    pub fn summary(&self) -> String {
        format!("sequences={} steps={} max-depth={} days-24-23-25={:?} overlap-no-yes={:?} recalls-rate-total={:?} accepted={:?} refused={:?}",
            self.sequences, self.steps, self.max_depth, self.hours, self.overlap, self.intraday, self.accepted, self.refused)
    }
}

pub struct Campaign {
    days: [Corridor; 3],
    pub coverage: Coverage,
}

impl Campaign {
    pub fn new() -> Self {
        Self { days: [0,1,2].map(Corridor::new), coverage: Coverage::default() }
    }

    pub fn sequence(&mut self, seed: u64) -> Vec<Sample> {
        assert_eq!(seed, self.coverage.sequences, "skipped or repeated lab seed");
        let plan = generate(seed);
        let c = &self.days[plan.day];
        let run = execute(c, seed, plan.overlap, &format!("seq.{seed:04}"), &plan.commands);
        if !run.pass() {
            save_regression(c, seed, &plan, &run);
        }
        self.coverage.observe(&plan, &run);
        run.samples
    }
}

/// Remove whole chunks, then single commands to a fixed point. Preserve
/// causal dependencies, the final operation, and the failure signature.
fn minimize(mut keep: Vec<usize>, fails: impl Fn(&[usize]) -> bool) -> Vec<usize> {
    let mut width = keep.len() / 2;
    while width > 0 {
        let mut start = 0;
        while start + width < keep.len() {
            let mut attempt = keep.clone();
            attempt.drain(start..start + width);
            if fails(&attempt) {
                keep = attempt;
                start = 0;
            } else { start += 1; }
        }
        width /= 2;
    }
    keep
}

fn save_regression(c: &Corridor, seed: u64, plan: &Plan, run: &Run) {
    let failed = run.samples.last().unwrap();
    let repro = |keep: &[usize]| {
        let mut reduced = Run::new(c, plan.overlap);
        for (n, &i) in keep.iter().enumerate() {
            let command = plan.commands[i];
            if let Some(id) = command.action.input()
                && id != ORPHAN && !reduced.keys.contains_key(&id) { return false; }
            reduced.append(c, seed, "reduce", command);
            let s = reduced.samples.last().unwrap();
            if !s.pass() {
                return n + 1 == keep.len() && s.observed == failed.observed && s.expected == failed.expected;
            }
        }
        false
    };
    let keep = minimize((0..run.samples.len()).collect(), repro);
    assert!(repro(&keep), "failure did not replay on lab seed {seed}");
    let path = std::env::temp_dir().join(format!("bd-140-{seed}-{}-{}.json",std::process::id(),failed.after));
    let source = hash(include_bytes!("campaign.rs"));
    let mut file = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
    writeln!(file, r#"{{"seed":{seed},"generator":"blake3:{source}","indices":{keep:?},"expected":"{}","observed":"{}"}}"#,
        failed.expected, failed.observed).unwrap();
    eprintln!("BD-140 minimized failing sequence: {}", path.display());
}
