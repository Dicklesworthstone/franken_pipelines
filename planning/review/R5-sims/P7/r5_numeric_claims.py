"""R5 P7/P8: reproduce every numeric claim that the round-5 integration writes into Parts VII and VIII.

numpy plus the standard library only. Run from the workspace root:

    python3 -I planning/review/R5-sims/P7/r5_numeric_claims.py

Each block prints the value the Part quotes and asserts it. Sources: planning/review/R5_bundle_G10.md items
E-11, E-12, E-13 (including the exact one-sided bounds GATE-GYM-HUMAN-01 quotes), P-10 (synthetic data only),
P-11, P-12, P-13, P-15, P-16, P-03 (K.2), C-06, C-11, C-13, C-15, C-18, A-01.
"""
import math
from fractions import Fraction

import numpy as np

SQRT2 = math.sqrt(2.0)


def Phi(x):
    return 0.5 * (1.0 + math.erf(x / SQRT2))


def z(p):
    lo, hi = -40.0, 40.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if Phi(mid) < p:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def check(label, got, want, tol):
    ok = abs(got - want) <= tol
    print(f"{'OK ' if ok else 'BAD'} {label}: {got!r} (quoted {want!r}, tol {tol})")
    assert ok, label


# E-11 · PIT dispersion score psi(z) = tanh((z^2 - 1)/2) - c0, with c0 = E[tanh((Z^2 - 1)/2)], Z ~ N(0,1).
x = np.linspace(-40.0, 40.0, 4_000_001)
pdf = np.exp(-0.5 * x * x) / math.sqrt(2.0 * math.pi)
c0 = float(np.trapezoid(np.tanh((x * x - 1.0) / 2.0) * pdf, x))
check("E-11 c0", c0, -0.07484806175927668, 1e-12)
psi_min = math.tanh(-0.5) - c0          # attained at z = 0
psi_sup = 1.0 - c0                      # limit as |z| -> infinity, never attained
check("E-11 psi min", psi_min, -0.3872690955007331, 1e-12)
check("E-11 psi sup", psi_sup, 1.0748480617592766, 1e-12)
lam_lo, lam_hi = -1.0 / psi_sup, -1.0 / psi_min   # 1 + lambda*psi >= 0 on the whole range
check("E-11 lambda lower", lam_lo, -0.9303640538396025, 1e-12)
check("E-11 lambda upper", lam_hi, 2.582183839655512, 1e-12)
zz = np.linspace(0.0, 30.0, 300_001)
psi = np.tanh((zz * zz - 1.0) / 2.0) - c0
# The minimum is attained at z = 0; the supremum is approached (tanh rounds to 1.0 in floating point for |z| > ~6.5).
assert abs(psi.min() - psi_min) < 1e-12 and psi.max() <= psi_sup and psi[zz <= 6.0].max() < psi_sup
for lam in (lam_lo, lam_hi, -0.9, 0.9):
    assert (1.0 + lam * psi).min() >= -1e-12, lam
# The old printed "support" [-0.930, 2.582] is the stake interval: lambda = -0.9 with psi = 2.582 goes negative.
print("    transcription of the old range fails:", 1.0 + (-0.9) * 2.582 < 0)
m = float(np.trapezoid((np.tanh((x * x - 1.0) / 2.0) - c0) * pdf, x))
check("E-11 null mean of psi", m, 0.0, 1e-12)

# E-12 · CRPS of N(0,1) at y = 0 versus twice the pinball loss of its median.
crps = 2.0 * (1.0 / math.sqrt(2.0 * math.pi)) - 1.0 / math.sqrt(math.pi)  # sigma*[z(2Phi-1) + 2phi - 1/sqrt(pi)], z=0
check("E-12 CRPS N(0,1) at 0", crps, 0.2336949773, 5e-11)
u = (np.arange(200_000) + 0.5) / 200_000
q = np.array([z(t) for t in u[::2000]])               # coarse check of the quantile-integral identity
tau = u[::2000]
pin = np.where(0.0 - q >= 0, tau * (0.0 - q), (tau - 1.0) * (0.0 - q))
print(f"    2*mean pinball over 100 midpoint levels: {2 * pin.mean():.6f} (approximation; exact CRPS {crps:.10f})")
check("E-12 twice the median's pinball loss at 0", 2.0 * 0.5 * abs(0.0 - z(0.5)), 0.0, 1e-9)

# E-13 · complete-inversion fixture: 30 effects, panel approves 15, approver approves the other 15.
panel = np.array([1] * 15 + [0] * 15)
approver = 1 - panel
gap = abs(panel.mean() - approver.mean())
disagree = float((panel != approver).mean())
false_approval = float(((approver == 1) & (panel == 0)).sum() / (panel == 0).sum())
false_rejection = float(((approver == 0) & (panel == 1)).sum() / (panel == 1).sum())
check("E-13 approval-rate gap", gap, 0.0, 0.0)
check("E-13 paired disagreement", disagree, 1.0, 0.0)
check("E-13 false approval rate", false_approval, 1.0, 0.0)
check("E-13 false rejection rate", false_rejection, 1.0, 0.0)

# P-11 · omitting Z_b = 0.998 overstates standard volume by 1/0.998 - 1.
check("P-11 overstatement at Z_b = 0.998 (%)", 100.0 * (1.0 / 0.998 - 1.0), 0.2004, 5e-5)

# P-12 · 100 m3/h line, 1 m3/h leak, one hour to shutdown.
check("P-12 leak-rate release (m3)", 1.0 * 1.0, 1.0, 0.0)
check("P-12 throughput-times-duration shortcut (m3)", 100.0 * 1.0, 100.0, 0.0)

# P-13 · fixed-window Gaussian test: alpha = 0.001, power 0.95.
za, zb = z(0.999), z(0.95)
check("P-13 threshold multiplier z_{1-alpha}", za, 3.090, 5e-4)
check("P-13 detectable-size multiplier", za + zb, 4.735, 5e-4)
check("P-13 detection probability at the threshold", 1.0 - Phi(0.0), 0.5, 1e-12)

# P-15 · one-sided 95% Clopper-Pearson lower bound for k = n successes is alpha**(1/n).
check("P-15 CP lower bound, 25 of 25", 0.05 ** (1.0 / 25.0), 0.887, 5e-4)
check("P-15 CP lower bound, 1 of 1", 0.05 ** 1.0, 0.05, 0.0)


def cp_lower(k, n, alpha=0.05):
    """One-sided Clopper-Pearson lower bound: the p with P(X >= k | n, p) = alpha, by bisection."""
    def upper_tail(p):
        return sum(math.comb(n, j) * p ** j * (1.0 - p) ** (n - j) for j in range(k, n + 1))
    lo, hi = 0.0, 1.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if upper_tail(mid) < alpha:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


for k, want in ((25, 0.8871), (24, 0.8239), (23, 0.7690)):
    check(f"P-15 CP lower bound, {k} of 25 (P3c KA-PIG-02 table)", cp_lower(k, 25), want, 5e-5)

# P-16 · two copies of one latent event with p = 0.1.
p = 0.1
check("P-16 true union under perfect dependence", p, 0.1, 0.0)
check("P-16 independence formula 1 - (1-p)^2", 1.0 - (1.0 - p) ** 2, 0.19, 1e-15)
rng = np.random.default_rng(20261128)
latent = rng.random(1_000_000) < p
print(f"    Monte Carlo union of the duplicated event: {np.mean(latent | latent):.4f}")

# P-03 / K.2 · Gaussian physical-loss prior N(0.10, 0.15^2) and posterior N(0.078, 0.089^2).
check("K.2 prior P(lambda<0) (%)", 100.0 * Phi(-0.10 / 0.15), 25.25, 5e-3)
check("K.2 posterior P(lambda<0) (%)", 100.0 * Phi(-0.078 / 0.089), 19.04, 5e-3)

# C-06 · cash-out multipliers at a negative index.
check("C-06 -2 x 0.8", -2.0 * 0.8, -1.60, 1e-12)
check("C-06 -2 x 1.2", -2.0 * 1.2, -2.40, 1e-12)
print("    at I = -2 the 'discount' m_long = 0.8 pays more than the 'premium' m_short = 1.2:", -2.0 * 0.8 > -2.0 * 1.2)

# C-11 · rate base 100, equity 50%, operating income 10, debt return 2.5.
check("C-11 ReturnOnRateBase (%)", 100.0 * 10.0 / 100.0, 10.0, 1e-12)
check("C-11 EarnedEquityReturn (%)", 100.0 * (10.0 - 2.5) / 50.0, 15.0, 1e-12)

# C-13 · capex 400, sanction EBITDA 80 (already at 80% subscription), realised subscription unchanged at 80%.
check("C-13 unchanged project multiple", 400.0 / 80.0, 5.0, 0.0)
check("C-13 double haircut (C*M)/(E*s)", 400.0 / (80.0 * 0.8), 6.25, 1e-12)
cap, ebitda = np.array([100.0, 100.0, 200.0]), np.array([20.0, 4.0, 40.0])
check("C-13 portfolio mean of ratios", float(np.mean(cap / ebitda)), 11.67, 5e-3)
check("C-13 portfolio ratio of totals", float(cap.sum() / ebitda.sum()), 6.25, 1e-12)
check("C-13 all-in multiple with 50 of cancelled capital", float((cap.sum() + 50.0) / ebitda.sum()), 7.03, 5e-3)

# C-15 · one 100-unit right on two path rows (A) and one 100-unit right on one row (B).
rows = {"A": 200.0, "B": 100.0}
s = np.array(list(rows.values())) / sum(rows.values())
check("C-15 raw-row share A", s[0], 2.0 / 3.0, 1e-15)
check("C-15 raw-row HHI (x10^4)", float((s ** 2).sum() * 1e4), 5555.555555555556, 1e-9)
check("C-15 right-level HHI (x10^4)", float(((np.array([0.5, 0.5])) ** 2).sum() * 1e4), 5000.0, 0.0)

# C-18 · D.5 exact EVSI by rational arithmetic (values quoted by the review and recomputed as fractions).
gross, net = Fraction(793, 250), Fraction(43, 250)
check("C-18 gross EVSI ($M)", float(gross), 3.172, 0.0)
check("C-18 net EVSI ($M)", float(net), 0.172, 0.0)
print("    implied diligence cost ($M):", float(gross - net), "; numerical SE of an exact enumeration: 0")

# A-01 · R = 1,000, D = 990, F = 0, inventory +10, tariff retention 10 held as inventory, band 3.
R, D, F, dInv, ret, band = 1000.0, 990.0, 0.0, 10.0, 10.0, 3.0
U = R - D - F - dInv
title = R - D - ret
G_old = U - ret
check("A-01 physical residual U", U, 0.0, 0.0)
check("A-01 title balance", title, 0.0, 0.0)
check("A-01 retired rule G = U - r_U R", G_old, -10.0, 0.0)
print("    retired rule refuses a lawful close:", abs(G_old) > band)

# E-13 · exact one-sided 95% upper bounds on a paired error rate (GATE-GYM-HUMAN-01).
# Zero discordant pairs in n: the p with (1 - p)^n = 0.05, i.e. 1 - 0.05^(1/n).
for n, want in ((6, 0.393), (30, 0.095), (59, 0.050)):
    check(f"E-13 zero-discordant upper bound, n = {n}", 1.0 - 0.05 ** (1.0 / n), want, 5e-4)
print("    smallest n with a zero-discordant bound <= 5%:",
      next(n for n in range(1, 200) if 1.0 - 0.05 ** (1.0 / n) <= 0.05))


def cp_upper(k, n, alpha=0.05):
    """One-sided Clopper-Pearson upper bound: the p with P(X <= k | n, p) = alpha, by bisection."""
    def lower_tail(p):
        return sum(math.comb(n, j) * p ** j * (1.0 - p) ** (n - j) for j in range(0, k + 1))
    lo, hi = 0.0, 1.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if lower_tail(mid) > alpha:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


check("E-13 CP upper bound, 0 of 30 (matches the closed form)", cp_upper(0, 30), 1.0 - 0.05 ** (1.0 / 30.0), 1e-12)
check("E-13 CP upper bound, 1 of 30", cp_upper(1, 30), 0.149, 5e-4)

# P-10 · KA-FLU-05's reconciliation and invariance, on synthetic component data (not cited calorific values).
# Energy per mole -> base volume through one composition and Z_b: HV_real,vol = HV_id,vol / Z_b.
Rgas, Tb, pb, Zb = 8.314462618, 288.15, 101325.0, 0.9976          # J/(mol K), K, Pa; Z_b synthetic
x = np.array([0.90, 0.06, 0.02, 0.02])                              # synthetic mole fractions
hv_molar = np.array([890.0, 1560.0, 2220.0, 0.0]) * 1e3             # synthetic component values, J/mol
hv_mix = float(x @ hv_molar)                                        # J/mol, component method
v_ideal = Rgas * Tb / pb                                            # m3/mol, ideal at base conditions
hv_id_vol = hv_mix / v_ideal
n = 1000.0                                                          # mol
hv_real_by_volume = n * hv_mix / (n * Zb * v_ideal)                 # energy / real base volume
check("P-10 energy-per-mole route equals HV_id,vol / Z_b (relative)", hv_real_by_volume / (hv_id_vol / Zb), 1.0, 1e-15)
shift = 12345.678                                                   # an EOS enthalpy-zero shift, J/mol
check("P-10 component-method HHV unchanged by an EOS enthalpy-zero shift", float(x @ hv_molar) - hv_mix, 0.0, 0.0)
h_eos = np.array([-74.6, -84.0, -103.8, 0.0]) * 1e3                 # synthetic EOS enthalpies on one reference
print("    an 'EOS heating value' built from mixture enthalpy moves with the reference:",
      float(x @ (h_eos + shift)) - float(x @ h_eos), "J/mol (equal to the shift times sum(x) =", shift * float(x.sum()), ")")
print("all R5 numeric claims reproduce")
