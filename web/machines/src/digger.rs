//! A 36-tonne hydraulic excavator opening a trench.
//!
//! Sizes are a Komatsu PC360LC-11's: boom 6.50 m, arm 3.185 m, cylinders 140 x 1480 (two), 160 x 1825 and 140 x 1285 mm,
//! pump flow 535 L/min, relief at 37.3 MPa, swing 9.5 rpm and 111.7 kN m. The pins are measured from the scale drawing of
//! the working range in the maker's brochure (EN-PC360LC-LCi-11-BR01), whose three poses they match to 7 mm (root mean
//! square) together with its table: reach 11.10 m, 10.92 m at the ground, depth 7.28 m (7.38 m in the Australian issue),
//! digging height 10.21 m and dumping height 7.11 m. The linkage then gives the published SAE digging forces, 200 kN at
//! the bucket and 165 kN at the arm, which had no part in the fit. Tests check all of it.
//!
//! The operator below only moves four levers. fs-mbd's recursive dynamics say what torque each joint needs to hold and
//! speed up the arm and the soil in the bucket; the linkage turns that into the load on each cylinder; and fs-flux's
//! spool valves, fed by one pump, decide how fast each rod can move against it. Soil leaves the trench where the teeth
//! pass, resists them in proportion to the cut, rides in the bucket, and falls on a heap that slides to its own slope.

use fs_flux::hydraulics::{HydraulicFluidCard, HydraulicValveKind, evaluate_hydraulic_valve};
use fs_ga::{Mat3, Se3, So3, Vec3, Wrench};
use fs_mbd::articulated::{
    ArticulatedModel, BaseState, JointModel, Link, SpatialInertia, inverse_dynamics,
};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

use crate::{Board, Machine, Refused};

type P = [f64; 2];

/// In the plane of the arm: forward from the swing axis, and up from the ground.
pub const BOOM_FOOT: P = [0.1357, 2.0131];
pub const CYLINDER_FOOT: P = [0.8511, 1.3681];
pub const BOOM: f64 = 6.5;
pub const ARM: f64 = 3.185;
/// Bucket pin to the points of the teeth.
pub const TIP: f64 = 1.6815;
/// Boom cylinder's pin on the boom, about the boom's foot and the line between the boom's own pins.
pub const BOOM_PIN: P = [2.7366, 1.0172];
/// Arm cylinder: its foot on the boom, and its pin behind the arm's hinge.
pub const ARM_FOOT: P = [3.4891, 1.4028];
pub const ARM_PIN: P = [-1.0086, 0.2839];
/// Bucket cylinder's foot and the side link's pin, both on the arm.
pub const BUCKET_FOOT: P = [0.2408, 0.6717];
pub const SIDE_PIN: P = [2.7073, 0.0570];
/// Side link, H-link, and bucket pin to the H-link's pin.
pub const LINKS: [f64; 3] = [0.7301, 0.7275, 0.5193];
/// From the teeth's direction round to the H-link's pin, about the bucket pin.
pub const EAR: f64 = 1.7518;
/// Shortest and longest between pins: boom, arm, bucket.
pub const STROKES: [[f64; 2]; 3] = [[2.032, 3.512], [2.427, 4.252], [1.867, 3.152]];

/// Piston areas (extending, retracting), m2.
fn areas() -> [[f64; 2]; 3] {
    let ring = |bore: f64, rod: f64| {
        [
            FRAC_PI_4 * bore * bore,
            FRAC_PI_4 * (bore * bore - rod * rod),
        ]
    };
    let boom = ring(0.140, 0.100);
    [
        [2.0 * boom[0], 2.0 * boom[1]],
        ring(0.160, 0.110),
        ring(0.140, 0.100),
    ]
}

const PUMP: f64 = 0.535 / 60.0;
const RELIEF: f64 = 37.3e6;
const TANK: f64 = 0.4e6;
const OIL: f64 = 323.0;
const SWING_SPEED: f64 = 9.5 * TAU / 60.0;
const SWING_TORQUE: f64 = 111.7e3;
const G: f64 = 9.81;
const STEP: f64 = 1.0 / 120.0;

/// The bucket: struck volume, width, and the soil it holds (bulk density in the bucket, and its swell from the bank).
const BUCKET: f64 = 1.96;
pub const WIDTH: f64 = 1.372;
const LOOSE: f64 = 1_450.0;
const SWELL: f64 = 1.25;
/// Cutting resistance of firm clay loam, Pa over the slice's face.
const TOUGH: f64 = 1.1e5;

/// The trench: height of the ground along it, every tenth of a metre from `FIRST`.
pub const CELLS: usize = 260;
pub const PITCH: f64 = 0.1;
pub const FIRST: f64 = -13.0;
const DEPTH: f64 = 2.05;
/// The spoil heap: a grid beside the trench, `HEAP[0]` cells along it by `HEAP[1]` across, a quarter of a metre each.
pub const HEAP: [usize; 2] = [84, 26];
pub const GRAIN: f64 = 0.25;
pub const HEAP_FROM: P = [-13.0, 3.0];
const REPOSE: f64 = 0.67;

fn turn([x, y]: P, a: f64) -> P {
    let (s, c) = a.sin_cos();
    [x * c - y * s, x * s + y * c]
}
fn plus(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn between(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn heading(a: P, b: P) -> f64 {
    (b[1] - a[1]).atan2(b[0] - a[0])
}
/// The corner of a triangle standing on `a`-`b` with sides `ra` from a and `rb` from b, to the left of a towards b.
fn corner(a: P, b: P, ra: f64, rb: f64) -> Option<P> {
    let d = between(a, b);
    let along = (ra * ra - rb * rb + d * d) / (2.0 * d);
    let up = ra * ra - along * along;
    if up < 0.0 {
        return None;
    }
    let u = [(b[0] - a[0]) / d, (b[1] - a[1]) / d];
    let up = up.sqrt();
    Some([
        a[0] + u[0] * along - u[1] * up,
        a[1] + u[1] * along + u[0] * up,
    ])
}

/// The arm's joint angles: boom from level, arm from the boom's line, bucket's teeth from the arm's line.
pub type Pose = [f64; 3];

fn lengths(q: Pose) -> [f64; 3] {
    let boom = between(plus(BOOM_FOOT, turn(BOOM_PIN, q[0])), CYLINDER_FOOT);
    let arm = between(plus([BOOM, 0.0], turn(ARM_PIN, q[1])), ARM_FOOT);
    let bucket = links(q[2]).map_or(f64::NAN, |[h, _]| between(BUCKET_FOOT, h));
    [boom, arm, bucket]
}
/// The H-link's two pins in the arm's frame, for a bucket angle.
fn links(bucket: f64) -> Option<[P; 2]> {
    let ear = plus([ARM, 0.0], turn([LINKS[2], 0.0], bucket + EAR));
    corner(SIDE_PIN, ear, LINKS[0], LINKS[1]).map(|h| [h, ear])
}
/// Joint angles from the rods' lengths. The bucket's is found by halving, since its four-bar has no short answer.
fn pose(l: [f64; 3]) -> Pose {
    let base = [
        CYLINDER_FOOT[0] - BOOM_FOOT[0],
        CYLINDER_FOOT[1] - BOOM_FOOT[1],
    ];
    let angle = |a: f64, b: f64, c: f64| {
        ((a * a + b * b - c * c) / (2.0 * a * b))
            .clamp(-1.0, 1.0)
            .acos()
    };
    let boom = heading([0.0; 2], base)
        + angle(between([0.0; 2], base), between([0.0; 2], BOOM_PIN), l[0])
        - heading([0.0; 2], BOOM_PIN);
    let foot = [ARM_FOOT[0] - BOOM, ARM_FOOT[1]];
    let arm = heading([0.0; 2], foot)
        - angle(between([0.0; 2], foot), between([0.0; 2], ARM_PIN), l[1])
        - heading([0.0; 2], ARM_PIN);
    let (mut low, mut high) = BUCKET_TURN;
    for _ in 0..44 {
        let middle = 0.5 * (low + high);
        if lengths([0.0, 0.0, middle])[2] > l[2] {
            low = middle
        } else {
            high = middle
        }
    }
    [boom, arm, 0.5 * (low + high)]
}
/// Where the bucket can turn, fully curled to fully open, from the arm's line.
const BUCKET_TURN: (f64, f64) = (-2.49, 0.59);

/// Arm hinge, bucket pin and teeth, in the plane of the arm.
pub fn points(q: Pose) -> [P; 3] {
    let hinge = plus(BOOM_FOOT, turn([BOOM, 0.0], q[0]));
    let pin = plus(hinge, turn([ARM, 0.0], q[0] + q[1]));
    [hinge, pin, plus(pin, turn([TIP, 0.0], q[0] + q[1] + q[2]))]
}
/// The joint angles that put the teeth at `tip`, pointing along `teeth` from level.
fn reach(tip: P, teeth: f64) -> Pose {
    let pin = [tip[0] - TIP * teeth.cos(), tip[1] - TIP * teeth.sin()];
    let away = between(BOOM_FOOT, pin).clamp(3.6, BOOM + ARM - 0.02);
    let lift = ((BOOM * BOOM + away * away - ARM * ARM) / (2.0 * BOOM * away))
        .clamp(-1.0, 1.0)
        .acos();
    let fold = ((BOOM * BOOM + ARM * ARM - away * away) / (2.0 * BOOM * ARM))
        .clamp(-1.0, 1.0)
        .acos();
    let boom = heading(BOOM_FOOT, pin) + lift;
    let arm = fold - PI;
    [
        boom,
        arm,
        (teeth - boom - arm).clamp(BUCKET_TURN.0, BUCKET_TURN.1),
    ]
}

/// What the operator is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Reach,
    Bite,
    Dig,
    Curl,
    SwingOut,
    Dump,
    SwingBack,
    Travel,
    Rest,
}

pub struct Digger {
    model: ArticulatedModel,
    oil: HydraulicFluidCard,
    rods: [f64; 3],
    speeds: [f64; 3],
    joints: [f64; 4],
    rates: [f64; 4],
    push: [f64; 4],
    pressure: f64,
    flow: f64,
    swing: f64,
    swing_rate: f64,
    /// Position of the swing axis along the trench, and the tracks' travel.
    at: f64,
    tracks: f64,
    track_rate: f64,
    ground: Vec<f64>,
    heap: Vec<f64>,
    load: f64,
    spill: f64,
    resist: P,
    job: Job,
    clock: f64,
    /// Where this pass starts and ends, from the swing axis, and the depth it is cutting to.
    pass: [f64; 3],
    goal: P,
    side: f64,
    dug: f64,
    loads: f64,
    rounds: f64,
    left: f64,
    run: f64,
    board: Board,
}

const CONTROLS: [&str; 1] = ["run"];

fn slab(mass: f64, com: P, long: f64, deep: f64) -> Result<SpatialInertia, Refused> {
    let i = |a: f64, b: f64| mass * (a * a + b * b) / 12.0;
    let m = Mat3 {
        m: [
            i(deep, 0.6),
            0.0,
            0.0,
            0.0,
            i(long, 0.6),
            0.0,
            0.0,
            0.0,
            i(long, deep),
        ],
    };
    SpatialInertia::new(mass, Vec3::new(com[0], com[1], 0.0), m).map_err(|e| format!("{e:?}"))
}
fn bucket_inertia(load: f64) -> Result<SpatialInertia, Refused> {
    // The empty bucket's weight sits behind its teeth, the soil's a little nearer the mouth.
    let (iron, soil) = (1_554.0, load * LOOSE);
    let whole = iron + soil;
    let com = [
        (iron * 0.62 + soil * 0.72) / whole,
        (iron * 0.52 + soil * 0.42) / whole,
    ];
    slab(whole, com, 1.5, 1.1)
}

impl Digger {
    pub fn new() -> Result<Self, Refused> {
        let refused = |e: fs_mbd::articulated::ArticulatedError| format!("{e:?}");
        let place = |p: P| {
            Se3::from_parts(So3::identity(), Vec3::new(p[0], p[1], 0.0))
                .map_err(|e| format!("{e:?}"))
        };
        let hinge = || JointModel::revolute(Vec3::new(0.0, 0.0, 1.0), None).map_err(refused);
        let links = vec![
            Link::new(
                "house",
                None,
                place([0.0; 2])?,
                JointModel::revolute(Vec3::new(0.0, 1.0, 0.0), None).map_err(refused)?,
                {
                    // The house, cab, engine and 6.9 t counterweight, 3.4 m behind the axis at its tail.
                    slab(15_800.0, [-1.55, 2.0], 5.4, 2.4)?
                },
            ),
            // Published: boom 3,135 kg with the arm cylinder on it, plus the pair of boom cylinders.
            Link::new(
                "boom",
                Some(0),
                place(BOOM_FOOT)?,
                hinge()?,
                slab(3_394.0, [2.9, 0.55], 6.6, 0.9)?,
            ),
            Link::new(
                "arm",
                Some(1),
                place([BOOM, 0.0])?,
                hinge()?,
                slab(1_761.0, [1.05, 0.22], 3.9, 0.7)?,
            ),
            Link::new(
                "bucket",
                Some(2),
                place([ARM, 0.0])?,
                hinge()?,
                bucket_inertia(0.0)?,
            ),
        ];
        let start = reach([8.6, 1.2], -1.3);
        let mut d = Self {
            model: ArticulatedModel::new(links).map_err(refused)?,
            oil: HydraulicFluidCard::iso_vg46_mineral_oil_estimate(),
            rods: lengths(start),
            speeds: [0.0; 3],
            joints: [0.0, start[0], start[1], start[2]],
            rates: [0.0; 4],
            push: [0.0; 4],
            pressure: 4.0e6,
            flow: 0.0,
            swing: 0.0,
            swing_rate: 0.0,
            at: 0.0,
            tracks: 0.0,
            track_rate: 0.0,
            ground: vec![0.0; CELLS],
            heap: vec![0.0; HEAP[0] * HEAP[1]],
            load: 0.0,
            spill: 0.0,
            resist: [0.0; 2],
            job: Job::Reach,
            clock: 0.0,
            pass: [0.0; 3],
            goal: [8.6, 1.2],
            side: 1.35,
            dug: 0.0,
            loads: 0.0,
            rounds: 0.0,
            left: 0.0,
            run: 1.0,
            board: Board::default(),
        };
        d.fresh();
        d.report();
        Ok(d)
    }

    /// Unbroken ground ahead, with a finished stretch of trench and its spoil already behind the first bite.
    fn fresh(&mut self) {
        self.at = 0.0;
        for i in 0..CELLS {
            let x = FIRST + i as f64 * PITCH;
            // Finished beyond 9.4 m, with the working face sloping down to it.
            self.ground[i] = -(((x - 7.9) * 1.4).clamp(0.0, DEPTH));
        }
        self.heap.fill(0.0);
        for i in 0..HEAP[0] {
            let x = HEAP_FROM[0] + (i as f64 + 0.5) * GRAIN;
            if x > 2.6 {
                for k in 0..HEAP[1] {
                    let across = (k as f64 + 0.5) * GRAIN - 3.0;
                    let end = ((x - 2.6) * REPOSE).min(1.7);
                    self.heap[i * HEAP[1] + k] = (end - across.abs() * REPOSE).max(0.0);
                }
            }
        }
        self.plan();
        self.job = Job::Reach;
        self.clock = 0.0;
    }

    fn cell(&self, forward: f64) -> Option<usize> {
        let i = ((self.at + forward - FIRST) / PITCH).round();
        (i >= 0.0 && (i as usize) < CELLS).then_some(i as usize)
    }
    fn height(&self, forward: f64) -> f64 {
        self.cell(forward).map_or(0.0, |i| self.ground[i])
    }
    /// Picks the next pass: the furthest ground still standing above its depth, one layer at a time.
    fn plan(&mut self) -> bool {
        let far = 9.3;
        let near = 4.9;
        let mut forward = far;
        while forward > near {
            let h = self.height(forward);
            if h > -DEPTH + 0.12 {
                let deep = (h - 0.55).max(-DEPTH);
                self.pass = [
                    (forward + 0.25).min(far + 0.2),
                    (forward - 3.1).max(near - 0.4),
                    deep,
                ];
                return true;
            }
            forward -= PITCH;
        }
        false
    }

    fn begin(&mut self, job: Job) {
        self.job = job;
        self.clock = 0.0;
    }

    /// The operator: where the teeth should be, which way they should point, and which way the house should face.
    fn operate(&mut self, tip: P, dt: f64) -> (Pose, f64) {
        self.clock += dt;
        let [from, to, deep] = self.pass;
        let near = |a: P, b: P, r: f64| between(a, b) < r;
        let mut face = 0.0;
        let teeth;
        match self.job {
            Job::Reach => {
                self.goal = [from, self.height(from) + 0.45];
                teeth = -1.25;
                if (near(tip, self.goal, 0.28) && self.swing.abs() < 0.04) || self.clock > 7.0 {
                    self.begin(Job::Bite);
                }
            }
            Job::Bite => {
                self.goal = [from - 0.15, deep - 0.05];
                teeth = -1.45;
                if tip[1] < deep + 0.14 || self.clock > 3.0 {
                    self.begin(Job::Dig);
                }
            }
            Job::Dig => {
                // The lever eases off when the machine labours, so the goal never runs far ahead of the teeth.
                if between(tip, self.goal) < 0.55 {
                    self.goal[0] -= 1.15 * dt;
                }
                self.goal[1] = deep;
                let done = ((from - self.goal[0]) / (from - to)).clamp(0.0, 1.0);
                teeth = -1.45 - 0.95 * done;
                if self.goal[0] <= to || self.load >= BUCKET * 1.05 || self.clock > 9.0 {
                    self.goal = [tip[0] - 0.35, tip[1] + 0.5];
                    self.begin(Job::Curl);
                }
            }
            Job::Curl => {
                teeth = -3.2;
                self.goal[1] = (self.goal[1] + 0.9 * dt).min(1.0);
                if self.clock > 1.7 {
                    self.begin(Job::SwingOut);
                }
            }
            Job::SwingOut => {
                teeth = -3.25;
                self.goal = [
                    (self.goal[0] + 0.8 * dt).min(6.9),
                    (self.goal[1] + 1.5 * dt).min(3.2),
                ];
                // Clear of the trench's edge before the house turns.
                face = if tip[1] > 0.7 { self.side } else { 0.0 };
                if (self.side - self.swing).abs() < 0.14 && tip[1] > 2.2 {
                    self.begin(Job::Dump);
                }
            }
            Job::Dump => {
                face = self.side;
                teeth = -1.0;
                self.goal = [7.0, 2.6];
                if self.load < 0.03 && self.clock > 1.2 || self.clock > 4.0 {
                    self.loads += 1.0;
                    let more = self.plan();
                    self.begin(if more { Job::SwingBack } else { Job::Travel });
                }
            }
            Job::SwingBack => {
                teeth = -1.3;
                let [from, ..] = self.pass;
                self.goal = [from.min(8.8), 1.3];
                if self.swing.abs() < 0.35 {
                    self.begin(Job::Reach);
                }
            }
            Job::Travel => {
                teeth = -2.6;
                self.goal = [6.4, 2.2];
                if self.swing.abs() < 0.05 {
                    // Back along the line, away from the open trench, until there is fresh ground to dig.
                    self.track_rate += (-0.75 - self.track_rate) * (dt / 0.5).min(1.0);
                    if self.clock > 3.0
                        && self.plan()
                        && self.pass[0] > 9.0
                        && self.pass[1] < 6.4
                        && self.height(6.6) > -0.05
                    {
                        self.begin(Job::Reach);
                    }
                    if self.at < -7.0 {
                        self.begin(Job::Rest);
                    }
                }
            }
            Job::Rest => {
                // A finished stretch. The next begins on fresh ground.
                teeth = -2.6;
                self.goal = [6.4, 0.9];
                if self.clock > 6.0 {
                    self.rounds += 1.0;
                    self.fresh();
                }
            }
        }
        if self.job != Job::Travel {
            self.track_rate -= self.track_rate * (dt / 0.3).min(1.0);
        }
        (reach(self.goal, teeth), face)
    }

    fn tick(&mut self, dt: f64) -> Result<(), Refused> {
        let q: Pose = [self.joints[1], self.joints[2], self.joints[3]];
        let [_, _, tip] = points(q);
        let (want, face) = self.operate(tip, dt);

        // What each joint must bear: gravity, the arm's own motion, and the soil at the teeth.
        self.model
            .set_link_inertia(3, bucket_inertia(self.load)?)
            .map_err(|e| format!("{e:?}"))?;
        let base = BaseState::stationary(Se3::identity());
        let weigh = |push: &[f64; 4]| {
            inverse_dynamics(
                &self.model,
                base,
                &self.joints,
                &self.rates,
                push,
                Vec3::new(0.0, -G, 0.0),
                // The soil's push is taken at the pins below, so nothing else bears on the links.
                &[Wrench::default(); 4],
            )
            .map(|d| d.generalized_force)
            .map_err(|e| format!("{e:?}"))
        };
        let need = weigh(&self.push)?;
        let mut turned = self.push;
        turned[0] += 1.0;
        let swing_inertia = (weigh(&turned)?[0] - need[0]).max(1.0e4);
        let [hinge, pin, _] = points(q);
        let soil = |at: P| (tip[0] - at[0]) * self.resist[1] - (tip[1] - at[1]) * self.resist[0];
        let torque = [
            need[1] - soil(BOOM_FOOT),
            need[2] - soil(hinge),
            need[3] - soil(pin),
        ];

        // Through the linkage: how far each rod moves for a small turn of its joint.
        let mut ratio = [0.0; 3];
        for k in 0..3 {
            let h = 1.0e-4;
            let (mut a, mut b) = (q, q);
            a[k] -= h;
            b[k] += h;
            ratio[k] = (lengths(b)[k] - lengths(a)[k]) / (2.0 * h);
        }
        let goal = lengths(want);
        let area = areas();
        let mut lever = [0.0; 3];
        let mut bears = [0.0; 3];
        for k in 0..3 {
            let target = if goal[k].is_finite() {
                goal[k].clamp(STROKES[k][0], STROKES[k][1])
            } else {
                self.rods[k]
            };
            lever[k] = ((target - self.rods[k]) * 7.0).clamp(-1.0, 1.0);
            let ratio = if ratio[k].abs() < 0.05 {
                0.05_f64.copysign(ratio[k])
            } else {
                ratio[k]
            };
            let force = torque[k] / ratio;
            let side = usize::from(lever[k] < 0.0);
            // A load that helps the rod along is held back by its counterbalance valve, not by the pump.
            bears[k] = (force * lever[k].signum()).max(0.0) / area[k][side] + TANK;
        }
        // One pump feeds the three spools. Its pressure is whatever drives its whole flow through them, or the relief
        // valve's setting if that is not enough.
        let spools = [1.15e-4, 0.95e-4, 0.85e-4];
        let through = |pressure: f64| -> Result<[f64; 3], Refused> {
            let mut out = [0.0; 3];
            for k in 0..3 {
                if lever[k].abs() > 1.0e-3 && pressure > bears[k] {
                    let valve = HydraulicValveKind::Spool {
                        max_area_m2: spools[k],
                        discharge_coeff: 0.65,
                        opening_fraction: lever[k].abs(),
                    };
                    out[k] = evaluate_hydraulic_valve(
                        &self.oil,
                        valve,
                        pressure,
                        bears[k].min(RELIEF),
                        OIL,
                    )
                    .map_err(|e| format!("{e:?}"))?
                    .volume_flow_m3_s;
                }
            }
            Ok(out)
        };
        let (mut low, mut high) = (TANK, RELIEF);
        if through(RELIEF)?.iter().sum::<f64>() > PUMP {
            for _ in 0..30 {
                let middle = 0.5 * (low + high);
                if through(middle)?.iter().sum::<f64>() > PUMP {
                    high = middle
                } else {
                    low = middle
                }
            }
        } else {
            low = RELIEF;
        }
        let asked = lever.iter().any(|l| l.abs() > 1.0e-3);
        let supply = if asked { low } else { 2.0e6 };
        let share = through(supply)?;
        self.pressure += (supply - self.pressure) * (dt / 0.08).min(1.0);
        self.flow = share.iter().sum();

        // The oil's springiness and the weight behind it smooth each rod's start and stop over about a tenth of a second.
        let before = self.joints;
        for k in 0..3 {
            let side = usize::from(lever[k] < 0.0);
            let speed = share[k] / area[k][side] * lever[k].signum();
            self.speeds[k] += (speed - self.speeds[k]) * (dt / 0.09).min(1.0);
            self.rods[k] = (self.rods[k] + self.speeds[k] * dt).clamp(STROKES[k][0], STROKES[k][1]);
        }
        let now = pose(self.rods);

        // The swing motor: as much torque as the lever asks for, up to its relief.
        let gap = face - self.swing;
        let ask = (gap.signum() * (2.0 * 0.35 * gap.abs()).sqrt().min(SWING_SPEED))
            .clamp(-gap.abs() * 3.0, gap.abs() * 3.0);
        let pull =
            ((ask - self.swing_rate) / 0.15 * swing_inertia).clamp(-SWING_TORQUE, SWING_TORQUE);
        self.swing_rate += pull / swing_inertia * dt;
        self.swing += self.swing_rate * dt;

        self.joints = [self.swing, now[0], now[1], now[2]];
        for k in 0..4 {
            let rate = (self.joints[k] - before[k]) / dt;
            let push = (rate - self.rates[k]) / dt;
            self.push[k] += (push - self.push[k]) * (dt / 0.12).min(1.0);
            self.rates[k] = rate;
        }
        self.at += self.track_rate * dt;
        self.tracks += self.track_rate * dt;
        self.earth(tip, dt);
        Ok(())
    }

    /// Cuts, carries and drops the soil.
    fn earth(&mut self, was: P, dt: f64) {
        let q: Pose = [self.joints[1], self.joints[2], self.joints[3]];
        let [_, _, tip] = points(q);
        let teeth = q[0] + q[1] + q[2];
        let mut cut = 0.0;
        let mut thick: f64 = 0.0;
        if self.swing.abs() < 0.12 {
            let (a, b) = (was[0].min(tip[0]), was[0].max(tip[0]));
            let mut forward = a;
            while forward <= b + PITCH * 0.5 {
                if let Some(i) = self.cell(forward) {
                    let t = if (tip[0] - was[0]).abs() < 1.0e-6 {
                        1.0
                    } else {
                        ((forward - was[0]) / (tip[0] - was[0])).clamp(0.0, 1.0)
                    };
                    let edge = was[1] + (tip[1] - was[1]) * t;
                    if self.ground[i] > edge {
                        thick = thick.max(self.ground[i] - edge);
                        cut += (self.ground[i] - edge) * PITCH * WIDTH;
                        self.ground[i] = edge;
                    }
                }
                forward += PITCH;
            }
        }
        // What the bucket cannot hold rolls ahead of it and is left on the floor of the cut behind.
        let room = (BUCKET * 1.12 - self.load).max(0.0);
        let taken = (cut * SWELL).min(room);
        self.load += taken;
        self.dug += cut;
        self.spill = cut * SWELL - taken;
        // The cut pushes back along the way the teeth are going, with the drag of a full bucket on top.
        let going = [tip[0] - was[0], tip[1] - was[1]];
        let step = going[0].hypot(going[1]);
        let hold = if thick > 0.01 && step > 1.0e-6 {
            TOUGH * WIDTH * thick.min(0.6) + 9.0e3 * self.load
        } else {
            0.0
        };
        for k in 0..2 {
            let force = if step > 1.0e-6 {
                -hold * going[k] / step
            } else {
                0.0
            };
            self.resist[k] += (force - self.resist[k]) * (dt / 0.05).min(1.0);
        }

        // The mouth faces up at half a turn; soil runs out as it tips past its own slope.
        if self.load > 0.0 && self.swing.abs() > 0.6 && teeth > -2.35 {
            let steep = ((teeth + 2.35) / 0.7).clamp(0.0, 1.0);
            let out = (2.6 * steep * dt).min(self.load);
            self.load -= out;
            let (s, c) = self.swing.sin_cos();
            let mouth = tip[0] - 0.35;
            let (x, z) = (self.at + mouth * c, mouth * s);
            let mut weight = 0.0;
            let mut share = Vec::new();
            for i in 0..HEAP[0] {
                for k in 0..HEAP[1] {
                    let dx = HEAP_FROM[0] + (i as f64 + 0.5) * GRAIN - x;
                    let dz = HEAP_FROM[1] + (k as f64 + 0.5) * GRAIN - z;
                    let w = (-(dx * dx + dz * dz) / 0.35).exp();
                    if w > 0.02 {
                        weight += w;
                        share.push((i * HEAP[1] + k, w));
                    }
                }
            }
            for (i, w) in share {
                self.heap[i] += out * w / weight / (GRAIN * GRAIN);
            }
        }
        self.settle();
    }

    /// Lets the heap slide wherever it stands steeper than loose soil can.
    fn settle(&mut self) {
        let [nx, nz] = HEAP;
        let most = REPOSE * GRAIN;
        for i in 0..nx {
            for k in 0..nz {
                let here = i * nz + k;
                for (di, dk) in [(1_usize, 0_usize), (0, 1)] {
                    if i + di >= nx || k + dk >= nz {
                        continue;
                    }
                    let there = (i + di) * nz + k + dk;
                    let drop = self.heap[here] - self.heap[there];
                    if drop.abs() > most {
                        let slide = (drop.abs() - most) * 0.3 * drop.signum();
                        self.heap[here] -= slide;
                        self.heap[there] += slide;
                    }
                }
            }
        }
    }

    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        let q: Pose = [self.joints[1], self.joints[2], self.joints[3]];
        // Positive towards +z, so the page turns the house by its negative about +y.
        b.put("swing", self.swing);
        b.put("boom", q[0]);
        b.put("arm", q[1]);
        b.put("bucket", q[2]);
        // Each cylinder's length and its lean in the frame of the part its foot is on.
        let boom_pin = plus(BOOM_FOOT, turn(BOOM_PIN, q[0]));
        let arm_pin = plus([BOOM, 0.0], turn(ARM_PIN, q[1]));
        b.put("boom.rod", self.rods[0]);
        b.put("boom.lean", heading(CYLINDER_FOOT, boom_pin));
        b.put("arm.rod", self.rods[1]);
        b.put("arm.lean", heading(ARM_FOOT, arm_pin));
        let [h, ear] = links(q[2]).unwrap_or([[f64::NAN; 2]; 2]);
        b.put("bucket.rod", self.rods[2]);
        b.put("bucket.lean", heading(BUCKET_FOOT, h));
        b.put("side.lean", heading(SIDE_PIN, h));
        b.put("link.x", h[0]);
        b.put("link.y", h[1]);
        b.put("link.lean", heading(h, ear));
        b.put("pressure", self.pressure / 1.0e6);
        b.put("flow", self.flow * 6.0e4);
        b.put("load", self.load);
        b.put("dug", self.dug);
        b.put("loads", self.loads);
        b.put("cut", self.resist[0].hypot(self.resist[1]) / 1.0e3);
        b.put("at", self.at);
        b.put("tracks", self.tracks);
        b.put("rounds", self.rounds);
        b.put("job", f64::from(self.job as u8));
        for (i, h) in self.ground.iter().enumerate() {
            b.put(format_args!("ground{i}"), *h);
        }
        for (i, h) in self.heap.iter().enumerate() {
            b.put(format_args!("heap{i}"), *h);
        }
        self.board = b;
    }
}

impl Machine for Digger {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        if control == 0 {
            self.run = value.clamp(0.0, 1.0);
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        self.left += dt.clamp(0.0, 0.25) * self.run;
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

/// The linkage's numbers, then the grids', in the order the page's plan lists them.
pub fn layout() -> Vec<f64> {
    let mut out = Vec::new();
    for p in [
        BOOM_FOOT,
        CYLINDER_FOOT,
        BOOM_PIN,
        ARM_FOOT,
        ARM_PIN,
        BUCKET_FOOT,
        SIDE_PIN,
    ] {
        out.extend(p);
    }
    out.extend([BOOM, ARM, TIP]);
    out.extend(LINKS);
    out.push(EAR);
    out.extend(STROKES.iter().flatten());
    out.extend([
        WIDTH,
        CELLS as f64,
        PITCH,
        FIRST,
        HEAP[0] as f64,
        HEAP[1] as f64,
        GRAIN,
        HEAP_FROM[0],
        HEAP_FROM[1],
    ]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(d: &Digger, name: &str) -> f64 {
        let at = d
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        d.out()[at]
    }

    #[test]
    fn rods_and_angles_agree() {
        for boom in [-0.7, 0.0, 0.8] {
            for arm in [-0.7, -1.6, -2.4] {
                for bucket in [-2.2, -1.0, 0.2] {
                    let q = [boom, arm, bucket];
                    let back = pose(lengths(q));
                    for k in 0..3 {
                        assert!(
                            (back[k] - q[k]).abs() < 1.0e-6,
                            "{q:?} came back as {back:?}"
                        );
                    }
                }
            }
        }
    }

    /// Everywhere the strokes can put the bucket's pin, with the bucket as open as it goes.
    fn everywhere(mut see: impl FnMut(Pose, P)) {
        let at = |s: [f64; 2], n: i32| s[0] + (s[1] - s[0]) * f64::from(n) / 120.0;
        for i in 0..=120 {
            for k in 0..=120 {
                let q = pose([at(STROKES[0], i), at(STROKES[1], k), STROKES[2][0]]);
                see(q, points(q)[1]);
            }
        }
    }

    #[test]
    fn strokes_give_the_published_working_ranges() {
        let (mut far, mut ground, mut deep) = (0.0_f64, 0.0_f64, 0.0_f64);
        let (mut cut, mut dump) = (0.0_f64, 0.0_f64);
        everywhere(|q, pin| {
            let out = |level: f64| {
                let up: f64 = pin[1] - level;
                pin[0] + (TIP * TIP - up * up).max(0.0).sqrt()
            };
            far = far.max(pin[0] + TIP);
            if pin[1].abs() < TIP {
                ground = ground.max(out(0.0));
            }
            deep = deep.max(TIP - pin[1]);
            cut = cut.max(pin[1] + TIP * (q[0] + q[1] + q[2]).sin());
            dump = dump.max(pin[1] - TIP);
        });
        for (name, got, published) in [
            ("reach", far, 11.10),
            ("reach at the ground", ground, 10.92),
            ("digging height", cut, 10.21),
            ("dumping height", dump, 7.11),
        ] {
            assert!(
                (got - published).abs() < 0.06,
                "{name} {got} m, published {published} m"
            );
        }
        // Two issues of the brochure print 7.28 and 7.38 m.
        assert!((7.25..7.41).contains(&deep), "depth {deep} m");
    }

    #[test]
    fn pins_give_the_published_digging_forces() {
        // SAE J1179: relief pressure on one cylinder's full bore, at the pose where its turning moment is greatest.
        let force = |i: usize| RELIEF * areas()[i][0];
        let moment = |i: usize, q: Pose| {
            let step = 1.0e-5;
            let (mut a, mut b) = (q, q);
            a[i] -= step;
            b[i] += step;
            force(i) * (lengths(a)[i] - lengths(b)[i]) / (2.0 * step)
        };
        let (mut bucket, mut curl) = (0.0_f64, 0.0_f64);
        for n in 1..400 {
            let angle = BUCKET_TURN.0 + (BUCKET_TURN.1 - BUCKET_TURN.0) * f64::from(n) / 400.0;
            let push = moment(2, [0.0, -1.5, angle]) / TIP;
            if push > bucket {
                (bucket, curl) = (push, angle);
            }
        }
        let teeth = between([ARM, 0.0], [-TIP * curl.cos(), -TIP * curl.sin()]);
        let arm = (1..400)
            .map(|n| moment(1, [0.0, -2.75 + 2.12 * f64::from(n) / 400.0, 0.0]) / teeth)
            .fold(0.0_f64, f64::max);
        assert!(
            (bucket - 200.0e3).abs() < 6.0e3,
            "bucket digs with {bucket} N"
        );
        assert!((arm - 165.0e3).abs() < 6.0e3, "arm crowds with {arm} N");
    }

    #[test]
    fn it_digs_a_trench_and_heaps_what_it_dug() {
        let mut d = Digger::new().unwrap();
        let started: f64 = d.heap.iter().sum::<f64>() * GRAIN * GRAIN;
        let mut most = 0.0_f64;
        let mut hardest = 0.0_f64;
        for _ in 0..3_600 {
            d.step(1.0 / 30.0).unwrap();
            most = most.max(read(&d, "load"));
            hardest = hardest.max(read(&d, "pressure"));
            for k in 0..3 {
                assert!(d.rods[k] >= STROKES[k][0] && d.rods[k] <= STROKES[k][1]);
            }
        }
        let loads = read(&d, "loads");
        assert!((3.0..=9.0).contains(&loads), "{loads} loads in two minutes");
        assert!(most > 0.6 * BUCKET, "fullest bucket held {most} m3");
        assert!(hardest > 12.0 && hardest <= 37.4, "{hardest} MPa");
        // Nothing appears or vanishes: the heap and the bucket hold what left the trench, less what stayed on its floor.
        let heaped: f64 = d.heap.iter().sum::<f64>() * GRAIN * GRAIN - started;
        let out = read(&d, "dug") * SWELL;
        assert!(
            heaped > 0.0 && heaped + d.load <= out + 1.0e-6,
            "{heaped} m3 heaped from {out}"
        );
        assert!(
            heaped + d.load > 0.55 * out,
            "{heaped} m3 heaped from {out}"
        );
        // And no heap stands much steeper than loose soil can.
        let steep = (0..HEAP[0] - 1)
            .flat_map(|i| (0..HEAP[1]).map(move |k| (i, k)))
            .map(|(i, k)| (d.heap[i * HEAP[1] + k] - d.heap[(i + 1) * HEAP[1] + k]).abs() / GRAIN)
            .fold(0.0, f64::max);
        assert!(steep < 1.3 * REPOSE + 0.3, "slope {steep}");
    }

    #[test]
    fn a_full_bucket_takes_more_pressure_to_lift_than_an_empty_one() {
        let lift = |load: f64| {
            let mut d = Digger::new().unwrap();
            d.load = load;
            d.job = Job::Curl;
            d.goal = [6.0, 1.0];
            for _ in 0..90 {
                d.tick(STEP).unwrap();
            }
            d.pressure
        };
        assert!(lift(1.9) > lift(0.0));
    }
}
