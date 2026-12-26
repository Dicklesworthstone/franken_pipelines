//! The solver against answers known without it: closed forms, symmetry, conservation and refusals.

use fpline_web_flow::net::{BOTTOM, Net, PSI, TOP};
use fpline_web_flow::pipe::{GRAVITY, Gas, Run, compression, friction, fully_rough, liquid_loss, ratio, ratio_falls, speed};

const GAS: Gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
const MILE: f64 = 1_609.344;

fn net(runs: Vec<Run>, put: &[f64]) -> Net {
    Net::new(GAS, runs, vec![0.0; put.len()], put.to_vec(), vec![false; put.len()]).unwrap()
}
fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1e-300), "{a} is not within {within} of {b}");
}

#[test]
fn friction_is_poiseuille_when_slow_and_colebrook_when_fast() {
    for re in [0.01, 1.0, 100.0, 1_500.0] {
        close(friction(re, 1e-5).0, 64.0 / re, 1e-3);
    }
    // Colebrook's equation solved to rest, over the range of real pipelines. Churchill is within a few per cent of it.
    for re in [1e5, 1e6, 1e7, 5e7] {
        for rough in [1e-5, 5e-5, 1e-3] {
            let mut x: f64 = 8.0;
            for _ in 0..60 {
                x = -2.0 * (rough / 3.7 + 2.51 * x / re).log10();
            }
            close(friction(re, rough).0, x.powi(-2), 0.03);
        }
    }
    close(friction(1e12, 1e-4).0, fully_rough(1e-4), 1e-4);
    // The slope the solver steps by is the formula's own.
    for re in [500.0, 3_000.0, 1e5, 1e7] {
        let d = 1e-5;
        let by_hand = (friction(re * (1.0 + d), 3e-5).0.ln() - friction(re * (1.0 - d), 3e-5).0.ln()) / (2.0 * d);
        assert!((friction(re, 3e-5).1 - by_hand).abs() < 1e-3, "slope at {re}: {} against {by_hand}", friction(re, 3e-5).1);
    }
}

#[test]
fn one_pipe_falls_by_the_general_flow_equation() {
    // Worked straight from d(p²)/dx = −f·ZRT·G²/D, with nothing of the crate's but the friction factor.
    let (length, bore, q) = (70.0 * MILE, 0.8, 300.0);
    let run = Run::pipe(&GAS, 0, 1, length, bore, 1.0);
    let area = std::f64::consts::PI * bore * bore / 4.0;
    let flux = GAS.rho * q / area;
    let f = friction(flux * bore / GAS.mu, GAS.rough / bore).0;
    let fall = f * GAS.zrt * flux * flux / bore * length;
    close(run.head(&GAS, q).0, fall, 1e-9);
    let mut n = net(vec![run], &[q, -q]);
    let r = n.balance().unwrap();
    close(n.flow[0], q, 1e-9);
    assert!(r.imbalance < 1e-10);
    n.pressurise().unwrap();
    close(n.pressure[1], (TOP * TOP - fall).sqrt(), 1e-9);
    // Speed from mass: what passes a section each second is density times area times speed.
    let p = n.pressure[1];
    close(speed(&GAS, &run, q, p) * area * p / GAS.zrt, q * GAS.rho, 1e-12);
}

#[test]
fn parallel_pipes_share_by_their_resistance_and_a_mesh_by_symmetry() {
    let small = Run::pipe(&GAS, 0, 1, 1e5, 0.5, 1.0);
    let large = Run::pipe(&GAS, 0, 1, 1e5, 0.9, 1.0);
    let mut n = net(vec![small, large], &[400.0, -400.0]);
    n.balance().unwrap();
    close(small.head(&GAS, n.flow[0]).0, large.head(&GAS, n.flow[1]).0, 1e-7);
    close(n.flow[0] + n.flow[1], 400.0, 1e-9);
    assert!(n.flow[1] > 4.0 * n.flow[0]);
    // A square fed at one corner and emptied at the opposite one: half goes each way, and nothing crosses the diagonal.
    let p = |a, b| Run::pipe(&GAS, a, b, 1e5, 0.6, 1.0);
    let mut n = net(vec![p(0, 1), p(1, 3), p(0, 2), p(2, 3), p(1, 2)], &[100.0, 0.0, 0.0, -100.0]);
    n.balance().unwrap();
    for i in 0..4 {
        close(n.flow[i], 50.0, 1e-7);
    }
    assert!(n.flow[4].abs() < 1e-5, "{} crosses a level diagonal", n.flow[4]);
}

#[test]
fn the_balance_spends_the_least_work_of_any_that_delivers() {
    // Push extra gas round a loop either way: whatever still balances every place must cost more.
    let runs = vec![Run::pipe(&GAS, 0, 1, 1e5, 0.6, 1.0), Run::pipe(&GAS, 1, 2, 2e5, 0.5, 1.0), Run::pipe(&GAS, 0, 2, 3e5, 0.7, 1.0)];
    let mut n = net(runs.clone(), &[120.0, -30.0, -90.0]);
    n.balance().unwrap();
    // ∫ head dq, the content each run contributes; its minimum over loops is the network's own equations.
    let content = |q: &[f64]| -> f64 {
        runs.iter().zip(q).map(|(r, q)| (0..2_000).map(|k| r.head(&GAS, q * (f64::from(k) + 0.5) / 2_000.0).0 * q / 2_000.0).sum::<f64>()).sum()
    };
    let best = content(&n.flow);
    for extra in [-2.0, -0.2, 0.2, 2.0] {
        let round = [n.flow[0] + extra, n.flow[1] + extra, n.flow[2] - extra];
        assert!(content(&round) > best, "sending {extra} round the loop should cost more");
    }
}

#[test]
fn gas_at_rest_follows_the_barometric_law() {
    let climb = 600.0;
    let run = Run::pipe(&GAS, 0, 1, 5e4, 0.6, 1.0);
    let mut n = Net::new(GAS, vec![run], vec![0.0, climb], vec![0.01, -0.01], vec![false; 2]).unwrap();
    n.balance().unwrap();
    n.pressurise().unwrap();
    // Ten litres a second is next to rest: friction takes a few parts in a billion.
    close(n.pressure[1], TOP * (-GRAVITY * climb / GAS.zrt).exp(), 1e-8);
    // Downhill the pressure would pass the stations' own, and a regulator holds it there.
    let mut n = Net::new(GAS, vec![run], vec![climb, 0.0], vec![1.0, -1.0], vec![false; 2]).unwrap();
    n.balance().unwrap();
    n.pressurise().unwrap();
    close(n.pressure[1], TOP, 1e-12);
}

#[test]
fn a_drive_on_one_line_takes_gas_from_the_line_beside_it() {
    // Two alike, and a drive on the first: k·q₁² = fall + drive and k·q₂² = fall, while q₁ + q₂ is what the ends ask for.
    let pipe = Run::pipe(&GAS, 0, 1, 1e5, 0.8, 1.0);
    let mut n = net(vec![pipe, pipe], &[400.0, -400.0]);
    let drive = pipe.head(&GAS, 240.0).0 - pipe.head(&GAS, 160.0).0;
    n.drive[0] = drive;
    n.balance().unwrap();
    close(n.flow[0], 240.0, 1e-7);
    close(n.flow[1], 160.0, 1e-7);
    // The same drive on both sends nothing from one to the other, and one against the drawing works the other way.
    n.drive[1] = drive;
    n.balance().unwrap();
    close(n.flow[0], 200.0, 1e-7);
    n.drive = vec![0.0, -drive];
    n.balance().unwrap();
    close(n.flow[1], 160.0, 1e-7);
}

#[test]
fn gas_driven_round_a_circle_is_given_pressures_and_stays_as_it_is() {
    // Nothing enters or leaves this triangle's far corner, and one side drives gas round it against the way it would go.
    let p = |a, b| Run::pipe(&GAS, a, b, 1e5, 0.6, 1.0);
    let mut n = net(vec![p(0, 1), p(1, 2), p(2, 0), p(0, 3)], &[50.0, 0.0, 0.0, -50.0]);
    let around = p(0, 1).head(&GAS, 60.0).0 * 3.0;
    n.drive[2] = around;
    n.balance().unwrap();
    for i in 0..3 {
        close(n.flow[i], 60.0, 1e-7);
    }
    close(n.flow[3], 50.0, 1e-7);
    n.pressurise().unwrap();
    assert!(n.pressure.iter().all(|p| *p >= BOTTOM && *p <= TOP * (1.0 + 1e-12)));
    let (before, power) = (n.pressure.clone(), (0..4).map(|i| n.power(i)).sum::<f64>());
    assert!(power > 0.0, "nothing goes round in a circle for free");
    for _ in 0..24 {
        assert!(n.step(3_600.0).unwrap().imbalance < 1e-7);
    }
    for (a, b) in n.pressure.iter().zip(&before) {
        close(*a, *b, 1e-6);
    }
    n.shut(1, true);
    n.step(3_600.0).unwrap();
    n.reset().unwrap();
    close(n.flow[1], 60.0, 1e-7);
}

/// 350 miles of 34-inch pipe. At this flow gas falls from 1,000 to 517 psi in 70 miles, so a station every 70 is enough.
fn trunk(stations: &[usize]) -> Net {
    carrying(380.0, stations)
}
fn carrying(flow: f64, stations: &[usize]) -> Net {
    let count = 11;
    let runs = (0..count - 1).map(|i| Run::pipe(&GAS, i, i + 1, 35.0 * MILE, 0.85, 1.0)).collect();
    let mut put = vec![0.0; count];
    put[0] = flow;
    put[count - 1] = -flow;
    let mut n = Net::new(GAS, runs, vec![0.0; count], put, (0..count).map(|i| stations.contains(&i)).collect()).unwrap();
    n.balance().unwrap();
    n.pressurise().unwrap();
    n
}

#[test]
fn a_base_state_stays_put_and_keeps_its_gas() {
    let mut n = trunk(&[2, 4, 6, 8]);
    assert_eq!(n.supposed, 0);
    assert!(n.pressure.iter().all(|p| *p >= BOTTOM && *p <= TOP * (1.0 + 1e-12)));
    let (before, pack) = (n.pressure.clone(), n.pack());
    for _ in 0..24 {
        assert!(n.step(3_600.0).unwrap().imbalance < 1e-7);
    }
    for (a, b) in n.pressure.iter().zip(&before) {
        close(*a, *b, 1e-6);
    }
    close(n.pack(), pack, 1e-6);
    close(n.delivered(), 1.0, 1e-12);
}

#[test]
fn stored_gas_is_exactly_what_came_in_less_what_went_out() {
    let mut n = trunk(&[2, 4, 6, 8]);
    // Line pack by hand: volume times pressure over ZRT gives mass, and each run holds half at either end. Its far end is at
    // what friction leaves there, which is before the station and not after it.
    let far = |r: &Run| (n.pressure[r.a].powi(2) - r.head(&GAS, 380.0).0).sqrt();
    let by_hand: f64 = n.runs.iter().map(|r| r.volume * (n.pressure[r.a] + far(r)) / 2.0 / GAS.zrt / GAS.rho).sum();
    close(n.pack(), by_hand, 1e-12);
    n.need = 1.25;
    let dt = 1_800.0;
    for _ in 0..12 {
        let was = n.pack();
        n.step(dt).unwrap();
        let moved: f64 = (0..n.put.len()).map(|i| n.put[i] * n.served[i] * if n.put[i] < 0.0 { 1.25 } else { 1.0 }).sum::<f64>() * dt;
        assert!((n.pack() - was - moved).abs() < 1e-6 * n.pack(), "{} against {moved}", n.pack() - was);
        assert!(n.pack() < was, "taking out more than comes in must draw the line down");
    }
}

#[test]
fn a_shut_line_starves_downstream_after_hours_and_fills_upstream() {
    let mut n = trunk(&[2, 4, 6, 8]);
    n.shut(5, true);
    let start = n.pressure.clone();
    n.step(600.0).unwrap();
    assert!(n.pressure[6] < start[6] && n.pressure[5] > start[5]);
    assert!(n.delivered() > 0.999, "the gas already in the line keeps deliveries whole at first");
    for _ in 0..200 {
        n.step(3_600.0).unwrap();
    }
    assert!(n.delivered() < 0.05, "with nothing coming, deliveries stop: {}", n.delivered());
    assert_eq!(n.flow[5], 0.0);
    // Opened again, it recovers.
    n.shut(5, false);
    for _ in 0..600 {
        n.step(3_600.0).unwrap();
    }
    close(n.delivered(), 1.0, 1e-3);
}

/// Steps the network on and holds it to account: whatever is in the pipes came in and hasn't gone out.
fn hours_of(n: &mut Net, hours: usize) {
    let through: f64 = n.put.iter().map(|v| v.max(0.0)).sum::<f64>().max(1.0);
    for hour in 0..hours {
        let was = n.pack();
        n.step(3_600.0).unwrap();
        let moved: f64 = (0..n.put.len()).map(|i| n.put[i] * n.served[i]).sum::<f64>() * 3_600.0;
        let extra = (n.pack() - was - moved) / (through * 3_600.0);
        assert!(extra.abs() < 1e-6, "hour {hour}: {extra:e} of the flow came from nowhere");
        assert!(n.pressure.iter().all(|p| *p > 0.0 && *p < 1.13 * TOP), "hour {hour}: {:?}", n.pressure);
    }
}

#[test]
fn stations_with_nothing_to_draw_on_make_no_gas_and_none_is_pushed_past_its_pressure() {
    // Heights that rise and fall, more gas than one station every 70 miles can carry, and three ways to starve it.
    let heights = [0.0, 200.0, 900.0, 1_500.0, 700.0, 300.0, 100.0, 900.0, 1_200.0, 300.0, 0.0];
    for (flow, hills) in [(380.0, false), (420.0, false), (380.0, true), (420.0, true)] {
        for shut in [0, 2, 5, 9] {
            let runs = (0..10).map(|i| Run::pipe(&GAS, i, i + 1, 35.0 * MILE, 0.85, 1.0)).collect();
            let mut put = vec![0.0; 11];
            (put[0], put[10]) = (flow, -flow);
            let height = if hills { heights.to_vec() } else { vec![0.0; 11] };
            let mut n = Net::new(GAS, runs, height, put, (0..11).map(|i| [2, 4, 6, 8].contains(&i)).collect()).unwrap();
            n.balance().unwrap();
            n.pressurise().unwrap();
            hours_of(&mut n, 3);
            close(n.delivered(), 1.0, 1e-9);
            n.shut(shut, true);
            hours_of(&mut n, 150);
            assert!(n.delivered() < 0.05, "cut at {shut}, still delivering {}", n.delivered());
        }
    }
}

#[test]
fn a_run_too_long_for_one_station_is_given_several_and_pays_for_each() {
    // Five stretches with a listed station after each, against the same pipe as a single run with one at its end.
    let line = |count: usize| {
        let runs = (0..count).map(|i| Run::pipe(&GAS, i, i + 1, 350.0 * MILE / count as f64, 0.85, 1.0)).collect();
        let mut put = vec![0.0; count + 1];
        (put[0], put[count]) = (380.0, -380.0);
        let mut n = Net::new(GAS, runs, vec![0.0; count + 1], put, vec![true; count + 1]).unwrap();
        n.balance().unwrap();
        n.pressurise().unwrap();
        n
    };
    let (apart, whole) = (line(5), line(1));
    let power = |n: &Net| (0..n.runs.len()).map(|i| n.power(i)).sum::<f64>();
    assert_eq!((apart.supposed, whole.supposed), (0, 4));
    close(power(&whole), power(&apart), 1e-9);
}

#[test]
fn a_smaller_step_changes_the_answer_less_and_less() {
    let run = |steps: u32| {
        let mut n = trunk(&[2, 4, 6, 8]);
        n.shut(5, true);
        for _ in 0..steps {
            n.step(4.0 * 3_600.0 / f64::from(steps)).unwrap();
        }
        n.pressure[8]
    };
    let fine = run(192);
    let (coarse, middle) = ((run(12) - fine).abs(), (run(24) - fine).abs());
    // First order in time: half the step, about half the error.
    assert!(middle < 0.65 * coarse, "{coarse} then {middle}");
}

#[test]
fn stopping_a_station_lowers_what_lies_beyond_it_and_saves_its_power() {
    let mut n = trunk(&[2, 4, 6, 8]);
    let power: f64 = (0..n.runs.len()).map(|i| n.power(i)).sum();
    assert!(power > 1e6, "four stations move real power: {power}");
    let before = n.pressure[7];
    assert_eq!(n.stop(6, true), 1);
    assert_eq!(n.stop(5, true), 0, "there is no compressor at place 5");
    for _ in 0..24 {
        n.step(3_600.0).unwrap();
    }
    assert!(n.pressure[7] < before - 5.0 * PSI);
    assert_eq!(n.power(5), 0.0);
}

#[test]
fn a_station_with_power_to_spare_carries_the_load_of_the_one_before_it() {
    // At 250 m³/s each station works across a ratio of 1.2, and the one at 8 needs 1.65 once the one at 6 is gone.
    let after = |spare: f64, days: usize| {
        let mut n = carrying(250.0, &[2, 4, 6, 8]);
        let base = n.power(7);
        n.listed[8] = spare * base;
        n.pressurise().unwrap();
        n.stop(6, true);
        let (mut most, mut least) = (0.0_f64, f64::INFINITY);
        for _ in 0..48 * days {
            n.step(1_800.0).unwrap();
            (most, least) = (most.max(n.power(7)), least.min(n.pressure[8]));
        }
        (n.pressure[8], most / base, least)
    };
    // With no figure listed it keeps its ratio and sags. With plenty it holds, and pays for it. Between, it gives what it has.
    let ((sags, ..), (held, paid, dip), (short, all, _)) = (after(0.0, 1), after(4.0, 2), after(1.3, 1));
    assert!(sags < TOP - 200.0 * PSI, "{}", sags / PSI);
    // It adds more from step to step, so it falls a little behind while the pipe before it draws down, and then makes it up.
    assert!(dip > TOP - 5.0 * PSI, "{}", dip / PSI);
    close(held, TOP, 1e-6);
    assert!(paid > 2.6 && paid < 2.9, "{paid}");
    assert!(short > sags + 20.0 * PSI && short < TOP - 100.0 * PSI, "{}", short / PSI);
    close(all, 1.3, 1e-3);
}

#[test]
fn a_station_short_of_power_starts_at_the_pressure_it_can_reach_and_stays_there() {
    let mut n = carrying(250.0, &[2, 4, 6, 8]);
    let (full, before) = (n.power(5), n.pressure.clone());
    n.listed[6] = 0.6 * full;
    n.pressurise().unwrap();
    assert_eq!(n.supposed, 0);
    close(n.power(5), 0.6 * full, 1e-9);
    assert_eq!(n.pressure[5], before[5]);
    assert!(n.pressure[6] < TOP - 50.0 * PSI && n.pressure[6] > n.pressure[5], "{}", n.pressure[6] / PSI);
    // The next one has no figure listed, so it makes up for it, at the cost of more power.
    close(n.pressure[8], TOP, 1e-12);
    assert!(n.power(7) > 1.2 * full);
    let (start, pack) = (n.pressure.clone(), n.pack());
    for _ in 0..24 {
        n.step(3_600.0).unwrap();
    }
    for (a, b) in n.pressure.iter().zip(&start) {
        close(*a, *b, 1e-6);
    }
    close(n.pack(), pack, 1e-6);
}

#[test]
fn a_place_answers_for_its_own_station_and_not_for_the_row_before_it() {
    // One run of 350 miles takes five stations in a row, and only the last stands at the place it ends in.
    let mut n = Net::new(GAS, vec![Run::pipe(&GAS, 0, 1, 350.0 * MILE, 0.85, 1.0)], vec![0.0; 2], vec![380.0, -380.0], vec![true; 2]).unwrap();
    n.balance().unwrap();
    n.pressurise().unwrap();
    let one = n.power(0) / 5.0;
    close(n.working()[1], one, 1e-12);
    // All five together are far past this listing, and the last alone is within it.
    n.listed[1] = 1.1 * one;
    n.pressurise().unwrap();
    assert_eq!((n.supposed, n.pressure[1]), (4, TOP));
    // Hopelessly short, another is supposed beside it, and it is credited with no more than it has.
    n.listed[1] = 1.0;
    n.pressurise().unwrap();
    assert_eq!((n.supposed, n.pressure[1], n.working()[1]), (5, TOP, 1.0));
}

#[test]
fn two_stations_side_by_side_share_the_load_and_settle() {
    // The one at 8 stands 100 metres after the one at 7, so each delivers into what the other holds.
    let mut n = carrying(250.0, &[2, 4, 6, 7, 8]);
    n.runs[7] = Run::pipe(&GAS, 7, 8, 100.0, n.runs[7].bore, n.runs[7].pipes);
    let mut n = Net::new(GAS, n.runs.clone(), n.height.clone(), n.put.clone(), n.station.clone()).unwrap();
    n.balance().unwrap();
    n.listed[7] = 1e9;
    n.listed[8] = 1e9;
    n.pressurise().unwrap();
    n.stop(6, true);
    for _ in 0..24 {
        let report = n.step(1_800.0).unwrap();
        assert!(report.rounds <= 40 && report.imbalance < 1e-7, "{report:?}");
    }
    close(n.pressure[8], TOP, 1e-3);
}

#[test]
fn a_long_run_with_several_supposed_stations_settles_when_its_supply_falls() {
    // Each of its stations keeps its ratio, so the end of the run feels many times what happens at its start.
    let far = Run::pipe(&GAS, 1, 2, 600_000.0, 0.9, 1.0);
    let mut n = net(vec![Run::pipe(&GAS, 0, 1, 80_000.0, 0.9, 1.0), far], &[250.0, 0.0, -250.0]);
    n.balance().unwrap();
    n.pressurise().unwrap();
    assert!(n.supposed >= 3, "{} stations", n.supposed);
    let pack = n.pack();
    n.shut(0, true);
    for _ in 0..48 {
        let report = n.step(1_800.0).unwrap();
        assert!(report.rounds <= 60 && report.imbalance < 1e-7, "{report:?}");
    }
    assert!(n.pack() < pack, "{} against {pack}", n.pack());
    // Behind the valve the supply packs its own pipe, up to the pressure at which it can push no more. Past it, nothing does.
    let (behind, past) = n.pressure.split_at(1);
    assert!(behind[0] > 1.02 * TOP && behind[0] < 1.12 * TOP, "{}", behind[0] / PSI);
    assert!(past.iter().all(|p| *p > 0.0 && *p <= TOP * (1.0 + 1e-9)), "{past:?}");
}

#[test]
fn when_a_station_stops_the_gas_on_its_two_sides_meets_and_none_is_lost() {
    let mut n = trunk(&[2, 4, 6, 8]);
    let suction = (n.pressure[5].powi(2) - n.runs[5].head(&GAS, 380.0).0).sqrt();
    let pack = n.pack();
    n.stop(6, true);
    n.step(1.0).unwrap();
    assert!(n.pressure[6] < TOP - 10.0 * PSI && n.pressure[6] > suction, "{} between {} and {}", n.pressure[6] / PSI, suction / PSI, TOP / PSI);
    close(n.pack(), pack, 1e-6);
}

#[test]
fn putting_it_back_ends_exactly_where_it_began() {
    let mut n = trunk(&[2, 4, 6, 8]);
    let (flow, pressure, power) = (n.flow.clone(), n.pressure.clone(), n.power(5));
    n.shut(3, true);
    n.need = 1.3;
    n.stop(6, true);
    for _ in 0..12 {
        n.step(3_600.0).unwrap();
    }
    assert!(n.pressure != pressure && n.flow != flow);
    n.reset().unwrap();
    assert_eq!(n.flow, flow);
    assert_eq!(n.pressure, pressure);
    assert_eq!(n.power(5), power);
    assert!(power > 0.0);
    assert_eq!(n.need, 1.0);
    assert_eq!(n.delivered(), 1.0);
}

#[test]
fn a_station_never_lets_gas_run_back() {
    let mut n = trunk(&[2, 4, 6, 8]);
    // Take the feed away: beyond the stations gas would fall back toward the empty end if they let it.
    n.put[0] = 0.0;
    n.shut(0, true);
    for _ in 0..48 {
        n.step(3_600.0).unwrap();
        for at in [1, 3, 5, 7] {
            assert!(n.flow[at] > -1e-2, "run {at} runs back at {}", n.flow[at]);
        }
    }
}

#[test]
fn a_long_line_without_stations_is_given_them_and_says_so() {
    let n = trunk(&[]);
    assert!(n.supposed >= 2, "350 miles needs stations: {}", n.supposed);
    assert!(n.pressure.iter().all(|p| *p >= BOTTOM));
}

#[test]
fn a_side_stream_that_arrives_too_low_needs_a_station_and_it_is_counted() {
    // A large stream over a short line and a small one over a long line meet at 2 and go on to 3.
    let runs = vec![Run::pipe(&GAS, 0, 2, 5e4, 0.85, 1.0), Run::pipe(&GAS, 1, 2, 3e5, 0.5, 1.0), Run::pipe(&GAS, 2, 3, 3e4, 0.9, 1.0)];
    let meet = |listed: bool| {
        let mut n = Net::new(GAS, runs.clone(), vec![0.0; 4], vec![200.0, 55.0, 0.0, -255.0], vec![false, false, listed, false]).unwrap();
        n.balance().unwrap();
        n.pressurise().unwrap();
        n
    };
    let n = meet(false);
    let alone = (TOP * TOP - runs[1].head(&GAS, 55.0).0).sqrt();
    assert!(alone > BOTTOM && alone < n.pressure[2], "the small stream would come in at {} of {} psi", alone / PSI, n.pressure[2] / PSI);
    assert!(n.power(1) > 0.0 && n.power(0) == 0.0);
    assert_eq!(n.supposed, 1);
    // With a station listed there, both streams are its work and none is supposed.
    let n = meet(true);
    assert!(n.power(0) > 0.0 && n.power(1) > 0.0);
    assert_eq!(n.supposed, 0);
}

/// A network from its pipes (from, to, miles, bore) and each place's height, gas put in and listed power, W: 0 for no station.
fn laid(pipes: &[(usize, usize, f64, f64)], height: &[f64], put: &[f64], listed: &[f64]) -> Net {
    let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    let mut n = Net::new(GAS, runs, height.to_vec(), put.to_vec(), listed.iter().map(|w| *w > 0.0).collect()).unwrap();
    n.listed.copy_from_slice(listed);
    n.balance().unwrap();
    n.pressurise().unwrap();
    n
}
/// Steps on, and checks from outside the solver that all the gas in the pipes came in and hasn't gone out. Returns the most
/// rounds a step took.
fn goes_on(n: &mut Net, dt: f64, steps: usize, what: &str) -> usize {
    let through = n.put.iter().map(|v| v.max(0.0)).sum::<f64>().max(1.0);
    let mut most = 0;
    for i in 0..steps {
        let was = n.pack();
        let report = n.step(dt).unwrap_or_else(|why| panic!("{what}, step {}: {why}", i + 1));
        let need = |v: f64| if v < 0.0 { v * n.need } else { v };
        let moved: f64 = (0..n.put.len()).map(|i| need(n.put[i]) * n.served[i]).sum::<f64>() * dt;
        let extra = (n.pack() - was - moved) / (through * dt);
        assert!(extra.abs() < 1e-5, "{what}, step {}: {extra:e} of the gas came from nowhere", i + 1);
        assert!(n.pressure.iter().all(|p| *p > 0.0 && p.is_finite()), "{what}, step {}: {:?}", i + 1, n.pressure);
        most = most.max(report.rounds);
    }
    most
}

#[test]
fn the_plainest_lines_settle_after_a_cut_and_after_its_mending() {
    // Each is the smallest network on which rounds once went in a circle for ever, between one side of a station's limits and
    // the other, or stopped with gas unaccounted for.
    let mut one = laid(&[(0, 1, 50.0, 0.5)], &[0.0, 197.0], &[24.0, -24.0], &[0.0, 1.5e9]);
    one.shut(0, true);
    goes_on(&mut one, 3_600.0, 3, "a line shut");
    one.shut(0, false);
    goes_on(&mut one, 3_600.0, 12, "the line opened");
    close(one.delivered(), 1.0, 1e-6);

    let mut two = laid(&[(0, 1, 20.0, 0.3), (1, 2, 20.0, 0.6)], &[0.0, 0.0, 596.0], &[40.0, 0.0, -40.0], &[0.0, 0.0, 2.2e7]);
    two.stop(2, true);
    goes_on(&mut two, 1_800.0, 1, "a station stopped");
    two.stop(2, false);
    goes_on(&mut two, 1_800.0, 12, "the station started");

    let mut three = laid(&[(0, 1, 50.0, 0.5), (1, 2, 40.0, 0.7), (2, 3, 10.0, 0.5)], &[0.0; 4], &[113.0, 0.0, -3.0, -110.0], &[0.0; 4]);
    three.shut(2, true);
    goes_on(&mut three, 1_800.0, 24, "the last stretch shut");

    let mut still = laid(&[(0, 1, 50.0, 0.6)], &[98.0, 410.0], &[0.0; 2], &[0.0; 2]);
    let before = still.pressure.clone();
    goes_on(&mut still, 1_800.0, 6, "gas at rest up a hill");
    for (a, b) in still.pressure.iter().zip(&before) {
        close(*a, *b, 1e-6);
    }
}

#[test]
fn whatever_is_shut_stopped_or_asked_for_every_step_settles() {
    // Networks drawn at random, with loops, hills and stations of every size, and random things done to them and undone.
    let mut state: u64 = 20_261_225;
    let mut draw = |below: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % below
    };
    let (mut tried, mut most) = (0, 0);
    while tried < 300 {
        let places = 4 + draw(9);
        let mut pipes: Vec<(usize, usize, f64, f64)> = Vec::new();
        for b in 1..places {
            let a = if draw(5) > 0 { b - 1 } else { draw(b) };
            pipes.push((a, b, 1.0 + draw(60) as f64, 0.3 + 0.1 * draw(8) as f64));
        }
        for _ in 0..draw(4) {
            let (a, b) = (draw(places), draw(places));
            if a != b {
                pipes.push((a, b, 1.0 + draw(60) as f64, 0.3 + 0.1 * draw(8) as f64));
            }
        }
        let mut put: Vec<f64> = (0..places).map(|i| if i > 0 && draw(5) < 3 { -(1.0 + draw(60) as f64) } else { 0.0 }).collect();
        put[places - 1] -= 20.0;
        let (all, second) = (-put.iter().sum::<f64>(), 1 + draw(places - 1));
        put[0] = all;
        if draw(2) == 0 {
            put[0] -= (all / 3.0).round();
            put[second] += (all / 3.0).round();
        }
        let height: Vec<f64> = (0..places).map(|_| draw(600) as f64).collect();
        // Half the places have a station, of a hundred to fifty thousand horsepower.
        let listed: Vec<f64> = (0..places).map(|_| if draw(2) == 0 { 745.7 * 10f64.powf(2.0 + 0.27 * draw(11) as f64) } else { 0.0 }).collect();
        let mut n = laid(&pipes, &height, &put, &listed);
        // None is wilder than a pipeline: friction takes no more on any run than two stations in a row give back. A longer row
        // down a steep hill would draw on an empty pipe, which is refused. No row on the national map is steep enough.
        if n.runs.iter().zip(&n.flow).any(|(r, q)| r.k * q * q > TOP * TOP) {
            continue;
        }
        tried += 1;
        let (run, place, dt) = (draw(pipes.len()), draw(places), [900.0, 1_800.0, 3_600.0][draw(3)]);
        let (cut, off, need) = (draw(5) < 2, draw(5) < 2, [0.4, 0.6, 0.7, 1.0, 1.0, 1.25, 1.5][draw(7)]);
        let what = format!("network {tried}: {pipes:?} {height:?} {put:?} {listed:?}, run {run} shut {cut}, place {place} stopped {off}, need {need}, {dt} s");
        n.need = need;
        n.shut(run, cut);
        n.stop(place, off);
        most = most.max(goes_on(&mut n, dt, 12, &what));
        n.need = 1.0;
        n.shut(run, false);
        n.stop(place, false);
        most = most.max(goes_on(&mut n, dt, 12, &what));
    }
    assert!(most <= 60, "{most} rounds");
}

#[test]
fn what_cannot_be_is_refused() {
    let run = Run::pipe(&GAS, 0, 1, 1e5, 0.6, 1.0);
    assert!(net(vec![run], &[10.0, -9.0]).balance().unwrap_err().contains("more than it gives out"));
    let mut cut = net(vec![run], &[10.0, -10.0]);
    cut.shut(0, true);
    assert!(cut.balance().is_err(), "a shut line can't deliver");
    assert!(Net::new(GAS, vec![Run { b: 0, ..run }], vec![0.0; 2], vec![0.0; 2], vec![false; 2]).is_err());
    assert!(Net::new(GAS, vec![Run { k: f64::NAN, ..run }], vec![0.0; 2], vec![0.0; 2], vec![false; 2]).is_err());
    let mut sheet = vec![121_398.0, 0.72, 1.1e-5, 1.8e-5, 0.0, 1.0, run.k, run.volume, run.bore, run.pipes, 10.0, f64::NAN];
    sheet.extend([0.0, 0.0, 10.0, -10.0, 0.0, 0.0]);
    assert!(fpline_web_flow::read(2, 1, &sheet).err().unwrap().contains("drive"));
    sheet[11] = 0.0;
    assert!(fpline_web_flow::read(2, 1, &sheet).is_ok());
    assert!(cut.step(0.0).is_err());
    assert!(cut.step(f64::NAN).is_err());
}

#[test]
fn power_gives_back_the_ratio_it_was_worked_out_from() {
    for (q, low) in [(50.0, 600.0), (380.0, 800.0), (900.0, 990.0)] {
        close(ratio(&GAS, q, compression(&GAS, q, low * PSI, TOP)), TOP / (low * PSI), 1e-12);
    }
    assert_eq!(ratio(&GAS, 380.0, 0.0), 1.0);
    assert!(ratio(&GAS, 0.0, 1e6).is_infinite());
    let (r, e) = (|q: f64| ratio(&GAS, q, 1e7), 1e-3);
    close(ratio_falls(r(380.0), 380.0), (r(380.0 - e) - r(380.0 + e)) / (2.0 * e), 1e-6);
}

#[test]
fn a_liquid_loses_darcys_head_and_pays_for_its_climb() {
    // Water at 1 m/s in a smooth 0.5 m pipe: Re 500,000, f near 0.0132 (Moody chart), so 13.2 Pa a metre.
    let q = std::f64::consts::PI / 4.0 * 0.25;
    close(liquid_loss(q, 0.5, 1e-9, 1_000.0, 1_000.0, 1e-3, 0.0, 0.0), 0.0132 * 1_000.0 / 0.5 * 500.0, 0.02);
    close(liquid_loss(0.0, 0.5, 1e-9, 1_000.0, 850.0, 1e-3, 10.0, 110.0), 850.0 * GRAVITY * 100.0, 1e-12);
    assert!(liquid_loss(-q, 0.5, 1e-9, 1_000.0, 1_000.0, 1e-3, 0.0, 0.0) < 0.0);
}
