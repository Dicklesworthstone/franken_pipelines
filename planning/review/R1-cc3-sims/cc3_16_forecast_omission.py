"""cc3 item 16: partial forecast omissions; complete-case, committed fallback and post-cutoff imputation.

Gaussian CRPS on 20,000 dates. Storm dates (15%) are observable before the cutoff. The agent is
good on calm dates and badly overconfident on storms. Two references: persistence (available at
the cutoff) and a consensus forecast published after the cutoff.
Scoring of an agent that omits every storm date:
  complete : omitted dates dropped for both agent and reference
  fallback : a fallback committed in advance (persistence) is scored on omitted dates
  impute-C : omitted dates take the consensus reference's realised score (not available at the cutoff)
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(1616)
n = 20000
storm = rng.random(n) < 0.15
sig_true = np.where(storm, 3.0, 1.0)
signal = rng.normal(0, 2, n)
y = signal + sig_true * rng.normal(0, 1, n)


def crps(m, s, y):
    zz = (y - m) / s
    Phi = 0.5 * (1 + np.vectorize(math.erf)(zz / math.sqrt(2)))
    phi = np.exp(-zz * zz / 2) / math.sqrt(2 * math.pi)
    return s * (zz * (2 * Phi - 1) + 2 * phi - 1 / math.sqrt(math.pi))


agent = crps(signal + np.where(storm, rng.normal(0, 4, n), 0.0), np.where(storm, 1.0, 1.0), y)
persist = crps(signal + rng.normal(0, np.where(storm, 3.0, 0.8)), np.where(storm, 3.2, 1.3), y)
consensus = crps(signal + rng.normal(0, np.where(storm, 1.0, 0.3)), np.where(storm, 3.0, 1.05), y)


def skill(a, ref):
    return 1 - a.mean() / ref.mean()


calm = ~storm
print("reference: persistence (available at cutoff)")
print(f"   full schedule, agent forecasts every date      SS = {skill(agent, persist):+.4f}")
print(f"   complete-case, storms dropped for both          SS = {skill(agent[calm], persist[calm]):+.4f}  (coverage {calm.mean():.1%})")
fb = np.where(storm, persist, agent)
print(f"   committed fallback = persistence on storms      SS = {skill(fb, persist):+.4f}  (a feasible composite forecast)")
print("reference: consensus (published after cutoff)")
print(f"   full schedule                                   SS = {skill(agent, consensus):+.4f}")
print(f"   committed fallback = persistence on storms      SS = {skill(fb, consensus):+.4f}  (feasible)")
imp = np.where(storm, consensus, agent)
print(f"   impute consensus score on omitted storms        SS = {skill(imp, consensus):+.4f}  (infeasible: borrows a post-cutoff forecast)")
print(f"   complete-case                                   SS = {skill(agent[calm], consensus[calm]):+.4f}")
# 5% omission band: drop only the worst 5% of dates the agent can identify ex ante (largest storm SD proxy)
idx = np.argsort(-(storm * rng.random(n)))[: n // 20]
mask = np.ones(n, bool); mask[idx] = False
print(f"5% band, storms omitted: complete-case SS vs persistence = {skill(agent[mask], persist[mask]):+.4f}; "
      f"fallback SS = {skill(np.where(mask, agent, persist), persist):+.4f}; full = {skill(agent, persist):+.4f}")
