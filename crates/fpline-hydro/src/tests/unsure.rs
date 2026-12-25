//! How well a day's change in stored gas is known, held against the closed form for one pipe and against days drawn at random.

use crate::run::{Change, Event, Plan, day};
use crate::tests::fixtures::trip_line;
use crate::unsure::{Draws, Unsure, bell, change, judge, judge_on};
use crate::{DailyChange, Model, Refused};

const TRIP: &str = include_str!("../../../../fixtures/linepack/trip-line.net");
/// 20 km between two held pressures. It settles in minutes, so by the end of a day it stands where its ends put it.
const PIPE: &str = "system SYS-ONE-PIPE
gas molar_mass_kg_mol=0.0174 temperature_k=288.15 viscosity_pa_s=1.1e-5 z=0.88
place a pressure_pa=7.0e6
place b pressure_pa=5.5e6
pipe line a b length_m=20000 bore_m=0.8763 friction=0.009 cells=16
run hours=24";

fn known(text: &str, how: &str) -> DailyChange {
    Model::read(text).and_then(|m| m.daily_change(how)).unwrap_or_else(|why| panic!("{how}: {why}"))
}

/// The gas in `PIPE` with its ends at `a` and `b`, kg: §13.9's closed form.
fn held(a: f64, b: f64) -> f64 {
    let area = std::f64::consts::PI * 0.8763 * 0.8763 / 4.0;
    let mean = 2.0 / 3.0 * (a + b - a * b / (a + b));
    area * 20_000.0 * mean * 0.0174 / (0.88 * crate::gas::R * 288.15)
}

#[test]
fn a_drift_moves_the_change_by_the_closed_form_and_a_standing_error_cancels() {
    let (a, b, d) = (7.0e6, 5.5e6, 1e5);
    let got = known(PIPE, "drift_pa=100000");
    let most = |up: f64, down: f64| (up - held(a, b)).abs().max((down - held(a, b)).abs());
    let want = [most(held(a + d, b), held(a - d, b)), most(held(a, b + d), held(a, b - d))];
    let find = |c: &DailyChange, what: &str| c.from.iter().find(|(w, _)| w == what).unwrap_or_else(|| panic!("no {what} in {c:?}")).1.get();
    for (place, want) in ["a", "b"].iter().zip(want) {
        let moved = find(&got, &format!("the drift in the pressure held at {place}"));
        assert!((moved / want - 1.0).abs() < 2e-3, "{place}: {moved} against {want}");
    }
    // Two independent inputs reach further together than the larger alone, and less far than both at full stretch.
    let (wide, alone) = (got.p95_kg.get() - got.p05_kg.get(), [got.from[0].1.get(), got.from[1].1.get()]);
    assert!(wide > 2.0 * alone[0] && wide < 2.0 * (alone[0] + alone[1]), "{got:?}");
    assert!((got.width_percent.get() - 100.0 * wide / got.delivered_kg.get()).abs() < 1e-9);
    assert!(alone[0] >= alone[1]);
    assert_eq!(got.runs, 106);
    // Nothing happens on this day, and the same error at both ends of it leaves nothing between them.
    assert!(got.change_kg.get().abs() < 1e-6 * held(a, b));
    let standing = known(PIPE, "pressure_pa=100000 efficiency_percent=5 temperature_k=3");
    assert!(standing.p95_kg.get() - standing.p05_kg.get() < 1e-6 * held(a, b), "{standing:?}");
    assert!(standing.loss_shows);
}

/// On this day the station sits close to where its power runs out, so how far a drift reaches depends on the other inputs.
/// A range that adds up each input's own move holds only 86 days in a hundred here.
#[test]
fn the_range_holds_nine_days_in_ten_drawn_at_random() {
    const DAYS: u32 = 1_000;
    let net = trip_line(10);
    let link = net.link("station").unwrap();
    let events: Vec<Event> = [(2.0, false), (4.0, true)].map(|(h, on)| Event { at: h * 3_600.0, change: Change::Running { link, on } }).into();
    let plan = Plan { step: 900.0, ..Plan::default() };
    let unsure = Unsure { pressure: 5e4, drift: 1e5, take: 0.02, efficiency: 0.05, temperature: 3.0 };
    let range = judge(&net, &events, plan, &unsure).unwrap();
    let (inputs, events) = (unsure.inputs(&net, &events), unsure.events(&net, &events));
    let mut draws = Draws(209);
    let mut inside = 0;
    for _ in 0..DAYS {
        let (mut net, mut events) = (net.clone(), events.clone());
        for (input, half) in &inputs {
            input.shift(half * bell(draws.even().max(1e-9)), &mut net, &mut events);
        }
        let got = change(&day(&net, None, &events, plan).unwrap());
        inside += u32::from((range.p05_kg.get()..=range.p95_kg.get()).contains(&got));
    }
    // 900 expected. Chance alone moves the count by 9.5, and a range from 100 days is a little wide.
    assert!((872..=945).contains(&inside), "{inside} of {DAYS} inside {range:?}");
}

#[test]
fn lost_gas_shows_only_when_the_pressures_are_known_well_enough() {
    let (tight, loose) = (known(TRIP, "drift_pa=5000"), known(TRIP, "drift_pa=200000"));
    assert!(tight.loss_shows && tight.width_percent.get() < 0.2, "{tight:?}");
    assert!(!loose.loss_shows && loose.width_percent.get() > 0.2, "{loose:?}");
    // With one input off, the ends of its range are the ends of the answer's.
    let reach = (tight.p95_kg.get() - tight.change_kg.get()).max(tight.change_kg.get() - tight.p05_kg.get());
    assert!((reach / tight.from[0].1.get() - 1.0).abs() < 0.02, "{tight:?}");
    // The day itself is the document's, whatever isn't known about it.
    let m = Model::read(TRIP).unwrap().day().unwrap();
    for c in [&tight, &loose] {
        assert_eq!(c.change_kg.get(), m.end.linepack_kg.get() - m.start.linepack_kg.get());
        // 220 kg/s for a day.
        assert!((c.delivered_kg.get() / (220.0 * 86_400.0) - 1.0).abs() < 1e-7, "{c:?}");
        assert_eq!(c.limit_percent.get(), 0.2);
    }
    // Everything that may be off is named, once each.
    let all = known(TRIP, "pressure_pa=1000 drift_pa=1000 take_percent=1 efficiency_percent=1 temperature_k=1");
    let mut names: Vec<&str> = all.from.iter().map(|(what, _)| what.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "the drift in the pressure held at inlet",
            "the friction in downstream",
            "the friction in upstream",
            "the gas temperature",
            "the pressure held at inlet",
            "what city takes",
        ]
    );
}

/// A power plant that starts at 6 in the morning takes nothing when the day begins. What it goes on to take is no better known
/// than what anyone else takes.
#[test]
fn a_customer_who_starts_during_the_day_is_unsure_too() {
    let with = |q: f64| format!("{TRIP}\nat 6 take suction {q}\n");
    let got = known(&with(40.0), "take_percent=1");
    let mut names: Vec<&str> = got.from.iter().map(|(what, _)| what.as_str()).collect();
    names.sort_unstable();
    // The outlet never takes anything.
    assert_eq!(names, ["what city takes", "what suction takes"]);
    // It moves the change by as much as writing 1% more or less in the document does.
    let day = |q: f64| {
        let day = Model::read(&with(q)).unwrap().day().unwrap();
        day.end.linepack_kg.get() - day.start.linepack_kg.get()
    };
    let most = (day(40.4) - day(40.0)).abs().max((day(39.6) - day(40.0)).abs());
    let moved = got.from.iter().find(|(what, _)| what == "what suction takes").unwrap().1.get();
    assert!(most > 0.0 && (moved / most - 1.0).abs() < 1e-4, "{moved} against {most}");
    // One who is told to take nothing during the day is no customer.
    assert_eq!(known(&with(0.0), "take_percent=1").from.len(), 1);
}

/// Threads share the days out. Neither an answer nor the reason there is none may depend on how many there are.
#[test]
fn the_answer_is_the_same_bits_on_one_two_and_eight_threads() {
    let net = trip_line(10);
    let plan = Plan { step: 900.0, ..Plan::default() };
    let unsure = Unsure { drift: 1e5, take: 0.02, efficiency: 0.05, ..Unsure::default() };
    let one = judge_on(1, &net, &[], plan, &unsure).unwrap();
    let bits = |c: &DailyChange| -> Vec<u64> {
        let ends = [c.change_kg, c.p05_kg, c.p95_kg, c.delivered_kg, c.width_percent];
        ends.iter().chain(c.from.iter().map(|(_, kg)| kg)).map(|v| v.get().to_bits()).collect()
    };
    assert!(one.p05_kg.get() < one.p95_kg.get() && one.from.len() > 2, "{one:?}");
    // Where there are more threads than days, no more are started than there are days.
    for hands in [2, 3, 8, 500] {
        let many = judge_on(hands, &net, &[], plan, &unsure).unwrap();
        assert_eq!((bits(&many), &many), (bits(&one), &one), "{hands} threads");
    }
    // The day as written is sound, but a range this wide reaches pressures no gas could have on many of the others.
    let wide = Unsure { pressure: 8e6, ..unsure };
    let whys = [1, 2, 8].map(|hands| judge_on(hands, &net, &[], plan, &wide).unwrap_err().to_string());
    assert!(whys[0].contains("at one end of its range") && whys.iter().all(|why| *why == whys[0]), "{whys:?}");
}

#[test]
fn the_change_lies_in_its_own_range_however_narrow() {
    for how in ["drift_pa=10", "drift_pa=1000", "take_percent=0.01"] {
        let c = known(TRIP, how);
        assert!(c.p05_kg.get() < c.change_kg.get() && c.change_kg.get() < c.p95_kg.get(), "{how}: {c:?}");
    }
}

#[test]
fn a_question_about_nothing_or_about_too_much_is_refused() {
    let refused = |text: &str, how: &str| Model::read(text).unwrap().daily_change(how).unwrap_err();
    for how in ["", "drift_pa=0", "drift_pa=-5", "drift_pa", "speed=1", "take_percent=lots", "drift_pa=1 drift_pa=2"] {
        let why = refused(TRIP, how);
        assert!(matches!(why, Refused::Model(_)), "{how}: {why:?}");
    }
    let why = refused(&TRIP.replace("hours=24", "hours=48"), "drift_pa=1000");
    assert!(why.to_string().contains("24 hours"), "{why}");
    let why = refused(&TRIP.replace("hours=24", "hours=24 step_s=1"), "drift_pa=1000 efficiency_percent=1");
    assert!(why.code() == Some(230) && why.to_string().contains("longer steps"), "{why}");
    // A range that reaches a pressure no gas could have is named, not cut short.
    let why = refused(TRIP, "pressure_pa=8e6");
    assert!(why.code() == Some(230) && why.to_string().contains("the pressure held at inlet"), "{why}");
}
