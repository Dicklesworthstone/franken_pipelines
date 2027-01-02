"""BD-265. Rebuild the clock tables from the signed IANA release, then check the temporal oracle pack and seeded defects.

The pack still lacks the three tariffs and its review. `pack.what_is_missing` states exactly that, so it has to change
when either arrives. It is no claim that the pack is complete.
"""
import collections
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "fixtures/oracles/time"
GENERATOR = PACK / "generate_tables.py"
MISSING = {"capture_missing": 3, "capture_unreviewed": 6, "cycle_rows_complete": 3, "plan_answer": 2, "review_pending": 3}
# Each seed changes one file of a copy of the pack: (file, old text, new text, checks that must fire besides the digest).
SEEDS = {
    "source_digest_swapped": ("captures.toml", 'sha256 = "e3', 'sha256 = "e4', {"source_digest"}),
    "capture_from_a_pipeline_site": ("captures.toml", "https://www.federalregister.gov", "https://ebb.example.com",
                                     {"capture_host"}),
    "capture_without_terms": ("captures.toml", 'terms_read_at = "2027-01-02T18:12:17Z"', 'terms_read_at = ""',
                              {"capture_terms"}),
    "capture_reviewed_by_its_capturer": ("captures.toml", 'reviewer = ""', 'reviewer = "claude-orchestrator"',
                                         {"capture_self_review"}),
    "clock_under_test_as_its_own_oracle": ("generation.toml", "iana-zdump", "fpline-time", {"independence"}),
    "intraday_2_flow_at_17_30": ("cycles_oracle.toml", 'flow_starts = "D 18:00"', 'flow_starts = "D 17:30"',
                                 {"value_in_span", "plan_answer"}),
    "unknown_bumping_value": ("cycles_oracle.toml", 'it_bumping = "prohibited"', 'it_bumping = "maybe"',
                              {"bumping_enum", "value_in_span", "plan_answer"}),
    "civil_date_missing": ("civil_1900_2200.csv", "1900-03-01,-25508,1900,9,4,-21600\n", "", {"civil_range"}),
}


def load_generator():
    spec = importlib.util.spec_from_file_location("bd265_generate_tables", GENERATOR)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    log = Path(os.environ["FPLINE_TESTLOG_OUT"]).resolve()
    log.parent.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="bd265-", dir=log.parent))
    xtask = os.environ["XTASK_BIN"]
    generator = load_generator()
    library = tl.blake3_bytes(tl.canonical_json(
        {name: [*seed[:3], sorted(seed[3])] for name, seed in SEEDS.items()}).encode())
    inputs = {"bin:xtask": tl.blake3_file(xtask), "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
              "registry": tl.blake3_file(str(ROOT / "docs/delivery/roster.toml")),
              "fixtures": tl.blake3_file(str(PACK / "manifest.toml")), "mutation_library": library,
              "driver": tl.blake3_file(__file__), "generator": tl.blake3_file(str(GENERATOR))}
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    writer = tl.TestlogWriter("BD-265", str(ROOT), str(ROOT / "tests/e2e/bd-265-temporal-oracles.sh"),
                              "bootstrap-xtask", inputs, label)

    def record(step, expected, observed, started, *, execution=None, seed=None, pins=None):
        ok = observed == expected
        fault = None
        if seed is not None:
            fault = {"class": "oracle." + seed[0], "library": library, "trial": seed[1],
                     "control": seed[2] if ok else "missed"}
        writer.emit(step=step, inputs=pins or {"fixtures": inputs["fixtures"]}, gate="GATE-CORE-09", stage="M0",
                    expected={**tl.capture_typed_value(expected), "src": "spec:BD-265/" + step},
                    observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                    reason=None if ok else step + " differs from its expectation",
                    decision=("caught" if ok else "missed") if fault else "measured", refusal=None, fault=fault,
                    exec_rec=execution, elapsed_ms=(time.monotonic() - started) * 1000)
        if not ok:
            print(f"{step}: expected {expected}, observed {observed}", file=sys.stderr)

    started = time.monotonic()
    try:
        generator.verify_release()
        outcome = "verified"
    except ValueError as error:
        outcome = str(error)
    record("signature.release", "verified", outcome, started)

    key = (generator.SOURCES / "signing-key.asc").read_text(encoding="ascii")
    for trial, name in enumerate(("tzcode", "tzdata")):
        started = time.monotonic()
        archive = generator.SOURCES / f"{name}{generator.RELEASE}.tar.gz"
        changed = bytearray(archive.read_bytes())
        changed[len(changed) // 2] ^= 1
        try:
            generator.verify_signature(
                bytes(changed), archive.with_name(archive.name + ".asc").read_text(encoding="ascii"), key)
            outcome = "accepted"
        except ValueError:
            outcome = "refused"
        record(f"mutation.signature.{name}_byte_flipped", "refused", outcome, started,
               seed=("archive_byte_flipped", trial, "verify_signature"))

    # Two separate builds of zic and zdump must each give the pinned tables, byte for byte.
    pinned = {name: hashlib.sha256((PACK / name).read_bytes()).hexdigest()
              for name in (generator.CIVIL, generator.GAS_DAYS)}
    for turn in ("first", "second"):
        started = time.monotonic()
        made = subprocess.run([sys.executable, "-B", str(GENERATOR), str(scratch / turn),
                               "--cc", os.environ.get("CC", "cc")],
                              capture_output=True, text=True, check=False)
        if made.returncode:
            print(made.stderr, file=sys.stderr)
        observed = {name: hashlib.sha256((scratch / turn / name).read_bytes()).hexdigest()
                    if (scratch / turn / name).is_file() else "not made" for name in pinned}
        record(f"tables.{turn}_build", pinned, observed, started, pins={"generator": inputs["generator"]})

    def check(pack):
        proc, execution, _ = tl.run_binary("xtask", xtask, inputs["bin:xtask"],
                                           ["oracle-pack", "check", "time", "--pack", str(pack), "--json"], str(ROOT))
        try:
            found = json.loads(proc.stdout)["findings"]
        except (ValueError, KeyError, TypeError):
            print(f"no findings report (exit {proc.returncode}): {proc.stderr.strip()[:2000]}", file=sys.stderr)
            return proc.returncode, None, execution
        return proc.returncode, collections.Counter((row["check"], row["detail"]) for row in found), execution

    started = time.monotonic()
    status, baseline, execution = check(PACK)
    counts = dict(sorted(collections.Counter(name for name, _ in baseline).items())) if baseline is not None else {}
    record("pack.what_is_missing", {"exit": 1, "findings": MISSING}, {"exit": status, "findings": counts}, started,
           execution=execution)

    for trial, (name, (file, old, new, checks)) in enumerate(SEEDS.items(), 2):
        started = time.monotonic()
        copy = scratch / name
        shutil.copytree(PACK, copy, ignore=shutil.ignore_patterns("__pycache__"))
        source = (copy / file).read_text(encoding="utf-8")
        if old not in source:
            raise ValueError(f"seed {name} no longer matches {file}")
        (copy / file).write_text(source.replace(old, new, 1), encoding="utf-8")
        status, found, execution = check(copy)
        fired = sorted({check for check, _ in found - baseline}) if None not in (found, baseline) else []
        record("mutation.pack." + name, {"exit": 1, "new": sorted(checks | {"digest"})},
               {"exit": status, "new": fired}, started, execution=execution,
               seed=(name, trial, "+".join(sorted(checks))))

    result = writer.finish_and_write(str(log))
    print(json.dumps(result))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, ValueError, OSError, KeyError) as error:
        print(f"BD-265 invalid or missing evidence: {error}", file=sys.stderr)
        sys.exit(8)
