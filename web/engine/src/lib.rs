//! The franken-pipelines.com figures' bridge to FrankenPipelines' own kernels, compiled to
//! `wasm32-unknown-unknown`.
//!
//! Nothing here re-implements a kernel. Each operation parses the page's numbers, calls the
//! repository's crate and writes that crate's answer, or its refusal, as JSON.
//!
//! **Calling convention.** No wasm-bindgen and no external crates. JS asks [`exports::fp_in`] for a
//! buffer, writes one UTF-8 request into it (the operation's name, then one argument per line), and
//! calls [`exports::fp_run`]. Status 0 means the output buffer holds an answer; 1 means it holds a
//! refusal the kernel raised; -1 means the request itself was malformed.
#![deny(unsafe_code)]
#![cfg_attr(feature = "terminal", allow(dead_code))]

mod evidence;
mod filing;
mod forecast;
mod gas;
mod hydro;
mod index;
mod json;
mod liquids;
mod rates;
#[cfg(feature = "terminal")]
mod terminal;

use std::sync::{Mutex, MutexGuard, PoisonError};

static INPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static OUTPUT: Mutex<String> = Mutex::new(String::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Why an operation produced no answer.
pub enum Stop {
    /// The kernel refused, with its registered refusal code where it has one.
    Refused { code: Option<u16>, why: String },
    /// The page sent something this bridge cannot read.
    BadRequest(String),
}
impl Stop {
    pub fn refused(code: impl Into<Option<u16>>, why: impl std::fmt::Display) -> Self {
        Self::Refused { code: code.into(), why: why.to_string() }
    }
    pub fn bad(why: impl std::fmt::Display) -> Self {
        Self::BadRequest(why.to_string())
    }
}
pub type Answer = Result<String, Stop>;

/// The request's arguments, one per line, read in order.
pub struct Args<'a>(std::str::Split<'a, char>);
impl<'a> Args<'a> {
    /// A request made inside the bridge.
    pub fn of(text: &'a str) -> Self {
        Self(text.split('\n'))
    }
    pub fn text(&mut self) -> Result<&'a str, Stop> {
        self.0.next().ok_or_else(|| Stop::bad("the request is missing an argument"))
    }
    pub fn num<T: std::str::FromStr>(&mut self) -> Result<T, Stop> {
        let raw = self.text()?;
        raw.trim().parse().map_err(|_| Stop::bad(format!("not a number: {raw}")))
    }
    pub fn flag(&mut self) -> Result<bool, Stop> {
        Ok(self.text()?.trim() == "1")
    }
    /// Every remaining line, blank ones included.
    pub fn lines(self) -> Vec<&'a str> {
        self.0.collect()
    }
    pub fn rest(self) -> impl Iterator<Item = &'a str> {
        self.0.filter(|line| !line.is_empty())
    }
}

#[cfg(feature = "terminal")]
fn dispatch(request: &str) -> Answer {
    terminal::run(Args::of(request))
}

#[cfg(not(feature = "terminal"))]
fn dispatch(request: &str) -> Answer {
    let mut args = Args::of(request);
    match args.text()? {
        "ceiling" => rates::ceiling(args),
        "refund" => rates::refund(args),
        "gas_day" => gas::gas_day(args),
        "allocate" => gas::allocate(args),
        "lauf" => gas::lauf(args),
        "hydro" => hydro::solve(args),
        "apportion" => liquids::apportion(args),
        "quality" => liquids::quality(args),
        "train" => liquids::train(args),
        "evidence" => evidence::evidence(args),
        "oil_index" => index::oil_index(args),
        "gas_census" => index::gas_census(args),
        "filing" => filing::read(args),
        "forecast_commit" => forecast::commit(args),
        "forecast_open" => forecast::open(args),
        "digest" => Ok(json::object([("digest", json::text(&fpline_core::hash::hash(args.lines().join("\n").as_bytes()).to_hex()))])),
        other => Err(Stop::bad(format!("unknown operation {other}"))),
    }
}

fn run() -> i32 {
    let bytes = std::mem::take(&mut *lock(&INPUT));
    let answer = match std::str::from_utf8(&bytes) {
        Ok(request) => dispatch(request),
        Err(_) => Err(Stop::bad("the request is not UTF-8")),
    };
    let (status, body) = match answer {
        Ok(body) => (0, body),
        Err(Stop::Refused { code, why }) => (1, json::object([
            ("code", code.map_or_else(|| "null".into(), |c| c.to_string())),
            ("why", json::text(&why)),
        ])),
        Err(Stop::BadRequest(why)) => (-1, json::object([("why", json::text(&why))])),
    };
    *lock(&OUTPUT) = body;
    status
}

/// The named entry points. `#[unsafe(no_mangle)]` is the only way to give a wasm export a stable name, and
/// Rust counts it as unsafe code; there is no `unsafe` block here or anywhere else in the bridge.
#[allow(unsafe_code)]
pub mod exports {
    use super::{INPUT, OUTPUT, lock, run};

    /// Sizes the request buffer and returns its address.
    #[unsafe(no_mangle)]
    pub extern "C" fn fp_in(len: u32) -> u32 {
        let mut buf = lock(&INPUT);
        buf.clear();
        buf.resize(len as usize, 0);
        buf.as_mut_ptr() as usize as u32
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn fp_run() -> i32 {
        run()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn fp_out_ptr() -> u32 {
        lock(&OUTPUT).as_ptr() as usize as u32
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn fp_out_len() -> u32 {
        lock(&OUTPUT).len() as u32
    }
}
