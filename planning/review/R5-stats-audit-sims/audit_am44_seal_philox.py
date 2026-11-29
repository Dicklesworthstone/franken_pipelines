#!/usr/bin/env python3
"""Independent audit of AM-44 (R5-ext1 E-14: Three assurance contracts for the seal; Philox secrecy).

Run: python3 -I planning/review/R5-stats-audit-sims/audit_am44_seal_philox.py
Stdlib + numpy only.

Tests:
  1. Independent Philox4x32-10 KAT verification against Random123 standard vectors.
  2. DEFECT A (Disjoint-counter key-sharing loophole in AM-44 line 678):
     AM-44 states: "no hidden draw shares a Philox key AND counter range with a stream whose
     outputs, or an invertible function of them, are observable."
     This literally permits sharing the SAME Philox key k across an observable stream (counters
     0..999) and a hidden truth stream (disjoint counters 1000..1999).
     Demonstrate: recovering the shared Philox4x32 key from ONE observable block at counter 7
     predicts 100% of hidden draws at disjoint counter 1000!
  3. Multi-target key-search arithmetic: across M observable keyed 64-bit Philox4x32 streams,
     expected brute-force work to recover at least one key drops from 2^64 to 2^64 / M
     (e.g., 2^44 at M = 2^20 streams), and Philox carries NO cryptographic PRF lower bound.
  4. PROPOSED FIX verification: domain-separated keyed PRF derives distinct keys for observable vs
     hidden streams so NO hidden draw shares a Philox key (at any counter) with any observable stream.
"""
import hashlib
import numpy as np

M0, M1 = np.uint64(0xD2511F53), np.uint64(0xCD9E8D57)
W0, W1 = np.uint64(0x9E3779B9), np.uint64(0xBB67AE85)
MASK32 = np.uint64(0xFFFFFFFF)


def philox4x32_10(ctr4, keys_nx2):
    c = [np.full(keys_nx2.shape[0], int(v), dtype=np.uint64) for v in ctr4]
    k0 = keys_nx2[:, 0].astype(np.uint64)
    k1 = keys_nx2[:, 1].astype(np.uint64)
    for _ in range(10):
        p0 = M0 * c[0]
        p1 = M1 * c[2]
        hi0, lo0 = p0 >> np.uint64(32), p0 & MASK32
        hi1, lo1 = p1 >> np.uint64(32), p1 & MASK32
        c = [hi1 ^ c[1] ^ k0, lo1, hi0 ^ c[3] ^ k1, lo0]
        k0 = (k0 + W0) & MASK32
        k1 = (k1 + W1) & MASK32
    return np.stack(c, axis=1)


print("== 1. Independent Philox4x32-10 KAT verification")
kat_zero = philox4x32_10([0, 0, 0, 0], np.array([[0, 0]], dtype=np.uint64))[0]
kat_ff = philox4x32_10([0xFFFFFFFF] * 4, np.array([[0xFFFFFFFF, 0xFFFFFFFF]], dtype=np.uint64))[0]
exp_zero = [0x6627E8D5, 0xE169C58D, 0xBC57AC4C, 0x9B00DBD8]
exp_ff = [0x408F276D, 0x41C83B0E, 0xA20BC7C6, 0x6D5451FD]
print("   KAT(0, 0):  ", " ".join(f"{int(x):08x}" for x in kat_zero), "match =", list(map(int, kat_zero)) == exp_zero)
print("   KAT(ff, ff):", " ".join(f"{int(x):08x}" for x in kat_ff), "match =", list(map(int, kat_ff)) == exp_ff)
assert list(map(int, kat_zero)) == exp_zero and list(map(int, kat_ff)) == exp_ff

print("\n== 2. DEFECT A: Disjoint counter ranges sharing ONE Philox key (permitted by literal AM-44!)")
rng = np.random.default_rng(20261208)
# Toy 16-bit reduced keyspace (full 64-bit has same structural failure against budgeted adversary)
secret_word = int(rng.integers(0, 65536))
shared_key = np.array([[secret_word, 0xCAFEBABE]], dtype=np.uint64)
obs_ctr = [7, 0, 0, 0]       # observable range: 0..999
hid_ctr = [1000, 0, 0, 0]    # DISJOINT hidden range: 1000..1999!
obs_block = philox4x32_10(obs_ctr, shared_key)[0]
true_hidden = philox4x32_10(hid_ctr, shared_key)[0]

# Adversary sees ONLY obs_block at obs_ctr, recovers key, predicts DISJOINT hid_ctr!
cands = np.stack([np.arange(65536, dtype=np.uint64), np.full(65536, 0xCAFEBABE, dtype=np.uint64)], axis=1)
matches = np.nonzero(np.all(philox4x32_10(obs_ctr, cands) == obs_block, axis=1))[0]
recovered_key = cands[matches[0]:matches[0] + 1]
pred_hidden = philox4x32_10(hid_ctr, recovered_key)[0]
disjoint_match = bool(np.all(pred_hidden == true_hidden))
print(f"   Observable counter {obs_ctr} vs DISJOINT hidden counter {hid_ctr} sharing one Philox key:")
print(f"     AM-44 literal ('key and counter range') permits disjoint ranges -> key recovered = {int(recovered_key[0,0])} == {secret_word}")
print(f"     Predicted hidden block at disjoint counter 1000 matches truth: {disjoint_match} (100% compromise!)")
assert disjoint_match

print("\n== 3. Multi-target key-search degradation across M observable 64-bit Philox4x32 keys")
for log2_m in (0, 10, 20, 24):
    eff_bits = 64 - log2_m
    days_10k_cores = (2 ** eff_bits) / (1e9 * 10_000) / 86400.0
    print(f"   M = 2^{log2_m:<2d} observable streams: expected work to break >=1 key = 2^{eff_bits} "
          f"({days_10k_cores:9.3f} days @ 1e13 keys/s)")

print("\n== 4. PROPOSED FIX: Separate PRF-derived keys per domain (zero shared Philox keys across obs & hidden)")
master = bytes(rng.integers(0, 256, 32, dtype=np.uint8))


def prf_philox_key(domain, event_id):
    digest = hashlib.blake2b(f"{domain}\x00{event_id}".encode(), key=master, digest_size=8).digest()
    k0 = int.from_bytes(digest[:4], "little")
    k1 = int.from_bytes(digest[4:8], "little")
    return np.array([[k0, k1]], dtype=np.uint64)


k_obs = prf_philox_key("fpline.gym.obs.v1", "win:001:ev:007")
k_hid = prf_philox_key("fpline.gym.truth.v1", "win:001:ev:007")
out_obs = philox4x32_10(obs_ctr, k_obs)[0]
out_hid = philox4x32_10(obs_ctr, k_hid)[0]
out_hid_from_obs_key = philox4x32_10(hid_ctr, k_obs)[0]
out_hid_true = philox4x32_10(hid_ctr, k_hid)[0]
print(f"   Separate domain PRF keys: k_obs != k_hid ({bool(np.any(k_obs != k_hid))}); "
      f"even knowing k_obs completely, predicting hidden counter 1000 fails: match = {bool(np.all(out_hid_from_obs_key == out_hid_true))}")
assert np.any(k_obs != k_hid) and not np.all(out_hid_from_obs_key == out_hid_true)
print("AUDIT AM-44 COMPLETE: DEFECT CONFIRMED AND FIX VERIFIED")
