"""Reference answers for crates/fpline-hydro, by methods the crate does not use.

Run it with python3 (numpy and scipy). It prints the numbers that the crate's tests carry.

- Closed forms for one level pipe (plan section 13.9) and one compressor (section 13.7).
- The 26-place Y network in steady flow. With constant Z and level pipes the fall in squared pressure is exact at any mesh,
  so scipy.optimize.root solves the network as algebra, with no grid.
- A compressor trip on a 200 km line. A staggered grid of volumes and faces, integrated by scipy's Radau to a tight
  tolerance. The crate uses a box scheme with a fixed theta instead.
"""
import math
import sys

import numpy as np
from scipy.integrate import solve_ivp
from scipy.optimize import brentq, root

R = 8.31446261815324
G = 9.80665


def colebrook(re, rough):
    if re < 2300:
        return 64 / re
    x = brentq(lambda x: x + 2 * math.log10(rough / 3.7 + 2.51 * x / re), 1e-3, 1e3, xtol=1e-15, rtol=1e-15)
    turbulent = 1 / x**2
    if re >= 4000:
        return turbulent
    s = (re - 2300) / 1700
    w = s * s * (3 - 2 * s)
    return (1 - w) * 64 / re + w * turbulent


def phi(m, bore, rough, mu):
    """f(Re) * m * |m|, the signed product the momentum equation uses."""
    if m == 0:
        return 0.0
    return colebrook(4 * abs(m) / (math.pi * bore * mu), rough / bore) * m * abs(m)


def one_pipe():
    length, bore, p1, p2, t, z, mm, f = 100e3, 0.8763, 7.0e6, 5.5e6, 288.15, 0.88, 0.0174, 0.009
    c2 = z * R * t / mm
    flow = math.sqrt((p1**2 - p2**2) * math.pi**2 * bore**5 / (16 * f * c2 * length))
    mean = 2 / 3 * (p1 + p2 - p1 * p2 / (p1 + p2))
    mass = math.pi / 4 * bore**2 * length * mean / c2
    print(f"KA-HYD-01 flow {flow!r} kg/s\nKA-HYD-02 mean pressure {mean!r} Pa, mass {mass!r} kg")
    for cells in (1, 4, 16):
        x = np.linspace(0, 1, cells + 1)
        p = np.sqrt(p1**2 - (p1**2 - p2**2) * x)
        print(f"  box inventory at {cells} cells {float(math.pi / 4 * bore**2 * length * np.trapezoid(p, x) / c2)!r} kg")
    print(f"  300 kg/s would arrive at {math.sqrt(p1**2 - (p1**2 - p2**2) * (300 / flow) ** 2)!r} Pa")


def compressor():
    zs, t, mm, k, ratio, eta, mech, rate, heat, flow = 0.88, 288.15, 0.0174, 4.0, 1.34, 0.82, 1.0, 8500.0, 1.108, 386.8
    head = zs * R * t / mm * k * (ratio ** (1 / k) - 1)
    shaft = flow * head / eta / mech
    hp = shaft / 745.6998715822702
    low = hp * rate * 24 / 1e6
    print(f"KA-HYD-05 head {head!r} J/kg, shaft {shaft!r} W, {hp!r} hp, fuel {low!r} Dth/d LHV, {low * heat!r} HHV")


def peng_robinson(p, t, tc, pc, w):
    k = 0.37464 + 1.54226 * w - 0.26992 * w * w
    a = 0.45724 * R**2 * tc**2 / pc * (1 + k * (1 - math.sqrt(t / tc))) ** 2
    b = 0.07780 * R * tc / pc
    aa, bb = a * p / (R * t) ** 2, b * p / (R * t)
    roots = np.roots([1, -(1 - bb), aa - 3 * bb**2 - 2 * bb, -(aa * bb - bb**2 - bb**3)])
    return float(max(r.real for r in roots if abs(r.imag) < 1e-9))


def storage():
    t, tc, pc, w, mm, p = 288.15, 190.564, 4.5992e6, 0.01142, 0.01604246, 7e6
    rho = lambda p: p * mm / (peng_robinson(p, t, tc, pc, w) * R * t)
    h = 50.0
    slope = (8 * (rho(p + h) - rho(p - h)) - (rho(p + 2 * h) - rho(p - 2 * h))) / (12 * h)
    z = peng_robinson(p, t, tc, pc, w)
    print(f"methane at 7 MPa: Z {z!r}, density {rho(p)!r}, slope {slope!r}, constant-Z slope {1 - mm / (z * R * t) / slope:.4%} low")


# The Y network: two arms meet the trunk at `join`. Places 0..25; every pipe is level.
C2 = 0.88 * R * 288.15 / 0.0174
MU, ROUGH = 1.1e-5, 1.5e-5
ETA, KP = 0.82, 4.0


def y_network():
    """(places, pipes (a, b, length, bore), stations (a, b, kind, limit), supplies {place: pressure}, demand {place: flow})"""
    pipes, stations = [], []
    # West arm 0..8 with a station 4 -> 5; east arm 9..16 with a station 12 -> 13; trunk 17..25 with a station 21 -> 22.
    west = [0, 1, 2, 3, 4], [5, 6, 7, 8]
    east = [9, 10, 11, 12], [13, 14, 15, 16]
    trunk = [17, 18, 19, 20, 21], [22, 23, 24, 25]
    for (first, second), step, bore in ((west, 24e3, 0.7366), (east, 28e3, 0.6858), (trunk, 22e3, 0.9652)):
        for chain in (first, second):
            pipes += [(a, b, step, bore) for a, b in zip(chain, chain[1:])]
    pipes += [(8, 17, 20e3, 0.7366), (16, 17, 26e3, 0.6858)]
    stations += [(4, 5, "discharge", 6.9e6), (12, 13, "ratio", 1.25), (21, 22, "power", 9.0e6)]
    supply = {0: 6.6e6, 9: 6.4e6}
    demand = {2: 12.0, 7: 9.0, 11: 8.0, 15: 10.0, 19: 25.0, 20: 14.0, 23: 40.0, 24: 30.0, 25: 150.0}
    return 26, pipes, stations, supply, demand


def steady_y():
    n, pipes, stations, supply, demand = y_network()
    fixed = sorted(supply)

    def split(x):
        return x[:n] * 1e13, x[n : n + len(pipes)] * 100, x[n + len(pipes) : n + len(pipes) + len(stations)] * 100, x[-len(fixed) :] * 100

    def gap(x):
        y, m, s, into = split(x)
        out, net = [], np.zeros(n)
        for (a, b, length, bore), flow in zip(pipes, m):
            area = math.pi / 4 * bore**2
            out.append((y[a] - y[b] - length * C2 * phi(flow, bore, ROUGH, MU) / (bore * area**2)) / 1e13)
            net[a] -= flow
            net[b] += flow
        for (a, b, kind, limit), flow in zip(stations, s):
            ratio2 = y[b] / y[a]
            if kind == "discharge":
                out.append((y[b] - limit**2) / 1e13)
            elif kind == "ratio":
                out.append(ratio2 - limit**2)
            else:
                head = C2 * KP * (abs(ratio2) ** (0.5 / KP) - 1)
                out.append(flow * head / ETA / limit - 1)
            net[a] -= flow
            net[b] += flow
        for i, flow in zip(fixed, into):
            net[i] += flow
            out.append((y[i] - supply[i] ** 2) / 1e13)
        for i, flow in demand.items():
            net[i] -= flow
        return np.array(out + list(net / 100))

    start = np.concatenate([np.full(n, 3.6), np.full(len(pipes), 1.0), np.full(len(stations), 1.0), np.full(len(fixed), 1.5)])
    got = root(gap, start, method="hybr", options={"xtol": 1e-14, "maxfev": 200000})
    y, m, s, into = split(got.x)
    print(f"Y network: worst equation {np.max(np.abs(gap(got.x))):.1e}")
    print("  pressures", [float(f"{v:.6f}") for v in np.sqrt(y)])
    print("  pipe flows", [float(f"{v:.9f}") for v in m])
    print("  stations", [float(f"{v:.9f}") for v in s], "supplies", [float(f"{v:.9f}") for v in into])
    for (a, b, kind, _), flow in zip(stations, s):
        r = math.sqrt(y[b] / y[a])
        print(f"  station {kind}: ratio {r:.9f}, shaft {float(flow * C2 * KP * (r ** (1 / KP) - 1) / ETA)!r} W")


def phi_all(m, bore, rough, mu):
    """`phi` for a whole pipe at once, with Colebrook solved by repeated substitution."""
    re = np.maximum(4 * np.abs(m) / (math.pi * bore * mu), 1e-9)
    x = np.full_like(re, 8.0)
    for _ in range(40):
        x = -2 * np.log10(rough / bore / 3.7 + 2.51 * x / np.maximum(re, 2300))
    s = np.clip((re - 2300) / 1700, 0, 1)
    w = s * s * (3 - 2 * s)
    return ((1 - w) * 64 / re + w / x**2) * m * np.abs(m)


def trip(cells):
    """200 km of 0.8763 m pipe with a station halfway: 7.0 MPa in, 220 kg/s out. The station aims for 7.0 MPa and has 8.0 MW.

    It trips at 2 h, when its check valve shuts until the pressures meet and gas can run through the bypass, and it is back
    at 4 h. Its flow follows from the pressures beside it. It closes on its aim, or opens its bypass, over `quick` seconds.
    """
    bore, half, load, hold, power, quick = 0.8763, 100e3, 220.0, 7.0e6, 8.0e6, 1.0
    area, dx = math.pi / 4 * bore**2, half / cells
    volume = np.full(cells + 1, area * dx)
    volume[[0, -1]] /= 2
    room = volume[0] / C2

    def head(a, b):
        return C2 * KP * (max(b / a, 1.0) ** (1 / KP) - 1)

    def station(a, b, onward, on):
        toward = lambda aim: onward + room * (aim - b) / quick
        return max(0.0, min(power * ETA / max(head(a, b), 1.0), toward(max(a, hold))) if on else toward(a))

    # State: pressures of the first half without its fixed inlet, its face flows, the second half's pressures, its flows.
    def split(s):
        return np.concatenate([[hold], s[:cells]]), s[cells : 2 * cells], s[2 * cells : 3 * cells + 1], s[3 * cells + 1 :]

    def faces(p, m):
        mean = (p[1:] + p[:-1]) / 2 / C2
        return area * ((p[:-1] - p[1:]) / dx - phi_all(m, bore, ROUGH, MU) / (2 * bore * area**2) / mean)

    def change(s, on):
        p1, m1, p2, m2 = split(s)
        between = station(p1[-1], p2[0], m2[0], on)
        gain1 = (m1 - np.append(m1[1:], between)) * C2 / volume[1:]
        gain2 = (np.concatenate([[between], m2]) - np.append(m2, load)) * C2 / volume
        return np.concatenate([gain1, faces(p1, m1), gain2, faces(p2, m2)])

    fall = lambda x: np.sqrt(hold**2 - 2 * C2 * x * phi(load, bore, ROUGH, MU) / (2 * bore * area**2))
    x = np.arange(cells + 1) * dx
    s = np.concatenate([fall(x[1:]), np.full(cells, load), fall(x), np.full(cells, load)])
    seen = []
    for start, end, on in ((0, 7200, True), (7200, 14400, False), (14400, 86400, True)):
        got = solve_ivp(lambda _, s: change(s, on), (start, end), s, method="Radau", rtol=1e-8, atol=1e-3, max_step=300.0)
        assert got.success, got.message
        for t, v in zip(got.t, got.y.T):
            p1, _, p2, m2 = split(v)
            flow = station(p1[-1], p2[0], m2[0], on)
            mass = float(np.sum(volume * p1) + np.sum(volume * p2)) / C2
            seen.append((t, mass, p2[-1], flow * head(p1[-1], p2[0]) / ETA, p2[0], flow))
        s = got.y[:, -1]
    t, mass, end, shaft, outlet, flow = map(np.array, zip(*seen))
    at = lambda v, *hours: [round(float(np.interp(h * 3600, t, v)), 3) for h in hours]
    print(f"trip, {cells} cells a half: first mass {mass[0]:.3f} kg, swing {mass.max() - mass.min():.3f} kg, lowest delivery "
          f"{end.min():.1f} Pa at {t[end.argmin()] / 3600:.3f} h, shaft energy {np.trapezoid(shaft, t) / 3.6e9:.5f} MWh")
    print(f"  at 3, 6, 24 h: delivery {at(end, 3, 6, 24)} Pa, outlet {at(outlet, 3, 6, 24)} Pa, flow {at(flow, 3, 6, 24)} kg/s, "
          f"mass {at(mass, 3, 6, 24)} kg; first shaft {shaft[0]:.1f} W")


if __name__ == "__main__":
    # With numbers, only the trip at that many cells a half. Several runs at once show it settle as the grid gets finer.
    if sys.argv[1:]:
        for cells in map(int, sys.argv[1:]):
            trip(cells)
    else:
        one_pipe()
        compressor()
        storage()
        steady_y()
