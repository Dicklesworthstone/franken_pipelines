"""P-12: liquid spill shortcut versus the outward-flow ledger.

numpy-only (plus math). Run: python3 -I p12_spill_ledger.py
"""
import numpy as np

print("== 1. Stipulated small leak (review example)")
Q, q_leak, t = 100.0, 1.0, 1.0  # m3/h line, m3/h leak, h to shutdown
print(f"   shortcut Q_pump*(t_detect+t_shutdown) = {Q * t:.0f} m3; outward-flow integral = {q_leak * t:.0f} m3 "
      f"before shutdown (+ post-isolation drain)")


def trajectory(t_detect, t_respond=0.25, t_close=0.25, q_open_run=10.0, q_back=6.0, drain0=12.0, tau=0.4,
               dt=1.0 / 600.0, horizon=6.0):
    """Toy segment: pump 100 m3/h upstream, delivery downstream, an opening drawing q_open_run while running plus
    q_back fed back from the downstream side until the valve closes; after the pump stops and the valve closes the
    isolated section drains by gravity with rate drain0*exp(-(t - t_iso)/tau). Units m3, h."""
    t = np.arange(0.0, horizon, dt)
    t_stop = t_detect + t_respond  # pump stop
    t_iso = t_stop + t_close  # achieved valve closure
    inflow = np.where(t < t_stop, 100.0, 0.0)
    opening = np.where(t < t_stop, q_open_run + q_back,
                       np.where(t < t_iso, q_back + 0.5 * q_open_run, drain0 * np.exp(-(t - t_iso) / tau)))
    delivered = np.where(t < t_stop, 100.0 - q_open_run, 0.0) - np.where(t < t_iso, q_back, 0.0)
    V0 = 5_000.0
    released = float(np.sum(opening) * dt)
    din, ddel = float(np.sum(inflow) * dt), float(np.sum(delivered) * dt)
    retained = V0 + din - ddel - released
    return dict(released=released, inflow=din, delivered=ddel, retained=retained, V0=V0, t_stop=t_stop,
                drain=float(np.sum(np.where(t >= t_iso, opening, 0.0)) * dt))


print("== 2. One trajectory reconciled by the ledger")
r = trajectory(0.5)
print(f"   start {r['V0']:.0f} + inflow {r['inflow']:.2f} = retained {r['retained']:.2f} + delivered {r['delivered']:.2f}"
      f" + released {r['released']:.2f}  (residual {r['V0'] + r['inflow'] - r['retained'] - r['delivered'] - r['released']:.1e})")
short = 100.0 * r["t_stop"] + r["drain"]
print(f"   shortcut Q_pump*(t_detect + t_shutdown) + V_drain = 100*{r['t_stop']:.2f} + {r['drain']:.2f} = {short:.2f} m3"
      f" against the outward-flow integral {r['released']:.2f} m3")

print("== 3. Two-sided supply: the single-upstream-pump shortcut underestimates")
q_up2, q_back2, t2 = 100.0, 40.0, 0.5
print(f"   full-bore break fed {q_up2:.0f} m3/h from upstream and {q_back2:.0f} m3/h back from downstream for {t2} h: "
      f"{(q_up2 + q_back2) * t2:.0f} m3 versus shortcut {q_up2 * t2:.0f} m3")

print("== 4. Detection latency changes the released volume through the trajectory")
for td in (0.25, 0.5, 1.0, 2.0):
    print(f"   detection at {td:.2f} h -> released {trajectory(td)['released']:.1f} m3")
