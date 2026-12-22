//! A products terminal inland: a floating-roof tank that the pipeline fills in batches, and trucks that draw it down
//! through the rack.
//!
//! Nothing here is loose. Every litre that leaves the tank arrives in a truck, so the tank's roof goes down as the
//! trailers settle on their springs, and comes up again when a batch runs in through the gate valve. Slow things run on a
//! faster clock (the `haste` control), and only them: valves, trucks and springs keep real time.
//!
//! The rack's pumps start across the line when a hose is home and a preset asks for product: a squirrel-cage motor pulls
//! its shaft up against the pump's own load, and the load alone brings it to rest again.
//!
//! Sizes: tank 134 x 40 ft; 12 in rising-stem gate valve on the receipt line; MAC 9,500-gallon trailer in four
//! compartments behind a 6x4 day cab; three 150 hp, four-pole pumpsets.

use std::f64::consts::{PI, TAU};

use crate::{Board, Machine, Refused};

/// Tank: radius, shell height, lowest and highest roof; ladder's length, and its foot rail's height over the deck.
pub const TANK: [f64; 6] = [20.42, 12.19, 1.8, 11.1, 13.0, 0.45];
/// Receipt line: bore of its gate valve, seconds the motor takes to run the gate from shut to open, and the batch's
/// rate with the valve open, m3/s (8,000 barrels an hour).
pub const RECEIPT: [f64; 3] = [0.303, 14.0, 0.3533];
/// The scheduler takes a batch when the roof is down to the first height and stops it at the second, m.
const BATCH: [f64; 2] = [8.0, 9.4];
/// Gasoline, t/m3, and US gallons in a cubic metre.
const FUEL: f64 = 0.74;
const GALLONS: f64 = 264.172;
/// How full a trailer goes out: gasoline to this mark brings the whole truck to the legal 80,000 lb.
const FILL: f64 = 0.90;
/// Compartments, m3, front to back, and the middle of each behind the kingpin.
pub const COMPARTMENTS: [[f64; 2]; 4] = [[13.25, 1.35], [7.57, 5.25], [4.54, 7.55], [10.60, 10.45]];
/// Tractor: wheelbase, fifth wheel ahead of the tandem; trailer: kingpin to tandem.
pub const WHEELBASE: [f64; 3] = [4.52, 0.35, 11.0];
pub const TYRE: f64 = 0.472;
/// Trucks on the lane at once, metres of road between them, and the lane's two bends: length of the straight, radius.
pub const TRUCKS: usize = 2;
pub const LANE: [f64; 2] = [38.0, 15.0];

const G: f64 = 9.81;
const STEP: f64 = 1.0 / 240.0;

/// How the lane runs: straight through the rack along +x, with a quarter bend at each end. `s` is metres past the
/// middle of the rack; answers place and heading.
pub fn lane(s: f64) -> ([f64; 2], f64) {
    let [straight, r] = LANE;
    let half = 0.5 * straight;
    let bend = 0.5 * PI * r;
    let over = s.abs() - half;
    let way = s.signum();
    if over <= 0.0 {
        ([s, 0.0], 0.0)
    } else if over <= bend {
        let a = over / r;
        ([way * (half + r * a.sin()), r * (1.0 - a.cos())], way * a)
    } else {
        ([way * (half + r), r + over - bend], way * 0.5 * PI)
    }
}

/// A sprung body on the road: how far it has sunk, how far it has tipped nose-down, and their rates.
#[derive(Clone, Copy, Default)]
struct Sprung {
    sink: f64,
    nod: f64,
    sinking: f64,
    nodding: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Turn {
    Coming,
    Loading,
    Going,
}

struct Truck {
    /// The steer axle's place on the lane, and speed.
    along: f64,
    speed: f64,
    push: f64,
    /// Headings of tractor and trailer, and the tandem and trailer axles' places.
    tractor: f64,
    trailer: f64,
    drive: [f64; 2],
    tail: [f64; 2],
    steer: f64,
    wheels: f64,
    held: [f64; 4],
    flow: [f64; 4],
    turn: Turn,
    wait: f64,
    /// Hoses on, 0 to 4: the whole part is how many are coupled, and the rest how far the loader is with the next.
    hose: f64,
    front: Sprung,
    back: Sprung,
}

impl Truck {
    fn at(along: f64, turn: Turn, share: f64) -> Self {
        let (steer, heading) = lane(along);
        let [base, fifth, long] = WHEELBASE;
        let drive = [
            steer[0] - base * heading.cos(),
            steer[1] - base * heading.sin(),
        ];
        let pin = [
            drive[0] + fifth * heading.cos(),
            drive[1] + fifth * heading.sin(),
        ];
        let mut t = Self {
            along,
            speed: 0.0,
            push: 0.0,
            tractor: heading,
            trailer: heading,
            drive,
            tail: [pin[0] - long * heading.cos(), pin[1] - long * heading.sin()],
            steer: 0.0,
            wheels: 0.0,
            held: COMPARTMENTS.map(|[v, _]| v * FILL * share),
            flow: [0.0; 4],
            turn,
            wait: 0.0,
            hose: 0.0,
            front: Sprung::default(),
            back: Sprung::default(),
        };
        for _ in 0..1_200 {
            t.ride(STEP);
        }
        t
    }

    /// The bodies on their springs, joined at the fifth wheel.
    fn ride(&mut self, dt: f64) {
        let [base, fifth, long] = WHEELBASE;
        // Tractor: 7.7 t, its weight 1.55 m behind the steer axle. Trailer: 4.3 t empty.
        let (cab, cab_at) = (7_000.0, 1.75);
        let shell = 3_900.0;
        let mut weight = shell;
        let mut moment = shell * 6.2;
        for (held, [_, at]) in self.held.iter().zip(COMPARTMENTS) {
            weight += held * FUEL * 1_000.0;
            moment += held * FUEL * 1_000.0 * at;
        }
        let middle = moment / weight;
        // Springs and tyres in series, N/m: steer axle, drive tandem, trailer tandem.
        let rates = [3.7e5, 1.05e6, 1.10e6];
        let damp = [1.6e4, 5.5e4, 5.5e4];
        let (f, b) = (self.front, self.back);
        // Sink at a point `x` behind the front of each body.
        let steer = [f.sink - (cab_at) * -f.nod, f.sinking - cab_at * -f.nodding];
        let drive = [
            f.sink - f.nod * (base - cab_at),
            f.sinking - f.nodding * (base - cab_at),
        ];
        let fifth_at = base - fifth - cab_at;
        let plate = [f.sink - f.nod * fifth_at, f.sinking - f.nodding * fifth_at];
        let pin = [b.sink + b.nod * middle, b.sinking + b.nodding * middle];
        let rear = [
            b.sink - b.nod * (long - middle),
            b.sinking - b.nodding * (long - middle),
        ];
        let up = |s: [f64; 2], k: usize| rates[k] * s[0] + damp[k] * s[1];
        let (fs, fd, fr) = (up(steer, 0), up(drive, 1), up(rear, 2));
        let join = 1.4e7 * (pin[0] - plate[0]) + 1.5e5 * (pin[1] - plate[1]);
        // Braking and pulling act at the road and are answered at the centre of mass, 1.2 and 1.9 m up. The trailer's
        // share reaches it through the fifth wheel.
        let inertia = [cab * 2.1 * 2.1, weight * 3.4 * 3.4];
        let dip = -self.push * cab * 1.2;
        let lean = -self.push * weight * 0.75;
        let front = Sprung {
            sink: 0.0,
            nod: 0.0,
            sinking: (cab * G + join - fs - fd) / cab,
            nodding: (dip - fs * cab_at + fd * (base - cab_at) - join * fifth_at) / inertia[0],
        };
        let back = Sprung {
            sink: 0.0,
            nod: 0.0,
            sinking: (weight * G - join - fr) / weight,
            nodding: (lean - join * middle + fr * (long - middle)) / inertia[1],
        };
        for (body, rate) in [(&mut self.front, front), (&mut self.back, back)] {
            body.sinking += rate.sinking * dt;
            body.nodding += rate.nodding * dt;
            body.sink += body.sinking * dt;
            body.nod += body.nodding * dt;
        }
    }

    /// Steers the front axle along the lane; the tandem and the trailer follow it as they must, rolling and never
    /// slipping sideways.
    fn roll(&mut self, dt: f64) {
        let [base, fifth, long] = WHEELBASE;
        self.speed = (self.speed + self.push * dt).max(0.0);
        let ds = self.speed * dt;
        self.along += ds;
        self.wheels += ds / TYRE;
        let (front, heading) = lane(self.along);
        self.steer = heading - self.tractor;
        self.tractor += ds / base * self.steer.sin();
        self.drive = [
            front[0] - base * self.tractor.cos(),
            front[1] - base * self.tractor.sin(),
        ];
        let pin = [
            self.drive[0] + fifth * self.tractor.cos(),
            self.drive[1] + fifth * self.tractor.sin(),
        ];
        // The pin's own heading is the tractor's, swung a little by the pin standing ahead of the tandem.
        let swing = self.steer.sin() * fifth / base;
        self.trailer += ds * self.steer.cos() / long * (self.tractor + swing - self.trailer).sin();
        self.tail = [
            pin[0] - long * self.trailer.cos(),
            pin[1] - long * self.trailer.sin(),
        ];
    }
}

/// Pumpsets that feed the rack. One carries it; the next takes over with each truck, so that they wear alike.
pub const PUMPS: usize = 3;
/// Speed of the motor's field, four poles on 60 Hz, rad/s.
const FIELD: f64 = 60.0 * PI;
/// Most torque the motor pulls, N m: 2.2 times what 150 hp takes at full load.
const BREAKDOWN: f64 = 1_320.0;
/// Speed, rad/s, flow, gal/min, and shaft torque, N m, that the pump is built for.
const DUTY: [f64; 3] = [186.4, 2_400.0, 560.0];
/// Rotor, coupling and impeller, kg m2.
const SPINNING: f64 = 3.8;
/// Drag of the shaft's seal and bearings, N m, the same at any speed: it is what stops the shaft at last.
const RUBBING: f64 = 5.0;
/// A pumpset's shaft: its speed, rad/s, and how far round it stands.
#[derive(Clone, Copy, Default)]
struct Shaft {
    speed: f64,
    turned: f64,
}
impl Shaft {
    /// Torque of the motor by Kloss's rule. The bars are deep, so the slip it pulls hardest at is greater at a standing
    /// start, when the current crowds to their tops.
    fn pull(self) -> f64 {
        let slip = (1.0 - self.speed / FIELD).max(1.0e-6);
        let best = 0.05 + 0.25 * slip;
        2.0 * BREAKDOWN / (slip / best + best / slip)
    }
    /// Torque the pump takes at a flow in gal/min: it goes as the speed squared, two fifths of it even with nothing moving.
    fn load(self, gpm: f64) -> f64 {
        let share = self.speed / DUTY[0];
        let through = (gpm / DUTY[1] / share.max(0.05)).min(1.2);
        DUTY[2] * share * share * (0.42 + 0.58 * through) + RUBBING
    }
    fn turn(&mut self, live: bool, gpm: f64, dt: f64) {
        let pull = if live { self.pull() } else { 0.0 };
        self.speed = (self.speed + (pull - self.load(gpm)) / SPINNING * dt).max(0.0);
        self.turned = (self.turned + self.speed * dt) % TAU;
    }
}

pub struct Terminal {
    roof: f64,
    /// True from the scheduler opening the receipt valve until the batch is in.
    taking: bool,
    /// How far the gate has risen, 0 shut to 1 open, and the flow past it, m3/s.
    gate: f64,
    batch: f64,
    time: f64,
    haste: f64,
    trucks: Vec<Truck>,
    pumps: [Shaft; PUMPS],
    /// Trucks that have come to the rack, which says whose turn it is to pump.
    served: usize,
    sold: f64,
    /// Taken in from the pipeline, m3.
    received: f64,
    left: f64,
    board: Board,
}

const CONTROLS: [&str; 1] = ["haste"];
/// The steer axle stands here on the lane when the trailer's middle is under the rack.
const STOP: f64 = 9.2;
/// Where a truck leaves the scene and the next one comes in.
const END: f64 = 138.0;
/// Seconds the loader takes over each hose: step up to it, pull it off its rest, swing it across and push it home.
const COUPLE: f64 = 5.5;

impl Terminal {
    pub fn new() -> Result<Self, Refused> {
        let mut t = Self {
            roof: BATCH[0] + 0.4,
            taking: true,
            gate: 0.0,
            batch: 0.0,
            time: 0.0,
            haste: 60.0,
            trucks: vec![
                Truck::at(STOP, Turn::Loading, 0.15),
                Truck::at(STOP - 62.0, Turn::Coming, 0.0),
            ],
            pumps: [Shaft::default(); PUMPS],
            served: 0,
            sold: 0.0,
            received: 0.0,
            left: 0.0,
            board: Board::default(),
        };
        t.report();
        Ok(t)
    }

    fn tick(&mut self, dt: f64) {
        self.time += dt;
        let area = PI * TANK[0] * TANK[0];
        let mut drawn = 0.0;
        // Whether a hose is home for a preset to draw through, and what all of them draw, gal/min.
        let (mut asked, mut rate) = (false, 0.0);
        let proved = self.pumps[self.served % PUMPS].speed > 0.9 * FIELD;

        for i in 0..self.trucks.len() {
            let ahead = (0..self.trucks.len())
                .filter(|k| *k != i)
                .map(|k| self.trucks[k].along)
                .filter(|a| *a > self.trucks[i].along)
                .fold(f64::MAX, f64::min);
            let t = &mut self.trucks[i];
            t.wait += dt;
            // The driver: walking pace on the lane, braking to stop at the mark or behind the truck ahead.
            let stop = match t.turn {
                Turn::Coming | Turn::Loading => STOP.min(ahead - 23.0),
                Turn::Going => f64::MAX,
            };
            let gap = (stop - t.along).max(0.0);
            let cruise: f64 = if t.along < -20.0 || t.along > 30.0 {
                5.0
            } else {
                3.0
            };
            let ask = cruise.min((2.0 * 0.55 * gap).sqrt());
            let push = ((ask - t.speed) / 0.5).clamp(-1.4, 0.7);
            t.push += (push - t.push) * (dt / 0.25).min(1.0);
            if t.turn == Turn::Loading || (gap < 0.03 && t.speed < 0.05) {
                t.speed = 0.0;
                t.push -= t.push * (dt / 0.15).min(1.0);
            }
            t.roll(dt);
            match t.turn {
                Turn::Coming => {
                    if t.along > STOP - 0.06 && t.speed < 0.05 {
                        t.turn = Turn::Loading;
                        t.wait = 0.0;
                        self.served += 1;
                    }
                }
                Turn::Loading => {
                    let full = t
                        .held
                        .iter()
                        .zip(COMPARTMENTS)
                        .all(|(h, [v, _])| *h >= v * FILL - 1.0e-6);
                    // One hose after another once the truck is grounded; off again when the last preset has shut.
                    let way = if !full && t.wait > 2.5 { 1.0 } else { -1.0 };
                    t.hose = (t.hose + way * dt / COUPLE).clamp(0.0, 4.0);
                    if !full {
                        for (k, [volume, _]) in COMPARTMENTS.iter().enumerate() {
                            // Two arms at a time. Each preset opens slowly to keep static down, runs at 600 gallons a
                            // minute, and throttles for the last 150.
                            // A preset opens only on a hose that is home, once the pump is up to speed.
                            let turn = proved
                                && t.hose >= k as f64 + 0.98
                                && (k < 2
                                    || t.held[k - 2] >= COMPARTMENTS[k - 2][0] * FILL - 1.0e-6);
                            let gone = t.held[k] * GALLONS;
                            let to_go = (volume * FILL - t.held[k]) * GALLONS;
                            let gpm = if !turn || to_go <= 0.0 {
                                0.0
                            } else if gone < 100.0 || to_go < 150.0 {
                                150.0
                            } else {
                                600.0
                            };
                            t.flow[k] += (gpm - t.flow[k]) * (dt / 0.4).min(1.0);
                            let add = (t.flow[k] / GALLONS / 60.0 * self.haste * dt)
                                .min((volume * FILL - t.held[k]).max(0.0));
                            t.held[k] += add;
                            drawn += add;
                            self.sold += add;
                        }
                        asked |= t.hose >= 0.98;
                        rate += t.flow.iter().sum::<f64>();
                    } else {
                        t.flow = [0.0; 4];
                    }
                    if full && t.hose <= 0.0 {
                        t.turn = Turn::Going;
                    }
                }
                Turn::Going => {
                    if t.along > END {
                        *t = Truck::at(-END, Turn::Coming, 0.0);
                    }
                }
            }
            t.ride(dt);
        }
        let lead = self.served % PUMPS;
        for (i, shaft) in self.pumps.iter_mut().enumerate() {
            let on = asked && i == lead;
            shaft.turn(on, if on { rate } else { 0.0 }, dt);
        }

        // The motor runs the gate at one speed. A gate cut by a round bore clears it slowly at first and then fast, and the
        // line's own pumps hold the rate once the port is a quarter open.
        if self.roof < BATCH[0] {
            self.taking = true;
        } else if self.roof > BATCH[1] {
            self.taking = false;
        }
        let way = if self.taking { 1.0 } else { -1.0 };
        self.gate = (self.gate + way * dt / RECEIPT[1]).clamp(0.0, 1.0);
        let ask = RECEIPT[2] * (port(self.gate) / 0.25).min(1.0);
        self.batch += (ask - self.batch) * (dt / 0.8).min(1.0);
        if self.gate <= 0.0 {
            self.batch = 0.0;
        }
        let received = self.batch * self.haste * dt;
        self.received += received;
        self.roof += (received - drawn) / area;
    }

    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        b.put("time", self.time);
        b.put("roof", self.roof);
        // The ladder hangs from the platform at the shell's top; its foot rolls on rails across the roof.
        let [_, shell, _, _, ladder, rail] = TANK;
        let drop = shell + 0.9 - self.roof - rail;
        b.put("ladder", (drop / ladder).clamp(-1.0, 1.0).asin());
        b.put("tank", PI * TANK[0] * TANK[0] * self.roof * 6.289_81);
        b.put("gate", self.gate);
        b.put("batch", self.batch * 3_600.0 * 6.289_81);
        b.put("received", self.received * 6.289_81);
        b.put("sold", self.sold * GALLONS);
        for (i, shaft) in self.pumps.iter().enumerate() {
            b.put(format_args!("pump{}.angle", i + 1), shaft.turned);
            b.put(format_args!("pump{}.rpm", i + 1), shaft.speed * 30.0 / PI);
        }
        for (i, t) in self.trucks.iter().enumerate() {
            let name = |part: &str| format!("t{}.{part}", i + 1);
            b.put(&name("along"), t.along);
            b.put(&name("speed"), t.speed);
            b.put(&name("x"), t.drive[0]);
            b.put(&name("z"), t.drive[1]);
            b.put(&name("tractor"), t.tractor);
            b.put(&name("tailx"), t.tail[0]);
            b.put(&name("tailz"), t.tail[1]);
            b.put(&name("trailer"), t.trailer);
            b.put(&name("steer"), t.steer);
            b.put(&name("wheels"), t.wheels);
            b.put(&name("sink"), t.front.sink);
            b.put(&name("nod"), t.front.nod);
            b.put(&name("trailersink"), t.back.sink);
            b.put(&name("trailernod"), t.back.nod);
            b.put(&name("hose"), t.hose);
            b.put(&name("gallons"), t.held.iter().sum::<f64>() * GALLONS);
            b.put(&name("flow"), t.flow.iter().sum::<f64>());
        }
        self.board = b;
    }
}
/// Share of a gate valve's round bore that is clear when the round gate has risen `lift` of the bore: the bore less the
/// lens where two equal circles still overlap.
pub fn port(lift: f64) -> f64 {
    let d = lift.clamp(0.0, 1.0);
    1.0 - (2.0 / PI) * (d.acos() - d * (1.0 - d * d).sqrt())
}

impl Machine for Terminal {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        if control == 0 {
            self.haste = value.clamp(1.0, 240.0);
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        self.left += dt.clamp(0.0, 0.25);
        while self.left >= STEP {
            self.tick(STEP);
            self.left -= STEP;
        }
        self.report();
        Ok(())
    }
    fn out(&self) -> &[f64] {
        self.board.values()
    }
}

/// Tank, receipt line, tractor and trailer, tyre, then the lane, in the order the page's plan lists them.
pub fn layout() -> Vec<f64> {
    let mut out = Vec::new();
    out.extend(TANK);
    out.extend(RECEIPT);
    out.extend(WHEELBASE);
    out.push(TYRE);
    out.extend(LANE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(t: &Terminal, name: &str) -> f64 {
        let at = t
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        t.out()[at]
    }

    #[test]
    fn the_gate_clears_the_bore_as_two_circles_part() {
        assert!(port(0.0).abs() < 1.0e-12 && (port(1.0) - 1.0).abs() < 1.0e-12);
        // Two unit circles whose centres are one radius apart share (2 pi / 3 - sqrt(3) / 2) of area.
        let lens = 2.0 * PI / 3.0 - 0.5 * 3.0_f64.sqrt();
        assert!(
            (port(0.5) - (1.0 - lens / PI)).abs() < 1.0e-12,
            "{}",
            port(0.5)
        );
    }

    #[test]
    fn a_loaded_trailer_sits_on_its_springs_as_its_weight_says() {
        let [empty, full] = [0.0, 1.0].map(|share| Truck::at(0.0, Turn::Loading, share));
        // At rest the springs carry exactly the weight.
        let weight: f64 = full.held.iter().sum::<f64>() * FUEL * 1_000.0 + 3_900.0 + 7_000.0;
        let [base, _, long] = WHEELBASE;
        let middle = {
            let moment: f64 = full
                .held
                .iter()
                .zip(COMPARTMENTS)
                .map(|(h, [_, at])| h * FUEL * 1_000.0 * at)
                .sum::<f64>()
                + 3_900.0 * 6.2;
            moment / (weight - 7_000.0)
        };
        let steer = 3.7e5 * (full.front.sink + full.front.nod * 1.75);
        let drive = 1.05e6 * (full.front.sink - full.front.nod * (base - 1.75));
        let rear = 1.10e6 * (full.back.sink - full.back.nod * (long - middle));
        assert!(
            ((steer + drive + rear) / (weight * G) - 1.0).abs() < 0.01,
            "{steer} + {drive} + {rear} N"
        );
        // What the springs carry is within the legal loads: 12,000 lb on the steer axle and 34,000 on each tandem.
        assert!(
            steer / G < 5_440.0 && drive / G < 15_420.0 && rear / G < 15_420.0,
            "{} {} {} kg",
            steer / G,
            drive / G,
            rear / G
        );
        assert!(full.back.sink > empty.back.sink + 0.02 && full.back.sink < 0.3);
    }

    #[test]
    fn the_trailer_cuts_inside_the_bend_and_straightens_after_it() {
        let mut t = Truck::at(-60.0, Turn::Going, 0.0);
        t.speed = 3.0;
        let mut most = 0.0_f64;
        while t.along < 0.0 {
            t.roll(STEP);
            most = most.max((t.tractor - t.trailer).abs());
        }
        while t.along < 18.0 {
            t.roll(STEP);
        }
        assert!((0.3..1.2).contains(&most), "folded {most} rad");
        assert!(
            (t.tractor - t.trailer).abs() < 0.12,
            "still folded {} rad",
            t.tractor - t.trailer
        );
        assert!(t.tail[1].abs() < 0.8, "tail {} m off the lane", t.tail[1]);
    }

    #[test]
    fn a_pumpset_starts_runs_and_coasts_as_its_motor_and_pump_would() {
        let mut shaft = Shaft::default();
        // Locked, a design B motor pulls a little over its full-load torque, which is 600 N m.
        assert!((600.0..900.0).contains(&shaft.pull()));
        let mut starting = 0.0;
        while shaft.speed < 0.98 * FIELD {
            shaft.turn(true, 0.0, STEP);
            starting += STEP;
            assert!(starting < 5.0, "stuck at {} rad/s", shaft.speed);
        }
        assert!(starting > 0.4, "up to speed in {starting} s");
        for _ in 0..2_400 {
            shaft.turn(true, 1_200.0, STEP);
        }
        let rpm = shaft.speed * 30.0 / PI;
        assert!((1_770.0..1_795.0).contains(&rpm), "{rpm} rev/min");
        let power = shaft.load(1_200.0) * shaft.speed;
        assert!((60.0e3..90.0e3).contains(&power), "{power} W");
        let mut coasting = 0.0;
        while shaft.speed > 0.0 {
            shaft.turn(false, 0.0, STEP);
            coasting += STEP;
            assert!(coasting < 90.0, "still at {} rad/s", shaft.speed);
        }
        assert!(coasting > 5.0, "stopped dead in {coasting} s");
    }

    #[test]
    fn the_pumps_take_turns_and_run_only_for_a_truck() {
        let mut t = Terminal::new().unwrap();
        let mut ran = [false; PUMPS];
        for _ in 0..12_000 {
            t.step(1.0 / 60.0).unwrap();
            let flow = read(&t, "t1.flow") + read(&t, "t2.flow");
            let up: Vec<usize> = (0..PUMPS)
                .filter(|i| read(&t, &format!("pump{}.rpm", i + 1)) > 1_700.0)
                .collect();
            if flow > 400.0 {
                assert_eq!(up.len(), 1, "{flow} gal/min with pumps {up:?} up");
                ran[up[0]] = true;
            }
        }
        assert!(ran.iter().filter(|r| **r).count() >= 2, "ran: {ran:?}");
    }

    #[test]
    fn a_day_at_the_terminal() {
        let mut t = Terminal::new().unwrap();
        let (mut low, mut high, mut trucks, mut last) = (f64::MAX, 0.0_f64, 0, 0.0);
        let (mut opened, mut shut) = (false, false);
        for _ in 0..9_000 {
            t.step(0.1).unwrap();
            let roof = read(&t, "roof");
            low = low.min(roof);
            high = high.max(roof);
            opened |= t.gate >= 1.0;
            shut |= opened && t.gate <= 0.0;
            let gallons = read(&t, "t1.gallons");
            if last > 8_000.0 && gallons < 100.0 {
                trucks += 1;
            }
            last = gallons;
            assert!((TANK[2]..=TANK[3]).contains(&read(&t, "roof")));
            assert!(t.trucks.iter().all(|t| t.back.sink.abs() < 0.4));
        }
        assert!(
            opened && shut,
            "the receipt valve never ran its whole travel"
        );
        assert!(
            high > BATCH[1] - 0.01 && low < BATCH[0] + 0.45,
            "roof from {low} to {high} m"
        );
        // Every cubic metre that came in is in the tank or was sold.
        let start = PI * TANK[0] * TANK[0] * (BATCH[0] + 0.4);
        let end = PI * TANK[0] * TANK[0] * t.roof + t.sold - t.received;
        assert!((end - start).abs() < 1.0e-3, "{start} m3 became {end}");
        assert!(trucks >= 1, "no truck was filled and sent off");
    }
}
