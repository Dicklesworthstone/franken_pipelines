"""cc3 item 02: zero-tolerance D-23 consequences versus a per-episode honest false-flag allowance.

  A. Release-level honest survival as a function of the residual (post-adjudication)
     per-episode false-failure rate, for one candidate (576 scored episodes) and for one
     reference policy's auxiliary evidence (1e5 seeds x 12 cells).
  B. The per-episode residual rate needed for >=95% release-level honest survival, and the
     number of clean honest validation episodes needed to demonstrate it (zero events,
     one-sided 95%).
  C. A route the re-auditor's text leaves open: if an unresolved flag on the strongest
     reference makes it ineligible (FINAL rule 1 as written), a weaker null is selected and
     a candidate no better than the strongest null votes forward.
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(2026_11_28)
n_cand = 576            # 12 cells x 24 seeds x 2 runs
n_aux = 100_000 * 12    # auxiliary seeds x cells, one reference policy

print("A. release-level honest survival P(no recorded failure)")
print("   residual rate p   candidate(576)   candidate(288 shared)   reference aux(1.2e6)")
for p in (1e-2, 1e-3, 1e-4, 8.9e-5, 1e-5, 1e-6, 4.3e-8):
    print(f"   {p:9.1e}       {(1-p)**n_cand:10.4%}       {(1-p)**288:10.4%}            {math.exp(n_aux*math.log1p(-p)):10.4%}")

for target in (0.95, 0.99):
    pc = -math.expm1(math.log(target) / n_cand)
    pa = -math.expm1(math.log(target) / n_aux)
    nc = math.log(0.05) / math.log1p(-pc)
    na = math.log(0.05) / math.log1p(-pa)
    print(f"B. survival {target:.0%}: candidate needs p <= {pc:.2e} (demonstrable with {nc:,.0f} clean honest episodes); "
          f"reference needs p <= {pa:.2e} ({na:,.0f} clean episodes)")

# C. Null swap after a false flag on the strongest reference.
n_cells, n_seeds, sd, eta = 12, 24, 2.0, 0.05
tcrit = 4.3988                      # t_(1-a,23) at a = 0.025/240 (see cc3_01)
v_lp, v_script = 4.0, 0.0           # N-LP strongest; candidate equals N-LP in truth
H_hi_lp, H_hi_script = 10.0, 14.0   # upper headroom over each null
n_rep = 20000
for p_flag in (0.0, 1e-6, 1e-5):
    # Probability that at least one of 1.2e6 auxiliary episodes of N-LP is (falsely) flagged.
    p_any = -math.expm1(n_aux * math.log1p(-p_flag)) if p_flag > 0 else 0.0
    lp_ineligible = rng.random(n_rep) < p_any
    null_val = np.where(lp_ineligible, v_script, v_lp)
    hurdle = eta * np.where(lp_ineligible, H_hi_script, H_hi_lp)
    gain = v_lp - null_val                               # candidate == N-LP
    se = sd / math.sqrt(n_seeds)
    m = gain[:, None] + se * rng.normal(0, 1, (n_rep, n_cells))
    s = sd * np.sqrt(rng.chisquare(23, (n_rep, n_cells)) / 23)
    fwd = (m - tcrit * s / math.sqrt(n_seeds)) >= hurdle[:, None]
    passes = fwd.sum(1) >= 10
    print(f"C. false-flag rate {p_flag:7.1e}: P(N-LP ineligible)={p_any:7.2%}; "
          f"P(candidate equal to N-LP clears >=10/12 forward cells vs selected null)={passes.mean():7.2%}")
print("   (one run shown; the repeat shares the same null so the swap carries to both runs)")
