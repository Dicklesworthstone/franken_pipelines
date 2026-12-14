"""Collect one BD-015 lane, or compare two logs against independent build custody."""
import hashlib
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import time
import tomllib

import testlog_v1 as tl

BEAD = "BD-015"
GATE = "GATE-UNITS-01"
BIN = "fpline-money-test"
REPO = Path(__file__).resolve().parents[2]
FA = REPO / "crates/fpline-money/fixtures"
HISTORICAL = "b91345bc593669140b3b748cac98781b3ece8c92"
RESOURCE = "ce3876a604f67097462d2507543e6fcb358d7468"
GOLDEN = REPO / "fixtures/golden/formats/fmt-qty-1/v1"
LANE_PATH = REPO / "docs/delivery/lanes.toml"
EXACT_COMMIT = re.compile(r"[0-9a-f]{40}")
SHA256 = re.compile(r"sha256:[0-9a-f]{64}")
BLAKE3 = re.compile(r"blake3:[0-9a-f]{64}")
CUSTODY_SCHEMA = "fpline.bd015-build-custody/1"
PROBE_ARGS = ("bd015_library_probe", "--exact", "--ignored", "--nocapture")
HOSTS = {"x86_64-unknown-linux-gnu": "x86_64-linux", "aarch64-apple-darwin": "aarch64-darwin"}
WIRE = {
    "wire_usd_zero": ("USD", 0, 0, 4, 3),
    "wire_usd_negative": ("USD", -1234, 4, 4, 2),
    "wire_cad": ("CAD", 100000001, 2, 2, 2),
    "wire_golden_usd": ("USD", -500, 2, 2, 2),
    "wire_golden_cad": ("CAD", 12345, 2, 2, 2),
}
INVOICES = {
    "invoice_quote_scale": (12500, 4, 2000, 250, 3, "ROUND-BD015-HALF-EVEN"),
    "invoice_rate_precision": (12345, 5, 10000000, 123450, 3, "ROUND-BD015-HALF-EVEN"),
    "invoice_half_tie": (125, 3, 1000, 13, 1, "ROUND-BD015-HALF-UP"),
    "invoice_even_tie": (125, 3, 1000, 12, 3, "ROUND-BD015-HALF-EVEN"),
}
REFUSALS = {
    "cross_currency": ("CurrencyMismatch", "Keep currencies separate; use an applicable cited FX Claim for conversion."),
    "wrong_denominator": ("PriceDenominatorMismatch", "Use a price whose denominator kind and basis match the quantity."),
    "fx_missing_claim": ("MissingFxClaim", "Supply an FX Claim for the source/target pair and applicable date."),
    "fx_wrong_date": ("FxDateMismatch", "Use an FX Claim valid on the conversion's applicable date."),
    "fx_wrong_orientation": ("FxPairMismatch", "Use an FX Claim oriented from the source currency to the requested target."),
}
STEPS = (
    "fa.pin", "lane.identity", *WIRE.keys(), *INVOICES.keys(), "split", "fx",
    *(f"refusal.{case}" for case in REFUSALS), "refusal.overflow",
    "refusal.wrong_wire_currency", "refusal.wrong_wire_kind", "refusal.unmapped_fa_currency",
    "compile_fail",
)


def digest(path):
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def pins():
    return {
        "registry": digest(FA / "provenance.toml"),
        "fixtures": tl.blake3_bytes(tl.canonical_json({
            name: digest(GOLDEN / name) for name in ("cad.bin", "usd.bin")
        }).encode()),
        "stack_lock": digest(REPO / "franken-stack.lock"),
        "toolchain": digest(REPO / "rust-toolchain.toml"),
        "lanes": digest(LANE_PATH),
        "driver": digest(Path(__file__)),
        "fa_units": digest(FA / "fa-units.toml"),
        "fa_resource_units": digest(FA / "fa-current-units.toml"),
        "fa_laws": digest(FA / "fa-rounding-laws.toml"),
        "fa_license": digest(FA / "FA-LICENSE.txt"),
    }


def crc32c(data):
    result = 0xffffffff
    for byte in data:
        for i in range(8):
            result = (result >> 1) ^ (0x82f63b78 if (result ^ (byte >> i)) & 1 else 0)
    return result ^ 0xffffffff


def wire_expected(values, fa_revision):
    currency, cents, scale, source, reporting = values
    if scale < 2:
        mantissa, remainder = divmod(cents, 10 ** (2 - scale))
        assert remainder == 0
    else:
        mantissa = cents * 10 ** (scale - 2)
    code = currency.encode()
    body = mantissa.to_bytes(16, "little", signed=True) + bytes((scale, source, reporting))
    body += struct.pack("<H", len(b"money")) + b"money" + struct.pack("<H", len(code)) + code + b"\x01" + code
    fmt = struct.pack("<4sHHI", b"FPLN", 1, 1, len(body)) + body + struct.pack("<I", crc32c(body))
    fa = struct.pack("<I", 0 if currency == "USD" else 5) + cents.to_bytes(16, "little", signed=True)
    return dict(currency=currency, minor=cents, wire_mantissa=mantissa, wire_scale=scale,
                source_scale=source, reporting_scale=reporting, fmt_qty_hex=fmt.hex(),
                fa_amount_hex=fa.hex(), fa_revision=fa_revision, fa_unit_version=0,
                historical_revision=HISTORICAL, resource_revision=RESOURCE)


def invoice_expected(values):
    price, price_scale, qty, minor, law, rule = values
    divisor = 10 ** (price_scale + 3 - 2)
    return dict(currency="USD", minor=minor, price_mantissa=price, price_scale=price_scale,
                quantity_mantissa=qty, quantity_scale=3, rounding_rule=rule, rounding_law=law,
                rounding_remainder=str([price * qty % divisor, 0, 0, 0]),
                rounding_denominator=str([divisor, 0, 0, 0]))


def probe(binary, binary_digest, case):
    os.environ["FPLINE_E2E_MONEY_CASE"] = case
    try:
        result, record, elapsed = tl.run_binary(
            BIN, str(binary), binary_digest,
            list(PROBE_ARGS), str(REPO),
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return {"probe_error": type(error).__name__}, None, 0.0, None
    finally:
        os.environ.pop("FPLINE_E2E_MONEY_CASE", None)
    record["env"]["FPLINE_E2E_MONEY_CASE"] = case
    record["env"] = dict(sorted(record["env"].items()))
    observed = {}
    for row in result.stdout.splitlines():
        if not row.startswith("BD015\t"):
            continue
        fields = row.split("\t", 2)
        if len(fields) != 3 or fields[1] in observed:
            return {"invalid_probe_output": True}, record, elapsed, result.returncode
        observed[fields[1]] = fields[2]
    if "fix" in observed:
        observed["fix"] = {"kind": "instruction", "text": observed["fix"]}
    return observed, record, elapsed, result.returncode


def write_step(writer, step, inputs, expected, observed, good, *, elapsed=0.0, record=None, refusal=None,
               decision="accepted", reason=None):
    writer.emit(
        step=step, gate=GATE, stage="M0", inputs=inputs,
        expected={**tl.capture_typed_value(expected), "src": "spec:BD-015"},
        observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if good else "FAIL",
        decision=decision if good else ("refused" if refusal else "none"),
        reason=None if good else (reason or "unexpected probe exit or value"),
        refusal=refusal, fault=None, exec_rec=record, elapsed_ms=elapsed,
    )


def check_case(writer, inputs, binary, case, expected, *, negative=False):
    observed, record, elapsed, code = probe(binary, inputs[f"bin:{BIN}"], case)
    observed["exit"] = code
    expected = {"exit": 3 if negative else 0, **expected}
    for key, value in expected.items():
        if type(value) is int:
            actual = observed.get(key)
            if isinstance(actual, str) and re.fullmatch(r"(?:0|-?[1-9][0-9]*)", actual):
                observed[key] = int(actual)
    refusal = None
    if re.fullmatch(r"FPLINE-REF-[0-9]{3}", observed.get("refusal_code", "")) and observed.get("refusal_title"):
        refusal = {"code": observed["refusal_code"], "title": observed["refusal_title"]}
    good = observed == expected
    name = f"refusal.{case}" if negative else case
    write_step(writer, name, inputs, expected, observed, good, record=record,
               elapsed=elapsed, refusal=refusal, decision="refused" if negative else "accepted")


def compiler_toolchain():
    try:
        output = subprocess.check_output(
            ["rustup", "show", "active-toolchain"], cwd=REPO, stderr=subprocess.DEVNULL, text=True, timeout=15,
        ).split()
    except (OSError, subprocess.SubprocessError):
        return ""
    return output[0] if output else ""


def start(writer_inputs, label, profile):
    return tl.TestlogWriter(BEAD, str(REPO), __file__, profile, writer_inputs, label)


def finish(writer, log):
    summary = writer.finish_and_write(str(log))
    print(tl.canonical_json(summary))
    return 0 if summary["verdict"] == "PASS" else 1


def read_lane_matrix():
    doc = tomllib.loads(LANE_PATH.read_text(encoding="utf8"))
    pinned = tomllib.loads((REPO / "rust-toolchain.toml").read_text(encoding="utf8"))["toolchain"]["channel"]
    lanes = {(row["target"], row["mode"]): row["id"] for row in doc["lane"]}
    if doc["toolchain"] != pinned or set(lanes.values()) != {"L1", "L2", "L3", "L4"} or len(lanes) != 4:
        raise ValueError("invalid BD-008 lane roster or toolchain")
    return lanes, pinned


def fa_pin():
    doc = tomllib.loads((FA / "provenance.toml").read_text(encoding="utf8"))
    observed = doc["observed_revision"]
    requested = doc["bead_requested_revision"]
    resources = doc["resource_units"]
    if (doc["bead_requested_revision_available"] is not True or requested != HISTORICAL[:9]
            or doc["historical_revision"] != HISTORICAL or resources["revision"] != RESOURCE
            or observed != "e60659d632b92307f7bec163d1999747f9ada9c2"):
        raise ValueError("FA snapshot substitution")
    expected = {"fa_revision": observed, "historical_revision": HISTORICAL, "resource_revision": RESOURCE,
                "matched_files": 4, "matched_qty_goldens": 2}
    files = {row["path"]: row["sha256"] for row in doc["file"]}
    names = {"fa-units.toml", "fa-rounding-laws.toml", "FA-LICENSE.txt"}
    if set(files) != names or len(doc["file"]) != len(names) or not EXACT_COMMIT.fullmatch(observed):
        raise ValueError("invalid FA comparison provenance")
    matches = 0
    for name in sorted(names):
        matches += compare_digest(digest(FA / name), f"sha256:{files[name]}")
    newer = FA / "fa-current-units.toml"
    matches += compare_digest(digest(newer), "sha256:" + resources["sha256"])
    before, after = (tomllib.loads(p.read_text(encoding="utf8"))["unit"] for p in (FA / "fa-units.toml", newer))
    if len(after) != 21 or len(before) != 13 or after[:13] != before:
        raise ValueError("FA unit registry is not an append-only extension")
    goldens = 0
    for code in ("usd", "cad"):
        expect = wire_expected(WIRE[f"wire_golden_{code}"], observed)["fmt_qty_hex"]
        goldens += (GOLDEN / f"{code}.bin").read_bytes().hex() == expect
    return expected, {**expected, "matched_files": matches, "matched_qty_goldens": goldens}


def expected_cases(revision):
    for case, values in WIRE.items():
        yield case, wire_expected(values, revision), False
    for case, values in INVOICES.items():
        yield case, invoice_expected(values), False
    yield "split", {
        f"{sign}.{name}": value * multiplier
        for sign, multiplier in (("debit", 1), ("credit", -1))
        for name, value in (("shipper-a", 3334), ("shipper-b", 3333), ("shipper-c", 3333), ("total", 10000))
    } | {"debit.currency": "USD", "credit.currency": "USD"}, False
    yield "fx", {
        "currency": "USD", "minor": 73000, "claim": "clm_bd015-fixture-fx",
        "date": "2026-11-30", "rate": "73/100", "rounding_law": 3,
    }, False
    for case, (detail, fix) in REFUSALS.items():
        yield case, {
            "refusal_code": "FPLINE-REF-182", "refusal_title": "CurrencyMismatch",
            "refusal_detail": detail, "fix": {"kind": "instruction", "text": fix},
        }, True
    yield "overflow", {"typed_error": "Overflow"}, True
    yield "wrong_wire_currency", {"typed_error": "Invalid", "field": "money currency basis"}, True
    yield "wrong_wire_kind", {"typed_error": "Invalid", "field": "money kind"}, True
    yield "unmapped_fa_currency", {"typed_error": "UnsupportedCurrency", "currency": "MXN"}, True
    yield "compile_fail", {"same_currency_exit": 0, "cross_currency_exit": 1, "diagnostic": "E0308"}, False


def run_lane(log, binary):
    inputs = pins()
    build_digest = tl.blake3_file(str(binary))
    inputs[f"bin:{BIN}"] = build_digest
    obs, record, elapsed, exit_code = probe(binary, build_digest, "lane")
    git_label, fallback = tl.commit_digest(str(REPO), list(inputs.values()))
    source_stamp = obs.get("build_source", "")
    candidate = source_stamp if EXACT_COMMIT.fullmatch(source_stamp) else "unstamped"
    inputs["commit"] = tl.blake3_bytes(candidate.encode()) if EXACT_COMMIT.fullmatch(candidate) else fallback
    profile, target = obs.get("profile", ""), obs.get("target", "")
    writer = start(inputs, candidate, profile)

    expected, observed = fa_pin()
    write_step(writer, "fa.pin", inputs, expected, observed, expected == observed)
    lanes, pinned = read_lane_matrix()
    active = compiler_toolchain() if exit_code == 0 else ""
    machine = tl.detect_lane()
    lane_id = lanes.get((target, profile))
    good = (
        exit_code == 0 and lane_id is not None and HOSTS.get(target) == machine
        and obs.get("compiler_host") == target and active == f"{pinned}-{target}"
        and EXACT_COMMIT.fullmatch(obs.get("compiler_commit", "")) is not None
        and obs.get("compiler_release", "").endswith("-nightly")
        and obs.get("debug_assertions") == str(profile == "debug").lower()
        and (not source_stamp or git_label in ("snapshot", source_stamp))
    )
    write_step(
        writer, "lane.identity", inputs, {"valid_lane": True},
        {**obs, "lane_id": lane_id, "candidate": candidate, "machine": machine,
         "active_toolchain": active, "valid_lane": good}, good, elapsed=elapsed, record=record,
    )

    for case, answer, negative in expected_cases(expected["fa_revision"]):
        check_case(writer, inputs, binary, case, answer, negative=negative)
    return finish(writer, log)


def read_build_custody(path, trusted_digest, candidate, inputs):
    """Read a manifest pinned by the verifier through the build custodian.

    The manifest binds the candidate and full common input map. Each lane binds
    the recorded build target, profile, compiler revision and release, probe
    executable digest, and the original log and trace digests.
    """
    if SHA256.fullmatch(trusted_digest) is None:
        raise ValueError("missing trusted SHA-256 digest for BD-015 build custody")
    raw = path.read_bytes()
    if not compare_digest(trusted_digest, "sha256:" + hashlib.sha256(raw).hexdigest()):
        raise ValueError("BD-015 build custody digest mismatch")
    document = json.loads(raw)
    if (
        document["schema"] != CUSTODY_SCHEMA or document["candidate"] != candidate
        or document["pins"] != inputs
    ):
        raise ValueError("BD-015 build custody does not bind this exact candidate and its inputs")
    lanes = document["lanes"]
    matrix, _ = read_lane_matrix()
    by_id = {lane_id: identity for identity, lane_id in matrix.items()}
    if len(lanes) != 2:
        raise ValueError("BD-015 build custody must cover exactly two distinct lanes")
    for lane_id, entry in lanes.items():
        if (
            by_id.get(lane_id) != (entry["target"], entry["profile"])
            or EXACT_COMMIT.fullmatch(entry["compiler_commit"]) is None
            or not entry["compiler_release"].endswith("-nightly")
            or BLAKE3.fullmatch(entry["binary_digest"]) is None
            or BLAKE3.fullmatch(entry["log_digest"]) is None
            or BLAKE3.fullmatch(entry["trace_digest"]) is None
        ):
            raise ValueError("invalid independent BD-015 lane identity")
    return lanes


def read_lane_log(path, candidate, inputs, custody):
    raw = path.read_bytes()
    log_digest = tl.blake3_bytes(raw)
    matches = [
        (lane_id, entry) for lane_id, entry in custody.items()
        if compare_digest(log_digest, entry["log_digest"])
    ]
    if len(matches) != 1:
        raise ValueError("BD-015 log does not match a unique independently verified lane")
    lane_id, provenance = matches[0]
    records = [json.loads(row) for row in tl.ndjson_lines(raw)]
    start_inputs = records[0]["inputs"]
    steps = records[1:-1]
    if tuple(row["step"] for row in steps) != STEPS or records[-1]["verdict"] != "PASS" or any(
        row["verdict"] != "PASS" for row in steps
    ):
        raise ValueError("incomplete or non-passing BD-015 lane")
    lane = {k: field.get("v") for k, field in steps[1]["observed"]["v"].items()}
    lanes, pinned = read_lane_matrix()
    target, profile = lane.get("target"), lane.get("profile")
    binary_digest = provenance["binary_digest"]
    expected_inputs = inputs | {f"bin:{BIN}": binary_digest}
    receipt, trace = tl.validate_log_bytes(
        raw, expected_bead=BEAD, expected_bin_digests={BIN: binary_digest}, log_path=path,
    )
    valid = (
        lane.get("lane_id") == lane_id == lanes.get((target, profile))
        and lane.get("machine") == HOSTS.get(target) and lane.get("compiler_host") == target
        and lane.get("active_toolchain") == f"{pinned}-{target}" and lane.get("valid_lane") is True
        and lane.get("debug_assertions") == str(profile == "debug").lower()
        and lane.get("candidate") == candidate and lane.get("build_source") == candidate
        and all(lane.get(key) == provenance[key] for key in ("target", "profile", "compiler_commit", "compiler_release"))
        and start_inputs == expected_inputs
        and compare_digest(trace, provenance["trace_digest"])
    )
    if not valid:
        raise ValueError("invalid named lane, verified toolchain or exact candidate")
    fa_expected, fa_observed = fa_pin()
    if fa_expected != fa_observed:
        raise ValueError("current FA comparison fixture is invalid")
    answers = {"fa.pin": fa_expected}
    for case, values, negative in expected_cases(fa_expected["fa_revision"]):
        answers[f"refusal.{case}" if negative else case] = {"exit": 3 if negative else 0, **values}
    for row in steps:
        if row["inputs"] != start_inputs:
            raise ValueError("inconsistent BD-015 lane input pins")
        step = row["step"]
        execution = row["exec"]
        if step == "fa.pin":
            if execution is not None:
                raise ValueError("unexpected process on FA fixture verification")
        else:
            case = "lane" if step == "lane.identity" else step.removeprefix("refusal.")
            expected_exit = 3 if step.startswith("refusal.") else 0
            if (
                execution is None or execution["bin"] != BIN or execution["exit"] != expected_exit
                or execution["outcome"] != "exit_no_envelope"
                or execution["argv"] != [BIN, *PROBE_ARGS]
                or not isinstance(execution["env"], dict)
                or execution["env"].get("FPLINE_E2E_MONEY_CASE") != case
            ):
                raise ValueError("missing or mismatched library execution in BD-015 lane")
        if step != "lane.identity":
            answer = tl.capture_typed_value(answers[step])
            if row["expected"] != {**answer, "src": "spec:BD-015"} or row["observed"] != answer:
                raise ValueError("passing BD-015 observation differs from its expected value")
    results = {
        row["step"]: {
            key: row[key] for key in ("expected", "observed", "decision", "refusal")
        } | {"exit": row["exec"]["exit"] if row["exec"] else None}
        for row in steps if row["step"] != "lane.identity"
    }
    return lane, results, receipt, trace, binary_digest


def compare_lanes(log, candidate, custody_path, custody_digest, first, second):
    inputs = pins()
    label, inputs["commit"] = tl.commit_digest(str(REPO), list(inputs.values()))
    writer = start(inputs, label, "comparison")
    expected = {"distinct_lanes": True, "trusted_custody_and_inputs": True,
                "same_compiler": True, "exact_results": True}
    observed, evidence = {}, {}
    try:
        if EXACT_COMMIT.fullmatch(candidate) is None or label != candidate:
            raise ValueError("BD-015 comparison must run from the explicitly named candidate checkout")
        custody = read_build_custody(custody_path, custody_digest, candidate, inputs)
        a, result_a, digest_a, trace_a, bin_a = read_lane_log(first, candidate, inputs, custody)
        b, result_b, digest_b, trace_b, bin_b = read_lane_log(second, candidate, inputs, custody)
        evidence = {"build_custody": custody_digest, "lane_a_log": digest_a, "lane_a_trace": trace_a,
                    "lane_b_log": digest_b, "lane_b_trace": trace_b}
        differing = [key for key in result_a if result_a[key] != result_b[key]]
        observed = {
            "distinct_lanes": a["lane_id"] != b["lane_id"] and digest_a != digest_b and bin_a != bin_b,
            "trusted_custody_and_inputs": True,
            "same_compiler": (a["compiler_commit"], a["compiler_release"]) == (b["compiler_commit"], b["compiler_release"]),
            "exact_results": not differing,
            "lane_a": a["lane_id"], "lane_b": b["lane_id"], "differing_steps": differing,
        }
        good = all(observed[key] == expected[key] for key in expected)
        reason = "independent lanes, input pins, compiler, or exact results disagree"
    except (AssertionError, OSError, ValueError, KeyError, IndexError, TypeError, AttributeError):
        good = False
        reason = "candidate checkout, independent build custody, or original lane evidence failed validation"
    write_step(writer, "lane.compare", inputs | evidence, expected, observed, good, reason=reason)
    return finish(writer, log)


def main():
    mode, log, *args = sys.argv[1:]
    if mode == "run" and len(args) == 1:
        return run_lane(Path(log), Path(args[0]).resolve())
    if mode == "compare" and len(args) == 5:
        candidate, custody, trusted_digest, first, second = args
        return compare_lanes(Path(log), candidate, Path(custody), trusted_digest, Path(first), Path(second))
    raise SystemExit("invalid BD-015 driver arguments")


if __name__ == "__main__":
    sys.exit(main())
