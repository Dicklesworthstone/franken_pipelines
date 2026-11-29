"""E-14: Philox is a reproducible-stream generator, not a secrecy primitive (P4 §30.7, §35.3, §35.5).

numpy + stdlib only; run with: python3 -I planning/review/R5-sims/P4/e14_philox_key_entropy.py

Random123 docs (https://random123.com/releases/docs/, accessed 2026-11-28): the generators "are not suitable for use
in cryptography or security"; Philox keys have half as many elements as the counter, so Philox4x32 has a 2 x 32 = 64-bit
key.  numpy's Philox is Philox4x64 with a 2 x 64 = 128-bit key.
"""
import hashlib
import time

import numpy as np

M0, M1, W0, W1 = 0xD2511F53, 0xCD9E8D57, 0x9E3779B9, 0xBB67AE85
MASK = 0xFFFFFFFF


def philox4x32_10(ctr, key):
    """Vectorised Philox4x32-10; ctr shape (4,) uint32 (broadcast), key shape (n, 2) uint64 holding 32-bit words."""
    c = [np.full(key.shape[0], x, dtype=np.uint64) for x in ctr]
    k0, k1 = key[:, 0].astype(np.uint64), key[:, 1].astype(np.uint64)
    for r in range(10):
        p0 = np.uint64(M0) * c[0]
        p1 = np.uint64(M1) * c[2]
        hi0, lo0 = p0 >> np.uint64(32), p0 & np.uint64(MASK)
        hi1, lo1 = p1 >> np.uint64(32), p1 & np.uint64(MASK)
        c = [hi1 ^ c[1] ^ k0, lo1, hi0 ^ c[3] ^ k1, lo0]
        k0 = (k0 + np.uint64(W0)) & np.uint64(MASK)
        k1 = (k1 + np.uint64(W1)) & np.uint64(MASK)
    return np.stack(c, axis=1)


# known-answer test from the Random123 kat_vectors (philox4x32 10 rounds, zero counter and key)
kat = philox4x32_10([0, 0, 0, 0], np.zeros((1, 2), dtype=np.uint64))[0]
print("Philox4x32-10 KAT (ctr 0, key 0):", " ".join(f"{int(x):08x}" for x in kat),
      "| expected 6627e8d5 e169c58d bc57ac4c 9b00dbd8")
kat2 = philox4x32_10([MASK] * 4, np.full((1, 2), MASK, dtype=np.uint64))[0]
print("Philox4x32-10 KAT (ctr ff.., key ff..):", " ".join(f"{int(x):08x}" for x in kat2),
      "| expected 408f276d 41c83b0e a20bc7c6 6d5451fd")

# key-recovery: the seal key derived from a low-entropy root (16 bits here) is recovered from one public output block
rng = np.random.default_rng(20261128)
secret = int(rng.integers(0, 2 ** 16))
true_key = np.array([[secret, 0x5EA1]], dtype=np.uint64)
observed = philox4x32_10([7, 0, 0, 0], true_key)[0]
cand = np.stack([np.arange(2 ** 16, dtype=np.uint64), np.full(2 ** 16, 0x5EA1, dtype=np.uint64)], axis=1)
t0 = time.perf_counter()
out = philox4x32_10([7, 0, 0, 0], cand)
hits = np.nonzero(np.all(out == observed, axis=1))[0]
dt = time.perf_counter() - t0
rate = 2 ** 16 / dt
print(f"16-bit key space enumerated in {dt:.3f} s ({rate:,.0f} keys/s, one numpy core); recovered {hits.tolist()}, "
      f"true {secret}")
print(f"   at this rate 2^64 keys take {2 ** 64 / rate / 3.15e7:,.0f} core-years; at 1e9 keys/s per core and 10,000 cores"
      f" {2 ** 64 / 1e13 / 86400:,.1f} days -> a 64-bit Philox4x32 key is not a 128-bit claim")

# fold collision: a 128-bit nonce XOR-folded into a 64-bit key domain retains at most 64 bits
n1 = int.from_bytes(bytes(range(16)), "big")
n2 = n1 ^ ((0xDEADBEEF << 64) | 0xDEADBEEF)  # differs in both halves by the same mask
fold = lambda n: (n >> 64) ^ (n & ((1 << 64) - 1))
print(f"fold collision: two distinct 128-bit nonces {n1:032x} / {n2:032x} fold to the same 64-bit key: "
      f"{fold(n1) == fold(n2)}")

# shared-key misuse: a hidden truth stream and an observable stream that share key and counter domain
hidden = philox4x32_10([42, 0, 0, 0], true_key)[0]
observable = philox4x32_10([42, 0, 0, 0], true_key)[0]
print(f"shared key and counter across a hidden and an observable stream: outputs identical = "
      f"{bool(np.all(hidden == observable))}")

# keyed PRF with domain separation (blake2b keyed stands in for BLAKE3 keyed/derive_key, both stdlib-free of numpy)
master = bytes(rng.integers(0, 256, 32, dtype=np.uint8))  # in production: OS CSPRNG (getrandom / os.urandom)


def derive(ctx: str, ident: str) -> bytes:
    return hashlib.blake2b(f"{ctx}\x00{ident}".encode(), key=master, digest_size=32).digest()


a = derive("fpline.gym.truth.v1", "event:1234")
b = derive("fpline.gym.obs.v1", "event:1234")
print(f"PRF with domain separation: truth and observation keys for the same event differ = {a != b}; "
      f"each is a 256-bit output, Philox seeded from it gets min(256, key width) = 128 bits (4x64) or 64 bits (4x32)")
print("numpy Philox key width:", np.random.Philox(key=np.array([1, 2], dtype=np.uint64)).state["state"]["key"].dtype,
      "x", np.random.Philox(key=np.array([1, 2], dtype=np.uint64)).state["state"]["key"].size)
