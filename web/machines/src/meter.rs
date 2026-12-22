//! A 12-inch turbine meter behind a ball valve, on a run of gas pipe.
//!
//! Turning the handwheel turns the ball through its worm gear. The gas in the run speeds up or slows down against the
//! friction of the pipe and the throat the ball leaves open. The rotor is a helical screw that the gas pushes round, and
//! everything after it is teeth: a two-start worm on the rotor's shaft, two spur pairs, a pair of change gears, and a
//! counter that turns once for every ten cubic metres.
//!
//! Published for an Elster SM-RI-X DN300 G4000: 24 blades, 1,175 blade pulses a second at 6,500 m3/h, and 10 m3 for each
//! turn of the index. Together they fix the rotor's lead and the reduction, 271.4 to 1. The tooth counts below make that
//! ratio to within two parts in a hundred thousand; the maker does not publish its own.

use fs_gas::control_volume::evaluate_isentropic_orifice_flow;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::{Board, Machine, Refused};

/// Worm starts and wheel, two spur pairs, and the change gears: driver, driven.
pub const TRAIN: [[f64; 2]; 4] = [[2.0, 40.0], [22.0, 64.0], [18.0, 62.0], [48.0, 65.0]];
/// Cubic metres for one turn of the rotor: 6,500 m3/h at 1,175 pulses a second from 24 blades.
pub const PER_TURN: f64 = 6_500.0 / 3_600.0 / (1_175.0 / 24.0);
pub const HUB: f64 = 0.114;
pub const BORE: f64 = 0.1525;
/// The valve: bore of the ball, radius of the ball, and turns of the handwheel for a quarter turn of the ball.
pub const BALL: [f64; 3] = [0.1525, 0.235, 15.0];

const PIPE: f64 = 0.1525;
const LENGTH: f64 = 14.0;
const GAS_R: f64 = 8.314_462_6 / 0.0174;
const TEMPERATURE: f64 = 288.15;
const Z: f64 = 0.885;
const GAMMA: f64 = 1.30;
/// Rotor inertia, kg m2 (estimate for a 305 mm aluminium rotor), and the steady drag of its bearings and train, N m.
const INERTIA: f64 = 0.009_5;
const BEARINGS: f64 = 0.004;
const STEP: f64 = 1.0e-3;

/// The radius at which half the gas passes outside and half inside.
fn mean_radius() -> f64 {
    (0.5 * (HUB * HUB + BORE * BORE)).sqrt()
}
fn annulus() -> f64 {
    PI * (BORE * BORE - HUB * HUB)
}
/// How far the gas travels while the rotor turns once.
pub fn lead() -> f64 {
    PER_TURN / annulus()
}

/// The share of the pipe's bore the ball leaves open at `angle` from fully open: the lens between the seat and the end
/// of the hole, summed over 96 strips.
pub fn throat(angle: f64) -> f64 {
    let [r, ball, _] = BALL;
    let (s, c) = angle.sin_cos();
    let n = 96;
    let area: f64 = (0..n)
        .map(|i| {
            let y = r * (2.0 * (f64::from(i) + 0.5) / f64::from(n) - 1.0);
            let half = (r * r - y * y).sqrt();
            // The rim of the hole stands on the ball's surface.
            let depth = (ball * ball - r * r).sqrt() * s;
            let open = half.min(half * c + depth) - (-half).max(-half * c + depth);
            open.max(0.0) * 2.0 * r / f64::from(n)
        })
        .sum();
    (area / (PI * r * r)).clamp(0.0, 1.0)
}

pub struct Meter {
    /// Controls: handwheel command (0 shut, 1 open), upstream and downstream pressure in bar.
    want: f64,
    upstream: f64,
    downstream: f64,
    /// Turns of the handwheel from shut.
    wheel: f64,
    /// Actual flow, m3/s at line conditions.
    flow: f64,
    rotor: f64,
    speed: f64,
    volume: f64,
    travel: f64,
    torque: [f64; 2],
    left: f64,
    board: Board,
}

const CONTROLS: [&str; 3] = ["open", "upstream", "downstream"];

impl Meter {
    pub fn new() -> Result<Self, Refused> {
        let mut m = Self {
            want: 1.0,
            upstream: 56.0,
            downstream: 55.7,
            wheel: BALL[2],
            flow: 1.2,
            rotor: 0.0,
            speed: 1.2 / PER_TURN * TAU,
            volume: 4_081_726.0,
            travel: 0.0,
            torque: [0.0; 2],
            left: 0.0,
            board: Board::default(),
        };
        for _ in 0..4_000 {
            m.tick(STEP)?;
        }
        m.report();
        Ok(m)
    }

    fn density(&self) -> f64 {
        self.upstream * 1.0e5 / (Z * GAS_R * TEMPERATURE)
    }

    fn tick(&mut self, dt: f64) -> Result<(), Refused> {
        // An operator turns the wheel a little under one turn a second, easing off at each end.
        let gap = self.want * BALL[2] - self.wheel;
        self.wheel += (gap * 2.5).clamp(-0.85, 0.85) * dt;
        let angle = FRAC_PI_2 * (1.0 - self.wheel / BALL[2]);
        let open = throat(angle);

        let rho = self.density();
        let area = PI * PIPE * PIPE;
        let v = self.flow / area;
        // Losses in velocity heads: 14 m of pipe, the meter body with its straightening vanes, and the ball. Gas has to
        // squeeze through the throat twice, at the front of the ball and at the back, and loses a sudden expansion each
        // time (Borda and Carnot, with the jet contracted to 0.62 of the gap).
        let reynolds = (rho * v.abs() * 2.0 * PIPE / 1.2e-5).max(4.0e3);
        let friction = 0.25
            / (4.5e-5 / (3.7 * 2.0 * PIPE) + 5.74 / reynolds.powf(0.9))
                .log10()
                .powi(2);
        let straight = friction * LENGTH / (2.0 * PIPE) + 1.9;
        let jet = 0.62 + 0.38 * open.powi(3);
        let ball = if open > 1.0e-3 {
            2.0 * (1.0 / (jet * open) - 1.0).powi(2)
        } else {
            f64::INFINITY
        };
        let drive = (self.upstream - self.downstream) * 1.0e5;
        if ball.is_finite() {
            // Implicit in the flow's square, so that a nearly shut valve cannot make the step ring.
            let mass = rho * LENGTH / area;
            let drag = 0.5 * rho * (straight + ball) / (area * area) * self.flow.abs();
            self.flow = (mass * self.flow + drive * dt) / (mass + drag * dt);
            // No gap passes more than a throat at the speed of sound would.
            let (up, down) = (self.upstream * 1.0e5, self.upstream * 0.2e5);
            let most = evaluate_isentropic_orifice_flow(
                up,
                TEMPERATURE,
                down,
                TEMPERATURE,
                open * area,
                0.62,
                GAS_R * Z,
                GAMMA,
            )
            .map_err(|e| format!("valve throat: {e:?}"))?;
            self.flow = self.flow.min(most.mass_flow_kg_s.abs() / rho);
        } else {
            self.flow *= (-dt / 0.02).exp();
        }

        // The rotor. The blades guide the gas, so it leaves turned to their angle and gives up that much swirl.
        let r = mean_radius();
        let axial = self.flow / annulus();
        let swirl = axial * TAU * r / lead();
        let push = rho * self.flow * r * (swirl - self.speed * r);
        // Against it: skin friction over both faces of 24 blades 45 mm deep, and the bearings.
        let along = axial.hypot(self.speed * r);
        let depth = 0.045 * along / axial.max(1.0e-6);
        let chord = depth.min(0.09);
        let skin = 0.074 / (rho * along * chord / 1.2e-5).max(1.0e4).powf(0.2);
        let wetted = 2.0 * 24.0 * chord * (BORE - HUB);
        let hold =
            0.5 * rho * along * along * skin * wetted * r * (self.speed * r / along.max(1.0e-6))
                + BEARINGS * (self.speed / 0.5).tanh();
        // Implicit in the speed: at line pressure the gas brings the rotor to speed in a hundredth of a second.
        let stiff = rho * self.flow * r * r;
        self.speed = (INERTIA * self.speed + (rho * self.flow * r * swirl - hold) * dt)
            / (INERTIA + stiff * dt);
        self.speed = self.speed.max(0.0);
        self.torque = [push, hold];
        self.rotor += self.speed * dt;
        self.volume += self.speed / TAU * PER_TURN * dt;
        self.travel += self.flow / area * dt;
        Ok(())
    }

    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        b.put("wheel", self.wheel * TAU);
        let ball = FRAC_PI_2 * (1.0 - self.wheel / BALL[2]);
        b.put("ball", ball);
        b.put("throat", throat(ball));
        b.put("flow", self.flow * 3_600.0);
        // Standard cubic feet a day, at 14.73 psia and 60 F.
        let standard = self.flow * (self.upstream / 1.015_598) * (288.706 / TEMPERATURE) / Z;
        b.put("mmcfd", standard * 35.314_667 * 86_400.0 / 1.0e6);
        b.put("rpm", self.speed * 60.0 / TAU);
        b.put("pulses", self.speed / TAU * 24.0);
        b.put("drive", self.torque[0]);
        b.put("drag", self.torque[1]);
        b.put("velocity", self.flow / (PI * PIPE * PIPE));
        b.put("travel", self.travel);
        b.put("rotor", self.rotor);
        // Each shaft turns against the one before it. The worm wheel's sense follows a right-hand worm.
        let mut angle = self.rotor;
        for (i, [driver, driven]) in TRAIN.iter().enumerate() {
            angle *= -driver / driven;
            b.put(["worm", "second", "third", "index"][i], angle);
        }
        b.put("volume", self.volume);
        // The counter: each wheel waits until the one before it shows 9, then is carried on with it.
        let mut carry = self.volume.rem_euclid(1.0);
        for k in 0..8 {
            let digit = (self.volume / 10_f64.powi(k)).floor().rem_euclid(10.0);
            let shown = digit + carry;
            b.put(format_args!("digit{k}"), shown);
            carry = (shown - 9.0).max(0.0);
        }
        self.board = b;
    }
}

impl Machine for Meter {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        match control {
            0 => self.want = value.clamp(0.0, 1.0),
            1 => self.upstream = value.clamp(10.0, 100.0),
            2 => self.downstream = value.clamp(5.0, 100.0),
            _ => {}
        }
        self.downstream = self.downstream.min(self.upstream);
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        self.left += dt.clamp(0.0, 0.25);
        while self.left >= STEP {
            self.tick(STEP)?;
            self.left -= STEP;
        }
        self.report();
        Ok(())
    }
    fn out(&self) -> &[f64] {
        self.board.values()
    }
}

/// Numbers the page needs to build the meter: the train's teeth, the rotor's lead, its hub and bore, and the valve.
pub fn layout() -> Vec<f64> {
    let mut out: Vec<f64> = TRAIN.iter().flatten().copied().collect();
    out.extend([lead(), HUB, BORE]);
    out.extend(BALL);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(m: &Meter, name: &str) -> f64 {
        let at = m
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        m.out()[at]
    }

    #[test]
    fn the_train_turns_the_index_once_for_ten_cubic_metres() {
        let ratio: f64 = TRAIN.iter().map(|[a, b]| b / a).product();
        assert!(
            (ratio * PER_TURN - 10.0).abs() < 10.0 * 3.0e-5,
            "{ratio} x {PER_TURN}"
        );
    }

    #[test]
    fn a_ball_valve_is_open_when_open_and_shut_when_shut() {
        assert!((throat(0.0) - 1.0).abs() < 1.0e-9);
        assert_eq!(throat(FRAC_PI_2), 0.0);
        let mut last = 1.0;
        for i in 1..=90 {
            let now = throat(f64::from(i) * PI / 180.0);
            assert!(now <= last + 1.0e-12, "the throat grew at {i} degrees");
            last = now;
        }
    }

    #[test]
    fn the_rotor_keeps_step_with_the_gas() {
        let m = Meter::new().unwrap();
        let ideal = read(&m, "flow") / 3_600.0 / PER_TURN * 60.0;
        let slip = 1.0 - read(&m, "rpm") / ideal;
        // Drag costs a gas meter's rotor something, and at line pressure very little.
        assert!(slip > 0.0 && slip < 0.02, "slip {slip}");
        assert!(
            (1_000.0..8_500.0).contains(&read(&m, "flow")),
            "{} m3/h",
            read(&m, "flow")
        );
        // At a steady speed the push and the drag balance.
        assert!((read(&m, "drive") - read(&m, "drag")).abs() < 0.02 * read(&m, "drag"));
    }

    #[test]
    fn shutting_the_valve_stops_the_meter_and_the_count() {
        let mut m = Meter::new().unwrap();
        m.set(0, 0.0);
        for _ in 0..240 {
            m.step(0.1).unwrap();
        }
        assert!(read(&m, "flow").abs() < 1.0, "{} m3/h", read(&m, "flow"));
        let before = read(&m, "volume");
        for _ in 0..600 {
            m.step(0.1).unwrap();
        }
        assert!(read(&m, "volume") - before < 0.5);
        assert!(read(&m, "rpm") < 1.0, "{} rpm", read(&m, "rpm"));
        m.set(0, 1.0);
        for _ in 0..240 {
            m.step(0.1).unwrap();
        }
        assert!(read(&m, "rpm") > 500.0);
    }

    #[test]
    fn the_counter_reads_the_volume() {
        let mut m = Meter::new().unwrap();
        for _ in 0..50 {
            m.step(0.2).unwrap();
            let volume = read(&m, "volume");
            // Reading the wheels the way a person does, each to the digit it has passed.
            let shown: f64 = (0..8)
                .map(|k| read(&m, &format!("digit{k}")).floor() * 10_f64.powi(k))
                .sum();
            assert_eq!(shown, volume.floor());
        }
    }
}
