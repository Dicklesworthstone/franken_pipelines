#!/usr/bin/env python3
"""auditor-A2 independent Fermi recomputation for B2-physics-scale claims.

Written from first principles, without reading or importing the claimant's fermi.py / fermi2.py.
Two kinds of runs:
  (a) CHECK: re-derive the claimant's headline numbers from the assumptions *stated in the claim text*
      (to test arithmetic and internal consistency);
  (b) A2: the auditor's own parameter choices (to test whether conclusions survive a different prior).
Nothing here is a measurement. Every cost per unknown / per cell is an assumption.
Run: python3 -I a2_fermi.py
"""
import math

DAY = 86400.0
HOUR = 3600.0
KM = 1000.0
MI_KM = 1.609344


def hdr(t):
    print("\n" + "=" * 78 + "\n" + t + "\n" + "=" * 78)


def rate(cost_per_day_s):
    """simulated days per wall hour"""
    return HOUR / cost_per_day_s


# ---------------------------------------------------------------- inputs (sourced)
L_NBPL_KM = 2272.0            # TC Energy page, fetched 2026-11-27 ("1,412-mile (2,272-km)")
GAS_TX_MI_2023 = 298851.0     # CRS R44201 Table 1 (PHMSA), fetched 2026-11-27
HL_TX_MI_2023 = 225637.0      # same table
INTERSTATE_GAS_MI_S = 215000.0  # [S] archived EIA figure, not fetched by A2

hdr("0. Scale inputs (km)")
s3_gas = (INTERSTATE_GAS_MI_S * MI_KM, GAS_TX_MI_2023 * MI_KM)
s3_liq = (0.5 * HL_TX_MI_2023 * MI_KM, HL_TX_MI_2023 * MI_KM)
print(f"S1 NBPL mainline {L_NBPL_KM:.0f} km = {L_NBPL_KM/MI_KM:.0f} mi")
print(f"S3 gas km range {s3_gas[0]:,.0f} - {s3_gas[1]:,.0f}")
print(f"S3 liquids km range {s3_liq[0]:,.0f} - {s3_liq[1]:,.0f}")
print(f"MAX_EULER_CELLS 1,048,576 -> min dx at S3 upper gas length = {s3_gas[1]/1048576:.3f} km;"
      f" at lower = {s3_gas[0]/1048576:.3f} km")

# ---------------------------------------------------------------- 1. physical timescales (C056)
hdr("1. Physical timescales, Northern Border-like section (C056)")
ft3_m3 = 0.0283168466
q_bcfd = 2.4
for rho_std in (0.678, 0.735):  # methane at 15 C / typical pipeline gas SG~0.6
    mdot = q_bcfd * 1e9 * ft3_m3 * rho_std / DAY
    print(f"rho_std {rho_std}: mdot = {mdot:.0f} kg/s")
mdot = 578.0
D = 1.03
A = math.pi * D * D / 4
mu = 1.2e-5
c = 400.0
lam = 0.0095
Re = 4 * mdot / (math.pi * D * mu)
print(f"A = {A:.3f} m2; Re = {Re:.3g}; Re=1e8 at mdot = {1e8*math.pi*D*mu/4:.0f} kg/s ->"
      f" {q_bcfd*1e8*math.pi*D*mu/4/mdot:.2f} Bcf/d")
# Colebrook check of lambda at this Re for eps=4.6e-5 m (commercial steel) and 1e-5 (coated)
for eps in (1e-5, 4.6e-5):
    f = 0.01
    for _ in range(100):
        f = (-2 * math.log10(eps / D / 3.7 + 2.51 / (Re * math.sqrt(f)))) ** -2
    print(f"Colebrook lambda at Re {Re:.2g}, eps {eps}: {f:.4f}")
L_sec = 126e3
for rho in (40.0, 60.0, 80.0):
    u = mdot / (rho * A)
    K_secant = 2 * D * c * c / (lam * u)       # claimant's form (linear-resistance equivalent)
    K_tangent = D * c * c / (lam * u)          # linearised perturbation diffusivity
    tau_s = L_sec ** 2 / K_secant
    tau_t = L_sec ** 2 / K_tangent
    tau_mode = L_sec ** 2 / (math.pi ** 2 * K_tangent)  # fundamental-mode decay, fixed-p ends
    print(f"rho {rho:>4.0f}: u {u:5.2f} m/s, Mach {u/c:.3f}; K_secant {K_secant:.2e}, K_tangent {K_tangent:.2e};"
          f" tau L2/K_sec {tau_s/3600:.2f} h, L2/K_tan {tau_t/3600:.2f} h, mode L2/(pi2 K_tan) {tau_mode/3600:.2f} h")
print(f"acoustic transit: whole line {L_NBPL_KM*KM/c/3600:.2f} h; 126-km section {L_sec/c:.0f} s")
for rho in (40.0, 60.0, 80.0):
    inv = rho * A * L_NBPL_KM * KM
    print(f"inventory at mean rho {rho}: {inv/mdot/DAY:.2f} days of throughput")
dt_ac = 0.4 * 1000 / (c + mdot / (60 * A))
print(f"explicit acoustic dt at dx 1 km, CFL 0.4: {dt_ac:.2f} s; 5 min/dt = {300/dt_ac:.0f}, 15 min/dt = {900/dt_ac:.0f}")
# real-gas density check
R = 8.314462618
M = 0.0174  # kg/mol, SG ~0.6
for p_bar, Z in ((40, 0.92), (70, 0.86), (100, 0.82)):
    rho = p_bar * 1e5 * M / (Z * R * 288.15)
    print(f"p {p_bar} bar, Z {Z}: rho {rho:.1f} kg/m3 (ideal-gas would give {rho*Z:.1f}, understating by {1-Z:.0%})")

# ---------------------------------------------------------------- 2. L-c explicit fs-gas (C055)
hdr("2. L-c explicit HLLC/MUSCL, SSP-RK2 (2 stages), CFL 0.4 (C055)")


def lc_cost_day(L_km, dx_km, c_cell_s, wave=c + 13.0, cfl=0.4, stages=2):
    cells = L_km / dx_km
    dt = cfl * dx_km * KM / wave
    return cells * (DAY / dt) * stages * c_cell_s, cells, dt


for L_km in (L_NBPL_KM, 3200.0):
    for dx in (1.0, 5.0, 15.0):
        row = []
        for cc in (0.05e-6, 0.1e-6, 0.5e-6, 1e-6, 3e-6):
            cost, cells, dt = lc_cost_day(L_km, dx, cc)
            row.append(f"{cc*1e6:g}us:{rate(cost):,.0f}")
        print(f"S1 L={L_km:.0f} dx={dx:>4} km cells={L_km/dx:>6.0f} -> " + "  ".join(row))
for L_km in (L_NBPL_KM, 3200.0):
    cost1, cells, dt = lc_cost_day(L_km, 1.0, 1.0)  # per unit c_cell
    print(f"L={L_km:.0f}: c_cell for 3650/h at dx 1 km = {HOUR/3650/cost1*1e9:.2f} ns;"
          f" at dx 5 km = {HOUR/3650/lc_cost_day(L_km,5.0,1.0)[0]*1e9:.1f} ns;"
          f" dx needed at 0.5 us = {math.sqrt(rate(lc_cost_day(L_km,1.0,0.5e-6)[0]) ** -1 * 3650):.1f} km")
    cost, _, _ = lc_cost_day(L_km, 1.0, 0.5e-6)
    print(f"   2-h event window at dx 1 km, 0.5 us: {cost*2/24:.1f} s wall")
for L_km in (40000.0, s3_gas[1]):
    cost, cells, dt = lc_cost_day(L_km, 1.0, 0.5e-6)
    print(f"L={L_km:,.0f} km dx 1 km 0.5us: {rate(cost):.3f} sim days/h (cells {cells:,.0f})")

# ---------------------------------------------------------------- 3. L-b implicit MoL (C057, C007)
hdr("3. L-b implicit method of lines (C057)")


def lb_cost_day(L_km, dx_km, nvars, dt_s, newton, c_u):
    n = L_km / dx_km * nvars
    return n * (DAY / dt_s) * newton * c_u, n


L2_central = math.sqrt(15000 * 80000)
L3_central = math.sqrt(s3_gas[0] * s3_gas[1])
print(f"geometric-mean lengths: S2 {L2_central:,.0f} km, S3 gas {L3_central:,.0f} km")
cases = {
    "S1 L2272": L_NBPL_KM, "S1 L3200": 3200.0, "S2 L40000": 40000.0, "S2 Lgm": L2_central,
    "S3 L346k": s3_gas[0], "S3 Lgm": L3_central, "S3 L481k": s3_gas[1],
}
settings = {
    "operational dx5 dt15m 3var": (5.0, 3, 900.0),
    "coarse dx10 dt1h 2var": (10.0, 2, 3600.0),
}
for sname, (dx, nv, dt) in settings.items():
    print(f"-- {sname}")
    for cname, L_km in cases.items():
        row = []
        for newton, cu in ((2, 0.1e-6), (2, 0.5e-6), (3, 0.5e-6), (3, 2e-6), (5, 10e-6)):
            cost, n = lb_cost_day(L_km, dx, nv, dt, newton, cu)
            row.append(f"N{newton}/{cu*1e6:g}us:{rate(cost):,.0f}")
        print(f"   {cname:10s} unknowns {L_km/dx*nv:>9,.0f}  " + "  ".join(row))
print("Implied N_newton*c_u from claimant's central rates (dx5, dt15m, 3 vars):")
for cname, L_km, r in (("S1", L_NBPL_KM, 4000), ("S1", 3200.0, 4000), ("S2", 40000.0, 260), ("S3", 400000.0, 26)):
    n = L_km / 5 * 3
    print(f"   {cname} L={L_km:,.0f}: N*c_u = {HOUR/r/(n*96)*1e6:.2f} us")

hdr("3b. C007 arithmetic (P00: dx 1 km, 2 vars, dt 5 min, 3 Newton, 1e5-1e6 flop/iter, 1e9 flop/s)")
steps_yr = 365 * 24 * 12
print(f"steps per year {steps_yr:,}")
for flop in (1e5, 1e6):
    t_yr = steps_yr * 3 * flop / 1e9
    print(f"flop/iter {flop:.0e}: {t_yr/60:.2f} min/sim-year; 30 y {30*t_yr/3600:.2f} h; 10 y {10*t_yr/60:.1f} min;"
          f" implied c_u {flop/4544/1e9*1e9:.0f} ns/unknown-iter")
for cu in (0.1e-6, 0.5e-6, 2e-6):
    t_yr = 4544 * steps_yr * 3 * cu
    print(f"same grid with c_u {cu*1e6:g} us: {t_yr/60:.1f} min/sim-year; 10 y {10*t_yr/3600:.2f} h; 30 y {30*t_yr/3600:.1f} h")
print("daily quasi-steady campaign 30 y = 10,950 solves:")
for nodes, it, cu in ((100, 5, 1e-6), (1000, 10, 2e-6), (1000, 30, 5e-6)):
    print(f"   nodes {nodes}, {it} it, {cu*1e6:g} us: {10950*nodes*it*cu:.2f} s")

# ---------------------------------------------------------------- 4. L-a steady nodal (C058)
hdr("4. L-a steady nodal, one solve per gas day (C058)")
for scale, nodes in (("S1", (60, 155, 400)), ("S2", (1e3, 3162, 1e4)), ("S3", (2e4, 63246, 2e5))):
    row = []
    for nd in nodes:
        for it, cu in ((5, 1e-6), (10, 2e-6), (30, 5e-6)):
            row.append(f"n{nd:,.0f}/N{it}/{cu*1e6:g}us:{rate(nd*it*cu):,.0f}")
    print(f"{scale}: " + "  ".join(row))
print("claimant central (10 it, 2 us, geometric-mean nodes): S1 %.2e  S2 %.2e  S3 %.0f ; S3 hourly %.0f" % (
    rate(155 * 10 * 2e-6), rate(3162 * 10 * 2e-6), rate(63246 * 10 * 2e-6), rate(24 * 63246 * 10 * 2e-6)))

# ---------------------------------------------------------------- 5. gym requirements (C059)
hdr("5. Gym throughput requirements (C059)")
print(f"one 10-y episode per 1-h run: {365*10} /h (with leap days {365.25*10:.0f}); 20 y: {365*20}")
camp = 10 * 30 * 2 * 10 * 365
print(f"central campaign sim days {camp:,}; per run-hour over 24 runs {camp/24:,.0f}; over 168 runs {camp/168:,.0f}")
print(f"RL 1e7 hourly steps = {1e7/24:,.0f} sim days")
print("campaign range (5-20 agents, 20-100 seeds, 2 arms, 5-20 y): "
      f"{5*20*2*5*365:,} - {20*100*2*20*365:,} sim days")
# memory
hdr("5b. Memory (C059) and storage (C065)")
for n_unk, label in ((9.6e5, "claimant L-b S3 slow corner"), (481000 / 1 * 3, "S3 481k km dx1 3var")):
    nnz_J = 9 * n_unk            # 3 cells x 3 vars per row
    nnz_LU = 30 * n_unk          # banded fill, generous
    bytes_ = (nnz_J + nnz_LU) * 12 + 20 * 8 * n_unk  # values+indices, plus ~20 work vectors
    print(f"{label}: unknowns {n_unk:,.0f}; Jacobian+LU+work ~ {bytes_/2**30:.2f} GiB")
cells_c = 1048576
print(f"L-c at MAX_EULER_CELLS: ~{cells_c*3*8*12/2**30:.2f} GiB for 12 state-sized arrays")
for nmodes, nsnap in ((100, 1e4),):
    nstate = 400000 / 5 * 3
    print(f"L-e S3 POD basis {nstate:,.0f} x {nmodes}: {nstate*nmodes*8/2**30:.2f} GiB;"
          f" dense snapshot matrix {nsnap:.0e} snapshots: {nstate*nsnap*8/2**30:.1f} GiB (training, excluded by claim)")
hours10 = 10 * 365 * 24
for label, nvals in (("S3 checkpoint 7 MiB", 7 * 2**20 / 8), ("S3 gas dx5 3var", 400000 / 5 * 3),
                     ("S2 gas dx5 3var", 40000 / 5 * 3)):
    snap = nvals * 8
    print(f"{label}: snapshot {snap/2**20:.2f} MiB; hourly 10 y {snap*hours10/2**40:.3f} TiB"
          f" ({snap*hours10/2**30:,.1f} GiB); x600 episodes {600*snap*hours10/2**40:,.1f} TiB")
obs = 2e4 * 8 * hours10
print(f"hourly log 2e4 points 10 y: {obs/2**30:.2f} GiB/episode; x600: {600*obs/2**40:.2f} TiB ({600*obs/1e12:.2f} TB)")
print(f"daily checkpoints at 7 MiB over 10 y: {3650*7/1024:.1f} GiB/episode")

# ---------------------------------------------------------------- 6. LLM latency (C060)
hdr("6. Agent decision latency (C060)")
for label, n in (("daily", 3650), ("5 NAESB cycles/day", 3650 * 5), ("weekly", 520), ("monthly", 120)):
    print(f"{label:20s} decisions {n:>6}: 1 s {n/3600:6.2f} h | 5 s {5*n/3600:6.2f} h | 20 s {20*n/3600:6.2f} h | 60 s {60*n/3600:6.2f} h")
print(f"S1 L-b physics, 10 y at 4,000/h: {3650/4000:.2f} h; at 10^3/h: {3650/1e3:.2f} h; at 10^4/h: {3650/1e4:.2f} h")
for label, n in (("daily", 3650), ("monthly", 120)):
    for lat in (5, 60):
        print(f"   {label} @ {lat}s: agent-only ceiling {3650/(n*lat/3600):,.0f} sim days/h")

# ---------------------------------------------------------------- 7. surrogate escalation (C063)
hdr("7. Surrogate escalation fractions at S3 (C063)")
s = 100e-6 * 96   # 100 us per 15-min step
for label, r_f2 in (("S3 F2 central 1 core (26/h)", 26.0), ("S3 F2 central 8 cores (~104/h)", 104.0),
                    ("S3 F2 with fast LA (c_u 0.2 us, 1 core)", 26.0 * 10)):
    E = HOUR / r_f2
    out = []
    for tgt_label, tgt in (("3650", 3650.0), ("camp24", camp / 24), ("camp168", camp / 168)):
        B = HOUR / tgt
        f_full = (B - s) / E
        f_sub = (B - s) / (E * 0.01)
        out.append(f"{tgt_label}: full {f_full:.2%} sub1% {f_sub:.1%}")
    print(f"{label}: " + " | ".join(out))

# ---------------------------------------------------------------- 8. liquids (C062)
hdr("8. Liquids MoC and batch tracking plausibility (C062)")
a = 1150.0
print(f"surge transit 1,000 km: {1e6/a/60:.1f} min; 150 km: {150e3/a/60:.1f} min")


def moc(L_km, dx_m, T_s, c_node):
    nodes = L_km * KM / dx_m
    steps = T_s / (dx_m / a)
    return nodes * steps * c_node


for L_km, dx, T, cn in ((1000, 1000, 7200, 0.2e-6), (1000, 500, 7200, 0.2e-6), (1000, 500, 7200, 0.8e-6),
                        (2000, 100, 21600, 0.2e-6), (2000, 100, 21600, 1.2e-6)):
    print(f"MoC window L {L_km} km dx {dx} m {T/3600:.0f} h at {cn*1e6:g} us/node-step: {moc(L_km, dx, T, cn):,.0f} s")
for L_km, dx, cn in ((270000, 1000, 0.2e-6), (270000, 500, 0.8e-6)):
    print(f"continuous MoC all S3 liquids L {L_km:,} dx {dx} m {cn*1e6:g} us: {rate(moc(L_km, dx, DAY, cn)):.3f} sim days/h")
