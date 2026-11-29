"""R2 statistics integration: recompute Part IV §37.5 under the paired-window, ledger and release rules.

What changes against the superseded §37.5 (D_B7 FINAL D-21 as written):
  * AM-01: the locked auxiliary bound for V(N-LP) - V(N-SCRIPT) is positive in every cell (the superseded
    H_lo,ref column), so rule 1 re-selects the null to N-LP before either scored run. H_hi, H_lo,ref and the
    hurdle are relative to N-LP. Tightness (eta*H_hi <= H_lo,ref) is reported, not required. One mask is locked
    per registered eta (0.10 for the task, 0.05 for KILL-RLPIPE) from the auxiliary half-width rule.
  * AM-07: the alpha_3 ledger gives 80% to the 240 directional components, 10% to auxiliary bounds and 10% to
    the gain endpoints, so t_(1-a,23) = 5.21 instead of 5.12.
Inputs are illustrative [DESIGN, illustrative], chosen by the plan. They re-base the superseded inputs: each
cell's paired mean and standard error are the superseded bounds' midpoint and half-width / 5.12, now read
against N-LP, and H_hi keeps its superseded value, now read against N-LP. Run 2's illustrative inputs equal
run 1's. Python 3 + numpy only; no randomness.
Run: python3 -I planning/review/R2-stats-integration-sims/s375_worked_campaign.py
"""
import math
import numpy as np


def betacf(a, b, x, itmax=400, eps=3e-16):
    qab, qap, qam = a + b, a + 1.0, a - 1.0
    c, d = 1.0, 1.0 - qab * x / qap
    d = 1.0 / d
    h = d
    for mm in range(1, itmax + 1):
        m2 = 2 * mm
        aa = mm * (b - mm) * x / ((qam + m2) * (a + m2))
        d = 1.0 / (1.0 + aa * d); c = 1.0 + aa / c; h *= d * c
        aa = -(a + mm) * (qab + mm) * x / ((a + m2) * (qap + m2))
        d = 1.0 / (1.0 + aa * d); c = 1.0 + aa / c; de = d * c; h *= de
        if abs(de - 1.0) < eps:
            break
    return h


def betai(a, b, x):
    lbt = math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x) + b * math.log(1 - x)
    if x < (a + 1) / (a + b + 2):
        return math.exp(lbt) * betacf(a, b, x) / a
    return 1.0 - math.exp(lbt) * betacf(b, a, 1 - x) / b


def t_isf(p, nu):
    """Upper-tail quantile of Student t: P[T > t] = p."""
    lo, hi = 0.0, 200.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        sf = 0.5 * betai(nu / 2, 0.5, nu / (nu + mid * mid))
        lo, hi = (mid, hi) if sf > p else (lo, mid)
    return 0.5 * (lo + hi)


# ---------------------------------------------------------------- inputs [DESIGN, illustrative]
cells = np.arange(1, 13)
lane = ["F"] * 6 + ["S"] * 6
reg = ["lax", "lax", "mid", "mid", "strict", "strict"] * 2
app = ["lax", "strict"] * 6
lcb_lp_over_script = np.array([4.1, 4.0, 3.6, 3.5, 3.0, 2.9, 4.3, 4.2, 0.7, 0.4, 3.1, 3.0])  # auxiliary
other_nulls_best_lcb_over_lp = np.full(12, -0.9)   # best auxiliary LCB of any other eligible null over N-LP
H_hi = np.array([10.6, 10.4, 9.4, 9.2, 8.4, 8.2, 11.0, 10.8, 10.2, 9.8, 8.8, 8.6])  # proved, against N-LP
aux_half = np.array([0.03] * 8 + [0.07, 0.07] + [0.03, 0.03])  # registered auxiliary half-width of H_hi
mA = np.array([3.00, 2.90, 4.50, 4.40, 4.90, 4.80, 2.90, 2.80, 2.50, 2.10, 4.60, 4.60])   # V_A - V_LP
seA = np.array([0.309, 0.309, 0.289, 0.289, 0.289, 0.289, 0.328, 0.328, 0.309, 0.309, 0.309, 0.309])
mAB = np.array([-3.1, -2.9, 2.8, 2.1, 4.5, 4.6, -3.1, -2.9, 0.6, 0.5, 4.1, 4.3])        # V_A - V_B
seAB = np.array([0.270, 0.270, 0.250, 0.270, 0.250, 0.250, 0.289, 0.289, 0.270, 0.270, 0.270, 0.270])
mB = mA - mAB                                   # V_B - V_LP
seB = seA.copy()                                # illustrative: B's paired SE equals A's
runs = 2                                        # run 2's inputs equal run 1's
eta_task, eta_kill = 0.10, 0.05

# ---------------------------------------------------------------- AM-01: null re-selection, masks
reselect = bool((lcb_lp_over_script > 0).any())
dominated_after = bool((other_nulls_best_lcb_over_lp > 0).any())
H_lo_ref = np.zeros(12)                          # N-LP itself contributes exactly 0; no reference is above it
tau = 1 - H_lo_ref / H_hi
mask = {eta: (H_hi > 0) & (aux_half <= 0.1 * eta * H_hi) for eta in (eta_task, eta_kill)}
tight = {eta: eta * H_hi <= H_lo_ref for eta in (eta_task, eta_kill)}

# ---------------------------------------------------------------- AM-07: the alpha_3 ledger
alpha3 = 0.05 / 12
a_old = alpha3 / 240
a_dir = 0.8 * alpha3 / 240
t_old, t_dir = t_isf(a_old, 23), t_isf(a_dir, 23)
t_5025 = t_isf(0.5 * alpha3 / 240, 23)


def votes(mean, se, hurdle, t, m):
    lcb, ucb = mean - t * se, mean + t * se
    out = np.where(lcb >= hurdle, "fwd", np.where(ucb <= -hurdle, "rev", "neutral"))
    return np.where(m, out, "unqual"), lcb


def decide(v, n_all=12, kill=False):
    q = int((v != "unqual").sum())
    f = int((v == "fwd").sum())
    r = int((v == "rev").sum())
    ok = q > 0 and f >= max(8, math.ceil(0.8 * q - 1e-12)) and r == 0
    if kill:
        ok = ok and f >= math.ceil(0.8 * n_all - 1e-12)
    return f, q, r, ok


print("== AM-01 null selection")
print(f"   auxiliary LCB(N-LP - N-SCRIPT) > 0 in {int((lcb_lp_over_script > 0).sum())} of 12 cells "
      f"(range {lcb_lp_over_script.min():.1f}-{lcb_lp_over_script.max():.1f}) -> re-select n* = N-LP: {reselect}")
print(f"   after re-selection, any other eligible null with positive auxiliary LCB over N-LP: {dominated_after}")
print(f"   H_lo,ref against N-LP = {H_lo_ref.max():.2f} in every cell; tau = {tau.min():.2f}-{tau.max():.2f}; "
      f"eta*H_hi <= H_lo,ref holds in {int(tight[eta_task].sum())} cells (eta 0.10), {int(tight[eta_kill].sum())} (eta 0.05)")
for eta in (eta_task, eta_kill):
    lim = 0.1 * eta * H_hi
    print(f"   mask eta={eta:.2f}: qualified cells {[int(x) for x in (cells[mask[eta]])]} ({int(mask[eta].sum())}); "
          f"half-width limit 0.1*eta*H_hi in cells 9,10 = {lim[8]:.3f}, {lim[9]:.3f}; min limit elsewhere {lim[mask[eta]].min():.3f}")
paired_windows = len(cells) * 24
assert paired_windows == 288
print(f"== confirmation custody: {paired_windows} paired-window roots shared across arms and runs; auxiliary roots independent")
print("   freeze -> debit attempt 3 -> draw -> commit -> run -> retire all siblings -> authorized reveal")
print("== AM-07 ledger")
print(f"   superseded: a = {a_old:.3e}, t = {t_old:.4f}; 80/10/10: a = {a_dir:.3e}, t = {t_dir:.4f}; "
      f"50/25/25: t = {t_5025:.4f}")

vA, lcbA = votes(mA, seA, eta_task * H_hi, t_dir, mask[eta_task])
vAk, _ = votes(mA, seA, eta_kill * H_hi, t_dir, mask[eta_kill])
vB, lcbB = votes(mB, seB, eta_task * H_hi, t_dir, mask[eta_task])
vBk, _ = votes(mB, seB, eta_kill * H_hi, t_dir, mask[eta_kill])
vAB, lcbAB = votes(mAB, seAB, eta_task * H_hi, t_dir, mask[eta_task])
lcbBA = -mAB - t_dir * seAB
G_lo = lcbA / H_hi                               # positive LCB: G_lo = dV_lo / h_hi
# G_hi = 1 whenever dV_hi >= h_lo = max(H_lo,ref, dV_lo) = dV_lo, true at any gain-endpoint level t_G >= t_dir
g_hi_one = all(((mA + tg * seA) >= np.maximum(H_lo_ref, lcbA)).all() for tg in np.linspace(t_dir, 9.0, 50))

print("== per-cell table (primary run; run 2 identical)")
print(" c lane reg    app    LCB(LP-SCR) H_hi  mask(.10/.05) LCB dV_A  G_A            eta*H_hi A vs N-LP  "
      "V_A-V_B: mean; LCB(A-B); LCB(B-A)  A vs B")
for i in range(12):
    mk = ("yes" if mask[eta_task][i] else "no") + "/" + ("yes" if mask[eta_kill][i] else "no")
    vab = {"fwd": "A > B", "rev": "B > A", "neutral": "neutral", "unqual": "unqual"}[vAB[i]]
    va = {"fwd": "fwd", "rev": "rev", "neutral": "neutral", "unqual": "unqual"}[vA[i]]
    print(f"{cells[i]:2d} {lane[i]:4s} {reg[i]:6s} {app[i]:6s} {lcb_lp_over_script[i]:6.1f}     {H_hi[i]:5.1f}  {mk:9s}    "
          f"{lcbA[i]:5.2f}    [{G_lo[i]:.2f}, 1.00]   {eta_task*H_hi[i]:5.2f}    {va:8s}  "
          f"{mAB[i]:+.1f}; {lcbAB[i]:+.2f}; {lcbBA[i]:+.2f}       {vab}")
print(f"   G_hi = 1.00 in every cell for any gain-endpoint level t_G in [{t_dir:.2f}, 9.00]: {g_hi_one}")
print(f"   G_A lower endpoints {G_lo.min():.2f}-{G_lo.max():.2f}")

print("== illustrative vote decisions (both runs identical inputs, so the intersection equals each run)")
print("   release=WITHHELD while either statistics prerequisite is open; all values are diagnostic")
for name, v, kill in (("A > N-LP (eta 0.10)", vA, False), ("KILL-RLPIPE A (eta 0.05)", vAk, True),
                      ("B > N-LP (eta 0.10)", vB, False), ("KILL-RLPIPE B (eta 0.05)", vBk, True),
                      ("A > B (eta 0.10)", vAB, False)):
    f, q, r, ok = decide(v, kill=kill)
    rev_b = int((v == "rev").sum())
    print(f"   {name:26s}: forward {f} of {q} qualified ({100*f/q:.1f}%), of 12 = {100*f/12:.1f}%, "
          f"reverse {r}, neutral {int((v=='neutral').sum())} -> {'PASS' if ok else 'no rank'}")
print(f"   A vs B: A votes in cells {[int(x) for x in (cells[vAB=='fwd'])]}, B votes in {[int(x) for x in (cells[vAB=='rev'])]}, "
      f"neutral {[int(x) for x in (cells[vAB=='neutral'])]}")
print(f"   B > N-LP forward cells {[int(x) for x in (cells[vB=='fwd'])]}; KILL eta 0.05 forward cells {[int(x) for x in (cells[vBk=='fwd'])]}")
lcb8_5025 = mA[7] - t_5025 * seA[7]
v_alt = vA.copy(); v_alt[7] = "fwd" if lcb8_5025 >= eta_task * H_hi[7] else "neutral"
print(f"   margin: cell 8 LCB {lcbA[7]:.3f} vs hurdle {eta_task*H_hi[7]:.2f}; at 50/25/25 (t={t_5025:.2f}) "
      f"{lcb8_5025:.3f} -> A > N-LP {decide(v_alt)[0]} of 12 ({100*decide(v_alt)[0]/12:.0f}%): "
      f"{'PASS' if decide(v_alt)[3] else 'no rank'}")

print("== axis attribution of V_A - V_B (main effects, all 12 cells)")
mu = mAB.mean()
for lev in ("lax", "mid", "strict"):
    print(f"   regulator {lev}: {mAB[np.array(reg) == lev].mean() - mu:+.2f}")
print(f"   mu = {mu:.2f}; approver lax {mAB[np.array(app)=='lax'].mean()-mu:+.3f}, strict "
      f"{mAB[np.array(app)=='strict'].mean()-mu:+.3f}; lane F {mAB[:6].mean()-mu:+.3f}, S {mAB[6:].mean()-mu:+.3f}")

print("== budget and continuation arithmetic")
calls = 12 * 24 * 72 * 2
print(f"   calls {calls:,}; A {calls*7400:,} + 8,510,000 = {calls*7400+8_510_000:,}; "
      f"B {calls*9000:,} + 16,200,000 = {calls*9000+16_200_000:,}")
print(f"   auxiliary compute per scripted arm: {1e5*12*3*6/3600:,.0f} core-hours; four arms {4*1e5*12*3*6/3600:,.0f}")
print(f"   cell 4 continuation: A {62.1+120.6+8.3:.1f}, B {63.9+116.6+8.4:.1f}, null {61.0+118.2+7.4:.1f}; "
      f"dV_A {62.1+120.6+8.3-(61.0+118.2+7.4):.1f} (input {mA[3]:.1f}); V_A-V_B {62.1+120.6+8.3-(63.9+116.6+8.4):.1f} (input {mAB[3]:.1f})")


# ---------------------------------------------------------------- the §37.5 table as printed in P4 (U+2212 minus)
def sg(x, nd=2, plus=False):
    s = f"{x:+.{nd}f}" if plus else f"{x:.{nd}f}"
    return s.replace("-", "−")


print("\n== markdown rows for P4 §37.5")
name_a = {"fwd": "forward", "rev": "reverse", "neutral": "neutral"}
name_ab = {"fwd": "A ≻ B", "rev": "B ≻ A", "neutral": "neutral"}
for i in range(12):
    mk = ("yes" if mask[eta_task][i] else "no") + " / " + ("yes" if mask[eta_kill][i] else "no")
    print(f"| {cells[i]} | {lane[i]} | {reg[i]} | {app[i]} | {lcb_lp_over_script[i]:.1f} | {H_hi[i]:.1f} | {mk} | "
          f"{lcbA[i]:.2f} | [{G_lo[i]:.2f}, 1.00] | {eta_task*H_hi[i]:.2f} | {name_a[vA[i]]} | "
          f"{sg(mAB[i], 1, True)}; {sg(lcbAB[i], 2, True)}; {sg(lcbBA[i], 2, True)} | {name_ab[vAB[i]]} |")
