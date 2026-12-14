"""Verify the seven reviewed registries and stage a validated BD-017 receipt."""

import hashlib
import os
from fractions import Fraction
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import tomllib

import testlog_v1 as tl

BEAD = "BD-017"
BIN = "fpline-registry-test"
SEED = 0x3817_0000_0000_2026
ROOT = Path(__file__).resolve().parents[2]
GOLDEN = ROOT / "fixtures/golden/registry"
TZIF = ROOT / "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif"
SNAPSHOT = "484a148e6f79f6a40aaba0029ae622447b3ac9dfce8820db66a766714c2abe50"
TOLERANCE = "TOL-KA-SUB-01"
EXPECTED_FACTOR = Fraction("1.000388291588")
INVALID = {
    "units": ("Dth", "target_scale"),
    "bases": ("BASE-US-1473-60F-DRY", "source"),
    # Set-valued field indices are post-canonicalization (SCHEMA.md).
    "gas_day_calendars": ("CAL-SYNTHETIC-NAESB", "cycles[4].id"),
    "tolerances": ("TOL-MASS-CONSERVATION", "kind"),
    "source_schema": ("TERMS-SYNTHETIC-1", "automated_access"),
    "refusals": ("187", "exit"),
    "verbs": ("time.gasday.show", "class"),
}


def hash_text(text):
    return tl.blake3_bytes(text.encode("utf-8"))


def ratio(fields):
    return Fraction(int(fields["numerator"]), int(fields["denominator"]))


def row_by_id(rows, identity):
    return next(row for row in rows if row["id"] == identity)


def row_sections(text):
    head, *blocks = text.split("\n[[")
    return head, blocks


def section_identity(block):
    group = block.split("]]", 1)[0]
    row, = tomllib.loads(f"[[{block}")[group]
    identity = next(row[key] for key in ("id", "source_key", "code") if key in row)
    return f"{group}/{identity}"


def shuffle_rows(text):
    head, blocks = row_sections(text)
    before = [section_identity(block) for block in blocks]
    shuffled = blocks.copy()
    random.Random(SEED).shuffle(shuffled)
    if len(shuffled) > 1 and shuffled == blocks:
        shuffled = shuffled[1:] + shuffled[:1]
    return "\n[[".join([head, *shuffled]), before, [section_identity(block) for block in shuffled]


def run_probe(binary, pin, operation, args):
    request = [operation, *map(str, args)]
    if any("\n" in arg for arg in request):
        raise ValueError("BD-017 probe arguments must occupy one line each")
    env_key = "FPLINE_E2E_REGISTRY_REQUEST"
    os.environ[env_key] = "\n".join(request)
    try:
        result, record, elapsed = tl.run_binary(BIN, str(binary), pin,
            ["bd017_library_probe", "--exact", "--ignored", "--nocapture"], str(ROOT))
    except (OSError, subprocess.TimeoutExpired) as error:
        return None, "", str(error), None, 0
    finally:
        os.environ.pop(env_key, None)
    record["env"][env_key] = tl.canonical_json(request)
    record["env"] = dict(sorted(record["env"].items()))
    _, start, body = result.stdout.partition("\nBD017\tstdout\n")
    out, stderr, tail = body.partition("\nBD017\tstderr\n")
    err, end, _ = tail.partition("\nBD017\tend\n")
    if not (start and stderr and end):
        return result.returncode, "", "missing BD-017 probe output frame", record, elapsed
    return result.returncode, out, err, record, elapsed


def evidence(writer, step, inputs, expected, observed, good, *, probe=None, cutoff=None,
             refusal=None, seed=None, fault=None):
    record, elapsed = (None, 0) if probe is None else probe[-2:]
    if fault:
        decision = "caught" if good else "missed"
    elif probe is None:
        decision = "measured"
    elif probe[0] == 0:
        decision = "accepted"
    elif refusal or probe[0] in (2, 3):
        decision = "refused"
    else:
        decision = "indeterminate"
    writer.emit(step=step, stage="M0" if cutoff else None, gate="GATE-UNITS-01" if cutoff else None, inputs=inputs,
                expected=tl.capture_typed_value(expected) | {"src": f"spec:{BEAD}"},
                observed=tl.capture_typed_value(observed), cmp_op="tol" if cutoff else "eq",
                tolerance_id=cutoff, verdict="PASS" if good else "FAIL", seed=seed,
                decision=decision,
                reason=None if good else "BD-017 observation disagrees with the pinned specification",
                refusal=refusal, fault=fault, exec_rec=record, elapsed_ms=elapsed)


def main():
    binary, log = map(Path, sys.argv[1:])
    digests_path = GOLDEN / "digests.tsv"
    digest_pins = dict(line.split("\t") for line in digests_path.read_text().splitlines())
    if set(digest_pins) != set(INVALID):
        raise ValueError("BD-017 requires exactly its seven reviewed registry pins")
    bin_pin = tl.blake3_file(str(binary))
    fixture_pins = {f"{family}.{name}": tl.blake3_file(str(GOLDEN / family / name))
                    for family in digest_pins for name in ("input.toml", "invalid.toml", "canonical.toml")}
    fixtures_dig = hash_text(tl.canonical_json(fixture_pins))
    pins = {f"bin:{BIN}": bin_pin, "fixtures": fixtures_dig, "mutation_library": fixtures_dig,
            "registry": tl.blake3_file(str(digests_path)), "chicago_tzif": tl.blake3_file(str(TZIF)),
            "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock"))}
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, binary.parent.parent.name, pins, label,
                              replay_argv=["bash", str(ROOT / "tests/e2e/bd-017-registry-check.sh")])
    work = Path(tempfile.mkdtemp(prefix="fpline-bd017-", dir=log.parent if log.parent.is_dir() else None))

    def cli(*args):
        return run_probe(binary, bin_pin, "registry-check", args)

    def epoch_args(digest):
        return ["--expect-digest", digest, "--expect-epoch", "1"]

    def invalid(step, args, row, field, index, extra):
        probe = cli(*args)
        code, out, err, *_ = probe
        matched = err.startswith(f"registry {args[0]}, row {row}, field {field}: ")
        good = code == 2 and not out and matched
        evidence(writer, step, pins | extra, {"exit": 2, "row": row, "field": field},
                 {"exit": code, "diagnostic": err.strip()}, good, probe=probe,
                 seed={"kind": "fixture", "value": step},
                 fault={"class": step, "library": pins["fixtures"], "trial": index,
                        "control": field if good else "missed"})

    documents = {}
    epochs = {}
    for index, (family, pin) in enumerate(digest_pins.items()):
        directory = GOLDEN / family
        canonical = (directory / "canonical.toml").read_text()
        expected_output = f'# canonical_blake3 = "{pin}"\n{canonical}'
        registry_pin = f"blake3:{pin}"
        reviewed = {"schema_version": 1, "epoch": 1, "registry": family, "digest": registry_pin}
        material = pins | {key: value for key, value in fixture_pins.items() if key.startswith(f"{family}.")}
        for shuffled in (False, True):
            path = directory / "input.toml"
            expected = reviewed
            seed = None
            if shuffled:
                text, before, after = shuffle_rows(path.read_text())
                path = work / f"{family}.shuffled.toml"
                path.write_text(text)
                expected = reviewed | {"row_order_changed": len(before) > 1}
                seed = {"kind": "generator", "value": str(SEED)}
            probe = cli(path, "--canonical", *epoch_args(pin))
            code, out, err, *_ = probe
            # Read only the exact admitted canonical bytes, never an unchecked replacement.
            doc = tomllib.loads(out) if code == 0 and out == expected_output and not err else {}
            observed = {key: doc.get(key) for key in ("schema_version", "epoch", "registry")}
            observed |= {"digest": hash_text(out.split("\n", 1)[-1]), "exit": code}
            if shuffled:
                observed |= {"row_order_changed": before != after, "before": before, "after": after}
            good = bool(doc) and all(observed[key] == value for key, value in expected.items())
            prefix = "shuffle" if shuffled else "golden"
            evidence(writer, f"{prefix}.{family}", material | {"source": tl.blake3_file(str(path))},
                     expected, observed, good, probe=probe, seed=seed)
            if not shuffled and good:
                documents[family] = doc
                epochs[family] = {"schema_version": doc["schema_version"], "epoch": doc["epoch"], "digest": registry_pin}
        invalid(f"invalid.{family}", [directory / "invalid.toml"], *INVALID[family], index,
                {"source": fixture_pins[f"{family}.invalid.toml"]})

    tolerance_path = GOLDEN / "tolerances/input.toml"
    canonical_tolerances = (GOLDEN / "tolerances/canonical.toml").read_text()
    _, sections = row_sections(canonical_tolerances)
    rule = next(block for block in sections if section_identity(block) == f"tolerances/{TOLERANCE}")
    rule_bytes = rule.partition("\n")[2].rstrip("\n") + "\n"
    rule_pin = hash_text(rule_bytes)
    expected_rule = tomllib.loads(rule_bytes)
    tolerance_args = ["--tolerance", TOLERANCE, "--expect-rule", rule_pin.removeprefix("blake3:")]
    tol_inputs = pins | {"rule": rule_pin, "tolerances": f"blake3:{digest_pins['tolerances']}",
                         "bases": f"blake3:{digest_pins['bases']}"}
    probe = cli(tolerance_path, *epoch_args(digest_pins["tolerances"]), *tolerance_args)
    code, out, err, *_ = probe
    admitted = code == 0 and not err and out == f'# canonical_blake3 = "{digest_pins["tolerances"]}"\n{canonical_tolerances}'
    resolved = row_by_id(tomllib.loads(out)["tolerances"], TOLERANCE) if admitted else None
    actual = None
    if "bases" in documents:
        rows = documents["bases"]["bases"]
        us, ca = (row_by_id(rows, identity) for identity in ("BASE-US-1473-60F-DRY", "BASE-CA-101325-15C"))
        actual = ratio(us["pressure_pa"]) * ratio(ca["temperature_k"]) / (ratio(ca["pressure_pa"]) * ratio(us["temperature_k"]))
    bound = ratio(resolved["value"]) if resolved is not None else None
    error = abs(actual - EXPECTED_FACTOR) if actual is not None else None
    good = (resolved == expected_rule and resolved["qoi"] == "ideal-gas-rebase" and resolved["kind"] == "abs"
            and bound == Fraction(1, 10**10) and error is not None and error <= bound)
    evidence(writer, "tolerance.ideal_gas_rebase", tol_inputs,
             {"oracle": str(EXPECTED_FACTOR), "kind": "abs", "bound": str(Fraction(1, 10**10))},
             {"measured": str(actual), "error": str(error), "kind": resolved["kind"] if resolved else None, "bound": str(bound),
              "exit": code, "rule": TOLERANCE}, good, probe=probe, cutoff=TOLERANCE)

    probe = cli(tolerance_path, *epoch_args(digest_pins["tolerances"]), "--tolerance", "TOL-NOPE")
    code, out, err, *_ = probe
    refusal = {"code": "FPLINE-REF-187", "title": "ToleranceUnregistered"}
    good = code == 3 and not out and err.strip() == "FPLINE-REF-187 ToleranceUnregistered: TOL-NOPE"
    evidence(writer, "tolerance.missing", tol_inputs, {"exit": 3, "refusal": refusal["code"]},
             {"exit": code, "diagnostic": err.strip()}, good, probe=probe, refusal=refusal if good else None)

    old_value = 'value = { denominator = "10000000000", numerator = "1" }'
    assert canonical_tolerances.count(old_value) == 1
    changed = canonical_tolerances.replace(old_value, 'value = { denominator = "1", numerator = "1" }')
    mutant = work / "same-tolerance-id.toml"
    mutant.write_text(changed)
    changed_pin = hash_text(changed)
    tolerance_faults = [
        ("unbound", tolerance_args, "--tolerance requires --expect-digest and --expect-epoch"),
        ("wrong_epoch", ["--expect-digest", digest_pins["tolerances"], "--expect-epoch", "2", *tolerance_args],
         "registry epoch mismatch"),
        ("wrong_registry", [*epoch_args(digest_pins["tolerances"]), *tolerance_args], "canonical digest mismatch"),
        ("wrong_rule", [*epoch_args(changed_pin.removeprefix("blake3:")), *tolerance_args], "canonical row digest mismatch"),
    ]
    for index, (case, args, expected) in enumerate(tolerance_faults, start=len(INVALID)):
        path = tolerance_path if case == "wrong_epoch" else mutant
        probe = cli(path, *args)
        code, out, err, *_ = probe
        good = code == 2 and not out and expected in err
        evidence(writer, f"tolerance.{case}", tol_inputs | {"source": tl.blake3_file(str(path))},
                 {"exit": 2, "reason": expected}, {"exit": code, "diagnostic": err.strip()}, good, probe=probe,
                 seed={"kind": "fixture", "value": case}, fault={"class": case, "library": pins["fixtures"],
                 "trial": index, "control": expected if good else "missed"})

    expected_calendar = {"id": "CAL-SYNTHETIC-NAESB", "scope": "PIPE-SYNTHETIC-1", "jurisdiction": "US",
                         "from": "2026-01-01", "to": "2031-01-01", "zone": "America/Chicago", "release": "2026c",
                         "source": "TRF-SYNTHETIC-NAESB", "tzif": pins["chicago_tzif"].removeprefix("blake3:"),
                         "snapshot": SNAPSHOT, "spring_hours": "23", "fall_hours": "25"}
    source_bytes = (ROOT / "crates/fpline-registry/fixtures/source.txt").read_bytes()
    source_sha = hashlib.sha256(source_bytes).hexdigest()
    calendar_args = [GOLDEN / "gas_day_calendars/input.toml", digest_pins["gas_day_calendars"], source_sha]
    inputs = pins | {"snapshot": f"blake3:{SNAPSHOT}", "calendars": f"blake3:{digest_pins['gas_day_calendars']}",
                     "calendar_source": tl.blake3_bytes(source_bytes)}
    probe = run_probe(binary, bin_pin, "gas-day-handoff", [*calendar_args, SNAPSHOT])
    code, out, err, *_ = probe
    observed = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
    evidence(writer, "calendar.gas_day_handoff", inputs, expected_calendar,
             observed | {"exit": code, "diagnostic": err.strip()}, code == 0 and not err and observed == expected_calendar,
             probe=probe)
    def rejected_calendar(case, operation, args, diagnostic, trial):
        probe = run_probe(binary, bin_pin, operation, args)
        code, out, err, *_ = probe
        good = code == 2 and not out and err.strip() == diagnostic
        evidence(writer, f"calendar.{case}", inputs, {"exit": 2, "diagnostic": diagnostic},
                 {"exit": code, "diagnostic": err.strip()}, good, probe=probe,
                 seed={"kind": "fixture", "value": case},
                 fault={"class": case, "library": pins["mutation_library"], "trial": trial,
                        "control": operation if good else "missed"})

    first_calendar_trial = len(INVALID) + len(tolerance_faults)
    rejected_calendar("raw_digest_is_not_snapshot", "gas-day-handoff", [*calendar_args, expected_calendar["tzif"]],
                      "timezone bytes do not match the pinned digest", first_calendar_trial)
    rejected_calendar("wrong_source", "gas-day-handoff", [*calendar_args[:2], "0" * 64, SNAPSHOT],
                      "calendar source citation mismatch", first_calendar_trial + 1)

    for case, scope, date, rolled in (
        ("weekend_and_holiday", "FERC-FILING", "2027-05-30", "2027-06-01"),
        ("observed_holiday", "OB-NONOTICE", "2027-12-24", "2027-12-27"),
        ("open_day", "FERC-FILING", "2027-12-23", "2027-12-23"),
    ):
        probe = run_probe(binary, bin_pin, "business-day-handoff", [*calendar_args, scope, "US", date])
        code, out, err, *_ = probe
        observed = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
        expected = {"id": f"CAL-{scope}-SYNTHETIC", "scope": scope, "jurisdiction": "US",
                    "rule": f"RULE-{scope}-FIXTURE", "from": "2026-01-01", "to": "2031-01-01",
                    "epoch": "1", "source": inputs["calendar_source"].removeprefix("blake3:"), "rolled": rolled}
        evidence(writer, f"calendar.{case}", inputs, expected,
                 observed | {"exit": code, "diagnostic": err.strip()},
                 code == 0 and not err and observed == expected, probe=probe)
    for trial, (case, scope, country, date) in enumerate((
        ("wrong_scope", "PIPE-SYNTHETIC-1", "US", "2027-05-30"),
        ("wrong_jurisdiction", "FERC-FILING", "CA", "2027-05-30"),
        ("expired", "FERC-FILING", "US", "2031-01-01"),
    ), start=first_calendar_trial + 2):
        expected = f"unavailable{{missing_business_day_calendar}}: scope {scope}, jurisdiction {country}, date {date}"
        rejected_calendar(case, "business-day-handoff", [*calendar_args, scope, country, date], expected, trial)

    expected_epochs = {family: {"schema_version": 1, "epoch": 1, "digest": f"blake3:{pin}"}
                       for family, pin in digest_pins.items()}
    evidence(writer, "handoff.registry_epochs", pins, expected_epochs, epochs, epochs == expected_epochs)
    summary = writer.finish_and_write(str(log))  # Writes and validates the full FMT-TESTLOG-1 bytes.
    if summary["verdict"] == "PASS":
        summary["registry_epochs"] = epochs
        summary["cas_import"] = {"path": summary["log_path"], "digest": summary["log_digest"]}
    print(tl.canonical_json(summary))
    return int(summary["verdict"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main())
