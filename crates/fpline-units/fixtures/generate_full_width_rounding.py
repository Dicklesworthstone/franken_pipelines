#!/usr/bin/env python3
"""Independent bounded regression oracles for BD-014's full-width rounding.
Only Python integers and fractions.Fraction compute expected answers; no
candidate Rust implementation is imported or executed. Not lane qualification.
"""
from fractions import Fraction
from pathlib import Path
import hashlib
import random

SEED = 774164
MIN = -(1 << 127)
MAX = (1 << 127) - 1
UMAX = (1 << 128) - 1
MODES = ("HalfUp", "HalfDown", "HalfEven", "HalfAwayFromZero",
         "HalfTowardZero", "Ceiling", "Floor", "TowardZero", "AwayFromZero", "Exact")
rng = random.Random(SEED)
rows = []

def rounded(value, mode):
    if value.denominator == 1:
        return value.numerator
    if mode == "Exact":
        return "precision_loss"
    lower = value.numerator // value.denominator
    upper = lower + 1
    if mode == "Floor":
        return lower
    if mode == "Ceiling":
        return upper
    if mode == "TowardZero":
        return upper if value < 0 else lower
    if mode == "AwayFromZero":
        return lower if value < 0 else upper
    halfway = Fraction(2 * lower + 1, 2)
    if value < halfway:
        return lower
    if value > halfway:
        return upper
    if mode == "HalfUp":
        return upper
    if mode == "HalfDown":
        return lower
    if mode == "HalfEven":
        return lower if lower % 2 == 0 else upper
    if mode == "HalfAwayFromZero":
        return lower if value < 0 else upper
    if mode == "HalfTowardZero":
        return upper if value < 0 else lower
    raise ValueError(mode)

def limbs(value):
    assert 0 <= value < 1 << 256
    return ",".join(str((value >> (64 * i)) & ((1 << 64) - 1)) for i in range(4))

def add(operation, a, a_scale, b, b_scale, denominator, target_scale, mode):
    assert MIN <= a <= MAX and MIN <= b <= MAX and 1 <= denominator <= UMAX
    if max(a_scale, b_scale, target_scale) > 38:
        expected, result, rem, den, negative = "invalid_scale", "-", "-", "-", "-"
    else:
        if operation == "integer":
            ratio = Fraction(b, denominator)
            raw_n = a * ratio.numerator * 10 ** target_scale
            raw_d = ratio.denominator
            negative = (a < 0) != (ratio.numerator < 0)
        else:
            raw_n = a * b
            exponent = a_scale + b_scale - target_scale
            if exponent >= 0:
                raw_d = 10 ** exponent
            else:
                raw_n *= 10 ** -exponent
                raw_d = 1
            negative = (a < 0) != (b < 0)
        value = Fraction(raw_n, raw_d)
        # Keep Exact refusal vectors unambiguous: non-integral values whose
        # integer part already exceeds i128 have two failing conditions and
        # are omitted, rather than choosing an unspecified refusal priority.
        if mode == "Exact" and value.denominator != 1:
            lower = value.numerator // value.denominator
            if not MIN <= lower <= MAX:
                return
        result = rounded(value, mode)
        if result == "precision_loss":
            expected, result, rem, den, negative = "precision_loss", "-", "-", "-", "-"
        elif not MIN <= result <= MAX:
            expected, result, rem, den, negative = "overflow", "-", "-", "-", "-"
        else:
            expected = "ok"
            _, remainder = divmod(abs(raw_n), raw_d)
            rem, den, negative = limbs(remainder), limbs(raw_d), str(int(negative))
            result = str(result)
    rows.append([f"FW-{len(rows):04d}", operation, str(a), str(a_scale), str(b),
                 str(b_scale), str(denominator), str(target_scale), mode,
                 expected, result, rem, den, negative])

# All nine FA law definitions plus Exact, for both signs and odd/even ties.
for mode in MODES:
    for numerator in (5, -5, 7, -7):
        add("integer", numerator, 0, 1, 0, 2, 0, mode)
    for amount in (MAX, -MAX, MIN, 0):
        add("integer", amount, 0, 73, 0, 100, 0, mode)
    for scale in (2, 37, 38):
        add("decimal", MAX, 38, MAX, 38, 1, scale, mode)

# Exact signed endpoints, products whose raw numerator exceeds i128,
# full u128 denominators, high decimal divisors, and high-bit residuals.
for mode in MODES:
    for amount in (MIN, MAX):
        add("integer", amount, 0, 1, 0, 1, 0, mode)
    add("integer", MAX - 1, 0, 1, 0, UMAX - 2, 1, mode)
    add("integer", -(MAX - 1), 0, 1, 0, UMAX - 2, 1, mode)
    add("decimal", MIN, 38, MAX, 38, 1, 2, mode)
    add("decimal", 1, 38, -1, 38, 1, 0, mode)
    add("decimal", 0, 38, MIN, 38, 1, 38, mode)
    add("decimal", MAX, 0, MAX, 0, 1, 0, mode)

# Ensure every supported decimal target scale appears in a fitting exact case.
for scale in range(39):
    add("decimal", 12345, 5, 100000, 5, 1, scale, "HalfEven")

# Explicit invalid-scale refusals are distinct from value overflow.
add("integer", 1, 0, 1, 0, 1, 39, "HalfEven")
add("decimal", 1, 39, 1, 0, 1, 0, "HalfEven")
add("decimal", 1, 0, 1, 39, 1, 0, "HalfEven")

def signed_sample():
    choices = (MIN, MIN + 1, -MAX, -10 ** 38, -1, 0, 1, 10 ** 38, MAX - 1, MAX)
    if rng.randrange(3) == 0:
        return rng.choice(choices)
    value = rng.getrandbits(rng.randrange(1, 128))
    return -value if rng.randrange(2) else value

while len(rows) < 400:
    mode = rng.choice(MODES)
    a, b = signed_sample(), signed_sample()
    if rng.randrange(2):
        denominator = rng.choice((1, 2, 3, 7, 11, 73, 100, 10 ** 38, UMAX, UMAX - 2,
                                  rng.getrandbits(128) or 1))
        add("integer", a, 0, b, 0, denominator, rng.randrange(39), mode)
    else:
        add("decimal", a, rng.randrange(39), b, rng.randrange(39), 1, rng.randrange(39), mode)

header = [
    "# Independent Python Fraction oracles; seed=774164; cases=400; no candidate execution.",
    "# HalfUp ties go to +infinity; HalfDown ties go to -infinity (observed FA definitions).",
    "# Witness limbs are unsigned little-endian base 2^64; negative is operand sign parity, including zero.",
    "# Exact vectors with both nonintegral and already-out-of-i128 inputs are omitted; no refusal-priority claim.",
    "# This is bounded regression evidence, not 24-hour or cross-lane qualification.",
    "case\toperation\ta\ta_scale\tb\tb_scale\tdenominator\ttarget_scale\tmode\texpected\tvalue\tremainder_le_u64\tdenominator_le_u64\tnegative",
]
payload = ("\n".join(header + ["\t".join(row) for row in rows]) + "\n").encode("ascii")
directory = Path(__file__).resolve().parent
output = directory / "full_width_rounding.tsv"
output.write_bytes(payload)
digest = hashlib.sha256(payload).hexdigest()
(directory / "full_width_rounding.sha256").write_text(digest + "  full_width_rounding.tsv\n", encoding="ascii")
counts = {result: sum(row[9] == result for row in rows) for result in ("ok", "overflow", "precision_loss", "invalid_scale")}
print(f"{output}: {len(rows)} cases, {len(payload)} bytes, sha256={digest}, counts={counts}")
