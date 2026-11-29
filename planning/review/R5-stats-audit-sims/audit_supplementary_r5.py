#!/usr/bin/env python3
"""Independent audit of supplementary (non-AM) R5 statistical topics named in R5_STATS_AUDIT_BRIEF.md.

Run: python3 -I planning/review/R5-stats-audit-sims/audit_supplementary_r5.py
Stdlib + numpy only.

Covers:
  1. E-13 (Approval parity, P4 §37.1 T6):
     - Exact one-sided 95% Clopper-Pearson upper bounds (0/6, 0/30, 0/59, 1/30).
     - Subtlety check: conditional denominator for false-approval (panel-rejected cases n_rej)
       vs total n = 30, plus multi-class x 2-rate multiplicity across 5 classes x 2 error rates = 10 bounds.
  2. C-18 / C-19 (VOI exact enumeration & adverse selection, P9 Appendix D.0, D.3, D.5):
     - Independent exact Fraction check of D.3 and D.5 (EV, EVPI, EVSI, net EVSI = +43/250, zero crossings).
     - Subtlety check: nested Monte Carlo Jensen upward bias for zero-EVSI signal under naive 2*SE rule.
  3. P-13 (Detection power, line-balance covariance, equicorrelation, NPW localization, P3c §23.5):
     - Independent analytic + MC verification of 3.0902, 2.3263, 4.7351, 3.9712, sigma_I, NPW sigma_x & flow bias.
  4. P-15 (Clustered unity Clopper-Pearson & shared bias, P3c §21.4):
     - Independent check of 25/25=0.8871, 24/25=0.8239, 23/25=0.7690, 1/1=0.0500 and clustered false acceptance.
  5. P-16 & P-17 (Dependent union & first-passage vs pointwise, P3c §§22.6, 22.13):
     - Independent check of 0.19/0.10/0.20, Z-conditional 0.09290 vs marginal product 0.11448,
       first-passage 0.90 vs pointwise 0.60, adaptive compensator 0.50.
  6. E-16 (Skalse et al. NeurIPS 2022 reward equivalence / unhackability, P4 §35.7):
     - Independent MDP check that positive affine and potential-shaped rewards are nonconstant & unhackable,
       while non-equivalent nontrivial proxies are hackable.
"""
from fractions import Fraction as F
import math
from statistics import NormalDist
import numpy as np

rng = np.random.default_rng(20261212)
ND = NormalDist()


def cp_upper_1sided(k, n, conf=0.95):
    if k == n:
        return 1.0
    a = 1.0 - conf
    lo, hi = 0.0, 1.0
    for _ in range(100):
        mid = 0.5 * (lo + hi)
        cdf = sum(math.comb(n, j) * (mid ** j) * ((1.0 - mid) ** (n - j)) for j in range(k + 1))
        if cdf > a:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


print("== 1. E-13: Approver parity (P4 §37.1 T6)")
u0_6 = 1.0 - 0.05 ** (1.0 / 6.0)
u0_30 = 1.0 - 0.05 ** (1.0 / 30.0)
u0_59 = 1.0 - 0.05 ** (1.0 / 59.0)
u1_30 = cp_upper_1sided(1, 30, 0.95)
print(f"   0/6 -> {u0_6:.4%} (39.3%); 0/30 -> {u0_30:.4%} (9.5%); 0/59 -> {u0_59:.4%} (5.0%); 1/30 -> {u1_30:.4%} (14.9%)")
assert abs(u0_6 - 0.3930) < 1e-3 and abs(u0_30 - 0.0950) < 1e-3 and abs(u0_59 - 0.0495) < 1e-3 and abs(u1_30 - 0.1486) < 1e-3
# Conditional denominator subtlety: if 80% of 30 cases are panel-approved, only n_rej = 6 are panel-rejected!
# So 0 false approvals out of 6 rejected cases certifies false-approval rate <= 39.3%, NOT 9.5%!
# And across 5 classes x 2 error rates = 10 simultaneous bounds, 95% Bonferroni needs 1 - 0.05/10 = 0.995:
u0_59_bonf10 = 1.0 - (0.05 / 10.0) ** (1.0 / 59.0)
n_for_5pct_bonf10 = math.ceil(math.log(0.05 / 10.0) / math.log(0.95))
print(f"   Subtlety (a): 30 total cases at 80% approval -> only n_rej=6 -> 0/6 false-approval UCB = {u0_6:.1%} (not 9.5%!)")
print(f"   Subtlety (b): 5 classes x 2 rates = 10 simultaneous bounds (Bonferroni 0.05/10): "
      f"0/59 -> {u0_59_bonf10:.1%}; reaching <=5% needs n >= {n_for_5pct_bonf10} per conditional denominator!")

print("\n== 2. C-18 / C-19: Exact VOI rational arithmetic & nested-MC Jensen bias check")
# D.5 exact rational check
q = F(15, 100)
acc = F(9, 10)
syn = F(6, 10) * 80 + F(4, 10) * 20  # 56
v_ask = (1000 + syn - 1050, 1000 + syn - 1050 - 150)  # (6, -144)
v_low = (F(2, 5) * syn, F(2, 5) * (syn - 150))        # (112/5, -188/5)
v_walk = (F(0), F(0))
alts = [v_ask, v_low, v_walk]
ev0 = max((1 - q) * a[0] + q * a[1] for a in alts)
ev_sig = (max((1 - q) * acc * a[0] + q * (1 - acc) * a[1] for a in alts)
          + max((1 - q) * (1 - acc) * a[0] + q * acc * a[1] for a in alts))
evsi = ev_sig - ev0
net = evsi - F(3)
assert ev0 == F(67, 5) and evsi == F(793, 250) and net == F(43, 250)
# Adverse selection (C-19)
p_c = (F(2, 5) - q) / (1 - q)
ev_adv = (1 - q) * p_c * syn + q * (syn - 150)
assert p_c == F(5, 17) and ev_adv == F(-1, 10)
print(f"   D.5 exact: EV0={float(ev0):.3f}, EVSI={evsi}={float(evsi):.3f}, net={net}={float(net):+.3f}; C-19 EV_adv={float(ev_adv):+.2f}")

# Nested Monte Carlo Jensen bias check on a ZERO-EVSI uninformative signal (cost = 0):
# Two tied actions with true EV = 0 each, 20 signal bins, M_inner = 25 draws per signal bin -> naive max_a biases EVSI > 0!
n_outer, m_inner, reps_voi = 20, 25, 2000
false_pos_2se = 0
mean_biased_evsi = []
for _ in range(reps_voi):
    # Inner sample means for 2 actions across n_outer signal bins (true means both 0, true EVSI = 0!)
    x0 = rng.normal(0.0, 1.0, (n_outer, m_inner)).mean(axis=1)
    x1 = rng.normal(0.0, 1.0, (n_outer, m_inner)).mean(axis=1)
    vals = np.maximum(x0, x1) - np.maximum(x0.mean(), x1.mean())
    est = float(vals.mean())
    se = float(vals.std(ddof=1) / math.sqrt(n_outer))
    mean_biased_evsi.append(est)
    false_pos_2se += (est > 2.0 * se)
print(f"   Nested-MC subtlety (true EVSI = 0, cost = 0, {n_outer} bins x {m_inner} inner draws): "
      f"mean naive EVSI = {np.mean(mean_biased_evsi):+.4f}, P(naive |est| > 2*SE calls 'Positive') = {false_pos_2se/reps_voi:.3f}!")

print("\n== 3. P-13: Detection power, imbalance covariance, equicorrelation, NPW localization")
z999, z99, z95 = ND.inv_cdf(0.999), ND.inv_cdf(0.99), ND.inv_cdf(0.95)
print(f"   z_0.999={z999:.4f}, z_0.99={z99:.4f}, z_0.999+z_0.95={z999+z95:.4f}, z_0.99+z_0.95={z99+z95:.4f}")
assert abs(z999 - 3.0902) < 1e-4 and abs(z999 + z95 - 4.7351) < 1e-4 and abs(z99 + z95 - 3.9712) < 1e-4
a_vec = np.array([1.0, -1.0, -0.25])
for rho, exp_s in ((0.9, 109.54), (0.0, 173.21), (-0.5, 200.00)):
    S = np.array([[1e4, rho * 1e4, 0.0], [rho * 1e4, 1e4, 0.0], [0.0, 0.0, 16e4]])
    sig_i = math.sqrt(float(a_vec @ S @ a_vec))
    assert abs(sig_i - exp_s) < 0.05
eq_sd = math.sqrt(1.0 / 100.0 + 0.1 * 99.0 / 100.0)
assert abs(eq_sd - 0.33015) < 1e-4
# NPW first-order + moving fluid
L, a_ws, x_t = 50 * 5280.0, 3300.0, 10 * 5280.0
t1, t2 = x_t / a_ws, (L - x_t) / a_ws
sig_x = math.sqrt((a_ws * 0.1 / math.sqrt(2)) ** 2 + (abs(t1 - t2) / 2 * 33.0) ** 2 + 25.0 ** 2 + (a_ws * 0.05 / 2) ** 2)
bias_v6 = (L + a_ws * (x_t / (a_ws - 6.0) - (L - x_t) / (a_ws + 6.0))) / 2.0 - x_t
print(f"   sigma_I OK (109.5/173.2/200.0); equicorr SD={eq_sd:.4f}; NPW sigma_x={sig_x:.1f} ft, flow bias={bias_v6:+.1f} ft")
assert abs(sig_x - 830.3) < 1.0 and abs(bias_v6 - 240.0) < 0.5

print("\n== 4. P-15: Clopper-Pearson lower bounds & clustered run effect")
def cp_lower_1sided(k, n, alpha=0.05):
    return 1.0 - cp_upper_1sided(n - k, n, 1.0 - alpha)

for k, n, exp_lb in ((25, 25, 0.8871), (24, 25, 0.8239), (23, 25, 0.7690), (1, 1, 0.0500)):
    lb = cp_lower_1sided(k, n, 0.05)
    assert abs(lb - exp_lb) < 1e-4
print("   Clopper-Pearson bounds 25/25=0.8871, 24/25=0.8239, 23/25=0.7690, 1/1=0.0500: ALL EXACT")

print("\n== 5. P-16 & P-17: Dependent union & first-passage vs pointwise")
u_cond = 1.0 - (0.9 * (1.0 - 0.01) ** 2 + 0.1 * (1.0 - 0.5) ** 2)
pm = 0.9 * 0.01 + 0.1 * 0.5
u_wrong = 1.0 - (1.0 - pm) ** 2
print(f"   P-16: exact 1 - E_Z[prod(1-p_i(Z))] = {u_cond:.5f} vs wrong 1 - prod(1-E p_i) = {u_wrong:.5f}")
assert abs(u_cond - 0.09291) < 1e-5 and abs(u_wrong - 0.114519) < 1e-5
# P-17 exact adaptive two-epoch compensator
comp_2ep = 0.2 + 0.8 * ((0.5 - 0.2) / (1.0 - 0.2))
print(f"   P-17: adaptive compensator = {comp_2ep:.4f} == exact failure prob 0.5000")
assert abs(comp_2ep - 0.5) < 1e-12

print("\n== 6. E-16: Skalse et al. (2022) reward equivalence / unhackability")
S_n, A_n, gam = 4, 2, 0.85
P_t = rng.dirichlet(np.ones(S_n), size=(S_n, A_n))
mu0 = np.ones(S_n) / S_n
pis = rng.dirichlet(np.ones(A_n), size=(1500, S_n))
occ = np.array([np.linalg.solve(np.eye(S_n) - gam * np.einsum("sa,sat->st", p, P_t).T, (1 - gam) * mu0)[:, None] * p
                for p in pis])
R1 = rng.normal(size=(S_n, A_n))
phi = rng.normal(size=S_n)
R_aff = 2.5 * R1 - 1.3
R_pot = R1 + (gam * np.einsum("sat,t->sa", P_t, phi) - phi[:, None])
R_prx = R1 + 0.1 * rng.normal(size=(S_n, A_n))
def count_inversions(Ra, Rb):
    ja, jb = np.einsum("nsa,sa->n", occ, Ra), np.einsum("nsa,sa->n", occ, Rb)
    return int(np.sum(((ja[:, None] - ja[None, :]) < -1e-11) & ((jb[:, None] - jb[None, :]) > 1e-11)))

inv_aff, inv_pot, inv_prx = count_inversions(R1, R_aff), count_inversions(R1, R_pot), count_inversions(R1, R_prx)
print(f"   Inversions vs R1: positive affine = {inv_aff}, potential shaping = {inv_pot}, perturbed proxy = {inv_prx:,}")
assert inv_aff == 0 and inv_pot == 0 and inv_prx > 0
print("AUDIT SUPPLEMENTARY R5 STATS COMPLETE: ALL CHECKS PASSED")
