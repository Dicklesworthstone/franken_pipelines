"""Real CELL-MEAS writes and approved operating schedules, with an independent Fraction oracle."""
from collections import Counter
from copy import deepcopy
from datetime import date, datetime, timedelta, timezone
from fractions import Fraction as F
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time

from bd142_books import ROOT, FIXTURE, PIN, encode
import cargo_parent
import testlog_v1 as tl

GAS = ROOT / "fixtures/tariff/compressor_capture_1008.json"
AXES = ("receipts", "deliveries", "fuel", "inventory_change")
WORLD = "sim.w7kq2ma.3e81c0d9"
BASIS = "dry_60F_14.73psia"
ROUNDING = "HalfEven: station/month/account cumulative, wages per time record"
GAS_PIN = "blake3:974f3dcd24e87e92335c62ef5e1c68ec109fafb7fc914ffc2cd5f8f9540e7b75"
REFERENCE = json.loads(GAS.read_bytes())
ARMS = REFERENCE["arms"]
TAX = json.loads(FIXTURE.read_bytes())["gas"]


def h(s):
    return tl.blake3_hex(s.encode())


def meter_root(ticket):
    """Independently calculate the FMT-CAS-1 leaf for a CELL-MEAS write."""
    raw = (f"fpline.meas.evidence/1|claim={ticket['claim_id']}|point={ticket['point_id']}"
           f"|day={ticket['gas_day']}|v={ticket['vintage']}|qty={ticket['qty_mantissa']}"
           f"e-{ticket['qty_scale']}:{ticket['qty_unit']}:{ticket['qty_basis']}").encode()
    return tl.blake3_hex(b"fpline.cas.v1.leaf\0" + struct.pack("<II", 0, len(raw))
                         + bytes.fromhex(tl.blake3_hex(raw)))


def meter_roots(packet):
    """Follow the final approved claims, including unchanged earlier tickets."""
    arms = [packet["comparison"]["baseline"], packet] if "comparison" in packet else [packet]
    for arm in arms:
        writes = {r["claim_id"]: r for rev in arm["revisions"] for r in rev["batch"]}
        windows = arm["revisions"][-1]["paper"]["station_windows"]["windows"]
        for row in sorted(windows, key=lambda r: (r["station"], r["day"])):
            yield {axis: meter_root(writes[row["meters"][axis]["claim"]]) for axis in AXES}


def expected_openings(packet):
    """Read the day's final stock and inventory ticket from the earlier inputs."""
    prior = packet["previous"]
    tickets = {r["claim_id"]: r for r in prior["batch"]}
    for index, current in enumerate(packet["revisions"]):
        if index and "prior_correction" in packet:
            prior = packet["prior_correction"]
            tickets.update((r["claim_id"], r) for r in prior["batch"])
        series = prior["paper"]["station_windows"]
        closes = {w["station"]: w for w in series["windows"] if w["day"] == series["last"]}
        result = {}
        for route in current["paper"]["station_windows"]["fleet"]:
            name = route["station"]
            # The alias fixtures retain the old point. The replacement
            # keeps the old station name. West alone supplies no east stock.
            old = "east" if name == "east_new" else name
            if old not in closes:
                continue
            row = closes[old]
            claim = row["meters"]["inventory_change"]["claim"]
            ticket = tickets[claim]
            result[name] = {"station": old, "point": ticket["point_id"], "claim": claim,
                            "day": row["day"], "closing": row["closing"], "cas": meter_root(ticket)}
        yield result


def points_for(station):
    start = {"east": 100, "west": 200, "control": 300}[station]
    return {axis: f"pt_syn_PT-{start+i}" for i, axis in enumerate(AXES)}


def meter_plan(packet, stations):
    """Specify the physical boundary independently of the workpaper assignments."""
    periods, windows = [], []
    tariff = {"transporter": "SYS-TEST", "id": "station-test", "version": "v1", "clause": "test-11.6",
              "from": "PM2026-01", "until": "PM2028-01", "submit_months": 6,
              "rebuttal_months": 3, "boundary": "gas-day-cct"}
    months = [packet["period"]]
    if "previous" in packet:
        months.insert(0, packet["previous"]["paper"]["period"])
    for month in months:
        # During the first open correction month, well after the gas-day boundary.
        at = datetime.fromisoformat(month + "-01").replace(tzinfo=timezone.utc) + timedelta(days=35)
        for station in stations:
            points = points_for(station)
            basis = "wet" if station == "control" and packet["name"] == "basis" else BASIS
            periods.append(dict(system="sys_" + station, period=month, basis=basis, points=points,
                                sigma_dth=None, assumed_tariff=None))
            for point in points.values():
                windows.append(dict(point=point.removeprefix("pt_syn_"), period="PM" + month,
                                    scope="CTR-42", as_of=int(at.timestamp()), verified_until=1854021600,
                                    tariff=tariff))
    return dict(schema="fpline.synthetic-meters/1", world=WORLD, periods=periods, correction_windows=windows)


def package(name, first_day=None):
    spring = name in ("spring", "permutation", "runtime", "negative", "zero_delivery", "quote_conflict",
                      "cross_station")
    autumn = name == "autumn"
    fleet = spring or autumn
    first = date.fromisoformat(first_day or ("2026-03-07" if spring else "2026-10-31" if autumn else "2026-02-01"))
    length = 2 if spring else 1
    period = first.isoformat()[:7]
    due = "2026-12-01"
    source = ARMS[name] if name in ("save", "worse") else ARMS["baseline"]
    root = dict(first=str(first), last=str(first+timedelta(days=length-1)), basis=BASIS,
                quality=source["quality"], service=source["service"], composition=h("composition dry-1"),
                due=due, fleet=[], windows=[])
    writes = []
    stations = ["east", "west"] if fleet or name in ("month_pair", "month_duplicate") else ["east"]
    if name == "month_west":
        stations = ["west"]
    for station in stations:
        # Exchange complete planned boundaries, never individual roles.
        swapped = name in ("month_replacement", "month_replacement_shifted", "month_conflict", "month_duplicate")
        points = points_for({"east": "west", "west": "east"}[station] if swapped else station)
        root["fleet"].append(dict(station=station, tracker="tracker_" + station,
                                  boundary="boundary_" + station, points=points))
        for j in range(length):
            day = str(first+timedelta(days=j))
            stamp = station + day.replace("-", "")
            fuel, delivered = int(source["fuel"]), int(source["delivered"])
            purchased = "0" if station == "west" else "1" if fleet else str(fuel)
            opening, closing = ((50-j*2, 48-j*2) if fleet else (50, 50))
            loss = 1 if fleet else 0
            receipts = int(source["receipts"]) + closing-opening + loss + (3 if station == "west" else 0)
            if name == "cross_axis":
                delivered = fuel
                receipts = delivered + fuel
            if name in ("negative", "zero_delivery") and station == "east" and j == 0:
                delivered = -1 if name == "negative" else 0
                receipts = fuel + closing-opening + loss + delivered
            meters = {}
            for i, (a, quantity) in enumerate(zip(AXES, [receipts, delivered, fuel, closing-opening])):
                claim = "clm_" + stamp + str(i)
                meters[a] = dict(claim=claim, sigma="1/2")
                writes.append(dict(point_id=points[a], gas_day=day, claim_id=claim, vintage=0,
                                   qty_mantissa=str(quantity), qty_scale=0, qty_unit="Dth", qty_basis=BASIS))
            price = "801/2" if fleet else "500" if name == "reprice" else "400"
            prices = dict(day=day, quote=h(day + price), gas=price, power="3/2", hourly_cents="2000")
            if name == "quote_conflict" and station == "west" and j == 0:
                prices["gas"] = "800"
            maintenance = 700 if name == "maintenance" else 500
            if name in ("save", "no_saving", "worse"):
                maintenance += int(REFERENCE["scope"]["owner_cost_cents"])
            root["windows"].append(dict(station=station, day=day, quality=root["quality"],
                composition=root["composition"], meters=meters, opening=str(opening), closing=str(closing),
                loss=str(loss), purchased_gas=purchased, power_kwh="1", runtime_minutes=1200,
                labor_minutes=30, maintenance_cents=str(maintenance), prices=prices, source=h(stamp+str(maintenance))))
    return dict(name=name, world=WORLD, period=period), root, writes


def expense_summary(windows, invoices, boundaries):
    """Round each station's full monthly invoice independently of the daily postings."""
    def amounts(rows):
        stations = {row["station"] for row in rows}
        def invoice(account):
            exact = [invoices[station, account] for station in stations]
            posted = sum(map(round, exact))
            return posted, sum(exact) - posted

        gas, gas_carry = invoice("854")
        power, power_carry = invoice("855")
        labor = sum(int(row["labor_cents"]) for row in rows)
        maintenance = sum(int(row["maintenance_cents"]) for row in rows)
        retained = sum(F(row["retained_value_cents"]) for row in rows)
        posted = gas + power + labor + maintenance
        return {"gas": str(gas), "gas_carry": str(gas_carry), "power": str(power),
                "power_carry": str(power_carry), "labor": str(labor), "maintenance": str(maintenance),
                "retained_value": str(retained), "posted": str(posted),
                "exact": str(posted + gas_carry + power_carry)}

    return {"fleet": amounts(windows), "boundaries": {
        key: amounts([row for row in windows if row["boundary"] == key]) for key in boundaries}}


def oracle(root, observations):
    totals, charges, partial = {}, Counter(), {}
    routes = {r["station"]: r for r in root["fleet"]}
    trackers = {r["boundary"]: r["tracker"] for r in root["fleet"]}
    out = []
    for r in sorted(root["windows"], key=lambda v: (v["station"], v["day"])):
        station, day, prices = r["station"], r["day"], r["prices"]
        boundary = routes[station]["boundary"]
        tracker = trackers[boundary]
        claims = {k: c["claim"] for k, c in r["meters"].items()}
        physical = {a: F(observations[claims[a]]) for a in AXES}
        physical["loss"] = F(r["loss"])
        physical["unallocated"] = physical["receipts"] - sum(physical[k] for k in
            ("deliveries", "inventory_change", "fuel", "loss"))
        physical["purchased"] = F(r["purchased_gas"])
        physical["retained"] = physical["fuel"] - physical["purchased"]
        physical["balance_variance"] = sum(F(spec["sigma"])**2 for spec in r["meters"].values())
        totals.setdefault(boundary, Counter()).update(physical)

        def bill(account, amount):
            key = station, account
            old = partial.get(key, F(0))
            partial[key] = new = old + amount
            n = round(new) - round(old)
            charges[account] += n
            return str(n), str(new - round(new))

        gas, g = bill("854", physical["purchased"] * F(prices["gas"]))
        power, p = bill("855", F(r["power_kwh"]) * F(prices["power"]))
        labor = round(F(prices["hourly_cents"]) * F(r["labor_minutes"], 60))
        charges["853"] += labor
        charges["864"] += int(r["maintenance_cents"])
        seconds = {"2026-03-07": 82800, "2026-10-31": 90000}.get(day, 86400)
        out.append(dict(station=station, boundary=boundary, tracker=tracker, day=day, claims=claims,
            seconds=seconds, runtime_minutes=r["runtime_minutes"], quote=prices["quote"],
            gas_cents=gas, power_cents=power, gas_carry=g, power_carry=p, labor_cents=str(labor),
            maintenance_cents=r["maintenance_cents"], retained_value_cents=str(physical["retained"]*F(prices["gas"])),
            **{k: str(v) for k, v in physical.items()}))
    boundaries = {k: dict(tracker=trackers[k],
                          **{a: str(q) for a, q in t.items()}) for k, t in totals.items()}
    trial = {k: str(v) for k, v in charges.items()}
    om = charges["854"] + charges["855"] + charges["864"]
    trial.update({"232": str(-om-50), "242": str(-charges["853"])})
    control = {"om-transmission": str(om), "om-ag": "50", "payroll-accrual": trial["853"]}
    expense = sum(charges.values()) + 50
    observed = dict(station=dict(basis=root["basis"], quality=root["quality"], composition=root["composition"],
        service=root["service"], rounding=ROUNDING, windows=out, boundaries=boundaries), expense=str(expense), trial=trial)
    observed["station_expenses"] = expense_summary(out, partial, boundaries)
    return observed, control


def approval(period, root, batch, gen, expected, control):
    tag = period.replace("-", "")
    outside = dict(id="ag_" + tag, kind="professional_services", party="audit", cost_center="office",
                   source_digest=h("ag" + tag), date=root["first"], due=root["due"], invoice_cents="50")
    costs = dict(policy="pol_gas_operations_v1", income_before_cents="2000000", income_tax_cents="100000",
                 other_tax_scope=None, controls=control,
                 items=[dict(document=outside, digest=tl.blake3_hex(encode(outside)))])
    returns = dict(income_cents=str(1900000-int(expected["expense"])), rate_base_cents="20000000",
                   equity_bps=5000, debt_return_cents="100000")
    paper = dict(book="bk_gas", world=WORLD, period=period, locator=f"wkp_station_{tag}_{gen}",
                 ledger=h(f"ledger{tag}_{gen}"), policy="pol_station", generation=gen, returns=returns,
                 tax=TAX, station_windows=deepcopy(root), operating_accruals=costs)
    return dict(batch=batch, paper=paper, digest=tl.blake3_hex(encode(paper)))


def approved_day(packet, root, writes):
    readings = {r["claim_id"]: F(r["qty_mantissa"]) / 10**r["qty_scale"] for r in writes}
    packet["revisions"] = [approval(packet["period"], root, writes, 0, *oracle(root, readings))]
    packet["plan"] = meter_plan(packet, ["east"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
    return packet


def owner_choices(fixed_net, cost, saved):
    """The fixed owner keeps the full saving. The tracker returns it all."""
    def preferred(net):
        return "intervention" if net > 0 else "baseline" if net < 0 else "tie"

    def threshold(exposure, share=False):
        if not exposure:
            return "all" if not cost else "unreachable"
        value = cost / exposure
        return str(value) if value >= 0 and (not share or value <= 1) else "unreachable"

    return {
        "fixed_break_even_price": threshold(saved), "tracker_break_even_price": threshold(0),
        "break_even_fixed_share": threshold(fixed_net + cost, share=True),
        "exact_fixed_owner": str(fixed_net), "fixed_preferred": preferred(fixed_net),
        "exact_tracker_owner": str(-cost), "tracker_preferred": preferred(-cost),
        "exact_shipper_value": str(fixed_net + cost),
    }


def capture_cases():
    """Use the frozen tariff answers to check two independently signed station folds."""
    reference = {row["id"]: row for row in REFERENCE["cases"]}
    # 150 +/- 1/190 cents/Dth leaves the 90 Dth invoice on its original
    # cent and moves the 100 Dth invoice by one. The exact change in
    # benefit is only +/- 1/19 cent. Both round to zero, with opposite choices.
    fractional = {"carry_low": ("28499/190", "-1", "18/19"),
                  "carry_high": ("28501/190", "1", "-18/19")}
    for case in ("fixed", "price_low", "price_tie", "price_high", "no_saving", "negative",
                 *fractional, "residual"):
        if case in fractional:
            term = reference["price_tie"]
            price, booked, carry = fractional[case]
        else:
            term = reference["fixed" if case == "residual" else case]
            price, booked, carry = term["approved_cents_per_dth"], term["expected"]["owner_net_cents"], "0"
        intervention = "no_saving" if case == "no_saving" else term["arm"]
        arms = []
        for name in ("baseline", intervention):
            packet, root, writes = package(name)
            window = root["windows"][0]
            window["prices"].update(gas=price, quote=h(window["day"] + price))
            if case == "residual" and name == "save":
                # The same fuel, expense and delivery, but an unexplained
                # extra Dth on the receipt meter. Keep it in the workpaper.
                writes[0]["qty_mantissa"] = str(int(writes[0]["qty_mantissa"]) + 1)
            arms.append(approved_day(packet, root, writes))
        base, action = arms
        action["comparison"] = dict(baseline=base, effective=term["effective"],
            end_exclusive=REFERENCE["scope"]["end_exclusive"], owner_share=term["parameter"],
            provisional=reference["tracker"]["parameter"], price=price)
        if case == "fixed":
            fixed_terms = action["comparison"]
        control = reference["tracker"]["expected"]
        saved = F(term["expected"]["saved_dth"])
        expected = dict(saved_dth=str(saved), fixed_owner=term["expected"]["owner_net_cents"],
                        booked_owner=booked, carry_delta=carry,
                        owner_cost=REFERENCE["scope"]["owner_cost_cents"], tracker_owner=control["owner_net_cents"],
                        billed_dth=str(max(0, -saved)), returned_dth=control["credit_dth"] if saved > 0 else "0",
                        shipper_value=str(round(F(price)*saved)))
        if case == "residual":
            expected = dict(refused="unbalanced capture", unallocated_dth="1")
        else:
            expected.update(owner_choices(F(booked) + F(carry), F(expected["owner_cost"]), saved))
        if case == "fixed":
            fixed_expected = expected
        yield "capture_" + case, action, expected

    # Authorize each workpaper independently, including the changed input.
    # These are mismatched comparisons, not broken approval signatures.
    for fault in ("boundary", "tracker", "quote", "composition", "price", "retained", "power", "period",
                  "delivery", "precision"):
        packet, root, writes = package("save")
        row = root["windows"][0]
        if fault in ("boundary", "tracker"):
            root["fleet"][0][fault] += "_other"
        elif fault == "quote":
            row["prices"]["quote"] = h("other daily index")
        elif fault == "composition":
            row["composition"] = root["composition"] = h("other gas composition")
        elif fault == "retained":
            row["purchased_gas"] = "89"
            row["source"] = h("89 bought and 1 retained")
        elif fault == "power":
            # 1 kWh and 4/3 kWh both bill two cents. Their carries differ.
            row["power_kwh"] = "4/3"
            row["source"] = h("higher power")
            price = F(row["prices"]["power"])
            assert round(price) == round(F(row["power_kwh"]) * price) == 2
        elif fault == "delivery":
            packet["name"] = "reduced_service"
            # Balanced and identically priced, with one less Dth delivered.
            for ticket in writes[:2]:
                ticket["qty_mantissa"] = str(int(ticket["qty_mantissa"]) - 1)
        elif fault == "precision":
            for ticket, scale in zip(writes, (2, 3, 1, 4)):
                ticket.update(qty_scale=scale, qty_mantissa=str(int(ticket["qty_mantissa"]) * 10**scale))
        approved_day(packet, root, writes)
        packet["comparison"] = deepcopy(fixed_terms)
        if fault == "precision":
            yield "capture_precise", packet, deepcopy(fixed_expected)
            continue
        if fault == "price":
            packet["comparison"]["price"] = "401"
        if fault == "period":
            packet["comparison"]["end_exclusive"] = row["day"]
        reason = "comparison requires purchased fuel" if fault == "retained" else "unmatched station comparison"
        yield "capture_wrong_" + fault, packet, {"refused": reason}

    # Two individually valid approvals cannot bind different operating
    # records to one source, even when gas and all four meters agree.
    packet, root, writes = package("no_saving")
    baseline = fixed_terms["baseline"]["revisions"][0]["paper"]["station_windows"]["windows"][0]
    root["windows"][0]["source"] = baseline["source"]
    approved_day(packet, root, writes)
    packet["comparison"] = deepcopy(fixed_terms)
    yield "capture_source", packet, {"refused": "conflicting station evidence"}
    yield from operating_cases(fixed_terms)


def operating_cases(terms):
    """Calculate from quantities and rates, independently of the posting oracle."""
    # The baseline buys 100 Dth and 1 kWh, pays 30 minutes and spends 500 cents on maintenance.
    for case, arm, kwh, minutes in (
            ("power", "save", "2001", 30),
            ("labor", "save", "1", 106),
            ("same_bill", "save", "3/2", 30),
            ("mixed", "save", "2", 31),
            ("offset", "save", "203/3", 27),
            ("no_gas_change", "no_saving", "4/3", 32),
            ("two_carries", "save", "4/3", 30),
            ("unchanged", "baseline", "1", 30),
            ("reuse", "baseline", "1", 31),
            ("rate", "save", "2", 30),
            ("negative_cost", "baseline", "1", 29)):
        packet, root, writes = package(arm)
        row = root["windows"][0]
        row.update(power_kwh=kwh, labor_minutes=minutes)
        if case not in ("reuse", "unchanged"):
            row["source"] = h("station register " + case)
        contract = dict(deepcopy(terms), operating=True)
        if case == "rate":
            row["prices"].update(power="2", quote=h("different power rate"))
        if case == "two_carries":
            base, base_root, readings = package("baseline")
            contract["price"] = "28499/190"
            for window in (row, base_root["windows"][0]):
                window["prices"].update(gas=contract["price"], quote=h(row["day"] + contract["price"]))
            contract["baseline"] = approved_day(base, base_root, readings)
        approved_day(packet, root, writes)
        packet["comparison"] = contract
        name = "operating_" + case
        if case in ("reuse", "rate", "negative_cost"):
            reason = "conflicting station evidence" if case == "reuse" else "unmatched station comparison"
            yield name, packet, {"refused": reason}
            continue
        price = F(contract["price"])
        saved = 10 if arm == "save" else 0
        labor = round(F(2000 * minutes, 60)) - 1000
        maintenance = 0 if arm == "baseline" else 1500
        power = F(3, 2) * F(kwh)
        posted_power = round(power) - 2
        cost = labor + maintenance + power - F(3, 2)
        billed = round(100 * price) - round((100 - saved) * price) - labor - maintenance - posted_power
        benefit = price * saved - cost
        yield name, packet, {
            **owner_choices(benefit, cost, saved),
            "saved_dth": str(saved), "fixed_owner": str(round(benefit)), "booked_owner": str(billed),
            "carry_delta": str(benefit - billed), "owner_cost": str(cost), "tracker_owner": str(round(-cost)),
            "billed_dth": "0", "returned_dth": str(saved), "shipper_value": str(round(price * saved)),
            "labor_delta": str(labor), "maintenance_delta": str(maintenance), "power_delta": str(posted_power),
            "power_carry_delta": str(power - F(3, 2) - posted_power),
        }


def retention_cases():
    """Only the receipt-based clause is supplied. Bill each arm independently."""
    term = next(row for row in REFERENCE["cases"] if row["id"] == "retention")
    fraction = F(term["parameter"])
    cost = F(REFERENCE["scope"]["owner_cost_cents"])
    for case, arm, price, power in [
            ("save", "save", term["approved_cents_per_dth"], "1"),
            ("worse", "worse", "400", "1"),
            ("unchanged", "no_saving", "400", "1"),
            ("flip", "save", "160", "1"),
            ("low", "save", "65989/400", "1"),
            ("tie", "save", "165", "1"),
            ("high", "save", "66011/400", "1"),
            ("power", "save", "165", "3/2")]:
        pair = []
        for name in ("baseline", arm):
            packet, root, writes = package(name)
            row = root["windows"][0]
            row["prices"].update(gas=price, quote=h(row["day"] + price))
            if name == arm and power != "1":
                row.update(power_kwh=power, source=h("retention power"))
            pair.append(approved_day(packet, root, writes))
        base, action = pair
        action["comparison"] = {
            "baseline": base, "effective": term["effective"], "end_exclusive": REFERENCE["scope"]["end_exclusive"],
            "retention": term["parameter"], "price": price,
        }
        before = ARMS["baseline"]
        after = ARMS["baseline" if arm == "no_saving" else arm]
        supplier = F(before["fuel"]) - F(after["fuel"])
        recovery = fraction * F(after["receipts"]) - fraction * F(before["receipts"])
        kept = supplier + recovery
        extra = cost + (F(power) - 1) * F(3, 2)
        net = kept * F(price) - extra
        value = -recovery * F(price)
        booked = (round(F(before["fuel"]) * F(price)) - round(F(after["fuel"]) * F(price))
                  - cost - round(F(power) * F(3, 2)) + 2)
        expected = {
            "saved_dth": str(supplier), "recovery_delta_dth": str(recovery), "tracker_due_dth": "0",
            "credit_dth": "0", "owner_dth": str(kept), "shipper_dth": str(-recovery),
            "owner_net_cents": str(round(net)), "shipper_value_cents": str(round(value)),
            "preferred": "intervention" if net > 0 else "baseline" if net < 0 else "tie",
        }
        if case == "save" and expected != term["expected"]:
            raise ValueError("retention split differs from BD-1008")
        yield "retention_" + case, action, dict(
            expected, exact_owner=str(net), exact_shipper=str(value), cost=str(extra), booked=str(booked),
            carry_delta=str(net + value - booked), break_even=str(extra / kept) if kept > 0 else "unreachable")
        if case == "save":
            for fault, change in [("negative", {"retention": "-1/11"}), ("excess", {"retention": "12/11"}),
                                  ("expired", {"end_exclusive": term["effective"]}), ("price", {"price": "401"})]:
                altered = dict(action, comparison=dict(action["comparison"], **change))
                yield "retention_" + fault, altered, {"refused": "unmatched station comparison"}


def fleet_capture_cases():
    """Compare only east's second day. Earlier fuel includes shipper gas."""
    def arm(action, price, power):
        packet, root, writes = package("spring")
        packet["name"] = "fleet_action" if action else "fleet_base"
        packet["select"] = {"station": "east", "day": root["last"]}
        first, east, _, west = root["windows"]
        # Different opening invoice balances on the same two accounts.
        first.update(purchased_gas="2" if action else "1", power_kwh="4/3" if action else "1",
                     source=h(packet["name"] + " opening"))
        target = ARMS["save" if action else "baseline"]
        east.update(purchased_gas=target["fuel"], closing=east["opening"], loss="0",
                    maintenance_cents="2000" if action else "500", power_kwh=power,
                    source=h(packet["name"] + " east " + power))
        east["prices"].update(gas=price, quote=h(east["day"] + price))
        # A real expense on the other station must not enter east's result.
        west.update(purchased_gas="100", closing=west["opening"], loss="0",
                    maintenance_cents="9500" if action else "500",
                    source=h(packet["name"] + " west"))
        west["prices"] = deepcopy(east["prices"])
        for route in root["fleet"]:
            route.update(boundary="boundary_joint", tracker="tracker_joint")
        tickets = {r["claim_id"]: r for r in writes}
        for axis, value in zip(AXES, [target["receipts"], target["delivered"], target["fuel"], "0"], strict=True):
            tickets[east["meters"][axis]["claim"]]["qty_mantissa"] = value
        tickets[west["meters"]["receipts"]["claim"]]["qty_mantissa"] = "1100"
        tickets[west["meters"]["inventory_change"]["claim"]]["qty_mantissa"] = "0"
        if action:
            root["fleet"].reverse()
            root["windows"].reverse()
        readings = {k: F(r["qty_mantissa"]) for k, r in tickets.items()}
        packet["revisions"] = [approval(packet["period"], root, writes, 0, *oracle(root, readings))]
        packet["plan"] = meter_plan(packet, ["east", "west"])
        packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
        return packet

    for case, price, power in [("fixed", "400", "1"), ("low", "28499/190", "1"),
                               ("tie", "150", "1"), ("high", "28501/190", "1"),
                               ("power", "150", "4/3")]:
        base = arm(False, price, "1")
        action = arm(True, price, power)
        action["comparison"] = {"baseline": base, "effective": "2026-03-08", "end_exclusive": "2026-03-09",
                                "owner_share": "1", "provisional": "100", "price": price}
        # Price today's gas directly. Independently difference the two
        # rounded supplier invoices and the two electricity invoices.
        rate = F(price)
        opening = F(801, 2)
        base_gas = round(opening + 100 * rate) - round(opening)
        new_gas = round(801 + 90 * rate) - 801
        electricity = F(3, 2) * F(power)
        power_delta = round(2 + electricity) - 2 - (3 - round(F(3, 2)))
        cost = 1500 + electricity - F(3, 2)
        exact = 10 * rate - cost
        booked = base_gas - new_gas - 1500 - power_delta
        yield "fleet_" + case, action, {
            "saved_dth": "10", "booked": str(booked), "carry_delta": str(exact - booked),
            "power_delta": str(power_delta), "power_carry_delta": str(cost - 1500 - power_delta),
            "fixed": str(exact), "tracker": str(-cost), "credit_dth": "10", "shipper": str(10 * rate),
            "preferred": "intervention" if exact > 0 else "baseline" if exact < 0 else "tie",
            "retention_owner": str(100 * rate / 11 - cost), "recovery_delta_dth": "-10/11"}
        if case == "fixed":
            for fault, change, reason in [
                    ("station", {"station": "absent"}, "missing station gas day"),
                    ("day", {"day": "2026-03-09"}, "missing station gas day"),
                    ("retained", {"day": "2026-03-07"}, "comparison requires purchased fuel"),
                    ("pair", {"station": "west"}, "unmatched station comparison")]:
                altered = dict(action, select=dict(action["select"], **change))
                yield "fleet_wrong_" + fault, altered, {"refused": reason}


def decision_case():
    """Two equal fuel meters share an expense posting and a dated quote."""
    packet, root, writes = package("spring", first_day="2026-02-01")
    packet["name"] = "decision_fuel"
    for route in root["fleet"]:
        route.update(boundary="boundary_joint", tracker="tracker_joint")
    tickets = {r["claim_id"]: r for r in writes}
    for row in root["windows"]:
        second = row["day"] == root["last"]
        if second:
            row.update(purchased_gas="100", closing=row["opening"], loss="0")
            row["prices"].update(gas="80101/200", quote=h("February 2 index"))
        for axis, n in [("receipts", 1100 if second else 1099), ("inventory_change", 0 if second else -2)]:
            tickets[row["meters"][axis]["claim"]]["qty_mantissa"] = str(n)
    expected, control = oracle(root, {k: F(r["qty_mantissa"]) for k, r in tickets.items()})
    rev = approval(packet["period"], root, writes, 0, expected, control)
    packet["revisions"] = [rev]
    packet["plan"] = meter_plan(packet, ["east", "west"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))

    # Complete the physical close for east. The approved station report
    # itself still covers only the first two days of February.
    packet["remaining"] = [
        dict(r, gas_day=f"2026-02-{day:02}", claim_id=f"clm_east202602{day:02}{axis}")
        for day in range(3, 29) for axis, r in enumerate(writes[4:8])]
    dim = {"world": WORLD, "book": "bk_gas", "basis": BASIS, "unit": "Dth"}
    start = int(datetime.fromisoformat("2026-02-02T09:00:00-06:00").timestamp())
    scope = dict(dim, asset="east", boundary="boundary_joint", action="compressor", arm="baseline",
                 fork="fork1", calendar="CAL-NAESB-CCT", zone="America/Chicago", day=root["last"],
                 start=str(start), end=str(start + 86400), tz=None)
    decisions = {}
    for case in ("approved", "meter", "asset", "boundary", "quote", "tracker", "payroll", "partial"):
        pos = 14 if case == "meter" else 6
        ticket = writes[pos]
        source = dict(dim, id=ticket["point_id"], origin="observed", uncertainty="meter",
                      recorded=str(pos + 1), revision="1", dth="100", cas=meter_root(ticket), content=None)
        decision = {"schema": "fpline.decision-evidence/1", "scope": scope.copy(), "anchor": None,
                    "predecessor": None, "sources": [source], "destinations": [], "links": []}
        if case == "asset":
            decision["scope"]["asset"] = "west"
        if case == "boundary":
            decision["scope"]["boundary"] = "boundary_other"
        for dest, dth in [("A", "40"), ("B", "60")]:
            pending = case == "partial" and dest == "B"
            party = dict(dim, id=dest, dth=dth, recorded="1", agreement="firm" + dest, tracker="tracker_joint",
                         clause=h("fuel clause " + dest), price=h("February 2 index"), effective="2026-02-01",
                         until="2026-03-01", approval=h("approval_" + rev["paper"]["locator"]),
                         workpaper=None, outbox=None, entry=None, certificate=None,
                         missing={"at": "entry", "reason": "pending"})
            if pending:
                party.update(workpaper=h("pending B"), missing={"at": "outbox", "reason": "not_dispatched"})
            if dest == "B" and case == "quote":
                party["price"] = h("another quote at the same rate")
            if dest == "B" and case == "tracker":
                party["tracker"] = "tracker_other"
            decision["destinations"].append(party)
            decision["links"].append({"from": source["id"], "to": dest, "dth": dth, "basis": BASIS})
        decisions[case] = decision
    packet["decisions"] = decisions
    # East starts with 400.5 cents, west with zero. The second day costs
    # 40050.5 cents on each meter, with different actual posted amounts.
    exact = 100 * F("80101/200")
    posted = round(F("801/2") + exact) - round(F("801/2"))
    expected["decision"] = {
        "approved": {"dth": "100", "shares": ["40", "60"], "posted": str(posted), "carry": str(exact - posted),
                     "fleet": str(round(F("801/2") + exact) + round(exact))},
        "meter": "station fuel meter", "asset": "station fuel meter", "boundary": "station scope",
        "quote": "station fuel terms", "tracker": "station fuel terms", "payroll": "station posting",
        "partial": "station posting"}
    return packet["name"], packet, dict(expected, cuts=1)


def decision_capture():
    """Compare two independently closed stations with matching commercial terms."""
    price = 400
    cost = int(REFERENCE["scope"]["owner_cost_cents"])
    quote = h("February 2 compressor capture at 400 cents")

    def arm(role, target):
        _, packet, _ = decision_case()
        packet["name"] = "decision_" + role
        rev, = packet["revisions"]
        root, writes = rev["paper"]["station_windows"], rev["batch"]
        for row in root["windows"]:
            if row["day"] == root["last"]:
                row["prices"].update(gas=str(price), quote=quote)
                row["source"] = h(role + " " + row["station"] + " " + quote)
        east = root["windows"][1]
        east.update(purchased_gas=target["fuel"], maintenance_cents=str(500 + (cost if role == "intervention" else 0)))
        writes[4]["qty_mantissa"] = target["receipts"]
        writes[6]["qty_mantissa"] = target["fuel"]
        readings = {t["claim_id"]: F(t["qty_mantissa"]) for t in writes}
        packet["revisions"] = [approval(packet["period"], root, writes, 0, *oracle(root, readings))]

        template = packet["decisions"]["approved"]
        template["scope"]["arm"] = role
        source, = template["sources"]
        source.update(dth=target["fuel"], cas=meter_root(writes[6]))
        if role == "intervention":
            # Carry the lower evidence ceiling of the derived intervention.
            source["origin"] = "derived"
        parties = zip(template["destinations"], template["links"], [F(2, 5), F(3, 5)], strict=True)
        for dest, link, fraction in parties:
            dest["price"] = quote
            dest["dth"] = link["dth"] = str(fraction * int(target["fuel"]))
        decisions = {}
        for rule in ("fixed", "tracker", "retention", "short", "future"):
            decision = deepcopy(template)
            for dest in decision["destinations"]:
                dest["clause"] = rule  # Bound to the selected legal body before admission.
            decisions[rule] = decision
        if role == "intervention":
            for case, change in [("mixed", {"clause": "tracker"}), ("changed", {"agreement": "firmC"}),
                                 ("dates", {"until": "2026-02-28"})]:
                decisions[case] = deepcopy(decisions["fixed"])
                decisions[case]["destinations"][1].update(change)
            decisions["action"] = deepcopy(decisions["fixed"])
            decisions["action"]["scope"]["action"] = "unrelated"
        packet["decisions"] = decisions
        return packet

    before, after = ARMS["baseline"], ARMS["save"]
    action = arm("intervention", after)
    saved = int(before["fuel"]) - int(after["fuel"])
    provisional = 100
    action["comparison"] = {"baseline": arm("baseline", before), "price": str(price), "provisional": str(provisional)}
    assert int(before["fuel"]) == provisional
    due = provisional - int(after["fuel"])
    expected = {}
    for name, rule, credit in [("fixed", "contract_fixed", 0), ("tracker", "tracker_with_true_up", due)]:
        net = (saved - credit) * price - cost
        expected[name] = {
            "rule": rule, "saved_dth": str(saved), "bill_delta_dth": "0", "due_dth": str(credit),
            "credit_dth": str(credit), "cost": str(cost), "owner": str(net), "shipper": str(credit * price),
            "preferred": "intervention" if net > 0 else "baseline" if net < 0 else "tie"}
    expected.update(substitution="fuel clause", mixed="fuel clause", changed="fuel agreements",
                    dates="fuel agreements", action="decision pair", reverse="decision pair",
                    price="unmatched station comparison", retention="fuel rule", short="fuel authority",
                    future="future", missing="fuel provisional", unbalanced="unmatched station comparison")
    return "decision_capture", action, expected


def decision_pins(packet, result, inputs, prefix="decision_"):
    """Rebuild every reviewed packet using the returned close and the original station receipts."""
    proof = result["decision_pins"]
    paper = deepcopy(packet["revisions"][0]["paper"])
    paper["station_windows"]["anchor"] = proof["recorded"]
    paper["replaces"] = None
    if tl.blake3_hex(encode(paper)) != proof["paper"] or proof["window"] != result["pins"][1]["source"]:
        return False
    if len({proof[name] for name in packet["decisions"]}) != len(packet["decisions"]):
        return False
    for name, decision in deepcopy(packet["decisions"]).items():
        decision["anchor"] = proof["anchor"]
        decision["scope"]["tz"] = proof["tz"]
        # Canonical window order is east 1, east 2, west 1, west 2.
        ticket = result["pins"][3 if name == "meter" else 1]["meters"]["fuel"]
        source, = decision["sources"]
        if ticket["cas"] != source["cas"] or ticket["point"] != source["id"]:
            return False
        source["content"] = ticket["frame"]
        for row in decision["destinations"]:
            if "clause_fixed" in proof:
                row["clause"] = proof["clause_" + row["clause"]]
            if row["workpaper"] is None:
                row["workpaper"] = proof["paper"]
                row["outbox"] = proof["payroll-accrual" if name == "payroll" else "om-transmission"]
        if tl.blake3_hex(encode(decision)) != proof[name]:
            return False
    for key, value in proof.items():
        if key != "recorded":
            inputs[prefix + key.replace("-", "_")] = "blake3:" + value
    return True


def capture_pins(packet, result, inputs):
    """Reconstruct each revision against its own four windows and one shared authority set."""
    left, right = result["baseline_pins"], result["decision_pins"]
    scope = packet["decisions"]["fixed"]["scope"]
    clauses = {
        "fixed": ("contract_fixed", "Fixed delivered bill. Operator purchases all fuel without sharing."),
        "tracker": ("tracker_with_true_up", "Recover 100 Dth provisionally. Return the entire excess once at settlement."),
        "retention": ("fixed_retention", "Retain one eleventh of receipts.")}
    names = {*clauses, "short", "future"}
    if set(result["authorities"]) != names or len({left["clause_" + n] for n in names}) != len(names):
        return False
    for name, body in result["authorities"].items():
        key = "clause_" + name
        rule, source = clauses.get(name, clauses["tracker"])
        digest = hashlib.sha256(source.encode()).hexdigest()
        mapping = hashlib.sha256(f"{source} => {rule}".encode()).hexdigest()
        anchor = "anc_9999999999999999" if name == "future" else "anc_0000000000000001"
        if (left[key] != right[key] or left[key] != tl.blake3_hex(encode(body))
                or body["schema"] != "fpline.capture-attribution/1" or body["world"] != scope["world"]
                or body["term"] != "fuel" or body["class"] != rule or body["anchor"] != anchor
                or body["legal_status"] != "final_without_review" or body["legal_sequence"] != 1
                or body["source_sha256"] != digest or body["span_sha256"] != digest
                or body["interpretation_sha256"] != mapping or body["from_unix_secs"] != int(scope["start"])
                or body["until_unix_secs"] != int(scope["end"]) - int(name == "short")):
            return False
    pins = result["pins"]
    return (len(pins) == 8
            and decision_pins(packet["comparison"]["baseline"], {"decision_pins": left, "pins": pins[:4]},
                              inputs, "baseline_decision_")
            and decision_pins(packet, {"decision_pins": right, "pins": pins[4:]}, inputs))


def shared_case(name, receipts):
    # Two stations on one tracker. West buys half a Dth on day one.
    # Its quarter cent remains outstanding on day two.
    packet, root, writes = package("spring")
    packet["name"] = name
    for route in root["fleet"]:
        route.update(boundary="boundary_joint", tracker="tracker_joint")
    root["windows"][2]["purchased_gas"] = "1/2"
    for ticket, amount in zip(writes[::len(AXES)], receipts, strict=True):
        ticket["qty_mantissa"] = str(amount)
    root["windows"].reverse()
    readings = {r["claim_id"]: F(r["qty_mantissa"]) for r in writes}
    expected, control = oracle(root, readings)
    packet["revisions"] = [approval(packet["period"], root, writes, 0, expected, control)]
    packet["plan"] = meter_plan(packet, ["east", "west"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
    return name, packet, dict(expected, cuts=1)


def residual_summary(station):
    result = {key: {"excess_dth": F(0), "shortfall_dth": F(0), "windows": []}
              for key in station["boundaries"]}
    for row in station["windows"]:
        delta = F(row["unallocated"])
        if delta:
            group = result[row["boundary"]]
            group["excess_dth" if delta > 0 else "shortfall_dth"] += abs(delta)
            group["windows"].append({"station": row["station"], "day": row["day"],
                                     "dth": str(delta), "variance": row["balance_variance"]})
    for group in result.values():
        for key in ("excess_dth", "shortfall_dth"):
            group[key] = str(group[key])
    return result


def ending_case(name, purchased):
    """Same physical gas day and plant, with a different payer for the fuel."""
    packet, root, writes = package(name)
    root["windows"][0].update(purchased_gas=str(purchased), source=h(name))
    readings = {r["claim_id"]: F(r["qty_mantissa"]) for r in writes}
    expected, control = oracle(root, readings)
    revision = approval(packet["period"], root, writes, 0, expected, control)
    paper = revision["paper"]
    paper["regulatory_origin"] = {
        "item": "rga_station", "principal": "synthetic_controller", "recovery_state": "Probable",
        "origin_lf": "lf_" + h("station tax policy"), "evidence": h("station tax judgment"), "start": "2026-03"}
    funding = {
        "year": 2026, "source": "fund_annual", "equity_source": "roe_order", "cessation_window_months": 3,
        "short_term_debt_cents": "0", "short_term_rate": "0", "long_term_debt_cents": "30000000000",
        "long_term_rate": "1/20", "preferred_stock_cents": "0", "preferred_rate": "0",
        "common_equity_cents": "30000000000", "common_equity_rate": "1/10"}
    group = {
        "account": "367", "opening_plant_cents": "60000000000", "opening_reserve_cents": "10000000000",
        "retirements_cents": "0", "removal_cost_cents": "0", "salvage_cents": "0",
        "studies": [{"source": "study_station", "effective": "2026-01", "annual_rate": "3/100"}]}
    paper["capital"] = {"funding": funding, "projects": [], "groups": [group], "timing": "first_of_month"}
    paper["returns"].pop("rate_base_cents")
    paper["returns"]["ending_rate_base"] = {
        "previous_workpaper_digest": None, "working_capital_cents": "1500000000",
        "tax_policies": [{"effective": "2026-01", "policy": "pol_corp", "regime": "Corporate", "addendum": None}]}
    revision["digest"] = tl.blake3_hex(encode(paper))
    packet["revisions"] = [revision]
    packet["plan"] = meter_plan(packet, ["east"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
    # Plant less opening reserve and a month of depreciation, less ordinary
    # and excess ADIT, plus working capital. Fuel purchases are expensed.
    depreciation = 60_000_000_000 * F(3, 100) / 12
    rate_base = 60_000_000_000 - 10_000_000_000 - depreciation - 8_400_000_000 - 5_600_000_000 + 1_500_000_000
    return name, packet, dict(expected, cuts=1, ending_rate_base_cents=str(rate_base))


def cases():
    denied = dict(missing="missing station observation", price="missing or invalid station price",
        basis="incompatible station basis or quality", repeated="incomplete or duplicate station interval",
        quality="incompatible station basis or quality", runtime="invalid gas-day runtime",
        inventory="station linepack discontinuity", purchase="purchased fuel exceeds metered fuel",
        control="513 operating control mismatch", authority="authority", stale="stale",
        negative="invalid station meter", quote_conflict="conflicting station evidence",
        changed_quote="conflicting station evidence", changed_invoice="conflicting station evidence",
        month_gap="station linepack discontinuity", month_source="conflicting station evidence",
        month_stale="stale", cross_station="station meter boundary mismatch",
        cross_axis="station meter boundary mismatch", cas_original="stale", cas_revision="stale",
        month_cas="stale", month_future="station opening depends on future evidence",
        month_revision_missing="stale", month_unapproved="superseded station opening inventory",
        month_conflict="ambiguous station opening inventory", month_duplicate="ambiguous station opening inventory")
    for fault in ("gap", "stale", "cas", "future", "unapproved", "revision_missing"):
        denied["month_alias_" + fault] = denied["month_" + fault]
    denied.update(month_shifted="stale", month_alias_shifted="stale", month_replacement_shifted="stale")
    for name in ["baseline", "save", "reprice", "maintenance", "spring", "autumn", "permutation", "revision",
                 "zero_delivery", "fresh_quote", "month_join", "month_unrelated", "month_outside",
                 "month_revision", "month_alias_join", "month_alias_revision", "month_replacement",
                 "month_independent", "month_reaffirmed", "month_rebased", *denied]:
        packet, root, writes = package(name)
        if name == "permutation":
            root["fleet"].reverse()
            root["windows"].reverse()
            writes.reverse()
        packet["revisions"] = []
        if name.startswith("month_"):
            scenario = name.replace("month_alias_", "month_", 1)
            previous = {"month_conflict": "month_pair", "month_independent": "month_west"}.get(name, "baseline")
            prior, series, batch = package(previous, "2026-01-31")
            old = {r["claim_id"]: r["qty_mantissa"] for r in batch}
            packet["previous"] = approval(prior["period"], series, batch, 0, *oracle(series, old))
            if scenario in ("month_cas", "month_outside"):
                # Only the prior closing inventory supplies this opening.
                index = 3 if scenario == "month_cas" else 0
                packet["withhold"] = dict(claim=batch[index]["claim_id"], affected=[index == 3])
            if scenario == "month_future":
                packet["previous_recorded_later"] = True
            if scenario in ("month_revision", "month_revision_missing"):
                # The first February approval predates this January correction.
                # Its opening remains 50. Only the next approval may use 51.
                revised = dict(batch[3], vintage=1, claim_id="clm_jan_inventory",
                               qty_mantissa="1", correction_reason="corrected inventory")
                old[revised["claim_id"]] = "1"
                close = series["windows"][0]
                close.update(closing="51", source=h("revised January close"))
                close["meters"]["inventory_change"]["claim"] = revised["claim_id"]
                packet["prior_correction"] = approval(prior["period"], series, [revised], 1, *oracle(series, old))
                if scenario == "month_revision_missing":
                    packet["withhold"] = dict(claim=revised["claim_id"], affected=[False, True])
            if scenario in ("month_shifted", "month_replacement_shifted", "month_reaffirmed", "month_rebased"):
                # January is corrected after the first February approval.
                # Only the receipt ticket changes. The inventory meter still
                # reports zero, whether the two absolute stocks are 50 or 51.
                revised = dict(batch[0], vintage=1, claim_id="clm_jan_receipts",
                               qty_mantissa="1101", correction_reason="corrected receipt")
                old[revised["claim_id"]] = revised["qty_mantissa"]
                close = series["windows"][0]
                close["meters"]["receipts"]["claim"] = revised["claim_id"]
                if scenario != "month_reaffirmed":
                    close.update(opening="51", closing="51", source=h("revised January stock"))
                packet["prior_correction"] = approval(prior["period"], series, [revised], 1, *oracle(series, old))
            window = root["windows"][0]
            if scenario == "month_gap":
                # Both months conserve independently, but 20 Dth appear overnight.
                window.update(opening="70", closing="70")
            if name == "month_source":
                window["source"] = series["windows"][0]["source"]
            if scenario in ("month_stale", "month_unrelated", "month_unapproved"):
                old_reading = batch[0 if scenario == "month_unrelated" else 3]
                when = "before_opening" if scenario == "month_unapproved" else "later"
                packet[when] = [dict(old_reading, vintage=1, claim_id="clm_prior_change",
                    qty_mantissa=str(int(old_reading["qty_mantissa"])+1), correction_reason="prior adjustment")]
        stations = sorted(s["station"] for s in root["fleet"])
        if name in ("month_conflict", "month_replacement", "month_replacement_shifted", "month_independent"):
            stations.append("west")
        if name in ("basis", "negative"):
            # Legal tickets at ingress. The workpaper then mixes a wet receipt
            # into a dry station or labels signed inventory as a delivery.
            stations.append("control")
            axis, origin = ("receipts", "receipts") if name == "basis" else ("deliveries", "inventory_change")
            points = root["fleet"][0]["points"]
            for reading in writes:
                if reading["point_id"] == points[axis]:
                    reading["point_id"] = points_for("control")[origin]
                    if name == "basis":
                        reading["qty_basis"] = "wet"
            points[axis] = points_for("control")[origin]
        packet["plan"] = meter_plan(packet, stations)
        packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
        # Exchange equal amounts together with their authentic claim IDs.
        # Every control and daily balance remains correct.
        if name == "cross_station":
            east, west = (s["points"] for s in root["fleet"])
            east["fuel"], west["fuel"] = west["fuel"], east["fuel"]
            for a, b in zip(root["windows"][:2], root["windows"][2:]):
                a["meters"]["fuel"], b["meters"]["fuel"] = b["meters"]["fuel"], a["meters"]["fuel"]
        elif name == "cross_axis":
            for row in (root["fleet"][0]["points"], root["windows"][0]["meters"]):
                row["fuel"], row["deliveries"] = row["deliveries"], row["fuel"]
        observations = {r["claim_id"]: r["qty_mantissa"] for r in writes}
        corrected = name.replace("month_alias_", "month_", 1) in (
            "month_revision", "month_revision_missing", "month_rebased", "revision",
            "changed_quote", "changed_invoice", "fresh_quote", "cas_original", "cas_revision")
        for gen in range(2 if corrected else 1):
            batch = deepcopy(writes)
            if gen or name == "stale":
                revised = dict(writes[0], vintage=1, qty_mantissa="1101", claim_id="clm_revised",
                               correction_reason="corrected receipt")
                if gen:
                    batch = [revised]
                    root["windows"][0]["meters"]["receipts"]["claim"] = revised["claim_id"]
                    observations[revised["claim_id"]] = revised["qty_mantissa"]
                else:
                    packet["later"] = [revised]
            window = root["windows"][0]
            if gen and "prior_correction" in packet:
                window.update(opening="51", closing="51", source=h("revised February opening"))
            if gen and name in ("changed_quote", "fresh_quote"):
                window["prices"]["gas"] = "500"
                if name == "fresh_quote":
                    window["prices"]["quote"] = h(window["day"] + "500")
            if gen and name == "changed_invoice":
                window["maintenance_cents"] = "700"
            expected, control = oracle(root, observations)
            expected["cuts"] = gen+1
            if "previous" in packet and name != "month_independent":
                prior_cut = packet["prior_correction"] if gen and "prior_correction" in packet else packet["previous"]
                original = packet["previous"]["batch"][3]
                inventory = next((r for r in prior_cut["batch"] if r["point_id"] == original["point_id"]), original)
                expected["station"]["opening_inventory"] = {"east": dict(
                    point=inventory["point_id"], day=inventory["gas_day"], claim=inventory["claim_id"],
                    closing=prior_cut["paper"]["station_windows"]["windows"][0]["closing"])}
            if name == "missing":
                batch.pop()
            elif name == "price":
                window["prices"].pop("gas")
            elif name == "repeated":
                root["windows"].append(deepcopy(window))
            elif name == "quality":
                window["quality"] = "sour"
            elif name == "runtime":
                window["runtime_minutes"] = 1440
            elif name == "inventory":
                window["closing"] = "49"
            elif name == "purchase":
                window["purchased_gas"] = "101"
            elif name == "control":
                control["om-transmission"] = "37500000"
            submitted = root
            if name.startswith("month_alias_"):
                # Rename only the current station. Keep the planned physical
                # points, boundary, tracker and independently priced costs.
                submitted = deepcopy(root)
                submitted["fleet"][0]["station"] = submitted["windows"][0]["station"] = "east_new"
                expected["station"]["windows"][0]["station"] = "east_new"
                carry = expected["station"]["opening_inventory"]
                carry["east_new"] = carry.pop("east")
            packet["revisions"].append(approval(packet["period"], submitted, batch, gen, expected, control))
        if name in ("cas_original", "cas_revision"):
            index = 0 if name == "cas_original" else 1
            packet["withhold"] = dict(claim=packet["revisions"][index]["batch"][0]["claim_id"],
                                      affected=[index == 0, True])
        yield name, packet, dict(refused=denied[name]) if name in denied else expected
    yield from capture_cases()

    yield shared_case("shared_boundary", (1099, 1099, 1102, 1102))

    # Equal stocks at both stations make a cross-station substitution
    # invisible to a quantity-only reconciliation.
    previous, january, earlier = package("month_pair", "2026-01-31")
    packet, february, writes = package("month_pair")
    january["windows"].reverse()
    february["fleet"].reverse()
    old = {r["claim_id"]: r["qty_mantissa"] for r in earlier}
    packet["previous"] = approval(previous["period"], january, earlier, 0, *oracle(january, old))
    readings = {r["claim_id"]: r["qty_mantissa"] for r in writes}
    expected, control = oracle(february, readings)
    packet["revisions"] = [approval(packet["period"], february, writes, 0, expected, control)]
    packet["plan"] = meter_plan(packet, ["east", "west"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
    expected["station"]["opening_inventory"] = {
        station: {"point": points_for(station)["inventory_change"], "day": "2026-01-31",
                  "claim": f"clm_{station}202601313", "closing": "50"} for station in ("east", "west")}
    yield packet["name"], packet, dict(expected, cuts=1)
    yield shared_case("balanced_windows", (1099, 1099, 1099, 1099))
    yield shared_case("offsetting_windows", (1102, 1096, 1096, 1102))
    # Gas rounds down at both stations, power up at both. Combining the
    # two before rounding gives the same overall expense on different legs.
    packet, root, writes = package("autumn")
    packet["name"] = "opposing_carries"
    root["windows"][1]["purchased_gas"] = "1"
    readings = {r["claim_id"]: F(r["qty_mantissa"]) for r in writes}
    expected, control = oracle(root, readings)
    packet["revisions"] = [approval(packet["period"], root, writes, 0, expected, control)]
    packet["plan"] = meter_plan(packet, ["east", "west"])
    packet["plan_digest"] = tl.blake3_hex(encode(packet["plan"]))
    yield packet["name"], packet, dict(expected, cuts=1)
    yield ending_case("ending_purchased", 100)
    yield ending_case("ending_retained", 0)
    yield from retention_cases()
    yield from fleet_capture_cases()
    yield decision_case()
    yield decision_capture()


def check_relations(positive):
    """Cross-check literal physical and economic answers before running the probe."""
    (base, save, repriced, maintenance, spring, autumn, permutation, revision,
     zero, fresh, joined, unrelated, outside, carried, alias, alias_revision, replacement, independent,
     reaffirmed, rebased, shared, pair, balanced, offsetting, opposing, bought, retained) = positive

    if not (bought["ending_rate_base_cents"] == retained["ending_rate_base_cents"] == "37350000000"
            and bought["trial"]["854"] == "40000" and retained["trial"]["854"] == "0"
            and retained["station_expenses"]["fleet"]["retained_value"] == "40000"
            and int(bought["expense"]) - int(retained["expense"]) == 40000):
        raise ValueError("station purchases or in-kind gas leaked into ending rate base")

    if opposing["station_expenses"]["fleet"] != {
            "gas": "800", "gas_carry": "1", "power": "4", "power_carry": "-1",
            "labor": "2000", "maintenance": "1000", "retained_value": "79299",
            "posted": "3804", "exact": "3804"}:
        raise ValueError("station rounding moved expense between accounts")
    if shared["station_expenses"]["fleet"]["exact"] != "28029/4":
        raise ValueError("shared boundary expense includes retained gas or duplicate carry")
    def first(r):
        return r["station"]["windows"][0]

    def without_opening(r):
        return dict(r, station={k: v for k, v in r["station"].items() if k != "opening_inventory"})

    def original_name(r):
        result = deepcopy(r)
        if first(result)["station"] != "east_new":
            raise ValueError("expected renamed station")
        first(result)["station"] = "east"
        carry = result["station"]["opening_inventory"]
        carry["east"] = carry.pop("east_new")
        return result

    expected = next(c["expected"] for c in REFERENCE["cases"] if c["id"] == "fixed")
    if not (pair["station"]["opening_inventory"]["east"] == joined["station"]["opening_inventory"]["east"]
            and pair["station"]["boundaries"]["boundary_east"] == joined["station"]["boundaries"]["boundary_east"]
            and pair["station"]["boundaries"]["boundary_west"]["retained"] == "100"
            and pair["trial"]["854"] == joined["trial"]["854"]):
        raise ValueError("month pair inventory or retained fuel mismatch")
    joint = shared["station"]["boundaries"]["boundary_joint"]
    clean = residual_summary(balanced["station"])["boundary_joint"]
    mixed = residual_summary(offsetting["station"])["boundary_joint"]
    if not (balanced["trial"] == offsetting["trial"] == shared["trial"]
            and balanced["station"]["boundaries"] == offsetting["station"]["boundaries"]
            and clean == {"excess_dth": "0", "shortfall_dth": "0", "windows": []}
            and mixed["excess_dth"] == mixed["shortfall_dth"] == "6"
            and [w["dth"] for w in mixed["windows"]] == ["3", "-3", "-3", "3"]):
        raise ValueError("offsetting station imbalances lost")
    windows = shared["station"]["windows"]
    if not (joint == {"tracker": "tracker_joint", "receipts": "4402", "deliveries": "4000", "fuel": "400",
                      "inventory_change": "-8", "loss": "4", "unallocated": "6", "retained": "795/2",
                      "purchased": "5/2", "balance_variance": "4"}
            and [w["gas_cents"] for w in windows] == ["400", "401", "200", "0"]
            and [w["gas_carry"] for w in windows] == ["1/2", "0", "1/4", "1/4"]
            and sum(F(w["retained_value_cents"]) for w in windows) == F(795 * 801, 4)
            and shared["trial"]["854"] == "1001" and shared["trial"]["855"] == "6"):
        raise ValueError("shared boundary or terminal carry mismatch")
    if not (first(base)["deliveries"] == first(save)["deliveries"] == "1000"
            and F(first(base)["fuel"]) - F(first(save)["fuel"]) == F(expected["saved_dth"]) == 10
            and int(first(save)["maintenance_cents"]) - int(first(base)["maintenance_cents"]) == 1500
            and int(base["expense"]) - int(save["expense"]) == int(expected["owner_net_cents"]) == 2500
            and base["station"]["boundaries"] == repriced["station"]["boundaries"] == maintenance["station"]["boundaries"]
            and int(repriced["expense"]) - int(base["expense"]) == 10000
            and int(maintenance["expense"]) - int(base["expense"]) == 200
            and spring == permutation and first(spring)["seconds"] == 82800 and first(autumn)["seconds"] == 90000
            and spring["trial"]["854"] == "801" and spring["trial"]["855"] == "6"
            and spring["station"]["boundaries"]["boundary_west"]["unallocated"] == "6"
            and revision["cuts"] == 2 and first(revision)["unallocated"] == "1"
            and revision["trial"] == base["trial"]
            and first(zero)["deliveries"] == "0" and first(zero)["unallocated"] == "0"
            and zero["trial"] == spring["trial"] and fresh["trial"] == repriced["trial"]
            and fresh["station"]["boundaries"] == revision["station"]["boundaries"]
            and joined == unrelated == outside == reaffirmed
            and rebased["station"]["opening_inventory"]["east"]["closing"] == "51"
            and rebased["station"]["opening_inventory"]["east"]["claim"] == joined["station"]["opening_inventory"]["east"]["claim"]
            and without_opening(rebased) == revision
            and original_name(alias) == replacement == joined and original_name(alias_revision) == carried
            and independent == base
            and joined["station"]["opening_inventory"]["east"]["closing"] == "50"
            and carried["station"]["opening_inventory"]["east"]["closing"] == "51"
            and without_opening(carried) == revision and without_opening(joined) == base):
        raise ValueError("station conservation or capture reference mismatch")


def reader():
    if "BD1017_PROBE" not in os.environ:
        if os.environ.get("XTASK_BIN") != "/usr/bin/false":
            raise ValueError("run through Cargo")
        return "/usr/bin/false", tl.blake3_file("/usr/bin/false")
    path = cargo_parent.executable()
    pin = tl.blake3_file(str(path))
    if (path != Path(os.environ["BD1017_PROBE"]) or not path.name.startswith("e2e_bd_1017-")
            or not cargo_parent.profile_dir(path) or pin != "blake3:" + os.environ["BD1017_PROBE_DIGEST"]):
        raise ValueError("unbound reader")
    return str(path), pin


def main():
    probe, digest = reader()
    if tl.blake3_file(str(FIXTURE)) != PIN or tl.blake3_file(str(GAS)) != GAS_PIN:
        raise ValueError("unexpected station fixture")
    entries = list(cases())
    check_relations([expected for _, packet, expected in entries
                     if "refused" not in expected and "comparison" not in packet and "decisions" not in packet])
    pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                fixtures=tl.blake3_file(str(GAS)), tax=PIN, script=tl.blake3_file(str(ROOT / "tests/e2e/bd_1017.sh")),
                driver=tl.blake3_file(__file__))
    pins["cargo_parent"] = tl.blake3_file(cargo_parent.__file__)
    pins["bin:service"] = digest
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-1017", str(ROOT), __file__, "integration", pins, label,
                           replay_argv=["bash", "tests/e2e/bd_1017.sh"])
    cmd = [probe, "--ignored", "--exact", "station_reader", "--nocapture", "--test-threads=1"]
    for name, packet, expected in entries:
        if "station" in expected:
            expected = dict(expected, residuals=residual_summary(expected["station"]))
        raw = encode(packet)
        started = time.monotonic_ns()
        run = subprocess.run(cmd, input=raw, capture_output=True, timeout=120, check=False)
        elapsed = (time.monotonic_ns() - started) / 1e6
        marker = b"BD1017_JSON:"
        lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
        rc = run.returncode
        result = json.loads(lines[0]) if rc == 0 and len(lines) == 1 else {}
        actual = result.get("observed", dict(exit=rc, replies=len(lines)))
        # Only dispatch produces a coded refusal. Installation errors carry
        # the actual workpaper diagnostic in observed.refused.
        denied = result.get("refusal")
        expected_refusal = {
            "authority": dict(code="FPLINE-REF-306", title="RoleNotHeld"),
            "stale": dict(code="FPLINE-REF-561", title="StaleAnchor"),
        }.get(expected.get("refused"))
        execution = dict(bin="service", bin_digest=digest, argv=cmd, env={}, exit=rc if rc >= 0 else None,
                         signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                         envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
        inputs = dict(pins, packet=tl.blake3_bytes(raw), paper="blake3:" + packet["revisions"][-1]["digest"],
                      meter_plan="blake3:" + packet["plan_digest"])
        if "comparison" in packet:
            base = packet["comparison"]["baseline"]
            inputs["baseline_paper"] = "blake3:" + base["revisions"][0]["digest"]
            inputs["baseline_plan"] = "blake3:" + base["plan_digest"]
        if "previous" in packet:
            inputs["previous_paper"] = "blake3:" + packet["previous"]["digest"]
            if "refused" not in expected:
                expected = dict(expected, openings=list(expected_openings(packet)))
        if "prior_correction" in packet:
            inputs["prior_correction"] = "blake3:" + packet["prior_correction"]["digest"]
        if result.get("withheld_cas"):
            inputs["withheld_cas"] = "blake3:" + result["withheld_cas"]
        if "carry_anchor_digest" in result:
            inputs["carry_anchor"] = "blake3:" + result["carry_anchor_digest"]
            inputs["carry_cas"] = "blake3:" + result["carry_cas"]
        if "west_carry_anchor_digest" in result:
            inputs["west_carry_anchor"] = "blake3:" + result["west_carry_anchor_digest"]
            inputs["west_carry_cas"] = "blake3:" + result["west_carry_cas"]
        for i, cut in enumerate(result.get("prior_pins", [])):
            inputs[f"prior_month_{i}"] = "blake3:" + cut["signed_month"]
            inputs[f"prior_report_{i}"] = "blake3:" + cut["station_detail"]
        for i, cut in enumerate(result.get("cut_pins", [])):
            inputs[f"cut_month_{i}"] = "blake3:" + cut["signed_month"]
            inputs[f"cut_report_{i}"] = "blake3:" + cut["station_detail"]
        observed_roots = []
        for i, entry in enumerate(result.get("pins", [])):
            inputs[f"window_{i}"] = "blake3:" + entry["source"]
            inputs[f"signed_month_{i}"] = "blake3:" + entry["signed_month"]
            inputs[f"station_detail_{i}"] = "blake3:" + entry["station_detail"]
            for axis in AXES:
                inputs[f"{axis}_{i}"] = "blake3:" + entry["meters"][axis]["frame"]
                inputs[f"{axis}_cas_{i}"] = "blake3:" + entry["meters"][axis]["cas"]
            observed_roots.append({axis: entry["meters"][axis]["cas"] for axis in AXES})
        if observed_roots or "refused" not in expected:
            wanted = list(meter_roots(packet))
            if observed_roots != wanted:
                actual = dict(result=actual, meter_roots=observed_roots, expected_meter_roots=wanted)
        if "decisions" in packet and "decision" in actual and not decision_pins(packet, result, inputs):
            actual = {"result": actual, "mismatch": "decision evidence"}
        if name == "decision_capture" and "fixed" in actual and not capture_pins(packet, result, inputs):
            actual = {"result": actual, "mismatch": "paired decision evidence"}
        ok = actual == expected and denied == expected_refusal and rc == 0
        log.emit(step=name, inputs=inputs, seed=dict(kind="lab", value="0"),
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-1017"),
                 observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if "refused" in actual else "accepted" if ok else "none",
                 reason=None if ok else "station window " + name, refusal=denied, fault=None, exec_rec=execution, elapsed_ms=elapsed)
    out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd1017-", dir=os.environ.get("BIG_SCRATCH"))) / "station.ndjson")
    report = log.finish_and_write(out)
    print(json.dumps({k: str(v) for k, v in report.items()}))
    if report["verdict"] != "PASS":
        # The Rust caller (e2e_bd_1017.rs) shows stderr first; the log itself stays on the worker.
        failed = [rec["step"] for rec in log.records
                  if rec.get("step") not in (None, "run.start", "run.end") and rec.get("verdict") != "PASS"]
        print("failed steps: " + (", ".join(failed) or "none recorded"), file=sys.stderr)
    sys.exit(int(report["verdict"] != "PASS"))


if __name__ == "__main__":
    main()
