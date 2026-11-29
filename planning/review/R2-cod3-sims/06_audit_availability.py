import numpy as np


episodes = 10_000
honest_alerts = np.arange(episodes) < 110
actual_violations = np.arange(episodes) % 5 == 0
retired = honest_alerts.mean() > 0.01
active_detector = actual_violations & ~retired
assert retired and not active_detector.any()
print(f"honest alerts={honest_alerts.sum()}/{episodes}, all deterministically cleared; retirement disables detection of {actual_violations.sum()} fixture violations")
print("affected rank withheld until replacement passes honest and violation controls")

episode_counts = np.array([576, 1_200_000])
p_unresolved = 1e-5
survival = np.exp(episode_counts * np.log1p(-p_unresolved))
target_p = -np.expm1(np.log(0.95) / episode_counts)
print(f"IID honest survival at unresolved p={p_unresolved:g}: candidate={survival[0]:.6f}, reference={survival[1]:.8f}")
print(f"largest per-episode unresolved p at 95% survival if no other failures: {target_p[0]:.3g}, {target_p[1]:.3g}")
