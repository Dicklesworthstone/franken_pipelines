"""Collect BD-021 measurements or compare the four pinned BD-008 builds.

bash tests/e2e/bd-021-gate-units-det.sh --compare OUTPUT CANDIDATE
    --lane LOG CAS_ROOT PROBE_DIGEST XTASK_DIGEST  (once per L1-L4)
    --money CUSTODY SHA256 FIRST_LOG SECOND_LOG   (BD-015's verified pair)

Use the bd021_compare_four_builds Cargo wrapper for CAS validation and storage.
Trust the build custodian's digests, never a candidate's summary. Measurements
and comparison are provisional until BD-265 review and BD-276 replay.
"""
import argparse
import csv
import datetime
from fractions import Fraction
import hashlib
from hmac import compare_digest
import importlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time
import tomllib

import cargo_parent
import testlog_v1 as tl

money = importlib.import_module("bd-015-money-roundtrip")
ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-021"
SCRIPT = "tests/e2e/bd-021-gate-units-det.sh"
FILES = {
    "fixtures": "fixtures/golden/registry/tolerances/canonical.toml",
    "unit_tolerances": "fixtures/golden/units/tolerances.toml",
    "unit_constants": "fixtures/golden/units/constants.toml",
    "unit_pins": "fixtures/golden/units/constants.sha256",
    "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml",
    "tolerances": "registries/tolerances.toml",
    "budgets": "registries/budgets.toml",
    "cast_exemptions": "registries/claim_cast_exemptions.toml",
    "stack_lock": "franken-stack.lock",
    "cargo_lock": "Cargo.lock",
    "toolchain": "rust-toolchain.toml",
    "lanes": "docs/delivery/lanes.toml",
    "roster": "docs/delivery/roster.toml",
    "civil_1900_2200": "crates/fpline-time/fixtures/civil_1900_2200.csv",
    "civil_manifest": "crates/fpline-time/fixtures/regression_manifest.json",
    "chicago_days": "crates/fpline-time/fixtures/chicago_gasdays_2026_2030.csv",
    "tzif_chicago": "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif",
    "blake3_vectors": "crates/fpline-core/fixtures/blake3/test_vectors.json",
    "ka_sub_12_inputs": "fixtures/golden/det/ka-sub-12/inputs.bin",
    "ka_sub_12_manifest": "fixtures/golden/det/ka-sub-12/manifest.toml",
    "fa_provenance": "crates/fpline-money/fixtures/provenance.toml",
    "fa_tables": "crates/fpline-money/fixtures/fa-units.toml",
    "fa_resources": "crates/fpline-money/fixtures/fa-current-units.toml",
    "schema": "crates/fpline-coupon/schema/testlog-1.json",
    "probe": "crates/fpline-coupon/tests/e2e_bd_021.rs",
    "quantity": "crates/fpline-coupon/tests/bd021/quantity.rs",
    "checker": "crates/fpline-coupon/tests/bd021/evidence.rs",
    "driver": "tests/e2e/bd_021.py",
    "script": "tests/e2e/bd-021-gate-units-det.sh",
    "validator": "tests/e2e/testlog_v1.py",
    "money_check": "tests/e2e/bd-015-money-roundtrip.py",
}
POSITIVES = ("dth", "mcf", "bbl", "min", "max", "negative", "precision2", "precision3", "usd", "cad")
CONTROL = {
    "pressure": ("pub fn pressure(psia: f64) { let _ = psia; }\n", "bare_float_signature"),
    "bad_cast": ("pub fn bad_cast(x: u64) -> f64 { x as f64 }\n", "bare_float_cast"),
}
REFUSALS = dict(support_mismatch=103, basis_mismatch=180, pressure_unit=180, missing_hv=181, currency_mismatch=182,
                gauge_pressure=183, undeclared_unit=184, gas_day_boundary=186, missing_tolerance=187)
SEED = 0x3814000000002026
PIN = tl.blake3_bytes
TYPED = tl.capture_typed_value
EXECS = ("exec.xtask_check_claims", "exec.seed_pressure", "exec.seed_bad_cast")
TOLS = {"ka.factor_01": "TOL-KA-SUB-01", "ka.ka_sub_02": "TOL-KA-SUB-02",
        "prop.roundtrip": "TOL-BD014-ROUNDTRIP"}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def toml(key):
    return tomllib.loads((ROOT / FILES[key]).read_text(encoding="utf8"))


def rational(row):
    return Fraction(int(row["numerator"]), int(row["denominator"]))


def inputs():
    pins = {role: tl.blake3_file(str(ROOT / path)) for role, path in FILES.items()}
    for name in (*POSITIVES, "fraction"):
        pins["fmt_qty_1_" + name] = tl.blake3_file(str(money.GOLDEN / (name + ".bin")))
    expected_constants = "sha256:" + (ROOT / FILES["unit_pins"]).read_text().split()[0]
    require(compare_digest(money.digest(ROOT / FILES["unit_constants"]), expected_constants), "unit definitions changed")
    manifest = toml("ka_sub_12_manifest")
    require(manifest["count"] == 10000 and manifest["inputs_blake3"] == pins["ka_sub_12_inputs"]
            and manifest["inputs_bytes"] == (ROOT / FILES["ka_sub_12_inputs"]).stat().st_size == 240016
            and compare_digest(money.digest(ROOT / FILES["ka_sub_12_inputs"]), "sha256:" + manifest["inputs_sha256"]),
            "KA-SUB-12 inputs changed")
    temporal = json.loads((ROOT / FILES["civil_manifest"]).read_bytes())
    for role in ("civil_1900_2200", "chicago_days"):
        fixture = ROOT / FILES[role]
        provenance = temporal["files"][fixture.name]
        require("blake3:" + provenance["blake3"] == pins[role] and fixture.stat().st_size == provenance["bytes"]
                and compare_digest(money.digest(fixture), "sha256:" + provenance["sha256"]), "civil fixture changed")
    require(temporal["civil_rows"] == 109938, "civil table coverage")
    require(len(json.loads((ROOT / FILES["blake3_vectors"]).read_bytes())["cases"]) == 35, "vector count")
    expected, observed = money.fa_pin()
    require(expected == observed, "unverified FA currency rows")
    tol_rows = {row["id"]: row for k in ("fixtures", "unit_tolerances") for row in toml(k)["tolerances"]}
    for name, value in zip(TOLS.values(), (Fraction(1, 10**10), Fraction(1, 10**9), 1), strict=True):
        row = tol_rows[name]
        require(row["class"] == "WithinTol" and row["kind"] == "abs" and rational(row["value"]) == value,
                f"unregistered or altered tolerance {name}")
    return pins


def wire(parts):
    """Reference neutral framing independent of both checked Rust adapters."""
    body = int(parts["mantissa"]).to_bytes(16, "little", signed=True)
    body += bytes(parts[k] for k in ("scale", "source_scale", "reporting_scale"))
    for key in ("kind", "basis"):
        name = parts[key].encode("ascii")
        body += struct.pack("<H", len(name)) + name
    body += b"\0" if parts["currency"] is None else b"\1" + parts["currency"].encode("ascii")
    return struct.pack("<4sHHI", b"FPLN", 1, 1, len(body)) + body + struct.pack("<I", money.crc32c(body))


def quantities():
    goldens = {name: json.loads((money.GOLDEN / f"{name}.json").read_bytes())
               for name in (*POSITIVES, "fraction")}
    for name, parts in goldens.items():
        require(wire(parts) == (money.GOLDEN / f"{name}.bin").read_bytes(), f"{name} golden byte mismatch")
    valid = {k: goldens[k] for k in POSITIVES}
    valid["usd_precision"] = dict(goldens["usd"], mantissa="-123400", scale=4, source_scale=6)
    valid["cad_large"] = dict(goldens["cad"], mantissa="100000001")
    cases = {}
    revision = toml("fa_provenance")["observed_revision"]
    for name, p in valid.items():
        digest = PIN(wire(p))
        fields = [str(p[k]) for k in ("mantissa", "scale", "source_scale", "reporting_scale", "kind", "basis")]
        fields.extend([p["currency"] or "-", digest[7:]])
        if p["currency"]:
            cents, remainder = divmod(int(p["mantissa"]) * 100, 10**p["scale"])
            require(not remainder, "not exact cents")
            reference = money.wire_expected((p["currency"], cents, p["scale"], p["source_scale"],
                                             p["reporting_scale"]), revision)
            require(reference["fmt_qty_hex"] == wire(p).hex(), "BD-015 wire disagreement")
            amount = PIN(bytes.fromhex(reference["fa_amount_hex"]))[7:]
            fields.extend([f"{rev}:0:{amount}" for rev in (money.HISTORICAL, revision, money.RESOURCE)])
        cases[name] = (digest, "|".join(fields), None)
    dth, usd = goldens["dth"], goldens["usd"]
    for name, p, error in [
        ("wrong_kind", dth, 180),
        ("wrong_basis", dict(dth, basis="BASE-US-1473-60F-DRY"), 180),
        ("unknown_basis", dict(dth, basis="BASE-UNKNOWN"), 184),
        ("physical_currency", dict(dth, currency="USD"), 180),
        ("fraction", goldens["fraction"], 184),
        ("money_kind", dth, 'Invalid("money kind")'),
        ("money_basis", dict(usd, basis="CAD"), 'Invalid("money currency basis")'),
        ("missing_currency", dict(usd, currency=None), 'Invalid("missing currency")'),
        ("unsupported_currency", dict(usd, currency="EUR", basis="EUR"), 'UnsupportedCurrency("EUR")'),
        ("fractional_cent", dict(usd, mantissa="-501", scale=3), "PrecisionLoss"),
    ]:
        code = error if isinstance(error, int) else None
        reason = f"FPLINE-REF-{code}" if code else error
        cases[name] = (PIN(wire(p)), reason + "|exit=3", code)
    return cases


def roundtrips():
    """Half-even at each declared scale. Do not fold both roundings into one."""
    constants = {r["id"]: rational(r) for r in toml("unit_constants")["constants"]}
    factors = (Fraction(14730, 14696), constants["CONST-DTH-IT-GJ"],
               constants["CONST-BTU-IT-J"] / Fraction(105480, 100), 10 * constants["CONST-BARREL-M3"])
    samples = [0, -1, 1, -1_000_000, 1_000_000]
    state = SEED
    for i in range(64):
        state = (state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        samples.append((-1 if i % 3 == 0 else 1) * (state % 10_000_000 + 1))
    buf = bytearray()
    worst = 0
    for n in samples:
        for factor in factors:
            forward = round(n * factor)
            back = round(forward / factor)
            worst = max(worst, abs(n - back))
            for mantissa in (n, forward, back):
                buf.extend(mantissa.to_bytes(16, "little", signed=True))
    require(len(buf) == 276 * 48 and worst <= 1, "reference round-trip drift")
    return worst, PIN(bytes(buf))


def digest_value(digest):
    return {"t": "digest", "v": digest}


def exact(mantissa, scale, kind, basis):
    return dict(t="exact", v=str(mantissa), scale=scale, kind=kind, basis=basis)


def number(value):
    return dict(t="f64", v=repr(float(value)), bits=struct.pack(">d", float(value)).hex())


def answers():
    constants = {r["id"]: rational(r) for r in toml("unit_constants")["constants"]}
    atm = constants["CONST-ATM-PA"] / constants["CONST-PSI-PA"]
    ratio = Fraction(14730, 14696)
    worst, digest = roundtrips()
    with (ROOT / FILES["chicago_days"]).open(encoding="ascii") as handle:
        days = {row["date"]: row for row in csv.DictReader(handle)}
    endpoints = {}
    for key, date, length in [("spring", "2027-03-13", 23), ("fall", "2027-11-06", 25)]:
        a, b = [int(days[date][k + "_unix_seconds"]) for k in ("start", "end")]
        require(b - a == length * 3600 and int(days[date]["hours"]) == length, f"wrong {key} gas day")
        endpoints[key + "_start"], endpoints[key + "_end"] = a, b
    require(abs(ratio - Fraction("1.0023135547")) <= Fraction(1, 10**10)
            and abs(atm - Fraction("14.695948776")) <= Fraction(1, 10**9)
            and constants["CONST-DTH-IT-GJ"] == Fraction("1.05505585262")
            and constants["CONST-BARREL-M3"] == Fraction("0.158987294928"), "reference units shifted")
    observed = {
        "ka.factor_01": number(ratio),
        "ka.ka_sub_01": exact(round(1_000_000 * ratio), 3, "gas_volume", "BASE-REF-14696-60F-DRY"),
        "ka.ka_sub_02": number(atm),
        "ka.ka_sub_03": exact(105505585262, 11, "energy", "SI"),
        "ka.ka_sub_05": exact(158987294928, 12, "liquid_volume", "BASE-M3-60F-GSV"),
        "ka.ka_sub_04": TYPED(109938),
        "ka.gas_day_utc": TYPED(endpoints),
        "ka.ka_sub_08": TYPED(True),
    }
    extras, refusals, decisions = {}, {}, {}
    registry = {row["code"]: row for row in toml("registry")["refusal"]}

    def refused(step, code):
        row = registry[code]
        require(row["exit"] == 3, f"unexpected refusal exit {code}")
        refusals[step] = dict(code=row["id"], title=row["name"])
        decisions[step] = "refused"

    for name, (pin, result, code) in quantities().items():
        step = "quantity." + name
        observed[step] = TYPED(result)
        extras[step] = {"neutral_wire": pin}
        if code is not None:
            refused(step, code)
        elif result.endswith("|exit=3"):
            decisions[step] = "rejected"
    observed.update({
        "prop.shuffled": TYPED(True),
        "det.blake3_vectors": TYPED(35),
        "det.ka_sub_12": digest_value(toml("ka_sub_12_manifest")["expected_output_blake3"]),
        "prop.roundtrip": TYPED(worst),
        "prop.bytes": digest_value(digest),
    })
    for tag, code in REFUSALS.items():
        step = "refuse." + tag
        refused(step, code)
        observed[step] = dict(t="refusal", **refusals[step])
    expected = dict(observed, **{"ka.factor_01": number(1.0023135547), "ka.ka_sub_02": number(14.695948776),
                                "prop.roundtrip": TYPED(0), "prop.bytes": None})
    return expected, observed, extras, refusals, decisions


def check_cas(store, root, data):
    """A BD-021 measurement fits a single BD-024 leaf."""
    require(money.BLAKE3.fullmatch(root) and 0 < len(data) <= 4 * 1024 * 1024, "invalid log root or size")
    content = bytes.fromhex(PIN(data)[7:])
    require(PIN(b"fpline.cas.v1.leaf\0" + struct.pack("<II", 0, len(data)) + content) == root,
            "incorrect log CAS digest")
    manifest = (store / "roots" / (root[7:] + ".root")).read_bytes()
    body = bytes.fromhex(root[7:]) + struct.pack("<QB32sI", len(data), 1, hashlib.sha256(data).digest(), 1)
    body += struct.pack("<II32sB", 0, len(data), content, 0)
    require(manifest == struct.pack("<4sHHI", b"FPLN", 0xCA51, 1, len(body)) + body
            + struct.pack("<I", money.crc32c(body)), "missing or mismatched CAS manifest")
    require((store / "chunks" / (content.hex() + ".chunk")).read_bytes() == data, "log bytes differ from CAS")


def classify(prefix, observed, fields):
    if observed["t"] == "map":
        require(observed["v"], "empty output map")
        for key, value in observed["v"].items():
            classify(prefix + "." + key, value, fields)
        return
    require(prefix not in fields and observed["t"] in ("int", "exact", "bool", "str", "refusal", "f64", "digest"),
            f"unclassified or duplicate output {prefix}")
    fields[prefix] = "BitwisePortable" if observed["t"] in ("f64", "digest") else "Exact"


def check_claims(records, expected, observed, extras, decisions):
    for step in EXECS:
        row, execution = records[step], records[step]["exec"]
        argv = execution["argv"]
        require(execution["bin"] == "xtask" and execution["outcome"] == "exit_no_envelope"
                and execution["env"] == {"TZ": "UTC"} and argv[:2] == ["check-claims", "--json"],
                f"unexpected checker command at {step}")
        if step == EXECS[0]:
            require(len(argv) == 2 and execution["exit"] == 0, "check-claims did not succeed")
            values = row["observed"]["v"]
            crates = [r["crate"] for r in toml("budgets")["crate"] if r["layer"] in ("K", "E")]
            scanned = [c for c in crates if (ROOT / "crates" / c / "Cargo.toml").is_file()]
            casts = len(toml("cast_exemptions")["cast"])
            count = int(values["exemptions"]["v"])
            files = int(values["files"]["v"])
            digest = values["exemption_digest"]["v"]
            require(len(scanned) > 0 and files >= len(scanned) and count >= casts > 0
                    and money.BLAKE3.fullmatch(digest), "invalid check-claims coverage")
            report = TYPED(dict(registered=len(crates), scanned=len(scanned), files=files, exemptions=count,
                                casts=casts, violations=0))
            report["v"]["exemption_digest"] = digest_value(digest)
            expected[step], observed[step], decisions[step] = None, report, "accepted"
        else:
            name = step.removeprefix("exec.seed_")
            source, control = CONTROL[name]
            require(execution["exit"] == 1 and len(argv) == 4 and argv[2] == "--crate-dir"
                    and argv[3].startswith("fpline-ratebase=") and argv[3].endswith("/" + name),
                    f"{name} was not rejected in K")
            extras[step] = {"public_signature": PIN(source.encode())}
            expected[step] = observed[step] = TYPED(control)
            decisions[step] = "rejected"


def seed_for(step):
    if step.startswith("prop."):
        limit = "22" if step == "prop.shuffled" else "64"
        return dict(kind="generator", value=str(SEED), range=dict(lo="0", hi=limit))
    fixtures = {
        "ka.factor_01": "ka-sub-01", "ka.ka_sub_01": "ka-sub-01", "ka.ka_sub_02": "ka-sub-02",
        "ka.ka_sub_03": "ka.ka_sub_03", "ka.ka_sub_05": "ka.ka_sub_05",
        "ka.ka_sub_04": "civil_1900_2200.csv", "ka.gas_day_utc": "chicago_gasdays_2026_2030.csv",
        "ka.ka_sub_08": "fa:" + toml("fa_provenance")["observed_revision"],
        "det.blake3_vectors": "blake3-1.8.2-vectors", "det.ka_sub_12": "ka-sub-12",
    }
    if step.startswith(("quantity.", "exec.seed_")):
        return dict(kind="fixture", value=step.removeprefix("quantity.").removeprefix("exec.seed_"))
    if step in fixtures:
        return dict(kind="fixture", value=fixtures[step])
    return dict(kind="none", value=None)


def check_results(rows, pins, checker):
    expected, observed, extras, refusals, decisions = answers()
    records = {r["step"]: r for r in rows}
    if checker:
        check_claims(records, expected, observed, extras, decisions)
    ordered = ["run.start", "lane.identity", *observed, "det.classification_complete", "run.end"]
    require([r["step"] for r in rows] == ordered, "missing, extra, duplicate or reordered step")
    sources = {"ka.ka_sub_04": "fixture:civil_1900_2200.csv",
               "ka.gas_day_utc": "fixture:chicago_gasdays_2026_2030.csv",
               "det.blake3_vectors": "fixture:blake3/test_vectors.json",
               "det.ka_sub_12": "fixture:ka-sub-12/manifest.toml",
               "exec.seed_pressure": "spec:BD-007", "exec.seed_bad_cast": "spec:BD-007"}
    fields, outputs = {}, {}
    for step, answer in observed.items():
        row = records[step]
        exp = expected[step]
        expected_value = dict(exp, src=sources.get(step, "spec:BD-021")) if exp else None
        tolerance = TOLS.get(step)
        comparison = "tol" if tolerance else ("none" if exp is None else "eq")
        gate = "GATE-DET-01" if step.startswith("det.") or step == "prop.shuffled" else "GATE-UNITS-01"
        require(row["inputs"] == pins | extras.get(step, {}) and row["seed"] == seed_for(step)
                and row["gate"] == gate and row["stage"] is None
                and row["expected"] == expected_value and row["observed"] == answer
                and row["cmp"] == comparison and row["tolerance_id"] == tolerance
                and row["decision"] == decisions.get(step, "measured") and row["refusal"] == refusals.get(step)
                and row["fault"] is None and (row["exec"] is not None) == (step in EXECS),
                f"unexpected input, output or decision at {step}")
        classify(step, answer, fields)
        encoded = json.dumps(answer, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
        outputs[step] = digest_value(PIN(encoded))
    classification = TYPED(dict(fields=fields, declared_types=True))
    classification["v"]["output_digests"] = dict(t="map", v=outputs)
    end = records["det.classification_complete"]
    require(end["inputs"] == pins and end["gate"] == "GATE-DET-01" and end["observed"] == classification
            and end["expected"] is None and end["exec"] is None and end["decision"] == "measured",
            "output classifications or per-case digests changed")
    return outputs


def check_lane(path, store, root, sources, binaries, candidate=None):
    data = path.read_bytes()
    check_cas(store, root, data)
    checker = "xtask" in binaries
    digest, trace = tl.validate_log_bytes(
        data, expected_bead=BEAD, expected_bin_digests=binaries, log_path=path,
        registries=tl.TestlogRegistries(ROOT / "registries", extra_tolerance_ids=frozenset(TOLS.values())),
        require_exec_steps=frozenset(EXECS if checker else ()), cas_crash_pack=True)
    rows = [json.loads(line) for line in tl.ndjson_lines(data)]
    require(all([row["verdict"] == "PASS" and row["reason"] is None for row in rows]),
            "a required measurement failed or did not run")
    start = rows[0]["observed"]["v"]
    identity = {k: v["v"] for k, v in rows[1]["observed"]["v"].items()}
    stamped = identity["source"]
    commit = PIN(stamped.encode()) if stamped else sources["commit"]
    pins = dict(sources, commit=commit) | {"bin:" + key: value for key, value in binaries.items()}
    require(rows[0]["inputs"] == pins == rows[1]["inputs"] and start["harness"] == digest_value(pins["schema"]),
            "build, probe, fixtures or schema changed")
    matrix, toolchain = money.read_lane_matrix()
    target, mode = identity["target"], identity["mode"]
    lane_id = matrix[(target, mode)]
    machine = money.HOSTS[target]
    require(start["determinism_lane"] == start["host"] == TYPED(machine)
            and start["build_profile"] == TYPED(mode) and identity["compiler_host"] == target
            and identity["debug_assertions"] is (mode == "debug")
            and identity["scope"] == "measurement_only" and identity["xtask_available"] is checker
            and rows[1]["exec"] is None and rows[1]["gate"] is None, "wrong target or profile")
    runner = start["runner"]
    if candidate is None:
        require(runner == tl.runner_identity() and machine == tl.detect_lane(), "unexpected worker or runner")
    else:
        require(checker and stamped == candidate and identity["active_toolchain"] == f"{toolchain}-{target}"
                and money.EXACT_COMMIT.fullmatch(identity["compiler_commit"])
                and identity["compiler_release"].endswith("-nightly"), "incomplete candidate or toolchain evidence")
        approved = [TYPED(dict(operator=r["operator"], odr=r["owner_decision_ref"], model_family=r["model_family"]))
                    for r in toml("roster")["runner"] if r["covered"] and "test" in r["assigned_scope"]]
        require(runner in approved, "unverified runner")
    outputs = check_results(rows, pins, checker)
    return dict(lane_id=lane_id, machine=machine, identity=identity, output_digests=outputs,
                run_id=rows[0]["run_id"], raw_log_digest=digest, trace_digest=trace, log_digest=root,
                binaries=binaries, records=len(rows))


def build_evidence(groups, custody_pair, sources, candidate):
    require(len(groups) == 4 and money.EXACT_COMMIT.fullmatch(candidate)
            and sources["commit"] == PIN(candidate.encode()), "need the exact four-build candidate cut")
    lanes, lane_pins = {}, {}
    for path, root, probe, checker in groups:
        require(all([money.BLAKE3.fullmatch(d) for d in (root, probe, checker)]), "missing trusted build pin")
        lane = check_lane(Path(path), Path(path + ".cas"), root, sources, dict(units=probe, xtask=checker), candidate)
        lane_id = lane["lane_id"]
        require(lane_id not in lanes, "duplicate lane or mode")
        lanes[lane_id] = lane
        for field in ("log_digest", "raw_log_digest", "trace_digest"):
            lane_pins[f"{lane_id}_{field}"] = lane[field]
        lane_pins[f"{lane_id}_probe"] = probe
        lane_pins[f"{lane_id}_xtask"] = checker
    require(set(lanes) == {"L1", "L2", "L3", "L4"}
            and len({v["binaries"]["units"] for v in lanes.values()}) == 4,
            "missing distinct named builds")
    common = lanes["L1"]
    for entry in lanes.values():
        require(entry["output_digests"] == common["output_digests"], "cross-lane output disagreement")
        for key in ("compiler_commit", "compiler_release"):
            require(entry["identity"][key] == common["identity"][key], f"different {key}")
    # Reuse the original BD-015 positive control and real compile-fail E0308
    # checks. A typed operator assertion on its own does not certify this gate.
    custody_path, trusted, first, second = custody_pair
    context = money.pins() | {"commit": sources["commit"]}
    custody = money.read_build_custody(Path(custody_path), trusted, candidate, context)
    lane_pins["bd015_custody"] = trusted
    money_results = {}
    for log in (first, second):
        row, results, receipt, trace, probe = money.read_lane_log(Path(log), candidate, context, custody)
        identity = row["lane_id"]
        require(identity not in money_results and row["compiler_commit"] == common["identity"]["compiler_commit"]
                and row["compiler_release"] == common["identity"]["compiler_release"]
                and results["compile_fail"]["observed"] == TYPED(dict(
                    same_currency_exit=0, cross_currency_exit=1, diagnostic="E0308", exit=0)),
                "missing same-currency control or usd_plus_cad diagnostic")
        lane_pins[f"{identity}_bd015"] = receipt
        lane_pins[f"{identity}_bd015_trace"] = trace
        lane_pins[f"{identity}_bd015_probe"] = probe
        money_results[identity] = results
    one, two = money_results
    require(money_results[one] == money_results[two]
            and lane_pins[f"{one}_bd015_probe"] != lane_pins[f"{two}_bd015_probe"],
            "BD-015 evidence disagrees")
    return lane_pins, len(common["output_digests"])


def compare(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("candidate")
    parser.add_argument("--lane", nargs=4, action="append", required=True,
                        metavar=("LOG", "CAS_ROOT", "PROBE_DIGEST", "XTASK_DIGEST"))
    parser.add_argument("--money", nargs=4, required=True, metavar=("CUSTODY", "SHA256", "FIRST", "SECOND"))
    args = parser.parse_args(argv)
    out = args.out.absolute()
    require(not os.path.lexists(out), "comparison destination exists")
    out.parent.mkdir(parents=True, exist_ok=True)
    sources = inputs()
    head, sources["commit"] = tl.commit_digest(str(ROOT), list(sources.values()))
    if head == "snapshot" and os.environ.get("FPLINE_BD021_BUILD_SOURCE"):
        probe_path()
        head = os.environ["FPLINE_BD021_BUILD_SOURCE"]
        sources["commit"] = PIN(head.encode())
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "comparison", sources, head,
                              replay_argv=["bash", SCRIPT, "--compare", *argv])
    t0 = time.monotonic_ns()
    pins, count, reason = {}, 0, None
    try:
        require(head == args.candidate, "wrong candidate revision")
        pins, count = build_evidence(args.lane, args.money, sources, head)
    except (OSError, KeyError, ValueError, TypeError, AttributeError, IndexError, AssertionError, struct.error) as exc:
        print(f"BD-021 matrix rejected ({exc})", file=sys.stderr)
        reason = "candidate, four-lane inputs, outputs, claims or compiler evidence failed validation"
    for gate in ("GATE-UNITS-01", "GATE-DET-01"):
        writer.emit(step="matrix." + gate.lower().replace("-", "_"), gate=gate, inputs=sources | pins, expected=TYPED(True) |
                    {"src": "spec:BD-021"}, observed=TYPED(reason is None), cmp_op="eq",
                    verdict="FAIL" if reason else "PASS", decision="rejected" if reason else "measured",
                    reason=reason, refusal=None, fault=None, exec_rec=None,
                    elapsed_ms=(time.monotonic_ns() - t0) / 1_000_000)
    stage = Path(tempfile.mkdtemp(prefix=".bd021-matrix-", dir=out.parent)) / "run.ndjson"
    result = writer.finish_and_write(str(stage))
    if reason:
        os.link(tl.crash_pack_path(stage, writer.run_id), tl.crash_pack_path(out, writer.run_id))
    os.link(stage, out)
    result.update(log_path=str(out), scope="matrix_comparison", candidate=head, outputs_per_build=count,
                  qualification="pending_bd041_bd265_bd276", cas_import_required=True)
    print(tl.canonical_json(result))
    return 1 if reason else 0


def failure(stage, out, pins, revision, argv, rc, elapsed):
    binary = tl.blake3_file(argv[0])
    inputs = dict(pins, **{"bin:units": binary})
    writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m0", inputs, revision,
                              replay_argv=["bash", SCRIPT])
    execution = dict(bin="units", bin_digest=binary, argv=argv, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None,
                     certs=[])
    writer.emit(step="exec.units", inputs={"bin:units": binary}, expected=None,
                observed=dict(t="int", v=str(rc)), cmp_op="none", verdict="FAIL", decision="rejected",
                reason="units probe failed before producing measurements", refusal=None, fault=None,
                exec_rec=execution, elapsed_ms=elapsed)
    result = writer.finish_and_write(str(stage))
    pack = tl.crash_pack_path(stage, writer.run_id)
    require(pack.is_file(), "failed run must retain its crash pack")
    os.link(pack, tl.crash_pack_path(out, writer.run_id))
    result["log_path"] = str(out)
    print(tl.canonical_json(dict(result, scope="measurement_only")))


def probe_path():
    selected = os.environ.get("FPLINE_BD021_PROBE_BIN")
    if not selected and os.environ.get("XTASK_BIN") == "/usr/bin/false":
        return "/usr/bin/false"
    require(selected, "run the e2e_bd_021 Cargo integration test")
    parent = cargo_parent.executable()
    require(parent == Path(selected).absolute() and cargo_parent.profile_dir(parent)
            and parent.name.startswith("e2e_bd_021-"), "unexpected BD-021 probe")
    return str(parent)


def collect(argv):
    require(len(argv) <= 1, "expected one optional output path")
    probe = probe_path()
    xtask = ""
    if probe != "/usr/bin/false":
        for key in ("FPLINE_BD021_XTASK_BIN", "FPLINE_XTASK_BIN", "XTASK_BIN"):
            if os.environ.get(key):
                path = Path(os.environ[key]).absolute()
                require(path.is_file() and os.access(path, os.X_OK), "configured xtask is unavailable")
                xtask = str(path)
                break
    target = argv[0] if argv else os.environ.get("FPLINE_TESTLOG_OUT")
    if not target:
        scratch = os.environ.get("BIG_SCRATCH") or tempfile.gettempdir()
        target = Path(tempfile.mkdtemp(prefix="fpline-units-", dir=scratch)) / "bd-021.ndjson"
    out = Path(target).absolute()
    store = out.with_name(out.name + ".cas")
    require(not os.path.lexists(out) and not os.path.lexists(store), "evidence destination exists")
    out.parent.mkdir(parents=True, exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix=".bd021-", dir=out.parent)) / "run.ndjson"
    sources = inputs()
    revision, sources["commit"] = tl.commit_digest(str(ROOT), list(sources.values()))
    runners = {"FPLINE_BD021_" + k.upper(): v["v"] for k, v in tl.runner_identity()["v"].items()}
    now = datetime.datetime.now(datetime.timezone.utc)
    run_id = f"BD-021.{now:%Y%m%dT%H%M%S%fZ}.units.{os.getpid()}"
    command = [probe, "--exact", "bd021_probe_gate_units_det", "--ignored", "--nocapture", "--test-threads=1"]
    env = dict(os.environ, **runners, FPLINE_BD021_COMMIT=sources["commit"], FPLINE_BD021_LANE=tl.detect_lane(),
               FPLINE_BD021_TOOLCHAIN=money.compiler_toolchain() if probe != "/usr/bin/false" else "",
               FPLINE_BD021_XTASK_BIN=xtask, FPLINE_BD021_LOG_PATH=str(stage), FPLINE_BD021_STORE=str(store),
               FPLINE_BD021_RUN_ID=run_id, FPLINE_BD021_TS=now.isoformat(timespec="milliseconds").replace("+00:00", "Z"))
    binaries = {"units": tl.blake3_file(probe)}
    if xtask:
        binaries["xtask"] = tl.blake3_file(xtask)
    start = time.monotonic_ns()
    run = subprocess.run(command, cwd=ROOT, capture_output=True, check=False, env=env)
    elapsed = (time.monotonic_ns() - start) / 1_000_000
    if run.returncode:
        print(f"BD-021 probe exited with code {run.returncode}, evidence at {stage.parent}", file=sys.stderr)
        if not stage.is_file():
            failure(stage, out, sources, revision, command, run.returncode, elapsed)
        else:
            tl.validate_log_bytes(stage.read_bytes(), expected_bead=BEAD, expected_bin_digests=binaries,
                                  cas_crash_pack=True)
        os.link(stage, out)
        return run.returncode if run.returncode > 0 else 128 - run.returncode
    marker = b"FPLINE_BD021_SUMMARY:"
    summaries = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    require(len(summaries) == 1, f"missing or duplicate summary at {stage.parent}")
    summary = json.loads(summaries[0])
    if summary["verdict"] != "PASS":
        tl.validate_log_bytes(stage.read_bytes(), expected_bead=BEAD, expected_bin_digests=binaries,
                              cas_crash_pack=True)
        os.link(stage, out)
        failing = [row["step"] for row in map(json.loads, stage.read_bytes().splitlines()) if row["verdict"] != "PASS"]
        print(f"BD-021 failed measurements {failing} in {out}", file=sys.stderr)
        return 1
    checked = check_lane(stage, store, summary["log_digest"], sources, binaries)
    require(checked["run_id"] == run_id and summary == dict(lane=tl.detect_lane(), civil_rows=109938,
            blake3_vectors=35, ka_sub_12_output_blake3=toml("ka_sub_12_manifest")["expected_output_blake3"],
            fa_revision=toml("fa_provenance")["observed_revision"], xtask_check_claims_ran=bool(xtask),
            rust_validator_ok=True, log_digest=checked["log_digest"], raw_log_digest=checked["raw_log_digest"],
            trace_digest=checked["trace_digest"], verdict="PASS"), "mismatched BD-021 summary")
    os.link(stage, out)
    print(tl.canonical_json(dict(summary, scope="measurement_only", log_path=str(out), store=str(store),
                                 lane_id=checked["lane_id"], identity=checked["identity"],
                                 records=checked["records"], run_id=run_id)))
    return 0


if __name__ == "__main__":
    try:
        if sys.argv[1:2] == ["--compare"]:
            sys.exit(compare(sys.argv[2:]))
        sys.exit(collect(sys.argv[1:]))
    except (OSError, ValueError, TypeError, KeyError, IndexError, AssertionError, struct.error) as exc:
        print(f"BD-021 validation failed ({exc})", file=sys.stderr)
        sys.exit(8)
