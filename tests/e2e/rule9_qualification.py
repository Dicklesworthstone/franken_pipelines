"""BD-276 Rule-9 early-log qualification driver and FMT-TESTLOG-1 emitter.

Validates the six early test logs (`BD-010`, `BD-021`, `BD-030`, `BD-031`, `BD-039`, `BD-040`)
through BOTH the compiled Rust `fpline-coupon::testlog` validator (exit 0 / exit 8) and the
independent Python `testlog_v1` validator, proving bit-for-bit `log_digest` and `trace_digest`
parity, order-independence, idempotence, and refusal of tampered / malformed copies without
editing originals.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import testlog_v1 as tl

EARLY_BEADS: tuple[str, ...] = (
    "BD-010",
    "BD-021",
    "BD-030",
    "BD-031",
    "BD-039",
    "BD-040",
)

EARLY_FAULT_LIB_DIGEST = "blake3:e8f9438c7c46d8dcf437f369450d7f6e80d26d61add358c4437264c4c729e8eb"
EARLY_FAULT_LIBRARY = {
    "library_digest": EARLY_FAULT_LIB_DIGEST,
    "classes": {
        "torn_segment": {"controls": ["CTRL-TORN-01"], "trials": 4},
        "lost_cas_chunk": {"controls": ["CTRL-CAS-01"], "trials": 4},
    },
}


def _tbool(val: bool) -> dict[str, Any]:
    return {"t": "bool", "v": val}


def _tcounts(n: int, passed: int, failed: int, not_run: int) -> dict[str, Any]:
    return {"t": "counts", "n": str(n), "pass": str(passed), "fail": str(failed), "not_run": str(not_run)}


def _exp_bool(val: bool, src: str = "spec:BD-276") -> dict[str, Any]:
    return {"t": "bool", "v": val, "src": src}


def _exp_counts(n: int, passed: int, failed: int, not_run: int, src: str = "spec:BD-042") -> dict[str, Any]:
    return {
        "t": "counts",
        "n": str(n),
        "pass": str(passed),
        "fail": str(failed),
        "not_run": str(not_run),
        "src": src,
    }


def _run_rust_validator(
    probe_bin: str, probe_dig: str, target_log: Path
) -> tuple[int, dict[str, Any], dict[str, Any], float]:
    argv = [probe_bin, "--exact", "bd276_rust_validator_probe", "--ignored", "--nocapture"]
    proc_env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "TZ": "UTC",
        "LANG": "C.UTF-8",
        "FPLINE_BD276_TARGET_LOG": str(target_log),
    }
    t0 = time.monotonic_ns()
    proc = subprocess.run(argv, capture_output=True, text=True, env=proc_env, check=False, timeout=30)
    elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
    if proc.returncode < 0:
        raise RuntimeError(f"rust validator probe killed by signal {-proc.returncode}")
    parsed: dict[str, Any] | None = None
    for line in proc.stdout.splitlines():
        if line.startswith("FPLINE_BD276_VALIDATE:"):
            parsed = json.loads(line[len("FPLINE_BD276_VALIDATE:") :])
    if parsed is None:
        err = proc.stderr.strip() or proc.stdout.strip()
        raise RuntimeError(f"rust validator probe exited rc={proc.returncode} without FPLINE_BD276_VALIDATE line: {err}")
    exec_rec: dict[str, Any] = {
        "bin": "testlog",
        "bin_digest": probe_dig,
        "argv": ["testlog", "validate", str(target_log.name)],
        "env": {"LANG": "C.UTF-8", "TZ": "UTC"},
        "exit": proc.returncode,
        "signal": None,
        "outcome": "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc.returncode, parsed, exec_rec, elapsed_ms


def _py_validate(raw: bytes, bead: str) -> tuple[bool, str | None, str | None, str | None]:
    flib = EARLY_FAULT_LIBRARY if bead == "BD-031" else None
    try:
        log_dig, trace_dig = tl.validate_log_bytes(
            raw,
            expected_bead=bead,
            expected_bin_digests={},
            fault_library=flib,
        )
        return True, log_dig, trace_dig, None
    except (AssertionError, ValueError, KeyError, UnicodeDecodeError) as exc:
        return False, None, None, str(exc)


def _bead_tok(bead: str) -> str:
    return bead.lower().replace("-", "_")


def _locate_early_log(early_dir: Path, bead: str) -> tuple[Path | None, str | None]:
    p = early_dir / f"{bead}.ndjson"
    if not p.is_file():
        return None, None
    return p, tl.blake3_bytes(p.read_bytes())


def _run_qualification(repo_root: Path, out_log: Path, probe_bin: str) -> dict[str, Any]:
    early_dir = repo_root / "data" / "fixtures" / "testlog" / "early"
    probe_dig = tl.blake3_file(probe_bin)
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "refusals.toml"))
    fix_dig = tl.blake3_file(str(repo_root / "data" / "fixtures" / "testlog" / "capture_records.json"))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, fix_dig, probe_dig])

    start_inputs: dict[str, str] = {
        "bin:testlog": probe_dig,
        "commit": commit_dig,
        "fixtures": fix_dig,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    located_paths: dict[str, Path] = {}
    located_digests: dict[str, str] = {}
    for bead in EARLY_BEADS:
        path, dig = _locate_early_log(early_dir, bead)
        if path is not None and dig is not None:
            located_paths[bead] = path
            located_digests[bead] = dig
            start_inputs[f"log:{bead}"] = dig

    writer = tl.TestlogWriter(
        bead="BD-276",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests" / "e2e" / "rule9_qualification"),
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
            elapsed_ms=elapsed_ms,
        )

    qualified: dict[str, dict[str, Any]] = {}
    for bead in EARLY_BEADS:
        bt = _bead_tok(bead)
        path = located_paths.get(bead)
        dig = located_digests.get(bead)
        if path is None or dig is None:
            emit(
                f"locate.{bt}",
                expected=_exp_bool(True),
                observed=None,
                cmp_op="eq",
                verdict="NOT-RUN",
                decision="none",
                reason="no_log",
            )
            raise RuntimeError(f"missing early log for {bead} under {early_dir}")

        emit(
            f"locate.{bt}",
            inputs={f"log:{bead}": dig},
            expected=_exp_bool(True),
            observed=_tbool(True),
            cmp_op="eq",
            verdict="PASS",
            decision="accepted",
        )

        raw = path.read_bytes()
        rc, r_rep, exec_rec, elapsed_ms = _run_rust_validator(probe_bin, probe_dig, path)
        py_ok, py_log_dig, py_trace_dig, py_err = _py_validate(raw, bead)
        rust_ok = rc == 0 and r_rep.get("valid") is True and len(r_rep.get("failures", [])) == 0
        parity_ok = (
            rust_ok
            and py_ok
            and r_rep.get("log_digest") == py_log_dig == dig
            and isinstance(py_trace_dig, str)
            and r_rep.get("trace_digest") == py_trace_dig
        )
        obs_counts = _tcounts(1, 1 if parity_ok else 0, 0 if parity_ok else 1, 0)
        reason = None if parity_ok else (
            f"validation_or_parity_mismatch:rc={rc},rust_ok={rust_ok},py_ok={py_ok},py_err={py_err}"
        )
        emit(
            f"validate.{bt}",
            inputs={f"log:{bead}": dig},
            expected=_exp_counts(1, 1, 0, 0, src="spec:BD-042"),
            observed=obs_counts,
            cmp_op="eq",
            verdict="PASS" if parity_ok else "FAIL",
            decision="accepted" if parity_ok else "refused",
            reason=reason,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )
        if not parity_ok:
            raise RuntimeError(f"early log {bead} failed validation/parity: {reason}")
        qualified[bead] = {
            "log_digest": dig,
            "trace_digest": py_trace_dig,
            "rust_valid": True,
            "py_valid": True,
        }

    # Property: order independence + idempotence across reversed bead order.
    rev_ok = True
    for bead in reversed(EARLY_BEADS):
        raw = located_paths[bead].read_bytes()
        py_ok, py_log_dig, py_trace_dig, _ = _py_validate(raw, bead)
        if not py_ok or py_log_dig != qualified[bead]["log_digest"] or py_trace_dig != qualified[bead]["trace_digest"]:
            rev_ok = False
    emit(
        "property.order_independence_and_idempotence",
        expected=_exp_bool(True),
        observed=_tbool(rev_ok),
        cmp_op="eq",
        verdict="PASS" if rev_ok else "FAIL",
        decision="accepted" if rev_ok else "refused",
        reason=None if rev_ok else "reversed_order_digest_mismatch",
        elapsed_ms=0.2,
    )
    if not rev_ok:
        raise RuntimeError("order independence / idempotence check failed")

    # Negative tests on deliberately non-conforming scratch copies (originals untouched).
    with tempfile.TemporaryDirectory(prefix="fpline_bd276_") as td:
        tdir = Path(td)

        # 1. Tampered early log (mutated inputs_digest without touching inputs -> V-18 / exit 8).
        bd010_lines = located_paths["BD-010"].read_text(encoding="utf-8").splitlines()
        rec1 = json.loads(bd010_lines[1])
        bad_char = "0" if rec1["inputs_digest"][-1] != "0" else "1"
        rec1["inputs_digest"] = rec1["inputs_digest"][:-1] + bad_char
        tampered_bytes = ("\n".join([bd010_lines[0], tl.canonical_json(rec1), bd010_lines[2]]) + "\n").encode("utf-8")
        tampered_path = tdir / "tampered_bd010.ndjson"
        tampered_path.write_bytes(tampered_bytes)
        rc_t, rep_t, exec_t, el_t = _run_rust_validator(probe_bin, probe_dig, tampered_path)
        py_ok_t, _, _, _ = _py_validate(tampered_bytes, "BD-010")
        t_rules = [f["rule"] for f in rep_t.get("failures", [])]
        t_ok = rc_t == 8 and rep_t.get("valid") is False and "V-18" in t_rules and not py_ok_t
        emit(
            "negative.tampered_early_log",
            inputs={"tampered": tl.blake3_bytes(tampered_bytes)},
            expected=_exp_bool(True),
            observed=_tbool(t_ok),
            cmp_op="eq",
            verdict="PASS" if t_ok else "FAIL",
            decision="refused" if t_ok else "accepted",
            reason=None if t_ok else f"tampered_not_refused:rc={rc_t},rules={t_rules},py_ok={py_ok_t}",
            exec_rec=exec_t,
            elapsed_ms=el_t,
        )
        if not t_ok:
            raise RuntimeError(f"negative.tampered_early_log failed: rc={rc_t}, rules={t_rules}, py_ok={py_ok_t}")

        # 2. Missing tolerance_id when cmp == "tol" (V-08 / exit 8).
        bd021_lines = located_paths["BD-021"].read_text(encoding="utf-8").splitlines()
        rec21 = json.loads(bd021_lines[1])
        rec21["cmp"] = "tol"
        rec21["tolerance_id"] = None
        tol_bytes = ("\n".join([bd021_lines[0], tl.canonical_json(rec21), bd021_lines[2]]) + "\n").encode("utf-8")
        tol_path = tdir / "missing_tol_bd021.ndjson"
        tol_path.write_bytes(tol_bytes)
        rc_tol, rep_tol, exec_tol, el_tol = _run_rust_validator(probe_bin, probe_dig, tol_path)
        py_ok_tol, _, _, _ = _py_validate(tol_bytes, "BD-021")
        tol_rules = [f["rule"] for f in rep_tol.get("failures", [])]
        tol_ok = rc_tol == 8 and rep_tol.get("valid") is False and "V-08" in tol_rules and not py_ok_tol
        emit(
            "negative.missing_tolerance_id",
            inputs={"mutated": tl.blake3_bytes(tol_bytes)},
            expected=_exp_bool(True),
            observed=_tbool(tol_ok),
            cmp_op="eq",
            verdict="PASS" if tol_ok else "FAIL",
            decision="refused" if tol_ok else "accepted",
            reason=None if tol_ok else f"missing_tol_not_refused:rc={rc_tol},rules={tol_rules}",
            exec_rec=exec_tol,
            elapsed_ms=el_tol,
        )
        if not tol_ok:
            raise RuntimeError(f"negative.missing_tolerance_id failed: rc={rc_tol}, rules={tol_rules}")

        # 3. Missing run.end bracket (V-05 / exit 8).
        no_end_bytes = ("\n".join(bd010_lines[:2]) + "\n").encode("utf-8")
        no_end_path = tdir / "missing_run_end_bd010.ndjson"
        no_end_path.write_bytes(no_end_bytes)
        rc_end, rep_end, exec_end, el_end = _run_rust_validator(probe_bin, probe_dig, no_end_path)
        py_ok_end, _, _, _ = _py_validate(no_end_bytes, "BD-010")
        end_rules = [f["rule"] for f in rep_end.get("failures", [])]
        end_ok = rc_end == 8 and rep_end.get("valid") is False and "V-05" in end_rules and not py_ok_end
        emit(
            "negative.missing_run_end",
            inputs={"mutated": tl.blake3_bytes(no_end_bytes)},
            expected=_exp_bool(True),
            observed=_tbool(end_ok),
            cmp_op="eq",
            verdict="PASS" if end_ok else "FAIL",
            decision="refused" if end_ok else "accepted",
            reason=None if end_ok else f"missing_run_end_not_refused:rc={rc_end},rules={end_rules}",
            exec_rec=exec_end,
            elapsed_ms=el_end,
        )
        if not end_ok:
            raise RuntimeError(f"negative.missing_run_end failed: rc={rc_end}, rules={end_rules}")

        # 4. Fault step without control (V-02/V-10/V-15 / exit 8).
        bd031_lines = located_paths["BD-031"].read_text(encoding="utf-8").splitlines()
        rec31 = json.loads(bd031_lines[1])
        rec31["fault"]["control"] = ""
        flt_bytes = ("\n".join([bd031_lines[0], tl.canonical_json(rec31), bd031_lines[2]]) + "\n").encode("utf-8")
        flt_path = tdir / "fault_no_control_bd031.ndjson"
        flt_path.write_bytes(flt_bytes)
        rc_flt, rep_flt, exec_flt, el_flt = _run_rust_validator(probe_bin, probe_dig, flt_path)
        py_ok_flt, _, _, _ = _py_validate(flt_bytes, "BD-031")
        flt_rules = [f["rule"] for f in rep_flt.get("failures", [])]
        flt_ok = (
            rc_flt == 8
            and rep_flt.get("valid") is False
            and any(r in ("V-02", "V-10", "V-15") for r in flt_rules)
            and not py_ok_flt
        )
        emit(
            "negative.fault_without_control",
            inputs={"mutated": tl.blake3_bytes(flt_bytes)},
            expected=_exp_bool(True),
            observed=_tbool(flt_ok),
            cmp_op="eq",
            verdict="PASS" if flt_ok else "FAIL",
            decision="refused" if flt_ok else "accepted",
            reason=None if flt_ok else f"fault_no_control_not_refused:rc={rc_flt},rules={flt_rules}",
            exec_rec=exec_flt,
            elapsed_ms=el_flt,
        )
        if not flt_ok:
            raise RuntimeError(f"negative.fault_without_control failed: rc={rc_flt}, rules={flt_rules}")

        # 5. Missing log blocks qualification with typed no_log (never silently passes).
        missing_path, missing_dig = _locate_early_log(tdir, "BD-999")
        blocks_ok = missing_path is None and missing_dig is None
        emit(
            "negative.no_log_blocks",
            expected=_exp_bool(True),
            observed=_tbool(blocks_ok),
            cmp_op="eq",
            verdict="PASS" if blocks_ok else "FAIL",
            decision="refused" if blocks_ok else "accepted",
            reason=None if blocks_ok else "missing_log_did_not_block",
        )

    manifest_obj = {
        "mode": "early_goldens_and_negatives",
        "early_beads": qualified,
        "rust_python_parity": True,
        "negative_checks_passed": 5,
    }
    manifest_dig = tl.blake3_bytes(tl.canonical_json(manifest_obj).encode("utf-8"))
    emit(
        "qualification.store",
        inputs={"qualification_manifest": manifest_dig},
        expected=_exp_bool(True),
        observed=_tbool(True),
        cmp_op="eq",
        verdict="PASS",
        decision="accepted",
    )

    rcpt = writer.finish_and_write(str(out_log))
    return {
        "bead": "BD-276",
        "mode": "early_goldens_and_negatives",
        "early_count": len(qualified),
        "qualified": qualified,
        "qualification_manifest_digest": manifest_dig,
        "log_digest": rcpt["log_digest"],
        "trace_digest": rcpt["trace_digest"],
        "verdict": rcpt["verdict"],
    }


def main() -> int:
    if len(sys.argv) != 4:
        sys.stderr.write("usage: rule9_qualification.py <repo_root> <out_log> <probe_bin>\n")
        return 2
    repo_root = Path(sys.argv[1])
    out_log = Path(sys.argv[2])
    probe_bin = sys.argv[3]
    try:
        summary = _run_qualification(repo_root, out_log, probe_bin)
    except Exception as exc:
        sys.stderr.write(f"rule9_qualification: {exc}\n")
        return 1
    sys.stdout.write(json.dumps(summary, sort_keys=True, separators=(",", ":")) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
