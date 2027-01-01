//! Flow and pressure in the national gas network, for the map on franken-pipelines.com.
//!
//! The page hands over the network that `web/scripts/national/build.py` packed. This crate solves it, sets its pressures,
//! and moves it through time as the reader shuts lines and stops stations. Sparse linear algebra is FrankenSim's
//! (`fs-sparse`); friction is Churchill's formula; storage is the gas the pipes hold.
//!
//! **Calling convention.** No wasm-bindgen. [`exports::fl_room`] gives space for the numbers, [`exports::fl_open`] reads
//! them, and [`exports::fl_out`] points at a result. A negative return is a refusal, and the text buffer says why.
#![deny(unsafe_code)]

pub mod net;
pub mod pipe;
pub mod wave;

use net::{Border, Net, Refused};
use pipe::{Gas, Run};
use std::sync::{Mutex, MutexGuard, PoisonError};
use wave::{Liquid, Piece, Place, Take, Wave};

/// Numbers for each run and each place, in the order the page sends them.
const RUN: usize = 8;
const PLACE: usize = 5;
/// And for each run over each border.
const OVER: usize = 3;
/// A mechanical horsepower, W.
const HORSE: f64 = 745.699_87;

/// Reads a network: gas (zrt, rho, mu, rough), then a, b, k, volume, bore, pipes, starting flow and drive of every run,
/// then height, amount put in, one more than the listed horsepower of a station there, or 0 for none, the most that it may hold in
/// lb/in², and the most that wells, stations and regulators fill it to, or 0 where that is the same, for every place. Then as many times as a
/// run goes over a border whose lines have only so much room: the border, counted from 0, the run counted from 1, below nothing where a to b is
/// the way back over it, and the border's room in m³/s.
pub fn read(places: usize, runs: usize, v: &[f64]) -> Result<Net, Refused> {
    let end = 4 + runs * RUN + places * PLACE;
    if v.len() < end || !(v.len() - end).is_multiple_of(OVER) {
        return Err(format!("{} numbers don't describe {places} places and {runs} runs", v.len()));
    }
    let gas = Gas { zrt: v[0], rho: v[1], mu: v[2], rough: v[3] };
    if [gas.zrt, gas.rho, gas.mu, gas.rough].iter().any(|x| !x.is_finite() || *x <= 0.0) {
        return Err("the gas has no usable properties".into());
    }
    let column = |k: usize| &v[4 + k * runs..4 + (k + 1) * runs];
    let whole = |x: f64| if x >= 0.0 && x < places as f64 && x.fract() == 0.0 { Ok(x as usize) } else { Err(format!("{x} is no place in the network")) };
    let mut list = Vec::with_capacity(runs);
    for i in 0..runs {
        list.push(Run { a: whole(column(0)[i])?, b: whole(column(1)[i])?, k: column(2)[i], volume: column(3)[i], bore: column(4)[i], pipes: column(5)[i] });
    }
    let flow = column(6).to_vec();
    let at = 4 + runs * RUN;
    let place = |k: usize| v[at + k * places..at + (k + 1) * places].to_vec();
    let mut borders: Vec<Border> = Vec::new();
    for row in v[end..].chunks(OVER) {
        let (g, run) = (row[0], row[1].abs());
        if g == borders.len() as f64 {
            borders.push(Border { runs: Vec::new(), room: row[2] });
        }
        if borders.is_empty() || g != (borders.len() - 1) as f64 || !(1.0..=runs as f64).contains(&run) || run.fract() != 0.0 {
            return Err(format!("run {run} over border {g} is out of turn"));
        }
        borders[g as usize].runs.push((run as usize - 1, row[1].signum()));
    }
    let mut net = Net::bounded(gas, list, place(0), place(1), place(2).iter().map(|s| *s > 0.0).collect(), borders)?;
    if column(7).iter().any(|v| !v.is_finite()) {
        return Err("a run's drive isn't a number".into());
    }
    net.drive.copy_from_slice(column(7));
    net.listed = place(2).iter().map(|s| (s - 1.0).max(0.0) * HORSE).collect();
    net.top = place(3).iter().map(|p| p * net::PSI).collect();
    if net.top.iter().any(|p| !p.is_finite() || *p <= 0.0) {
        return Err("a place has no most that it may hold".into());
    }
    net.brim = place(4).iter().map(|p| if *p == 0.0 { f64::INFINITY } else { p * net::PSI }).collect();
    if (0..places).any(|i| net.brim[i].is_nan() || net.brim[i] < net.top[i] / net::RATIO) {
        return Err("a place is filled to less than half of what it may hold".into());
    }
    net.began.copy_from_slice(&flow);
    net.flow = flow;
    Ok(net)
}

/// Numbers before the pieces of a line, and for each piece.
const LINE: usize = 8;
const PIECE: usize = 7;

/// Reads a line with a valve shutting on it, and follows the wave: rho, mu, sound, rough, then the time the valve takes, the
/// step, the time to follow and the time between pictures. Then a, b, length, bore, pipes, speed and marks of every piece, and
/// for every place 0 where lines meet, 1 where one goes on, 2 for a tank, 3 before the valve and 4 after it.
pub fn shut(places: usize, pieces: usize, v: &[f64]) -> Result<Wave, Refused> {
    if v.len() != LINE + pieces * PIECE + places {
        return Err(format!("{} numbers don't describe {places} places and {pieces} pieces", v.len()));
    }
    let column = |k: usize| &v[LINE + k * pieces..LINE + (k + 1) * pieces];
    let whole = |x: f64| if (0.0..1e6).contains(&x) && x.fract() == 0.0 { Ok(x as usize) } else { Err(format!("{x} is no count or place")) };
    let mut list = Vec::with_capacity(pieces);
    for i in 0..pieces {
        let [a, b, length, bore, pipes, speed, marks] = [0, 1, 2, 3, 4, 5, 6].map(|k| column(k)[i]);
        list.push(Piece { a: whole(a)?, b: whole(b)?, length, bore, pipes, speed, marks: whole(marks)? });
    }
    let stands = v[LINE + pieces * PIECE..].iter().map(|k| match whole(*k)? {
        0 => Ok(Place::Joint),
        1 => Ok(Place::On),
        2 => Ok(Place::Tank),
        3 => Ok(Place::Before),
        4 => Ok(Place::After),
        k => Err(format!("{k} is no kind of place")),
    });
    let stands = stands.collect::<Result<Vec<_>, Refused>>()?;
    wave::follow(&Liquid { rho: v[0], mu: v[1], sound: v[2] }, v[3], &list, &stands, &Take { shut: v[4], step: v[5], length: v[6], frame: v[7] })
}

#[derive(Default)]
struct Desk {
    room: Vec<f64>,
    net: Option<Net>,
    wave: Option<Wave>,
    out: Vec<f64>,
    text: String,
}
static DESK: Mutex<Option<Desk>> = Mutex::new(None);

fn desk() -> MutexGuard<'static, Option<Desk>> {
    let mut d = DESK.lock().unwrap_or_else(PoisonError::into_inner);
    d.get_or_insert_with(Desk::default);
    d
}

/// Runs `f` on the open network and turns a refusal into −1 with its reason in the text buffer.
fn with(f: impl FnOnce(&mut Net) -> Result<f64, Refused>) -> f64 {
    let mut d = desk();
    let d = d.as_mut().expect("the desk was just made");
    let said = match d.net.as_mut() {
        Some(net) => f(net),
        None => Err("no network is open".into()),
    };
    said.unwrap_or_else(|why| {
        d.text = why;
        -1.0
    })
}

/// The page's calls.
#[allow(unsafe_code)]
pub mod exports {
    use super::{Desk, desk, net, read, shut, with};

    /// Space for `n` numbers, to be filled before [`fl_open`].
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_room(n: usize) -> *mut f64 {
        let mut d = desk();
        let d = d.get_or_insert_with(Desk::default);
        d.room = vec![0.0; n];
        d.room.as_mut_ptr()
    }

    /// Opens the network in the room, balances it and sets its pressures. Returns the rounds it took.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_open(places: usize, runs: usize) -> f64 {
        {
            let mut d = desk();
            let d = d.get_or_insert_with(Desk::default);
            let room = std::mem::take(&mut d.room);
            match read(places, runs, &room) {
                Ok(n) => d.net = Some(n),
                Err(why) => {
                    d.net = None;
                    d.text = why;
                    return -1.0;
                }
            }
        }
        with(|n| {
            let r = n.balance()?;
            n.pressurise()?;
            Ok(r.rounds as f64)
        })
    }

    /// Back to the year's own flows, with everything open and running.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_reset() -> f64 {
        with(|n| n.reset().map(|r| r.rounds as f64))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn fl_step(seconds: f64) -> f64 {
        with(|n| n.step(seconds).map(|r| r.rounds as f64))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn fl_shut(run: usize, shut: u32) -> f64 {
        with(|n| {
            if run >= n.runs.len() {
                return Err(format!("there is no run {run}"));
            }
            n.shut(run, shut != 0);
            Ok(0.0)
        })
    }

    /// Stops (1) or starts (0) the compressors delivering into a place. Returns how many there are.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_stop(place: usize, off: u32) -> f64 {
        with(|n| Ok(n.stop(place, off != 0) as f64))
    }

    /// Follows the wave of a valve shutting on the line in the room. See [`crate::shut`]. Returns the pictures in the film.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_wave(places: usize, pieces: usize) -> f64 {
        let mut d = desk();
        let d = d.get_or_insert_with(Desk::default);
        let room = std::mem::take(&mut d.room);
        match shut(places, pieces, &room) {
            Ok(w) => {
                let frames = w.frames as f64;
                d.out = vec![w.jump, w.sound, w.half.unwrap_or(0.0)];
                d.wave = Some(w);
                frames
            }
            Err(why) => {
                d.wave = None;
                d.text = why;
                -1.0
            }
        }
    }

    /// Points at the last wave: 0 its jump (Pa), its speed (m/s) and how far it goes before losing half its height (m, 0 if it
    /// never does), 1 its film.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_waved(which: u32) -> *const f64 {
        let mut d = desk();
        let d = d.get_or_insert_with(Desk::default);
        match (which, d.wave.as_ref()) {
            (_, None) => std::ptr::null(),
            (0, _) => d.out.as_ptr(),
            (_, Some(w)) => w.film.as_ptr(),
        }
    }

    /// Scales every delivery: 1 for the year's average.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_need(scale: f64) -> f64 {
        with(|n| {
            if !(0.0..=5.0).contains(&scale) {
                return Err("deliveries can be scaled from 0 to 5".into());
            }
            n.need = scale;
            Ok(0.0)
        })
    }

    /// Points at a result: 0 flow of each run, 1 pressure at each place, 2 share served at each place, 3 compressor
    /// power in each run, 4 totals (gas held, share delivered, all compressor power, stations supposed), 5 power of the
    /// station at each place, 6 what the lines over each border carry between them, m³/s, forward or, below nothing, back.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_out(which: u32) -> *const f64 {
        let mut d = desk();
        let d = d.get_or_insert_with(Desk::default);
        let Some(n) = d.net.as_ref() else { return std::ptr::null() };
        let power = || (0..n.runs.len()).map(|i| n.power(i));
        d.out = match which {
            0 => n.flow.clone(),
            1 => n.pressure.clone(),
            2 => n.served.clone(),
            3 => power().collect(),
            5 => n.working(),
            6 => (0..n.borders.len()).map(|g| n.over(g, &n.flow)).collect(),
            _ => vec![n.pack(), n.delivered(), power().sum(), n.supposed as f64],
        };
        d.out.as_ptr()
    }

    /// Pressure lost by a liquid along one pipe, Pa. See [`crate::pipe::liquid_loss`].
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_liquid(q: f64, bore: f64, rough: f64, length: f64, rho: f64, mu: f64, from: f64, to: f64) -> f64 {
        crate::pipe::liquid_loss(q, bore, rough, length, rho, mu, from, to)
    }

    /// The pressures the model works between, Pa: 0 what stations restore, 1 the lowest before one.
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_limit(which: u32) -> f64 {
        if which == 0 { net::TOP } else { net::BOTTOM }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn fl_text() -> *const u8 {
        desk().get_or_insert_with(Desk::default).text.as_ptr()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn fl_text_len() -> usize {
        desk().get_or_insert_with(Desk::default).text.len()
    }
}
