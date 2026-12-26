//! Laws the solver must keep whatever the network: mass, dissipation, order of accuracy, units, and honest limits.

use super::fixtures::{GAS, MACHINE, METHANE, one_pipe, pipe, scale_case, station, trip_line, y_network};
use crate::friction::{Drag, LAMINAR, ROUGH, colebrook, signed};
use crate::math::ln;
use crate::network::{Boundary, Device, Link, Network, Place, Relief};
use crate::run::{Change, Day, Event, Plan, day};
use crate::solve::{Mode, Solver, State, Step};
use crate::Refused;
use std::f64::consts::{LN_2, LN_10};

fn steady(net: &Network) -> State {
    net.check().unwrap();
    Solver::new(net).steady(None).unwrap().0
}

fn code(result: Result<Day, Refused>) -> Option<u16> {
    result.map(|d| d.receipt.steps).unwrap_err().code()
}

/// P-03: friction always takes energy out, is smooth through zero flow, and follows 64/Re below 2,300.
#[test]
fn friction_opposes_the_flow_and_is_smooth_through_zero() {
    let (bore, viscosity) = (0.8763, 1.1e-5);
    for drag in [Drag::Roughness(1.5e-5), Drag::Constant(0.01)] {
        let at = |m: f64| signed(drag, m, bore, viscosity, 1.0);
        for m in [1e-6, 0.01, 0.02, 0.025, 0.5, 40.0, 400.0] {
            let ((up, slope), (down, same)) = (at(m), at(-m));
            assert!(up > 0.0 && slope > 0.0, "{drag:?} at {m}");
            assert_eq!((up, slope), (-down, same), "{drag:?} at {m}");
            let h = 1e-5 * m;
            let across = (at(m + h).0 - at(m - h).0) / (2.0 * h);
            assert!((across - slope).abs() < 1e-6 * slope, "{drag:?} at {m}: slope {slope}, differences give {across}");
        }
        assert_eq!(at(0.0).0, 0.0);
        assert!(at(0.0).1.is_finite());
    }
    // At rest the slope is the laminar one, 16πDμ.
    let rest = signed(Drag::Roughness(1.5e-5), 0.0, bore, viscosity, 1.0).1;
    assert!((rest - 16.0 * std::f64::consts::PI * bore * viscosity).abs() < 1e-12 * rest);
}

#[test]
fn the_friction_factor_joins_up_between_laminar_and_rough_flow() {
    let (bore, viscosity, height) = (0.8763, 1.1e-5, 1.5e-5);
    // The factor and the slope of the drag at a Reynolds number.
    let at = |re: f64| {
        let flow = re * std::f64::consts::PI * bore * viscosity / 4.0;
        let (drag, slope) = signed(Drag::Roughness(height), flow, bore, viscosity, 1.0);
        (drag / (flow * flow), slope)
    };
    assert!((at(1_000.0).0 - 0.064).abs() < 1e-15);
    for edge in [LAMINAR, ROUGH] {
        let (below, above) = (at(edge * (1.0 - 1e-9)), at(edge * (1.0 + 1e-9)));
        assert!((below.0 - above.0).abs() < 1e-7 * below.0, "a jump at Re {edge}: {below:?} {above:?}");
        assert!((below.1 - above.1).abs() < 1e-6 * below.1, "a kink at Re {edge}: {below:?} {above:?}");
    }
    // Colebrook's own equation, met to rounding.
    for re in [4e3, 1e5, 1e7, 1e8] {
        let x = colebrook(re, height / bore).0.sqrt().recip();
        assert!((x + 2.0 / LN_10 * ln(height / bore / 3.7 + 2.51 * x / re)).abs() < 1e-12 * x);
        assert!((at(re * (1.0 + 1e-12)).0 - 1.0 / (x * x)).abs() < 1e-10 / (x * x));
    }
}

/// INV-HYD-02: the steady state is the step with time left out, so a run from it with nothing happening stands still.
#[test]
fn a_steady_state_stays_put() {
    for net in [y_network(2), scale_case(1)] {
        let d = day(&net, None, &[], Plan { length: 21_600.0, ..Plan::default() }).unwrap();
        for (first, last) in d.moments[0].pressure.iter().zip(&d.last.pressure) {
            assert!((first - last).abs() < 1e-8 * first, "{first} drifted to {last}");
        }
        assert!(d.excursions.is_empty() && d.receipt.switches.is_empty() && d.receipt.halved == 0);
    }
}

fn trip(theta: f64) -> Day {
    let at = |at, on| Event { at, change: Change::Running { link: 0, on } };
    day(&trip_line(12), None, &[at(7_200.0, false), at(14_400.0, true)], Plan { theta, ..Plan::default() }).unwrap()
}

/// INV-HYD-01, and event-aligned steps: refined steps are counted apart from halved ones.
#[test]
fn no_step_makes_or_loses_gas_and_every_event_is_landed_on() {
    let d = trip(0.55);
    assert!(d.receipt.leak <= 1e-12, "a step lost {:e} of the gas", d.receipt.leak);
    for t in [7_200.0, 14_400.0, 86_400.0] {
        assert!(d.moments.iter().any(|m| m.at == t), "no step ended at {t} s");
    }
    let switches: Vec<_> = d.receipt.switches.iter().map(|s| (s.at, s.before[0], s.after[0])).collect();
    assert_eq!(switches, [(7_200.0, Mode::Outlet, Mode::Shut), (14_400.0, Mode::Open, Mode::Power)]);
    // 30 s, doubling to 300 s, is four short steps after each event.
    assert_eq!((d.receipt.refined, d.receipt.halved), (8, 0));
}

/// The scheme's order in time, away from events: two at θ = 0.5 and one above it. Four halvings are measured, not one.
///
/// At θ = 0.55 the error is aΔt + bΔt² with a small and b of the opposite sign, so long steps show an order below one. An
/// independent solution of this pipe gives, from 16 steps against 32 up to 512 against 1,024: 0.739, 0.885, 0.946, 0.974,
/// 0.987, 0.993. With b/a fitted to the first of those, that formula gives the other five to 2e-4. A fault in the scheme
/// would level off below one, so the order has to climb at every halving, and to pass 0.95 from 128 steps on.
#[test]
fn halving_the_step_gains_the_order_the_scheme_promises() {
    let mut net = one_pipe(200.0, 10);
    let begin = steady(&net);
    net.places[1].boundary = Boundary::Flow(230.0);
    let walk = |start: &State, seconds: f64, steps: u32, theta: f64| {
        let solver = Solver::new(&net);
        (0..steps).fold(start.clone(), |old, _| solver.settle(Some(Step { old: &old, seconds: seconds / f64::from(steps), theta }), &old).unwrap().0)
    };
    // Past the jump itself the pressure falls smoothly, and that stretch is what the order is measured on.
    let smooth = walk(&begin, 7_200.0, 720, 0.55);
    let exact = walk(&smooth, 7_200.0, 4_096, 0.5).pressure[1];
    let orders = |theta: f64| -> Vec<f64> {
        let gaps: Vec<f64> = [32, 64, 128, 256, 512].iter().map(|n| (walk(&smooth, 7_200.0, *n, theta).pressure[1] - exact).abs()).collect();
        gaps.windows(2).map(|g| ln(g[0] / g[1]) / LN_2).collect()
    };
    for (theta, order) in [(0.5, 2.0), (1.0, 1.0)] {
        let seen = orders(theta);
        assert!(seen.iter().all(|o| *o >= 0.95 * order), "θ = {theta}: orders {seen:?}");
    }
    let seen = orders(0.55);
    assert!(seen.windows(2).all(|o| o[0] < o[1]) && seen[2..].iter().all(|o| *o >= 0.95), "θ = 0.55: orders {seen:?}");
}

/// A-03 and KA-SUB-17: the solver decides on pure numbers. Doubling every pressure and flow is the same problem in other
/// units for constant friction and constant Z, and doubling is exact in binary, so every digit must follow.
#[test]
fn a_change_of_units_changes_no_decision() {
    let build = |k: f64| {
        let mut net = trip_line(6);
        net.pipes.iter_mut().for_each(|p| p.drag = Drag::Constant(0.0095));
        for p in &mut net.places {
            p.boundary = match p.boundary {
                Boundary::Pressure(v) => Boundary::Pressure(k * v),
                Boundary::Flow(v) => Boundary::Flow(k * v),
            };
        }
        net.links = vec![station("station", 1, 2, Some(k * 7.0e6), Some(1.3), None)];
        net
    };
    let change = |k: f64| Event { at: 1_800.0, change: Change::Demand { place: 3, flow: k * 180.0 } };
    let run = |k: f64| day(&build(k), None, &[change(k)], Plan { length: 14_400.0, ..Plan::default() }).unwrap();
    let (one, two) = (run(1.0), run(2.0));
    assert_eq!((one.receipt.steps, one.receipt.iterations), (two.receipt.steps, two.receipt.iterations));
    for (a, b) in one.moments.iter().zip(&two.moments) {
        assert_eq!(a.modes, b.modes);
        for (a, b) in a.pressure.iter().zip(&b.pressure).chain(a.supply.iter().zip(&b.supply)) {
            assert!((2.0 * a - b).abs() <= 1e-12 * b.abs().max(1.0), "{a} doubled is not {b}");
        }
    }
}

/// The same bits from one thread, two and eight.
#[test]
fn threads_do_not_change_a_bit() {
    let bits = || -> Vec<u64> { trip(0.55).last.inside.iter().flatten().map(|v| v.to_bits()).collect() };
    let alone = bits();
    for threads in [2, 8] {
        let all: Vec<_> = std::thread::scope(|s| {
            let started: Vec<_> = (0..threads).map(|_| s.spawn(bits)).collect();
            started.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(all.iter().all(|b| *b == alone));
    }
}

/// A delivery line behind a regulator, with a relief valve at the customer: 6.0 MPa in, 3.0 MPa held, 3.6 MPa allowed.
fn regulated() -> Network {
    let mut places: Vec<Place> = ["supply", "gate", "low side", "customer"].map(Place::junction).into();
    places[0].boundary = Boundary::Pressure(6.0e6);
    places[3].boundary = Boundary::Flow(20.0);
    places[3].limit = Some(3.6e6);
    places[3].relief = Some(Relief { set: 4.0e6, rate: 2e-5, failed: false });
    let pipes = vec![pipe("feeder", 0, 1, 20e3, 0.4064, 4), pipe("main", 2, 3, 15e3, 0.4064, 4)];
    let links = vec![Link { name: "regulator".into(), from: 1, to: 2, device: Device::Regulator { outlet: 3.0e6, stuck: false } }];
    Network { gas: GAS, places, pipes, links }
}

/// KA-HYD-09: faults are solved as they are and recorded; commands past a limit are refused.
#[test]
fn a_stuck_regulator_is_recorded_and_never_held_down_to_the_limit() {
    let net = regulated();
    let plan = Plan { length: 43_200.0, ..Plan::default() };
    let stuck = Event { at: 3_600.0, change: Change::StuckOpen { link: 0 } };
    let d = day(&net, None, &[stuck], plan).unwrap();
    assert_eq!(d.excursions.len(), 1, "{:?}", d.excursions);
    let e = &d.excursions[0];
    assert_eq!((e.place.as_str(), e.limit, e.end), ("customer", 3.6e6, None));
    assert_eq!((e.cause.as_str(), e.response.as_slice()), ("regulator stuck open", ["relief valve open".to_owned()].as_slice()));
    assert!(e.start > 3_600.0 && e.peak > 4.0e6 && e.peak == d.moments.iter().map(|m| m.pressure[3]).fold(0.0, f64::max));
    // With the relief valve jammed too, nothing holds the pressure back and the record says so.
    let both = day(&net, None, &[Event { at: 0.0, change: Change::ReliefFails { place: 3 } }, stuck], plan).unwrap();
    assert_eq!(both.excursions.len(), 1);
    assert_eq!(both.excursions[0].response, ["relief valve failed"]);
    assert!(both.excursions[0].peak > e.peak + 1e5, "{} against {}", both.excursions[0].peak, e.peak);
    // One that fails while it is lifted is recorded once, after its opening, however often it is said to fail.
    let fails = |at| Event { at, change: Change::ReliefFails { place: 3 } };
    let late = day(&net, None, &[stuck, fails(36_000.0), fails(40_000.0)], plan).unwrap();
    assert_eq!(late.excursions.len(), 1, "{:?}", late.excursions);
    assert_eq!(late.excursions[0].response, ["relief valve open", "relief valve failed"]);
    assert!(late.excursions[0].peak > e.peak, "{} against {}", late.excursions[0].peak, e.peak);
}

#[test]
fn a_command_above_the_operating_limit_is_refused() {
    let mut net = trip_line(4);
    net.places[2].limit = Some(7.2e6);
    let raise = Event { at: 60.0, change: Change::Outlet { link: 0, pressure: 7.3e6 } };
    assert_eq!(code(day(&net, None, &[raise], Plan::default())), Some(490));
    // The same limit refuses a network that starts out above it.
    net.places[2].limit = Some(6.9e6);
    assert_eq!(net.check().unwrap_err().code(), Some(490));
}

#[test]
fn a_new_operating_limit_changes_no_physics() {
    let mut net = trip_line(4);
    net.places[3].limit = Some(7.0e6);
    let lower = Event { at: 0.0, change: Change::Limit { place: 3, pressure: 5.0e6 } };
    // The first step after any event is short, so compare with a change of limit that changes nothing.
    let same = Event { at: 0.0, change: Change::Limit { place: 3, pressure: 7.0e6 } };
    let run = |e| day(&net, None, &[e], Plan { length: 7_200.0, ..Plan::default() }).unwrap();
    let (a, b) = (run(lower), run(same));
    assert_eq!(a.last, b.last);
    assert!(a.excursions.len() == 1 && b.excursions.is_empty());
}

/// The time above a limit runs from the moment the limit bites to the moment it lifts, and not between the solver's steps.
#[test]
fn time_above_a_limit_starts_and_ends_on_the_event_that_makes_it() {
    let mut net = trip_line(4);
    net.places[3].limit = Some(7.0e6);
    let limit = |at, pressure| Event { at, change: Change::Limit { place: 3, pressure } };
    let plan = Plan { length: 7_200.0, ..Plan::default() };
    let d = day(&net, None, &[limit(2_000.0, 5.0e6), limit(4_100.0, 6.5e6)], plan).unwrap();
    assert_eq!(d.excursions.len(), 1, "{:?}", d.excursions);
    let e = &d.excursions[0];
    assert_eq!((e.start, e.end, e.cause.as_str()), (2_000.0, Some(4_100.0), "a new limit at P003"));
    // A place that is above its limit before anything happens has been so from the start.
    net.places[3].limit = Some(5.0e6);
    let d = day(&net, None, &[], plan).unwrap();
    assert_eq!(d.excursions.len(), 1, "{:?}", d.excursions);
    let e = &d.excursions[0];
    assert_eq!((e.start, e.end, e.cause.as_str()), (0.0, None, "the starting state"));
}

#[test]
fn a_station_eases_off_when_its_inlet_reaches_the_floor() {
    let mut net = one_pipe(0.0, 4);
    net.places = ["field", "inlet", "outlet", "far"].map(Place::junction).into();
    net.places[0].boundary = Boundary::Pressure(5.0e6);
    net.places[3].boundary = Boundary::Pressure(6.0e6);
    net.pipes = vec![pipe("gathering", 0, 1, 80e3, 0.6, 4), pipe("line", 2, 3, 80e3, 0.6, 4)];
    net.links = vec![station("booster", 1, 2, None, Some(3.0), None)];
    let Device::Station(s) = &mut net.links[0].device else { unreachable!() };
    s.inlet = Some(3.5e6);
    let got = steady(&net);
    assert_eq!(Solver::new(&net).modes(&got), [Mode::Inlet]);
    assert!((got.pressure[1] - 3.5e6).abs() < 1.0 && got.pressure[2] < 3.0 * 3.5e6 && got.through[0] > 50.0);
}

/// Two lines joined by a valve, each with a held pressure at its far end.
fn valved(ends: [f64; 2], open: bool) -> Network {
    let mut places: Vec<Place> = ["west", "near", "beyond", "east"].map(Place::junction).into();
    places[0].boundary = Boundary::Pressure(ends[0]);
    places[3].boundary = Boundary::Pressure(ends[1]);
    let pipes = vec![pipe("west line", 0, 1, 30e3, 0.6, 4), pipe("east line", 2, 3, 30e3, 0.6, 4)];
    let links = vec![Link { name: "gate".into(), from: 1, to: 2, device: Device::Valve { open, loss: 2_000.0 } }];
    Network { gas: GAS, places, pipes, links }
}

#[test]
fn an_open_valve_takes_its_loss_whichever_way_the_gas_runs_and_a_shut_one_passes_nothing() {
    let (east, west) = (steady(&valved([7.0e6, 5.0e6], true)), steady(&valved([5.0e6, 7.0e6], true)));
    let flow = east.through[0];
    let mean = 0.5 * (GAS.density(east.pressure[1]).0 + GAS.density(east.pressure[2]).0);
    let drop = east.pressure[1] - east.pressure[2];
    assert!(flow > 50.0 && drop > 1e5 && (drop - 2_000.0 * flow * flow / mean).abs() < 1.0, "{flow} kg/s, {drop} Pa");
    // The same valve and lines seen from the other side carry the same gas back.
    assert!((west.through[0] + flow).abs() < 1e-6 * flow, "{} against {flow}", west.through[0]);
    assert!((west.pressure[1] - east.pressure[2]).abs() < 1.0 && (west.pressure[2] - east.pressure[1]).abs() < 1.0);
    // Shut, it leaves each side at its own pressure.
    let shut = steady(&valved([7.0e6, 5.0e6], false));
    assert!(shut.through[0].abs() < 1e-6 && (shut.pressure[1] - 7.0e6).abs() < 1.0 && (shut.pressure[2] - 5.0e6).abs() < 1.0);
}

/// A valve that shuts leaves the customer on the gas already in the line: it has to fall by what they draw, and no more.
#[test]
fn a_customer_cut_off_by_a_valve_lives_on_the_linepack() {
    const DRAWN: f64 = 20.0;
    let mut net = valved([7.0e6, 7.0e6], true);
    net.places[3].boundary = Boundary::Flow(DRAWN);
    let at = |at, open| Event { at, change: Change::Valve { link: 0, open } };
    let plan = Plan { length: 14_400.0, ..Plan::default() };
    let d = day(&net, None, &[at(3_600.0, false)], plan).unwrap();
    let solver = Solver::new(&net);
    let [was, left] = [&d.first, &d.last].map(|s| solver.each(s).nth(1).unwrap());
    // The first hour changes nothing, because the day starts settled.
    let drawn = DRAWN * 10_800.0;
    assert!((was - left - drawn).abs() < 1e-6 * drawn, "{was} kg fell to {left} kg, and {drawn} kg was drawn");
    assert!(d.last.through[0].abs() < 1e-9);
    assert!(d.receipt.leak <= 1e-12 && d.last.pressure[3] < d.first.pressure[3] - 1e6, "{:?}", d.last.pressure);
    // Opened again, the line fills back up to where it began.
    let long = Plan { length: 172_800.0, ..plan };
    let back = day(&net, None, &[at(3_600.0, false), at(14_400.0, true)], long).unwrap();
    assert!((back.last.pressure[3] - d.first.pressure[3]).abs() < 1e3, "{:?} against {:?}", back.last.pressure, d.first.pressure);
}

/// Hills and real-gas storage together: gas standing still in a rising pipe weighs on itself.
#[test]
fn still_gas_on_a_slope_carries_its_own_weight() {
    let mut net = one_pipe(0.0, 40);
    net.gas = METHANE;
    net.places[1].height = 1_000.0;
    let s = steady(&net);
    // dp/dh = −ρg, integrated by many small steps up the hill.
    let want = (0..100_000).fold(7.0e6, |p, _| p - METHANE.density(p).0 * crate::GRAVITY * 0.01);
    assert!((s.pressure[1] - want).abs() < 2.0, "{} against {want}", s.pressure[1]);
    assert!(s.supply[0].abs() < 1e-6);
}

/// Two stations side by side at one setpoint share the gas in a way nothing here decides. That is the solver's limit, so it
/// may not come out as a flow no pipeline could carry, nor as a capacity.
#[test]
fn links_side_by_side_are_refused_for_what_the_solver_cannot_do() {
    let mut twins = trip_line(4);
    twins.links.push(Link { name: "second".into(), ..twins.links[0].clone() });
    twins.check().unwrap();
    for why in [Solver::new(&twins).steady(None).unwrap_err(), crate::capacity::most(&twins, 3).unwrap_err(), day(&twins, None, &[], Plan::default()).unwrap_err()] {
        assert_eq!(why.code(), Some(130), "{why}");
        assert!(matches!(&why, Refused::Undecided(says) if says.contains("between second and the links beside it")), "{why}");
    }
    // One on its own settles, and so does one beside a shut valve.
    twins.links[1].device = Device::Valve { open: false, loss: 0.0 };
    let (beside, alone) = (steady(&twins).pressure[3], steady(&trip_line(4)).pressure[3]);
    assert!((beside - alone).abs() < 1e-2, "{beside} against {alone}");
}

/// A town takes 0.3 kg/s behind a regulator set just above the pressure of the air, far below the line that feeds it.
#[test]
fn a_regulator_far_below_the_line_that_feeds_it_settles() {
    let mut net = trip_line(4);
    net.pipes = vec![pipe("feed", 0, 1, 20e3, 0.3, 4), pipe("street", 2, 3, 1e3, 0.3, 2)];
    net.links = vec![Link { name: "gate".into(), from: 1, to: 2, device: Device::Regulator { outlet: 1.05e5, stuck: false } }];
    net.places[3].boundary = Boundary::Flow(0.3);
    net.places[3].floor = Some(1.02e5);
    let s = steady(&net);
    assert!((s.pressure[2] - 1.05e5).abs() < 1e-3 && s.pressure[3] > 1.04e5 && s.pressure[3] < 1.05e5, "{:?}", s.pressure);
    assert!((s.supply[0] - 0.3).abs() < 1e-9);
    // Thirty times the gas is more than the street can bring, and the refusal says so of a pressure that did fall short.
    net.places[3].boundary = Boundary::Flow(9.0);
    let why = Solver::new(&net).steady(None).unwrap_err();
    assert!(matches!(&why, Refused::Infeasible(all) if all[0].at == "P003" && all[0].wants == 1.02e5 && all[0].gets < 0.5 * 1.05e5), "{why}");
}

/// Two held pressures drive 217 kg/s past a farm that takes next to nothing. How little it takes may not stop the solver.
#[test]
fn a_tiny_tap_on_a_line_between_two_held_pressures_settles() {
    let mut net = one_pipe(0.0, 8);
    net.places.push(Place { boundary: Boundary::Pressure(6.0e6), ..Place::junction("far") });
    net.pipes = vec![pipe("near", 0, 1, 40e3, 0.8763, 8), pipe("on", 1, 2, 40e3, 0.8763, 8)];
    let still = steady(&net);
    assert!((still.supply[0] - 217.343).abs() < 1e-2, "{}", still.supply[0]);
    for tap in [1.0, 1e-2, 1e-3, 1e-4, 1e-6] {
        net.places[1].boundary = Boundary::Flow(tap);
        let s = steady(&net);
        assert!((s.supply[0] + s.supply[2] - tap).abs() < 1e-8, "{tap}: {} in and {} out", s.supply[0], s.supply[2]);
        assert!((s.supply[0] - still.supply[0] - 0.5 * tap).abs() < 1e-3 * tap + 1e-7, "{tap}: {}", s.supply[0]);
    }
}

/// However much too much is asked, the refusal is that the flow can't be had, and names a pressure that did run down.
#[test]
fn too_much_by_any_factor_runs_the_network_down() {
    for net in [one_pipe(200.0, 8), trip_line(4)] {
        let last = net.places.len() - 1;
        for times in [2.0, 8.0, 30.0, 60.0, 150.0] {
            let mut net = net.clone();
            let Boundary::Flow(q) = net.places[last].boundary else { panic!("the far end takes gas") };
            net.places[last].boundary = Boundary::Flow(q * times);
            let why = Solver::new(&net).steady(None).unwrap_err();
            assert!(matches!(&why, Refused::Infeasible(all) if all[0].at == net.places[last].name && all[0].gets < all[0].wants), "{times} times: {why}");
        }
    }
}

#[test]
fn what_cannot_be_solved_is_refused_by_its_code() {
    let net = trip_line(4);
    assert_eq!(code(day(&net, None, &[], Plan { step: 3_600.0, ..Plan::default() })), Some(133));
    assert_eq!(code(day(&net, None, &[], Plan { theta: 0.6, ..Plan::default() })), None);
    let mut fast = one_pipe(377.5, 8);
    assert!(matches!(Solver::new(&fast).steady(None), Err(Refused::OutsideValidity(_) | Refused::Infeasible(_))));
    fast.places[0].boundary = Boundary::Flow(-377.5);
    assert!(matches!(fast.check(), Err(Refused::Model(_))), "nothing holds a pressure");
    let mut twin = trip_line(4);
    twin.places[1].name = "P000".into();
    assert!(matches!(twin.check(), Err(Refused::Model(_))));
    let mut idle = trip_line(4);
    idle.links = vec![Link { name: "none".into(), from: 1, to: 2, device: Device::Station(crate::network::Station {
        machine: MACHINE, outlet: None, ratio: None, power: None, inlet: None, running: true,
    }) }];
    assert!(matches!(idle.check(), Err(Refused::Model(_))));
}
