"""BD-384. Work the pinned filing and posting dates out again from the quoted rules, then compare the product with them.

Nothing here takes an expected date from the product. The rules come from the pinned regulation texts, and Chicago's
UTC offsets come from the table BD-265 made with IANA's own tools.
"""
import csv
import datetime as dt
import hashlib
import html
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import tomllib

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "fixtures/oracles/business-days"
CIVIL = ROOT / "fixtures/oracles/time/civil_1900_2200.csv"
CYCLES = ROOT / "fixtures/oracles/time/cycles_oracle.toml"
SCRIPT = "tests/e2e/bd-384-business-day-replay.sh"
CUTS = (("staged", 73, "prefix_unchanged"), ("durable", 74, "committed_once"), ("published", 75, "published_once"))
MONTHS = {name: n for n, name in enumerate(
    "January February March April May June July August September October November December".split(), 1)}
COUNT = {word: n for n, word in enumerate("first second third fourth fifth sixth seventh eighth ninth ten".split(), 1)}
COUNT["three"] = 3
DAY = dt.timedelta(days=1)
# The fields of an obligation that this bead states an expectation for. A field the service leaves out stays out.
SHOWN = ("id", "kind", "subject", "gas_day", "cycle", "gas_day_seconds", "automaton_state", "state",
         "nonotice_cutoff_unix", "nonotice_timely", "scheduled_at_unix", "monthly_revision_reason",
         "monthly_revision_cause", "monthly_revision_date", "monthly_revision_nominal_date", "monthly_revision_timely",
         "estimate", "revision", "cycle_posting", "reservation_digest", "original_calendar_digest",
         "calendar_input_digest", "calendar_binding_digest", "revision_missed_at_unix")


def digest(value):
    return tl.blake3_hex(tl.canonical_json(value).encode())


def unix(stamp):
    return int(dt.datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%S%z").timestamp())


def quoted(pattern, text, label):
    found = re.search(pattern, text)
    if not found:
        raise ValueError(f"the pinned text no longer states {label}")
    return found


class Rules:
    """The dates, read out of the pinned texts and never out of cases.json."""

    def __init__(self, cases):
        self.text = {}
        for row in cases["sources"]:
            raw = (PACK / "sources" / row["file"]).read_text(encoding="utf-8")
            body = raw[raw.index("<SECTION>"):] if "<SECTION>" in raw else raw
            self.text[row["id"]] = " ".join(html.unescape(re.sub(r"<[^>]+>", " ", body)).split())
        with CIVIL.open(encoding="ascii", newline="") as table:
            self.offset = {row["date"]: int(row["offset_seconds_at_0900"]) for row in csv.DictReader(table)}
        weekend = r"unless it is a Saturday; Sunday; .*?legal public holiday as designated in section 6103 of title 5"
        quoted(weekend, self.text["roll"], "which days do not count")
        quoted(r"does not end until the close of the Commission business of the next day which is not a Saturday; "
               r"Sunday;", self.text["roll"], "the roll to the next business day")
        quoted(r"Instead of a holiday that occurs on a Saturday, the Friday immediately before is a legal public "
               r"holiday", self.text["holidays"], "the Saturday rule")
        quoted(r"excused from work on the next workday of his basic workweek whenever a holiday falls on Sunday",
               self.text["sunday"], "the Sunday rule")
        quoted(r"Juneteenth National Independence Day", self.text["holidays"], "Juneteenth")

    def holidays(self, year):
        """The legal public holidays of one year, on their own dates."""
        listed = quoted(r"The following are legal public holidays: (.*?) \(b\) For the purpose", self.text["holidays"],
                        "the holiday list")[1]
        fixed = re.findall(r"([A-Z][A-Za-z' ]+), (\w+) (\d+)\.", listed)
        floating = re.findall(r", the (first|second|third|fourth|last) (Monday|Thursday) in (\w+)\.", listed)
        if len(fixed) != 5 or len(floating) != 6:
            raise ValueError(f"expected 11 holidays, read {len(fixed)} and {len(floating)}")
        # The list is the 2024 edition's. Juneteenth was added in 2021 (Pub. L. 117-17).
        days = [dt.date(year, MONTHS[month], int(day)) for name, month, day in fixed
                if year >= 2021 or not name.startswith("Juneteenth")]
        for rank, weekday, month in floating:
            first = dt.date(year, MONTHS[month], 1)
            matches = [first + n * DAY for n in range(31) if (first + n * DAY).month == first.month
                       and (first + n * DAY).weekday() == (0 if weekday == "Monday" else 3)]
            days.append(matches[-1] if rank == "last" else matches[COUNT[rank] - 1])
        return sorted(days)

    def closures(self, years):
        days = set()
        for year in years:
            for day in self.holidays(year):
                days |= {day, day + {5: -DAY, 6: DAY}.get(day.weekday(), 0 * DAY)}
        return days

    def filing(self, case):
        """The date the rule names, and the date after 18 CFR 385.2007(a)(2)."""
        if case["form"] in ("form2", "form6"):
            rule = quoted(r"\(2\) The annual report for each year thereafter must be filed on (\w+) (\d+) of the "
                          r"subsequent year", self.text[case["source"]], "the annual due date")
            nominal = dt.date(case["year"] + 1, MONTHS[rule[1]], int(rule[2]))
        else:
            before = {"form3q_major": r"\(2\) Each Major natural gas company .*?",
                      "form3q_nonmajor": r"\(3\) Each Nonmajor natural gas company .*?", "form6q": ""}[case["form"]]
            rule = quoted(before + r"\(vii\) Subsequent quarterly financial reports must be filed within (\d+) days "
                          r"from the end of the reporting quarter", self.text[case["source"]], "the quarterly due date")
            start = dt.date(case["year"] + case["quarter"] // 4, case["quarter"] * 3 % 12 + 1, 1)
            nominal = start - DAY + int(rule[1]) * DAY
        closed = self.closures(range(nominal.year - 1, nominal.year + 2))
        due = nominal
        while due.weekday() > 4 or due in closed:
            due += DAY
        return nominal, due

    def printed(self, quarter):
        """The 2005 due date that 18 CFR 260.300(b)(2) prints for a major company, and the paragraph printing it.

        The day count in (vii) governs only later quarters. Applied to 2005 it must still give the printed dates,
        which tests the roll over a holiday against a date the Commission worked out itself.
        """
        span = {1: "January 1 through March 31", 2: "April 1 through June 30", 3: "July 1 through September 30"}
        rule = quoted(rf"\((\w+)\) The quarterly financial report for the period {span[quarter]}, 2005,? must be "
                      r"filed on or before (\w+) (\d+), 2005",
                      self.text["form3q"], "a printed 2005 date")
        return dt.date(2005, MONTHS[rule[2]], int(rule[3])), f"260.300(b)(2)({rule[1]})"

    def local(self, date, hour, minute):
        """Unix seconds of a Chicago wall-clock time after 03:00, when the day's offset no longer changes."""
        midnight = dt.datetime(date.year, date.month, date.day, tzinfo=dt.timezone.utc)
        return int(midnight.timestamp()) + hour * 3600 + minute * 60 - self.offset[date.isoformat()]

    def gas_day(self, date):
        return self.local(date, 9, 0), self.local(date + DAY, 9, 0)

    def cutoff(self, date):
        rule = quoted(r"before (\d+):(\d+) a\.m\. central clock time (\w+) days after the day of gas flow",
                      self.text["posting"], "the estimate's cutoff")
        return self.local(date + COUNT[rule[3]] * DAY, int(rule[1]), int(rule[2]))

    def revision(self, date, closed):
        rule = quoted(r"within (\w+) business days after the month of gas flow", self.text["posting"],
                      "the monthly revision")
        day = (date.replace(day=28) + 4 * DAY).replace(day=1) - DAY
        end, left = day, COUNT[rule[1]]
        while left:
            day += DAY
            left -= day.weekday() < 5 and day not in closed
        return end, day


def calendar_row(cases, name):
    row = cases["calendars"][name]
    listed = row["holidays"]
    return dict(row, holidays=cases["calendars"][listed]["holidays"] if isinstance(listed, str) else listed)


def calendar_digest(cases, name, change):
    """The digest of a calendar as the service receives it, by which an obligation names the edition it was given."""
    row = calendar_row(cases, name)
    del row["note"]
    titles = {source["id"]: source for source in cases["sources"]}
    row["sources"] = [dict(reference=titles[key]["title"], digest=titles[key]["blake3"]) for key in row["sources"]]
    return tl.blake3_hex(json.dumps({**row, **change}, sort_keys=True, separators=(",", ":"),
                                    ensure_ascii=False).encode())


def source_problems(cases, folder):
    out = []
    for row in cases["sources"]:
        raw = (folder / row["file"]).read_bytes()
        if (len(raw), hashlib.sha256(raw).hexdigest(), tl.blake3_hex(raw)) != (
                row["bytes"], row["sha256"], row["blake3"]):
            out.append(row["id"])
    return out


def unsupported_availability(rows, receipts):
    """Ids whose record claims a publication or availability time that no receipt gave."""
    wrong = []
    for row in rows:
        for key in ("estimate", "revision", "cycle_posting"):
            claim = row.get(key)
            if claim and (claim["published_at_unix"], claim["available_at_unix"]) not in receipts.get(row["id"], ()):
                wrong.append(row["id"])
    return wrong


def packet(cases, step):
    """The registration request for one pinned transition."""
    duty = cases["duties"].get(step["id"])
    args = dict(id=step["id"], event=step["event"], evidence_digest=digest(step),
                kind="OB-NONOTICE" if duty else "OB-OAC")
    if step["event"] == "reserve":
        args.update(subject="point-" + step["id"].lower(), gas_day=duty["gas_day"] if duty else cases["cycle_day"],
                    quantity_class="nonotice" if duty else "scheduled")
        if not duty:
            args["cycle"] = step["id"]
    if "at" in step:
        args["observed_at_unix" if "available" not in step else "published_at_unix"] = unix(step["at"])
    if "available" in step:
        args["available_at_unix"] = unix(step["available"])
    named = None
    if step["event"] == "reserve" and duty and "calendar" in duty:
        named = dict(name=duty["calendar"], change=duty["change"])
    elif "calendar" in step:
        named = dict(name=step["calendar"], change={})
    return dict(mode="transition", name=step["name"], args=args, calendar=named)


def records(cases, count):
    """What the service must say after the first `count` transitions."""
    rows = {}
    for step in cases["transitions"][:count]:
        key, event = step["id"], step["event"]
        duty = cases["duties"].get(key)
        row = rows.setdefault(key, dict(id=key, subject="point-" + key.lower(), reservation_digest=digest(step)))
        row.update(automaton_state=step["state"], state="committed" if step["state"] == "committed" else "open")
        if not duty:
            row.update(kind="OB-OAC", cycle=key, gas_day=cases["cycle_day"], gas_day_seconds=86400,
                       scheduled_at_unix=unix(cases["cycles"][key]))
            continue
        row.update(kind="OB-NONOTICE", gas_day=duty["gas_day"], gas_day_seconds=duty["seconds"],
                   nonotice_cutoff_unix=unix(duty["cutoff"]))
        due = cases["later_calendar"]["revision"] if event == "bind_calendar" else duty.get("revision")
        if event in ("reserve", "bind_calendar"):
            row.pop("monthly_revision_cause", None)
            if due:
                month = dt.date.fromisoformat(duty["gas_day"]).replace(day=28) + 4 * DAY
                row.update(monthly_revision_reason="resolved", monthly_revision_date=due,
                           monthly_revision_nominal_date=(month.replace(day=1) - DAY).isoformat())
            else:
                row.update(monthly_revision_reason="missing_business_day_calendar",
                           monthly_revision_cause=duty["cause"])
        if event == "reserve":
            given = calendar_digest(cases, duty["calendar"], duty["change"]) if "calendar" in duty else None
            row.update(original_calendar_digest=given, **({"calendar_input_digest": given} if given else {}))
        elif event == "bind_calendar":
            row.update(calendar_input_digest=calendar_digest(cases, step["calendar"], {}),
                       calendar_binding_digest=digest(step))
        elif event == "revision_deadline_passed":
            row["revision_missed_at_unix"] = unix(step["at"])
        if "available" in step:
            receipt = dict(published_at_unix=unix(step["at"]), available_at_unix=unix(step["available"]),
                           receipt_digest=digest(step))
            if event == "post_revision":
                row.update(revision=receipt, monthly_revision_timely=True)
            else:
                row.update(estimate=receipt, nonotice_timely=True)
    return [rows[key] for key in sorted(rows)]


def shown(rows):
    return sorted(({key: row[key] for key in SHOWN if key in row} for row in rows if row["id"] != "OB-M0-STOP"),
                  key=lambda row: row["id"])


def refusals(cases):
    """Requests the service must refuse once every transition is in, with the exit, code and title it must give."""
    usage = dict(exit=2, code="FPLINE-REF-201", title="InvalidPosting", wrote=False)
    duty = cases["duties"]["synthetic"]
    late = unix(duty["cutoff"])

    def ask(name, ident, kind, event, calendar=None, **more):
        args = dict(id=ident, kind=kind, event=event, evidence_digest=digest(name), **more)
        return name, dict(mode="refusal", name=name, args=args, calendar=calendar)

    yield (*ask("revise_expired", "expired", "OB-NONOTICE", "post_revision",
                published_at_unix=unix("2027-05-18T04:59:59Z"), available_at_unix=unix("2027-05-18T05:00:30Z")), usage)
    yield (*ask("abort_next_year", "next_year", "OB-NONOTICE", "abort"), usage)
    yield (*ask("estimate_at_cutoff", "at-cutoff", "OB-NONOTICE", "post_timely", gas_day=duty["gas_day"],
                published_at_unix=late, available_at_unix=late + 1),
           dict(exit=3, code="FPLINE-REF-748", title="PostingMissed", wrote=False))
    yield (*ask("cycle_d_plus_3", "cycle-estimate", "OB-OAC", "reserve", quantity_class="scheduled",
                attach_d_plus_3=True), dict(exit=3, code="FPLINE-REF-201", title="NoClaimInDomain", wrote=False))
    yield (*ask("rebind_missing", "missing", "OB-NONOTICE", "bind_calendar", dict(name="synthetic", change={})), usage)


def reader():
    if os.environ.get("XTASK_BIN") == "/usr/bin/false" and "BD384_PROBE" not in os.environ:
        return "/usr/bin/false", True
    parent = cargo_parent.executable()
    if (parent != Path(os.environ["BD384_PROBE"]) or not cargo_parent.profile_dir(parent)
            or not parent.name.startswith("e2e_bd_384-")):
        raise ValueError("run this through its cargo test, crates/fpline-service/tests/e2e_bd_384.rs")
    return str(parent), False


def main():
    probe, smoke = reader()
    cases = json.loads((PACK / "cases.json").read_bytes())
    rules = Rules(cases)
    binary = tl.blake3_file(probe)
    library = {} if smoke else json.loads(os.environ["BD384_LIBRARY"])
    paths = {"fixtures": PACK / "cases.json", "civil_days": CIVIL, "cycles": CYCLES,
             "registry": ROOT / "registries/gates.toml", "stack_lock": ROOT / "franken-stack.lock",
             "script": ROOT / SCRIPT, "driver": __file__, "cargo_parent": cargo_parent.__file__}
    pins = {name: tl.blake3_file(str(path)) for name, path in paths.items()}
    pins["bin:service"] = binary
    pins["mutation_library"] = library.get("library_digest", pins["fixtures"])
    if not smoke:
        pins["mutation_cas"] = "blake3:" + os.environ["BD384_LIBRARY_ROOT"]
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter("BD-384", str(ROOT), __file__, "integration", pins, label, replay_argv=["bash", SCRIPT])
    steps, ran, faults = set(), set(), set()

    def ask(request):
        args = ["--ignored", "--exact", "replay_reader", "--nocapture", "--test-threads=1"]
        run = subprocess.run([probe, *args], input=json.dumps(request).encode(), capture_output=True, check=False,
                             timeout=120)
        replies = [line.split(b"BD384_JSON:", 1)[1] for line in run.stdout.splitlines() if b"BD384_JSON:" in line]
        if run.returncode or len(replies) != 1:
            print(run.stderr.decode(errors="replace")[-2000:], file=sys.stderr)
        answer = json.loads(replies[0]) if len(replies) == 1 else dict(no_answer=run.returncode)
        rc = run.returncode
        return answer, dict(bin="service", bin_digest=binary, argv=["service", *args], env={},
                            exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                            outcome="exit_no_envelope" if rc >= 0 else "signal", envelope_digest=None,
                            envelope_event=None, anchor_before=None, anchor_after=None, certs=[])

    def record(step, expected, observed, started, execution=None, control=None, inputs=None, refusal=None):
        ok = observed == expected
        if step in steps:
            raise ValueError("repeated step " + step)
        steps.add(step)
        ran.update([step] if execution else [])
        fault, decision = None, "refused" if refusal else "measured"
        if control:
            faults.add(step)
            decision = "caught" if ok else "missed"
            fault = {"library": pins["mutation_library"], "class": step.removeprefix("fault."),
                     "control": control if ok else "missed", "trial": 0}
        writer.emit(step=step, gate="GATE-CORE-09", inputs=dict(inputs or {}, fixtures=pins["fixtures"]),
                    expected=dict(tl.capture_typed_value(expected), src="fixture:business-days/cases.json"),
                    observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                    decision=decision, reason=None if ok else step + " differs from the pinned expectation",
                    refusal=refusal, fault=fault, exec_rec=execution, elapsed_ms=(time.monotonic() - started) * 1000)
        if not ok:
            print(f"{step}: expected {expected}, observed {observed}"[:3000], file=sys.stderr)

    # 1. The pinned expectations follow from the pinned texts.
    now = time.monotonic()
    record("oracle.sources", dict(changed=[], clock=cases["clock_sha256"]),
           dict(changed=source_problems(cases, PACK / "sources"),
                clock=hashlib.sha256(CIVIL.read_bytes()).hexdigest()), now)
    now, named = time.monotonic(), ("commission", "commission_2005")
    pinned = {name: calendar_row(cases, name)["holidays"] for name in named}
    spans = {name: range(int(cases["calendars"][name]["effective_from"][:4]),
                         int(cases["calendars"][name]["effective_to"][:4])) for name in named}
    record("oracle.holidays", pinned, {
        name: [day.isoformat() for year in spans[name] for day in rules.holidays(year)] + [f"{spans[name].stop}-01-01"]
        for name in named}, now)
    now = time.monotonic()
    dates = {case["id"]: [case["nominal"], case["due"], case["outcome"]] for case in cases["filings"]}
    derived = {}
    for case in cases["filings"]:
        nominal, due = rules.filing(case)
        if case["id"].startswith("printed_") and (due, case["printed_in"]) != rules.printed(case["quarter"]):
            raise ValueError("the arithmetic does not give the date the regulation prints, where the case says it does")
        derived[case["id"]] = [nominal.isoformat(), due.isoformat(), "unchanged" if nominal == due else "rolled"]
    record("oracle.filings", dates, derived, now)
    now = time.monotonic()
    later = cases["later_calendar"]
    want, got = {}, {}
    for name, duty in {**cases["duties"], "later": dict(cases["duties"][later["duty"]], calendar=later["calendar"],
                                                       revision=later["revision"])}.items():
        date = dt.date.fromisoformat(duty["gas_day"])
        want[name] = [duty["seconds"], unix(duty["cutoff"]), duty.get("revision")]
        start, end = rules.gas_day(date)
        due = None
        if duty.get("revision"):
            closed = (rules.closures(range(date.year - 1, date.year + 2)) if duty["calendar"] == "federal_stand_in"
                      else {dt.date.fromisoformat(day) for day in calendar_row(cases, duty["calendar"])["holidays"]})
            due = rules.revision(date, closed)[1].isoformat()
        got[name] = [end - start, rules.cutoff(date), due]
    record("oracle.postings", want, got, now)
    now = time.monotonic()
    day = dt.date.fromisoformat(cases["cycle_day"])
    got = {}
    for row in tomllib.loads(CYCLES.read_text(encoding="utf-8"))["row"]:
        if row["source_id"] == "order-809":
            which, clock = row["scheduled_quantities"].split(" ")
            hour, minute = map(int, clock.split(":"))
            got[row["cycle"]] = rules.local(day - DAY if which == "D-1" else day, hour, minute)
    record("oracle.cycles", {cycle: unix(at) for cycle, at in cases["cycles"].items()}, got, now)

    # 2. The product gives the pinned filing dates, and says so when it has no calendar for them.
    digests = {row["id"]: row["blake3"] for row in cases["sources"]}

    def filing(case, calendar, change=None):
        given = {key: case[key] for key in ("form", "source", "rule", "year", "quarter") if key in case}
        return ask(dict(mode="filing", case=given, request=case.get("calendar", "commission"),
                        calendar=calendar and dict(name=calendar, change=change or {})))

    for case in cases["filings"]:
        now, calendar = time.monotonic(), case.get("calendar", "commission")
        answer, execution = filing(case, calendar)
        listed = sorted(digests[key] for key in cases["calendars"][calendar]["sources"])
        answer = {**answer, "calendar_sources": sorted(answer.get("calendar_sources", []))}
        record("exec.filing." + case["id"], dict(
            nominal=case["nominal"], due=case["due"], rule=case["rule"], rule_sources=[digests[case["source"]]],
            zone=cases["calendars"][calendar]["zone"], calendar_sources=listed), answer, now, execution)
    rolled = next(case for case in cases["filings"] if case["id"] == "form3q_major_2027q1")
    for name, calendar, change, cause, at in (
            ("missing", None, {}, "Missing", rolled["nominal"]),
            ("expired", "commission", {"effective_to": "2027-05-31"}, "OutsideEffectiveInterval", "2027-05-31"),
            ("mismatch", "commission", {"jurisdiction": "CA"}, "WrongScope", rolled["nominal"])):
        now = time.monotonic()
        answer, execution = filing(rolled, calendar, change)
        record("exec.unavailable." + name,
               dict(unavailable="missing_business_day_calendar", cause=cause, at=at), answer, now, execution)
    now = time.monotonic()
    answer, execution = filing(rolled, "commission", {"holidays": []})
    record("fault.weekend_only_calendar", dict(due="2027-05-31", matches_pinned=False),
           dict(due=answer.get("due"), matches_pinned=answer.get("due") == rolled["due"]), now, execution,
           "pinned_due_date")

    # 3. Each posting transition, stopped before the write, after it and after publication, then replayed.
    anchors, previous, durable = {}, "0" * 64, ""
    rows, receipts = [], {}
    for seq, step in enumerate([] if smoke else cases["transitions"], 1):
        request = packet(cases, step)
        if "available" in step:
            receipts.setdefault(step["id"], []).append((unix(step["at"]), unix(step["available"])))
        for phase, code, control in CUTS:
            now = time.monotonic()
            answer, execution = ask(dict(request, phase=phase, seq=seq))
            done = seq - (phase == "staged")
            head = answer.get("ledger", "")
            chain = head == previous if phase == "staged" else head == durable if phase == "published" else (
                re.fullmatch("[0-9a-f]{64}", head) is not None and head != previous)
            rows = answer.get("records", [])
            record(f"fault.{phase}_{step['name']}",
                   dict(exit=code, seq=done, replayed=phase != "staged", chain=True, unsupported=[],
                        records=digest(records(cases, done))),
                   dict(exit=answer.get("child_exit"), seq=answer.get("seq"), replayed=answer.get("replayed"),
                        chain=chain, records=digest(shown(rows)), unsupported=unsupported_availability(rows, receipts)),
                   now, execution, control)
            if shown(rows) != records(cases, done):
                print(f"{phase} {step['name']}: expected {records(cases, done)}, got {shown(rows)}", file=sys.stderr)
            if phase == "durable":
                durable = head
                anchors[step["name"]] = answer.get("anchor", "")
        previous = durable

    # 4. The anchor taken before a calendar arrived still shows the obligation open and without a revision date.
    if not smoke:
        now = time.monotonic()
        count = 1 + next(i for i, step in enumerate(cases["transitions"]) if step["name"] == "estimate_missing")
        answer, execution = ask(dict(mode="as_of", anchor=anchors["estimate_missing"]))
        record("exec.old_anchor", dict(records=digest(records(cases, count))),
               dict(records=digest(shown(answer.get("records", [])))), now, execution)
    for name, request, expected in refusals(cases):
        now = time.monotonic()
        answer, execution = ask(request)
        # The registry titles code 201 NoClaimInDomain. The verb's own title is compared in `expected` above.
        title = "PostingMissed" if expected["code"].endswith("748") else "NoClaimInDomain"
        record("exec.refused." + name, expected, answer, now, execution,
               refusal=dict(code=expected["code"], title=title) if answer == expected else None)

    # 5. Seeded faults in the evidence itself.
    now = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="bd384-", dir=os.environ.get("BIG_SCRATCH")) as scratch:
        for row in cases["sources"]:
            raw = bytearray((PACK / "sources" / row["file"]).read_bytes())
            if row["id"] == "roll":
                raw[len(raw) // 2] ^= 1
            (Path(scratch) / row["file"]).write_bytes(raw)
        changed = source_problems(cases, Path(scratch))
        record("fault.source_byte_changed", ["roll"], changed, now, control="source_digest")
    for season, name, error in (("spring", "missing", 3600), ("fall", "mismatch", -3600)):
        now, duty = time.monotonic(), cases["duties"][name]
        elapsed = rules.gas_day(dt.date.fromisoformat(duty["gas_day"]))[0] + int(74.5 * 3600)
        record(f"fault.elapsed_hours_{season}", error, elapsed - unix(duty["cutoff"]), now, control="pinned_cutoff")
    now = time.monotonic()
    missed = dict(id="observed", estimate=dict(published_at_unix=unix(cases["duties"]["observed"]["cutoff"]),
                                               available_at_unix=unix(cases["duties"]["observed"]["cutoff"])))
    given = {step["id"]: [(unix(step["at"]), unix(step["available"]))] for step in cases["transitions"]
             if step["name"] == "estimate_observed"}
    record("fault.deadline_as_availability", ["observed"], unsupported_availability([missed], given), now,
           control="receipt_required")

    output = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd384-", dir=os.environ.get("BIG_SCRATCH"))) / "replay.ndjson")
    report = writer.finish_and_write(output)
    if not smoke:
        tl.validate_log_bytes(Path(output).read_bytes(), expected_bead="BD-384",
                              expected_bin_digests={"service": binary}, log_path=output, fault_library=library,
                              require_exec_steps=ran, require_fault_steps=faults)
        report["head"] = previous
    print(json.dumps({key: str(value) for key, value in report.items()}))
    return int(report["verdict"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
