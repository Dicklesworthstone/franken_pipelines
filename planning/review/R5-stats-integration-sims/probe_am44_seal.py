"""Check defensive key manifest validation and the scope of a work cap."""
import numpy as np


def separated(observable, hidden):
    # Counter ranges are metadata. Actual keys determine separation.
    return {key for key, *_ in observable}.isdisjoint(key for key, *_ in hidden)


observable = [(7, 0, 999)]
assert not separated(observable, [(7, 1000, 1999)])
assert separated(observable, [(8, 0, 999)])
# Distinct derivation labels can collide when the output is truncated.
prf_outputs = np.array([0x00107, 0x10107], dtype=np.uint64)
short_keys = prf_outputs & np.uint64(0xffff)
assert short_keys[0] == short_keys[1]
assert not separated([(int(short_keys[0]), 0, 999)], [(int(short_keys[1]), 1000, 1999)])
print("Manifest guard: same key at disjoint counters refused; distinct keys with identical counter ranges accepted; injected post-truncation collision refused")

# Distinguish a reusable test across independent targets from separate work
# per target. Neither is a cryptographic security bound for Philox.
bits, targets = 16, 64
one_test_for_all = 2**bits / targets
one_test_per_target = 2**bits
assert one_test_for_all == 1024 and one_test_per_target == 65536
print(f"Toy work scales (candidate tests): amortized {one_test_for_all:.0f}, non-amortized {one_test_per_target:.0f}; multiplicity discount depends on the attack model")
