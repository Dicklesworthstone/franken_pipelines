//! The moving machines on franken-pipelines.com.
//!
//! Each machine is a set of state variables stepped in SI units with FrankenSim's kernels: fs-gas for the gas in every
//! cylinder and the flow through every valve, fs-mbd for slider-cranks and jointed arms, fs-kinematics for cams and
//! linkages, fs-machine for gear teeth, fs-flux for hydraulics and fs-atmo for the wind. The power plant burns its gas
//! with fs-gas too. The page draws what these report and moves nothing by itself.
//!
//! **Calling convention.** No wasm-bindgen. [`exports::mc_open`] starts a machine and returns its number.
//! [`exports::mc_set`] sets a control, [`exports::mc_step`] advances time, and [`exports::mc_out`] points at the
//! machine's channels, an array of f64 in the order named by [`exports::mc_names`]. A negative return is a refusal, and
//! the text buffer then says why. [`exports::mc_shape`] returns fixed geometry (gear teeth, cams) as coordinates.
#![deny(unsafe_code)]

pub mod digger;
pub mod gear;
pub mod lowering;
pub mod meter;
pub mod plant;
pub mod terminal;
pub mod unit;
pub mod wind;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Why a machine refused to start or step.
pub type Refused = String;

/// One machine the page can run.
pub trait Machine: Send {
    /// The names of the controls, in the order [`Machine::set`] numbers them.
    fn controls(&self) -> Vec<String>;
    /// The names of the channels, in the order of [`Machine::out`].
    fn channels(&self) -> Vec<String>;
    fn set(&mut self, control: usize, value: f64);
    /// Advances the machine by `dt` seconds of its own time.
    fn step(&mut self, dt: f64) -> Result<(), Refused>;
    fn out(&self) -> &[f64];
}

/// A machine's channels, written by name so that names and numbers cannot fall out of step.
#[derive(Default)]
pub struct Board {
    names: Vec<String>,
    values: Vec<f64>,
}
impl Board {
    /// Begins a fresh report.
    pub fn start(&mut self) {
        self.values.clear();
    }
    /// Reports one number. The first report settles the names; later ones must come in the same order, and never spell
    /// theirs out: a frame's two thousand names cost more than its physics.
    pub fn put(&mut self, name: impl std::fmt::Display, value: f64) {
        let at = self.values.len();
        if at == self.names.len() {
            self.names.push(name.to_string());
        }
        debug_assert_eq!(self.names[at], name.to_string());
        self.values.push(value);
    }
    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

/// Starts machine `kind`.
pub fn open(kind: u32) -> Result<Box<dyn Machine>, Refused> {
    match kind {
        0 => Ok(Box::new(unit::Unit::new()?)),
        1 => Ok(Box::new(meter::Meter::new()?)),
        2 => Ok(Box::new(wind::Wind::new()?)),
        3 => Ok(Box::new(digger::Digger::new()?)),
        4 => Ok(Box::new(lowering::Lowering::new()?)),
        5 => Ok(Box::new(terminal::Terminal::new()?)),
        6 => Ok(Box::new(plant::Plant::new()?)),
        _ => Err(format!("there is no machine {kind}")),
    }
}

/// Fixed geometry: `kind` picks the shape and `a` carries its numbers.
pub fn shape(kind: u32, a: &[f64]) -> Result<Vec<f64>, Refused> {
    match kind {
        0 => gear::tooth(a),
        1 => gear::pair(a),
        2 => unit::cam_outline(a),
        3 => Ok(unit::layout()),
        4 => Ok(meter::layout()),
        5 => Ok(wind::layout()),
        6 => Ok(digger::layout()),
        7 => Ok(lowering::layout()),
        8 => Ok(terminal::layout()),
        9 => Ok(plant::layout()),
        _ => Err(format!("there is no shape {kind}")),
    }
}

struct Shop {
    machines: Vec<Box<dyn Machine>>,
    text: String,
    numbers: Vec<f64>,
}
static SHOP: Mutex<Shop> = Mutex::new(Shop {
    machines: Vec::new(),
    text: String::new(),
    numbers: Vec::new(),
});

fn shop() -> MutexGuard<'static, Shop> {
    SHOP.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shop {
    fn refuse(&mut self, why: impl std::fmt::Display) -> i32 {
        self.text = why.to_string();
        -1
    }
}

#[allow(unsafe_code)]
pub mod exports {
    use super::{open, shape, shop};

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_open(kind: u32) -> i32 {
        let made = open(kind);
        let mut s = shop();
        match made {
            Ok(machine) => {
                s.machines.push(machine);
                i32::try_from(s.machines.len() - 1).unwrap_or(-1)
            }
            Err(why) => s.refuse(why),
        }
    }

    /// Writes the control names on the text buffer's first line and the channel names on its second, tab-separated.
    #[unsafe(no_mangle)]
    pub extern "C" fn mc_names(id: u32) -> i32 {
        let mut s = shop();
        let Some(machine) = s.machines.get(id as usize) else {
            return s.refuse("no such machine");
        };
        let text = format!(
            "{}\n{}",
            machine.controls().join("\t"),
            machine.channels().join("\t")
        );
        s.text = text;
        0
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_set(id: u32, control: u32, value: f64) -> i32 {
        let mut s = shop();
        if !value.is_finite() {
            return s.refuse("a control must be a finite number");
        }
        let Some(machine) = s.machines.get_mut(id as usize) else {
            return s.refuse("no such machine");
        };
        machine.set(control as usize, value);
        0
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_step(id: u32, dt: f64) -> i32 {
        let mut s = shop();
        let Some(machine) = s.machines.get_mut(id as usize) else {
            return s.refuse("no such machine");
        };
        match machine.step(dt) {
            Ok(()) => 0,
            Err(why) => s.refuse(why),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_out(id: u32) -> *const f64 {
        shop()
            .machines
            .get(id as usize)
            .map_or(std::ptr::null(), |m| m.out().as_ptr())
    }

    /// Room for a shape's `n` numbers; the page writes them, then calls [`mc_shape`].
    #[unsafe(no_mangle)]
    pub extern "C" fn mc_room(n: u32) -> *mut f64 {
        let mut s = shop();
        s.numbers = vec![0.0; n as usize];
        s.numbers.as_mut_ptr()
    }

    /// Answers with the count of numbers now at [`mc_numbers`].
    #[unsafe(no_mangle)]
    pub extern "C" fn mc_shape(kind: u32) -> i32 {
        let mut s = shop();
        match shape(kind, &s.numbers) {
            Ok(points) => {
                s.numbers = points;
                i32::try_from(s.numbers.len()).unwrap_or(-1)
            }
            Err(why) => s.refuse(why),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_numbers() -> *const f64 {
        shop().numbers.as_ptr()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_text() -> *const u8 {
        shop().text.as_ptr()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn mc_text_len() -> u32 {
        u32::try_from(shop().text.len()).unwrap_or(0)
    }
}
