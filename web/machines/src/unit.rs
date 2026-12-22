//! A gas compressor unit: an inline eight-cylinder gas engine turning a four-throw balanced-opposed compressor.
//!
//! Sizes follow the published data of a Caterpillar G3608 A4 (bore and stroke 300 mm, rod 600 mm, 1,000 rpm, 1,864 kW)
//! and an Ariel JGC/4 frame (stroke 165.1 mm, rod 431.8 mm, piston rod 63.5 mm) with 314 mm cylinders. What the makers
//! do not publish (valve timing, reciprocating masses, clearances, plate springs) is an engineering estimate, marked
//! below.
//!
//! Every chamber is a gas control volume. Gas crosses each valve by fs-gas's compressible orifice law, the charge burns
//! by its Wiebe card and loses heat by its Woschni card, and the pressures turn the shaft against the inertia of the
//! moving parts. The compressor's valves have no actuator: each plate is a sprung mass that the gas pushes open.

use fs_gas::control_volume::{
    ClosureAuthority, VolumeTrajectoryInput, WallHeatCard, WiebeCombustionCard,
    evaluate_isentropic_orifice_flow,
};
use fs_kinematics::joints::CamProfileLaw;
use fs_mbd::otto::{OttoTopologyParams, step_otto_topology};
use std::f64::consts::{PI, TAU};

use crate::gear::driven;
use crate::{Machine, Refused};

const RAD: f64 = PI / 180.0;
const ATM: f64 = 101_325.0;

/// The engine.
mod engine {
    use super::{PI, RAD};
    pub const CYLINDERS: usize = 8;
    pub const BORE: f64 = 0.300;
    pub const STROKE: f64 = 0.300;
    pub const ROD: f64 = 0.600;
    pub const COMPRESSION: f64 = 9.2;
    /// Shaft angle at which each cylinder reaches its firing top dead centre: order 1-6-2-5-8-3-7-4, 90 degrees apart.
    pub const FIRES: [f64; CYLINDERS] = [
        0.0,
        180.0 * RAD,
        450.0 * RAD,
        630.0 * RAD,
        270.0 * RAD,
        90.0 * RAD,
        540.0 * RAD,
        360.0 * RAD,
    ];
    /// Piston, pin and a third of the rod (estimate for a 300 mm steel-crowned piston).
    pub const MOVING: f64 = 62.0;
    /// Flywheel, crankshaft and damper (estimate).
    pub const INERTIA: f64 = 110.0;
    /// Friction and pumping of the engine's own pumps, as mean effective pressure.
    pub const FMEP: f64 = 1.1e5;
    /// Heat released per cylinder per cycle at full fuel.
    pub const HEAT: f64 = 78_000.0;
    pub const R: f64 = 288.0;
    pub const GAMMA: f64 = 1.32;
    /// Valve events, measured from firing top dead centre: opening, closing (estimates; the maker publishes none).
    pub const EXHAUST: [f64; 2] = [130.0 * RAD, 380.0 * RAD];
    pub const INLET: [f64; 2] = [340.0 * RAD, 570.0 * RAD];
    pub const LIFT: f64 = 0.018;
    /// Two valves of 95 mm seat each, inlet and exhaust alike.
    pub const CURTAIN: f64 = 2.0 * PI * 0.095;
}

/// The compressor.
mod frame {
    use super::{PI, RAD};
    pub const THROWS: usize = 4;
    pub const BORE: f64 = 0.3143;
    pub const STROKE: f64 = 0.1651;
    pub const ROD: f64 = 0.4318;
    pub const PISTON_ROD: f64 = 0.0635;
    /// Fixed clearance at each end, as a share of the swept volume (estimate).
    pub const CLEARANCE: f64 = 0.20;
    /// Crank throws around the shaft, and which way each cylinder points from straight up.
    pub const THROW: [f64; THROWS] = [0.0, 180.0 * RAD, 90.0 * RAD, 270.0 * RAD];
    pub const POINTS: [f64; THROWS] = [90.0 * RAD, -90.0 * RAD, 90.0 * RAD, -90.0 * RAD];
    /// Piston, piston rod, crosshead and a third of the connecting rod (estimate).
    pub const MOVING: f64 = 118.0;
    /// Crankshaft and coupling (estimate).
    pub const INERTIA: f64 = 26.0;
    pub const FRICTION: f64 = 420.0;
    /// Pipeline gas: 16.9 g/mol at a compressibility of 0.90.
    pub const R: f64 = 443.0;
    pub const GAMMA: f64 = 1.28;
    /// Two plate valves per duty per end. Three rings, both edges of each open: 2 x 2 x 2 pi (35 + 55 + 75 mm).
    pub const EDGE: f64 = 4.0 * 2.0 * PI * 0.165;
    pub const LIFT: f64 = 0.0025;
    pub const PLATE: f64 = 0.55;
    pub const FACE: f64 = 0.020;
    pub const SPRING: f64 = 90_000.0;
    pub const PRELOAD: f64 = 95.0;
    /// One pulsation bottle serves the two cylinders on its side: 0.76 m by 3.0 m.
    pub const BOTTLE: f64 = 1.25;
}

/// Teeth in the timing train: crankshaft, cluster gear, cluster pinion, idler, camshaft. 66/44 x 64/48 = 2.
pub const TRAIN: [f64; 5] = [44.0, 66.0, 48.0, 56.0, 64.0];
/// Bearings from each gear to the one it drives, radians from +x. They fold the train up the side of the block.
pub const TRAIN_BEARINGS: [f64; 3] = [1.4405, -0.2080, 1.3940];
/// Belt drive from the engine to the cooler fan.
const FAN_RATIO: f64 = 3.8;
/// Coupling between the two shafts: a disc pack's stiffness and damping (estimates).
const COUPLING: [f64; 2] = [5.0e6, 900.0];
const STEP: f64 = 8.0e-5;

/// Gas in one chamber.
#[derive(Clone, Copy)]
struct Gas {
    mass: f64,
    temperature: f64,
    volume: f64,
}
impl Gas {
    fn at(pressure: f64, temperature: f64, volume: f64, r: f64) -> Self {
        Self {
            mass: pressure * volume / (r * temperature),
            temperature,
            volume,
        }
    }
    fn pressure(&self, r: f64) -> f64 {
        self.mass * r * self.temperature / self.volume
    }
    /// Moves the walls. Work leaves as the gas expands, with no heat crossing.
    fn squeeze(&mut self, volume: f64, gamma: f64) {
        self.temperature *= (self.volume / volume).powf(gamma - 1.0);
        self.volume = volume;
    }
    /// Adds mass at a temperature, and heat, at constant volume.
    fn add(&mut self, mass: f64, from: f64, heat: f64, r: f64, gamma: f64) {
        let cv = r / (gamma - 1.0);
        let energy = self.mass * cv * self.temperature + mass * gamma * cv * from + heat;
        self.mass += mass;
        self.temperature = energy / (self.mass * cv);
    }
}

/// Mass through an opening in one step, positive from `a` to `b`, never more than would level the two pressures.
fn through(
    a: [f64; 2],
    b: [f64; 2],
    area: f64,
    r: f64,
    gamma: f64,
    small: &Gas,
    dt: f64,
) -> Result<f64, Refused> {
    if area <= 0.0 {
        return Ok(0.0);
    }
    let flow = evaluate_isentropic_orifice_flow(a[0], a[1], b[0], b[1], area, 0.72, r, gamma)
        .map_err(|e| format!("valve flow: {e:?}"))?;
    let level = 0.5 * (a[0] - b[0]).abs() * small.volume / (gamma * r * small.temperature);
    Ok((flow.mass_flow_kg_s * dt).clamp(-level, level))
}

/// Travel from top dead centre and its first two derivatives by crank angle.
fn slide(angle: f64, stroke: f64, rod: f64) -> [f64; 3] {
    let r = 0.5 * stroke;
    let (s, c) = angle.sin_cos();
    let q = (rod * rod - r * r * s * s).sqrt();
    let first = r * s + r * r * s * c / q;
    let second = r * c + r * r * (c * c - s * s) / q + r.powi(4) * s * s * c * c / q.powi(3);
    [r * (1.0 - c) + rod - q, first, second]
}

/// Lift of a cam-driven valve at crank angle `at` for an event between `open` and `close`, both from firing.
fn lift(at: f64, [open, close]: [f64; 2]) -> Result<f64, Refused> {
    let into = (at - open).rem_euclid(2.0 * TAU);
    let span = close - open;
    if into >= span {
        return Ok(0.0);
    }
    // The cam turns at half speed; the lobe rises over the first half of its span and falls over the second.
    let rise = 0.25 * span;
    let law = CamProfileLaw::Polynomial345 {
        lift_m: engine::LIFT,
        rise_angle_rad: rise,
    };
    let cam = 0.5 * into;
    let up = if cam <= rise { cam } else { 2.0 * rise - cam };
    law.evaluate(up)
        .map(|k| k.lift_m)
        .map_err(|e| format!("cam: {e:?}"))
}

/// Angles of the cluster gear, the idler and the camshaft when the crankshaft stands at `angle`.
fn train(angle: f64) -> [f64; 3] {
    let cluster = driven(TRAIN[0], angle, TRAIN_BEARINGS[0], TRAIN[1]);
    let idler = driven(TRAIN[2], cluster, TRAIN_BEARINGS[1], TRAIN[3]);
    [
        cluster,
        idler,
        driven(TRAIN[3], idler, TRAIN_BEARINGS[2], TRAIN[4]),
    ]
}

/// What the model shop needs to cut parts that fit this mechanism: teeth in the train (5), bearings between its gears
/// (3), its angles with the crankshaft at zero (3), the firing angles (8), the exhaust and inlet events (4), the valve
/// lift, the compressor's throws (4) and the way each of its cylinders points (4).
pub fn layout() -> Vec<f64> {
    let mut out = Vec::new();
    out.extend(TRAIN);
    out.extend(TRAIN_BEARINGS);
    out.extend(train(0.0));
    out.extend(engine::FIRES);
    out.extend(engine::EXHAUST);
    out.extend(engine::INLET);
    out.push(engine::LIFT);
    out.extend(frame::THROW);
    out.extend(frame::POINTS);
    out
}

/// The outline of the cam that gives [`lift`] through a roller lifter and a rocker: `a` is 0 for the exhaust lobe or 1
/// for the inlet, base-circle radius, roller radius and rocker ratio. The points are the envelope of the roller as the
/// cam turns under it, with angle zero on the +x axis at the start of the event.
pub fn cam_outline(a: &[f64]) -> Result<Vec<f64>, Refused> {
    let [which, base, roller, ratio] = *a else {
        return Err("a cam takes its lobe, base radius, roller radius and rocker ratio".into());
    };
    let event = if which == 0.0 {
        engine::EXHAUST
    } else {
        engine::INLET
    };
    let at = |turn: f64| lift(event[0] + 2.0 * turn, event).map(|l| base + roller + l / ratio);
    let mut out = Vec::new();
    let n = 240;
    for i in 0..n {
        let turn = TAU * f64::from(i) / f64::from(n);
        let radius = at(turn)?;
        let slope = (at(turn + 1e-4)? - at(turn - 1e-4)?) / 2e-4;
        // The roller's centre runs along the pitch curve; the cam's surface lies one roller radius inside its normal.
        let (s, c) = turn.sin_cos();
        let along = [slope * c - radius * s, slope * s + radius * c];
        let size = along[0].hypot(along[1]);
        out.extend([
            radius * c - roller * along[1] / size,
            radius * s + roller * along[0] / size,
        ]);
    }
    Ok(out)
}

struct Plate {
    lift: f64,
    speed: f64,
}
impl Plate {
    /// The gas pushes the plate off its seat against the springs, and it stops on the guard.
    fn push(&mut self, pressure: f64, dt: f64) {
        let force = pressure * frame::FACE - frame::SPRING * self.lift - frame::PRELOAD;
        self.speed += (force / frame::PLATE - 60.0 * self.speed) * dt;
        self.lift += self.speed * dt;
        if self.lift <= 0.0 {
            self.lift = 0.0;
            self.speed = (-0.2 * self.speed).max(0.0);
        } else if self.lift >= frame::LIFT {
            self.lift = frame::LIFT;
            self.speed = (-0.2 * self.speed).min(0.0);
        }
    }
}

struct End {
    gas: Gas,
    suction: Plate,
    discharge: Plate,
}

struct Cylinder {
    gas: Gas,
    burnt: f64,
    heat: f64,
    lifts: [f64; 2],
    /// Rate of heat release now, as a share of the peak of the burn.
    glow: f64,
}

pub struct Unit {
    controls: [f64; 5],
    angle: [f64; 2],
    speed: [f64; 2],
    cylinders: Vec<Cylinder>,
    ends: Vec<End>,
    /// Suction bottles, then discharge bottles: left side, right side.
    bottles: [Gas; 4],
    fuel: f64,
    trim: f64,
    boost: f64,
    burn: WiebeCombustionCard,
    wall: WallHeatCard,
    swept: VolumeTrajectoryInput,
    /// Sums since the last two-turn mark: angle, brake work, gas moved, gas work, heat of the gas sent out.
    sums: [f64; 5],
    /// The last whole two turns: brake power, mass flow, indicated compressor power, discharge temperature.
    last: [f64; 4],
    out: Vec<f64>,
}

const CONTROLS: [&str; 5] = ["run", "rpm", "suction", "discharge", "clearance"];

impl Unit {
    pub fn new() -> Result<Self, Refused> {
        let swept = VolumeTrajectoryInput::SliderCrank {
            bore_m: engine::BORE,
            stroke_m: engine::STROKE,
            conrod_length_m: engine::ROD,
            compression_ratio: engine::COMPRESSION,
        };
        swept.validate().map_err(|e| format!("{e:?}"))?;
        let speed = 1000.0 / 60.0 * TAU;
        let mut unit = Self {
            controls: [1.0, 1000.0, 41.0e5, 55.0e5, 0.0],
            angle: [0.0; 2],
            speed: [speed; 2],
            cylinders: Vec::new(),
            ends: Vec::new(),
            bottles: [Gas::at(41.0e5, 289.0, frame::BOTTLE, frame::R); 4],
            fuel: 0.85,
            trim: 0.85,
            boost: 1.0,
            burn: WiebeCombustionCard {
                start_angle_rad: -12.0 * RAD,
                duration_rad: 48.0 * RAD,
                wiebe_a: 5.0,
                wiebe_m: 2.0,
                total_heat_release_j: engine::HEAT,
                evaporation_cooling_j: 0.0,
                authority: ClosureAuthority::Estimated,
            },
            wall: WallHeatCard::Woschni {
                c_scale: 3.26,
                c1_gas_vel: 2.28,
                wall_temp_k: 430.0,
                authority: ClosureAuthority::Estimated,
            },
            swept,
            sums: [0.0; 5],
            last: [0.0; 4],
            out: Vec::new(),
        };
        unit.burn.validate().map_err(|e| format!("{e:?}"))?;
        for side in 2..4 {
            unit.bottles[side] = Gas::at(55.0e5, 312.0, frame::BOTTLE, frame::R);
        }
        for i in 0..engine::CYLINDERS {
            let volume = unit.engine_volume(i)?;
            unit.cylinders.push(Cylinder {
                gas: Gas::at(2.0e5, 500.0, volume, engine::R),
                burnt: 1.0,
                heat: 0.0,
                lifts: [0.0; 2],
                glow: 0.0,
            });
        }
        for i in 0..2 * frame::THROWS {
            let volume = unit.end_volume(i / 2, i % 2);
            let shut = || Plate {
                lift: 0.0,
                speed: 0.0,
            };
            unit.ends.push(End {
                gas: Gas::at(45.0e5, 295.0, volume, frame::R),
                suction: shut(),
                discharge: shut(),
            });
        }
        // Six turns fill the cylinders with their own exhaust and settle the valves before anyone looks.
        unit.step(6.0 * TAU / speed)?;
        Ok(unit)
    }

    /// Crank angle of engine cylinder `i` since its last firing top dead centre, 0 to 4 pi.
    fn stroke_angle(&self, i: usize) -> f64 {
        (self.angle[0] - engine::FIRES[i]).rem_euclid(2.0 * TAU)
    }
    fn throw_angle(&self, i: usize) -> f64 {
        self.angle[1] + frame::THROW[i] - frame::POINTS[i]
    }
    fn engine_volume(&self, i: usize) -> Result<f64, Refused> {
        self.swept
            .volume_and_deriv(self.stroke_angle(i))
            .map(|v| v.0)
            .map_err(|e| format!("{e:?}"))
    }
    fn areas() -> [f64; 2] {
        let head = 0.25 * PI * frame::BORE * frame::BORE;
        [
            head,
            head - 0.25 * PI * frame::PISTON_ROD * frame::PISTON_ROD,
        ]
    }
    /// Volume of the head end (0) or crank end (1) of a compressor cylinder. The clearance pocket is on the head end.
    fn end_volume(&self, throw: usize, end: usize) -> f64 {
        let area = Self::areas()[end];
        let [travel, ..] = slide(self.throw_angle(throw), frame::STROKE, frame::ROD);
        if end == 0 {
            area * (frame::STROKE * (frame::CLEARANCE + self.controls[4]) + travel)
        } else {
            area * (frame::STROKE * (frame::CLEARANCE + 1.0) - travel)
        }
    }

    fn tick(&mut self, dt: f64) -> Result<(), Refused> {
        let run = self.controls[0] > 0.5;
        // The governor meters fuel by the speed it sees, and the turbocharger's boost follows the fuel.
        let target = self.controls[1] / 60.0 * TAU;
        let lag = (target - self.speed[0]) / target.max(1.0);
        if run && self.speed[0] > 6.0 {
            self.trim = (self.trim + 1.6 * lag * dt).clamp(0.05, 1.05);
            self.fuel = (self.trim + 7.0 * lag).clamp(0.0, 1.1);
        } else {
            self.fuel = 0.0;
            self.trim = 0.35;
        }
        let load = self.fuel * (self.speed[0] / 104.7).min(1.1);
        self.boost += (load - self.boost) * dt / 1.4;
        let inlet = [ATM * (1.0 + 1.15 * self.boost), 328.0];
        let exhaust = [ATM * (1.0 + 0.85 * self.boost), 760.0];

        for shaft in 0..2 {
            self.angle[shaft] += self.speed[shaft] * dt;
        }

        // Engine cylinders.
        let mut torque = [0.0_f64; 2];
        let mut inertia = [engine::INERTIA + 14.0, frame::INERTIA];
        let mean = 2.0 * engine::STROKE * self.speed[0].abs() / TAU;
        for i in 0..engine::CYLINDERS {
            let at = self.stroke_angle(i);
            let (volume, by_angle) = self
                .swept
                .volume_and_deriv(at)
                .map_err(|e| format!("{e:?}"))?;
            let lifts = [lift(at, engine::EXHAUST)?, lift(at, engine::INLET)?];
            let c = &mut self.cylinders[i];
            c.gas.squeeze(volume, engine::GAMMA);
            // The charge is set when the inlet valve shuts.
            if c.lifts[1] > 0.0 && lifts[1] == 0.0 {
                c.heat = self.fuel * engine::HEAT;
            }
            c.lifts = lifts;
            let since = if at > 1.5 * TAU { at - 2.0 * TAU } else { at };
            let burnt = self.burn.burn_fraction(since);
            let released = if since > PI {
                0.0
            } else {
                (burnt - c.burnt).max(0.0)
            };
            c.burnt = burnt;
            c.glow = released / dt.max(1e-9) * self.burn.duration_rad
                / self.speed[0].abs().max(1.0)
                / 2.2
                * c.heat
                / engine::HEAT;
            let p = c.gas.pressure(engine::R);
            let area = 0.5 * PI * engine::BORE * engine::BORE
                + PI * engine::BORE * (volume / (0.25 * PI * engine::BORE * engine::BORE));
            let lost = self
                .wall
                .heat_loss_rate_w(
                    engine::BORE,
                    area,
                    mean,
                    p,
                    c.gas.temperature,
                    c.gas.mass / c.gas.volume,
                )
                .map_err(|e| format!("wall heat: {e:?}"))?;
            c.gas.add(
                0.0,
                0.0,
                released * c.heat - lost * dt,
                engine::R,
                engine::GAMMA,
            );
            for (valve, port) in [(0, exhaust), (1, inlet)] {
                let here = [c.gas.pressure(engine::R), c.gas.temperature];
                let gain = through(
                    port,
                    here,
                    engine::CURTAIN * lifts[valve],
                    engine::R,
                    engine::GAMMA,
                    &c.gas,
                    dt,
                )?;
                c.gas.add(
                    gain,
                    if gain > 0.0 { port[1] } else { here[1] },
                    0.0,
                    engine::R,
                    engine::GAMMA,
                );
            }
            torque[0] += (c.gas.pressure(engine::R) - ATM) * by_angle;
            let [_, first, second] = slide(at, engine::STROKE, engine::ROD);
            inertia[0] += engine::MOVING * first * first;
            torque[0] -= engine::MOVING * first * second * self.speed[0] * self.speed[0];
        }

        // Compressor cylinders.
        let areas = Self::areas();
        let mut gas_work = 0.0;
        for throw in 0..frame::THROWS {
            let [_, first, second] = slide(self.throw_angle(throw), frame::STROKE, frame::ROD);
            inertia[1] += frame::MOVING * first * first;
            torque[1] -= frame::MOVING * first * second * self.speed[1] * self.speed[1];
            let side = throw % 2;
            for end in 0..2 {
                let volume = self.end_volume(throw, end);
                let e = &mut self.ends[2 * throw + end];
                e.gas.squeeze(volume, frame::GAMMA);
                let (from, to) = (side, 2 + side);
                let p = e.gas.pressure(frame::R);
                e.suction
                    .push(self.bottles[from].pressure(frame::R) - p, dt);
                e.discharge
                    .push(p - self.bottles[to].pressure(frame::R), dt);
                for (plate, bottle) in [(e.suction.lift, from), (e.discharge.lift, to)] {
                    let here = [e.gas.pressure(frame::R), e.gas.temperature];
                    let there = [
                        self.bottles[bottle].pressure(frame::R),
                        self.bottles[bottle].temperature,
                    ];
                    let gain = through(
                        there,
                        here,
                        frame::EDGE * plate,
                        frame::R,
                        frame::GAMMA,
                        &e.gas,
                        dt,
                    )?;
                    let warmth = if gain > 0.0 { there[1] } else { here[1] };
                    e.gas.add(gain, warmth, 0.0, frame::R, frame::GAMMA);
                    self.bottles[bottle].add(-gain, warmth, 0.0, frame::R, frame::GAMMA);
                    if bottle >= 2 {
                        self.sums[2] -= gain;
                        self.sums[4] -= gain * warmth;
                    }
                }
                let push =
                    e.gas.pressure(frame::R) * areas[end] * if end == 0 { first } else { -first };
                torque[1] += push;
                gas_work -= push * self.speed[1] * dt;
            }
            // The rod's own end sees the crankcase, not the cylinder.
            torque[1] -= ATM * (areas[0] - areas[1]) * first;
        }
        // Each bottle breathes with its header through a 12 inch nozzle.
        for (i, b) in self.bottles.iter_mut().enumerate() {
            let header = if i < 2 {
                [self.controls[2], 289.0]
            } else {
                [self.controls[3], b.temperature]
            };
            let here = [b.pressure(frame::R), b.temperature];
            let gain = through(header, here, 0.045, frame::R, frame::GAMMA, b, dt)?;
            b.add(
                gain,
                if gain > 0.0 { header[1] } else { here[1] },
                0.0,
                frame::R,
                frame::GAMMA,
            );
        }

        // The shafts, joined by the coupling. The cooler fan takes its air power through the belt.
        let turning = |speed: f64| (speed / 0.5).clamp(-1.0, 1.0);
        let twist = COUPLING[0] * (self.angle[0] - self.angle[1])
            + COUPLING[1] * (self.speed[0] - self.speed[1]);
        let vd =
            engine::CYLINDERS as f64 * 0.25 * PI * engine::BORE * engine::BORE * engine::STROKE;
        let fan = 390.0 * (self.speed[0] / 104.7).powi(2);
        torque[0] -= (engine::FMEP * vd / (2.0 * TAU) + fan) * turning(self.speed[0]);
        if run && self.speed[0] < 9.0 {
            // An air motor on the ring gear turns the unit over until it fires.
            torque[0] += 9_000.0;
        }
        torque[1] -= frame::FRICTION * turning(self.speed[1]);
        self.speed[0] += (torque[0] - twist) / inertia[0] * dt;
        self.speed[1] += (torque[1] + twist) / inertia[1] * dt;

        self.sums[0] += self.speed[0] * dt;
        self.sums[1] += twist * self.speed[0] * dt;
        self.sums[3] += gas_work;
        if self.sums[0] >= 2.0 * TAU {
            let time = self.sums[0] / self.speed[0].max(0.1);
            let moved = self.sums[2];
            self.last = [
                self.sums[1] / time,
                moved / time,
                self.sums[3] / time,
                if moved > 1e-6 {
                    self.sums[4] / moved
                } else {
                    self.last[3]
                },
            ];
            self.sums = [0.0; 5];
        }
        Ok(())
    }

    fn report(&mut self) -> Result<(), Refused> {
        self.out.clear();
        let place = |angle: f64, stroke: f64, rod: f64| {
            step_otto_topology(OttoTopologyParams {
                crank_angle_rad: angle,
                crank_radius: 0.5 * stroke,
                connecting_rod_length: rod,
                engine_rpm: 300.0,
            })
            .map_err(|e| format!("slider-crank: {e:?}"))
        };
        let [cluster, idler, shaft] = train(self.angle[0]);
        self.out.extend([
            self.speed[0] / TAU * 60.0,
            self.angle[0],
            self.angle[1],
            cluster,
            idler,
            shaft,
            self.angle[0] / FAN_RATIO,
            self.fuel,
            ATM * (1.0 + 1.15 * self.boost),
            self.last[0],
            self.last[1],
            self.last[2],
            self.last[3],
            COUPLING[0] * (self.angle[0] - self.angle[1]),
        ]);
        for b in &self.bottles {
            self.out.push(b.pressure(frame::R));
        }
        for i in 0..engine::CYLINDERS {
            let at = self.stroke_angle(i);
            // The solver's cylinder lies along -x; the page's stands along +y with the shaft turning counter-clockwise.
            let p = place(at, engine::STROKE, engine::ROD)?;
            let c = &self.cylinders[i];
            self.out.extend([
                -p.piston_pin_x,
                p.crank_pin_y,
                -p.crank_pin_x,
                c.gas.pressure(engine::R),
                c.gas.temperature,
                c.glow,
                c.lifts[0],
                c.lifts[1],
                at,
            ]);
        }
        for i in 0..frame::THROWS {
            let p = place(
                self.throw_angle(i).rem_euclid(TAU),
                frame::STROKE,
                frame::ROD,
            )?;
            self.out
                .extend([-p.piston_pin_x, p.crank_pin_y, -p.crank_pin_x]);
            for e in &self.ends[2 * i..2 * i + 2] {
                self.out.extend([
                    e.gas.pressure(frame::R),
                    e.gas.temperature,
                    e.gas.volume,
                    e.suction.lift,
                    e.discharge.lift,
                ]);
            }
        }
        Ok(())
    }
}

impl Machine for Unit {
    fn controls(&self) -> Vec<String> {
        CONTROLS.iter().map(ToString::to_string).collect()
    }
    fn channels(&self) -> Vec<String> {
        let mut names: Vec<String> = [
            "rpm",
            "engine",
            "shaft",
            "cluster",
            "idler",
            "cam",
            "fan",
            "fuel",
            "boost",
            "brake",
            "flow",
            "indicated",
            "outlet",
            "torque",
            "suctionLeft",
            "suctionRight",
            "dischargeLeft",
            "dischargeRight",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        for i in 1..=engine::CYLINDERS {
            names.extend(
                [
                    "pin",
                    "across",
                    "along",
                    "pressure",
                    "temperature",
                    "glow",
                    "exhaust",
                    "inlet",
                    "angle",
                ]
                .iter()
                .map(|n| format!("e{i}.{n}")),
            );
        }
        for i in 1..=frame::THROWS {
            names.extend(
                ["pin", "across", "along"]
                    .iter()
                    .map(|n| format!("c{i}.{n}")),
            );
            for end in ["head", "crank"] {
                names.extend(
                    ["pressure", "temperature", "volume", "suction", "discharge"]
                        .iter()
                        .map(|n| format!("c{i}.{end}.{n}")),
                );
            }
        }
        names
    }
    fn set(&mut self, control: usize, value: f64) {
        let bounds = [
            [0.0, 1.0],
            [600.0, 1000.0],
            [20.0e5, 75.0e5],
            [25.0e5, 100.0e5],
            [0.0, 1.2],
        ];
        if let (Some(slot), Some(&[low, high])) =
            (self.controls.get_mut(control), bounds.get(control))
        {
            *slot = value.clamp(low, high);
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        if !(0.0..=0.5).contains(&dt) {
            return Err(format!("a step of {dt} s is out of range"));
        }
        let n = (dt / STEP).ceil().max(1.0);
        for _ in 0..n as usize {
            self.tick(dt / n)?;
        }
        self.report()
    }
    fn out(&self) -> &[f64] {
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(unit: &Unit, name: &str) -> f64 {
        let at = unit
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        unit.out()[at]
    }

    #[test]
    fn channels_and_values_line_up() {
        let unit = Unit::new().unwrap();
        assert_eq!(unit.channels().len(), unit.out().len());
        assert!(unit.out().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_unit_carries_its_load_at_speed() {
        let mut unit = Unit::new().unwrap();
        for _ in 0..80 {
            unit.step(0.1).unwrap();
        }
        let (rpm, brake, flow, outlet) = (
            read(&unit, "rpm"),
            read(&unit, "brake"),
            read(&unit, "flow"),
            read(&unit, "outlet"),
        );
        println!(
            "rpm {rpm:.1}, brake {:.0} kW, indicated {:.0} kW, flow {flow:.1} kg/s, outlet {outlet:.1} K, fuel {:.2}, boost {:.2} bar",
            brake / 1e3,
            read(&unit, "indicated") / 1e3,
            read(&unit, "fuel"),
            read(&unit, "boost") / 1e5
        );
        assert!((rpm - 1000.0).abs() < 15.0, "speed {rpm}");
        assert!((900e3..1_950e3).contains(&brake), "brake power {brake}");
        // Perfect-gas compression from 41 to 55 bar, with valve losses, heats the gas by 20 to 35 K.
        assert!((305.0..330.0).contains(&outlet), "outlet {outlet}");
        // Work on the gas cannot exceed what the shaft delivers.
        assert!(read(&unit, "indicated") < brake);
        // And it is close to the enthalpy the gas gains.
        let gained = flow * frame::GAMMA / (frame::GAMMA - 1.0) * frame::R * (outlet - 289.0);
        assert!(
            (gained / read(&unit, "indicated") - 1.0).abs() < 0.05,
            "gas gained {gained}"
        );
    }

    #[test]
    fn firing_pressures_are_an_engine_s() {
        let mut unit = Unit::new().unwrap();
        unit.step(0.4).unwrap();
        let mut peak = 0.0_f64;
        for _ in 0..400 {
            unit.step(0.000_3).unwrap();
            peak = peak.max(read(&unit, "e1.pressure"));
        }
        println!("peak firing pressure {:.1} bar", peak / 1e5);
        assert!((60e5..190e5).contains(&peak), "peak {peak}");
    }

    #[test]
    fn plates_lift_and_seat_every_turn() {
        let mut unit = Unit::new().unwrap();
        let mut seen = [[false; 2]; 2];
        for _ in 0..240 {
            unit.step(0.000_5).unwrap();
            for (i, name) in ["c1.head.suction", "c1.head.discharge"].iter().enumerate() {
                let lift = read(&unit, name);
                assert!((0.0..=frame::LIFT).contains(&lift));
                seen[i][usize::from(lift > 0.8 * frame::LIFT)] = true;
            }
            // Suction and discharge are never open together by more than a flutter.
            assert!(
                read(&unit, "c1.head.suction").min(read(&unit, "c1.head.discharge"))
                    < 0.4 * frame::LIFT
            );
        }
        assert_eq!(seen, [[true; 2]; 2]);
    }

    #[test]
    fn it_stops_and_starts() {
        let mut unit = Unit::new().unwrap();
        unit.set(0, 0.0);
        for _ in 0..120 {
            unit.step(0.1).unwrap();
        }
        assert!(
            read(&unit, "rpm").abs() < 5.0,
            "still turning at {}",
            read(&unit, "rpm")
        );
        unit.set(0, 1.0);
        for _ in 0..400 {
            unit.step(0.1).unwrap();
        }
        assert!(
            (read(&unit, "rpm") - 1000.0).abs() < 25.0,
            "came back to {}",
            read(&unit, "rpm")
        );
    }

    #[test]
    fn the_camshaft_turns_at_half_speed() {
        let mut unit = Unit::new().unwrap();
        let before = (read(&unit, "engine"), read(&unit, "cam"));
        unit.step(0.02).unwrap();
        let turned = (read(&unit, "cam") - before.1) / (read(&unit, "engine") - before.0);
        assert!((turned.abs() - 0.5).abs() < 1e-9, "{turned}");
    }

    #[test]
    fn a_cam_is_a_closed_curve_on_its_base_circle() {
        let outline = cam_outline(&[0.0, 0.055, 0.03, 1.6]).unwrap();
        let radii: Vec<f64> = outline.chunks(2).map(|p| p[0].hypot(p[1])).collect();
        let (low, high) = radii
            .iter()
            .fold((f64::MAX, 0.0_f64), |(l, h), &r| (l.min(r), h.max(r)));
        assert!((low - 0.055).abs() < 1e-6, "base {low}");
        assert!(
            (high - 0.055 - engine::LIFT / 1.6).abs() < 1e-5,
            "nose {high}"
        );
    }
}
