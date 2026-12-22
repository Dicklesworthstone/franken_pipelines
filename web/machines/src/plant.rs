//! A gas-fired combined-cycle power plant: one gas turbine of the F class, the steam its exhaust makes, and what leaves
//! by the stack and the cooling tower.
//!
//! Air is squeezed, heated by burning methane in it, and let down through the turbine in small steps of pressure, each
//! with the enthalpies of fs-gas's combustion bank (GRI-Mech 3.0 species). The rotor is tied to a 60 Hz grid by its
//! generator's field, so a change of load shows as a swing of the rotor against the grid, not as a change of speed. The
//! exhaust gives its heat to the boiler; what the steam turbine cannot use leaves in the cooling tower's air, which goes
//! up saturated. Both plumes are then followed through the wind as they draw in the air round them, and the water in
//! them condenses or does not.
//!
//! Matched to GE's published figures for the 7F.05: 239 MW at 38.5% of the fuel's lower heating value, eighteen to one,
//! fourteen stages. The two efficiencies below are what those figures imply; the maker does not publish them.
//!
//! x is downwind and y is up.

use fs_gas::burner::{
    BurnerFuel, BurnerThermochemBank, KITCHEN_GAS_SPECIES_COUNT, SLOT_CH4, SLOT_CO2, SLOT_H2O,
    SLOT_N2, SLOT_O2, dry_air_mass_fractions,
};
use std::f64::consts::{PI, TAU};

use crate::{Board, Machine, Refused};

/// Air through the compressor at full load (kg/s), its pressure ratio, and the gas's temperature at the first wheel (K),
/// averaged over the cooling air that joins it, all on the day turbines are rated for: 15 C at sea level.
pub const FULL: [f64; 3] = [520.0, 18.0, 1_585.0];
/// Efficiency of a small step in the compressor and in the turbine, and the generator's.
const STEP_UP: f64 = 0.92;
const STEP_DOWN: f64 = 0.865;
const GENERATOR: f64 = 0.988;
const RATED: [f64; 2] = [288.15, 101_325.0];
/// The day: a cool, damp one in October, 6 C and 82% humidity, 98 kPa at 160 m above the sea.
const AIR_T: f64 = 279.15;
const HUMID: f64 = 0.82;
const PRESSURE: f64 = 98_000.0;
const TODAY: [f64; 2] = [AIR_T, PRESSURE];
/// The boiler cools the exhaust to this, K, and the steam cycle turns this much of what heat could do into power.
const STACK_T: f64 = 360.0;
const STEAM: f64 = 0.80;
/// The rotor's stored energy over its rating, s, and how strongly field and dampers hold it to the grid.
const STORED: f64 = 5.0;
const PULL_OUT: f64 = 1.9;
const DAMPERS: f64 = 14.0;
pub const HERTZ: f64 = 60.0;
/// The page shows the rotor this many times slower than it turns.
pub const SLOWED: f64 = 150.0;
/// Radius of the stack's mouth and its height, m.
pub const STACK: [f64; 2] = [3.03, 58.0];
/// The tower: cells, metres between them, radius of a fan's outlet, its height, the fan's rpm and the air it moves, m3/s.
pub const TOWER: [f64; 6] = [5.0, 14.6, 5.28, 15.4, 117.0, 700.0];
/// Points along the plume, and the age of the last, s.
pub const POINTS: usize = 28;
pub const OLDEST: f64 = 80.0;

const R: f64 = 8.314_462_6;
const G: f64 = 9.81;
const TICK: f64 = 1.0 / 240.0;

/* ---------- The gas ---------- */

/// Enthalpies of methane, oxygen, nitrogen, carbon dioxide and steam, J/kg from the elements at 298 K, every ten kelvin.
struct Bank {
    table: [Vec<f64>; 5],
    lower: f64,
}
/// Mass of each of the five in a kilogram of gas.
type Mix = [f64; 5];
const SLOTS: [usize; 5] = [SLOT_CH4, SLOT_O2, SLOT_N2, SLOT_CO2, SLOT_H2O];
const MOLAR: [f64; 5] = [0.016_043, 0.031_998, 0.028_014, 0.044_009, 0.018_015];
const COLDEST: f64 = 250.0;
const GRID: f64 = 10.0;

impl Bank {
    fn new() -> Result<Self, Refused> {
        let refused = |e: fs_gas::burner::BurnerError| format!("{e:?}");
        let bank = BurnerThermochemBank::new().map_err(refused)?;
        let mut table: [Vec<f64>; 5] = Default::default();
        for (rows, slot) in table.iter_mut().zip(SLOTS) {
            let mut only = [0.0; KITCHEN_GAS_SPECIES_COUNT];
            only[slot] = 1.0;
            for i in 0..=195_u32 {
                rows.push(
                    bank.specific_enthalpy_janaf_j_kg(COLDEST + GRID * f64::from(i), &only)
                        .map_err(refused)?,
                );
            }
        }
        let lower = bank
            .lhv_j_kg(&BurnerFuel::Methane.mass_fractions())
            .map_err(refused)?;
        Ok(Self { table, lower })
    }
    /// Enthalpy and heat capacity of a mixture at `t` kelvin.
    fn at(&self, t: f64, mix: &Mix) -> (f64, f64) {
        let place = ((t - COLDEST) / GRID).clamp(0.0, 194.999);
        let i = place as usize;
        let u = place - i as f64;
        let (mut h, mut c) = (0.0, 0.0);
        for (rows, y) in self.table.iter().zip(mix) {
            h += y * (rows[i] + (rows[i + 1] - rows[i]) * u);
            c += y * (rows[i + 1] - rows[i]) / GRID;
        }
        (h, c)
    }
    /// Temperature after the pressure changes by `ratio`: down through a turbine or up through a compressor.
    fn work(&self, mut t: f64, ratio: f64, mix: &Mix) -> f64 {
        let n = 60;
        let part = ratio.ln() / f64::from(n);
        let r = R * mix.iter().zip(MOLAR).map(|(y, m)| y / m).sum::<f64>();
        for _ in 0..n {
            // The heat capacity half way through the step.
            let slope = |t: f64| {
                let c = self.at(t, mix).1;
                if part > 0.0 {
                    r / (STEP_UP * c)
                } else {
                    r * STEP_DOWN / c
                }
            };
            let middle = t * (slope(t) * part / 2.0).exp();
            t *= (slope(middle) * part).exp();
        }
        t
    }
    /// Fuel for each kilogram of air that brings it from `cold` to `hot` with all of it burnt, and the gas that results.
    fn burn(&self, cold: f64, hot: f64, air: &Mix) -> (f64, Mix) {
        // Fuel arrives heated to 460 K; half a percent of its heat is lost through the casing.
        let fuel = self.at(460.0, &[1.0, 0.0, 0.0, 0.0, 0.0]).0 - 0.005 * self.lower;
        // The air goes through; each kilogram of fuel swaps some of its oxygen for products. That makes the balance a
        // straight line in the fuel.
        let made = self.at(hot, &burnt_only()).0;
        let f = (self.at(hot, air).0 - self.at(cold, air).0) / (fuel - made);
        (f, burnt(f, air))
    }
}
/// What a kilogram of methane adds to the air that burns it: oxygen taken away, carbon dioxide and steam put in.
fn burnt_only() -> Mix {
    let [ch4, o2, _, co2, h2o] = MOLAR;
    [0.0, -2.0 * o2 / ch4, 0.0, co2 / ch4, 2.0 * h2o / ch4]
}
fn burnt(f: f64, air: &Mix) -> Mix {
    let add = burnt_only();
    std::array::from_fn(|i| (air[i] + f * add[i]) / (1.0 + f))
}

/// The turbine running steadily at a given air flow and firing temperature.
#[derive(Clone, Copy, Default)]
struct Cycle {
    /// Shaft power after the generator, W; fuel, kg/s; exhaust, kg/s and K.
    power: f64,
    fuel: f64,
    gas: f64,
    exhaust: f64,
    /// Air leaving the compressor, K, and the pressure there, Pa.
    squeezed: f64,
    pressure: f64,
    /// Heat the boiler takes, W, and what the steam makes of it.
    heat: f64,
    steam: f64,
    mix: Mix,
}
/// The most air the compressor takes on a day: always the same volume.
fn most([t, p]: [f64; 2]) -> f64 {
    FULL[0] * p / RATED[1] * RATED[0] / t
}
fn cycle(bank: &Bank, air: &Mix, [cold, outside]: [f64; 2], flow: f64, fire: f64) -> Cycle {
    let [rated, ratio, hottest] = FULL;
    // The first nozzles are choked, so the pressure they need follows the flow and the root of its temperature.
    let pressure = ratio * RATED[1] * flow / rated * (fire / hottest).sqrt();
    let ratio = pressure / outside;
    let squeezed = bank.work(cold, ratio, air);
    let (f, mix) = bank.burn(squeezed, fire, air);
    let gas = flow * (1.0 + f);
    // Four percent of the pressure goes in the cans, three in the boiler and inlet.
    let exhaust = bank.work(fire, 1.0 / (ratio * 0.96 * 0.97), &mix);
    let made = gas * (bank.at(fire, &mix).0 - bank.at(exhaust, &mix).0);
    let taken = flow * (bank.at(squeezed, air).0 - bank.at(cold, air).0);
    let heat = gas * (bank.at(exhaust, &mix).0 - bank.at(STACK_T, &mix).0);
    // What that heat could do at best, given up between the two temperatures to surroundings at the day's.
    let mean = (exhaust - STACK_T) / (exhaust / STACK_T).ln();
    Cycle {
        power: GENERATOR * (made - taken),
        fuel: flow * f,
        gas,
        exhaust,
        squeezed,
        pressure,
        heat,
        steam: STEAM * heat * (1.0 - cold / mean),
        mix,
    }
}

/* ---------- Damp air ---------- */

const CP_AIR: f64 = 1_006.0;
const CP_STEAM: f64 = 1_860.0;
const BOIL: f64 = 2.501e6;

/// Water that a kilogram of dry air can hold as vapour at `t` kelvin (Magnus's formula over water).
fn holds(t: f64) -> f64 {
    let c = t - 273.15;
    let e = 611.2 * (17.62 * c / (243.12 + c)).exp();
    0.622 * e / (PRESSURE - e).max(1.0)
}
/// Enthalpy per kilogram of dry air, from water and air at 0 C.
fn damp(t: f64, vapour: f64) -> f64 {
    CP_AIR * (t - 273.15) + vapour * (BOIL + CP_STEAM * (t - 273.15))
}
/// Temperature, vapour and droplets of air that carries `water` and `h`, with neither more vapour than it can hold.
fn settle(h: f64, water: f64) -> (f64, f64, f64) {
    let dry = 273.15 + (h - water * BOIL) / (CP_AIR + water * CP_STEAM);
    if holds(dry) >= water {
        return (dry, water, 0.0);
    }
    // Some condenses and warms the rest: find where vapour and heat agree.
    let (mut low, mut high) = (dry, dry + 60.0);
    for _ in 0..40 {
        let t = 0.5 * (low + high);
        let v = holds(t).min(water);
        if damp(t, v) + (water - v) * 4_186.0 * (t - 273.15) > h {
            high = t;
        } else {
            low = t;
        }
    }
    let t = 0.5 * (low + high);
    let v = holds(t).min(water);
    (t, v, water - v)
}
fn density(t: f64, vapour: f64, drops: f64) -> f64 {
    // Vapour is lighter than air by 0.608 of its share; droplets only add their weight.
    PRESSURE / (287.05 * t * (1.0 + 0.608 * vapour)) * (1.0 + drops)
}

/// A plume at one age: how far downwind and up, its radius, m, and grams of droplets in a cubic metre where it is cloudiest.
#[derive(Clone, Copy, Default)]
pub struct Puff {
    pub along: f64,
    pub up: f64,
    pub radius: f64,
    pub cloud: f64,
}
/// Where a plume starts: radius and height of the mouth, upward speed, temperature, water, and how many stand in a row
/// and how far apart, for plumes that run together.
#[derive(Clone, Copy)]
struct Mouth {
    radius: f64,
    height: f64,
    speed: f64,
    t: f64,
    water: f64,
    row: f64,
    apart: f64,
}
/// Follows a plume through a wind of `wind` m/s at 10 m. The mass, momentum, heat and water it carries grow by the air
/// drawn in through its side: 0.11 of its speed along itself and 0.6 of the wind across it (Hoult, Fay and Forney 1969).
/// The air is well mixed, as it is on a fair afternoon, so it cools by 1 K in every 102 m. The numbers carried are
/// averages over the plume's width. Its middle holds twice the average's share of what left the mouth, up to all of it,
/// and from there to the edge lies every thinner mixture. The droplets reported are those of the cloudiest of them.
fn plume(m: Mouth, wind: f64) -> [Puff; POINTS] {
    let wet = HUMID * holds(AIR_T);
    let blow = |y: f64| wind * ((y.max(1.0) / 0.25).ln() / (10.0_f64 / 0.25).ln()).max(0.2);
    // Heat is counted with height, so that rising alone changes nothing.
    let outside = damp(AIR_T, wet);
    let inside = damp(m.t, m.water) + G * m.height;
    let mut mass = density(m.t, m.water, 0.0) * PI * m.radius * m.radius * m.speed;
    let first = mass;
    let mut push = [0.0, mass * m.speed];
    let mut heat = mass * inside;
    let mut water = mass * m.water;
    let (mut x, mut y, mut age) = (0.0, m.height, 0.0);
    let mut out = [Puff::default(); POINTS];
    let mut next = 0;
    while next < POINTS {
        let (u, v) = (push[0] / mass, push[1] / mass);
        let speed = u.hypot(v).max(0.05);
        let w = water / mass;
        let (t, vapour, drops) = settle(heat / mass - G * y, w);
        let rho = density(t, vapour, drops);
        let radius = (mass / (rho * PI * speed)).sqrt();
        if age >= when(next) - 1.0e-9 {
            let middle = (2.0 * first / mass).min(1.0);
            let cloud = (1..=16_u32).fold(0.0_f64, |most, i| {
                let share = middle * f64::from(i) / 16.0;
                let (t, vapour, drops) = settle(
                    outside + share * (inside - outside) - G * y,
                    wet + share * (m.water - wet),
                );
                most.max(1_000.0 * density(t, vapour, drops) * drops)
            });
            out[next] = Puff {
                along: x,
                up: y,
                radius,
                cloud,
            };
            next += 1;
            continue;
        }
        let here = AIR_T - G / CP_AIR * y;
        let round = density(here, wet, 0.0);
        let ua = blow(y);
        let (c, s) = (u / speed, v / speed);
        // Plumes that touch their neighbours draw air only through the sides that are left.
        let share = if radius * 2.0 <= m.apart || m.row <= 1.0 {
            1.0
        } else {
            1.0 / m.row + (1.0 - 1.0 / m.row) * (m.apart / (PI * radius)).min(1.0)
        };
        let drawn =
            TAU * radius * share * round * (0.11 * (speed - ua * c).abs() + 0.6 * (ua * s).abs());
        // Short steps while it is young, never past the next point.
        let step = (0.01 + 0.004 * age).min(when(next) - age);
        let ds = speed * step;
        let dm = drawn * ds;
        push[0] += ua * dm;
        push[1] += G * (round - rho) * PI * radius * radius * ds;
        heat += outside * dm;
        water += wet * dm;
        mass += dm;
        x += u * step;
        y += v * step;
        age += step;
    }
    out
}
/// Age of the plume's `k`th point: close together where it leaves, further apart as it slows.
pub fn when(k: usize) -> f64 {
    OLDEST * (k as f64 / (POINTS - 1) as f64).powf(1.7)
}

/* ---------- The plant ---------- */

pub struct Plant {
    bank: Bank,
    air: Mix,
    /// Controls: share of full power asked of the turbine, and the wind at ten metres.
    load: f64,
    wind: f64,
    /// Air flow and firing temperature that make that power, and as the vanes and the fuel valve have them.
    goal: (f64, f64),
    flow: f64,
    fire: f64,
    now: Cycle,
    full: f64,
    /// Rotor's lead on the grid, rad, and its rate; turns of the rotor and of the fans.
    lead: f64,
    rate: f64,
    turned: f64,
    fan: f64,
    steam: f64,
    heat: f64,
    tower: [Puff; POINTS],
    stack: [Puff; POINTS],
    warm: f64,
    since: f64,
    left: f64,
    board: Board,
}
const CONTROLS: [&str; 2] = ["load", "wind"];

impl Plant {
    pub fn new() -> Result<Self, Refused> {
        let bank = Bank::new()?;
        let y = dry_air_mass_fractions();
        let air: Mix = std::array::from_fn(|i| y[SLOTS[i]]);
        let flow = most(TODAY);
        let now = cycle(&bank, &air, TODAY, flow, FULL[2]);
        let mut p = Self {
            bank,
            air,
            load: 1.0,
            wind: 4.0,
            goal: (flow, FULL[2]),
            flow,
            fire: FULL[2],
            now,
            full: now.power,
            lead: (1.0 / PULL_OUT).asin(),
            rate: 0.0,
            turned: 0.0,
            fan: 0.0,
            steam: now.steam,
            heat: now.heat,
            tower: [Puff::default(); POINTS],
            stack: [Puff::default(); POINTS],
            warm: 0.0,
            since: 0.0,
            left: 0.0,
            board: Board::default(),
        };
        p.rise();
        p.report();
        Ok(p)
    }
    /// The air flow and firing temperature that make `share` of full power: vanes close first, to seven tenths of the
    /// air, and then the fire is turned down.
    fn aim(&self, share: f64) -> (f64, f64) {
        let (most, hottest) = (most(TODAY), FULL[2]);
        let want = share * self.full;
        let find = |low: f64, high: f64, made: &dyn Fn(f64) -> f64| {
            let (mut a, mut b) = (low, high);
            for _ in 0..24 {
                let m = 0.5 * (a + b);
                if made(m) < want {
                    a = m;
                } else {
                    b = m;
                }
            }
            0.5 * (a + b)
        };
        let least = 0.7 * most;
        if cycle(&self.bank, &self.air, TODAY, least, hottest).power <= want {
            let flow = find(least, most, &|f| {
                cycle(&self.bank, &self.air, TODAY, f, hottest).power
            });
            return (flow, hottest);
        }
        let fire = find(1_050.0, hottest, &|t| {
            cycle(&self.bank, &self.air, TODAY, least, t).power
        });
        (least, fire)
    }
    /// The air each cell of the tower blows out, and both plumes from there.
    fn rise(&mut self) {
        let [cells, apart, radius, height, _, moved] = TOWER;
        let wet = HUMID * holds(AIR_T);
        let reject = (self.heat - self.steam) / cells;
        let through = density(AIR_T, wet, 0.0) * moved;
        let h = damp(AIR_T, wet) + reject / through;
        // Air leaves as damp as it can be.
        let (mut low, mut high) = (AIR_T - 5.0, AIR_T + 60.0);
        for _ in 0..40 {
            let t = 0.5 * (low + high);
            if damp(t, holds(t)) > h {
                high = t;
            } else {
                low = t;
            }
        }
        self.warm = 0.5 * (low + high);
        self.tower = plume(
            Mouth {
                radius,
                height,
                speed: moved / (PI * radius * radius),
                t: self.warm,
                water: holds(self.warm),
                row: cells,
                apart,
            },
            self.wind,
        );
        let [radius, height] = STACK;
        // Steam from the fire is counted against the dry rest of the gas.
        let steam = self.now.mix[4] / (1.0 - self.now.mix[4]) + wet;
        let rho = density(STACK_T, steam, 0.0);
        self.stack = plume(
            Mouth {
                radius,
                height,
                speed: self.now.gas / (rho * PI * radius * radius),
                t: STACK_T,
                water: steam,
                row: 1.0,
                apart: 0.0,
            },
            self.wind,
        );
    }
    fn report(&mut self) {
        let mut b = std::mem::take(&mut self.board);
        b.start();
        let grid = TAU * HERTZ;
        b.put("rpm", (grid + self.rate) * 60.0 / TAU);
        // How far the shaft has turned, and the slowed turn the page shows.
        b.put("shaft", self.turned % TAU);
        b.put("shown", (self.turned / SLOWED) % TAU);
        b.put("lead", self.lead);
        b.put("fan", self.fan % TAU);
        b.put("flow", self.flow);
        b.put("ratio", self.now.pressure / PRESSURE);
        b.put("squeezed", self.now.squeezed);
        b.put("fire", self.fire);
        b.put("exhaust", self.now.exhaust);
        b.put("fuel", self.now.fuel);
        // Dekatherms an hour, by the gas's higher heating value: the lower, and the heat of the steam it makes.
        let higher = self.bank.lower + 2.0 * MOLAR[4] / MOLAR[0] * 2.442e6;
        b.put("dth", self.now.fuel * higher * 3_600.0 / 1.055_056e9);
        b.put("gas", self.now.power / 1.0e6);
        b.put("steam", self.steam / 1.0e6);
        b.put("reject", (self.heat - self.steam) / 1.0e6);
        b.put("warm", self.warm);
        for (k, p) in self.tower.iter().enumerate() {
            b.put(format_args!("p{k}.along"), p.along);
            b.put(format_args!("p{k}.up"), p.up);
            b.put(format_args!("p{k}.radius"), p.radius);
            b.put(format_args!("p{k}.cloud"), p.cloud);
        }
        b.put(
            "smoke",
            self.stack.iter().map(|p| p.cloud).fold(0.0, f64::max),
        );
        self.board = b;
    }
}

impl Machine for Plant {
    fn controls(&self) -> Vec<String> {
        CONTROLS.map(String::from).to_vec()
    }
    fn channels(&self) -> Vec<String> {
        self.board.names()
    }
    fn set(&mut self, control: usize, value: f64) {
        match control {
            0 => {
                self.load = value.clamp(0.4, 1.0);
                self.goal = self.aim(self.load);
            }
            1 => {
                self.wind = value.clamp(0.5, 18.0);
                self.since = f64::MAX;
            }
            _ => {}
        }
    }
    fn step(&mut self, dt: f64) -> Result<(), Refused> {
        let dt = dt.clamp(0.0, 0.25);
        // The vanes and the fuel valve chase what the load asks for, no faster than their rams can move.
        let (flow, fire) = self.goal;
        let toward = |now: f64, want: f64, fastest: f64| {
            now + ((want - now) * (1.0 - (-dt / 0.6).exp())).clamp(-fastest * dt, fastest * dt)
        };
        self.flow = toward(self.flow, flow, 12.0);
        self.fire = toward(self.fire, fire, 25.0);
        self.now = cycle(&self.bank, &self.air, TODAY, self.flow, self.fire);
        // Tubes and drums take a minute and a half to follow the exhaust.
        let slow = 1.0 - (-dt / 90.0).exp();
        self.heat += (self.now.heat - self.heat) * slow;
        self.steam += (self.now.steam - self.steam) * slow;
        // The rotor: driven by the gas, held by the field.
        let grid = TAU * HERTZ;
        self.left += dt;
        while self.left >= TICK {
            let net = self.now.power / self.full - PULL_OUT * self.lead.sin();
            self.rate +=
                (grid / (2.0 * STORED) * net - DAMPERS / (2.0 * STORED) * self.rate) * TICK;
            self.lead += self.rate * TICK;
            self.turned += (grid + self.rate) * TICK;
            self.fan += TOWER[4] * TAU / 60.0 * TICK;
            self.left -= TICK;
        }
        self.since += dt;
        if self.since > 0.5 {
            self.since = 0.0;
            self.rise();
        }
        self.report();
        Ok(())
    }
    fn out(&self) -> &[f64] {
        self.board.values()
    }
}

/// How much slower the rotor is shown, the tower's numbers, then the ages of the plume's points.
pub fn layout() -> Vec<f64> {
    let mut out = vec![SLOWED];
    out.extend(TOWER);
    out.extend((0..POINTS).map(when));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(p: &Plant, name: &str) -> f64 {
        let at = p
            .channels()
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("no channel {name}"));
        p.out()[at]
    }

    #[test]
    fn full_load_matches_the_makers_sheet() {
        let p = Plant::new().unwrap();
        let rated = cycle(&p.bank, &p.air, RATED, FULL[0], FULL[2]);
        let gas = rated.power / 1.0e6;
        let share = rated.power / (rated.fuel * p.bank.lower);
        assert!((gas - 239.0).abs() < 12.0, "{gas} MW against 239");
        assert!((share - 0.385).abs() < 0.012, "{share} against 0.385");
        // Both turbines together: such plants are sold at 57 to 61 percent.
        let whole = (rated.power + rated.steam) / (rated.fuel * p.bank.lower);
        assert!((0.57..0.62).contains(&whole), "{whole}");
    }

    #[test]
    fn a_cold_day_makes_more_power() {
        let p = Plant::new().unwrap();
        // The same volume of air is heavier and takes less work to squeeze.
        let at = |t: f64| cycle(&p.bank, &p.air, [t, RATED[1]], most([t, RATED[1]]), FULL[2]).power;
        assert!(at(273.15) > 1.05 * at(288.15) && at(303.15) < 0.95 * at(288.15));
    }

    #[test]
    fn heat_in_is_power_and_heat_out() {
        let p = Plant::new().unwrap();
        let (bank, now) = (&p.bank, p.now);
        let fuel = now.fuel * (bank.at(460.0, &[1.0, 0.0, 0.0, 0.0, 0.0]).0 - 0.005 * bank.lower);
        let into = p.flow * bank.at(AIR_T, &p.air).0 + fuel;
        let out = now.gas * bank.at(now.exhaust, &now.mix).0 + now.power / GENERATOR;
        assert!(
            (into - out).abs() < 1.0e-6 * now.power,
            "{into} in, {out} out"
        );
        // No atom is lost in the fire.
        assert!(
            (now.mix.iter().sum::<f64>() - 1.0).abs() < 1.0e-9,
            "{:?}",
            now.mix
        );
    }

    #[test]
    fn the_rotor_keeps_step_with_the_grid_through_a_change_of_load() {
        let mut p = Plant::new().unwrap();
        for _ in 0..300 {
            p.step(1.0 / 30.0).unwrap();
        }
        assert!(
            (read(&p, "rpm") - 3_600.0).abs() < 0.05,
            "{}",
            read(&p, "rpm")
        );
        let before = read(&p, "lead");
        p.set(0, 0.6);
        let mut worst = 0.0_f64;
        for _ in 0..3_000 {
            p.step(1.0 / 30.0).unwrap();
            worst = worst.max((read(&p, "rpm") - 3_600.0).abs());
        }
        assert!(worst < 6.0, "swung by {worst} rpm");
        assert!(read(&p, "lead") < before);
        let share = read(&p, "gas") * 1.0e6 / p.full;
        assert!((share - 0.6).abs() < 0.01, "{share} of full power");
    }

    #[test]
    fn the_tower_steams_and_the_stack_does_not() {
        let p = Plant::new().unwrap();
        // Gas turbine exhaust is hot and fairly dry: on a mild day it leaves nothing to see.
        assert!(read(&p, "smoke") < 1.0e-3, "{} g/m3", read(&p, "smoke"));
        let cloud: Vec<f64> = p.tower.iter().map(|q| q.cloud).collect();
        let thick = cloud.iter().copied().fold(0.0, f64::max);
        assert!((0.05..5.0).contains(&thick), "{thick} g/m3 at most");
        assert!(
            p.tower[POINTS - 1].cloud < 0.2 * thick,
            "it dries out: {cloud:?}"
        );
    }

    #[test]
    fn plumes_rise_and_spread_and_a_wind_lays_them_down() {
        let mut p = Plant::new().unwrap();
        let end = |p: &Plant| p.tower[POINTS - 1];
        for w in p.tower.windows(2) {
            assert!(w[1].radius > w[0].radius * 0.95 && w[1].along >= w[0].along);
        }
        let calm = end(&p).up;
        assert!(calm > TOWER[3] + 30.0, "{calm} m");
        p.set(1, 12.0);
        p.step(0.1).unwrap();
        assert!(end(&p).up < calm, "{} m against {calm}", end(&p).up);
    }

    #[test]
    fn a_plume_with_nothing_to_lift_it_keeps_its_push() {
        // Air like that around it, blown up into still air: its momentum has nowhere to go.
        let wet = HUMID * holds(AIR_T);
        let m = Mouth {
            radius: 2.0,
            height: 0.0,
            speed: 10.0,
            t: AIR_T,
            water: wet,
            row: 1.0,
            apart: 0.0,
        };
        let p = plume(m, 0.0);
        // A jet spreads by about a tenth of its length on each side, and slows as it spreads.
        let last = p[POINTS / 2];
        let spread = (last.radius - 2.0) / last.up;
        assert!((0.15..0.3).contains(&spread), "{spread} at {} m", last.up);
    }
}
