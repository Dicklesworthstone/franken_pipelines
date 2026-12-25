"""Independent settlement and physical-pair oracle for two signed synthetic closes."""
from copy import deepcopy
from datetime import datetime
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

import bd_1017 as station
import cargo_parent
from bd142_books import ROOT, encode
import testlog_v1 as tl

FIXTURE = ROOT / "fixtures/tariff/compressor_recovery_1018.json"
PIN = "blake3:a871254e8fce4aa6b72b7006dfbd3a07ef48ccbf75fb9a29e60e8aeec87b0e73"
try:
    DATA = json.loads(FIXTURE.read_bytes())
except (OSError, ValueError) as error:
    raise ValueError("invalid compressor recovery fixture") from error
REF = DATA["reference"]
HOLD = {"contract_fixed": "contract_term", "tracker_with_true_up": "until_authorized_settlement",
        "fixed_retention": "until_next_rate_case", "cos_embedded": "until_reset", "pass_through": "none"}
FINANCE = dict(timing="30", interest="-20", factor="9/10", low="1", middle="9/10", high="4/5")
FAILURES = dict(unknown="fuel authority", missing_price="fuel price", wrong_quote="fuel price",
                wrong_price="fuel price", rights="GrantConditionsExceeded", short="fuel authority",
                beyond_contract="fuel authority",
                early="fuel authority", changed_payment="fuel interpretation", overpaid="fuel settlement",
                unapproved_interest="fuel interpretation", changed_reset="fuel interpretation")


def mapping(record):
    fields = ["fpline.compressor-recovery/1", record["class"],
              "approved_same_quality_purchase_offset_usd_cents_per_dth",
              record["quote"], record["price"], record["until"], record["reset"]]
    extra = ("fraction", "opening", "base_bill", "base_paid", "action_bill", "action_paid",
             "timing", "interest", "factor", "low", "middle", "high")
    return hashlib.sha256("\0".join(fields + [record[k] for k in extra if k in record]).encode()).hexdigest()


def frame(kind, version, payload):
    """FMT-FRAME-1 using the Castagnoli checksum of the payload."""
    checksum = 0xffffffff
    for byte in payload:
        checksum ^= byte
        for _ in range(8):
            checksum = (checksum >> 1) ^ (0x82f63b78 if checksum & 1 else 0)
    header = struct.pack("<4sHHI", b"FPLN", kind, version, len(payload))
    return header + payload + struct.pack("<I", checksum ^ 0xffffffff)


def frame_digest(ticket):
    """Encode the original (vintage zero) measurement with its evidence leaf."""
    def sized(data, n=4):
        return len(data).to_bytes(n, "little") + data

    if ticket["vintage"] != 0 or ticket["qty_scale"] != 0:
        raise ValueError("expected a single original whole-Dth meter")
    qty = int(ticket["qty_mantissa"]).to_bytes(16, "little", signed=True) + bytes(3)
    qty += sized(ticket["qty_unit"].encode(), 2) + sized(ticket["qty_basis"].encode(), 2) + b"\0"
    body = b"".join(sized(ticket[key].encode()) for key in ("claim_id", "point_id", "gas_day"))
    body += struct.pack("<IB", 0, 0) + sized(frame(1, 1, qty)) + b"\0"
    body += bytes.fromhex(station.meter_root(ticket)) + b"\0"
    return tl.blake3_hex(frame(0xA201, 2, body))


def physical(arms):
    raw = b"fpline.compressor-operating-pair/1\0"
    for arm in arms:
        rev, = arm["revisions"]
        root = rev["paper"]["station_windows"]
        east = root["windows"][1]
        receipts, delivered, fuel, inventory = rev["batch"][4:8]
        flows = [t["qty_mantissa"] for t in (receipts, delivered, fuel)]
        if (int(inventory["qty_mantissa"]) != int(east["closing"]) - int(east["opening"])
                or int(flows[0]) != sum(map(int, [*flows[1:], east["loss"], inventory["qty_mantissa"]]))
                or flows[1] != REF["delivered"] or flows[2] != east["purchased_gas"]):
            raise ValueError("unconserved input")
        for text in (arm["world"], east["station"], root["fleet"][0]["boundary"],
                     root["basis"], root["service"], root["quality"]):
            value = text.encode()
            raw += struct.pack("<Q", len(value)) + value
        raw += bytes.fromhex(root["composition"])
        for ticket in (receipts, delivered, fuel, inventory):
            raw += bytes.fromhex(frame_digest(ticket))
        for v in [*flows, east["loss"], east["opening"], east["closing"]]:
            raw += str(F(v)).encode() + b"\0"
    return tl.blake3_hex(raw)


def prepare(arm, fuel, price, quote):
    rev, = arm["revisions"]
    root, writes = rev["paper"]["station_windows"], rev["batch"]
    for row in root["windows"]:
        if row["day"] == REF["date"]:
            row["prices"].update(gas=price, quote=quote)
            row["source"] = station.h(arm["name"] + row["station"] + quote + fuel)
    root["windows"][1]["purchased_gas"] = fuel
    writes[4]["qty_mantissa"] = str(int(REF["delivered"]) + int(fuel))
    writes[6]["qty_mantissa"] = fuel
    readings = {r["claim_id"]: F(r["qty_mantissa"]) for r in writes}
    arm["revisions"] = [station.approval(arm["period"], root, writes, 0, *station.oracle(root, readings))]
    template = arm["decisions"]["fixed"]
    template["sources"][0].update(dth=fuel, cas=station.meter_root(writes[6]))
    for dest, link, share in zip(template["destinations"], template["links"], (2, 3), strict=True):
        dest.update(price=quote, clause="reviewed")
        dest["dth"] = link["dth"] = str(F(share * int(fuel), 5))
    arm["decisions"] = {"reviewed": template}


def packets():
    _, right, _ = station.decision_capture()
    left = right.pop("comparison")["baseline"]
    start, end = (int(right["decisions"]["fixed"]["scope"][k]) for k in ("start", "end"))
    expiry = int(datetime.fromisoformat(REF["until"]).timestamp())
    tracker = {"partial", "inverted", "financing", "zero_tracker", "adverse_tracker", "fractional",
               "changed_payment", "overpaid", "unapproved_interest"}
    for name in [*DATA["clauses"], "partial", "inverted", "financing", "unknown_reset", "uncertain",
                 "zero", "adverse", "zero_tracker", "adverse_tracker", "fractional", *FAILURES]:
        base, action = deepcopy(left), deepcopy(right)
        fuel = {"adverse": "110", "zero": "100"}.get(name.split("_")[0], REF["fuel"][1])
        price = "8001/20" if name == "fractional" else REF["price"]
        quote = station.h(REF["date"] + " approved replacement cents/Dth " + price)
        prepare(base, REF["fuel"][0], price, quote)
        prepare(action, fuel, price, quote)
        family = name if name in DATA["clauses"] else "tracker" if name in tracker else "fixed"
        approved = dict(DATA["clauses"][family], start=str(start), until=str(expiry),
                        quote=quote, price=price, reset="reprice_to_cost")
        if name in ("partial", "overpaid"):
            payment = "4" if name == "partial" else "11"
            approved.update(action_paid=payment)
            approved["clause"] += f" Pay {payment} Dth early on the intervention only, up to the credit available."
        elif name == "inverted":
            approved.update(action_bill="-5")
            approved["clause"] = "Open with 10 Dth credit. Recover 90 Dth on baseline and reverse 5 on action. Settle in full."
        elif name == "financing":
            approved.update(FINANCE)
            approved["clause"] += " Allow 30 cents now and debit 20 at settlement. Discount at 0.9 with 1, 0.9, 0.8 scenarios."
        elif name == "fractional":
            approved.update(base_bill="901/10", action_bill="901/10")
            approved["clause"] = "Open with 10 Dth credit. Recover 90.1 Dth on both bills. Settle in full."
        elif name == "short":
            approved["until"] = str(end - 1)
        elif name == "beyond_contract":
            approved["until"] = str(expiry + 1)
        elif name == "unknown_reset":
            approved["reset"] = "unspecified"
        approved["clause"] += f" Same-quality fuel may offset purchases at {price} cents per Dth."
        if approved["reset"] == "reprice_to_cost":
            approved["clause"] += " Reprice to actual cost after expiry."
        approved["mapping"] = mapping(approved)
        value = approved.copy()
        horizons = [expiry - 1, expiry, expiry + 1]
        if name in FAILURES:
            horizons = [end - 1 if name == "early" else expiry]
        if name == "wrong_quote":
            value["quote"] = station.h("unselected quote")
        elif name == "wrong_price":
            value["price"] = "401"
        elif name == "changed_payment":
            value["action_paid"] = "4"
        elif name == "unapproved_interest":
            value.update(FINANCE)
        elif name == "changed_reset":
            value["reset"] = "unspecified"
        packet = dict(case=name, baseline=base, action=action, approved=approved,
                      horizons=list(map(str, horizons)), uncertainty="2500" if name == "uncertain" else "0")
        if name != "missing_price":
            packet["valuation"] = value
        yield packet


def choose(net, spread, uncertainty):
    low, high = min(spread + [net]) - uncertainty, max(spread + [net]) + uncertainty
    return dict(low=str(low), high=str(high),
                preference="intervention" if low > 0 else "baseline" if high < 0 else "unresolved")


def share(unit, owner, shipper, unallocated=0):
    return dict(unit=unit, owner=str(owner), shipper=str(shipper), unattributed=str(unallocated))


def position(record, side, used, active):
    opening = F(record["opening"])
    recovered, paid = (F(record[side + k]) for k in ("_bill", "_paid"))
    due = opening + recovered - paid - used
    closed = due if active else F(0)
    posting = []
    cents = round(F(record["price"]) * closed)
    if cents:
        posting = ["854", "254"] if cents > 0 else ["182.3", "854"]
        posting.append(str(abs(cents)))
    result = dict(opening=opening, eligible=used, recovered=recovered, paid=paid, due=due, closing=closed,
                  collected=max(closed - due, 0), returned=max(due - closed, 0))
    return dict({k: str(v) for k, v in result.items()}, posting=posting)


def reading(arm):
    """Read pre-close inputs, including the prior day's unrounded purchase."""
    rev, = arm["revisions"]
    first, row = rev["paper"]["station_windows"]["windows"][:2]
    prior = F(first["purchased_gas"]) * F(first["prices"]["gas"])
    fuel = F(rev["batch"][6]["qty_mantissa"])
    charge = round(prior + fuel * F(row["prices"]["gas"])) - round(prior)
    return F(rev["batch"][4]["qty_mantissa"]), fuel, F(row["loss"]), int(row["maintenance_cents"]), charge


def expected_at(packet, pair, at):
    record = packet["approved"]
    rule = record["class"]
    active = int(at) < int(record["until"])
    price = F(record["price"])
    r0, f0, l0, m0, paid0 = reading(packet["baseline"])
    r1, f1, l1, m1, paid1 = reading(packet["action"])
    saved, cost = f0 - f1, m1 - m0
    gross, booked = saved * price, paid0 - paid1 - cost
    holds = rule in ("contract_fixed", "fixed_retention", "cos_embedded")
    unit = "USD cents"
    owner, shipper = (gross, F(0)) if holds else (F(0), gross)
    liability = timing = financing = F(0)
    scenarios = [F(0)] * 3
    ledger = {}
    if rule == "fixed_retention":
        unit = "Dth"
        fraction = F(record["fraction"])
        bill0, bill1 = r0 * fraction, r1 * fraction
        owner = (bill1 - f1 - l1) - (bill0 - f0 - l0)
        shipper = bill0 - bill1
    if rule == "tracker_with_true_up":
        unit = "Dth"
        owner, shipper = F(0), saved
        left = position(record, "base", f0, active)
        right = position(record, "action", f1, active)

        def collected(p):
            return F(p["recovered"]) + F(p["collected"]) - F(p["paid"]) - F(p["returned"])

        due = F(right["closing"]) - F(left["closing"])
        ledger = dict(baseline=left, action=right, net_bill_delta=str(collected(right) - collected(left)),
                      due_delta=str(due))
        liability = due * price
        if "interest" in record:
            now, late = F(record["timing"]), F(record["interest"])
            timing = now if active else now + late
            financing = now + late * F(record["factor"]) if active else timing
            scenarios = [now + late * F(record[k]) if active else timing for k in ("low", "middle", "high")]
    scale = price if unit == "Dth" else 1
    kept, returned = owner * scale, shipper * scale
    net = kept - cost + financing
    cash = kept - cost + liability + timing
    uncertainty = F(packet["uncertainty"])
    decision = choose(net, [kept - cost + f for f in scenarios], uncertainty)
    if active:
        future, repeat = share("USD cents", kept, returned), decision
    else:
        unspecified = record["reset"] == "unspecified"
        future = share("USD cents", 0, 0 if unspecified else gross, gross if unspecified else 0)
        repeat = choose(-cost, [gross - cost] if unspecified else [], uncertainty)
        if unspecified:
            repeat["preference"] = "unresolved"
    return {"physical": pair, "class": rule, "version": "v1", "holding": HOLD[rule],
            "start": record["start"], "until": record["until"], "at": at, "active": active,
            "owner_holds": active and holds, "receipts": [str(r0), str(r1)], "fuel": [str(f0), str(f1)],
            "saved": str(saved), "principal": share(unit, owner, shipper),
            "owner_principal": str(kept), "shipper": str(returned), "cost": str(cost), "cash": str(cash),
            "outstanding": str(liability), "financing_cash": str(timing), "financing_value": str(financing),
            "sensitivity": list(map(str, scenarios)), "net": str(net), "booked": str(booked),
            "invoice_carry": str(gross - cost - booked), "tracker": ledger, "decision": decision,
            "next": future, "repeat": repeat, "residual_cents": "0", "cash_residual_cents": "0"}


def expected_for(packet):
    name = packet["case"]
    if name in FAILURES:
        return dict(refused=FAILURES[name])
    pair = physical([packet["baseline"], packet["action"]])
    rows = [expected_at(packet, pair, t) for t in packet["horizons"]]
    if name in DATA["hand_checks"]:
        row = rows[0]
        if (row["receipts"] != REF["receipts"] or row["fuel"] != REF["fuel"] or row["cost"] != REF["cost"]
                or dict(net=row["net"], shipper=row["shipper"], cash=row["cash"],
                        preference=row["decision"]["preference"]) != DATA["hand_checks"][name]):
            raise ValueError("independent hand calculation disagrees with settlement oracle")
    if name == "tracker":
        credit = rows[0]["tracker"]
        if (credit["baseline"]["closing"] != "0" or credit["action"]["closing"] != "10"
                or rows[1]["tracker"]["action"]["returned"] != "10" or rows[1]["cash"] != "-1500"):
            raise ValueError("incorrect opening credit or settlement sign")
    if name == "retention" and rows[0]["principal"] != share("Dth", "100/11", "10/11"):
        raise ValueError("receipt-based bill residual")
    return rows


def check_sources(packet, result, pins):
    """Rebuild the retained cut, physical frames and both revisions from input."""
    record = packet["approved"]
    body = result["authority"]
    digest = tl.blake3_hex(encode(body))
    source = hashlib.sha256(record["clause"].encode()).hexdigest()
    fields = {"schema": "fpline.capture-attribution/1", "term": "fuel", "world": station.WORLD,
              "anchor": "anc_0000000000000001", "class": record["class"], "legal_sequence": 1,
              "version": "v1", "from_unix_secs": int(record["start"]), "until_unix_secs": int(record["until"]),
              "legal_status": "final_without_review", "source_sha256": source, "span_sha256": source,
              "interpretation_sha256": mapping(record)}
    if any(body.get(k) != v for k, v in fields.items()):
        return False
    pins["authority"] = "blake3:" + digest
    for side in ("baseline", "action"):
        arm = deepcopy(packet[side])
        proof = result[side]
        if proof["decision_pins"]["clause_reviewed"] != digest or len(proof["pins"]) != 4:
            return False
        for dest in arm["decisions"]["reviewed"]["destinations"]:
            dest["clause"] = digest
        if not station.decision_pins(arm, proof, pins, side + "_"):
            return False
        writes = arm["revisions"][0]["batch"]
        for i, (cut, roots) in enumerate(zip(proof["pins"], station.meter_roots(arm), strict=True)):
            for key in ("source", "signed_month", "station_detail"):
                pins[f"{side}_{key}_{i}"] = "blake3:" + cut[key]
            for j, axis in enumerate(station.AXES):
                meter = cut["meters"][axis]
                if meter["cas"] != roots[axis] or meter["frame"] != frame_digest(writes[4*i+j]):
                    return False
                pins[f"{side}_{axis}_{i}"] = "blake3:" + meter["frame"]
    return True


def inspect_result(packet, result, pins, fallback):
    rows = result.get("observed", fallback)
    if not isinstance(rows, list):
        return rows
    if not check_sources(packet, result, pins):
        return dict(mismatch="station or legal evidence")
    for row in rows:
        # Reconcile the two principals against signed postings. Then check
        # the amount actually available after the liability and financing.
        q = lambda key: F(row[key])
        row["residual_cents"] = str(q("booked") + q("invoice_carry") + q("financing_value")
                                    - q("net") - q("shipper"))
        row["cash_residual_cents"] = str(q("cash") - q("outstanding") - q("financing_cash")
                                         + q("financing_value") - q("net"))
    return rows


def comparison(name, rc, expected, actual, denied):
    """A correct refusal passes the comparison. Only failures carry reasons."""
    wanted = dict(code="FPLINE-REF-344", title="GrantConditionsExceeded") if name == "rights" else None
    refused = isinstance(actual, dict) and "refused" in actual
    ok = rc == 0 and expected == actual and denied == wanted
    return dict(verdict="PASS" if ok else "FAIL", reason=None if ok else "dated compressor recovery " + name,
                decision="refused" if refused else "accepted" if ok else "none", refusal=denied)


def differences(expected, actual):
    """The fields of a failed step that differ, for a caller that cannot see the log."""
    if expected == actual:
        return "the answer is right, the refusal code or the exit is not"
    if not (isinstance(expected, list) and isinstance(actual, list) and len(expected) == len(actual)):
        return f"wanted {json.dumps(expected)[:300]}, got {json.dumps(actual)[:300]}"
    found = [f"[{i}].{key}: wanted {json.dumps(a.get(key))[:120]}, got {json.dumps(b.get(key))[:120]}"
             for i, (a, b) in enumerate(zip(expected, actual)) for key in sorted({*a, *b}) if a.get(key) != b.get(key)]
    return "; ".join(found[:8]) + (f"; and {len(found) - 8} more" if len(found) > 8 else "")


def main():
    probe, digest = station.reader()
    daemon = os.environ.get("FPLINED_BIN")
    if probe == "/usr/bin/false":
        daemon = probe
    else:
        # Cargo puts a test in <profile>/deps or, with a build folder per unit, under <profile>/build;
        # either way the daemon it built for the same run is <profile>/fplined.
        profile = cargo_parent.profile_dir(probe)
        wanted = profile / "fplined" if profile else None
        if not daemon or wanted is None or Path(daemon).resolve() != wanted:
            raise ValueError(f"missing matching Cargo daemon: {daemon!r} is not {str(wanted)!r} beside {probe!r}")
    for path, pin in [(FIXTURE, PIN), (station.GAS, station.GAS_PIN), (station.FIXTURE, station.PIN)]:
        if tl.blake3_file(str(path)) != pin:
            raise ValueError("changed synthetic inputs")
    pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                script=tl.blake3_file(str(ROOT / "tests/e2e/bd_1018.sh")), driver=tl.blake3_file(__file__),
                fixtures=PIN, gas=station.GAS_PIN, tax=station.PIN, daemon=tl.blake3_file(daemon),
                station=tl.blake3_file(station.__file__),
                cargo_parent=tl.blake3_file(station.cargo_parent.__file__))
    pins["bin:service"] = digest
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-1018", str(ROOT), __file__, "integration", pins, label,
                           replay_argv=["bash", "tests/e2e/bd_1018.sh"])
    command = [probe, "--ignored", "--exact", "bd_1018::recovery_reader", "--nocapture", "--test-threads=1"]
    reference_pair = None
    for packet in packets():
        name = packet["case"]
        expected = expected_for(packet)
        if name in DATA["hand_checks"]:
            pair = expected[0]["physical"]
            reference_pair = reference_pair or pair
            if reference_pair != pair:
                raise ValueError("the same physical pair must serve all five rules")
        raw = encode(packet)
        inputs = dict(pins, packet=tl.blake3_bytes(raw), approved=tl.blake3_bytes(encode(packet["approved"])))
        for side in ("baseline", "action"):
            inputs[side + "_approved_paper"] = "blake3:" + packet[side]["revisions"][0]["digest"]
            inputs[side + "_meter_plan"] = "blake3:" + packet[side]["plan_digest"]
        start = time.monotonic_ns()
        try:
            run = subprocess.run(command, input=raw, capture_output=True, timeout=120, check=False)
        except subprocess.TimeoutExpired as late:
            raise ValueError(f"{name}: no answer from the reader in {late.timeout} s") from late
        elapsed = (time.monotonic_ns() - start) / 1e6
        marker = b"BD1018_JSON:"
        lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
        rc = run.returncode
        result = {}
        try:
            if rc == 0 and len(lines) == 1:
                reply = json.loads(lines[0])
                if not isinstance(reply, dict):
                    raise ValueError("expected a reader result")
                result = reply
            actual = inspect_result(packet, result, inputs, dict(exit=rc, replies=len(lines)))
        except (KeyError, ValueError, TypeError, IndexError, ArithmeticError) as error:
            actual = dict(malformed=type(error).__name__)
        execution = dict(bin="service", bin_digest=digest, argv=command, env={}, exit=rc if rc >= 0 else None,
                         signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                         envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
        outcome = comparison(name, rc, expected, actual, result.get("refusal"))
        if outcome["verdict"] != "PASS":
            # The Rust caller prints stderr. The log itself stays on the worker.
            said = run.stderr.decode(errors="replace").strip()[-400:]
            print(f"{name} failed after {elapsed / 1000:.1f} s with exit {rc}: {differences(expected, actual)}"
                  + (f"\n  reader: {said}" if said else ""), file=sys.stderr)
        log.emit(step=name, inputs=inputs, seed=dict(kind="lab", value="0"),
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-1018"),
                 observed=tl.capture_typed_value(actual), cmp_op="eq", fault=None,
                 exec_rec=execution, elapsed_ms=elapsed, **outcome)
    out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd1018-", dir=os.environ.get("BIG_SCRATCH"))) / "recovery.ndjson")
    report = log.finish_and_write(out)
    print(json.dumps({k: str(v) for k, v in report.items()}))
    sys.exit(int(report["verdict"] != "PASS"))


if __name__ == "__main__":
    main()
