"""BD-411. Work out from the regulator's own bytes what KA-DATA-02 says about every row, then compare the product.

Nothing here takes an expected figure from the product. The pinned files are read with Python's csv module and exact
fractions. Agreement only shows that the regulator derives energy from volume with a fixed factor; it is no evidence of
heat content. The later release and the one-row file used below are made up, and say so.
"""
from concurrent.futures import ThreadPoolExecutor
import csv
import datetime as dt
from decimal import Context, Decimal
from fractions import Fraction
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import tomllib

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "fixtures/oracles/cer-energy"
SCRIPT = "tests/e2e/bd411_cer_energy_replay.sh"
TOLERANCE = "TOL-DATA-02-ENERGY"
VOLUME, ENERGY = "Throughput (1000 m3/d)", "Throughput (GJ/d)"
KEY = ("Key Point", "Direction Of Flow", "Trade Type")
HOUR = 3600


def unix(stamp):
    return int(dt.datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%S%z").timestamp())


def digest(lines):
    return "sha256:" + hashlib.sha256("\n".join(lines).encode()).hexdigest()


def table(raw):
    """Every data record of a file, numbered from one."""
    return list(enumerate(csv.DictReader(io.StringIO(raw.decode("utf-8-sig"), newline="")), 1))


def select(rows, case):
    return [(n, r) for n, r in rows if tuple(r[k] for k in KEY) == (case["point"], case["direction"], case["trade"])]


def judge(case, number, row, listed):
    """The finding the gate's rule gives one row, and the number behind it."""
    if [row["Date"], number] in listed:
        return "listed", ""
    if not (row[VOLUME] and row[ENERGY]):
        return "blank", ""
    volume, energy = Fraction(row[VOLUME]), Fraction(row[ENERGY])
    if case["basis"] is None:
        heat = energy / volume if volume else None
        return "daily", "" if heat is None else f"{heat.numerator}/{heat.denominator}"
    delta = energy - volume * Fraction(case["basis"])
    return "within" if abs(delta) <= Fraction(1, 100) else "outside", f"{delta.numerator}/{delta.denominator}"


def lines_of(case, rows, listed=()):
    """What the reader must print for a series: its rows in file order, with the file's own number tokens."""
    return [",".join((case["id"], str(n), r["Date"], r[VOLUME], r[ENERGY], *judge(case, n, r, listed)))
            for n, r in select(rows, case)]


def tokens(lines):
    return [line.rsplit(",", 2)[0] for line in lines]


def findings(lines):
    return {kind: sum(line.split(",")[5] == kind for line in lines)
            for kind in ("within", "outside", "listed", "daily", "blank")}


def worst(lines):
    return max((abs(Fraction(line.rsplit(",", 1)[1])) for line in lines if line.split(",")[5] in ("within", "outside")),
               default=None)


def unlisted(lines, listed):
    """Rows a run treated as exceptions although the frozen list does not hold them."""
    allowed = {date for date, _ in listed}
    return [line.split(",")[2] for line in lines if line.split(",")[5] == "listed" and line.split(",")[2] not in allowed]


def differing(expected, observed):
    """Gas days on which the reader's number tokens are not the file's."""
    return [a.split(",")[2] for a, b in zip(tokens(expected), tokens(observed), strict=True) if a != b]


def source_problems(cases):
    """Pinned files that are not the recorded bytes, and dictionary lines that no longer state the units."""
    bad, texts = [], {}
    for row in cases["sources"]:
        raw = (PACK / "sources" / row["file"]).read_bytes()
        raw = gzip.decompress(raw) if row["file"].endswith(".gz") else raw
        texts[row["id"]] = raw
        if (len(raw), hashlib.sha256(raw).hexdigest()) != (row["bytes"], row["sha256"]):
            bad.append(row["id"])
    stated = texts["dictionary"].decode("utf-8-sig")
    bad += [name for name, unit in cases["units"].items()
            if not any(name in line and unit in line for line in stated.splitlines())]
    return bad, texts


def roles(cases, tables):
    """Each series of the three files with its role, its days, and the days without flow or without figures."""
    seen = {}
    for source, rows in tables.items():
        for n, r in rows:
            seen.setdefault((source, *(r[k] for k in KEY)), []).append((n, r))
    found = dict(series={}, outside_the_gate=[])
    for case in cases["series"]:
        rows = seen.pop((case["source"], case["point"], case["direction"], case["trade"]), [])
        days = [r["Date"] for _, r in rows]
        first, last = dt.date.fromisoformat(days[0]), dt.date.fromisoformat(days[-1])
        calendar = [str(first + dt.timedelta(days=i)) for i in range((last - first).days + 1)]
        found["series"][case["id"]] = dict(
            rows=len(rows), first=days[0], last=days[-1], every_day_once=days == calendar,
            zero_volume=[r["Date"] for _, r in rows if r[VOLUME] and not Fraction(r[VOLUME])],
            blank=[r["Date"] for _, r in rows if not (r[VOLUME] and r[ENERGY])])
    found["outside_the_gate"] = [[*key, len(rows)] for key, rows in sorted(seen.items())]
    return found


def reader():
    if os.environ.get("XTASK_BIN") == "/usr/bin/false" and "BD411_PROBE" not in os.environ:
        return "/usr/bin/false", True
    parent = cargo_parent.executable()
    if (parent != Path(os.environ["BD411_PROBE"]) or not cargo_parent.profile_dir(parent)
            or not parent.name.startswith("e2e_bd_411-")):
        raise ValueError("run this through its cargo test, crates/fpline-coupon/tests/e2e_bd_411.rs")
    return str(parent), False


def main():
    probe, smoke = reader()
    cases = json.loads((PACK / "cases.json").read_bytes())
    by_id = {case["id"]: case for case in cases["series"]}
    listed = cases["listed_exceptions"]["rows"]
    late = cases["unruled_rows"]
    refusals = {row["id"]: row["name"] for row in tomllib.loads((ROOT / "registries/refusals.toml").read_text())["refusal"]}
    binary = tl.blake3_file(probe)
    library = {} if smoke else json.loads(os.environ["BD411_LIBRARY"])
    paths = {"fixtures": PACK / "cases.json", "registry": ROOT / "registries/gates.toml",
             "tolerances": ROOT / "registries/tolerances.toml", "stack_lock": ROOT / "franken-stack.lock",
             "script": ROOT / SCRIPT, "driver": __file__, "cargo_parent": cargo_parent.__file__}
    pins = {name: tl.blake3_file(str(path)) for name, path in paths.items()}
    pins["bin:reader"] = binary
    pins["mutation_library"] = library.get("library_digest", pins["fixtures"])
    if not smoke:
        pins["mutation_cas"] = "blake3:" + os.environ["BD411_LIBRARY_ROOT"]
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter("BD-411", str(ROOT), __file__, "integration", pins, label, replay_argv=["bash", SCRIPT])
    ran, faults = set(), set()

    def ask(request):
        args = ["--ignored", "--exact", "replay_reader", "--nocapture", "--test-threads=1"]
        began = time.monotonic()
        run = subprocess.run([probe, *args], input=json.dumps(request).encode(), capture_output=True, check=False,
                             timeout=300)
        said = run.stdout.decode().splitlines()
        answers = [line.split("BD411_JSON:", 1)[1] for line in said if "BD411_JSON:" in line]
        rows = [line.split("BD411_ROW:", 1)[1] for line in said if "BD411_ROW:" in line]
        if run.returncode or len(answers) != 1:
            print(run.stderr.decode(errors="replace")[-2000:], file=sys.stderr)
        answer = json.loads(answers[0]) if len(answers) == 1 else dict(no_answer=run.returncode)
        rc = run.returncode
        return answer, rows, dict(
            bin="reader", bin_digest=binary, argv=["reader", *args], env={}, exit=rc if rc >= 0 else None,
            signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal", envelope_digest=None,
            envelope_event=None, anchor_before=None, anchor_after=None, certs=[]), (time.monotonic() - began) * 1000

    def record(step, expected, observed, execution=None, control=None, refusal=None, elapsed=0.0):
        ok = observed == expected
        ran.update([step] if execution else [])
        fault, decision = None, "measured"
        if control:
            faults.add(step)
            decision = "caught" if ok else "missed"
            fault = {"library": pins["mutation_library"], "class": step.removeprefix("fault."),
                     "control": control if ok else "missed", "trial": 0}
        writer.emit(step=step, gate="KA-DATA-02", inputs={"fixtures": pins["fixtures"]},
                    expected=dict(tl.capture_typed_value(expected), src="fixture:cer-energy/cases.json"),
                    observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                    decision=decision, reason=None if ok else step + " differs from the pinned expectation",
                    refusal=refusal if ok else None, fault=fault, exec_rec=execution, elapsed_ms=elapsed)
        if not ok:
            print(f"{step}: expected {expected}, observed {observed}"[:3000], file=sys.stderr)

    # 1. The pinned evidence, before the product is asked anything.
    problems, raw = source_problems(cases)
    record("oracle.sources", [], problems)
    tables = {name: table(raw[name]) for name in ("foothills", "tcpl_mainline", "alliance")}
    facts = ("rows", "first", "last", "zero_volume", "blank")
    record("oracle.roles", dict(series={c["id"]: dict({k: c[k] for k in facts}, every_day_once=True) for c in cases["series"]},
                                outside_the_gate=cases["outside_the_gate"]), roles(cases, tables))
    expected = {c["id"]: lines_of(c, tables[c["source"]], listed if c["id"] == "monchy" else ()) for c in cases["series"]}
    plain = lines_of(by_id["monchy"], tables["foothills"])
    stuck = [line.split(",") for line in plain if line.split(",")[5] == "outside" and line.split(",")[2] < late["first"]]
    record("oracle.exceptions_2020", dict(rows=listed, energy=[cases["listed_exceptions"]["energy"]]),
           dict(rows=[[row[2], int(row[1])] for row in stuck], energy=sorted({row[4] for row in stuck})))
    whole = {}
    for ident in late["outside"]:
        rows = [line.split(",") for line in expected[ident] if line.split(",")[2] >= late["first"]]
        whole[ident] = dict(
            first=rows[0][2], last=rows[-1][2], whole_numbers=all(Fraction(v).denominator == 1 for r in rows for v in r[3:5]),
            outside=sum(r[5] == "outside" for r in rows), inside=[r[2] for r in rows if r[5] == "within"],
            within_rounding=all(abs(Fraction(r[6])) <= Fraction(late["bound_gj_per_day"]) for r in rows))
    record("oracle.whole_numbers_2026",
           {ident: dict(first=late["first"], last=late["last"], whole_numbers=True, outside=late["outside"][ident],
                        inside=late["inside"][ident], within_rounding=True) for ident in late["outside"]}, whole)
    row = next(r for r in tomllib.loads(paths["tolerances"].read_text())["tolerances"] if r["id"] == TOLERANCE)
    record("oracle.tolerance", dict(value=cases["tolerance_gj_per_day"], source=hashlib.sha256(paths["fixtures"].read_bytes()).hexdigest()),
           dict(value=f"{Fraction(int(row['value']['numerator']), int(row['value']['denominator'])):.2f}",
                source=row["source"]["digest"]["hex"]))

    # 2. The same bytes through the product's reader, every file twice.
    with tempfile.TemporaryDirectory(prefix="bd411-", dir=os.environ.get("BIG_SCRATCH")) as scratch:
        times = {row["id"]: row for row in cases["sources"]}

        def vintage(name, data, claimed=None, revision=1, modified=None, captured=None, origin="foothills"):
            path = Path(scratch) / f"{name}.csv"
            path.write_bytes(data)
            return dict(path=str(path), sha256=claimed or hashlib.sha256(data).hexdigest(), revision=revision,
                        modified=modified or unix(times[origin]["last_modified"]),
                        captured=captured or unix(times[origin]["captured_at"]))

        def series(ident, rows, **change):
            case = by_id[ident]
            first = select(rows, case)[0][1]
            return dict(dict(id=ident, company=first["Company"], pipeline=first["Pipeline"], point=case["point"],
                             direction=case["direction"], trade=case["trade"], basis=case["basis"],
                             listed=listed if ident == "monchy" else []), **change)

        original = {name: vintage(name, raw[name], origin=name) for name in tables}
        reads = {name: dict(mode="heat", vintages=[original[name]],
                            series=[series(c["id"], tables[name]) for c in cases["series"] if c["source"] == name])
                 for name in tables}
        with ThreadPoolExecutor(3) as pool:
            first, second = (list(pool.map(ask, reads.values())) for _ in range(2))
        seen = {ident: [] for ident in by_id}
        for name, (answer, rows, execution, elapsed), again in zip(reads, first, second, strict=True):
            wanted = [line for c in cases["series"] if c["source"] == name for line in expected[c["id"]]]
            # The figures the reader took from the file must be the file's own, before any tolerance is applied.
            record(f"exec.read_{name}", dict(records=len(tables[name]), tokens=digest(tokens(wanted))),
                   dict(records=answer.get("rows"), tokens=digest(tokens(rows))), execution, elapsed=elapsed)
            # A second run gives the same snapshot and the same findings, and those are the rows worked out here.
            record(f"exec.reread_{name}", dict(same_snapshot=True, rows=digest(wanted)),
                   dict(same_snapshot="snapshot" in answer and again[0] == answer, rows=digest(again[1])), again[2],
                   elapsed=again[3])
            for line in rows:
                seen[line.split(",", 1)[0]].append(line)
        for ident, wanted in expected.items():
            record(f"compare.{ident}", dict(findings(wanted), rows=digest(wanted)),
                   dict(findings(seen[ident]), rows=digest(seen[ident])))

        # 3. The gate's own rule over every row that is not listed. It is reported as it is.
        compared = [line for ident in ("emerson_i", "kingsgate", "monchy") for line in seen[ident]]
        missed = [line.split(",") for line in compared if line.split(",")[5] == "outside"]
        far = worst(compared)
        if far is None:
            writer.emit(step="gate.ka_data_02", gate="KA-DATA-02", inputs={"fixtures": pins["fixtures"]}, expected=None,
                        observed=tl.capture_typed_value(None), cmp_op="none", verdict="NOT-RUN", decision="none",
                        reason="the reader returned no rows", refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
        else:
            total = findings(compared)
            reason = None if not missed else (
                f"{len(missed)} of {total['within'] + total['outside']} unlisted rows are more than 0.01 GJ/d away, from "
                f"{min(r[2] for r in missed)} to {max(r[2] for r in missed)}; the largest difference is {float(far):g} GJ/d")
            writer.emit(step="gate.ka_data_02", gate="KA-DATA-02", inputs={"fixtures": pins["fixtures"]},
                        expected=dict(tl.typed_f64(Fraction(0)), src="spec:KA-DATA-02"), observed=tl.typed_f64(far),
                        cmp_op="tol", tolerance_id=TOLERANCE, verdict="FAIL" if missed else "PASS", decision="measured",
                        reason=reason, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)

        # 4. Row order, and a later release that is made up: one old figure changed and one gas day added.
        body = raw["foothills"]
        head, *data = body.decode("utf-8-sig").splitlines(keepends=True)
        mark = b"\xef\xbb\xbf" if body.startswith(b"\xef\xbb\xbf") else b""

        def build(rows):
            return mark + "".join([head, *rows]).encode()

        backwards = table(build(reversed(data)))
        turned = [[date, len(data) + 1 - n] for date, n in listed]
        case = by_id["monchy"]
        answer, rows, execution, elapsed = ask(dict(
            mode="heat", vintages=[vintage("backwards", build(reversed(data)))],
            series=[series("monchy", backwards, listed=turned)]))

        def by_day(lines):
            return sorted(",".join(line.split(",")[2:]) for line in lines)

        record("exec.permuted", digest(by_day(expected["monchy"])), digest(by_day(rows)), execution, elapsed=elapsed)
        day, place = "2020-05-01", next(i for i, line in enumerate(data) if line.startswith("2020-05-01,") and ",Monchy," in line)
        old = data[place]
        token = old.rstrip("\r\n").rsplit(",", 1)[1]
        added = next(line for line in reversed(data) if ",Monchy," in line).replace("2026-09-30,30,9,2026", "2026-10-01,1,10,2026")
        newer = build([*data[:place], old.replace("," + token, ",1" + token), *data[place + 1:], added])
        taken = unix(times["foothills"]["captured_at"])
        later = vintage("later", newer, revision=2, modified=taken + HOUR, captured=taken + 2 * HOUR)
        view = dict(mode="as_of", series=[series("monchy", tables["foothills"])], sequence=2)
        alone, rows, execution, elapsed = ask(dict(view, vintages=[original["foothills"]], cut=taken + HOUR))
        pinned = dict(source=times["foothills"]["sha256"], tokens=digest(tokens(expected["monchy"])))
        record("exec.as_of_alone", pinned, dict(source=alone.get("source"), tokens=digest(tokens(rows))), execution, elapsed=elapsed)
        for step, order, moment in (("before", [original["foothills"], later], taken + HOUR),
                                    ("reversed", [later, original["foothills"]], taken + HOUR),
                                    ("after", [original["foothills"], later], taken + 3 * HOUR)):
            answer, rows, execution, elapsed = ask(dict(view, vintages=order, cut=moment))
            if step == "after":
                wanted = dict(source=later["sha256"], tokens=digest(tokens(lines_of(case, table(newer)))), same_series=False)
            else:
                wanted = dict(pinned, same_series=True)
            record(f"exec.as_of_{step}", wanted,
                   dict(source=answer.get("source"), tokens=digest(tokens(rows)),
                        same_series=bool(alone.get("series")) and answer.get("series") == alone.get("series")),
                   execution, elapsed=elapsed)

        # 5. Faults in the evidence and in the request.
        window = dict(mode="coverage", series=[series("monchy", tables["foothills"])], start="2020-03-01", end="2020-10-01",
                      exact=None, sequence=2, cut=taken + HOUR)
        days = (dt.date(2020, 10, 1) - dt.date(2020, 3, 1)).days

        def fault(step, control, request, wanted, code=None):
            answer, _, execution, elapsed = ask(request)
            if code:
                wanted = dict(error=wanted, code=code)
            record(step, wanted, answer, execution, control=control, elapsed=elapsed,
                   refusal=dict(code=f"FPLINE-REF-{code}", title=refusals[f"FPLINE-REF-{code}"]) if code else None)

        fault("exec.day_coverage", None, dict(window, vintages=[original["foothills"]]), dict(complete=days, gaps=[]))
        fault("fault.omitted_row", "day_coverage",
              dict(window, vintages=[vintage("omitted", build([*data[:place], *data[place + 1:]]))]),
              dict(complete=days - 1, gaps=[[day, "missing", []]]))
        fault("fault.duplicate_day", "day_coverage",
              dict(window, vintages=[vintage("doubled", build([*data[:place], old, *data[place:]]))]),
              dict(complete=days - 1, gaps=[[day, "duplicate", [place + 1, place + 2]]]))
        spoiled = bytearray(body)
        spoiled[body.index(old.encode()) + len(old.rstrip("\r\n")) - 1] ^= 1
        fault("fault.raw_byte_changed", "source_digest",
              dict(reads["foothills"], vintages=[vintage("spoiled", bytes(spoiled), claimed=times["foothills"]["sha256"])]),
              "DigestMismatch", 247)
        fault("fault.unmatched_point", "series_key",
              dict(reads["foothills"], series=[series("monchy", tables["foothills"], point="Monchy West", listed=[])]),
              "NoObservation", 201)
        fault("fault.post_cut_vintage", "availability_cut",
              dict(window, vintages=[original["foothills"], later], exact=dict(revision=2, sha256=later["sha256"])),
              "AvailabilityLookahead", 208)
        moved = [[listed[0][0], listed[0][1] + 1], *listed[1:]]
        fault("fault.misdated_exception", "exact_row",
              dict(reads["foothills"], series=[series("monchy", tables["foothills"], listed=moved)]),
              dict(error="InvalidHeatBasis", code=None))
        extra = next(n for n, r in select(tables["foothills"], case) if r["Date"] == late["first"])
        _, rows, execution, elapsed = ask(dict(reads["foothills"], series=[
            series("monchy", tables["foothills"], listed=[*listed, [late["first"], extra]])]))
        record("fault.unlisted_exception", [late["first"]], unlisted(rows, listed), execution, control="frozen_membership",
               elapsed=elapsed)

        # 6. A made-up row whose reported energy is not the product of its volume and the factor.
        row = dict(Date="2026-01-01", Company="Synthetic company", Pipeline="Synthetic pipeline")
        one = (head + "2026-01-01,1,1,2026,Synthetic company,Synthetic pipeline,Emerson I,49,-100,south,export,100,2,75.005\r\n").encode()
        wanted = lines_of(by_id["emerson_i"], table(one))
        _, rows, execution, elapsed = ask(dict(mode="heat", vintages=[vintage("one", one)], series=[
            series("emerson_i", tables["tcpl_mainline"], company=row["Company"], pipeline=row["Pipeline"])]))
        record("exec.reported_energy", [wanted, ["within"]], [rows, [line.split(",")[5] for line in rows]], execution, elapsed=elapsed)
        recalculated = [line.replace(",75.005,", ",75.000,").replace(",1/200", ",0/1") for line in wanted]
        record("fault.recalculated_energy", dict(differs=[row["Date"]], outside_tolerance=0),
               dict(differs=differing(wanted, recalculated), outside_tolerance=findings(recalculated)["outside"]),
               control="exact_token")

    # 7. One line for every expected row, with what the reader said about it.
    exact = Context(prec=80)
    out = io.StringIO()
    sheet = csv.writer(out, lineterminator="\n")
    sheet.writerow("series source_sha256 gas_day record volume energy reader_volume reader_energy basis delta_gj result".split())
    for ident, wanted in expected.items():
        case, answers = by_id[ident], {line.split(",")[1]: line.split(",") for line in seen[ident]}
        for line in wanted:
            want = line.split(",")
            got = answers.get(want[1], [""] * 7)
            delta = ""
            if case["basis"] and want[3] and want[4]:
                delta = f"{exact.fma(Decimal(want[3]), -Decimal(case['basis']), Decimal(want[4])).normalize(exact):f}"
            sheet.writerow([ident, times[case["source"]]["sha256"], want[2], want[1], want[3], want[4], got[3], got[4],
                            case["basis"] or "daily", delta, got[5] or "not_read"])
    witness = out.getvalue().encode()
    if "BD411_WITNESS" in os.environ:
        Path(os.environ["BD411_WITNESS"]).write_bytes(witness)

    output = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd411-", dir=os.environ.get("BIG_SCRATCH"))) / "replay.ndjson")
    report = writer.finish_and_write(output)
    if not smoke:
        tl.validate_log_bytes(Path(output).read_bytes(), expected_bead="BD-411",
                              expected_bin_digests={"reader": binary}, log_path=output, fault_library=library,
                              require_exec_steps=ran, require_fault_steps=faults)
    report["witness_sha256"] = hashlib.sha256(witness).hexdigest()
    report["crash_pack"] = tl.crash_pack_path(output, writer.run_id)
    print(json.dumps({key: str(value) for key, value in report.items()}))
    return int(report["verdict"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
