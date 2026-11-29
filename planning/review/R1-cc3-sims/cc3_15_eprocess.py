"""cc3 item 15: GasDayPit stake domain, and merging lagged h-step forecast streams.

  A. Range of psi_loc = tanh(z/2) and psi_disp = tanh((z^2-1)/2) - c0, and the stake interval
     that keeps 1 + lambda*psi >= 0 for each, plus c0 by quadrature.
  B. Daily AR(1) gas-day series, correct h-step Gaussian forecasts issued every day (h = 7).
     Stream k collects the forecasts issued on days = k mod h, so within a stream each forecast
     is issued after the previous one in that stream resolved; its PIT sequence is i.i.d. U(0,1)
     under the true model. Each stream runs an aGRAPA-style e-process on psi_disp (predictable
     clipped stake). Compare under the null, continuous monitoring over 2 years:
       naive   : one e-process over all daily overlapping PITs (invalid; 10.6 forbids it)
       average : running average of the h stream e-processes, alarm at 1/alpha
       union   : alarm when any stream reaches h/alpha (Ville per stream, split level)
       fixed-t : average evaluated only at the registered final time, alarm at 1/alpha
Python 3 + numpy only; deterministic seed.
"""
import math
import numpy as np

rng = np.random.default_rng(1515)

z = np.linspace(-12, 12, 2_000_001)
phi = np.exp(-z * z / 2) / math.sqrt(2 * math.pi)
c0 = float(np.trapezoid(np.tanh((z * z - 1) / 2) * phi, z))
lo_loc, hi_loc = -1.0, 1.0
lo_disp, hi_disp = math.tanh(-0.5) - c0, 1.0 - c0
print(f"A. c0 = {c0:.6f}; psi_loc in ({lo_loc}, {hi_loc}); psi_disp in [{lo_disp:.4f}, {hi_disp:.4f})")
print(f"   1+lam*psi >= 0 needs lam in [-1, 1] (loc) and [{-1/hi_disp:.4f}, {-1/lo_disp:.4f}] (disp);"
      f" common [{max(-1, -1/hi_disp):.4f}, 1.0000]")

alpha, h, days, reps, phi_ar = 0.05, 7, 730, 4000, 0.8


def run(reps, scale=1.0):
    eps = rng.normal(0, 1, (reps, days + h))
    y = np.zeros_like(eps)
    for t in range(1, days + h):
        y[:, t] = phi_ar * y[:, t - 1] + eps[:, t]
    var_h = sum(phi_ar ** (2 * j) for j in range(h))
    # forecast issued at t for t+h: mean phi^h y_t, var var_h; PIT -> normal score directly
    zsc = scale * (y[:, h:days + h] - phi_ar ** h * y[:, :days]) / math.sqrt(var_h)   # z for issue day t
    psi = np.tanh((zsc ** 2 - 1) / 2) - c0
    lam_max = 0.5
    # naive: single e-process over the daily overlapping stream (resolution order = issue order)
    def eproc(ps):
        n = ps.shape[1]
        E = np.ones(ps.shape[0]); run_max = np.ones(ps.shape[0])
        s1 = np.zeros(ps.shape[0]); s2 = np.zeros(ps.shape[0])
        path = np.ones((ps.shape[0], n))
        for t in range(n):
            lam = np.where(s2 > 0, np.clip(s1 / np.maximum(s2, 1e-12), -lam_max, lam_max), 0.0)
            E = E * (1 + lam * ps[:, t])
            s1 += ps[:, t]; s2 += ps[:, t] ** 2
            path[:, t] = E
        return path
    naive = eproc(psi)
    # streams: issue days k, k+h, ...; stream value updates at resolution day (issue + h)
    stream_paths = np.ones((reps, h, days))
    for k in range(h):
        p = eproc(psi[:, k::h])
        res_days = np.arange(k, days, h) + h          # resolution calendar day
        sp = np.ones((reps, days))
        for j, d in enumerate(res_days):
            if d < days:
                sp[:, d:] = p[:, j][:, None]
        stream_paths[:, k, :] = sp
    avg = stream_paths.mean(1)
    out = {
        "naive (invalid)": (naive.max(1) >= 1 / alpha).mean(),
        "average, continuous": (avg.max(1) >= 1 / alpha).mean(),
        "union of streams at h/alpha": (stream_paths.max(2) >= h / alpha).any(1).mean(),
        "average at fixed final time": (avg[:, -1] >= 1 / alpha).mean(),
    }
    return out


res = run(reps)
print(f"B. null (correct model), AR(1) phi={phi_ar}, h={h}, {days} days, {reps} replicates, alpha={alpha}")
for k_, v in res.items():
    print(f"   {k_:32s} false alarm = {v:.2%}")
for sc in (1.15, 1.3):
    res = run(2000, sc)
    print(f"C. alternative: forecast SD too small by factor {sc} (z scaled); alarm rate within {days} days")
    for k_, v in res.items():
        print(f"   {k_:32s} alarm = {v:.2%}")
