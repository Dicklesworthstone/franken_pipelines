import hashlib
import json
import math
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

import testlog_v1 as tl

REPO_ROOT = os.environ.get("FPLINE_E2E_REPO_ROOT", str(Path(__file__).resolve().parents[2]))
PINNED_BLAKE3_VECTORS_SHA256 = "dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624"
BLAKE3_VECTORS_PATH = "crates/fpline-core/fixtures/blake3/test_vectors.json"
PINNED_TOOLCHAIN = "nightly-2026-08-31"
LANE_SCHEMA = "fpline.bd012_lane_receipt/1"
LANE_HOSTS = {"x86_64-unknown-linux-gnu": "x86_64-linux", "aarch64-apple-darwin": "aarch64-darwin"}
LANE_IDENTITY_TIMEOUT_SECONDS = 300


def read_blake3_oracle(root, registry):
    rows = [row for row in registry.get("packages", []) if row.get("name") == "blake3"]
    if len(rows) != 1 or rows[0].get("oracle") != BLAKE3_VECTORS_PATH:
        raise ValueError("FD-CORE-00 must identify the BLAKE3 oracle embedded by the Rust probe")
    raw = (root / rows[0]["oracle"]).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if digest != rows[0].get("oracle_sha256"):
        raise ValueError("BLAKE3 oracle SHA-256 differs from the FD-CORE-00 registry pin")
    if digest != PINNED_BLAKE3_VECTORS_SHA256:
        raise ValueError("BLAKE3 oracle SHA-256 differs from the pinned upstream fixture")
    return raw, digest


def test_registered_blake3_oracle():
    root = Path(REPO_ROOT)
    registry = tomllib.loads((root / "registries/fd-core-00.toml").read_text(encoding="utf-8"))
    _, baseline = read_blake3_oracle(root, registry)
    for field, changed, diagnostic in [
        ("oracle_sha256", "0" * 64, "oracle SHA-256 differs from the FD-CORE-00 registry pin"),
        ("oracle", "Cargo.lock", "must identify the BLAKE3 oracle embedded by the Rust probe"),
    ]:
        mutated = {
            "packages": [
                {**row, field: changed} if row.get("name") == "blake3" else row
                for row in registry["packages"]
            ]
        }
        assert changed != baseline
        try:
            read_blake3_oracle(root, mutated)
        except ValueError as exc:
            assert diagnostic in str(exc), exc
        else:
            raise AssertionError(f"substituted BLAKE3 registry field was accepted: {field}")


def lane_contract():
    root = Path(REPO_ROOT)
    lanes = tomllib.loads((root / "docs/delivery/lanes.toml").read_text(encoding="utf-8"))
    identities = {
        (LANE_HOSTS[row["target"]], row["mode"]): (row["id"], row["target"])
        for row in lanes["lane"]
    }
    if len(identities) != 4 or {lane for lane, _ in identities.values()} != {"L1", "L2", "L3", "L4"} or lanes["toolchain"] != PINNED_TOOLCHAIN:
        raise ValueError("invalid named determinism lane matrix or toolchain")
    registry = tomllib.loads((root / "registries/fd-core-00.toml").read_text(encoding="utf-8"))
    vectors_raw, _ = read_blake3_oracle(root, registry)
    vectors = json.loads(vectors_raw)["cases"]
    vectors_material = b"".join(
        bytes.fromhex(case[key][:64]) for case in vectors for key in ("hash", "keyed_hash", "derive_key")
    )
    ka = tomllib.loads((root / "fixtures/golden/det/ka-sub-12/manifest.toml").read_text(encoding="utf-8"))
    pins = {
        "blake3_vectors_all_outputs_blake3": tl.blake3_bytes(vectors_material),
        "ka_sub_12_inputs_blake3": ka["inputs_blake3"],
        "ka_sub_12_output_blake3": ka["expected_output_blake3"],
        "ka_sub_12_output_sha256": ka["expected_output_sha256"],
        "exp_max_finite_bits": ka["exp_max_finite_bits"],
        "ln_min_subnormal_bits": ka["ln_min_subnormal_bits"],
    }
    for key, value in pins.items():
        pattern = r"0x[0-9a-f]{16}" if key.endswith("_bits") else (
            r"[0-9a-f]{64}" if key.endswith("_sha256") else r"blake3:[0-9a-f]{64}"
        )
        if not re.fullmatch(pattern, value):
            raise ValueError(f"invalid checked-in pin {key}")
    return identities, pins


def validate_lane_receipt(receipt, identities, pins, label):
    errors = []
    if receipt.get("schema") != LANE_SCHEMA:
        errors.append(f"invalid_receipt_schema ({label})")
    machine, profile = receipt.get("lane_machine"), receipt.get("lane_profile")
    lane_id, target = receipt.get("lane_id"), receipt.get("target_triple")
    if profile not in ("debug", "release"):
        errors.append(f"invalid_lane_profile ({label}): {profile!r}")
    if not isinstance(machine, str) or not isinstance(profile, str) or (
        (machine, profile) not in identities or identities[machine, profile] != (lane_id, target)
    ):
        errors.append(f"invalid_lane_target ({label}): {(machine, profile, lane_id, target)!r}")
    if receipt.get("toolchain") != PINNED_TOOLCHAIN:
        errors.append(f"toolchain_mismatch ({label}): expected {PINNED_TOOLCHAIN}")
    if receipt.get("verdict") != "PASS":
        errors.append(f"receipt_not_pass ({label})")
    for key, pin in pins.items():
        if receipt.get(key) != pin:
            errors.append(f"digest_drift({key}) ({label}): does not match the checked-in pin")
    return (machine, profile, lane_id, target), errors


def probe_build_profile(probe_bin):
    directory = Path(probe_bin).parent
    if directory.name == "deps":
        return directory.parent.name
    # Cargo can put test executables in a separate build directory.
    build_unit = directory.parent
    package_dir = build_unit.parent
    build_dir = package_dir.parent
    if (directory.name == "out" and package_dir.name == "fpline-core"
            and build_dir.name == "build" and re.fullmatch(r"[0-9a-f]{16}", build_unit.name)):
        return build_dir.parent.name
    return ""


def observed_lane_fields(probe_bin, lane_machine, active_toolchain, identities):
    profile = probe_build_profile(probe_bin)
    lane_id, expected_target = identities.get((lane_machine, profile), ("", ""))
    pinned = bool(expected_target) and active_toolchain == f"{PINNED_TOOLCHAIN}-{expected_target}"
    return {
        "lane_id": lane_id,
        "lane_machine": lane_machine,
        "lane_profile": profile,
        "target_triple": expected_target if pinned else "",
        "toolchain": PINNED_TOOLCHAIN if pinned else active_toolchain,
    }


def test_lane_identity():
    identities, pins = lane_contract()
    machine = "x86_64-linux"
    target = "x86_64-unknown-linux-gnu"
    active = f"{PINNED_TOOLCHAIN}-{target}"
    receipt = {"schema": LANE_SCHEMA, "verdict": "PASS", **pins}
    suffix = "build/fpline-core/38540297a9d995a2/out/e2e_bd_012-38540297a9d995a2"
    for probe, profile, lane in (
        ("target/debug/deps/e2e_bd_012-38540297a9d995a2", "debug", "L1"),
        ("target/release/deps/e2e_bd_012-38540297a9d995a2", "release", "L2"),
        (f"target/debug/{suffix}", "debug", "L1"),
        (f"target/release/{suffix}", "release", "L2"),
    ):
        fields = observed_lane_fields(probe, machine, active, identities)
        identity, errors = validate_lane_receipt({**receipt, **fields}, identities, pins, "local")
        assert identity == (machine, profile, lane, target) and not errors, (probe, identity, errors)

    for probe in (
        "scratch/debug/e2e_bd_012",
        "target/debug/build/other/38540297a9d995a2/out/e2e_bd_012-38540297a9d995a2",
    ):
        fields = observed_lane_fields(probe, machine, active, identities)
        _, errors = validate_lane_receipt({**receipt, **fields}, identities, pins, "local")
        assert errors == [
            "invalid_lane_profile (local): ''",
            "invalid_lane_target (local): ('x86_64-linux', '', '', '')",
            f"toolchain_mismatch (local): expected {PINNED_TOOLCHAIN}",
        ], (probe, errors)

    probe = f"target/debug/{suffix}"
    for other_active in (f"stable-{target}", f"{PINNED_TOOLCHAIN}-aarch64-apple-darwin"):
        fields = observed_lane_fields(probe, machine, other_active, identities)
        _, errors = validate_lane_receipt({**receipt, **fields}, identities, pins, "local")
        assert errors == [
            "invalid_lane_target (local): ('x86_64-linux', 'debug', 'L1', '')",
            f"toolchain_mismatch (local): expected {PINNED_TOOLCHAIN}",
        ], (other_active, errors)


def run_lane_identity_case(case, args, *, cwd, env):
    entry = "tests/e2e/bd-012-core-determinism.sh"
    if not (Path(cwd) / entry).samefile(Path(__file__).resolve().with_suffix(".sh")):
        raise ValueError("lane self-test must use the adjacent BD-012 driver")
    # Bash uses PWD to construct the replay command. Keep the selected
    # checkout spelling even when its parent also has a symlink alias.
    env = {**env, "PWD": str(cwd)}
    started = time.monotonic()
    try:
        result = subprocess.run(
            ["bash", entry, *args], cwd=cwd, env=env, stdin=subprocess.DEVNULL, capture_output=True,
            text=True, timeout=LANE_IDENTITY_TIMEOUT_SECONDS,
        )
    except subprocess.TimeoutExpired as exc:
        elapsed = time.monotonic() - started
        raise AssertionError(
            f"{case} timed out after {elapsed:.1f}s (limit {LANE_IDENTITY_TIMEOUT_SECONDS}s)"
        ) from exc
    elapsed = time.monotonic() - started
    assert result.returncode == 1 and "Traceback" not in result.stderr, (
        f"{case} exited {result.returncode} after {elapsed:.1f}s\n{result.stderr}"
    )
    return result


def test_lane_crash_replay():
    script = Path(REPO_ROOT) / "tests/e2e/bd-012-core-determinism.sh"
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        out = root / "run.ndjson"
        apparent, actual = root / "apparent", root / "actual"
        apparent.mkdir()
        (actual / "nested").mkdir(parents=True)
        (apparent / "link").symlink_to(actual / "nested", target_is_directory=True)
        (apparent / "bin").write_text("different file\n", encoding="utf-8")
        (actual / "bin").symlink_to("/usr/bin/false")
        binary = str(apparent / "link" / ".." / "bin")
        assert os.path.samefile(binary, "/usr/bin/false")
        assert not os.path.samefile(os.path.abspath(binary), binary)
        a, b = (str(root / name) for name in ("absent lane a.json", "absent lane b.json"))
        def run_comparison(case, log_path):
            run_lane_identity_case(
                case,
                ["--log-out", str(log_path), "--compare-lanes", a, b],
                cwd=REPO_ROOT, env={**os.environ, "FPLINE_CORE_TEST_BIN": binary,
                                   "FPLINE_CARGO_BIN": binary, "XTASK_BIN": "",
                                   "FPLINE_LANE_RECEIPT_OUT": "", "FPLINE_BD012_EVIDENCE_DIR": "",
                                   "PYTHONDONTWRITEBYTECODE": "1"},
            )

        run_comparison("compare absent lane receipts", out)
        rows = [json.loads(line) for line in tl.ndjson_lines(out.read_bytes())]
        expected_digest = tl.blake3_file("/usr/bin/false")
        for name in ("fpline_core_test", "cargo"):
            assert rows[0]["inputs"][f"bin:{name}"] == expected_digest
            assert any(row["exec"] is not None and row["exec"]["bin"] == name for row in rows)
        end = rows[-1]
        assert end["verdict"] == "FAIL" and end["crash_pack"], end
        path = tl.crash_pack_path(out, end["run_id"])
        assert tl.blake3_file(path) == end["crash_pack"]
        pack = json.loads(path.read_bytes())
        assert "lane.compare_distinct_lanes" in pack["failed_steps"], pack
        replay = shlex.split(pack["reproduce"])
        assert replay[0] == "env" and replay[3:] == ["bash", str(script), "--compare-lanes", a, b], pack
        for assignment, name in zip(replay[1:3], ("FPLINE_CORE_TEST_BIN", "FPLINE_CARGO_BIN")):
            key, path = assignment.split("=", 1)
            assert key == name and os.path.isabs(path) and os.path.samefile(path, binary), pack

        # Exact fixture receipts can agree structurally. Even self-declared provenance
        # in these files cannot turn the comparison into a gate witness.
        identities, pins = lane_contract()
        for path, ((machine, profile), (lane, target)) in zip((a, b), sorted(identities.items())[:2]):
            Path(path).write_text(tl.canonical_json({
                **pins, "schema": LANE_SCHEMA, "verdict": "PASS",
                "candidate_rev": "a" * 40, "workflow_run_id": "12345",
                "lane_id": lane, "lane_machine": machine, "lane_profile": profile,
                "target_triple": target, "toolchain": PINNED_TOOLCHAIN,
            }), encoding="utf-8")
        structural = root / "structural.ndjson"
        run_comparison("compare structural lane receipts", structural)
        comparison, = (
            rec for rec in map(json.loads, tl.ndjson_lines(structural.read_bytes()))
            if rec["step"] == "lane.compare_distinct_lanes"
        )
        assert comparison["verdict"] == "PASS", comparison
        assert comparison["gate"] is None and comparison["stage"] is None, comparison


def link_entrypoint_checkout(checkout, registries=None):
    source = Path(REPO_ROOT)
    scripts = checkout / "tests" / "e2e"
    scripts.mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock", "clippy.toml", "crates", "data", "deny.toml", "docs",
                 "fixtures", "franken-stack.lock", "rust-toolchain.toml"):
        (checkout / name).symlink_to(source / name)
    (checkout / "registries").symlink_to(registries if registries is not None else source / "registries")
    for name in ("bd-012-core-determinism.sh", "bd-012-core-determinism.py", "testlog_v1.py"):
        (scripts / name).symlink_to(source / "tests" / "e2e" / name)


def test_damaged_oracle_pin_preserves_failure_evidence():
    source = Path(REPO_ROOT)
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        registries = root / "registries"
        registries.mkdir()
        for path in (source / "registries").iterdir():
            if path.name != "fd-core-00.toml":
                (registries / path.name).symlink_to(path)
        registry_path = source / "registries/fd-core-00.toml"
        original = registry_path.read_text(encoding="utf-8")
        old = f'oracle_sha256 = "{PINNED_BLAKE3_VECTORS_SHA256}"'
        assert original.count(old) == 1
        (registries / registry_path.name).write_text(
            original.replace(old, 'oracle_sha256 = "' + "0" * 64 + '"'), encoding="utf-8",
        )
        checkout = root / "checkout"
        link_entrypoint_checkout(checkout, registries)
        log, lane = root / "run.ndjson", root / "lane.json"
        result = run_lane_identity_case(
            "damaged BLAKE3 oracle pin",
            ["--log-out", str(log)], cwd=checkout,
            env={**os.environ, "FPLINE_CORE_TEST_BIN": "/usr/bin/false", "XTASK_BIN": "",
                 "FPLINE_LANE_RECEIPT_OUT": str(lane), "FPLINE_BD012_EVIDENCE_DIR": "",
                 "PYTHONDONTWRITEBYTECODE": "1"},
        )
        raw = log.read_bytes()
        rows = [json.loads(line) for line in tl.ndjson_lines(raw)]
        step, = (row for row in rows if row["step"] == "provenance.lane_and_fd_core_00_pins")
        diagnostic = "BLAKE3 oracle SHA-256 differs from the FD-CORE-00 registry pin"
        assert step["verdict"] == "FAIL" and step["decision"] == "refused", step
        assert step["observed"]["t"] == "map", step
        assert step["observed"]["v"]["pin_errors"] == {"t": "int", "v": "1"}, step
        assert diagnostic in step["reason"], step
        lane_step, = (row for row in rows if row["step"] == "lane.emit_and_validate_receipt")
        assert lane_step["verdict"] == "FAIL" and diagnostic in lane_step["reason"], lane_step
        assert json.loads(lane.read_bytes())["verdict"] == "FAIL"
        end = rows[-1]
        assert end["step"] == "run.end" and end["verdict"] == "FAIL" and end["crash_pack"], end
        summary = json.loads(result.stdout)
        assert summary["verdict"] == "FAIL" and summary["run_id"] == end["run_id"], summary
        binary_digest = tl.blake3_file("/usr/bin/false")
        assert tl.validate_log_bytes(
            raw, expected_bead="BD-012",
            expected_bin_digests={"fpline_core_test": binary_digest, "cargo": binary_digest},
            log_path=log,
        ) == (summary["log_digest"], summary["trace_digest"]), summary


def test_lane_crash_replay_uses_executed_cargo():
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        checkout = root / "checkout"
        link_entrypoint_checkout(checkout)

        path_bin = root / "path-bin"
        path_bin.mkdir()
        local_cargo = checkout / "cargo"
        path_cargo = path_bin / "cargo"
        for executable, code in ((local_cargo, 47), (path_cargo, 23)):
            executable.write_text(f"#!/bin/sh\nexit {code}\n", encoding="utf-8")
            executable.chmod(0o755)
        probe = root / "probe"
        probe.symlink_to("/usr/bin/false")
        env = {**os.environ, "PATH": str(path_bin) + os.pathsep + os.environ.get("PATH", os.defpath),
               "FPLINE_CORE_TEST_BIN": str(probe), "XTASK_BIN": "", "FPLINE_LANE_RECEIPT_OUT": "",
               "FPLINE_BD012_EVIDENCE_DIR": "",
               "PYTHONDONTWRITEBYTECODE": "1"}
        for index, (command, expected_cargo, expected_exit) in enumerate((
            ("cargo", path_cargo, 23), ("./cargo", local_cargo, 47),
        )):
            out = root / f"run-{index}.ndjson"
            run_lane_identity_case(
                f"replay using {command}",
                ["--log-out", str(out)], cwd=checkout,
                env={**env, "FPLINE_CARGO_BIN": command},
            )
            rows = [json.loads(line) for line in tl.ndjson_lines(out.read_bytes())]
            cargo_execs = [row["exec"] for row in rows if row["exec"] is not None and row["exec"]["bin"] == "cargo"]
            assert len(cargo_execs) == 6 and all(rec["exit"] == expected_exit for rec in cargo_execs), cargo_execs
            end = rows[-1]
            pack = json.loads(tl.crash_pack_path(out, end["run_id"]).read_bytes())
            cargo_env, = (arg for arg in shlex.split(pack["reproduce"]) if arg.startswith("FPLINE_CARGO_BIN="))
            assert os.path.samefile(cargo_env.split("=", 1)[1], expected_cargo), pack
            expected_digest = tl.blake3_file(expected_cargo)
            assert rows[0]["inputs"]["bin:cargo"] == expected_digest
            assert all(rec["bin_digest"] == expected_digest for rec in cargo_execs)


def compare_lane_receipts(path_a, path_b, identities, pins):
    def reject_duplicate_keys(pairs):
        obj = {}
        for key, value in pairs:
            if key in obj:
                raise ValueError(f"duplicate field {key!r}")
            obj[key] = value
        return obj

    errors = []
    inputs = {}
    lanes = {}
    for label, path in (("a", path_a), ("b", path_b)):
        try:
            raw = Path(path).read_bytes()
            inputs[f"lane_receipt_{label}"] = tl.blake3_bytes(raw)
            receipt = json.loads(raw, object_pairs_hook=reject_duplicate_keys)
            if not isinstance(receipt, dict):
                raise ValueError("receipt must be a JSON object")
            identity, bad = validate_lane_receipt(receipt, identities, pins, label)
            errors.extend(bad)
            lanes[f"lane_{label}"] = list(identity)
        except (OSError, ValueError) as exc:
            errors.append(f"invalid_receipt ({label}): {exc}")
    if len(lanes) == 2 and lanes["lane_a"][:2] == lanes["lane_b"][:2]:
        errors.append("same_lane_comparison_forbidden")
    return {
        "verdict": "FAIL" if errors else "PASS",
        "evidence_class": "structural",
        "comparison": None if errors else (
            "same_host_profile" if lanes["lane_a"][0] == lanes["lane_b"][0] else "cross_machine"
        ),
        "errors": errors,
        "inputs": inputs,
        **lanes,
        "toolchain": PINNED_TOOLCHAIN,
    }


def evidence_identity(env, commit, lane):
    # DSR collects run IDs on the controller. The native worker can attest
    # only to its checkout, the reviewed recipe and the observed probe.
    if "FPLINE_BD012_DSR_CANDIDATE" in env or "FPLINE_BD012_DSR_LANE" in env:
        if (not re.fullmatch(r"[0-9a-f]{40}", commit)
                or env.get("FPLINE_BD012_DSR_CANDIDATE") != commit
                or env.get("FPLINE_BD012_DSR_LANE") != lane.get("lane_id")):
            raise ValueError("BD-012 DSR evidence requires the checked-out candidate and observed lane")
        errors = validate_lane_receipt(lane, *lane_contract(), "dsr")[1]
        if errors:
            raise ValueError("; ".join(errors))
        recipe = Path(REPO_ROOT) / "docs/delivery" / f"bd-008-dsr-{lane['lane_profile']}.yaml"
        return {"candidate_rev": commit, "dsr_config_digest": tl.blake3_file(str(recipe)),
                "lane_receipt": tl.canonical_json(lane) + "\n"}
    revision = env.get("GITHUB_SHA", "")
    workflow_run = env.get("GITHUB_RUN_ID", "")
    attempt = env.get("GITHUB_RUN_ATTEMPT", "")
    if (not re.fullmatch(r"[0-9a-f]{40}", revision) or revision != commit
            or not all(re.fullmatch(r"[1-9][0-9]*", value) for value in (workflow_run, attempt))):
        raise ValueError("BD-012 evidence requires the checked-out candidate and hosted workflow run/attempt")
    return {"candidate_rev": revision, "workflow_run_id": workflow_run, "workflow_run_attempt": attempt}


def test_dsr_identity():
    identities, pins = lane_contract()
    commit = "a" * 40
    for (machine, profile), (name, target) in identities.items():
        lane = dict(pins, schema=LANE_SCHEMA, lane_machine=machine, lane_profile=profile,
                    lane_id=name, target_triple=target, toolchain=PINNED_TOOLCHAIN, verdict="PASS")
        env = {"FPLINE_BD012_DSR_CANDIDATE": commit, "FPLINE_BD012_DSR_LANE": name}
        evidence = evidence_identity(env, commit, lane)
        assert evidence["candidate_rev"] == commit and json.loads(evidence["lane_receipt"]) == lane
        assert "workflow_run_id" not in evidence
        for changed, observation in [
            (dict(env, FPLINE_BD012_DSR_CANDIDATE="b" * 40), lane),
            (dict(env, FPLINE_BD012_DSR_LANE="L0"), lane),
            (env, dict(lane, target_triple="wrong")),
            (env, dict(lane, ka_sub_12_output_blake3=tl.blake3_bytes(b"drift"))),
            ({}, lane),
        ]:
            try:
                evidence_identity(changed, commit, observation)
            except ValueError:
                continue
            raise AssertionError(f"{name} accepted inconsistent native evidence")


if sys.argv[1:] == ["--test-lane-identity"]:
    test_dsr_identity()
    test_registered_blake3_oracle()
    test_damaged_oracle_pin_preserves_failure_evidence()
    test_lane_identity()
    test_lane_crash_replay()
    test_lane_crash_replay_uses_executed_cargo()
    sys.exit(0)

if sys.argv[1:2] == ["--compare-only"]:
    if len(sys.argv) != 4:
        sys.exit("--compare-only requires two receipt JSON paths")
    try:
        result = compare_lane_receipts(sys.argv[2], sys.argv[3], *lane_contract())
    except (OSError, ValueError, KeyError, TypeError) as exc:
        result = {"verdict": "FAIL", "errors": [f"invalid_lane_contract: {exc}"]}
    passed = result["verdict"] == "PASS"
    print(tl.canonical_json(result), file=sys.stdout if passed else sys.stderr)
    sys.exit(0 if passed else 1)


PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
RECEIPT_OUT = os.environ.get("FPLINE_E2E_RECEIPT_OUT", "")
COMPARE_A = os.environ.get("FPLINE_E2E_COMPARE_A", "")
COMPARE_B = os.environ.get("FPLINE_E2E_COMPARE_B", "")

def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def sha256_file(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def probe_json_rows(stdout: str, prefix: str) -> list[dict]:
    # On a worker that runs tests on one thread, libtest prints `test <probe> ... ` and then the probe's own first
    # line on the same line, so the marker is not always at the start. It is still required, and the row is the
    # text after it.
    rows = []
    for line in stdout.splitlines():
        if prefix in line:
            try:
                row = json.loads(line.split(prefix, 1)[1])
            except ValueError:
                return []
            if not isinstance(row, dict):
                return []
            rows.append(row)
    return rows


def parse_probe_json(stdout: str) -> dict:
    rows = probe_json_rows(stdout, "BD012_JSON:")
    return rows[0] if len(rows) == 1 else {}


def diagnostic_excerpt(stderr: str, stdout: str, limit: int = 700) -> str:
    combined = (stderr or "") + ("\n" + stdout if stdout else "")
    lines = [
        ln
        for ln in combined.splitlines()
        if not ln.lstrip().startswith(("Compiling ", "Checking ", "Finished ", "Locking ", "Updating "))
    ]
    text = "\n".join(lines).strip() or combined.strip()
    if len(text) > limit:
        return "..." + text[-limit:]
    return text


def exact_binary64_sqrt_bits(bits: int) -> int:
    """Exact IEEE-754 binary64 sqrt via integer math.isqrt with round-to-nearest-even (12.2).

    Never calls host math.sqrt. Valid for all finite non-negative binary64 bit patterns.
    """
    if bits < 0 or bits >= 0x7FF0_0000_0000_0000:
        raise ValueError(f"out-of-domain binary64 bits: 0x{bits:016x}")
    if bits == 0:
        return 0
    e_field = (bits >> 52) & 0x7FF
    frac = bits & ((1 << 52) - 1)
    if e_field == 0:
        m = frac
        exp_e = -1022
        while m < (1 << 52):
            m <<= 1
            exp_e -= 1
    else:
        m = (1 << 52) | frac
        exp_e = e_field - 1023
    if (exp_e & 1) == 0:
        e_out = exp_e // 2
        scaled = m << 54
    else:
        e_out = (exp_e - 1) // 2
        scaled = m << 55
    s = math.isqrt(scaled)
    rem = scaled - s * s
    q = s >> 1
    half = s & 1
    if half == 1 and (rem > 0 or (q & 1) == 1):
        q += 1
    if q == (1 << 53):
        q >>= 1
        e_out += 1
    return ((e_out + 1023) << 52) | (q & ((1 << 52) - 1))


def build_sqrt_input_set() -> list[int]:
    """Python-owned distinct binary64 sqrt test set: required edges + seeded random values."""
    edges = [
        0x0000_0000_0000_0000,  # +0.0
        0x0000_0000_0000_0001,  # 5e-324 smallest subnormal
        0x0000_0000_0000_0002,  # 2 * min subnormal
        0x0000_0000_0000_0003,
        0x000F_FFFF_FFFF_FFFF,  # largest subnormal
        0x0010_0000_0000_0000,  # MIN_POSITIVE
        0x0010_0000_0000_0001,
        0x3FD0_0000_0000_0000,  # 0.25
        0x3FE0_0000_0000_0000,  # 0.5
        0x3FEF_FFFF_FFFF_FFFF,  # 1.0 - ulp/2
        0x3FF0_0000_0000_0000,  # 1.0
        0x3FF0_0000_0000_0001,  # 1.0 + ulp
        0x4000_0000_0000_0000,  # 2.0
        0x4008_0000_0000_0000,  # 3.0
        0x4010_0000_0000_0000,  # 4.0
        0x4022_0000_0000_0000,  # 9.0
        0x7FEF_FFFF_FFFF_FFFE,  # MAX - ulp
        0x7FEF_FFFF_FFFF_FFFF,  # MAX
    ]
    seen = set(edges)
    out = list(edges)
    state = 0xBD00_0012_5052_0064
    while len(out) < 82:
        state = (state + 0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF_FFFF
        z = state
        z = ((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9) & 0xFFFF_FFFF_FFFF_FFFF
        z = ((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB) & 0xFFFF_FFFF_FFFF_FFFF
        z = z ^ (z >> 31)
        cand = z % 0x7FF0_0000_0000_0000
        if cand not in seen:
            seen.add(cand)
            out.append(cand)
    assert len(set(out)) == len(out) and len(out) == 82
    return out


class PinnedExecutable:
    """Bind all invocations to the file measured for run.start, retaining rustup's argv[0]."""

    def __init__(self, path):
        self.path = path
        if not os.path.isabs(path) or not os.path.isfile(path) or not os.access(path, os.X_OK):
            raise ValueError("BD-012 needs an absolute executable file")
        self.identity = self._identity()
        self.digest = tl.blake3_file(path)

    def _identity(self):
        st = os.stat(self.path)
        return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns

    def run(self, args, *, cwd, env, timeout):
        if self._identity() != self.identity:
            raise ValueError("BD-012 executable changed after run.start")
        return subprocess.run([self.path, *args], cwd=cwd, env=env, capture_output=True,
                              text=True, check=False, shell=False, timeout=timeout)


def run_probe_binary(
    argv_tail: list[str],
    extra_env: dict[str, str] | None = None,
    timeout_s: float = 120.0,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    env_allow = tl.allowlisted_env()
    proc_env = dict(os.environ)
    if extra_env:
        proc_env.update(extra_env)
    t0 = tl.time.monotonic_ns()
    proc = probe.run(argv_tail, cwd=REPO_ROOT, env=proc_env, timeout=timeout_s)
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "fpline_core_test",
        "bin_digest": probe.digest,
        "argv": ["fpline_core_test", *argv_tail],
        "env": env_allow,
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, dt_ms


def _toml_val(val) -> str:
    if isinstance(val, bool):
        return "true" if val else "false"
    if isinstance(val, int):
        return str(val)
    if isinstance(val, str):
        return json.dumps(val)
    if isinstance(val, dict):
        return "{ " + ", ".join(f"{k} = {_toml_val(v)}" for k, v in val.items()) + " }"
    raise ValueError(f"unsupported [workspace.lints] value: {val!r}")


def _fixture_has_inline_lint_deny(path: str) -> bool:
    with open(path, "r", encoding="utf-8") as f:
        for raw in f:
            code = raw.split("//", 1)[0].strip()
            if code.startswith("#![deny(") or code.startswith("#![forbid(clippy"):
                return True
    return False


def prepare_clippy_workspace(ws_dir: str, members: list[tuple[str, str, bool, bool]]) -> None:
    """Hermetic throwaway Cargo workspace inheriting the REAL root [workspace.lints] (7.2)."""
    shutil.copy2(fpath("Cargo.lock"), os.path.join(ws_dir, "Cargo.lock"))
    shutil.copy2(fpath("clippy.toml"), os.path.join(ws_dir, "clippy.toml"))
    shutil.copy2(fpath("rust-toolchain.toml"), os.path.join(ws_dir, "rust-toolchain.toml"))

    with open(fpath("Cargo.toml"), "rb") as rf:
        root_cargo = tomllib.load(rf)
    ws_lints = root_cargo.get("workspace", {}).get("lints", {})
    lint_blocks: list[str] = []
    for tool_name, table in ws_lints.items():
        if isinstance(table, dict):
            lines = [f"[workspace.lints.{tool_name}]"]
            for lint_name, lint_cfg in table.items():
                lines.append(f"{lint_name} = {_toml_val(lint_cfg)}")
            lint_blocks.append("\n".join(lines))
    lints_section = ("\n\n" + "\n\n".join(lint_blocks) + "\n") if lint_blocks else ""

    member_lines = ",\n".join(f'    "{crate_name}"' for crate_name, _, _, _ in members)
    with open(os.path.join(ws_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
        f.write(
            "[workspace]\n"
            'resolver = "3"\n'
            "members = [\n"
            f"{member_lines},\n"
            "]"
            f"{lints_section}"
        )

    core_path_toml = json.dumps(fpath("crates/fpline-core"))
    for crate_name, fix_rel, need_core, need_libm in members:
        fix_abs = fpath(fix_rel)
        if _fixture_has_inline_lint_deny(fix_abs):
            raise AssertionError(
                f"{fix_rel} must not hardcode inline #![deny(...)]; it must inherit [workspace.lints]"
            )
        pkg_dir = os.path.join(ws_dir, crate_name)
        src_dir = os.path.join(pkg_dir, "src")
        os.makedirs(src_dir, exist_ok=True)
        shutil.copy2(fix_abs, os.path.join(src_dir, "lib.rs"))
        shutil.copy2(fpath("clippy.toml"), os.path.join(pkg_dir, "clippy.toml"))
        deps: list[str] = []
        if need_core:
            deps.append(f"fpline-core = {{ path = {core_path_toml} }}")
        if need_libm:
            deps.append('libm = { version = "=0.2.15", default-features = false, features = ["force-soft-floats"] }')
        deps_block = "\n".join(deps)
        with open(os.path.join(pkg_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
            f.write(
                "[package]\n"
                f'name = "{crate_name}"\n'
                'version = "0.1.0"\n'
                'edition = "2024"\n'
                "publish = false\n\n"
                "[dependencies]\n"
                f"{deps_block}\n\n"
                "[lints]\n"
                "workspace = true\n"
            )


def resolve_fixture_cargo(command: str, workspace_dir: str) -> str:
    if os.path.dirname(command):
        # The wrapper is invoked from the checkout. Keep explicit relative overrides
        # anchored there when Clippy changes into the temporary workspace.
        return shutil.which(os.path.join(REPO_ROOT, command)) or "/usr/bin/false"
    search_path = os.pathsep.join(os.path.join(workspace_dir, part) for part in os.get_exec_path())
    return shutil.which(command, path=search_path) or "/usr/bin/false"


def run_cargo_clippy_fixture(
    ws_dir: str,
    crate_name: str,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    manifest_path = os.path.join(ws_dir, "Cargo.toml")
    target_dir = os.path.join(ws_dir, "target")
    # No CLI `-D clippy::disallowed_methods`: enforcement MUST come strictly from the
    # real root `[workspace.lints]` inherited via `[lints] workspace = true` (7.2).
    argv = [
        "clippy",
        "--offline",
        "--no-deps",
        "--manifest-path",
        manifest_path,
        "-p",
        crate_name,
    ]
    env = dict(os.environ)
    for k in list(env.keys()):
        if k.startswith("CARGO_PKG_") or k in (
            "CARGO_BUILD_BUILD_DIR",
            "CARGO_MANIFEST_DIR",
            "CARGO_MANIFEST_PATH",
            "CARGO_CRATE_NAME",
            "CARGO_BIN_NAME",
            "CARGO_PRIMARY_PACKAGE",
            "CARGO_ENCODED_RUSTFLAGS",
            "RUSTFLAGS",
            "RUSTC_WRAPPER",
            "RUSTC_WORKSPACE_WRAPPER",
        ):
            env.pop(k, None)
    env["CARGO_TARGET_DIR"] = target_dir
    env["CLIPPY_CONF_DIR"] = ws_dir

    t0 = tl.time.monotonic_ns()
    proc = cargo.run(argv, cwd=ws_dir, env=env, timeout=300.0)
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "cargo",
        "bin_digest": cargo.digest,
        "argv": ["cargo", *argv],
        "env": {},
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, dt_ms


clippy_workspace = tempfile.TemporaryDirectory(prefix="bd012-clippy-")
CARGO_BIN = resolve_fixture_cargo(os.environ["FPLINE_E2E_CARGO_BIN"], clippy_workspace.name)
probe = PinnedExecutable(os.path.realpath(PROBE_BIN))
cargo = PinnedExecutable(CARGO_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
fd_core_toml_digest = tl.blake3_file(fpath("registries/fd-core-00.toml"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
clippy_toml_digest = tl.blake3_file(fpath("clippy.toml"))
toolchain_digest = tl.blake3_file(fpath("rust-toolchain.toml"))
cargo_lock_digest = tl.blake3_file(fpath("Cargo.lock"))
adr_digest = tl.blake3_file(fpath("docs/adr/ADR-SUB-001.md"))
vectors_digest = tl.blake3_file(fpath("crates/fpline-core/fixtures/blake3/test_vectors.json"))
ka_manifest_digest = tl.blake3_file(fpath("fixtures/golden/det/ka-sub-12/manifest.toml"))
ka_inputs_digest = tl.blake3_file(fpath("fixtures/golden/det/ka-sub-12/inputs.bin"))
mpfr_manifest_path = fpath("fixtures/golden/det/ka-sub-12/mpfr-oracle.toml")
mpfr_manifest_digest = tl.blake3_file(mpfr_manifest_path)
mpfr_answers_digest = tl.blake3_file(fpath("fixtures/golden/det/ka-sub-12/mpfr-answers.bin"))
world_corpus_digest = tl.blake3_file(fpath("data/fixtures/bd-012/world_id_corpus.toml"))

fixtures_bundle_digest = tl.blake3_bytes(
    tl.canonical_json({
        "blake3_vectors": vectors_digest,
        "ka_sub_12_inputs": ka_inputs_digest,
        "ka_sub_12_manifest": ka_manifest_digest,
        "ka_sub_12_mpfr_answers": mpfr_answers_digest,
        "ka_sub_12_mpfr_manifest": mpfr_manifest_digest,
        "world_corpus": world_corpus_digest,
    }).encode("utf-8")
)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, fd_core_toml_digest, budgets_digest, fixtures_bundle_digest],
)

# Keep the path components intact so the filesystem resolves symlinks before `..`.
cwd = os.getcwd()
replay_argv = [
    "env", f"FPLINE_CORE_TEST_BIN={os.path.join(cwd, PROBE_BIN)}",
    f"FPLINE_CARGO_BIN={CARGO_BIN}", "bash", SCRIPT_PATH,
]
if COMPARE_A and COMPARE_B:
    replay_argv.extend(["--compare-lanes", os.path.join(cwd, COMPARE_A), os.path.join(cwd, COMPARE_B)])

writer = tl.TestlogWriter(
    bead="BD-012",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "adr_sub_001": adr_digest,
        "bin:cargo": cargo.digest,
        "bin:fpline_core_test": probe.digest,
        "cargo_lock": cargo_lock_digest,
        "clippy_toml": clippy_toml_digest,
        "commit": commit_dig,
        "fd_core_00_toml": fd_core_toml_digest,
        "fixtures": fixtures_bundle_digest,
        "mutation_library": fixtures_bundle_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    git_label=git_label,
    replay_argv=replay_argv,
)

with open(fpath("fixtures/golden/det/ka-sub-12/manifest.toml"), "rb") as f:
    ka_manifest = tomllib.load(f)

# ----------------------------------------------------------------------------
# Step 1: Toolchain, FD-CORE-00 pins (franken-stack.lock + fd-core-00.toml + Cargo.lock),
#         ADR-SUB-001 presence, and official BLAKE3 test_vectors.json SHA-256 pin.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
pin_errors: list[str] = []

with open(fpath("rust-toolchain.toml"), "rb") as f:
    tc_doc = tomllib.load(f)
tc_channel = tc_doc.get("toolchain", {}).get("channel", "")
if tc_channel != "nightly-2026-08-31":
    pin_errors.append(f"toolchain mismatch: {tc_channel}")

with open(fpath("Cargo.lock"), "rb") as f:
    cl_doc = tomllib.load(f)
cl_pkgs = {(p.get("name"), p.get("version")): p.get("checksum", "") for p in cl_doc.get("package", [])}

with open(fpath("franken-stack.lock"), "rb") as f:
    sl_doc = tomllib.load(f)
fd_core = next((r for r in sl_doc.get("foundation", []) if r.get("id") == "FD-CORE-00"), None)
if fd_core is None:
    pin_errors.append("franken-stack.lock missing FD-CORE-00 row")
else:
    by_name = {c.get("name"): c for c in fd_core.get("crates", []) if isinstance(c, dict)}
    for cname, expected_ver in [("blake3", "1.8.2"), ("libm", "0.2.15")]:
        c_row = by_name.get(cname)
        if not c_row:
            pin_errors.append(f"FD-CORE-00 missing crates entry for {cname}")
            continue
        pin_ver = str(c_row.get("pin", "")).lstrip("=")
        lock_cs = cl_pkgs.get((cname, expected_ver), "")
        if pin_ver != expected_ver:
            pin_errors.append(f"FD-CORE-00 {cname} pin={pin_ver} != {expected_ver}")
        if not lock_cs or c_row.get("checksum") != lock_cs:
            pin_errors.append(f"FD-CORE-00 {cname} checksum != Cargo.lock {lock_cs}")

with open(fpath("registries/fd-core-00.toml"), "rb") as f:
    fdc_doc = tomllib.load(f)
for pkg in fdc_doc.get("packages", []):
    pname, pver, pcs = pkg.get("name"), pkg.get("version"), pkg.get("checksum")
    if cl_pkgs.get((pname, pver)) != pcs:
        pin_errors.append(f"fd-core-00.toml {pname}@{pver} checksum != Cargo.lock")

try:
    _, vec_sha = read_blake3_oracle(Path(REPO_ROOT), fdc_doc)
except (OSError, ValueError) as exc:
    pin_errors.append(str(exc))
    vec_sha = "invalid"
deny_digest = tl.blake3_file(fpath("deny.toml"))

with open(fpath("docs/adr/ADR-SUB-001.md"), "r", encoding="utf-8") as f:
    adr_text = f.read()
if "Status:" not in adr_text:
    pin_errors.append("docs/adr/ADR-SUB-001.md missing Status line")

lane_machine = tl.detect_lane()
dt_pins = (tl.time.monotonic_ns() - t0) / 1_000_000.0
pins_ok = len(pin_errors) == 0

writer.emit(
    step="provenance.lane_and_fd_core_00_pins",
    inputs={
        "adr_sub_001": adr_digest,
        "blake3_vectors": vectors_digest,
        "cargo_lock": cargo_lock_digest,
        "deny_toml": deny_digest,
        "fd_core_00_toml": fd_core_toml_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    expected={
        "t": "map",
        "v": {
            "pin_errors": {"t": "int", "v": "0"},
            "toolchain": {"t": "str", "v": "nightly-2026-08-31"},
            "vectors_sha256": {"t": "str", "v": PINNED_BLAKE3_VECTORS_SHA256},
        },
        "src": "spec:BD-012",
    },
    observed={
        "t": "map",
        "v": {
            "lane": {"t": "str", "v": lane_machine},
            "deny_toml_digest": {"t": "str", "v": deny_digest},
            "pin_errors": {"t": "int", "v": str(len(pin_errors))},
            "toolchain": {"t": "str", "v": tc_channel},
            "vectors_sha256": {"t": "str", "v": vec_sha},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pins_ok else "FAIL",
    decision="accepted" if pins_ok else "refused",
    reason=None if pins_ok else "; ".join(pin_errors)[:500],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_pins,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/pins",
)

# ----------------------------------------------------------------------------
# Step 2: Official BLAKE3 test_vectors.json across all 3 modes (35 x 3)
# ----------------------------------------------------------------------------
proc_b3, exec_b3, dt_b3 = run_probe_binary(
    ["--exact", "bd012_probe_blake3_vectors", "--ignored", "--nocapture"],
)
b3_parsed = parse_probe_json(proc_b3.stdout)
expected_empty_hex = tl.blake3_bytes(b"")[len("blake3:"):]
b3_ok = (
    proc_b3.returncode == 0
    and b3_parsed.get("verdict") == "PASS"
    and b3_parsed.get("vectors") == 35
    and b3_parsed.get("modes") == 3
    and b3_parsed.get("empty_hash") == expected_empty_hex
    and str(b3_parsed.get("all_outputs_blake3", "")).startswith("blake3:")
)
observed_b3_agg = str(b3_parsed.get("all_outputs_blake3", "missing"))
writer.emit(
    step="hash.official_blake3_vectors",
    inputs={"blake3_vectors": vectors_digest},
    expected={
        "t": "map",
        "v": {
            "empty_hash": {"t": "str", "v": expected_empty_hex},
            "modes": {"t": "int", "v": "3"},
            "vectors": {"t": "int", "v": "35"},
        },
        "src": f"fixture:{vectors_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "empty_hash": {"t": "str", "v": str(b3_parsed.get("empty_hash", "missing"))},
            "modes": {"t": "int", "v": str(b3_parsed.get("modes", -1))},
            "vectors": {"t": "int", "v": str(b3_parsed.get("vectors", -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if b3_ok else "FAIL",
    decision="accepted" if b3_ok else "refused",
    reason=None if b3_ok else f"rc={proc_b3.returncode} diag={diagnostic_excerpt(proc_b3.stderr, proc_b3.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_b3,
    elapsed_ms=dt_b3,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/blake3",
)

# ----------------------------------------------------------------------------
# Step 3: KA-SUB-12 10,000-input det corpus vs BOTH pinned output digests + det_crate_checksum (12.1)
# ----------------------------------------------------------------------------
proc_ka, exec_ka, dt_ka = run_probe_binary(
    ["--exact", "bd012_probe_ka_sub_12", "--ignored", "--nocapture"],
)
ka_parsed = parse_probe_json(proc_ka.stdout)
mpfr_rows = probe_json_rows(proc_ka.stdout, "KA_SUB_12_ULP:")
with open(mpfr_manifest_path, "rb") as f:
    mpfr_manifest = tomllib.load(f)
mpfr_ok = (
    mpfr_answers_digest == mpfr_manifest["answers_blake3"] == ka_parsed.get("mpfr_answers_blake3")
    and ka_parsed.get("mpfr_within_bound") is True
    and [row.get("opcode") for row in mpfr_rows] == ["exp", "ln", "pow", "sin", "cos", "atan2", "cbrt"]
    and all(type(row.get("count")) is int and row["count"] > 0
            and row.get("max_ulp") in (0, 1) and row.get("violations") == 0 for row in mpfr_rows)
    and sum(row["count"] for row in mpfr_rows) == 10_000
)
exp_ka_in_b3 = str(ka_manifest.get("inputs_blake3", ""))
exp_ka_in_sha = str(ka_manifest.get("inputs_sha256", ""))
exp_ka_out_b3 = str(ka_manifest.get("expected_output_blake3", ""))
exp_ka_out_sha = str(ka_manifest.get("expected_output_sha256", ""))
exp_exp_max = str(ka_manifest.get("exp_max_finite_bits", ""))
exp_ln_sub = str(ka_manifest.get("ln_min_subnormal_bits", ""))
exp_det_ver = str(ka_manifest.get("det_crate_version", ""))
exp_det_cs = str(ka_manifest.get("det_crate_checksum", ""))
delta_sec = ka_manifest.get("delta_from_pre_upstream", {})
delta_recs = ka_manifest.get("delta_record", [])
exp_prior_b3 = str(delta_sec.get("prior_output_blake3", ""))
exp_prior_sha = str(delta_sec.get("prior_output_sha256", ""))
exp_delta_cnt = int(delta_sec.get("delta_count", -1))
exp_unchanged = int(delta_sec.get("unchanged_records", -1))

actual_ka_in_sha = sha256_file(fpath("fixtures/golden/det/ka-sub-12/inputs.bin"))
lock_libm_cs = cl_pkgs.get(("libm", exp_det_ver), "")
obs_ka_out_b3 = str(ka_parsed.get("output_blake3", "missing"))
obs_ka_out_sha = str(ka_parsed.get("output_sha256", "missing"))
obs_prior_b3 = str(ka_parsed.get("prior_output_blake3", "missing"))
obs_prior_sha = str(ka_parsed.get("prior_output_sha256", "missing"))
obs_delta_cnt = ka_parsed.get("delta_verified_count", -1)
ka_ok = (
    proc_ka.returncode == 0
    and ka_parsed.get("verdict") == "PASS"
    and ka_parsed.get("count") == 10000
    and ka_inputs_digest == exp_ka_in_b3
    and actual_ka_in_sha == exp_ka_in_sha
    and ka_parsed.get("inputs_blake3") == exp_ka_in_b3
    and ka_parsed.get("inputs_sha256") == exp_ka_in_sha
    and obs_ka_out_b3 == exp_ka_out_b3
    and obs_ka_out_sha == exp_ka_out_sha
    and exp_delta_cnt > 0
    and exp_delta_cnt == len(delta_recs)
    and exp_delta_cnt + exp_unchanged == 10000
    and obs_delta_cnt == exp_delta_cnt
    and obs_prior_b3 == exp_prior_b3
    and obs_prior_sha == exp_prior_sha
    and bool(lock_libm_cs)
    and exp_det_cs == lock_libm_cs
    and ka_parsed.get("exp_max_finite_bits") == exp_exp_max
    and ka_parsed.get("ln_min_subnormal_bits") == exp_ln_sub
    and mpfr_ok
)
writer.emit(
    step="det.ka_sub_12_golden",
    inputs={
        "cargo_lock": cargo_lock_digest,
        "ka_sub_12_inputs": ka_inputs_digest,
        "ka_sub_12_manifest": ka_manifest_digest,
        "ka_sub_12_mpfr_answers": mpfr_answers_digest,
        "ka_sub_12_mpfr_manifest": mpfr_manifest_digest,
    },
    expected={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": "10000"},
            "delta_verified_count": {"t": "int", "v": str(exp_delta_cnt)},
            "det_crate_checksum": {"t": "str", "v": exp_det_cs},
            "exp_max_finite_bits": {"t": "str", "v": exp_exp_max},
            "ln_min_subnormal_bits": {"t": "str", "v": exp_ln_sub},
            "mpfr_within_bound": {"t": "str", "v": "true"},
            "output_blake3": {"t": "digest", "v": exp_ka_out_b3} if tl.BLAKE3_RE.match(exp_ka_out_b3) else {"t": "str", "v": exp_ka_out_b3},
            "output_sha256": {"t": "str", "v": exp_ka_out_sha},
            "prior_output_blake3": {"t": "digest", "v": exp_prior_b3} if tl.BLAKE3_RE.match(exp_prior_b3) else {"t": "str", "v": exp_prior_b3},
            "prior_output_sha256": {"t": "str", "v": exp_prior_sha},
        },
        "src": f"fixture:{ka_manifest_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": str(ka_parsed.get("count", -1))},
            "delta_verified_count": {"t": "int", "v": str(obs_delta_cnt)},
            "det_crate_checksum": {"t": "str", "v": lock_libm_cs or "missing"},
            "exp_max_finite_bits": {"t": "str", "v": str(ka_parsed.get("exp_max_finite_bits", "missing"))},
            "ln_min_subnormal_bits": {"t": "str", "v": str(ka_parsed.get("ln_min_subnormal_bits", "missing"))},
            "mpfr_by_opcode": {"t": "str", "v": tl.canonical_json(mpfr_rows)},
            "mpfr_within_bound": {"t": "str", "v": "true" if mpfr_ok else "false"},
            "output_blake3": {"t": "digest", "v": obs_ka_out_b3} if tl.BLAKE3_RE.match(obs_ka_out_b3) else {"t": "str", "v": obs_ka_out_b3},
            "output_sha256": {"t": "str", "v": obs_ka_out_sha},
            "prior_output_blake3": {"t": "digest", "v": obs_prior_b3} if tl.BLAKE3_RE.match(obs_prior_b3) else {"t": "str", "v": obs_prior_b3},
            "prior_output_sha256": {"t": "str", "v": obs_prior_sha},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka_ok else "FAIL",
    decision="accepted" if ka_ok else "refused",
    reason=None if ka_ok else (
        f"rc={proc_ka.returncode} obs_b3={obs_ka_out_b3} exp_b3={exp_ka_out_b3} "
        f"obs_sha={obs_ka_out_sha} exp_sha={exp_ka_out_sha} lock_libm={lock_libm_cs} mpfr_ok={mpfr_ok} "
        f"diag={diagnostic_excerpt(proc_ka.stderr, proc_ka.stdout)}"
    ),
    refusal=None,
    fault=None,
    exec_rec=exec_ka,
    elapsed_ms=dt_ka,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/ka-sub-12",
)

# ----------------------------------------------------------------------------
# Step 4: Exact IEEE-754 binary64 sqrt oracle via integer math.isqrt RNE (12.2)
#         Python owns the distinct input set and never calls host math.sqrt.
# ----------------------------------------------------------------------------
sqrt_inputs = build_sqrt_input_set()
sqrt_inputs_text = "\n".join(f"0x{b:016x}" for b in sqrt_inputs) + "\n"
sqrt_inputs_digest = tl.blake3_bytes(sqrt_inputs_text.encode("utf-8"))

with tempfile.TemporaryDirectory(prefix="bd012-sqrt-") as sqrt_dir:
    sqrt_in_path = os.path.join(sqrt_dir, "sqrt_inputs.txt")
    with open(sqrt_in_path, "w", encoding="utf-8") as sf:
        sf.write(sqrt_inputs_text)
    proc_sq, exec_sq, dt_sq = run_probe_binary(
        ["--exact", "bd012_probe_sqrt_anchor", "--ignored", "--nocapture"],
        extra_env={"FPLINE_SQRT_INPUTS_FILE": sqrt_in_path},
    )

sq_parsed = parse_probe_json(proc_sq.stdout)
sq_pairs = sq_parsed.get("pairs", []) if isinstance(sq_parsed.get("pairs"), list) else []
sq_mismatches: list[str] = []
seen_in: set[int] = set()
if len(sq_pairs) != len(sqrt_inputs):
    sq_mismatches.append(f"count mismatch: got {len(sq_pairs)}, expected {len(sqrt_inputs)}")
for idx, (exp_in, pair) in enumerate(zip(sqrt_inputs, sq_pairs)):
    if not isinstance(pair, list) or len(pair) != 2:
        sq_mismatches.append(f"idx {idx}: malformed pair")
        continue
    in_bits = int(pair[0], 16)
    got_bits = int(pair[1], 16)
    if in_bits != exp_in:
        sq_mismatches.append(f"idx {idx}: input echo mismatch 0x{in_bits:016x} != 0x{exp_in:016x}")
        continue
    seen_in.add(in_bits)
    exp_bits = exact_binary64_sqrt_bits(in_bits)
    if got_bits != exp_bits:
        sq_mismatches.append(f"idx {idx}: in=0x{in_bits:016x} got=0x{got_bits:016x} exp=0x{exp_bits:016x}")

sq_ok = (
    proc_sq.returncode == 0
    and sq_parsed.get("verdict") == "PASS"
    and len(sq_pairs) == len(sqrt_inputs)
    and len(seen_in) == len(sqrt_inputs)
    and len(sq_mismatches) == 0
)
writer.emit(
    step="det.sqrt_independent_oracle",
    inputs={"sqrt_inputs": sqrt_inputs_digest},
    expected={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": str(len(sqrt_inputs))},
            "distinct_inputs": {"t": "int", "v": str(len(sqrt_inputs))},
            "mismatches": {"t": "int", "v": "0"},
        },
        "src": "spec:IEEE-754-isqrt-RNE",
    },
    observed={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": str(len(sq_pairs))},
            "distinct_inputs": {"t": "int", "v": str(len(seen_in))},
            "mismatches": {"t": "int", "v": str(len(sq_mismatches))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if sq_ok else "FAIL",
    decision="accepted" if sq_ok else "refused",
    reason=None if sq_ok else f"rc={proc_sq.returncode} mismatches={sq_mismatches[:3]}",
    refusal=None,
    fault=None,
    exec_rec=exec_sq,
    elapsed_ms=dt_sq,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/sqrt-oracle",
    seed={"kind": "generator", "value": str(0xBD00_0012_5052_0064)},
)

# ----------------------------------------------------------------------------
# Step 5: Reduction (PO-NUM-2 + duplicate-key guard), NaN guards, incremental hash, 10^6 isolation
# ----------------------------------------------------------------------------
proc_pr, exec_pr, dt_pr = run_probe_binary(
    ["--exact", "bd012_probe_properties", "--ignored", "--nocapture"],
)
pr_parsed = parse_probe_json(proc_pr.stdout)
pr_ok = (
    proc_pr.returncode == 0
    and pr_parsed.get("verdict") == "PASS"
    and pr_parsed.get("duplicate_key_rejected") is True
    and pr_parsed.get("nan_guards_ok") is True
    and pr_parsed.get("incremental_ok") is True
    and pr_parsed.get("domain_streams") == 1000000
    and pr_parsed.get("domain_collisions") == 0
    and str(pr_parsed.get("reduction_bits", "")).startswith("0x")
)
writer.emit(
    step="properties.reduction_nan_isolation",
    inputs={"bin:fpline_core_test": probe.digest},
    expected={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": "0"},
            "domain_streams": {"t": "int", "v": "1000000"},
            "duplicate_key_rejected": {"t": "bool", "v": True},
            "nan_guards_ok": {"t": "bool", "v": True},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-012",
    },
    observed={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": str(pr_parsed.get("domain_collisions", -1))},
            "domain_streams": {"t": "int", "v": str(pr_parsed.get("domain_streams", -1))},
            "duplicate_key_rejected": {"t": "bool", "v": bool(pr_parsed.get("duplicate_key_rejected"))},
            "nan_guards_ok": {"t": "bool", "v": bool(pr_parsed.get("nan_guards_ok"))},
            "verdict": {"t": "str", "v": str(pr_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pr_ok else "FAIL",
    decision="accepted" if pr_ok else "refused",
    reason=None if pr_ok else f"rc={proc_pr.returncode} diag={diagnostic_excerpt(proc_pr.stderr, proc_pr.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_pr,
    elapsed_ms=dt_pr,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/properties",
)

# ----------------------------------------------------------------------------
# Step 6: WorldId shared golden corpus (exact IdError variants) + ThreadVariant exclusion (12.4)
# ----------------------------------------------------------------------------
proc_wc, exec_wc, dt_wc = run_probe_binary(
    ["--exact", "bd012_probe_world_and_classification", "--ignored", "--nocapture"],
)
wc_parsed = parse_probe_json(proc_wc.stdout)
wc_ok = (
    proc_wc.returncode == 0
    and wc_parsed.get("verdict") == "PASS"
    and int(wc_parsed.get("valid_worlds", 0)) >= 16
    and int(wc_parsed.get("malformed_exact_matched", 0)) >= 30
    and wc_parsed.get("thread_variant_excluded") is True
)
writer.emit(
    step="world_and_classification.corpus_and_schema",
    inputs={"world_corpus": world_corpus_digest},
    expected={
        "t": "map",
        "v": {
            "thread_variant_excluded": {"t": "bool", "v": True},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{world_corpus_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "malformed_exact_matched": {"t": "int", "v": str(wc_parsed.get("malformed_exact_matched", -1))},
            "thread_variant_excluded": {"t": "bool", "v": bool(wc_parsed.get("thread_variant_excluded"))},
            "valid_worlds": {"t": "int", "v": str(wc_parsed.get("valid_worlds", -1))},
            "verdict": {"t": "str", "v": str(wc_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if wc_ok else "FAIL",
    decision="accepted" if wc_ok else "refused",
    reason=None if wc_ok else f"rc={proc_wc.returncode} diag={diagnostic_excerpt(proc_wc.stderr, proc_wc.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_wc,
    elapsed_ms=dt_wc,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/world-class",
)

# ----------------------------------------------------------------------------
# Steps 7-11: Real `cargo clippy --offline` compile-fail fixtures (incl. libm::expf)
#             + positive control in throwaway workspace (12.3 + msg 40396)
# ----------------------------------------------------------------------------
compile_fail_cases = [
    (
        "mutation.clippy_k_crate_platform_exp",
        "k_crate_platform_exp",
        0,
        "data/fixtures/bd-012/compile_fail/k_crate_platform_exp.rs",
        False,
        False,
        ["disallowed_methods", "BD-012 / §43.4:", "fpline_core::det::exp"],
    ),
    (
        "mutation.clippy_k_crate_direct_libm",
        "k_crate_direct_libm",
        1,
        "data/fixtures/bd-012/compile_fail/k_crate_direct_libm.rs",
        False,
        True,
        ["disallowed_methods", "BD-012 / §43.4:", "never libm directly"],
    ),
    (
        "mutation.clippy_k_crate_direct_libm_expf",
        "k_crate_direct_libm_expf",
        2,
        "data/fixtures/bd-012/compile_fail/k_crate_direct_libm_expf.rs",
        False,
        True,
        ["disallowed_methods", "BD-012 / §43.4:", "never libm directly"],
    ),
    (
        "mutation.clippy_mul_add_outside_det",
        "mul_add_outside_det",
        3,
        "data/fixtures/bd-012/compile_fail/mul_add_outside_det.rs",
        False,
        False,
        ["disallowed_methods", "BD-012 / §43.4:", "mul_add is permitted only inside fpline_core::det"],
    ),
    (
        "mutation.clippy_k_crate_direct_libm_erf",
        "k_crate_direct_libm_erf",
        4,
        "data/fixtures/bd-012/compile_fail/k_crate_direct_libm_erf.rs",
        False,
        True,
        ["disallowed_methods", "call fpline_core::det::erf,", "call fpline_core::det::erfc,"],
    ),
]

ctrl_rel = "data/fixtures/bd-012/compile_fail/k_crate_allowed_sqrt_and_det.rs"
ctrl_dig = tl.blake3_file(fpath(ctrl_rel))

ws_members = [
    (fault_cls, fix_rel, need_core, need_libm)
    for _, fault_cls, _, fix_rel, need_core, need_libm, _ in compile_fail_cases
] + [("k_crate_allowed_sqrt_and_det", ctrl_rel, True, False)]

with clippy_workspace as clippy_ws_dir:
    prepare_clippy_workspace(clippy_ws_dir, ws_members)

    for step_name, fault_cls, trial_idx, fix_rel, _nc, _nl, req_tokens in compile_fail_cases:
        fix_dig = tl.blake3_file(fpath(fix_rel))
        proc_cf, exec_cf, dt_cf = run_cargo_clippy_fixture(clippy_ws_dir, fault_cls)
        err_blob = proc_cf.stderr + "\n" + proc_cf.stdout
        caught = proc_cf.returncode != 0 and all(tok in err_blob for tok in req_tokens)
        reason_cf = (
            None
            if caught
            else f"rc={proc_cf.returncode} missing {req_tokens} in: {diagnostic_excerpt(proc_cf.stderr, proc_cf.stdout)}"
        )

        writer.emit(
            step=step_name,
            inputs={
                "cargo_lock": cargo_lock_digest,
                "clippy_toml": clippy_toml_digest,
                "fixture": fix_dig,
            },
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-012"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="caught" if caught else "missed",
            reason=reason_cf,
            refusal=None,
            fault={
                "class": fault_cls,
                "library": fixtures_bundle_digest,
                "trial": trial_idx,
                "control": "clippy::disallowed_methods" if caught else "missed",
            },
            exec_rec=exec_cf,
            elapsed_ms=dt_cf,
            gate="GATE-DET-01",
            stage=f"GATE-DET-01/M0/{fault_cls}",
        )

    proc_ctrl, exec_ctrl, dt_ctrl = run_cargo_clippy_fixture(
        clippy_ws_dir, "k_crate_allowed_sqrt_and_det"
    )
    ctrl_ok = (CARGO_BIN != "/usr/bin/false") and (proc_ctrl.returncode == 0)
    writer.emit(
        step="control.clippy_allowed_sqrt_and_det",
        inputs={
            "cargo_lock": cargo_lock_digest,
            "clippy_toml": clippy_toml_digest,
            "fixture": ctrl_dig,
        },
        expected={"t": "int", "v": "0", "src": "spec:BD-012"},
        observed={"t": "int", "v": str(proc_ctrl.returncode)},
        cmp_op="eq",
        verdict="PASS" if ctrl_ok else "FAIL",
        decision="accepted" if ctrl_ok else "refused",
        reason=None if ctrl_ok else f"rc={proc_ctrl.returncode} diag={diagnostic_excerpt(proc_ctrl.stderr, proc_ctrl.stdout)}",
        refusal=None,
        fault=None,
        exec_rec=exec_ctrl,
        elapsed_ms=dt_ctrl,
        gate="GATE-DET-01",
        stage="GATE-DET-01/M0/clippy-control",
    )

# ----------------------------------------------------------------------------
# Step 12: D-12 / L-6 closure, [workspace.lints], and CONTRACT.md 10-section check
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
d12_errors: list[str] = []
lifts_digest = tl.blake3_file(fpath("registries/lifts.toml"))
root_cargo_digest = tl.blake3_file(fpath("Cargo.toml"))
core_cargo_digest = tl.blake3_file(fpath("crates/fpline-core/Cargo.toml"))
core_contract_digest = tl.blake3_file(fpath("crates/fpline-core/CONTRACT.md"))

def check_zero_lifts_toml(raw_text: str) -> tuple[bool, str]:
    """Real stdlib tomllib check: `lift` must be absent or an empty list (never non-list or non-empty)."""
    try:
        doc = tomllib.loads(raw_text)
    except Exception as exc:
        return False, f"invalid TOML: {exc}"
    if "lift" not in doc:
        return True, "absent"
    lift_val = doc.get("lift", [])
    if isinstance(lift_val, list) and len(lift_val) == 0:
        return True, "empty_array"
    return False, f"forbidden `lift` entry ({type(lift_val).__name__}: {lift_val!r})"


with open(fpath("registries/lifts.toml"), "r", encoding="utf-8") as f:
    lifts_raw = f.read()
lifts_ok, lifts_detail = check_zero_lifts_toml(lifts_raw)
if not lifts_ok:
    d12_errors.append(f"M0 lifts.toml failed zero-lift check: {lifts_detail}")
else:
    lifts_doc = tomllib.loads(lifts_raw)
    if lifts_doc.get("schema_version") != 2:
        d12_errors.append("lifts.toml schema_version != 2")

# Verify the real tomllib zero-lift predicate against the full TOML edge matrix.
for edge_label, edge_src, expect_ok in [
    ("comment_only", "# [[lift]] comment\nschema_version = 2\n", True),
    ("single_quoted_hash", "schema_version = 2\nnote = 'a # [[lift]]'\n", True),
    ("single_quoted_dquote_comment", "schema_version = 2\nnote = 'a\"b' # [[lift]]\n", True),
    ("multiline_basic_lift", 'schema_version = 2\nnote = """\n[[lift]]\n"""\n', True),
    ("multiline_literal_lift", "schema_version = 2\nnote = '''\n[[lift]]\n'''\n", True),
    ("empty_lift_array", "schema_version = 2\nlift = []\n", True),
    ("standard_lift", 'schema_version = 2\n[[lift]]\nsource = "a"\n', False),
    ("spaced_brackets_lift", 'schema_version = 2\n[[ lift ]]\nsource = "a"\n', False),
    ("quoted_table_key_lift", 'schema_version = 2\n[["lift"]]\nsource = "a"\n', False),
    ("empty_lift_table", "schema_version = 2\n[lift]\n", False),
    ("dotted_lift_subtable", 'schema_version = 2\n[lift.sub]\nsource = "a"\n', False),
    ("inline_lift_array", 'schema_version = 2\nlift = [{ source = "a" }]\n', False),
    ("scalar_empty_string_lift", 'schema_version = 2\nlift = ""\n', False),
]:
    got_ok, got_msg = check_zero_lifts_toml(edge_src)
    if got_ok != expect_ok:
        d12_errors.append(f"lifts edge matrix `{edge_label}` expected ok={expect_ok}, got ok={got_ok} ({got_msg})")

for pkg in cl_doc.get("package", []):
    pname = pkg.get("name", "")
    if pname in ("fs-blake3", "fs-math") or pname.startswith("frankensim"):
        d12_errors.append(f"forbidden frankensim crate in Cargo.lock: {pname}")

with open(fpath("Cargo.toml"), "rb") as f:
    root_cargo_doc = tomllib.load(f)
ws_clippy = root_cargo_doc.get("workspace", {}).get("lints", {}).get("clippy", {})
if ws_clippy.get("disallowed_methods") != "deny":
    d12_errors.append("root Cargo.toml missing [workspace.lints.clippy] disallowed_methods = deny")

# Per plan §43.4, `clippy::disallowed_methods` applies to every product K/E/S0 crate (`fpline-*`).
# `xtask` is std-only workspace verification tooling outside K/E/S0 product scope and is
# intentionally excluded from `[lints] workspace = true`.
fpline_members_checked = 0
for member in root_cargo_doc.get("workspace", {}).get("members", []):
    crate_dir_name = os.path.basename(member.rstrip("/"))
    if not crate_dir_name.startswith("fpline-"):
        continue
    member_toml_path = fpath(os.path.join(member, "Cargo.toml"))
    with open(member_toml_path, "rb") as mf:
        m_doc = tomllib.load(mf)
    if m_doc.get("lints", {}).get("workspace") is not True:
        d12_errors.append(f"{member}/Cargo.toml missing [lints] workspace = true")
    fpline_members_checked += 1
if fpline_members_checked < 4:
    d12_errors.append(f"expected >= 4 fpline-* workspace members checked for [lints], got {fpline_members_checked}")

with open(fpath("crates/fpline-core/CONTRACT.md"), "r", encoding="utf-8") as f:
    contract_text = f.read()
required_headings = [
    "## Purpose",
    "## Inputs",
    "## Outputs",
    "## Invariants",
    "## Refusals",
    "## Determinism class",
    "## Evidence class of outputs",
    "## Validity domain",
    "## Oracles",
    "## Known gaps",
]
pos = -1
for h in required_headings:
    idx = contract_text.find(h)
    if idx < 0 or idx <= pos:
        d12_errors.append(f"CONTRACT.md missing/out-of-order heading {h}")
    else:
        pos = idx

dt_d12 = (tl.time.monotonic_ns() - t0) / 1_000_000.0
d12_ok = len(d12_errors) == 0
writer.emit(
    step="closure.no_frankensim_no_lift_row",
    inputs={
        "cargo_lock": cargo_lock_digest,
        "core_cargo": core_cargo_digest,
        "core_contract": core_contract_digest,
        "lifts": lifts_digest,
        "root_cargo": root_cargo_digest,
    },
    expected={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": "0"},
            "xtask_excluded_policy": {"t": "str", "v": "plan_43_4_tooling_outside_k_e_s0"},
        },
        "src": "spec:D-12-L-6",
    },
    observed={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": str(len(d12_errors))},
            "fpline_lint_members_checked": {"t": "int", "v": str(fpline_members_checked)},
            "xtask_excluded_policy": {"t": "str", "v": "plan_43_4_tooling_outside_k_e_s0"},
        },
    },
    cmp_op="eq",
    verdict="PASS" if d12_ok else "FAIL",
    decision="accepted" if d12_ok else "refused",
    reason=None if d12_ok else "; ".join(d12_errors)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_d12,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/d12-l6",
)

# ----------------------------------------------------------------------------
# Step 13: Emit & validate lane receipt (default mode NEVER self-compares; 12.5).
#          If --compare-lanes A B is supplied, enforce distinct lanes + equal toolchain.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
comparing = bool(COMPARE_A and COMPARE_B)
contract_error = None
try:
    identities, pins = lane_contract()
except (OSError, ValueError, KeyError, TypeError) as exc:
    identities, pins = {}, {}
    contract_error = f"invalid_lane_contract: {exc}"
if not comparing or RECEIPT_OUT:
    try:
        active = subprocess.run(
            ["rustup", "show", "active-toolchain"], cwd=REPO_ROOT, capture_output=True,
            text=True, check=True, timeout=15,
        ).stdout.split()
        active = active[0] if active else ""
    except (OSError, subprocess.SubprocessError):
        active = ""
    lane_receipt = {
        "blake3_vectors_all_outputs_blake3": observed_b3_agg,
        "exp_max_finite_bits": str(ka_parsed.get("exp_max_finite_bits", "missing")),
        "ka_sub_12_inputs_blake3": ka_inputs_digest,
        "ka_sub_12_output_blake3": obs_ka_out_b3,
        "ka_sub_12_output_sha256": obs_ka_out_sha,
        **observed_lane_fields(PROBE_BIN, lane_machine, active, identities),
        "ln_min_subnormal_bits": str(ka_parsed.get("ln_min_subnormal_bits", "missing")),
        "schema": LANE_SCHEMA,
        "verdict": "PASS" if pins_ok and b3_ok and ka_ok else "FAIL",
    }
    if contract_error is None:
        _, local_errors = validate_lane_receipt(lane_receipt, identities, pins, "local")
    else:
        local_errors = [contract_error]
    if local_errors:
        lane_receipt["verdict"] = "FAIL"
    if RECEIPT_OUT:
        os.makedirs(os.path.dirname(os.path.abspath(RECEIPT_OUT)), exist_ok=True)
        with open(RECEIPT_OUT, "w", encoding="utf-8") as rf:
            rf.write(tl.canonical_json(lane_receipt) + "\n")

step_13_name = "lane.compare_distinct_lanes" if comparing else "lane.emit_and_validate_receipt"
if contract_error is not None:
    lane_inputs = {"fd_core_00_toml": fd_core_toml_digest}
    lane_errs = [contract_error]
    observed_lanes = {"lane_contract": {"t": "str", "v": "invalid"}}
elif comparing:
    comparison = compare_lane_receipts(COMPARE_A, COMPARE_B, identities, pins)
    lane_inputs = comparison["inputs"]
    lane_errs = comparison["errors"]
    observed_lanes = {
        f"lane_{label}": {"t": "str", "v": str(comparison.get(f"lane_{label}", []))}
        for label in ("a", "b")
    }
    observed_lanes["comparison"] = {"t": "str", "v": comparison["comparison"] or "refused"}
    observed_lanes["evidence_class"] = {"t": "str", "v": comparison["evidence_class"]}
else:
    lane_inputs = {"lane_receipt": tl.blake3_bytes((tl.canonical_json(lane_receipt) + "\n").encode("utf-8"))}
    lane_errs = local_errors
    observed_lanes = {
        "lane": {"t": "str", "v": lane_machine},
        "profile": {"t": "str", "v": lane_receipt["lane_profile"]},
        "target": {"t": "str", "v": lane_receipt["target_triple"]},
        "active_toolchain": {"t": "str", "v": active},
    }

dt_lane = (tl.time.monotonic_ns() - t0) / 1_000_000.0
lane_ok = len(lane_errs) == 0

writer.emit(
    step=step_13_name,
    inputs=lane_inputs,
    expected={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": "0"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-012" if comparing else "spec:GATE-DET-01",
    },
    observed={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": str(len(lane_errs))},
            **observed_lanes,
            "verdict": {"t": "str", "v": "PASS" if lane_ok else "FAIL"},
        },
    },
    cmp_op="eq",
    verdict="PASS" if lane_ok else "FAIL",
    decision="accepted" if lane_ok else "refused",
    reason=None if lane_ok else "; ".join(lane_errs)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_lane,
    gate=None if comparing else "GATE-DET-01",
    stage=None if comparing else "GATE-DET-01/M0/lane-receipt",
)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
evidence_dir = os.environ.get("FPLINE_BD012_EVIDENCE_DIR")
if evidence_dir:
    if comparing:
        sys.exit("BD-012 comparisons cannot produce single-lane evidence")
    try:
        identity = evidence_identity(os.environ, git_label, lane_receipt)
    except (OSError, ValueError) as exc:
        sys.exit(str(exc))
    output_dir = Path(evidence_dir)
    output_dir.mkdir(parents=True, exist_ok=True)
    log_bytes = Path(LOG_PATH).read_bytes()
    if tl.blake3_bytes(log_bytes) != receipt["log_digest"]:
        sys.exit("BD-012 evidence log changed after digest verification")
    artifact = {
        **receipt, **identity, "log_path": "testlog.ndjson",
        "lane_id": lane_receipt["lane_id"],
    }
    with (output_dir / artifact["log_path"]).open("xb") as f:
        f.write(log_bytes)
    crash_digest = writer.records[-1]["crash_pack"]
    if crash_digest is not None:
        crash_path = tl.crash_pack_path(LOG_PATH, receipt["run_id"])
        crash_bytes = crash_path.read_bytes()
        if tl.blake3_bytes(crash_bytes) != crash_digest:
            sys.exit("BD-012 crash pack changed after digest verification")
        with tl.crash_pack_path(output_dir / artifact["log_path"], receipt["run_id"]).open("xb") as f:
            f.write(crash_bytes)
    with (output_dir / "summary.json").open("x", encoding="utf-8") as f:
        f.write(tl.canonical_json(artifact) + "\n")
if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    for rec in writer.records:
        if rec.get("verdict") != "PASS" and rec.get("step") not in ("run.start", "run.end"):
            print(
                f"FAIL seq={rec.get('seq')} step={rec.get('step')} "
                f"verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
