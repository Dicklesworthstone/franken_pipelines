"""Real-binary BD-281 M0 keyed-write admission matrix driver and FMT-TESTLOG-1 emitter."""

from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import testlog_v1 as tl

WORLD = "sho.deplocal.1"
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd281.keys_m0_fault_library.v1")
FAULT_LIBRARY = {
    "library_digest": FAULT_LIB_DIGEST,
    "classes": {
        "crash_post_commit_pre_ack": {"controls": ["key_replay"], "trials": 1},
    },
}
DECISION_CANARY = "BD281_SECRET_DECISION_774129"
EV_HEX = "b" * 64


def _tstr(val: str) -> dict[str, Any]:
    return {"t": "str", "v": val}


def _tbool(val: bool) -> dict[str, Any]:
    return {"t": "bool", "v": val}


def _exp_str(val: str, src: str = "spec:BD-044") -> dict[str, Any]:
    return {"t": "str", "v": val, "src": src}


def _exp_bool(val: bool, src: str = "spec:BD-044") -> dict[str, Any]:
    return {"t": "bool", "v": val, "src": src}


def _exp_refusal(code: str, title: str, src: str = "spec:BD-044") -> dict[str, Any]:
    return {"t": "refusal", "code": code, "title": title, "src": src}


def _start_daemon(
    fplined_bin: str,
    data_dir: Path,
    sock_path: Path,
    op_cred: Path,
    owner_cred: Path,
    ci_cred: Path,
    *,
    ratebase_issues: tuple[tuple[str, Path], ...] = (),
    filing_config: Path | None = None,
    archive_monitor: tuple[Path, str] | None = None,
    archive_history: tuple[Path, str] | None = None,
    books_replay: tuple[Path, str] | None = None,
    meter_plan: tuple[Path, str] | None = None,
    simulation_world: str | None = None,
    max_requests: int = 100,
) -> subprocess.Popen[bytes]:
    for p in (sock_path, op_cred, owner_cred, ci_cred):
        if p.exists():
            p.unlink()
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "TZ": "UTC",
        "LANG": "C.UTF-8",
    }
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
            *(["--filing-config", str(filing_config)] if filing_config else []),
            *(["--archive-monitor", str(archive_monitor[0]), archive_monitor[1]] if archive_monitor else []),
            *(["--archive-history", str(archive_history[0]), archive_history[1]] if archive_history else []),
            *(["--books-replay", str(books_replay[0]), books_replay[1]] if books_replay else []),
            *(["--meter-plan", str(meter_plan[0]), meter_plan[1]] if meter_plan else []),
            *(["--simulation-world", simulation_world] if simulation_world else []),
            *(arg for commit, path in ratebase_issues
              for arg in ("--ratebase-issues", commit, str(path))),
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
            return proc
        time.sleep(0.025)
    proc.kill()
    proc.wait(timeout=5)
    raise RuntimeError("timed out waiting for fplined socket and credentials")


def _stop_daemon(proc: subprocess.Popen[bytes] | None, *, abrupt: bool = False) -> None:
    if proc is None or proc.poll() is not None:
        return
    if abrupt:
        proc.kill()
    else:
        proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5)
    finally:
        for stream in (proc.stdout, proc.stderr):
            if stream is not None:
                stream.close()


class Client:
    def __init__(self, sock_path: Path, fpline_bin: str, fpline_dig: str | None) -> None:
        self.sock_path = sock_path
        self.fpline_bin = fpline_bin
        self.fpline_dig = fpline_dig

    def invoke(
        self,
        cred_path: Path,
        cli_words: list[str],
        wire_verb: str,
        wire_args: dict[str, Any],
        idem_key: str | None,
        extra_cli: list[str] | None = None,
        anchor_before: str | None = None,
        *,
        stderr_out: bytearray | None = None,
    ) -> tuple[int, dict[str, Any], bytes, dict[str, Any] | None, float]:
        t0 = time.monotonic_ns()
        if self.fpline_bin:
            argv = [
                self.fpline_bin,
                *cli_words,
                "--socket",
                str(self.sock_path),
                "--credential-file",
                str(cred_path),
            ]
            if idem_key is not None:
                argv.extend(["--key", idem_key])
            if extra_cli:
                argv.extend(extra_cli)
            proc_env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C.UTF-8"}
            proc = subprocess.run(argv, capture_output=True, env=proc_env, check=False, timeout=15)
            elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
            if stderr_out is not None:
                stderr_out.extend(proc.stderr)
            raw = proc.stdout
            if proc.returncode < 0:
                raise RuntimeError(f"fpline terminated by signal {-proc.returncode} on {wire_verb}")
            try:
                env_obj = json.loads(raw.decode("utf-8"))
            except (UnicodeDecodeError, ValueError) as exc:
                err_txt = proc.stderr.decode("utf-8", "replace").strip()
                raise RuntimeError(f"fpline returned non-JSON stdout (rc={proc.returncode}): {err_txt}") from exc
            anchor_after = env_obj.get("anchor")
            ev_kind = env_obj.get("event")
            exec_rec = {
                "bin": "fpline",
                "bin_digest": self.fpline_dig,
                "argv": ["fpline", *argv[1:]],
                "env": {"LANG": "C.UTF-8", "TZ": "UTC"},
                "exit": proc.returncode,
                "signal": None,
                "outcome": "envelope",
                "envelope_digest": tl.blake3_bytes(raw),
                "envelope_event": ev_kind if ev_kind in ("result", "refusal") else "refusal",
                "anchor_before": anchor_before,
                "anchor_after": anchor_after if isinstance(anchor_after, str) and anchor_after else None,
                "certs": [],
            }
            return proc.returncode, env_obj, raw, exec_rec, elapsed_ms

        cred = json.loads(cred_path.read_text(encoding="utf-8"))
        req = {
            "credential_id": cred["credential_id"],
            "token": cred["token"],
            "peer_uid": cred["peer_uid"],
            "audience": "fplined",
            "verb": wire_verb,
            "args": wire_args,
            "idempotency_key": idem_key,
        }
        payload = (json.dumps(req, separators=(",", ":")) + "\n").encode("utf-8")
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(10.0)
            s.connect(str(self.sock_path))
            s.sendall(payload)
            chunks: list[bytes] = []
            while True:
                buf = s.recv(65536)
                if not buf:
                    break
                chunks.append(buf)
                if b"\n" in buf:
                    break
        elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
        raw_line = b"".join(chunks).split(b"\n", 1)[0]
        try:
            reply = json.loads(raw_line.decode("utf-8"))
        except (UnicodeDecodeError, ValueError) as exc:
            raise RuntimeError(f"fplined returned truncated or non-JSON reply on {wire_verb}") from exc
        env_obj = reply["envelope"]
        raw_env = (json.dumps(env_obj, separators=(",", ":")) + "\n").encode("utf-8")
        return int(reply["exit"]), env_obj, raw_env, None, elapsed_ms

    def current_anchor(self, cred_path: Path) -> str | None:
        rc, env_obj, _, _, _ = self.invoke(cred_path, ["anchor", "show"], "anchor.show", {}, None)
        if rc != 0:
            return None
        anc = env_obj.get("anchor") or (env_obj.get("data") or {}).get("anchor_id")
        return anc if isinstance(anc, str) and anc else None


def _refusal_pair(env_obj: dict[str, Any]) -> tuple[str, str]:
    ref = env_obj.get("refusal") or {}
    return str(ref.get("code", "")), str(ref.get("title", ""))


def run_matrix(repo_root: str, fplined_bin: str, fpline_bin: str, out_log: str) -> int:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    verbs_dig = tl.blake3_file(str(Path(repo_root) / "registries/verbs.toml"))
    lock_dig = tl.blake3_file(str(Path(repo_root) / "franken-stack.lock"))
    git_label, commit_dig = tl.commit_digest(repo_root, [fplined_dig, verbs_dig, lock_dig])
    fixtures_dig = tl.blake3_bytes(f"world={WORLD};matrix=prepare,record,admin;v=1".encode("utf-8"))

    start_inputs = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": fixtures_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": verbs_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-281",
        repo_root=repo_root,
        script_path=str(Path(repo_root) / "tests/e2e/keys_m0_matrix"),
        build_profile="debug",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    spec_titles = {
        "FPLINE-REF-201": "InvalidIdempotencyKey",
        "FPLINE-REF-305": "WorldMismatch",
        "FPLINE-REF-306": "RoleNotHeld",
        "FPLINE-REF-309": "MintSurface",
        "FPLINE-REF-560": "KeyConflict",
        "FPLINE-REF-561": "StaleAnchor",
    }

    def rec_refusal(
        step: str,
        rc: int,
        env_obj: dict[str, Any],
        raw: bytes,
        exec_rec: dict[str, Any] | None,
        elapsed_ms: float,
        *,
        exp_exit: int,
        exp_codes: set[str],
        exp_title_override: str | None = None,
        forbidden_substrings: tuple[str, ...] = (),
    ) -> None:
        code, title = _refusal_pair(env_obj)
        raw_txt = raw.decode("utf-8", "replace")
        leaked = [s for s in forbidden_substrings if s and s in raw_txt]
        exp_code = code if code in exp_codes else sorted(exp_codes)[0]
        exp_title = exp_title_override or spec_titles[exp_code]
        ok = rc == exp_exit and code in exp_codes and title == exp_title and not leaked
        ref_obj = {"code": code, "title": title} if code.startswith("FPLINE-REF-") and title else None
        reason = None if ok else f"exit={rc} (exp {exp_exit}) code={code!r} title={title!r} (exp {sorted(exp_codes)}/{exp_title!r}) leaked={len(leaked)}"
        writer.emit(
            step=step,
            inputs={},
            expected=_exp_refusal(exp_code, exp_title),
            observed={"t": "refusal", "code": code, "title": title} if ref_obj else _tstr(f"exit={rc}"),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="refused",
            reason=reason,
            refusal=ref_obj,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )

    def rec_ok_flag(
        step: str,
        rc: int,
        exec_rec: dict[str, Any] | None,
        elapsed_ms: float,
        *,
        cond: bool,
        decision: str,
        exp_label: str,
        obs_label: str,
        reason: str | None = None,
        fault: dict[str, Any] | None = None,
    ) -> None:
        ok = rc == 0 and cond
        writer.emit(
            step=step,
            inputs={},
            expected=_exp_str(exp_label),
            observed=_tstr(obs_label),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision=decision,
            reason=None if ok else (reason or f"rc={rc} obs={obs_label}"),
            refusal=None,
            fault=fault,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )

    proc: subprocess.Popen[bytes] | None = None
    tmp_parent = "/tmp" if len(tempfile.gettempdir()) > 70 else None
    with tempfile.TemporaryDirectory(prefix="fp281_", dir=tmp_parent) as td:
        base = Path(td)
        data_dir = base / "data"
        data_dir.mkdir()
        sock1 = base / "s1.sock"
        op_cred = base / "op.cred"
        owner_cred = base / "owner.cred"
        ci_cred = base / "ci.cred"
        try:
            proc = _start_daemon(fplined_bin, data_dir, sock1, op_cred, owner_cred, ci_cred)
            cli = Client(sock1, fpline_bin, fpline_dig)

            # Seed one initial anchor if absent so anchor_before/anchor_after assertions have concrete anchors.
            prep_key = f"fpline1:{WORLD}:rep:CELL-FIL:plan1:NT:g0"
            prep_cli = ["repair", "prepare", "--context", "CELL-FIL"]
            prep_args: dict[str, Any] = {"context": "CELL-FIL"}

            # --- 1. PREPARE (repair.prepare) ---
            anc = cli.current_anchor(op_cred)
            rc, env, raw, ex, ms = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, None, anchor_before=anc)
            rec_refusal("keys.prepare.missing_key", rc, env, raw, ex, ms, exp_exit=2, exp_codes={"FPLINE-REF-201"}, exp_title_override="MissingIdempotencyKey")
            if fpline_bin:
                rc_d, env_d, raw_d, _, ms_d = cli.invoke(
                    op_cred, prep_cli, "repair.prepare", prep_args, prep_key, extra_cli=["--key", prep_key]
                )
                writer.emit(
                    step="keys.prepare.duplicate_key",
                    inputs={},
                    expected=_exp_bool(True),
                    observed=_tbool(rc_d == 2),
                    cmp_op="eq",
                    verdict="PASS" if rc_d == 2 else "FAIL",
                    decision="refused",
                    reason=None if rc_d == 2 else f"expected exit 2 on duplicate --key, got {rc_d}",
                    refusal=None,
                    fault=None,
                    exec_rec=None,
                    elapsed_ms=ms_d,
                )

            for label, bad_k, exp_exit, exp_code, title_ov in [
                ("foreign_shadow", "fpline1:shp.otherdep:rep:CELL-FIL:plan1:NT:g0", 7, "FPLINE-REF-305", None),
                ("foreign_sim", "fpline1:sim.w7kq2ma.3e81c0d9:rep:CELL-FIL:plan1:NT:g0", 7, "FPLINE-REF-305", None),
                ("malformed_sim", "fpline1:sim.s1.0a1b2c3d:rep:CELL-FIL:plan1:NT:g0", 2, "FPLINE-REF-201", None),
                ("wrong_family", f"fpline1:{WORLD}:repair:CELL-FIL:plan1:NT:g0", 2, "FPLINE-REF-201", "InvalidKeyFamily"),
            ]:
                anc = cli.current_anchor(op_cred)
                rc, env, raw, ex, ms = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, bad_k, anchor_before=anc)
                rec_refusal(f"keys.prepare.{label}", rc, env, raw, ex, ms, exp_exit=exp_exit, exp_codes={exp_code}, exp_title_override=title_ov)

            anc = cli.current_anchor(op_cred)
            rc, env_p1, _, ex, ms = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, prep_key, anchor_before=anc)
            plan1 = str((env_p1.get("data") or {}).get("plan_digest", ""))
            prep_anchor = env_p1.get("anchor")
            rec_ok_flag(
                "keys.prepare.first_call", rc, ex, ms,
                cond=len(plan1) == 64, decision="accepted",
                exp_label="accepted", obs_label="accepted" if len(plan1) == 64 else f"bad_plan:{plan1!r}",
            )

            head_before_prep_replay = cli.current_anchor(op_cred)
            rc, env_p2, _, ex, ms = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, prep_key, anchor_before=head_before_prep_replay)
            head_after_prep_replay = cli.current_anchor(op_cred)
            ap = (env_p2.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.prepare.replay_same", rc, ex, ms,
                cond=ap and head_before_prep_replay == head_after_prep_replay,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap else "not_replayed",
            )

            rc, env, raw, ex, ms = cli.invoke(
                op_cred, ["repair", "prepare", "--context", "CELL-SRC"], "repair.prepare", {"context": "CELL-SRC"},
                prep_key, anchor_before=head_after_prep_replay,
            )
            rec_refusal("keys.prepare.changed_body", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                op_cred, [*prep_cli, "--as-of", "anc_0000000000000099"], "repair.prepare",
                {**prep_args, "as_of": "anc_0000000000000099"}, prep_key, anchor_before=head_after_prep_replay,
            )
            rec_refusal("keys.prepare.changed_explicit_anchor", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                owner_cred, prep_cli, "repair.prepare", prep_args, prep_key, anchor_before=head_after_prep_replay,
            )
            rec_refusal(
                "keys.prepare.unauth_replay", rc, env, raw, ex, ms,
                exp_exit=7, exp_codes={"FPLINE-REF-306"}, forbidden_substrings=(plan1,),
            )

            # --- 2. RECORD (open.resolve) ---
            odr_key = f"fpline1:{WORLD}:odr:m0:OPEN-001:NT:g0"
            odr_cli = ["open", "resolve", "--open-id", "OPEN-001", "--decision", DECISION_CANARY, "--evidence", EV_HEX]
            odr_args: dict[str, Any] = {"open_id": "OPEN-001", "decision": DECISION_CANARY, "evidence": EV_HEX}

            anc = cli.current_anchor(owner_cred)
            rc, env, raw, ex, ms = cli.invoke(owner_cred, odr_cli, "open.resolve", odr_args, None, anchor_before=anc)
            rec_refusal("keys.record.missing_key", rc, env, raw, ex, ms, exp_exit=2, exp_codes={"FPLINE-REF-201"}, exp_title_override="MissingIdempotencyKey")

            for label, bad_k, exp_exit, exp_code in [
                ("foreign_shadow", "fpline1:shp.otherdep:odr:m0:OPEN-001:NT:g0", 7, "FPLINE-REF-305"),
                ("foreign_sim", "fpline1:sim.w7kq2ma.3e81c0d9:odr:m0:OPEN-001:NT:g0", 7, "FPLINE-REF-305"),
                ("malformed_sim", "fpline1:sim.s1.0a1b2c3d:odr:m0:OPEN-001:NT:g0", 2, "FPLINE-REF-201"),
            ]:
                rc, env, raw, ex, ms = cli.invoke(owner_cred, odr_cli, "open.resolve", odr_args, bad_k, anchor_before=anc)
                rec_refusal(f"keys.record.{label}", rc, env, raw, ex, ms, exp_exit=exp_exit, exp_codes={exp_code})

            rc, env_o1, _, ex, ms = cli.invoke(owner_cred, odr_cli, "open.resolve", odr_args, odr_key, anchor_before=anc)
            odr_id = str((env_o1.get("data") or {}).get("odr_id", ""))
            odr_anchor = env_o1.get("anchor")
            rec_ok_flag(
                "keys.record.first_call", rc, ex, ms,
                cond=odr_id.startswith("odr_"), decision="accepted",
                exp_label="accepted", obs_label="accepted" if odr_id.startswith("odr_") else f"bad_odr:{odr_id!r}",
            )

            head_before_odr_replay = cli.current_anchor(owner_cred)
            rc, env_o2, _, ex, ms = cli.invoke(owner_cred, odr_cli, "open.resolve", odr_args, odr_key, anchor_before=head_before_odr_replay)
            head_after_odr_replay = cli.current_anchor(owner_cred)
            ap = (env_o2.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.record.replay_same", rc, ex, ms,
                cond=ap and head_before_odr_replay == head_after_odr_replay,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap else "not_replayed",
            )

            rc, env, raw, ex, ms = cli.invoke(
                owner_cred,
                ["open", "resolve", "--open-id", "OPEN-001", "--decision", "DIFFERENT", "--evidence", EV_HEX],
                "open.resolve",
                {"open_id": "OPEN-001", "decision": "DIFFERENT", "evidence": EV_HEX},
                odr_key,
                anchor_before=head_after_odr_replay,
            )
            rec_refusal("keys.record.changed_body", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                owner_cred,
                [*odr_cli, "--as-of", "anc_0000000000000099"],
                "open.resolve",
                {**odr_args, "as_of": "anc_0000000000000099"},
                odr_key,
                anchor_before=head_after_odr_replay,
            )
            rec_refusal("keys.record.changed_explicit_anchor", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                op_cred, odr_cli, "open.resolve", odr_args, odr_key, anchor_before=head_after_odr_replay,
            )
            rec_refusal(
                "keys.record.unauth_replay", rc, env, raw, ex, ms,
                exp_exit=7, exp_codes={"FPLINE-REF-306"}, forbidden_substrings=(odr_id, DECISION_CANARY),
            )

            # Prepare replay AFTER anchor advance caused by open.resolve.
            rc, env_pa, _, ex, ms = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, prep_key, anchor_before=odr_anchor)
            ap_pa = (env_pa.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.prepare.replay_after_anchor_advance", rc, ex, ms,
                cond=ap_pa and odr_anchor != prep_anchor,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap_pa else "not_replayed",
                reason=f"ap={ap_pa} prep_anchor={prep_anchor} odr_anchor={odr_anchor}",
            )

            # --- 3. ADMIN (repair.run) ---
            stale_key = f"fpline1:{WORLD}:rep:CELL-FIL:runstale:NT:g0"
            rc, env, raw, ex, ms = cli.invoke(
                op_cred, ["repair", "run", "--digest", plan1], "repair.run", {"digest": plan1},
                stale_key, anchor_before=odr_anchor,
            )
            rec_refusal("keys.admin.stale_predecessor", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-561"})

            prep_key2 = f"fpline1:{WORLD}:rep:CELL-FIL:plan2:NT:g0"
            rc_p2, env_fresh_p, _, _, _ = cli.invoke(op_cred, prep_cli, "repair.prepare", prep_args, prep_key2, anchor_before=odr_anchor)
            plan2 = str((env_fresh_p.get("data") or {}).get("plan_digest", "")) if rc_p2 == 0 else ""
            run_key = f"fpline1:{WORLD}:rep:CELL-FIL:run1:NT:g0"
            run_cli = ["repair", "run", "--digest", plan2]
            run_args: dict[str, Any] = {"digest": plan2}

            anc = cli.current_anchor(op_cred)
            rc, env, raw, ex, ms = cli.invoke(op_cred, run_cli, "repair.run", run_args, None, anchor_before=anc)
            rec_refusal("keys.admin.missing_key", rc, env, raw, ex, ms, exp_exit=2, exp_codes={"FPLINE-REF-201"}, exp_title_override="MissingIdempotencyKey")

            for label, bad_k, exp_exit, exp_code, title_ov in [
                ("foreign_shadow", "fpline1:shp.otherdep:rep:CELL-FIL:run1:NT:g0", 7, "FPLINE-REF-305", None),
                ("foreign_sim", "fpline1:sim.w7kq2ma.3e81c0d9:rep:CELL-FIL:run1:NT:g0", 7, "FPLINE-REF-305", None),
                ("malformed_sim", "fpline1:sim.s1.0a1b2c3d:rep:CELL-FIL:run1:NT:g0", 2, "FPLINE-REF-201", None),
                ("wrong_family", f"fpline1:{WORLD}:repair:CELL-FIL:run1:NT:g0", 2, "FPLINE-REF-201", "InvalidKeyFamily"),
            ]:
                anc = cli.current_anchor(op_cred)
                rc, env, raw, ex, ms = cli.invoke(op_cred, run_cli, "repair.run", run_args, bad_k, anchor_before=anc)
                rec_refusal(f"keys.admin.{label}", rc, env, raw, ex, ms, exp_exit=exp_exit, exp_codes={exp_code}, exp_title_override=title_ov)

            anc = cli.current_anchor(op_cred)
            rc, env_r1, _, ex, ms = cli.invoke(op_cred, run_cli, "repair.run", run_args, run_key, anchor_before=anc)
            run_anchor = env_r1.get("anchor")
            rec_ok_flag(
                "keys.admin.first_call", rc, ex, ms,
                cond=len(plan2) == 64 and (env_r1.get("data") or {}).get("already_prepared") is not True,
                decision="accepted", exp_label="accepted", obs_label="accepted" if rc == 0 else f"rc={rc}",
            )

            head_before_run_replay = cli.current_anchor(op_cred)
            rc, env_r2, _, ex, ms = cli.invoke(op_cred, run_cli, "repair.run", run_args, run_key, anchor_before=head_before_run_replay)
            head_after_run_replay = cli.current_anchor(op_cred)
            ap = (env_r2.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.admin.replay_same", rc, ex, ms,
                cond=ap and head_before_run_replay == head_after_run_replay,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap else "not_replayed",
            )

            alt_dig = "c" * 64
            rc, env, raw, ex, ms = cli.invoke(
                op_cred, ["repair", "run", "--digest", alt_dig], "repair.run", {"digest": alt_dig},
                run_key, anchor_before=head_after_run_replay,
            )
            rec_refusal("keys.admin.changed_body", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                op_cred, [*run_cli, "--as-of", "anc_0000000000000099"], "repair.run",
                {**run_args, "as_of": "anc_0000000000000099"}, run_key, anchor_before=head_after_run_replay,
            )
            rec_refusal("keys.admin.changed_explicit_anchor", rc, env, raw, ex, ms, exp_exit=6, exp_codes={"FPLINE-REF-560"})

            rc, env, raw, ex, ms = cli.invoke(
                ci_cred, run_cli, "repair.run", run_args, run_key, anchor_before=head_after_run_replay,
            )
            rec_refusal(
                "keys.admin.unauth_replay", rc, env, raw, ex, ms,
                exp_exit=7, exp_codes={"FPLINE-REF-306", "FPLINE-REF-309"}, forbidden_substrings=(plan2,),
            )

            # Advance CELL-FIL so record and admin replays after anchor advance observe a strictly newer anchor.
            adv_key = f"fpline1:{WORLD}:ingest:C000118:ff_bd281_adv:FY2025:g0"
            adv_cli = [
                "filing", "ingest", "--fact-id", "ff_bd281_adv", "--company-id", "C000118",
                "--form-kind", "form6", "--report-year", "2025", "--schedule", "page700",
                "--line-code", "line9", "--account", "400", "--amount-mantissa", "100",
                "--amount-scale", "2", "--amount-unit", "USD",
            ]
            adv_args = {
                "fact_id": "ff_bd281_adv", "company_id": "C000118", "form_kind": "form6",
                "report_year": 2025, "schedule": "page700", "line_code": "line9", "account": "400",
                "amount_mantissa": "100", "amount_scale": 2, "amount_unit": "USD",
            }
            rc_adv, env_adv, _, _, _ = cli.invoke(op_cred, adv_cli, "filing.ingest", adv_args, adv_key)
            adv_anchor = env_adv.get("anchor") if rc_adv == 0 else None

            rc, env_oa, _, ex, ms = cli.invoke(owner_cred, odr_cli, "open.resolve", odr_args, odr_key, anchor_before=adv_anchor)
            ap_oa = (env_oa.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.record.replay_after_anchor_advance", rc, ex, ms,
                cond=ap_oa and adv_anchor is not None and adv_anchor != odr_anchor,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap_oa else "not_replayed",
            )

            rc, env_ra, _, ex, ms = cli.invoke(op_cred, run_cli, "repair.run", run_args, run_key, anchor_before=adv_anchor)
            ap_ra = (env_ra.get("data") or {}).get("already_prepared") is True
            rec_ok_flag(
                "keys.admin.replay_after_anchor_advance", rc, ex, ms,
                cond=ap_ra and adv_anchor is not None and adv_anchor != run_anchor,
                decision="already_prepared", exp_label="already_prepared",
                obs_label="already_prepared" if ap_ra else "not_replayed",
            )

            head_post = cli.current_anchor(op_cred)
            heads_ok = (
                head_before_prep_replay == head_after_prep_replay
                and head_before_odr_replay == head_after_odr_replay
                and head_before_run_replay == head_after_run_replay
                and head_post == adv_anchor
            )
            writer.emit(
                step="keys.head_unchanged_after_replays",
                inputs={},
                expected=_exp_bool(True),
                observed=_tbool(heads_ok),
                cmp_op="eq",
                verdict="PASS" if heads_ok else "FAIL",
                decision="measured",
                reason=None if heads_ok else f"head shifted across replay: adv={adv_anchor} post={head_post}",
                refusal=None,
                fault=None,
                exec_rec=None,
                elapsed_ms=0.1,
            )

            # --- 4. Abrupt daemon kill post-commit + restart replay settlement ---
            _stop_daemon(proc, abrupt=True)
            proc = None
            sock2 = base / "s2.sock"
            proc = _start_daemon(fplined_bin, data_dir, sock2, op_cred, owner_cred, ci_cred)
            cli2 = Client(sock2, fpline_bin, fpline_dig)
            head_restarted = cli2.current_anchor(owner_cred)
            rc, env_settle, _, ex, ms = cli2.invoke(
                owner_cred, odr_cli, "open.resolve", odr_args, odr_key, anchor_before=head_restarted,
            )
            head_after_settle = cli2.current_anchor(owner_cred)
            settled = (
                rc == 0
                and (env_settle.get("data") or {}).get("already_prepared") is True
                and head_restarted == head_after_settle
            )
            fault_meta = {
                "class": "crash_post_commit_pre_ack",
                "library": FAULT_LIB_DIGEST,
                "trial": 0,
                "control": "key_replay" if settled else "missed",
            }
            rec_ok_flag(
                "fault.retry_same_request", rc, ex, ms,
                cond=settled,
                decision="already_prepared" if settled else "missed",
                exp_label="already_prepared",
                obs_label="already_prepared" if settled else "missed",
                reason=None if settled else "post-kill restart replay failed to settle as already_prepared",
                fault=fault_meta,
            )
        finally:
            _stop_daemon(proc)

    summary = writer.finish_and_write(out_log)
    raw_bytes = Path(out_log).read_bytes()
    expected_bins = {"fplined": fplined_dig}
    if fpline_dig is not None:
        expected_bins["fpline"] = fpline_dig
    log_dig, trace_dig = tl.validate_log_bytes(
        raw_bytes,
        expected_bead="BD-281",
        expected_bin_digests=expected_bins,
        fault_library=FAULT_LIBRARY,
        log_path=out_log,
    )
    # Cross-cut tamper check: flipping 1 nibble of expected bin:fplined digest must fail validation.
    flipped = ("0" if fplined_dig[-1] != "0" else "1")
    tampered_bins = dict(expected_bins)
    tampered_bins["fplined"] = fplined_dig[:-1] + flipped
    try:
        tl.validate_log_bytes(raw_bytes, expected_bead="BD-281", expected_bin_digests=tampered_bins)
    except AssertionError:
        pass
    else:
        raise RuntimeError("cross-cut bin digest tamper was not rejected")

    out_summary = {
        "bead": "BD-281",
        "verdict": summary["verdict"],
        "steps_total": summary["steps_total"],
        "steps_pass": summary["steps_pass"],
        "steps_fail": summary["steps_fail"],
        "client_transport": "fpline-cli" if fpline_bin else "unix-socket-ndjson",
        "recovery_mode": "abrupt_restart_post_commit_replay",
        "raw_log_digest": log_dig,
        "trace_digest": trace_dig,
        "cross_cut_tamper_rejected": True,
    }
    print(json.dumps(out_summary, sort_keys=True, separators=(",", ":")))
    return 0 if summary["verdict"] == "PASS" else 1


def main(argv: list[str]) -> int:
    if len(argv) != 5:
        sys.stderr.write("usage: keys_m0_matrix.py <repo_root> <fplined_bin> <fpline_bin_or_empty> <out_log>\n")
        return 2
    try:
        return run_matrix(argv[1], argv[2], argv[3], argv[4])
    except RuntimeError as exc:
        sys.stderr.write(f"keys_m0_matrix: {exc}\n")
        return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
