"""Replay an archived Page 700 staging probe. Only an explicit --synthetic builds inputs."""
import argparse
from collections import Counter
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tests/e2e"), str(ROOT / "tests/scripts")]
import testlog_v1 as tl
from test_bd075_cos_staging_probe import build_db

PROBE = ROOT / "scripts/bd075_cos_staging_probe.py"
HISTORY = {"2023": (176, 141), "2024": (171, 135), "2025": (169, 145)}
CONTROLS = {"wrong_db_digest": "sha256_mismatch", "trailing_incomplete": "keep_complete",
            "cross_year_duration": "reject_cross_year"}
LIBRARY = tl.blake3_bytes(tl.canonical_json(CONTROLS).encode())


def sha(path):
    with path.open("rb") as stream:
        h = hashlib.sha256()
        for data in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(data)
        return h.hexdigest()


def fixture(path):
    """Three annual populations. The last record is not the last eligible one."""
    duration, instant, expected = [], [], {}
    for year, size in zip(HISTORY, (180, 175, 170), strict=True):
        date = year + "-12-31"
        publication = str(int(year) + 1) + "-04-16T14:00:00Z"
        winners = []
        for i in range(1, size + 1):
            cid = f"C{i:06d}"
            # The six components sum to 34,500,000 USD plus the CID offset.
            for suffix, delta in (("a", 0), ("b", (i % 5) - 2)):
                key = (cid, f"annual_{year}_{suffix}", publication)
                duration.append((*key, year + "-01-01", date, str(20_000_000+i), "4000000",
                                 "150000", "-150000", "8500000", "2000000", str(34_500_000+i-delta)))
                instant.append((*key, date, "150000000"))
            winners.append(dict(entity_id=cid, filing_name=key[1], publication_time=publication,
                                residual_usd=str(delta), within_1_usd=abs(delta) <= 1))
        expected[year] = winners
        later = ("C000001", f"amended_{year}", str(int(year) + 1) + "-05-01T00:00:00Z")
        duration.append((*later, year + "-01-01", date, "1", "2", "3", "4", "5", None, "15"))
        instant.append((*later, date, "150000000"))
        mixed = ("C900001", f"partial_{year}", publication)
        duration.append((*mixed, str(int(year)-1) + "-07-01", date, "1", "2", "3", "4", "5", "6", "21"))
        instant.append((*mixed, date, "150000000"))
    return build_db(str(path), duration, instant), expected


def check(ok, message):
    if not ok:
        raise ValueError(message)


def inspect(report, expected):
    counts = {}
    check(set(report["years"]) == set(HISTORY), "wrong reporting years")
    for year, (old_total, old_within) in HISTORY.items():
        group = report["years"][year]
        keys = group["selected_keys"]
        ids = [r["entity_id"] for r in keys]
        check(ids == sorted(set(ids)), f"{year} duplicate or unordered CIDs")
        if expected is not None:
            check(ids == [r["entity_id"] for r in expected[year]], f"{year} selected CID population changed")
            for actual, wanted in zip(keys, expected[year], strict=True):
                for field, value in wanted.items():
                    check(actual[field] == value, f"{year} {wanted['entity_id']} wrong {field}")
        flags = [abs(Fraction(r["residual_usd"])) <= 1 for r in keys]
        check(all(r["within_1_usd"] is flag for r, flag in zip(keys, flags, strict=True)),
              f"{year} incorrect one-dollar boundary")
        n, hits = len(keys), sum(flags)
        check((n, hits) == (group["complete_cid_count"], group["within_1_usd_count"])
              and group["meets_gate_trf_01_95pct_diagnostic"] is (n > 0 and hits*100 >= n*95),
              f"{year} wrong denominator")
        check(report["historical_f71_hypotheses"][year] ==
              dict(complete_cids=old_total, within_1_usd=old_within, status="HYP")
              and group["diff_vs_f71_hyp"] == dict(complete_cids_delta=n-old_total,
                                                  within_1_usd_delta=hits-old_within),
              f"{year} wrong historical comparison")
        counts[year] = dict(complete=n, within=hits, delta=n-old_total, within_delta=hits-old_within)
    return counts


def main():
    p = argparse.ArgumentParser(description=__doc__)
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument("--synthetic", action="store_true")
    source.add_argument("--sqlite", type=Path)
    p.add_argument("--release-tag")
    p.add_argument("--expected-sqlite-sha256")
    args = p.parse_args()
    if args.synthetic and (args.release_tag or args.expected_sqlite_sha256):
        p.error("synthetic and external pins cannot be combined")
    if args.sqlite and not (args.release_tag and args.expected_sqlite_sha256):
        p.error("external input needs both the release and SQLite digest")
    log_path = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with log_path.open("xb"):
        pass
    work = Path(tempfile.mkdtemp(prefix="bd075-", dir=log_path.parent))
    control = work / "population.sqlite"
    control_pin, expected = fixture(control)
    db = control if args.synthetic else args.sqlite.resolve(strict=True)
    pin = control_pin if args.synthetic else args.expected_sqlite_sha256.lower().removeprefix("sha256:")
    release = "v2026.11.0" if args.synthetic else args.release_tag
    label = "synthetic_unit_fixture" if args.synthetic else "live_pinned_pudl"
    python = Path(sys.executable).resolve()
    pins = {"bin:python3": tl.blake3_file(str(python)), "script": "sha256:" + sha(PROBE),
            "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
            "registry": tl.blake3_file(str(ROOT / "registries/sources.toml")),
            "fixtures": "sha256:" + control_pin, "mutation_library": LIBRARY,
            "release": tl.blake3_bytes(release.encode()), "sqlite": "sha256:" + sha(db)}
    git, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-075", str(ROOT), __file__, label, pins, git,
                           replay_argv=["bash", "tests/e2e/bd075_cos_probe_rerun.sh", *sys.argv[1:]])
    step = "verify_inputs"
    started = time.monotonic()
    execution = None
    inputs = dict(pins)

    def record(observed, target=None, *, error=None):
        nonlocal started, execution
        if target is not None and observed != target:
            raise ValueError(f"{step} expected {target}, got {observed}")
        fault = None
        key = step.removeprefix("fault_")
        if key in CONTROLS:
            fault = dict(library=LIBRARY, trial=0, **{"class": key},
                         control="missed" if error else CONTROLS[key])
        log.emit(step=step, gate="GATE-TRF-01", stage="staging", inputs=inputs,
                 seed=dict(kind="fixture", value=control_pin),
                 expected=None if target is None else dict(tl.capture_typed_value(target), src="spec:BD-075"),
                 observed=tl.capture_typed_value(observed), cmp_op="none" if target is None else "eq",
                 verdict="FAIL" if error else "PASS", reason=error,
                 decision=("missed" if error else "caught") if fault else "none",
                 refusal=None, fault=fault, exec_rec=execution,
                 elapsed_ms=(time.monotonic()-started)*1000)
        execution = None
        started = time.monotonic()
        print(error or f"{step}: {observed}", file=sys.stderr)

    def invoke(path, digest, tag, kind, *, refuse=False):
        nonlocal execution, inputs
        target = work / (step + ".json")
        argv = ["-I", str(PROBE), "--sqlite", str(path), "--release-tag", tag,
                "--expected-sqlite-sha256", digest, "--evidence-class", kind, "--out", str(target)]
        result = log.run_plan_tool([str(python), *argv], "python3", str(log_path))
        rc = result.returncode
        execution = dict(bin="python3", bin_digest=pins["bin:python3"], argv=["python3", *argv],
                         env={}, exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                         outcome="exit_no_envelope" if rc >= 0 else "signal",
                         envelope_digest=None, envelope_event=None, anchor_before=None,
                         anchor_after=None, certs=[])
        inputs = dict(pins, stdout=tl.blake3_bytes(result.stdout.encode()),
                      stderr=tl.blake3_bytes(result.stderr.encode()), supplied="sha256:" + digest)
        if refuse:
            check(rc == 3 and "SHA-256 mismatch" in result.stderr and not result.stdout
                  and not target.exists(), "incorrect digest did not fail cleanly")
            return None
        check(rc == 0, f"probe failed with exit {rc}")
        check(target.read_bytes() == result.stdout.encode(), "archived bytes differ from stdout")
        r = json.loads(result.stdout)
        check(r["sqlite_sha256"] == digest and r["script_sha256"] == pins["script"][7:]
              and r["pudl_release_tag"] == tag and r["evidence_class"] == kind
              and r["schema"] == "fpline.bd075.cos_staging_probe/1"
              and r["provenance_class"] == "staging_diagnostic_only" and r["is_oracle"] is False
              and r["gate_trf_01_threshold_pct"] == "95.00" and r["cos_shadow_mode"] == "screen-only",
              "wrong input identity or staging scope")
        return r

    try:
        check(pin == pins["sqlite"][7:], "database digest mismatch")
        record(dict(evidence_class=label, release=release, sqlite_sha256=pin))
        reports = []
        for step in ("run_probe_1", "run_probe_2"):
            reports.append(invoke(db, pin, release, label))
            record(dict(exit=execution["exit"], archived=True), dict(exit=0, archived=True))
        step = "compare_runs"
        first = work / "run_probe_1.json"
        check(first.read_bytes() == (work / "run_probe_2.json").read_bytes()
              and sha(db) == pin and "sha256:" + sha(PROBE) == pins["script"],
              "rerun or original bytes changed")
        report = reports[0]
        inputs = dict(pins, output="sha256:" + sha(first))
        record(sha(work / "run_probe_2.json"), sha(first))
        step = "compare_f71"
        counts = inspect(report, expected if args.synthetic else None)
        inputs["comparison"] = tl.blake3_bytes(tl.canonical_json(counts).encode())
        record(counts)
        step = "exclusions_emit"
        exclusions = report["exclusions_with_locators"]
        check(all(r["reason"] and ":rowid=" in r["locator"] for r in exclusions)
              and [{k: v for k, v in r.items() if k != "locator"} for r in exclusions] == report["exclusions"],
              "exclusion detail and source locators diverge")
        inputs["exclusions"] = tl.blake3_bytes(tl.canonical_json(exclusions).encode())
        record(len(exclusions))
        step = "handoff_digest"
        body = {key: report[key] for key in ("exclusions", "pudl_release_tag", "years")}
        selection = hashlib.sha256(json.dumps(body, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        check(selection == report["selection_sha256"], "unreproducible handoff digest")
        inputs["selection"] = "sha256:" + selection
        record(selection)
        step = "fault_wrong_db_digest"
        wrong = ("1" if control_pin[0] == "0" else "0") + control_pin[1:]
        invoke(control, wrong, "v2026.11.0", "synthetic_unit_fixture", refuse=True)
        record(execution["exit"], 3)
        step = "fault_trailing_incomplete"
        amended = invoke(control, control_pin, "v2026.11.0", "synthetic_unit_fixture")
        reasons = Counter(r["reason"] for r in amended["exclusions"])
        check(reasons["incomplete_amounts"] == 3 and all(
            amended["years"][year]["selected_keys"][0] == winners[0] for year, winners in expected.items()),
            "incomplete amendment displaced a complete filing")
        record(reasons["incomplete_amounts"], 3)
        step = "fault_cross_year_duration"
        check(reasons["cross_year_duration"] == 3 and all(
            all(row["entity_id"] != "C900001" for row in group["selected_keys"])
            for group in amended["years"].values()), "mixed period entered a cohort")
        record(reasons["cross_year_duration"], 3)
        step = "f71_policy_tie_break"
        check(all(amended["years"][k]["selected_keys"] == v for k, v in expected.items()),
              "equal publication times require the lexically last complete filing")
        record(sum(len(group["selected_keys"]) for group in amended["years"].values()), 525)
    except (ValueError, OSError, KeyError, TypeError, IndexError, ZeroDivisionError) as exc:
        record("failed", error=f"{step}: {str(exc)[:200]}")
    summary = log.finish_and_write(str(log_path))
    library = dict(library_digest=LIBRARY, classes={k: dict(trials=1, controls=[v])
                                                   for k, v in CONTROLS.items()})
    tl.validate_log_bytes(log_path.read_bytes(), expected_bead="BD-075",
                          expected_bin_digests=log.required_bins, log_path=log_path, fault_library=library)
    if summary["verdict"] == "PASS":
        expected_steps = ["run.start", "verify_inputs", "run_probe_1", "run_probe_2",
                          "compare_runs", "compare_f71", "exclusions_emit", "handoff_digest",
                          "fault_wrong_db_digest", "fault_trailing_incomplete",
                          "fault_cross_year_duration", "f71_policy_tie_break", "run.end"]
        if [json.loads(line)["step"] for line in log_path.read_bytes().splitlines()] != expected_steps:
            raise AssertionError("incomplete BD-075 run")
    print(json.dumps(dict(summary, evidence_class=label, archive=str(work)), sort_keys=True))
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except AssertionError as exc:
        print(f"log_invalid: {exc}", file=sys.stderr)
        sys.exit(8)
