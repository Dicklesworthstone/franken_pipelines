#!/usr/bin/env python3
"""BD-110 E2E driver for CELL-MEAS and CELL-EP over a live fplined daemon.

Exercises:
1. Live fplined boot + CELL-MEAS v0 commit + PPA v1 supersession leaving v0 byte-identical
2. CELL-MEAS period close citing CLOSEPOL-STD-GAS-01 (reserving OB-CLOSE)
3. CELL-EP sealed episode root publication with fpline-scored rcpt_ (resolving OB-EP)
4. Negative paths: edit-in-place (108), stale witness (exit 6), second writer -> CELL-QUAR,
   plant-state delta refused (601), unreceipted episode root refused (602), 540 behind
5. Wipe disposable projection checkpoint + restart fplined twice -> identical digests
6. replay.verify --anchor + log.verify + log.show + anchor.show + obligation.list conservation
7. Emit validated FMT-TESTLOG-1 NDJSON (bead = BD-110, gate = null, stage = null)
"""

from __future__ import annotations

import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import testlog_v1 as tl

FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd110.contexts_meas_ep_faults.v1")


def _short_tmp_parent() -> str | None:
    cur = os.environ.get("TMPDIR", "/tmp")
    return "/tmp" if len(cur) > 70 else None


def _wait_for_socket(sock_path: Path, cred_path: Path, proc: subprocess.Popen[bytes], timeout: float = 10.0) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            return False
        if sock_path.exists() and cred_path.exists():
            try:
                raw = cred_path.read_text(encoding="utf-8")
                if raw.strip().endswith("}"):
                    return True
            except OSError:
                pass
        time.sleep(0.05)
    return False


def _rpc(sock_path: Path, cred: dict[str, Any], verb: str, args: dict[str, Any], idem_key: str | None = None) -> tuple[int, dict[str, Any], float]:
    t0 = time.monotonic()
    req: dict[str, Any] = {
        "credential_id": cred["credential_id"],
        "token": cred["token"],
        "audience": "fplined",
        "verb": verb,
        "args": args,
    }
    if idem_key is not None:
        req["idempotency_key"] = idem_key
    wire = (json.dumps(req, separators=(",", ":")) + "\n").encode("utf-8")
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(15.0)
        s.connect(str(sock_path))
        s.sendall(wire)
        s.shutdown(socket.SHUT_WR)
        chunks = []
        while True:
            buf = s.recv(65536)
            if not buf:
                break
            chunks.append(buf)
    elapsed_ms = (time.monotonic() - t0) * 1000.0
    raw = b"".join(chunks).decode("utf-8", errors="replace").strip()
    if not raw:
        return 5, {"error": "empty reply"}, elapsed_ms
    parsed = json.loads(raw)
    exit_code = int(parsed.get("exit", 0))
    return exit_code, parsed, elapsed_ms


def _start_daemon(fplined_bin: str, data_dir: Path, sock_path: Path, cred_path: Path) -> subprocess.Popen[bytes]:
    if sock_path.exists():
        sock_path.unlink()
    if cred_path.exists():
        cred_path.unlink()
    env = dict(os.environ)
    env["FPLINE_SESSION_SECRET"] = "11" * 32
    return subprocess.Popen(
        [
            fplined_bin,
            "--role",
            "daemon",
            "--data-dir",
            str(data_dir),
            "--socket",
            str(sock_path),
            "--credential-out",
            str(cred_path),
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
    )


def _stop_daemon(proc: subprocess.Popen[bytes] | None) -> None:
    if proc is None:
        return
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5.0)


def run_suite(repo_root: str, fplined_bin: str, out_log: str) -> int:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    root = Path(repo_root)
    fplined_dig = tl.blake3_file(fplined_bin)
    reg_dig = tl.blake3_file(str(root / "registries/obligations.toml"))
    lock_dig = tl.blake3_file(str(root / "franken-stack.lock"))
    fixture_dig = tl.blake3_file(str(root / "fixtures/trench/meas_ep/manifest.json"))
    git_label, commit_dig = tl.commit_digest(repo_root, [fplined_dig, reg_dig, lock_dig, fixture_dig])
    seed_commitment = tl.blake3_bytes(b"bd110.e2e.ep_0000000000000001.seed_commitment")
    seed_commit_hex = seed_commitment.removeprefix("blake3:")

    writer = tl.TestlogWriter(
        bead="BD-110",
        repo_root=repo_root,
        script_path=str(root / "tests/e2e/contexts_meas_ep.sh"),
        build_profile="debug",
        start_inputs={
            "bin:fplined": fplined_dig,
            "commit": commit_dig,
            "fixtures": fixture_dig,
            "mutation_library": FAULT_LIB_DIGEST,
            "registry": reg_dig,
            "stack_lock": lock_dig,
        },
        git_label=git_label,
    )

    def emit_step(
        step: str,
        passed: bool,
        decision: str,
        elapsed_ms: float,
        *,
        seed: dict[str, Any] | None = None,
        inputs: dict[str, str] | None = None,
        refusal: dict[str, str] | None = None,
        fault: dict[str, Any] | None = None,
        reason: str | None = None,
        anchor_before: str | None = None,
        anchor_after: str | None = None,
        exec_exit: int = 0,
        envelope: dict[str, Any] | None = None,
    ) -> None:
        step_inputs = dict(inputs or {})
        if anchor_before:
            step_inputs["anchor_before"] = tl.blake3_bytes(anchor_before.encode("utf-8"))
        if anchor_after:
            step_inputs["anchor_after"] = tl.blake3_bytes(anchor_after.encode("utf-8"))
        obs_val = tl.capture_typed_value(passed)
        exp_val = {"t": "bool", "v": True, "src": "spec:BD-110"}
        if envelope is not None:
            env_bytes = json.dumps(envelope, sort_keys=True, separators=(",", ":")).encode("utf-8")
            outcome = "envelope"
            env_digest: str | None = tl.blake3_bytes(env_bytes)
            env_event: str | None = "refusal" if envelope.get("refusal") else "result"
        else:
            outcome = "exit_no_envelope"
            env_digest = None
            env_event = None
        writer.emit(
            step=step,
            seed=seed,
            inputs=step_inputs,
            expected=exp_val,
            observed=obs_val,
            cmp_op="eq",
            verdict="PASS" if passed else "FAIL",
            decision=decision,
            reason=None if passed else (reason or f"{step} failed"),
            refusal=refusal,
            fault=fault,
            exec_rec={
                "bin": "fplined",
                "bin_digest": fplined_dig,
                "argv": ["--role", "daemon"],
                "env": {},
                "exit": exec_exit,
                "signal": None,
                "outcome": outcome,
                "envelope_digest": env_digest,
                "envelope_event": env_event,
                "anchor_before": anchor_before,
                "anchor_after": anchor_after,
                "certs": [],
            },
            elapsed_ms=elapsed_ms,
        )

    tmp_dir = Path(tempfile.mkdtemp(prefix="bd110_", dir=_short_tmp_parent()))
    data_dir = tmp_dir / "data"
    sock_path = tmp_dir / "fplined.sock"
    cred_path = tmp_dir / "operator.cred.json"
    proc: subprocess.Popen[bytes] | None = None

    try:
        t0 = time.monotonic()
        proc = _start_daemon(fplined_bin, data_dir, sock_path, cred_path)
        ready = _wait_for_socket(sock_path, cred_path, proc, timeout=10.0)
        boot_ms = (time.monotonic() - t0) * 1000.0
        if not ready:
            rc = proc.poll() if proc.poll() is not None else 1
            emit_step(
                "boot_fplined_daemon",
                False,
                "refused",
                boot_ms,
                reason=f"fplined failed to open Unix socket (exit={rc})",
                exec_exit=rc,
            )
            summary = writer.finish_and_write(out_log)
            print(json.dumps(summary, sort_keys=True))
            return 1

        cred = json.loads(cred_path.read_text(encoding="utf-8"))
        emit_step("boot_fplined_daemon", True, "accepted", boot_ms, exec_exit=0)

        # Anchor before writes
        _, as0_rep, _ = _rpc(sock_path, cred, "anchor.show", {})
        anc_initial = as0_rep.get("envelope", {}).get("data", {}).get("anchor_id")

        # 1. Commit CELL-MEAS v0
        code0, rep0, ms0 = _rpc(
            sock_path,
            cred,
            "meas.vintage.commit",
            {
                "point_id": "pt_01",
                "gas_day": "2026-01-15",
                "vintage": 0,
                "qty_mantissa": "12500000",
                "qty_scale": 2,
                "qty_unit": "Dth",
            },
        )
        d0 = rep0.get("envelope", {}).get("data", {})
        anc_v0 = rep0.get("envelope", {}).get("anchor")
        v0_batch_dig = d0.get("batch_digest", "")
        ok0 = code0 == 0 and d0.get("seq") == 1 and d0.get("vintage") == 0 and bool(anc_v0)
        emit_step(
            "meas_commit_v0",
            ok0,
            "accepted" if ok0 else "refused",
            ms0,
            inputs={"fixture": fixture_dig},
            anchor_before=anc_initial,
            anchor_after=anc_v0,
            reason=None if ok0 else f"code={code0} data={d0}",
            exec_exit=code0,
            envelope=rep0.get("envelope"),
        )

        # Capture v0 record_digest before PPA v1!
        q0_code, q0_rep, _ = _rpc(
            sock_path,
            cred,
            "meas.vintage.query",
            {"point_id": "pt_01", "gas_day": "2026-01-15", "include_superseded": True},
        )
        q0_rows = q0_rep.get("envelope", {}).get("data", {}).get("rows", [])
        v0_rec_dig_before = q0_rows[0]["record_digest"] if q0_rows else ""

        # 2. Negative: edit-in-place of v0 MUST refuse FPLINE-REF-108 EditNotSupersede (exit 3)!
        c108, r108, ms108 = _rpc(
            sock_path,
            cred,
            "meas.vintage.commit",
            {
                "point_id": "pt_01",
                "gas_day": "2026-01-15",
                "vintage": 0,
                "qty_mantissa": "99999999",
                "qty_scale": 2,
            },
        )
        ref108 = r108.get("envelope", {}).get("refusal") or {}
        ok108 = c108 == 3 and ref108.get("code") == "FPLINE-REF-108"
        emit_step(
            "neg_meas_edit_in_place_108",
            ok108,
            "refused",
            ms108,
            anchor_before=anc_v0,
            anchor_after=anc_v0,
            refusal={"code": str(ref108.get("code", "FPLINE-REF-108")), "title": str(ref108.get("title", "EditNotSupersede"))},
            fault={
                "class": "edit_in_place",
                "library": FAULT_LIB_DIGEST,
                "trial": 1,
                "control": "LedgerStore::validate_cell_meas_deltas" if ok108 else "missed",
            },
            reason=None if ok108 else f"c108={c108} ref={ref108}",
            exec_exit=c108,
            envelope=r108.get("envelope"),
        )

        # 3. Commit PPA v1 citing valid v0 witness -> leaves v0 byte-identical!
        c1, r1, ms1 = _rpc(
            sock_path,
            cred,
            "meas.vintage.commit",
            {
                "point_id": "pt_01",
                "gas_day": "2026-01-15",
                "vintage": 1,
                "qty_mantissa": "12545000",
                "qty_scale": 2,
                "correction_reason": "orifice_recalibration_ppa",
                "witness_seq": 1,
                "witness_digest": v0_batch_dig,
            },
        )
        anc_v1 = r1.get("envelope", {}).get("anchor")
        q1_code, q1_rep, _ = _rpc(
            sock_path,
            cred,
            "meas.vintage.query",
            {"point_id": "pt_01", "gas_day": "2026-01-15", "include_superseded": True},
        )
        q1_rows = q1_rep.get("envelope", {}).get("data", {}).get("rows", [])
        v0_after = next((row for row in q1_rows if row.get("vintage") == 0), None)
        v1_after = next((row for row in q1_rows if row.get("vintage") == 1), None)
        ok_ppa = (
            c1 == 0
            and q0_code == 0
            and q1_code == 0
            and v0_after is not None
            and v1_after is not None
            and v0_after.get("record_digest") == v0_rec_dig_before
            and v0_after.get("qty_mantissa") == "12500000"
            and v0_after.get("superseded_by") == 1
            and v1_after.get("qty_mantissa") == "12545000"
        )
        emit_step(
            "meas_ppa_v1_leaves_v0_byte_identical",
            ok_ppa,
            "accepted" if ok_ppa else "refused",
            ms1,
            anchor_before=anc_v0,
            anchor_after=anc_v1,
            reason=None if ok_ppa else f"c1={c1} v0_after={v0_after} v1_after={v1_after}",
            exec_exit=c1,
            envelope=r1.get("envelope"),
        )

        # 4. Negative: stale v0 witness (now superseded by v1) refuses with exit 6!
        cw, rw, msw = _rpc(
            sock_path,
            cred,
            "meas.vintage.commit",
            {
                "point_id": "pt_01",
                "gas_day": "2026-01-15",
                "vintage": 2,
                "qty_mantissa": "12590000",
                "qty_scale": 2,
                "witness_seq": 1,
                "witness_digest": v0_batch_dig,
                "witness_subject": "meas:pt_01:2026-01-15:v0",
            },
        )
        refw = rw.get("envelope", {}).get("refusal") or {}
        okw = cw == 6 and refw.get("code") == "FPLINE-REF-561"
        emit_step(
            "neg_meas_stale_witness_exit_6",
            okw,
            "refused",
            msw,
            anchor_before=anc_v1,
            anchor_after=anc_v1,
            refusal={"code": str(refw.get("code", "FPLINE-REF-561")), "title": str(refw.get("title", "StaleWitness"))},
            fault={
                "class": "stale_witness",
                "library": FAULT_LIB_DIGEST,
                "trial": 2,
                "control": "LedgerStore::validate_witnesses" if okw else "missed",
            },
            reason=None if okw else f"cw={cw} refw={refw}",
            exec_exit=cw,
            envelope=rw.get("envelope"),
        )

        # 5. Negative: second writer on CELL-MEAS refused and correction request lands in CELL-QUAR!
        c2w, r2w, ms2w = _rpc(
            sock_path,
            cred,
            "meas.vintage.commit",
            {
                "point_id": "pt_01",
                "gas_day": "2026-01-15",
                "vintage": 2,
                "qty_mantissa": "12600000",
                "qty_scale": 2,
                "writer_principal": "rogue-shadow-agent",
            },
        )
        ref2w = r2w.get("envelope", {}).get("refusal") or {}
        q_code, q_rep, _ = _rpc(sock_path, cred, "log.show", {"context": "CELL-QUAR"})
        quar_batches = q_rep.get("envelope", {}).get("data", {}).get("batches", [])
        ok2w = c2w == 7 and ref2w.get("code") == "FPLINE-REF-306" and q_code == 0 and len(quar_batches) >= 1
        emit_step(
            "neg_second_writer_routes_to_cell_quar",
            ok2w,
            "refused",
            ms2w,
            anchor_before=anc_v1,
            anchor_after=anc_v1,
            refusal={"code": str(ref2w.get("code", "FPLINE-REF-306")), "title": str(ref2w.get("title", "DuplicateWriter"))},
            fault={
                "class": "second_writer",
                "library": FAULT_LIB_DIGEST,
                "trial": 3,
                "control": "LedgerStore::append_quarantine_correction" if ok2w else "missed",
            },
            reason=None if ok2w else f"c2w={c2w} ref2w={ref2w} quar={len(quar_batches)}",
            exec_exit=c2w,
            envelope=r2w.get("envelope"),
        )

        # 6. Commit CELL-MEAS period close citing CLOSEPOL-STD-GAS-01 (reserves OB-CLOSE)
        cc, rc, msc = _rpc(
            sock_path,
            cred,
            "meas.close.commit",
            {
                "period": "2026-01",
                "close_policy_id": "CLOSEPOL-STD-GAS-01",
                "vintage": 1,
                "physical_status": "provisional",
                "evidence_status": "closed",
                "title_status": "closed",
                "tracker_status": "provisional",
                "settlement_status": "provisional",
                "imbalance_mantissa": "-1250",
                "imbalance_scale": 2,
                "correction_deadline": "2026-07-31",
            },
        )
        dc = rc.get("envelope", {}).get("data", {})
        anc_close = rc.get("envelope", {}).get("anchor")
        okc = cc == 0 and dc.get("close_policy_id") == "CLOSEPOL-STD-GAS-01"
        emit_step(
            "meas_period_close_commit",
            okc,
            "accepted" if okc else "refused",
            msc,
            anchor_before=anc_v1,
            anchor_after=anc_close,
            reason=None if okc else f"cc={cc} dc={dc}",
            exec_exit=cc,
            envelope=rc.get("envelope"),
        )

        # 7. Negative: plant-state delta on CELL-EP refused (601 SealedTruthAccess)
        cp, rp, msp = _rpc(
            sock_path,
            cred,
            "ep.root.publish",
            {"episode_id": "ep_0000000000000001", "delta_kind": "ep.plant_state"},
        )
        refp = rp.get("envelope", {}).get("refusal") or {}
        okp = cp == 7 and refp.get("code") == "FPLINE-REF-601"
        emit_step(
            "neg_ep_rejects_plant_state_601",
            okp,
            "refused",
            msp,
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc_close,
            anchor_after=anc_close,
            refusal={"code": str(refp.get("code", "FPLINE-REF-601")), "title": str(refp.get("title", "SealedTruthAccess"))},
            fault={
                "class": "plant_state_leak",
                "library": FAULT_LIB_DIGEST,
                "trial": 4,
                "control": "CellEpBoundaryLaw" if okp else "missed",
            },
            reason=None if okp else f"cp={cp} refp={refp}",
            exec_exit=cp,
            envelope=rp.get("envelope"),
        )

        # 8. Negative: unreceipted episode root refused (602)
        cu, ru, msu = _rpc(
            sock_path,
            cred,
            "ep.root.publish",
            {
                "episode_id": "ep_0000000000000001",
                "scorer_principal": "rogue-scorer",
                "scorer_receipt_id": "bad_id",
            },
        )
        refu = ru.get("envelope", {}).get("refusal") or {}
        oku = cu == 7 and refu.get("code") == "FPLINE-REF-602"
        emit_step(
            "neg_ep_requires_scorer_receipt_602",
            oku,
            "refused",
            msu,
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc_close,
            anchor_after=anc_close,
            refusal={"code": str(refu.get("code", "FPLINE-REF-602")), "title": str(refu.get("title", "AccessClassViolation"))},
            fault={
                "class": "unreceipted_episode_root",
                "library": FAULT_LIB_DIGEST,
                "trial": 5,
                "control": "CellEpBoundaryLaw" if oku else "missed",
            },
            reason=None if oku else f"cu={cu} refu={refu}",
            exec_exit=cu,
            envelope=ru.get("envelope"),
        )

        # 9. Publish valid CELL-EP episode root with fpline-scored rcpt_ + seed_commitment only (resolves OB-EP!)
        ce, re_rep, mse = _rpc(
            sock_path,
            cred,
            "ep.root.publish",
            {
                "episode_id": "ep_0000000000000001",
                "campaign_id": "cmp_0000000000000001",
                "scorer_principal": "fpline-scored",
                "scorer_receipt_id": "rcpt_0000000000000001",
                "seed_commitment": seed_commit_hex,
                "score_mantissa": "987654321",
                "score_scale": 6,
            },
        )
        de = re_rep.get("envelope", {}).get("data", {})
        anc_ep = re_rep.get("envelope", {}).get("anchor")
        proj_digest_orig = de.get("projection_digest", "")
        oke = ce == 0 and de.get("ob_ep_resolved") is True and bool(anc_ep)
        emit_step(
            "ep_root_publish_resolves_ob_ep",
            oke,
            "accepted" if oke else "refused",
            mse,
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc_close,
            anchor_after=anc_ep,
            reason=None if oke else f"ce={ce} de={de}",
            exec_exit=ce,
            envelope=re_rep.get("envelope"),
        )

        # 10. Negative: freshness-required query behind -> 540 ProjectionBehind (exit 4)
        c540, r540, ms540 = _rpc(
            sock_path,
            cred,
            "meas.vintage.query",
            {"require_seq": 999, "allow_older_cut": False},
        )
        ref540 = r540.get("envelope", {}).get("refusal") or {}
        ok540 = c540 == 4 and ref540.get("code") == "FPLINE-REF-540"
        emit_step(
            "neg_projection_behind_540",
            ok540,
            "refused",
            ms540,
            anchor_before=anc_ep,
            anchor_after=anc_ep,
            refusal={"code": str(ref540.get("code", "FPLINE-REF-540")), "title": str(ref540.get("title", "ProjectionBehind"))},
            fault={
                "class": "projection_behind",
                "library": FAULT_LIB_DIGEST,
                "trial": 6,
                "control": "ProjectionStore::check_read_gates" if ok540 else "missed",
            },
            reason=None if ok540 else f"c540={c540} ref540={ref540}",
            exec_exit=c540,
            envelope=r540.get("envelope"),
        )

        # 11. Wipe disposable projection checkpoint and rebuild TWICE across daemon restarts -> identical digests!
        _stop_daemon(proc)
        proc = None
        proj_dir = data_dir / "projection"

        rebuild_digests: list[str] = []
        t_reb = time.monotonic()
        for run_idx in range(2):
            if proj_dir.exists():
                shutil.rmtree(proj_dir)
            proc = _start_daemon(fplined_bin, data_dir, sock_path, cred_path)
            if not _wait_for_socket(sock_path, cred_path, proc, timeout=10.0):
                raise RuntimeError(f"fplined failed restart #{run_idx + 1}")
            cred = json.loads(cred_path.read_text(encoding="utf-8"))
            rc_rv, rep_rv, _ = _rpc(sock_path, cred, "replay.verify", {"anchor": anc_ep})
            rv_data = rep_rv.get("envelope", {}).get("data", {})
            if rc_rv != 0 or not rv_data.get("verified"):
                raise RuntimeError(f"replay.verify failed on rebuild #{run_idx + 1}: {rep_rv}")
            rebuild_digests.append(str(rv_data.get("projection_digest", "")))
            if run_idx == 0:
                _stop_daemon(proc)
                proc = None
        reb_ms = (time.monotonic() - t_reb) * 1000.0
        ok_reb = (
            len(rebuild_digests) == 2
            and rebuild_digests[0] == rebuild_digests[1]
            and rebuild_digests[0] == proj_digest_orig
            and len(rebuild_digests[0]) == 64
        )
        emit_step(
            "wipe_rebuild_twice_and_replay_verify",
            ok_reb,
            "accepted" if ok_reb else "refused",
            reb_ms,
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc_ep,
            anchor_after=anc_ep,
            reason=None if ok_reb else f"orig={proj_digest_orig} rebuilds={rebuild_digests}",
            exec_exit=0 if ok_reb else 1,
        )

        # 12. Verify log.verify, log.show, anchor.show, and obligation.list conservation over both new contexts!
        t_ver = time.monotonic()
        lv_m_code, lv_m_rep, _ = _rpc(sock_path, cred, "log.verify", {"context": "CELL-MEAS"})
        lv_e_code, lv_e_rep, _ = _rpc(sock_path, cred, "log.verify", {"context": "CELL-EP"})
        ls_m_code, ls_m_rep, _ = _rpc(sock_path, cred, "log.show", {"context": "CELL-MEAS"})
        ls_e_code, ls_e_rep, _ = _rpc(sock_path, cred, "log.show", {"context": "CELL-EP"})
        as_code, as_rep, _ = _rpc(sock_path, cred, "anchor.show", {"anchor": anc_ep})
        ob_code, ob_rep, _ = _rpc(sock_path, cred, "obligation.list", {"live": False})
        ver_ms = (time.monotonic() - t_ver) * 1000.0

        as_clear = as_rep.get("envelope", {}).get("data", {}).get("clear_heads", {})
        ob_data = ob_rep.get("envelope", {}).get("data", {})
        ob_items = ob_data.get("obligations", [])
        ob_ep_item = next((o for o in ob_items if o.get("id") == "ob-ep-ep_0000000000000001"), None)
        ob_close_item = next((o for o in ob_items if o.get("id") == "ob-close-2026-01"), None)

        ok_ver = (
            lv_m_code == 0
            and lv_m_rep.get("envelope", {}).get("data", {}).get("damage_class") == "healthy"
            and lv_e_code == 0
            and lv_e_rep.get("envelope", {}).get("data", {}).get("damage_class") == "healthy"
            and ls_m_code == 0
            and len(ls_m_rep.get("envelope", {}).get("data", {}).get("batches", [])) == 3
            and ls_e_code == 0
            and len(ls_e_rep.get("envelope", {}).get("data", {}).get("batches", [])) == 1
            and as_code == 0
            and as_clear.get("CELL-MEAS") == 3
            and as_clear.get("CELL-EP") == 1
            and ob_code == 0
            and ob_data.get("conservation_verified") is True
            and ob_ep_item is not None
            and ob_ep_item.get("status") == "committed"
            and ob_close_item is not None
            and ob_close_item.get("status") == "live"
        )
        emit_step(
            "log_verify_show_anchor_and_obligation_conservation",
            ok_ver,
            "accepted" if ok_ver else "refused",
            ver_ms,
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc_ep,
            anchor_after=anc_ep,
            reason=None if ok_ver else f"lv_m={lv_m_code} lv_e={lv_e_code} as={as_clear} ob_ep={ob_ep_item} ob_close={ob_close_item}",
            exec_exit=0 if ok_ver else 1,
            envelope=ob_rep.get("envelope"),
        )

        summary = writer.finish_and_write(out_log)
        print(json.dumps(summary, sort_keys=True))
        return 0 if summary["steps_fail"] == 0 else 1
    except Exception as exc:
        emit_step("unexpected_harness_error", False, "refused", 0.0, reason=str(exc), exec_exit=1)
        summary = writer.finish_and_write(out_log)
        print(json.dumps(summary, sort_keys=True))
        return 1
    finally:
        _stop_daemon(proc)
        shutil.rmtree(tmp_dir, ignore_errors=True)


def main() -> int:
    if len(sys.argv) != 4:
        sys.stderr.write("usage: contexts_meas_ep.py <repo_root> <fplined_bin> <out_log>\n")
        return 2
    return run_suite(sys.argv[1], sys.argv[2], sys.argv[3])


if __name__ == "__main__":
    raise SystemExit(main())
