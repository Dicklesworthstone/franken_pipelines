#!/usr/bin/env python3
"""Independent synthetic BD-076 and BD-077 arithmetic reference.

All costs, volumes and PPI inputs below are invented exact values. They are not
the BD-060 NOPR/final workbooks, an official cohort, or a KA-RB-01 qualification.
The asymmetric-tie case is the explicit BD-076 specification example. The other
cases are transparent algebraic constructions for the public numeric kernel.

Python Fraction supplies exact cohorts, type-7 percentiles and means, including
coprime sums far larger than i128. Decimal at 100 digits supplies fifth roots by
Newton iteration, independently of the production binary64/libm path. Frozen
decimal results are checked, not rewritten, and no fixture is generated from a
candidate result. Run with: python3 -I tests/fixtures/kahn_reference.py
"""

from decimal import Decimal, localcontext
from fractions import Fraction
from math import isqrt


def median(values):
    ordered = sorted(values)
    n = len(ordered)
    return ordered[n // 2] if n % 2 else (ordered[n // 2 - 1] + ordered[n // 2]) / 2


def type7(values, probability):
    ordered = sorted(values)
    h = (len(ordered) - 1) * probability
    i, numerator = divmod(h.numerator, h.denominator)
    if numerator == 0:
        return ordered[i]
    return ordered[i] + (ordered[i + 1] - ordered[i]) * Fraction(numerator, h.denominator)


def fifth_root(value):
    if value < 0:
        raise ValueError("negative real-growth base")
    if value == 0:
        return Decimal(0)
    current = max(Decimal(1), value)
    for _ in range(1024):
        following = (4 * current + value / current**4) / 5
        if abs(following - current) < Decimal("1e-90"):
            return following
        current = following
    raise AssertionError("independent fifth-root iteration did not converge")


def as_decimal(value):
    return Decimal(value.numerator) / Decimal(value.denominator)


def calculate(rows, ppi):
    """Rows are (CID, exact fractional growth, exact base-year barrel-miles)."""
    values = [growth for _, growth, _ in rows]
    low, high = type7(values, Fraction(1, 10)), type7(values, Fraction(9, 10))
    band = [row for row in rows if low <= row[1] <= high]
    statistics = (
        median(values),
        sum(growth for _, growth, _ in band) / len(band),
        sum(growth * weight for _, growth, weight in band) / sum(weight for _, _, weight in band),
    )
    with localcontext() as context:
        context.prec = 100
        annual = tuple(fifth_root(1 + as_decimal(value)) - 1 for value in statistics)
        annual_ppi = fifth_root(as_decimal(ppi)) - 1
        differential = 100 * (sum(annual) / 3 - annual_ppi)
    return {
        "eligible": len(rows),
        "retained": tuple(cid for cid, _, _ in band),
        "low": low,
        "high": high,
        "statistics": statistics,
        "band_median": median([growth for _, growth, _ in band]),
        "annual": annual,
        "annual_ppi": annual_ppi,
        "differential_pp": differential,
    }


def primes(count):
    result = []
    candidate = 10007
    while len(result) < count:
        if all(candidate % divisor for divisor in range(2, isqrt(candidate) + 1)):
            result.append(candidate)
        candidate += 1
    return result


def coprime_rows(count):
    return [
        (f"C{index + 1:06}", Fraction(index + 1, prime), Fraction(1000 + 17 * index))
        for index, prime in enumerate(primes(count))
    ]


def check_decimal(actual, expected):
    with localcontext() as context:
        context.prec = 100
        assert abs(actual - Decimal(expected)) < Decimal("1e-80"), (actual, expected)


def check_proxy_panel(rows, count, first, last):
    result = calculate(rows, Fraction(1))
    start = (194 - count) // 2
    assert result["eligible"] == count
    assert {cid for cid, _, _ in rows} == {f"C{1000 + i:06}" for i in range(start, 194 - start)}
    assert sorted(result["retained"]) == [f"C{1000 + i:06}" for i in range(first, last + 1)]
    assert result["statistics"] == (Fraction(-69, 1000),) * 3
    check_decimal(result["differential_pp"],
                  "-1.41974523249140836199205121367180438001365937882462870310464636642570352023520599399624330637")
    return result


def check_proxy_panels():
    """Independently derive the synthetic lineage_adversarial cohort controls.

    Each pair about the center has mean growth -6.9%. Folding both outer
    boundary values onto their neighbors changes inclusive membership while
    preserving symmetry. Only the two failed count pairs come from B7.
    """
    center = Fraction(-69, 1000)
    for count, fold, first, last in [(194, False, 20, 173), (192, True, 20, 173), (192, False, 21, 172)]:
        # The smaller panels omit one company at either extreme.
        start = (194 - count) // 2
        offsets = {20: 1, 173: -1} if fold else {}
        rows = [
            (f"C{1000 + i:06}", center + Fraction(2 * (i + offsets.get(i, 0)) - 193, 10**6), Fraction(100))
            for i in range(start, 194 - start)
        ]
        result = check_proxy_panel(rows, count, first, last)
        print(f"synthetic lineage {count}/{len(result['retained'])} at {result['differential_pp']:.2f} pp")


def main():
    growth = [Fraction(value, 100) for value in (0, 0, 1, 2, 3, 4, 5, 6, 7, 8)]
    ties = calculate([(f"C{index + 1:06}", value, Fraction(1)) for index, value in enumerate(growth)], Fraction(1))
    assert ties["low"] == 0 and ties["high"] == Fraction(71, 1000)
    assert ties["statistics"] == (Fraction(7, 200), Fraction(7, 225), Fraction(7, 225))
    assert ties["band_median"] == Fraction(3, 100)
    assert ties["retained"] == tuple(f"C{index:06}" for index in range(1, 10))
    check_decimal(ties["differential_pp"],
                  "0.63988061420760625677002237536363237045325601435637027387677829630315664116916092239815800")

    weighted = calculate(
        [(f"C{index + 1:06}", value, Fraction(10 + index)) for index, value in enumerate(growth)],
        Fraction(9, 8),
    )
    assert weighted["statistics"][2] == Fraction(8, 225)
    check_decimal(weighted["differential_pp"],
                  "-1.714882412660647730945972269980433645298427121410136356837024261865903367975188863481261913531940700")

    expected = {
        195: "-8.118185024206562309197997621841332233955247563778968800648754597472536107511253020591610317079022167",
        196: "-8.117368419959727594012916184254488139702068215400559359735492978268624486358089396847629801779852733",
    }
    for count, answer in expected.items():
        result = calculate(coprime_rows(count), Fraction(149, 100))
        assert result["eligible"] == count
        assert result["retained"] == tuple(f"C{index:06}" for index in range(21, count - 19))
        # This fixture proves a narrow Rational fold is not a viable mean.
        assert result["statistics"][1].denominator.bit_length() > 128
        check_decimal(result["differential_pp"], answer)
        print(f"coprime_{count}: {len(result['retained'])} retained; {result['differential_pp']} pp")

    decline = calculate([
        (f"C{index + 1:06}", value, Fraction(index + 1))
        for index, value in enumerate(map(Fraction, ("-0.9", "-0.75", "-0.5", "0", "0.1", "0.5", "1", "3", "8", "15")))
    ], Fraction(32))
    assert decline["statistics"] == (Fraction(3, 10), Fraction(227, 160), Fraction(207, 88))
    check_decimal(decline["differential_pp"],
                  "-82.6403443874544983141748532128705082860111484500849294977784301944726928806690384897407640")
    print(f"asymmetric_ties: {ties['differential_pp']} pp")
    print(f"base_weights: {weighted['differential_pp']} pp")
    print(f"signed_decline: {decline['differential_pp']} pp")
    tiny = [(f"C{index:06}", Fraction(1, 10**20) - 1, Fraction(1)) for index in range(1, 6)]
    tiny_cost = calculate(tiny, Fraction(1))
    tiny_both = calculate(tiny, Fraction(1, 10**20))
    check_decimal(tiny_cost["differential_pp"], "-99.99")
    check_decimal(tiny_both["differential_pp"], "0")
    print("tiny_growth_factors: -99.99 pp; identical tiny PPI ratio cancels to zero")
    check_proxy_panels()
    print("10 independent synthetic references verified. No official-source qualification.")


if __name__ == "__main__":
    main()
