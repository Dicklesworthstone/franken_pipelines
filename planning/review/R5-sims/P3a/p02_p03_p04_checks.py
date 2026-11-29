"""P-02, P-03, P-04 arithmetic checks.  Run: python3 -I p02_p03_p04_checks.py   (numpy + math only)

P-02  Hoop stress of a 30 in x 0.250 in X52 pipe at 1,440 psi, and a class-design-factor Barlow comparison.
P-03  (a) the rejected s(m)=sqrt(m^2+eps^2) laminar construction leaves a signed jump 16*pi*D*mu*eps at zero flow,
          while phi = f(Re)*m|m| with f = 64/Re is 16*pi*D*mu*m, linear through zero;
      (b) Appendix K.2's Gaussian loss prior N(0.10, 0.15^2) and posterior N(0.078, 0.089^2) put mass on lambda < 0.
P-04  Passive liquid resistance: u^2 versus u|u| under endpoint swap and flow reversal; Taylor dispersion with
      u* = |u| sqrt(f/8); the 1%-99% erfc width constant.
"""
import math
import numpy as np

# ---------------- P-02 ----------------
p, D, t, smys = 1440.0, 30.0, 0.250, 52000.0
hoop = p * D / (2 * t)
print(f"P-02 hoop stress = {hoop:.1f} psi = {hoop/1000:.1f} ksi; hoop/SMYS = {hoop/smys:.4f}")
for cls, F in ((1, 0.72), (3, 0.50)):
    print(f"P-02 Barlow design pressure, Class {cls} (F={F}), E=T=1: {2*smys*t/D*F:.1f} psig")
assert abs(hoop - 86400.0) < 1e-9
# Burst comparison. SMTS 66,000 psi is the commonly cited API 5L X52 minimum tensile strength [HYP: API 5L not
# fetched; copyrighted]. A Barlow burst estimate on SMTS puts the intact limit near 1,100 psi, so the review's 1,440 psi
# state is more likely a rupture than an intact excursion: it illustrates a material-limit outcome.
smts = 66000.0
p_burst = 2 * smts * t / D
print(f"P-02 Barlow burst estimate on SMTS {smts:.0f} psi [HYP]: {p_burst:.0f} psi; 1,440 psi / burst = {p/p_burst:.3f}")
# A modest exceedance: Class 1 MAOP from design (F = 0.72) is 624 psig; 10% above it is 72% x 1.1 = 79.2% SMYS
maop = 2 * smys * t / D * 0.72
p_exc = 1.10 * maop
print(f"P-02 modest excursion: 110% of a {maop:.0f} psig Class 1 MAOP = {p_exc:.1f} psig, hoop = "
      f"{p_exc*D/(2*t)/smys:.1%} of SMYS (elastic; legally an excursion, physically intact)")
assert abs(p_exc * D / (2 * t) / smys - 0.792) < 1e-9

# ---------------- P-03 (a) ----------------
Dp, mu = 0.8763, 1.1e-5


def phi_signed(m):           # laminar branch of the signed product f(Re)*m|m|, f = 64/Re, Re = 4|m|/(pi D mu)
    return 16 * math.pi * Dp * mu * m


def phi_rejected(m, eps):    # f = 64/Re still divides by |m|, while |m| is replaced by sqrt(m^2+eps^2)
    Re = 4 * abs(m) / (math.pi * Dp * mu)
    f = 64.0 / Re
    return f * math.sqrt(m * m + eps * eps) * m


eps = 0.234                  # 1e-3 x a 234 kg/s design flow, the E.1 recipe
jump = phi_rejected(1e-12, eps) - phi_rejected(-1e-12, eps)
print(f"P-03a rejected construction: jump at zero = {jump:.6e}; 2*16*pi*D*mu*eps/2 ... expected 2*8*pi*D*mu*eps = "
      f"{32*math.pi*Dp*mu*eps/2:.6e}")
# limit from the right is 16 pi D mu eps * sign(+) ... compute one-sided limits
right = phi_rejected(1e-15, eps)
left = phi_rejected(-1e-15, eps)
print(f"P-03a one-sided limits: +{right:.6e}, {left:.6e}; 16*pi*D*mu*eps = {16*math.pi*Dp*mu*eps:.6e}")
assert abs(right - 16 * math.pi * Dp * mu * eps) / (16 * math.pi * Dp * mu * eps) < 1e-9
assert abs(phi_signed(1e-15)) < 1e-15 and abs(phi_signed(-1e-15)) < 1e-15

# ---------------- P-03 (b) ----------------
def Phi(z):
    return 0.5 * math.erfc(-z / math.sqrt(2))


prior_neg = Phi((0 - 0.10) / 0.15)
post_neg = Phi((0 - 0.078) / 0.089)
print(f"P-03b K.2 prior P(lambda<0) = {prior_neg*100:.2f}%; posterior P(lambda<0) = {post_neg*100:.2f}%")
assert abs(prior_neg - 0.2525) < 5e-5 and abs(post_neg - 0.1904) < 5e-5

# ---------------- P-04 ----------------
rho, f, L, Dl, K = 850.0, 0.015, 50e3, 0.9, 12.0


def dp_u2(u):        # current §13.10 text: friction and minor losses with u^2
    return (f * L / Dl + K) * rho * u * u / 2


def dp_signed(u, Kf=12.0, Kr=12.0):   # corrected: u|u| with direction-dependent K
    Kd = Kf if u >= 0 else Kr
    return (f * L / Dl + Kd) * rho * u * abs(u) / 2


for u in (1.5, -1.5):
    A = math.pi * Dl**2 / 4
    Q = u * A
    print(f"P-04 u={u:+.1f}: u^2 form dp={dp_u2(u):.1f} Pa, dissipation Q*dp={Q*dp_u2(u):+.1f} W; "
          f"u|u| form dp={dp_signed(u):.1f} Pa, dissipation={Q*dp_signed(u):+.1f} W")
assert (1.5 * dp_u2(-1.5)) > 0 and (-1.5 * dp_u2(-1.5)) < 0          # u^2 form adds energy on reversal
assert (-1.5 * dp_signed(-1.5)) > 0                                  # signed form dissipates both ways
# endpoint swap with negated flow negates the friction pressure difference
assert dp_signed(-1.5) == -dp_signed(1.5)
# Taylor dispersion: u* = u sqrt(f/8) goes negative on reversal; |u| sqrt(f/8) does not
a_rad = Dl / 2
K_bad = 10.1 * a_rad * (-1.5) * math.sqrt(f / 8)
K_ok = 10.1 * a_rad * abs(-1.5) * math.sqrt(f / 8)
print(f"P-04 Taylor K with u*=u sqrt(f/8) at u=-1.5: {K_bad:.4f} m^2/s; with |u|: {K_ok:.4f} m^2/s")
assert K_bad < 0 < K_ok
# accumulated variance over a forward-then-reverse sequence stays nonnegative and grows
dt = 3600.0
var = 0.0
for u in (1.5,) * 10 + (-1.5,) * 10:
    var += 2 * 10.1 * a_rad * abs(u) * math.sqrt(f / 8) * dt
print(f"P-04 interface variance after 10 h forward + 10 h reverse: {var:.1f} m^2 (sigma {math.sqrt(var):.1f} m)")
# erfc 1%-99% width constant: c = 0.5 erfc(x / (2 sqrt(K t))); width = 2 * 2 * xi, erfc(xi) = 0.02
lo, hi = 0.0, 5.0
for _ in range(200):
    mid = 0.5 * (lo + hi)
    if math.erfc(mid) > 0.02:
        lo = mid
    else:
        hi = mid
print(f"P-04 1%-99% mixed length = {4*lo:.4f} sqrt(K t)  (plan states ~6.6)")
assert abs(4 * lo - 6.58) < 0.01
print("P-02/P-03/P-04 checks PASS")
