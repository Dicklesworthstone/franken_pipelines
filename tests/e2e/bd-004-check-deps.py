import copy
import datetime
import json
import os
import pathlib
import platform
import re
import shutil
import socket
import subprocess
import sys
import time
import unicodedata

import testlog_v1 as tl


def make_xtask_exec(argv: list, returncode: int, bin_digest: str) -> dict:
    signal = -returncode if returncode < 0 else None
    return {
        "anchor_after": None,
        "anchor_before": None,
        "argv": argv,
        "bin": "xtask",
        "bin_digest": bin_digest,
        "certs": [],
        "env": {
            "LANG": os.environ.get("LANG", "C.UTF-8"),
            "TZ": os.environ.get("TZ", "UTC"),
        },
        "envelope_digest": None,
        "envelope_event": None,
        "exit": returncode if signal is None else None,
        "outcome": "exit_no_envelope" if signal is None else "signal",
        "signal": signal,
    }


def verify_live_profile_report(report, proof, returncode):
    profiles = report["profiles"]
    expected = {row["profile_id"]: row for row in proof["profiles"]}
    names = [row["profile_id"] for row in profiles]
    if (
        report["mode"] != "live_profiles" or report["manifest_digest"] != proof["manifest_digest"]
        or len(expected) != len(proof["profiles"]) or len(set(names)) != len(names)
        or set(names) != set(expected)
    ):
        raise ValueError("live profiles do not match the locked activation proof")
    statuses = {row["verdict"] for row in profiles}
    if not statuses or statuses - {"PASS", "FAIL", "NOT-RUN", "NOT-ACTIVE"}:
        raise ValueError("invalid live profile verdict")
    aggregate, exits = (
        ("FAIL", (1, 8)) if "FAIL" in statuses
        else ("NOT-RUN", (3,)) if "NOT-RUN" in statuses
        else ("NOT-ACTIVE", (0,)) if "NOT-ACTIVE" in statuses
        else ("PASS", (0,))
    )
    if report["verdict"] != aggregate or returncode not in exits:
        raise ValueError("live profile verdict disagrees with exit status")
    for row in profiles:
        name = row["profile_id"]
        activation = expected[name]
        if row["verdict"] == "NOT-ACTIVE" or activation["verdict"] == "NOT-ACTIVE":
            if (
                row["verdict"] != "NOT-ACTIVE" or activation["verdict"] != "NOT-ACTIVE"
                or row.get("reason_code") != "profile_not_active"
                or row.get("evidence") is not None or row.get("tool_version_refusal") is not None
                or any(row.get(key) != activation[key] for key in ("activation", "activation_digest", "reason"))
            ):
                raise ValueError(f"{name}: NOT-ACTIVE does not match locked Cargo metadata")
        elif (
            activation["verdict"] != "ACTIVE"
            or row.get("activation") is not None or row.get("activation_digest") is not None
        ):
            raise ValueError(f"{name}: invalid activation evidence for active profile")
    return profiles


if sys.argv[1:] == ["--test-xtask-exec"]:
    pin = tl.blake3_bytes(b"test binary pin")
    for returncode, expected in ((0, (0, None, "exit_no_envelope")), (-15, (None, 15, "signal"))):
        record = make_xtask_exec(["xtask", "check-deps"], returncode, pin)
        tl.validate_exec(record, {"xtask": pin}, 1)
        assert (record["exit"], record["signal"], record["outcome"]) == expected, record
    sys.exit(0)

if sys.argv[1:2] == ["--test-live-activation"]:
    report, proof = [json.loads(pathlib.Path(name).read_text()) for name in sys.argv[2:4]]
    [row] = verify_live_profile_report(report, proof, 0)
    assert row["activation"]["missing_packages"] == []
    assert row["activation"]["missing_features"] == [{"package": "app", "feature": "not_present"}]
    # The independently proven missing feature is on app, a real workspace member.
    row["activation"]["missing_packages"].append("app")
    row["activation_digest"] = tl.blake3_bytes(
        json.dumps(row["activation"], sort_keys=True, separators=(",", ":")).encode()
    )
    row["reason"] = "NOT-ACTIVE missing: missing package `app`, missing feature `app/not_present`"
    try:
        verify_live_profile_report(report, proof, 0)
    except ValueError as error:
        assert str(error) == "missing: NOT-ACTIVE does not match locked Cargo metadata", error
    else:
        raise AssertionError("a false missing-package claim was accepted")
    sys.exit(0)

(
    repo_root_s,
    fixture_dir_s,
    deny_toml_s,
    profiles_toml_s,
    stack_lock_s,
    xtask_bin_s,
    work_base_s,
    log_out_s,
    run_id,
    script_path_s,
    has_cargo_deny_s,
    cargo_deny_bin_s,
) = sys.argv[1:13]

repo_root = pathlib.Path(repo_root_s)
fixture_dir = pathlib.Path(fixture_dir_s)
deny_toml = pathlib.Path(deny_toml_s)
profiles_toml = pathlib.Path(profiles_toml_s)
stack_lock = pathlib.Path(stack_lock_s)
xtask_bin = pathlib.Path(xtask_bin_s)
work_base = pathlib.Path(work_base_s)
log_out = pathlib.Path(log_out_s)
expanded_dir = work_base / "expanded"
has_cargo_deny = has_cargo_deny_s == "1"

XTASK_TIMEOUT_SECONDS = 360.0  # Leave room for xtask's 300 s offline metadata deadline.
CARGO_DENY_ONLINE_TIMEOUT_SECONDS = 600.0
CARGO_DENY_OFFLINE_TIMEOUT_SECONDS = 300.0

KEY_ORDER = [
    "schema", "ts", "run_id", "seq", "bead", "gate", "stage", "step",
    "seed", "inputs", "inputs_digest", "expected", "observed", "cmp",
    "tolerance_id", "verdict", "decision", "reason", "refusal", "fault",
    "exec", "vt_ns", "elapsed_ms", "crash_pack",
]

HAS_B3SUM = shutil.which("b3sum") is not None


def blake3_bytes(data: bytes) -> str:
    if HAS_B3SUM:
        out = subprocess.check_output(["b3sum", "--no-names", "-"], input=data)
        return "blake3:" + out.decode().strip()
    tmp = work_base / "hash_input.bin"
    tmp.write_bytes(data)
    out = subprocess.check_output([str(xtask_bin), "check-deps", "--print-blake3", str(tmp)])
    return out.decode().strip()


def blake3_file(path: pathlib.Path) -> str:
    if HAS_B3SUM:
        out = subprocess.check_output(["b3sum", "--no-names", str(path)])
        return "blake3:" + out.decode().strip()
    out = subprocess.check_output([str(xtask_bin), "check-deps", "--print-blake3", str(path)])
    return out.decode().strip()


def canon_json(obj) -> str:
    return unicodedata.normalize(
        "NFC", json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    )


def canon_record(rec: dict) -> str:
    parts = []
    for k in KEY_ORDER:
        parts.append(json.dumps(k, ensure_ascii=False) + ":" + canon_json(rec[k]))
    return unicodedata.normalize("NFC", "{" + ",".join(parts) + "}")


def trace_record_canonical(rec: dict) -> str:
    # BD-042 canonical trace identity: remove ts, run_id, elapsed_ms, crash_pack,
    # and run.start.observed.v.host / run.start.observed.v.runner.
    stripped_keys = {"ts", "run_id", "elapsed_ms", "crash_pack"}
    clone = copy.deepcopy(rec)
    if clone.get("step") == "run.start" and isinstance(clone.get("observed"), dict):
        obs_v = clone["observed"].get("v")
        if isinstance(obs_v, dict):
            obs_v.pop("host", None)
            obs_v.pop("runner", None)
    parts = []
    for k in KEY_ORDER:
        if k in stripped_keys:
            continue
        parts.append(json.dumps(k, ensure_ascii=False) + ":" + canon_json(clone[k]))
    return unicodedata.normalize("NFC", "{" + ",".join(parts) + "}")


def now_rfc3339_ms() -> str:
    dt = datetime.datetime.now(datetime.timezone.utc)
    return dt.strftime("%Y-%m-%dT%H:%M:%S.") + f"{dt.microsecond // 1000:03d}Z"


def detect_lane() -> str:
    sysname = platform.system().lower()
    mach = platform.machine().lower()
    if sysname == "darwin" and mach in ("arm64", "aarch64"):
        return "aarch64-darwin"
    if sysname == "linux" and mach in ("x86_64", "amd64"):
        return "x86_64-linux"
    return f"{mach}-{sysname}"


def git_head_digest() -> str:
    r = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo_root, capture_output=True, text=True)
    sha = r.stdout.strip() if r.returncode == 0 else "uncommitted"
    return blake3_bytes(sha.encode())


bin_xtask_digest = blake3_file(xtask_bin)
stack_lock_digest = blake3_file(stack_lock)
profiles_digest = blake3_file(profiles_toml)
deny_digest = blake3_file(deny_toml)
fixture_manifest_path = fixture_dir / "manifest.json"
fixture_manifest_digest = blake3_file(fixture_manifest_path)
script_digest = blake3_file(pathlib.Path(script_path_s).resolve())
commit_digest = git_head_digest()

records = []
seq = 0
pass_count = 0
fail_count = 0
not_run_count = 0
inactive_count = 0


def emit(
    step: str,
    seed: dict,
    inputs: dict,
    expected,
    observed,
    cmp_op: str,
    verdict: str,
    decision: str,
    reason,
    refusal,
    fault,
    exec_rec,
    elapsed_ms: float,
    crash_pack=None,
    verified_inactive=False,
):
    global seq, pass_count, fail_count, not_run_count, inactive_count
    sorted_inputs = {k: inputs[k] for k in sorted(inputs.keys())}
    inp_digest = blake3_bytes(canon_json(sorted_inputs).encode())
    rec = {
        "schema": "fpline.testlog/1",
        "ts": now_rfc3339_ms(),
        "run_id": run_id,
        "seq": seq,
        "bead": "BD-004",
        "gate": None,
        "stage": None,
        "step": step,
        "seed": seed,
        "inputs": sorted_inputs,
        "inputs_digest": inp_digest,
        "expected": expected,
        "observed": observed,
        "cmp": cmp_op,
        "tolerance_id": None,
        "verdict": verdict,
        "decision": decision,
        "reason": reason,
        "refusal": refusal,
        "fault": fault,
        "exec": exec_rec,
        "vt_ns": None,
        "elapsed_ms": round(max(0.0, elapsed_ms), 3),
        "crash_pack": crash_pack,
    }
    if step not in ("run.start", "run.end"):
        if verdict == "PASS":
            pass_count += 1
        elif verdict == "FAIL":
            fail_count += 1
        else:
            not_run_count += 1
            if verified_inactive:
                inactive_count += 1
    records.append(rec)
    seq += 1


def run_logged_step(cmd, *, timeout_s, step, seed, inputs, expected, fault_class):
    started = time.monotonic()
    try:
        process = subprocess.run(
            cmd, cwd=repo_root, stdin=subprocess.DEVNULL,
            capture_output=True, text=True, timeout=timeout_s,
        )
    except subprocess.TimeoutExpired:
        elapsed_ms = (time.monotonic() - started) * 1000.0
        fault = None if fault_class is None else {
            "class": fault_class, "control": "missed",
            "library": fixture_manifest_digest, "trial": 0,
        }
        emit(
            step=step, seed=seed, inputs=inputs, expected=expected,
            observed={"t": "str", "v": "timeout"}, cmp_op="eq", verdict="FAIL",
            decision="none" if fault is None else "missed",
            reason=f"{pathlib.Path(cmd[0]).name} timed out after {timeout_s:g}s",
            refusal=None, fault=fault, exec_rec=None, elapsed_ms=elapsed_ms,
        )
        return None, elapsed_ms
    return process, (time.monotonic() - started) * 1000.0


def run_xtask_step(
    step: str,
    argv_tail: list,
    inputs: dict,
    expected_exit: int,
    expected_refusals=None,
    expected_diags=None,
    fault_class=None,
    fault_control=None,
    fixture_seed=None,
    check_exact_diags: bool = True,
):
    cmd = [str(xtask_bin), "check-deps"] + argv_tail
    exp_refusals = sorted(set(expected_refusals or []))
    exp_diags = sorted(set(expected_diags or []))
    if exp_refusals:
        exp_val = {
            "code": exp_refusals[0],
            "src": "spec:BD-004",
            "t": "refusal",
            "title": "SecondAsupersyncId",
        }
    else:
        exp_val = {
            "of": "check_outcome",
            "src": "spec:BD-004",
            "t": "enum",
            "v": "admitted" if expected_exit == 0 else "rejected",
        }
    seed = (
        {"kind": "fixture", "value": fixture_seed}
        if fixture_seed is not None
        else {"kind": "none", "value": None}
    )
    proc, elapsed_ms = run_logged_step(
        cmd, timeout_s=XTASK_TIMEOUT_SECONDS, step=step, seed=seed,
        inputs=inputs, expected=exp_val, fault_class=fault_class,
    )
    if proc is None:
        return

    parsed = None
    if proc.stdout.strip():
        try:
            parsed = json.loads(proc.stdout.strip())
        except Exception:
            parsed = None

    obs_refusals = sorted(set(parsed.get("refusal_codes", []))) if isinstance(parsed, dict) else []
    obs_diags = (
        sorted(set(d.get("code", "") for d in parsed.get("diagnostics", []) if isinstance(d, dict)))
        if isinstance(parsed, dict)
        else []
    )
    obs_graph_digest = parsed.get("resolved_graph_digest", "") if isinstance(parsed, dict) else ""

    ok = (proc.returncode == expected_exit) and (parsed is not None)
    if check_exact_diags:
        if obs_refusals != exp_refusals:
            ok = False
        if obs_diags != exp_diags:
            ok = False

    verdict = "PASS" if ok else "FAIL"
    if fault_class is not None:
        decision = "refused" if exp_refusals else ("caught" if ok else "missed")
        fault_obj = {
            "class": fault_class,
            "control": fault_control if ok else "missed",
            "library": fixture_manifest_digest,
            "trial": 0,
        }
    else:
        decision = "accepted" if proc.returncode == 0 else "refused"
        fault_obj = None

    refusal_obj = None
    if "FPLINE-REF-501" in obs_refusals:
        refusal_obj = {"code": "FPLINE-REF-501", "title": "SecondAsupersyncId"}

    obs_map = {
        "diagnostics": {"t": "list", "v": [{"t": "str", "v": c} for c in obs_diags]},
        "exit": {"t": "int", "v": str(proc.returncode)},
        "outcome": {"t": "enum", "of": "check_outcome", "v": "admitted" if proc.returncode == 0 else "rejected"},
    }
    if obs_graph_digest:
        obs_map["resolved_graph_digest"] = {"t": "digest", "v": obs_graph_digest}
    obs_val = {"t": "map", "v": obs_map}

    reason = (
        None
        if ok
        else (
            f"exit={proc.returncode} expected={expected_exit} "
            f"diags={obs_diags} expected_diags={exp_diags} "
            f"refusals={obs_refusals} expected_refusals={exp_refusals} "
            f"stderr={proc.stderr.strip()[:200]}"
        )[:512]
    )
    emit(
        step=step,
        seed=seed,
        inputs=inputs,
        expected=exp_val,
        observed=obs_val,
        cmp_op="eq",
        verdict=verdict,
        decision=decision,
        reason=reason,
        refusal=refusal_obj,
        fault=fault_obj,
        exec_rec=make_xtask_exec(["xtask", "check-deps"] + argv_tail, proc.returncode, bin_xtask_digest),
        elapsed_ms=elapsed_ms,
    )


ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")
USAGE_ERR_RE = re.compile(
    r"(?m)(^error:\s+(unexpected argument|unrecognized subcommand|a value is required|invalid value|found argument|the argument)|^Usage:\s+cargo[- ]deny|failed to parse .*deny\.toml|unable to (find|parse|read) .*config)"
)
CARGO_DENY_LOG_ERROR_RE = re.compile(r"(?m)(?:^|\s)\[ERROR\]")
ADVISORY_DB_ERR_RE = re.compile(
    r"(?i)(advisory[- ]db|FETCH_HEAD|rustsec|failed to (load|fetch|update|open|clone)[^\n]*advisory|unable to (fetch|open|load)[^\n]*(advisory|database))"
)
SUMMARY_ADVISORIES_RE = re.compile(r"\badvisories (ok|FAILED)\b")
SUMMARY_BANS_RE = re.compile(r"\bbans (ok|FAILED)\b")
SUMMARY_LICENSES_RE = re.compile(r"\blicenses (ok|FAILED)\b")
SUMMARY_SOURCES_RE = re.compile(r"\bsources (ok|FAILED)\b")
ALL_SECTIONS = ("advisories", "bans", "licenses", "sources")


def probe_cargo_deny_cli():
    if not has_cargo_deny or not cargo_deny_bin_s:
        return None
    bin_path = pathlib.Path(cargo_deny_bin_s).resolve()
    ver_proc = subprocess.run([str(bin_path), "--version"], capture_output=True, text=True)
    version_str = (ver_proc.stdout.strip() or ver_proc.stderr.strip() or "cargo-deny unknown").splitlines()[0]
    m_ver = re.search(r"(\d+)\.(\d+)\.(\d+)", version_str)
    ver_tuple = tuple(int(g) for g in m_ver.groups()) if m_ver else (0, 0, 0)
    ver_slug = f"{ver_tuple[0]}.{ver_tuple[1]}.{ver_tuple[2]}" if m_ver else "unknown"

    top_help_proc = subprocess.run([str(bin_path), "deny", "--help"], capture_output=True, text=True)
    chk_help_proc = subprocess.run([str(bin_path), "deny", "check", "--help"], capture_output=True, text=True)
    top_help = top_help_proc.stdout + "\n" + top_help_proc.stderr
    chk_help = chk_help_proc.stdout + "\n" + chk_help_proc.stderr

    if "--config" in chk_help and "--config" not in top_help:
        config_before_check = False
    elif "--config" in top_help and "--config" not in chk_help:
        config_before_check = True
    else:
        config_before_check = ver_tuple >= (0, 20, 0)

    metadata_before_check = not ("--metadata-path" in chk_help and "--metadata-path" not in top_help)
    offline_before_check = not ("--offline" in chk_help and "--offline" not in top_help)
    locked_before_check = not ("--locked" in chk_help and "--locked" not in top_help)
    color_before_check = "--color" in top_help
    color_after_check = (not color_before_check) and ("--color" in chk_help)

    return {
        "bin_path": str(bin_path),
        "bin_digest": blake3_file(bin_path),
        "version": version_str,
        "version_slug": ver_slug,
        "version_digest": blake3_bytes(version_str.encode("utf-8")),
        "config_before_check": config_before_check,
        "metadata_before_check": metadata_before_check,
        "offline_before_check": offline_before_check,
        "locked_before_check": locked_before_check,
        "color_before_check": color_before_check,
        "color_after_check": color_after_check,
    }


CARGO_DENY_INFO = probe_cargo_deny_cli()


def build_cargo_deny_cmd(
    exp_path,
    invert_config_order: bool = False,
    config_path=None,
    use_offline: bool = True,
    use_locked: bool = False,
    allow_unmatched_source: bool = True,
) -> list:
    assert CARGO_DENY_INFO is not None
    cfg = str(config_path if config_path is not None else deny_toml)
    pre = [CARGO_DENY_INFO["bin_path"], "deny"]
    post = ["check"]

    if use_locked:
        if CARGO_DENY_INFO["locked_before_check"]:
            pre.append("--locked")
        else:
            post.append("--locked")

    if use_offline:
        if CARGO_DENY_INFO["offline_before_check"]:
            pre.append("--offline")
        else:
            post.append("--offline")

    if CARGO_DENY_INFO["color_before_check"]:
        pre.extend(["--color", "never"])
    elif CARGO_DENY_INFO["color_after_check"]:
        post.extend(["--color", "never"])

    place_config_before = CARGO_DENY_INFO["config_before_check"]
    if invert_config_order:
        place_config_before = not place_config_before
    if place_config_before:
        pre.extend(["--config", cfg])
    else:
        post.extend(["--config", cfg])

    if exp_path is not None:
        if CARGO_DENY_INFO["metadata_before_check"]:
            pre.extend(["--metadata-path", str(exp_path)])
        else:
            post.extend(["--metadata-path", str(exp_path)])

    if allow_unmatched_source:
        post.extend(["-A", "unmatched-source"])
    post.extend(["advisories", "bans", "licenses", "sources"])
    return pre + post


def classify_cargo_deny(
    returncode: int,
    stdout: str,
    stderr: str,
    expected_exit: int,
    expected_diag_regex=None,
    expected_section_failed=None,
    forbidden_diag_regex=None,
):
    """Classify cargo-deny output strictly; any [ERROR] line or advisory DB failure fails."""
    clean_out = ANSI_RE.sub("", stdout or "")
    clean_err = ANSI_RE.sub("", stderr or "")
    combined = (clean_out + "\n" + clean_err).strip()
    non_empty_lines = [ln.strip() for ln in combined.splitlines() if ln.strip()]

    # Any [ERROR] log line from cargo-deny itself is NEVER clean (4.2):
    # classify advisory DB fetch/read failures as `advisory_db_error`, all others as `tool_invocation`.
    log_err_lines = [ln for ln in non_empty_lines if CARGO_DENY_LOG_ERROR_RE.search(ln)]
    log_err_line = next(iter(log_err_lines), None)
    if log_err_line is not None:
        # Judge the [ERROR] lines themselves: a warning elsewhere may quote an ignored RUSTSEC id from deny.toml.
        db_err_line = next((ln for ln in log_err_lines if ADVISORY_DB_ERR_RE.search(ln)), None)
        if db_err_line is not None:
            return {
                "classification": "advisory_db_error",
                "ok": False,
                "reason": f"advisory_db_error: {db_err_line}"[:512],
                "matched_diag": db_err_line[:200],
                "summary": db_err_line[:200],
            }
        return {
            "classification": "tool_invocation",
            "ok": False,
            "reason": f"tool_invocation: {log_err_line}"[:512],
            "matched_diag": log_err_line[:200],
            "summary": log_err_line[:200],
        }

    has_summary = bool(
        SUMMARY_ADVISORIES_RE.search(combined)
        and SUMMARY_BANS_RE.search(combined)
        and SUMMARY_LICENSES_RE.search(combined)
        and SUMMARY_SOURCES_RE.search(combined)
    )
    usage_match = USAGE_ERR_RE.search(combined)
    if usage_match or not has_summary:
        if ADVISORY_DB_ERR_RE.search(combined):
            first_err = next(
                (ln for ln in non_empty_lines if ADVISORY_DB_ERR_RE.search(ln)),
                non_empty_lines[0] if non_empty_lines else f"exit={returncode} advisory DB error",
            )
            return {
                "classification": "advisory_db_error",
                "ok": False,
                "reason": f"advisory_db_error: {first_err}"[:512],
                "matched_diag": first_err[:200],
                "summary": first_err[:200],
            }
        first_err = next(
            (ln for ln in non_empty_lines if ln.startswith("error:") or ln.startswith("Usage:")),
            non_empty_lines[0] if non_empty_lines else f"exit={returncode} without 4-section check summary",
        )
        return {
            "classification": "tool_invocation",
            "ok": False,
            "reason": f"tool_invocation: {first_err}"[:512],
            "matched_diag": first_err[:200],
            "summary": first_err[:200],
        }

    summary_line = next(
        (
            ln
            for ln in reversed(non_empty_lines)
            if SUMMARY_ADVISORIES_RE.search(ln)
            and SUMMARY_BANS_RE.search(ln)
            and SUMMARY_LICENSES_RE.search(ln)
            and SUMMARY_SOURCES_RE.search(ln)
        ),
        non_empty_lines[-1] if non_empty_lines else "",
    )

    if expected_exit == 0:
        has_error_diag = "error[" in combined
        all_ok = all(f"{sec} ok" in combined for sec in ALL_SECTIONS)
        if returncode == 0 and not has_error_diag and all_ok:
            return {
                "classification": "clean",
                "ok": True,
                "reason": None,
                "matched_diag": summary_line[:200],
                "summary": summary_line[:200],
            }
        err_line = next((ln for ln in non_empty_lines if "error[" in ln), summary_line)
        return {
            "classification": "denied",
            "ok": False,
            "reason": f"expected clean exit=0 with all 4 sections ok and no error[, got exit={returncode} ({err_line})"[:512],
            "matched_diag": err_line[:200],
            "summary": summary_line[:200],
        }

    # Negative denial case: MUST match exit code, isolated failed section (all other sections ok),
    # seeded diagnostic regex, and must NOT trigger any forbidden diagnostic regex.
    if expected_section_failed:
        section_ok = (f"{expected_section_failed} FAILED" in combined) and all(
            f"{sec} ok" in combined for sec in ALL_SECTIONS if sec != expected_section_failed
        )
    else:
        section_ok = True

    diag_match = None
    if expected_diag_regex is not None:
        diag_match = re.search(expected_diag_regex, combined, re.MULTILINE)
    diag_ok = (expected_diag_regex is None) or (diag_match is not None)

    forbidden_hit = None
    if forbidden_diag_regex is not None:
        forbidden_hit = re.search(forbidden_diag_regex, combined, re.MULTILINE)
    forbidden_ok = forbidden_hit is None

    if returncode == expected_exit and section_ok and diag_ok and forbidden_ok:
        matched_text = diag_match.group(0).splitlines()[0].strip() if diag_match else summary_line
        return {
            "classification": "denied",
            "ok": True,
            "reason": None,
            "matched_diag": matched_text[:200],
            "summary": summary_line[:200],
        }

    return {
        "classification": "unexpected_outcome" if returncode == 0 else "missing_seeded_diagnostic",
        "ok": False,
        "reason": (
            f"exit={returncode} expected={expected_exit} section_ok={section_ok} "
            f"diag_ok={diag_ok} forbidden_ok={forbidden_ok} summary={summary_line}"
        )[:512],
        "matched_diag": summary_line[:200],
        "summary": summary_line[:200],
    }


def emit_cargo_deny_missing(step: str, seed: dict, inputs: dict, exp_val: dict, fault_class=None):
    """Missing cargo-deny is ALWAYS a hard FAIL ('cargo-deny not found'), never NOT-RUN (4.1)."""
    fault_obj = None
    if fault_class is not None:
        fault_obj = {
            "class": fault_class,
            "control": "missed",
            "library": fixture_manifest_digest,
            "trial": 0,
        }
    emit(
        step=step,
        seed=seed,
        inputs=inputs,
        expected=exp_val,
        observed={
            "t": "map",
            "v": {
                "outcome": {
                    "t": "enum",
                    "of": "cargo_deny_outcome",
                    "v": "tool_missing",
                },
            },
        },
        cmp_op="eq",
        verdict="FAIL",
        decision="missed" if fault_class is not None else "refused",
        reason="cargo-deny not found",
        refusal=None,
        fault=fault_obj,
        exec_rec=None,
        elapsed_ms=0.0,
    )


def run_cargo_deny_step(
    step: str,
    meta_rel,
    expected_exit: int,
    expected_diag_regex=None,
    expected_section_failed=None,
    forbidden_diag_regex=None,
    fault_class=None,
    fault_control=None,
    fixture_seed=None,
    live_workspace: bool = False,
):
    inputs = {"deny_policy": deny_digest}
    if meta_rel is not None:
        meta_path = fixture_dir / meta_rel
        inputs["metadata"] = blake3_file(meta_path)
    if CARGO_DENY_INFO is not None:
        inputs["bin:cargo-deny"] = CARGO_DENY_INFO["bin_digest"]
        inputs["cargo_deny_version"] = CARGO_DENY_INFO["version_digest"]
        inputs[f"tool:cargo-deny:{CARGO_DENY_INFO['version_slug']}"] = CARGO_DENY_INFO["version_digest"]

    seed = (
        {"kind": "fixture", "value": fixture_seed}
        if fixture_seed is not None
        else {"kind": "none", "value": None}
    )
    exp_val = {
        "of": "cargo_deny_outcome",
        "src": "spec:BD-004",
        "t": "enum",
        "v": "clean" if expected_exit == 0 else "denied",
    }

    if not has_cargo_deny or CARGO_DENY_INFO is None:
        emit_cargo_deny_missing(step, seed, inputs, exp_val, fault_class=fault_class)
        return

    exp_path = None
    if meta_rel is not None:
        meta_path = fixture_dir / meta_rel
        raw = meta_path.read_text().replace("${FIXTURE_ROOT}", str(fixture_dir))
        exp_path = expanded_dir / (step.replace(".", "_") + ".json")
        exp_path.write_text(raw)

    if live_workspace:
        # Live workspace check matches CI: `--locked`, all 4 checks (`advisories`, `bans`, `licenses`, `sources`).
        cmd = build_cargo_deny_cmd(
            None,
            invert_config_order=False,
            use_offline=False,
            use_locked=True,
            allow_unmatched_source=False,
        )
    else:
        cmd = build_cargo_deny_cmd(
            exp_path,
            invert_config_order=False,
            use_offline=True,
            use_locked=False,
            allow_unmatched_source=True,
        )

    timeout_s = CARGO_DENY_ONLINE_TIMEOUT_SECONDS if live_workspace else CARGO_DENY_OFFLINE_TIMEOUT_SECONDS
    proc, elapsed_ms = run_logged_step(
        cmd, timeout_s=timeout_s, step=step, seed=seed,
        inputs=inputs, expected=exp_val, fault_class=fault_class,
    )
    if proc is None:
        return

    classified = classify_cargo_deny(
        proc.returncode,
        proc.stdout,
        proc.stderr,
        expected_exit=expected_exit,
        expected_diag_regex=expected_diag_regex,
        expected_section_failed=expected_section_failed,
        forbidden_diag_regex=forbidden_diag_regex,
    )
    ok = classified["ok"]
    verdict = "PASS" if ok else "FAIL"
    if fault_class is not None:
        decision = "caught" if ok else "missed"
        fault_obj = {
            "class": fault_class,
            "control": fault_control if ok else "missed",
            "library": fixture_manifest_digest,
            "trial": 0,
        }
    else:
        decision = "accepted" if ok else "refused"
        fault_obj = None

    obs_val = {
        "t": "map",
        "v": {
            "cargo_deny_version": {"t": "str", "v": CARGO_DENY_INFO["version"]},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "matched_diagnostic": {"t": "str", "v": classified["matched_diag"]},
            "outcome": {
                "t": "enum",
                "of": "cargo_deny_outcome",
                "v": classified["classification"],
            },
            "summary": {"t": "str", "v": classified["summary"]},
        },
    }

    emit(
        step=step,
        seed=seed,
        inputs=inputs,
        expected=exp_val,
        observed=obs_val,
        cmp_op="eq",
        verdict=verdict,
        decision=decision,
        reason=classified["reason"],
        refusal=None,
        fault=fault_obj,
        exec_rec=None,
        elapsed_ms=elapsed_ms,
    )


def run_cargo_deny_classifier_selftest(
    step: str,
    meta_rel: str,
    expected_class: str,
    fault_class: str,
    fixture_seed: str,
    mode: str,
):
    """Negative self-tests for cargo-deny classifier (4.2):
    - mode='wrong_arg_order': inverted --config order -> tool_invocation (not bans denial)
    - mode='workspace_read_error': missing workspace Cargo.toml produces [ERROR] -> tool_invocation (never clean)
    - mode='advisory_db_error': missing advisory DB path -> advisory_db_error (never clean)
    """
    meta_path = fixture_dir / meta_rel
    inputs = {
        "deny_policy": deny_digest,
        "metadata": blake3_file(meta_path),
    }
    if CARGO_DENY_INFO is not None:
        inputs["bin:cargo-deny"] = CARGO_DENY_INFO["bin_digest"]
        inputs["cargo_deny_version"] = CARGO_DENY_INFO["version_digest"]
        inputs[f"tool:cargo-deny:{CARGO_DENY_INFO['version_slug']}"] = CARGO_DENY_INFO["version_digest"]

    seed = {"kind": "fixture", "value": fixture_seed}
    exp_val = {
        "of": "cargo_deny_outcome",
        "src": "spec:BD-004",
        "t": "enum",
        "v": expected_class,
    }

    if not has_cargo_deny or CARGO_DENY_INFO is None:
        emit_cargo_deny_missing(step, seed, inputs, exp_val, fault_class=fault_class)
        return

    raw = meta_path.read_text().replace("${FIXTURE_ROOT}", str(fixture_dir))
    cfg_override = None
    invert_order = False
    if mode == "wrong_arg_order":
        invert_order = True
    elif mode == "workspace_read_error":
        missing_ws = work_base / "nonexistent_workspace_root"
        patched = raw.replace(f'"workspace_root": "{fixture_dir}"', f'"workspace_root": "{missing_ws}"')
        assert patched != raw, "workspace_read_error self-test failed to patch workspace_root"
        raw = patched
    elif mode == "advisory_db_error":
        missing_db = work_base / "nonexistent_advisory_db"
        orig_cfg = deny_toml.read_text()
        cfg_text = orig_cfg.replace(
            '[advisories]\nyanked = "deny"',
            f'[advisories]\ndb-path = "{missing_db}"\nyanked = "deny"',
        )
        assert cfg_text != orig_cfg, "advisory_db_error self-test failed to patch deny.toml db-path"
        cfg_override = expanded_dir / (step.replace(".", "_") + "_deny.toml")
        cfg_override.write_text(cfg_text)

    exp_path = expanded_dir / (step.replace(".", "_") + ".json")
    exp_path.write_text(raw)
    cmd = build_cargo_deny_cmd(
        exp_path,
        invert_config_order=invert_order,
        config_path=cfg_override,
        use_offline=True,
        use_locked=False,
        allow_unmatched_source=True,
    )

    proc, elapsed_ms = run_logged_step(
        cmd, timeout_s=CARGO_DENY_OFFLINE_TIMEOUT_SECONDS, step=step, seed=seed,
        inputs=inputs, expected=exp_val, fault_class=fault_class,
    )
    if proc is None:
        return

    if mode == "wrong_arg_order":
        classified = classify_cargo_deny(
            proc.returncode,
            proc.stdout,
            proc.stderr,
            expected_exit=2,
            expected_diag_regex=r"error\[banned\][^\n]*tokio",
            expected_section_failed="bans",
        )
    else:
        classified = classify_cargo_deny(
            proc.returncode,
            proc.stdout,
            proc.stderr,
            expected_exit=0,
        )

    caught = (
        (not classified["ok"])
        and classified["classification"] == expected_class
        and str(classified["reason"] or "").startswith(expected_class)
    )
    verdict = "PASS" if caught else "FAIL"
    decision = "caught" if caught else "missed"
    fault_obj = {
        "class": fault_class,
        "control": "cargo_deny.diagnostic_classifier" if caught else "missed",
        "library": fixture_manifest_digest,
        "trial": 0,
    }
    obs_val = {
        "t": "map",
        "v": {
            "cargo_deny_version": {"t": "str", "v": CARGO_DENY_INFO["version"]},
            "classifier_reason": {"t": "str", "v": str(classified["reason"] or "")[:200]},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "outcome": {
                "t": "enum",
                "of": "cargo_deny_outcome",
                "v": classified["classification"],
            },
        },
    }
    reason = (
        None
        if caught
        else f"mode={mode} was NOT classified as {expected_class} (got {classified['classification']!r}, rc={proc.returncode}, reason={classified['reason']!r})"[:512]
    )

    emit(
        step=step,
        seed=seed,
        inputs=inputs,
        expected=exp_val,
        observed=obs_val,
        cmp_op="eq",
        verdict=verdict,
        decision=decision,
        reason=reason,
        refusal=None,
        fault=fault_obj,
        exec_rec=None,
        elapsed_ms=elapsed_ms,
    )


# 1. Bracket: run.start
t_run_start = time.monotonic()
emit(
    step="run.start",
    seed={"kind": "none", "value": None},
    inputs={
        "bin:xtask": bin_xtask_digest,
        "commit": commit_digest,
        "deny_policy": deny_digest,
        "fixtures": fixture_manifest_digest,
        "mutation_library": fixture_manifest_digest,
        "registry": profiles_digest,
        "stack_lock": stack_lock_digest,
    },
    expected=None,
    observed={
        "t": "map",
        "v": {
            "build_profile": {"t": "str", "v": "m0"},
            "determinism_lane": {"t": "str", "v": detect_lane()},
            "harness": {"t": "digest", "v": script_digest},
            "host": {"t": "str", "v": socket.gethostname()},
            "runner": tl.runner_identity(),
        },
    },
    cmp_op="none",
    verdict="PASS",
    decision="none",
    reason=None,
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.0,
)

def run_live_profile_checks():
    argv = ["check-deps", "--live-profiles", "--require-m0-pair", "--json"]
    seed = {"kind": "none", "value": None}
    inputs = {"registry": profiles_digest, "deny_policy": deny_digest}
    expected = {"t": "enum", "of": "cargo_deny_outcome", "v": "clean", "src": "spec:BD-004"}
    proc, elapsed = run_logged_step(
        [str(xtask_bin)] + argv, timeout_s=CARGO_DENY_ONLINE_TIMEOUT_SECONDS,
        step="profile.live.invocation", seed=seed, inputs=inputs, expected=expected, fault_class=None,
    )
    if proc is None:
        return
    exec_rec = make_xtask_exec(["xtask"] + argv, proc.returncode, bin_xtask_digest)
    try:
        result = json.loads(proc.stdout)
        proof_proc, _ = run_logged_step(
            [str(xtask_bin), "profile-activation", "--profiles", str(profiles_toml)],
            timeout_s=XTASK_TIMEOUT_SECONDS, step="profile.live.activation_proof",
            seed=seed, inputs=inputs, expected=expected, fault_class=None,
        )
        if proof_proc is None:
            return
        if proof_proc.returncode != 0:
            raise ValueError(f"locked activation proof failed: {proof_proc.stderr.strip()}")
        profiles = verify_live_profile_report(result, json.loads(proof_proc.stdout), proc.returncode)
        if not {"m0", "m0-kill-fsql"}.issubset(row["profile_id"] for row in profiles):
            raise ValueError("live profile report missing the M0 pair")
    except (ValueError, KeyError, TypeError) as error:
        emit(
            step="profile.live.invocation", seed=seed, inputs=inputs, expected=expected,
            observed={"t": "str", "v": "invalid live profile report"}, cmp_op="eq",
            verdict="FAIL", decision="refused", reason=(proc.stderr.strip() or str(error))[:480],
            refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=elapsed,
        )
        return

    inputs["live_report"] = blake3_bytes(proc.stdout.encode())
    step_names = set()
    for index, row in enumerate(profiles):
        name = row["profile_id"]
        step = "profile.live." + re.sub(r"[^a-zA-Z0-9_]", "_", name).lower()
        if step in step_names:
            step += f"_{index}"
        step_names.add(step)
        verdict = row["verdict"]
        if verdict == "NOT-ACTIVE":
            # The FMT schema uses NOT-RUN for a check that did not execute.
            # The reason and digest preserve the independently verified outcome.
            emit(
                step=step, seed=seed, inputs={**inputs, "profile_activation": row["activation_digest"]},
                expected=None, observed=None, cmp_op="none", verdict="NOT-RUN", decision="none",
                reason=row["reason"], refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=elapsed,
                verified_inactive=True,
            )
            continue
        reason = row.get("reason")
        evidence = row.get("evidence")
        tool_refusal = row.get("tool_version_refusal")
        if tool_refusal is not None:
            if (
                verdict == "NOT-RUN" and isinstance(tool_refusal, dict)
                and tool_refusal.get("code") == "tool_version_mismatch"
                and tool_refusal.get("tool") == "cargo-deny"
                and all(isinstance(tool_refusal.get(k), str) and tool_refusal[k]
                        for k in ("observed", "expected"))
                and tool_refusal["observed"] != tool_refusal["expected"]
            ):
                reason = (f"tool_version_mismatch: cargo-deny observed {tool_refusal['observed']}, "
                          f"expected {tool_refusal['expected']}")
            else:
                verdict, reason = "FAIL", "invalid cargo-deny tool version refusal"
        if verdict == "PASS":
            processes = evidence.get("processes", []) if isinstance(evidence, dict) else []
            if not processes or any(
                p.get("check_deps", {}).get("verdict") != "PASS"
                or p.get("cargo_deny", {}).get("verdict") != "PASS"
                or not p.get("metadata_digest") or not p.get("unit_graph_digest") for p in processes
            ):
                verdict, reason = "FAIL", "missing live per-binary dependency or cargo-deny evidence"
        if verdict == "NOT-RUN" and (not isinstance(reason, str) or not reason.strip() or evidence is not None):
            verdict, reason = "FAIL", "invalid unresolved profile receipt"
        if verdict != "PASS":
            reason = (f"{name}: {reason or 'dependency or cargo-deny check failed'}").encode()[:512].decode(errors="ignore")
        emit(
            step=step, seed=seed, inputs=inputs, expected=expected if verdict != "NOT-RUN" else None,
            observed=None if verdict == "NOT-RUN" else {
                "t": "enum", "of": "cargo_deny_outcome", "v": "clean" if verdict == "PASS" else "denied",
            },
            cmp_op="none" if verdict == "NOT-RUN" else "eq", verdict=verdict,
            decision={"PASS": "accepted", "FAIL": "refused", "NOT-RUN": "none"}[verdict],
            reason=None if verdict == "PASS" else reason, refusal=None, fault=None, exec_rec=exec_rec, elapsed_ms=elapsed,
        )


# 2. Workspace lint and separately resolved live profile evidence.
run_xtask_step(
    step="workspace.live_check_deps",
    argv_tail=["--json"],
    inputs={"deny_policy": deny_digest, "registry": profiles_digest},
    expected_exit=0,
    expected_diags=[],
)
run_cargo_deny_step(
    step="workspace.live_cargo_deny",
    meta_rel=None,
    expected_exit=0,
    live_workspace=True,
)
run_live_profile_checks()

# 3. Pinned fixture control for M0 (`m0`)
run_xtask_step(
    step="fixture.m0.check_deps",
    argv_tail=[
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_valid.json"),
        "--json",
    ],
    inputs={
        "lock": blake3_file(fixture_dir / "locks/m0.lock"),
        "metadata": blake3_file(fixture_dir / "metadata/m0_clean.json"),
        "receipt": blake3_file(fixture_dir / "receipts/m0_valid.json"),
        "registry": profiles_digest,
    },
    expected_exit=0,
    expected_diags=[],
    fixture_seed="m0_isolated_clean",
)
run_cargo_deny_step(
    step="fixture.m0.cargo_deny",
    meta_rel="metadata/m0_clean.json",
    expected_exit=0,
    fixture_seed="m0_isolated_clean",
)

# 4. Pinned fixture control for lawful KILL-FSQL absence (`m0-kill-fsql`)
run_xtask_step(
    step="fixture.m0_kill_fsql.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_kill_fsql_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_kill_fsql_valid.json"),
        "--json",
    ],
    inputs={
        "lock": blake3_file(fixture_dir / "locks/m0-kill-fsql.lock"),
        "metadata": blake3_file(fixture_dir / "metadata/m0_kill_fsql_clean.json"),
        "receipt": blake3_file(fixture_dir / "receipts/m0_kill_fsql_valid.json"),
        "registry": profiles_digest,
    },
    expected_exit=0,
    expected_diags=[],
    fixture_seed="m0_kill_fsql_lawful_absence",
)
run_cargo_deny_step(
    step="fixture.m0_kill_fsql.cargo_deny",
    meta_rel="metadata/m0_kill_fsql_clean.json",
    expected_exit=0,
    fixture_seed="m0_kill_fsql_lawful_absence",
)

# 5. Pinned fixture control for the isolated satellite (`sat-mcp`)
run_xtask_step(
    step="fixture.satellite_mcp.check_deps",
    argv_tail=[
        "--profiles", str(fixture_dir / "profiles/satellite_mcp.toml"),
        "--profile", "sat-mcp",
        "--satellite",
        "--metadata", str(fixture_dir / "metadata/satellite_mcp_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--json",
    ],
    inputs={
        "metadata": blake3_file(fixture_dir / "metadata/satellite_mcp_clean.json"),
        "profiles": blake3_file(fixture_dir / "profiles/satellite_mcp.toml"),
    },
    expected_exit=0,
    expected_diags=[],
    fixture_seed="satellite_mcp_isolated_clean",
)
run_cargo_deny_step(
    step="fixture.satellite_mcp.cargo_deny",
    meta_rel="metadata/satellite_mcp_clean.json",
    expected_exit=0,
    fixture_seed="satellite_mcp_isolated_clean",
)

# 6. Seeded faults & refusal cases
run_xtask_step(
    step="fault.tokio_direct.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_tokio_direct.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_tokio_direct.json")},
    expected_exit=1,
    expected_diags=["l4_banned_crate"],
    fault_class="bd004.l4.tokio_direct",
    fault_control="xtask.check_deps.l4_bans",
    fixture_seed="seeded_tokio_direct",
)
run_cargo_deny_step(
    step="fault.tokio_direct.cargo_deny",
    meta_rel="metadata/seeded_tokio_direct.json",
    expected_exit=2,
    expected_diag_regex=r"error\[banned\][^\n]*tokio",
    expected_section_failed="bans",
    fault_class="bd004.l4.tokio_direct",
    fault_control="cargo_deny.bans",
    fixture_seed="seeded_tokio_direct",
)

run_xtask_step(
    step="fault.tokio_build_dep.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_tokio_build_dep.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_tokio_build_dep.json")},
    expected_exit=1,
    expected_diags=["l4_banned_crate"],
    fault_class="bd004.l4.tokio_build_dep",
    fault_control="xtask.check_deps.l4_bans",
    fixture_seed="seeded_tokio_build_dep",
)
run_cargo_deny_step(
    step="fault.tokio_build_dep.cargo_deny",
    meta_rel="metadata/seeded_tokio_build_dep.json",
    expected_exit=2,
    expected_diag_regex=r"error\[banned\][^\n]*tokio",
    expected_section_failed="bans",
    fault_class="bd004.l4.tokio_build_dep",
    fault_control="cargo_deny.bans",
    fixture_seed="seeded_tokio_build_dep",
)

run_xtask_step(
    step="fault.smol_banned.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_smol.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_smol.json")},
    expected_exit=1,
    expected_diags=["smol_banned"],
    fault_class="bd004.int_as_001_c.smol",
    fault_control="xtask.check_deps.int_as_001_c",
    fixture_seed="seeded_smol_banned",
)
run_cargo_deny_step(
    step="fault.smol_banned.cargo_deny",
    meta_rel="metadata/seeded_smol.json",
    expected_exit=2,
    expected_diag_regex=r"error\[banned\][^\n]*smol",
    expected_section_failed="bans",
    fault_class="bd004.int_as_001_c.smol",
    fault_control="cargo_deny.bans",
    fixture_seed="seeded_smol_banned",
)

run_xtask_step(
    step="fault.second_asupersync_501",
    argv_tail=[
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/seeded_second_asupersync.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_second_asupersync.json")},
    expected_exit=8,
    expected_refusals=["FPLINE-REF-501"],
    expected_diags=["second_asupersync_id", "unapproved_git_repo"],
    fault_class="bd004.int_as_001_a.second_asupersync_id",
    fault_control="xtask.check_deps.one_package_id_501",
    fixture_seed="seeded_second_asupersync_501",
)

run_xtask_step(
    step="fault.ftui_off_profile_executor",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_ftui_executor.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_ftui_executor.json")},
    expected_exit=1,
    expected_diags=["unadmitted_feature_activation"],
    fault_class="bd004.a08.ftui_asupersync_executor",
    fault_control="xtask.check_deps.feature_admission",
    fixture_seed="seeded_ftui_off_profile_executor",
)

# 4.4: Isolated required-git-spec negatives on the ALLOWED frankensqlite repo (?branch=, ?tag=, bare)
run_xtask_step(
    step="fault.floating_branch.check_deps",
    argv_tail=[
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/seeded_floating_branch.json"),
        "--manifest", str(fixture_dir / "manifests/floating_branch.toml"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--json",
    ],
    inputs={
        "manifest": blake3_file(fixture_dir / "manifests/floating_branch.toml"),
        "metadata": blake3_file(fixture_dir / "metadata/seeded_floating_branch.json"),
    },
    expected_exit=1,
    expected_diags=["floating_source"],
    fault_class="bd004.sources.floating_branch",
    fault_control="xtask.check_deps.source_policy",
    fixture_seed="seeded_floating_branch",
)
run_cargo_deny_step(
    step="fault.floating_branch.cargo_deny",
    meta_rel="metadata/seeded_floating_branch.json",
    expected_exit=8,
    expected_diag_regex=r"error\[git-source-underspecified\][^\n]*expected 'rev', but found 'branch'",
    forbidden_diag_regex=r"error\[source-not-allowed\]",
    expected_section_failed="sources",
    fault_class="bd004.sources.floating_branch",
    fault_control="cargo_deny.sources.required_git_spec",
    fixture_seed="seeded_floating_branch",
)

run_xtask_step(
    step="fault.floating_tag.check_deps",
    argv_tail=[
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/seeded_floating_tag.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_floating_tag.json")},
    expected_exit=1,
    expected_diags=["floating_source"],
    fault_class="bd004.sources.floating_tag",
    fault_control="xtask.check_deps.source_policy",
    fixture_seed="seeded_floating_tag",
)
run_cargo_deny_step(
    step="fault.floating_tag.cargo_deny",
    meta_rel="metadata/seeded_floating_tag.json",
    expected_exit=8,
    expected_diag_regex=r"error\[git-source-underspecified\][^\n]*expected 'rev', but found 'tag'",
    forbidden_diag_regex=r"error\[source-not-allowed\]",
    expected_section_failed="sources",
    fault_class="bd004.sources.floating_tag",
    fault_control="cargo_deny.sources.required_git_spec",
    fixture_seed="seeded_floating_tag",
)

run_xtask_step(
    step="fault.floating_bare.check_deps",
    argv_tail=[
        "--profile", "m0",
        "--metadata", str(fixture_dir / "metadata/seeded_floating_bare.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_floating_bare.json")},
    expected_exit=1,
    expected_diags=["floating_source"],
    fault_class="bd004.sources.floating_bare",
    fault_control="xtask.check_deps.source_policy",
    fixture_seed="seeded_floating_bare",
)
run_cargo_deny_step(
    step="fault.floating_bare.cargo_deny",
    meta_rel="metadata/seeded_floating_bare.json",
    expected_exit=8,
    expected_diag_regex=r"error\[git-source-underspecified\][^\n]*expected 'rev', but found 'any'",
    forbidden_diag_regex=r"error\[source-not-allowed\]",
    expected_section_failed="sources",
    fault_class="bd004.sources.floating_bare",
    fault_control="cargo_deny.sources.required_git_spec",
    fixture_seed="seeded_floating_bare",
)

# 4.4: Unknown registry e2e step
run_xtask_step(
    step="fault.unknown_registry.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_unknown_registry.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_unknown_registry.json")},
    expected_exit=1,
    expected_diags=["unapproved_registry"],
    fault_class="bd004.sources.unknown_registry",
    fault_control="xtask.check_deps.source_policy",
    fixture_seed="seeded_unknown_registry",
)
run_cargo_deny_step(
    step="fault.unknown_registry.cargo_deny",
    meta_rel="metadata/seeded_unknown_registry.json",
    expected_exit=8,
    expected_diag_regex=r"error\[source-not-allowed\][^\n]*'registry' source not explicitly allowed",
    expected_section_failed="sources",
    fault_class="bd004.sources.unknown_registry",
    fault_control="cargo_deny.sources",
    fixture_seed="seeded_unknown_registry",
)

run_xtask_step(
    step="fault.local_sibling_path",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_local_sibling.json"),
        "--manifest", str(fixture_dir / "manifests/local_sibling.toml"),
        "--fixture-root", str(fixture_dir),
        "--json",
    ],
    inputs={
        "manifest": blake3_file(fixture_dir / "manifests/local_sibling.toml"),
        "metadata": blake3_file(fixture_dir / "metadata/seeded_local_sibling.json"),
    },
    expected_exit=1,
    expected_diags=["local_sibling_path"],
    fault_class="bd004.sources.local_sibling_path",
    fault_control="xtask.check_deps.source_policy",
    fixture_seed="seeded_local_sibling_path",
)

run_xtask_step(
    step="fault.unapproved_licence.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_unapproved_licence.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_unapproved_licence.json")},
    expected_exit=1,
    expected_diags=["unapproved_licence"],
    fault_class="bd004.licenses.unapproved_spdx",
    fault_control="xtask.check_deps.license_policy",
    fixture_seed="seeded_unapproved_licence",
)
run_cargo_deny_step(
    step="fault.unapproved_licence.cargo_deny",
    meta_rel="metadata/seeded_unapproved_licence.json",
    expected_exit=4,
    expected_diag_regex=r"error\[rejected\]",
    expected_section_failed="licenses",
    fault_class="bd004.licenses.unapproved_spdx",
    fault_control="cargo_deny.licenses",
    fixture_seed="seeded_unapproved_licence",
)

run_xtask_step(
    step="fault.modified_rider.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_modified_rider.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_modified_rider.json")},
    expected_exit=1,
    expected_diags=["modified_rider_text"],
    fault_class="bd004.licenses.modified_rider",
    fault_control="xtask.check_deps.rider_integrity",
    fixture_seed="seeded_modified_rider_text",
)
run_cargo_deny_step(
    step="fault.modified_rider.cargo_deny",
    meta_rel="metadata/seeded_modified_rider.json",
    expected_exit=4,
    expected_diag_regex=r"error\[unlicensed\]",
    expected_section_failed="licenses",
    fault_class="bd004.licenses.modified_rider",
    fault_control="cargo_deny.licenses",
    fixture_seed="seeded_modified_rider_text",
)

# 4.3: Unlisted third-party crate declaring the rider LicenseRef MUST be rejected (no global allow)
run_xtask_step(
    step="fault.rogue_rider.check_deps",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/seeded_rogue_rider.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--json",
    ],
    inputs={"metadata": blake3_file(fixture_dir / "metadata/seeded_rogue_rider.json")},
    expected_exit=1,
    expected_diags=["unapproved_licence"],
    fault_class="bd004.licenses.rogue_rider",
    fault_control="xtask.check_deps.rider_named_only",
    fixture_seed="seeded_rogue_rider",
)
run_cargo_deny_step(
    step="fault.rogue_rider.cargo_deny",
    meta_rel="metadata/seeded_rogue_rider.json",
    expected_exit=4,
    expected_diag_regex=r"error\[rejected\]",
    expected_section_failed="licenses",
    fault_class="bd004.licenses.rogue_rider",
    fault_control="cargo_deny.licenses.no_global_rider_allow",
    fixture_seed="seeded_rogue_rider",
)

# 4.2: Advisories negative (ring 0.17.8 RUSTSEC-2025-0009)
run_cargo_deny_step(
    step="fault.vulnerable_ring.cargo_deny",
    meta_rel="metadata/seeded_vulnerable_ring.json",
    expected_exit=1,
    expected_diag_regex=r"error\[vulnerability\][\s\S]*RUSTSEC-2025-0009",
    expected_section_failed="advisories",
    fault_class="bd004.advisories.rustsec_ring",
    fault_control="cargo_deny.advisories",
    fixture_seed="seeded_vulnerable_ring",
)

# 4.2: Negative classifier self-tests (wrong --config order, [ERROR] log line, advisory DB error)
run_cargo_deny_classifier_selftest(
    step="fault.cargo_deny_wrong_arg_order",
    meta_rel="metadata/seeded_tokio_direct.json",
    expected_class="tool_invocation",
    fault_class="bd004.tool.wrong_arg_order",
    fixture_seed="seeded_wrong_arg_order",
    mode="wrong_arg_order",
)
run_cargo_deny_classifier_selftest(
    step="fault.cargo_deny_log_error",
    meta_rel="metadata/m0_clean.json",
    expected_class="tool_invocation",
    fault_class="bd004.tool.log_error_not_clean",
    fixture_seed="seeded_log_error",
    mode="workspace_read_error",
)
run_cargo_deny_classifier_selftest(
    step="fault.cargo_deny_advisory_db_error",
    meta_rel="metadata/m0_clean.json",
    expected_class="advisory_db_error",
    fault_class="bd004.tool.advisory_db_error",
    fixture_seed="seeded_advisory_db_error",
    mode="advisory_db_error",
)

run_xtask_step(
    step="fault.first_party_unsafe",
    argv_tail=[
        "--profile", "m0-kill-fsql",
        "--metadata", str(fixture_dir / "metadata/m0_kill_fsql_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0-kill-fsql.lock"),
        "--source-root", str(fixture_dir / "sources"),
        "--json",
    ],
    inputs={"source": blake3_file(fixture_dir / "sources/fpline-units/src/lib.rs")},
    expected_exit=1,
    expected_diags=["first_party_unsafe"],
    fault_class="bd004.l3.first_party_unsafe",
    fault_control="xtask.check_deps.l3_scanner",
    fixture_seed="seeded_first_party_unsafe",
)

run_xtask_step(
    step="fault.missing_fallback_row",
    argv_tail=[
        "--profiles", str(fixture_dir / "profiles/m0_missing_fallback.toml"),
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--json",
    ],
    inputs={"profiles": blake3_file(fixture_dir / "profiles/m0_missing_fallback.toml")},
    expected_exit=1,
    expected_diags=["missing_required_profile"],
    fault_class="bd004.profiles.missing_fallback_row",
    fault_control="xtask.check_deps.profile_binding",
    fixture_seed="seeded_missing_fallback_row",
)

run_xtask_step(
    step="fault.swapped_graph_receipt",
    argv_tail=[
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_swapped_graph.json"),
        "--json",
    ],
    inputs={"receipt": blake3_file(fixture_dir / "receipts/m0_swapped_graph.json")},
    expected_exit=1,
    expected_diags=["resolved_graph_digest_mismatch"],
    fault_class="bd004.profiles.swapped_graph_receipt",
    fault_control="xtask.check_deps.receipt_binding",
    fixture_seed="seeded_swapped_graph_receipt",
)

run_xtask_step(
    step="fault.declared_features_drift",
    argv_tail=[
        "--profiles", str(fixture_dir / "profiles/m0_drifted_features.toml"),
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_valid.json"),
        "--json",
    ],
    inputs={
        "profiles": blake3_file(fixture_dir / "profiles/m0_drifted_features.toml"),
        "receipt": blake3_file(fixture_dir / "receipts/m0_valid.json"),
    },
    expected_exit=1,
    expected_diags=["declared_features_drift", "manifest_digest_mismatch", "profile_row_digest_mismatch"],
    fault_class="bd004.profiles.declared_features_drift",
    fault_control="xtask.check_deps.receipt_binding",
    fixture_seed="seeded_declared_features_drift",
)

run_xtask_step(
    step="fault.workspace_union",
    argv_tail=[
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_workspace_union.json"),
        "--json",
    ],
    inputs={"receipt": blake3_file(fixture_dir / "receipts/m0_workspace_union.json")},
    expected_exit=1,
    expected_diags=["workspace_union_invocation"],
    fault_class="bd004.profiles.workspace_union",
    fault_control="xtask.check_deps.receipt_binding",
    fixture_seed="seeded_workspace_union",
)

run_xtask_step(
    step="fault.all_features_receipt",
    argv_tail=[
        "--profile", "m0",
        "--require-m0-pair",
        "--metadata", str(fixture_dir / "metadata/m0_clean.json"),
        "--fixture-root", str(fixture_dir),
        "--lock", str(fixture_dir / "locks/m0.lock"),
        "--receipt", str(fixture_dir / "receipts/m0_all_features.json"),
        "--json",
    ],
    inputs={"receipt": blake3_file(fixture_dir / "receipts/m0_all_features.json")},
    expected_exit=1,
    expected_diags=["workspace_union_invocation"],
    fault_class="bd004.profiles.all_features_receipt",
    fault_control="xtask.check_deps.receipt_binding",
    fixture_seed="seeded_all_features_receipt",
)

# 7. Complete pinned fixture suite check
run_xtask_step(
    step="fixtures.verify_suite",
    argv_tail=["--verify-fixtures", str(fixture_dir), "--json"],
    inputs={"fixtures": fixture_manifest_digest, "deny_policy": deny_digest},
    expected_exit=0,
    check_exact_diags=False,
    fixture_seed="bd004_manifest_v1",
)

# 8. Bracket: run.end
total_steps = pass_count + fail_count + not_run_count
blocking_not_run = not_run_count - inactive_count
overall_verdict = "FAIL" if fail_count else "NOT-RUN" if not_run_count else "PASS"
crash_pack_digest = None
end_reason = None
if overall_verdict == "FAIL":
    end_reason = f"{fail_count} step(s) failed, {blocking_not_run} blocking not-run"
    crash_pack_digest = tl.persist_crash_pack(
        log_out, "BD-004", run_id, [r["step"] for r in records if r["verdict"] != "PASS"],
        "tests/e2e/bd-004-check-deps.sh", xtask_bin=xtask_bin,
    )
    if crash_pack_digest is None:
        end_reason += f"; {tl.CRASH_PACK_UNAVAILABLE}"
elif overall_verdict == "NOT-RUN":
    end_reason = f"{inactive_count} verified NOT-ACTIVE, {blocking_not_run} blocking not-run"

emit(
    step="run.end",
    seed={"kind": "none", "value": None},
    inputs={"fixtures": fixture_manifest_digest},
    expected=None,
    observed={
        "fail": str(fail_count),
        "n": str(total_steps),
        "not_run": str(not_run_count),
        "pass": str(pass_count),
        "t": "counts",
    },
    cmp_op="none",
    verdict=overall_verdict,
    decision="none",
    reason=end_reason,
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=(time.monotonic() - t_run_start) * 1000.0,
    crash_pack=crash_pack_digest,
)

# Write canonical NDJSON (LF terminated, no BOM, NFC) and compute log + trace digests
lines = [canon_record(r) for r in records]
ndjson_bytes = ("\n".join(lines) + "\n").encode("utf-8")
log_out.write_bytes(ndjson_bytes)
log_digest = blake3_bytes(ndjson_bytes)

trace_lines = [trace_record_canonical(r) for r in records]
trace_digest = blake3_bytes(("\n".join(trace_lines) + "\n").encode("utf-8"))


# 9. Pre-harness FMT-TESTLOG-1 self-validator (BD-042 / PR7 rules V-01..V-22 baseline)
def check_no_forbidden_numbers(val, path=""):
    if isinstance(val, bool) or val is None or isinstance(val, str):
        return
    if isinstance(val, (int, float)):
        allowed_num_paths = {".seq", ".elapsed_ms", ".fault.trial", ".exec.exit", ".exec.signal"}
        if path not in allowed_num_paths:
            raise AssertionError(f"V-17 forbidden JSON number at {path}: {val!r}")
        return
    if isinstance(val, list):
        for idx, item in enumerate(val):
            check_no_forbidden_numbers(item, f"{path}[{idx}]")
    elif isinstance(val, dict):
        for k, v in val.items():
            check_no_forbidden_numbers(v, f"{path}.{k}")


raw_lines = tl.ndjson_lines(log_out.read_bytes())
assert len(raw_lines) >= 3, "V-05: log must contain run.start, >=1 step, and run.end"
step_re = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+)*$")
digest_re = re.compile(r"^(blake3|sha256):[0-9a-f]{64}$")
ts_re = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$")
refusal_code_re = re.compile(r"^FPLINE-REF-\d{3}$")
secret_re = re.compile(r"(AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|ghp_[A-Za-z0-9]{36})")
allowed_seed_kinds = {"lab", "generator", "fixture", "commitment", "none"}
allowed_decisions = {
    "accepted", "refused", "warned", "already_prepared", "withheld",
    "voided", "stored_nowcast", "caught", "missed", "measured",
    "indeterminate", "none",
}

parsed_recs = []
for idx, raw_line in enumerate(raw_lines):
    assert not secret_re.search(raw_line), f"V-14: secret pattern matched on line {idx}"
    obj = json.loads(raw_line)
    assert list(obj.keys()) == KEY_ORDER, f"V-01/V-20 key order mismatch at seq {idx}"
    assert raw_line == canon_record(obj), f"V-20 non-canonical line at seq {idx}"
    assert obj["schema"] == "fpline.testlog/1", f"V-03 schema mismatch at seq {idx}"
    assert ts_re.match(obj["ts"]), f"V-02 bad ts at seq {idx}"
    assert obj["run_id"] == run_id, f"V-06 run_id changed at seq {idx}"
    assert obj["seq"] == idx, f"V-04 seq gap at {idx}"
    assert obj["bead"] == "BD-004", f"V-06 bead changed at seq {idx}"
    assert step_re.match(obj["step"]), f"V-02 bad step at seq {idx}"

    seed = obj["seed"]
    assert isinstance(seed, dict) and set(seed.keys()) == {"kind", "value"}, f"V-02 seed at {idx}"
    assert seed["kind"] in allowed_seed_kinds, f"V-02 seed.kind at {idx}"
    if seed["kind"] == "commitment":
        assert digest_re.match(str(seed["value"])), f"V-16 sealed seed must be commitment digest at {idx}"

    assert isinstance(obj["inputs"], dict), f"V-02 inputs at {idx}"
    for role, dig in obj["inputs"].items():
        assert digest_re.match(str(dig)), f"V-02 bad digest for input {role} at {idx}"
    exp_in_d = blake3_bytes(canon_json(obj["inputs"]).encode())
    assert obj["inputs_digest"] == exp_in_d, f"V-18 inputs_digest mismatch at seq {idx}"

    assert obj["tolerance_id"] is None and obj["cmp"] != "tol", f"V-08 tolerance violation at seq {idx}"

    assert obj["verdict"] in {"PASS", "FAIL", "NOT-RUN"}, f"V-02 verdict at {idx}"
    assert obj["decision"] in allowed_decisions, f"V-02 decision at {idx}"
    if obj["verdict"] == "PASS":
        assert obj["reason"] is None, f"V-02 PASS must have null reason at {idx}"
        assert obj["observed"] is not None, f"V-02 PASS must have observed at {idx}"
    elif obj["verdict"] == "NOT-RUN":
        assert isinstance(obj["reason"], str) and 0 < len(obj["reason"]) <= 512, f"V-22 NOT-RUN reason at {idx}"
        if obj["step"] != "run.end":
            assert obj["observed"] is None, f"V-02 NOT-RUN step must have null observed at {idx}"
    else:
        assert isinstance(obj["reason"], str) and 0 < len(obj["reason"]) <= 512, f"V-02 FAIL reason at {idx}"

    if obj["refusal"] is not None:
        ref = obj["refusal"]
        assert isinstance(ref, dict) and set(ref.keys()) == {"code", "title"}, f"V-09 refusal shape at {idx}"
        assert refusal_code_re.match(ref["code"]), f"V-09 refusal code at {idx}"
    if obj["fault"] is not None:
        flt = obj["fault"]
        assert isinstance(flt, dict) and set(flt.keys()) == {"class", "control", "library", "trial"}, f"V-10 fault shape at {idx}"
        assert flt["library"] == fixture_manifest_digest, f"V-10 fault.library mismatch at {idx}"

    tl.validate_exec(obj["exec"], {"xtask": bin_xtask_digest}, idx)

    if obj["expected"] is not None:
        assert "src" in obj["expected"] and obj["expected"]["src"], f"V-19 missing expected.src at seq {idx}"

    check_no_forbidden_numbers(obj)
    parsed_recs.append(obj)

assert parsed_recs[0]["step"] == "run.start", "V-05 first record must be run.start"
assert parsed_recs[0]["inputs"].get("bin:xtask") == bin_xtask_digest, "V-12 missing run.start xtask pin"
assert parsed_recs[-1]["step"] == "run.end", "V-05 last record must be run.end"
tl.validate_crash_pack(log_out, parsed_recs[-1])
end_obs = parsed_recs[-1]["observed"]
assert end_obs["t"] == "counts"
assert int(end_obs["n"]) == len(parsed_recs) - 2, "V-22 count mismatch"
assert int(end_obs["pass"]) == pass_count
assert int(end_obs["fail"]) == fail_count
assert int(end_obs["not_run"]) == not_run_count

print(
    f"bd-004-check-deps.sh: {overall_verdict} "
    f"(steps={total_steps}, pass={pass_count}, fail={fail_count}, not_run={not_run_count}, not_active={inactive_count}, "
    f"cargo_deny={'present' if has_cargo_deny else 'missing-fail'}, "
    f"log={log_out}, log_digest={log_digest}, trace_digest={trace_digest})"
)

if fail_count or blocking_not_run:
    sys.exit(1)
sys.exit(0)
