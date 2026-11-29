"""R2 statistics integration: project the simultaneous rebasing intervals in Appendix K.6.

The superseded K.6 kept N-LP outside the null role although N-LP supplied H_lo,ref in every cell and ranked
first by point estimate in every qualified cell, and it passed A on KILL-RLPIPE (R1-cc3 item 01). Here:
  * the superseded H_lo,ref column is read as N-LP's locked auxiliary LCB over the discovery-panel null S, so
    rule 1 re-selects n* = N-LP before either run (positive in 11 cells; no eligible null is above N-LP in any);
  * N-LP's auxiliary point gain over S is D = LCB + h, with h the registered auxiliary half-width;
  * subtract D+h from lower endpoints and D-h from upper endpoints and the relaxation ceiling;
    V_A - V_B is unchanged and H_lo,ref against N-LP is 0 (N-LP itself);
  * the single eta = 0.05 mask needs H_hi' > 0 and h <= 0.1 * eta * H_hi'; tightness is reported, not required;
  * G uses the sign-correct box enclosure of E.12 (R1 AM-07).
Inputs [HYP, illustrative]: every superseded K.6 input is kept. New: h = 0.1 in every cell except cell 11
(0.6), and cell 7's run-2 and B entries (cell 7 was excluded before). Run 2's bounds take run 1's width.
Python 3 + numpy only; no randomness.
Run: python3 -I planning/review/R2-stats-integration-sims/k6_gym_campaign.py
"""
import math
import numpy as np

eta = 0.05
c = np.arange(1, 13)
lcb_lp_s = np.array([40, 38, 45, 42, 50, 48, 2, 36, 44, 41, -1, 47], float)   # superseded H_lo,ref column
H_hi_s = np.array([70, 66, 80, 75, 90, 88, 60, 64, 79, 74, 55, 85], float)    # superseded H_hi (against S)
dA1 = np.array([(22, 34), (20, 31), (26, 38), (24, 36), (30, 44), (29, 42), (10, 20), (19, 30), (25, 37),
                (23, 35), (9, 19), (28, 41)], float)                            # run 1 bounds against S
lcbA2 = np.array([21, 19, 27, 23, 31, 28, 9, 18, 24, 22, np.nan, 27], float)  # cell 7 new: 9
lcbB = np.array([(15, 14), (16, 15), (12, 13), (11, 10), (10, 4.1), (9, 3.9), (4, 4.5), (17, 16), (12, 11),
                 (12, 12), (np.nan, np.nan), (26, 24)], float)                  # cell 7 new: 4 / 4.5
ab1 = np.array([(2.5, 12), (-3, 9), (8, 19), (7, 18), (13, 27), (13, 26), (-2, 9), (-5.5, 6.5), (6, 18),
                (4.5, 16), (np.nan, np.nan), (-8.5, -4.4)], float)              # cell 7 new: [-2, 9]
ab2 = np.array([(4.1, 13), (-2, 10), (7, 18), (3.2, 14), (12, 26), (14, 27), (-1.5, 9.5), (-7, 5), (5, 17),
                (5.2, 16), (np.nan, np.nan), (-7.9, -4.6)], float)              # cell 7 new: [-1.5, 9.5]
h = np.array([0.1] * 10 + [0.6, 0.1])

# ------------------------------------------------ AM-01 re-selection and re-basing
D = lcb_lp_s + h                         # N-LP's auxiliary point gain over S
lcb_s_over_lp = -D - h                   # S's auxiliary LCB over N-LP
H_hi = H_hi_s - (D - h)
hurdle = eta * H_hi
qual = (H_hi > 0) & (h <= 0.1 * eta * H_hi)
H_lo_ref = np.zeros(12)
tight = hurdle <= H_lo_ref
print(f"re-select n* = N-LP: positive auxiliary LCB(N-LP - S) in {int((lcb_lp_s > 0).sum())} cells; "
      f"S above N-LP in any cell: {bool((lcb_s_over_lp > 0).any())} (max LCB(S - N-LP) {lcb_s_over_lp.max():+.2f})")
print(f"qualified (eta 0.05 mask): {[int(x) for x in c[qual]]}; unqualified {[int(x) for x in c[~qual]]}; "
      f"cell 11 half-width {h[10]:.1f} vs limit {0.1*eta*H_hi[10]:.3f}; tightness holds in {int(tight.sum())} cells; "
      f"tau = {float((1 - H_lo_ref / H_hi).min()):.2f}")

w1 = dA1[:, 1] - dA1[:, 0]
A1 = dA1 - np.stack((D + h, D - h), axis=1)
A2 = np.stack([lcbA2 - D - h, lcbA2 - D + h + w1], axis=1)
B_lcb = lcbB - (D + h)[:, None]
B_ucb = np.stack([A1[:, 1] - ab1[:, 0], A2[:, 1] - ab2[:, 0]], axis=1)


def vote_iv(lo, hi, hur):
    return "fwd" if lo >= hur else ("rev" if hi <= -hur else "neutral")


def g_box(d_lo, d_hi, h_lo, h_hi):
    h_lo = max(h_lo, d_lo)
    if d_lo > d_hi or max(0.0, h_lo) > h_hi:
        raise ValueError("inconsistent joint box")
    if h_hi == 0:
        return None
    hp = max(h_lo, 0.0)
    g_lo = d_lo / h_hi if d_lo >= 0 else (-math.inf if hp == 0 else d_lo / hp)
    g_hi = (1.0 if d_hi >= hp else d_hi / hp) if d_hi > 0 else d_hi / h_hi
    return g_lo, g_hi


rows = []
print("cell LCB(LP-S) H_hi'  eta*H_hi' qual  dV_A' run1        G_A                 A vs N-LP r1/r2   "
      "A-B r1          A-B r2          A vs B r1/r2   B lcb' r1/r2")
for i in range(12):
    if not qual[i]:
        print(f"{c[i]:3d}  {lcb_lp_s[i]:5.0f}   {H_hi[i]:6.2f}  {hurdle[i]:6.3f}   no    -- (half-width {h[i]:.1f} > "
              f"{0.1*eta*H_hi[i]:.3f})")
        rows.append(None)
        continue
    va1 = vote_iv(A1[i, 0], A1[i, 1], hurdle[i])
    va2 = vote_iv(A2[i, 0], A2[i, 1], hurdle[i])
    g = g_box(A1[i, 0], A1[i, 1], H_lo_ref[i], H_hi[i])
    gs = f"[{g[0]:.3f}, {g[1]:.2f}]" if not math.isinf(g[0]) else f"(-inf, {g[1]:.3f}]"
    vab1 = vote_iv(ab1[i, 0], ab1[i, 1], hurdle[i])
    vab2 = vote_iv(ab2[i, 0], ab2[i, 1], hurdle[i])
    nm = {"fwd": "A", "rev": "B", "neutral": "neutral"}
    nl = {"fwd": "A", "rev": "N-LP", "neutral": "neutral"}
    print(f"{c[i]:3d}  {lcb_lp_s[i]:5.0f}   {H_hi[i]:6.2f}  {hurdle[i]:6.3f}   yes   [{A1[i,0]:6.2f}, {A1[i,1]:6.2f}]  "
          f"{gs:18s}  {nl[va1]:>7s} / {nl[va2]:<7s}  [{ab1[i,0]:5.1f}, {ab1[i,1]:5.1f}]  [{ab2[i,0]:5.1f}, {ab2[i,1]:5.1f}]  "
          f"{nm[vab1]:>7s} / {nm[vab2]:<7s} {B_lcb[i,0]:6.2f} / {B_lcb[i,1]:6.2f}")
    rows.append((va1, va2, vab1, vab2, B_lcb[i, 0] >= hurdle[i], B_lcb[i, 1] >= hurdle[i]))

Q, N = int(qual.sum()), 12
def summary(name, f1, f2, rev):
    inter = [int(c[i]) for i in range(12) if rows[i] and f1[i] and f2[i]]
    k = len(inter)
    ok = k >= max(8, math.ceil(0.8 * Q)) and rev == 0
    print(f"{name}: forward {sum(1 for i in range(12) if rows[i] and f1[i])} / {sum(1 for i in range(12) if rows[i] and f2[i])}; "
          f"intersection {k} {inter}; {100*k/Q:.1f}% of {Q} qualified; {100*k/N:.1f}% of all {N}; reverse {rev} -> "
          f"{'passes' if ok and k >= math.ceil(0.8*N) else 'fails'}")

fA1 = [r is not None and r[0] == "fwd" for r in rows]; fA2 = [r is not None and r[1] == "fwd" for r in rows]
revA = sum(1 for r in rows if r and (r[0] == "rev" or r[1] == "rev"))
revA_cells = [int(c[i]) for i in range(12) if rows[i] and (rows[i][0] == "rev" or rows[i][1] == "rev")]
summary("A > N-LP (KILL-RLPIPE for A)", fA1, fA2, revA)
print(f"   cells with a reverse vote (N-LP > A) in either run: {revA_cells}")
fB1 = [r is not None and bool(r[4]) for r in rows]; fB2 = [r is not None and bool(r[5]) for r in rows]
b_reverse = qual & (B_ucb <= -hurdle[:, None]).any(axis=1)
summary("B > N-LP (KILL-RLPIPE for B)", fB1, fB2, int(b_reverse.sum()))
print(f"   cells with a certified reverse against B: {c[b_reverse].tolist()}")
print(f"   B's largest lower bound against N-LP in a qualified cell: {max(B_lcb[i].max() for i in range(12) if rows[i]):.2f}")
fAB1 = [r is not None and r[2] == "fwd" for r in rows]; fAB2 = [r is not None and r[3] == "fwd" for r in rows]
revAB = [int(c[i]) for i in range(12) if rows[i] and (rows[i][2] == "rev" or rows[i][3] == "rev")]
summary("A > B", fAB1, fAB2, len(revAB))
print(f"   A > B reverse (B > A) cells: {revAB}")

# ------------------------------------------------ Panel W for the proposed four-arm order N-LP > A > B > S
def ranks_for(run):
    lists = []
    for i in range(12):
        if not qual[i]:
            continue
        a_mid = (A1[i].mean() if run == 1 else A2[i].mean()) + D[i]       # A against S, point
        ab_mid = (ab1[i].mean() if run == 1 else ab2[i].mean())
        pts = {"N-LP": D[i], "A": a_mid, "B": a_mid - ab_mid, "S": 0.0}
        order = sorted(pts, key=lambda k: -pts[k])
        lists.append({k: order.index(k) + 1 for k in pts})
    return lists


def kendall_w(lists, arms):
    m, k = len(lists), len(arms)
    R = np.array([sum(l[a] for l in lists) for a in arms], float)
    S = ((R - m * (k + 1) / 2) ** 2).sum()
    return R, 12 * S / (m * m * (k ** 3 - k))


arms = ["N-LP", "A", "B", "S"]
L1, L2 = ranks_for(1), ranks_for(2)
for run, L in ((1, L1), (2, L2)):
    R, W = kendall_w(L, arms)
    print(f"run {run}: rank sums (N-LP, A, B, S) = {tuple(int(x) for x in R)}, m = {len(L)}, across-member W = {W:.3f}")
def two_rankings_w(order):
    first = dict(zip(arms, range(1, 5)))
    second = dict(zip(arms, order))
    return kendall_w([first, second], arms)[1]


print(f"   one adjacent swap {two_rankings_w([2, 1, 3, 4]):.2f}; "
      f"two disjoint {two_rankings_w([2, 1, 4, 3]):.2f}; two overlapping {two_rankings_w([2, 3, 1, 4]):.2f}")
print("   release=WITHHELD while either statistics prerequisite is open; all values are diagnostic")
qcells = [int(x) for x in c[qual]]
for j, cc in enumerate(qcells):
    _, w = kendall_w([L1[j], L2[j]], arms)
    if w < 1 - 1e-12:
        print(f"   reseed W in cell {cc} = {w:.3f}")
seconds1 = [qcells[j] for j in range(len(qcells)) if L1[j]["A"] != 2]
seconds2 = [qcells[j] for j in range(len(qcells)) if L2[j]["A"] != 2]
first_not_lp = [qcells[j] for j in range(len(qcells)) if L1[j]["N-LP"] != 1 or L2[j]["N-LP"] != 1]
print(f"   A not second in run 1 cells {seconds1}, run 2 cells {seconds2}; N-LP not first in cells {first_not_lp}")
print("superseded K.6 for comparison: n* = S, mask 10 cells (7 and 11 excluded), A passes both KILL-RLPIPE legs "
      "(10/10, 83.3%), B fails the all-cell leg (8, 66.7%), A > B 5 cells, W = 0.964 / 0.936")


# ------------------------------------------------ the K.6 table as printed in P9 (U+2212 minus signs)
def f(x, nd=1):
    s = f"{x:.{nd}f}"
    if s.startswith("-"):
        s = "−" + s[1:]
    return s


def g_txt(g):
    lo, hi = g
    if math.isinf(lo):
        return f"(−∞, {f(hi, 3)}]"
    return f"[{f(lo, 3)}, {f(hi, 2)}]"


def iv(a, nd=1):
    return f"[{f(a[0], nd)}, {f(a[1], nd)}]"


def iv_in(a):
    def g(x):
        s = f"{x:g}"
        return "−" + s[1:] if s.startswith("-") else s
    return f"[{g(a[0])}, {g(a[1])}]"


vote_nl = {"fwd": "A", "rev": "N-LP", "neutral": "neutral"}
vote_ab = {"fwd": "A", "rev": "B", "neutral": "neutral"}
print("\n== markdown rows for P9 K.6")
for i in range(12):
    lp = f"{lcb_lp_s[i]:g}".replace("-", "−")
    if not qual[i]:
        print(f"| {c[i]} | {lp} | {f(H_hi[i])} | {f(hurdle[i], 3)} | no: auxiliary half-width {h[i]:.1f} > "
              f"{0.1*eta*H_hi[i]:.3f} | {iv(A1[i])} | — | — | — | — | — | — | excluded |")
        continue
    r = rows[i]
    g = g_box(A1[i, 0], A1[i, 1], H_lo_ref[i], H_hi[i])
    print(f"| {c[i]} | {lp} | {f(H_hi[i])} | {f(hurdle[i], 3)} | yes | {iv(A1[i])} | {g_txt(g)} | {iv(A2[i])} | "
          f"{f(B_lcb[i,0])} / {f(B_lcb[i,1])} | {iv_in(ab1[i])} | {iv_in(ab2[i])} | {vote_nl[r[0]]} / {vote_nl[r[1]]} | "
          f"{vote_ab[r[2]]} / {vote_ab[r[3]]} |")
