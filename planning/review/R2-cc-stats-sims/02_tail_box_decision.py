"""R2 third audit, item 02: carrying the certified omitted post-U tail into the D-21 release decision (AM-03).

A cell's inputs are the tail-free one-sided bounds lcb_f = LCB(V_a - V_b), lcb_r = LCB(V_b - V_a), the registered
auxiliary half-width aux, the tail-free proved H_hi, and a certified signed tail box: t in [t_lo, t_hi] shifts
V_a - V_b, s in [s_lo, s_hi] shifts H_hi (V_ub - V_null). At a point (t, s) the FINAL rules give one state:
  unqualified unless H_hi + s > 0 and aux <= 0.1*eta*(H_hi + s)        (rule 1)
  forward if lcb_f + t >= eta*(H_hi + s); reverse if lcb_r - t >= eta*(H_hi + s); else neutral   (rule 2)
and rule 3 publishes when forward >= max(8, ceil(0.8*qualified)) and reverse == 0 (single run here; the both-run
intersection composes the same way).
Rules compared:
  codex   : one inflated H_hi = H_hi + s_hi for rule 1 and both votes; each vote at its own adverse t.
  gemini  : rule 1 at H_hi,min; forward at (t_lo, H_hi,max); reverse if it fires at (t_lo, H_hi,min)   [§33.6 text]
  gem+any : gemini, plus its §33.4 clause "withhold if any qualification or vote can change over the box".
  robust  : third-audit rule. Evaluate the complete decision at every admissible point; publish only if it is the
            same at all of them, else withhold. The box is a product over cells, so the attainable decisions are
            the rule-3 decisions over the product of each cell's attainable states (computed here on a dense grid
            that includes the box corners; exact by checking each state's polygon).
Python 3 + numpy only; seeded where random.
Run: python3 -I planning/review/R2-cc-stats-sims/02_tail_box_decision.py
"""
import math
import numpy as np

G = 161


def state(c, t, s, eta):
    H = c["H"] + s
    if not (H > 0 and c["aux"] <= 0.1 * eta * H + 1e-12):
        return "unq"
    if c["lf"] + t >= eta * H - 1e-12:
        return "fwd"
    if c["lr"] - t >= eta * H - 1e-12:
        return "rev"
    return "neu"


def attainable(c, eta):
    ts = np.linspace(c["t"][0], c["t"][1], G)
    ss = np.linspace(c["s"][0], c["s"][1], G)
    return {state(c, t, s, eta) for t in ts for s in ss}


def publish(states):
    q = sum(x != "unq" for x in states)
    f = sum(x == "fwd" for x in states)
    r = sum(x == "rev" for x in states)
    return q > 0 and f >= max(8, math.ceil(0.8 * q - 1e-12)) and r == 0


def totals(cells, eta):
    acc = {(0, 0, 0)}
    for c in cells:
        inc = {"unq": (0, 0, 0), "fwd": (1, 1, 0), "rev": (1, 0, 1), "neu": (1, 0, 0)}
        acc = {(a + inc[x][0], b + inc[x][1], d + inc[x][2]) for (a, b, d) in acc for x in attainable(c, eta)}
    return acc


def robust(cells, eta):
    dec = {q > 0 and f >= max(8, math.ceil(0.8 * q - 1e-12)) and r == 0 for (q, f, r) in totals(cells, eta)}
    return "publish" if dec == {True} else ("no rank" if dec == {False} else "withhold (decision changes over box)")


def codex(cells, eta):
    st = []
    for c in cells:
        H = c["H"] + c["s"][1]
        if not (H > 0 and c["aux"] <= 0.1 * eta * H + 1e-12):
            st.append("unq")
        elif c["lf"] + c["t"][0] >= eta * H - 1e-12:
            st.append("fwd")
        elif c["lr"] - c["t"][1] >= eta * H - 1e-12:
            st.append("rev")
        else:
            st.append("neu")
    return "publish" if publish(st) else "no rank"


def gemini(cells, eta, any_change=False):
    st = []
    for c in cells:
        Hmin, Hmax = c["H"] + c["s"][0], c["H"] + c["s"][1]
        if not (Hmin > 0 and c["aux"] <= 0.1 * eta * Hmin + 1e-12):
            st.append("unq")
        elif c["lr"] - c["t"][0] >= eta * Hmin - 1e-12:
            st.append("rev")
        elif c["lf"] + c["t"][0] >= eta * Hmax - 1e-12:
            st.append("fwd")
        else:
            st.append("neu")
        if any_change and len(attainable(c, eta)) > 1:
            return "withhold (a cell state can change)"
    return "publish" if publish(st) else "no rank"


def cell(lf, lr, H=10.0, aux=0.0, t=(0.0, 0.0), s=(0.0, 0.0)):
    return {"lf": lf, "lr": lr, "H": H, "aux": aux, "t": t, "s": s}


def report(name, cells, eta, truth=None):
    print(f"== {name}")
    if truth is not None:
        pts = truth
        print(f"   decisions at admissible points {pts}: " + ", ".join(
            f"(t={a:+.3f}, s={b:+.2f}) -> {'publish' if publish([state(c, a, b, eta) for c in cells]) else 'no rank'}"
            for a, b in pts))
    print(f"   codex: {codex(cells, eta)} | gemini §33.6: {gemini(cells, eta)} | gemini + §33.4 any-change: "
          f"{gemini(cells, eta, True)} | robust: {robust(cells, eta)}")


# ---- 1. Codex's defect, §37.5 cell-8 numbers (eta 0.10, hurdle 1.08 at H_hi 10.8, LCB 1.091), $25k adverse tail
eta = 0.10
base = [cell(1.50, -9.0, H=10.8) for _ in range(9)] + [cell(1.091, -9.0, H=10.8, t=(-0.025, 0.0))] + \
       [cell(0.80, -9.0, H=10.8) for _ in range(2)]
print(f"1. forward votes, tail-free {sum(state(c, 0, 0, eta) == 'fwd' for c in base)}/12, "
      f"at the adverse tail {sum(state(c, c['t'][0], 0, eta) == 'fwd' for c in base)}/12 (10 required)")
report("1. §37.5-shaped panel with a $25k adverse tail in cell 8 (AM-03 as landed publishes on the point value)",
       base, eta, truth=[(0.0, 0.0), (-0.025, 0.0)])

# ---- 2. Bug A (qualification rescue under one inflated H_hi), eta 0.05
eta = 0.05
cells = [cell(2.0, -9.0) for _ in range(9)] + [cell(-1.0, -1.0) for _ in range(2)] + \
        [cell(2.0, -9.0, aux=0.07, s=(0.0, 5.0))]
report("2. Bug A: cell 12 has aux 0.07 > 0.05 at the tail-free H_hi; the inflated H_hi qualifies it", cells, eta,
       truth=[(0.0, 0.0), (0.0, 5.0)])

# ---- 3. Bug B (reverse-vote erasure under one inflated H_hi)
cells = [cell(2.0, -9.0) for _ in range(10)] + [cell(-1.0, 0.55, s=(0.0, 2.0)), cell(-1.0, -1.0)]
report("3. Bug B: cell 11 reverse LCB 0.55 >= 0.50 tail-free, < 0.60 at H_hi,max", cells, eta,
       truth=[(0.0, 0.0), (0.0, 2.0)])

# ---- 4. Gemini §33.6 rescue: a cell qualified only at a higher tail, where it casts a blocking reverse vote
cells = [cell(2.0, -9.0) for _ in range(10)] + [cell(-1.0, -1.0)] + \
        [cell(-1.0, 0.72, aux=0.07, s=(0.0, 6.0))]
report("4. Gemini rescue: cell 12 unqualified at H_hi,min = 10, qualified and reverse for H_hi in [14, 14.4]",
       cells, eta, truth=[(0.0, 0.0), (0.0, 4.2), (0.0, 6.0)])

# ---- 5. Over-withholding by any-change: one vote can change, the decision cannot
cells = [cell(2.0, -9.0) for _ in range(11)] + [cell(0.52, -9.0, t=(-0.05, 0.05))]
report("5. one cell's forward vote can change, 11 of 12 forward everywhere else", cells, eta,
       truth=[(-0.05, 0.0), (0.05, 0.0)])

# ---- 6. Power over random releases: 12 qualified cells, hurdle 1.0, per-cell forward power about 0.90
rng = np.random.default_rng(20202)
eta, H, se, tc = 0.10, 10.0, 0.3, 5.21
mu = 1.0 + tc * se + 1.2816 * se
n = 4000
print("== 6. P(publish) over 4,000 random releases (true tail 0; certified box +-w on every contrast and on H_hi)")
print("   w ($M)   oracle(exact tail)   robust   gemini+any-change   codex(inflated)")
for w in (0.0, 0.005, 0.02, 0.05):
    res = np.zeros(4)
    for _ in range(n):
        lf = mu + se * rng.standard_normal(12) - tc * se
        cs = [cell(x, -x - 2 * tc * se, H=H, t=(-w, w), s=(-w, w)) for x in lf]
        res[0] += publish([state(c, 0, 0, eta) for c in cs])
        res[1] += robust(cs, eta) == "publish"
        res[2] += gemini(cs, eta, True) == "publish"
        res[3] += codex(cs, eta) == "publish"
    print(f"   {w:5.3f}    {res[0]/n:8.3f}           {res[1]/n:6.3f}   {res[2]/n:8.3f}            {res[3]/n:6.3f}")

# ---- 7. Three-rate sign check over the box (Codex's fixture: bare effects 0.04, 0.02, 0.01; adverse tail 0.025)
eff = np.array([0.04, 0.02, 0.01])
signs = {tuple(np.sign(eff + t).astype(int)) for t in np.linspace(-0.025, 0.0, 11)}
print(f"== 7. three-rate signs attainable over the box: {sorted(signs)} -> "
      f"{'invariant' if len(signs) == 1 else 'withhold'}")
