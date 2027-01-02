"""BD-1009 independent tracker controls and FA source drill-down, synthetic only."""
from copy import deepcopy
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time

SAT = Path(__file__).resolve().parents[1]
ROOT = SAT.parents[1]
sys.path.insert(0, str(SAT))
from fuel_controls import (HEADER, PINS, REVISION, Intake, SourceControls, checked_reader, controls,
                           csv_bytes, journal, read_legs, sha)
import testlog_v1 as tl
from monthly import Executable, encode, persist, require, unique

PERIOD = ("2026-03-01", "2026-03-31")
FILE = "fuel.csv"


def sources():
    # The February close has no monetary activity, but both sources are required.
    for prefix, day, used in [("Z", "2026-02-28", (100, 100)), ("O", PERIOD[0], (90, 110)),
                              ("C", PERIOD[1], (98, 102))]:
        for tracker, boundary, amount in zip("AB", ("North", "South"), used, strict=True):
            yield dict(id=prefix + tracker, date=day, tracker=tracker, boundary=boundary,
                       retained=["60", "40"], eligible=[str(amount)], price="400",
                       replaces="O" + tracker if prefix == "C" else None)


def freeze(work, key):
    # Independent signed controls. Zero opening, no netting, one reversal per
    # correction. A owes shippers 10 Dth, B is owed 10. Both fall to 2 Dth.
    population, legs = [], []
    for row, net in zip(sources(), (0, 0, 10, -10, 2, -2), strict=True):
        tracker, boundary, source, day = (row[k] for k in ("tracker", "boundary", "id", "date"))
        population.append([source, day, tracker, boundary, str(net), tl.blake3_hex(encode(row))])
        debit, credit = ("854", "254") if tracker == "A" else ("182.3", "854")
        if not net:
            continue
        entries = [(source, abs(net) * 400)]
        if row["replaces"]:
            entries.insert(0, (source + "-R", -4000))
        for name, amount in entries:
            for code, signed in ((debit, amount), (credit, -amount)):
                legs.append([name, day, code, "ENT-RC1", "USD", signed, tracker, boundary])
    rows = controls(legs, *PERIOD, FILE)
    require([r[8:] for r in rows] == [[3, 4800, 4000], [3, 4000, 4800], [6, 8800, 8800]],
            "wrong independent gross controls")
    return SourceControls(work, key, population, legs, PERIOD, FILE)


def cases(population, legs):
    yield "original", population, legs, 0, None
    # Remove or add an offsetting pair. Both closing statements still balance.
    yield "removed", population, [r for r in legs if r[0] not in ("OA", "CA-R")], 8, "OA"
    churn = [["X" + r[0], *r[1:]] for r in legs if r[0] in ("OA", "CA-R")]
    yield "churn", population, legs + churn, 8, "XOA"
    yield "missing", population, [r for r in legs if r[6] != "B"], 8, "OB"
    yield "skipped", [p for p in population if p[0][0] != "Z"], legs, 0, "ZA"
    yield "repeated", population + [population[0]], legs, 0, population[0][0]
    for name, index, value in (("entity", 3, "ENT-RC2"), ("unit", 4, "CAD"), ("swapped", 6, None)):
        changed = deepcopy(legs)
        for row in changed:
            row[index] = value if value else ("B" if row[6] == "A" else "A")
        yield name, population, changed, 0 if name == "swapped" else 8, "OA"
        if name == "swapped":
            # A later omitted March 31 correction must not hide the March 1
            # tracker swap. FA's three gross activity cells still match.
            yield "mixed", [p for p in population if p[0] != "CB"], changed, 0, "OA"
    # A complete missing pair can still leave a balanced GL. Partial and
    # repeated entries instead exclude the entire table from FA controls.
    original = [r for r in legs if r[0] == "OA"]
    reversal = [r for r in legs if r[0] == "CA-R"]
    yield "permuted", population[::-1], legs[::-1], 0, None
    yield "duplicate", population, legs + original, 8, "OA"
    yield "duplicate_moved", population, legs[2:] + original * 2, 8, "OA"
    yield "partial", population, legs[1:], 8, "OA"
    yield "empty", population, [], 8, "OA"
    yield "double_reversal", population, legs + reversal, 8, "CA-R"
    yield "lost_correction", [p for p in population if p[0] != "CA"], legs, 0, "CA"
    for name in ("side", "dated"):
        changed = deepcopy(legs)
        for row in changed:
            if row[0] == "OA":
                if name == "side":
                    row[5] = -row[5]
                else:
                    row[1] = "2026-03-11"
        yield name, population, changed, 8 if name == "side" else 0, "OA"


# First field, independent source counts, expected leg count and original
# CSV record numbers (including header). Never infer these from net cents.
DRILLS = {
    "removed": ("254", 1, 1, 2, []),
    "churn": ("254", 0, 0, 0, [14, 15]),
    "missing": ("182.3", 1, 1, 2, []),
    "skipped": ("A", 1, 0, 0, []),
    "repeated": ("A", 1, 2, 0, []),
    "duplicate": ("254", 1, 1, 2, [2, 3, 14, 15]),
    "duplicate_moved": ("254", 1, 1, 2, [12, 13, 14, 15]),
    "partial": ("854", 1, 1, 2, [2]),
    "empty": ("254", 1, 1, 2, []),
    "double_reversal": ("254", 1, 1, 2, [6, 7, 14, 15]),
    "lost_correction": ("A", 1, 0, 4, [6, 7, 8, 9]),
    **{name: ("254", 1, 1, 2, [2, 3]) for name in ("unit", "entity", "swapped", "mixed", "side", "dated")},
}


def check_drill(name, first, detail, expected, inputs, rows):
    if first is None:
        require(detail is None, "unexpected disagreement")
        return [], []
    field, before, after, count, positions = DRILLS[name]
    source = "CA" if name == "double_reversal" else first
    kind = "population" if name in ("skipped", "repeated", "lost_correction") else "legs"
    wanted_entries = {"CA", "CA-R"} if name == "lost_correction" else {first}
    require(detail["expected_sources"] == [p for p in expected["population"] if p[0] == source]
            and detail["observed_sources"] == [p for p in inputs if p[0] == source]
            and detail["expected_legs"] == [r for r in expected["legs"] if r[0] in wanted_entries]
            and detail["observed_legs"] == [dict(row=i, leg=rows[i-2]) for i in positions],
            "wrong source or leg evidence")
    wanted = [kind, source, first, field, before, after, count, positions]
    actual = [detail["kind"], detail["source"], detail["entry"], detail["field"],
              len(detail["expected_sources"]), len(detail["observed_sources"]),
              len(detail["expected_legs"]), [r["row"] for r in detail["observed_legs"]]]
    return wanted, actual


def pinned_copy(work, script):
    """Run the reader where its pinned files are all there is. An unpinned import then fails."""
    script = checked_reader(script, os.environ.get("FPLINE_FA_REV"))
    for name in PINS:
        path = work / "fa" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((script.parents[1] / name).read_bytes())
    return work / "fa/scripts/forensic_intake.py"


def changed_reader(script, emit):
    """Change each pinned file, then take it away. The reader must be refused by name both times."""
    wanted, got = [], []
    for name in PINS:
        path = script.parents[1] / name
        raw, aside = path.read_bytes(), path.with_name(path.name + ".aside")
        for change in ("changed", "missing"):
            if change == "changed":
                path.write_bytes(raw + b"\n")
            else:
                path.rename(aside)
            try:
                Intake(script, REVISION)
                reason = "accepted"
            except ValueError as exc:
                reason = str(exc)
            if change == "changed":
                path.write_bytes(raw)
            else:
                aside.rename(path)
            gone = change == "missing" and path == script
            wanted.append([name, change, "supply FPLINE_FA_INTAKE" if gone else "FA source pin mismatch " + name])
            got.append([name, change, reason])
    emit("changed_reader", None, wanted, got, {})


def exercise(work, reader, control, key, candidate, emit):
    population, legs = candidate["population"], candidate["legs"]
    expected = control.read(key)
    require(control.first_difference(key, population, legs) is None, "wrong input population or legs")
    require(control.first_difference(key, population[::-1], legs[::-1]) is None, "order-dependent controls")
    for i, source in enumerate(population):
        for j, leg in enumerate(legs):
            # Remove one from each independently. Check all date/ID ties
            # against the missing records themselves, in both input orders.
            wanted = (("population", source[0], source[2]) if (source[1], source[0]) <= (leg[1], leg[0])
                      else ("legs", leg[0], leg[2]))
            inputs, rows = population[:i]+population[i+1:], legs[:j]+legs[j+1:]
            for step in (1, -1):
                require(control.first_difference(key, inputs[::step], rows[::step]) == wanted,
                        "incorrect earliest discrepancy across source and postings")
    for i, leg in enumerate(legs):
        for column in range(len(leg)):
            wrong = deepcopy(legs)
            wrong[i][column] += 1 if column == 5 else "x"
            require(control.first_difference(key, population, wrong), "undetected source field change")
    for invalid in (b"", secrets.token_bytes(32)):
        try:
            control.read(invalid)
        except ValueError as exc:
            require(str(exc) == "source authentication failed", "wrong authentication refusal")
        else:
            raise ValueError("untrusted control signature")
    for name, inputs, rows, status, first in cases(population, legs):
        directory = work / name
        directory.mkdir()
        raw = journal(rows)
        file = persist(directory / FILE, raw)
        comparison = control.reconcile(reader, directory, key, inputs)
        report, base = comparison["report"], comparison["base"]
        checked = read_legs(file.read_bytes())
        diff = comparison["first"]
        clean = name in ("original", "permuted")
        require(comparison["matched"] == clean and comparison["export_sha256"] == sha(raw),
                "incorrect combined reconciliation")
        if name in ("duplicate", "duplicate_moved", "partial", "empty", "double_reversal"):
            excluded = "unresolved_tables" if name == "empty" else "excluded_ledger_tables"
            require(report["coverage"] == {excluded: 1} and report["status"] == "incomplete",
                    "incomplete ledger counted as covered")
        else:
            require(report["coverage"] == {"included_tables": 1, "included_legs": len(rows)}
                    and report["status"] == ("mismatch" if status else "matched"), "wrong coverage or status")
        totals = report["totals"]
        mismatches = sum(totals[k] for k in ("changed", "extra", "missing"))
        require(totals["expected"] == 3 and (mismatches > 0) == bool(status), "gross mismatch count")
        if name == "missing":
            require(any(d["account"] == "182.3" and d["status"] == "missing"
                        and d["control_line_end"] == 2 for d in report["differences"]), "missing asset")
        if name in ("removed", "churn"):
            require(all(d["delta"]["net_minor"] == "0" and d["delta"]["postings"] != 0
                        for d in report["differences"]), "did not isolate zero-net churn")
        metric = dict(cells=totals["observed"], legs=len(checked), mismatches=mismatches,
                      debits=sum(max(0, r[5]) for r in checked), credits=sum(max(0, -r[5]) for r in checked),
                      export_sha256=sha(raw), control_sha256=control.pin,
                      manifest_sha256=report["manifest_sha256"], units_sha256=report["units_sha256"],
                      evidence_digest=tl.blake3_hex(encode(comparison["drill"])),
                      population_digest=tl.blake3_hex(encode(inputs)))
        emit(name, comparison["comparison_exec"], dict(exit=status, first=first or "none", matched=clean),
             dict(exit=report["exit"], first=diff[1] if diff else "none", matched=comparison["matched"]), metric)
        wanted, actual = check_drill(name, first, comparison["drill"], expected, inputs, rows)
        emit(name + "_source", reader.last, wanted, actual, {})
        if name == "churn":
            cell = next(d for d in report["differences"] if d["account"] == "854")
            found = reader.trace(directory, base, cell, first)
            emit("drill", reader.last, [["854", "4000"], ["254", "-4000"]],
                 [[r["account"], r["signed_minor"]] for r in found], dict(entry=first))
        if name == "mixed":
            require(diff == ("legs", "OA", "254") and report["status"] == "matched",
                    "later population discrepancy hid the first posting")
            found = reader.entry(directory, base, diff[1])
            emit("mixed_drill", reader.last,
                 [[PERIOD[0], "854", "4000"], [PERIOD[0], "254", "-4000"]],
                 [[r["date"], r["account"], r["signed_minor"]] for r in found], dict(entry=diff[1]))
        if name == "duplicate":
            # A diagnostic may show four physical rows. A caller asking
            # for one complete two-leg posting must still be refused.
            try:
                reader.entry(directory, base, first)
            except ValueError as exc:
                require(str(exc) == "incomplete source entry", "wrong duplicate refusal")
                emit("duplicate_pair", reader.last, dict(matched=False, reason="incomplete source entry"),
                     dict(matched=False, reason=str(exc)), {})
            else:
                raise ValueError("accepted duplicate entry as a single posting")
        if name == "original":
            # Keep the FA inventory fixed. Try an unrelated digest, then
            # attach the same local legs to different physical rows.
            for step, pin, local, reason in [
                    ("wrong_digest", sha(journal(rows[::-1])), checked, "wrong fuel source"),
                    ("wrong_rows", sha(raw), checked[::-1], "fuel source row mismatch")]:
                try:
                    reader.source_rows(directory, base, FILE, pin, local)
                except ValueError as exc:
                    require(str(exc) == reason, "wrong source binding refusal")
                    emit(step, reader.last, dict(matched=False, reason=reason),
                         dict(matched=False, reason=str(exc)), {})
                else:
                    raise ValueError("accepted unrelated source evidence")
        require(file.read_bytes() == raw and list(directory.iterdir()) == [file], "intake modified source")

    for name, expected in (("hash", 8), ("overlap", 2)):
        path, pin = control.csv, "0" * 64
        if name == "overlap":
            rows = controls(control.read(key)["legs"], *PERIOD, FILE)
            second = [*rows[0][:2], PERIOD[1], "2026-04-30", *rows[0][4:]]
            path = persist(work / "overlap.csv", csv_bytes([HEADER, *rows, second]))
            pin = sha(path.read_bytes())
        error, _ = reader.compare(work / "original", path, pin, expected)
        require(error["event"] == "error", "bad controls admitted")
        reason = error["code"] if name == "hash" else error["message"]
        wanted = "controls_mismatch" if name == "hash" else "overlapping activity periods"
        emit(name, reader.last, wanted, reason, dict(exit=expected))
    require((work / "original" / FILE).read_bytes() == journal(legs), "changed source")
    control.read(key)


def main():
    target = os.environ.get("FPLINE_TESTLOG_OUT")
    work = Path(tempfile.mkdtemp(prefix="bd1009-", dir=Path(target).resolve().parent if target else
                                 os.environ.get("BIG_SCRATCH")))
    script = Path(os.environ.get("FPLINE_FA_INTAKE") or "/nonexistent")
    compiler = Path(os.environ.get("FPLINE_FA_COMPILER") or "/nonexistent")
    key = secrets.token_bytes(32)
    control = freeze(work, key)
    pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                fixtures=tl.blake3_file(__file__), controls="sha256:" + control.pin,
                oracle=tl.blake3_file(str(SAT / "fuel_controls.py")),
                population=tl.blake3_file(str(control.path)),
                revision=tl.blake3_bytes(os.environ.get("FPLINE_FA_REV", "").encode()))
    for name, path in (("fa-intake", script), ("compiler", compiler), ("python", Path(sys.executable))):
        if path.is_absolute() and path.is_file():
            pins["bin:" + name] = tl.blake3_file(str(path))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-1009", str(ROOT), __file__, "satellite", pins, label,
                           replay_argv=["bash", "tests/e2e/bd_1009.sh"])
    def emit(name, execution, wanted, got, metrics):
        rec = None
        elapsed = 0.0
        if execution:
            cmd, code, elapsed = execution
            tool = "compiler" if name == "compile" else "fa-intake"
            rec = dict(bin=tool, bin_digest=pins["bin:" + tool], argv=list(map(str, cmd)), env={},
                       exit=code if code >= 0 else None, signal=-code if code < 0 else None,
                       outcome="exit_no_envelope" if code >= 0 else "signal",
                       envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
        ok = wanted == got
        rejected = bool(execution and execution[1]) or (isinstance(got, dict) and got.get("matched") is False)
        log.emit(step=name, inputs=pins, seed={"kind": "lab", "value": "0"},
                 expected=dict(tl.capture_typed_value(wanted), src="spec:BD-1009"),
                 observed=tl.capture_typed_value(got), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if rejected else "none",
                 reason=None if ok else "control_failed", refusal=None, fault=None, exec_rec=rec,
                 elapsed_ms=elapsed)
        if metrics:
            log.emit(step=name + ".counts", inputs=pins, seed={"kind": "lab", "value": "0"},
                     expected=None, observed=tl.capture_typed_value(metrics),
                     cmp_op="none", verdict="PASS", decision="measured", reason=None,
                     refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)

    try:
        script = pinned_copy(work, script)
        changed_reader(script, emit)
        reader = Intake(script, REVISION)
        require(compiler.is_absolute() and "bin:compiler" in pins, "supply FPLINE_FA_COMPILER")
        binary = Executable(work, compiler, "compiler", os.environ.get("FPLINE_FA_COMPILER_BLAKE3"),
                            tl.blake3_file)
        rows = list(sources())
        start = time.monotonic_ns()
        result = binary.run(["fuel-activity"], work, encode(rows))
        elapsed = (time.monotonic_ns() - start) / 1e6
        require(result.returncode == 0, "fuel compiler failed")
        packet = json.loads(result.stdout, object_pairs_hook=unique)
        permuted = binary.run(["fuel-activity"], work, encode(rows[::-1]))
        require(permuted.returncode == 0 and permuted.stdout == result.stdout, "order-dependent activity")
        emit("compile", (result.args, result.returncode, elapsed), [6, 12],
             [len(packet["population"]), len(packet["legs"])], {})
        exercise(work, reader, control, key, packet, emit)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        reason = f"{type(exc).__name__}: {exc}"
        print(f"BD-1009 after {log.records[-1]['step']}: {reason}", file=sys.stderr)
        emit("interrupted", None, "complete", reason, {})
    report = log.finish_and_write(target or str(work / "bd1009.ndjson"))
    print(json.dumps({k: str(v) for k, v in report.items()}))
    return int(report["verdict"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
