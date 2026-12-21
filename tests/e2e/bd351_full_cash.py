"""BD-351 finite cash reference. Input is an explicit synthetic task card.

This module has no access to the answers, any candidate or an actor. Annual
flows are in dollars. Only the recording and assessment clocks use dates.
"""
from calendar import monthrange
from dataclasses import dataclass
from datetime import date, timedelta
from fractions import Fraction as F


class Withhold(ValueError):
    """A failed control is evidence against using this comparison."""

    def __init__(self, control):
        self.control = control
        super().__init__(control)


def require(condition, control):
    if not condition:
        raise Withhold(control)


def months(d, n):
    year, m = divmod(d.year * 12 + d.month - 1 + n, 12)
    return date(year, m + 1, min(d.day, monthrange(year, m + 1)[1]))


def clock_dates(c):
    assessed = date.fromisoformat(c["assessment"])
    known, vintage = c["known_duty"], c["vintage"]
    first = months(date.fromisoformat(vintage["open"]), vintage["initial_months"])
    return dict(assessment=c["assessment"], information_due=str(assessed + timedelta(days=c["window_days"])),
                inspection_due=known["due"], inspection_done=known["fulfilled"],
                reassessment_due=c["reassessment_due"], vintage_cut=str(first),
                vintage_final=str(months(first, vintage["correction_months"])), refund_due=c["refund"]["due"])


def discovery(c, record, elapsed):
    """Replay what is recorded by elapsed day. Latent damage never supplies evidence."""
    seen = {k: d for k, d in record.items() if k != "expected" and d <= elapsed}
    deadline = c["window_days"]
    actual = seen.get("determination")
    if actual is not None:
        require(all(k in seen and seen[k] <= actual for k in c["evidence_required"]), "recorded_evidence")
    notice = "notice" in seen and "expected" in record and seen["notice"] <= deadline < record["expected"]
    exception = notice and "demonstration" in seen and seen["demonstration"] <= deadline
    if actual is not None and actual <= deadline:
        disposition = "met"
    elif elapsed < deadline:
        disposition = "open"
    else:
        disposition = "exception" if exception else "missed"
    if actual is None:
        return [disposition, "indeterminate", "not_started"]
    if actual > deadline:
        require(notice and actual <= record["expected"], "recorded_evidence")
    at = date.fromisoformat(c["assessment"]) + timedelta(days=actual)
    return [disposition, str(at), str(at + timedelta(days=c["response_days"]))]


def coverage(card, dates, trace, *, feasible=True, qualified=True):
    """A common future cost can cancel in the contrast. Its duty still survives."""
    c, cal = card["clocks"], card["calendar"]
    require(feasible and trace[1] != "indeterminate", "continuing_feasibility")
    require(qualified, "qualified_residual")
    bound = F(card["comparison"]["tail_bound"])
    require(0 <= bound <= F(card["comparison"]["material_above"]), "dollar_bound")
    require(dates == clock_dates(c) and dates["inspection_done"] <= dates["inspection_due"], "duty_continuity")
    start = date.fromisoformat(cal["origin"])
    u = months(start, 12 * (cal["T"] + cal["K"]))
    refund = c["refund"]
    end = months(date.fromisoformat(refund["filed"]), 12 * refund["minimum_years"])
    require(u >= end and u.isoformat() >= max(dates["vintage_final"], dates["information_due"],
            trace[2], dates["refund_due"], dates["inspection_due"]), "clock_coverage")
    require(not c["reassessment_is_lever"] or cal["K"] >= 8, "clock_coverage")
    return u


@dataclass(frozen=True)
class Cash:
    key: str
    year: int
    amount: F


def partition(stream, t, u, horizon):
    """Keep one mutually exclusive payment population, including zero-net years."""
    require(0 <= t < u <= horizon, "clock_coverage")
    steps = [F(0)] * horizon
    seen = set()
    for flow in stream:
        require(flow.key not in seen and 1 <= flow.year <= horizon, "disjoint_cash")
        seen.add(flow.key)
        steps[flow.year - 1] += flow.amount
    return steps[:t], steps[t:u], steps[u:]


def present(series, rate):
    """Fold backwards so an end-of-year amount is discounted once per elapsed year."""
    acc = F(0)
    for amount in reversed(series):
        acc = (acc + amount) / (1 + F(rate))
    return acc


def valued(parts, rate):
    prior, later, tail = parts
    d = 1 / (1 + F(rate))
    terms = [present(prior, rate), present(later, rate) * d**len(prior),
             present(tail, rate) * d**(len(prior) + len(later))]
    require(sum(terms) == present(prior + later + tail, rate), "disjoint_cash")
    return terms


def position(event, arm, start):
    require(start == event["position"], "paired_position")
    require(arm in start["eligible"] and event[arm]["receipts"] + start["opening_dth"]
            == start["delivered_dth"] + event[arm]["fuel"] + start["closing_dth"], "continuing_feasibility")


def reconcile_refund(refund, cal, stream):
    """Check the booked payment against the original balance and anniversary.

    A posting shifted across U cannot be justified by changing its bucket.
    """
    original = date.fromisoformat(refund["due"])
    start = date.fromisoformat(cal["origin"])
    postings = [x for x in stream if x.key == refund["id"]]
    require(len(postings) == 1, "settlement_partition")
    posting = postings[0]
    require(months(start, 12 * posting.year) == original and
            posting.amount == -refund["principal"] - refund["interest"], "settlement_partition")


def maintenance(policy, disclosed):
    bid = policy["quote"]
    if policy["rule"] == "fixed_quote":
        return bid
    require(policy["rule"] == "minimum_disclosed_quote", "successor_stability")
    return min(disclosed, bid)


def cash_path(card, cut, policy, shock, arm):
    """Each hypothetical starts at the same approved position. At T its equipment,
    unsettled shipper balance and capital commitment are specific to this arm.
    """
    event, cal = card["event"], card["calendar"]
    t, k = cal["T"], cal["K"]
    p, order = event["position"], event[arm]
    position(event, arm, p)
    rule = "fixed_delivery" if cut["as_of"] < event["effective"] else "full_true_up"
    require(cut["rule"] == rule, "registration_pin")
    series = [Cash(f"base-{yr}", yr, v) for yr, v in enumerate(p["common_cash"], 1)]
    saved = event["retain"]["fuel"] - order["fuel"]
    price = F(p["price"])
    series.append(Cash("purchase_offset", t, price * saved))
    series.append(Cash("incremental_expense", t, -order["operating"]))
    due = F(0)
    if rule == "full_true_up":
        due = price * (p["opening_shipper_credit_dth"] + event["provisional_recovery_dth"] - order["fuel"])
        year = event["settlement_year"]
        series.extend([Cash("principal", year, -due),
                       Cash("interest", year, -due * F(event["interest_rate"]))])
    if arm == "upgrade":
        year = event["commitment_year"]
        series.extend([Cash("committed", year, -order["commitment"]),
                       Cash("maintenance", year, -maintenance(policy, shock["spot_quote"])),
                       Cash("salvage", event["terminal_year"], shock["salvage"])])
    refund = card["clocks"]["refund"]
    due_year = date.fromisoformat(refund["due"]).year - date.fromisoformat(cal["origin"]).year
    series.append(Cash(refund["id"], due_year, -(refund["principal"] + refund["interest"])))
    reconcile_refund(refund, cal, series)
    series.append(Cash("demand", event["terminal_year"], shock["demand_receipt"]))
    return partition(series, t, t + k, event["terminal_year"]), due


def orientation(low, high):
    return 1 if low > 0 else -1 if high < 0 else 0


def stable(signs, policies):
    require(set(signs) == set(policies) and len(signs) == 2, "successor_stability")
    for cuts in signs.values():
        require(len(cuts) == 2 and all(len(set(s)) == 1 and 0 not in s for s in cuts), "uniform_sign")
        require(cuts[0][0] == -cuts[1][0], "successor_stability")
    require(len({s[0][0] for s in signs.values()}) == 1, "successor_stability")


def paired(card, cut, policy, rate, order=None):
    event, spec = card["event"], card["comparison"]
    clocks = card["clocks"]
    trace = discovery(clocks, clocks["traces"]["adequate"], clocks["window_days"])
    coverage(card, clock_dates(clocks), trace)
    left, right = order or spec["orientation"]
    require(left != right and {left, right} == set(event["position"]["eligible"]), "paired_position")
    paths = event["paired_law"]
    require(len({p["shock"] for p in paths}) == len(paths) and all(F(p["mass"]) > 0 for p in paths)
            and sum(F(p["mass"]) for p in paths) == 1, "paired_position")
    terms = [F(0)] * 3
    outcomes, arms, ledger = [], {}, {}
    for shock in paths:
        totals = []
        for arm in (left, right):
            stream, credit = cash_path(card, cut, policy, shock, arm)
            ledger[arm] = str(credit)
            legs = valued(stream, rate)
            totals.append(legs)
            arms[arm] = arms.get(arm, F(0)) + sum(legs) * F(shock["mass"])
        contrast = [a - b for a, b in zip(*totals, strict=True)]
        outcomes.append(sum(contrast))
        for i, delta in enumerate(contrast):
            terms[i] += delta * F(shock["mass"])
    value = sum(terms)
    require(value == arms[left] - arms[right], "paired_position")
    bound = F(spec["tail_bound"])
    low, high = min(outcomes) - bound, max(outcomes) + bound
    share = abs(terms[-1]) / max(abs(value), F(spec["denominator_floor"]))
    return dict(arms={k: str(v) for k, v in arms.items()}, through_t=str(terms[0]), continuation=str(terms[1]),
                residual=str(terms[2]), delta=str(value), support=[str(low), str(high)],
                sign=orientation(low, high), tail_bound=str(bound), share=str(share), open_credit=ledger,
                lengthen_next=share > F(spec["extend_above"]))


def renewal(market, arm):
    """Forward probability mass on available capacity, never on occupied capacity."""
    contract, next_bid = market[arm], market["renewal"]
    n = market["horizon"]
    daily = [F(contract["daily"]) if i < contract["term"] else F(0) for i in range(n)]
    starts = [F(0)] * (n + next_bid["term"] + 1)
    starts[contract["term"]] = F(1)
    for t in range(contract["term"], n):
        signed = starts[t] * F(next_bid["probability"])
        starts[t + 1] += starts[t] - signed
        free = t + next_bid["term"]
        starts[free] += signed
        for i in range(t, min(n, free)):
            daily[i] += signed * F(next_bid["daily"])
    require(sum(starts[n:]) == 1, "disjoint_cash")
    return [amount * market["days"] * market["capacity"] * F(next_bid["collection"]) for amount in daily]


def conditional(item):
    # The residual must come from the path whose interim cash is being valued.
    paths = item["paths"]
    require(sum(F(path["mass"]) for path in paths) == 1, "paired_position")
    pairs = [[path["cash"] + F(item["factor"]) * path[arm] for arm in ("A", "B")] for path in paths]
    a, b = [sum(F(path["mass"]) * pair[i] for path, pair in zip(paths, pairs, strict=True)) for i in (0, 1)]
    return dict(A=str(a), B=str(b), support=[str(x-y) for x, y in pairs], delta=str(a-b))


def build(item, arm):
    plan = item[arm]
    allowed = plan["qualified"] + (0 if item["disallow_discretionary"] else plan["discretionary"])
    flows = [Cash("advance", item["commit_at"], plan["advance"]),
             Cash("capital", item["pay_at"], -plan["committed"]),
             Cash("recovery", item["receipt_at"], allowed)]
    return partition(flows, 1, 3, item["receipt_at"])


def latent(item, arm):
    # Integrate the two fully settled paths. Never turn the hidden shock into a duty.
    n = item["event_year"]
    protected = arm == "prevent"
    amount = item["prevention_cost"] if protected else 0
    paths = []
    for occurs in (True, False):
        paths.append([Cash("prevention", 1, -amount),
                      Cash("event", n, -item["loss"] if occurs and not protected else 0)])
    p = F(item["mass"])
    return partition([Cash(a.key, a.year, p*a.amount + (1-p)*b.amount)
                      for a, b in zip(*paths, strict=True)], 1, 3, n)


def reset(item, case, arm):
    """Compute both presentations on a single decision and state trajectory."""
    net, gross, changes = [], [], []
    triggered = None
    for year in range(1, item["years"] + 1):
        allowed = year >= case["effective"]
        if case["response"] and allowed and triggered is None and arm == "offer":
            triggered = year
        response = 0
        if triggered == year:
            response -= item["trigger_cost"]
        elif triggered is not None and triggered + 1 == year:
            response += item["trigger_receipt"]
        charge = item["gross"][arm]
        changes.append(item["reduction"][arm] if allowed else 0)
        gross.append(charge + response)
        if allowed:
            charge -= item["reduction"][arm]
        net.append(charge + response)
    matched = [a-b for a, b in zip(gross, changes, strict=True)]
    require(net == matched, "disjoint_cash")
    return net, triggered


def tasks(item, policy):
    flows = []
    for i, (cost, growth) in enumerate(zip(item["early"], item["growth_per_year"], strict=True)):
        start = i + item["first_year"]
        year = item[policy][i] if policy != "early" else start
        require(start <= year <= item["deadline"], "continuing_feasibility")
        flows.append(Cash(str(i), year, -cost - (year - start) * growth))
    return partition(flows, item["T"], item["T"] + item["K"], item["deadline"])
