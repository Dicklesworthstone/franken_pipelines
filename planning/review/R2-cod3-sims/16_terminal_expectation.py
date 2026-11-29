import numpy as np


# The same actual pre-continuation state gives two equally likely successors.
# Each arm has identical intermediate cash; terminal residual drives order.
u_cash = np.array([2.0, 2.0])
residual_a = np.array([-20.0, 40.0])
residual_b = np.full(2, 5.0)
discount = 0.9
outside = u_cash.mean() + discount * residual_a - discount * residual_b - u_cash.mean()
inside = (u_cash + discount * residual_a).mean() - (u_cash + discount * residual_b).mean()
assert (outside < 0).any() and (outside > 0).any() and inside > 0
print(f"same state at T: one unintegrated residual draw gives A−B in {outside.tolist()}; conditional continuation yields {inside:+.2f}")
print(f"expectation of full booked-plus-residual path: V_A={(u_cash+discount*residual_a).mean():.2f}, V_B={(u_cash+discount*residual_b).mean():.2f}")
