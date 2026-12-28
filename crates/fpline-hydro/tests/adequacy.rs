//! GATE-PHYS-ADEQ: whether a run is close enough to the truth when it takes the step it takes unless told otherwise (D-15).
//!
//! A hundred made-up days on each of two networks are held against two references. One is the same solver with steps of a
//! minute at most, 4 s after an event, on a mesh four times as fine: it judges the step. The other is R3, the explicit
//! solver in `acoustic`, which follows every sound wave and shares no code with the crate: it judges the equations too. The
//! contract is on the 95th percentile of each network's days: 1% of the day's swing in linepack, 0.05 MPa on any customer's
//! lowest pressure and 1% of any station's work.

mod acoustic;

use acoustic::Seen;
use fpline_hydro::{DayReport, Model};
use std::fmt::Write as _;

const TRIP: &str = include_str!("../../../fixtures/linepack/trip-line.net");
const Y: &str = include_str!("../../../fixtures/linepack/y-network.net");
const DAYS: u32 = 100;
/// Writes out one of a network's days, by its number.
type Day = fn(u32) -> String;
/// Each network's name, and what makes its days.
const NETWORKS: [(&str, Day); 2] = [("line", line_day), ("Y", y_day)];
const REFERENCE: &str = "run hours=24 step_s=60 event_step_s=4";
const CONTRACT: [(&str, f64); 3] = [("swing", 0.01), ("lowest pressure, MPa", 0.05), ("work", 0.01)];

/// SplitMix64, so that a day is the same day everywhere.
struct Dice(u64);

impl Dice {
    /// From 0 up to 1.
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        f64::from(u32::try_from((z ^ (z >> 31)) >> 32).unwrap()) / 4_294_967_296.0
    }
    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + self.roll() * (high - low)
    }
    /// A whole minute between two hours.
    fn hour(&mut self, low: f64, high: f64) -> f64 {
        (self.between(low, high) * 60.0).round() / 60.0
    }
    fn pick<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        let at = self.roll();
        let n = u32::try_from(all.len()).unwrap();
        all.iter().zip(1..=n).find(|(_, i)| at < f64::from(*i) / f64::from(n)).unwrap().0
    }
}

/// A network's own lines, with neither its run nor its events.
fn bare(document: &str) -> String {
    document.lines().filter(|l| !l.starts_with("at ") && !l.starts_with("run ")).fold(String::new(), |all, l| all + l + "\n")
}

/// Trips `station`, and starts it again between a quarter of an hour and `longest` hours later.
fn outage(day: &mut String, dice: &mut Dice, station: &str, longest: f64) {
    let stop = dice.hour(0.5, 12.0);
    let start = stop + dice.hour(0.25, longest);
    writeln!(day, "at {stop} stop {station}\nat {start} start {station}").unwrap();
}

/// The line with its load anywhere from 170 to 225 kg/s, usually a trip, up to three new loads and sometimes a new setpoint.
fn line_day(seed: u32) -> String {
    let mut dice = Dice(u64::from(seed));
    let mut day = bare(TRIP).replace("take_kg_s=220", &format!("take_kg_s={}", dice.between(170.0, 225.0)));
    if dice.roll() < 0.7 {
        outage(&mut day, &mut dice, "midway", 5.0);
    }
    for _ in 0..*dice.pick(&[1, 2, 3]) {
        let (at, load) = (dice.hour(0.5, 23.0), dice.between(150.0, 235.0));
        writeln!(day, "at {at} take city {load}").unwrap();
    }
    if dice.roll() < 0.4 {
        let (at, aim) = (dice.hour(0.5, 23.0), dice.between(6.4e6, 7.15e6));
        writeln!(day, "at {at} outlet midway {aim}").unwrap();
    }
    day
}

/// The Y with every load scaled alike, a station of the three out for a while, up to three new loads and a new setpoint.
///
/// Its two stations with a target and no power limit are given one: without it, a restart asks for any flow at all.
fn y_day(seed: u32) -> String {
    let mut dice = Dice(u64::from(seed) + (1 << 32));
    let share = dice.between(0.8, 1.02);
    let mut loads: Vec<(String, f64)> = Vec::new();
    let mut day = String::new();
    for line in bare(Y).replace("outlet_pa=6.9e6", "outlet_pa=6.9e6 power_w=9.0e6").replace("ratio=1.25", "ratio=1.25 power_w=9.0e6").lines() {
        if let Some((head, rest)) = line.split_once(" take_kg_s=") {
            let (load, rest) = rest.split_once(' ').unwrap();
            let load = load.parse::<f64>().unwrap() * share;
            writeln!(day, "{head} take_kg_s={load} {rest}").unwrap();
            loads.push((head.trim_start_matches("place ").to_owned(), load));
        } else {
            writeln!(day, "{line}").unwrap();
        }
    }
    assert_eq!(loads.len(), 9);
    if dice.roll() < 0.6 {
        let station = *dice.pick(&["west", "east", "trunk"]);
        outage(&mut day, &mut dice, station, 4.0);
    }
    for _ in 0..*dice.pick(&[1, 2, 3]) {
        let (place, load) = dice.pick(&loads);
        let (at, load) = (dice.hour(0.5, 23.0), load * dice.between(0.6, 1.2));
        writeln!(day, "at {at} take {place} {load}").unwrap();
    }
    if dice.roll() < 0.4 {
        let (at, aim) = (dice.hour(0.5, 23.0), dice.between(6.5e6, 7.0e6));
        writeln!(day, "at {at} outlet west {aim}").unwrap();
    }
    day
}

fn run(day: &str, plan: &str) -> DayReport {
    let whole = format!("{day}{plan}\n");
    Model::read(&whole).and_then(|m| m.day()).unwrap_or_else(|why| panic!("{why}\n{whole}"))
}

/// The same day with every pipe cut into `times` as many cells.
fn finer(day: &str, times: u32) -> String {
    day.lines().fold(String::new(), |all, line| {
        if let Some((pipe, cells)) = line.split_once(" cells=") {
            return format!("{all}{pipe} cells={}\n", times * cells.parse::<u32>().unwrap());
        }
        assert!(!line.starts_with("pipe "), "this pipe doesn't say how many cells it has: {line}");
        all + line + "\n"
    })
}

fn seen(day: &DayReport) -> Seen {
    Seen {
        swing: day.swing_kg.get(),
        lows: day.lows.iter().map(|l| l.pressure_pa.get()).collect(),
        work: day.stations.iter().map(|s| s.work_j.get()).collect(),
    }
}

/// How far `got` is from `want` in each of the contract's three.
fn apart(got: &Seen, want: &Seen) -> [f64; 3] {
    assert!(got.lows.len() == want.lows.len() && got.work.len() == want.work.len());
    let share = |got: f64, want: f64| if want == 0.0 { if got == 0.0 { 0.0 } else { f64::INFINITY } } else { (got / want - 1.0).abs() };
    let lows = got.lows.iter().zip(&want.lows).map(|(g, w)| (g - w).abs() / 1e6);
    let work = got.work.iter().zip(&want.work).map(|(g, w)| share(*g, *w));
    [share(got.swing, want.swing), lows.fold(0.0, f64::max), work.fold(0.0, f64::max)]
}

/// Runs `check` on every seed, on up to eight threads.
fn each(seeds: u32, check: impl Fn(u32) -> [f64; 3] + Sync) -> Vec<[f64; 3]> {
    let threads = u32::try_from(std::thread::available_parallelism().map_or(1, |n| n.get().min(8))).unwrap();
    let check = &check;
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|t| s.spawn(move || (t..seeds).step_by(threads as usize).map(check).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

fn holds(name: &str, days: &[[f64; 3]], share_of_contract: f64) {
    for (i, (what, limit)) in CONTRACT.iter().enumerate() {
        let mut all: Vec<f64> = days.iter().map(|d| d[i]).collect();
        all.sort_by(f64::total_cmp);
        let p95 = all[(all.len() * 95).div_ceil(100) - 1];
        println!("{name}, {what}: 95th percentile {p95:.5}, worst {:.5}, limit {limit}", all[all.len() - 1]);
        assert!(p95 <= limit * share_of_contract, "{name}, {what}: 95th percentile {p95} against {limit} × {share_of_contract}");
    }
}

#[test]
fn the_usual_step_keeps_its_contract_on_a_hundred_days_of_each_network() {
    for (name, day) in NETWORKS {
        let days = each(DAYS, |seed| {
            let text = day(seed);
            apart(&seen(&run(&text, "run hours=24")), &seen(&run(&finer(&text, 4), REFERENCE)))
        });
        assert_eq!(days.len(), 100);
        holds(name, &days, 1.0);
    }
}

/// The reference against one with half its steps and half its cells' length: it must have settled to a fifth of the contract.
#[test]
fn the_reference_has_settled() {
    for (name, day) in NETWORKS {
        let days = each(4, |seed| {
            let text = finer(&day(seed), 4);
            apart(&seen(&run(&text, REFERENCE)), &seen(&run(&finer(&text, 2), "run hours=24 step_s=30 event_step_s=2")))
        });
        holds(name, &days, 0.2);
    }
}

/// The gate can fail: taken at half an hour from the event on, the same days break it.
#[test]
fn a_step_that_ignores_events_breaks_the_contract() {
    let days = each(24, |seed| {
        let text = y_day(seed);
        apart(&seen(&run(&text, "run hours=24 step_s=1800 event_step_s=1800")), &seen(&run(&finer(&text, 4), REFERENCE)))
    });
    assert!(days.iter().filter(|d| d.iter().zip(CONTRACT).any(|(off, (_, limit))| *off > limit)).count() > 2, "{days:?}");
}

/// The cells of the acoustic reference, m. At a pipeline's speed of sound that is a step of 1.7 s.
const CELL: f64 = 1_500.0;

/// R2 against R3: the same hundred days of each network, by equations that keep every wave.
#[test]
fn the_usual_step_keeps_its_contract_against_the_acoustic_solver() {
    for (name, day) in NETWORKS {
        let days = each(DAYS, |seed| {
            let text = day(seed);
            apart(&seen(&run(&text, "run hours=24")), &acoustic::day(&text, CELL))
        });
        assert_eq!(days.len(), 100);
        holds(&format!("{name} against R3"), &days, 1.0);
    }
}

/// The acoustic reference on cells half as long, and so with steps half as long: settled to a fifth of the contract.
#[test]
fn the_acoustic_solver_has_settled() {
    for (name, day) in NETWORKS {
        let days = each(4, |seed| {
            let text = day(seed);
            apart(&acoustic::day(&text, CELL), &acoustic::day(&text, CELL / 2.0))
        });
        holds(&format!("{name}, R3 on finer cells"), &days, 0.2);
    }
}

/// With nothing happening the acoustic reference stays where it starts. Started from the crate's settled state instead,
/// which leaves out the convective term, it moved by as much as 4e-4 of the gas in the pipes.
#[test]
fn the_acoustic_solver_starts_at_rest() {
    for (name, day) in NETWORKS {
        for seed in 0..2 {
            let text: String = day(seed).lines().filter(|l| !l.starts_with("at ")).flat_map(|l| [l, "\n"]).collect();
            let gas = run(&text, "run hours=24").start.linepack_kg.get();
            let moved = acoustic::day(&text, CELL).swing / gas;
            assert!(moved < 2e-5, "{name}, day {seed}: {moved} of the gas moved");
        }
    }
}

/// The comparison notices a wrong pipe: one with walls four times as rough, given to R3 alone, breaks the contract.
#[test]
fn the_acoustic_solver_disagrees_about_a_different_pipe() {
    let days = each(8, |seed| {
        let text = line_day(seed);
        apart(&seen(&run(&text, "run hours=24")), &acoustic::day(&text.replace("roughness_m=1.5e-5", "roughness_m=6e-5"), CELL))
    });
    assert!(days.iter().all(|d| d.iter().zip(CONTRACT).any(|(off, (_, limit))| *off > limit)), "{days:?}");
}
