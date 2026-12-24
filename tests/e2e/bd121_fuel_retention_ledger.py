"""Independent comparisons for BD-121's synthetic Form 2 service replay."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]


def amount(n):
    return {"numerator": str(n), "denominator": "1"}


def reviewed_checks(frames):
    data = frames["reviewed"]
    yield "review.reopen", frames["reviewed_reopen"] == data
    coverage = data["coverage"]
    one = {"numerator": 1, "denominator": 1}
    zero = {"numerator": 0, "denominator": 1}
    yield "review.denominator", (coverage["tariff_manifest"] == "verified_review"
                                 and coverage["captured"] == one
                                 and coverage["classified"] == coverage["non_in_kind_clause"] == zero
                                 and coverage["classified_by_mechanism"] == {
                                     "fixed_retention": zero, "tracker": zero, "mixed": zero}
                                 and coverage["unknown"] == {"no_operative_legal_fact": one})
    review = data["tariff_review"]
    evidence = review["filer_year"]
    row, = data["rows"]
    yield "review.scope", (review["scope"] == "capture_review_only"
                           and evidence["cid"] == data["system"] == "C001060"
                           and evidence["year"] == row["source"]["year"] == 2025
                           and evidence["disposition"] == "captured"
                           and row["tariff_basis"] == {"state": "unknown", "reason": "no_operative_legal_fact"}
                           and row["retained"] is row["rate_ref"] is row["true_up_posted"] is None
                           and row["annual"]["filed_difference"] == amount(2))
    before, after = evidence["clauses"]
    yield "review.amendment", (before["root"] == after["root"]
                               and before["raw_sha256"] == after["raw_sha256"]
                               and before["until"] == after["from"] == "2025-07-01"
                               and before["from"] == "2025-01-01" and after["until"] == "2026-01-01")
    for item, version, filing, change in ((before, "5.2.0", "62601", ""), (after, "5.3.0", "62602", "amended ")):
        clause = f"Shippers furnish compressor fuel & LAUF retention per {change}Rate Schedule FT-1."
        yield "review.span." + filing, (item["span_sha256"] == hashlib.sha256(clause.encode()).hexdigest()
                                       and item["version"] == version and item["filing_id"] == filing
                                       and item["tariff_id"] == "TRF-404" and item["record_id"] == "4001"
                                       and item["service"] == "FT-1" and item["basis"] == "receipt"
                                       and item["unit"] == "Dth" and clause not in json.dumps(data))


def checks(frames):
    yield from reviewed_checks(frames)
    first = frames["annual"]
    row, = first["rows"]
    source = row["source"]
    a = row["annual"]
    yield "reopen", first == frames["replay"]
    yield "identity", (source["cid"] == first["system"] == "C001060"
                       and source["year"] == 2025 and first["period"] == "2025"
                       and first["fuel_scope"] == "synthetic_replay"
                       and source["filing_id"] == "synthetic-fuel-4"
                       and first["full_census_conforms"] is False)
    names = [("fuel_used", "fuel", "Fuel", 20), ("retained_fuel", "rf", "ReceivedFuel", 13),
             ("retained_lauf", "rl", "ReceivedLauf", 6), ("lu", "32", "Lauf", -3)]
    ids = set()
    ranges = set()
    for key, line, local, n in names:
        term = a[key]
        point = term["coordinate"]
        start, end = point["byte_range"]
        yield "filed." + key, (term["state"] == "reported" and term["dth"] == amount(n)
                               and term["unit"] == "Dth"
                               and term["concept"] == ["urn:synthetic:cross-schedule", local]
                               and term["address"]["line"] == line and term["address"]["page"] == "520"
                               and term["context"] == point["context"] == "annual-system"
                               and point["document_sha256"] == source["source_sha256"]
                               and 0 <= start < end and term["fact_id"].startswith("ff_"))
        ids.add(term["fact_id"])
        ranges.add((start, end))
    yield "separate", (len(ids) == len(ranges) == len(names) and a["actual"] == row["actual"] == amount(17)
                       and a["filed_retained"] == amount(19) and a["filed_difference"] == amount(2)
                       and row["retained"] is None and row["rate_ref"] is None
                       and row["tracker_balance"] == {"state": "unknown"}
                       and row["tariff_basis"] == {"state": "unknown", "reason": "missing_clause"})
    yield "screen", (a["lauf_screen"] == "measurement_dominated"
                     and first["coverage"]["any_negative_lauf"] == {"numerator": 1, "denominator": 1})
    exception, = first["annual_exceptions"]
    yield "scope", (exception["difference"] == amount(2)
                    and exception["retained_scope"] == exception["actual_scope"] == source)
    month, = frames["month"]["rows"]
    yield "month", (frames["month"]["period"] == "2025-02" and month["annual"] == a and month["source"] == source
                    and month["basis_status"] == "missing_basis" and month["actual"] is None
                    and month["retained"] is None and month["determinant"] is None)
    partial, = frames["absent"]["rows"]
    b = partial["annual"]
    yield "absent", (b["retained_lauf"] == {"state": "absent"} and b["filed_difference"] is None
                     and b["filed_retained"] is None and b["retained_fuel"]["dth"] == amount(13)
                     and b["actual"] == amount(17) and not frames["absent"]["annual_exceptions"])


def main():
    daemon = os.environ["FPLINED_BIN"]
    candidate = os.environ.get("FPLINE_FUEL_REPLAY")
    pin = tl.blake3_file(daemon)
    inputs = {"bin:fplined": pin, "registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
              "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock"))}
    generator = ROOT / "crates/fpline-service/tests/filing_fuel/page520/retention.rs"
    inputs["fixtures"] = tl.blake3_file(candidate or str(generator))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-121", repo_root=str(ROOT), script_path=__file__,
                           build_profile="m0,m1", start_inputs=inputs, git_label=label,
                           replay_argv=["bash", "tests/e2e/bd121_fuel_retention_ledger.sh"])

    def record(step, ok, elapsed, execution=None):
        log.emit(step=step, gate="KA-MEAS-05", inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "spec:BD-121"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="measured" if ok else "indeterminate", reason=None if ok else step + " failed",
                 refusal=None, fault=None, exec_rec=execution, elapsed_ms=elapsed,
                 seed={"kind": "fixture", "value": "121"})

    try:
        proc, execution, elapsed = tl.run_binary("fplined", daemon, pin, ["--help"], str(ROOT))
        record("candidate", proc.returncode == 0 and "--filing-config" in proc.stderr
               and "--books-replay" in proc.stderr, elapsed, execution)
        if not log.step_fail and candidate is not None:
            start = time.monotonic_ns()
            raw = Path(candidate).read_bytes()
            if tl.blake3_bytes(raw) != inputs["fixtures"]:
                raise ValueError("replay changed")
            for step, passed in checks(json.loads(raw)):
                record(step, passed, (time.monotonic_ns() - start) / 1e6)
                start = time.monotonic_ns()
        elif not log.step_fail:
            record("replay.required", False, 0)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError, subprocess.SubprocessError) as error:
        print(f"replay.invalid: {error!r}", file=sys.stderr)
        record("replay.invalid", False, 0)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    if report["verdict"] != "PASS":
        # The Rust caller (filing_fuel/page520/retention.rs) shows only stderr when this exits nonzero.
        failed = [rec["step"] for rec in log.records
                  if rec.get("step") not in (None, "run.start", "run.end") and rec.get("verdict") != "PASS"]
        print("failed steps: " + (", ".join(failed) or "none recorded"), file=sys.stderr)
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
