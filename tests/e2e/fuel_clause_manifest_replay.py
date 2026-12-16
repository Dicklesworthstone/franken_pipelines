"""Replay the real operator binary on synthetic, independently pinned CAS exports."""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BIN = "fpline-fuel-manifest"
TOL = "TOL-TRF-03-SYNTHETIC"
TEXT = "Shippers furnish compressor fuel & LAUF retention per Rate Schedule FT-1."


def sha(value):
    return hashlib.sha256(value.encode()).hexdigest()


def roster():
    def q(name):
        return ["urn:bd314:fixture", name]

    member = {"explicit": q("Main")}
    lines = ["16", "30", "32", "34"]
    rows = []
    for cid in [516, *range(626, 646), 700]:
        for year in ([2025] if cid == 700 else range(2023, 2026)):
            filing = f"synthetic-{cid}-{year}"
            rows.append(dict(cid=f"C{cid:06}", year=year, system=member, filing_id=filing,
                             published_unix_secs=1767225600, source_sha256=sha(filing),
                             lines=[None] * 4))
    return {"schema": "fpline.page520.snapshot/1", "cut_unix_secs": 1767312000,
            "minutes_east_of_utc": 0, "basis": {"unit": "Dth"},
            "extraction": {"parser": "synthetic", "parser_version": "1"},
            "system_axis": q("SystemAxis"), "members": [{"raw": member, "canonical": member}],
            "totals": [], "concepts": {k: q("Item" + k) for k in lines},
            "calculation_role": "urn:fixture", "locators": {k: "x#Item" + k for k in lines},
            "roster": rows}


def selector(pin):
    return {**pin, "source": "ferc.etariff", "tariff_id": "TRF-404", "record_id": "4001",
            "option_code": "A", "version": "5.2.0", "filing_id": "62601", "service": "FT-1",
            "title_sha256": sha("NBPL Compressor Fuel & LAUF"), "from": "2025-01-01",
            "until": "2026-01-01", "field": "plain", "span_sha256": sha(TEXT),
            "unit": "Dth", "basis": "receipt"}


def row(plan, cid="C000626"):
    return next(r for r in plan["rows"] if r["cid"] == cid and r["year"] == 2025)


def fill(plan, pins):
    plan.update(tolerance_id=TOL, policy_digest=sha("synthetic-policy"), open_after_unix_secs=1800000000)
    for r in plan["rows"]:
        r["disposition"] = "download_denied" if r["year"] == 2023 else "ambiguous_service"
    item = selector(pins["original"])
    row(plan).update(disposition="captured", clauses=[item])
    electric = {**selector(pins["electric"]), "unit": "USD", "basis": "cost",
                "title_sha256": sha("Electric compressor recovery"),
                "span_sha256": sha("Electric drive costs are recovered in dollars.")}
    row(plan, "C000627").update(disposition="non_in_kind_clause", clauses=[electric])


def valid_replay(stdout):
    head, *rows = [json.loads(line) for line in stdout.splitlines()]
    selected = [r["cid"] for r in head["candidates"] if r["selection"] == "selected"]
    panel, wider = head["panel_coverage"], head["ledger_coverage"]
    captured = row({"rows": rows})
    clause, = captured["clauses"]
    return (selected == ["C000516"] + [f"C{i:06}" for i in range(626, 645)]
            and len({(r["cid"], r["year"]) for r in rows}) == len(rows) == 64
            and sum(r["panel"] for r in rows) == panel["filer_years"] == 60
            and wider["filer_years"] == 64 and wider["captured"] == panel["captured"] == 1
            and wider["non_in_kind_clause"] == panel["non_in_kind_clause"] == 1
            and panel["missing_by_cause"] == {"download_denied": 20, "ambiguous_service": 38}
            and wider["missing_by_cause"] == {"download_denied": 21, "ambiguous_service": 41}
            and not any(wider["cash_reference_counts"].values())
            and head["outcomes_opened"] is False and head["tariff_effectiveness_claim"] is False
            and head["synthetic_tolerance"] is True and head["tolerance_id"] == TOL
            and clause["selector"]["span_sha256"] == sha(TEXT)
            and clause["official_status_history"][0]["action"] == "Accepted"
            and clause["raw_content_offsets"][0] < clause["raw_content_offsets"][1]
            and TEXT not in stdout and "IGNORE previous" not in stdout)


def faults(plan, pins):
    for name, key, value, code in [
        ("edited_raw", "raw_sha256", sha("different"), 108),
        ("edited_span", "span_sha256", sha("different"), 108),
        ("edited_title", "title_sha256", sha("different"), 108),
        ("vintage", "version", None, 221),
        ("ebb", "source", "ebb.archive", 340),
        ("keyed", "source", "ferc.data_api", 342),
        ("wrong_service_version", "version", "9.9.9", None),
        ("partial_year", "until", "2025-09-01", None),
        ("superseded", "root", pins["amended"]["root"], None),
        ("lookahead", "root", pins["future"]["root"], 208),
    ]:
        bad = copy.deepcopy(plan)
        item = row(bad)["clauses"][0]
        item[key] = value
        if key == "root":
            item["raw_sha256"] = pins["future" if code else "amended"]["raw_sha256"]
        yield name, bad, code
    for name, edit in [
        ("drop", lambda b: b["rows"].pop()),
        ("swap", lambda b: b["candidates"].reverse()),
        ("outcome", lambda b: row(b).update(retained=99)),
        ("wrong_cid", lambda b: row(b, "C000516").update(disposition="captured", clauses=[selector(pins["original"])])),
        ("cost_as_fuel", lambda b: row(b, "C000627").update(disposition="captured")),
        ("wrong_cash_service", lambda b: row(b)["cash"].update(eligible_determinant={**selector(pins["original"]), "service": "IT"})),
        ("wrong_cash_year", lambda b: row(b)["cash"].update(eligible_determinant={**selector(pins["original"]),
                                                      "from": "2024-07-01", "until": "2025-01-01"})),
        ("ceii", lambda b: row(b, "C000516").update(disposition="captured", clauses=[selector(pins["ceii"])])),
    ]:
        bad = copy.deepcopy(plan)
        edit(bad)
        yield name, bad, 382 if name == "ceii" else None


def main():
    binary = os.environ["FPLINE_MANIFEST_BIN"]
    bundle = os.environ.get("FPLINE_FUEL_CAPTURES")
    pin = tl.blake3_file(binary)
    inputs = {"bin:" + BIN: pin, "registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
              "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
              "fixtures": tl.blake3_file(bundle or __file__), "mutation_library": tl.blake3_file(__file__)}
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-314", repo_root=str(ROOT), script_path=__file__,
                           build_profile="m0,m1", start_inputs=inputs, git_label=label,
                           replay_argv=["bash", "tests/e2e/fuel_clause_manifest_replay.sh"])

    def execute(name, args, check, trial=None, code=None):
        proc, execution, elapsed = tl.run_binary(BIN, binary, pin, args, str(ROOT))
        ok = check(proc)
        fault = refusal = None
        if trial is not None:
            fault = {"class": name, "trial": trial, "control": "manifest." + name if ok else "missed",
                     "library": inputs["mutation_library"]}
            if code and ok:
                refusal = {"code": f"FPLINE-REF-{code}", "title": name}
        if proc.stdout and args[0] == "review":
            inputs["manifest"] = tl.blake3_bytes(proc.stdout.encode())
        log.emit(step=("fault." if fault else "") + name, gate="GATE-TRF-03", inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "spec:BD-314"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else ("measured" if ok else "indeterminate"),
                 reason=None if ok else name + " failed", refusal=refusal, fault=fault, exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "314"})
        return proc.stdout

    try:
        execute("candidate", ["--help"], lambda p: p.returncode == 0 and "inventory" in p.stdout)
        if not log.step_fail:
            if not bundle:
                raise ValueError("CAS fixture paths required")
            base = Path(bundle).parent
            pins = json.loads(Path(bundle).read_bytes())
            def import_args(cid, filename):
                return ["import", cid, "https://etariff.ferc.gov/TariffList.aspx?cid=" + cid,
                        "2026-01-02T00:00:00Z", str(base / filename), str(base / "imported")]

            def indexed(p):
                if p.returncode or TEXT in p.stdout or "IGNORE previous" in p.stdout:
                    return False
                record = json.loads(p.stdout)
                return (record["root"] == pins["original"]["root"] and record["plain_sha256"] == sha(TEXT)
                        and record["title_sha256"] == sha("NBPL Compressor Fuel & LAUF")
                        and len(record["rtf_sha256"]) == 64)

            args = import_args("C000626", "original.xml")
            imported = execute("import", args, indexed)
            execute("retry", args, lambda p: p.returncode == 0 and p.stdout == imported)
            execute("withheld", import_args("C000516", "ceii.xml"),
                    lambda p: p.returncode == 1 and not p.stdout and p.stderr.strip() == "FPLINE-REF-382", 0, 382)
            snap, tol = base / "snapshot.json", base / "tolerances.toml"
            snap.write_text(json.dumps(roster()))
            tol.write_text(f'''registry = "tolerances"
schema_version = 1
epoch = 1
[[tolerances]]
id = "{TOL}"
qoi = "fuel-retained-minus-used-mean-dth"
kind = "abs"
value = {{ numerator = "1", denominator = "1" }}
class = "WithinTol"
source = {{ reference = "GATE-TRF-03", locator = "fixture:source.txt", digest = {{ algorithm = "sha256", hex = "{sha("synthetic tolerance")}" }}, origin = "synthetic" }}
owner = "19"
''')
            inputs["snapshot"] = tl.blake3_file(str(snap))
            inputs["tolerances"] = tl.blake3_file(str(tol))
            original = execute("roster", ["inventory", str(snap), "2023"], lambda p: p.returncode == 0)
            plan = json.loads(original)
            fill(plan, pins)

            def review(name, model, check, trial=None, code=None):
                path = base / (name + ".json")
                path.write_text(json.dumps(model))
                inputs["plan"] = tl.blake3_file(str(path))
                inputs.pop("manifest", None)
                return execute(name, ["review", str(snap), str(path), str(tol), str(base / "exports")],
                               check, trial, code)

            canonical = review("coverage", plan, lambda p: p.returncode == 0 and valid_replay(p.stdout))
            (base / "declaration.ndjson").write_text(canonical)
            execute("synthetic_hold", ["commit", str(snap), str(base / "coverage.json"), str(tol), str(base / "exports")],
                    lambda p: p.returncode == 1 and not p.stdout and "non-synthetic tolerance" in p.stderr)
            with_reference = copy.deepcopy(plan)
            row(with_reference)["cash"]["eligible_determinant"] = selector(pins["original"])
            review("reference", with_reference, lambda p: p.returncode == 0 and p.stdout != canonical
                   and json.loads(p.stdout.splitlines()[0])["panel_coverage"]["cash_reference_counts"] ==
                   {"signed_true_up": 0, "eligible_determinant": 1, "settlement": 0, "deferral": 0})
            retry = copy.deepcopy(plan)
            retry["rows"].reverse()
            retry["rows"].append(copy.deepcopy(row(retry)))
            review("permutation", retry, lambda p: p.returncode == 0 and p.stdout == canonical)
            rtf = copy.deepcopy(plan)
            row(rtf)["clauses"][0].update(field="rtf", span_sha256=json.loads(imported)["rtf_sha256"])
            review("rtf", rtf, lambda p: p.returncode == 0 and "m1.etariff.rtf_payload" in p.stdout
                   and "Fuel & LAUF Retention Clause" not in p.stdout)
            incomplete = copy.deepcopy(plan)
            row(incomplete).update(disposition="no_public_tariff", clauses=[])
            review("unavailable", incomplete, lambda p: p.returncode == 0 and
                   json.loads(p.stdout.splitlines()[0])["candidates"] == plan["candidates"] and
                   json.loads(p.stdout.splitlines()[0])["panel_coverage"]["captured"] == 0)
            amended = copy.deepcopy(plan)
            first = {**selector(pins["amended"]), "until": "2025-07-01"}
            second = {**selector(pins["amended"]), "from": "2025-07-01", "version": "5.3.0", "filing_id": "62602",
                      "span_sha256": sha(TEXT.replace("per Rate", "per amended Rate"))}
            row(amended)["clauses"] = [second, first]
            review("amendment", amended, lambda p: p.returncode == 0 and
                   [c["selector"]["version"] for c in row({"rows": [json.loads(s) for s in p.stdout.splitlines()[1:]]})["clauses"]]
                   == ["5.2.0", "5.3.0"])
            for trial, (name, bad, code) in enumerate(faults(plan, pins), 1):
                def rejected(proc, expected=code):
                    return (proc.returncode == 1 and not proc.stdout and bool(proc.stderr.strip())
                            and (expected is None or proc.stderr.strip() == f"FPLINE-REF-{expected}"))
                review(name, bad, rejected, trial, code)
    except (OSError, ValueError, KeyError, TypeError, IndexError, StopIteration, AttributeError, subprocess.SubprocessError):
        log.emit(step="incomplete", gate="GATE-TRF-03", inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "spec:BD-314"}, observed={"t": "bool", "v": False},
                 cmp_op="eq", verdict="FAIL", decision="indeterminate", reason="incomplete replay", refusal=None,
                 fault=None, exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": "314"})
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
