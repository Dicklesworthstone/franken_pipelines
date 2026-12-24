//! Made-up networks with known behaviour. None of them is a real pipeline.
//!
//! SYS-HYD-1 is two: a Y of 26 places with three stations, each held by a different limit, and a scale case of 112 places
//! and ten stations.

use crate::compressor::Machine;
use crate::friction::Drag;
use crate::gas::{Compressibility, Gas};
use crate::network::{Boundary, Device, Link, Network, Pipe, Place, Station};

/// Pipeline gas at 15 °C with one compressibility factor, 0.88.
pub const GAS: Gas = Gas { molar_mass: 0.0174, temperature: 288.15, viscosity: 1.1e-5, compressibility: Compressibility::Constant(0.88) };
/// Pure methane, whose compressibility changes with pressure.
pub const METHANE: Gas = Gas {
    molar_mass: 0.016_042_46,
    temperature: 288.15,
    viscosity: 1.1e-5,
    compressibility: Compressibility::PengRobinson { critical_temperature: 190.564, critical_pressure: 4.5992e6, acentric: 0.01142 },
};
pub const MACHINE: Machine = Machine { exponent: 4.0, efficiency: 0.82, mechanical: 1.0, burns: None };
/// The height of new, clean pipe's roughness, m.
pub const SMOOTH: Drag = Drag::Roughness(1.5e-5);

pub fn pipe(name: &str, from: usize, to: usize, length: f64, bore: f64, cells: u32) -> Pipe {
    Pipe { name: name.into(), from, to, length, bore, drag: SMOOTH, efficiency: 1.0, cells }
}

pub fn station(name: &str, from: usize, to: usize, outlet: Option<f64>, ratio: Option<f64>, power: Option<f64>) -> Link {
    Link { name: name.into(), from, to, device: Device::Station(Station { machine: MACHINE, outlet, ratio, power, inlet: None, running: true }) }
}

fn places(count: usize) -> Vec<Place> {
    (0..count).map(|i| Place::junction(&format!("P{i:03}"))).collect()
}

/// One level pipe from a held pressure to a demand: the worked case of §13.9.
pub fn one_pipe(demand: f64, cells: u32) -> Network {
    let mut all = places(2);
    all[0].boundary = Boundary::Pressure(7.0e6);
    all[1].boundary = Boundary::Flow(demand);
    let line = Pipe { drag: Drag::Constant(0.009), ..pipe("line", 0, 1, 100e3, 0.8763, cells) };
    Network { gas: GAS, places: all, pipes: vec![line], links: Vec::new() }
}

/// 200 km of line, 7.0 MPa at the start and 220 kg/s out at the end. The station halfway aims for 7.0 MPa and has 8.0 MW.
pub fn trip_line(cells: u32) -> Network {
    let mut all = places(4);
    all[0].boundary = Boundary::Pressure(7.0e6);
    all[3].boundary = Boundary::Flow(220.0);
    let pipes = vec![pipe("upstream", 0, 1, 100e3, 0.8763, cells), pipe("downstream", 2, 3, 100e3, 0.8763, cells)];
    Network { gas: GAS, places: all, pipes, links: vec![station("station", 1, 2, Some(7.0e6), None, Some(8.0e6))] }
}

/// SYS-HYD-1's Y: two arms join a trunk. The western station holds its outlet pressure, the eastern its ratio, and the
/// trunk's its shaft power.
pub fn y_network(cells: u32) -> Network {
    let mut all = places(26);
    for (i, p) in [(0, 6.6e6), (9, 6.4e6)] {
        all[i].boundary = Boundary::Pressure(p);
    }
    for (i, q) in [(2, 12.0), (7, 9.0), (11, 8.0), (15, 10.0), (19, 25.0), (20, 14.0), (23, 40.0), (24, 30.0), (25, 150.0)] {
        all[i].boundary = Boundary::Flow(q);
    }
    let chains =
        [(0, 4, 24e3, 0.7366), (5, 8, 24e3, 0.7366), (9, 12, 28e3, 0.6858), (13, 16, 28e3, 0.6858), (17, 21, 22e3, 0.9652), (22, 25, 22e3, 0.9652)];
    let mut pipes: Vec<Pipe> = chains
        .into_iter()
        .flat_map(|(first, last, step, bore)| (first..last).map(move |a| pipe(&format!("L{a:03}"), a, a + 1, step, bore, cells)))
        .collect();
    pipes.push(pipe("west join", 8, 17, 20e3, 0.7366, cells));
    pipes.push(pipe("east join", 16, 17, 26e3, 0.6858, cells));
    let links = vec![
        station("west", 4, 5, Some(6.9e6), None, None),
        station("east", 12, 13, None, Some(1.25), None),
        station("trunk", 21, 22, None, None, Some(9.0e6)),
    ];
    Network { gas: GAS, places: all, pipes, links }
}

/// SYS-HYD-1's scale case: ten stations along a trunk. Each feeds eight pipes in a row, with a second line beside the last
/// four and a lateral to a town off the middle. Every station aims for 7.0 MPa; three run out of ratio first and three out
/// of power.
pub fn scale_case(cells: u32) -> Network {
    const RATIO: [Option<f64>; 10] = [None, Some(1.17), None, None, Some(1.13), None, None, Some(1.09), None, None];
    const POWER: [Option<f64>; 10] = [None, None, Some(7.0e6), None, None, Some(4.5e6), None, None, Some(2.4e6), None];
    let mut all = vec![Place { boundary: Boundary::Pressure(5.8e6), ..Place::junction("source") }];
    let (mut pipes, mut links) = (Vec::new(), Vec::new());
    let mut last = 0;
    let add = |all: &mut Vec<Place>, name: String, flow: f64| {
        all.push(Place { boundary: Boundary::Flow(flow), limit: Some(7.2e6), ..Place::junction(&name) });
        all.len() - 1
    };
    for s in 0..10 {
        let first = add(&mut all, format!("S{s} out"), 0.0);
        links.push(station(&format!("station {s}"), last, first, Some(7.0e6), RATIO[s], POWER[s]));
        last = first;
        for k in 0..8 {
            let next = add(&mut all, format!("S{s} at {}", k + 1), if k % 2 == 1 { 2.5 } else { 0.0 });
            pipes.push(pipe(&format!("S{s} line {k}"), last, next, 9e3, 0.9652, cells));
            if k >= 4 {
                pipes.push(pipe(&format!("S{s} loop {k}"), last, next, 9e3, 0.7366, cells));
            }
            if k == 3 {
                let half = add(&mut all, format!("S{s} lateral"), 0.0);
                let town = add(&mut all, format!("S{s} town"), 6.0);
                pipes.push(pipe(&format!("S{s} lateral a"), next, half, 6e3, 0.4064, cells));
                pipes.push(pipe(&format!("S{s} lateral b"), half, town, 6e3, 0.4064, cells));
            }
            last = next;
        }
    }
    let city = add(&mut all, "city".into(), 210.0);
    pipes.push(pipe("last mile", last, city, 5e3, 0.9652, cells));
    Network { gas: GAS, places: all, pipes, links }
}
