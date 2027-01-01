//! The solver against answers known without it: closed forms, symmetry, conservation and refusals.

use fpline_web_flow::net::{BOTTOM, Border, Net, PSI, RATIO, TOP};
use fpline_web_flow::pipe::{GRAVITY, Gas, Run, compression, friction, fully_rough, liquid_loss, ratio, ratio_while_packing, speed};

const GAS: Gas = Gas { zrt: 121_398.0, rho: 0.72, mu: 1.1e-5, rough: 1.8e-5 };
const MILE: f64 = 1_609.344;

fn net(runs: Vec<Run>, put: &[f64]) -> Net {
    Net::new(GAS, runs, vec![0.0; put.len()], put.to_vec(), vec![false; put.len()]).unwrap()
}
fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1e-300), "{a} is not within {within} of {b}");
}

#[test]
fn friction_is_churchills_to_the_last_digits() {
    // His formula as he gives it, at every speed and roughness of a pipeline.
    for k in 0..=900 {
        let re = 10f64.powf(0.01 * f64::from(k));
        for rough in [1.4e-5, 4e-5, 4.5e-4] {
            let a = (2.457 * (1.0 / ((7.0 / re).powf(0.9) + 0.27 * rough)).ln()).powi(16);
            let b = (37_530.0 / re).powi(16);
            let plain = 8.0 * ((8.0 / re).powi(12) + (a + b).powf(-1.5)).powf(1.0 / 12.0);
            close(friction(re, rough).0, plain, 1e-14);
        }
    }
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
fn a_stations_horsepower_works_on_the_gas_that_goes_through_it() {
    // Its customers ask for half as much again, which empties the pipe before it, and then for half, which fills it. In between it has too
    // little power for the day. By the flow into the pipe it once worked up to a fifth over its listed power in the one and under it in the other.
    let listed = 5e5;
    let mut n = laid(&[(0, 1, 60.0, 0.6), (1, 2, 40.0, 0.6)], &[0.0; 3], &[60.0, 0.0, -60.0], &[0.0, listed, 0.0]);
    let suction = |n: &Net| (n.pressure[0].powi(2) - n.runs[0].head(&GAS, n.flow[0]).0).sqrt();
    let half = n.runs[0].volume / (GAS.zrt * GAS.rho) / 2.0;
    let (mut stood, mut short) = (half * suction(&n), [0, 0]);
    for need in [1.5, 0.5] {
        n.need = need;
        for _ in 0..6 {
            n.step(900.0).unwrap();
            let stands = half * suction(&n);
            let (through, packs) = (n.flow[0] - (stands - stood) / 900.0, stands > stood);
            let power = compression(&GAS, through, suction(&n), n.pressure[1]);
            close(n.power(0) / listed, power / listed, 1e-6);
            assert!(power < listed * (1.0 + 1e-6), "{power} W of {listed}");
            if power > listed * (1.0 - 1e-6) {
                short[usize::from(packs)] += 1;
            }
            stood = stands;
        }
    }
    assert!(short[0] > 2 && short[1] > 1, "{short:?} steps at full power while the pipe empties and while it fills");
}

#[test]
fn a_station_eases_off_before_its_place_is_3_percent_over() {
    // Its customers ask for much less all at once. One that worked as hard as this once took the place it delivers to up to 5.5% over.
    for (miles, bore, flow) in [(14.0, 0.3, 66.0), (20.0, 0.3, 49.0), (40.0, 0.5, 130.0)] {
        for (need, dt) in [(0.4, 3_600.0), (0.4, 1_800.0), (0.05, 900.0)] {
            let mut n = laid(&[(0, 1, miles, bore)], &[0.0; 2], &[flow, -flow], &[0.0; 2]);
            close(n.pressure[1], TOP, 1e-9);
            n.need = need;
            for _ in 0..4 {
                n.step(dt).unwrap();
                assert!(n.pressure[1] < 1.03 * TOP, "{miles} miles, {need} of its gas: {} psi", n.pressure[1] / PSI);
                close(n.served[1], 1.0, 1e-9);
            }
        }
    }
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
    assert!(behind[0] > 1.02 * TOP && behind[0] <= 1.03 * TOP * (1.0 + 1e-9), "{}", behind[0] / PSI);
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
fn rounding_does_not_say_which_of_two_equal_streams_sets_a_pressure() {
    // Two supplies send 100 each to place 2, from 20 miles off and from 40.
    let opened = |by: f64| {
        let runs = [(0, 2, 20.0, 0.5), (1, 2, 40.0, 0.5), (2, 3, 5.0, 0.9)].map(|(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0));
        let mut n = net(runs.to_vec(), &[100.0 + by, 100.0 - by, 0.0, -200.0]);
        n.balance().unwrap();
        n.pressurise().unwrap();
        n
    };
    let (more, less) = (opened(1e-9), opened(-1e-9));
    close(more.pressure[2], less.pressure[2], 1e-9);
    // The longer line comes with less, and the other is held back to it, so nothing has to be pumped.
    close(more.pressure[2].powi(2), TOP * TOP - more.runs[1].head(&GAS, more.flow[1]).0, 1e-9);
    assert_eq!((more.supposed, less.supposed), (0, 0));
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
fn putting_it_back_ends_exactly_where_it_began_at_a_full_border_too() {
    let mut n = bounded(&TWO_WAYS, &[300.0, 0.0, 0.0, -300.0], &[(&PAIR, 120.0)]);
    let (flow, pressure) = (n.flow.clone(), n.pressure.clone());
    n.shut(3, true);
    n.need = 1.3;
    for _ in 0..6 {
        n.step(3_600.0).unwrap();
    }
    assert!(n.pressure != pressure && n.flow != flow);
    n.reset().unwrap();
    assert_eq!(n.flow, flow);
    assert_eq!(n.pressure, pressure);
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
/// The same on level ground, with the most that each place may hold, lb/in².
fn limited(pipes: &[(usize, usize, f64, f64)], put: &[f64], top: &[f64], listed: &[f64]) -> Net {
    let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    let mut n = Net::new(GAS, runs, vec![0.0; put.len()], put.to_vec(), listed.iter().map(|w| *w > 0.0).collect()).unwrap();
    n.listed.copy_from_slice(listed);
    n.top = top.iter().map(|p| p * PSI).collect();
    n.balance().unwrap();
    n.pressurise().unwrap();
    n
}
#[test]
fn nothing_fills_high_ground_further_than_the_low_ground_beyond_it_may_hold() {
    // Eight hundred metres down, gas that stands still is 6.7% denser at the foot. A line there is shut for twelve hours.
    let weight = (9.806_65 * 800.0 / GAS.zrt).exp();
    let behind = |height: &[f64], put: &[f64], station: usize, first: f64, brim: Option<f64>| {
        let runs = (1..height.len()).map(|b| Run::pipe(&GAS, b - 1, b, 50.0 * MILE, 0.6, 1.0)).collect();
        let mut n = Net::new(GAS, runs, height.to_vec(), put.to_vec(), (0..height.len()).map(|i| i == station).collect()).unwrap();
        n.top[0] = first * PSI;
        let high = (0..height.len()).position(|i| height[i] > 400.0 && n.top[i] == TOP).unwrap();
        n.brim[high] = brim.unwrap_or(f64::INFINITY);
        n.balance().unwrap();
        n.pressurise().unwrap();
        close(n.pressure[high], brim.unwrap_or(n.top[high]), 1e-9);
        // It opens as it then goes on.
        let was = n.pressure.clone();
        n.step(1_800.0).unwrap();
        n.pressure.iter().zip(&was).for_each(|(now, was)| close(*now, *was, 1e-6));
        n.shut(height.len() - 2, true);
        let mut most = 0.0_f64;
        for _ in 0..24 {
            n.step(1_800.0).unwrap();
            most = n.pressure.iter().zip(&n.top).fold(most, |m, (p, t)| m.max(p / t));
        }
        (most, n.pressure)
    };
    // A well on the hill, then a station there that pushes on what comes up to it, and then a regulator there that lets gas out of a line that may
    // hold more.
    for (height, put, station, first) in [
        (&[1_200.0, 400.0, 400.0][..], &[30.0, 0.0, -30.0][..], 9, 1_000.0),
        (&[400.0, 1_200.0, 400.0, 400.0][..], &[30.0, 0.0, 0.0, -30.0][..], 1, 1_000.0),
        (&[1_200.0, 1_200.0, 400.0, 400.0][..], &[30.0, 0.0, 0.0, -30.0][..], 9, 1_260.0),
    ] {
        let (without, plain) = behind(height, put, station, first, None);
        assert!(without > 1.05, "the hill has to matter for this to say anything: {without}");
        let (with, _) = behind(height, put, station, first, Some(1_000.0 * PSI / weight));
        assert!(with < 1.05, "{with} of what the foot of the hill may hold");
        // Filled to what it may hold anyway, nothing is any different, to the last bit.
        assert_eq!(behind(height, put, station, first, Some(1_000.0 * PSI)).1, plain);
    }
}
#[test]
fn a_station_shares_what_a_busier_day_brings_between_its_lines_by_their_size() {
    // Two lines of half a mile bring a listed station its gas, one much the wider. They are too short for friction to say which carries what.
    let pipes = [(0, 1, 40.0, 0.9), (1, 2, 0.5, 0.8), (1, 2, 0.5, 0.5), (2, 3, 60.0, 0.9)];
    let mut n = limited(&pipes, &[300.0, 0.0, 0.0, -300.0], &[1_000.0; 4], &[0.0, 0.0, 60_000.0 * 745.699_87, 0.0]);
    let was = n.flow.clone();
    (n.need, n.put[0]) = (1.25, 375.0);
    for _ in 0..48 {
        let rounds = n.step(1800.0).unwrap().rounds;
        assert!(rounds <= 8, "{rounds} rounds");
    }
    close(n.flow[1] + n.flow[2], 375.0, 1e-3);
    // Each takes as much more for its size as the other. The wider one took a third more than that before the station shared it out.
    let more = |run: usize, bore: f64| (n.flow[run] - was[run]) / (bore * bore);
    close(more(1, 0.8), more(2, 0.5), 0.02);
    assert!(n.pressure[2] > 0.95 * TOP && n.pressure[2] < TOP, "{} psi", n.pressure[2] / PSI);
}
#[test]
fn a_supposed_station_takes_gas_no_further_than_the_next_listed_one_needs() {
    let line = |next: f64, horses: f64| {
        let pipes = [(0, 1, 92.0, 0.85), (1, 2, next, 0.85), (2, 3, 40.0, 0.85)];
        limited(&pipes, &[340.0, 0.0, 0.0, -340.0], &[1_000.0; 4], &[0.0, 0.0, horses * 745.699_87, 0.0])
    };
    let mut n = line(30.0, 60_000.0);
    let lost = |n: &Net, run: usize| n.runs[run].head(&GAS, 340.0).0;
    assert!(TOP.powi(2) - lost(&n, 0) < BOTTOM.powi(2), "friction alone must take the gas under half, or nothing is supposed");
    // It reaches the listed station at half of what the line may hold, and that station does the rest.
    assert_eq!(n.supposed, 1);
    close(n.pressure[1].powi(2), BOTTOM.powi(2) + lost(&n, 1), 1e-5);
    close(n.pressure[2], TOP, 1e-9);
    close(n.power(1), compression(&GAS, 340.0, BOTTOM, TOP), 1e-4);
    assert!(n.power(1) > 1.5 * n.power(0) && n.power(1) < 60_000.0 * 745.699_87);
    // One that is too small for that, too far off, or not there at all leaves the supposed one the whole lift.
    for (next, horses) in [(30.0, 3_000.0), (95.0, 60_000.0), (30.0, 0.0)] {
        close(line(next, horses).pressure[1], TOP, 1e-9);
    }
    let was = n.pressure.clone();
    goes_on(&mut n, 3_600.0, 24, "a day at rest");
    for (a, b) in n.pressure.iter().zip(&was) {
        close(*a, *b, 1e-6);
    }
    assert_eq!(n.stop(2, true), 1);
    assert!(goes_on(&mut n, 3_600.0, 12, "the listed station stopped") <= 10);
}

/// The same on level ground, with gas driven along each pipe by a share of the squared limit, as the flows that match the filings are.
fn driven(pipes: &[(usize, usize, f64, f64)], put: &[f64], listed: &[f64], drive: &[f64]) -> Net {
    let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    let mut n = Net::new(GAS, runs, vec![0.0; put.len()], put.to_vec(), listed.iter().map(|w| *w > 0.0).collect()).unwrap();
    n.listed.copy_from_slice(listed);
    n.drive = drive.iter().map(|d| d * TOP * TOP).collect();
    n.balance().unwrap();
    n.pressurise().unwrap();
    n
}
/// What must be added along pipe `i`, squared pressure, for its two ends and its flow to agree.
fn wanting(n: &Net, i: usize) -> f64 {
    let (r, q) = (&n.runs[i], n.flow[i]);
    let (up, down) = if q > 0.0 { (r.a, r.b) } else { (r.b, r.a) };
    n.pressure[down].powi(2) - n.pressure[up].powi(2) + r.head(&GAS, q).0.abs()
}

#[test]
fn gas_that_comes_round_again_starts_from_the_pressure_it_really_has() {
    // Most of the gas leaves at 2. A little goes on through 3 back to 1, and only on that last pipe does it need a lift.
    let pipes = [(0, 1, 30.0, 0.85), (1, 2, 20.0, 0.85), (2, 3, 20.0, 0.5), (3, 1, 20.0, 0.5)];
    for push in [0.2, 0.3] {
        let n = driven(&pipes, &[300.0, 0.0, -300.0, 0.0], &[0.0; 4], &[0.0, push, 0.0, 0.0]);
        assert!(n.flow[3] > 20.0, "it goes round: {:?}", n.flow);
        assert_eq!(n.supposed, 1);
        assert!([0, 1, 2].iter().all(|&i| n.power(i) == 0.0 && wanting(&n, i).abs() < 1e-6 * TOP * TOP));
        let lift = (n.pressure[1].powi(2) / (n.pressure[1].powi(2) - wanting(&n, 3))).sqrt();
        close(n.power(3), compression(&GAS, n.flow[3], 1.0, lift), 1e-6);
    }
    // A listed station on the way back gives all that it has, and the supposed one the rest.
    let n = driven(&pipes, &[300.0, 0.0, -300.0, 0.0], &[0.0, 0.0, 0.0, 100.0 * 745.699_87], &[0.0, 0.2, 0.0, 0.0]);
    close(n.power(2), 100.0 * 745.699_87, 1e-6);
    assert!(n.supposed == 1 && n.power(1) == 0.0 && n.power(3) > 0.0);
}

#[test]
fn a_loop_that_most_of_its_gas_goes_round_has_one_station_to_keep_it_going() {
    let pipes = [(0, 1, 20.0, 0.85), (1, 2, 30.0, 0.85), (2, 3, 30.0, 0.85), (3, 1, 30.0, 0.85)];
    let round = |hp: f64| driven(&pipes, &[60.0, 0.0, -60.0, 0.0], &[0.0, 0.0, 0.0, hp * 745.699_87], &[0.0, 0.1, 0.1, 0.1]);
    let lifts = |n: &Net| (1..4).filter(|&i| n.power(i) > 0.0).count();
    // With none listed one is supposed, and with one that is strong enough none is.
    let (n, strong) = (round(0.0), round(20_000.0));
    assert!(n.flow[3] > 3.0 * n.flow[0]);
    assert_eq!((lifts(&n), n.supposed), (1, 1));
    assert_eq!((lifts(&strong), strong.supposed), (1, 0));
    // Where the listed one is too weak the pressure would sink a little further each time round. Another then helps it.
    let weak = round(2_000.0);
    close(weak.power(2), 2_000.0 * 745.699_87, 1e-6);
    assert_eq!((lifts(&weak), weak.supposed), (2, 1));
    // Each is a state of rest: a day on, nothing has moved.
    for mut n in [n, strong, weak] {
        let was = n.pressure.clone();
        goes_on(&mut n, 3_600.0, 24, "a day at rest");
        for (a, b) in n.pressure.iter().zip(&was) {
            close(*a, *b, 1e-6);
        }
    }
}

#[test]
fn a_listed_station_at_the_top_of_a_climb_works_alone_where_that_is_enough() {
    let line = |miles: f64, climb: f64, horses: f64| {
        let pipes = [(0, 1, miles, 0.85), (1, 2, 20.0, 0.85)];
        laid(&pipes, &[0.0, climb, climb], &[340.0, 0.0, -340.0], &[0.0, horses * 745.699_87, 0.0])
    };
    for climb in [0.0, 300.0, 600.0] {
        // It has power for less than its highest ratio, and what that delivers still takes the gas on.
        let n = line(85.0, climb, 30_000.0);
        assert_eq!(n.supposed, 0, "climbing {climb} m");
        close(n.power(0), 30_000.0 * 745.699_87, 1e-6);
        assert!(n.pressure[1] < TOP && n.pressure[2] > BOTTOM);
        // With power to spare the ratio is what stops it.
        let n = line(95.0, climb, 60_000.0);
        assert_eq!(n.supposed, 0, "climbing {climb} m");
        close(n.power(0), compression(&GAS, 340.0, BOTTOM, TOP), 1e-5);
    }
    // Where all it has is too little to take the gas on, another stands on the way, and with no other listed ahead they bring it all back.
    let n = line(95.0, 600.0, 30_000.0);
    assert_eq!(n.supposed, 1);
    close(n.pressure[1], TOP, 1e-9);
}

#[test]
fn a_station_supposed_on_the_way_to_a_listed_one_lifts_no_further_than_the_next_listed_one_needs() {
    for next in [20.0, 40.0, 60.0] {
        let pipes = [(0, 1, 110.0, 0.85), (1, 2, next, 0.85), (2, 3, 20.0, 0.85)];
        // The first is too far off for one lift, with little horsepower or with enough.
        for horses in [15_000.0, 25_000.0] {
            let n = laid(&pipes, &[0.0; 4], &[340.0, 0.0, 0.0, -340.0], &[0.0, horses * 745.699_87, 40_000.0 * 745.699_87, 0.0]);
            assert_eq!(n.supposed, 1);
            // The gas comes to the second at half its limit, and that one does its whole lift.
            close((n.pressure[1].powi(2) - n.runs[1].head(&GAS, 340.0).0).sqrt(), BOTTOM, 1e-5);
            close(n.pressure[2], TOP, 1e-9);
            close(n.power(1), compression(&GAS, 340.0, BOTTOM, TOP), 1e-5);
        }
    }
}

#[test]
fn a_listed_station_does_its_one_full_lift_before_others_are_supposed_on_the_way_to_it() {
    let line =
        |miles: f64, horses: f64| limited(&[(0, 1, miles, 0.85), (1, 2, 20.0, 0.85)], &[340.0, 0.0, -340.0], &[1_000.0; 3], &[0.0, horses * 745.699_87, 0.0]);
    let arrives = |n: &Net| (TOP.powi(2) - n.runs[0].head(&GAS, 340.0).0).sqrt();
    // The gas comes in at under half, so one station can't bring it all the way back. It brings it as far as it can.
    let n = line(95.0, 60_000.0);
    assert!(arrives(&n) < 0.48 * TOP);
    assert_eq!(n.supposed, 0);
    close(n.pressure[1], RATIO * arrives(&n), 1e-6);
    close(n.power(0), compression(&GAS, 340.0, BOTTOM, TOP), 1e-6);
    // With less horsepower it does what that allows, still by itself.
    let n = line(95.0, 30_000.0);
    assert_eq!(n.supposed, 0);
    close(n.power(0), 30_000.0 * 745.699_87, 1e-6);
    assert!(n.pressure[1] < 0.95 * RATIO * arrives(&n) && n.pressure[2] > BOTTOM);
    // From further off, twice what arrives would be too little to take the gas on, so another station stands on the way.
    let n = line(110.0, 60_000.0);
    assert!(RATIO * arrives(&n) > BOTTOM && (RATIO * arrives(&n)).powi(2) - n.runs[1].head(&GAS, 340.0).0 < BOTTOM.powi(2));
    assert_eq!(n.supposed, 1);
    close(n.pressure[1], TOP, 1e-9);
    // A side stream with power to spare doesn't push the pressure past what the main one can follow.
    let pipes = [(0, 1, 95.0, 0.85), (1, 2, 20.0, 0.85), (3, 1, 30.0, 0.5)];
    let mut n = limited(&pipes, &[340.0, 0.0, -380.0, 40.0], &[1_000.0; 4], &[0.0, 60_000.0 * 745.699_87, 0.0, 0.0]);
    let was = n.pressure.clone();
    goes_on(&mut n, 3_600.0, 24, "a day at rest");
    for (a, b) in n.pressure.iter().zip(&was) {
        close(*a, *b, 1e-6);
    }
}

#[test]
fn where_gas_parts_a_supposed_station_gives_enough_for_every_way() {
    let line = |side: f64| {
        let pipes = [(0, 1, 92.0, 0.85), (1, 2, 30.0, 0.85), (2, 3, 40.0, 0.85), (1, 4, side, 0.5)];
        let horses = [0.0, 0.0, 60_000.0 * 745.699_87, 0.0, 0.0];
        limited(&pipes, &[340.0, 0.0, 0.0, -280.0, -60.0], &[1_000.0; 5], &horses)
    };
    let n = line(60.0);
    assert_eq!(n.supposed, 1);
    // The narrow line to the side asks for more than the listed station does, and ends at half of what it may hold.
    close(n.pressure[4], BOTTOM, 1e-5);
    close(n.pressure[2], TOP, 1e-9);
    let arrives = (n.pressure[1].powi(2) - n.runs[1].head(&GAS, 280.0).0).sqrt();
    assert!(arrives > 1.05 * BOTTOM && arrives < TOP);
    close(n.power(1), compression(&GAS, 280.0, arrives, TOP), 1e-9);
    // Twice as long and more, that line needs a station of its own whatever is done here, so the listed one's need decides.
    let n = line(220.0);
    close(n.pressure[1].powi(2), BOTTOM.powi(2) + n.runs[1].head(&GAS, 280.0).0, 1e-5);
    close(n.pressure[2], TOP, 1e-9);
    assert!(n.supposed > 1 && n.pressure[4] >= BOTTOM * (1.0 - 1e-6));
}

#[test]
fn a_supply_eases_off_from_the_very_limit_and_gives_all_it_has_below_it() {
    let mut n = trunk(&[2, 4, 6, 8]);
    let all = n.put[0];
    n.shut(3, true);
    let mut gave = 1.0;
    for _ in 0..48 {
        goes_on(&mut n, 1_800.0, 1, "a line shut");
        // Over a step it gives what the pressure at its end calls for: all of it up to the limit, none 3% over, and between them as much as is left of the way.
        let calls = ((1.03 - n.pressure[0] / TOP) / 0.03).clamp(0.0, 1.0);
        assert!((n.served[0] - calls).abs() < 1e-6, "it gives {} where {calls} is called for", n.served[0]);
        assert!(n.served[0] <= gave + 1e-9, "it gives {} of {all} after {gave}", n.served[0]);
        gave = n.served[0];
    }
    assert!(gave < 0.02, "a day after the line was shut it still gives {gave}");
}

#[test]
fn a_supply_at_its_very_limit_gives_all_it_has_while_nothing_is_shut() {
    let mut n = trunk(&[2, 4, 6, 8]);
    close(n.pressure[0], TOP, 1e-9);
    let (pressure, flow) = (n.pressure.clone(), n.flow.clone());
    goes_on(&mut n, 1_800.0, 48, "nothing shut");
    close(n.served[0], 1.0, 1e-6);
    for (now, was) in n.pressure.iter().zip(&pressure).chain(n.flow.iter().zip(&flow)) {
        close(*now, *was, 1e-6);
    }
}

#[test]
fn a_regulator_holds_its_side_when_the_friction_before_it_goes() {
    // A thin line takes nearly all of the pressure off by friction, so its regulator has next to nothing to do, until nobody takes the gas.
    let pipes = [(0, 1, 5.0, 0.9), (1, 2, 30.0, 0.3), (2, 3, 1.0, 0.6), (3, 4, 20.0, 0.6)];
    let mut n = limited(&pipes, &[40.0, 0.0, 0.0, 0.0, -40.0], &[1_000.0, 1_000.0, 500.0, 500.0, 500.0], &[0.0; 5]);
    n.shut(3, true);
    let mut most: f64 = 0.0;
    for _ in 0..24 {
        goes_on(&mut n, 1_800.0, 1, "nobody takes the gas");
        most = most.max(n.pressure[2] / (500.0 * PSI));
    }
    assert!(most > 1.0 && most < 1.03, "its side went to {most} of what it may hold");
}

/// A line that may hold 1,440 lb/in² for 70 miles, and then one that may hold 800 for 70 more.
fn high_to_low() -> Net {
    let pipes: Vec<_> = (0..4).map(|i| (i, i + 1, 35.0, 0.85)).collect();
    limited(&pipes, &[200.0, 0.0, 0.0, 0.0, -200.0], &[1_440.0, 1_440.0, 800.0, 800.0, 800.0], &[0.0; 5])
}

#[test]
fn a_regulator_takes_off_what_the_next_line_may_not_hold() {
    let mut n = high_to_low();
    close(n.pressure[0], 1_440.0 * PSI, 1e-9);
    close(n.pressure[2], 800.0 * PSI, 1e-9);
    // Friction alone takes gas down either line, and the regulator does no work and burns nothing.
    for i in [0, 2, 3] {
        close(n.pressure[i].powi(2) - n.pressure[i + 1].powi(2), n.runs[i].head(&GAS, 200.0).0, 1e-9);
    }
    assert!((0..4).all(|i| n.power(i) == 0.0) && n.supposed == 0);
    // Gas waits before it at the pressure of the high line, and the line holds that much more.
    let before = (n.pressure[1].powi(2) - n.runs[1].head(&GAS, 200.0).0).sqrt();
    let mean = |r: usize, end: f64| n.runs[r].volume * (n.pressure[r] + end) / 2.0 / GAS.zrt / GAS.rho;
    close(n.pack(), mean(0, n.pressure[1]) + mean(1, before) + mean(2, n.pressure[3]) + mean(3, n.pressure[4]), 1e-12);
    let was = n.pressure.clone();
    goes_on(&mut n, 3_600.0, 24, "a day at rest");
    for (a, b) in n.pressure.iter().zip(&was) {
        close(*a, *b, 1e-6);
    }
    assert_eq!(n.stop(2, true), 0, "a regulator is no station to stop");
}

#[test]
fn a_regulator_shuts_when_nothing_takes_its_gas_and_holds_it_back_when_its_own_line_is_shut() {
    // It holds 800 lb/in² at the flow it usually has and sags as that grows, so with none it stands a little higher, as real ones
    // lock up: by what it sags for 200 m³/s, a twentieth of its squared pressure at 10 m/s, over how hard it holds, 5.
    let full = 10.0 * std::f64::consts::PI / 4.0 * 0.85 * 0.85 * 800.0 * PSI / (GAS.zrt * GAS.rho);
    let locked = 800.0 * PSI * (1.0 + 0.05 * 200.0 / full / 5.0_f64).sqrt();
    for cut in [2, 1] {
        let mut n = high_to_low();
        n.shut(cut, true);
        let pack = n.pack();
        n.step(1.0).unwrap();
        close(n.pack(), pack, 1e-6);
        assert!(n.pressure[2] < 801.0 * PSI, "run {cut} shut let {} lb/in² through", n.pressure[2] / PSI);
        for _ in 0..48 {
            goes_on(&mut n, 1_800.0, 1, "a line shut");
            // It gives a little while the gas behind it comes to rest, as a real one does.
            assert!(n.pressure[2..].iter().all(|p| *p < 1.05 * 800.0 * PSI), "run {cut} shut: {:?}", n.pressure);
        }
        if cut == 2 {
            close(n.pressure[2], locked, 1e-4);
        } else {
            assert!(n.pressure[2] < 200.0 * PSI, "{:?}", n.pressure); // what was in its line has gone where it was wanted
        }
        assert!(n.pressure[1] > 1_440.0 * PSI, "{:?}", n.pressure);
    }
}

#[test]
fn one_station_lifts_gas_from_a_low_line_into_a_high_one() {
    let pipes = [(0, 1, 20.0, 0.6), (1, 2, 60.0, 0.6)];
    let put = [100.0, 0.0, -100.0];
    let mut n = limited(&pipes, &put, &[720.0, 1_440.0, 1_440.0], &[0.0; 3]);
    close(n.pressure[0], 720.0 * PSI, 1e-9);
    close(n.pressure[1], 1_440.0 * PSI, 1e-9);
    assert!(n.supposed == 1 && n.power(0) > 0.0 && n.power(1) == 0.0);
    // Its power is that of the ratio it works across, from what friction leaves of the low line's pressure.
    let from = (n.pressure[0].powi(2) - n.runs[0].head(&GAS, 100.0).0).sqrt();
    assert!(n.pressure[1] / from > RATIO, "more than a station within one line works across");
    close(n.power(0), compression(&GAS, 100.0, from, n.pressure[1]), 1e-9);
    // With nothing left to lift, the high line's gas doesn't run back into the low one.
    n.put[0] = 0.0;
    for _ in 0..48 {
        goes_on(&mut n, 1_800.0, 1, "nothing to lift");
        assert!(n.flow[0] > -1e-2, "{} runs back", n.flow[0]);
    }
    // Were both as high, friction would leave enough without a station.
    assert_eq!(limited(&pipes, &put, &[1_440.0; 3], &[0.0; 3]).supposed, 0);
}

#[test]
fn two_stations_side_by_side_into_a_high_line_share_its_load_and_settle() {
    // As at Coden, Alabama, where Gulfstream begins: two metering runs lift gas from one low line into two places of a high line,
    // less than half a mile apart. The low line's far end is shut, and then opened.
    let pipes = [(0, 1, 40.0, 0.9), (1, 2, 0.02, 0.9), (3, 4, 0.02, 0.9), (1, 3, 5.0, 0.9), (2, 4, 0.44, 0.9), (4, 5, 100.0, 0.9), (3, 6, 60.0, 0.6)];
    let put = [420.0, 0.0, 0.0, 0.0, 0.0, -330.0, -90.0];
    let mut n = limited(&pipes, &put, &[1_000.0, 1_000.0, 2_180.0, 1_000.0, 2_180.0, 2_180.0, 1_000.0], &[0.0; 7]);
    assert!(n.power(1) > 0.0 && n.power(2) > 0.0, "{} and {} W", n.power(1), n.power(2));
    for shut in [true, false] {
        n.shut(6, shut);
        let most = goes_on(&mut n, 600.0, 24, "one of the low line's ends");
        assert!(most <= 12, "{most} rounds with it shut {shut}");
        // Neither pushes gas back through the other.
        assert!(n.flow[1] > 0.0 && n.flow[2] > 0.0, "{:?}", n.flow);
    }
}

#[test]
fn no_gas_seeps_from_a_high_line_into_a_low_one_past_a_station() {
    // The station lifts from 500 lb/in² to 1,440 over a metering run of a hundred feet. Nothing comes in at the low end any more.
    let mut n = limited(&[(0, 1, 30.0, 0.6), (1, 2, 0.02, 0.6), (2, 3, 60.0, 0.6)], &[60.0, 0.0, 0.0, -60.0], &[500.0, 500.0, 1_440.0, 1_440.0], &[0.0; 4]);
    n.put = vec![0.0, 0.0, 60.0, -60.0];
    n.shut(2, true);
    for _ in 0..48 {
        goes_on(&mut n, 1_800.0, 1, "the high line shut");
        assert!(n.flow[1] > -0.02, "{} m³/s seeps back", n.flow[1]);
    }
    assert!(n.pressure[2] > 1_440.0 * PSI && n.pressure[1] < 500.0 * PSI, "{:?}", n.pressure);
}

#[test]
fn a_station_that_lifts_from_a_low_line_leaves_nearby_gas_of_its_own_line_alone() {
    // A large stream along the high line, and a small one lifted into it at the station.
    let meet = |miles: f64| {
        let pipes = [(0, 1, miles, 0.85), (2, 1, 20.0, 0.4), (1, 3, 30.0, 0.85)];
        limited(&pipes, &[250.0, 0.0, 30.0, -280.0], &[1_440.0, 1_440.0, 720.0, 1_440.0], &[0.0, 6e7, 0.0, 0.0])
    };
    let mut near = meet(1.0);
    assert!(near.power(0) == 0.0 && near.power(1) > 0.0 && near.supposed == 0);
    close(near.pressure[1], (near.pressure[0].powi(2) - near.runs[0].head(&GAS, 250.0).0).sqrt(), 1e-9);
    let was = near.pressure.clone();
    goes_on(&mut near, 3_600.0, 12, "half a day at rest");
    for (a, b) in near.pressure.iter().zip(&was) {
        close(*a, *b, 1e-6);
    }
    // From 40 miles off it arrives low enough to be worth lifting too.
    let far = meet(40.0);
    assert!(far.power(0) > 0.0 && far.power(1) > 0.0);
    close(far.pressure[1], 1_440.0 * PSI, 1e-9);
}

#[test]
fn with_1000_everywhere_it_says_what_it_said_before_there_were_limits() {
    // What the solver said of this network on 27 December 2026, the day before each place had a limit of its own: hills, a loop,
    // stations listed and supposed, a drive, then a line shut and more asked for.
    let pipes = [
        (0, 1, 60.0, 0.85),
        (1, 2, 70.0, 0.85),
        (2, 3, 70.0, 0.85),
        (3, 4, 50.0, 0.7),
        (4, 5, 40.0, 0.6),
        (2, 6, 90.0, 0.5),
        (6, 3, 60.0, 0.5),
        (4, 7, 230.0, 0.4),
        (8, 2, 180.0, 0.35),
    ];
    let height = [10.0, 120.0, 300.0, 650.0, 900.0, 400.0, 500.0, 80.0, 1_200.0];
    let put = [400.0, 0.0, 0.0, -120.0, 0.0, -170.0, -60.0, -70.0, 20.0];
    let horses = [0.0, 0.0, 60_000.0, 5_000.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    let mut n = Net::new(GAS, runs, height.to_vec(), put.to_vec(), horses.iter().map(|h| *h > 0.0).collect()).unwrap();
    n.listed = horses.iter().map(|h| h * 745.699_87).collect();
    n.top = vec![1_000.0 * PSI; 9];
    n.drive[5] = 3e12;
    n.balance().unwrap();
    n.pressurise().unwrap();
    let says = |n: &Net, flow: [f64; 9], pressure: [f64; 9], power: [f64; 9]| {
        for i in 0..9 {
            assert!((n.flow[i] - flow[i]).abs() < 4e-7, "run {i} carries {} and not {}", n.flow[i], flow[i]);
            close(n.pressure[i], pressure[i], 1e-9);
            assert!((n.power(i) - power[i]).abs() < 0.15, "run {i} takes {} W and not {}", n.power(i), power[i]);
        }
    };
    says(
        &n,
        [400.0, 400.0, 341.568_682_304, 240.0, 170.0, 78.431_317_696, 18.431_317_696, 70.0, 20.0],
        [6_894_757.0, 3_733_402.416_8, 6_894_757.0, 4_562_011.673_4, 6_894_757.0, 5_134_484.404_6, 4_059_891.192_4, 6_894_757.0, 6_894_757.0],
        [0.0, 119_361_885.753, 3_381_296.507, 39_306_445.973, 0.0, 0.0, 347_202.843, 25_745_372.209, 552_754.546],
    );
    assert_eq!(n.supposed, 11);
    n.shut(6, true);
    n.need = 1.2;
    for _ in 0..2 {
        // It took four each before a step could end as soon as every law holds. Now it may take fewer, for the same answer.
        let rounds = n.step(1_800.0).unwrap().rounds;
        assert!(rounds <= 4, "{rounds} rounds");
    }
    says(
        &n,
        [400.001_948_489, 400.017_763_315, 351.627_987_558, 225.466_330_984, 184.512_563_015, 77.400_063_591, 0.0, 68.046_484_038, 20.497_696_6],
        [
            6_894_740.334_4,
            3_733_329.848_4,
            6_883_758.846_9,
            4_315_128.412_7,
            6_706_972.188_4,
            4_377_658.177_3,
            4_134_765.449_2,
            6_541_587.812_5,
            6_886_785.971_7,
        ],
        [0.0, 119_367_186.41, 3_381_296.507, 36_926_167.324, 0.0, 0.0, 0.0, 25_026_886.558, 620_321.633],
    );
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
fn stations_side_by_side_do_not_take_a_round_each_to_begin_to_hold() {
    // Drawn at random, and kept because rounds used to crawl here from one station's limit to the next. In the second, stations and
    // regulators stand side by side as well, and rounds stopped again and again where one hands over to the other.
    let small = 74_570.0;
    let one = limited(
        &[
            (0, 1, 39.0, 0.4),
            (0, 1, 5.0, 0.4),
            (0, 1, 14.0, 0.3),
            (0, 1, 20.0, 0.4),
            (1, 2, 11.0, 0.3),
            (1, 2, 40.0, 0.7),
            (1, 2, 17.0, 0.3),
            (1, 2, 28.0, 0.6),
            (2, 3, 40.0, 0.5),
            (2, 3, 16.0, 0.7),
            (2, 3, 26.0, 0.3),
            (2, 3, 43.0, 0.3),
        ],
        &[43.0, 0.0, 0.0, -43.0],
        &[900.0, 1_000.0, 900.0, 1_000.0],
        &[0.0, small, 0.0, 0.0],
    );
    let two = limited(
        &[(0, 1, 31.0, 0.6), (0, 1, 16.0, 0.7), (0, 1, 22.0, 0.7), (1, 2, 26.0, 0.3), (1, 2, 27.0, 0.7), (2, 3, 30.0, 0.3), (2, 3, 11.0, 0.3)],
        &[69.0, 0.0, 0.0, -69.0],
        &[900.0, 999.0, 900.0, 999.0],
        &[0.0, small, 30.0 * small, 30.0 * small],
    );
    // 24 rounds and 66 before.
    for (mut n, run, need, most) in [(one, 8, 1.0, 10), (two, 6, 1.2, 18)] {
        for (cut, need) in [(true, need), (false, 1.0)] {
            n.shut(run, cut);
            n.need = need;
            for i in 0..4 {
                let rounds = goes_on(&mut n, 600.0, 1, &format!("run {run} shut {cut}, step {}", i + 1));
                assert!(rounds <= most, "run {run} shut {cut}, step {}: {rounds} rounds", i + 1);
            }
        }
    }
}

#[test]
fn whatever_is_shut_stopped_or_asked_for_every_step_settles() {
    for seed in seeds() {
        let most = drawn(&[1_000.0], seed);
        assert!(most <= 40, "seed {seed}: {most} rounds"); // so none had to be taken in halves
    }
}

#[test]
fn so_does_every_step_where_each_place_has_a_limit_of_its_own() {
    for seed in seeds() {
        let most = drawn(&[500.0, 750.0, 1_000.0, 1_000.0, 1_200.0, 1_440.0, 2_180.0], seed);
        assert!(most <= 40, "seed {seed}: {most} rounds");
    }
}

/// What the networks are drawn by. With the first alone this passed for a solver that circled on most of the others. It was mended on these
/// and forty more, and then took no more than 38 rounds in any of 576,000 steps on networks drawn by forty that it had never met.
fn seeds() -> impl Iterator<Item = u64> {
    std::iter::once(20_261_225).chain(1..=20)
}

/// Cuts every place where pipes of unlike limits meet into one for each limit, as the map's build does: a metering run goes from
/// each down to the next, gas enters at the highest and is taken from the lowest, and a station works for the highest.
struct Cut {
    runs: Vec<Run>,
    height: Vec<f64>,
    put: Vec<f64>,
    listed: Vec<f64>,
    top: Vec<f64>,
}
impl Cut {
    fn new(pipes: &[(usize, usize, f64, f64)], limit: &[f64], height: &[f64], put: &[f64], listed: &[f64]) -> Cut {
        let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
        let mut c = Cut { runs, height: height.to_vec(), put: put.to_vec(), listed: listed.to_vec(), top: vec![0.0; put.len()] };
        for g in 0..put.len() {
            let mine: Vec<usize> = (0..pipes.len()).filter(|&i| pipes[i].0 == g || pipes[i].1 == g).collect();
            let mut meet: Vec<f64> = mine.iter().map(|&i| limit[i]).collect();
            meet.sort_by(f64::total_cmp);
            meet.dedup();
            c.top[g] = meet[0];
            let mut last = g;
            for k in 1..meet.len() {
                let at = c.top.len();
                c.top.push(meet[k]);
                c.height.push(height[g]);
                c.put.push(0.0);
                c.listed.push(0.0);
                for &i in mine.iter().filter(|&&i| limit[i] == meet[k]) {
                    let r = &mut c.runs[i];
                    *(if pipes[i].0 == g { &mut r.a } else { &mut r.b }) = at;
                }
                let under = || mine.iter().filter(|&&i| limit[i] <= meet[k - 1]).map(|&i| pipes[i].3);
                let bore = under().fold(0.0, f64::max);
                c.runs.push(Run::pipe(&GAS, at, last, 25.0 * bore, bore, under().map(|b| (b / bore).powf(2.5)).sum()));
                last = at;
            }
            if last != g {
                if put[g] > 0.0 {
                    (c.put[last], c.put[g]) = (put[g], 0.0);
                }
                (c.listed[last], c.listed[g]) = (listed[g], 0.0);
            }
        }
        c
    }
}

/// Networks drawn at random, with loops, hills and stations of every size, and random things done to them and undone. Each
/// pipe's limit is one of `limits`, lb/in². Returns the most rounds that a step took.
fn drawn(limits: &[f64], seed: u64) -> usize {
    let mut state = seed;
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
        let limit: Vec<f64> = pipes.iter().map(|_| limits[if limits.len() > 1 { draw(limits.len()) } else { 0 }] * PSI).collect();
        let Cut { runs, height, put, listed, top } = Cut::new(&pipes, &limit, &height, &put, &listed);
        let mut n = Net::new(GAS, runs, height.clone(), put.clone(), listed.iter().map(|w| *w > 0.0).collect()).unwrap();
        n.listed.copy_from_slice(&listed);
        n.top.copy_from_slice(&top);
        n.balance().unwrap();
        // None is wilder than a pipeline: friction takes no more on any run than two stations in a row give back. A longer row
        // down a steep hill would draw on an empty pipe, which is refused. No row on the national map is steep enough.
        if n.runs.iter().zip(&n.flow).any(|(r, q)| r.k * q * q > top[r.a].min(top[r.b]).powi(2)) {
            continue;
        }
        n.pressurise().unwrap();
        for (p, t) in n.pressure.iter().zip(&top) {
            assert!(*p <= t * (1.0 + 1e-9), "{pipes:?} {height:?} {put:?} {listed:?} {top:?} starts over a limit: {:?}", n.pressure);
        }
        tried += 1;
        let (run, place, dt) = (draw(n.runs.len()), draw(n.put.len()), [900.0, 1_800.0, 3_600.0][draw(3)]);
        let (cut, off, need) = (draw(5) < 2, draw(5) < 2, [0.4, 0.6, 0.7, 1.0, 1.0, 1.25, 1.5][draw(7)]);
        let what = format!(
            "seed {seed} network {tried}: {pipes:?} {height:?} {put:?} {listed:?} {top:?}, run {run} shut {cut}, place {place} stopped {off}, need {need}, {dt} s"
        );
        n.need = need;
        n.shut(run, cut);
        n.stop(place, off);
        // Supplies stop at 3% over what their own place may hold. Lower down stands more, by the weight of the gas above.
        let crest = height.iter().copied().fold(0.0, f64::max);
        let holds: Vec<f64> = top.iter().zip(&height).map(|(t, h)| 1.031 * t * (GRAVITY * (crest - h) / GAS.zrt).exp()).collect();
        let mut runs_on = |n: &mut Net| {
            for i in 1..=12 {
                most = most.max(goes_on(n, dt, 1, &format!("{what}, after {} of 12", i - 1)));
                // Where limits differ, a regulator can let the place after it a little further over for a step or two.
                assert!(limits.len() > 1 || n.pressure.iter().zip(&holds).all(|(p, most)| p <= most), "{what}: {:?} of {holds:?}", n.pressure);
            }
        };
        runs_on(&mut n);
        n.need = 1.0;
        n.shut(run, false);
        n.stop(place, false);
        runs_on(&mut n);
    }
    most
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
    sheet.extend([0.0, 0.0, 10.0, -10.0, 0.0, 0.0, 1_000.0, 1_440.0, 940.0, 0.0]);
    assert!(fpline_web_flow::read(2, 1, &sheet).err().unwrap().contains("drive"));
    sheet[11] = 0.0;
    let read = fpline_web_flow::read(2, 1, &sheet).unwrap();
    close(read.top[1], 1_440.0 * PSI, 1e-12);
    close(read.brim[0], 940.0 * PSI, 1e-12);
    assert!(read.brim[1].is_infinite(), "nothing said is no bound of its own");
    let (limit, fill) = (sheet.len() - 3, sheet.len() - 1);
    for bad in [-1.0, 719.0, f64::NAN] {
        sheet[fill] = bad;
        assert!(fpline_web_flow::read(2, 1, &sheet).err().unwrap().contains("filled"), "{bad} lb/in² is too little to fill 1,440 to");
    }
    sheet[fill] = 0.0;
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        sheet[limit] = bad;
        assert!(fpline_web_flow::read(2, 1, &sheet).err().unwrap().contains("hold"), "{bad} lb/in² is no limit");
    }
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
}

#[test]
fn a_station_gets_no_more_gas_to_work_on_than_the_pipe_before_it_lets_through() {
    // Where nothing stands in that pipe it is the plain ratio, and falls as fast as that does.
    let (r, e) = (|q: f64| ratio(&GAS, q, 1e7), 1e-3);
    let (plain, falls) = ratio_while_packing(&GAS, 1e7, 380.0, 0.0, RATIO, 380.0);
    close(plain, r(380.0), 1e-12);
    close(1.0 / falls, (r(380.0 + e) - r(380.0 - e)) / (2.0 * e), 1e-6);
    // Otherwise what goes through is what came less what stays at the pressure that the ratio leaves, and it takes just the power there is.
    for (came, stays) in [(400.0, 150.0), (900.0, 700.0), (100.0, 20.0)] {
        let (r, falls) = ratio_while_packing(&GAS, 5e6, came, stays, RATIO, came - stays);
        for near in [-50.0, 1e-3, 0.5 * came, 1e6] {
            close(ratio_while_packing(&GAS, 5e6, came, stays, RATIO, near).0, r, 1e-11);
        }
        close(compression(&GAS, came - stays / r, 1.0, r), 5e6, 1e-9);
        let comes = |r: f64| 5e6 / compression(&GAS, 1.0, 1.0, r) + stays / r;
        close(falls, (comes(r + 1e-6) - comes(r - 1e-6)) / 2e-6, 1e-5);
    }
    // With power to spare it is the highest ratio, whatever comes.
    for came in [10.0, 0.0, -5.0] {
        assert_eq!(ratio_while_packing(&GAS, 5e8, came, 2.0, RATIO, came).0, RATIO);
    }
}

#[test]
fn a_liquid_loses_darcys_head_and_pays_for_its_climb() {
    // Water at 1 m/s in a smooth 0.5 m pipe: Re 500,000, f near 0.0132 (Moody chart), so 13.2 Pa a metre.
    let q = std::f64::consts::PI / 4.0 * 0.25;
    close(liquid_loss(q, 0.5, 1e-9, 1_000.0, 1_000.0, 1e-3, 0.0, 0.0), 0.0132 * 1_000.0 / 0.5 * 500.0, 0.02);
    close(liquid_loss(0.0, 0.5, 1e-9, 1_000.0, 850.0, 1e-3, 10.0, 110.0), 850.0 * GRAVITY * 100.0, 1e-12);
    assert!(liquid_loss(-q, 0.5, 1e-9, 1_000.0, 1_000.0, 1e-3, 0.0, 0.0) < 0.0);
}

/// A network on level ground whose borders have only so much room, balanced and given its pressures.
fn bounded(pipes: &[(usize, usize, f64, f64)], put: &[f64], borders: &[(&[(usize, f64)], f64)]) -> Net {
    let runs = pipes.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    let borders = borders.iter().map(|&(runs, room)| Border { runs: runs.to_vec(), room }).collect();
    let mut n = Net::bounded(GAS, runs, vec![0.0; put.len()], put.to_vec(), vec![false; put.len()], borders).unwrap();
    n.balance().unwrap();
    n.pressurise().unwrap();
    n
}
/// Two ways from place 0 to place 3: a wide pair of lines over a border by place 1, and a longer line of its own by place 2.
const TWO_WAYS: [(usize, usize, f64, f64); 5] = [(0, 1, 40.0, 0.9), (1, 3, 40.0, 0.9), (1, 3, 40.0, 0.6), (0, 2, 90.0, 0.8), (2, 3, 90.0, 0.8)];
/// The pair.
const PAIR: [(usize, f64); 2] = [(1, 1.0), (2, 1.0)];

#[test]
fn a_full_border_sends_the_rest_of_the_gas_another_way() {
    let put = [300.0, 0.0, 0.0, -300.0];
    let free = bounded(&TWO_WAYS, &put, &[]);
    let usual = free.flow[1] + free.flow[2];
    assert!(usual > 170.0, "{usual}");
    let held = bounded(&TWO_WAYS, &put, &[(&PAIR, 120.0)]);
    let over = held.over(0, &held.flow);
    assert!((118.0..122.0).contains(&over), "{over} m³/s over a border with room for 120");
    assert!(held.past().is_empty(), "{:?}", held.past());
    close(over + held.flow[4], 300.0, 1e-9);
    // The two lines over it lose the same between the same two places, so they share the gas as they did.
    close(held.flow[1] / held.flow[2], free.flow[1] / free.flow[2], 0.03);
    // Counted the other way round, it's the same border.
    let back = bounded(&TWO_WAYS, &put, &[(&PAIR.map(|(i, way)| (i, -way)), 120.0)]);
    close(back.over(0, &back.flow), -over, 1e-9);
}

#[test]
fn a_border_that_is_not_full_changes_nothing() {
    let put = [300.0, 0.0, 0.0, -300.0];
    let (mut free, mut roomy) = (bounded(&TWO_WAYS, &put, &[]), bounded(&TWO_WAYS, &put, &[(&PAIR, 1_000.0)]));
    // Wells push no harder than their line's limit, so it takes the gas ten hours to find its way.
    for hour in 0..12 {
        for (f, r) in [(&free.flow, &roomy.flow), (&free.pressure, &roomy.pressure)] {
            for (f, r) in f.iter().zip(r) {
                assert!((r - f).abs() <= 1e-6 * f.abs().max(1.0), "{r} against {f} in hour {hour}");
            }
        }
        for n in [&mut free, &mut roomy] {
            n.shut(3, hour >= 2);
            n.step(3600.0).unwrap();
        }
    }
    assert!(roomy.over(0, &roomy.flow) > 280.0, "{:?}", roomy.flow); // everything goes for the border by now
}

#[test]
fn the_answer_at_a_full_border_does_not_depend_on_where_it_starts() {
    let put = [300.0, 0.0, 0.0, -300.0];
    let mut best = bounded(&TWO_WAYS, &put, &[(&PAIR, 120.0)]);
    let runs: Vec<Run> = TWO_WAYS.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect();
    for start in [[300.0, 300.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 300.0, 300.0], [-500.0, 200.0, -700.0, 800.0, 800.0], [1e-3; 5]] {
        let mut n = Net::bounded(GAS, runs.clone(), vec![0.0; 4], put.to_vec(), vec![false; 4], best.borders.clone()).unwrap();
        n.flow.copy_from_slice(&start);
        let rounds = n.balance().unwrap().rounds;
        assert!(rounds <= 30, "{rounds} rounds from {start:?}");
        for (q, b) in n.flow.iter().zip(&best.flow) {
            close(*q, *b, 1e-6);
        }
    }
    // And from its own answer it takes hardly any.
    let rounds = best.balance().unwrap().rounds;
    assert!(rounds <= 2, "{rounds} rounds from its own answer");
}

#[test]
fn gas_with_no_other_way_goes_over_a_full_border_and_the_border_is_named() {
    // Place 3 is behind the border, and takes three times what it has room for. Another border on the same line has room to spare.
    let pipes = [(0, 1, 40.0, 0.9), (1, 2, 40.0, 0.9), (2, 3, 40.0, 0.9), (0, 2, 80.0, 0.9)];
    let borders: [(&[(usize, f64)], f64); 2] = [(&[(1, 1.0), (3, 1.0)], 1_000.0), (&[(2, 1.0)], 100.0)];
    let mut n = bounded(&pipes, &[300.0, 0.0, 0.0, -300.0], &borders);
    close(n.flow[2], 300.0, 1e-9);
    let past = n.past();
    assert_eq!(past.len(), 1);
    assert_eq!(past[0].0, 1);
    close(past[0].1, 200.0, 1e-6);
    // It starts at rest, and stays there.
    let was = n.pressure.clone();
    for _ in 0..3 {
        n.step(3600.0).unwrap();
    }
    for (now, was) in n.pressure.iter().zip(&was) {
        close(*now, *was, 1e-6);
    }
}

#[test]
fn a_shut_line_puts_no_more_over_a_border_than_it_has_room_for() {
    let put = [300.0, 0.0, 0.0, -300.0];
    let (mut free, mut held) = (bounded(&TWO_WAYS, &put, &[]), bounded(&TWO_WAYS, &put, &[(&PAIR, 200.0)]));
    let (mut most, mut without): (f64, f64) = (0.0, 0.0);
    for n in [&mut free, &mut held] {
        n.shut(3, true);
    }
    let (mut came, was) = (0.0, held.pack());
    for _ in 0..12 {
        free.step(3600.0).unwrap();
        let r = held.step(3600.0).unwrap();
        assert!(r.rounds <= 40 && r.imbalance < 1e-6, "{r:?}");
        without = without.max(free.flow[1] + free.flow[2]);
        most = most.max(held.over(0, &held.flow));
        came += 3600.0 * put.iter().zip(&held.served).map(|(v, s)| v * s).sum::<f64>();
    }
    assert!(without > 215.0, "{without}");
    assert!(most < 204.0, "{most} m³/s over a border with room for 200");
    // No gas is made or lost by it.
    assert!((held.pack() - was - came).abs() < 1e-6 * 12.0 * 3600.0 * 300.0, "{} against {came}", held.pack() - was);
}

#[test]
fn a_border_that_fills_as_demand_rises_settles_at_once() {
    // Two towns get their gas over a border that has some room to spare, and by another line. On a colder day the border is full.
    let pipes = [(0, 1, 40.0, 0.9), (1, 2, 60.0, 0.7), (1, 3, 90.0, 0.7), (3, 2, 20.0, 0.5), (2, 4, 30.0, 0.9)];
    let mut n = bounded(&pipes, &[200.0, 0.0, 0.0, -60.0, -140.0], &[(&[(1, 1.0)], 125.0)]);
    assert!((110.0..122.0).contains(&n.over(0, &n.flow)), "{:?}", n.flow);
    n.need = 1.8;
    for hour in 0..4 {
        // The first hour took 18 rounds when each of them guessed the border's push from the flows of the one before.
        let r = n.step(3600.0).unwrap();
        assert!(r.rounds <= 8 && r.imbalance < 1e-6, "hour {hour}: {r:?}");
        assert!((123.0..126.0).contains(&n.over(0, &n.flow)), "hour {hour}: {:?}", n.flow);
    }
}

#[test]
fn a_full_border_does_not_pump_gas_back_out_of_a_branch() {
    // A company has two lines over a border that is all but full: a trunk line, run 1, to a town that is short of gas, and a branch, run 2, to a
    // few homes at the end of it. Three days of cold fill the border, and the trunk line would take all of it.
    let pipes = [(6, 0, 200.0, 1.2), (0, 1, 60.0, 0.9), (2, 3, 3.0, 0.4), (4, 1, 120.0, 0.5), (5, 2, 150.0, 0.7)];
    let put = [0.0, -220.0, -80.0, -10.0, 20.0, 90.0, 200.0];
    for (need, step) in [(1.25, 3600.0), (1.5, 1800.0), (1.6, 1800.0)] {
        let mut n = bounded(&pipes, &put, &[(&PAIR, 212.1)]);
        assert!(n.flow[1] > 195.0 && n.flow[2] > 9.0, "{:?}", n.flow);
        n.need = need;
        for k in 0..(72.0 * 3600.0 / step) as usize {
            let was = n.pack();
            let r = n.step(step).unwrap_or_else(|why| panic!("step {k} at {need}: {why:?}"));
            assert!(r.rounds <= 40 && r.imbalance < 1e-6, "step {k} at {need}: {r:?}");
            // The branch's gas may stand still, but there is nothing at the border to push it back. The homes take gas down to 150 lb/in² and no
            // further, so only the border could draw the branch under that.
            assert!(n.flow[2] > -1e-3, "step {k} at {need}: {:?}", n.flow);
            assert!(n.pressure[3] > 150.0 * PSI, "step {k} at {need}: {}", n.pressure[3] / PSI);
            assert!(n.over(0, &n.flow) < 1.02 * 212.1, "step {k} at {need}: {:?}", n.flow);
            let came: f64 = put.iter().zip(&n.served).map(|(v, s)| v * s * if *v < 0.0 { need } else { 1.0 }).sum();
            assert!((n.pack() - was - came * step).abs() < 1e-6 * step * 310.0, "step {k} at {need}: {} against {}", n.pack() - was, came * step);
        }
    }
}

#[test]
fn a_pipe_that_goes_over_a_full_border_and_back_is_held_to_the_net() {
    // It crosses, serves a town and comes back with thirty times what the border has room for. The town's share is all that counts.
    let pipes = [(0, 1, 60.0, 0.9), (1, 2, 10.0, 0.9), (2, 3, 60.0, 0.9)];
    let put = [300.0, 0.0, -10.0, -290.0];
    let over: [(usize, f64); 2] = [(1, 1.0), (2, -1.0)];
    let (mut free, mut held) = (bounded(&pipes, &put, &[]), bounded(&pipes, &put, &[(&over, 10.1)]));
    for (a, b) in free.pressure.iter().zip(&held.pressure) {
        close(*a, *b, 1e-6);
    }
    for n in [&mut free, &mut held] {
        n.need = 1.3;
    }
    for k in 0..144 {
        free.step(1800.0).unwrap();
        let r = held.step(1800.0).unwrap();
        assert!(r.rounds <= 40 && r.imbalance < 1e-6, "step {k}: {r:?}");
        assert!(held.over(0, &held.flow) < 1.02 * 10.1, "step {k}: {:?}", held.flow);
        for i in 0..3 {
            close(held.flow[i], free.flow[i], 0.02);
        }
    }
}

#[test]
fn a_line_over_two_borders_answers_to_both() {
    // Runs 1 and 2 go over the first border, and run 1 over the second too, which has less room.
    let put = [300.0, 0.0, 0.0, -300.0];
    let n = bounded(&TWO_WAYS, &put, &[(&PAIR, 120.0), (&[(1, 1.0)], 60.0)]);
    assert!((59.0..61.0).contains(&n.over(1, &n.flow)), "{:?}", n.flow);
    let first = n.over(0, &n.flow);
    assert!(first < 121.5, "{first}");
    assert!(n.past().is_empty());
}

#[test]
fn a_border_that_makes_no_sense_is_refused() {
    let runs = || TWO_WAYS.iter().map(|&(a, b, miles, bore)| Run::pipe(&GAS, a, b, miles * MILE, bore, 1.0)).collect::<Vec<_>>();
    let ask = |runs_over: &[(usize, f64)], room: f64| {
        Net::bounded(GAS, runs(), vec![0.0; 4], vec![1.0, 0.0, 0.0, -1.0], vec![false; 4], vec![Border { runs: runs_over.to_vec(), room }]).err()
    };
    assert_eq!(ask(&PAIR, 1.0), None);
    let none: &[(usize, f64)] = &[];
    for (over, room) in
        [(none, 1.0), (&[(5, 1.0)][..], 1.0), (&[(1, 0.5)][..], 1.0), (&[(1, 1.0), (1, -1.0)][..], 1.0), (&PAIR[..], 0.0), (&PAIR[..], f64::NAN)]
    {
        assert!(ask(over, room).is_some_and(|why| why.contains("border 0")), "{over:?} with room for {room}");
    }
    // As the page sends them: the border from 0, the run from 1 with its sign, the room.
    let mut sheet = vec![GAS.zrt, GAS.rho, GAS.mu, GAS.rough];
    for column in 0..8 {
        sheet.extend(runs().iter().map(|r| [r.a as f64, r.b as f64, r.k, r.volume, r.bore, r.pipes, 0.0, 0.0][column]));
    }
    sheet.extend([0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1e3, 1e3, 1e3, 1e3, 0.0, 0.0, 0.0, 0.0]);
    let read = |tail: &[f64]| fpline_web_flow::read(4, 5, &[&sheet[..], tail].concat());
    assert!(read(&[]).unwrap().borders.is_empty());
    let two = read(&[0.0, 2.0, 7.0, 0.0, -3.0, 7.0, 1.0, 4.0, 9.0]).unwrap();
    assert_eq!(two.borders, [Border { runs: vec![(1, 1.0), (2, -1.0)], room: 7.0 }, Border { runs: vec![(3, 1.0)], room: 9.0 }]);
    for tail in [
        &[0.0, 2.0][..],
        &[1.0, 2.0, 7.0][..],
        &[-1.0, 2.0, 7.0][..],
        &[f64::NAN, 2.0, 7.0][..],
        &[0.0, 0.0, 7.0][..],
        &[0.0, 6.0, 7.0][..],
        &[0.0, 2.0, 7.0, 2.0, 1.0, 7.0][..],
    ] {
        assert!(read(tail).is_err(), "{tail:?}");
    }
}
