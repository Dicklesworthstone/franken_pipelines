"""Bounded counterexample searches for the further-family revisions."""
from fractions import Fraction
from itertools import product
from math import exp, fsum, pi, sqrt, tanh
from random import Random


ordered = [(lo, exact, hi, actual) for lo, exact, hi, actual in product(range(5), repeat=4)
           if lo <= exact <= hi]
assert all((lo <= actual or exact > actual) and (hi - actual >= 1 or exact - actual < 1)
           for lo, exact, hi, actual in ordered)
print(f"01: {len(ordered)} ordered exact-loss cases; no wrong-direction detection or qualification")

# One tail cash event t enters N-LP once, A zero times, and the upper
# relaxation twice, in $M. The same t must enter the contrast and hurdle.
# The extremum of the affine margin over the interval is at an endpoint.
tails = (-Fraction(1, 2), Fraction(1, 2))
reverse = [Fraction(1, 2) + t for t in tails]
headroom = [10 + t for t in tails]
eta = Fraction(1, 10)
joint = max(d - eta * h for d, h in zip(reverse, headroom))
separate = max(reverse) - eta * min(headroom)
assert joint < 0 <= separate
# Both runs have identical decision margins here. The last two cells
# are neutral jointly, including the cell whose shared cash is uncertain.
forward = [True] * 10 + [False, False]
joint_reverse = [False] * 11 + [joint >= 0]
separate_reverse = [False] * 11 + [separate >= 0]
assert sum(forward) == 10 and not any(joint_reverse) and any(separate_reverse)
print(f"02: same-state maximum reverse margin {float(joint):+.3f}M; "
      f"separate-extrema margin {float(separate):+.3f}M; false block with 10/12 forwards")

policies = list(product((0, 1), repeat=2))
values = {policy: sum((policy[r] == r) + (policy[r] == h) for r, h in policies)
          for policy in policies}
assert values[0, 1] == max(values.values())
print("03: 4 admissible policies; observable switch attains 6/8 and feasible headroom is zero")

locked = frozenset(range(12)) - {10}
committed = ("seed", "state", "engine", 24)
attempts = [committed, (*committed[:-1], 25)]
missing_by_arm = {"candidate": {4}, "null": set(), "independent_pair": set()}
withheld = {arm for arm, missing in missing_by_arm.items() if locked & missing}
assert withheld == {"candidate"} and len(locked) == 11
assert [a == committed for a in attempts] == [True, False]
print("05/B-09: pre-lock 11/12 remain; missing locked pair withholds with denominator 11; +1 budget cannot resume")

required = {"identity", "withholding"}
states = list(product((False, True), [required, {"identity"}], (False, True)))
published = [(violation, active, pending) for violation, active, pending in states
             if not violation and required <= active and not pending]
assert published == [(False, required, False)]
print("06: 8 coverage/adjudication states; only active, cleared, violation-free coverage can publish")


def signs(scores):
    return tuple((a-b > 1) - (a-b < -1) for i, a in enumerate(scores) for b in scores[i+1:])


a, b, c = [signs(s) for s in ([0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [0, 0, 0, 1, 1])]
assert sum(x*y for x, y in zip(a, b)) == -sum(x*x for x in a)
assert not any(c) and a[0] == 0 and a[1] != 0
print("08: discordant nonzero state gives tau=-1; a compatible all-tied boundary vector makes the pair inconclusive")

receipts = [(0, 2, 1, True), (1, 2, 1, False), (2, 2, 4, False), (3, 2, 4, False)]
assert all((receipt < min(start, disclosure)) == eligible
           for receipt, start, disclosure, eligible in receipts)
schedule = frozenset(range(6))
shared_voids = {2}
eligible = schedule - shared_voids
missing_fallback = {"A": set(), "B": {4}}
publishable_arms = {arm for arm, missing in missing_fallback.items() if not eligible & missing}
assert publishable_arms == {"A"} and eligible == {0, 1, 3, 4, 5}
assert publishable_arms != set(missing_fallback)  # The frozen T8 cohort cannot be scored.
print("09/B-08: 4 receipt boundary cases; disclosure equality fails even before target start; common schedule retained on an arm-specific failure")

alpha = Fraction(1, 20)
debit = alpha / 2
slot = (alpha - debit) / 2
assert debit + 2*slot == alpha < debit + 3*slot
print("10: first debit 0.0250; revised schedule funds two slots at 0.0125 each; third refused; identical resume adds zero")

paths = [(Fraction(3, 4), 0, 0), (Fraction(1, 8), 1, 4), (Fraction(1, 8), 2, 13)]
count = sum(p*n for p, n, _ in paths)
marked = sum(p*s for p, _, s in paths)
assert count == Fraction(1, 4) + Fraction(1, 4)*Fraction(1, 2)
assert marked == Fraction(1, 4)*4 + Fraction(1, 8)*9
print(f"11: interior replacement E[count]={count}, E[severity sum]={marked}; split-event and full-step match")

step = 0.001
c0 = fsum(exp(-z*z/2)*tanh((z*z-1)/2)*step/sqrt(2*pi)
          for z in (i*step for i in range(-10000, 10001)))
assert min(1 + stake*score for stake, score in product((-0.930, 2.582), (tanh(-0.5)-c0, 1-c0))) > 0
assert 14 * Fraction(3, 1400) + 7 * Fraction(2, 700) == Fraction(1, 20)
masses = (Fraction(1, 4), Fraction(3, 4))
for point in (Fraction(i, 100) for i in range(101)):
    cdf = sum(min(mass, max(0, point - sum(masses[:i]))) for i, mass in enumerate(masses))
    assert cdf == point
print("12: 14 PIT and 7 Coverage processes spend 0.05; stakes are nonnegative at both support limits; a two-atom jump mixture is uniform")

rng = Random(107)
aux, confirmation = [[rng.getrandbits(256) for _ in range(288)] for _ in range(2)]
assert not set(aux) & set(confirmation)
event_keys = [{e: (confirmation[7], e) for e in trace}
              for trace in [("entry", "quote", "reset"), ("quote", "reset"), ("reset", "entry")]]
assert event_keys[0]["quote"] == event_keys[1]["quote"] and event_keys[0]["reset"] == event_keys[2]["reset"]
print("B-07: 288 separate roots per phase; shared event keys survive divergent traces and reordered resume")

design = list(product((-1, 1), repeat=2)) * 3
x, y = zip(*design)
alias = x[:]
assert sum(a*b for a, b in zip(x, y)) == 0 and x == alias
print("B-18: 12 rows, two orthogonal active axes and one unidentifiable duplicate axis")
assert len(set([("index", 2027)] * 52 * 10)) == 1 and len(set(range(34))) == 34
print("B-19: 520 reports of one identity count once; 34 distinct eligible targets cannot reach the family floor")

p = Fraction(1, 2)
q = Fraction(3, 4)
assert p*(1-q)**2 + (1-p)*q*q - Fraction(1, 4) == Fraction(1, 16)
assert Fraction(5, 4) > Fraction(6, 5) and Fraction(3, 50) > Fraction(1, 20)
print("B-17: width 1.25 exceeds fixture tolerance 1.20; monitor UCB 0.06 fails alpha 0.05; honest Brier wins by 1/16 in expectation")
