"""Pinned synthetic workpapers through the daemon and CLI. No external accounting process."""
import calendar
from collections import Counter
from decimal import Decimal, localcontext
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from fractions import Fraction
from typing import NamedTuple

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "fixtures/fa_bridge/ka_fa_03_08.json"
VECTORS = ROOT / "fixtures/fa_bridge/ka_fa_smoke_vectors.toml"
VECTORS_PIN = "blake3:44a611842721683497c018f34f1f84109bce358d6f6b0e6bd1e22444158c13cc"
PIN = "blake3:7791fe9ba5e9a07de1d33a953f780ef61549aabe406063e575a3a5bba964a505"
METRICS = {"ReturnOnRateBase": "ferc-after-tax-ending-total",
           "EarnedEquityReturn": "ferc-after-tax-ending-equity-net-of-debt"}
FINANCIAL = {
    "EBITDA": ("ferc-operating-income-plus-da", 1400, 1, "USD_cents"),
    "AdjustedEBITDA": ("ebitda-plus-named-items", 1450, 1, "USD_cents"),
    "DCF": ("adjusted-less-cash-costs-and-maintenance", 1200, 1, "USD_cents"),
    "Coverage": ("dcf-over-declared-distributions", 12, 5, "ratio"),
    "Leverage": ("debt-over-ltm-adjusted", 2, 1, "ratio"),
    "ROIC": ("nopat-over-average-invested", 1, 10, "ratio"),
}


def step_name(metric):
    """A metric id as FMT-TESTLOG-1 spells steps: lowercase, digits and underscores only."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])", "_", metric).lower()


def financials(period):
    # $12 of statutory operating income, distinct from the $10 return numerator.
    # $14.50 less $1 maintenance and $1.50 of cash costs gives $12 DCF.
    return dict(
        operating_income_cents="1200", da_cents="200",
        adjustments=[dict(reason="non_cash", amount_cents="50")],
        capex=[dict(project="rebuild", amount_cents="100",
                    qualification=None if period == "2024-06" else dict(
                        rules="capex_class@1", kind="existing_service", evidence="order_1")),
               dict(project="expansion", amount_cents="200",
                    qualification=dict(rules="capex_class@1", kind="incremental_capacity", evidence="cert_2"))],
        cash_interest_cents="50", cash_taxes_cents="75", preferred_cents="10", nci_cents="15",
        dcf_items=[], declared_cents="500", debt_cents="6000", ltm_adjusted_cents="3000",
        ebit_cents="1000", tax_bps=2000, average_invested_cents="8000",
        reported_dcf_cents="1201" if period == "2024-07" else "1200")


def readiness_ok(data, *, missing=False, refusals=None):
    """Require the exact named read outcomes without projecting disputed values."""
    refusals = refusals or {}
    definitions = dict(METRICS, **{k: v[0] for k, v in FINANCIAL.items()})
    expected = {}
    for metric, name in definitions.items():
        row = dict(definition=name, state="ready")
        if missing and metric in FINANCIAL:
            row.update(state="missing", reason="financials")
        if metric in refusals:
            code, reason = refusals[metric]
            row.update(state="refused", refusal=f"FPLINE-REF-{code}", reason=reason)
        expected[metric] = row
    evidence = data["task_evidence"]
    required = {r["task"] for r in data["tasks"] if r["state"] in ("waiting", "complete")}
    for task in required - {"prover_period_close", "billing", "tracker_valuation", "trial_balance_and_bridge"}:
        if evidence.get(task) != data["workpaper_digest"]:
            return False
    if "trial_balance_and_bridge" in required and (
            evidence.get("trial_balance_and_bridge") != tl.blake3_hex(encode(data["basis_bridge"]))):
        return False
    return (evidence.keys() == required
            and all(len(v) == 64 and int(v, 16) > 0 for v in evidence.values())
            and data["tasks"][14] == dict(task="metrics_and_regscreen", state="missing", reason=None)
            and data["status"] == "incomplete" and "metrics_and_regscreen" in data["missing_inputs"]
            and data["metric_readiness"] == dict(metrics=expected, rules_version="metrics@1",
                rules_digest=tl.blake3_hex((ROOT / "registries/metrics/metrics_v1.toml").read_bytes()),
                regscreen="missing"))


def calculation_ok(data, metric, f):
    """Rebuild each operating subtotal and the inputs to the final ratio."""
    steps = []
    total = 0

    def cash(name, operation="add", index=None):
        nonlocal total
        amount = f[name] if index is None else f[name][index]["amount_cents"]
        total += {"add": 1, "subtract": -1, "exclude": 0}[operation] * int(amount)
        steps.append(dict(input=name, operation=operation, index=index,
                          amount_cents=amount, subtotal_cents=str(total)))

    def divide(name, amount, divisor):
        n = Fraction(amount)
        steps.append(dict(operation="divide", numerator_input=name,
                          numerator_cents=dict(numerator=str(n.numerator), denominator=str(n.denominator)),
                          denominator_input=divisor, denominator_cents=f[divisor]))
        return n / int(f[divisor])

    if metric not in ("DCF", "Coverage") and "dcf_status" in data:
        return False
    if metric == "Leverage":
        result = divide("debt_cents", f["debt_cents"], "ltm_adjusted_cents")
    elif metric == "ROIC":
        nopat = int(f["ebit_cents"]) * Fraction(10000 - f["tax_bps"], 10000)
        result = divide("nopat_cents", nopat, "average_invested_cents")
    else:
        cash("operating_income_cents")
        cash("da_cents")
        if metric != "EBITDA":
            for index in range(len(f["adjustments"])):
                cash("adjustments", index=index)
        if metric in ("DCF", "Coverage"):
            for index, line in enumerate(f["capex"]):
                kind = line["qualification"]["kind"]
                cash("capex", "subtract" if kind == "existing_service" else "exclude", index)
            for name in ("cash_interest_cents", "cash_taxes_cents", "preferred_cents", "nci_cents"):
                cash(name, "subtract")
            for index in range(len(f["dcf_items"])):
                cash("dcf_items", index=index)
            declared = f["reported_dcf_cents"]
            if declared is not None and declared != str(total):
                return False
            if data.get("dcf_status") != ("unreported" if declared is None else "matched"):
                return False
        result = divide("dcf_cents", total, "declared_cents") if metric == "Coverage" else Fraction(total)
    return (encode(data.get("calculation")) == encode(steps)
            and data.get("numerator") == str(result.numerator)
            and data.get("denominator") == str(result.denominator))


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def approve(paper):
    return dict(workpaper=paper, approved_digest=tl.blake3_hex(encode(paper)),
                approval="approval_" + paper["locator"])


def public_example(section="ka_fa_04_example"):
    """BD-090's unsealed analytical vector. No sealed-oracle authority."""
    if tl.blake3_file(str(VECTORS)) != VECTORS_PIN:
        raise ValueError("changed public vector")
    fields = VECTORS.read_text().split(f"[{section}]", 1)[1].split("[", 1)[0]
    return {k: Decimal(json.loads(v)) for k, v in (s.split(" = ", 1) for s in fields.splitlines() if s)}


def revenue_bridge(period):
    def line(name, cents, rate, mdq, days=(1, 1)):
        return dict(id=name, revenue_cents=list(map(str, cents)), rate_micros=list(map(str, rate)),
                    mdq_dth=list(map(str, mdq)), days=list(map(str, days)))

    bridge = dict(identity_version="synthetic_contract_v1", base_cut="prior_" + period,
                  current_cut="current_" + period, contracts=[], additive=[])
    if period in ("2024-08", "2024-12"):
        v = public_example()
        scale = 2 if period == "2024-12" else 1
        revenue = [int(v[k + "_revenue_m"] * 100000000 * scale) for k in ("base", "current")]

        def factors(k, multiplier):
            return [int(v[k + "_" + t] * multiplier) for t in ("base", "current")]

        bridge["contracts"] = [line("firm", revenue, factors("rate", 1000000),
                                    factors("mdq", 1000000), factors("days", 1))]
    elif period in ("2024-09", "2025-01"):
        lines = [line("one", (200, 100), (1000000, 1000000), (2, 1)),
                 line("two", (200, 400), (2000000, 2000000), (1, 2))]
        bridge["contracts"] = lines if period == "2024-09" else lines[::-1]
    elif period == "2024-10":
        bridge["contracts"] = [line("halt", (200, 0), (1000000, 1000000), (2, 0))]
        bridge["additive"] = [dict(id="new", kind="entry", revenue_cents=["0", "25"]),
                              dict(id="expired", kind="expiry", revenue_cents=["90", "0"]),
                              dict(id="usage", kind="non_multiplicative", revenue_cents=["0", "-5"])]
    elif period == "2024-11":
        bridge["contracts"] = [line("equal", (200, 200), (1000000, 2000000), (2, 1))]
    else:
        return None
    return bridge


def bridge_matches(d, period):
    if (d["method"] != "LMDI-I" or d["base_cut"] != "prior_" + period
            or d["current_cut"] != "current_" + period or d["identity_version"] != "synthetic_contract_v1"):
        return False
    a, b, delta = (int(d[k]) for k in ("base_cents", "current_cents", "delta_cents"))
    effects = {k: int(v) for k, v in d["effects_cents"].items()}
    lines = d["additive"]
    if b - a != delta or delta != sum(effects.values()) + sum(int(v["delta_cents"]) for v in lines):
        return False
    if d["rounding_cents"] != "0" or (period != "2024-10" and lines):
        return False
    if period == "2024-10":
        return ((a, b) == (290, 20) and effects == dict(rate=0, mdq=0, days=0)
                and lines == [dict(id="halt", kind="fallback", reason="non_positive_factor:mdq", delta_cents="-200"),
                              dict(id="expired", kind="expiry", delta_cents="-90"),
                              dict(id="new", kind="entry", delta_cents="25"),
                              dict(id="usage", kind="non_multiplicative", delta_cents="-5")])
    if period in ("2024-09", "2025-01"):
        return (a, b) == (400, 500) and effects == dict(rate=0, mdq=100, days=0)
    if period == "2024-11":
        return (a, b) == (200, 200) and effects == dict(rate=139, mdq=-139, days=0)
    with localcontext() as ctx:
        ctx.prec = 45
        v = public_example()
        before, after = (v[k + "_revenue_m"] * 100000000 for k in ("base", "current"))
        mean = (after - before) / (after / before).ln()
        expected = {k: round(mean * (v[k + "_current"] / v[k + "_base"]).ln()) for k in ("rate", "mdq", "days")}
        return (period == "2024-08" and (a, b) == (before, after) and effects == expected
                and delta == v["expected_total_delta_m"] * 100000000)


def package(hand):
    # Separate cohorts in each month. These are tax subledger replays.
    months = []
    for i in range(24):
        period = f"{2024 + i // 12}-{i % 12 + 1:02}"
        for kind in ("gas", "oil"):
            book = "bk_" + kind
            stem = kind + "_" + period
            paper = dict(world=km.WORLD, locator="wkp_" + stem, policy="pol_" + stem,
                         ledger=tl.blake3_hex(stem.encode()), generation=0, replaces=None,
                         period=period, book=book, tax=hand[kind].copy(), returns=hand["returns"].copy())
            if kind == "gas" and period in ("2024-05", "2024-06", "2024-07"):
                paper["financials"] = financials(period)
            if kind == "gas" and (bridge := revenue_bridge(period)):
                paper["revenue_bridge"] = bridge
            vintages = [approve(paper)]
            if period == "2024-03" and kind == "gas":
                # $56M over three periods under the named order, including a zero period.
                tax = {k: v for k, v in paper["tax"].items() if k != "reversals_cents"}
                tax["ordered_cents"] = ["1000000000", "0", "4600000000"]
                vintages = [approve(dict(paper, tax=tax, policy="pol_order_202403"))]
            if period == "2024-04" and kind == "oil":
                tax = dict(paper["tax"], opening_difference_cents="120000", closing_difference_cents="100000")
                vintages = [approve(dict(paper, tax=tax))]
            if period == "2024-02" and kind == "gas":
                # First vintage had $300M basis. Restatement is $400M.
                first = dict(paper, tax=dict(paper["tax"], book_basis_cents="30000000000",
                                             reversals_cents=["30000000000"]))
                vintages = [approve(first)]
                revised = dict(paper, ledger=tl.blake3_hex(b"restatement"), locator="wkp_corrected",
                               generation=1, replaces=vintages[0]["approved_digest"])
                vintages.append(approve(revised))
            months.append(dict(book=book, period=period, vintages=vintages))
    return dict(schema="fpline.books-replay/1", world=km.WORLD, months=months)


def capital_package(hand):
    """Two adjacent months. February's second approval places the remaining CWIP in service."""
    financing = public_example("ka_fa_01_s_lt_w")
    plant = public_example("ka_fa_02_mains_m1")

    def rate(vector, key):
        return str(Fraction(int(vector[key + "_num"]), int(vector[key + "_den"])))

    funding = dict(year=2024, source="fund_annual", equity_source="roe_order", cessation_window_months=3)
    for key in ("short_term_debt_cents", "long_term_debt_cents", "preferred_stock_cents", "common_equity_cents"):
        funding[key] = str(financing[key])
    for key in ("short_term_rate", "long_term_rate", "preferred_rate", "common_equity_rate"):
        funding[key] = rate(financing, key)

    def project(name, opening, additions, placed):
        return dict(project=name, account=str(plant["account"]), opening_cwip_cents=str(opening),
                    cash_additions_cents=str(additions), in_service_cents=str(placed),
                    state="active", last_milestone="2023-11")

    months = []
    for m in ("2024-01", "2024-02"):
        jan = m == "2024-01"
        vintages = []
        for gen in range(1 if jan else 2):
            stem = f"gas_cap_{m}_{gen}"
            projects = ([project("proj_b", 4000000000, 0, 0), project("proj_a", 6000000000, 0, 0)] if jan
                        else [project("proj_b", 4024933333, 0, 4024933333 if gen else 2824933333),
                              project("proj_a", 6037400000, 100000000, 6137400000)])
            mains = dict(account=str(plant["account"]), opening_plant_cents=str(plant["opening_plant_cents"]),
                         opening_reserve_cents="10000000000" if jan else "10104166667",
                         retirements_cents="0" if jan else "200000000",
                         removal_cost_cents="0" if jan else "30000000", salvage_cents="0" if jan else "5000000",
                         studies=[dict(source="study_b", effective="2024-02", annual_rate="3/100"),
                                  dict(source="study_a", effective="2023-01", annual_rate=rate(plant, "annual_rate"))])
            capital = dict(funding=funding.copy(), projects=projects, groups=[mains], timing="first_of_month")
            vintages.append(approve(dict(world=km.WORLD, book="bk_gas", period=m, policy="pol_cap",
                generation=gen, ledger=tl.blake3_hex(stem.encode()), locator="wkp_" + stem,
                replaces=vintages[-1]["approved_digest"] if gen else None,
                tax=hand["gas"], returns=hand["returns"], capital=capital)))
        months.append(dict(book="bk_gas", period=m, vintages=vintages))
    return dict(schema="fpline.books-replay/1", world=km.WORLD, months=months)


def capital_entries(p):
    """Independent analytical vectors for capital_package only, in cents."""
    def leg(account, side, n, project=None, memo=None):
        citation = "18 CFR Part 201 Account " + account
        if memo and account == "107":
            citation += " / GPI 3(17)"
        return dict(account=account, side=side, entity="GasCo", amount=f"{n//100}.{n%100:02d} USD",
                    memo=memo, dimensions={"project": project} if project else {}, ecfr_citation=citation)

    def pair(dr, cr, n, project=None):
        return [leg(dr, "debit", n, project), leg(cr, "credit", n, project)]

    def allowance(project, debt, equity):
        lines = [leg("107", "debit", debt + equity, project, "AFUDC capitalized to CWIP"),
                 leg("432", "credit", debt, project, "AFUDC borrowed funds credit")]
        if equity:
            lines.append(leg("419.1", "credit", equity, project, "AFUDC other funds credit"))
        return lines

    jan = p["period"] == "2024-01"
    revised = p["generation"] == 1
    if p["period"] in ("2024-03", "2024-04"):
        # No more active construction. The installed mains still depreciate.
        yield "close-depr", "Synthetic group depreciation and retirements", pair("403", "108", 149905833)
        return
    if jan:
        # Public S<W vector. 3/5 and 2/5 of 30,333,333 borrowed cents,
        # assigning the residual cent to A. Equity divides evenly.
        afudc = allowance("proj_a", 18200000, 19200000) + allowance("proj_b", 12133333, 12800000)
        depreciation = pair("403", "108", 104166667)
    else:
        b = 4024933333 if revised else 2824933333
        yield "capex", "Synthetic cash additions to CWIP", pair("107", "131", 100000000, "proj_a")
        yield "inservice", "Synthetic plant placed in service", (
            pair("101", "107", 6137400000, "proj_a") + pair("101", "107", b, "proj_b"))
        # Only B has eligible CWIP in the first vintage, all short debt.
        afudc = [] if revised else allowance("proj_b", 5000000, 0)
        dep = round(Fraction((2 * 50000000000 + 6137400000 + b - 200000000) * 3, 2400))
        depreciation = (pair("403", "108", dep) + pair("108", "367", 200000000)
                        + pair("108", "131", 30000000) + pair("131", "108", 5000000))
    yield "close-afudc", "Synthetic construction allowance", afudc
    yield "close-depr", "Synthetic group depreciation and retirements", depreciation


def capital_fault(hand, name):
    """Change an input, then recompute its synthetic workpaper digest."""
    data = capital_package(hand)
    index = int(name in {"retroactive", "funding", "opening", "reserve", "omission"})
    rows = data["months"][index]["vintages"]
    p = rows[-1]["workpaper"]
    c = p["capital"]
    project, group = c["projects"][0], c["groups"][0]
    if name == "cancelled":
        project["state"] = "cancelled"
    elif name == "cessation":
        project["last_milestone"] = "2023-09"
    elif name == "milestone":
        project["last_milestone"] = "2024-02"
    elif name == "future":
        group["studies"] = group["studies"][:1]
    elif name == "retroactive":
        group["studies"][1]["annual_rate"] = "1/20"
    elif name == "funding":
        c["funding"]["source"] = "fund_changed"
    elif name == "transfer":
        project["in_service_cents"] = "4000000001"
    elif name == "duplicate":
        c["projects"].append(project.copy())
    elif name == "opening":
        project["opening_cwip_cents"] = "4024933334"
    elif name == "reserve":
        group["opening_reserve_cents"] = "10104166668"
    elif name == "retirement":
        group["retirements_cents"] = "50000000001"
    elif name == "group":
        project["account"] = "368"
    elif name == "omission":
        p = {k: v for k, v in p.items() if k != "capital"}
    elif name == "budget":
        c["projects"] = [dict(project, project=f"p_{i}", cash_additions_cents="1") for i in range(17)]
    else:
        raise ValueError(name)
    rows[-1] = approve(p)
    return data


def regulatory_package(hand):
    """Two approved gas liabilities. Include a corrected order and a zero month."""
    months = []
    sources = {}
    for index, period in enumerate(["2024-12"] + [f"2025-{m:02}" for m in range(1, 7)]):
        vintages = []
        for gen in range(2 if index in (1, 4) else 1):
            tag = f"reg_{period}_{gen}"
            p = dict(world=km.WORLD, book="bk_gas", period=period, policy="pol_" + tag,
                     locator="wkp_" + tag, generation=gen, ledger=tl.blake3_hex(tag.encode()),
                     replaces=vintages[-1]["approved_digest"] if gen else None, tax=None,
                     returns=hand["returns"])
            if index < 2:
                p["tax"] = dict(hand["gas"])
                item = "rga_aram" if index == 0 else "rga_order"
                if index == 1:
                    p["tax"].pop("reversals_cents")
                    p["tax"]["ordered_cents"] = (["1000000000", "0", "0", "4600000000"] if gen else
                                                 ["1000000000", "2000000000", "1000000000", "1600000000"])
                p["regulatory_origin"] = dict(
                    item=item, principal="synthetic_controller", recovery_state="Probable",
                    origin_lf="lf_" + tl.blake3_hex(("directive_" + tag).encode()),
                    evidence=tl.blake3_hex(("approval_" + tag).encode()),
                    start="2025-01" if index == 0 else "2025-03")
            if index:
                refs = []
                if index >= 3:
                    refs.append(sources["rga_order", gen if index == 4 else 1].copy())
                if index <= 3:
                    refs.append(sources["rga_aram", 0].copy())
                p["regulatory_releases"] = refs
            vintage = approve(p)
            if index < 2:
                sources[item, gen] = dict(item=item, workpaper=p["locator"],
                                          workpaper_digest=vintage["approved_digest"])
            vintages.append(vintage)
        months.append(dict(book="bk_gas", period=period, vintages=vintages))
    return dict(schema="fpline.books-replay/1", world=km.WORLD, months=months)


def regulatory_fault(hand, name):
    data = regulatory_package(hand)
    months = data["months"]
    if name == "zero_gap":
        data["months"] = months[:5] + months[6:]
        return data
    origin_fault = dict(uncertain=("recovery_state", "Uncertain"), disallowed=("recovery_state", "Disallowed"),
                        principal=("principal", ""), fact=("origin_lf", "lf_not_a_digest"),
                        start=("start", "2024-12"), evidence=("evidence", "0" * 64))
    index = 0 if name in origin_fault else 1 if name in ("horizon", "drop_origin") else 3
    if name in ("stale_release", "regression"):
        index = 4
    rows = months[index]["vintages"]
    p = rows[-1]["workpaper"]
    refs = p.get("regulatory_releases")
    if name in origin_fault:
        field, value = origin_fault[name]
        p["regulatory_origin"][field] = value
    elif name == "source_pin":
        refs[0]["workpaper_digest"] = "1" * 64
    elif name == "source_locator":
        refs[0]["workpaper"] = "wkp_other"
    elif name == "stale_release":
        p["regulatory_releases"] = rows[0]["workpaper"]["regulatory_releases"]
    elif name == "missing_due":
        p["regulatory_releases"] = refs[1:]
    elif name == "outside_schedule":
        rows = months[6]["vintages"]
        p = rows[0]["workpaper"]
        p["regulatory_releases"].append(refs[1])
    elif name == "double_release":
        refs.append(refs[0])
    elif name == "injected_amount":
        refs[0]["amount_cents"] = "1"
    elif name == "drop_origin":
        p.pop("regulatory_origin")
    elif name == "missing_tax":
        p.pop("regulatory_releases")
    elif name == "horizon":
        p["regulatory_origin"]["start"] = "2025-04"
    elif name == "regression":
        old = rows[0]["workpaper"]
        old["regulatory_releases"], p["regulatory_releases"] = refs, old["regulatory_releases"]
        rows[0] = approve(old)
        p["replaces"] = rows[0]["approved_digest"]
    else:
        raise ValueError(name)
    rows[-1] = approve(p)
    return data


def ending_package(hand):
    """Follow a single plant and tax population through four consecutive closes."""
    data = capital_package(hand)
    jan, feb = data["months"]
    installed = feb["vintages"][-1]["workpaper"]["capital"]
    for period, reserve in [("2024-03", "10016619584"), ("2024-04", "10166525417")]:
        tag = "gas_operating_" + period
        group = dict(installed["groups"][0], opening_plant_cents="59962333333",
                     opening_reserve_cents=reserve, retirements_cents="0", removal_cost_cents="0", salvage_cents="0")
        paper = dict(world=km.WORLD, book="bk_gas", period=period, policy="pol_cap", generation=0,
                     ledger=tl.blake3_hex(tag.encode()), locator="wkp_" + tag, replaces=None,
                     capital=dict(installed, projects=[], groups=[group]))
        data["months"].append(dict(book="bk_gas", period=period, vintages=[dict(workpaper=paper)]))

    policies = [
        dict(effective="2024-01", policy="pol_corp", regime="Corporate", addendum=None),
        dict(effective="2024-02", policy="pol_pass", regime="PassThroughNoAllowance", addendum=None),
        dict(effective="2024-03", policy="pol_restored", regime="PassThroughWithAddendum", addendum="pol_exception"),
    ]
    previous = None
    for index, month in enumerate(data["months"]):
        vintages = []
        for old in month["vintages"]:
            p = old["workpaper"]
            p["replaces"] = vintages[-1]["approved_digest"] if vintages else None
            p["tax"] = None
            if index == 0:
                p["tax"] = dict(hand["gas"], ordered_cents=["1400000000", "4200000000"])
                p["tax"].pop("reversals_cents")
                p["policy"] = "pol_settlement"
                p["regulatory_origin"] = dict(
                    item="rga_plant", principal="synthetic_controller", recovery_state="Probable",
                    origin_lf="lf_" + tl.blake3_hex(b"settlement"), evidence=tl.blake3_hex(b"judgment"),
                    start="2024-02")
            elif index < 3:
                source = jan["vintages"][0]
                p["regulatory_releases"] = [dict(item="rga_plant", workpaper=source["workpaper"]["locator"],
                                                workpaper_digest=source["approved_digest"])]
            p["returns"] = dict(
                income_cents="2000000000", debt_return_cents="500000000", equity_bps=5000,
                ending_rate_base=dict(previous_workpaper_digest=previous, working_capital_cents="1500000000",
                                      tax_policies=[dict(v) for v in policies[:index + 1]]))
            vintages.append(approve(p))
        month["vintages"] = vintages
        previous = vintages[-1]["approved_digest"]
    return data


def restated_ending_package(hand, regress=False):
    # Preserve the original January and February workpapers. January's
    # working capital is revised from $10M to $15M. Reapprove the dependent
    # February return and customer credit against that exact vintage.
    data = ending_package(hand)
    jan, feb, mar, apr = (m["vintages"] for m in data["months"])
    current = jan[0]["workpaper"]
    prior_inputs = dict(current["returns"]["ending_rate_base"], working_capital_cents="1000000000")
    old = dict(current, locator="wkp_initial", ledger=tl.blake3_hex(b"initial"),
               returns=dict(current["returns"], ending_rate_base=prior_inputs))
    jan[0] = approve(old)
    jan.append(approve(dict(current, generation=1, replaces=jan[0]["approved_digest"])))
    for i in range(2):
        p = feb[i]["workpaper"]
        p["returns"]["ending_rate_base"]["previous_workpaper_digest"] = jan[1-i if regress else i]["approved_digest"]
        p["regulatory_releases"][0].update(workpaper=jan[i]["workpaper"]["locator"],
                                           workpaper_digest=jan[i]["approved_digest"])
        p["replaces"] = feb[0]["approved_digest"] if i else None
        feb[i] = approve(p)
    for rows, previous in [(mar, feb), (apr, mar)]:
        p = rows[0]["workpaper"]
        for ref in p.get("regulatory_releases", []):
            ref["workpaper_digest"] = jan[-1]["approved_digest"]
        p["returns"]["ending_rate_base"]["previous_workpaper_digest"] = previous[-1]["approved_digest"]
        rows[0] = approve(p)
    return data


def ending_fault(hand, name):
    if name == "base_regression":
        return restated_ending_package(hand, regress=True)
    data = ending_package(hand)
    months = data["months"]
    if name == "base_gap":
        data["months"] = months[:2] + months[3:]
    index = 0 if name in {"base_untracked", "base_missing", "base_transport", "base_no_plant",
                          "base_empty", "base_manual", "base_zero", "base_overflow"} else 2
    if name == "base_drop":
        index = 1
    if name == "base_gap":
        index = -1
    rows = data["months"][index]["vintages"]
    p = rows[-1]["workpaper"]
    r = p["returns"]
    base = r["ending_rate_base"]
    history = base["tax_policies"]
    if name == "base_untracked":
        p.pop("regulatory_origin")
    elif name == "base_missing":
        p.pop("regulatory_origin")
        p["tax"] = None
    elif name == "base_transport":
        p["transport"] = {}
    elif name == "base_no_plant":
        p.pop("capital")
    elif name == "base_empty":
        p["capital"].update(projects=[], groups=[])
    elif name == "base_manual":
        r["rate_base_cents"] = "27395833333"
    elif name == "base_zero":
        base["working_capital_cents"] = "-25895833333"
    elif name == "base_overflow":
        base["working_capital_cents"] = str(2**127 - 1)
    elif name == "base_drop":
        r.pop("ending_rate_base")
        r["rate_base_cents"] = "47245713749"
    elif name in ("base_gap", "base_stale"):
        # For the gap case use the current February pin so only the date is wrong.
        prior = months[1]["vintages"][-1 if name == "base_gap" else 0]
        base["previous_workpaper_digest"] = prior["approved_digest"]
    elif name == "base_history":
        history[0]["policy"] = "pol_rewritten"
    elif name == "base_future":
        history[-1]["effective"] = "2024-04"
    elif name == "base_retro":
        history[-1]["effective"] = "2024-02"
    elif name == "base_duplicate":
        history[-1]["policy"] = history[0]["policy"]
    elif name == "base_addendum":
        history[-1]["addendum"] = None
    elif name == "base_opening":
        p["tax"] = hand["gas"]
        p["regulatory_origin"] = dict(months[0]["vintages"][0]["workpaper"]["regulatory_origin"],
                                      item="rga_other", start="2024-04")
    else:
        raise ValueError(name)
    rows[-1] = approve(p)
    return data


def ending_detail(p):
    # Independent closing plant and reserve after the restatement. The last
    # column is the hand-calculated total, independent of service output.
    gross, reserve, deduction, excess, total = {
        "2024-01": (50000000000, 10104166667, 8400000000, 5600000000, 27395833333),
        "2024-02": (59962333333, 10016619584, None, 4200000000, 47245713749),
        "2024-03": (59962333333, 10166525417, 8400000000, 0, 42895807916),
        "2024-04": (59962333333, 10316431250, 8400000000, 0, 42745902083),
    }[p["period"]]
    base = p["returns"]["ending_rate_base"]
    return dict(previous_workpaper_digest=base["previous_workpaper_digest"], tax_policy=base["tax_policies"][-1],
                gross_plant_cents=str(gross), reserve_cents=str(reserve), net_plant_cents=str(gross - reserve),
                opening_adit_cents="14000000000" if p["period"] == "2024-01" else "8400000000",
                closing_adit_cents="8400000000", adit_deduction_cents=None if deduction is None else str(deduction),
                excess_adit_cents=str(excess), working_capital_cents="1500000000", rate_base_cents=str(total))


def ending_return(d, metric, month):
    total = int(ending_detail(month["vintages"][-1]["workpaper"])["rate_base_cents"])
    return return_on_base(d, metric, total)


def return_on_base(d, metric, total):
    value = (Fraction(2000000000, total) if metric == "ReturnOnRateBase"
             else Fraction(1500000000) / Fraction(total, 2))
    return (d["metric"] == metric and d["definition"] == METRICS[metric] and d["rules_version"] == "metrics@1"
            and d["driver_source"] == "reconciled_ending_base" and d["unit"] == "ratio"
            and d["income_cents"] == "2000000000" and d["debt_return_cents"] == "500000000"
            and d["equity_bps"] == 5000 and d["rate_base_cents"] == str(total)
            and (d["numerator"], d["denominator"]) == (str(value.numerator), str(value.denominator)))


def liability(period):
    """Expected cumulative balances, in millions, after all reversals."""
    if period in ("2024-01", "2024-02", "2024-03"):
        opening, new, released, closing = {
            "2024-01": ("0", "5600000000", "0", "5600000000"),
            "2024-02": ("5600000000", "0", "1400000000", "4200000000"),
            "2024-03": ("4200000000", "0", "4200000000", "0"),
        }[period]
        return dict(opening_cents=opening, recognized_cents=new, released_cents=released,
                    closing_cents=closing, closing_by_item_cents={"rga_plant": closing})
    opening, new, released, aram, ordered = {
        "2024-12": (0, 56, 0, 56, None),
        "2025-01": (56, 56, 14, 42, 56),
        "2025-02": (98, 0, 14, 28, 56),
        "2025-03": (84, 0, 38, 0, 46),
        "2025-04": (46, 0, 0, None, 46),
        "2025-05": (46, 0, 0, None, 46),
        "2025-06": (46, 0, 46, None, 0),
    }[period]

    def cents(millions):
        return str(millions * 100000000)

    balances = {k: cents(v) for k, v in [("rga_aram", aram), ("rga_order", ordered)] if v is not None}
    return dict(opening_cents=cents(opening), recognized_cents=cents(new), released_cents=cents(released),
                closing_cents=cents(opening + new - released), closing_by_item_cents=balances)


# First release month and installments in millions, including both approvals.
RELEASES = {("rga_aram", 0): (1, [14, 14, 28]),
            ("rga_order", 0): (3, [10, 20, 10, 16]),
            ("rga_order", 1): (3, [10, 0, 0, 46]),
            ("rga_plant", 0): (2, [14, 42]),
            ("rga_plant", 1): (2, [14, 42])}


def adit_schedule(period, sources):
    """Forecast from approved origins only, without consulting any later postings."""
    items = {}
    for vintage in sorted(sources.values(), key=lambda v: v["workpaper"]["generation"]):
        p = vintage["workpaper"]
        if p["period"] > period:
            continue
        item = p["regulatory_origin"]["item"]
        if period.startswith("2027-"):
            year, method = 2027, "ARAM"
            start, values = {"rga_feb": (3, [20]), "rga_plant": (4, [14, 14, 28])}[item]
        else:
            start, values = RELEASES[item, p["generation"]]
            year = 2024 if item == "rga_plant" else 2025
            method = "ARAM" if item == "rga_aram" else "ordered"
        dates = [f"{year}-{start + i:02}" for i in range(len(values))]
        if dates[-1] < period:
            continue
        upcoming = [dict(period=date, release_cents=str(values[i] * 100000000),
                         closing_cents=str(sum(values[i+1:]) * 100000000))
                    for i, date in enumerate(dates) if date > period]
        items[item] = dict(method=method, policy=p["policy"], workpaper=p["locator"],
                           workpaper_digest=vintage["approved_digest"], approval=vintage["approval"],
                           remaining_cents=str(sum(int(r["release_cents"]) for r in upcoming)),
                           remaining_periods=len(upcoming), last_period=dates[-1],
                           next=upcoming[0] if upcoming else None,
                           next_positive=next((r for r in upcoming if int(r["release_cents"])), None))
    return items


def release_detail(p, sources):
    """Hand schedule independent of the compiler, including both January approvals."""
    items = {}
    for ref in p["regulatory_releases"]:
        item = ref["item"]
        vintage = sources[ref["workpaper"]]
        paper = vintage["workpaper"]
        origin = paper["regulatory_origin"]
        assert item == origin["item"] and ref["workpaper_digest"] == vintage["approved_digest"]
        start, values = RELEASES[item, paper["generation"]]
        i = int(p["period"][-2:]) - start
        assert 0 <= i < len(values)
        items[item] = dict(origin_lf=origin["origin_lf"], principal=origin["principal"],
                           evidence=origin["evidence"], recovery_state="Probable",
                           method="ARAM" if item == "rga_aram" else "ordered",
                           start=f"{2024 if item == 'rga_plant' else 2025}-{start:02}",
                           policy=paper["policy"], workpaper=paper["locator"],
                           workpaper_digest=vintage["approved_digest"], approval=vintage["approval"],
                           ledger=paper["ledger"], origin_period=paper["period"],
                           installment=i+1, periods=len(values),
                           opening_cents=str(sum(values[i:]) * 100000000),
                           release_cents=str(values[i] * 100000000),
                           closing_cents=str(sum(values[i+1:]) * 100000000))
    return dict(items=items, **{k: str(sum(int(row[k]) for row in items.values()))
                               for k in ("opening_cents", "release_cents", "closing_cents")})


class ExpectedFold(NamedTuple):
    chart: str
    digest: str
    receipts: list
    active_keys: list
    accounts: list
    corrections: list
    explanations: dict
    lines: list


def snapshot(active_legs):
    """Value active slots only, independently of the reversal register."""
    totals = Counter()
    for legs in active_legs:
        for leg in legs:
            cents = int(Decimal(leg["amount"].split()[0]) * 100)
            key = leg["account"], tuple(sorted(leg["dimensions"].items()))
            totals[key] += cents if leg["side"] == "debit" else -cents
    return totals


def account_changes(before, after):
    changes = []
    keys = before.keys() | after.keys()
    for account in sorted({a for a, _ in keys}):
        dimensions = sorted(d for a, d in keys if a == account)
        start = sum(before[account, d] for d in dimensions)
        end = sum(after[account, d] for d in dimensions)
        deltas = [(d, after[account, d] - before[account, d]) for d in dimensions if d]
        allocations = [dict(dimensions=dict(d), change_cents=str(n)) for d, n in deltas if n]
        if start != end or allocations:
            changes.append(dict(account=account, before_cents=str(start), after_cents=str(end),
                                change_cents=str(end - start), allocations=allocations))
    return changes


def oracle_fold(month, sources=None, *, operating_entries=None):
    """Rebuild the BD-090 canonical postings and binary fold from source cents only."""
    gas = month["book"] == "bk_gas"
    part, entity, system = ("201", "GasCo", "gas") if gas else ("352", "OilCo", "oil")
    debit, credit = ("282", "254") if gas else ("671", "64")
    chart_id = f"ferc-usofa-part-{part}-v1"
    chart_bytes = (ROOT / f"registries/charts/ferc_part_{part}.toml").read_bytes()
    if operating_entries is not None:
        assert gas
        chart_id = "ferc-usofa-part-201-accruals-v1"
        header = (ROOT / "registries/charts/ferc_part_201_accruals.toml").read_bytes()
        chart_bytes = header + chart_bytes[chart_bytes.index(b"\n[[account]]"):]
    chart = tl.blake3_bytes(chart_bytes)
    period = month["period"]
    y, m = map(int, period.split("-"))
    stamp = period + "-" + str(calendar.monthrange(y, m)[1])
    docs, register, receipts = [], [], []
    tb = {}
    active = {}
    prior = {}
    generations = {}
    corrections = []
    before = Counter()
    explanations = {}
    approved_by_key = {}
    issued_by_key = {}
    trace = []
    for v in month["vintages"]:
        p = v["workpaper"]
        postings = []
        tax = p["tax"]
        entries = []
        if tax is not None:
            if gas:
                diff = int(tax["book_basis_cents"]) - int(tax["tax_basis_cents"])
                amount = round(Fraction(diff * tax["old_bps"], 10000)) - round(Fraction(diff * tax["new_bps"], 10000))
            else:
                rate = Fraction(tax["rate_bps"], 10000)
                amount = round(rate * int(tax["closing_difference_cents"])) - round(rate * int(tax["opening_difference_cents"]))
            original = [(debit, tax["debit_citation"]), (credit, tax["credit_citation"])]
            posting = original if amount > 0 else original[::-1]
            amount = abs(amount)
            lines = [dict(account=acct, entity=entity, amount=f"{amount // 100}.{amount % 100:02d} USD",
                          side=side, dimensions={}, memo=None, ecfr_citation=citation)
                     for (acct, citation), side in zip(posting, ("debit", "credit"))]
            entries.append(("close-adit", "Synthetic deferred tax workpaper", lines))
        if "regulatory_releases" in p:
            detail = release_detail(p, sources)
            n = int(detail["release_cents"])
            if n or "close-regamort" in active:
                lines = [dict(account=a, side=s, entity=entity, amount=f"{n//100}.{n%100:02d} USD",
                              dimensions={}, memo=None, ecfr_citation="18 CFR Part 201 Account " + a)
                         for a, s in [("254", "debit"), ("407.4", "credit")]] if n else []
                entries.append(("close-regamort", "Synthetic excess ADIT release", lines))
        if "capital" in p:
            entries.extend(capital_entries(p))
        if operating_entries is not None:
            entries.extend(operating_entries(v))
        for slot, description, legs in entries:
            i = generations.get(slot, 0)
            generations[slot] = i + 1
            key = f"fpline1:{km.WORLD}:fa.{slot}:{month['book']}:{entity}.{system}:PM{period}:g{i}"
            previous = active.pop(slot, None)
            postings.append(dict(key=key, prior_key=previous,
                                 action="withdraw" if not legs else "replace" if previous else "post"))
            if not legs:
                assert previous
                reason = ("Approved regulatory release reduced to zero" if slot == "close-regamort"
                          else "Approved capital activity reduced to zero")
                kind = dict(kind="Withdrawal", target_key=previous, reason=reason)
            else:
                kind = (dict(kind="Supersession", supersedes_key=previous, reason="Approved workpaper correction")
                        if previous else dict(kind="Original"))
                active[slot] = key
            workflow = "Reclass" if slot in ("close-adit", "close-regamort") else None
            if slot in ("om-transmission", "om-ag"):
                workflow = "RecordBill"
            elif slot in ("payroll-accrual", "close-advalorem"):
                workflow = "Accrue"
            body = dict(schema="fpline.outbox/1", intent_kind="PostEntry" if legs else "Withdrawal",
                        principal_scope="synthetic-books", preparer="fplined-books", idempotency_key=key,
                        effective_date=stamp, entry_class=kind,
                        evidence_refs=sorted([p["locator"], "approval:" + v["approval"],
                                              "policy:" + p["policy"], "ledger:" + p["ledger"]]),
                        workpaper=dict(compat_version="fpline.books-replay/1", workpaper_digest=tl.blake3_bytes(encode(p)),
                                       expected_predecessor=docs[-1][1] if docs else "genesis"),
                        entry=dict(description=description, source_workflow=workflow, lines=legs) if legs else None)
            digest = tl.blake3_bytes(encode(body))
            docs.append((key, digest))
            # The public receipt is a separate projection. A correct sealed
            # body cannot prove that the CLI displays the right legs or cut.
            amounts = [dict(account=leg["account"], side=leg["side"], **leg["dimensions"],
                            amount_cents=str(int(leg["amount"].split()[0].replace(".", ""))))
                       for leg in legs]
            gross = sum(int(leg["amount_cents"]) for leg in amounts if leg["side"] == "debit")
            receipt = dict(key=key, body_digest=digest, predecessor=body["workpaper"]["expected_predecessor"],
                           approval=v["approval"], workpaper=p["locator"], workpaper_digest=v["approved_digest"],
                           policy=p["policy"], ledger=p["ledger"], effective_date=stamp, amount_cents=str(gross))
            if slot == "close-adit":
                receipt.update(debit=posting[0][0], credit=posting[1][0])
                if "regulatory_origin" in p:
                    receipt.update(regulatory_origin=p["regulatory_origin"])
            elif slot == "close-regamort":
                receipt.update(slot=slot, regulatory=detail)
                if legs:
                    receipt.update(debit="254", credit="407.4")
                else:
                    receipt.update(withdraws=previous)
            elif legs:
                receipt.update(slot=slot, legs=amounts)
            else:
                receipt.update(slot=slot, withdraws=previous)
            receipts.append(receipt)
            approved_by_key[key] = v["approved_digest"]
            issued_by_key[key] = v["approval"]
            for reverse, rows in [(True, prior.get(slot, [])), (False, legs)]:
                for leg_index, line in enumerate(rows):
                    account = line["account"]
                    value = int(line["amount"].split()[0].replace(".", ""))
                    index = int(line["side"] == "credit") ^ int(reverse)
                    source = previous if reverse else key
                    trace.append(dict(
                        key=key, outbox="obx_" + digest[7:23], approval=v["approval"],
                        source_key=source, source_approval=issued_by_key[source],
                        source_workpaper_digest=approved_by_key[source], source_line=str(leg_index),
                        account=account, side=("debit", "credit")[index], source_side=line["side"],
                        reversed=reverse, amount_cents=str(value), dimensions=line["dimensions"],
                        citation=line["ecfr_citation"], memo=line["memo"]))
                    explanations.setdefault(account, []).append(dict(
                        key=key, source_key=source, source_workpaper_digest=approved_by_key[source],
                        side=("debit", "credit")[index], amount_cents=str(value),
                        reversed=reverse, **line["dimensions"]))
                    tb.setdefault(account, [0, 0])[index] += value
                    register.append((len(docs)-1, "obx_" + digest[7:23], key, entity, account,
                                     ["debit", "credit"][index], "USD", value, line["dimensions"], reverse))
            prior[slot] = legs
        after = snapshot(prior.values())
        if p["generation"]:
            corrections.append(dict(generation=p["generation"], workpaper=p["locator"],
                                    workpaper_digest=v["approved_digest"], replaces=p["replaces"],
                                    approval=v["approval"], ledger=p["ledger"], postings=postings,
                                    accounts=account_changes(before, after)))
        before = after

    accounts = [dict(account=a, debit_cents=str(dr), credit_cents=str(cr), net_debit_cents=str(dr-cr))
                for a, (dr, cr) in sorted(tb.items())]

    def size(n):
        return n.to_bytes(8, "little")

    def field(s):
        return size(len(s.encode())) + s.encode()

    def cents(n):
        return n.to_bytes(16, "little", signed=True)

    wire = bytearray(b"fpline.shadow_fold.v1\0")
    wire += field("ShadowUncertified") + field(chart_id) + field(chart)
    wire += size(len(docs))
    for key, digest in docs:
        wire += field(key) + field(digest)
    wire += size(len(active)) + b"".join(field(k) for k in sorted(active.values())) + size(len(tb))
    for account, amounts in sorted(tb.items()):
        wire += field(entity) + field(account) + field("USD") + cents(amounts[0]) + cents(amounts[1])
    wire += size(len(register))
    for i, *columns, value, dims, reverse in register:
        wire += size(i) + b"".join(map(field, columns)) + cents(value) + size(len(dims))
        wire += b"".join(field(k) + field(v) for k, v in sorted(dims.items())) + bytes([reverse])
    return ExpectedFold(chart, tl.blake3_bytes(bytes(wire)), receipts, sorted(active.values()),
                        accounts, corrections, explanations, trace)


def bound(d, month, pin, sources=None):
    v = month["vintages"][-1]
    p = v["workpaper"]
    expected = oracle_fold(month, sources)
    if "corrections" in d and d["corrections"] != expected.corrections:
        return False
    if "lines" in d:
        lines = expected.explanations.get(d["account"])
        if not lines or len(lines) != len(d["lines"]):
            return False
        for row, required in zip(d["lines"], lines):
            if any(row.get(k) != v for k, v in required.items()):
                return False
    if "ending_rate_base" in p["returns"]:
        if d.get("ending_rate_base") != ending_detail(p):
            return False
    elif "ending_rate_base" in d:
        return False
    if "regulatory_origin" in p or "regulatory_releases" in p:
        if d.get("excess_adit") != liability(month["period"]):
            return False
        if "metric" not in d and d.get("account", "254") in ("254", "407.4"):
            if d.get("excess_adit_schedule") != adit_schedule(month["period"], sources):
                return False
        elif "excess_adit_schedule" in d:
            return False
    elif "excess_adit" in d or "excess_adit_schedule" in d:
        return False
    scope = ["close-adit"] if p["tax"] is not None else []
    if "capital" in p:
        scope.append("capital")
    if "regulatory_releases" in p:
        scope.append("close-regamort")
        if "accounts" not in d and d.get("regulatory") != release_detail(p, sources):
            return False
    if d["chart_digest"] != expected.chart or d["fold_digest"] != expected.digest:
        return False
    if "active_keys" in d and d["active_keys"] != expected.active_keys:
        return False
    if "receipts" in d:
        if len(d["receipts"]) != len(expected.receipts):
            return False
        for row, required in zip(d["receipts"], expected.receipts):
            if any(row.get(k) != v for k, v in required.items()):
                return False
            if any((key in row) != (key in required) for key in
                   ("legs", "withdraws", "debit", "credit", "regulatory", "regulatory_origin")):
                return False
    return (d["basis_state"] == "ShadowUncertified" and d["synthetic"] is True and d["currency"] == "USD"
            and d["package_digest"] == pin and d["world"] == km.WORLD and d["period"] == month["period"]
            and d["scope"]["book"] == month["book"]
            and d["scope_kind"] == "+".join(scope)
            and d["workpaper"] == p["locator"] and d["workpaper_digest"] == v["approved_digest"]
            and d["approval"] == v["approval"] and d["ledger"] == p["ledger"])


def trial_matches(frame, month, oracle):
    gas = month["book"] == "bk_gas"
    debit, credit = ("282", "254") if gas else ("671", "64")
    amount = int(oracle["to_254_cents" if gas else "to_64_cents"])
    if not gas and month["period"] == "2024-04":
        debit, credit = credit, debit
    prior = 4200000000 if gas and month["period"] == "2024-02" else 0
    target = [
        dict(account=debit, debit_cents=str(amount + prior), credit_cents=str(prior),
             net_debit_cents=str(amount)),
        dict(account=credit, credit_cents=str(amount + prior), debit_cents=str(prior),
             net_debit_cents=str(-amount)),
    ]
    return frame["accounts"] == sorted(target, key=lambda r: r["account"])


# Independently pinned August cut. The CLI candidate never supplies an expected amount.
QUESTIONS = ROOT / "fixtures/fa_bridge/books_questions.json"
QUESTION_PIN = "blake3:93e52478a6b13813d6b5cd3d2b3418bff7f136866b9bfb43bf1f65e80962028a"
QUESTION_FOLD = "blake3:68ad3668eb4f0fa56de9db15c39482a5565104c081d00deeb381c6a3cfe4f135"
QUESTION_CLOSE = "clr_0552552d2d56a0042aa1414cbe29431f29794783a4315bb72560f2588ba42b58"
QUESTION_STEPS = {
    "Q-FA-01": ("AGENT", ["books.trial_balance.show", "books.trial_balance.explain"]),
    "Q-FA-03": ("CTRL", ["books.close.status", "books.slot.show"]),
    "Q-FA-04": ("FIN", ["books.metric.run"] * 4 + ["books.metric_bridge.run"]),
}
QUESTION_FLAGS = dict.fromkeys((
    "execution_authorized", "integrity_signoff", "maop_of_record_claim", "regulatory_compliance_claim",
    "custody_transfer_certified", "filing_claim", "return_to_service", "tariff_effectiveness_claim",
    "hca_designation", "no_leak_claim"), False)


def expected_close(vintage):
    """Build the exact provisional close preimage from the independently approved tax receipt."""
    paper = vintage["workpaper"]
    tasks = ["prover_period_close", "tracker_valuation", "billing", "accruals", "in_service", "afudc",
             "depreciation", "aro", "regulatory_amortization", "refund_provision", "adit", "other_taxes",
             "gaap_layer", "trial_balance_and_bridge", "metrics_and_regscreen", "stamp"]
    deferred = {"aro": "M4", "gaap_layer": "M3", "stamp": "M2"}
    evidence = bytes.fromhex(vintage["approved_digest"])
    wire = bytearray(b"fpline.books.close.v1\0bk_gas\x002024-08\0")
    wire += bytes.fromhex(paper["ledger"]) + evidence + paper["generation"].to_bytes(8, "little")
    wire += bytes.fromhex(paper["replaces"]) + b"\0"
    rows, missing = [], []
    for name in tasks:
        wire += name.encode() + b"\0"
        if name in deferred:
            state, reason = "deferred", deferred[name]
            wire += b"\x02" + reason.encode() + b"\0"
        elif name == "adit":
            state, reason = "waiting", tasks[0]
            wire += b"\x01" + reason.encode() + b"\0" + evidence
        else:
            state, reason = "missing", None
            missing.append(name)
            wire += b"\0"
        rows.append(dict(task=name, state=state, reason=reason))
    return "clr_" + tl.blake3_hex(bytes(wire)), rows, missing


def question_package():
    package = json.loads(QUESTIONS.read_bytes())
    month, = package["months"]
    original, revised = month["vintages"]
    if (any(approve(v["workpaper"]) != v for v in (original, revised))
            or revised["workpaper"]["replaces"] != original["approved_digest"]
            or oracle_fold(month).digest != QUESTION_FOLD or expected_close(revised)[0] != QUESTION_CLOSE):
        raise ValueError("changed Books question approval chain, fold or provisional close")
    return package


def question_failure(env, qid, status, code, index, mode="shadow"):
    body = env["data"]
    if (env["mode"] != mode or env["event"] != "refusal" or env["verb"] != "question.run" or env["flags"] != QUESTION_FLAGS
            or env["refusal"]["code"] != f"FPLINE-REF-{code}" or env["certificate"] is not None):
        return False
    if index is None:
        return body == {"untrusted": []}  # Selectors and anchors precede all steps.
    # Only the failed step survives. In particular the four successful metrics
    # must disappear if the final bridge has no approved inputs.
    steps = body["steps"]
    if (body.keys() != {"questions_registry_digest", "untrusted", "question_id", "reader", "question",
                        "pinned_anchor", "authority_unchanged", "answered_by_expected_refusal", "steps_executed",
                        "steps", "next_action", "expected_refusals"}
            or body["untrusted"] != [] or body["expected_refusals"] != [] or body["reader"] != QUESTION_STEPS[qid][0]
            or len(steps) != 1 or body["steps_executed"] != 1 or body["question_id"] != qid
            or body["authority_unchanged"] is not True or body["answered_by_expected_refusal"] is not False
            or body["next_action"] is not None):
        return False
    step = steps[0]
    nested = step["envelope"]
    return (step["step_index"] == index and step["ok"] is False and step["exit_code"] == status
            and step["expected_refusal_answer"] is False and nested["event"] == "refusal"
            and step["verb"] == nested["verb"] == QUESTION_STEPS[qid][1][index]
            and nested["mode"] == mode and nested["flags"] == QUESTION_FLAGS and nested["refusal"] == env["refusal"]
            and nested["anchor"] == env["anchor"] == body["pinned_anchor"]
            and nested["certificate"] is None and nested["data"] == {"untrusted": []})


def question_header(env, verb, anchor, mode="shadow"):
    return (env["v"] == 1 and env["event"] == "result" and env["mode"] == mode
            and env["verb"] == verb and env["anchor"] == anchor and env["flags"] == QUESTION_FLAGS
            and all(flag is False for flag in env["flags"].values())
            and env["certificate"] is None and env["refusal"] is None
            and env["warnings"] == [] and env["next_actions"] == [])


def question_matches(env, qid, month, registry_digest, anchor):
    d = env["data"]
    v = month["vintages"][-1]
    p = v["workpaper"]
    reader, verbs = QUESTION_STEPS[qid]
    expected = oracle_fold(month)
    common = dict(basis_state="ShadowUncertified", synthetic=True, currency="USD", world=km.WORLD, scope_kind="close-adit",
                  scope=dict(book="bk_gas", entity="GasCo", system="gas", part="201", basis="FERC",
                             respondent="SYN001"), period="2024-08", package_digest=QUESTION_PIN.split(":")[1],
                  workpaper=p["locator"], workpaper_digest=v["approved_digest"], approval=v["approval"],
                  ledger=p["ledger"], chart_digest=expected.chart, fold_digest=QUESTION_FOLD)
    if not (question_header(env, "question.run", anchor) and expected.digest == QUESTION_FOLD
            and d["question_id"] == qid and d["reader"] == reader and d["pinned_anchor"] == anchor
            and d["questions_registry_digest"] == registry_digest and d["authority_unchanged"] is True
            and d["answered_by_expected_refusal"] is False and d["expected_refusals"] == []
            and d["next_action"] is None and d["steps_executed"] == len(d["steps"]) == len(verbs)
            and all(d[k] == v for k, v in common.items())):
        return False
    results = []
    for i, (step, verb) in enumerate(zip(d["steps"], verbs)):
        nested = step["envelope"]
        row = nested["data"]
        if not (step["ok"] is True and step["step_index"] == i and step["exit_code"] == 0
                and step["verb"] == verb and step["class"] == ("compute" if reader == "FIN" else "read")
                and step["expected_refusal_answer"] is False and question_header(nested, verb, anchor)
                and all(row[k] == v for k, v in common.items())
                and bound(row, month, common["package_digest"])):
            return False
        results.append(row)
    if qid == "Q-FA-01":
        trial, detail = results
        return (trial["accounts"] == expected.accounts and trial["corrections"] == expected.corrections
                and d["account_balance"] == dict(account="254", debit_cents="4200000000",
                    credit_cents="9800000000", net_debit_cents="-5600000000")
                and detail["account"] == "254" and d["register_lines"] == len(detail["lines"]) == 3
                and d["reversal_lines"] == sum(line["reversed"] for line in detail["lines"]) == 1
                and len(detail["receipts"]) == 2)
    if qid == "Q-FA-03":
        status, slots = results
        close_id, tasks, missing = expected_close(v)
        return (status["tasks"] == tasks and readiness_ok(status)
                and d["stage"] == status["stage"] == "provisional"
                and d["status"] == status["status"] == "incomplete"
                and d["missing_inputs"] == status["missing_inputs"] == missing
                and d["close_run"] == status["close_run"] == close_id
                and d["active_keys"] == slots["active_keys"] == expected.active_keys
                and len(slots["receipts"]) == 2 and slots["corrections"] == expected.corrections)
    metrics = {}
    rules = tl.blake3_hex((ROOT / "registries/metrics/metrics_v1.toml").read_bytes())
    for name, row in zip(("EBITDA", "DCF", "Coverage", "Leverage"), results[:-1]):
        definition, n, m, unit = FINANCIAL[name]
        item = dict(definition=definition, numerator=str(n), denominator=str(m), unit=unit)
        if name in ("DCF", "Coverage"):
            item["dcf_status"] = "matched"
        if not (row["metric"] == name and row["rules_version"] == d["rules_version"] == "metrics@1"
                and row["rules_digest"] == d["rules_digest"] == rules
                and row["financials"] == p["financials"] and calculation_ok(row, name, p["financials"])
                and all(row[k] == v for k, v in item.items())):
            return False
        metrics[name] = item
    return (d["metrics"] == metrics and bridge_matches(results[-1], "2024-08")
            and d["revenue_change_cents"] == results[-1]["delta_cents"] == "-73000000")


def export_commands(stderr, month, cuts):
    """Only pass exact, ordered February selectors to the test CLI, never a shell."""
    lines = stderr.decode("utf-8").splitlines()
    indices = [i for i, line in enumerate(lines) if line.lstrip().startswith("fpline ")]
    commands = [lines[i].split() for i in indices]
    if len(commands) != 2 or len(commands) != len(cuts) or len(cuts) != len(month["vintages"]):
        return []
    # The two movements must travel with the second command, once each.
    correction = month["vintages"][1]
    start = (f"Correction 1 · workpaper {correction['workpaper']['locator']} · approval {correction['approval']}"
             " · new receipts 1 · active 1")
    amounts = ["  Net debit changes in USD cents",
               "    254 · -4200000000 to -5600000000 (change -1400000000)",
               "    282 · 4200000000 to 5600000000 (change 1400000000)"]
    if (lines[indices[0]+1:indices[1]] != [start, *amounts]
            or any(lines.count(line) != 1 for line in amounts)):
        return []
    for words, v, cut in zip(commands, month["vintages"], cuts, strict=True):
        pin = cut["outbox_digest"]
        if (cut["outbox_at"] != v["workpaper"]["ledger"] or cut["approved_digest"] != v["approved_digest"]
                or len(pin) != 64 or pin == "0" * 64 or any(c not in "0123456789abcdef" for c in pin)
                or words != ["fpline", "books", "slot", "show", "--book", month["book"],
                             "--period", month["period"], "--outbox-at", v["workpaper"]["ledger"],
                             "--approved-digest", v["approved_digest"], "--outbox-digest", pin, "--human"]):
            return []
    return [words[1:] for words in commands]


def main():
    import bd_980

    scratch = Path(tempfile.mkdtemp(prefix="fpl142-", dir="/tmp"))
    contracts = ROOT / "crates/fpline-cli/catalog/outputs.json"
    slot_schema = json.loads(contracts.read_bytes())["books.slot.show"]
    bins = {v: str(Path(os.environ[v.upper() + "_BIN"]).resolve(strict=True)) for v in ["fpline", "fplined"]}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIXTURE)), public_vectors=tl.blake3_file(str(VECTORS)),
                  books_questions=tl.blake3_file(str(QUESTIONS)),
                  question_registry=tl.blake3_file(str(ROOT / "registries/questions.toml")),
                  metric_definitions=tl.blake3_file(str(ROOT / "registries/metrics/metrics_v1.toml")),
                  slot_contract=tl.blake3_file(str(contracts)), schema_checks=tl.blake3_file(bd_980.__file__),
                  mutation_library=tl.blake3_file(__file__),
                  registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-142", repo_root=str(ROOT), script_path=__file__, build_profile="m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd142_books.sh"])
    evidence = {"fixtures": inputs["fixtures"]}

    def emit(step, ok, execution=None, ms=0, fault=None, gate="KA-FA-03", stop=True, refusal=None):
        mutation = None
        if fault:
            mutation = dict(library=inputs["mutation_library"], trial=0, **{"class": fault},
                            control="books." + fault if ok else "missed")
        log.emit(step=step, gate=gate, inputs=evidence,
                 expected={"t": "bool", "v": True, "src": "spec:BD-142"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else "accepted",
                 reason=None if ok else step + " failed", refusal=refusal, fault=mutation, exec_rec=execution,
                 elapsed_ms=ms, seed={"kind": "fixture", "value": "142"})
        if not ok and stop:
            raise RuntimeError(step)

    def run(name, payload, reject=None, *, retained=None):
        directory = scratch / name
        directory.mkdir(mode=0o700)
        path, sock, op, owner, ci = (directory / p for p in ["books.json", "s", "op", "owner", "ci"])
        path.write_bytes(QUESTIONS.read_bytes() if name == "questions" else encode(payload))
        evidence["package"] = tl.blake3_file(str(path))
        pin = evidence["package"].split(":")[1]
        proc = None
        try:
            try:
                # Restart the same private Books installation with new RPC credentials.
                node = (scratch / "episode" if name == "restart" else directory) / "node"
                proc = km._start_daemon(bins["fplined"], node, sock, op, owner, ci,
                                        books_replay=(path, "0" * 64 if name == "pin" else pin))
            except RuntimeError as e:
                if not reject:
                    raise
                emit("reject." + name, "rc=2: invalid books replay: " + reject in str(e)
                     and not op.exists() and not sock.exists(), fault=name,
                     gate="KA-FA-08" if name.startswith("base_")
                     else "KA-FA-02" if name in {"future", "retroactive", "reserve", "group", "retirement"}
                     else "KA-FA-01" if "capital" in payload["months"][0]["vintages"][0]["workpaper"] else "KA-FA-03")
                return
            if reject:
                emit("reject." + name, False, fault=name)
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            sources = {v["workpaper"]["locator"]: v for month in payload["months"]
                       for v in month["vintages"] if "regulatory_origin" in v["workpaper"]}

            def check(verb, step, test, month=None, fault=None, gate="KA-FA-03", expected_error=None,
                      replay=None, human=(), **opts):
                words = ["books", *verb.split(".")]
                if month:
                    words += ["--book", month["book"], "--period", month["period"]]
                for key, value in opts.items():
                    words += ["--" + key, value]
                wire = "books." + verb.replace("-", "_")
                stderr = bytearray()
                rc, env, _, execution, ms = client.invoke(op, words, wire, {}, None,
                    extra_cli=["--human"] if human or replay is not None else None, stderr_out=stderr)
                ok = (len(env["flags"]) == 10 and all(v is False for v in env["flags"].values())
                      and env["verb"] == wire)
                if fault:
                    status, code = expected_error or (2, 201)
                    ok = (ok and rc == status and env["event"] == "refusal"
                          and env["refusal"]["code"] == f"FPLINE-REF-{code}"
                          and not {"numerator", "denominator", "calculation", "dcf_status",
                                   "capital_reconciliation", "financials"}.intersection(env.get("data") or {}))
                else:
                    data = env["data"]
                    if verb in ("trial-balance.show", "slot.show", "close.status"):
                        ok = ok and "corrections" in data
                    if verb in ("slot.check", "slot.show"):
                        ok = ok and "active_keys" in data and "receipts" in data
                    elif verb == "trial-balance.explain":
                        ok = ok and "receipts" in data and "lines" in data and data["account"] == opts["account"]
                    ok = (ok and rc == 0 and env["refusal"] is None and env["event"] == "result"
                          and (not month or bound(data, month, pin, sources)) and test(data))
                    if human:
                        message = stderr.decode("utf-8")
                        ok = ok and all(text in message for text in human)
                    if ok and replay is not None:
                        replay[:] = export_commands(stderr, month, data["outbox_cuts"])
                        ok = bool(replay)
                refusal = {k: env["refusal"][k] for k in ("code", "title")} if env.get("refusal") else None
                emit(step, ok, execution, ms, fault, gate, refusal=refusal)
                return env.get("data")

            months = payload["months"]
            def question(step, qid, *selectors, failure=None, human=(), credential=op):
                stderr = bytearray()
                rc, env, _, execution, ms = client.invoke(credential, ["question", "run", qid, *selectors],
                    "question.run", {}, None, extra_cli=["--human"], stderr_out=stderr)
                gate = "KA-FA-04" if qid == "Q-FA-04" else "KA-FA-03"
                if failure:
                    status, code = failure
                    index = {"question.unknown_account": 1, "question.wrong_book": 0,
                             "question.untagged": 1, "question.gap": 1, "question.missing_bridge": 4}.get(step)
                    refusal = {k: env["refusal"][k] for k in ("code", "title")}
                    ok = (rc == status and question_failure(env, qid, status, code, index)
                          and "ShadowUncertified" not in stderr.decode())
                    emit(step, ok, execution, ms, step.split(".")[1], gate, refusal=refusal)
                else:
                    ok = (rc == 0 and question_matches(env, qid, months[0], registry_digest, anchor)
                          and all(s in stderr.decode() for s in ("ShadowUncertified", "bk_gas 2024-08",
                                                                 "FERC close-adit", "no certificate", *human)))
                    emit(step, ok, execution, ms, gate=gate)
                return env

            if name == "questions":
                rc, listing, _, execution, ms = client.invoke(ci,
                    ["question", "list", "--milestone", "M1", "--match", "Q-FA-"], "question.list", {}, None)
                anchor = listing["anchor"]
                registry_digest = listing["data"]["questions_registry_digest"]
                cards = listing["data"]["questions"]
                emit("question.list", rc == 0 and question_header(listing, "question.list", anchor)
                     and listing["data"]["count"] == len(cards) == len(QUESTION_STEPS)
                     and {c["id"]: c["reader"] for c in cards} == {k: r for k, (r, _) in QUESTION_STEPS.items()}
                     and all(c["milestone"] == "M1" and c["status"] == "active" and c["modes"] == ["G", "S"]
                             and c["fixture"] == "FIX-SIM-1" for c in cards), execution, ms)
                rc, show, _, execution, ms = client.invoke(op, ["question", "show", "Q-FA-04"],
                                                          "question.show", {}, None)
                card = show["data"]["card"]
                emit("question.show", rc == 0 and question_header(show, "question.show", anchor)
                     and show["data"]["questions_registry_digest"] == registry_digest
                     and card["id"] == "Q-FA-04" and card["milestone"] == "M1" and card["status"] == "active"
                     and card["modes"] == ["G", "S"] and [s["verb"] for s in card["recipe"]] == QUESTION_STEPS["Q-FA-04"][1]
                     and len(registry_digest) == 64 and int(registry_digest, 16) > 0, execution, ms)
                selectors = ["--book", "bk_gas", "--period", "2024-08"]
                question("question.public_only", "Q-FA-01", *selectors, "--account", "254",
                         credential=ci, failure=(7, 306))
                question("question.account", "Q-FA-01", *selectors, "--account", "254",
                         human=("Account 254", "-5600000000 net debit", "3 lines (1 reversing)"))
                question("question.close", "Q-FA-03", *selectors,
                         human=("provisional close incomplete", "1 active", "prover_period_close"))
                finance = question("question.finance", "Q-FA-04", *selectors, "--definition", "metrics@1",
                    human=("EBITDA 1400/1", "DCF 1200/1", "Coverage 12/5", "Leverage 2/1",
                           "Contract revenue change · -73000000", "rate 1422891210", "mdq -1495891210", "days 0"))
                default = question("question.default", "Q-FA-04", *selectors)
                emit("question.same_definition", finance == default, gate="KA-FA-04")
                question("question.unknown_account", "Q-FA-01", *selectors, "--account", "999", failure=(3, 201))
                question("question.wrong_book", "Q-FA-03", "--book", "bk_oil", "--period", "2024-08", failure=(3, 201))
                question("question.wrong_definition", "Q-FA-04", *selectors, "--definition", "metrics@2", failure=(2, 201))
                question("question.mixed_selectors", "Q-FA-03", *selectors, "--account", "254", failure=(2, 201))
                question("question.invalid_month", "Q-FA-03", "--book", "bk_gas", "--period", "2024-13", failure=(2, 201))
                question("question.stale", "Q-FA-03", *selectors, "--as-of", "anc_0000000000009999", failure=(6, 561))
                return
            if name == "restated":
                jan, feb = months[:2]
                check("slot.check", "ending.restated", lambda d:
                      len(d["receipts"]) == 6 and len(d["active_keys"]) == 3
                      and d["ending_rate_base"]["rate_base_cents"] == "27395833333", jan, gate="KA-FA-08")
                check("slot.check", "ending.reapproved", lambda d:
                      [row["regulatory"]["items"]["rga_plant"]["workpaper_digest"]
                       for row in d["receipts"] if "regulatory" in row]
                      == [v["approved_digest"] for v in jan["vintages"]]
                      and d["ending_rate_base"]["previous_workpaper_digest"] == jan["vintages"][1]["approved_digest"],
                      feb, gate="KA-FA-08")
                return
            if name in ("ending", "ending-restart"):
                ordered = sorted(months, key=lambda m: m["period"])
                jan, feb, mar, apr = ordered

                def outcome(step, month, metric):
                    return check("metric.run", step, lambda d: ending_return(d, metric, month),
                                 month, gate="KA-FA-08", metric=metric, definition=METRICS[metric])

                if name == "ending-restart":
                    return outcome("ending.restart", apr, "EarnedEquityReturn")
                for label, month in zip(["jan", "feb", "mar", "apr"], ordered):
                    check("trial-balance.show", f"ending.{label}.balance",
                          lambda d: d["accounts"] == oracle_fold(month, sources).accounts, month, gate="KA-FA-08")
                    for metric in METRICS:
                        result = outcome(f"ending.{label}.{step_name(metric)}", month, metric)
                check("slot.check", "ending.corrections", lambda d:
                      len(d["receipts"]) == 10 and len(d["active_keys"]) == 4
                      and d["capital"]["groups"]["367"]["closing_plant_cents"] == "59962333333"
                      and d["ending_rate_base"]["adit_deduction_cents"] is None
                      and d["regulatory"]["closing_cents"] == "4200000000", feb, gate="KA-FA-08")
                check("close.status", "ending.close", lambda d: d["status"] == "incomplete"
                      and d["capital"]["projects"] == {} and d["capital"]["rates"] is None
                      and "adit" in d["missing_inputs"] and "regulatory_amortization" in d["missing_inputs"]
                      and d["ending_rate_base"]["closing_adit_cents"] == "8400000000", apr, gate="KA-FA-08")
                return result
            if name in ("regulatory", "regulatory-restart"):
                dec, jan, feb, mar, apr, may, jun = sorted(months, key=lambda m: m["period"])
                if name == "regulatory-restart":
                    return check("slot.check", "reg.restart", lambda d: len(d["active_keys"]) == 1, mar)
                check("slot.show", "reg.origin", lambda d:
                      d["receipts"][0]["aram_cents"] == hand["expected"]["aram_cents"]
                      and d["receipts"][0]["regulatory_origin"]["item"] == "rga_aram", dec)
                check("slot.check", "reg.cross_year", lambda d:
                      len(d["active_keys"]) == 2 and len(d["receipts"]) == 4
                      and d["regulatory"]["closing_cents"] == "4200000000"
                      and d["receipts"][-1]["predecessor"] == d["receipts"][-2]["body_digest"], jan)
                check("trial-balance.show", "reg.jan.balance", lambda d:
                      d["accounts"] == oracle_fold(jan, sources).accounts
                      and next(r for r in d["accounts"] if r["account"] == "254") ==
                      dict(account="254", debit_cents="8400000000", credit_cents="12600000000",
                           net_debit_cents="-4200000000"), jan)
                check("close.status", "reg.feb.close", lambda d: d["status"] == "incomplete"
                      and d["tax_workpaper_replayed"] is False and "adit" in d["missing_inputs"]
                      and d["tasks"][8] == dict(task="regulatory_amortization", state="waiting",
                                                reason="prover_period_close"), feb)
                result = check("slot.check", "reg.mar.items", lambda d: len(d["active_keys"]) == 1
                               and len(d["receipts"]) == 1 and d["receipts"][0]["amount_cents"] == "3800000000"
                               and d["regulatory"]["items"]["rga_aram"]["closing_cents"] == "0"
                               and d["regulatory"]["items"]["rga_order"]["closing_cents"] == "4600000000", mar)
                check("trial-balance.show", "reg.mar.balance",
                      lambda d: d["accounts"] == oracle_fold(mar, sources).accounts, mar)
                check("slot.check", "reg.apr.withdraw", lambda d: d["active_keys"] == []
                      and len(d["receipts"]) == 2 and d["receipts"][1]["withdraws"] == d["receipts"][0]["key"]
                      and d["receipts"][0]["regulatory"]["release_cents"] == "2000000000"
                      and d["receipts"][1]["regulatory"]["release_cents"] == "0", apr,
                      human=("approved workpapers 2 · shadow receipts 2 · 0 active",))
                check("trial-balance.explain", "reg.apr.lines", lambda d:
                      [(l["side"], l["amount_cents"], l["reversed"]) for l in d["lines"]]
                      == [("debit", "2000000000", False), ("credit", "2000000000", True)], apr, account="254")
                check("slot.show", "reg.may.zero", lambda d: d["active_keys"] == d["receipts"] == []
                      and d["regulatory"]["items"]["rga_order"]["installment"] == 3
                      and d["regulatory"]["opening_cents"] == d["regulatory"]["closing_cents"] == "4600000000", may,
                      human=("approved workpapers 1 · shadow receipts 0 · 0 active", "new receipts 0 · active 0"))
                check("trial-balance.show", "reg.may.balance", lambda d: d["accounts"] == [], may)
                check("slot.check", "reg.jun.final", lambda d: d["regulatory"]["closing_cents"] == "0"
                      and d["regulatory"]["release_cents"] == "4600000000", jun)
                check("trial-balance.explain", "reg.jun.credit", lambda d:
                      [(r["side"], r["amount_cents"], r["reversed"]) for r in d["lines"]]
                      == [("credit", "4600000000", False)], jun, account="407.4")
                return result
            if name in ("capital", "capital-restart"):
                jan, feb = sorted(months, key=lambda m: m["period"])
                if name == "capital-restart":
                    return check("slot.check", "capital.restart", lambda d: len(d["active_keys"]) == 4,
                                 feb, gate="KA-FA-01")
                vector = public_example("ka_fa_01_s_lt_w")
                mains = public_example("ka_fa_02_mains_m1")
                check("slot.check", "capital.jan.slots", lambda d:
                      len(d["active_keys"]) == 3
                      and d["capital"]["eligible_cwip_cents"] == str(vector["average_cwip_cents"])
                      and d["capital"]["rates"] == dict(sigma="1/5", borrowed="91/2500", equity="24/625")
                      and d["capital"]["borrowed_cents"] == str(vector["expected_borrowed_cents"])
                      and d["capital"]["equity_cents"] == str(vector["expected_equity_cents"])
                      and d["capital"]["groups"]["367"]["study"] == "study_a"
                      and d["capital"]["groups"]["367"]["closing_plant_cents"] == str(mains["closing_plant_cents"])
                      and d["capital"]["groups"]["367"]["closing_reserve_cents"] == "10104166667"
                      and [(r["slot"], r["amount_cents"]) for r in d["receipts"][1:]]
                      == [("close-afudc", "62333333"), ("close-depr", str(mains["expected_depreciation_cents"]))],
                      jan, gate="KA-FA-01")
                check("trial-balance.show", "capital.jan.balance",
                      lambda d: d["accounts"] == oracle_fold(jan).accounts, jan, gate="KA-FA-02")
                check("trial-balance.explain", "capital.jan.projects", lambda d:
                      [(r["project"], r["amount_cents"], r["side"], r["reversed"]) for r in d["lines"]]
                      == [("proj_a", "37400000", "debit", False), ("proj_b", "24933333", "debit", False)],
                      jan, gate="KA-FA-01", account="107")
                check("close.status", "capital.jan.close", lambda d: d["status"] == "incomplete"
                      and d["tasks"][4:7] == [dict(task=task, state="waiting", reason="prover_period_close")
                                             for task in ["in_service", "afudc", "depreciation"]],
                      jan, gate="KA-FA-01")
                result = check("slot.check", "capital.feb.slots", lambda d: len(d["active_keys"]) == 4
                               and len(d["receipts"]) == 10 and d["capital"]["rates"] is None
                               and d["capital"]["eligible_cwip_cents"] == "0"
                               and d["receipts"][3]["amount_cents"] == "5000000"
                               and d["receipts"][8]["withdraws"] == d["receipts"][3]["key"]
                               and d["receipts"][8]["amount_cents"] == "0"
                               and all(r["closing_cwip_cents"] == "0" for r in d["capital"]["projects"].values()),
                               feb, gate="KA-FA-01")
                check("trial-balance.show", "capital.feb.balance",
                      lambda d: d["accounts"] == oracle_fold(feb).accounts, feb, gate="KA-FA-02")
                check("trial-balance.explain", "capital.feb.reserve", lambda d:
                      d["capital"]["groups"]["367"] == dict(
                          study="study_b", effective="2024-02", annual_rate="3/100",
                          opening_plant_cents="50000000000", opening_reserve_cents="10104166667",
                          additions_cents="10162333333", retirements_cents="200000000",
                          removal_cost_cents="30000000", salvage_cents="5000000", depreciation_cents="137452917",
                          closing_plant_cents="59962333333", closing_reserve_cents="10016619584")
                      and len(d["lines"]) == 12 and sum(r["reversed"] for r in d["lines"]) == 4,
                      feb, gate="KA-FA-02", account="108")
                check("trial-balance.explain", "capital.feb.withdraw", lambda d:
                      [(r["side"], r["project"], r["amount_cents"], r["reversed"]) for r in d["lines"]]
                      == [("credit", "proj_b", "5000000", False), ("debit", "proj_b", "5000000", True)],
                      feb, gate="KA-FA-01", account="432")
                return result
            oracle = hand["expected"]
            feb = months[2]
            commands = []

            def read_cut(step, cut, count, *, mismatch=False):
                words = commands[count-1].copy()
                if mismatch:
                    words[words.index("--outbox-digest")+1] = cut["outbox_digest"]
                stderr = bytearray()
                rc, env, _, execution, ms = client.invoke(op, words, "books.slot.show", {}, None, stderr_out=stderr)
                data = env["data"]
                selected = [line for line in stderr.decode("utf-8").splitlines()
                            if line.startswith("Selected workpaper ")]
                ok = (env["verb"] == "books.slot.show" and len(env["flags"]) == 10
                      and all(v is False for v in env["flags"].values()))
                if mismatch:
                    refusal = {k: env["refusal"][k] for k in ("code", "title")}
                    ok = (ok and rc == 6 and env["event"] == "refusal" and not selected
                          and refusal == dict(code="FPLINE-REF-561", title="StaleAnchor")
                          and not {"outbox", "outbox_digest", "station_detail", "receipts",
                                   "active_keys", "outbox_cuts", "fold_digest"}.intersection(data or {}))
                    emit(step, ok, execution, ms, fault="cross_cut", refusal=refusal)
                    return
                out = data["outbox"]
                digest = tl.blake3_hex(encode(out))
                vintages = feb["vintages"][:count]
                chosen = vintages[-1]
                expected = oracle_fold(dict(feb, vintages=vintages))
                ok = (ok and rc == 0 and env["event"] == "result" and env["refusal"] is None
                      and selected == [f'Selected workpaper {chosen["workpaper"]["locator"]} · approval {chosen["approval"]}']
                      and bd_980.matches(slot_schema, data) and "station_detail" not in data
                      and data["package_digest"] == pin and data["world"] == out["world"] == km.WORLD
                      and data["outbox_digest"] == cut["outbox_digest"] == digest
                      and out["fold_digest"] == expected.digest and out["chart_digest"] == expected.chart
                      and out["vintages"][-1]["active_keys"] == expected.active_keys
                      and [(r["digest"], r["recorded"], r["approval"]) for r in out["vintages"]]
                          == [(v["approved_digest"], v["workpaper"]["ledger"], v["approval"]) for v in vintages]
                      and [(r["key"], r["body_digest"], r["predecessor"]) for r in out["documents"]]
                          == [(r["key"], r["body_digest"], r["predecessor"]) for r in expected.receipts])
                evidence["signed_month"] = "blake3:" + digest
                emit(step, ok, execution, ms)
                evidence.pop("signed_month")
                return out

            if name == "restart":
                trial = check("trial-balance.show", "restart", lambda d: trial_matches(d, feb, oracle), feb)
                shown = check("slot.show", "rediscover", lambda d: d == retained, feb, replay=commands)
                exports = [read_cut(f"reexport.{i}", row, i+1) for i, row in enumerate(retained["outbox_cuts"])]
                return trial, shown, exports
            check("book.list", "books", lambda d: d["basis_state"] == "ShadowUncertified"
                  and [(r["book"], r["part"]) for r in d["books"]] == [("bk_gas", "201"), ("bk_oil", "352")])
            for m in months:
                period = m["period"]
                step = "trial." + m["book"] + "." + period.replace("-", "_")
                check("trial-balance.show", step, lambda d: trial_matches(d, m, oracle), m)

            def slot(d):
                old, fresh = d["receipts"]
                year, month = map(int, feb["period"].split("-"))
                date = feb["period"] + "-" + str(calendar.monthrange(year, month)[1])
                key = "fpline1:" + km.WORLD + ":fa.close-adit:bk_gas:GasCo.gas:PM2024-02:g"
                return (old["key"] == key + "0" and fresh["key"] == key + "1"
                        and d["active_keys"] == [fresh["key"]] and fresh["effective_date"] == date
                        and old["predecessor"] == "genesis" and fresh["predecessor"] == old["body_digest"]
                        and [old["workpaper_digest"], fresh["workpaper_digest"]]
                        == [v["approved_digest"] for v in feb["vintages"]]
                        and fresh["debit"] == "282" and fresh["credit"] == "254"
                        and fresh["amount_cents"] == oracle["to_254_cents"]
                        and all(fresh[k] == oracle[k] for k in ("prior_cents", "revised_cents", "aram_cents")))

            shown = check("slot.show", "adit", slot, feb, replay=commands)
            cuts = shown["outbox_cuts"]
            bd_980.mutate(slot_schema, shown, ("outbox_cuts",), ("outbox_cuts", 0, "outbox_digest"))
            exports = [read_cut(f"export.{i}", row, i+1) for i, row in enumerate(cuts)]
            selectors = [dict(outbox_at=v["workpaper"]["ledger"], approved_digest=v["approved_digest"],
                              outbox_digest=tl.blake3_hex(encode(out)))
                         for v, out in zip(feb["vintages"], exports, strict=True)]
            # Check every shared field and independently derive both show-only fields.
            check("slot.check", "check", lambda d: "corrections" not in d and "outbox_cuts" not in d
                  and shown == dict(d, corrections=oracle_fold(feb).corrections, outbox_cuts=selectors), feb)
            read_cut("export.cross_cut", dict(cuts[0], outbox_digest=cuts[1]["outbox_digest"]), 1, mismatch=True)
            check("slot.show", "ordered", lambda d: len(d["receipts"]) == 1
                  and d["receipts"][0]["ordered_cents"] == ["1000000000", "0", "4600000000"]
                  and d["receipts"][0]["policy"] == "pol_order_202403"
                  and "aram_cents" not in d["receipts"][0], months[4])
            check("slot.show", "oil.decrease", lambda d: len(d["receipts"]) == 1
                  and d["receipts"][0]["debit"] == "64" and d["receipts"][0]["credit"] == "671"
                  and d["receipts"][0]["amount_cents"] == "4200", months[7])
            check("trial-balance.explain", "correction", lambda d: d["receipts"] == shown["receipts"]
                  and [(r["source_key"], r["source_workpaper_digest"]) for r in d["lines"]]
                  == [(shown["receipts"][i]["key"], feb["vintages"][i]["approved_digest"]) for i in (0, 0, 1)]
                  and [(r["side"], r["reversed"], r["amount_cents"]) for r in d["lines"]]
                  == [("credit", False, "4200000000"), ("debit", True, "4200000000"),
                      ("credit", False, "5600000000")], feb, account="254")
            check("close.status", "incomplete", lambda d: d["status"] == "incomplete"
                  and readiness_ok(d, missing=True)
                  and [(r["account"], r["before_cents"], r["change_cents"], r["after_cents"])
                       for r in d["corrections"][0]["accounts"]]
                  == [("254", "-4200000000", "-1400000000", "-5600000000"),
                      ("282", "4200000000", "1400000000", "5600000000")]
                  and d["close_run"].startswith("clr_") and len(d["close_run"]) == 68
                  and "prover_period_close" in d["missing_inputs"] and d["stage"] == "provisional"
                  and len(d["tasks"]) == 16 and d["tasks"][10] == dict(
                      task="adit", state="waiting", reason="prover_period_close")
                  and [(r["task"], r["reason"]) for r in d["tasks"] if r["state"] == "deferred"]
                  == [("aro", "M4"), ("gaap_layer", "M3"), ("stamp", "M2")], feb)
            for metric, definition in METRICS.items():
                check("metric.run", "metric." + step_name(metric), lambda d: d["metric"] == metric
                      and d["definition"] == definition and d["rules_version"] == "metrics@1"
                      and [d["numerator"], d["denominator"]] == list(map(str, oracle[metric])),
                      feb, gate="KA-FA-08", metric=metric, definition=definition)
            check("metric.run", "swap", None, feb, fault="basis", gate="KA-FA-08",
                  metric="EarnedEquityReturn", definition=METRICS["ReturnOnRateBase"])
            for metric, (definition, num, den, unit) in FINANCIAL.items():
                check("metric.run", "metric." + step_name(metric), lambda d: d["metric"] == metric
                      and d["definition"] == definition and d["rules_version"] == "metrics@1"
                      and d["unit"] == unit and d["financials"] == financials("2024-05")
                      and "capital_reconciliation" not in d and calculation_ok(d, metric, financials("2024-05"))
                      and [d["numerator"], d["denominator"]] == [str(num), str(den)]
                      and (metric not in ("DCF", "Coverage") or d["capex_rules"] == "capex_class@1"),
                      months[8], gate="KA-FA-08", metric=metric, definition=definition)
            for metric in ("DCF", "Coverage"):
                for issue, idx, code in [("untagged", 10, 521), ("gap", 12, 520)]:
                    check("metric.run", issue + "." + step_name(metric), None, months[idx], fault=issue,
                          gate="KA-FA-08", expected_error=(8, code), metric=metric, definition=FINANCIAL[metric][0])
            check("metric.run", "missing.financials", None, feb, fault="absent",
                  gate="KA-FA-08", expected_error=(3, 201), metric="DCF", definition=FINANCIAL["DCF"][0])
            for case, idx in [("example", 14), ("mix", 16), ("permutation", 24), ("fallback", 18), ("equal", 20)]:
                check("metric-bridge.run", "bridge." + case, lambda d: bridge_matches(d, months[idx]["period"]),
                      months[idx], gate="KA-FA-04")
            check("metric-bridge.run", "bridge.scaled", None, months[22], fault="scaled",
                  gate="KA-FA-04", expected_error=(8, 520))
            for case, period, failure in [("untagged", "2024-06", (8, 521)), ("gap", "2024-07", (8, 520)),
                                          ("missing_bridge", "2024-05", (3, 201))]:
                question("question." + case, "Q-FA-04", "--book", "bk_gas", "--period", period, failure=failure)
            trial = check("trial-balance.show", "repeat", lambda d: trial_matches(d, feb, oracle), feb)
            return trial, shown, exports
        finally:
            km._stop_daemon(proc)

    try:
        if inputs["fixtures"] != PIN or inputs["books_questions"] != QUESTION_PIN:
            raise ValueError("changed hand oracle")
        questions = question_package()
        hand = json.loads(FIXTURE.read_bytes())
        full = package(hand)
        first = run("episode", full)
        again = run("restart", full, retained=first[1])
        emit("identical", first == again)
        run("questions", questions)
        for name, reason in [("pin", "duplicate, oversized or unpinned books replay"),
                             ("scope", "books scope mismatch"),
                             ("amount", "workpaper digest or scope mismatch"),
                             ("stale", "stale workpaper or correction"),
                             ("ledger", "reused workpaper identity, approval or ledger vintage"),
                             ("citation", "missing account witness"),
                             ("shortfall", "invalid rate cut or schedule"),
                             ("ambiguous", "unexpected or missing field")]:
            data = package(hand)
            rows = data["months"][2]["vintages"]
            paper = rows[1]["workpaper"]
            if name == "scope":
                data["world"] = "shp.other"
            if name == "amount":
                paper["tax"]["book_basis_cents"] = "200"
            if name == "stale":
                paper["replaces"] = "1" * 64
            if name == "ledger":
                paper["ledger"] = rows[0]["workpaper"]["ledger"]
            if name == "citation":
                paper["tax"]["credit_citation"] = "unverified"
            if name in ("stale", "ledger", "citation"):
                rows[1] = approve(paper)
            if name in ("shortfall", "ambiguous"):
                ordered = data["months"][4]["vintages"]
                order = ordered[0]["workpaper"]
                if name == "shortfall":
                    order["tax"]["ordered_cents"][-1] = "4599999999"
                else:
                    order["tax"]["reversals_cents"] = hand["gas"]["reversals_cents"]
                ordered[0] = approve(order)
            run(name, data, reason)
        capital = capital_package(hand)
        first = run("capital", capital)
        restarted = run("capital-restart", dict(capital, months=list(reversed(capital["months"]))))
        # Reversing the input array changes the package pin. Each check
        # verifies its own pin, and every projected field must be identical.
        emit("capital.identical", first["package_digest"] != restarted["package_digest"]
             and dict(first, package_digest=restarted["package_digest"]) == restarted, gate="KA-FA-01")
        for name, reason in [
                ("cancelled", "517 AfudcOnCancelledCwip"),
                ("cessation", "517 AfudcOnCancelledCwip"),
                ("milestone", "future construction milestone"),
                ("future", "missing effective depreciation study"),
                ("retroactive", "retrospective depreciation rate change"),
                ("funding", "inconsistent annual AFUDC basis"),
                ("transfer", "in-service amount exceeds CWIP"),
                ("duplicate", "duplicate capital project"),
                ("opening", "CWIP opening or project continuity mismatch"),
                ("reserve", "plant or reserve opening mismatch"),
                ("retirement", "invalid plant or reserve roll-forward"),
                ("group", "missing project plant group"),
                ("omission", "cannot drop capital evidence on correction"),
                ("budget", "516 EntryBudgetExceeded")]:
            run(name, capital_fault(hand, name), reason)
        regulatory = regulatory_package(hand)
        first = run("regulatory", regulatory)
        restarted = run("regulatory-restart", dict(regulatory, months=regulatory["months"][::-1]))
        emit("reg.identical", first["package_digest"] != restarted["package_digest"]
             and dict(first, package_digest=restarted["package_digest"]) == restarted)
        for name, reason in [
                ("uncertain", "unqualified regulatory liability"),
                ("disallowed", "unqualified regulatory liability"),
                ("principal", "expected bounded text"),
                ("fact", "invalid regulatory legal fact"),
                ("start", "unqualified regulatory liability"),
                ("evidence", "invalid digest"),
                ("source_pin", "unknown regulatory source vintage"),
                ("source_locator", "unknown regulatory source vintage"),
                ("stale_release", "stale regulatory release"),
                ("missing_due", "missing scheduled regulatory release"),
                ("zero_gap", "missing scheduled regulatory release"),
                ("outside_schedule", "release outside schedule"),
                ("double_release", "duplicate regulatory release"),
                ("injected_amount", "unexpected or missing field"),
                ("drop_origin", "cannot drop regulatory origin on correction"),
                ("missing_tax", "missing tax recognition or regulatory releases"),
                ("horizon", "regulatory item or schedule horizon changed"),
                ("regression", "regulatory correction drops or regresses a source")]:
            run(name, regulatory_fault(hand, name), reason)
        ending = ending_package(hand)
        first = run("ending", ending)
        restarted = run("ending-restart", dict(ending, months=ending["months"][::-1]))
        emit("ending.identical", first["package_digest"] != restarted["package_digest"]
             and dict(first, package_digest=restarted["package_digest"]) == restarted, gate="KA-FA-08")
        run("restated", restated_ending_package(hand))
        for name, reason in [
                ("base_untracked", "ending rate base requires tracked gas ADIT"),
                ("base_missing", "missing opening ADIT workpaper"),
                ("base_transport", "ending rate base requires transport and fuel policy together"),
                ("base_no_plant", "missing plant for ending rate base"),
                ("base_empty", "missing capital project"),
                ("base_manual", "unexpected or missing field"),
                ("base_zero", "invalid ending rate base or tax history"),
                ("base_overflow", "invalid ending rate base or tax history"),
                ("base_drop", "ending rate base mode changed"),
                ("base_gap", "missing or stale ending base predecessor"),
                ("base_stale", "missing or stale ending base predecessor"),
                ("base_history", "tax policy history changed"),
                ("base_future", "future or retrospective tax policy"),
                ("base_retro", "future or retrospective tax policy"),
                ("base_duplicate", "invalid or reused tax policy"),
                ("base_addendum", "tax regime and addendum disagree"),
                ("base_opening", "remeasurement does not carry prior ADIT"),
                ("base_regression", "ending base correction regresses predecessor")]:
            run(name, ending_fault(hand, name), reason)
    except (OSError, RuntimeError, KeyError, TypeError, ValueError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            emit("launch." + type(exc).__name__.lower(), False, stop=False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
