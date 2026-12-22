"""BD-028. Compare the recovered CELL-POST stream with the pinned transition prefixes."""
import calendar
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

import cargo_parent
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CASES = ROOT / "fixtures/obligations/order-720-nonotice/cases.json"
CYCLES = ROOT / "fixtures/obligations/order-809-cycles.toml"
TABLES = ["posting", "effect", "harvest", "episode", "close", "nomination"]
CUTS = [("staged", 73, "prefix_unchanged"), ("durable", 74, "committed_once"),
        ("published", 75, "published_once")]
HEX = re.compile("[0-9a-f]{64}")
EMPTY = "0" * 64


def encode(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, sort_keys=True,
                      allow_nan=False).encode()


def digest(value):
    return tl.blake3_hex(encode(value))


def calendar_input(cases, edition):
    row = dict(cases["calendar"])
    if edition == "wrong":
        row["jurisdiction"] = "CA"
    elif edition == "expired":
        row["effective_to"] = "2027-05-10"
    elif edition != "valid":
        raise ValueError("unknown calendar edition")
    return row


def transition(cases, step):
    duty = cases["duties"][step["id"]]
    args = dict(id=step["id"], event=step["event"], kind=duty["kind"], evidence_digest=digest(step))
    if step["event"] == "reserve":
        args.update(duty)
    if "calendar" in step:
        args["business_calendar"] = calendar_input(cases, step["calendar"])
    if "as_of_date" in step:
        args["as_of_date"] = step["as_of_date"]
    for key in ["published", "available", "observed"]:
        if key in step:
            args[key + "_at_unix"] = step[key]
    return args


def refused(title="InvalidPosting", code=201, exit_code=2):
    return dict(exit=exit_code, refusal=dict(title=title, code=f"FPLINE-REF-{code}"))


def controls(cases):
    clocks = {"OB-PIN": "cadence_days", "OB-OAC": "per_cycle", "OB-SEAL": "none",
              "OB-NONOTICE": "d_plus_3_1130_cct_and_10_bday_month_end"}
    row, example = cases["stack_row"], cases["stack_case"]
    yield "tables", {}, dict(tables=TABLES, clocks=clocks, foundation=row, cycles=5)
    args = dict(row_id=row["id"], last_verified_date=row["last_verified"], as_of_date=example["as_of"],
                cadence_days=example["cadence_days"], freshness_required=False)
    pin = dict(row_id=row["id"], age_days=example["stale_age"], cadence_days=example["cadence_days"],
               reserve_ob_pin=True, stale=True, refusal_code=507, certificate_tag="stale_foundation")
    yield "pin_warning", args, dict(exit=0, pin=pin)
    yield "pin_required", dict(args, freshness_required=True), refused("FoundationStale", 507, 8)
    fresh = dict(pin, age_days=30, reserve_ob_pin=False, stale=False, refusal_code=None, certificate_tag=None)
    yield "pin_fresh", dict(args, as_of_date="2026-12-29"), dict(exit=0, pin=fresh)
    reserve = dict(id="new-oac", event="reserve", kind="OB-OAC", quantity_class="scheduled")
    yield "measured", dict(reserve, require_measured=True), refused("ScheduledAsMeasured", 245, 3)
    yield "oac_limit", dict(reserve, attach_d_plus_3=True), refused("DPlus3ForbiddenForOac", 201, 3)
    scheduled = dict(id="scheduled", kind="OB-OAC", evidence_digest=digest("cycle"))
    at = cases["scheduled"]["scheduled"]
    publish = dict(scheduled, published_at_unix=at, available_at_unix=at + 1)
    yield "illegal", dict(publish, event="post_late"), refused("IllegalObligationTransition", 201, 3)
    for name, delay in [("at_deadline", 0), ("after_deadline", 1)]:
        when = cases["deadlines"]["spring"]["cutoff"] + delay
        yield name, dict(id=name, kind="OB-NONOTICE", event="post_timely", gas_day="2027-03-13",
                         published_at_unix=when, available_at_unix=when + 1,
                         evidence_digest=digest(name)), refused("PostingMissed", 748, 3)
    yield "no_calendar", dict(id="expired", kind="OB-NONOTICE", event="post_revision",
                              published_at_unix=1810616399, available_at_unix=1810616411,
                              evidence_digest=digest("revision")), refused()
    yield "moved_cycle", dict(publish, event="post_timely", cycle="EVE"), refused()
    yield "duplicate_cycle", dict(cases["duties"]["capacity"], id="duplicate", event="reserve"), refused()
    yield "early_clock", dict(scheduled, event="deadline_passed", observed_at_unix=at - 1), refused()
    check = dict(id="fresh-row", kind="OB-PIN", event="reserve", subject="FD-AS-00",
                 as_of_date="2026-12-29", evidence_digest=digest("cadence"))
    yield "premature_pin", check, refused()
    yield "override_pin", dict(check, cadence_days=1), refused()
    yield "duplicate_pin", dict(check, subject=row["id"], as_of_date=example["as_of"]), refused()


# Known answers from the frozen BD-016 table, TZif and business-calendar/1 wire record.
TZIF = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"
CYCLE = "e61a47129ab8daaf28394a211871932604744839e499aac6a13916b26954fb6f"
EDITION = "b7ecd1e5b396315a3356520b80d4433eacde1f35e6a9c5c89decf85cad1dd397"
STACK = tl.blake3_file(str(ROOT / "franken-stack.lock")).removeprefix("blake3:")


def monthly(cases, row, step, due):
    raw = calendar_input(cases, step["calendar"]) if "calendar" in step else None
    if step["event"] == "reserve":
        row["original_calendar_digest"] = digest(raw) if raw else None
    else:
        row["calendar_binding_digest"] = digest(step)
    if raw:
        row["calendar_input_digest"] = digest(raw)
    if step.get("calendar") != "valid":
        row.update(monthly_revision_reason="missing_business_day_calendar", monthly_revision_cause=due["initial"])
        return
    edition = {k: raw[k] for k in ("jurisdiction", "authority", "rule", "zone", "epoch",
                                    "effective_from", "effective_to")}
    edition.update(id=raw["calendar_id"], digest=EDITION, source_digests=[s["digest"] for s in raw["sources"]])
    month = row["gas_day"][:7]
    last_day = calendar.monthrange(*map(int, month.split("-")))[1]
    row.pop("monthly_revision_cause", None)
    row.update(monthly_revision_reason="resolved", monthly_revision_date=due["revision"],
               monthly_revision_nominal_date=f"{month}-{last_day:02d}", calendar_editions=[edition],
               monthly_revision_calendar_digests=[EDITION])


def prefix(cases, count):
    """Expected records use the stated disposition at each step, never the service's table."""
    records = {}
    for seq, step in enumerate(cases["transitions"][:count], 1):
        key, event, state = step["id"], step["event"], step["state"]
        row = records.setdefault(key, dict(cases["duties"][key], id=key, automaton="posting", due_label=None))
        status = {"reserved": "live", "revision_pending": "live", "revision_overdue": "overdue"}.get(state, state)
        row.update(automaton_state=state, status=status, state="open" if status in ("live", "overdue") else status,
                   evidence_digest=digest(step), cell_post_seq=seq,
                   last_transition_id=f"fpline1:sho.deplocal.1:post:bd028:{step['name']}:1:g0")
        if row["kind"] == "OB-PIN":
            if event == "reserve":
                source = cases["stack_row" if key == "pin" else "weekly_row"]
                row.update(foundation_row=source, stack_lock_digest=STACK, reservation_digest=digest(step),
                           pin_vintage_key=f"pin:{source['id']}:{source['last_verified']}",
                           reserved_on=step["as_of_date"], age_days=31 if key == "pin" else 8,
                           cadence_days=30 if key == "pin" else 7, pin_disposition="verification_due", stale=True)
            elif event == "mark_stale":
                row.update(pin_disposition="stale", certificate_tag="stale_foundation", resolved_on=step["as_of_date"])
            elif event == "reverify":
                row.update(pin_disposition="reverified", stale=False, reverified_on=step["as_of_date"],
                           resolved_on=step["as_of_date"])
            continue
        date = row["gas_day"]
        if event == "reserve":
            row.update(reservation_digest=digest(step), gas_day_calendar_digest=TZIF)
        capacity = row["kind"] == "OB-OAC"
        if capacity:
            row.update(gas_day_seconds=86400, scheduled_at_unix=cases["scheduled"][key],
                       cycle_digest=CYCLE, oac_vintage_key=f"oac:{date}:{row['cycle']}")
        else:
            due = cases["deadlines"][key]
            row.update(gas_day_seconds=due["seconds"], nonotice_cutoff_unix=due["cutoff"],
                       estimate_vintage_key="nonotice:estimate:" + date,
                       revision_vintage_key="nonotice:revision:" + date[:7])
            if event in ("reserve", "bind_calendar"):
                monthly(cases, row, step, due)
        if "observed" in step:
            field = "revision_missed_at_unix" if event == "revision_deadline_passed" else "estimate_missed_at_unix"
            row[field] = step["observed"]
        if "published" in step:
            receipt = dict(published_at_unix=step["published"], available_at_unix=step["available"],
                           receipt_digest=digest(step))
            if capacity:
                row["cycle_posting"] = receipt
            elif event in ("post_revision", "post_revision_late"):
                row.update(revision=receipt, monthly_revision_timely=event == "post_revision")
            else:
                row.update(estimate=receipt, nonotice_timely=step["published"] < row["nonotice_cutoff_unix"])
    counters, live = {}, []
    for key in sorted(records):
        row = records[key]
        counter = counters.setdefault(row["kind"], dict(reserved=0, committed=0, aborted=0, live=0))
        counter["reserved"] += 1
        if row["state"] == "open":
            live.append(key)
            counter["live"] += 1
        else:
            counter[row["state"]] += 1
    if count == len(cases["transitions"]) and (counters != cases["counters"] or live != cases["live"]):
        raise ValueError("terminal fixture counts disagree with the known dispositions")
    return dict(seq=count, live=live, counters=counters, records=[records[k] for k in sorted(records)])


def registration(cases, smoke):
    if smoke:
        return {}, {}
    manifest = json.loads(os.environ["BD028_LIBRARY"])
    root = "blake3:" + os.environ["BD028_LIBRARY_ROOT"]
    pin, entries = manifest["library_digest"], manifest["classes"]
    planned = {phase + "_" + step["name"]: control
               for step in cases["transitions"] for phase, _, control in CUTS}
    if (manifest["schema"] != "fpline.fault_library_v10/1" or manifest["library_name"] != "bd028-posting-v1"
            or not tl.BLAKE3_RE.fullmatch(pin) or not tl.BLAKE3_RE.fullmatch(root)
            or len(planned) != 69 or set(entries) != set(planned)):
        raise ValueError("missing registered transitions or wrong library")
    for name, control in planned.items():
        row = entries[name]
        if (row["kind"] != "deterministic" or row["trials"] != 1
                or row["controls"] != [control] or row["owner_bead"] != "BD-028"):
            raise ValueError("wrong registration for " + name)
        tl.validate_fault_against_library({"library": pin, "class": name,
                                           "control": control, "trial": 0}, manifest, pin, 0)
    return manifest, dict(mutation_library=pin, mutation_cas=root)


def reader():
    if os.environ.get("XTASK_BIN") == "/usr/bin/false" and "BD028_PROBE" not in os.environ:
        return "/usr/bin/false", True
    parent = cargo_parent.executable()
    if (parent != Path(os.environ["BD028_PROBE"]) or not cargo_parent.profile_dir(parent)
            or not parent.name.startswith("e2e_bd_028-")):
        raise ValueError("the BD-028 Cargo reader is required")
    return str(parent), False


def query(probe, pin, packet):
    args = [probe, "--ignored", "--exact", "posting_reader", "--nocapture", "--test-threads=1"]
    run = subprocess.run(args, input=encode(packet), capture_output=True, timeout=120, check=False)
    rc, marker = run.returncode, b"BD028_JSON:"
    replies = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    result = dict(exit=rc, replies=len(replies))
    if rc == 0 and len(replies) == 1:
        try:
            result = json.loads(replies[0])
        except ValueError:
            result = dict(malformed=True)
    execution = dict(bin="service", bin_digest=pin, argv=args, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    return result, execution


def summary(snapshot):
    # Keep every disposition and a digest over *all* fields of each row, including
    # the distinction between no deadline, a null value, and an evidenced date.
    rows = snapshot.get("records")
    if not isinstance(rows, list):
        return snapshot
    return dict({k: v for k, v in snapshot.items() if k != "records"},
                records=[dict(id=row.get("id"), status=row.get("status"),
                              state=row.get("automaton_state"), digest=digest(row)) for row in rows])


def compare_boundary(cases, packet, result, exit_code, previous, durable):
    phase = packet["phase"]
    count = packet["seq"] - int(phase == "staged")
    expected = dict(prefix(cases, count), child_exit=exit_code, replayed=phase != "staged", chain=True)
    actual = dict(result)
    head = actual.pop("ledger", "")
    valid = bool(HEX.fullmatch(head))
    if phase == "staged":
        valid = valid and head == previous
    elif phase == "durable":
        valid = valid and head not in (EMPTY, previous)
    else:
        valid = valid and head == durable
    actual["chain"] = valid
    if "records" in actual:
        actual["records"] = [r for r in actual["records"] if r.get("id") != "OB-M0-STOP"]
    return summary(expected), summary(actual), head


def main():
    probe, smoke = reader()
    cases = json.loads(CASES.read_bytes())
    library, pins = registration(cases, smoke)
    binary = tl.blake3_file(probe)
    paths = {"fixtures": CASES, "cycles": CYCLES, "registry": "registries/gates.toml",
             "catalog": "registries/obligations.toml", "stack_lock": "franken-stack.lock",
             "script": "tests/e2e/bd-028-obligations.sh", "driver": __file__,
             "cargo_parent": cargo_parent.__file__,
             "tzif": "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif"}
    paths.update({"automaton_" + name: f"registries/automata/{name}.toml" for name in TABLES})
    if not smoke:
        paths["daemon"] = os.environ["FPLINED_BIN"]
    pins.update({name: tl.blake3_file(str(ROOT / path)) for name, path in paths.items()})
    if pins["cycles"] != "blake3:" + cases["cycles_blake3"] or pins["tzif"] != "blake3:" + TZIF:
        raise ValueError("wrong calendar or cycle reference")
    pins["bin:service"] = binary
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter("BD-028", str(ROOT), __file__, "integration", pins, label,
                              replay_argv=["bash", paths["script"]])
    steps, faults = set(), set()
    previous = durable = EMPTY

    def check(name, packet, expected=None, exit_code=None, control=None):
        nonlocal previous, durable
        start = time.monotonic_ns()
        observed, execution = query(probe, binary, packet)
        inputs = dict(pins, packet="blake3:" + digest(packet))
        fault = None
        if control:
            expected, observed, head = compare_boundary(cases, packet, observed, exit_code, previous, durable)
            if HEX.fullmatch(head):
                inputs["authority_head"] = "blake3:" + head
            if packet["phase"] == "durable":
                durable = head
            if packet["phase"] == "published":
                previous = head
        ok = execution["exit"] == 0 and encode(expected) == encode(observed)
        refusal = observed.get("refusal")
        if refusal and refusal["code"] == "FPLINE-REF-201":
            # The registry classifies 201 as NoClaimInDomain. Compare the actual
            # verb-specific title and handler exit verbatim in observed above.
            refusal = dict(code=refusal["code"], title="NoClaimInDomain")
        decision = "refused" if refusal else ("accepted" if execution["exit"] == 0 else "none")
        if control:
            faults.add(name)
            fault = {"library": library["library_digest"], "class": name.removeprefix("fault."),
                     "control": control if ok else "missed", "trial": 0}
            decision = "caught" if ok else "missed"
        if name in steps:
            raise ValueError("duplicate check " + name)
        steps.add(name)
        writer.emit(step=name, gate="GATE-TRENCH-LAB-01", stage=None, inputs=inputs,
                    seed=dict(kind="none", value=None),
                    expected=dict(tl.capture_typed_value(expected), src="spec:BD-028"),
                    observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                    decision=decision, reason=None if ok else "posting mismatch in " + name,
                    refusal=refusal, fault=fault, exec_rec=execution,
                    elapsed_ms=(time.monotonic_ns() - start) / 1e6)

    examples = list(controls(cases))
    for name, args, want in examples[:4]:
        check("exec." + name, dict(mode="tables" if name == "tables" else "check", name=name, args=args), want)
    if not smoke:
        for seq, step in enumerate(cases["transitions"], 1):
            for phase, code, control in CUTS:
                packet = dict(mode="transition", name=step["name"], seq=seq,
                              args=transition(cases, step), phase=phase)
                check("fault." + phase + "_" + step["name"], packet, exit_code=code, control=control)
    for name, args, want in examples[4:]:
        check("exec." + name, dict(mode="check", name=name, args=args), want)
    output = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd028-", dir=os.environ.get("BIG_SCRATCH"))) / "obligations.ndjson")
    report = writer.finish_and_write(output)
    if not smoke:
        verified = tl.validate_log_bytes(
            Path(output).read_bytes(), expected_bead="BD-028", expected_bin_digests={"service": binary},
            log_path=output, fault_library=library, require_exec_steps=steps, require_fault_steps=faults)
        if verified != (report["log_digest"], report["trace_digest"]):
            raise ValueError("posting log changed on replay")
        report["head"] = previous
    print(json.dumps({key: str(value) for key, value in report.items()}))
    sys.exit(int(report["verdict"] != "PASS"))


if __name__ == "__main__":
    main()
