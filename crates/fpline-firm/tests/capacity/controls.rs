//! Mutation tests at the observation and operation boundaries. First run the
//! unmodified path, then require the named comparator to distinguish a single
//! damaged reading or an otherwise real operation on the wrong inputs.
use super::{corridor::*, driver::*, oracle::{self, Probe}, scenario::*};
use fpline_firm::algebra::Rights;
use std::time::Instant;

pub const FAULTS: [(&str, &str); 7] = [
    ("recall_into_elapsed", "elapsed-immutable"),
    ("release_against_E", "FPLINE-REF-106"),
    ("skip_daily_total", "daily-total"),
    ("drop_rerelease_parent", "single-parent"),
    ("skip_flex_envelope", "FPLINE-REF-203"),
    ("keep_former_entitlement", "permanent-debit"),
    ("skip_intraday_epsq", "FPLINE-REF-742"),
];

pub fn mutations() -> Vec<Sample> {
    use Action::*;
    let c = Corridor::new(0);
    let issue = Issue(0,5000,Filing::Valid).ok();
    let pass = Release(0,1,2400).ok();
    let onward = Rerelease(1,2,1000).ok();
    let mut rows = Vec::new();

    for (number, &(class, control)) in FAULTS.iter().enumerate() {
        let seed = 14000 + number as u64;
        let mut commands = vec![issue,pass];
        let (action, probe) = match class {
            "recall_into_elapsed" => (recall(1,1200,false,2400).ok(), Probe::Elapsed),
            "skip_daily_total" => (recall(1,1000,true,2400).ok(), Probe::Daily),
            "drop_rerelease_parent" => (onward, Probe::Lineage),
            "keep_former_entitlement" => (Permanent(1,true).ok(), Probe::Former),
            "release_against_E" => (Release(0,2,2601).refuses(106), Probe::Clean),
            "skip_flex_envelope" => (Flex(0,Route::Ba,1).refuses(203), Probe::Clean),
            "skip_intraday_epsq" => {
                commands.push(onward);
                // Remaining X is 1400. Taking 1000 leaves 400, below the
                // 500 already flowed. A zeroed history would admit it.
                (recall(1,1000,true,2400).refuses(742), Probe::Clean)
            }
            _ => unreachable!("unlisted mutation"),
        };

        let label = format!("baseline.{class}");
        let mut run = execute(&c, seed, false, &label, &commands);
        if !run.pass() { rows.extend(run.samples); continue; }
        let before = run.tree.clone();
        run.append(&c, seed, &label, action);
        if !run.pass() { rows.extend(run.samples); continue; }
        rows.extend(run.samples);
        let clock = Instant::now();
        let clean = run.tree.canonical().unwrap();
        let (caught, changed) = match class {
            "release_against_E" => {
                // The root just before the first release still has all E
                // available. A second award validated there wrongly fits.
                let stale = execute(&c, seed, false, "stale", &[issue]);
                let mutant = apply(&c, &stale.tree, &stale.keys, action.action).unwrap();
                let bytes = mutant.tree.canonical().unwrap();
                (bytes != clean && action.refusal == Some(106), bytes)
            }
            "skip_flex_envelope" => {
                // B->A is physically connected, but absent from the declared
                // envelope. Mutate only the qualification table.
                let mut sys = c.system(false);
                let added = sys.envelopes.get_mut(&envelope()).unwrap().combinations.insert(Route::Ba.path());
                let mut expanded = Run::new(&c, false);
                expanded.tree = Rights::new(sys);
                for &command in &commands { expanded.append(&c,seed,"expanded",command); }
                let mutant = apply(&c,&expanded.tree,&expanded.keys,action.action).unwrap();
                let granted = mutant.tree.get(&expanded.keys[&0]).unwrap().uses().contains_key(&Route::Ba.path());
                (expanded.pass() && added && granted && action.refusal == Some(203),
                    mutant.tree.canonical().unwrap())
            }
            "skip_intraday_epsq" => {
                let mutant = apply(&c,&before,&run.keys,recall(1,1000,true,0)).unwrap();
                let retained = mutant.notice.as_ref().unwrap().retained;
                (retained == q(400) && action.refusal == Some(742), mutant.tree.canonical().unwrap())
            }
            _ => {
                let commit = apply(&c, &before, &run.keys, action.action).unwrap();
                let baseline = oracle::compare(&c, &run.keys, &run.events, &commit, Probe::Clean);
                let injected = oracle::compare(&c, &run.keys, &run.events, &commit, probe);
                (baseline.is_ok() && injected == Err(control), commit.tree.canonical().unwrap())
            }
        };
        let mut s = Sample::measured(format!("fault.{class}"),seed,format!("{class} {:?}",action.action),
            &clean,&changed,clock);
        s.expected = control.into();
        let detector = if caught { control } else { "missed" };
        s.observed = detector.into();
        s.fault = Some((class, detector));
        rows.push(s);
    }
    rows
}
