"""BD-477. Compare a scorer-process replay with the independent BD-351 law.

Only the prescribed synthetic population is permitted. The full record stays
with the host. Log the independent and candidate digests of each private path.
"""
from datetime import date, timedelta
from fractions import Fraction as F
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

import bd351_full_cash as ref
import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-477"
BIN = "e2e_bd_477"
GATE = "GATE-GYM-TV-01"
VERSION = "fpline.d24.fuel-expiry/1"
LAW = "2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be"
ANSWERS = "e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b"
ORACLE = "d302b4937e89335747f822f704003f793f58561868487480be5a2657aa7d6634"
FILES = {
    "fixtures": "fixtures/gym/dated_event/v1/registration.json",
    "answers": "fixtures/gym/dated_event/v1/answers.json",
    "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml",
    "stack_lock": "franken-stack.lock",
    "script": "tests/e2e/bd477_replay.sh",
    "driver": "tests/e2e/bd477_replay.py",
    "oracle": "tests/e2e/bd351_full_cash.py",
    "cargo_parent": "tests/e2e/cargo_parent.py",
    "testlog": "tests/e2e/testlog_v1.py",
    "host": "crates/fpline-service/tests/e2e_bd_477.rs",
    "probe": "crates/fpline-service/tests/continuation/probe.rs",
    "controls": "crates/fpline-service/tests/continuation/controls.rs",
    "kernel": "crates/fpline-gym-scored/src/lib.rs",
    "valuation_mod": "crates/fpline-gym-scored/src/continuation/mod.rs",
    "valuation_cash": "crates/fpline-gym-scored/src/continuation/cash.rs",
    "valuation_clocks": "crates/fpline-gym-scored/src/continuation/clocks.rs",
    "valuation_decision": "crates/fpline-gym-scored/src/continuation/decision.rs",
    "valuation_fixtures": "crates/fpline-gym-scored/src/continuation/fixtures.rs",
    "valuation_market": "crates/fpline-gym-scored/src/continuation/market.rs",
    "valuation_receipt": "crates/fpline-gym-scored/src/continuation/receipt.rs",
}
DAYS = (0, 39, 40, 179, 180, 181, 205, 209, 210, 730)
ARMS = ("upgrade", "retain")
EXTRA = dict(shared_terminal="attained_state", hindsight="successor_stability",
             state_substitution="replay_mismatch", same_sign_cash="replay_mismatch",
             changed_bound="registration_pin")


def require(ok, context):
    if not ok:
        raise ValueError(f"V-18 {context}")


def decode(data):
    def distinct(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "duplicate object key")
        return result
    try:
        return json.loads(data, object_pairs_hook=distinct)
    except (json.JSONDecodeError, UnicodeError) as exc:
        raise ValueError("V-02 malformed JSON") from exc


def digest(obj):
    wire = json.dumps(obj, separators=(",", ":"), sort_keys=True, ensure_ascii=False, allow_nan=False)
    return tl.blake3_bytes(wire.encode())


def frozen():
    law = (ROOT / FILES["fixtures"]).read_bytes()
    answers = (ROOT / FILES["answers"]).read_bytes()
    require(compare_digest(tl.blake3_hex(law), LAW) and compare_digest(tl.blake3_hex(answers), ANSWERS),
            "altered independent witness")
    require(Path(ref.__file__).resolve() == ROOT/FILES["oracle"]
            and compare_digest(tl.blake3_file(str(ROOT/FILES["oracle"])), "blake3:"+ORACLE),
            "changed independent calculator")
    card, gold = decode(law), decode(answers)
    require(compare_digest(gold["registration"], "blake3:"+LAW) and card["gate"] == GATE, "different registration")
    return card, gold


def rule_version(card):
    return digest(dict(authority=LAW, clocks=card["clocks"], version=VERSION))


def clock(card, name, when):
    c = card["clocks"]
    record = c["traces"][name]
    elapsed = (when - date.fromisoformat(c["assessment"])).days
    known = {k: record.get(k) for k in ("analysis", "inspection", "determination", "demonstration",
                                        "notice", "expected")}
    for k in set(known) - {"expected"}:
        if known[k] is not None and known[k] > elapsed:
            known[k] = None
    if known["notice"] is None:
        known["expected"] = None
        notice = "none"
    elif known["notice"] <= c["window_days"] < known["expected"]:
        notice = "timely"
    else:
        notice = "late_or_incomplete"
    dates = ref.clock_dates(c)
    if dates["inspection_done"] > str(when):
        dates["inspection_done"] = None
    return dict(as_of=str(when), dates=dates, determination=ref.discovery(c, record, elapsed),
                evidence=known, notice=notice)


def entry(key, year, owner, source, shipper=0, t=1, u=3):
    payment = dict(key=key, year=year, owner=str(owner), shipper=str(shipper), source=source)
    leg = "through_t" if year <= t else "continuation" if year <= u else "residual"
    return dict(payment=payment, receipt=digest(payment), partition=leg)


def ordered(rows):
    return sorted(rows, key=lambda r: r["payment"]["key"])


def opening(card, cut, arm):
    event, start = card["event"], card["event"]["position"]
    order = event[arm]
    ref.position(event, arm, start)
    price = F(start["price"])
    source = digest(dict(cut=cut, order=order, input=start))
    t = card["calendar"]["T"]
    booked = [entry("base-1", t, start["common_cash"][0], source),
              entry("saved_purchases", t, price * (event["retain"]["fuel"] - order["fuel"]), source),
              entry("incremental_expense", t, -order["operating"], source)]
    credit = start["opening_shipper_credit_dth"] + event["provisional_recovery_dth"] - order["fuel"]
    at = ref.months(date.fromisoformat(card["calendar"]["origin"]), 12*t)
    state = dict(anchor=cut["id"], selection=cut["selection"], event=event["id"], as_of=cut["as_of"],
                 rule=cut["rule"], rule_digest=rule_version(card), action=arm, position=digest(start),
                 receipts_dth=order["receipts"], fuel_dth=order["fuel"], inventory_dth=start["closing_dth"],
                 installed=arm == "upgrade", committed=str(order["commitment"]),
                 shipper_credit=str(credit * price if cut["rule"] == "full_true_up" else 0),
                 clocks=clock(card, "adequate", at), booked=ordered(booked), duties=start["start_obligations"])
    return dict(t=digest(state), state=state)


def reference_path(card, gold, cut, policy, shock, arm):
    event, cal = card["event"], card["calendar"]
    ref_cash, credit = ref.cash_path(card, cut, policy, shock, arm)
    name = shock["shock"]
    golden = (gold["common"][name] if arm == "retain"
              else gold["upgrade"][cut["rule"]][policy["id"]][name])
    require([a for leg in ref_cash for a in leg] == golden, "full-cash oracle differs from known answer")
    base = opening(card, cut, arm)
    t, state = base["t"], base["state"]
    require(F(state["shipper_credit"]) == credit, "initial shipper credit")
    policy_id = digest(dict(policy=policy, rule=rule_version(card), information=event["information"],
                            law=event["paired_law"]))
    draw = digest(dict(registration=LAW, component=event["id"], event=name))
    quote = digest(dict(attained=t, policy=policy_id, spot=str(shock["spot_quote"])))
    rows = state["booked"][:]
    for y, payment in enumerate(event["position"]["common_cash"], 1):
        if y > cal["T"]:
            rows.append(entry(f"base-{y}", y, payment, t))
    if cut["rule"] == "full_true_up":
        for key, part in [("principal", credit), ("interest", credit*F(event["interest_rate"]))]:
            rows.append(entry("tracker." + key, event["settlement_year"], -part, t, part))
    if state["installed"]:
        invoice = ref.maintenance(policy, shock["spot_quote"])
        rows += [entry("committed", event["commitment_year"], -F(state["committed"]), t),
                 entry("maintenance", event["commitment_year"], -invoice, quote)]
    refund = card["clocks"]["refund"]
    year = date.fromisoformat(refund["due"]).year - date.fromisoformat(cal["origin"]).year
    for key in ("principal", "interest"):
        rows.append(entry(refund["id"]+"."+key, year, -refund[key], t, refund[key]))
    clocks = clock(card, "adequate", ref.months(date.fromisoformat(cal["origin"]), 12*(cal["T"]+cal["K"])))
    ref.coverage(card, clocks["dates"], clocks["determination"])
    closed = dict(t=t, policy=policy_id, rule=rule_version(card), installed=state["installed"],
                  inventory_dth=state["inventory_dth"], clocks=clocks, booked=ordered(rows), quote=quote,
                  shipper_credit="0", committed="0", inspection_done=clocks["dates"]["inspection_done"],
                  response_completed=clocks["determination"][2], vintage_closed=clocks["dates"]["vintage_final"],
                  reassessment_due=clocks["dates"]["reassessment_due"])
    u = digest(closed)
    source = digest(dict(attained=u, draw=draw))
    rows.append(entry("demand", event["terminal_year"], shock["demand_receipt"], source))
    if state["installed"]:
        rows.append(entry("salvage", event["terminal_year"], shock["salvage"], source))
    require(totals(rows, len(golden), "owner") == golden, "independent source attribution")
    return dict(action=arm, policy=policy["id"], successor=policy_id, t=t, u=u, draw=draw, shock=name,
                mass=shock["mass"], state_u=closed, payments=ordered(rows))


def totals(rows, years, side):
    seen, steps = set(), [F(0)]*years
    for row in rows:
        item = row["payment"]
        require(compare_digest(row["receipt"], digest(item)) and item["key"] not in seen
                and 1 <= item["year"] <= years, "damaged receipt or duplicate payment")
        steps[item["year"]-1] += F(item[side])
        seen.add(item["key"])
    return steps


def legs(series, rate, t=1, u=3):
    numbers = ref.valued((series[:t], series[t:u], series[u:]), rate)
    return dict(zip(("through_t", "continuation", "residual"), map(str, numbers), strict=True))


def contrast(card, gold, cut, policy, rate, paths):
    pair = ref.paired(card, cut, policy, rate)
    seen = {}
    for arm in ARMS:
        for side in ("owner", "shipper"):
            flows = [[F(p["mass"]) * x for x in totals(p["payments"], 4, side)]
                     for p in paths if p["action"] == arm]
            seen[arm, side] = list(map(sum, zip(*flows, strict=True)))
    shipper = [l-r for l, r in zip(seen["upgrade", "shipper"], seen["retain", "shipper"], strict=True)]
    if rate == card["calendar"]["provisional"]:
        require(pair["delta"] == gold["paired_at_seven_percent"][cut["rule"]][policy["id"]], "paired anchor")
    out = dict(upgrade=legs(seen["upgrade", "owner"], rate), retain=legs(seen["retain", "owner"], rate),
               owner={k: pair[k] for k in ("through_t", "continuation", "residual")},
               shipper=legs(shipper, rate))
    for key in ("support", "sign", "share", "lengthen_next", "delta", "tail_bound"):
        out[key] = pair[key]
    return dict(policy=policy["id"], rate=rate, result=out)


def market(card, gold, rate):
    terms = card["delayed_contract"]
    x, y = (ref.renewal(terms, k) for k in ("X", "Y"))
    a, b = ref.present(x, rate), ref.present(y, rate)
    u = card["calendar"]["T"] + card["calendar"]["K"]
    ax, by = ref.present(x[:u], rate), ref.present(y[:u], rate)
    locked = ref.present(x[:terms["X"]["term"]], rate) - ref.present(y[:terms["Y"]["term"]], rate)
    delta, upfront = a-b, ax-by
    require(compare_digest(tl.blake3_hex(f"{a}\n{b}\n".encode()), gold["delayed_contract"]["full_cash_blake3"][rate]),
            "full renewal cash differs from pinned answer")
    rounded = dict(truncated=round(upfront/10000), binding_only=round(locked/10000), symmetric=round(delta/10000))
    if rate == card["calendar"]["provisional"]:
        require(gold["delayed_contract"]["hundredths_of_million_at_seven_percent"] == rounded,
                "seven percent delayed contract")
    spec = card["comparison"]
    share = abs(delta-upfront)/max(abs(delta), F(spec["denominator_floor"]))
    return dict(X=dict(total=str(a), booked=str(ax), residual=str(a-ax)),
                Y=dict(total=str(b), booked=str(by), residual=str(b-by)),
                delta=str(delta), booked=str(upfront), residual=str(delta-upfront),
                share=str(share), lengthen_next=share > F(spec["extend_above"]),
                bound=spec["tail_bound"], display=rounded)


def cash_records(card, gold):
    def stream(raw, known, rows, t=1, u=3):
        require(raw == known == totals(rows, len(raw), "owner"), "independent full cash differs")
        shipper = totals(rows, len(raw), "shipper")
        values = {rate: dict(owner=legs(raw, rate, t, u), shipper=legs(shipper, rate, t, u))
                  for rate in card["calendar"]["rates"]}
        return dict(annual=list(map(str, raw)), present=values, payments=ordered(rows))

    for label, calculate in (("build", ref.build), ("latent", ref.latent), ("anomalies", ref.tasks)):
        terms = card[label]
        for arm, answer in gold[label].items():
            raw = [x for part in calculate(terms, arm) for x in part]
            t, u = 1, 3
            if label == "build":
                plan = terms[arm]
                rows = [entry("advance", terms["commit_at"], plan["advance"], digest(plan)),
                        entry("committed", terms["pay_at"], -plan["committed"], digest(plan)),
                        entry("recovery", terms["receipt_at"], plan["qualified"], digest(plan))]
            elif label == "latent":
                rows = [entry("prevention", 1, raw[0], digest(terms)),
                        entry("priced_loss", terms["event_year"], raw[-1], digest(terms))]
            else:
                t, u = terms["T"], terms["T"]+terms["K"]
                rows = []
                for i, cost in enumerate(terms["early"]):
                    earliest = terms["first_year"]+i
                    when = earliest if arm == "early" else terms[arm][i]
                    debit = -cost-(when-earliest)*terms["growth_per_year"][i]
                    rows.append(entry(f"task-{i}", when, debit, digest(terms), t=t, u=u))
            yield label+"."+arm, stream(raw, answer, rows, t, u)
    for case in card["resets"]["cases"]:
        terms = card["resets"]
        for arm in ("offer", "stay"):
            raw, trigger = ref.reset(terms, case, arm)
            source = digest(dict(case=case, terms=terms, offer=arm == "offer"))
            changes = [terms["reduction"][arm] if i >= case["effective"] else 0
                       for i in range(1, terms["years"]+1)]
            rows = [entry(f"service-{y}", y, terms["gross"][arm]-cut, source) for y, cut in enumerate(changes, 1)]
            if trigger is not None:
                rows += [entry("response.cost", trigger, -terms["trigger_cost"], source),
                         entry("response.payment", trigger+1, terms["trigger_receipt"], source)]
            gross = [str(amount+change) for amount, change in zip(raw, changes, strict=True)]
            yield "reset."+case["name"]+"."+arm, dict(
                trigger=trigger, changes=list(map(str, changes)), gross=gross,
                cash=stream(raw, gold["resets"][case["name"]][arm], rows))


def withheld(card, key, control):
    event, cal = card["event"], card["calendar"]
    base = opening(card, event["cuts"][1], "upgrade")
    state, src = base["state"], base["t"]
    dates = state["clocks"]["dates"]
    c, pending = card["clocks"], []
    origin = date.fromisoformat(cal["origin"])

    def due(name, when, dollars=None, beneficiary=None):
        if isinstance(when, int):
            when = str(ref.months(origin, when*12))
        pending.append(dict(key=name, due=when, owner=None if dollars is None else str(dollars),
                            shipper=None if beneficiary is None else str(beneficiary), origin=src))

    total = c["refund"]["principal"]+c["refund"]["interest"]
    due(c["refund"]["id"], dates["refund_due"], -total, total)
    credit = F(state["shipper_credit"])*(1+F(event["interest_rate"]))
    due("tracker", event["settlement_year"], -credit, credit)
    due("committed", event["commitment_year"], -event["upgrade"]["commitment"])
    due("maintenance", event["commitment_year"])
    due(event["position"]["assessment"], dates["information_due"])
    due(c["known_duty"]["id"], dates["inspection_due"])
    due(c["vintage"]["id"], dates["vintage_final"])
    due("reassessment", dates["reassessment_due"])
    due("demand", event["terminal_year"])
    due("salvage", event["terminal_year"])
    return dict(reason=control, as_of=state["clocks"]["as_of"], booked=state["booked"],
                outstanding=pending, unbooked_value=None,
                tail_bound={"material_tail": "11/1000", "changed_bound": "1/1000"}.get(
                    key, card["comparison"]["tail_bound"]))


def rows(card, gold, actual):
    policies = card["event"]["successors"]
    rates = card["calendar"]["rates"]
    signs = {p["id"]: [] for p in policies}
    require(set(actual) == {"decisions", "decision_digest", "clocks", "streams", "renewal", "conditional", "rate_stress",
                            "faults", "withheld", "refusal", "scope"}, "candidate populations")
    require(set(actual["decisions"]) == set(gold["upgrade"]), "both event cuts required")
    independent = {}
    for cut in card["event"]["cuts"]:
        rule = cut["rule"]
        observed = actual["decisions"][rule]
        expected = dict(arms=[opening(card, cut, arm) for arm in ARMS], version=VERSION,
                        registration="blake3:"+LAW, rule=rule_version(card))
        yield f"states.{rule}", expected, {k: v for k, v in observed.items() if k not in ("paths", "paired")}
        full = dict(expected, paths=[], paired=[])
        independent[rule] = full
        require(isinstance(observed["paths"], list) and isinstance(observed["paired"], list)
                and len(observed["paths"]) == len(policies)*len(card["event"]["paired_law"])*len(ARMS)
                and len(observed["paired"]) == len(policies)*len(rates), "wrong path or contrast population")
        paths = iter(observed["paths"])
        pairs = iter(observed["paired"])
        for policy in policies:
            label = policy["id"]
            expected_paths = []
            for shock in card["event"]["paired_law"]:
                for arm in ARMS:
                    expected_path = reference_path(card, gold, cut, policy, shock, arm)
                    expected_paths.append(expected_path)
                    full["paths"].append(expected_path)
                    yield f"cash.{rule}.{label}.{shock['shock']}.{arm}", expected_path, next(paths, {})
            check = []
            for n, rate in enumerate(rates, 1):
                pair = contrast(card, gold, cut, policy, rate, expected_paths)
                full["paired"].append(pair)
                got = next(pairs, {})
                yield f"paired.{rule}.{label}.r{n}", pair, got
                check.append(got["result"]["sign"])
            signs[label].append(check)
        require(next(paths, None) is None and next(pairs, None) is None, "unexpected path or contrast")
    stable = True
    try:
        ref.stable(signs, signs.keys())
    except ref.Withhold:
        stable = False
    yield "decision.stability", True, stable
    require(set(actual["renewal"]) == set(rates), "contract rate population")
    for n, rate in enumerate(rates, 1):
        yield f"renewal.r{n}", market(card, gold, rate), actual["renewal"][rate]
    require(gold["conditional"] == ref.conditional(card["conditional"]), "conditional full cash")
    yield "cash.conditional", gold["conditional"], actual["conditional"]
    stress = card["comparison"]["rate_stress"]
    yield "cash.rate_stress", [str(ref.present([-stress["paid_year_1"], stress["received_year_2"]], r))
                               for r in rates], actual["rate_stress"]
    checks = dict(cash_records(card, gold))
    require(set(actual["streams"]) == set(checks), "missing or unexpected cash cases")
    for name, answer in checks.items():
        yield "cash."+name, answer, actual["streams"][name]
    origin = date.fromisoformat(card["clocks"]["assessment"])
    require(set(actual["clocks"]) == set(gold["determinations"]), "clock traces")
    for name in gold["determinations"]:
        seq = {str(day): clock(card, name, origin+timedelta(days=day)) for day in DAYS}
        require(seq["730"]["dates"] == gold["clock_dates"] and
                seq["730"]["determination"] == gold["determinations"][name], "clock oracle")
        yield "clocks."+name, seq, actual["clocks"][name]
    trials = dict(gold["trials"], **EXTRA)
    require(set(actual["faults"]) == set(trials), "trial population")
    for name, control in trials.items():
        yield "fault."+name, control, actual["faults"][name]
    blocked = {"automatic_discovery", "short_horizon", "missing_law", "material_tail",
               "changed_bound", "infeasible"}
    require(set(actual["withheld"]) == blocked, "withheld amounts")
    for name in sorted(blocked):
        yield "withheld."+name, withheld(card, name, trials[name]), actual["withheld"][name]
    yield "refusal.replay", 614, actual["refusal"]
    scope = {"class": "prescribed_synthetic_continuation", "currency": "USD",
             "registration": "blake3:"+LAW, "event": card["event"]["id"],
             "rule": rule_version(card), "interval": card["comparison"]["interval"]}
    yield "evidence.scope", scope, actual["scope"]
    yield "evidence.decision", digest(dict(scope=scope, decisions=independent)), actual["decision_digest"]


def probe():
    selected = os.environ.get("FPLINE_BD477_PROBE")
    if not selected and os.environ.get("XTASK_BIN") == "/usr/bin/false":
        return "/usr/bin/false", True
    parent = cargo_parent.executable()
    require(selected and parent == Path(selected).absolute() and cargo_parent.profile_dir(parent)
            and parent.name.startswith(BIN+"-"), "expected Cargo scorer probe")
    return str(parent), False


def sources(binary, gold, smoke):
    pins = {k: tl.blake3_file(str(ROOT/path)) for k, path in FILES.items()}
    pins["bin:" + BIN] = tl.blake3_file(binary)
    library = None
    if not smoke:
        library = decode(os.environ["FPLINE_BD477_TRIALS"])
        classes = library["classes"]
        require(library["schema"] == "fpline.fault_library_v10/1"
                and library["library_name"] == "bd477-continuation-v1"
                and set(classes) == set(gold["trials"]) | set(EXTRA), "unknown fault catalog")
        for case, control in dict(gold["trials"], **EXTRA).items():
            item = classes[case]
            require(item["kind"] == "deterministic" and item["trials"] == 1
                    and item["owner_bead"] == BEAD and item["controls"] == [control], "trial "+case)
        pins["mutation_library"] = library["library_digest"]
        pins["mutation_cas"] = "blake3:" + os.environ["FPLINE_BD477_CAS"]
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        for argv in (["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]):
            if subprocess.run(["git", *argv, *FILES.values()], cwd=ROOT, capture_output=True,
                              check=False, timeout=30).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + digest(pins)[7:]
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return pins, revision, library


def launch(binary, pin):
    argv = [binary, "--exact", "bd477_candidate", "--ignored", "--nocapture", "--test-threads=1"]
    run = subprocess.run(argv, cwd=ROOT, timeout=180, check=False, capture_output=True)
    rc = run.returncode
    marker = b"FPLINE_BD477_CANDIDATE:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    execution = dict(bin=BIN, bin_digest=pin, argv=[BIN, *argv[1:]], env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    wire = lines[0] if len(lines) == 1 else b""
    return wire, dict(exit=rc, records=len(lines)), execution


def packet(item, private):
    return dict(t="digest", v=digest(item)) if private else tl.capture_typed_value(item)


def main():
    require(len(sys.argv) <= 2, "expected at most one log path")
    binary, smoke = probe()
    card, gold = frozen()
    pins, revision, library = sources(binary, gold, smoke)
    path = sys.argv[1] if len(sys.argv) == 2 else os.environ.get("FPLINE_TESTLOG_OUT")
    if not path:
        path = Path(tempfile.mkdtemp(prefix="bd477-", dir=os.environ.get("BIG_SCRATCH"))) / "replay.ndjson"
    path = Path(path).absolute()
    path.parent.mkdir(parents=True, exist_ok=True)
    require(not os.path.lexists(path), "existing evidence target")
    stage = Path(tempfile.mkdtemp(prefix=".bd477-", dir=path.parent)) / "replay.ndjson"
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m2", pins, revision,
                              replay_argv=["bash", FILES["script"]])
    started = time.monotonic_ns()
    wire, outcome, execution = launch(binary, pins["bin:"+BIN])
    candidate = tl.blake3_bytes(wire)
    required = set()

    def emit(label, expected, observed, started, *, process=None):
        require(label not in required, "repeated comparison")
        required.add(label)
        fault = refusal = None
        private = label.startswith(("states.", "cash.", "clocks.", "withheld."))
        comparison = digest(expected)
        ok = compare_digest(comparison, digest(observed))
        decision = "verified" if ok else "rejected"
        if label.startswith("fault."):
            decision = "caught" if ok else "missed"
            fault = dict(library=library["library_digest"], trial=0, control=observed if ok else "missed",
                         **{"class": label[6:]})
        if label == "refusal.replay" and ok:
            decision = "refused"
            refusal = dict(code=f"FPLINE-REF-{observed}", title="ReplayMismatch")
        writer.emit(step=label, gate=GATE, stage=None, seed=dict(kind="none", value=None),
                    inputs=dict(candidate=candidate, answers=pins["answers"], fixtures=pins["fixtures"],
                                oracle=pins["oracle"], comparison=comparison),
                    expected=dict(packet(expected, private), src="spec:BD-477"),
                    observed=packet(observed, private), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                    decision=decision, reason=None if ok else "D-24 comparison failed at "+label,
                    refusal=refusal, fault=fault, exec_rec=process,
                    elapsed_ms=(time.monotonic_ns()-started)/1e6)

    want = dict(exit=0, records=1)
    emit("exec.continuation", want, outcome, started, process=execution)
    if outcome == want:
        require(not smoke, "false probe cannot produce results")
        started = time.monotonic_ns()
        actual = decode(wire)
        require(compare_digest(digest(actual), candidate), "noncanonical candidate record")
        for label, expected, observed in rows(card, gold, actual):
            emit(label, expected, observed, started)
            started = time.monotonic_ns()
    report = writer.finish_and_write(str(stage))
    faults = frozenset("fault."+k for k in library["classes"]) if library and outcome == want else frozenset()
    raw, trace = tl.validate_log_bytes(stage.read_bytes(), expected_bead=BEAD,
                                       expected_bin_digests={BIN: pins["bin:"+BIN]},
                                       require_exec_steps=frozenset({"exec.continuation"}),
                                       require_fault_steps=faults, fault_library=library, log_path=stage,
                                       registries=tl.TestlogRegistries(ROOT/"registries"))
    require(compare_digest(raw, report["log_digest"]) and compare_digest(trace, report["trace_digest"]),
            "re-read log or trace")
    if report["verdict"] == "FAIL":
        os.link(tl.crash_pack_path(stage, writer.run_id), tl.crash_pack_path(path, writer.run_id))
    os.link(stage, path)
    # BD-190 is the authority for the RegCo records. This script supplies
    # only the prescribed comparison and independent witness to BD-191.
    print(tl.canonical_json(dict(report, eligible=False, log_path=str(path),
                                  candidate=candidate, reference=pins["answers"])))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, IndexError, TypeError, OSError, ArithmeticError,
            subprocess.TimeoutExpired) as exc:
        code = re.search(r"\bV-\d\d\b", str(exc))
        print(f"log_invalid:{code[0] if code else 'V-02'} {exc}", file=sys.stderr)
        sys.exit(8)
