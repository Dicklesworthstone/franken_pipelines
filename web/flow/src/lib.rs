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

use net::{Net, Refused};
use pipe::{Gas, Run};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Numbers for each run and each place, in the order the page sends them.
const RUN: usize = 8;
const PLACE: usize = 3;

/// Reads a network: gas (zrt, rho, mu, rough), then a, b, k, volume, bore, pipes, starting flow and drive of every run,
/// then height, amount put in and whether a station stands there for every place.
pub fn read(places: usize, runs: usize, v: &[f64]) -> Result<Net, Refused> {
    if v.len() != 4 + runs * RUN + places * PLACE {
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
    let mut net = Net::new(gas, list, place(0), place(1), place(2).iter().map(|s| *s > 0.0).collect())?;
    if column(7).iter().any(|v| !v.is_finite()) {
        return Err("a run's drive isn't a number".into());
    }
    net.drive.copy_from_slice(column(7));
    net.began.copy_from_slice(&flow);
    net.flow = flow;
    Ok(net)
}

#[derive(Default)]
struct Desk {
    room: Vec<f64>,
    net: Option<Net>,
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
    use super::{Desk, desk, net, read, with};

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
    /// power in each run, 4 totals (gas held, share delivered, all compressor power, stations supposed).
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
