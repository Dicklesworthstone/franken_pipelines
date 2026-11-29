"""C-06: signed, directional cash-out. numpy only; run: python3 -I c06_cashout_signs.py

Tariff modelled: Ruby Pipeline GT&C Section 10.3 (Version 5.0.0, effective 2023-05-22), read 2026-11-28 from
https://pipeline.tallgrassenergylp.com/Content/RUBY/Archive/20240301105922_RUBY_tariff.pdf
- tiers by imbalance ratio = imbalance / receipts net of in-kind fuel, applied marginally;
- long (Transporter pays Shipper): 100, 90, 80, 70, 60 % of MIP; short (Shipper pays Transporter): 100..140 %;
- MIP = highest weekly average price where gas is owed to Transporter, lowest where gas is owed to Shipper.
Sign convention here: pay > 0 means the shipper pays the transporter.
"""
import numpy as np

EDGES = np.array([0.0, 0.05, 0.10, 0.15, 0.20, np.inf])
F_LONG = np.array([1.00, 0.90, 0.80, 0.70, 0.60])
F_SHORT = np.array([1.00, 1.10, 1.20, 1.30, 1.40])


def tier_split(q_abs, receipts_net):
    """Quantity in each tier (marginal application). Refuses a zero denominator."""
    if receipts_net <= 0:
        raise ValueError("imbalance ratio undefined: zero receipts net of fuel; the tariff must supply a rule")
    lo = EDGES[:-1] * receipts_net
    hi = EDGES[1:] * receipts_net
    return np.clip(q_abs - lo, 0.0, hi - lo)


def cash_out(imb, receipts_net, weekly):
    """imb > 0: shipper long (gas owed to shipper); imb < 0: shipper short (gas owed to transporter)."""
    weekly = np.asarray(weekly, dtype=float)
    parts = tier_split(abs(imb), receipts_net)
    if imb < 0:  # short: shipper pays transporter; index = highest weekly average
        mip = weekly.max()
        return float(np.sum(parts * F_SHORT) * mip), mip
    mip = weekly.min()  # long: transporter pays shipper; index = lowest weekly price
    return float(-np.sum(parts * F_LONG) * mip), mip


def penalty_vs_market(imb, receipts_net, weekly):
    """Shipper's payment minus the payment at 100% of the same directional index (the market benchmark)."""
    pay, mip = cash_out(imb, receipts_net, weekly)
    bench = -imb * mip  # short (imb<0): shipper pays |imb|*mip; long: receives imb*mip
    return pay - bench, pay, bench


print("== Ruby worked example: receipts net of fuel 1,000 Dth, 100 Dth owed to Transporter (ratio 10%)")
print("tier split:", tier_split(100, 1000))
for p in (2.00, 0.00, -2.00):
    pen, pay, bench = penalty_vs_market(-100, 1000, [p])
    print(f"MIP {p:+.2f}: shipper pays {pay:+.2f}; market benchmark {bench:+.2f}; penalty {pen:+.2f}")
for p in (2.00, -2.00):
    pen, pay, bench = penalty_vs_market(+250, 1000, [p])
    print(f"long 250 Dth (25%), MIP {p:+.2f}: shipper pays {pay:+.2f}; benchmark {bench:+.2f}; penalty {pen:+.2f}")

print("== Multiplicative factor ordering at a negative index (C-06 counterexample)")
idx = -2.0
print(f"0.8 x {idx} = {0.8*idx:+.2f} (> index); 1.2 x {idx} = {1.2*idx:+.2f} (< index)")

print("== Directional index selection over one month's weekly prices")
wk = [3.10, 2.40, -0.50, 1.90]
print("owed to Transporter uses", max(wk), "; owed to Shipper uses", min(wk))
pen_s, pay_s, _ = penalty_vs_market(-100, 1000, wk)
pen_l, pay_l, _ = penalty_vs_market(+100, 1000, wk)
print(f"short 100: pays {pay_s:+.2f}; long 100: pays {pay_l:+.2f} (negative = shipper paid)")

print("== Property test: the prose ordering 'long receives less, short pays more than market' over [-5, 10] $/Dth")
rng = np.random.default_rng(20261128)
n = 20000
prices = rng.uniform(-5, 10, n)
qty = rng.uniform(1, 400, n) * rng.choice([-1, 1], n)
viol = np.zeros(n, dtype=bool)
for i in range(n):
    pen, _, _ = penalty_vs_market(qty[i], 1000, [prices[i]])
    viol[i] = pen < -1e-9
in_first_tier = np.abs(qty) <= 50
neg = prices < 0
print("violations:", int(viol.sum()), "of", n)
print("violations with price >= 0:", int((viol & ~neg).sum()))
print("violations equal 'price < 0 and some quantity above the first tier':", bool(np.array_equal(viol, neg & ~in_first_tier)))

print("== Zero throughput with a nonzero imbalance")
try:
    cash_out(-10, 0, [2.0])
except ValueError as e:
    print("refused:", e)
