"""P-13: alarm threshold versus detectable leak size, imbalance variance, correlated averaging, NPW localization.

numpy-only (plus the standard library math module). Run: python3 -I p13_detection_power.py
"""
import math

import numpy as np

rng = np.random.default_rng(20261128)


def Phi(x):
    return 0.5 * math.erfc(-x / math.sqrt(2.0))


def z(q):
    """Standard normal quantile by bisection on Phi (|error| < 1e-13)."""
    lo, hi = -12.0, 12.0
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if Phi(mid) < q:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


print("== 1. Quantiles and multipliers (known-variance Gaussian, one-sided, fixed window)")
z999, z99, z95 = z(0.999), z(0.99), z(0.95)
print(f"   z_0.999 = {z999:.4f}   z_0.99 = {z99:.4f}   z_0.95 = {z95:.4f}")
print(f"   alpha=0.001, power 0.95: threshold {z999:.3f} sigma, detectable shift (z_0.999+z_0.95) = {z999 + z95:.4f} sigma")
print(f"   alpha=0.01,  power 0.95: threshold {z99:.3f} sigma, detectable shift (z_0.99+z_0.95)  = {z99 + z95:.4f} sigma")

print("== 2. Power at the threshold and at the detectable size (analytic and Monte Carlo, 2e6 draws)")
n = 2_000_000
for alpha, za in ((0.001, z999), (0.01, z99)):
    for label, delta in (("leak = threshold", za), ("leak = (z_a+z_0.95)", za + z95)):
        analytic = 1.0 - Phi(za - delta)
        mc = float(np.mean(rng.standard_normal(n) + delta > za))
        print(f"   alpha={alpha:<5} {label:<20} power analytic {analytic:.4f}  MC {mc:.4f}")
    fa = float(np.mean(rng.standard_normal(n) > za))
    print(f"   alpha={alpha:<5} null false-alarm rate MC {fa:.5f}")

print("== 3. Dimensions: an inventory-difference error enters a flow residual divided by the window length")
sigma_dLP = 400.0  # kg, s.d. of the linepack-difference estimate (assumed)
for dt_h in (1.0, 4.0, 24.0):
    dt = dt_h * 3600.0
    print(f"   sigma_dLP = {sigma_dLP:.0f} kg over {dt_h:>4.0f} h -> flow-residual s.d. {sigma_dLP / dt * 3600:.2f} kg/h")

print("== 4. a Sigma a^T on the aligned observation vector (window 4 h)")
# residual I = Q_in - Q_out - dLP/dt ; a = [1, -1, -1/dt]; flows in kg/h, dLP in kg, dt in h
dt = 4.0
a = np.array([1.0, -1.0, -1.0 / dt])
s_in, s_out, s_lp = 100.0, 100.0, 400.0  # kg/h, kg/h, kg (assumed)
printed = math.sqrt(s_in**2 + s_out**2 + s_lp**2)
for rho in (-0.5, 0.0, 0.9):
    S = np.array([[s_in**2, rho * s_in * s_out, 0.0],
                  [rho * s_in * s_out, s_out**2, 0.0],
                  [0.0, 0.0, s_lp**2]])
    print(f"   meter-error correlation rho={rho:>4}: sigma_I = sqrt(a S a^T) = {math.sqrt(float(a @ S @ a)):.1f} kg/h"
          f"  (printed sum sigma_in^2+sigma_out^2+sigma_LP^2 gives {printed:.1f}, mixing kg with kg/h)")

print("== 5. Correlated samples do not average as 1/sqrt(n)")
sigma, nw = 1.0, 100
for rho in (0.0, 0.1, 0.3):
    analytic = sigma * math.sqrt(1.0 / nw + rho * (1.0 - 1.0 / nw))
    common = rng.standard_normal(200_000)[:, None] * math.sqrt(rho)
    idio = rng.standard_normal((200_000, nw)) * math.sqrt(1.0 - rho)
    mc = float(np.std((common + idio).mean(axis=1)))
    print(f"   equicorrelation rho={rho}: s.d. of a {nw}-sample mean analytic {analytic:.4f}  MC {mc:.4f}  (1/sqrt(n) = {1/math.sqrt(nw):.4f})")

print("== 6. NPW localization: timing-only versus first-order with wave-speed, length and clock-offset terms")
mi = 5280.0
L = 50 * mi
a_ws = 3300.0
x_true = 10 * mi
t1, t2 = x_true / a_ws, (L - x_true) / a_ws
x_hat = (L + a_ws * (t1 - t2)) / 2
sig_t, sig_a, sig_L, sig_off = 0.1, 33.0, 50.0, 0.05  # s, ft/s (1%), ft, s (assumed)
timing = a_ws * sig_t / math.sqrt(2)
wave = abs(t1 - t2) / 2 * sig_a
length = sig_L / 2
offset = a_ws * sig_off / 2
full = math.sqrt(timing**2 + wave**2 + length**2 + offset**2)
print(f"   x_hat = {x_hat / mi:.4f} mi (true 10); t1 - t2 = {t1 - t2:.2f} s")
print(f"   sigma_x timing-only (a sigma_t/sqrt2) = {timing:.0f} ft; wave-speed term = {wave:.0f} ft; length term = {length:.0f} ft;"
      f" clock-offset term = {offset:.0f} ft; combined = {full:.0f} ft")
# Monte Carlo check of the first-order propagation
m = 400_000
tt1 = t1 + rng.normal(0, sig_t, m) + rng.normal(0, sig_off, m)
tt2 = t2 + rng.normal(0, sig_t, m)
aa = a_ws + rng.normal(0, sig_a, m)
LL = L + rng.normal(0, sig_L, m)
xs = (LL + aa * (tt1 - tt2)) / 2
print(f"   Monte Carlo s.d. of x_hat = {np.std(xs):.0f} ft")
# asymmetric propagation in a moving fluid: upstream wave at a - v, downstream at a + v
v = 6.0  # ft/s
t1v, t2v = x_true / (a_ws - v), (L - x_true) / (a_ws + v)
x_sym = (L + a_ws * (t1v - t2v)) / 2
print(f"   flow speed v = {v} ft/s: the symmetric formula places the leak at {x_sym / mi:.4f} mi (bias {(x_sym - x_true):.0f} ft)")

print("== 7. Worst-case bounded bias |b| <= B: threshold c = B + z_a sigma; detectable shift (z_a + z_b) sigma + 2B")
B = 0.5
c = B + z99
for b_null in (-B, 0.0, B):
    fa = float(np.mean(rng.standard_normal(n) + b_null > c))
    print(f"   null bias {b_null:+.1f}: false-alarm rate {fa:.4f} (<= 0.01)")
delta = z99 + z95 + 2 * B
pw = float(np.mean(rng.standard_normal(n) + delta - B > c))
print(f"   leak {delta:.4f} sigma with adverse bias -B: power {pw:.4f} (target 0.95)")
