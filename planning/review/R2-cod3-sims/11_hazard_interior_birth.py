import numpy as np


rng = np.random.default_rng(2511)
n = 200_000
born = rng.random(n) < 0.5
rupture = born & (rng.random(n) < 0.4)
coarse_start_at_risk = np.zeros(n)
# E[count increment | coarse step start] integrates the birth. At the
# interior event, eligibility is known and only rupture is integrated.
coarse_increment = np.full(n, 0.5 * 0.4)
event_increment = born * 0.4
assert abs(rupture.mean() - event_increment.mean()) < 0.003
print(f"{n:,} steps: sample={rupture.mean():.5f}, start-filtered={coarse_start_at_risk.mean():.5f}, full-transition={coarse_increment.mean():.5f}, split-event={event_increment.mean():.5f}")

# Event severity equals 10 when a real rupture occurs and 0 otherwise.
# Multiplying by the unconditional mark mean incorrectly counts risk twice.
mark = 10 * rupture
print(f"exact marked expectation={0.5*0.4*10:.2f}; multiply by unconditional mark={0.5*0.4*mark.mean():.2f}; sampled={mark.mean():.2f}")
