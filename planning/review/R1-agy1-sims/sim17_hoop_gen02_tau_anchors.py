#!/usr/bin/env python3
"""
sim17_hoop_gen02_tau_anchors.py
Demonstrates two defects in GATE-HOOP-GEN-02 (D-33 / §31.4 / §52.3):
  1. At P=5 fixed policies, including 2 trivially weak anchors (FloorOnly, Random)
     lets the 3 serious elective policies have NEGATIVE rank correlation (tau = -0.333,
     #1 policy dropping to dead last!) while overall Kendall tau = +0.60 PASSES!
  2. Without a within-family MC precision floor, finite-sample Monte Carlo noise
     can randomly drag a true tau=0.70 panel below tau < 0.2 and trigger permanent
     withdrawal of integrity ranks from every channel!
NumPy + Python stdlib only.
"""
import numpy as np


def kendall_tau(r1, r2):
    n = len(r1)
    conc = disc = 0
    for i in range(n):
        for j in range(i + 1, n):
            s = (r1[i] - r1[j]) * (r2[i] - r2[j])
            if s > 0:
                conc += 1
            elif s < 0:
                disc += 1
    return (conc - disc) / (0.5 * n * (n - 1))


def main():
    rng = np.random.default_rng(20261128)
    print("=== sim17: GATE-HOOP-GEN-02 Dumb-Anchor Loophole & MC False-Withdrawal Risk ===")

    # 1. Exact deterministic counterexample at P = 5 policies
    # Policies: [Elective-A, Elective-B, Elective-C, RandomDigs, FloorOnly]
    fam1 = [1, 2, 3, 4, 5]
    fam2 = [3, 1, 2, 4, 5]  # Elective-A drops from #1 to #3 (dead last among elective policies!)
    tau_all5 = kendall_tau(fam1, fam2)
    tau_elective3 = kendall_tau(fam1[:3], fam2[:3])
    print("1. Deterministic counterexample (P=5 = 3 serious elective + 2 weak anchors):")
    print(f"   Family 1 ranks: {fam1} | Family 2 ranks: {fam2}")
    print(f"   Overall 5-policy Kendall tau:      {tau_all5:+.3f} >= 0.60 (PASSES GATE-HOOP-GEN-02!)")
    print(f"   Serious 3-policy Kendall tau:      {tau_elective3:+.3f} (NEGATIVE! #1 dropped to dead last!)")

    # 2. Random-order Monte Carlo over 3 generator families when 2 weak anchors stay at #4,#5
    # and the 3 serious elective policies are PURE RANDOM permutations across families!
    n_mc = 10_000
    false_pass_with_2_anchors = 0
    false_pass_5_elective = 0
    for _ in range(n_mc):
        # 2 anchors fixed at #4,#5, top 3 random
        f = [list(rng.permutation([1, 2, 3])) + [4, 5] for _ in range(3)]
        t_min = min(kendall_tau(f[0], f[1]), kendall_tau(f[0], f[2]), kendall_tau(f[1], f[2]))
        if t_min >= 0.6 - 1e-12:
            false_pass_with_2_anchors += 1
        # Fixed: 5 genuine non-dominated elective policies (no weak anchors), pure random null
        g = [list(rng.permutation([1, 2, 3, 4, 5])) for _ in range(3)]
        t_min_g = min(kendall_tau(g[0], g[1]), kendall_tau(g[0], g[2]), kendall_tau(g[1], g[2]))
        if t_min_g >= 0.6 - 1e-12:
            false_pass_5_elective += 1
    print(f"   Null false-pass (3 families, serious policies random): "
          f"with 2 anchors={false_pass_with_2_anchors/n_mc:.2%} vs 5 non-dominated={false_pass_5_elective/n_mc:.2%}")

    # 3. Finite-MC false-withdrawal risk (tau < 0.2 triggers permanent withdrawal!)
    # True values across 5 policies in 3 families: all agree on order [5.0, 4.0, 3.0, 2.0, 1.0] (true tau = +1.0!)
    # Compare low MC precision (SE = 1.2) vs precision-floored MC (SE = 0.25, separates adjacent pairs by 4 SE).
    true_vals = np.array([5.0, 4.0, 3.0, 2.0, 1.0])
    for label, se_mc in [("Low MC precision (SE=1.2)", 1.2), ("Fixed MC precision floor (SE=0.25)", 0.25)]:
        withdraw = 0
        pass_06 = 0
        for _ in range(n_mc):
            obs = [true_vals + rng.normal(0.0, se_mc, size=5) for _ in range(3)]
            ranks = [np.argsort(np.argsort(-o)) + 1 for o in obs]
            t_min = min(kendall_tau(ranks[0], ranks[1]),
                        kendall_tau(ranks[0], ranks[2]),
                        kendall_tau(ranks[1], ranks[2]))
            if t_min < 0.2 - 1e-12:
                withdraw += 1
            if t_min >= 0.6 - 1e-12:
                pass_06 += 1
        print(f"2. True tau = +1.00 | {label}: false withdrawal (tau<0.2)={withdraw/n_mc:.2%}, pass (tau>=0.6)={pass_06/n_mc:.2%}")


if __name__ == "__main__":
    main()
