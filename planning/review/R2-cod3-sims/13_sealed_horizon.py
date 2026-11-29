import numpy as np


# The managing arm can exercise an investment at date 1 and finish it at
# date 2 if it is still in control. The fixed successor has no such lever.
stop = np.array([1, 2])
invest = -1.0 + 3.0 * (stop == 2)
last_date_disclosed = np.maximum(0, invest).mean()
secret_draw = max(0.0, invest.mean())
assert (last_date_disclosed, secret_draw) == (1.0, 0.5)
print(f"exact two-point horizon: advertised actual stop={last_date_disclosed:.2f}, sealed common stop={secret_draw:.2f}; same law, different information contracts")

# Actual reset reduces cash, and observed reset triggers cost-saving action.
gross_actual = np.array([10.0, 12.0])
reset = np.array([0.0, 4.0])
net = gross_actual - reset
gross_reset_suppressed = np.array([10.0, 10.0])
discount = np.array([1.0, 0.9])
booked = discount @ net
same_path = discount @ gross_actual - discount @ reset
wrong_path = discount @ gross_reset_suppressed - discount @ reset
assert np.isclose(booked, same_path) and not np.isclose(booked, wrong_path)
print(f"reset fixture: net={booked:.2f}, same-event gross minus reset={same_path:.2f}, reset-suppressed replay={wrong_path:.2f}")
