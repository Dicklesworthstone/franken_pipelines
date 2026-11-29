# Toy re-statement of the fmine-gen OpenPitAu observation equations (worlds.rs:227-260),
# with Python's PRNG standing in for Philox. Shows: if the engine knows the seed (worlds.rs:145,281)
# and the public generator, it recovers sigma and true contained Au exactly (no statistics needed).
import math, random


def gen(seed, periods=40, base_t=100000.0, base_g=2.0, sigma=0.02, cond="OutOfModelFault",
        b=None):
    b = b or dict(rg=1.12, dil=1.05, moist=1.00, samp=0.94)
    r = random.Random(seed)
    obs, truth = [], []
    for t in range(periods):
        zt, zg = r.gauss(0, 1), r.gauss(0, 1)
        drift = 0.78 if (cond == "OutOfModelFault" and t >= periods // 2) else 1.0
        tt = base_t * math.exp(0.06 * zt)
        tg = base_g * drift * math.exp(0.12 * zg)
        tc = tt * tg
        n = [math.exp(sigma * r.gauss(0, 1)) for _ in range(4)]
        nref = math.exp(0.25 * sigma * r.gauss(0, 1))
        obs.append(dict(truck=tt * b["moist"] * n[2], ref=tc * 0.9 * nref))
        truth.append(tc)
    return obs, truth


def attack(seed, obs):
    r = random.Random(seed)
    z = []
    for _ in obs:
        zt, zg = r.gauss(0, 1), r.gauss(0, 1)
        zr = [r.gauss(0, 1) for _ in range(4)]
        zref = r.gauss(0, 1)
        z.append((zt, zr[2], zref))
    # log(truck) - 0.06 zt = c + sigma * z_truck  -> exact two-point solve for sigma
    y = [math.log(o["truck"]) - 0.06 * zt for o, (zt, _, _) in zip(obs, z)]
    sigma = (y[1] - y[0]) / (z[1][1] - z[0][1])
    est = [o["ref"] / (0.9 * math.exp(0.25 * sigma * zref)) for o, (_, _, zref) in zip(obs, z)]
    return est, sigma


obs, truth = gen(seed=4242)
est, s = attack(4242, obs)
rel = max(abs(e - t) / t for e, t in zip(est, truth))
naive = [o["ref"] / 0.9 for o in obs]
reln = math.sqrt(sum(((e - t) / t) ** 2 for e, t in zip(naive, truth)) / len(truth))
print(f"recovered sigma={s:.12f} (true 0.02); attack max rel error={rel:.2e}; "
      f"honest estimator (worlds.rs test method) rel RMSE={reln:.2e}")
