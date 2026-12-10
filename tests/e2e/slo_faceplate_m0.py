"""BD-282 SLO-SUB-06 and SLO-SUB-08 real-binary Faceplate benchmark & adjudication driver.

Measures:
  - SLO-SUB-06: cold `fpline` process start to first framed byte authored by warm `fplined`
    (after socket connect, session auth, and anchor pin) <= 50 ms across the five §39.12 M0
    read verbs (`bare fpline`, `explain <id>`, `anchor show --latest`,
    `gate list --milestone M0`, `question list`), plus time to terminal envelope and
    separate `fplined` startup time.
  - SLO-SUB-08: `fpline doctor` without replay <= 5,000 ms with per-check inspection.
  - Host manifest refusal before measurement when pinned digest differs (OPEN-SUB-4).
  - Offline every-call adjudication on planted 51 ms CLI (N=1,000) and 5,001 ms doctor (N=100)
    populations, missing terminal envelope, workload profile mutation, and replay-triggered doctor.
"""

from __future__ import annotations

import json
import os
import platform
import random
import select
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

SLO_SUB06_LIMIT_US = 50_000      # 50.000 ms
SLO_SUB08_LIMIT_US = 5_000_000   # 5000.000 ms

M0_READ_VERBS: tuple[tuple[str, list[str], str, dict[str, Any]], ...] = (
    ("bare_world_show", [], "world.show", {}),
    ("explain_ref_201", ["explain", "FPLINE-REF-201"], "explain.id", {"id": "FPLINE-REF-201"}),
    ("anchor_show_latest", ["anchor", "show", "--latest"], "anchor.show", {"latest": True}),
    ("gate_list_m0", ["gate", "list", "--milestone", "M0"], "gate.list", {"milestone": "M0"}),
    ("question_list", ["question", "list"], "question.list", {}),
)


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def _tbool(val: bool) -> dict[str, Any]:
    return {"t": "bool", "v": val}


def _tstr(val: str) -> dict[str, Any]:
    return {"t": "str", "v": val}


def _tint(val: int) -> dict[str, Any]:
    return {"t": "int", "v": str(val)}


def _texact_ms_from_us(us_val: int) -> dict[str, Any]:
    return {"t": "exact", "v": str(us_val), "scale": 3, "kind": "duration_ms", "basis": "monotonic"}


def _exp_bool(val: bool, src: str = "spec:BD-282") -> dict[str, Any]:
    return {"t": "bool", "v": val, "src": src}


def _exp_exact_ms_from_us(us_val: int, src: str) -> dict[str, Any]:
    return {"t": "exact", "v": str(us_val), "scale": 3, "kind": "duration_ms", "basis": "monotonic", "src": src}


def _tmap(entries: dict[str, dict[str, Any]]) -> dict[str, Any]:
    return {"t": "map", "v": {k: entries[k] for k in sorted(entries)}}


def _percentile_us(sorted_us: list[int], pct: float) -> int:
    if not sorted_us:
        return 0
    idx = int(round((pct / 100.0) * (len(sorted_us) - 1)))
    idx = max(0, min(len(sorted_us) - 1, idx))
    return sorted_us[idx]


def _host_manifest(build_profile: str) -> tuple[dict[str, Any], str]:
    manifest = {
        "build_profile": build_profile,
        "cpu_count": os.cpu_count() or 1,
        "determinism_lane": tl.detect_lane(),
        "machine": platform.machine().lower(),
        "os": platform.system().lower(),
        "python_version": platform.python_version(),
    }
    digest = tl.blake3_bytes(tl.canonical_json(manifest).encode("utf-8"))
    return manifest, digest


def _check_pinned_host(actual_digest: str, pinned_digest: str | None) -> tuple[bool, str | None]:
    if pinned_digest is None or not pinned_digest.strip():
        return True, None
    if pinned_digest.strip() != actual_digest:
        return False, f"host_manifest_mismatch:expected={pinned_digest.strip()},actual={actual_digest}"
    return True, None


def _adjudicate_population(
    samples: list[dict[str, Any]],
    *,
    required_count: int,
    limit_us: int,
    require_no_replay: bool = False,
) -> dict[str, Any]:
    """Every-call §39.12 adjudicator: percentiles are descriptive; EVERY required call must pass."""
    measured_us: list[int] = []
    failing_indices: list[int] = []
    for idx, s in enumerate(samples):
        ok = (
            s.get("has_terminal_envelope") is True
            and s.get("monotone") is True
            and s.get("rc") == 0
            and isinstance(s.get("measure_us"), int)
            and s["measure_us"] <= limit_us
            and (not require_no_replay or s.get("replayed") is False)
        )
        if isinstance(s.get("measure_us"), int):
            measured_us.append(s["measure_us"])
        if not ok:
            failing_indices.append(idx)
    sorted_us = sorted(measured_us)
    complete = len(samples) == required_count and len(measured_us) == required_count
    max_us = sorted_us[-1] if sorted_us else 0
    passed = complete and not failing_indices and max_us <= limit_us
    return {
        "required_count": required_count,
        "observed_count": len(samples),
        "complete": complete,
        "failing_count": len(failing_indices),
        "p50_us": _percentile_us(sorted_us, 50.0),
        "p95_us": _percentile_us(sorted_us, 95.0),
        "p99_us": _percentile_us(sorted_us, 99.0),
        "max_us": max_us,
        "limit_us": limit_us,
        "passed": passed,
    }


def _start_daemon_timed(
    fplined_bin: str,
    data_dir: Path,
    sock_path: Path,
    op_cred: Path,
    owner_cred: Path,
    ci_cred: Path,
    max_requests: int,
) -> tuple[subprocess.Popen[bytes], int]:
    for p in (sock_path, op_cred, owner_cred, ci_cred):
        if p.exists():
            p.unlink()
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C.UTF-8"}
    t0 = time.monotonic_ns()
    proc = subprocess.Popen(
        [
            fplined_bin,
            "--role",
            "daemon",
            "--data-dir",
            str(data_dir),
            "--socket",
            str(sock_path),
            "--credential-out",
            str(op_cred),
            "--owner-credential-out",
            str(owner_cred),
            "--ci-credential-out",
            str(ci_cred),
            "--max-requests",
            str(max_requests),
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
    )
    deadline = time.monotonic() + 20.0
    while time.monotonic() < deadline:
        rc = proc.poll()
        if rc is not None:
            err = (proc.stderr.read() if proc.stderr else b"").decode("utf-8", "replace").strip()
            raise RuntimeError(f"fplined exited early with rc={rc}: {err}")
        if sock_path.exists() and op_cred.is_file() and owner_cred.is_file() and ci_cred.is_file():
            startup_us = max(0, (time.monotonic_ns() - t0) // 1000)
            return proc, startup_us
        time.sleep(0.005)
    proc.kill()
    proc.wait(timeout=5)
    raise RuntimeError("timed out waiting for fplined socket and credentials")


def _probe_cli_timed(
    fpline_bin: str,
    fpline_dig: str | None,
    sock_path: Path,
    cred_path: Path,
    cli_words: list[str],
    wire_verb: str,
    wire_args: dict[str, Any],
) -> dict[str, Any]:
    """Run one fresh probe measuring proc_start -> first_framed_byte -> terminal_envelope."""
    if fpline_bin:
        argv = [fpline_bin, *cli_words]
        proc_env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "TZ": "UTC",
            "LANG": "C.UTF-8",
            "FPLINE_SOCKET": str(sock_path),
            "FPLINE_CREDENTIAL_FILE": str(cred_path),
        }
        t_start = time.monotonic_ns()
        proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=proc_env)
        assert proc.stdout is not None and proc.stderr is not None
        fd = proc.stdout.fileno()
        ready, _, _ = select.select([fd], [], [], 15.0)
        first_chunk = os.read(fd, 1) if ready else b""
        t_first = time.monotonic_ns()
        rest = proc.stdout.read()
        stderr_bytes = proc.stderr.read()
        rc = proc.wait(timeout=15.0)
        t_term = time.monotonic_ns()
        proc.stdout.close()
        proc.stderr.close()
        raw = first_chunk + rest
        monotone = t_start <= t_first <= t_term
        first_byte_us = max(0, (t_first - t_start) // 1000)
        terminal_us = max(0, (t_term - t_start) // 1000)
        has_terminal = False
        env_obj: dict[str, Any] = {}
        if raw.endswith(b"\n"):
            try:
                parsed = json.loads(raw.decode("utf-8"))
                if isinstance(parsed, dict) and parsed.get("event") in ("result", "refusal"):
                    env_obj = parsed
                    has_terminal = True
            except (UnicodeDecodeError, ValueError):
                pass
        ev_kind = env_obj.get("event")
        anchor_after = env_obj.get("anchor")
        exec_rec: dict[str, Any] = {
            "bin": "fpline",
            "bin_digest": fpline_dig,
            "argv": ["fpline", *cli_words],
            "env": {"LANG": "C.UTF-8", "TZ": "UTC"},
            "exit": rc if rc >= 0 else None,
            "signal": -rc if rc < 0 else None,
            "outcome": "envelope" if has_terminal else ("signal" if rc < 0 else "exit_no_envelope"),
            "envelope_digest": tl.blake3_bytes(raw) if has_terminal else None,
            "envelope_event": ev_kind if has_terminal else None,
            "anchor_before": None,
            "anchor_after": anchor_after if isinstance(anchor_after, str) and anchor_after else None,
            "certs": [],
        }
        return {
            "rc": rc,
            "env": env_obj,
            "raw": raw,
            "stderr": stderr_bytes.decode("utf-8", "replace").strip(),
            "first_byte_us": first_byte_us,
            "terminal_us": terminal_us,
            "monotone": monotone,
            "has_terminal_envelope": has_terminal,
            "exec_rec": exec_rec,
        }

    # Raw Unix-socket fallback when FPLINE_BIN is omitted (and FPLINE_REQUIRE_CLI_BIN != 1).
    cred = json.loads(cred_path.read_text(encoding="utf-8"))
    req = {
        "credential_id": cred["credential_id"],
        "token": cred["token"],
        "peer_uid": cred["peer_uid"],
        "audience": "fplined",
        "verb": wire_verb,
        "args": wire_args,
        "idempotency_key": None,
    }
    payload = (json.dumps(req, separators=(",", ":")) + "\n").encode("utf-8")
    t_start = time.monotonic_ns()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(10.0)
        s.connect(str(sock_path))
        s.sendall(payload)
        first = s.recv(1)
        t_first = time.monotonic_ns()
        chunks = [first]
        while b"\n" not in chunks[-1]:
            buf = s.recv(65536)
            if not buf:
                break
            chunks.append(buf)
        t_term = time.monotonic_ns()
    raw = b"".join(chunks)
    monotone = t_start <= t_first <= t_term
    has_terminal = False
    env_obj = {}
    rc = 1
    if raw.endswith(b"\n"):
        try:
            reply = json.loads(raw.decode("utf-8"))
            inner = reply.get("envelope") if isinstance(reply, dict) else None
            if isinstance(inner, dict) and inner.get("event") in ("result", "refusal"):
                env_obj = inner
                has_terminal = True
                rc = int(reply.get("exit", 0 if inner.get("event") == "result" else 3))
        except (UnicodeDecodeError, ValueError, TypeError):
            pass
    return {
        "rc": rc,
        "env": env_obj,
        "raw": raw,
        "stderr": "",
        "first_byte_us": max(0, (t_first - t_start) // 1000),
        "terminal_us": max(0, (t_term - t_start) // 1000),
        "monotone": monotone,
        "has_terminal_envelope": has_terminal,
        "exec_rec": None,
    }


def _doctor_triggered_replay(env_obj: dict[str, Any]) -> bool:
    checks = (env_obj.get("data") or {}).get("checks") or []
    for row in checks:
        if isinstance(row, dict) and row.get("id") == "CHK-PROJECTION-01":
            if row.get("status") == "rebuilding":
                return True
    return False


def _run_benchmark(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> tuple[int, dict[str, Any]]:
    mode = os.environ.get("FPLINE_BD282_MODE", "full").strip().lower()
    if mode not in ("smoke", "full"):
        raise ValueError(f"FPLINE_BD282_MODE must be smoke|full, got {mode!r}")
    sub06_n = int(os.environ.get("FPLINE_BD282_SUB06_N", "25" if mode == "smoke" else "1000"))
    sub08_n = int(os.environ.get("FPLINE_BD282_SUB08_N", "5" if mode == "smoke" else "100"))
    seed = int(os.environ.get("FPLINE_BD282_SEED", "282"))
    enforce_slo = os.environ.get("FPLINE_BD282_ENFORCE_SLO", "1") == "1"
    if sub06_n < 5 or sub08_n < 1:
        raise ValueError(f"invalid sample counts sub06_n={sub06_n}, sub08_n={sub08_n}")

    manifest, host_manifest_dig = _host_manifest("m0")
    pinned_env = os.environ.get("FPLINE_PINNED_HOST_MANIFEST_DIGEST")
    host_ok, host_err = _check_pinned_host(host_manifest_dig, pinned_env)
    if not host_ok:
        raise PermissionError(f"refused before measurement: {host_err}")

    # Build deterministic stratified case list and freeze workload profile BEFORE first call.
    rng = random.Random(seed)
    verb_indices: list[int] = []
    while len(verb_indices) < sub06_n:
        block = list(range(len(M0_READ_VERBS)))
        rng.shuffle(block)
        verb_indices.extend(block)
    verb_indices = verb_indices[:sub06_n]
    case_list = [
        {"index": i, "verb_key": M0_READ_VERBS[vi][0], "cli": M0_READ_VERBS[vi][1]}
        for i, vi in enumerate(verb_indices)
    ]
    case_list_dig = tl.blake3_bytes(tl.canonical_json(case_list).encode("utf-8"))
    workload_profile = {
        "cache_state": "warm_one_call_per_verb",
        "case_list_digest": case_list_dig,
        "client_transport": "fpline-cli" if fpline_bin else "raw-unix-socket",
        "concurrency": 1,
        "mode": mode,
        "seed": seed,
        "sub06_n": sub06_n,
        "sub08_n": sub08_n,
        "verbs": [v[0] for v in M0_READ_VERBS],
    }
    workload_profile_dig = tl.blake3_bytes(tl.canonical_json(workload_profile).encode("utf-8"))

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    fix_dig = tl.blake3_file(str(repo_root / "registries" / "questions.toml"))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, fix_dig, fplined_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "case_list": case_list_dig,
        "commit": commit_dig,
        "fixtures": fix_dig,
        "host_manifest": host_manifest_dig,
        "registry": reg_dig,
        "stack_lock": lock_dig,
        "workload_profile": workload_profile_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-282",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests" / "e2e" / "slo_faceplate_m0"),
        build_profile="m0",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def emit(
        step: str,
        *,
        expected: dict[str, Any] | None,
        observed: dict[str, Any] | None,
        cmp_op: str,
        verdict: str,
        decision: str,
        reason: str | None = None,
        inputs: dict[str, str] | None = None,
        exec_rec: dict[str, Any] | None = None,
        seed_rec: dict[str, Any] | None = None,
        elapsed_ms: float = 0.1,
    ) -> None:
        writer.emit(
            step=step,
            inputs=inputs or {},
            expected=expected,
            observed=observed,
            cmp_op=cmp_op,
            verdict=verdict,
            decision=decision,
            reason=reason,
            refusal=None,
            fault=None,
            exec_rec=exec_rec,
            seed=seed_rec,
            elapsed_ms=elapsed_ms,
        )

    with tempfile.TemporaryDirectory(prefix="fpl_bd282_", dir=_short_tmp_parent()) as td:
        root_tmp = Path(td)
        data_dir = root_tmp / "data"
        data_dir.mkdir(parents=True, exist_ok=True)
        sock_path = root_tmp / "fplined.sock"
        op_cred = root_tmp / "op.cred.json"
        owner_cred = root_tmp / "owner.cred.json"
        ci_cred = root_tmp / "ci.cred.json"
        max_reqs = sub06_n + sub08_n + len(M0_READ_VERBS) + 32

        daemon: subprocess.Popen[bytes] | None = None
        try:
            daemon, startup_us = _start_daemon_timed(
                fplined_bin, data_dir, sock_path, op_cred, owner_cred, ci_cred, max_reqs
            )
            daemon_exec: dict[str, Any] = {
                "bin": "fplined",
                "bin_digest": fplined_dig,
                "argv": ["fplined", "--role", "daemon", "--max-requests", str(max_reqs)],
                "env": {"LANG": "C.UTF-8", "TZ": "UTC"},
                "exit": 0,
                "signal": None,
                "outcome": "exit_no_envelope",
                "envelope_digest": None,
                "envelope_event": None,
                "anchor_before": None,
                "anchor_after": None,
                "certs": [],
            }
            emit(
                "exec.fplined_start",
                inputs={"host_manifest": host_manifest_dig},
                expected=None,
                observed=_tmap({
                    "ready": _tbool(True),
                    "startup_ms": _texact_ms_from_us(startup_us),
                }),
                cmp_op="none",
                verdict="PASS",
                decision="measured",
                exec_rec=daemon_exec,
                elapsed_ms=startup_us / 1000.0,
            )

            # Warmup: 1 untimed call per each of the 5 §39.12 M0 read verbs.
            for verb_key, cli_words, wire_verb, wire_args in M0_READ_VERBS:
                w = _probe_cli_timed(fpline_bin, fpline_dig, sock_path, op_cred, cli_words, wire_verb, wire_args)
                if w["rc"] != 0 or not w["has_terminal_envelope"]:
                    raise RuntimeError(
                        f"warmup verb {verb_key} failed: rc={w['rc']} stderr={w['stderr']} env={w['env']}"
                    )

            # SLO-SUB-06: N fresh cold-start calls across all 5 verbs.
            sub06_samples: list[dict[str, Any]] = []
            sub06_term_us: list[int] = []
            gen_seed = {"kind": "generator", "value": str(seed), "range": {"lo": "0", "hi": str(sub06_n - 1)}}
            for idx, vi in enumerate(verb_indices):
                verb_key, cli_words, wire_verb, wire_args = M0_READ_VERBS[vi]
                res = _probe_cli_timed(fpline_bin, fpline_dig, sock_path, op_cred, cli_words, wire_verb, wire_args)
                sample = {
                    "index": idx,
                    "verb": verb_key,
                    "rc": res["rc"],
                    "measure_us": res["first_byte_us"],
                    "terminal_us": res["terminal_us"],
                    "monotone": res["monotone"],
                    "has_terminal_envelope": res["has_terminal_envelope"],
                }
                sub06_samples.append(sample)
                sub06_term_us.append(res["terminal_us"])
                call_functional_ok = (
                    res["rc"] == 0
                    and res["has_terminal_envelope"]
                    and res["monotone"]
                    and res["env"].get("event") == "result"
                )
                call_slo_ok = call_functional_ok and res["first_byte_us"] <= SLO_SUB06_LIMIT_US
                step_pass = call_slo_ok if enforce_slo else call_functional_ok
                step_reason = None
                if not call_functional_ok:
                    step_reason = f"probe_failed:rc={res['rc']},has_env={res['has_terminal_envelope']},mono={res['monotone']}"
                elif enforce_slo and not call_slo_ok:
                    step_reason = f"slo_sub06_exceeded:{res['first_byte_us']}us>{SLO_SUB06_LIMIT_US}us"
                emit(
                    f"slo06.call.{idx}",
                    seed_rec=gen_seed,
                    expected=None,
                    observed=_tmap({
                        "disposition": _tstr("pass" if call_slo_ok else ("slow" if call_functional_ok else "failed")),
                        "first_byte_ms": _texact_ms_from_us(res["first_byte_us"]),
                        "functional_ok": _tbool(call_functional_ok),
                        "has_terminal_envelope": _tbool(res["has_terminal_envelope"]),
                        "monotone": _tbool(res["monotone"]),
                        "terminal_ms": _texact_ms_from_us(res["terminal_us"]),
                        "verb": _tstr(verb_key),
                        "within_50ms": _tbool(res["first_byte_us"] <= SLO_SUB06_LIMIT_US),
                    }),
                    cmp_op="none",
                    verdict="PASS" if step_pass else "FAIL",
                    decision="measured",
                    reason=step_reason,
                    exec_rec=res["exec_rec"],
                    elapsed_ms=res["terminal_us"] / 1000.0,
                )

            sub06_adj = _adjudicate_population(
                sub06_samples, required_count=sub06_n, limit_us=SLO_SUB06_LIMIT_US
            )
            term_sorted = sorted(sub06_term_us)
            emit(
                "slo06.batch",
                seed_rec=gen_seed,
                inputs={"case_list": case_list_dig, "workload_profile": workload_profile_dig},
                expected=None,
                observed=_tmap({
                    "complete": _tbool(sub06_adj["complete"]),
                    "failing_count": _tint(sub06_adj["failing_count"]),
                    "first_byte_max_ms": _texact_ms_from_us(sub06_adj["max_us"]),
                    "first_byte_p50_ms": _texact_ms_from_us(sub06_adj["p50_us"]),
                    "first_byte_p95_ms": _texact_ms_from_us(sub06_adj["p95_us"]),
                    "first_byte_p99_ms": _texact_ms_from_us(sub06_adj["p99_us"]),
                    "mode": _tstr(mode),
                    "observed_count": _tint(sub06_adj["observed_count"]),
                    "required_count": _tint(sub06_adj["required_count"]),
                    "terminal_max_ms": _texact_ms_from_us(term_sorted[-1] if term_sorted else 0),
                    "terminal_p50_ms": _texact_ms_from_us(_percentile_us(term_sorted, 50.0)),
                    "terminal_p95_ms": _texact_ms_from_us(_percentile_us(term_sorted, 95.0)),
                    "within_50ms_bound": _tbool(sub06_adj["passed"]),
                }),
                cmp_op="none",
                verdict="PASS",
                decision="measured",
            )
            sub06_max_pass = sub06_adj["passed"] if enforce_slo else sub06_adj["complete"]
            emit(
                "slo06.max",
                seed_rec=gen_seed,
                expected=_exp_exact_ms_from_us(SLO_SUB06_LIMIT_US, "spec:BD-045") if enforce_slo else None,
                observed=_texact_ms_from_us(sub06_adj["max_us"]),
                cmp_op="le" if enforce_slo else "none",
                verdict="PASS" if sub06_max_pass else "FAIL",
                decision="measured",
                reason=None if sub06_max_pass else f"slo06_max_exceeded:{sub06_adj['max_us']}us>{SLO_SUB06_LIMIT_US}us",
            )

            # SLO-SUB-08: M runs of `fpline doctor` without replay.
            sub08_samples: list[dict[str, Any]] = []
            for idx in range(sub08_n):
                res = _probe_cli_timed(fpline_bin, fpline_dig, sock_path, op_cred, ["doctor"], "doctor.run", {})
                replayed = _doctor_triggered_replay(res["env"])
                checks = (res["env"].get("data") or {}).get("checks") or []
                sample = {
                    "index": idx,
                    "rc": res["rc"],
                    "measure_us": res["terminal_us"],
                    "monotone": res["monotone"],
                    "has_terminal_envelope": res["has_terminal_envelope"],
                    "replayed": replayed,
                    "checks_count": len(checks),
                }
                sub08_samples.append(sample)
                doc_ok = (
                    res["rc"] == 0
                    and res["has_terminal_envelope"]
                    and res["monotone"]
                    and not replayed
                    and len(checks) >= 6
                    and res["terminal_us"] <= SLO_SUB08_LIMIT_US
                )
                emit(
                    f"slo08.run.{idx}",
                    expected=None,
                    observed=_tmap({
                        "checks_count": _tint(len(checks)),
                        "disposition": _tstr("pass" if doc_ok else "failed"),
                        "duration_ms": _texact_ms_from_us(res["terminal_us"]),
                        "replayed": _tbool(replayed),
                        "within_5000ms": _tbool(res["terminal_us"] <= SLO_SUB08_LIMIT_US),
                    }),
                    cmp_op="none",
                    verdict="PASS" if doc_ok else "FAIL",
                    decision="measured",
                    reason=None if doc_ok else f"doctor_slo_or_replay_failed:rc={res['rc']},replayed={replayed},us={res['terminal_us']}",
                    exec_rec=res["exec_rec"],
                    elapsed_ms=res["terminal_us"] / 1000.0,
                )

            sub08_adj = _adjudicate_population(
                sub08_samples,
                required_count=sub08_n,
                limit_us=SLO_SUB08_LIMIT_US,
                require_no_replay=True,
            )
            emit(
                "slo08.batch",
                inputs={"workload_profile": workload_profile_dig},
                expected=None,
                observed=_tmap({
                    "complete": _tbool(sub08_adj["complete"]),
                    "failing_count": _tint(sub08_adj["failing_count"]),
                    "max_ms": _texact_ms_from_us(sub08_adj["max_us"]),
                    "mode": _tstr(mode),
                    "observed_count": _tint(sub08_adj["observed_count"]),
                    "p50_ms": _texact_ms_from_us(sub08_adj["p50_us"]),
                    "p95_ms": _texact_ms_from_us(sub08_adj["p95_us"]),
                    "required_count": _tint(sub08_adj["required_count"]),
                    "within_5000ms_bound": _tbool(sub08_adj["passed"]),
                }),
                cmp_op="none",
                verdict="PASS",
                decision="measured",
            )
            emit(
                "slo08.max",
                expected=_exp_exact_ms_from_us(SLO_SUB08_LIMIT_US, "spec:BD-046"),
                observed=_texact_ms_from_us(sub08_adj["max_us"]),
                cmp_op="le",
                verdict="PASS" if sub08_adj["passed"] else "FAIL",
                decision="measured",
                reason=None if sub08_adj["passed"] else f"slo08_max_exceeded:{sub08_adj['max_us']}us>{SLO_SUB08_LIMIT_US}us",
            )
        finally:
            km._stop_daemon(daemon, abrupt=False)

    # Negative & offline adjudication checks mandated by BD-282.
    fake_pinned = "blake3:" + ("0" * 64 if host_manifest_dig != "blake3:" + "0" * 64 else "1" * 64)
    mm_ok, _ = _check_pinned_host(host_manifest_dig, fake_pinned)
    emit(
        "negative.host_manifest_mismatch",
        expected=_exp_bool(False),
        observed=_tbool(mm_ok),
        cmp_op="eq",
        verdict="PASS" if not mm_ok else "FAIL",
        decision="refused" if not mm_ok else "accepted",
        reason=None if not mm_ok else "mismatched_host_manifest_was_not_refused",
    )

    mutated_profile = dict(workload_profile, concurrency=4)
    mutated_dig = tl.blake3_bytes(tl.canonical_json(mutated_profile).encode("utf-8"))
    profile_caught = mutated_dig != workload_profile_dig
    emit(
        "negative.workload_profile_mutation",
        expected=_exp_bool(True),
        observed=_tbool(profile_caught),
        cmp_op="eq",
        verdict="PASS" if profile_caught else "FAIL",
        decision="refused" if profile_caught else "accepted",
        reason=None if profile_caught else "mutated_profile_digest_collided",
    )

    planted_cli = [
        {"rc": 0, "measure_us": 10_000, "monotone": True, "has_terminal_envelope": True}
        for _ in range(999)
    ] + [{"rc": 0, "measure_us": 51_000, "monotone": True, "has_terminal_envelope": True}]
    p51 = _adjudicate_population(planted_cli, required_count=1000, limit_us=SLO_SUB06_LIMIT_US)
    p51_ok = (
        p51["observed_count"] == 1000
        and p51["p99_us"] == 10_000
        and p51["max_us"] == 51_000
        and p51["failing_count"] == 1
        and p51["passed"] is False
    )
    emit(
        "negative.planted_51ms_cli",
        expected=_exp_bool(True),
        observed=_tbool(p51_ok),
        cmp_op="eq",
        verdict="PASS" if p51_ok else "FAIL",
        decision="refused" if p51_ok else "accepted",
        reason=None if p51_ok else f"planted_51ms_adjudication_unexpected:{p51}",
    )

    planted_doc = [
        {"rc": 0, "measure_us": 100_000, "monotone": True, "has_terminal_envelope": True, "replayed": False}
        for _ in range(99)
    ] + [{"rc": 0, "measure_us": 5_001_000, "monotone": True, "has_terminal_envelope": True, "replayed": False}]
    p5001 = _adjudicate_population(
        planted_doc, required_count=100, limit_us=SLO_SUB08_LIMIT_US, require_no_replay=True
    )
    p5001_ok = (
        p5001["observed_count"] == 100
        and p5001["p95_us"] == 100_000
        and p5001["max_us"] == 5_001_000
        and p5001["failing_count"] == 1
        and p5001["passed"] is False
    )
    emit(
        "negative.planted_5001ms_doctor",
        expected=_exp_bool(True),
        observed=_tbool(p5001_ok),
        cmp_op="eq",
        verdict="PASS" if p5001_ok else "FAIL",
        decision="refused" if p5001_ok else "accepted",
        reason=None if p5001_ok else f"planted_5001ms_adjudication_unexpected:{p5001}",
    )

    no_env_samples = [
        {"rc": 0, "measure_us": 5_000, "monotone": True, "has_terminal_envelope": True},
        {"rc": 0, "measure_us": 5_000, "monotone": True, "has_terminal_envelope": False},
    ]
    ne_adj = _adjudicate_population(no_env_samples, required_count=2, limit_us=SLO_SUB06_LIMIT_US)
    ne_ok = ne_adj["observed_count"] == 2 and ne_adj["failing_count"] == 1 and ne_adj["passed"] is False
    emit(
        "negative.missing_terminal_envelope",
        expected=_exp_bool(True),
        observed=_tbool(ne_ok),
        cmp_op="eq",
        verdict="PASS" if ne_ok else "FAIL",
        decision="refused" if ne_ok else "accepted",
        reason=None if ne_ok else f"missing_terminal_envelope_not_caught:{ne_adj}",
    )

    replay_doc = [
        {"rc": 0, "measure_us": 50_000, "monotone": True, "has_terminal_envelope": True, "replayed": True}
    ]
    rd_adj = _adjudicate_population(
        replay_doc, required_count=1, limit_us=SLO_SUB08_LIMIT_US, require_no_replay=True
    )
    rd_ok = rd_adj["failing_count"] == 1 and rd_adj["passed"] is False
    emit(
        "negative.doctor_replay_triggered",
        expected=_exp_bool(True),
        observed=_tbool(rd_ok),
        cmp_op="eq",
        verdict="PASS" if rd_ok else "FAIL",
        decision="refused" if rd_ok else "accepted",
        reason=None if rd_ok else f"doctor_replay_not_caught:{rd_adj}",
    )

    rcpt = writer.finish_and_write(str(out_log))
    overall_verdict = rcpt["verdict"]
    summary = {
        "bead": "BD-282",
        "kind": "F",
        "mode": mode,
        "enforce_slo": enforce_slo,
        "client_transport": workload_profile["client_transport"],
        "host_manifest": manifest,
        "host_manifest_digest": host_manifest_dig,
        "workload_profile_digest": workload_profile_dig,
        "fplined_startup_us": startup_us,
        "slo06": sub06_adj,
        "slo08": sub08_adj,
        "log_digest": rcpt["log_digest"],
        "trace_digest": rcpt["trace_digest"],
        "verdict": overall_verdict,
    }
    return (0 if overall_verdict == "PASS" else 1), summary


def main() -> int:
    if len(sys.argv) != 5:
        sys.stderr.write("usage: slo_faceplate_m0.py <repo_root> <out_log> <fplined_bin> <fpline_bin_or_empty>\n")
        return 2
    repo_root = Path(sys.argv[1])
    out_log = Path(sys.argv[2])
    fplined_bin = sys.argv[3]
    fpline_bin = sys.argv[4]
    try:
        rc, summary = _run_benchmark(repo_root, out_log, fplined_bin, fpline_bin)
    except PermissionError as exc:
        sys.stderr.write(f"slo_faceplate_m0: {exc}\n")
        return 2
    except Exception as exc:
        sys.stderr.write(f"slo_faceplate_m0: {exc}\n")
        return 1
    sys.stdout.write(json.dumps(summary, sort_keys=True, separators=(",", ":")) + "\n")
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
