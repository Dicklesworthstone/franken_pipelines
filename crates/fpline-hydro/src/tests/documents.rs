//! The network document and the public answers.

use crate::{Model, Refused, Surge};

const TRIP: &str = include_str!("../../../../fixtures/linepack/trip-line.net");
const Y: &str = include_str!("../../../../fixtures/linepack/y-network.net");

fn why(text: &str) -> String {
    match Model::read(text) {
        Err(Refused::Model(why)) => why,
        other => panic!("expected the document to be refused, got {other:?}"),
    }
}

#[test]
fn the_trip_line_document_runs_its_day() {
    let model = Model::read(TRIP).unwrap();
    assert_eq!((model.system(), model.customers().collect::<Vec<_>>()), ("SYS-TRIP-LINE", vec!["city"]));
    let d = model.day().unwrap();
    // scripts/hydro_reference.py: swing 365,414 kg, lowest delivery 4.7383 MPa at 4.15 h, 159.493 MWh.
    assert!((d.swing_kg.get() - 365_414.0).abs() < 3_654.0);
    let low = &d.lows[0];
    assert!((low.pressure_pa.get() - 4_738_267.0).abs() < 0.05e6 && low.place == "city");
    // The city needs 5.0 MPa and first misses it more than an hour after the trip.
    let below = low.below_from_hour.unwrap().get();
    assert!(!d.all_met && (3.0..4.0).contains(&below), "{below}");
    assert_eq!(d.stations[0].name, "midway");
    assert!((d.stations[0].work_j.get() / 3.6e9 - 159.493).abs() < 1.6);
    // 8,500 Btu for every horsepower-hour, and 1.108 of it again for the higher heating value.
    let burnt = d.stations[0].fuel_dth.unwrap().get();
    assert!((burnt - 159_493.0 / 0.745_699_9 * 8_500.0 * 1.108 / 1e6).abs() < 0.01 * burnt, "{burnt}");
    assert_eq!(d.receipt.switches[0].1, ["outlet-pressure"]);
    assert_eq!(d.receipt.switches[0].2, ["shut"]);
    assert!(d.receipt.worst_mass_error.get() <= 1e-12 && d.receipt.network_digest.len() == 64);
    // What came in less what went out over the day is what the line gained, and it ends where it began.
    assert!((d.end.linepack_kg.get() - d.start.linepack_kg.get()).abs() < 1.0);
    // Every place has a pressure for every hour reported, and the lowest of the city's is the one named.
    assert!(d.pressures_pa.len() == 4 && d.pressures_pa.iter().all(|(_, all)| all.len() == d.linepack_kg.len()));
    let (place, all) = &d.pressures_pa[3];
    assert_eq!((place.as_str(), all.iter().map(|p| p.get()).fold(f64::MAX, f64::min)), ("city", low.pressure_pa.get()));
    let pipes: f64 = d.start.pipes_kg.iter().map(|(_, m)| m.get()).sum();
    assert!((pipes - d.start.linepack_kg.get()).abs() < 1e-3);
}

#[test]
fn the_y_document_is_the_same_network_as_the_builders() {
    let snap = Model::read(Y).unwrap().steady().unwrap();
    let net = super::fixtures::y_network(4);
    let (state, _) = crate::solve::Solver::new(&net).steady(None).unwrap();
    assert_eq!(snap.places.len(), 26);
    for (reading, want) in snap.places.iter().zip(&state.pressure) {
        assert!((reading.pressure_pa.get() - want).abs() < 1e-3, "{reading:?} against {want}");
    }
    assert_eq!(snap.links.iter().map(|l| l.held_by).collect::<Vec<_>>(), ["outlet-pressure", "pressure-ratio", "shaft-power"]);
    let c = Model::read(Y).unwrap().capacity("P025").unwrap();
    assert!(c.most_kg_s.get() > 150.0 && c.now_kg_s.get() == 150.0);
    assert!(c.binding.iter().any(|b| b.limit == "delivery pressure") && c.binding.iter().any(|b| b.at == "trunk"), "{:?}", c.binding);
}

#[test]
fn an_added_event_lands_in_its_place_and_the_rest_stands() {
    let mut model = Model::read(TRIP).unwrap();
    model.add("at 3 take city 100").unwrap();
    assert_eq!(model.events().iter().map(|e| e.what.as_str()).collect::<Vec<_>>(), ["stop midway", "take city 100", "start midway"]);
    let (eased, planned) = (model.day().unwrap(), Model::read(TRIP).unwrap().day().unwrap());
    assert!(eased.lows[0].pressure_pa.get() > planned.lows[0].pressure_pa.get() + 0.2e6);
    // Raising the setpoint past what the outlet is allowed is refused, and so is an hour outside the run.
    let mut over = Model::read(TRIP).unwrap();
    over.add("at 5 outlet midway 7.3e6").unwrap();
    assert_eq!(over.day().unwrap_err().code(), Some(490));
    let mut late = Model::read(TRIP).unwrap();
    late.add("at 30 stop midway").unwrap();
    assert!(matches!(late.day(), Err(Refused::Model(_))));
}

/// Whoever took gas at any time in the day is in its report, with the shortfall they had before they were cut off.
#[test]
fn a_customer_cut_off_during_the_day_is_still_in_its_report() {
    let mut model = Model::read(TRIP).unwrap();
    for event in ["at 1 take outlet 5", "at 2 take outlet 0", "at 5 take city 0"] {
        model.add(event).unwrap();
    }
    let d = model.day().unwrap();
    assert_eq!(d.lows.iter().map(|l| l.place.as_str()).collect::<Vec<_>>(), ["outlet", "city"]);
    let below = d.lows[1].below_from_hour.expect("the city fell short before it was cut off").get();
    assert!(!d.all_met && (3.0..4.0).contains(&below), "{below}");
}

#[test]
fn a_steady_state_below_a_customers_floor_names_the_customer() {
    let text = TRIP.replace("floor_pa=5.0e6", "floor_pa=6.0e6");
    let refused = Model::read(&text).unwrap().steady().unwrap_err();
    assert_eq!(refused.code(), Some(131));
    let Refused::Infeasible(all) = refused else { panic!("{refused}") };
    assert_eq!((all[0].at.as_str(), all[0].needs().unwrap().get()), ("city", 6.0e6));
    assert!((all[0].manages().unwrap().get() - 5_688_211.0).abs() < 100.0);
}

#[test]
fn a_document_with_a_mistake_is_refused_with_the_line() {
    for (from, to, says) in [
        // A misspelt name is refused either way: as missing where the line needs it, as unknown where it doesn't.
        ("bore_m=0.8763", "bore=0.8763", "bore_m is missing in: pipe upstream"),
        ("power_w=8.0e6", "power=8.0e6", "power isn't something"),
        ("take_kg_s=220", "take_kg_s=lots", "`lots` should be a number"),
        ("outlet_pa=7.0e6 power_w=8.0e6 ", "", "midway has a setting that isn't usable"),
        ("pipe upstream inlet", "pipe upstream intake", "no place is called intake"),
        ("place suction", "place outlet", "two places are called outlet"),
        ("pressure_pa=7.0e6", "", "nothing holds a pressure"),
        ("system SYS-TRIP-LINE", "", "needs a system line"),
        ("at 2 stop midway", "at 2 stop nowhere", "is called nowhere"),
        ("at 2 stop midway", "at 2 explode midway", "isn't understood"),
        ("run hours=24", "run hours=24\nrun hours=12", "repeats one"),
    ] {
        let text = TRIP.replacen(from, to, 1);
        assert_ne!(text, TRIP, "{from}");
        let got = why(&text);
        assert!(got.contains(says), "{from} → {to}: {got}");
    }
    assert!(why("").contains("needs a gas line"));
}

#[test]
fn a_fast_valve_makes_the_whole_rise_and_a_slow_one_makes_less() {
    let read = |shut: &str, limit: &str| {
        Surge::read(&format!(
            "surge length_m=10500 bore_m=0.5 wave_m_s=1050 density_kg_m3=850 friction=0 head_m=400 speed_m_s=2 shut_s={shut} limit_pa={limit} vapour_pa=5e4"
        ))
        .unwrap()
        .check()
    };
    // An echo takes 20 s. Anything faster feels the whole of 850 × 1,050 × 2.
    for shut in ["0", "19"] {
        let r = read(shut, "9e6").unwrap();
        assert!((r.peak_pa.get() - r.before_pa.get() - 1_785_000.0).abs() < 2.0, "{shut}: {r:?}");
    }
    let slow = read("120", "9e6").unwrap();
    assert!(slow.peak_pa.get() - slow.before_pa.get() < 0.5 * 1_785_000.0, "{slow:?}");
    let over = read("0", "5.0e6").unwrap_err();
    assert_eq!(over.code(), Some(490));
    assert!(matches!(Surge::read("surge length_m=1"), Err(Refused::Model(_))));
}

/// The wave comes back from the tank as far below the head as it went above it: 1,050 × 2 / g = 214.1 m.
#[test]
fn a_surge_that_would_part_the_liquid_has_no_peak_to_give() {
    let check = |head: f64, shut: f64, limit: &str| {
        let text = format!("surge length_m=10500 bore_m=0.5 wave_m_s=1050 density_kg_m3=850 friction=0 head_m={head} speed_m_s=2 shut_s={shut} limit_pa={limit} vapour_pa=5e4");
        Surge::read(&text).unwrap().check()
    };
    assert!(check(215.0, 0.0, "9e6").is_ok());
    let parts = check(200.0, 0.0, "9e6").unwrap_err();
    assert_eq!(parts.code(), Some(230));
    assert!(parts.to_string().contains("pull the line 14 m below the pressure of the air"), "{parts}");
    // Shut slowly, the same line keeps its liquid whole. A peak already over the limit is refused for that first.
    assert!(check(200.0, 120.0, "9e6").is_ok());
    assert_eq!(check(200.0, 0.0, "3e6").unwrap_err().code(), Some(490));
}

/// Propane boils at some 750 kPa, or 132.3 m of itself above the pressure of the air. This wave falls 800 × 2 / g = 163.1 m.
#[test]
fn propane_parts_while_a_gauge_still_reads_a_pressure() {
    let check = |head: f64, vapour: &str| {
        let text = format!("surge length_m=10500 bore_m=0.5 wave_m_s=800 density_kg_m3=500 friction=0 head_m={head} speed_m_s=2 shut_s=0 limit_pa=9e6 vapour_pa={vapour}");
        Surge::read(&text).and_then(|s| s.check())
    };
    // 250 m of head falls to 86.9 m: 426 kPa on a gauge, and too little to hold propane.
    let parts = check(250.0, "7.5e5").unwrap_err();
    assert_eq!(parts.code(), Some(230));
    assert!(parts.to_string().contains("pull the line 45 m below the pressure at which it boils"), "{parts}");
    assert!(check(295.0, "7.5e5").is_err());
    assert!(check(296.0, "7.5e5").is_ok());
    // A liquid that boils below the pressure of the air has the air's for its floor.
    assert!(check(250.0, "5e4").is_ok());
    assert!(check(163.0, "5e4").is_err());
    // At 130 m it boils before the valve moves. The pressure has to be given, and it can't be nothing.
    assert!(check(130.0, "7.5e5").unwrap_err().to_string().contains("already boil"));
    assert!(check(250.0, "0").is_err());
    let without = Surge::read("surge length_m=10500 bore_m=0.5 wave_m_s=800 density_kg_m3=500 friction=0 head_m=250 speed_m_s=2 shut_s=0 limit_pa=9e6");
    assert!(without.unwrap_err().to_string().contains("vapour_pa is missing"));
}
