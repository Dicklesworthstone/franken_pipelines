"""Independent BD-072 arithmetic controls; no candidate import or audit claim.

Fraction determines posterior odds and one EM update exactly. Decimal supplies
90-digit logarithms for the frozen assertions in tests/matching.rs. Inputs here
are source decimal rationals; Rust's explicit binary64 parameter handoff incurs
its own tiny representation difference, covered by the numerical test bounds.
"""
from decimal import Decimal, localcontext
from fractions import Fraction as Q


def decimal(value):
    return Decimal(value.numerator) / Decimal(value.denominator)


def posterior(prior, parameters, comparisons):
    odds = prior / (1 - prior)
    for (m, u), comparison in zip(parameters, comparisons, strict=True):
        if comparison is None:
            continue
        odds *= m / u if comparison else (1 - m) / (1 - u)
    return odds / (1 + odds)


def main():
    with localcontext() as context:
        context.prec = 90
        prior = Q(1, 10)
        fields = [(Q(9, 10), Q(1, 10)), (Q(8, 10), Q(2, 10))]
        actual = posterior(prior, fields, [True, False])
        assert actual == Q(1, 5)
        print("posterior =", actual, "weight =", decimal(Q(9, 4)).ln())
        print("prior log odds =", decimal(Q(1, 9)).ln())
        print("posterior log odds =", decimal(Q(1, 4)).ln())

        agree = posterior(Q(1, 2), fields[:1], [True])
        disagree = posterior(Q(1, 2), fields[:1], [False])
        total_match = 40 * agree + 60 * disagree
        fitted_prior = total_match / 100
        fitted_m = 40 * agree / total_match
        fitted_u = 40 * (1 - agree) / (100 - total_match)
        assert (fitted_prior, fitted_m, fitted_u) == (Q(21, 50), Q(6, 7), Q(2, 29))
        print("one EM update =", fitted_prior, fitted_m, fitted_u)
        likelihood = 40 * decimal(Q(2, 5)).ln() + 60 * decimal(Q(3, 5)).ln()
        print("converged mixture log likelihood =", likelihood)
        assert abs(likelihood - Decimal("-67.30116670092565")) < Decimal("2e-14")
        missing = posterior(Q(1, 2), fields[:1], [None])
        assert missing == Q(1, 2)
        assert agree / (agree + disagree) == Q(9, 10)
        assert (1 - agree) / (2 - agree - disagree) == Q(1, 10)
        print("missing observations contribute to neither feature denominator")
        extreme = [(Q(9, 10), Q(1, 10**20))]
        p_a = posterior(Q(1, 2), extreme, [True])
        p_d = posterior(Q(1, 2), extreme, [False])
        tail_u = (1 - p_a) / (2 - p_a - p_d)
        assert tail_u > 0
        assert abs(decimal(tail_u) - Decimal(11) / Decimal(9) / Decimal(10**20)) < Decimal("1e-38")
        print("EM retained nonmatch tail u =", decimal(tail_u))


if __name__ == "__main__":
    main()
