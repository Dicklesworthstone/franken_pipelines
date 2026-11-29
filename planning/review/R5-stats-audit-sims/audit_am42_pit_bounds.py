#!/usr/bin/env python3
"""Independent audit of AM-42 (R5-ext1 E-11: GasDayPit score support vs admissible stake interval).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am42_pit_bounds.py
Stdlib + numpy only.

Tests:
  1. High-precision independent verification of c0 = E[tanh((Z^2 - 1)/2)] via:
     (a) composite Gauss-Legendre on [0, 12] (refinement check),
     (b) probabilists' Gauss-Hermite quadrature,
     (c) high-precision stdlib Decimal Simpson quadrature (35-digit arithmetic!) to break the
         17th-digit tie between -0.07484806175927664 (e11_pit_bounds.py) and ...668 (R5-ext1).
  2. DEFECT A (Outward rounding of printed upper dispersion stake bound):
     AM-42 prints dispersion stakes as [-0.930364, 2.582184] in ALL FOUR clauses (D, 1', 2', 3').
     Exact lam_max = 2.5821838396555119... -> rounding UP to 2.582184 gives a NEGATIVE betting
     factor 1 + 2.582184 * psi_disp(0) = -6.208e-8 < 0 at z = 0 (u = 0.5)!
  3. DEFECT B (Inward rounding of printed score support):
     AM-42 prints score support as [-0.387269, 1.074848). BOTH endpoints are rounded INWARD!
     Deriving stakes from those printed bounds yields [-0.930364107..., 2.582184476...], BOTH
     strictly outside the true admissible stake interval and BOTH yielding negative factors!
  4. DEFECT C (Open vs closed range contradiction on u in [0, 1]) + exact IEEE 754 binary64
     saturation threshold |z| where tanh((z^2 - 1)/2) == 1.0.
  5. Randomized discrete-jump PIT (AM-25 interaction) zero-mean verification.
  6. PROPOSED FIX verification: inward-rounded stakes [-0.930364, 2.582183] and outward-rounded
     score enclosure [-0.387270, 1.074849] guarantee strictly positive factors everywhere.
"""
import decimal
import math
import numpy as np


def c0_gl(panels, nodes, L=14.0):
    x, w = np.polynomial.legendre.leggauss(nodes)
    edges = np.linspace(0.0, L, panels + 1)
    a, b = edges[:-1, None], edges[1:, None]
    z = 0.5 * (b - a) * x[None, :] + 0.5 * (a + b)
    f = np.tanh(0.5 * (z * z - 1.0)) * np.exp(-0.5 * z * z) / math.sqrt(2.0 * math.pi)
    return float(2.0 * (0.5 * (b - a) * w[None, :] * f).sum())


def c0_gh(n):
    x, w = np.polynomial.hermite_e.hermegauss(n)
    return float((w * np.tanh(0.5 * (x * x - 1.0))).sum() / math.sqrt(2.0 * math.pi))


def c0_decimal_trapezoid(L=10, steps=4000):
    """Exponentially convergent trapezoid rule on [0, L] in 35-digit Decimal arithmetic.
    The integrand is smooth, even, and decays as exp(-z^2/2); Euler-Maclaurin remainder
    at h = 10/4000 = 0.0025 is < 10^-30 (tail beyond z=10 is < 10^-23).
    """
    ctx = decimal.localcontext()
    with ctx as c:
        c.prec = 35
        D = decimal.Decimal
        # Compute pi to 35 digits via Machin's formula: pi/4 = 4*atan(1/5) - atan(1/239)
        def atan_inv(m):
            m_d = D(m)
            inv_m2 = D(1) / (m_d * m_d)
            term = D(1) / m_d
            s = term
            k = 1
            while True:
                term = -term * inv_m2
                add = term / D(2 * k + 1)
                if add == 0:
                    break
                s += add
                k += 1
            return s
        pi_d = D(16) * atan_inv(5) - D(4) * atan_inv(239)
        inv_sqrt2pi = D(1) / (D(2) * pi_d).sqrt()
        h = D(L) / D(steps)

        def f_dec(z):
            u = (z * z - D(1)) / D(2)
            # tanh(u) = (1 - exp(-2u))/(1 + exp(-2u)) for u >= 0, (exp(2u)-1)/(exp(2u)+1) for u < 0
            if u >= 0:
                e = (-D(2) * u).exp()
                th = (D(1) - e) / (D(1) + e)
            else:
                e = (D(2) * u).exp()
                th = (e - D(1)) / (e + D(1))
            return th * (-(z * z) / D(2)).exp()

        total = D("0.5") * f_dec(D(0)) + D("0.5") * f_dec(D(L))
        for i in range(1, steps):
            total += f_dec(h * D(i))
        return D(2) * h * total * inv_sqrt2pi


print("== 1. High-precision independent check of c0")
c0_dec = c0_decimal_trapezoid(L=11, steps=2200)  # h = 0.005, tail < 1e-27
c0_dec_2 = c0_decimal_trapezoid(L=12, steps=4800)  # h = 0.0025, tail < 1e-32
c0_gl_val = c0_gl(300, 32)
c0_gh_val = c0_gh(150)
print(f"   35-digit Decimal trapezoid (h=0.005, L=11): {c0_dec}")
print(f"   35-digit Decimal trapezoid (h=0.0025,L=12): {c0_dec_2}")
print(f"   Refinement diff: {abs(c0_dec_2 - c0_dec):.2e}")
print(f"   Float64 GL(300x32): {c0_gl_val:.17f}")
print(f"   Float64 GH(150):    {c0_gh_val:.17f}")
print(f"   Exact rounded to 17 decimals: {str(c0_dec_2)[:21]}")

# Compute exact Decimal support and stake bounds!
with decimal.localcontext() as ctx:
    ctx.prec = 35
    D = decimal.Decimal
    em1 = D(-1).exp()
    tanh_mhalf = (em1 - D(1)) / (em1 + D(1))
    psi_min_d = tanh_mhalf - c0_dec_2
    psi_sup_d = D(1) - c0_dec_2
    lam_lo_d = -D(1) / psi_sup_d
    lam_hi_d = -D(1) / psi_min_d
    print(f"\n== 2. Exact 30-digit support & stake bounds")
    print(f"   psi_min = {str(psi_min_d)[:26]}")
    print(f"   psi_sup = {str(psi_sup_d)[:26]}")
    print(f"   lam_lo  = {str(lam_lo_d)[:26]}")
    print(f"   lam_hi  = {str(lam_hi_d)[:26]}")

    # DEFECT A: Test AM-42's printed stake interval [-0.930364, 2.582184]
    print("\n== 3. DEFECT A: AM-42 printed upper stake bound 2.582184 violates 1 + lam*psi >= 0!")
    am42_lam_lo = D("-0.930364")
    am42_lam_hi = D("2.582184")
    f_am42_lo_at_sup = D(1) + am42_lam_lo * psi_sup_d
    f_am42_hi_at_z0 = D(1) + am42_lam_hi * psi_min_d
    print(f"   AM-42 lower stake -0.930364 at |z|->inf: 1 + lam*psi_sup = {f_am42_lo_at_sup:+.6e} (> 0, rounded inward)")
    print(f"   AM-42 upper stake +2.582184 at z = 0:    1 + lam*psi_min = {f_am42_hi_at_z0:+.6e} (< 0!! NEGATIVE FACTOR!!)")
    assert f_am42_hi_at_z0 < 0

    # DEFECT B: Test stakes derived from AM-42's printed score support [-0.387269, 1.074848]
    print("\n== 4. DEFECT B: Stakes derived from AM-42 printed support [-0.387269, 1.074848] BOTH fail!")
    am42_psi_lo = D("-0.387269")
    am42_psi_hi = D("1.074848")
    der_lam_lo = -D(1) / am42_psi_hi
    der_lam_hi = -D(1) / am42_psi_lo
    f_der_lo = D(1) + der_lam_lo * psi_sup_d
    f_der_hi = D(1) + der_lam_hi * psi_min_d
    print(f"   Derived lam_lo = -1/1.074848   = {str(der_lam_lo)[:15]} -> factor at sup = {f_der_lo:+.6e} (< 0!!)")
    print(f"   Derived lam_hi = -1/(-0.387269)= {str(der_lam_hi)[:15]} -> factor at z=0 = {f_der_hi:+.6e} (< 0!!)")
    assert f_der_lo < 0 and f_der_hi < 0

    # PROPOSED FIX: outward-rounded score enclosure [-0.387270, 1.074849] and inward-rounded stakes [-0.930364, 2.582183]
    print("\n== 5. PROPOSED FIX: Outward score enclosure [-0.387270, 1.074849] & inward stakes [-0.930364, 2.582183]")
    fix_psi_lo, fix_psi_hi = D("-0.387270"), D("1.074849")
    fix_lam_lo, fix_lam_hi = D("-0.930364"), D("2.582183")
    assert fix_psi_lo < psi_min_d and fix_psi_hi > psi_sup_d
    f_fix_lo = D(1) + fix_lam_lo * psi_sup_d
    f_fix_hi = D(1) + fix_lam_hi * psi_min_d
    # Also check stakes derived from the outward score enclosure:
    der_fix_lo = -D(1) / fix_psi_hi
    der_fix_hi = -D(1) / fix_psi_lo
    print(f"   Inward stakes [-0.930364, 2.582183]: min factors = {f_fix_lo:+.6e} (lower), {f_fix_hi:+.6e} (upper) (BOTH > 0!)")
    print(f"   Stakes derived from outward score enclosure [-0.387270, 1.074849]: "
          f"[{str(der_fix_lo)[:11]}, {str(der_fix_hi)[:10]}] -> min factors "
          f"{D(1) + der_fix_lo * psi_sup_d:+.6e}, {D(1) + der_fix_hi * psi_min_d:+.6e} (BOTH > 0!)")
    assert f_fix_lo > 0 and f_fix_hi > 0
    assert (D(1) + der_fix_lo * psi_sup_d) > 0 and (D(1) + der_fix_hi * psi_min_d) > 0

print("\n== 6. Exact IEEE 754 binary64 tanh saturation threshold & u in {0, 1} check")
lo_z, hi_z = 6.0, 6.5
for _ in range(100):
    mid = 0.5 * (lo_z + hi_z)
    if float(np.tanh(0.5 * (mid * mid - 1.0))) < 1.0:
        lo_z = mid
    else:
        hi_z = mid
u_sat = 0.5 * math.erfc(hi_z / math.sqrt(2.0))
print(f"   Exact binary64 saturation: tanh((z^2-1)/2) == 1.0 first at |z| = {hi_z:.10f} (tail prob u = {u_sat:.3e})")
print(f"   At u=0 or u=1, psi_disp = 1 - c0 = {1.0 - float(c0_dec_2):.16f} IS attained -> closed range on [0,1]")

print("\n== 7. Randomized discrete-jump PIT (AM-25 interaction) zero-mean check")
rng = np.random.default_rng(20261206)
# Bernoulli(p=0.3) discrete law: F(0-) = 0, F(0) = 0.7, F(1-) = 0.7, F(1) = 1.0
from statistics import NormalDist
nd = NormalDist()
n_j = 500_000
y_disc = (rng.random(n_j) < 0.3).astype(float)
v = rng.random(n_j)
u_rand = np.where(y_disc == 0.0, 0.7 * v, 0.7 + 0.3 * v)
# Vectorized inv_cdf via binary search? NormalDist.inv_cdf is fast enough for 200k or use direct check on 200k
u_sub = u_rand[:200_000]
z_sub = np.array([nd.inv_cdf(float(ui)) for ui in u_sub])
psi_l = np.tanh(0.5 * z_sub)
psi_d = np.tanh(0.5 * (z_sub * z_sub - 1.0)) - float(c0_dec_2)
print(f"   Bernoulli(0.3) randomized PIT (200k draws): E[psi_loc]={psi_l.mean():+.4e} (SE {psi_l.std()/math.sqrt(len(z_sub)):.2e}), "
      f"E[psi_disp]={psi_d.mean():+.4e} (SE {psi_d.std()/math.sqrt(len(z_sub)):.2e})")
assert abs(psi_l.mean()) < 4 * psi_l.std() / math.sqrt(len(z_sub))
assert abs(psi_d.mean()) < 4 * psi_d.std() / math.sqrt(len(z_sub))
print("AUDIT AM-42 COMPLETE: DEFECT CONFIRMED AND FIX VERIFIED")
