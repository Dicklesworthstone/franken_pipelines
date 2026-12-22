"""BD-142. Replay fuel valuation, collections, refunds and operating accruals."""
import calendar
from fractions import Fraction
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

import cargo_parent
import bd_1017 as station
from bd126_billing_trueup_refund import ROOT, FIX, meters, km, _rpc, tl, plan, base_ok
from bd142_books import FINANCIAL, FIXTURE, METRICS, PIN, approve, calculation_ok, encode, readiness_ok, return_on_base
from bd142_books import QUESTION_STEPS, adit_schedule, question_failure, question_header

GATE = "KA-FA-03"
FLAGS = ROOT / "registries/flags.toml"


def flags_ok(envelope, names):
    flags = envelope.get("flags")
    return (isinstance(flags, dict) and len(names) == 10 and flags.keys() == names
            and all(value is False for value in flags.values()))


def balance(data, *settled, fuel=(), refunds=(), vintages=None, depreciation=(), releases=(), expenses=()):
    """Independently reconstruct both sides, including every supersession."""
    expected = {}

    def pair(debit, credit, amounts):
        gross, reversed_amount = sum(amounts), sum(amounts[:-1])
        for account, dr, cr in [(debit, gross, reversed_amount), (credit, reversed_amount, gross)]:
            d, c, _ = expected.get(account, (0, 0, 0))
            expected[account] = (d + dr, c + cr, d + dr - c - cr)

    # The preview has one tax entry. Every later vintage repeats that
    # workpaper and replaces any prior revenue summary.
    recognitions = 1 + len(settled) if vintages is None else vintages
    if recognitions:
        pair("282", "254", [5600000000] * recognitions)
    if releases:
        pair("254", "407.4", releases)
    if depreciation:
        pair("403", "108", depreciation)
    for debit, credit, amounts in expenses:
        pair(debit, credit, amounts)
    if settled:
        pair("131", "489.2", settled)
    if refunds:
        pair("496", "229", refunds)
    # Positive credits belong to shippers. A later zero reverses the whole
    # prior deferral. Keep gross sides separate even where tax also uses 254.
    for sign, debit, credit in [(1, "854", "254"), (-1, "182.3", "854")]:
        amounts = [max(sign * n, 0) for n in fuel]
        if any(amounts):
            pair(debit, credit, amounts)
    return data["accounts"] == [
        dict(account=k, debit_cents=str(dr), credit_cents=str(cr), net_debit_cents=str(net))
        for k, (dr, cr, net) in sorted(expected.items())]


def revenue_ok(data, agreements, generation=0, *, usage_generation=None):
    """Rebuild the approved collection from the bill commands, including zero deltas."""
    rows = {}
    for name, (bill, original, changes, paid) in agreements.items():
        adjustment = sum(delta for _, delta in changes)
        total = original + adjustment
        if sum(paid.values()) != total:
            return False
        rows[name] = dict(original_bill=bill["reference"], original_cents=str(original),
                          adjustments=[dict(reference=b["reference"], cas_root=b["cas_root"],
                                            ppa_ref=b["ppa_ref"], delta_cents=str(n)) for b, n in changes],
                          adjustment_cents=str(adjustment), firm_cents="620000000",
                          usage_cents=str(total - 620000000), total_cents=str(total),
                          collections={k: str(v) for k, v in paid.items()})
    amounts = {key: str(sum(int(row[key]) for row in rows.values()))
               for key in ("original_cents", "adjustment_cents", "firm_cents", "usage_cents", "total_cents")}
    generations = {"firm": generation, "usage": generation if usage_generation is None else usage_generation}
    keys = {f"rev-{kind}": f'fpline1:{data["world"]}:fa.rev-{kind}:bk_gas:GasCo.gas:PM2027-03:g{generations[kind]}'
            for kind in ("firm", "usage") if int(amounts[kind + "_cents"])}
    return data.get("transport_revenue") == dict(amounts, by_agreement=rows, active_keys=keys)


def revenue_lines(data, account, amounts):
    """Track each superseded allocation through its reversing leg, in posting order."""
    receipts = {row["key"]: row for row in data["receipts"]}
    expected = []
    generations = {"firm": 0, "usage": 0}
    previous = (0, 0)
    for firm, usage in amounts:
        for kind, n, prior in (("firm", firm, previous[0]), ("usage", usage, previous[1])):
            if not n and not prior:
                continue
            g = generations[kind]
            generations[kind] += 1
            prefix = f'fpline1:{data["world"]}:fa.rev-{kind}:bk_gas:GasCo.gas:PM2027-03:g'
            key = prefix + str(g)
            receipt = receipts[key]
            if receipt["by_agreement_cents"] != {"sa_A": str(n)} or receipt["amount_cents"] != str(n):
                return False
            if g and prior:
                expected.append((key, prefix + str(g-1), True, prior))
            if n:
                expected.append((key, key, False, n))
            elif receipt["withdraws"] != prefix + str(g-1) or {"debit", "credit"}.intersection(receipt):
                return False
        previous = firm, usage
    if any(sum(f":fa.rev-{kind}:" in key for key in receipts) != count
           for kind, count in generations.items()):
        return False
    return (data["account"] == account and len(data["lines"]) == len(expected)
            and all(line["key"] == key and line["source_key"] == source
                    and line["source_workpaper_digest"] == receipts[source]["workpaper_digest"]
                    and line["side"] == ("debit" if (account == "131") != reverse else "credit")
                    and line["reversed"] is reverse and line["amount_cents"] == str(n)
                    and line["by_agreement_cents"] == {"sa_A": str(n)}
                    for line, (key, source, reverse, n) in zip(data["lines"], expected)))


def adjustment_proof(previous, current, origin, changes, window, generation):
    """Rebuild the two March cases from meter, bill and workpaper command results."""
    p = current["workpaper"]
    old = previous["workpaper"]["transport"]["settlement"]
    paid = p["transport"]["settlement"]
    before = int(origin["money_summary"]["minor"])
    delta = sum(n for _, n in changes)
    assert before == sum(int(c["amount_cents"]) for c in old["collections"])
    assert before + delta == sum(int(c["amount_cents"]) for c in paid["collections"])
    suffix = []
    for bill, n in changes:
        admission = dict(point="PT-100", gas_day="2027-03-01", window_pin=window["window_pin"],
                         source_vintage=bill["source_vintage"], receipt=bill["adoption_receipt"])
        suffix.append(dict(reference=bill["reference"], cas_root=bill["cas_root"], delta_cents=str(n),
                           ppa_ref=bill["ppa_ref"], admission=admission))
    money = dict(before_cents=str(before), delta_cents=str(delta), after_cents=str(before + delta))
    row = dict(money, prior_bill=origin["reference"], prior_root=origin["cas_root"], changes=suffix)
    postings = {}
    for slot, amount in [("rev-firm", 0), ("rev-usage", delta)]:
        prefix = f'fpline1:{p["world"]}:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g'
        postings[slot] = dict(key=prefix + str(generation), prior_key=prefix + str(generation - 1),
                              delta_cents=str(amount))
    evidence = dict(money, previous_workpaper_digest=previous["approved_digest"],
                    workpaper_digest=current["approved_digest"], previous_input_digest=old["input_digest"],
                    input_digest=paid["input_digest"], by_agreement={"sa_A": row}, postings=postings)
    return dict(evidence=evidence, delta_digest=tl.blake3_hex(b"fpline.books.adjustment.v1\0" + encode(evidence)))


def adjustment_status(d, vintage, proof):
    """Reconstruct the exact adjustment CloseRun independently of service task order."""
    p = vintage["workpaper"]
    evidence = {"adit": vintage["approved_digest"], "billing": p["transport"]["settlement"]["input_digest"]}
    wire = bytearray(b"fpline.books.close.v1\0bk_gas\x002027-03\0")
    wire += bytes.fromhex(p["ledger"]) + bytes.fromhex(vintage["approved_digest"]) + p["generation"].to_bytes(8, "little")
    wire += bytes.fromhex(p["replaces"]) + b"\x01" + bytes.fromhex(p["replaces"]) + bytes.fromhex(proof["delta_digest"])
    deferred = {"aro": "M4", "gaap_layer": "M3", "stamp": "M2"}
    tasks, missing = [], []
    for task in ("prover_period_close", "tracker_valuation", "billing", "accruals", "in_service", "afudc",
                 "depreciation", "aro", "regulatory_amortization", "refund_provision", "adit", "other_taxes",
                 "gaap_layer", "trial_balance_and_bridge", "metrics_and_regscreen", "stamp"):
        wire += task.encode() + b"\0"
        if task in deferred:
            state, reason = "deferred", deferred[task]
            wire += b"\x02" + reason.encode() + b"\0"
        elif task in evidence:
            state, reason = "waiting", "prover_period_close"
            wire += b"\x01prover_period_close\0" + bytes.fromhex(evidence[task])
        else:
            state, reason = "missing", None
            wire += b"\0"
            missing.append(task)
        tasks.append(dict(task=task, state=state, reason=reason))
    return (d["stage"] == "adjustment" and d["status"] == "incomplete" and d["tasks"] == tasks
            and d["missing_inputs"] == missing and d["task_evidence"] == evidence
            and d["close_run"] == "clr_" + tl.blake3_hex(bytes(wire))
            and d["corrections"][-1]["adjustment_digest"] == proof["delta_digest"]
            and d["adjustment_close"] == proof and d["correction_windows"]["sys_clock"]["finality"] == "provisional"
            and d["transport"]["settlement_state"] == "approved")


def party_lines(data, side):
    """A balanced summary can still put the liability on the wrong shipper."""
    lines = data["lines"]
    return (len(lines) == 2 and len({line["key"] for line in lines}) == 1
            and all(not line["reversed"] and line["side"] == side for line in lines)
            and {line["party"]: line["amount_cents"] for line in lines}
            == {"ship_one": "2000658", "ship_two": "1000329"})


EXPOSURE_TEXT = ("Refund exposure · production amount and payment due date withheld",
                 "TRF-FT-1 · sa_A / ship_one · governing order, day count, payment trigger, calendar, synthetic convention")


def exposure_ok(data, transport, *bills):
    """Check exact original preparation identity, without using a reserve or a quote."""
    expected = []
    for bill in bills:
        if (bill["world"] != data["world"] or bill["production_month"] != "PM2027-03"
                or bill["system"] != "SYS-A" or bill["refund_exposures"] != ["TRF-FT-1"]
                or "adjustment_of" in bill):
            return False
        expected.append(dict(agreement=bill["agreement"], shipper=bill["shipper"], filing="TRF-FT-1",
                             bill=bill["reference"], bill_root=bill["cas_root"],
                             uncertainty=["governing_order", "day_count", "payment_trigger",
                                          "calendar", "synthetic_convention"]))
    # Exact equality excludes illustrative amounts, dates and extra payloads.
    return data.get("refund_exposure") == dict(
        world=data["world"], system="SYS-A", production_month="PM2027-03",
        input_digest=transport["input_digest"], production_amount="withheld", payment_due="withheld",
        claims=sorted(expected, key=lambda row: (row["agreement"], row["filing"])))


def reserve_ok(data, items, generation=0):
    """Independent March close oracle, excluding April's additional interest."""
    parties = {}
    for agreement, shipper, principal, interest in (
            ("sa_A", "ship_one", "2000000", "658"), ("sa_split", "ship_two", "1000000", "329")):
        if agreement not in items:
            continue
        row = items[agreement]
        amount = dict(principal_cents=principal, interest_cents=interest, total_cents=str(int(principal) + int(interest)))
        if row != dict(amount, shipper=shipper, through="2027-03-31", method="synthetic_act_365_inclusive",
                       filing="TRF-FT-1", bill_root=row["bill_root"]):
            return False
        parties[shipper] = dict(amount, agreements={agreement: row})
    if len(items) != len(parties):
        return False
    prefix = f'fpline1:{data["world"]}:fa.close-refund:bk_gas:GasCo.gas:PM2027-03:g'
    totals = {field: str(sum(int(v[field]) for v in parties.values()))
              for field in ("principal_cents", "interest_cents", "total_cents")}
    expected = dict(totals, state="accrued" if items else "withdrawn", through="2027-03-31",
                    key=prefix + str(generation), workpaper_digest=data["workpaper_digest"], by_shipper=parties)
    return data.get("refund_reserve") == expected


def reserve_question(data, account, trial, detail):
    reserve = trial["refund_reserve"]
    net = int(reserve["total_cents"]) * (-1 if account == "229" else 1)
    return (data["question_id"] == "Q-FA-01" and data["steps_executed"] == len(data["steps"]) == 2
            and data["steps"][0]["envelope"]["data"] == trial and data["steps"][1]["envelope"]["data"] == detail
            and data["refund_reserve"] == detail["refund_reserve"] == reserve
            and data["refund_exposure"] == detail["refund_exposure"] == trial["refund_exposure"]
            and data["account_balance"]["account"] == account and data["account_balance"]["net_debit_cents"] == str(net)
            and data["register_lines"] == len(detail["lines"])
            and data["reversal_lines"] == sum(line["reversed"] for line in detail["lines"]))


def valuation(cut, true_up, **changes):
    doc = dict(system="SYS-A", period="2027-03", tracker="trk_billing", clause="fuel-reset-1",
               true_up_root=true_up["cas_root"], kind="compressor_fuel", source="idx_march",
               cents_per_dth="1301/4", accounts=["18 CFR Part 201 Account " + code for code in
                   (["182.3", "854"] if int(true_up["closing_dth"]) < 0 else ["854", "254"])])
    doc.update(changes)
    return dict(anchor=cut["anchor"], input_digest=cut["input_digest"],
                prices=[dict(document=doc, digest=tl.blake3_hex(encode(doc)))])


def through_april(shared):
    """March's shared credit opens April, with the same meter and both contracts."""
    series = json.loads(encode(shared))
    for agreement in shared["billing"]["agreements"]:
        series["billing"]["agreements"].append(dict(
            agreement, month="PM2027-04", first="2027-04-01", last="2027-04-30", fuel="1/50",
            determinant=dict(agreement["determinant"], month="PM2027-04")))
    series["billing"]["trackers"].append(dict(
        shared["billing"]["trackers"][0], period="PM2027-04", opening="130200", forecast_cost="418200",
        forecast_basis="14400000", actual_basis="14400000", actual_cost="450000", filed="1/50",
        due="2027-05-20", evaluated="2027-05-10"))
    return series


def gas_capital():
    funding = dict(year=2027, source="fund_annual", equity_source="roe_order", cessation_window_months=3,
                   short_term_debt_cents="2000000000", short_term_rate="1/20",
                   long_term_debt_cents="60000000000", long_term_rate="11/200",
                   preferred_stock_cents="0", preferred_rate="0",
                   common_equity_cents="40000000000", common_equity_rate="3/25")
    group = dict(account="367", opening_plant_cents="50000000000", opening_reserve_cents="10000000000",
                 retirements_cents="0", removal_cost_cents="0", salvage_cents="0",
                 studies=[dict(source="study_mains", effective="2027-01", annual_rate="3/100")])
    return dict(funding=funding, projects=[], groups=[group], timing="first_of_month")


def with_ending_base(row):
    """Use the actual transport cut from this run and a synthetic in-service plant."""
    origin = dict(item="rga_plant", principal="synthetic_controller", recovery_state="Probable",
                  origin_lf="lf_" + tl.blake3_hex(b"gas ARAM"), evidence=tl.blake3_hex(b"gas recovery"),
                  start="2027-04")
    basis = dict(previous_workpaper_digest=None, working_capital_cents="1500000000",
                 include_fuel_policy="pol_fuel_deferrals",
                 tax_policies=[dict(effective="2027-03", policy="pol_corp", regime="Corporate", addendum=None)])
    return approve(dict(row["workpaper"], regulatory_origin=origin,
                        capital=gas_capital(),
                        returns=dict(income_cents="2000000000", debt_return_cents="500000000",
                                     equity_bps=5000, ending_rate_base=basis)))


def station_vintage(row, daily, prior=None, *, anchor=None):
    """Use the actual March 1 tickets from close_month in the operating workpaper."""
    paper = row["workpaper"]
    _, root, _ = station.package("baseline", meters.DAY)
    price = paper["transport"].get("tracker_valuation")
    root.update(anchor=anchor or price["anchor"], due="2027-04-15")
    root["fleet"][0].update(boundary="sys_clock", tracker="trk_billing")
    window = root["windows"][0]
    window.update(closing=str(int(window["opening"]) + daily[3]), purchased_gas="100",
                  source=station.h("March 1 compressor log"))
    observations = {}
    for axis, (role, value) in enumerate(zip(station.AXES, daily, strict=True)):
        claim = meters.V0 if axis == 0 else f"clm_day1_axis{axis}"
        window["meters"][role]["claim"] = claim
        observations[claim] = value
    expected, controls = station.oracle(root, observations)
    if (expected["station"]["boundaries"]["sys_clock"]["unallocated"] != "0"
            or expected["station_expenses"]["fleet"]["retained_value"] != "5960000"
            or expected["expense"] != "41552"):
        raise ValueError("unexpected March 1 station inputs")
    approval = station.approval(paper["period"], root, [], paper["generation"], expected, controls)
    costs = approval["paper"]["operating_accruals"]
    costs["income_before_cents"] = "2000100000"
    returns = dict(paper["returns"], income_cents=str(2000000000 - int(expected["expense"])))
    return approve(dict(paper, station_windows=root, operating_accruals=costs, returns=returns,
                        replaces=prior["approved_digest"] if prior else None))


def station_balance(data, row, fuel, *, settled=(), refunds=()):
    # Include gross reversals of unchanged invoices when only the index changes.
    n = len(fuel)
    expenses = [(dr, cr, [amount] * n) for dr, cr, amount in [
        ("854", "232", 40000), ("855", "232", 2), ("853", "242", 1000),
        ("864", "232", 500), ("923", "232", 50)]]
    costs = data["operating_accruals"]
    return (costs["expense_cents"] == "41552" and costs["income_cents"] == "1999958448"
            and ending_ok(data, row, fuel[-1])
            and balance(data, *settled, fuel=fuel, refunds=refunds, vintages=n,
                        depreciation=[125000000] * n, expenses=expenses))


def april_workpaper(prior, price):
    march = prior["workpaper"]
    basis = dict(march["returns"]["ending_rate_base"], previous_workpaper_digest=prior["approved_digest"])
    group = dict(march["capital"]["groups"][0], opening_reserve_cents="10125000000")
    release = dict(item="rga_plant", workpaper=march["locator"], workpaper_digest=prior["approved_digest"])
    april = dict(march, period="2027-04", locator="wkp_april", ledger=tl.blake3_hex(b"April"), tax=None,
                 regulatory_releases=[release], capital=dict(march["capital"], groups=[group]),
                 returns=dict(march["returns"], ending_rate_base=basis))
    april.pop("regulatory_origin")
    if price is None:
        # Omit both halves of the link to check the cross-month guard.
        basis.pop("include_fuel_policy")
        april.pop("transport")
    else:
        april["transport"] = dict(march["transport"], tracker_valuation=price)
    return approve(april)


def ending_ok(data, row, fuel, metric=None):
    """A positive tracker credit is owed to shippers. Each value is a closing position."""
    p = row["workpaper"]
    price = p["transport"]["tracker_valuation"]
    # $500M plant, $100M reserve, $1.25M March depreciation, $84M ADIT,
    # $56M still owed to customers and $15M working capital.
    april = p["period"] == "2027-04"
    total = (28650000000 if april else 27375000000) - fuel
    excess = "4200000000" if april else "5600000000"
    previous = p["returns"]["ending_rate_base"]["previous_workpaper_digest"] if april else None
    expected = dict(previous_workpaper_digest=previous,
                    tax_policy=dict(effective="2027-03", policy="pol_corp", regime="Corporate", addendum=None),
                    gross_plant_cents="50000000000", reserve_cents="10250000000" if april else "10125000000",
                    net_plant_cents="39750000000" if april else "39875000000",
                    opening_adit_cents="8400000000" if april else "14000000000", closing_adit_cents="8400000000",
                    adit_deduction_cents="8400000000", excess_adit_cents=excess,
                    working_capital_cents="1500000000", rate_base_cents=str(total),
                    fuel=dict(system="SYS-A", policy="pol_fuel_deferrals", valuation_digest=tl.blake3_hex(encode(price)),
                              asset_cents=str(max(0, -fuel)), liability_cents=str(max(0, fuel))))
    scope = "transport+capital+close-regamort" if april else "close-adit+transport+capital"
    if "operating_accruals" in p:
        scope += "+operating_accruals"
    return (data["workpaper_digest"] == row["approved_digest"] and data["workpaper"] == p["locator"]
            and data["period"] == p["period"]
            and data["scope_kind"] == scope
            and data["excess_adit"] == dict(opening_cents="5600000000" if april else "0",
                                            recognized_cents="0" if april else "5600000000",
                                            released_cents="1400000000" if april else "0",
                                            closing_cents=excess, closing_by_item_cents={"rga_plant": excess})
            and data["ending_rate_base"] == expected
            and (metric is None or return_on_base(data, metric, total)))


def cost_item(doc):
    return dict(document=doc, digest=tl.blake3_hex(encode(doc)))


def operating_paper(row, prior=None, *, tax=True):
    """Two work orders in one posting, separate A&G bill, both payroll ties."""
    def item(name, kind, party, center, **amount):
        evidence = name + (" revised" if prior and name == "wo_a" else "")
        day = {"time_a": "01", "time_b": "01", "levy_march": "30",
               "wo_a": "22" if prior else "15"}.get(name, "15")
        return cost_item(dict(id=name, kind=kind, party=party, cost_center=center,
                              date="2027-03-31", due=f"2027-04-{day}",
                              source_digest=tl.blake3_hex(evidence.encode()), **amount))

    items = [
        item("wo_b", "compressor_maintenance", "vendor_parts", "cc_station", invoice_cents="2000"),
        item("wo_a", "compressor_maintenance", "vendor_parts", "cc_station", invoice_cents="9500" if prior else "10000"),
        item("bill", "professional_services", "vendor_audit", "cc_office", invoice_cents="8000"),
        item("time_a", "compressor_payroll", "staff_a", "cc_station", hourly_cents="3003", minutes=30),
        item("time_b", "admin_payroll", "staff_b", "cc_office", hourly_cents="3001", minutes=30),
    ]
    controls = {"om-transmission": "11500" if prior else "12000", "om-ag": "8000", "payroll-accrual": "3002"}
    if tax:
        # Half-even cumulative March 30,002 less February 20,001.
        items.append(item("levy_march", "ad_valorem", "county", "cc_station",
                          assessment="parcel_a", annual_net_levy_cents="120006"))
        controls["close-advalorem"] = "10001"
    costs = dict(policy="pol_gas_operations_v1", income_before_cents="2500000000", income_tax_cents="500000000",
                 other_tax_scope="ad_valorem_only" if tax else None, controls=controls, items=items)
    income = 2000000000 - sum(map(int, controls.values()))
    # Income before this schedule already includes the depreciation charge.
    # The fixed tax provision is a separate approved workpaper input.
    operating = str(income + 500000000)
    financials = dict(operating_income_cents=operating, da_cents="125000000", adjustments=[], capex=[],
                      cash_interest_cents="500000000", cash_taxes_cents="500000000", preferred_cents="0",
                      nci_cents="0", dcf_items=[], declared_cents="1000000000", debt_cents="60000000000",
                      ltm_adjusted_cents="31500000000", ebit_cents=operating, tax_bps=2000,
                      average_invested_cents="100000000000", reported_dcf_cents=None)
    p = row["workpaper"]
    return approve(dict(p, operating_accruals=costs, financials=financials,
                        replaces=prior["approved_digest"] if prior else None,
                        returns=dict(p["returns"], income_cents=str(income))))


def operating_package(world=km.WORLD):
    """A standalone shadow-operator example with an externally supplied rate base."""
    if tl.blake3_file(str(FIXTURE)) != PIN:
        raise ValueError("unexpected tax fixture")
    gas = json.loads(FIXTURE.read_bytes())["gas"]
    vintages = []
    for generation in (0, 1):
        stem = f"march_costs_{generation}"
        row = dict(world=world, locator="wkp_" + stem, policy="pol_gas_operations_v1",
                   ledger=tl.blake3_hex(stem.encode()), generation=generation,
                   period="2027-03", book="bk_gas", tax=gas,
                   returns=dict(rate_base_cents="27375000000", equity_bps=5000, debt_return_cents="500000000"))
        vintages.append(operating_paper(dict(workpaper=row), vintages[0] if generation else None))
    return dict(schema="fpline.books-replay/1", world=world,
                months=[dict(book="bk_gas", period="2027-03", vintages=vintages)])


def capital_metrics_package(world=km.WORLD, *, withdraw=False):
    """Two gas projects placed in March. The correction shifts $200k to growth."""
    package = operating_package(world)
    month = package["months"][0]
    vintages = []
    for i, row in enumerate(month["vintages"]):
        p = row["workpaper"]
        capital = gas_capital()
        capex = []
        cancelled = i == 1 and withdraw
        if not cancelled:
            for name, amount, kind, evidence in [
                ("mains", (80000000, 60000000)[i], "existing_service", "wo_mains"),
                ("extension", (120000000, 140000000)[i], "incremental_capacity", "cert_extension"),
            ]:
                capital["projects"].append(dict(project=name, account="367", opening_cwip_cents="0",
                    cash_additions_cents=str(amount), in_service_cents=str(amount),
                    state="active", last_milestone="2027-03"))
                capex.append(dict(project=name, amount_cents=str(amount),
                    qualification=dict(rules="capex_class@1", kind=kind, evidence=evidence)))
        # 3% annually on the opening and closing average. The operating
        # package already reflects depreciation on the opening plant.
        extra = 0 if cancelled else 250000
        costs, returns, fin = p["operating_accruals"], p["returns"], p["financials"]
        operating = str(int(fin["operating_income_cents"]) - extra)
        reported = 1624967497 if cancelled else (1544966997, 1564967497)[i]
        vintages.append(approve(dict(p, capital=capital,
            replaces=vintages[0]["approved_digest"] if i else None,
            operating_accruals=dict(costs, income_before_cents=str(2500000000 - extra)),
            returns=dict(returns, income_cents=str(int(returns["income_cents"]) - extra)),
            financials=dict(fin, capex=capex[::-1], da_cents=str(125000000 + extra),
                            operating_income_cents=operating, ebit_cents=operating,
                            reported_dcf_cents=str(reported)))))
    month["vintages"] = vintages
    return package


def plant_key(row, slot):
    p = row["workpaper"]
    return f"fpline1:{p['world']}:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g{p['generation']}"


def movement(account, before, after, allocations=()):
    return dict(account=account, before_cents=str(before), change_cents=str(after - before),
                after_cents=str(after), allocations=[dict(dimensions=dims, change_cents=str(amount))
                                                    for dims, amount in allocations])


def plant_history_ok(data, rows, withdrawn=False):
    first, last = rows
    p = last["workpaper"]
    slots = ("close-adit", "capex", "inservice", "close-depr", "om-transmission", "om-ag",
             "payroll-accrual", "close-advalorem")
    postings = [dict(key=plant_key(last, slot), prior_key=plant_key(first, slot),
                     action="withdraw" if withdrawn and slot in ("capex", "inservice") else "replace")
                for slot in slots]
    dims = dict(party="vendor_parts", cost_center="cc_station")
    # Both projects moved entirely into service. Account 107 clears even
    # within each project. Accounts 101 and 131 retain opposing allocations.
    changes = {"extension": -120000000, "mains": -80000000} if withdrawn else {
        "extension": 20000000, "mains": -20000000}
    remaining = 0 if withdrawn else 200000000
    accounts = [
        movement("101", 200000000, remaining, [(dict(project=k), v) for k, v in changes.items()]),
        movement("131", -200000000, -remaining, [(dict(project=k), -v) for k, v in changes.items()]),
        movement("232", -20000, -19500, [(dims, 500)]),
        movement("864", 12000, 11500, [(dims, -500)]),
    ]
    if withdrawn:
        accounts += [movement("108", -125250000, -125000000), movement("403", 125250000, 125000000)]
    return data["corrections"] == [dict(generation=1, workpaper=p["locator"], workpaper_digest=last["approved_digest"],
        replaces=first["approved_digest"], approval=last["approval"], ledger=p["ledger"], postings=postings,
        accounts=sorted(accounts, key=lambda a: a["account"]))]


def billing_input(preview):
    fields = ("world", "system", "production_month", "meter_plan_digest", "agreements", "boundaries", "eligible")
    return {k: preview["transport"][k] for k in fields}


def settlement_matches(cut, preview, tender):
    """Match the retained billing cut and each receipt to independent CLI inputs."""
    source = billing_input(preview)
    return (tl.blake3_hex(encode(source)) == tender["input_digest"] == cut["billing"]["input"]
            and cut["settlement_inputs"] == {"billing": source, "collections": tender["collections"]})


def refund_cut(cut, originals):
    """Replay the single-chunk bill commitment from the tariff CLI reply."""
    bills = cut.get("refund_bills", {})
    if bills.keys() != originals.keys():
        return False
    total = 0
    for agreement, original in originals.items():
        record = {k: v for k, v in original.items() if k not in ("effect_id", "effect_digest", "cas_root")}
        raw = encode(record)
        leaf = b"fpline.cas.v1.leaf\0" + bytes(4) + len(raw).to_bytes(4, "little") + bytes.fromhex(tl.blake3_hex(raw))
        if bills[agreement] != record or tl.blake3_hex(leaf) != original["cas_root"]:
            return False
        amount = record["refund_provision"]
        if int(amount["principal_cents"]) + int(amount["interest_cents"]) != int(amount["total_cents"]):
            return False
        total += int(amount["total_cents"])
    return cut["transport"]["close-refund"] == str(total)


def priced_cut(data, papers, true_up, amounts, preview):
    """Compare signed prices with the approved papers and retained true-up."""
    cuts = data["outbox"]["vintages"]
    original = billing_input(preview)
    pin = tl.blake3_hex(encode(original))
    if len(cuts) != len(papers) or len(cuts) != len(amounts):
        return False
    for cut, signed, cents in zip(cuts, papers, amounts, strict=True):
        if cut["digest"] != signed["approved_digest"]:
            return False
        if ("settlement_inputs" in cut) != (signed["workpaper"]["transport"]["settlement"] is not None):
            return False
        if cents is None:
            if "tracker_inputs" in cut or "tracker_billing" in cut:
                return False
            continue
        price = signed["workpaper"]["transport"]["tracker_valuation"]
        if "settlement_inputs" in cut:
            if "tracker_billing" in cut or cut["settlement_inputs"]["billing"] != original:
                return False
        elif cut.get("tracker_billing") != original:
            return False
        if not (pin == price["input_digest"] == cut["billing"]["input"]
                and all(row["true_up"]["closing_dth"] == true_up["closing_dth"]
                        and row["true_up"]["cas_root"] == true_up["cas_root"] for row in original["agreements"])):
            return False
        source = price["prices"][0]
        doc = source["document"]
        if (doc["true_up_root"] != true_up["cas_root"]
                or round(Fraction(true_up["closing_dth"]) * Fraction(doc["cents_per_dth"])) != cents):
            return False
        expected = dict(boundary="sys_clock", opening_dth=true_up["opening_dth"], closing_dth=true_up["closing_dth"],
                        document=doc, document_digest=source["digest"], rounding="half_even", amount_cents=str(abs(cents)))
        if (cut["tracker_inputs"] != [expected]
                or cut["transport"]["close-tracker"] != {"sys_clock": str(abs(cents))}):
            return False
    return True


def tracker_history_ok(data, rows):
    # Workpaper g1 posts tracker g0. After the withdrawal, the next
    # generation posts fresh with no live predecessor.
    if len(data["corrections"]) != 3:
        return False
    for i, (r, action) in enumerate(zip(data["corrections"], ("post", "withdraw", "post")), 1):
        before, after = (42347550, 0) if i == 2 else (0, 42347550)
        if (r["workpaper_digest"] != rows[i]["approved_digest"] or r["replaces"] != rows[i-1]["approved_digest"]
                or r["generation"] != i or r["accounts"] != [movement("254", -5600000000-before, -5600000000-after),
                                                             movement("854", before, after)]):
            return False
        tax, tracker = r["postings"]
        if (tax != dict(key=plant_key(rows[i], "close-adit"), action="replace", prior_key=plant_key(rows[i-1], "close-adit"))
                or tracker["action"] != action or ":fa.close-tracker:" not in tracker["key"]
                or not tracker["key"].endswith(f":g{i-1}")
                or tracker["prior_key"] != (data["corrections"][0]["postings"][1]["key"] if i == 2 else None)):
            return False
    return True


def plant_metric_ok(d, row, metric, *, withdrawn=False):
    p = row["workpaper"]
    i = p["generation"]
    link = dict(depreciation_key=plant_key(row, "close-depr"),
                depreciation_cents="125000000" if withdrawn else "125250000")
    expected = Fraction((2624966997, 2624967497)[i])
    if metric in ("DCF", "Coverage"):
        if d["capex_rules"] != "capex_class@1":
            return False
        maintenance = 0 if withdrawn else (80000000, 60000000)[i]
        growth = 0 if withdrawn else (120000000, 140000000)[i]
        link.update(capex_key=None if withdrawn else plant_key(row, "capex"),
                    maintenance_cents=str(maintenance), growth_cents=str(growth),
                    projects={} if withdrawn else {
                        "mains": {"class": "maintenance", "cash_additions_cents": str(maintenance)},
                        "extension": {"class": "growth", "cash_additions_cents": str(growth)}})
        expected -= 1000000000 + maintenance
        if metric == "Coverage":
            expected /= 1000000000
    definition, _, _, unit = FINANCIAL[metric]
    return (d["metric"] == metric and d["definition"] == definition and d["unit"] == unit
            and d["rules_version"] == "metrics@1" and d["financials"] == p["financials"]
            and d["capital_reconciliation"] == link
            and calculation_ok(d, metric, p["financials"])
            and (d["numerator"], d["denominator"]) == (str(expected.numerator), str(expected.denominator)))


def plant_slots_ok(d, rows, *, withdrawn=False):
    if len(d["receipts"]) != 16 or len(d["active_keys"]) != (6 if withdrawn else 8):
        return False
    for slot in ("capex", "inservice", "close-depr"):
        receipts = [r for r in d["receipts"] if r.get("slot") == slot]
        if len(receipts) != 2:
            return False
        for i, (r, row) in enumerate(zip(receipts, rows)):
            key = plant_key(row, slot)
            active = i == 1 and (slot == "close-depr" or not withdrawn)
            dep = 125000000 if withdrawn and i else 125250000
            amount = dep if slot == "close-depr" else (0 if withdrawn and i else 200000000)
            if (r["key"] != key or r["workpaper_digest"] != row["approved_digest"]
                    or (key in d["active_keys"]) != active or r["amount_cents"] != str(amount)):
                return False
            if i and r.get("supersedes" if active else "withdraws") != plant_key(rows[0], slot):
                return False
            if slot == "capex":
                legs = [(p["project"], account, side, p["cash_additions_cents"])
                        for p in row["workpaper"]["capital"]["projects"]
                        for account, side in [("107", "debit"), ("131", "credit")]]
                if sorted(legs) != sorted((l["project"], l["account"], l["side"], l["amount_cents"])
                                          for l in r.get("legs", [])):
                    return False
    return True


def plant_lines_ok(d, rows, account):
    """The reversal is under g1 but the amount and approval must trace to g0."""
    slot = "capex" if account == "131" else "close-depr"
    expected = []
    for generation, source, reversed_line in [(0, 0, False), (1, 0, True), (1, 1, False)]:
        p = rows[source]["workpaper"]
        amounts = ([(r["project"], r["cash_additions_cents"]) for r in p["capital"]["projects"]]
                   if account == "131" else [(None, p["financials"]["da_cents"])])
        side = "debit" if (account == "403") != reversed_line else "credit"
        for project, amount in amounts:
            expected.append((plant_key(rows[generation], slot), plant_key(rows[source], slot),
                             rows[source]["approved_digest"], reversed_line, project, amount, side))
    return d["account"] == account and sorted(expected) == sorted(
        (r["key"], r["source_key"], r["source_workpaper_digest"], r["reversed"],
         r.get("project"), r["amount_cents"], r["side"]) for r in d["lines"])


REMOVAL = "CostOfRemovalReclass"
REASONS = ROOT / "registries/basis_reasons.toml"


def gaap_schedule(row, *, linked):
    """Hand-transcribed comparison. Neither receipts nor a FERC response are inputs."""
    p = row["workpaper"]
    amounts = {"282": 5600000000, "254": -5600500000, "403": 125000000, "108": -124500000,
               "864": 11500, "923": 8000, "232": -19500, "853": 1502, "920": 1500, "242": -3002,
               "408.1": 10001, "236": -10001}
    if linked:
        amounts.update({"254": -3600500000, "407.4": -2000000000, "864": 12000, "232": -20000,
                        "131": 634880000, "489.2": -634880000, "182.3": 93164610, "854": -93164610,
                        "496": 2000658, "229": -2000658})
    assert sum(amounts.values()) == 0
    label = b"linked" if linked else b"corrected"
    return cost_item(dict(book=p["book"], period=p["period"], ledger=p["ledger"],
                          policy="pol_gas_presentation_v1", reviewer="synthetic_reviewer",
                          approval="approval_gaap_march", workpaper_digest=row["approved_digest"],
                          source_digest=tl.blake3_hex(label + b" synthetic GAAP activity"),
                          accounts=[dict(account=k, net_debit_cents=str(v)) for k, v in amounts.items()],
                          adjustments=[dict(reason=REMOVAL, amount_cents="500000",
                                            source_digest=tl.blake3_hex(label + b" removal allowance"))]))


def basis_package(world=km.WORLD):
    """Generate an offline, corrected gas month with a separate presentation schedule."""
    package = operating_package(world)
    month = package["months"][0]
    vintages = []
    for row in month["vintages"]:
        capital = with_ending_base(row)["workpaper"]["capital"]
        previous = vintages[-1]["approved_digest"] if vintages else None
        vintages.append(approve(dict(row["workpaper"], replaces=previous, capital=capital)))
    month.update(vintages=vintages, basis_bridge=gaap_schedule(vintages[-1], linked=False))
    return package


def paired_periods(first):
    """February closes at March's opening reserve and ADIT. Its entire excess is due in March."""
    p = first["workpaper"]
    base = p["returns"]["ending_rate_base"]
    policies = [dict(base["tax_policies"][0], effective="2027-02")]
    group = dict(p["capital"]["groups"][0], opening_reserve_cents="9875000000")
    origin = dict(p["regulatory_origin"], item="rga_feb", origin_lf="lf_" + tl.blake3_hex(b"february ARAM"),
                  evidence=tl.blake3_hex(b"february recovery"), start="2027-03")
    opening = dict(previous_workpaper_digest=None, working_capital_cents="1500000000", tax_policies=policies)
    feb = approve(dict(book=p["book"], world=p["world"], period="2027-02", locator="wkp_feb", policy="pol_feb",
                       ledger=tl.blake3_hex(b"february ledger"), generation=0, replaces=None,
                       tax=dict(p["tax"], old_bps=4000, new_bps=3500, reversals_cents=["40000000000"]),
                       regulatory_origin=origin, capital=dict(p["capital"], groups=[group]),
                       returns=dict(p["returns"], ending_rate_base=opening)))
    release = dict(item="rga_feb", workpaper="wkp_feb", workpaper_digest=feb["approved_digest"])
    current = dict(base, previous_workpaper_digest=feb["approved_digest"], tax_policies=policies)
    march = approve(dict(p, regulatory_releases=[release], returns=dict(p["returns"], ending_rate_base=current)))
    return feb, march


def basis_ok(data, comparison, gross=None):
    doc = comparison["document"]
    expected = {k: doc[k] for k in ("policy", "workpaper_digest", "reviewer", "approval", "source_digest")}
    expected.update(digest=comparison["digest"], fold_digest=data["fold_digest"],
                    reasons_digest=tl.blake3_hex(REASONS.read_bytes()))
    if gross is None:
        expected.update(status="unreconciled", refusal="FPLINE-REF-514",
                        first_difference=dict(kind="unexplained_movement", account="864"))
    else:
        rows = []
        for r in sorted(doc["accounts"], key=lambda x: x["account"]):
            account = r["account"]
            change = {"108": 500000, "254": -500000}.get(account, 0) if doc["adjustments"] else 0
            rows.append(dict(account=account, ferc_net_debit_cents=str(int(r["net_debit_cents"]) - change),
                             adjustments={REMOVAL: str(change)} if change else {},
                             gaap_net_debit_cents=r["net_debit_cents"]))
        expected.update(status="reconciled", gross_debit_cents=str(gross), gross_credit_cents=str(gross),
                        accounts=rows, adjustments=doc["adjustments"])
    return data["workpaper_digest"] == doc["workpaper_digest"] and data["basis_bridge"] == expected


def linked_close(data, reconciled):
    names = ["prover_period_close", "tracker_valuation", "billing", "accruals", "in_service", "afudc",
             "depreciation", "aro", "regulatory_amortization", "refund_provision", "adit", "other_taxes",
             "gaap_layer", "trial_balance_and_bridge", "metrics_and_regscreen", "stamp"]
    deferred = {"aro": "M4", "gaap_layer": "M3", "stamp": "M2"}
    missing = names[14:15] if reconciled else names[13:15]
    tasks = [dict(task=k, reason=deferred.get(k),
                  state="deferred" if k in deferred else "missing" if k in missing else "complete") for k in names]
    return (data["tasks"] == tasks and data["missing_inputs"] == missing and data["status"] == "incomplete"
            and readiness_ok(data) and data["corrections"] == []
            and data["stage"] == "provisional" and data["tax_workpaper_replayed"] is True
            and data["excess_adit"] == dict(opening_cents="2000000000", recognized_cents="5600000000",
                                            released_cents="2000000000", closing_cents="5600000000",
                                            closing_by_item_cents={"rga_feb": "0", "rga_plant": "5600000000"}))


def april_costs(march):
    """A new set of unpaid items and the same annual property assessment."""
    p = march["workpaper"]
    rows = []
    for item in p["operating_accruals"]["items"]:
        name = "april_" + item["document"]["id"]
        rows.append(cost_item(dict(item["document"], id=name, source_digest=tl.blake3_hex(name.encode()),
                                   date="2027-04-30", due="2027-05-15")))
    # April 40,002 less March 30,002. Use a distinct synthetic tax cohort.
    controls = dict(p["operating_accruals"]["controls"], **{"close-advalorem": "10000"})
    return approve(dict(p, generation=0, replaces=None, period="2027-04", ledger=tl.blake3_hex(b"April costs"),
                        locator="wkp_april_costs", policy="pol_april_gas",
                        operating_accruals=dict(p["operating_accruals"], items=rows, controls=controls),
                        financials=dict(p["financials"], operating_income_cents="2499967498", ebit_cents="2499967498"),
                        returns=dict(p["returns"], income_cents="1999967498")))


def amended_item(paper, index, **changes):
    costs = paper["workpaper"]["operating_accruals"]
    items = list(costs["items"])
    items[index] = cost_item(dict(items[index]["document"], **changes))
    return amended_costs(paper, items=items)


def amended_costs(paper, **changes):
    p = paper["workpaper"]
    return approve(dict(p, operating_accruals=dict(p["operating_accruals"], **changes)))


def payables(d, *, revised=False, tax=True, account=None, moved=False):
    """Pin dates and allocation independently of the generated workpaper and register."""
    def due(day, slot, party, center, cents, *ids):
        key = f"fpline1:{d['world']}:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g{int(revised)}"
        return dict(due="2027-04-" + day, party=party, cost_center="cc_" + center,
                    source_key=key, amount_cents=str(cents), items=list(ids))

    vendor = "om-transmission", "vendor_parts", "station"
    bills = [due("15", "om-ag", "vendor_audit", "office", 8000, "bill")]
    if revised:
        bills.append(due("15", *vendor, 2000, "wo_b"))
        bills.append(due("22", *vendor, 9500, "wo_a"))
    else:
        bills.append(due("15", *vendor, 12000, "wo_a", "wo_b"))
    # Within a day, the register orders legs by cost center then party.
    station = due("01", "payroll-accrual", "staff_a", "station", 1502, "time_a")
    office = due("08" if moved else "01", "payroll-accrual", "staff_b", "office", 1500, "time_b")
    wages = [station, office] if moved else [office, station]
    accounts = {"232": dict(amount_cents="19500" if revised else "20000", obligations=bills),
                "242": dict(amount_cents="3002", obligations=wages)}
    if tax:
        levy = due("30", "close-advalorem", "county", "station", 10001, "levy_march")
        accounts["236"] = dict(amount_cents="10001", obligations=[levy])
    if account:
        accounts = {account: accounts[account]}
    days = []
    total = 0
    for day, amount, code in [
        ("01", 1502 if moved else 3002, "242"), ("08", 1500 if moved else 0, "242"),
        ("15", 10000 if revised else 20000, "232"), ("22", 9500 if revised else 0, "232"),
        ("30", 10001, "236"),
    ]:
        if amount and code in accounts:
            total += amount
            days.append(dict(due="2027-04-" + day, amount_cents=str(amount), cumulative_cents=str(total)))
    return d.get("operating_payables") == dict(as_of="2027-03-31", total_cents=str(total),
                                               by_account=accounts, by_due=days)


def payable_question(data, account, trial, detail):
    net = {"232": "-19500", "242": "-3002", "236": "-10001"}[account]
    steps = data.get("steps")
    balances = [r for r in trial["accounts"] if r["account"] == account]
    return (data.get("question_id") == "Q-FA-01" and isinstance(steps, list)
            and data.get("steps_executed") == len(steps) == 2
            and all(isinstance(step, dict) and isinstance(step.get("envelope"), dict)
                    and step["envelope"].get("data") == direct for step, direct in zip(steps, (trial, detail)))
            and payables(data, revised=True, account=account)
            and data["operating_payables"] == detail["operating_payables"]
            and len(balances) == 1 and data.get("account_balance") == balances[0]
            and balances[0]["net_debit_cents"] == net
            and data.get("register_lines") == len(detail["lines"]) == (3 if account == "236" else 6)
            and data.get("reversal_lines") == (1 if account == "236" else 2))


def operating_close(d, tax):
    tasks = d["tasks"]
    names = ["prover_period_close", "tracker_valuation", "billing", "accruals", "in_service", "afudc", "depreciation"]
    return (d["status"] == "incomplete" and len(tasks) == 16
            and tasks[:7] == [dict(task=name, state="complete", reason=None) for name in names]
            and tasks[7] == dict(task="aro", state="deferred", reason="M4")
            and tasks[8] == dict(task="regulatory_amortization", state="missing", reason=None)
            and tasks[11] == dict(task="other_taxes", state="waiting" if tax else "missing",
                                 reason="regulatory_amortization" if tax else None)
            and d["operating_accruals"]["expense_cents"] == ("33003" if tax else "23002")
            and payables(d, tax=tax)
            and d["operating_accruals"]["income_cents"] == ("1999966997" if tax else "1999976998"))


def cost_root(row, ids):
    """Independent one- or two-leaf mountain, always in lexical id order."""
    docs = {i["document"]["id"]: i["digest"] for i in row["workpaper"]["operating_accruals"]["items"]}
    if len(ids) == 2:
        peak = tl.blake3_hex(b"fpline.mmr.v1.node\0\x01" + bytes.fromhex(docs[ids[0]] + docs[ids[1]]))
    else:
        peak = docs[ids[0]]
    return tl.blake3_hex(b"fpline.mmr.v1.bag\0" + len(ids).to_bytes(8, "little")
                         + bytes([len(ids) - 1]) + bytes.fromhex(peak))


def cost_legs(data, account, first, revised):
    """Gross register per party and center. A transfer between payees cannot hide in net payables."""
    expected = {
        "232": [("vendor_parts", "cc_station", 12000, 11500), ("vendor_audit", "cc_office", 8000, 8000)],
        "242": [("staff_a", "cc_station", 1502, 1502), ("staff_b", "cc_office", 1500, 1500)],
    }
    sources = {"vendor_parts": ("om-transmission", ["wo_a", "wo_b"]), "vendor_audit": ("om-ag", ["bill"]),
               "staff_a": ("payroll-accrual", ["time_a"]), "staff_b": ("payroll-accrual", ["time_b"])}
    rows = []
    for party, center, old, new in expected[account]:
        slot, ids = sources[party]
        prefix = f"fpline1:{first['workpaper']['world']}:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g"
        for side, amount, rev, gen, source in [("credit", old, False, 0, first), ("debit", old, True, 1, first),
                                               ("credit", new, False, 1, revised)]:
            rows.append((party, center, side, str(amount), rev, prefix + str(gen),
                         prefix + str(source["workpaper"]["generation"]), source["approved_digest"],
                         ids, cost_root(source, ids)))
    return (data["account"] == account and sorted(rows) == sorted(
        (r["party"], r["cost_center"], r["side"], r["amount_cents"], r["reversed"], r["key"],
         r["source_key"], r["source_workpaper_digest"], r["items"], r["source_root"])
        for r in data["lines"]))


def cost_slots(d, first, second):
    if len(d["receipts"]) != 20 or len(d["active_keys"]) != 10:
        return False
    for slot, old, new in [("om-transmission", "12000", "11500"), ("om-ag", "8000", "8000"),
                           ("payroll-accrual", "3002", "3002"), ("close-advalorem", "10001", "10001")]:
        rows = [r for r in d["receipts"] if r.get("slot") == slot]
        if len(rows) != 2:
            return False
        for r, amount, active, row in zip(rows, (old, new), (False, True), (first, second)):
            key = f"fpline1:{row['workpaper']['world']}:fa.{slot}:bk_gas:GasCo.gas:PM2027-03:g{int(active)}"
            if (r["key"] != key or r["amount_cents"] != amount or (key in d["active_keys"]) != active
                    or r["workpaper_digest"] != row["approved_digest"] or r["effective_date"] != "2027-03-31"):
                return False
            if slot == "om-transmission" and not (
                    len(r["legs"]) == 2 and {leg["account"] for leg in r["legs"]} == {"864", "232"}
                    and all(leg["source_root"] == cost_root(row, ["wo_a", "wo_b"]) and leg["items"] == ["wo_a", "wo_b"]
                            and leg["amount_cents"] == amount for leg in r["legs"])):
                return False
    return d["operating_accruals"]["items"]["wo_a"]["document"]["invoice_cents"] == "9500"


def cost_return(d, metric):
    base = 27375000000 + 71681610
    income = 1999967497
    expected = (Fraction(income, base) if metric == "ReturnOnRateBase"
                else Fraction((income - 500000000) * 2, base))
    return (d["metric"] == metric and d["definition"] == METRICS[metric]
            and d["driver_source"] == "reconciled_ending_base" and d["rate_base_cents"] == str(base)
            and d["operating_accruals"]["operating_income_cents"] == "2499967497"
            and d["operating_accruals"]["income_tax_cents"] == "500000000"
            and d["income_cents"] == str(income)
            and (d["numerator"], d["denominator"]) == (str(expected.numerator), str(expected.denominator)))


def window_ok(data, design, close, month_row, *, vintage=0, pending=0, disputes=0, balanced=True):
    """Rebuild the four point pins and compare the operator view to the actual close."""
    month, _, submit, rebuttal = month_row
    rows = {r["point"]: r for r in design["correction_windows"]
            if r["period"] == month and r["point"] in close["windows"]}
    points = {}
    for axis in range(4):
        point = f"PT-{100 + axis}"
        row, retained = rows[point], close["windows"][point]
        at = row["as_of"]
        pin = tl.blake3_hex(meters.encode([design["world"], row, meters.BASIS, axis == 3]))
        if not (meters.matches_window(retained, [month, at, submit, rebuttal])
                and retained["window_pin"] == pin and retained["scope"] == row["scope"]
                and retained["basis"] == "synthetic_tariff" and retained["verified_until"] == row["verified_until"]):
            return False
        terms = {k: v for k, v in retained.items() if not k.startswith("sensitivity_")}
        counts = dict(open_corrections=pending if axis == 0 else 0, commercial_disputes=disputes if axis == 0 else 0)
        affected = {meters.DAY: counts} if any(counts.values()) else {}
        points[point] = dict(terms, submission="open" if at < submit else "late", affected_days=affected, **counts)
    expected = dict(close_root=close["cas_root"], close_vintage=vintage, finality="provisional",
                    balanced_current_close=balanced, open_corrections=pending,
                    commercial_disputes=disputes, points=points)
    boundary = data["transport"]["boundaries"]["sys_clock"]
    return (set(close["windows"]) == set(points) and close["production_month"] == month
            and boundary["close_root"] == close["cas_root"] and boundary["close_vintage"] == vintage
            and boundary["balanced_current_close"] is balanced and boundary["correction_deadline"] == "2027-09-30"
            and boundary["settlement_status"] == "provisional"
            and meters.encode(data["correction_windows"]) == meters.encode({"sys_clock": expected}))


def linked_question(env, qid, anchor, first, second):
    """Compare the complete question evidence with the independently checked direct reads."""
    reader, verbs = QUESTION_STEPS[qid]
    data = env["data"]
    if not (anchor and question_header(env, "question.run", anchor, "gym")
            and data["pinned_anchor"] == anchor and data["authority_unchanged"] is True
            and data["reader"] == reader and data["question_id"] == qid and data["next_action"] is None
            and data["steps_executed"] == len(data["steps"]) == len(verbs) == 2):
        return False
    for i, (step, verb, direct) in enumerate(zip(data["steps"], verbs, [first, second])):
        nested = step["envelope"]
        if not (step["step_index"] == i and step["ok"] is True and step["exit_code"] == 0
                and step["verb"] == verb and step["class"] == "read"
                and question_header(nested, verb, anchor, "gym") and nested["data"] == direct
                and all(data[k] == direct[k] for k in ("package_digest", "scope", "scope_kind", "period",
                    "ledger", "workpaper_digest", "approval", "fold_digest", "basis_state", "world"))):
            return False
    if not all(data[k] == first[k] == second[k] for k in ("excess_adit", "excess_adit_schedule")):
        return False
    if qid == "Q-FA-01":
        return ("refund_reserve" not in data and "refund_exposure" not in data
                and "refund_exposure" not in second and "operating_payables" not in data
                and "operating_payables" not in second and data["account_balance"] == dict(account="254", debit_cents="2000000000",
                    credit_cents="5600000000", net_debit_cents="-3600000000")
                and data["register_lines"] == 2 and data["reversal_lines"] == 0)
    return (all(data[k] == first[k] for k in ("close_run", "stage", "status", "missing_inputs", "correction_windows"))
            and data["refund_reserve"] == first["refund_reserve"] == second["refund_reserve"]
            and data["refund_exposure"] == first["refund_exposure"] == second["refund_exposure"]
            and payables(data) and data["operating_payables"] == first["operating_payables"] == second["operating_payables"]
            and data["active_keys"] == second["active_keys"] and "first_difference" not in data)


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    # Keep the running image on Linux even if another build replaces its
    # path. On Darwin recheck the pinned executable before each export.
    probe = None
    if "BD142_MONTH_PROBE" in os.environ:
        owner = cargo_parent.executable()
        if (owner != Path(os.environ["BD142_MONTH_PROBE"]) or not cargo_parent.profile_dir(owner)
                or not owner.name.startswith("e2e_bd_142_transport-")):
            raise ValueError("unbound month reader")
        probe = owner if sys.platform == "darwin" else Path(f"/proc/{os.getppid()}/exe")
        inputs["month_reader"] = tl.blake3_file(str(probe))
        if inputs["month_reader"] != os.environ.get("BD142_MONTH_PROBE_DIGEST"):
            raise ValueError("unexpected month reader digest")
    inputs["cargo_parent"] = tl.blake3_file(cargo_parent.__file__)
    inputs.update(tax=tl.blake3_file(str(FIXTURE)), fixtures=tl.blake3_file(str(FIX)), windows=tl.blake3_file(str(meters.FIXTURE)),
                  flags=tl.blake3_file(str(FLAGS)), basis_reasons=tl.blake3_file(str(REASONS)),
                  question_registry=tl.blake3_file(str(ROOT / "registries/questions.toml")),
                  books_checks=tl.blake3_file(str(ROOT / "tests/e2e/bd142_books.py")),
                  station_checks=tl.blake3_file(station.__file__), station_fixture=tl.blake3_file(str(station.GAS)),
                  mutation_library=tl.blake3_file(__file__), registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-142", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd142_transport.sh"])
    proof = {"tax": inputs["tax"], "fixtures": inputs["fixtures"], "windows": inputs["windows"], "flags": inputs["flags"]}
    trial = 0

    def emit(step, ok, gate=GATE, execution=None, elapsed=0, refusal=None):
        nonlocal trial
        if step.startswith(("base.", "reject.base.", "plant.", "reject.plant.")):
            gate = "KA-FA-08"
        fault = None
        negative = bool(refusal) or step.startswith("reject.") or step in {"wrong.digest", "short.cash", "reassigned"}
        if negative:
            trial += 1
            fault = dict(library=inputs["mutation_library"], trial=trial, **{"class": step},
                         control="books." + step if ok else "missed")
        log.emit(step=step, gate=gate, inputs=dict(proof), expected={"t": "bool", "v": True, "src": "spec:BD-142"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if negative else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=fault, exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "142"})
        if not ok and step != "incomplete":
            raise RuntimeError(step)

    def rpc(verb, args, key=None):
        rc, reply, _ = _rpc(sock, credential, verb, args, key)
        if rc or reply["envelope"]["event"] != "result" or not flags_ok(reply["envelope"], flags):
            raise RuntimeError(verb)
        return reply["envelope"]["data"]

    def stage(day, axis, value, claim, vintage=0, period="2027-03"):
        args = dict(point_id=f"pt_syn_PT-{100+axis}", gas_day=f"{period}-{day:02}", claim_id=claim,
                    qty_mantissa=str(value), qty_scale=0, qty_unit="Dth", qty_basis=meters.BASIS, vintage=vintage)
        if vintage:
            args["correction_reason"] = "restated daily receipts"
        return rpc("meas.vintage.commit", args)

    paid_frame = None

    def read_month(step, words, data, line, station_paper):
        nonlocal paid_frame
        # Keep the independent Python digest check, but give the offline
        # reader the original CLI frame and the separately retained inputs.
        raw = json.dumps(data["outbox"], sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
        digest = (words[words.index("--outbox-digest")+1] if "--outbox-digest" in words
                  else data["outbox_digest"])
        if digest != tl.blake3_hex(raw) or digest != data["outbox_digest"] or probe is None:
            return False
        for vintage in data["outbox"]["vintages"]:
            reserve = (vintage["transport"] or {}).get("close-refund")
            if ("refund_bills" in vintage) != (isinstance(reserve, str) and reserve.isdecimal()):
                return False
        if sys.platform == "darwin" and (cargo_parent.executable() != probe
                                         or tl.blake3_file(str(probe)) != inputs["month_reader"]):
            return False
        proof["month_reader"] = inputs["month_reader"]
        proof["signed_month"] = "blake3:" + digest
        recorded = words[words.index("--outbox-at")+1]
        approved = words[words.index("--approved-digest")+1]
        env = dict(os.environ, BD142_WORLD=world, BD142_DIGEST=digest, BD142_STEP=step,
                   BD142_RECORDED=recorded, BD142_APPROVED=approved)
        if station_paper is not None:
            report = encode(data["station_detail"])
            proof["station_detail"] = tl.blake3_bytes(report)
            line += encode(station_paper)
        elif step == "zero.signed":
            # Retain the original installation, not a historical read from
            # the new package. The report and key never go into the log.
            paid_frame = line, digest, recorded, approved
        elif step in ("zero.current", "zero.current.restart", "zero.restored", "zero.restored.restart"):
            prior, pin, anchor, paper = paid_frame
            proof["prior_signed_month"] = "blake3:" + pin
            line += prior
            env.update(BD142_PRIOR_DIGEST=pin, BD142_PRIOR_RECORDED=anchor, BD142_PRIOR_APPROVED=paper)
        run = subprocess.run([str(probe), "--ignored", "--exact", "read_transport_month",
                              "--nocapture", "--test-threads=1"],
                             cwd=root / "data", input=line, timeout=45, capture_output=True, env=env)
        return run.returncode == 0 and run.stdout.count(b"BD142_MONTH_VERIFIED") == 1

    def cli(step, words, *, key=None, expect=None, user=None, predicate=None, human=(), absent=(), verify=None,
            station_paper=None):
        verb = ".".join(words[:3] if words[0] in ("tariff", "books", "prover") else words[:2]).replace("-", "_")
        stderr = bytearray()
        rc, env, line, execution, ms = client.invoke(user or op, words, verb, {}, key,
            extra_cli=["--human"] if human or absent else None, stderr_out=stderr)
        message = stderr.decode("utf-8")
        data, refusal = env.get("data") or {}, env.get("refusal") or {}
        proof["response"] = tl.blake3_bytes(meters.encode(env))
        if expect:
            ok = (rc == expect[0] and refusal.get("code") == f"FPLINE-REF-{expect[1]}"
                  and not any(k in data for k in ("transport", "accounts", "fold_digest", "receipts",
                                                  "ending_rate_base", "rate_base_cents", "numerator", "denominator",
                                                  "operating_accruals", "operating_payables", "excess_adit", "excess_adit_schedule",
                                                  "basis_bridge", "capital_reconciliation",
                                                  "financials", "calculation", "dcf_status", "correction_windows",
                                                  "ppa_ref", "refund_reserve", "refund_components", "refund_exposure",
                                                  "transport_revenue", "by_agreement_cents", "adjustment_close")))
        else:
            ok = (rc == 0 and env["event"] == "result" and env["verb"] == verb and predicate(data)
                  and (words[0] != "books" or (data["basis_state"] == "ShadowUncertified"
                       and data["synthetic"] and data["world"] == world and data["package_digest"] == package_pin)))
        if verify is not None:
            ok = ok and verify(env)
        if ok and not expect and "--outbox-at" in words:
            ok = read_month(step, words, data, line, station_paper)
        ok = ok and all(s in message for s in human) and not any(s in message for s in absent)
        emit(step, ok and flags_ok(env, flags), execution=execution, elapsed=ms,
             refusal={k: refusal[k] for k in ("code", "title")} if refusal else None)
        proof.pop("month_reader", None)
        proof.pop("signed_month", None)
        proof.pop("prior_signed_month", None)
        proof.pop("station_detail", None)
        return data

    def export_cut(vintage, retained=None):
        source = vintage["workpaper"]
        link = source.get("transport", {})
        selected = link.get("settlement") or link.get("tracker_valuation")
        when = selected["anchor"] if selected else source.get("station_windows", {}).get("anchor", source["ledger"])
        words = ["books", "slot", "show", *suffix, "--outbox-at", when, "--approved-digest", vintage["approved_digest"]]
        if retained is not None:
            words += ["--outbox-digest", retained["outbox_digest"]]
        return words

    def station_export(step, vintage):
        source = vintage["workpaper"]
        cli(step, export_cut(vintage) + ["--station-detail"], station_paper=source,
            predicate=lambda d: d["station_detail"]["anchor"] == source["station_windows"]["anchor"]
            and d["station_detail"]["meter_plan_digest"] == pin
            and d["outbox"]["vintages"][-1]["digest"] == vintage["approved_digest"])

    def paper(settlement=None, previous=None, **options):
        generation = previous["workpaper"]["generation"] + 1 if previous else 0
        return approve(dict(world=world, period="2027-03", book="bk_gas", generation=generation,
                            locator=f"wkp_transport_{generation}", policy="pol_transport",
                            ledger=tl.blake3_hex(f"transport_{generation}".encode()),
                            replaces=previous["approved_digest"] if previous else None,
                            returns=hand["returns"], tax=hand["gas"],
                            transport=dict(system="SYS-A", meter_plan_digest=pin, settlement=settlement, **options)))

    proc = sock = credential = op = owner = client = package_pin = None

    def install(design):
        nonlocal root, pin
        root = Path(tempfile.mkdtemp(prefix="fpl142-", dir="/tmp"))
        (root / "data").mkdir(mode=0o700)
        (root / "plan").write_bytes(meters.encode(design))
        proof["plan"] = tl.blake3_file(str(root / "plan"))
        pin = proof["plan"].split(":")[1]
        preview = paper()
        launch("preview", [preview])
        return preview

    def close_month(period="2027-03"):
        days = calendar.monthrange(*map(int, period.split("-")))[1]
        for day in range(1, days + 1):
            for axis, value in enumerate(case["daily_dth"]):
                claim = meters.V0 if (day, axis) == (1, 0) else f"clm_day{day}_axis{axis}"
                if period == "2027-04":
                    claim = f"clm_april{day}_axis{axis}"
                stage(day, axis, value, claim, period=period)
        return rpc("meas.close.commit", dict(system="sys_clock", period=period,
                                             title_status="closed", imbalance_mantissa="0"))

    def launch(name, vintages, reject=None, *, following=None, previous=None, comparison=None):
        nonlocal proc, sock, op, owner, client, credential, package_pin
        km._stop_daemon(proc)
        proc = None
        run = root / name
        run.mkdir(mode=0o700)
        sock, op, owner = run / "s", run / "op", run / "owner"
        path = run / "books.json"
        months = [dict(book="bk_gas", period="2027-03", vintages=vintages)]
        if comparison is not None:
            months[0]["basis_bridge"] = comparison
        if previous is not None:
            months.append(dict(book="bk_gas", period="2027-02", vintages=[previous]))
        if following:
            months.append(dict(book="bk_gas", period="2027-04", vintages=[following]))
        path.write_bytes(encode(dict(schema="fpline.books-replay/1", world=world, months=months)))
        proof["package"] = tl.blake3_file(str(path))
        package_pin = proof["package"].split(":")[1]
        try:
            proc = km._start_daemon(bins["fplined"], root / "data", sock, op, owner, run / "ci",
                                    meter_plan=(root / "plan", pin), simulation_world=world,
                                    books_replay=(path, package_pin), max_requests=400)
        except RuntimeError as e:
            if not reject:
                raise
            emit(name, "rc=2: invalid books replay: " + reject in str(e) and not op.exists() and not sock.exists())
            return
        if reject:
            emit(name, False)
        client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
        credential = json.loads(op.read_bytes())

    def state(data, label, *, eligible=False):
        t = data["transport"]
        return (data["status"] == "incomplete" and len(data["tasks"]) == 16 and
                t["meter_plan_digest"] == pin and t["eligible"] is eligible and
                len(t["agreements"]) == 1 and t["agreements"][0]["state"] == label and
                t["agreements"][0]["agreement"] == "sa_A")

    def settlement(data, total, receipt):
        return dict(anchor=client.current_anchor(op), input_digest=data["transport"]["input_digest"],
                    credit_citation="18 CFR Part 201 Account 489.2",
                    collections=[dict(agreement="sa_A", receipt=receipt, amount_cents=str(total))])

    def check_trackers_and_refund_parties():
        # The tariff-only control has 178560 Dth of assumed eligible cost
        # versus 465000 metered. Its zero true-up cannot clear the Books task.
        install(spec)
        close_month()
        mismatch = cli("mismatch.tracker", track, key=tkey,
                       predicate=lambda d: d["filed"] is False and d["closing_dth"] == "0")
        gap = cli("mismatch.gap", status, predicate=lambda d: d["transport"]["tracker_state"] == "ineligible"
                  and d["transport"]["metered_fuel_dth"] == {"sys_clock": "465000"}
                  and d["transport"]["fuel_true_ups"]["trk_billing"]["eligible_cost_dth"] == "178560"
                  and "metered fuel" in d["transport"]["tracker_gap"] and d["tasks"][1]["state"] == "missing")
        cut = dict(anchor=client.current_anchor(op), input_digest=gap["transport"]["input_digest"])
        future = cli("future.bill", bill + ["sa_A"], key=akey, predicate=lambda d:
            d["refund_illustration"] == case["refund_expected"] and "refund_provision" not in d)
        cli("future.exposure", status, human=EXPOSURE_TEXT, predicate=lambda d: state(d, "prepared", eligible=True)
            and exposure_ok(d, d["transport"], future) and "refund_reserve" not in d
            and d["transport"]["refund_state"] == "ineligible"
            and d["transport"]["refund_gap"] == "missing service-month refund amount"
            and "refund_candidate" not in d["transport"]
            and d["transport"]["agreements"][0]["refund_exposures"] == ["TRF-FT-1"])
        launch("reject.mismatch", [paper(tracker_valuation=valuation(cut, mismatch, accounts=[]))],
               "true-up does not reconcile to metered fuel and retention")

        # Two half-share agreements back a single 595200 - 465000 Dth
        # liability. Complete tracker valuation before collecting any bill.
        spec["billing"]["trackers"][0]["actual_cost"] = "465000"
        shared = json.loads(encode(spec))
        shared["billing"]["trackers"][0].update(forecast_cost="595200", filed="1/25")
        base = shared["billing"]["agreements"][0]
        base["fuel"] = "1/25"
        base["determinant"]["share"] = "1/2"
        shared["billing"]["agreements"].append(dict(base, agreement="sa_split",
            determinant=dict(base["determinant"], agreement="sa_split")))
        shared_design = through_april(shared)
        preview = install(shared_design)
        shared_close = close_month()
        before_credit = client.current_anchor(op)
        credit = cli("shared.tracker", track, key=tkey, predicate=lambda d: d["closing_dth"] == "130200"
                     and set(d["agreement_closes"]) == {"sa_A", "sa_split"})
        shared_inputs = cli("shared.scope", status, predicate=lambda d: d["transport"]["tracker_state"] == "unpriced"
                            and len(d["transport"]["agreements"]) == 2
                            and window_ok(d, shared_design, shared_close, march_window)
                            and list(d["transport"]["fuel_true_ups"]) == ["trk_billing"]
                            and d["transport"]["fuel_true_ups"]["trk_billing"]["recovery_dth"] == "595200")
        cut = dict(anchor=client.current_anchor(op), input_digest=shared_inputs["transport"]["input_digest"])
        over = paper(None, preview, tracker_valuation=valuation(cut, credit))
        launch("over", [preview, over])
        cli("shared.over", status, predicate=lambda d: [t["state"] for t in d["tasks"][:3]] ==
            ["complete", "complete", "missing"] and len(d["transport"]["tracker_valuation"]["prices"]) == 1)
        cli("shared.balance", trial_balance, predicate=lambda d: balance(d, fuel=(42347550,), vintages=2))

        first_price = cli("tracker.credit", export_cut(over),
                          predicate=lambda d: priced_cut(d, [preview, over], credit, [None, 42347550], shared_inputs))
        zero = paper(None, over, tracker_valuation=valuation(cut, credit, cents_per_dth="1/1000000", accounts=[]))
        launch("round-zero", [preview, over, zero])
        cli("zero.withdraw", slots, predicate=lambda d: len(d["active_keys"]) == 1 and len(d["receipts"]) == 5
            and d["receipts"][-1]["withdraws"] == d["receipts"][2]["key"])
        cli("zero.balance", trial_balance, predicate=lambda d: balance(d, fuel=(42347550, 0), vintages=3))
        again = paper(None, zero, tracker_valuation=valuation(cut, credit))
        launch("reinstate", [preview, over, zero, again])
        cli("zero.reinstate", slots, predicate=lambda d: len(d["active_keys"]) == 2
            and d["receipts"][-1]["key"].endswith(":g2") and d["receipts"][-1]["amount_cents"] == "42347550")
        chain = [preview, over, zero, again]
        cli("zero.history", trial_balance, predicate=lambda d: tracker_history_ok(d, chain))
        cli("tracker.prefix", export_cut(over, first_price), predicate=lambda d:
            d["outbox"] == first_price["outbox"] and d["outbox_digest"] == first_price["outbox_digest"])
        cli("tracker.reinstated", export_cut(again), predicate=lambda d:
            priced_cut(d, chain, credit, [None, 42347550, 0, 42347550], shared_inputs)
            and d["outbox"]["documents"][:3] == first_price["outbox"]["documents"])
        launch("reject.index.early", chain + [paper(None, again, tracker_valuation=dict(cut, withdraw=True))],
               "fuel withdrawal requires a superseded true-up")

        # The same shared credit affects 254 once, alongside the full tax
        # liability. A priced zero reverses only the fuel component.
        owed = with_ending_base(paper(tracker_valuation=valuation(cut, credit)))
        march = owed["workpaper"]
        basis = march["returns"]["ending_rate_base"]
        paired = "ending rate base requires transport and fuel policy together"

        def changed_basis(**changes):
            return approve(dict(march, returns=dict(march["returns"], ending_rate_base=dict(basis, **changes))))

        launch("reject.base.policy", [changed_basis(include_fuel_policy="idx_march")],
               "invalid fuel inclusion policy")
        launch("reject.base.unpriced", [with_ending_base(paper())], "ending rate base requires priced fuel")
        launch("reject.base.orphan", [approve({k: v for k, v in march.items() if k != "transport"})], paired)
        no_policy = {k: v for k, v in basis.items() if k != "include_fuel_policy"}
        launch("reject.base.unapproved", [approve(dict(march, returns=dict(march["returns"], ending_rate_base=no_policy)))],
               paired)
        launch("reject.base.override", [changed_basis(asset_cents="200")], "unexpected or missing field")
        launch("reject.base.dropped", [owed], "missing or changed ending fuel system",
               following=april_workpaper(owed, None))
        launch("base-over", [owed])
        cli("base.over.balance", trial_balance, predicate=lambda d: ending_ok(d, owed, 42347550)
            and balance(d, fuel=(42347550,), vintages=1, depreciation=(125000000,)))
        cli("base.over.explain", ["books", "trial-balance", "explain", "--account", "254"] + suffix,
            predicate=lambda d: ending_ok(d, owed, 42347550) and len(d["lines"]) == 2
            and all(line["side"] == "credit" and not line["reversed"] for line in d["lines"])
            and sorted(line["amount_cents"] for line in d["lines"]) == ["42347550", "5600000000"]
            and d["transport"]["tracker_valuation"]["digest"] == d["ending_rate_base"]["fuel"]["valuation_digest"])
        cli("base.over.total", metric_command(total), predicate=lambda d: ending_ok(d, owed, 42347550, total))
        cli("base.over.equity", metric_command(equity), predicate=lambda d: ending_ok(d, owed, 42347550, equity))
        rounded = with_ending_base(paper(None, owed, tracker_valuation=valuation(
            cut, credit, cents_per_dth="1/1000000", accounts=[])))
        launch("base-zero", [owed, rounded])
        cli("base.zero.balance", trial_balance, predicate=lambda d: ending_ok(d, rounded, 0)
            and balance(d, fuel=(42347550, 0), vintages=2, depreciation=(125000000, 125000000)))
        cli("base.zero.total", metric_command(total), predicate=lambda d: ending_ok(d, rounded, 0, total))

        daily = case["daily_dth"]
        launch("reject.base.station.cut", [station_vintage(owed, daily, anchor=before_credit)],
               "different station and billing cuts")
        bought = station_vintage(owed, daily)
        no_offset = station_vintage(rounded, daily, bought)
        for field, value in [("tracker", "trk_other"), ("boundary", "sys_other")]:
            changed = json.loads(encode(bought["workpaper"]))
            changed["station_windows"]["fleet"][0][field] = value
            launch("reject.base.station." + field, [approve(changed)],
                   "conflicting station and transport tracker assignment")
        launch("station-credit", [bought])
        cli("base.station.credit.balance", trial_balance, predicate=lambda d: station_balance(d, bought, [42347550]))
        launch("station-zero", [bought, no_offset])
        station_export("base.station.credit", bought)
        cli("base.station.zero.balance", trial_balance, predicate=lambda d: station_balance(d, no_offset, [42347550, 0]))
        station_export("base.station.zero", no_offset)

        # Obtain the second cut independently before approving its price.
        april_preview = approve(dict(preview["workpaper"], locator="wkp_april_preview", period="2027-04",
                                     ledger=tl.blake3_hex(b"April preview")))
        launch("april-preview", [preview], following=april_preview)
        close_month("2027-04")
        april_status = status[:-1] + ["2027-04"]
        april_track = cli("base.april.tracker", track[:-1] + ["PM2027-04"], key=tkey.replace(month, "PM2027-04"),
                          predicate=lambda d: d["opening_dth"] == "130200" and d["recovery_dth"] == "288000"
                          and d["eligible_cost_dth"] == "450000" and d["closing_dth"] == "-31800")
        available = cli("base.april.preview", april_status, predicate=lambda d: d["transport"]["tracker_state"] == "unpriced"
                        and d["transport"]["production_month"] == "PM2027-04")
        next_cut = dict(anchor=client.current_anchor(op), input_digest=available["transport"]["input_digest"])
        next_price = valuation(next_cut, april_track, period="2027-04", source="idx_april")
        carried = april_workpaper(owed, next_price)
        launch("base-carried", [owed], following=carried)
        cli("base.april.balance", trial_balance[:-1] + ["2027-04"], predicate=lambda d: ending_ok(d, carried, -10342950)
            and balance(d, vintages=0, releases=(1400000000,), depreciation=(125000000,), fuel=(-10342950,)))
        cli("base.april.total", metric_command(total, "2027-04"),
            predicate=lambda d: ending_ok(d, carried, -10342950, total))
        cli("base.april.equity", metric_command(equity, "2027-04"),
            predicate=lambda d: ending_ok(d, carried, -10342950, equity))
        launch("unpaid", chain)
        cli("unpaid.withdraw", ["effect", "withdraw", credit["effect_id"], "--expect-digest", credit["effect_digest"]],
            key=f"fpline1:{world}:withdraw:SYS-A:{credit['effect_id']}:NT:g0",
            predicate=lambda d: d["status"] == "withdrawn" and d["effect_digest"] == credit["effect_digest"])
        stale = cli("unpaid.stale", status, predicate=lambda d: d["transport"]["tracker_state"] == "stale"
                    and not {"metric_readiness", "task_evidence", "corrections"}.intersection(d)
                    and "fold_digest" not in d and "tracker_valuation" not in d["transport"])
        retire = dict(anchor=client.current_anchor(op), input_digest=stale["transport"]["input_digest"], withdraw=True)
        launch("base-stale", [owed], following=carried)
        cli("base.stale", metric_command(total), expect=(6, 561))
        cli("base.stale.close", status, predicate=lambda d: d["transport"]["tracker_state"] == "stale"
            and not {"excess_adit", "excess_adit_schedule", "capital", "regulatory"}.intersection(d)
            and "tracker_valuation" not in d["transport"] and "fold_digest" not in d
            and "ending_rate_base" not in d and "rate_base_cents" not in d)
        cli("base.april.stale", metric_command(equity, "2027-04"), expect=(6, 561))
        cli("base.april.blocked", april_status, predicate=lambda d: d["stale_fuel_period"] == "2027-03"
            and not {"excess_adit", "excess_adit_schedule", "capital", "regulatory"}.intersection(d)
            and not {"metric_readiness", "task_evidence", "corrections"}.intersection(d)
            and "ending_rate_base" not in d and "fold_digest" not in d and d["status"] == "incomplete")
        launch("reject.base.withdrawn", [owed, with_ending_base(paper(None, owed, tracker_valuation=retire))],
               "ending rate base requires priced fuel")
        launch("retire", chain + [paper(None, again, tracker_valuation=retire)])
        cli("unpaid.reversal", trial_balance, predicate=lambda d: balance(d, fuel=(42347550, 0, 42347550, 0), vintages=5))
        cli("unpaid.status", status, predicate=lambda d: d["transport"]["tracker_state"] == "ineligible"
            and d["transport"]["settlement_state"] == "unapproved" and "collections" not in d["transport"]
            and d["tasks"][1]["state"] == "missing")

        # First approval rounded to zero, so no tracker journal key ever
        # existed. Its withdrawal must remain visible on subsequent reads.
        first_zero = paper(None, preview, tracker_valuation=valuation(
            cut, credit, cents_per_dth="1/1000000", accounts=[]))
        retired = paper(None, first_zero, tracker_valuation=retire)
        replayed = paper(None, retired)
        zero_chain = [preview, first_zero, retired, replayed]
        launch("zero-without-key", zero_chain)
        labels = ["unapproved", {"sys_clock": "0"}, "withdrawn", "withdrawn"]

        def zero_labels(data, count):
            doc = data["outbox"]
            cuts = doc["vintages"]
            withdrawn = billing_input(stale)
            return ([v["transport"]["close-tracker"] for v in doc["vintages"]] == labels[:count]
                    and [i for i, v in enumerate(doc["vintages"]) if "tracker_inputs" in v] == [1]
                    and [i for i, v in enumerate(doc["vintages"]) if "tracker_billing" in v] == [1]
                    and [i for i, v in enumerate(cuts) if "withdrawal_billing" in v] == ([2] if count > 2 else [])
                    and (count == 2 or (cuts[2]["withdrawal_billing"] == withdrawn
                         and tl.blake3_hex(encode(withdrawn)) == retire["input_digest"] == cuts[2]["billing"]["input"]
                         and all(row["state"] == "missing_true_up" and "true_up" not in row
                                 for row in withdrawn["agreements"])))
                    and priced_cut(data, zero_chain[:count], credit,
                                   [None, 0, None, None][:count], shared_inputs)
                    and len(doc["documents"]) == count
                    and all(":fa.close-adit:" in d["key"] for d in doc["documents"]))

        cli("tracker.zero.original", export_cut(first_zero), predicate=lambda d: zero_labels(d, 2))
        cli("tracker.zero.retired", export_cut(retired), predicate=lambda d: zero_labels(d, 3))
        carried_export = cli("tracker.zero.replay", export_cut(replayed), predicate=lambda d: zero_labels(d, 4))

        # The original cut is individually authentic. It cannot restore
        # 42347550 cents after a withdrawal, even across unpriced carries.
        for name, history in (("direct", zero_chain[:3]), ("carry", zero_chain),
                              ("twice", zero_chain + [paper(None, replayed)])):
            restored = paper(None, history[-1], tracker_valuation=valuation(cut, credit))
            launch("reject.tracker.stale." + name, history + [restored], "transport correction regresses evidence")
        launch("zero-restart", zero_chain)
        cli("tracker.zero.restart", export_cut(replayed, carried_export), predicate=lambda d: zero_labels(d, 4)
            and d["outbox"] == carried_export["outbox"] and d["outbox_digest"] == carried_export["outbox_digest"])

        first_station = station_vintage(preview, daily, anchor=before_credit)
        priced_station = station_vintage(over, daily, first_station)
        retired_station = station_vintage(retired, daily, priced_station)
        carried_station = station_vintage(replayed, daily, retired_station, anchor=retire["anchor"])
        launch("station-withdrawn", [first_station, priced_station, retired_station, carried_station])
        station_export("station.preview", first_station)
        station_export("station.withdraw", retired_station)
        station_export("station.carry", carried_station)

        # The original illustration begins in August. Only this second plan
        # collects subject to refund in March and remains unpaid at the cut.
        spec["billing"]["agreements"][0]["refund_illustration"] = dict(
            start="2027-03-30", days=2, excess_cents_per_day="1000000", final_order="2027-03-31",
            payment="2027-04-02", due=None, report_due=None, prime=[
                dict(year=2027, quarter=1, rate="2/25"), dict(year=2027, quarter=2, rate="3/40")])
        # Two half-share agreements on one physical point. Keep their
        # individual refunds distinct even though both use the same filing.
        order = spec["billing"]["agreements"][0]["refund_illustration"]
        first, second = shared["billing"]["agreements"]
        first["refund_illustration"] = order
        second.update(shipper="ship_two", refund_illustration=dict(order, excess_cents_per_day="500000"))
        second["determinant"]["shipper"] = "ship_two"
        start = install(shared)
        close_month()
        cli("parties.tracker", track, key=tkey, predicate=lambda d: d["closing_dth"] == "130200")
        one = cli("parties.first", bill + ["sa_A"], key=akey,
                  predicate=lambda d: d["money_summary"]["minor"] == "627440000"
                  and d["refund_provision"]["total_cents"] == "2000658")
        other = ["ship_two" if word == "ship_one" else word for word in bill]
        two = cli("parties.second", other + ["sa_split"], key=akey.replace(":sa_A:", ":sa_split:"),
                  predicate=lambda d: d["money_summary"]["minor"] == "627440000"
                  and d["refund_provision"]["total_cents"] == "1000329")
        both = cli("parties.preview", status, predicate=lambda d:
                   exposure_ok(d, d["transport"], one, two) and
                   d["transport"]["refund_state"] == "unapproved" and "refund_reserve" not in d and "transport_revenue" not in d and
                   d["transport"]["refund_candidate"]["items"] == {
                       name: dict(b["refund_provision"], shipper=party, bill_root=b["cas_root"], filing="TRF-FT-1")
                       for name, party, b in [("sa_A", "ship_one", one), ("sa_split", "ship_two", two)]})
        tender = settlement(both, 627440000, "cash_first")
        tender["collections"].append(dict(agreement="sa_split", receipt="cash_second", amount_cents="627440000"))
        wrong_party = dict(tender, collections=[dict(c, amount_cents=str(627440000 + n))
                                                for c, n in zip(tender["collections"], (1, -1))])
        launch("reject.parties.cash", [start, paper(wrong_party, start)], "transport collections do not reconcile")
        tender["collections"][0]["amount_cents"] = "600000000"
        tender["collections"].append(dict(agreement="sa_A", receipt="cash_final", amount_cents="27440000"))
        party_bills = {"sa_A": (one, 627440000, [], {"cash_first": 600000000, "cash_final": 27440000}),
                       "sa_split": (two, 627440000, [], {"cash_second": 627440000})}
        cited = both["transport"]["refund_candidate"]
        swapped = dict(cited, items={"sa_A": dict(cited["items"]["sa_A"], shipper="ship_two"),
                                     "sa_split": dict(cited["items"]["sa_split"], shipper="ship_one")})
        launch("reject.parties.swap", [start, paper(dict(tender, refund_provision=swapped), start)],
               "refund approval differs from retained bills")
        # Keep both the per-shipper and grand totals unchanged while
        # moving a cent from interest to principal.
        changed_split = dict(cited, items=dict(cited["items"], sa_A=dict(
            cited["items"]["sa_A"], principal_cents="2000001", interest_cents="657")))
        launch("reject.parties.split", [start, paper(dict(tender, refund_provision=changed_split), start)],
               "refund approval differs from retained bills")
        party_history = [start, paper(dict(tender, refund_provision=cited), start)]
        launch("both", party_history)
        def parties_match(data):
            preview, active = data["outbox"]["vintages"]
            cut = active["transport"]
            return ("settlement_inputs" not in preview and settlement_matches(active, both, tender)
                    and refund_cut(active, {"sa_A": one, "sa_split": two})
                    and cut["close-refund"] == "3000987"
                    and cut["rev-firm"]["agreements"] == {"sa_A": "620000000", "sa_split": "620000000"}
                    and cut["rev-usage"]["agreements"] == {"sa_A": "7440000", "sa_split": "7440000"})

        cli("parties.export", export_cut(party_history[-1]), predicate=parties_match)
        reserve_text = (*EXPOSURE_TEXT, "TRF-FT-1 · sa_split / ship_two",
                        "Refund reserve accrued through 2027-03-31", "3000000 principal + 987 interest = 3000987 USD cents",
                        "ship_one (sa_A) · 2000000 principal + 658 interest = 2000658 USD cents",
                        "ship_two (sa_split) · 1000000 principal + 329 interest = 1000329 USD cents")
        party_trial = cli("parties.balance", trial_balance, human=(*reserve_text,
                          "Transport collections · 1240000000 firm + 14880000 usage = 1254880000 USD cents",
                          "sa_split · original 627440000 · adjustments 0 · collected 627440000 USD cents"),
                          predicate=lambda d: balance(d, 1254880000, refunds=(3000987,))
                          and exposure_ok(d, both["transport"], one, two)
                          and reserve_ok(d, cited["items"]) and revenue_ok(d, party_bills))
        registers = {}
        for account, side in [("229", "credit"), ("496", "debit")]:
            registers[account] = cli("parties." + side, ["books", "trial-balance", "explain", "--account", account] + suffix,
                predicate=lambda d: party_lines(d, side) and reserve_ok(d, cited["items"]) and "transport_revenue" not in d
                and exposure_ok(d, d["transport"], one, two)
                and all(line["refund_components"] == d["refund_reserve"]["by_shipper"][line["party"]]
                        and line["source_key"] == d["refund_reserve"]["key"] for line in d["lines"]))
        ask_liability = ["question", "run", "Q-FA-01", *suffix, "--account", "229"]
        cli("parties.question", ask_liability, human=reserve_text,
            predicate=lambda d: reserve_question(d, "229", party_trial, registers["229"]) and "transport_revenue" not in d)
        cli("parties.close", ["question", "run", "Q-FA-03", *suffix], human=reserve_text,
            predicate=lambda d: reserve_ok(d, cited["items"])
            and d["question_id"] == "Q-FA-03" and d["steps_executed"] == len(d["steps"]) == 2
            and d["transport_revenue"] == party_trial["transport_revenue"]
            and exposure_ok(d, both["transport"], one, two)
            and all(step["envelope"]["data"]["refund_exposure"] == d["refund_exposure"] for step in d["steps"])
            and all(step["envelope"]["data"]["transport_revenue"] == d["transport_revenue"] for step in d["steps"])
            and all(step["envelope"]["data"]["refund_reserve"] == d["refund_reserve"] for step in d["steps"]))
        launch("both-restart", party_history)
        cli("parties.restart", trial_balance, predicate=lambda d: d == party_trial)
        return daily, ask_liability

    def check_settlement_replay(daily, ask_liability):
        preview = install(spec)
        cli("role", status, user=owner, expect=(7, 306))
        cli("before.close", status, human=("No retained meter close",), absent=timing,
            predicate=lambda d: state(d, "missing_close") and d["correction_windows"] == {} and
            "prover_period_close" in d["missing_inputs"])
        close = close_month()
        emit("close", close["ticket_cut"] == 124 and close["settlement_status"] == "provisional")
        cli("before.tracker", status, human=timing, predicate=lambda d: state(d, "missing_true_up") and
            window_ok(d, spec, close, march_window) and
            d["tasks"][0]["state"] == "complete" and "tracker_valuation" in d["missing_inputs"])
        t = cli("tracker", track, key=tkey, predicate=lambda d: d["filed"] is False and d["closing_dth"] == "-286440")
        cli("before.bill", status, predicate=lambda d: state(d, "missing_bill") and
            d["transport"]["agreements"][0]["true_up"]["cas_root"] == t["cas_root"])
        a = cli("bill", bill + ["sa_A"], key=akey, predicate=lambda d: base_ok(d, case, "sa_A", close)
                and not d["issued"] and not d["posted"])
        refreshed = rpc("meas.close.commit", dict(system="sys_clock", period="2027-03", vintage=1,
                                                 title_status="closed", imbalance_mantissa="0"))
        cli("fresh.close", status, human=("provisional meter close v1", *timing),
            predicate=lambda d: d["tasks"][0]["state"] == "complete" and window_ok(d, spec, refreshed, march_window, vintage=1)
            and refreshed["cas_root"] != close["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["close_root"] == refreshed["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["billing_close_root"] == close["cas_root"] and
            d["transport"]["boundaries"]["sys_clock"]["close_vintage"] == 1)
        prepared = cli("prepared", status, predicate=lambda d: state(d, "prepared", eligible=True)
                       and d["transport"]["settlement_state"] == "unapproved"
                       and d["transport"]["agreements"][0]["bills"] == [
                           dict(reference=a["reference"], cas_root=a["cas_root"], delta_cents="634880000")]
                       and "billing" in d["missing_inputs"])
        item = dict(shipper="ship_one", bill_root=a["cas_root"], filing="TRF-FT-1",
                    through="2027-03-31", method="synthetic_act_365_inclusive",
                    principal_cents="2000000", interest_cents="658", total_cents="2000658")
        quote = dict(items={"sa_A": item}, debit_citation="18 CFR Part 201 Account 496",
                     credit_citation="18 CFR Part 201 Account 229")
        cli("refund.preview", status, predicate=lambda d: d["transport"]["refund_state"] == "unapproved"
            and exposure_ok(d, d["transport"], a)
            and d["transport"]["refund_candidate"] == quote and d["tasks"][9]["state"] == "missing"
            and a["refund_illustration"]["total_cents"] == "2001480")
        cli("no.inferred.cash", trial_balance, absent=("Transport collections ·",),
            predicate=lambda d: balance(d) and "transport_revenue" not in d and exposure_ok(d, prepared["transport"], a))
        payment = settlement(prepared, 634880000, "cash_1")
        launch("wrong.digest", [paper(dict(payment, input_digest="1" * 64))], "transport evidence digest mismatch")
        wrong = dict(payment, collections=[dict(payment["collections"][0], amount_cents="634879999")])
        launch("short.cash", [paper(wrong)], "transport collections do not reconcile")
        approved = paper(payment, preview)
        launch("approved", [preview, approved])
        cli("slots", slots, predicate=lambda d: len(d["receipts"]) == 4 and len(d["active_keys"]) == 3 and
            [(r["slot"], r["amount_cents"]) for r in d["receipts"][2:]] ==
            [("rev-firm", "620000000"), ("rev-usage", "14880000")] and
            all(r["input_digest"] == payment["input_digest"] for r in d["receipts"][2:]))
        cli("cash", trial_balance, predicate=lambda d: balance(d, 634880000)
            and revenue_ok(d, {"sa_A": (a, 634880000, [], {"cash_1": 634880000})}))
        cli("waiting", status, predicate=lambda d: state(d, "prepared", eligible=True) and
            d["transport"]["settlement_state"] == "approved" and d["transport"]["tracker_state"] == "unpriced"
            and d["tasks"][2] ==
            dict(task="billing", state="waiting", reason="tracker_valuation"))
        history = [preview, approved]
        price = valuation(payment, t)
        row = price["prices"][0]
        def reject(name, value, reason):
            launch("reject.index." + name, history + [paper(payment, approved, tracker_valuation=value)], reason)

        reject("digest", dict(price, prices=[dict(row, digest="2"*64)]), "fuel index document digest mismatch")
        for field, wrong in [("period", "2027-04"), ("clause", "fuel-reset-2"), ("root", "3"*64)]:
            reject(field, valuation(payment, t, **{"true_up_root" if field == "root" else field: wrong}),
                   "fuel index document scope mismatch")
        reject("accounts", valuation(payment, t, accounts=[]), "invalid fuel account witnesses")
        reject("price", valuation(payment, t, cents_per_dth="0"), "invalid fuel valuation")
        reject("duplicate", dict(price, prices=[row, row]), "unknown or repeated fuel tracker")
        reject("missing", dict(price, prices=[]), "missing fuel index document")
        reject("cut", dict(price, input_digest="4"*64), "fuel and settlement must use the same cut")
        def reject_refund(name, value):
            wrong = dict(payment, refund_provision=value)
            launch("reject.refund." + name, history + [paper(wrong, approved, tracker_valuation=price)],
                   "refund approval differs from retained bills")

        reject_refund("missing", dict(quote, items={}))
        reject_refund("extra", dict(quote, items={"sa_A": item, "sa_other": item}))
        reject_refund("party", dict(quote, items={"sa_A": dict(item, shipper="ship_two")}))
        reject_refund("filing", dict(quote, items={"sa_A": dict(item, filing="TRF-FT-2")}))
        reject_refund("root", dict(quote, items={"sa_A": dict(item, bill_root="5"*64)}))
        reject_refund("amount", dict(quote, items={"sa_A": dict(item, interest_cents="659", total_cents="2000659")}))
        reject_refund("accounts", dict(quote, credit_citation=quote["debit_citation"]))
        reserved = dict(payment, refund_provision=quote)
        priced = paper(reserved, approved, tracker_valuation=price)
        history.append(priced)
        launch("priced", history)
        cli("fuel.close", status, predicate=lambda d: state(d, "prepared", eligible=True) and
            reserve_ok(d, quote["items"]) and
            d["transport"]["tracker_state"] == "approved" and
            [x["state"] for x in d["tasks"][:4]] == ["complete", "complete", "complete", "missing"] and
            d["transport"]["refund_state"] == "approved" and
            d["tasks"][9] == dict(task="refund_provision", state="waiting", reason="accruals") and
            d["transport"]["tracker_valuation"]["digest"] == tl.blake3_hex(encode(price)))
        cli("fuel.slots", slots, predicate=lambda d: len(d["active_keys"]) == 5 and len(d["receipts"]) == 9
            and d["receipts"][5]["slot"] == "close-tracker" and d["receipts"][5]["debit"] == "182.3"
            and d["receipts"][5]["credit"] == "854" and d["receipts"][5]["closing_dth"] == "-286440"
            and d["receipts"][5]["document_digest"] == row["digest"] and d["receipts"][5]["document"] == row["document"])
        posted = cli("refund.slots", slots, predicate=lambda d: d["receipts"][6]["slot"] == "close-refund"
            and reserve_ok(d, quote["items"])
            and exposure_ok(d, d["transport"], a)
            and d["receipts"][6]["refund_provision"] == quote and d["receipts"][6]["amount_cents"] == "2000658"
            and d["receipts"][6]["debit"] == "496" and d["receipts"][6]["credit"] == "229"
            and d["receipts"][6]["key"] in d["active_keys"] and d["receipts"][6]["key"].endswith(":g0"))
        issued_refund = cli("refund.export", export_cut(priced), predicate=lambda d:
            d["outbox"]["vintages"][-1]["transport"]["close-refund"] == "2000658"
            and refund_cut(d["outbox"]["vintages"][-1], {"sa_A": a})
            and priced_cut(d, history, t, [None, None, -93164610], prepared)
            and d["outbox"]["vintages"][-1]["transport"]["close-tracker"] ==
                {posted["receipts"][5]["boundary"]: posted["receipts"][5]["amount_cents"]}
            and [r["body_digest"] for r in d["outbox"]["documents"]] ==
                [r["body_digest"] for r in posted["receipts"]])
        liability = ["books", "trial-balance", "explain", "--account", "229"] + suffix
        cli("refund.party", liability, predicate=lambda d: len(d["lines"]) == 1
            and reserve_ok(d, quote["items"])
            and d["lines"][0]["refund_components"] == d["refund_reserve"]["by_shipper"]["ship_one"]
            and d["lines"][0]["key"] == posted["receipts"][6]["key"] and d["lines"][0]["party"] == "ship_one"
            and d["lines"][0]["side"] == "credit" and d["lines"][0]["amount_cents"] == "2000658"
            and not d["lines"][0]["reversed"] and d["transport"]["refund_candidate"] == quote)
        early = dict(payment, refund_provision=dict(withdraw=True))
        launch("reject.refund.early", history + [paper(early, priced, tracker_valuation=price)],
               "refund withdrawal requires a superseded basis")
        launch("priced-again", history)
        cli("fuel.balance", trial_balance, predicate=lambda d: balance(d, 634880000, 634880000,
            fuel=(-93164610,), refunds=(2000658,)))
        explain = ["books", "trial-balance", "explain", "--account", "182.3"] + suffix
        cli("fuel.explain", explain, predicate=lambda d: len(d["lines"]) == 1
            and d["lines"][0]["amount_cents"] == "93164610"
            and d["transport"]["tracker_valuation"]["prices"][0]["document"] == row["document"])
        repriced = paper(reserved, priced, tracker_valuation=valuation(payment, t, cents_per_dth="1001/4"))
        history.append(repriced)
        launch("repriced", history)
        def revised_balance(d):
            return balance(d, 634880000, 634880000, 634880000, fuel=(-93164610, -71681610),
                           refunds=(2000658, 2000658))
        fuel_result = cli("fuel.repriced", trial_balance, predicate=revised_balance)
        launch("fuel-restart", history)
        cli("fuel.restart", trial_balance, predicate=lambda d: d == fuel_result)
        # Reprice the same under-recovery. Revenue and refund reserves stay
        # in the register but neither changes the approved rate base.
        short = with_ending_base(paper(reserved, tracker_valuation=price))
        launch("base-under", [short])
        cli("base.under.close", status, predicate=lambda d: ending_ok(d, short, -93164610)
            and d["transport"]["refund_state"] == "approved" and d["transport"]["settlement_state"] == "approved"
            and d["transport"]["tracker_valuation"]["digest"] == d["ending_rate_base"]["fuel"]["valuation_digest"])
        cli("base.under.balance", trial_balance, predicate=lambda d: ending_ok(d, short, -93164610)
            and balance(d, 634880000, fuel=(-93164610,), refunds=(2000658,), vintages=1, depreciation=(125000000,)))
        cli("base.under.total", metric_command(total), predicate=lambda d: ending_ok(d, short, -93164610, total))
        cli("base.under.equity", metric_command(equity), predicate=lambda d: ending_ok(d, short, -93164610, equity))
        deficit = station_vintage(short, daily)
        launch("station-shortfall", [deficit])
        cli("base.station.shortfall.balance", trial_balance, predicate=lambda d:
            station_balance(d, deficit, [-93164610], settled=(634880000,), refunds=(2000658,)))
        station_export("base.station.shortfall", deficit)
        lower = with_ending_base(paper(reserved, short, tracker_valuation=valuation(payment, t, cents_per_dth="1001/4")))
        launch("base-repriced", [short, lower])
        cli("base.repriced.balance", trial_balance, predicate=lambda d: ending_ok(d, lower, -71681610)
            and "operating_payables" not in d
            and balance(d, 634880000, 634880000, fuel=(-93164610, -71681610), refunds=(2000658, 2000658),
                        vintages=2, depreciation=(125000000, 125000000)))
        cli("base.repriced.slots", slots, predicate=lambda d: ending_ok(d, lower, -71681610)
            and len(d["receipts"]) == 12 and len(d["active_keys"]) == 6
            and [(r["amount_cents"], r["key"] in d["active_keys"]) for r in d["receipts"]
                 if r.get("slot") == "close-tracker"] == [("93164610", False), ("71681610", True)])
        live = cli("base.repriced.total", metric_command(total), predicate=lambda d: ending_ok(d, lower, -71681610, total))
        cli("base.repriced.equity", metric_command(equity), predicate=lambda d: ending_ok(d, lower, -71681610, equity))
        launch("base-restart", [short, lower])
        cli("base.restart", metric_command(total), predicate=lambda d: d == live)
        # Exercise the standalone example in this daemon's world, then its next month.
        standalone = operating_package(world)["months"][0]["vintages"]
        april = april_costs(standalone[-1])
        launch("cost-example", standalone, following=april)
        cli("costs.example", trial_balance, predicate=lambda d: payables(d, revised=True) and balance(
            d, vintages=2, expenses=[("864", "232", (12000, 11500)), ("923", "232", (8000, 8000)),
                                      ("853", "242", (1502, 1502)), ("920", "242", (1500, 1500)),
                                      ("408.1", "236", (10001, 10001))]))
        cli("costs.april", trial_balance[:-1] + ["2027-04"], predicate=lambda d:
            d["operating_payables"]["as_of"] == "2027-04-30"
            and d["operating_payables"]["total_cents"] == "32502"
            and d["operating_payables"]["by_due"] == [
                dict(due="2027-05-15", amount_cents="32502", cumulative_cents="32502")]
            and balance(d, vintages=1, expenses=[("864", "232", (11500,)), ("923", "232", (8000,)),
                                      ("853", "242", (1502,)), ("920", "242", (1500,)),
                                      ("408.1", "236", (10000,))]))
        launch("reject.costs.period", standalone, "duplicate operating item",
               following=amended_item(april, 0, id="wo_b"))
        # Both annual levies yield the same April charge. A cents-only guard misses this.
        launch("reject.costs.annual", standalone, "inconsistent annual property assessments",
               following=amended_item(april, 5, annual_net_levy_cents="120007"))
        # The same operating package with and without a complete property-tax scope.
        launch("without-tax", [operating_paper(short, tax=False)])
        cli("costs.untaxed", status, predicate=lambda d: operating_close(d, False))
        first = operating_paper(short)
        revised = operating_paper(lower, first)
        launch("with-costs", [first])
        cli("costs.close", status, predicate=lambda d: operating_close(d, True))
        charges = [("864", "232", (12000, 11500)), ("923", "232", (8000, 8000)),
                   ("853", "242", (1502, 1502)), ("920", "242", (1500, 1500)),
                   ("408.1", "236", (10001, 10001))]
        cli("costs.balance", trial_balance, predicate=lambda d: balance(
            d, 634880000, fuel=(-93164610,), refunds=(2000658,), vintages=1, depreciation=(125000000,),
            expenses=[(dr, cr, amounts[:1]) for dr, cr, amounts in charges]))
        launch("cost-correction", [first, revised])
        corrected_costs = cli("costs.corrected", trial_balance,
            human=("Operating payables at 2027-03-31 · 32503 USD cents", "Due 2027-04-15 · 10000 cents · 13002 cumulative"),
            predicate=lambda d: payables(d, revised=True) and balance(
                d, 634880000, 634880000, fuel=(-93164610, -71681610), refunds=(2000658, 2000658),
                vintages=2, depreciation=(125000000, 125000000), expenses=charges))
        corrected_slots = cli("costs.slots", slots, predicate=lambda d: cost_slots(d, first, revised)
                              and payables(d, revised=True))
        bills = cli("costs.payable", ["books", "trial-balance", "explain", "--account", "232"] + suffix,
                    predicate=lambda d: cost_legs(d, "232", first, revised) and payables(d, revised=True, account="232"))
        wages = cli("costs.payroll", ["books", "trial-balance", "explain", "--account", "242"] + suffix,
                    predicate=lambda d: cost_legs(d, "242", first, revised) and payables(d, revised=True, account="242"))
        levy = cli("costs.levy", ["books", "trial-balance", "explain", "--account", "236"] + suffix,
                   predicate=lambda d: payables(d, revised=True, account="236") and d["account"] == "236"
                   and sorted((r["side"], r["reversed"], r["amount_cents"]) for r in d["lines"])
                   == [("credit", False, "10001"), ("credit", False, "10001"), ("debit", True, "10001")])
        for account, detail, expected, unrelated in [
            ("232", bills, "vendor_parts · 9500 cents due 2027-04-22", "staff_a"),
            ("242", wages, "staff_a · 1502 cents due 2027-04-01", "vendor_parts"),
            ("236", levy, "county · 10001 cents due 2027-04-30", "vendor_parts"),
        ]:
            cli(f"costs.question.{account}", ["question", "run", "Q-FA-01", *suffix, "--account", account],
                human=("ShadowUncertified", "Account " + account, expected), absent=(unrelated,),
                predicate=lambda d: payable_question(d, account, corrected_costs, detail))
        cli("costs.total", metric_command(total), predicate=lambda d: cost_return(d, total))
        cli("costs.equity", metric_command(equity), predicate=lambda d: cost_return(d, equity))
        cli("costs.ebitda", ["books", "metric", "run"] + suffix +
            ["--metric", "EBITDA", "--definition", "ferc-operating-income-plus-da"],
            predicate=lambda d: d["unit"] == "USD_cents" and d["metric"] == "EBITDA"
            and d["financials"]["operating_income_cents"] == "2499967497"
            and d["numerator"] == "2624967497" and d["denominator"] == "1")
        launch("cost-restart", [first, revised])
        cli("costs.restart", slots, predicate=lambda d: d == corrected_slots)
        launch("reject.costs.deadline", [first, amended_item(revised, 4, due="2027-04-08")],
               "reused operating evidence")
        moved = amended_item(revised, 4, due="2027-04-08", source_digest=tl.blake3_hex(b"payroll deadline"))
        launch("rescheduled-wages", [first, moved])
        cli("costs.deadline", trial_balance,
            human=("Due 2027-04-08 · 1500 cents · 3002 cumulative",),
            predicate=lambda d: d["accounts"] == corrected_costs["accounts"]
            and d["workpaper_digest"] == moved["approved_digest"] != revised["approved_digest"]
            and payables(d, revised=True, moved=True))

        # Re-pin the outer package even when breaking an inner invariant.
        costs = first["workpaper"]["operating_accruals"]
        items = costs["items"]
        wrong_leaf = [dict(items[0], digest="f"*64)] + items[1:]
        launch("reject.costs.digest", [amended_costs(first, items=wrong_leaf)], "operating document digest mismatch")
        launch("reject.costs.duplicate", [amended_costs(first, items=items+items[:1])], "duplicate operating item")
        launch("reject.costs.evidence", [amended_item(first, 0, source_digest=items[1]["document"]["source_digest"])],
               "reused operating evidence")
        launch("reject.costs.date", [amended_item(first, 0, date="2027-02-28")], "operating date outside current unpaid scope")
        launch("reject.costs.due", [amended_item(first, 1, due="2027-03-31")], "operating date outside current unpaid scope")
        launch("reject.costs.hours", [amended_item(first, 4, minutes=1440, party="staff_a")], "excess daily payroll minutes")
        launch("reject.costs.account", [amended_item(first, 0, account="107")], "unexpected or missing field")
        launch("reject.costs.tax", [amended_costs(first, other_tax_scope="all_taxes")], "unsupported other tax scope")
        launch("reject.costs.control", [amended_costs(first, controls=dict(costs["controls"], **{"om-ag": "8001"}))],
               "513 operating control mismatch")
        launch("reject.costs.income", [amended_costs(first, income_tax_cents="500000001")],
               "513 operating income does not reconcile")
        wrong_basis = dict(first["workpaper"]["financials"], operating_income_cents="1999966997")
        launch("reject.costs.basis", [approve(dict(first["workpaper"], financials=wrong_basis))],
               "513 operating income does not reconcile")
        launch("reject.costs.missing", [amended_costs(first, items=items[:3]+items[5:])],
               "incomplete or unexpected operating population")
        launch("reject.costs.dropped", [first, amended_costs(revised, items=items[1:])],
               "cannot drop operating items or change tax scope")
        launch("reject.costs.omitted", [first, approve(dict(lower["workpaper"], replaces=first["approved_digest"]))],
               "cannot drop operating accruals on correction")
        launch("reject.costs.stale", [first, amended_item(revised, 1, source_digest=items[1]["document"]["source_digest"])],
               "reused operating evidence")
        launch("reject.costs.budget", [amended_costs(first, items=items*22)], "516 EntryBudgetExceeded")

        def plant_read(metric):
            return ["books", "metric", "run"] + suffix + ["--metric", metric, "--definition", FINANCIAL[metric][0]]

        def change_fin(row, **changes):
            p = row["workpaper"]
            return approve(dict(p, financials=dict(p["financials"], **changes)))

        # A balanced $2m spend is unchanged. The $200k reallocation and
        # separate $5 invoice correction both change distributable cash.
        plant = capital_metrics_package(world)["months"][0]["vintages"]
        original, corrected = plant
        launch("original-plant", [original])
        cli("plant.first", plant_read("DCF"), predicate=lambda d: plant_metric_ok(d, original, "DCF"))
        launch("corrected-plant", plant)
        cli("plant.ebitda", plant_read("EBITDA"), predicate=lambda d: plant_metric_ok(d, corrected, "EBITDA"),
            human=("depreciation added back 125250000 USD cents",), absent=("maintenance deducted",))
        cli("plant.adjusted", plant_read("AdjustedEBITDA"),
            predicate=lambda d: plant_metric_ok(d, corrected, "AdjustedEBITDA"))
        plant_dcf = cli("plant.dcf", plant_read("DCF"), predicate=lambda d: plant_metric_ok(d, corrected, "DCF"),
                        human=("maintenance deducted 60000000 USD cents", "growth excluded 140000000 USD cents"))
        cli("plant.coverage", plant_read("Coverage"), predicate=lambda d: plant_metric_ok(d, corrected, "Coverage"),
            human=("reported DCF matched 1564967497 USD cents", "distributions declared 1000000000 USD cents"))
        cli("plant.leverage", plant_read("Leverage"), human=("debt 60000000000 / LTM adjusted EBITDA 31500000000 USD cents",),
            predicate=lambda d: calculation_ok(d, "Leverage", corrected["workpaper"]["financials"])
            and (d["numerator"], d["denominator"]) == ("40", "21") and "capital_reconciliation" not in d)
        plant_slots = cli("plant.slots", slots, predicate=lambda d: plant_slots_ok(d, plant))
        plant_export = cli("plant.export", export_cut(corrected), predicate=lambda d:
            d["outbox"]["active_count"] == "8" and d["outbox"]["fold_digest"] == plant_slots["fold_digest"]
            and [r["key"] for r in d["outbox"]["documents"]] == [
                plant_key(v, slot) for v in plant for slot in (
                    "close-adit", "capex", "inservice", "close-depr", "om-transmission", "om-ag",
                    "payroll-accrual", "close-advalorem")]
            and [r["body_digest"] for r in d["outbox"]["documents"]] ==
                [r["body_digest"] for r in plant_slots["receipts"]])
        plant_status = cli("plant.status", status, predicate=lambda d: readiness_ok(d) and plant_history_ok(d, plant),
            human=("next missing input prover_period_close", "8/8 metrics ready", "annual RegScreen receipt missing",
                   "Workpaper correction 1", "cost_center cc_station party vendor_parts 500",
                   "232 · -20000 to -19500 (change 500)", "project mains -20000000", "project extension 20000000"))
        cli("plant.slot.history", ["books", "slot", "show"] + suffix,
            human=("approved workpapers 2 · shadow receipts 16 · 8 active",
                   "101 · 200000000 to 200000000 (change 0) · project extension 20000000 · project mains -20000000",
                   "232 · -20000 to -19500 (change 500) · cost_center cc_station party vendor_parts 500"),
            predicate=lambda d: d["corrections"] == plant_status["corrections"] and d["receipts"] == plant_slots["receipts"]
            and len(d["outbox_cuts"]) == len(plant)
            and d["outbox_cuts"][-1] == dict(outbox_at=corrected["workpaper"]["ledger"],
                approved_digest=corrected["approved_digest"], outbox_digest=plant_export["outbox_digest"]))
        cli("plant.register", trial_balance, predicate=lambda d: balance(
            d, vintages=2, depreciation=(125250000, 125250000),
            expenses=charges + [("107", "131", (200000000, 200000000)), ("101", "107", (200000000, 200000000))]))
        cash_lines = ["books", "trial-balance", "explain", "--account", "131"] + suffix
        cli("plant.cash", cash_lines, predicate=lambda d: plant_lines_ok(d, plant, "131"))
        cli("plant.depreciation", ["books", "trial-balance", "explain", "--account", "403"] + suffix,
            predicate=lambda d: plant_lines_ok(d, plant, "403"))
        launch("restart-plant", plant)
        cli("plant.restart", slots, predicate=lambda d: d == plant_slots)
        cli("plant.repeat.status", status, predicate=lambda d: d == plant_status)
        cli("plant.replay", plant_read("DCF"), predicate=lambda d: d == plant_dcf)
        removed = capital_metrics_package(world, withdraw=True)["months"][0]["vintages"]
        launch("withdraw-plant", removed)
        cli("plant.withdraw", slots, predicate=lambda d: plant_slots_ok(d, removed, withdrawn=True))
        cli("plant.withdraw.dcf", plant_read("DCF"),
            predicate=lambda d: plant_metric_ok(d, removed[1], "DCF", withdrawn=True))
        cli("plant.withdraw.balance", trial_balance, predicate=lambda d: balance(
            d, vintages=2, depreciation=(125250000, 125000000),
            expenses=charges + [("107", "131", (200000000, 0)), ("101", "107", (200000000, 0))]))
        cli("plant.withdraw.cash", cash_lines, predicate=lambda d: plant_lines_ok(d, removed, "131"))
        cli("plant.withdraw.status", status,
            predicate=lambda d: readiness_ok(d) and plant_history_ok(d, removed, withdrawn=True))

        bad_dep = change_fin(original, da_cents="125250001")
        mismatch = "513 financial depreciation differs from plant schedule"
        launch("reject.plant.da", [bad_dep], mismatch)
        launch("reject.plant.history", [bad_dep, approve(dict(corrected["workpaper"],
               replaces=bad_dep["approved_digest"]))], mismatch)
        growth, maintenance = corrected["workpaper"]["financials"]["capex"]
        mismatch = "513 financial capex differs from project cash additions"
        swapped = [dict(growth, amount_cents="60000000"), dict(maintenance, amount_cents="140000000")]
        launch("reject.plant.swap", [original, change_fin(corrected, capex=swapped)], mismatch)
        launch("reject.plant.missing", [original, change_fin(corrected, capex=[growth])], mismatch)
        extra = dict(maintenance, project="phantom", amount_cents="0")
        launch("reject.plant.extra", [original, change_fin(corrected, capex=[growth, maintenance, extra])], mismatch)
        untagged = change_fin(corrected, capex=[dict(growth, qualification=None), maintenance])
        launch("unclassified-plant", [original, untagged])
        cli("plant.untagged", slots, predicate=lambda d: plant_slots_ok(d, [original, untagged]))
        cli("plant.untagged.ebitda", plant_read("EBITDA"), predicate=lambda d: plant_metric_ok(d, untagged, "EBITDA"))
        cli("plant.untagged.dcf", plant_read("DCF"), expect=(8, 521))
        cli("plant.untagged.coverage", plant_read("Coverage"), expect=(8, 521))
        cli("plant.untagged.status", status,
            predicate=lambda d: readiness_ok(d, refusals={k: (521, "missing project qualification")
                                                         for k in ("DCF", "Coverage")}),
            human=("6/8 metrics ready", "DCF FPLINE-REF-521", "Coverage FPLINE-REF-521"))
        gap = change_fin(corrected, reported_dcf_cents="1564967498")
        launch("unreconciled-plant", [original, gap])
        cli("plant.gap", plant_read("EBITDA"), predicate=lambda d: plant_metric_ok(d, gap, "EBITDA"))
        cli("plant.gap.dcf", plant_read("DCF"), expect=(8, 520))
        cli("plant.gap.coverage", plant_read("Coverage"), expect=(8, 520))
        cli("plant.gap.status", status,
            predicate=lambda d: readiness_ok(d, refusals={k: (520, "unreconciled DCF or duplicate named item")
                                                         for k in ("DCF", "Coverage")}),
            human=("6/8 metrics ready", "DCF FPLINE-REF-520", "Coverage FPLINE-REF-520"))
        no_declaration = change_fin(corrected, declared_cents="0")
        launch("no-declaration", [original, no_declaration])
        cli("plant.no.declaration", plant_read("Coverage"), expect=(3, 201))
        cli("plant.no.declaration.status", status,
            predicate=lambda d: readiness_ok(d, refusals={"Coverage": (201, "nonpositive denominator")}),
            human=("7/8 metrics ready", "Coverage FPLINE-REF-201 (nonpositive denominator)"))
        # A reapproval can have gross reversals but no economic change.
        replacement_paper = dict(original["workpaper"], generation=1, replaces=original["approved_digest"],
                                 locator="wkp_reapprove", ledger=tl.blake3_hex(b"unchanged plant inputs"))
        reapproved = approve(replacement_paper)
        launch("same-plant", [original, reapproved])
        cli("plant.unchanged", status, human=("Workpaper correction 1", "no changes"),
            predicate=lambda d: readiness_ok(d) and len(d["corrections"]) == 1
            and d["corrections"][0]["accounts"] == [] and len(d["corrections"][0]["postings"]) == 8
            and all(p["action"] == "replace" for p in d["corrections"][0]["postings"]))
        # Nonzero, signed adjustments cancel across two distinct stages.
        # A computed DCF without a reported amount must stay unreported.
        adjusted = change_fin(corrected, reported_dcf_cents=None,
            adjustments=[dict(reason="non_cash", amount_cents="21"), dict(reason="asset_gain", amount_cents="-25")],
            dcf_items=[dict(reason="settlement", amount_cents="4")])
        launch("signed-items", [original, adjusted])
        cli("plant.unreported", plant_read("Coverage"), predicate=lambda d: plant_metric_ok(d, adjusted, "Coverage"),
            human=("no reported DCF supplied",), absent=("reported DCF matched",))
        dup = dict(reason="reserve", amount_cents="1")
        duplicate = change_fin(corrected, dcf_items=[dup, dict(dup, amount_cents="-1")])
        launch("duplicate-items", [original, duplicate])
        cli("plant.duplicate", plant_read("DCF"), expect=(8, 520))
        cli("plant.duplicate.coverage", plant_read("Coverage"), expect=(8, 520))

        example = basis_package(world)["months"][0]
        example_basis = example["basis_bridge"]
        launch("basis-example", example["vintages"], comparison=example_basis)
        # Both original and reversal contribute to turnover. Only the
        # replacement contributes to the independent GAAP comparison.
        turnover = 2 * (5600000000 + 125000000 + 33003) + 5600000000 + 125000000 + 32503
        cli("basis.example", trial_balance, human=("ShadowUncertified", "12 accounts",
            "gross debits and credits 17175098509 USD cents each",
            "108 · FERC -125000000 · CostOfRemovalReclass +500000 · GAAP -124500000 USD cents",
            "254 · FERC -5600000000 · CostOfRemovalReclass -500000 · GAAP -5600500000 USD cents"),
            predicate=lambda d: basis_ok(d, example_basis, turnover)
            and balance(d, vintages=2, depreciation=(125000000, 125000000), expenses=charges))
        cli("basis.corrected", slots, predicate=lambda d: basis_ok(d, example_basis, turnover)
            and len(d["receipts"]) == 12 and len(d["active_keys"]) == 6
            and all(k.endswith(":g1") for k in d["active_keys"]))

        feb_work, march_work = paired_periods(first)
        upcoming = adit_schedule("2027-03", {"feb": feb_work, "mar": march_work})
        schedule = gaap_schedule(march_work, linked=True)
        doc = schedule["document"]
        adjustment = doc["adjustments"][0]
        gross = 5600000000 + 2000000000 + 634880000 + 93164610 + 2000658 + 125000000 + 33003
        launch("before-basis", [march_work], previous=feb_work)
        before = cli("basis.before", status, predicate=lambda d: linked_close(d, False) and "basis_bridge" not in d)
        launch("linked-basis", [march_work], previous=feb_work, comparison=schedule)
        linked = cli("basis.close", status, predicate=lambda d: linked_close(d, True) and basis_ok(d, schedule, gross)
                     and d["excess_adit_schedule"] == upcoming
                     and d["close_run"] != before["close_run"] and d["fold_digest"] == before["fold_digest"]
                     and d["ending_rate_base"]["previous_workpaper_digest"] == feb_work["approved_digest"]
                     and d["regulatory"]["release_cents"] == "2000000000")
        linked_trial = cli("basis.balance", trial_balance, predicate=lambda d: basis_ok(d, schedule, gross)
            and balance(d, 634880000, fuel=(-93164610,), refunds=(2000658,), vintages=1,
                        depreciation=(125000000,), releases=(2000000000,),
                        expenses=[(dr, cr, amounts[:1]) for dr, cr, amounts in charges]))
        checked_slots = cli("basis.slots", slots, predicate=lambda d: basis_ok(d, schedule, gross)
            and len(d["receipts"]) == len(d["active_keys"]) == 11
            and {r["key"] for r in d["receipts"]} == set(d["active_keys"])
            and sum(int(r["amount_cents"]) for r in d["receipts"]) == gross)
        def linked_discovery(data):
            export, = data["outbox_cuts"]
            pin = export["outbox_digest"]
            expected = dict(outbox_at=march_work["workpaper"]["transport"]["settlement"]["anchor"],
                            approved_digest=march_work["approved_digest"], outbox_digest=pin)
            return (len(pin) == 64 and int(pin, 16) > 0
                    and data == dict(checked_slots, corrections=linked["corrections"], outbox_cuts=[expected]))

        linked_slots = cli("basis.slot.show", ["books", "slot", "show", *suffix], predicate=linked_discovery)
        linked_register = cli("basis.explain", ["books", "trial-balance", "explain", "--account", "254"] + suffix,
            predicate=lambda d: basis_ok(d, schedule, gross) and d["account"] == "254"
            and [(r["side"], r["amount_cents"], r["reversed"]) for r in d["lines"]]
            == [("credit", "5600000000", False), ("debit", "2000000000", False)])
        cut = client.current_anchor(op)
        ask_close = ["question", "run", "Q-FA-03", *suffix]
        cli("question.linked.account", ["question", "run", "Q-FA-01", *suffix, "--account", "254", "--as-of", cut],
            human=("ShadowUncertified", "Account 254", "-3600000000 net debit", "no certificate",
                   "Excess ADIT rga_plant · ARAM · 5600000000 USD cents remaining · scheduled 2027-04 1400000000 cents"),
            predicate=lambda d: d["workpaper_digest"] == march_work["approved_digest"]
            and d["excess_adit_schedule"] == upcoming,
            verify=lambda env: linked_question(env, "Q-FA-01", cut, linked_trial, linked_register))
        cli("question.linked.close", [*ask_close, "--as-of", cut],
            human=("11 active slots", "metrics_and_regscreen", "Operating payables at 2027-03-31 · 33003 USD cents",
                   "Due 2027-04-15 · 20000 cents · 23002 cumulative",
                   "Excess ADIT rga_feb · ARAM · 0 USD cents remaining · schedule complete", *timing),
            predicate=lambda d: d["missing_inputs"] == ["metrics_and_regscreen"],
            verify=lambda env: linked_question(env, "Q-FA-03", cut, linked, linked_slots))
        rate = Fraction(1999966997, 27375000000 + 93164610)
        cli("basis.return", metric_command(total), predicate=lambda d: d["driver_source"] == "reconciled_ending_base"
            and d["income_cents"] == "1999966997" and d["rate_base_cents"] == "27468164610"
            and (d["numerator"], d["denominator"]) == (str(rate.numerator), str(rate.denominator)))
        launch("basis-restart", [march_work], previous=feb_work, comparison=schedule)
        cli("basis.restart", status, predicate=lambda d: d == linked)

        # Always re-pin the containing package. Each rejection must come
        # from the particular inner comparison invariant under test.
        def changed(**values):
            return cost_item(dict(doc, **values))

        launch("reject.basis.digest", [march_work], "basis comparison digest mismatch",
               previous=feb_work, comparison=dict(schedule, digest=feb_work["approved_digest"]))
        launch("reject.basis.stale", [march_work], "stale or mis-scoped basis comparison",
               previous=feb_work, comparison=changed(workpaper_digest=first["approved_digest"]))
        launch("reject.basis.ledger", [march_work], "stale or mis-scoped basis comparison",
               previous=feb_work, comparison=changed(ledger=feb_work["workpaper"]["ledger"]))
        launch("reject.basis.duplicate", [march_work], "duplicate basis comparison account",
               previous=feb_work, comparison=changed(accounts=doc["accounts"] + doc["accounts"][:1]))
        launch("reject.basis.evidence", [march_work], "duplicate basis adjustment evidence", previous=feb_work,
               comparison=changed(adjustments=[dict(adjustment, source_digest=doc["source_digest"])]))

        def shifted(deltas):
            return [dict(r, net_debit_cents=str(int(r["net_debit_cents"]) + deltas.get(r["account"], 0)))
                    for r in doc["accounts"]]

        # The signed sum and the gross sides still agree after a one-cent
        # expense swap. Keep FERC diagnostics, but withhold the witness.
        mismatch = changed(accounts=shifted({"864": -1, "923": 1}))
        launch("basis-swap", [march_work], previous=feb_work, comparison=mismatch)
        issue = "FERC and GAAP movements disagree for account 864. Check the signed movement"
        cli("basis.unreconciled", status, human=("ShadowUncertified", "FPLINE-REF-514", issue),
            absent=("CostOfRemovalReclass", "gross debits", "11999"),
            predicate=lambda d: linked_close(d, False) and basis_ok(d, mismatch)
            and d["fold_digest"] == before["fold_digest"] and d["close_run"] == before["close_run"])
        cli("question.linked.difference", ask_close, human=("FPLINE-REF-514", "unexplained_movement"),
            absent=("CostOfRemovalReclass", "11999"),
            predicate=lambda d: d["first_difference"] == dict(kind="unexplained_movement", account="864")
            and d["close_run"] == before["close_run"] and "trial_balance_and_bridge" in d["missing_inputs"]
            and all(basis_ok(s["envelope"]["data"], mismatch) for s in d["steps"]) and len(d["steps"]) == 2)
        cli("basis.refused", slots, expect=(8, 514), human=("FPLINE-REF-514", issue), absent=("11999",))
        launch("basis-plug", [march_work], previous=feb_work,
               comparison=changed(adjustments=[dict(adjustment, reason="plug")]))
        cli("basis.plug", slots, expect=(8, 514), human=("Use a reason supported",))
        launch("basis-omitted", [march_work], previous=feb_work,
               comparison=changed(accounts=[r for r in doc["accounts"] if r["account"] not in ("131", "489.2")]))
        cli("basis.omitted", slots, expect=(8, 514), human=("account 131. Supply the missing movement",))
        launch("basis-unexplained", [march_work], previous=feb_work, comparison=changed(adjustments=[]))
        cli("basis.unexplained", slots, expect=(8, 514))
        launch("basis-limit", [march_work], previous=feb_work,
               comparison=changed(accounts=shifted({"108": 124500001, "254": -124500001}),
                                  adjustments=[dict(adjustment, amount_cents="125000001")]))
        cli("basis.limit", slots, expect=(8, 514), human=("account 108. Limit the transfer",))
        # No presentation difference on this earlier, transport-only cut.
        # A PPA proposal preserves the comparison. Adoption must hide it.
        net = {"282": 5600000000, "254": -5600000000, "131": 634880000, "489.2": -634880000,
               "182.3": 71681610, "854": -71681610, "496": 2000658, "229": -2000658}
        identity = changed(workpaper_digest=repriced["approved_digest"], ledger=repriced["workpaper"]["ledger"],
                           source_digest=tl.blake3_hex(b"transport-only presentation"), adjustments=[],
                           accounts=[dict(account=k, net_debit_cents=str(v)) for k, v in net.items()])
        history_gross = 7 * 5600000000 + 5 * 634880000 + 2 * 93164610 + 71681610 + 3 * 2000658
        launch("prior-to-adjustments", history, comparison=identity)
        before = cli("window.before", status, human=timing,
                     predicate=lambda d: window_ok(d, spec, refreshed, march_window, vintage=1)
                     and reserve_ok(d, quote["items"], 1)
                     and d["tasks"][0]["state"] == "complete" and d["transport"]["settlement_state"] == "approved")
        prior = a
        corrections = []
        for i, change in enumerate(case["signed_adjustments"], 1):
            source = change["source"]
            stage(1, 0, change["reading"], source, i)
            proposal = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                           source_vintage=source, expect_predecessor=f"clm_mar_v{i-1}"),
                           f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
            if i == 1:
                cli("proposal", trial_balance, human=("FERC and GAAP movements reconciled", "8 accounts"),
                    absent=("CostOfRemovalReclass",), predicate=lambda d: revised_balance(d)
                    and basis_ok(d, identity, history_gross) and d["fold_digest"] == fuel_result["fold_digest"])
                pending = cli("window.pending", status,
                              human=(*timing, "PT-100 · gas day 2027-03-01 · open corrections 1 · commercial disputes 0"),
                              predicate=lambda d: window_ok(d, spec, refreshed, march_window, vintage=1, pending=1)
                              and d["stage"] == "provisional" and "adjustment_close" not in d
                              and all(d[k] == before[k] for k in ("transport", "refund_reserve", "fold_digest", "close_run", "tasks",
                                                                "task_evidence", "basis_bridge")))
                cli("window.question", ask_close, human=(*timing, "PT-100 · gas day 2027-03-01 · open corrections 1"),
                    predicate=lambda d: d["correction_windows"] == pending["correction_windows"]
                    and d["steps"][0]["envelope"]["data"] == pending and d["close_run"] == before["close_run"])
            prior_cut = client.current_anchor(op)
            applied = rpc("meas.vintage.commit", {"ppa_ref": proposal["ppa_ref"]})
            cli(f"stale.{i}", trial_balance, expect=(6, 561))
            # A retained anchor cannot retag current inputs. At the new anchor
            # the slot refusal must remove even the first, diagnostic close step.
            cli(f"question.older.{i}", [*ask_close, "--as-of", prior_cut], expect=(6, 561),
                absent=("ShadowUncertified",), verify=lambda env:
                env["anchor"] != prior_cut and question_failure(env, "Q-FA-03", 6, 561, None, "gym"))
            cli(f"question.stale.{i}", ask_close, expect=(6, 561), absent=("ShadowUncertified", "active slots"),
                verify=lambda env: question_failure(env, "Q-FA-03", 6, 561, 1, "gym"))
            cli(f"missing.adjustment.{i}", status, human=("ShadowUncertified", "balance needs review", "open corrections 0"),
                absent=("FERC and GAAP", "gross debits", "CostOfRemovalReclass", "metrics ready",
                        "Workpaper correction", "next missing input"),
                predicate=lambda d: state(d, "missing_adjustment")
                and window_ok(d, spec, refreshed, march_window, vintage=1, balanced=False)
                and not {"metric_readiness", "task_evidence", "corrections", "refund_reserve", "refund_exposure", "transport_revenue",
                         "adjustment_close"}.intersection(d)
                and "fold_digest" not in d and d["transport"]["settlement_state"] == "stale"
                and d["transport"]["tracker_state"] == "stale" and "tracker_valuation" not in d["transport"]
                and d["transport"]["refund_state"] == "stale" and "refund_candidate" not in d["transport"]
                and d["tasks"][9]["state"] == "missing" and "basis_bridge" not in d
                and d["tasks"][13] == dict(task="trial_balance_and_bridge", state="missing", reason=None)
                and d["transport"]["agreements"][0]["adoptions"][-1]["ppa_ref"] == applied["ppa_ref"])
            prior = cli(f"adjust.{i}", bill + ["sa_A", "--adjustment-of", a["reference"], "--source-vintage", source],
                        key=akey.replace(":sa_A:", f":sa_A.ppa.{source}:"),
                        predicate=lambda d: d["prior_bill"] == prior["reference"] and
                        d["money_summary"]["minor"] == str(change["usage_cents"]))
            corrections.append((prior, int(change["usage_cents"])))
        corrected = cli("corrected", status, predicate=lambda d: state(d, "prepared", eligible=True) and
                        "adjustment_close" not in d and
                        d["transport"]["settlement_state"] == "stale" and
                        [b["delta_cents"] for b in d["transport"]["agreements"][0]["bills"]] ==
                        ["634880000", "-51898", "1898"] and "prover_period_close" in d["missing_inputs"])
        replacement = settlement(corrected, 634830000, "cash_2")
        launch("stale-costs", [first, revised])
        cli("costs.stale", status, absent=("Operating payables", "vendor_parts"),
            predicate=lambda d: d["transport"]["settlement_state"] == "stale"
            and not {"operating_accruals", "operating_payables", "fold_digest"}.intersection(d))
        reassigned = dict(replacement, collections=[dict(replacement["collections"][0], receipt="cash_1")])
        launch("reassigned", [preview, approved, paper(reassigned, approved)], "reassigned collection receipt")
        launch("reject.index.drop", history + [paper(replacement, repriced)], "cannot discard approved fuel valuation")
        launch("reject.index.stale", history + [paper(replacement, repriced, tracker_valuation=valuation(replacement, t))],
               "corrected measurements need a revised fuel true-up")
        retire = dict(anchor=replacement["anchor"], input_digest=replacement["input_digest"], withdraw=True)
        launch("reject.refund.drop", history + [paper(replacement, repriced, tracker_valuation=retire)],
               "cannot discard approved refund provision")
        old = dict(replacement, refund_provision=quote)
        launch("reject.refund.stale", history + [paper(old, repriced, tracker_valuation=retire)],
               "corrected measurements need a revised refund basis")
        revised = paper(dict(replacement, refund_provision=dict(withdraw=True)), repriced, tracker_valuation=retire)
        vintages = history + [revised]
        launch("revision", vintages)
        revised_bills = {"sa_A": (a, 634880000, corrections, {"cash_2": 634830000})}
        revised_text = ("Transport collections · 620000000 firm + 14830000 usage = 634830000 USD cents",
                        "sa_A · original 634880000 · adjustments -50000 · collected 634830000 USD cents")
        result = cli("net", trial_balance, human=revised_text, predicate=lambda d: reserve_ok(d, {}, 2)
                     and revenue_ok(d, revised_bills, 3) and balance(d, 634880000, 634880000, 634880000,
                     634830000, fuel=(-93164610, -71681610, 0), refunds=(2000658, 2000658, 0)))
        cli("replacement", slots, predicate=lambda d: len(d["receipts"]) == 19 and len(d["active_keys"]) == 3
            and d["receipts"][-1]["amount_cents"] == "14830000" and
            all(k.endswith(":g3") for k in d["active_keys"] if ":fa.rev-" in k))
        proof_change = adjustment_proof(repriced, revised, a, corrections, refreshed["windows"]["PT-100"], 3)
        label = ("Transport adjustment · 634880000 to 634830000 USD cents · signed change -50000",
                 *(f"sa_A · PT-100 · gas day 2027-03-01 · {b['source_vintage']} · change {n} USD cents"
                   for b, n in corrections))
        change_status = cli("adjustment.close", status, human=label,
                            predicate=lambda d: adjustment_status(d, revised, proof_change))
        # The last cut has no refund left. Discovery must show the earlier
        # provision, its withdrawal and both intermediate fuel valuations.
        change_slots = cli("adjustment.slots", ["books", "slot", "show", *suffix],
                           human=(*label, "approved workpapers 5 · shadow receipts 19 · 3 active",
                                  "229 · 0 to -2000658 (change -2000658) · party ship_one -2000658",
                                  "229 · -2000658 to 0 (change 2000658) · party ship_one 2000658",
                                  "182.3 · 93164610 to 71681610 (change -21483000)",
                                  "131 · 634880000 to 634830000 (change -50000)"),
                           predicate=lambda d: d["adjustment_close"] == proof_change
                           and d["corrections"] == change_status["corrections"])
        cli("adjustment.question", ask_close, human=(*label, "adjustment close incomplete"),
            predicate=lambda d: d["question_id"] == "Q-FA-03" and d["steps_executed"] == len(d["steps"]) == 2
            and exposure_ok(d, change_status["transport"], a)
            and d["stage"] == "adjustment" and d["adjustment_close"] == proof_change
            and d["close_run"] == change_status["close_run"]
            and d["steps"][0]["envelope"]["data"] == change_status and d["steps"][1]["envelope"]["data"] == change_slots)
        cli("fuel.withdrawal", explain, predicate=lambda d: len(d["lines"]) == 4
            and sum(r["reversed"] for r in d["lines"]) == 2
            and d["transport"]["tracker_state"] == "ineligible" and "tracker_valuation" not in d["transport"]
            and d["receipts"][15]["withdraws"] == d["receipts"][10]["key"])
        withdrawn = cli("refund.withdrawal", liability, predicate=lambda d: len(d["lines"]) == 4
            and reserve_ok(d, {}, 2)
            and exposure_ok(d, d["transport"], a)
            and d["refund_exposure"]["claims"] == posted["refund_exposure"]["claims"]
            and d["refund_exposure"]["input_digest"] != posted["refund_exposure"]["input_digest"]
            and all(line["refund_components"] == posted["refund_reserve"]["by_shipper"]["ship_one"] for line in d["lines"])
            and [line["source_key"] for line in d["lines"]] == [d["receipts"][i]["key"] for i in (6, 6, 11, 11)]
            and sum(r["reversed"] for r in d["lines"]) == 2
            and all(r["party"] == "ship_one" and r["amount_cents"] == "2000658" for r in d["lines"])
            and d["transport"]["refund_state"] == "ineligible" and "refund_candidate" not in d["transport"]
            and d["receipts"][16]["withdraws"] == d["receipts"][11]["key"]
            and d["receipts"][16]["slot"] == "close-refund" and d["receipts"][16]["amount_cents"] == "0")

        def refund_history(data):
            out = data["outbox"]
            cuts = out["vintages"]
            return ([c["transport"]["close-refund"] for c in cuts] ==
                    ["unapproved", "unapproved", "2000658", "2000658", "withdrawn"]
                    and all("withdrawal_billing" not in cut for cut in cuts)
                    and settlement_matches(cuts[-1], corrected, replacement)
                    and cuts[:3] == issued_refund["outbox"]["vintages"]
                    and all(refund_cut(cut, {"sa_A": a}) for cut in cuts[2:4])
                    and [row["body_digest"] for row in out["documents"]] ==
                        [row["body_digest"] for row in withdrawn["receipts"]])

        retired_refund = cli("refund.retired", export_cut(revised), predicate=refund_history)
        cli("refund.withdrawn.question", ask_liability, human=(*EXPOSURE_TEXT, "Refund reserve withdrawn", "0 principal + 0 interest = 0 USD cents"),
            absent=("ship_one (sa_A)", "Refund reserve accrued"),
            predicate=lambda d: reserve_question(d, "229", result, withdrawn))
        revenue_command = ["books", "trial-balance", "explain", "--account", "489.2"] + suffix
        schedule = [(620000000, 14880000)] * 3 + [(620000000, 14830000)]
        register = cli("explain", revenue_command, human=revised_text,
            predicate=lambda d: len(d["lines"]) == 14 and sum(r["reversed"] for r in d["lines"]) == 6
            and revenue_lines(d, "489.2", schedule) and revenue_ok(d, revised_bills, 3)
            and d["transport"]["collections"] == replacement["collections"]
            and d["transport"]["approved_input_digest"] == replacement["input_digest"])
        cli("cash.revised", cash_lines, human=revised_text, predicate=lambda d:
            revenue_lines(d, "131", schedule) and revenue_ok(d, revised_bills, 3))
        cli("revenue.question", ["question", "run", "Q-FA-01", *suffix, "--account", "489.2"], human=revised_text,
            predicate=lambda d: d["question_id"] == "Q-FA-01" and d["steps_executed"] == len(d["steps"]) == 2
            and d["register_lines"] == 14 and d["reversal_lines"] == 6
            and d["transport_revenue"] == result["transport_revenue"] == register["transport_revenue"]
            and d["account_balance"] == dict(account="489.2", debit_cents="1904640000",
                                              credit_cents="2539470000", net_debit_cents="-634830000")
            and d["steps"][0]["envelope"]["data"] == result and d["steps"][1]["envelope"]["data"] == register)
        launch("restart", vintages)
        cli("replay", trial_balance, predicate=lambda d: d == result)
        cli("refund.original.restart", export_cut(priced, issued_refund), predicate=lambda d:
            d["outbox"] == issued_refund["outbox"] and d["outbox_digest"] == issued_refund["outbox_digest"])
        cli("refund.retired.restart", export_cut(revised, retired_refund), predicate=lambda d:
            refund_history(d) and d["outbox"] == retired_refund["outbox"]
            and d["outbox_digest"] == retired_refund["outbox_digest"])
        cli("adjustment.restart", status, predicate=lambda d: d == change_status)
        cli("withdraw", ["effect", "withdraw", prior["effect_id"], "--expect-digest", prior["effect_digest"]],
            key=f"fpline1:{world}:withdraw:SYS-A:{prior['effect_id']}:NT:g0",
            predicate=lambda d: d["status"] == "withdrawn" and d["effect_digest"] == prior["effect_digest"])
        cli("withdrawn.balance", trial_balance, expect=(6, 561))
        cli("withdrawn.status", status, absent=("Transport collections ·", "Transport adjustment ·"), predicate=lambda d:
            "adjustment_close" not in d and "corrections" not in d and
            state(d, "missing_adjustment") and "transport_revenue" not in d and
            d["transport"]["settlement_state"] == "stale" and "fold_digest" not in d and "collections" not in d["transport"] and
            [b["delta_cents"] for b in d["transport"]["agreements"][0]["bills"]] == ["634880000", "-51898"])
        return revenue_command

    def check_usage_and_windows(revenue_command):
        # A one-cent usage line crosses the half-cent invoice threshold.
        # The original March 14,880,000 Dth and revised 14,830,000 Dth
        # straddle 14,855,000. Keep the full reservation and collect it.
        small = json.loads(encode(spec))
        contract = small["billing"]["agreements"][0]
        contract["determinant"]["share"] = "1/29710000"
        contract["tariff"]["status"] = "final"
        contract.update(tracker=None, refund_illustration=None)
        small["billing"]["trackers"] = []
        seed = install(small)
        initial_close = close_month()
        original = cli("zero.bill", bill + ["sa_A"], key=akey, predicate=lambda d:
                       d["lines"]["usage_cents"] == "1" and d["money_summary"]["minor"] == "620000001")
        initial = cli("zero.preview", status, predicate=lambda d: state(d, "prepared", eligible=True)
                      and "transport_revenue" not in d)
        paid = paper(settlement(initial, 620000001, "cash_before"), seed)
        launch("first-payment", [seed, paid])
        cli("zero.before", trial_balance, predicate=lambda d: balance(d, 620000001)
            and revenue_ok(d, {"sa_A": (original, 620000001, [], {"cash_before": 620000001})}))

        def signed(step, vintage, usage, earlier=None):
            source = vintage["workpaper"]
            cut = source["transport"]["settlement"]["anchor"]

            def matches(data):
                doc = data["outbox"]
                history = doc["vintages"]
                active = history[-1]
                frames = doc["documents"]
                return (doc["world"] == world and doc["basis_state"] == "ShadowUncertified"
                        and data["outbox_digest"] == tl.blake3_hex(encode(doc))
                        and history[0]["transport"]["rev-usage"] == "unapproved"
                        and "settlement_inputs" not in history[0]
                        and settlement_matches(history[1], initial, paid["workpaper"]["transport"]["settlement"])
                        and settlement_matches(active, initial if usage == "1" else updated, source["transport"]["settlement"])
                        and active["recorded"] == cut and active["approval"] == vintage["approval"]
                        and active["billing"]["input"] == source["transport"]["settlement"]["input_digest"]
                        and active["transport"]["rev-usage"] == dict(cents=usage, agreements={"sa_A": usage})
                        and len(frames) == (4 if usage == "1" else 7)
                        and (usage == "1" or json.loads(frames[-1]["document"])["body"]["entry_class"]["target_key"]
                             == frames[3]["key"])
                        and all(tl.blake3_hex(r["document"].encode()) == r["digest"] for r in frames)
                        and (earlier is None or earlier["outbox"] == doc))

            return cli(step, export_cut(vintage, earlier), predicate=matches)

        paid_export = signed("zero.signed", paid, "1")
        changes = []
        for i, change in enumerate(case["signed_adjustments"], 1):
            source = change["source"]
            stage(1, 0, change["reading"], source, i)
            proposed = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                           source_vintage=source, expect_predecessor=f"clm_mar_v{i-1}"),
                           f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
            rpc("meas.vintage.commit", {"ppa_ref": proposed["ppa_ref"]})
            delta = -1 if i == 1 else 0
            adjustment = cli(f"zero.change.{i}", bill + ["sa_A", "--adjustment-of", original["reference"],
                             "--source-vintage", source], key=akey.replace(":sa_A:", f":sa_A.ppa.{source}:"),
                             predicate=lambda d: d["lines"]["usage_cents"] == str(delta)
                             and d["cumulative"]["usage_cents"] == "0" and d["ppa_ref"] == proposed["ppa_ref"])
            changes.append((adjustment, delta))
        updated = cli("zero.stale", status, predicate=lambda d: state(d, "prepared", eligible=True)
                      and d["transport"]["settlement_state"] == "stale" and "transport_revenue" not in d)
        final = paper(settlement(updated, 620000000, "cash_after"), paid)
        launch("zero-usage", [seed, paid, final])
        signed("zero.old", paid, "1", paid_export)
        final_export = signed("zero.current", final, "0")
        one_cent = adjustment_proof(paid, final, original, changes, initial_close["windows"]["PT-100"], 1)
        expected = {"sa_A": (original, 620000001, changes, {"cash_after": 620000000})}
        zeroed = cli("zero.slots", slots, predicate=lambda d: revenue_ok(d, expected, 1)
                     and d["adjustment_close"] == one_cent
                     and len(d["active_keys"]) == 2 and len(d["receipts"]) == 7
                     and d["receipts"][6]["withdraws"] == d["receipts"][3]["key"]
                     and not any(":fa.rev-usage:" in k for k in d["active_keys"]))
        cli("zero.adjustment", status, human=("620000001 to 620000000 USD cents · signed change -1",
            f"sa_A · PT-100 · gas day 2027-03-01 · {changes[-1][0]['source_vintage']} · change 0 USD cents"),
            predicate=lambda d: adjustment_status(d, final, one_cent))
        cli("zero.usage.balance", trial_balance, human=("620000000 firm + 0 usage = 620000000 USD cents",),
            predicate=lambda d: balance(d, 620000001, 620000000) and revenue_ok(d, expected, 1))
        cli("zero.explain", revenue_command, predicate=lambda d: revenue_ok(d, expected, 1)
            and revenue_lines(d, "489.2", [(620000000, 1), (620000000, 0)]))
        launch("zero-restart", [seed, paid, final])
        signed("zero.old.restart", paid, "1", paid_export)
        signed("zero.current.restart", final, "0", final_export)
        cli("zero.restart", slots, predicate=lambda d: d == zeroed)
        reconfirmed = paper(final["workpaper"]["transport"]["settlement"], final)
        launch("reconfirmed", [seed, paid, final, reconfirmed])
        cli("zero.reconfirmed", status, absent=("Transport adjustment ·",), predicate=lambda d:
            d["stage"] == "provisional" and "adjustment_close" not in d
            and d["corrections"][-2]["adjustment_digest"] == one_cent["delta_digest"]
            and "adjustment_digest" not in d["corrections"][-1] and d["corrections"][-1]["accounts"] == [])

        # Return above the half-cent threshold with a distinct measured total.
        # The intervening second zero replaced firm revenue but issued no usage
        # receipt. The next usage key is g2, while the next firm key is g3.
        source = "clm_mar_v3"
        stage(1, 0, 475000, source, 3)
        proposed = rpc("prover.ppa.prepare", dict(point_or_meter="PT-100", production_month=month,
                       source_vintage=source, expect_predecessor="clm_mar_v2"),
                       f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0")
        rpc("meas.vintage.commit", {"ppa_ref": proposed["ppa_ref"]})
        back = cli("zero.change.3", bill + ["sa_A", "--adjustment-of", original["reference"],
                   "--source-vintage", source], key=akey.replace(":sa_A:", f":sa_A.ppa.{source}:"),
                   predicate=lambda d: d["lines"]["usage_cents"] == "1"
                   and d["cumulative"]["usage_cents"] == "1" and d["ppa_ref"] == proposed["ppa_ref"])
        returned = cli("zero.return", status, predicate=lambda d: state(d, "prepared", eligible=True)
                       and d["transport"]["settlement_state"] == "stale" and "transport_revenue" not in d)
        restored = paper(settlement(returned, 620000001, "cash_restored"), reconfirmed)
        series = [seed, paid, final, reconfirmed, restored]
        launch("usage-restored", series)
        restored_bills = {"sa_A": (original, 620000001, changes + [(back, 1)], {"cash_restored": 620000001})}
        cli("zero.restored.balance", trial_balance, predicate=lambda d:
            balance(d, 620000001, 620000000, 620000000, 620000001)
            and revenue_ok(d, restored_bills, 3, usage_generation=2))
        cli("zero.restored.explain", revenue_command, predicate=lambda d:
            revenue_lines(d, "489.2", [(620000000, n) for n in (1, 0, 0, 1)]))

        def restored_matches(data):
            out = data["outbox"]
            frames = out["documents"]
            cuts = out["vintages"]
            return (len(cuts) == 5 and [cut["digest"] for cut in cuts] == [v["approved_digest"] for v in series]
                    and len(frames) == 12 and frames[:7] == final_export["outbox"]["documents"]
                    and [f["key"] for f in frames if ":fa.rev-usage:" in f["key"]] ==
                        [f"fpline1:{world}:fa.rev-usage:bk_gas:GasCo.gas:PM2027-03:g{g}" for g in range(3)]
                    and json.loads(frames[-1]["document"])["body"]["entry_class"]["kind"] == "Original"
                    and settlement_matches(cuts[-1], returned, restored["workpaper"]["transport"]["settlement"]))

        reissued = cli("zero.restored", export_cut(restored), predicate=restored_matches)
        launch("usage-restored-restart", series)
        signed("zero.prior", final, "0", final_export)
        cli("zero.restored.restart", export_cut(restored, reissued), predicate=lambda d:
            restored_matches(d) and d["outbox"] == reissued["outbox"])

        # At the exclusive instant just PT-100 is late. Its dispute must
        # survive the refusal without rewriting any effective ticket.
        late = dict(spec, correction_windows=[
            dict(row, as_of=march_window[2]) if (row["point"], row["period"]) == ("PT-100", month) else row
            for row in spec["correction_windows"]])
        install(late)
        booked = close_month()
        split = ("PT-100 · submission late", "PT-101, PT-102, PT-103 · submission open", *timing[1:])
        cutoff = cli("window.cutoff", status, human=split,
                     predicate=lambda d: window_ok(d, late, booked, march_window) and d["tasks"][0]["state"] == "complete")
        change = case["signed_adjustments"][0]
        source = change["source"]
        stage(1, 0, change["reading"], source, 1)
        cli("window.late", ["prover", "ppa", "prepare", "--point-or-meter", "PT-100",
            "--production-month", month, "--source-vintage", source, "--expect-predecessor", meters.V0],
            key=f"fpline1:{world}:ppa:CTR-42:PT-100.{source}:{month}:g0", expect=(3, 142))
        cli("window.dispute", status,
            human=(*split, "PT-100 · gas day 2027-03-01 · open corrections 0 · commercial disputes 1"),
            predicate=lambda d: window_ok(d, late, booked, march_window, disputes=1)
            and all(d[k] == cutoff[k] for k in ("transport", "tasks", "close_run", "fold_digest")))

    try:
        result, execution, elapsed = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", inputs["tax"] == PIN and inputs["station_fixture"] == station.GAS_PIN
             and result.returncode == 0 and "--books-replay" in result.stderr and "--simulation-world" in result.stderr,
             execution=execution, elapsed=elapsed)
        case = json.loads(FIX.read_bytes())
        flags = {row["name"] for row in tomllib.loads(FLAGS.read_text())["flag"]}
        world, month = case["world"], case["month"]
        windows = json.loads(meters.FIXTURE.read_bytes())
        spec = plan(case, windows)
        march_window = next(row for row in windows["months"] if row[0] == month)
        timing = ("submission open as of 2027-04-11 14:00:00 UTC", "submit before 2027-10-01 14:00:00 UTC",
                  "rebut before 2028-01-01 15:00:00 UTC")
        # One complete contract population. Exclude the intentionally unpriceable
        # controls from the distinct BD-126 plan before hashing this plan.
        spec["billing"]["agreements"] = [a for a in spec["billing"]["agreements"] if a["agreement"] == "sa_A"]
        spec["billing"]["trackers"] = [t for t in spec["billing"]["trackers"] if t["trk"] == "trk_billing"]
        root = pin = None
        track = ["tariff", "true-up", "prepare", "--trk", "trk_billing", "--period", month]
        bill = ["tariff", "bill", "prepare", "--shipper", "ship_one", "--system", "SYS-A",
                "--month", month, "--agreement"]
        tkey = f"fpline1:{world}:trueup:SYS-A:trk_billing:{month}:g0"
        akey = f"fpline1:{world}:bill:SYS-A:sa_A:{month}:g0"
        hand = json.loads(FIXTURE.read_bytes())
        suffix = ["--book", "bk_gas", "--period", "2027-03"]
        status = ["books", "close", "status"] + suffix
        total, equity = "ReturnOnRateBase", "EarnedEquityReturn"

        def metric_command(metric, period="2027-03"):
            return ["books", "metric", "run"] + suffix[:-1] + [period, "--metric", metric, "--definition", METRICS[metric]]

        trial_balance = ["books", "trial-balance", "show"] + suffix
        slots = ["books", "slot", "check"] + suffix
        daily, ask_liability = check_trackers_and_refund_parties()
        revenue_command = check_settlement_replay(daily, ask_liability)
        check_usage_and_windows(revenue_command)
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            subprocess.SubprocessError) as error:
        if not log.step_fail:
            print(f"transport fixture failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
            emit("incomplete", False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
