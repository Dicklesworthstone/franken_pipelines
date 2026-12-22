"""Reconcile the independent cash reference to the locked BD-351 answers."""
from copy import deepcopy
from fractions import Fraction as F
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import bd351_full_cash as ref
import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / "fixtures/gym/dated_event/v1"
SPEC = BASE / "registration.json"
ANSWERS = BASE / "answers.json"
CARD_PIN = "blake3:2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be"
ANSWER_PIN = "blake3:e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b"
GATE = "GATE-GYM-TV-01"
BINARY = "fpline-coupon-test"
PAIR = ("ordinary", "strained")


def read_frozen(path, pin):
    raw = path.read_bytes()
    ref.require(tl.blake3_bytes(raw) == pin, "registration_pin")
    try:
        return json.loads(raw)
    except ValueError as error:
        raise ValueError("unreadable BD-351 fixture") from error


def digest(value):
    return tl.blake3_bytes(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def pv(values, rate, start=1):
    return sum((F(n) / (1 + F(rate))**year for year, n in enumerate(values, start)), F(0))


def cash_answer(answers, rule, policy, rate):
    """Independent sums of the frozen annual payments, with no policy or reset evaluator."""
    common = answers["common"]
    changed = answers["upgrade"][rule][policy]
    base = sum(pv(common[name], rate) for name in PAIR) / 2
    new = sum(pv(changed[name], rate) for name in PAIR) / 2
    changes = [[a-b for a, b in zip(changed[name], common[name], strict=True)] for name in PAIR]
    means = [F(a+b, 2) for a, b in zip(*changes, strict=True)]
    tail = pv(means[3:], rate, 4)
    support = sorted(pv(v, rate) for v in changes)
    share = abs(tail) / max(1, abs(new-base))
    if rate == "7/100" and str(new-base) != answers["paired_at_seven_percent"][rule][policy]:
        raise ValueError("hand-checked provisional contrast")
    return dict(arms=dict(retain=str(base), upgrade=str(new)), through_t=str(pv(means[:1], rate)),
                continuation=str(pv(means[1:3], rate, 2)), residual=str(tail), delta=str(new-base),
                support=list(map(str, support)), sign=1 if rule == "fixed_delivery" else -1,
                tail_bound="0", share=str(share), lengthen_next=share > F(1, 10),
                open_credit=dict(upgrade="40" if rule == "full_true_up" else "0", retain="0"))


def paired_cases(card, answers):
    cal, ev = card["calendar"], card["event"]
    signs, witness = {}, {}
    for policy in ev["successors"]:
        key = policy["id"]
        signs[key] = []
        for cut in ev["cuts"]:
            rule = cut["rule"]
            signs[key].append([])
            # The pin changes by cut. Physical inputs and shock identifiers must not.
            for shock in ev["paired_law"]:
                for arm in ("upgrade", "retain"):
                    expected = answers["upgrade"][rule][key] if arm == "upgrade" else answers["common"]
                    parts, _ = ref.cash_path(card, cut, policy, shock, arm)
                    ref.require([v for leg in parts for v in leg] == expected[shock["shock"]], "disjoint_cash")
            for i, rate in enumerate(cal["rates"]):
                name = f"paired.{rule}.{key}.rate{i+1}"
                actual = ref.paired(card, cut, policy, rate)
                opposite = ref.paired(card, cut, policy, rate, ("retain", "upgrade"))
                ref.require(all(F(actual[k]) == -F(opposite[k]) for k in
                                ("delta", "through_t", "continuation", "residual"))
                            and [-F(x) for x in reversed(opposite["support"])] == list(map(F, actual["support"]))
                            and actual["sign"] == -opposite["sign"], "paired_position")
                signs[key][-1].append(actual["sign"])
                witness[name] = actual["delta"]
                yield name, cash_answer(answers, rule, key, rate), actual
    ref.stable(signs, [s["id"] for s in ev["successors"]])
    yield "policy.stability", {p: [[1]*3, [-1]*3] for p in ("scheduled", "least_cost")}, signs
    # A separately compiled consumer discounts only the locked annual vectors.
    yield "exec.cash_vectors", witness, None


def contract_cases(card, answers):
    contract = card["delayed_contract"]
    golden = answers["delayed_contract"]
    x, y = (ref.renewal(contract, k) for k in ("X", "Y"))
    for i, rate in enumerate(card["calendar"]["rates"]):
        a, b = ref.present(x, rate), ref.present(y, rate)
        at_u = ref.present(x[:3], rate) - ref.present(y[:3], rate)
        binding = ref.present(x[:3], rate) - ref.present(y[:10], rate)
        total = a-b
        # Independent Bellman sum over the remaining number of vacant years.
        # The forward probability stream above never calls this recurrence.
        discount = 1 / (1 + F(rate))
        free = [F(0)]
        for n in range(1, 101):
            lease = pv([29200000] * min(5, n), rate)
            if n > 5:
                lease += free[n-5] * discount**5
            free.append((19*lease + free[-1]*discount)/20)
        first = pv([29200000]*3, rate) + discount**3 * free[97]
        second = pv([24820000]*10, rate) + discount**10 * free[90]
        upfront = pv([4380000]*3, rate)
        value = first - second
        want = dict(arms=golden["full_cash_blake3"][rate], total=str(value),
                    residual=str(value-upfront), share=str(abs(value-upfront)/abs(value)), bound="0")
        got = dict(arms=tl.blake3_hex(f"{a}\n{b}\n".encode()), total=str(total),
                   residual=str(total-at_u), share=str(abs(total-at_u)/abs(total)), bound="0")
        yield f"renewal.rate{i+1}", want, got
        if rate == "7/100":
            out = dict(truncated=round(at_u/10000), binding_only=round(binding/10000), symmetric=round(total/10000))
            yield "renewal.k5", golden["hundredths_of_million_at_seven_percent"], out


def tail_cases(card, answers):
    cal = card["calendar"]
    yield "conditional.am29", answers["conditional"], ref.conditional(card["conditional"])
    for name, make in (("build", ref.build), ("latent", ref.latent), ("anomalies", ref.tasks)):
        expected = answers[name]
        streams = {arm: make(card[name], arm) for arm in expected}
        exact = {arm: [str(n) for leg in parts for n in leg] for arm, parts in streams.items()}
        yield f"{name}.cash", {arm: list(map(str, v)) for arm, v in expected.items()}, exact
        first, *others = expected
        for i, rate in enumerate(cal["rates"]):
            for other in others:
                u = 7 if name == "anomalies" else 3
                v, w = pv(expected[first], rate), pv(expected[other], rate)
                tail = pv(expected[first][u:], rate, u+1) - pv(expected[other][u:], rate, u+1)
                desired = dict(first=str(v), other=str(w), residual=str(tail), paired=str(v-w),
                               share=str(abs(tail) / max(1, abs(v-w))), tail_bound="0", better=True)
                a, b = (ref.valued(streams[arm], rate) for arm in (first, other))
                change, residual = sum(a)-sum(b), a[2]-b[2]
                observed = dict(first=str(sum(a)), other=str(sum(b)), residual=str(residual), paired=str(change),
                                share=str(abs(residual)/max(1, abs(change))), tail_bound="0", better=change > 0)
                if name == "anomalies":
                    desired["immediate_loss"] = True
                    observed["immediate_loss"] = a[0] < b[0]
                yield f"{name}.{other}.rate{i+1}", desired, observed
    for case in card["resets"]["cases"]:
        name = case["name"]
        expected = answers["resets"][name]
        realized = {arm: ref.reset(card["resets"], case, arm) for arm in ("offer", "stay")}
        yield "reset."+name, expected, {arm: pair[0] for arm, pair in realized.items()}
        for i, rate in enumerate(cal["rates"]):
            def totals(offer, stay, action, evaluate):
                v, w = evaluate(offer, rate), evaluate(stay, rate)
                tail = v-w-evaluate(offer[:3], rate)+evaluate(stay[:3], rate)
                return dict(offer=str(v), stay=str(w), delta=str(v-w), bound="0", residual=str(tail),
                            share=str(abs(tail)/max(1, abs(v-w))), response=action or "none")
            want = totals(expected["offer"], expected["stay"], 2 if name == "trigger" else None, pv)
            got = totals(realized["offer"][0], realized["stay"][0], realized["offer"][1], ref.present)
            yield f"reset.{name}.rate{i+1}", want, got


def clocks(card, answers):
    c = card["clocks"]
    dates = ref.clock_dates(c)
    yield "clocks.dates", answers["clock_dates"], dates
    for name, record in c["traces"].items():
        final = ref.discovery(c, record, 730)
        yield "clocks."+name, answers["determinations"][name], final
        # Restoring from a prefix must never backdate a determination or a
        # previously binding duty. Vary the unobservable loss on every day.
        for elapsed in range(240):
            prefix = {k: v for k, v in record.items() if v <= elapsed or k == "expected"}
            first = ref.discovery(c, record, elapsed)
            second = ref.discovery(c, dict(prefix, hidden_loss=1), elapsed)
            ref.require(first == second and ref.clock_dates(c) == dates, "duty_continuity")
            if first[1] != "indeterminate":
                ref.require(first == final, "recorded_evidence")
            if "determination" not in prefix:
                ref.require(first[1:] == ["indeterminate", "not_started"], "recorded_evidence")
        try:
            ref.coverage(card, dates, final)
            disposition = "covered"
        except ref.Withhold as e:
            disposition = e.control
        expected = ("continuing_feasibility" if answers["determinations"][name][1] == "indeterminate"
                    else "covered")
        yield "clocks.coverage." + name, expected, disposition


def plant(name, card):
    altered = deepcopy(card)
    c, event = altered["clocks"], altered["event"]
    dates = ref.clock_dates(c)
    actual = ref.discovery(c, c["traces"]["adequate"], 730)
    if name == "post_hoc":
        event["effective"] = "2027-02-02"
        ref.require(altered == read_frozen(SPEC, CARD_PIN), "registration_pin")
    elif name == "unequal_start":
        start = dict(event["position"], opening_shipper_credit_dth=0)
        ref.position(event, "upgrade", start)
    elif name == "second_successor":
        # Even if one successor reverses, a second with an expensive part
        # on both paths can prefer retention on both sides.
        event["successors"][1]["quote"] = 100
        for path in event["paired_law"]:
            path["spot_quote"] = 100
        signs = {s["id"]: [[ref.paired(altered, cut, s, rate)["sign"] for rate in altered["calendar"]["rates"]]
                            for cut in event["cuts"]] for s in event["successors"]}
        ref.stable(signs, ("scheduled", "least_cost"))
    elif name == "duplicate_residual":
        ref.partition([ref.Cash("principal", 2, -40), ref.Cash("principal", 4, -40)], 1, 3, 4)
    elif name == "automatic_discovery":
        ref.discovery(c, dict(c["traces"]["absent"], determination=180), 181)
    elif name == "lost_obligation":
        dates.pop("reassessment_due")
        ref.coverage(altered, dates, actual)
    elif name == "short_horizon":
        altered["calendar"]["K"] = 1
        ref.coverage(altered, dates, actual)
    elif name == "missing_law":
        ref.coverage(altered, dates, actual, qualified=False)
    elif name == "material_tail":
        altered["comparison"]["tail_bound"] = "1"
        ref.coverage(altered, dates, actual)
    elif name == "closed_at_u":
        # Keep the original claim and its due date. Move its cash one
        # anniversary into the residual as if it were unbooked at U.
        cal, due = altered["calendar"], c["refund"]
        posting = ref.Cash(due["id"], cal["T"] + cal["K"] + 1, -(due["principal"] + due["interest"]))
        ref.reconcile_refund(due, cal, [posting])
    elif name == "rate_switch":
        stress = card["comparison"]["rate_stress"]
        values = [ref.present([-stress["paid_year_1"], stress["received_year_2"]], r)
                  for r in card["calendar"]["rates"]]
        signs = [ref.orientation(x, x) for x in values]
        ref.stable({"scheduled": [signs, [-1]*3], "least_cost": [[1]*3, [-1]*3]},
                   ("scheduled", "least_cost"))
    elif name == "infeasible":
        ref.coverage(altered, dates, actual, feasible=False)
    else:
        raise ValueError("unregistered trial")


def trials(card, answers):
    for name, control in answers["trials"].items():
        try:
            plant(name, card)
        except ref.Withhold as e:
            found = e.control
        else:
            found = "missed"
        yield "fault." + name, control, found


def registration(answers, smoke):
    if smoke:
        return {}, {}
    try:
        manifest = json.loads(os.environ["FPLINE_BD351_TRIALS"])
        root = "blake3:" + os.environ["FPLINE_BD351_CAS"]
        classes, pin = manifest["classes"], manifest["library_digest"]
        if (manifest["schema"] != "fpline.fault_library_v10/1" or manifest["library_name"] != "bd351-dated-event-v1"
                or not tl.BLAKE3_RE.fullmatch(pin) or not tl.BLAKE3_RE.fullmatch(root)
                or set(classes) != set(answers["trials"])):
            raise ValueError("wrong library or trial population")
        for key, expected in answers["trials"].items():
            entry = classes[key]
            if (entry["kind"] != "deterministic" or entry["trials"] != 1
                    or entry["owner_bead"] != "BD-351" or entry["controls"] != [expected]):
                raise ValueError("wrong trial control")
            tl.validate_fault_against_library(dict(library=pin, trial=0, control=expected,
                                                   **{"class": key}), manifest, pin, 0)
    except (KeyError, TypeError, ValueError) as e:
        raise ValueError("missing or invalid BD-351 registration") from e
    return manifest, dict(mutation_library=pin, mutation_cas=root)


def reader():
    if os.environ.get("XTASK_BIN") == "/usr/bin/false" and "FPLINE_BD351_PROBE" not in os.environ:
        return "/usr/bin/false", True
    path = cargo_parent.executable()
    if (path != Path(os.environ["FPLINE_BD351_PROBE"]) or not cargo_parent.profile_dir(path)
            or not path.name.startswith("e2e_bd_351-")):
        raise ValueError("expected the matching Cargo reader")
    return str(path), False


def cross_check(probe, pin):
    args = [probe, "--ignored", "--exact", "discount_vectors", "--nocapture", "--test-threads=1"]
    run = subprocess.run(args, capture_output=True, timeout=120, check=False)
    rc = run.returncode
    marker = b"BD351_JSON:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    result = dict(exit=rc, replies=len(lines))
    if rc == 0 and len(lines) == 1:
        try:
            result = json.loads(lines[0])
        except ValueError:
            result = dict(malformed=True)
    execution = dict(bin=BINARY, bin_digest=pin, argv=args, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    return result, execution


def main():
    probe, smoke = reader()
    card, answers = read_frozen(SPEC, CARD_PIN), read_frozen(ANSWERS, ANSWER_PIN)
    ref.require(answers["registration"] == CARD_PIN and card["gate"] == GATE, "registration_pin")
    library, registration_pins = registration(answers, smoke)
    pin = tl.blake3_file(probe)
    pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                fixtures=CARD_PIN, answers=ANSWER_PIN, cash_oracle=tl.blake3_file(ref.__file__),
                script=tl.blake3_file(str(Path(__file__).with_suffix(".sh"))), driver=tl.blake3_file(__file__),
                cargo_parent=tl.blake3_file(cargo_parent.__file__), **registration_pins)
    pins["bin:" + BINARY] = pin
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter("BD-351", str(ROOT), __file__, "integration", pins, label,
                              replay_argv=["bash", "tests/e2e/bd351_dated_event_oracle.sh"])
    sections = [paired_cases, contract_cases, tail_cases, clocks]
    if not smoke:
        sections.append(trials)
    for section in sections:
        start = time.monotonic_ns()
        for name, expected, observed in section(card, answers):
            execution = fault = None
            if name == "exec.cash_vectors":
                observed, execution = cross_check(probe, pin)
            elapsed = (time.monotonic_ns() - start) / 1e6
            ok = expected == observed
            decision = "accepted" if ok else "none"
            if name.startswith("fault."):
                fault = {"class": name.split(".", 1)[1], "library": library["library_digest"],
                         "trial": 0, "control": observed if ok else "missed"}
                decision = "caught" if ok else "missed"
            writer.emit(step=name, gate=GATE, stage=None, inputs=dict(pins, comparison=digest(expected)),
                        seed=dict(kind="none", value=None),
                        expected=dict(tl.capture_typed_value(expected), src="spec:BD-351"),
                        observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                        decision=decision, reason=None if ok else "independent synthetic reference " + name, refusal=None,
                        fault=fault, exec_rec=execution, elapsed_ms=elapsed)
            start = time.monotonic_ns()
    output = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd351-", dir=os.environ.get("BIG_SCRATCH"))) / "oracle.ndjson")
    report = writer.finish_and_write(output)
    if not smoke:
        validated = tl.validate_log_bytes(
            Path(output).read_bytes(), expected_bead="BD-351", expected_bin_digests={BINARY: pin},
            log_path=output, fault_library=library, require_exec_steps=frozenset({"exec.cash_vectors"}),
            require_fault_steps=frozenset("fault." + name for name in answers["trials"]))
        if validated != (report["log_digest"], report["trace_digest"]):
            raise ValueError("different digests on registered replay")
    print(json.dumps({key: str(value) for key, value in report.items()}))
    sys.exit(int(report["verdict"] != "PASS"))


if __name__ == "__main__":
    main()
