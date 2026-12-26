//! Known answers. The numbers come from closed forms and from `scripts/hydro_reference.py`, which uses none of this crate's
//! methods: scipy's `root` on squared pressures for the Y, and Radau on a staggered grid for the station trip.

use crate::compressor::{HORSEPOWER, fuel};
use super::fixtures::{GAS, MACHINE, METHANE, one_pipe, scale_case, trip_line, y_network};
use crate::moc::{Handoff, Line, Window, joukowsky};
use crate::network::{Boundary, Network};
use crate::run::{Change, Event, Plan, day};
use crate::friction::HIGHEST;
use crate::solve::{FASTEST, Mode, Solver, State};
use crate::{GRAVITY, Refused, capacity};

#[track_caller]
fn near(got: f64, want: f64, share: f64) {
    assert!((got - want).abs() <= share * want.abs(), "got {got}, wanted {want} to {share:e}: off by {:e}", (got - want) / want);
}

fn steady(net: &Network) -> State {
    net.check().unwrap();
    Solver::new(net).steady(None).unwrap().0
}

/// KA-HYD-01 and -02: 100 km of level pipe between 7.0 and 5.5 MPa.
#[test]
fn one_level_pipe_carries_the_closed_form_flow_on_any_mesh() {
    for cells in [1, 2, 7, 64] {
        let mut net = one_pipe(0.0, cells);
        net.places[1].boundary = Boundary::Pressure(5.5e6);
        let s = steady(&net);
        near(s.supply[0], 234.103_644_871_342_2, 1e-9);
        near(s.supply[1], -234.103_644_871_342_2, 1e-9);
        // The other way round: ask for the flow and the pressure follows.
        near(steady(&one_pipe(234.103_644_871_342_2, cells)).pressure[1], 5.5e6, 1e-9);
        near(steady(&one_pipe(300.0, cells)).pressure[1], 4_267_170.274_723_168, 1e-9);
    }
}

#[test]
fn the_gas_in_the_pipe_settles_on_the_closed_form() {
    let pack = |cells| {
        let net = one_pipe(234.103_644_871_342_2, cells);
        Solver::new(&net).linepack(&steady(&net))
    };
    for (cells, want) in [(1, 3_110_923.196_593_275_8), (4, 3_124_909.638_827_756_5), (16, 3_125_796.449_533_899)] {
        near(pack(cells), want, 1e-12);
    }
    let exact = 3_125_855.627_936_923_4;
    let gaps = [32, 64, 128].map(|cells| (exact - pack(cells)).abs());
    for w in gaps.windows(2) {
        assert!((3.9..4.1).contains(&(w[0] / w[1])), "halving a cell should quarter the error: {gaps:?}");
    }
    // Two meshes with their second-order errors cancelled reach the exact mass.
    near((4.0 * pack(128) - pack(64)) / 3.0, exact, 1e-9);
}

/// KA-HYD-05.
#[test]
fn a_compressor_draws_the_worked_power_and_fuel() {
    let head = MACHINE.head(&GAS, 5.0e6, 1.34);
    let shaft = MACHINE.shaft(386.8, head);
    near(head, 36_791.613_755_584_18, 1e-12);
    near(shaft, 17_354_873.415_438_976, 1e-12);
    near(shaft / HORSEPOWER, 23_273.268_612_229_174, 1e-12);
    let (low, high) = fuel(shaft, 24.0, 8_500.0, 1.108);
    near(low, 4_747.746_796_894_751, 1e-12);
    near(high, 5_260.503_450_959_385, 1e-12);
    // Asked the other way, that power gives back the ratio.
    near(MACHINE.ratio(&GAS, 5.0e6, 386.8, shaft).0, 1.34, 1e-12);
}

/// Storage comes from the slope of the equation of state. Holding Z constant would miss an eighth of it (A-02).
#[test]
fn methane_stores_what_its_equation_of_state_says() {
    let ((z, _), (density, slope)) = (METHANE.z(7.0e6), METHANE.density(7.0e6));
    near(z, 0.849_228_342_540_534_1, 1e-12);
    near(density, 55.193_980_531_606_49, 1e-12);
    near(slope, 8.991_555_790_534_751e-6, 1e-8);
    near(1.0 - density / 7.0e6 / slope, 0.123_082, 1e-4);
}

/// SYS-HYD-1's Y, against an algebraic solve with no grid.
#[test]
fn the_y_network_matches_the_reference_at_every_place() {
    #[rustfmt::skip]
    let want = [
        6_600_000.0, 6_090_252.394_897, 5_533_746.332_016, 4_998_167.404_994, 4_397_841.100_993, 6_900_000.0, 6_478_373.942_684,
        6_027_325.931_330, 5_592_133.633_955, 6_400_000.0, 6_009_685.747_775, 5_592_195.058_653, 5_200_954.274_593, 6_501_192.843_241,
        6_167_883.606_018, 5_815_502.383_266, 5_505_799.899_942, 5_201_734.565_951, 4_896_298.257_827, 4_570_495.680_404,
        4_285_382.929_229, 4_016_026.637_193, 5_248_720.544_199, 5_031_205.665_803, 4_879_136.802_486, 4_769_895.873_242,
    ];
    for cells in [1, 3] {
        let net = y_network(cells);
        let s = steady(&net);
        for (got, want) in s.pressure.iter().zip(want) {
            near(*got, want, 1e-9);
        }
        for (got, want) in s.through.iter().zip([167.114_909_739, 110.885_090_261, 220.0]) {
            near(*got, want, 1e-9);
        }
        let solver = Solver::new(&net);
        for (got, want) in solver.shafts(&s).into_iter().zip([11_772_642.21, 3_760_104.72, 9_000_000.0]) {
            near(got, want, 1e-8);
        }
        assert_eq!(solver.modes(&s), [Mode::Outlet, Mode::Ratio, Mode::Power]);
    }
}

#[test]
fn the_scale_case_solves_with_every_station_at_a_limit() {
    let net = scale_case(1);
    assert!(net.places.len() >= 100 && net.links.len() >= 8);
    let s = steady(&net);
    let modes = Solver::new(&net).modes(&s);
    assert!(modes.iter().all(|m| matches!(m, Mode::Outlet | Mode::Ratio | Mode::Power)), "{modes:?}");
    assert!([Mode::Outlet, Mode::Ratio, Mode::Power].iter().all(|m| modes.iter().filter(|x| *x == m).count() >= 3), "{modes:?}");
    // What the towns and the city take comes in at the source.
    near(s.supply[0], 370.0, 1e-10);
}

/// The station trips at 2 h and is back at 4 h. Tolerances are the bead's contract for a day: 1% of the swing in linepack,
/// 0.05 MPa on the lowest delivery and 1% of the shaft energy.
#[test]
fn a_day_with_a_station_trip_meets_its_contract() {
    let net = trip_line(20);
    let trip = |at, on| Event { at, change: Change::Running { link: 0, on } };
    let d = day(&net, None, &[trip(7_200.0, false), trip(14_400.0, true)], Plan::default()).unwrap();
    near(d.moments[0].linepack, 6_338_026.0, 2e-5);
    near(d.moments[0].shaft[0], 6_924_000.5, 1e-7);
    near(d.swing(), 365_414.0, 0.01);
    let (lowest, when) = d.lowest(3);
    assert!((lowest - 4_738_267.0).abs() < 0.05e6 && (when / 3_600.0 - 4.147).abs() < 0.5, "{lowest} Pa at {when} s");
    near(d.energy[0] / 3.6e9, 159.493, 0.01);
    near(d.last.pressure[3], 5_688_211.3, 1e-4);
    let modes: Vec<Mode> = [7_199.0, 10_800.0, 21_600.0, 86_400.0]
        .iter()
        .map(|t| d.moments.iter().find(|m| m.at >= *t).unwrap().modes[0])
        .collect();
    assert_eq!(modes, [Mode::Outlet, Mode::Open, Mode::Power, Mode::Outlet]);
}

#[test]
fn more_than_the_pipe_can_carry_is_infeasible_and_says_where() {
    let net = one_pipe(420.0, 16);
    let why = Solver::new(&net).steady(None).unwrap_err();
    assert_eq!(why.code(), Some(131));
    assert!(matches!(&why, Refused::Infeasible(all) if all[0].at == "P001"), "{why}");
}

#[test]
fn capacity_is_the_flow_that_brings_the_customer_to_their_floor() {
    let mut net = one_pipe(100.0, 8);
    net.places[1].floor = Some(5.5e6);
    let c = capacity::most(&net, 1).unwrap();
    near(c.most, 234.103_644_871_342_2, 2.0 * capacity::CLOSE);
    assert!(c.most <= 234.103_644_871_342_2 && c.binding.iter().any(|b| b.at == "P001"), "{:?}", c.binding);
}

/// With no floor, the pipe of §13.9 stops where its outlet gas reaches 0.3 of the isothermal speed of sound c. Its closed
/// form p₁² − p₂² = K·ṁ², K = λLc²/(DA²), and ṁc/(A·p₂) = 0.3 give ṁ = p₁/√(K + c²/(0.3·A)²): 376.4 kg/s, while it could
/// still carry 378.4. The binding names the pipe and the speed the search's last refused trial reached.
#[test]
fn capacity_without_a_floor_stops_at_the_speed_the_equations_allow() {
    let m = 376.416_788_085_877_84;
    let c = capacity::most(&one_pipe(100.0, 8), 1).unwrap();
    near(c.most, m, 2.0 * capacity::CLOSE);
    assert!(c.most <= m, "{}", c.most);
    let [speed] = c.binding.as_slice() else { panic!("one binding: {:?}", c.binding) };
    assert_eq!((speed.at.as_str(), speed.limit.as_str(), speed.wants), ("line", "gas speed", FASTEST));
    // That trial lies within CLOSE of ṁ, where the speed grows 93 times as fast as the flow.
    assert!(speed.gets > FASTEST && speed.gets < FASTEST * (1.0 + 100.0 * 2.0 * capacity::CLOSE), "{speed:?}");
}

/// On 10 km of the same pipe the friction law's end comes first: Reynolds number 1e8 at ṁ = 10⁸·πDμ/4 = 757.1 kg/s, where
/// the gas moves at 0.08 of the speed of sound.
#[test]
fn capacity_stops_where_the_friction_law_ends_and_says_so() {
    let m = 757.068_851_643_702_1;
    let mut net = one_pipe(100.0, 8);
    net.pipes[0].length = 10e3;
    let c = capacity::most(&net, 1).unwrap();
    near(c.most, m, 2.0 * capacity::CLOSE);
    assert!(c.most <= m, "{}", c.most);
    let [rough] = c.binding.as_slice() else { panic!("one binding: {:?}", c.binding) };
    assert_eq!((rough.at.as_str(), rough.limit.as_str(), rough.wants), ("line", "Reynolds number", HIGHEST));
    assert!(rough.gets > HIGHEST && rough.gets <= HIGHEST * (1.0 + 2.0 * capacity::CLOSE), "{rough:?}");
    // The refusal the solver gives at that flow is unchanged: it names the flow, not the Reynolds number.
    net.places[1].boundary = Boundary::Flow(760.0);
    let why = Solver::new(&net).steady(None).unwrap_err();
    let said = "line would carry 760 kg/s, past a Reynolds number of 1e8 where the friction law ends. A station that starts with no power_w can ask for this";
    assert_eq!(why.to_string(), said);
}

fn hammer(line: &Line, cells: u32, length: f64) -> Handoff {
    let step = line.length / f64::from(cells) / line.wave;
    Window { trigger: "valve closing".into(), cells, step, length, budget: 200_000 }.run(line, |_| 0.0).unwrap()
}

/// KA-HYD-03 and -04: 850 kg/m³ at 2.0 m/s, stopped at once where sound travels at 1,050 m/s.
#[test]
fn a_shut_valve_makes_joukowskys_rise_and_the_wave_returns_on_time() {
    assert_eq!(joukowsky(850.0, 1_050.0, 2.0), 1_785_000.0);
    let line = Line { length: 10_500.0, bore: 0.5, wave: 1_050.0, density: 850.0, friction: 0.0, head: 400.0, speed: 2.0 };
    let cells = 50;
    let h = hammer(&line, cells, 80.0);
    near(h.rise, 1_785_000.0, 1e-9);
    // One period is 4L/a = 40 s: up for half of it, down for half, and the same again.
    let half = 2 * cells as usize;
    let (up, down) = (h.valve[1], h.valve[half + 1]);
    assert_eq!(h.steps, 8 * cells);
    near(up - h.valve[0], 1_785_000.0 / 850.0 / GRAVITY, 1e-9);
    near(down - h.valve[0], -(up - h.valve[0]), 1e-9);
    for (k, got) in h.valve.iter().enumerate().skip(1) {
        near(*got, if ((k - 1) / half).is_multiple_of(2) { up } else { down }, 1e-9);
    }
}

#[test]
fn friction_quiets_the_wave_and_a_window_that_cannot_finish_is_refused() {
    let line = Line { length: 10_500.0, bore: 0.5, wave: 1_050.0, density: 850.0, friction: 0.02, head: 400.0, speed: 2.0 };
    let h = hammer(&line, 50, 1_200.0);
    // At rest the whole line stands at the tank's head.
    let rise = 1_785_000.0 / 850.0 / GRAVITY;
    assert!((h.valve[h.valve.len() - 1] - line.head).abs() < 0.1 * rise && h.head.iter().all(|v| (v - line.head).abs() < 0.1 * rise));
    assert!(h.rise > 1_785_000.0, "packing adds the friction head behind the wave: {}", h.rise);
    let window = Window { trigger: "valve closing".into(), cells: 50, step: 0.2, length: 80.0, budget: 399 };
    assert_eq!(window.run(&line, |_| 0.0).unwrap_err().code(), Some(230));
    // A step that lets the wave cross more than one cell is refused before anything moves.
    assert_eq!(Window { step: 0.21, ..window }.run(&line, |_| 0.0).unwrap_err().code(), Some(133));
}
