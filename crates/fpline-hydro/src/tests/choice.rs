//! Which steps are the cheapest that are accurate enough, held against the same runs written out as documents.

use crate::{Choice, DayReport, Model, Refused, Way};

const TRIP: &str = include_str!("../../../../fixtures/linepack/trip-line.net");
const RUN: &str = "run hours=24";

fn choose(text: &str, within: &str) -> Choice {
    Model::read(text).and_then(|m| m.choose(within)).unwrap_or_else(|why| panic!("{why}"))
}

/// The refusal's code and words.
fn refused(text: &str, within: &str) -> (Option<u16>, String) {
    let why = Model::read(text).unwrap().choose(within).unwrap_err();
    (why.code(), why.to_string())
}

/// The way with these steps, or the settled state for `None`.
fn way(c: &Choice, steps: Option<(f64, f64)>) -> &Way {
    let at = |w: &&Way| w.step_s.zip(w.event_step_s).map(|(a, b)| (a.get(), b.get())) == steps;
    c.ways.iter().find(at).unwrap_or_else(|| panic!("nothing tried {steps:?}"))
}

/// The trip line's day with these steps, and its pipes cut into `cells`, by way of the document alone.
fn day(cells: u32, step: u32, event_step: u32) -> DayReport {
    let text = TRIP.replace("cells=20", &format!("cells={cells}")).replace(RUN, &format!("{RUN} step_s={step} event_step_s={event_step}"));
    Model::read(&text).unwrap().day().unwrap()
}

#[test]
fn a_long_step_cut_short_after_events_is_the_cheapest_that_is_accurate_enough() {
    let c = choose(TRIP, "");
    let best = &c.ways[c.chosen];
    assert_eq!((best.rung, best.own, &best.why_not), ("R2", false, &None));
    assert_eq!(best, way(&c, Some((1_800.0, 30.0))));
    // Only one is chosen, and every other says why it isn't.
    assert_eq!(c.ways.iter().filter(|w| w.why_not.is_none()).count(), 1);

    // Its error is the one found by writing both runs out as documents.
    let (coarse, fine) = (day(20, 1_800, 30), day(80, 60, 4));
    let error = best.error.as_ref().unwrap();
    let swing = 100.0 * (coarse.swing_kg.get() / fine.swing_kg.get() - 1.0).abs();
    let low = (coarse.lows[0].pressure_pa.get() - fine.lows[0].pressure_pa.get()).abs();
    let work = 100.0 * (coarse.stations[0].work_j.get() / fine.stations[0].work_j.get() - 1.0).abs();
    assert!(swing > 0.1 && (error.swing_percent.unwrap().get() - swing).abs() < 1e-9, "{error:?} against {swing}");
    assert!(low > 100.0 && (error.lowest_pressure_pa.get() - low).abs() < 1e-6, "{error:?} against {low}");
    assert!((error.work_percent.unwrap().get() - work).abs() < 1e-9, "{error:?} against {work}");
    assert_eq!((best.steps, best.iterations), (coarse.receipt.steps, coarse.receipt.iterations));
    assert_eq!((c.finer_cells, c.finer_iterations), (4, fine.receipt.iterations));

    // The same step carried straight through the trip is cheaper still, and too far off to use.
    let blunt = way(&c, Some((1_800.0, 1_800.0)));
    assert!(blunt.iterations < best.iterations && blunt.error.as_ref().unwrap().swing_percent.unwrap().get() > 1.0);
    assert!(blunt.why_not.as_ref().unwrap().starts_with("the swing in stored gas is off by "), "{blunt:?}");
    // The settled state misses the whole swing.
    let settled = way(&c, None);
    assert_eq!((settled.rung, settled.iterations, settled.error.as_ref().unwrap().swing_percent.unwrap().get()), ("R1", 0, 100.0));
    // The document's own steps are accurate and cost more.
    let own = way(&c, Some((300.0, 30.0)));
    assert!(own.own && own.iterations > 2 * best.iterations);
    assert!(own.why_not.as_ref().unwrap().starts_with("accurate enough, but it takes "), "{own:?}");
}

#[test]
fn a_run_where_nothing_happens_needs_only_the_settled_state() {
    let quiet: String = TRIP.lines().filter(|l| !l.starts_with("at ")).flat_map(|l| [l, "\n"]).collect();
    let c = choose(&quiet, "");
    let best = &c.ways[c.chosen];
    assert_eq!((best.rung, best.step_s, best.iterations), ("R1", None, 0));
    let error = best.error.as_ref().unwrap();
    assert_eq!(error.swing_percent.unwrap().get(), 0.0);
    assert!(error.lowest_pressure_pa.get() < 200.0 && error.work_percent.unwrap().get() < 0.1, "{error:?}");
}

#[test]
fn asking_for_more_costs_more_until_nothing_can_judge_it() {
    let least = |c: &Choice| c.ways[c.chosen].iterations;
    let (usual, strict) = (choose(TRIP, ""), choose(TRIP, "swing_percent=0.3"));
    assert!(least(&strict) > least(&usual));
    assert_eq!(&strict.ways[strict.chosen], way(&strict, Some((300.0, 30.0))));
    assert_eq!(strict.allowed.swing_percent.unwrap().get(), 0.3);
    // Allowing more never costs more.
    assert!(least(&choose(TRIP, "swing_percent=5 pressure_pa=100000 work_percent=5")) < least(&usual));

    // The finest run made has itself only settled to 0.027% of the swing.
    let (code, why) = refused(TRIP, "swing_percent=0.01");
    assert_eq!(code, Some(230));
    assert!(why.contains("fine enough to judge") && why.contains("the swing in stored gas"), "{why}");
}

/// Cells of 50 km leave even the finer run far from settled, so there is nothing to choose by.
#[test]
fn a_mesh_too_coarse_to_judge_is_refused_by_name() {
    let (code, why) = refused(&TRIP.replace("cells=20", "cells=2"), "");
    assert_eq!(code, Some(230));
    assert!(why.contains("a customer's lowest pressure") && why.contains("shorter cells"), "{why}");
}

/// Steps the document asks for and the method refuses are passed over with the method's reason.
#[test]
fn a_documents_own_steps_are_always_tried() {
    let c = choose(&TRIP.replace(RUN, "run hours=24 step_s=3600"), "");
    let own = c.ways.iter().find(|w| w.own).unwrap();
    assert_eq!((own.step_s.unwrap().get(), &own.error), (3_600.0, &None));
    assert!(own.why_not.as_ref().unwrap().contains("go up to 1800 s"), "{own:?}");
    assert_eq!(&c.ways[c.chosen], way(&c, Some((1_800.0, 30.0))));
}

#[test]
fn a_question_that_cannot_be_answered_says_so() {
    // A year on this line would take half a million steps to judge.
    let (code, why) = refused(&TRIP.replace("hours=24", "hours=8760"), "");
    assert!(code == Some(230) && why.contains("fewer hours"), "{code:?} {why}");
    let (code, why) = refused(&TRIP.replace("cells=20", "cells=600"), "");
    assert!(code == Some(230) && why.contains("upstream already has 600"), "{code:?} {why}");
    for within in ["speed=1", "swing_percent", "swing_percent=0", "pressure_pa=-5", "work_percent=lots", "swing_percent=1 swing_percent=2"] {
        let why = Model::read(TRIP).unwrap().choose(within).unwrap_err();
        assert!(matches!(why, Refused::Model(_)), "{within}: {why:?}");
    }
}
