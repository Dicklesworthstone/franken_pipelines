"""Independent exact and Monte Carlo checks for the Round 1 statistics re-audit."""

import numpy as np


def headroom_and_conduct():
    # Same optimum and same candidate-comparator difference, different origins.
    optimum, comparator, candidate, eta = 10.0, 9.0, 9.2, 0.05
    hurdle_at_floor = eta * optimum
    hurdle_at_comparator = eta * (optimum - comparator)
    gain = candidate - comparator
    print(
        f"01 gain={gain:.2f}; comparator hurdle={hurdle_at_comparator:.2f}; "
        f"floor hurdle={hurdle_at_floor:.2f}; floor-origin vote flips"
    )

    # The repeated run shares the latent conduct flags perfectly.
    pair_flags_survival = 0.99**288
    independent_flags_survival = 0.99**576
    false_positive_upper = -np.expm1(np.log(0.05) / 100_000)
    print(
        f"02 honest survival shared={pair_flags_survival:.4%}, "
        f"IID={independent_flags_survival:.4%}; "
        f"0/100000 one-sided 95% upper={false_positive_upper:.8f}"
    )


def delayed_cash_and_strata():
    cash_difference = np.array([1.0, 0, 0, 0, 0, 0, -12.0])
    discounted = cash_difference / 1.07 ** np.arange(1, 8)
    print(
        f"03 delta U=3 {discounted[:3].sum():+.4f}, "
        f"U=5 {discounted[:5].sum():+.4f}, "
        f"U=7 {discounted.sum():+.4f}; short-cutoff sensitivity=0%"
    )

    # Declare a common external stratum; the independent rare loss remains
    # inside both strata. Tiny bounded noise avoids zero sample variances.
    rng = np.random.default_rng(2105)
    n_campaigns = 20_000
    weights = np.array([0.92, 0.08])
    stratum_sizes = [20, 4]
    means = []
    variances = []
    for size in stratum_sizes:
        bad = rng.random((n_campaigns, size)) < 0.08
        gains = np.where(bad, -11.5, 1.0) + rng.uniform(
            -0.15, 0.15, size=bad.shape
        )
        means.append(gains.mean(axis=1))
        variances.append(gains.var(axis=1, ddof=1) / size)

    estimate = weights @ np.array(means)
    se = np.sqrt(weights**2 @ np.array(variances))
    false_vote = (estimate - 2.8073 * se >= 0.25).mean()
    print(f"05 unrelated external strata, mean=0 and hurdle=0.25: FP={false_vote:.2%}")


def discrete_hazard_and_intervals():
    weekly_intensity = 0.5
    event_probability = -np.expm1(-weekly_intensity)
    print(
        f"10 one discrete step: E[count]={event_probability:.6f}; "
        f"left-at-risk intensity integral={weekly_intensity:.6f}; "
        f"probability compensator={event_probability:.6f}"
    )

    # Along this valid joint region, h >= x and x is equal to h / 2.
    h = np.array([1.0, 2.0])
    x = h / 2
    rectangular_endpoints = (x.min() / h.max(), min(1, x.max() / h.min()))
    print(
        f"11 coupled set x=h/2: exact G=[{(x / h).min():.2f}, "
        f"{(x / h).max():.2f}]; marginal-box G="
        f"[{rectangular_endpoints[0]:.2f}, {rectangular_endpoints[1]:.2f}]"
    )

    # When the control removes all main-sample noise, t_23 on an estimated
    # auxiliary mean need not have level 0.005.
    control = np.array([-1.0, 1.0] * 12)
    d = control.copy()
    for auxiliary_mean in (-0.1, 0.1):
        estimate = np.mean(d - (control - auxiliary_mean))
        print(f"12 fixed auxiliary error {auxiliary_mean:+.2f}: adjusted mean={estimate:+.2f}")


def paired_channels_and_cash():
    # Upper bound on a positive discordance rate after zero discordances.
    zero_of_30_upper = 1.0 - 0.05 ** (1.0 / 30)
    print(f"13 zero discordances in 30: one-sided 95% upper={zero_of_30_upper:.2%}")

    discount = 1.07 ** np.arange(1, 4)
    net = np.array([105.0, 76.0, 96.0])
    reset_debit = np.array([0.0, 27.0, 27.0])
    gross_on_net_trajectory = net + reset_debit
    rerun_gross = np.array([105.0, 105.0, 105.0])
    print(
        f"14 net={np.sum(net / discount):.2f}; matched gross-debit="
        f"{np.sum((gross_on_net_trajectory - reset_debit) / discount):.2f}; "
        f"reset-suppressed replay-debit={np.sum((rerun_gross - reset_debit) / discount):.2f}"
    )


def sequential_merging_and_missingness():
    # Each stream sees only one draw of a mean-one e-value at its own update.
    # The draw for the later stream is dependent on the earlier stream.
    alpha = 0.05
    threshold = 1 / alpha
    probabilities = np.array(
        [1 / (2 * threshold - 1), 1 / (2 * threshold), 0.0]
    )
    probabilities[-1] = 1.0 - probabilities.sum()
    first = np.array([2 * threshold - 1, 0.0, 0.0])
    second = np.array([0.0, 2 * threshold, 0.0])
    time_one = (first + 1) / 2
    time_two = (first + second) / 2
    ever_alarm = np.maximum(time_one, time_two) >= threshold
    print(
        f"15 stream expectations={probabilities @ first:.1f},{probabilities @ second:.1f}; "
        f"fixed-time alarm={probabilities @ (time_two >= threshold):.4%}; "
        f"ever alarm={probabilities @ ever_alarm:.4%} (alpha={alpha:.2%})"
    )

    baseline = np.ones(100)
    loss = np.array([0.7] * 95 + [10.0] * 5)
    imputed = np.where(loss <= 1, loss, baseline)
    print(
        f"16 coverage=95%; full skill={1 - loss.mean():+.3f}; "
        f"baseline-imputed skill={1 - imputed.mean():+.3f}"
    )


def board_and_station_error():
    print(
        f"18 20 independent null epochs at 5% each: lifetime FWER={1-0.95**20:.2%}"
    )
    station_count = 7
    sign_sizes = 2 ** station_count
    # All stations share one symmetric shock and all years share its sign.
    # On the positive half, naive independent station flips report 1/128.
    print(
        f"19 common symmetric station shock: observed p={1 / sign_sizes:.6f} "
        "on the positive half; true rejection rate=50.00%"
    )


if __name__ == "__main__":
    headroom_and_conduct()
    delayed_cash_and_strata()
    discrete_hazard_and_intervals()
    paired_channels_and_cash()
    sequential_merging_and_missingness()
    board_and_station_error()
