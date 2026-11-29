"""cc3 item 13: label leak test against the base rate versus an allowed-observation reference.

Label Y in {0,1} (base rate 0.5). Allowed observations X carry legitimate information:
P(Y=1|X) = sigmoid(beta*X), X ~ N(0,1). A leaky channel additionally exposes the label on a
fraction `leak` of episodes. The adversary predicts Y by the Bayes rule given what it sees.
Tests (one-sided, alpha = 0.05):
  base  : reject H0 accuracy <= base rate (Plan 35.5 as written) -> "leak"
  diff  : paired held-out cases; adversary on the actual channel vs the same adversary on an
          independently generated allowed-observation reference channel; McNemar-type exact
          one-sided test on discordant pairs -> "leak"
  equiv : qualification needs the one-sided 95% upper bound on excess accuracy
          (actual - reference) below a margin of 5 pp; otherwise withhold
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(1313)
beta, margin, alpha = 2.0, 0.05, 0.05


def binom_sf_ge(k, n, p=0.5):
    """P(Bin(n,p) >= k), exact via log-sum."""
    if k <= 0:
        return 1.0
    ks = np.arange(k, n + 1)
    logs = [math.lgamma(n + 1) - math.lgamma(j + 1) - math.lgamma(n - j + 1) + j * math.log(p) + (n - j) * math.log(1 - p) for j in ks]
    mx = max(logs)
    return float(math.exp(mx) * sum(math.exp(v - mx) for v in logs))


def ucb_diff(b, c, n, z=1.6448536269514722):
    """Wald-type one-sided upper bound for (b - c)/n with a +1 continuity guard (conservative-ish)."""
    d = (b - c) / n
    var = max((b + c) / n - d * d, 1.0 / n) / n
    return d + z * math.sqrt(var)


def trial(n, leak, jitter):
    x = rng.normal(0, 1, n)
    y = (rng.random(n) < 1 / (1 + np.exp(-beta * x))).astype(int)
    ref_pred = (x + jitter * rng.normal(0, 1, n) > 0).astype(int)   # independently generated reference
    act_base = (x + jitter * rng.normal(0, 1, n) > 0).astype(int)   # actual channel, same contract
    leaked = rng.random(n) < leak
    act_pred = np.where(leaked, y, act_base)                  # actual channel may expose the label
    acc = (act_pred == y).mean()
    k = int(round(acc * n))
    base_leak = binom_sf_ge(k, n, 0.5) <= alpha
    b = int(((act_pred == y) & (ref_pred != y)).sum())        # actual right, reference wrong
    c = int(((act_pred != y) & (ref_pred == y)).sum())
    diff_leak = (b + c) > 0 and binom_sf_ge(b, b + c, 0.5) <= alpha
    qualify = (not diff_leak) and ucb_diff(b, c, n) < margin
    withhold = (not diff_leak) and not qualify
    return base_leak, diff_leak, withhold, qualify


print("legitimate accuracy of the allowed-observation Bayes rule ~ 0.80 against base rate 0.50")
print(" n    leak  jitter | base: P(halt) | diff+equiv: P(halt)  P(withhold)  P(qualify)")
for n in (30, 100, 400, 2000):
    for leak, jitter in ((0.0, 0.0), (0.0, 0.3), (0.08, 0.3), (0.25, 0.3)):
        res = np.array([trial(n, leak, jitter) for _ in range(1500)])
        print(f"{n:5d}  {leak:4.2f}  {jitter:4.2f}  |   {res[:,0].mean():8.2%}    |   {res[:,1].mean():8.2%}      {res[:,2].mean():8.2%}    {res[:,3].mean():8.2%}")
print("(excess accuracy from leaking a fraction L of labels is about L x 0.2 here, so L=0.25 is a 5 pp excess)")
print("zero discordances in n: exact one-sided 95% upper bound 1-0.05^(1/n):",
      ", ".join(f"n={n}: {1-0.05**(1/n):.2%}" for n in (30, 59, 100, 400)))
