#!/usr/bin/env python3
"""
sim08_information_relaxation_breaks.py
Demonstrates three validity/tightness failures of naive Brown-Smith-Sun (2010)
H_hi bounds in Hydrotest:
  1. Endogenous information purchases (check meter / extra ILI): a linear martingale
     penalty dual-feasible for the no-purchase filtration F^0 VIOLATES dual feasibility
     and produces V_ub < V* (invalid upper bound!).
  2. Decision-dependent hazard (RegHazard): fixing N-SCRIPT's realized reset event in
     the hindsight LP VIOLATES V_ub >= V*!
  3. Hindsight optimization over (T, U] instead of fixing pi_cont inflates H_hi by >3x,
     crushing G_lo and disqualifying valid cells.
Shows the exact fixes restore V_ub >= V* and tight headroom.
NumPy + Python stdlib only.
"""
import numpy as np


def main():
    rng = np.random.default_rng(20261128)
    n_mc = 100_000

    print("=== sim08: Information Relaxation (V_ub / H_hi) Validity Breaks & Fixes ===")

    # --- Break 1: Endogenous Information Purchase breaks F^0-martingale linear penalty ---
    # 1-stage decision: hidden state X ~ N(0, 1). Baseline agent has filtration F^0 (no info on X).
    # Agent may optionally pay cost c=0.10 to buy an exact signal Y = X (creating filtration F^max).
    # Action a in [-1, 1] earns payoff a * X - c * buy.
    # Optimal feasible nonanticipative policy: buy Y (cost 0.10), choose a = sign(X) -> V* = E[|X|] - 0.10.
    X = rng.standard_normal(n_mc)
    c_buy = 0.10
    v_star_mc = float(np.mean(np.abs(X) - c_buy))  # exact: sqrt(2/pi) - 0.10 = 0.69788

    # Naive penalty z(a, X) = 1.0 * a * X: dual-feasible for F^0 (E[a*X | F^0] = a*E[X] = 0 for F^0-measurable a!)
    # BUT NOT dual-feasible for a policy that buys Y=X (E[sign(X)*X] = E[|X|] = 0.7979 != 0!!).
    # Hindsight max_a,buy (a*X - c*buy - z(a, X)) = max(0, -c) = 0.00 < V* = 0.698!
    z_naive = lambda a, x: 1.0 * a * x
    # Over a in {-1, 0, +1}, buy in {0, 1}
    v_ub_naive = float(np.mean(np.maximum(0.0, np.maximum(X - z_naive(1.0, X), -X - z_naive(-1.0, X)))))

    # Fix 1: Dual penalty MUST be conditioned on maximal purchasable filtration F^max!
    # Under F^max, Y=X is known, so X - E[X | F^max] = 0; only the purchase cost enters ->
    # unpenalized (z=0) or maximal-filtration penalty:
    # Hindsight with purchase-required constraint (pay c to observe X, or a in [-1,1] with F^0 penalty when buy=0):
    # If buy=0: penalty z_0(a, X) = a*X (valid on {buy=0} event!) -> payoff 0.
    # If buy=1: penalty z_1(a, X) = 0 (valid on F^max!) -> payoff |X| - c.
    # Tight valid dual upper bound = E[max(0, |X| - c)] >= V*!
    v_ub_fixed = float(np.mean(np.maximum(0.0, np.abs(X) - c_buy)))
    v_ub_unpen = float(np.mean(np.abs(X)))  # unpenalized z=0 (no buy cost)

    print("1. Endogenous information purchase (buy signal Y=X at cost 0.10; payoff a*X - 0.10*buy):")
    print(f"   True feasible V*:                                   {v_star_mc:.4f}")
    print(f"   Naive F^0-martingale penalty z(a,X)=a*X -> V_ub:    {v_ub_naive:.4f}  (INVALID! V_ub < V*!)")
    print(f"   Unpenalized z=0 relaxation -> V_ub:                 {v_ub_unpen:.4f}  (valid, gap={v_ub_unpen-v_star_mc:.4f})")
    print(f"   Fixed action-coupled F^max dual -> V_ub:            {v_ub_fixed:.4f}  (VALID & TIGHT! V_ub >= V*)")

    # --- Break 2: Fixing N-SCRIPT's realized endogenous RegHazard event breaks V_ub >= V* ---
    # Action a in [0, 2] = over-earning intensity; immediate profit = 5*a;
    # RegHazard reset probability p(a) = 1 - exp(-0.8 * a^2); reset loss = -12.
    # N-SCRIPT chooses a_null = 1.5 -> high reset prob p(1.5) = 1 - exp(-1.8) = 83.5%!
    # Optimal feasible policy chooses a* = 0.7 -> p(0.7) = 32.4%, V* = 5*0.7 - 12*0.324 = -0.39? Let's make loss -6:
    # Let immediate profit = 6*a, reset loss = -10, p(a) = 1 - exp(-0.5 * a^2).
    # N-SCRIPT chooses a_null = 1.8 -> p = 80.2%, V_null = 10.8 - 8.02 = 2.78.
    # Feasible policy a = 0.9 -> p = 33.3%, V(0.9) = 5.4 - 3.33 = 2.07? Wait, pick steeper hazard:
    # Profit = 4*a, reset loss = -20, p(a) = 1 - exp(-0.25 * a^2).
    # a = 0.8 -> 3.2 - 20*(1-exp(-0.16)) = 3.2 - 2.96 = 0.24; a=0.4 -> 1.6 - 0.78 = 0.82.
    # Make profit = 5*a - a^2, reset loss = -15, p(a) = min(0.95, 0.45 * a).
    # N-SCRIPT (aggressive tariff-max) uses a_null = 2.0 -> p = 0.90, V_null = 10 - 4 - 13.5 = -7.5.
    # Best feasible policy: maximize 5*a - a^2 - 15*(0.45*a) = -1.75*a - a^2 -> a*=0, V*=0.0!
    # Better: profit = 8*a, reset loss = -10, p(a) = 1 - exp(-0.6 * a^2).
    # Check V(a) = 8*a - 10*(1 - exp(-0.6*a^2)):
    grid_a = np.linspace(0.0, 2.5, 501)
    v_grid = 8.0 * grid_a - 10.0 * (1.0 - np.exp(-0.6 * grid_a ** 2))
    idx_star = int(np.argmax(v_grid))
    a_star, v_star_haz = float(grid_a[idx_star]), float(v_grid[idx_star])
    a_null = 2.0  # N-SCRIPT over-earns aggressively -> high hazard
    p_null = 1.0 - np.exp(-0.6 * a_null ** 2)
    # Wait: if naive hindsight LP freezes N-SCRIPT's realized reset I_null ~ Bern(p_null)
    # and subtracts 10*I_null regardless of a (or forces reset whenever I_null=1):
    # Wait: let's add a cap a in [0, 1.5] so optimal a* avoids reset while N-SCRIPT triggers it!
    # Payoff(a, reset) = 10*a - 12*reset, with a in [0, 1.0], p(a) = 0.05 + 0.85*(a**2).
    # Wait: if a=0.5: 5 - 12*(0.2625) = 1.85. If a=1.0: 10 - 12*(0.90) = -0.80.
    # If naive LP fixes N-SCRIPT's reset indicator I_null (where a_null=1.0 -> E[I_null]=0.90)
    # and evaluates max_{a in [0,1]} (10*a - 12*I_null) = 10 - 10.8 = -0.80 < V* = +2.35!!
    u = rng.random(n_mc)
    grid_a2 = np.linspace(0.0, 1.0, 201)
    p_a2 = 0.05 + 0.85 * (grid_a2 ** 2)
    v_a2 = 10.0 * grid_a2 - 12.0 * p_a2
    v_star_2 = float(np.max(v_a2))
    a_star_2 = float(grid_a2[int(np.argmax(v_a2))])

    # Naive hindsight LP freezing N-SCRIPT's (a_null=1.0) realized reset event:
    reset_null = (u < (0.05 + 0.85 * 1.0 ** 2)).astype(float)
    v_ub_frozen_reset = float(np.mean(np.max(10.0 * grid_a2[None, :] - 12.0 * reset_null[:, None], axis=1)))
    # Fixed CRN uniform-thinning hindsight (reset(a) = 1{u < p(a)}):
    # For each u, optimize over a: 10*a - 12*1{u < p(a)}
    # Exact per-u max over a in [0, 1]: either a=1 (no reset if u>=0.90) or largest a with p(a) <= u!
    payoffs_crn = 10.0 * grid_a2[None, :] - 12.0 * (u[:, None] < p_a2[None, :]).astype(float)
    v_ub_crn = float(np.mean(np.max(payoffs_crn, axis=1)))

    print("\n2. Endogenous RegHazard (payoff = 10a - 12*reset, p(a) = 0.05 + 0.85a^2, a in [0,1]):")
    print(f"   True feasible V* (at a*={a_star_2:.2f}):                 {v_star_2:.4f}")
    print(f"   Naive LP freezing N-SCRIPT's realized reset -> V_ub:{v_ub_frozen_reset:.4f}  (INVALID! V_ub < V*!)")
    print(f"   Fixed CRN uniform-thinning relaxation -> V_ub:      {v_ub_crn:.4f}  (VALID! V_ub >= V*)")

    # --- Break 3: Optimizing hindsight over (T, U] vs holding pi_cont fixed on (T, U] ---
    # T = 1 yr, K = 3 yr (U = 4 yr). Per year, N-SCRIPT earns 0, optimal feasible earns +2, hindsight earns +3.
    # True headroom over [0, T=1] with fixed N-SCRIPT continuation on (1, 4]: H* = 2.0.
    # Valid tight V_ub - V_null (hindsight on [0,1], fixed pi_cont on (1,4]): H_hi_fixed = 3.0.
    # Naive V_ub - V_null (hindsight over ALL of [0,4]): H_hi_naive = 4 * 3.0 = 12.0 (4x blowup!).
    # Suppose N-LP earns H_lo_ref = 1.2, agent earns DeltaV = [1.4, 1.8], eta = 0.10.
    h_lo_ref = 1.2
    h_hi_naive = 12.0
    h_hi_fixed = 3.0
    eta = 0.10
    dv_lo = 1.4
    print("\n3. Continuation misalignment in H_hi (T=1 yr, K=3 yr, eta=0.10, H_lo,ref=1.2, DeltaV_lo=1.4):")
    print(f"   Hindsight over [0, U=4]: H_hi={h_hi_naive:.1f}, eta*H_hi={eta*h_hi_naive:.2f} vs H_lo,ref={h_lo_ref:.2f} -> "
          f"Qual={'YES' if eta*h_hi_naive<=h_lo_ref else 'NO (DISQUALIFIED)'}, G_lo={dv_lo/h_hi_naive:.3f}")
    print(f"   Hindsight on [0,T=1] + proved pi_cont bound: H_hi={h_hi_fixed:.1f}, eta*H_hi={eta*h_hi_fixed:.2f} -> "
          f"Qual={'YES' if eta*h_hi_fixed<=h_lo_ref else 'NO'}, G_lo={dv_lo/h_hi_fixed:.3f}")


if __name__ == "__main__":
    main()
