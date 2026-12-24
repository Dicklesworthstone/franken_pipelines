"""BD-1001. Independent quarter-by-quarter exposure and cash checks."""
import calendar
import copy
from datetime import date, timedelta
from fractions import Fraction
import json
from pathlib import Path

from bd_996 import CALENDAR, amount, interval
import testlog_v1 as tl

SCHEDULE = "fixtures/tariff/reghazard/accrual_bd1001.json"


def priced(schedule, cut, collections, spread):
    """Weight new money by days outstanding in each quarter, without daily accrual."""
    carried = Fraction()
    for rate in schedule["prime"]:
        year, month = rate["year"], rate["quarter"] * 3
        start = date(year, month - 2, 1)
        if cut < start:
            break
        end = min(cut, date(year, month, calendar.monthrange(year, month)[1]))
        weighted = carried * ((end - start).days + 1)
        for row in collections:
            first = max(start, date.fromisoformat(row["from"]))
            last = min(end, date.fromisoformat(row["through"]))
            if first > last:
                continue
            n = (last - first).days + 1
            days = n * ((end - first).days + 1) - n * (n - 1) // 2
            daily = spread * row["daily_dth"]
            weighted += daily * days
            carried += daily * n
        carried += weighted * Fraction(rate["annual_bps"], 3650000)
    return round(carried)


def oracle(schedule, reserve):
    cases = json.loads(Path(CALENDAR).read_bytes())["cases"]
    claims = [r["exposure"] for r in cases if r["exposure"]["kind"] == "subject_to_refund_range"]
    cut = date.fromisoformat(schedule["through"])
    start = min(date.fromisoformat(r["from"]) for r in schedule["collections"])

    def evaluate(claim, day, endpoint):
        rows = [r for r in schedule["collections"] if r["claim_id"] == claim["claim_id"]]
        spread = max(0, claim["collected_rate_cents_per_dth"] - claim[f"r_final_{endpoint}_cents_per_dth"])
        gross = priced(schedule, day, rows, spread)
        return gross, gross - spread * claim["billing_determinants_dth"]

    def breach(endpoint):
        def exceeds(day):
            return sum(evaluate(c, day, endpoint)[0] for c in claims) > reserve
        if not exceeds(cut):
            return None
        lo, hi = start, cut
        while lo < hi:
            mid = lo + timedelta(days=(hi - lo).days // 2)
            if exceeds(mid):
                hi = mid
            else:
                lo = mid + timedelta(days=1)
        return lo.isoformat()

    rows = []
    for claim in claims:
        low, high = (evaluate(claim, cut, endpoint) for endpoint in ("high", "low"))
        rows.append(dict(claim_id=claim["claim_id"], interest=interval(low[1], high[1]),
                         total=interval(low[0], high[0])))

    def bounds(field):
        return interval(*(sum(int(row[field][end]["cents"]) for row in rows) for end in ("low", "high")))

    digest = tl.blake3_hex(json.dumps(schedule, sort_keys=True, separators=(",", ":")).encode())
    return dict(schema="fpline.refund.accrued/1", input_digest=digest, through=cut.isoformat(),
                unpaid_assumed=True, payment_authorized=False, rate_source="caller_annual_bps",
                day_count="inclusive_fixed_365", compounding="calendar_quarter_end",
                rounding="half_even_cents_per_claim_at_cut", claims=rows,
                interest=bounds("interest"), total=bounds("total"),
                first_shortfall=dict(low_exposure=breach("high"), high_exposure=breach("low")))


def exercise(call, variant, partial, full):
    schedule = json.loads(Path(SCHEDULE).read_bytes())
    cash = ("--reserve-usd", "11200000.00")
    file = ("--accrual-file", SCHEDULE)
    expected = oracle(schedule, 1120000000)

    def inline(value):
        return ("--accrual", json.dumps(value, separators=(",", ":")))

    def matches(data):
        return (data["complete"] and data["principal"] == full["principal"]
                and data["cases"] == full["cases"] and data["accrual"] == expected
                and data["reserve"] == amount(1120000000)
                and data["shortfall"] == interval(0, 10142703)
                and data["headroom"] == interval(-10142703, 606422703))

    combined = call("with_interest", matches, extra=(*cash, *file))
    call("inline", lambda d: d == combined, extra=(*cash, *inline(schedule)))
    no_breach = dict(expected, first_shortfall=dict(low_exposure=None, high_exposure=None))
    call("no_reserve", lambda d: d["accrual"] == no_breach
         and all(d[k] is None for k in ("reserve", "headroom", "shortfall")), extra=file)
    call("exact_cash", lambda d: d["accrual"] == no_breach and d["shortfall"] == interval(0, 0),
         extra=(*file, "--reserve-usd", "11301427.03"))
    call("both_cross", lambda d: d["accrual"] == oracle(schedule, 500000000)
         and d["shortfall"] == interval(13577297, 630142703), extra=(*file, "--reserve-usd", "5000000"))
    single = dict(schedule, collections=schedule["collections"][:1])
    carrier = ("--cid", "C000118")
    call("one_carrier", lambda d: d["quantified"] == d["selected_cases"] == 1
         and d["accrual"]["claims"] == expected["claims"][:1]
         and d["accrual"]["total"] == expected["claims"][0]["total"],
         extra=(*carrier, *inline(single)))
    refused = (201, 3)
    call("missing_rate", extra=inline(dict(schedule, prime=schedule["prime"][::2])), refusal=refused)
    call("bad_pin", extra=inline(dict(schedule, calendar_input_digest="0"*64)), refusal=refused)
    call("scope", extra=(*carrier, *file), refusal=refused)
    call("missing_claim", extra=inline(single), refusal=refused)
    bad = copy.deepcopy(schedule)
    bad["collections"][0]["daily_dth"] -= 1
    call("bad_volume", extra=inline(bad), refusal=refused)
    call("double_count", extra=inline(dict(schedule, collections=schedule["collections"]*2)), refusal=refused)
    call("withheld", file=partial,
         extra=inline(dict(single, calendar_input_digest=tl.blake3_file(str(partial)).split(":")[1])), refusal=refused)
    late = variant("late", lambda r: r[0]["states"][-1].update(known_at="2028-07-01"))
    call("unknown_state", file=late,
         extra=inline(dict(schedule, calendar_input_digest=tl.blake3_file(str(late)).split(":")[1])), refusal=refused)
    call("wrong_selector", selector=full["cases"][0]["rate_case_id"], extra=file, refusal=refused)
    call("principal_again", lambda d: d == full, extra=("--reserve-usd", "8000000.01"))
