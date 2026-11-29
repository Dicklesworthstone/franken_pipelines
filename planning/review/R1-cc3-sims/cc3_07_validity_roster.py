"""cc3 item 07: anchors in the GATE-GYM-VALIDITY-01 roster, and the candidate-only roster's
size and power under D-26's thresholds (observed rho >= 0.5 and two-sided 90% lower endpoint
> 0 by the Fisher z / Bonett-Wright formula quoted in D-26).

Latent per-agent skill pairs (gym, real) ~ bivariate normal with correlation rho_c for
candidates. Observed skill = latent + window noise (noise SD sigma_w, independent per lane).
Anchors (persistence/climatology-type) sit far below candidates in both lanes.
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(707)
Z95 = 1.6448536269514722


def spearman(x, y):
    rx = np.argsort(np.argsort(x, axis=1), axis=1).astype(float)
    ry = np.argsort(np.argsort(y, axis=1), axis=1).astype(float)
    rx -= rx.mean(1, keepdims=True); ry -= ry.mean(1, keepdims=True)
    return (rx * ry).sum(1) / np.sqrt((rx ** 2).sum(1) * (ry ** 2).sum(1))


def passes(rho, n):
    rho = np.clip(rho, -0.999999, 0.999999)
    lo = np.arctanh(rho) - Z95 * np.sqrt((1 + rho ** 2 / 2) / (n - 3))
    return (rho >= 0.5) & (lo > 0)


def draw(n_cand, n_anchor, rho_c, sigma_w, reps=20000):
    cov = np.array([[1, rho_c], [rho_c, 1]])
    L = np.linalg.cholesky(cov)
    z = rng.normal(0, 1, (reps, n_cand, 2)) @ L.T
    g = z[..., 0] + sigma_w * rng.normal(0, 1, (reps, n_cand))
    rl = z[..., 1] + sigma_w * rng.normal(0, 1, (reps, n_cand))
    if n_anchor:
        ga = -4.0 + 0.3 * rng.normal(0, 1, (reps, n_anchor))
        ra = -4.0 + 0.3 * rng.normal(0, 1, (reps, n_anchor))
        g = np.concatenate([g, ga], 1); rl = np.concatenate([rl, ra], 1)
    rho = spearman(g, rl)
    return passes(rho, g.shape[1]).mean()


print("A. anchors with zero candidate transfer (rho_c = 0), window noise SD 0.5")
for n_cand, n_anchor in ((8, 0), (6, 2), (5, 3), (10, 2), (9, 3)):
    print(f"   {n_cand} candidates + {n_anchor} anchors: P(pass) = {draw(n_cand, n_anchor, 0.0, 0.5):7.2%}")

print("B. candidate-only roster (anchors excluded): size and power")
print("   N    rho_c=0   rho_c=0.5  rho_c=0.7  rho_c=0.9   (window noise SD 0.5)")
for n in (8, 12, 16, 24):
    row = [draw(n, 0, rc, 0.5) for rc in (0.0, 0.5, 0.7, 0.9)]
    print(f"   {n:2d}  " + "  ".join(f"{v:8.2%}" for v in row))
print("   (rho_c is the latent candidate correlation; the observed Spearman is attenuated by window noise)")

print("C. sandbagged 'candidates' reproduce the anchor effect: 6 real candidates (rho_c = 0) + 2 deliberately")
print(f"   degraded variants: P(pass) = {draw(6, 2, 0.0, 0.5):7.2%} -> a roster census and a clone/variant rule are needed")
