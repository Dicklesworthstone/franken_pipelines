"""cc3 item 10: at-risk compensator versus the plan's realised-path hazard formulas, with feedback.

Discrete weekly simulator over U = 3 years (156 steps). 20 sealed features; per-step rupture
probability 1 - exp(-lam_j(t)), lam_j(t) = base_j * g(t) * (p(t)/p0)^4, g growth. Feedback: after
any rupture the operator cuts pressure 30% for the rest of the horizon. Policy A runs p0 and
remediates the 3 largest features at week 52; policy B runs 0.9 p0 and remediates the 5 largest
at week 26. Paired: both arms share features and per-step uniforms.
Estimators per replicate:
  N     sampled rupture count
  Cp    sum over steps of 1{at risk at step start} * (1 - exp(-lam))   (re-auditor's discrete fix)
  Ci    sum of 1{at risk} * lam                                          (continuous intensity used on a discrete simulator)
  Hp    plan 33.9 H on the realised path, risk ended only by remediation
  Ep    plan 33.9 E[N|D,path] = sum_j (1 - exp(-int lam_j)) on the realised path
Python 3 + numpy only; deterministic seed.
"""
import numpy as np

rng = np.random.default_rng(1010)
steps, nf = 156, 20


def run(scale, reps):
    base = scale * rng.gamma(2.0, 1.0, (reps, nf)) / (nf * steps)
    size = base.copy()
    growth = 1.0 + np.arange(steps) / steps            # hazard doubles over the horizon
    unif = rng.random((reps, nf, steps))
    order = np.argsort(-size, axis=1)
    out = {}
    for name, p_rel, n_rem, t_rem in (("A", 1.0, 3, 52), ("B", 0.9, 5, 26)):
        rem_time = np.full((reps, nf), steps)
        rows = np.arange(reps)[:, None]
        rem_time[rows, order[:, :n_rem]] = t_rem
        at_risk = np.ones((reps, nf), bool)
        cut = np.ones(reps)
        N = np.zeros(reps); Cp = np.zeros(reps); Ci = np.zeros(reps)
        Hp = np.zeros(reps); cumlam = np.zeros((reps, nf))
        for t in range(steps):
            lam = base * growth[t] * (p_rel * cut[:, None]) ** 4
            removed = rem_time <= t
            live = at_risk & ~removed
            prob = -np.expm1(-lam)
            Cp += (prob * live).sum(1)
            Ci += (lam * live).sum(1)
            open_by_plan = ~removed                       # plan's H keeps integrating after rupture
            Hp += (lam * open_by_plan).sum(1)
            cumlam += lam * open_by_plan
            ev = live & (unif[:, :, t] < prob)
            N += ev.sum(1)
            at_risk &= ~ev
            cut = np.where(ev.any(1), 0.7, cut)
        Ep = (-np.expm1(-cumlam)).sum(1)
        out[name] = dict(N=N, Cp=Cp, Ci=Ci, Hp=Hp, Ep=Ep)
    return out


for label, scale, reps in (("high hazard", 2.0, 40000), ("low hazard", 0.1, 40000)):
    o = run(scale, reps)
    print(f"== {label}: E[N_A]~{o['A']['N'].mean():.4f}, E[N_B]~{o['B']['N'].mean():.4f}")
    dN = o["A"]["N"] - o["B"]["N"]
    se_d = dN.std(ddof=1) / np.sqrt(reps)
    for est in ("Cp", "Ci", "Hp", "Ep"):
        mA = o["A"][est].mean() - o["A"]["N"].mean()
        dd = (o["A"][est] - o["B"][est]) - dN
        z = dd.mean() / (dd.std(ddof=1) / np.sqrt(reps))
        vr = np.var(o["A"][est] - o["B"][est]) / np.var(dN)
        print(f"   {est}: arm-A bias {mA:+.4f}; paired-difference bias {dd.mean():+.4f} ({z:+6.1f} paired SE);"
              f" Var ratio (paired diff vs sampled) {vr:.3f}")
    print(f"   sampled paired diff {dN.mean():+.4f} +/- {se_d:.4f}")

# single-feature check (re-auditor check 10): one step at intensity 0.5
lam = 0.5
print(f"single step lam=0.5: E[count]={-np.expm1(-lam):.6f}, intensity sum={lam:.6f}, probability compensator={-np.expm1(-lam):.6f}")
# variance can rise: one feature, constant hazard, long exposure
T, lam = 200, 0.02
u = rng.random((200000, T))
fail = (u < -np.expm1(-lam))
first = np.where(fail.any(1), fail.argmax(1) + 1, T)
Nn = fail.any(1).astype(float)
C = -np.expm1(-lam) * first
print(f"one feature, lam*T={lam*T:.1f}: E[N]={Nn.mean():.4f}, E[C]={C.mean():.4f}, Var(C)/Var(N)={C.var()/Nn.var():.2f}")
