"""Run BD-014 library probes and validate their FMT-TESTLOG-1 receipt."""
from fractions import Fraction
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import tomllib

import testlog_v1 as tl

BEAD = "BD-014"
GATE = "GATE-UNITS-01"
BIN = "fpline-units-test"
SEED = 0x3814000000002026
PAIR_COUNT = 44
CASE_COUNT = PAIR_COUNT * 64
HALF_EVEN = "ROUND-TEST-HALF-EVEN"
EXACT = "ROUND-TEST-EXACT"

repo_arg, probe_arg, log_arg = sys.argv[1:]
REPO = Path(repo_arg)
PROBE = Path(probe_arg)
LOG = Path(log_arg)
UNITS = REPO / "fixtures/golden/units"
CONSTANTS = UNITS / "constants.toml"
TOLERANCES = UNITS / "tolerances.toml"
KA_TOLERANCES = REPO / "fixtures/golden/registry/tolerances/input.toml"
ZONE = REPO / "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif"


def sha256(path):
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


bin_digest = tl.blake3_file(str(PROBE))
pins = {
    f"bin:{BIN}": bin_digest,
    "constants": sha256(CONSTANTS),
    "constants_pin": sha256(UNITS / "constants.sha256"),
    "round_trip_tolerances": sha256(TOLERANCES),
    "ka_tolerances": sha256(KA_TOLERANCES),
    "chicago_tzif": sha256(ZONE),
    "driver": tl.blake3_file(__file__),
    "stack_lock": sha256(REPO / "franken-stack.lock"),
}
pins["fixtures"] = tl.blake3_bytes(tl.canonical_json({
    key: pins[key] for key in ("chicago_tzif", "constants", "constants_pin")
}).encode())
pins["registry"] = tl.blake3_bytes(tl.canonical_json({
    key: pins[key] for key in ("ka_tolerances", "round_trip_tolerances")
}).encode())
pins["mutation_library"] = bin_digest
commit, commit_digest = tl.commit_digest(str(REPO), list(pins.values()))
pins["commit"] = commit_digest
writer = tl.TestlogWriter(
    BEAD, str(REPO), __file__, PROBE.parent.parent.name, pins, commit,
    replay_argv=["bash", str(REPO / "tests/e2e/bd-014-units-conversions.sh")],
)


def emit(step, expected, observed, good, elapsed, *, record=None, refusal=None,
         tolerance=None, seed=None, fault=None, decision="accepted"):
    fail_decision = "missed" if fault is not None else "refused"
    writer.emit(
        step=step, gate=GATE, stage="M0", inputs=pins,
        expected={**tl.capture_typed_value(expected), "src": f"spec:{BEAD}"},
        observed=tl.capture_typed_value(observed), cmp_op="tol" if tolerance else "eq",
        verdict="PASS" if good else "FAIL", decision=decision if good else fail_decision,
        reason=None if good else "probe output or exit differs from BD-014 expectations",
        refusal=refusal, fault=fault, exec_rec=record, elapsed_ms=elapsed,
        tolerance_id=tolerance, seed=seed,
    )


def run(case):
    os.environ["FPLINE_E2E_UNITS_CASE"] = case
    try:
        proc, record, elapsed = tl.run_binary(
            BIN, str(PROBE), bin_digest,
            ["bd014_library_probe", "--exact", "--ignored", "--nocapture"], str(REPO),
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {"execution_error": type(exc).__name__}, None, 60_000.0, None
    finally:
        os.environ.pop("FPLINE_E2E_UNITS_CASE", None)
    # This one allowlisted, non-secret selector makes the call reproducible.
    record["env"]["FPLINE_E2E_UNITS_CASE"] = case
    record["env"] = dict(sorted(record["env"].items()))
    data = {}
    for line in proc.stdout.splitlines():
        if line.startswith("BD014\t"):
            parts = line.split("\t", 2)
            if len(parts) != 3 or parts[1] in data:
                return {"invalid_probe_output": True}, record, elapsed, proc.returncode
            data[parts[1]] = parts[2]
    for key in ("amount", "scale", "pairs", "cases", "seed", "max_error", "factor_count",
                "support_seconds", "cut_offset_seconds", "receipt_mcf_mantissa"):
        value = data.get(key)
        if value is not None and re.fullmatch(r"(?:0|-?[1-9][0-9]*)", value):
            data[key] = int(value)
    if "fix" in data:
        data["fix"] = {"kind": "instruction", "text": data["fix"]}
    return data, record, elapsed, proc.returncode


def contains(data, expected):
    return all(data.get(k) == v for k, v in expected.items())


def complete_receipt(data, expected_factors):
    count = data.get("factor_count")
    if (
        count != expected_factors or not data.get("rounding_source")
        or not re.fullmatch(r"[0-9a-f]{64}", data.get("rounding_digest", ""))
        or not data.get("rounding_remainder") or not data.get("rounding_denominator")
    ):
        return False
    for i in range(count):
        base = f"factor.{i}"
        try:
            factor = Fraction(data[f"{base}.ratio"])
        except (KeyError, ValueError, ZeroDivisionError):
            return False
        if (
            factor <= 0 or not data.get(f"{base}.name") or not data.get(f"{base}.source")
            or not re.fullmatch(r"[0-9a-f]{64}", data.get(f"{base}.digest", ""))
        ):
            return False
    return True


def check_constants():
    started = time.monotonic_ns()
    expected_pin = (UNITS / "constants.sha256").read_text(encoding="ascii").split()
    actual_pin = pins["constants"].removeprefix("sha256:")
    doc = tomllib.loads(CONSTANTS.read_text(encoding="utf8"))
    good = (
        expected_pin == [actual_pin, CONSTANTS.name]
        and doc.get("schema") == "fpline.units.constants/1"
        and len(doc["constants"]) == 18
        and len({row["id"] for row in doc["constants"]}) == 18
    )
    emit("constants.digest", {"sha256": expected_pin[0], "rows": 18},
         {"sha256": actual_pin, "rows": len(doc["constants"])}, good,
         (time.monotonic_ns() - started) / 1_000_000)
    expected = {
        row["id"]: f'{row["numerator"]}/{row["denominator"]}\t{row["source"]}'
        for row in doc["constants"]
    }
    fields, record, elapsed, rc = run("constants")
    emit("constants.library", expected, fields, rc == 0 and fields == expected, elapsed, record=record)


def check_known_answer(case, scale, amount, kind, basis, rounding, factors,
                       *, tolerance=None, measured=None, center=None, bound=None, cap=None):
    expected = {
        "scale": scale, "amount": amount, "kind": kind, "basis": basis,
        "rounding_rule": rounding, "factor_count": factors,
    }
    if cap is not None:
        expected["cap"] = cap
    fields, record, elapsed, rc = run(case)
    good = rc == 0 and contains(fields, expected) and complete_receipt(fields, factors)
    if tolerance is not None:
        expected.update(tolerance_id=tolerance, bound=bound, center=center)
        try:
            within = abs(Fraction(fields[measured]) - Fraction(center)) <= Fraction(bound)
        except (KeyError, ValueError, ZeroDivisionError):
            within = False
        good &= within and contains(fields, {"tolerance_id": tolerance, "tolerance": bound})
    emit(case, expected, {**fields, "exit_code": rc}, good, elapsed, record=record, tolerance=tolerance)


FIXES = {
    103: ("SupportMismatch", "Use quantities on the same temporal support or supply a supported conversion."),
    180: ("BasisMismatch", "Use the same registered basis or perform an explicit cited conversion."),
    181: ("HeatingValueOrEosMismatch", "Supply a matching heating-value or qualified EOS Claim for the meter, period and bases."),
    183: ("GaugeAbsoluteAmbiguity", "Supply a matching atmospheric-pressure Claim before using gauge pressure as absolute."),
    184: ("UndeclaredUnit", "Resolve the unit, basis and rule from cited registry rows before combining the value."),
    186: ("GasDayBoundaryMismatch", "Use the governing calendar's declared daily support."),
    187: ("ToleranceUnregistered", "Resolve the named tolerance from its registry before comparing."),
}


def check_refusal(case, code, *, trial, additional=None, factors=None, seeded=False):
    title, fix = FIXES[code]
    fields, record, elapsed, rc = run(case)
    expected = {
        "exit_code": 3, "refusal_code": f"FPLINE-REF-{code}", "refusal_title": title,
        "fix": {"kind": "instruction", "text": fix},
        **(additional or {}),
    }
    observed = {**fields, "exit_code": rc}
    good = contains(observed, expected)
    if factors is not None:
        good &= complete_receipt(fields, factors) and "lauf_amount" not in fields
    refusal = None
    if re.fullmatch(r"FPLINE-REF-[0-9]{3}", fields.get("refusal_code", "")) and fields.get("refusal_title"):
        refusal = {"code": fields["refusal_code"], "title": fields["refusal_title"]}
    emit(
        f"refusal.{case}", expected, observed, good, elapsed, record=record,
        refusal=refusal, decision="refused",
        seed={"kind": "generator", "value": str(SEED)} if seeded else None,
        fault={"class": f"bd014.{case}", "library": bin_digest, "trial": trial,
               "control": f"FPLINE-REF-{code}" if good else "missed"},
    )


def main():
    check_constants()
    check_known_answer("ka_sub_01", 3, 1_002_314, "std_gas_volume", "BASE-REF-14696-60F-DRY", HALF_EVEN, 6,
                       tolerance="TOL-KA-SUB-01", measured="applied_factor", center="10023135547/10000000000",
                       bound="1/10000000000", cap="ModelledUncalibrated")
    check_known_answer("ka_sub_02", 9, 14_695_948_776, "pressure_absolute", "psia", HALF_EVEN, 1,
                       tolerance="TOL-KA-SUB-02", measured="exact_psia", center="14695948776/1000000000",
                       bound="1/1000000000")
    check_known_answer("ka_sub_03", 11, 105_505_585_262, "energy", "SI", EXACT, 2, cap="ExactDefinition")
    check_known_answer("ka_sub_05", 12, 158_987_294_928, "liq_volume", "BASE-M3-60F-GSV", EXACT, 2,
                       cap="ExactDefinition")

    for trial, (case, code) in enumerate([
        ("btu_mix", 180), ("missing_hv", 181), ("wrong_meter", 181), ("peng_robinson", 181),
        ("gauge", 183), ("undeclared", 184), ("gas_day_boundary", 186), ("support_mismatch", 103),
        ("missing_tolerance", 187),
    ], start=1):
        extra = None
        if code in (103, 186):
            extra = {"cut_offset_seconds": 54_000, "calendar": "CAL-BD014-CCT"}
        if code == 187:
            extra = {"pairs": PAIR_COUNT, "cases": CASE_COUNT, "seed": SEED}
        check_refusal(case, code, trial=trial, additional=extra, seeded=(code == 187))

    tolerance = "TOL-BD014-ROUNDTRIP"
    fields, record, elapsed, rc = run("round_trip")
    check_fields = {"pairs": PAIR_COUNT, "cases": CASE_COUNT, "seed": SEED,
                    "tolerance": "1/1", "tolerance_id": tolerance}
    expected = {"pairs": PAIR_COUNT, "cases": CASE_COUNT, "seed": SEED,
                "bound": "1/1", "tolerance_id": tolerance}
    error = fields.get("max_error")
    good = rc == 0 and contains(fields, check_fields) and type(error) is int and 0 <= error <= 1
    emit("round_trip", {**expected, "max_error": 0}, fields, good, elapsed, record=record,
         tolerance=tolerance, seed={"kind": "generator", "value": str(SEED)})

    check_refusal("gb_sub_1", 180, trial=10, factors=1, additional={
        "amount": 2_060_000_000, "scale": 3, "basis": "BTU-IT", "kind": "energy",
        "hv_btu_per_scf": "1030/1", "support_seconds": 86_400,
        "receipt_mcf_mantissa": 2_000_000_000, "cap": "RequiresClaimAdmission",
        "receipt_gas_basis": "BASE-US-1473-60F-DRY", "delivery_gas_basis": "BASE-REF-14696-60F-DRY",
        "hv_claim": "clm_hv-oracle", "factor.0.ratio": "103/100", "rounding_rule": HALF_EVEN,
    })
    summary = writer.finish_and_write(str(LOG))
    print(tl.canonical_json(summary))
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
