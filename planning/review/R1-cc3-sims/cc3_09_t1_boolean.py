"""cc3 item 09: KILL-GYM-MEANING pass Boolean and the reseed-W aggregation on the T1 contract.

T1: 8 arms (null, LP, 3 scripted, 3 LLM), 12 members, 20 paired seeds, two full runs that share
exogenous seeds; only the 3 LLM arms carry agent-sampling noise (independent across runs).
Regimes: R1 meaningful (common order across members), R2 structural (member-specific orders,
low noise), R3 noise (equal true values; exogenous + agent noise).
Rules compared:
  literal  : pass iff Not(W_member < 0.6 and W_reseed >= 0.9)        (Plan 14090 as written)
  fix-every: pass iff valid, W_member >= 0.6 in both runs and reseed W >= 0.9 in every member;
             kill iff W_member < 0.6 (either run) and reseed W >= 0.9 in every member; else unqualified
  fix-mean : as fix-every but reseed W averaged over members (an aggregation FINAL does not fix)
Python 3 + numpy only; deterministic seed.
"""
import numpy as np

rng = np.random.default_rng(909)
k, m, seeds, reps = 8, 12, 20, 4000
llm = np.zeros(k, bool); llm[5:] = True


def kendall_w(ranks):  # ranks: (..., lists, k)
    mm = ranks.shape[-2]
    R = ranks.sum(-2)
    S = ((R - mm * (k + 1) / 2) ** 2).sum(-1)
    return 12 * S / (mm ** 2 * (k ** 3 - k))


def ranks_of(x):
    return np.argsort(np.argsort(-x, axis=-1), axis=-1) + 1.0


def simulate(regime):
    if regime == "R1":
        true = np.linspace(3, 0, k)[None, :] + 0.3 * rng.normal(0, 1, (reps, m, k))
        se_exo, se_agent = 1.0 / np.sqrt(seeds), 1.0 / np.sqrt(seeds)
    elif regime == "R2":
        base = np.linspace(3, 0, k)
        true = np.stack([np.stack([rng.permutation(base) for _ in range(m)]) for _ in range(reps)])
        se_exo, se_agent = 0.5 / np.sqrt(seeds), 0.3 / np.sqrt(seeds)
    else:
        true = np.zeros((reps, m, k))
        se_exo, se_agent = 2.0 / np.sqrt(seeds), 2.0 / np.sqrt(seeds)
    exo = se_exo * rng.normal(0, 1, (reps, m, k))
    a1 = se_agent * rng.normal(0, 1, (reps, m, k)) * llm
    a2 = se_agent * rng.normal(0, 1, (reps, m, k)) * llm
    r1, r2 = ranks_of(true + exo + a1), ranks_of(true + exo + a2)
    w_mem = np.minimum(kendall_w(r1), kendall_w(r2))                 # across members, worst run
    w_res = kendall_w(np.stack([r1, r2], axis=-2))                  # (reps, m) per-member reseed W
    return w_mem, w_res


print("regime  rule        pass     kill     unqualified   [median W_member, median min_member W_reseed, median mean W_reseed]")
for regime in ("R1", "R2", "R3"):
    w_mem, w_res = simulate(regime)
    wmin, wmean = w_res.min(1), w_res.mean(1)
    lit = ~((w_mem < 0.6) & (wmean >= 0.9))
    stats = f"[{np.median(w_mem):.3f}, {np.median(wmin):.3f}, {np.median(wmean):.3f}]"
    print(f"{regime}      literal   {lit.mean():7.2%}      n/a          n/a      {stats}")
    for name, wr in (("fix-every", wmin), ("fix-mean ", wmean)):
        p = (w_mem >= 0.6) & (wr >= 0.9)
        kk = (w_mem < 0.6) & (wr >= 0.9)
        print(f"{regime}      {name} {p.mean():7.2%}  {kk.mean():7.2%}     {1 - p.mean() - kk.mean():7.2%}")
print("Adjacent-swap check: two untied lists of 8 with one adjacent swap give W =",
      f"{1 - 6 / (k * (k * k - 1)):.4f}; at 4 arms {1 - 6 / (4 * 15):.2f}")
