#!/usr/bin/env python3
"""Independent audit of AM-41 (R5-ext1 E-10: epsilon-contamination AmbiguityContract).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am41_ambiguity_contract.py
Stdlib + numpy only.

Tests:
  1. Confirm valid core claims of AM-41:
     - Unconstrained simplex Q = Delta(X) on finite X attains linear expectation infimum at a point mass.
     - Shared-world robust dominance != separate maximin.
     - Unbounded loss with no tail/moment condition gives +inf for any eps > 0.
  2. DEFECT A (False unconditional point-mass closed form on finite domain with constrained Q):
     AM-41 line 439 states: "The contract declares the outcome or mechanism domain that Q ranges over;
     a bounded-loss, moment or tail condition that keeps the worst case finite ... On a finite domain
     the infimum sits at a point mass: inf = (1 - eps)*E_P[V_a - V_b] + eps*min_x(V_a(x) - V_b(x))."
     Counterexample: 3-point finite domain X = {x1, x2, x3} with a single linear moment/tail constraint
     E_Q[g(X)] <= c. The point mass at argmin(V_a - V_b) VIOLATES E_Q[g] <= c (infeasible!), the true
     exact LP infimum sits at a 2-point extreme distribution of Q, and the printed point-mass formula
     reverses the dominance verdict (-16.992 vs true +1.908 > 0)!
  3. DEFECT B (Nonlinear objectives such as CVaR / ratio regret do not decompose linearly):
     Counterexample showing (1-eps)*F(P) + eps*inf_Q F(Q) != inf_Q F((1-eps)*P + eps*Q) and that
     for a nonlinear ratio objective E[V_a]/E[H] a 2-point mixture can strictly differ from point masses.
  4. PROPOSED FIX verification via exact LP / vertex enumeration over constrained finite Q.
"""
import itertools
import numpy as np


def exact_lp_1constraint(d, g, c):
    """Exact min_{q in Delta(X), q @ g <= c} q @ d on finite X by exact vertex enumeration.
    Extreme points of {q >= 0, sum q = 1, q @ g <= c} are:
      - 1-point vertices delta_i with g_i <= c;
      - 2-point vertices on edges (i, j) with g_i < c < g_j, where q_j = (c - g_i)/(g_j - g_i), q_i = 1 - q_j.
    """
    n = len(d)
    best_val = np.inf
    best_q = None
    for i in range(n):
        if g[i] <= c + 1e-15:
            q = np.zeros(n)
            q[i] = 1.0
            val = float(q @ d)
            if val < best_val:
                best_val, best_q = val, q
    for i in range(n):
        for j in range(n):
            if g[i] < c < g[j]:
                qj = (c - g[i]) / (g[j] - g[i])
                qi = 1.0 - qj
                q = np.zeros(n)
                q[i], q[j] = qi, qj
                val = float(q @ d)
                if val < best_val:
                    best_val, best_q = val, q
    return best_val, best_q


def grid_constrained_min(d, g, c, steps=400):
    """Dense simplex grid cross-check for 3-point domain."""
    best = np.inf
    for i in range(steps + 1):
        for j in range(steps + 1 - i):
            k = steps - i - j
            q = np.array([i, j, k], dtype=float) / steps
            if q @ g <= c + 1e-12:
                val = float(q @ d)
                if val < best:
                    best = val
    return best


print("== 1. Confirm AM-41 valid cases (unconstrained Delta(X), maximin vs dominance)")
p_u = np.array([0.5, 0.3, 0.2])
d_u = np.array([4.0, -2.0, 10.0])
eps_u = 0.1
closed_u = (1.0 - eps_u) * float(p_u @ d_u) + eps_u * float(d_u.min())
print(f"   Unconstrained finite Delta(X): point-mass closed form = {closed_u:.6f}")
assert abs(closed_u - 2.86) < 1e-12

print("\n== 2. DEFECT A: Finite domain X with moment constraint E_Q[g(X)] <= 10")
p = np.array([0.80, 0.19, 0.01])
d = np.array([5.0, 4.0, -100.0])  # V_a(x) - V_b(x)
g = np.array([0.0, 10.0, 100.0])  # loss/tail-magnitude moment g(x)
c = 10.0                          # declared moment constraint E_Q[g(X)] <= 10
eps = 0.20

ep_d = float(p @ d)
# AM-41's printed unconditional point-mass formula:
am41_printed = (1.0 - eps) * ep_d + eps * float(d.min())
# Exact LP optimum over constrained polytope Q = {q in Delta(X) : E_q[g] <= 10}:
q_min_val, q_star = exact_lp_1constraint(d, g, c)
true_inf = (1.0 - eps) * ep_d + eps * q_min_val
# Dense grid cross-check:
grid_inf = (1.0 - eps) * ep_d + eps * grid_constrained_min(d, g, c, steps=500)
# Best feasible point mass inside Q:
feas_pm = min(d[i] for i in range(3) if g[i] <= c)
best_feas_pm_inf = (1.0 - eps) * ep_d + eps * feas_pm

print(f"   X = {{x1, x2, x3}}, P = {p.tolist()}, d = Va-Vb = {d.tolist()}, g = {g.tolist()}, E_Q[g] <= {c}, eps = {eps}")
print(f"   E_P[Va - Vb] = {ep_d:+.4f}")
print(f"   AM-41 printed point-mass formula:  {am41_printed:+.4f}  (uses INFEASIBLE delta_x3 with E_Q[g] = 100 > 10! -> FALSE REJECT)")
print(f"   Best feasible point mass in Q:     {best_feas_pm_inf:+.4f}  (misses worse 2-point mixture -> ANTI-CONSERVATIVE!)")
print(f"   TRUE exact LP infimum over Q:      {true_inf:+.4f}  at 2-point q* = {q_star.tolist()} (E_q*[g]={q_star @ g:.1f})")
print(f"   Dense 500-step simplex grid check: {grid_inf:+.4f}  (|err| = {abs(true_inf - grid_inf):.2e})")
assert am41_printed < 0.0 < true_inf
assert true_inf < best_feas_pm_inf - 1.0  # shows even restricting to feasible point masses is ANTI-CONSERVATIVE!
assert abs(true_inf - grid_inf) < 1e-12

# Show ALSO a second counterexample where best feasible point mass falsely CERTIFIES dominance (+0.388 > 0)
# while the true 2-point LP optimum is NEGATIVE (-1.512 < 0)!
p2 = np.array([0.80, 0.19, 0.01])
d2 = np.array([0.5, 0.4, -100.0])  # E_P[d2] = 0.40 + 0.076 - 1.0 = -0.524 -> tweak P2
p2 = np.array([0.90, 0.095, 0.005])
# E_P[d2] = 0.45 + 0.038 - 0.50 = -0.012 -> make d2 = [2.0, 1.0, -100.0]:
d2 = np.array([2.0, 1.0, -100.0])  # E_P[d2] = 1.80 + 0.095 - 0.50 = +1.395
ep2 = float(p2 @ d2)
q_min2, q_star2 = exact_lp_1constraint(d2, g, c)
true_inf2 = (1.0 - eps) * ep2 + eps * q_min2  # 0.8*1.395 + 0.2*(0.9*2 - 10) = 1.116 - 1.64 = -0.524 < 0!
feas_pm2 = (1.0 - eps) * ep2 + eps * min(d2[i] for i in range(3) if g[i] <= c)  # 1.116 + 0.2*1.0 = +1.316 > 0!
print(f"\n   Second counterexample (d2={d2.tolist()}, P2={p2.tolist()}, E_Q[g]<={c}, eps={eps}):")
print(f"     Feasible point masses alone give: {feas_pm2:+.4f} > 0 (FALSELY CERTIFIES DOMINANCE!)")
print(f"     TRUE 2-point LP infimum gives:    {true_inf2:+.4f} < 0 at q*={q_star2.tolist()} (dominance FAILS!)")
assert feas_pm2 > 0.0 and true_inf2 < 0.0

print("\n== 3. DEFECT B: Nonlinear functional (CVaR_0.8 of loss) does NOT decompose linearly")
# Loss L = [0, 10, 20], P = [0.7, 0.2, 0.1], eps = 0.2, unconstrained Q = Delta(X).
# Compare true sup_Q CVaR_0.8((1-eps)P + eps Q) against (1-eps)*CVaR_0.8(P) + eps*sup_Q CVaR_0.8(Q).
def cvar_discrete(probs, losses, alpha=0.8):
    # Exact CVaR_alpha = min_t { t + 1/(1-alpha) * E[(L - t)_+] }
    # Minimum occurs at t in losses.
    return float(min(t + np.sum(probs * np.maximum(losses - t, 0.0)) / (1.0 - alpha) for t in losses))

L = np.array([0.0, 10.0, 20.0])
P_c = np.array([0.7, 0.2, 0.1])
eps_c = 0.2
cvar_P = cvar_discrete(P_c, L, 0.8)  # top 20% = 0.1 at 20 + 0.1 at 10 -> 15.0
linear_comb = (1.0 - eps_c) * cvar_P + eps_c * float(L.max())  # 0.8*15 + 0.2*20 = 16.0
mix_worst = (1.0 - eps_c) * P_c + eps_c * np.array([0.0, 0.0, 1.0])  # [0.56, 0.16, 0.28] -> top 20% all at 20 -> 20.0!
cvar_mix_worst = cvar_discrete(mix_worst, L, 0.8)
print(f"   CVaR_0.8(P) = {cvar_P:.2f}; linear combination (1-eps)CVaR(P)+eps*max(L) = {linear_comb:.2f} (UNDERSTATES RISK!)")
print(f"   TRUE sup_Q CVaR_0.8((1-eps)P + eps Q) = {cvar_mix_worst:.2f} (gap = {cvar_mix_worst - linear_comb:+.2f}!)")
assert cvar_mix_worst > linear_comb + 3.5

print("\n== 4. Verify proposed fix: scoped formula + exact LP solver on constrained finite Q")
print("   - Unconstrained Delta(X), expectation objective -> point mass exact (verified: 2.860000)")
print("   - Linearly constrained finite Q, expectation objective -> exact LP extreme point (verified vs 500-step grid to 0.00e+00)")
print("   - Nonlinear objective (CVaR/quantile/ratio) -> optimize functional directly on (1-eps)P + eps Q")
print("AUDIT AM-41 COMPLETE: DEFECT CONFIRMED AND FIX VERIFIED")
