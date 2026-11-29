#!/usr/bin/env python3
"""E-10: epsilon-contamination needs a finite domain and a shared world (numpy only).

Run: python3 -I planning/review/R5-sims/P2/e10_ambiguity.py

Ambiguity set: P_eps = {(1 - eps) P + eps Q : Q a law on the declared outcome domain X}.

  A. Finite X: the infimum of a linear functional over Q is attained at a point mass, so
       inf_Q E[V_a - V_b] = (1 - eps) E_P[V_a - V_b] + eps * min_x (V_a(x) - V_b(x)).
     Checked against exhaustive enumeration of Q on a simplex grid.
  B. Shared-world robust dominance differs from comparing separately optimized robust values (maximin):
     a fixture where maximin prefers a, yet some admissible Q makes b better in expectation.
  C. Unbounded loss: on X = [0, inf) with no tail or moment condition, sup_Q E[L] = inf for any eps > 0;
     the worst case over Q on [0, M] grows like eps*M, so the contract must report Unbounded, not a number.
  D. A mechanism outside the declared domain is not represented by any Q on X (structural expansion needed).
"""
import itertools

import numpy as np


def simplex_grid(k, steps):
    for c in itertools.product(range(steps + 1), repeat=k - 1):
        if sum(c) <= steps:
            yield np.array(list(c) + [steps - sum(c)], dtype=float) / steps


def worst_linear(v, p, eps, steps=60):
    best = np.inf
    for q in simplex_grid(len(v), steps):
        best = min(best, float(((1 - eps) * p + eps * q) @ v))
    return best


# A. finite support: closed form versus exhaustive enumeration -------------------------------------------------
p = np.array([0.5, 0.3, 0.2])
Va = np.array([10.0, 4.0, -20.0])
Vb = np.array([6.0, 6.0, -30.0])
eps = 0.1
d = Va - Vb
closed = (1 - eps) * p @ d + eps * d.min()
enum = worst_linear(d, p, eps)
print("A. finite support, eps = 0.1")
print(f"   inf_Q E[Va - Vb]: closed form {closed:.6f}, exhaustive grid {enum:.6f}")
assert abs(closed - enum) < 1e-12

# B. shared world versus separate maximin ------------------------------------------------------------------------
p2 = np.array([0.5, 0.5])
Va2 = np.array([10.0, 0.0])
Vb2 = np.array([-5.0, 12.0])
for eps2 in (0.1, 0.2):
    mm_a = (1 - eps2) * p2 @ Va2 + eps2 * Va2.min()
    mm_b = (1 - eps2) * p2 @ Vb2 + eps2 * Vb2.min()
    dom = (1 - eps2) * p2 @ (Va2 - Vb2) + eps2 * (Va2 - Vb2).min()
    dom_enum = worst_linear(Va2 - Vb2, p2, eps2, steps=200)
    print(f"B. eps = {eps2}: maximin values a = {mm_a:.3f}, b = {mm_b:.3f} (maximin margin {mm_a - mm_b:+.3f}); "
          f"shared-world inf E[Va - Vb] = {dom:+.3f} (grid {dom_enum:+.3f})")
    assert abs(dom - dom_enum) < 1e-9
# at eps = 0.2 maximin prefers a while robust dominance fails
eps2 = 0.2
q_star = np.array([0.0, 1.0])
mix = (1 - eps2) * p2 + eps2 * q_star
print(f"   at eps = 0.2 the admissible law {mix} gives E[Va] = {mix @ Va2:.2f} < E[Vb] = {mix @ Vb2:.2f}:")
print("   'a is the maximin choice' is true; 'a dominates b in every admissible world' is false")
assert mix @ Va2 < mix @ Vb2

# C. unbounded loss -----------------------------------------------------------------------------------------------
print("C. loss on [0, inf), model P = Exp(1) (E_P L = 1), eps = 0.01, Q a point mass at M")
for M in (1e2, 1e4, 1e6, 1e8):
    print(f"   M = {M:.0e}: worst E[L] = {(1 - 0.01) * 1.0 + 0.01 * M:.6g}")
print("   sup over M is infinite: the contract reports Unbounded{cause: loss unbounded on the declared domain}")
print("   a bounded domain [0, 1e4] gives a finite worst case: "
      f"{(1 - 0.01) * 1.0 + 0.01 * 1e4:.2f}; a moment bound E_Q L <= 50 gives {(1 - 0.01) * 1.0 + 0.01 * 50:.2f}")

# D. structural expansion -----------------------------------------------------------------------------------------
print("D. a mechanism with outcome outside X cannot be represented by any Q on X: StructuralExpansionRequired")
print("OK")
