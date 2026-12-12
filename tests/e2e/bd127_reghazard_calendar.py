#!/usr/bin/env python3
"""BD-127 E2E driver for RegHazard (rhz_) and the rate-event calendar.

Drives real built fplined (+ fpline CLI when FPLINE_BIN is provided) over a
live Unix domain socket, verifying:
1. BD-088 SYS-GAS-1/SYS-GAS-2/NBPL & synthetic company v0 RegHazard intervals
2. Scoped moratorium masking (M=1 on barred cause/party, M=0 on uncovered causes)
3. legal exposure show for §4 SubjectToRefundRange and §5 ProspectiveOnly
4. Negative 151 OrphanRight on settlement missing comeback pev_ (INV-TRF-04)
5. Negative 221 VintageUnspecified on multi-vintage query + explicit-policy replay
6. Negative 601 SealedTruthAccess on direct Gym sealed-law read
7. Deterministic anchored replay producing identical rhz_ digest
8. Validated FMT-TESTLOG-1 NDJSON (bead = BD-127, gate = null, stage = null)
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

FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd127.reghazard_calendar_faults.v1")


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
                if cred_path.read_text(encoding="utf-8").strip().endswith("}"):
                    return True
            except OSError:
                pass
        time.sleep(0.05)
    return False


def _start_daemon(fplined_bin: str, data_dir: Path, sock_path: Path, cred_path: Path) -> subprocess.Popen[bytes]:
    for p in (sock_path, cred_path):
        if p.exists():
            p.unlink()
    env = dict(os.environ)
    env["FPLINE_SESSION_SECRET"] = "22" * 32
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


def _rpc(
    sock_path: Path,
    cred: dict[str, Any],
    verb: str,
    args: dict[str, Any],
) -> tuple[int, dict[str, Any], float]:
    t0 = time.monotonic()
    req = {
        "credential_id": cred["credential_id"],
        "token": cred["token"],
        "audience": "fplined",
        "verb": verb,
        "args": args,
    }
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
    ms = (time.monotonic() - t0) * 1000.0
    raw = b"".join(chunks).decode("utf-8", errors="replace").strip()
    if not raw:
        return 5, {}, ms
    parsed = json.loads(raw)
    return int(parsed.get("exit", 0)), parsed.get("envelope", {}), ms


def _invoke_cli(
    fpline_bin: str,
    sock_path: Path,
    cred_path: Path,
    argv: list[str],
) -> tuple[int, dict[str, Any], float]:
    t0 = time.monotonic()
    cmd = [fpline_bin, *argv, "--socket", str(sock_path), "--credential-file", str(cred_path), "--json"]
    res = subprocess.run(cmd, capture_output=True, text=True, timeout=20.0)
    ms = (time.monotonic() - t0) * 1000.0
    out = res.stdout.strip()
    env = json.loads(out) if out.startswith("{") else {}
    return res.returncode, env, ms


def run_suite(repo_root: str, fplined_bin: str, fpline_bin: str, out_log: str) -> int:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    root = Path(repo_root)
    cal_path = root / "fixtures/tariff/reghazard/calendar_bd127.json"
    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else fplined_dig
    cal_dig = tl.blake3_file(str(cal_path))
    verbs_dig = tl.blake3_file(str(root / "crates/fpline-cli/catalog/verbs.toml"))
    lock_dig = tl.blake3_file(str(root / "franken-stack.lock"))
    git_label, commit_dig = tl.commit_digest(repo_root, [fplined_dig, cal_dig, verbs_dig, lock_dig])
    seed_commitment = tl.blake3_bytes(b"bd127.reghazard.gym_law.seed_commitment")

    start_inputs = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": cal_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": verbs_dig,
        "stack_lock": lock_dig,
    }
    if fpline_bin:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-127",
        repo_root=repo_root,
        script_path=str(root / "tests/e2e/bd127_reghazard_calendar.sh"),
        build_profile="debug",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    active_bin = "fpline" if fpline_bin else "fplined"
    active_dig = fpline_dig if fpline_bin else fplined_dig

    def emit_step(
        step: str,
        passed: bool,
        decision: str,
        elapsed_ms: float,
        *,
        argv: list[str],
        seed: dict[str, Any] | None = None,
        inputs: dict[str, str] | None = None,
        refusal: dict[str, str] | None = None,
        fault: dict[str, Any] | None = None,
        reason: str | None = None,
        anchor_before: str | None = None,
        anchor_after: str | None = None,
        exec_exit: int = 0,
        envelope: dict[str, Any] | None = None,
        inv_tag: str = "INV-TRF-04",
    ) -> None:
        step_inputs = dict(inputs or {})
        step_inputs["calendar"] = cal_dig
        if anchor_before:
            step_inputs["anchor_before"] = tl.blake3_bytes(anchor_before.encode("utf-8"))
        if anchor_after:
            step_inputs["anchor_after"] = tl.blake3_bytes(anchor_after.encode("utf-8"))
        exp_val = {"t": "bool", "v": True, "src": f"spec:BD-127:{inv_tag}"}
        obs_val = tl.capture_typed_value(passed)
        if envelope:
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
                "bin": active_bin,
                "bin_digest": active_dig,
                "argv": argv,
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

    tmp_dir = Path(tempfile.mkdtemp(prefix="bd127_", dir=_short_tmp_parent()))
    data_dir = tmp_dir / "data"
    sock_path = tmp_dir / "fplined.sock"
    cred_path = tmp_dir / "operator.cred.json"
    proc: subprocess.Popen[bytes] | None = None

    finished = False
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
                argv=["--role", "daemon"],
                reason=f"fplined failed to open Unix socket (exit={rc})",
                exec_exit=rc,
            )
            finished = True
            summary = writer.finish_and_write(out_log)
            print(json.dumps(summary, sort_keys=True))
            return 1

        cred = json.loads(cred_path.read_text(encoding="utf-8"))
        emit_step("boot_fplined_daemon", True, "accepted", boot_ms, argv=["--role", "daemon"], exec_exit=0)

        def call(cli_argv: list[str], verb: str, args: dict[str, Any]) -> tuple[int, dict[str, Any], float]:
            if fpline_bin:
                return _invoke_cli(fpline_bin, sock_path, cred_path, cli_argv)
            return _rpc(sock_path, cred, verb, args)

        # Fetch pinned anchor
        _, anc_env, _ = call(["anchor", "show"], "anchor.show", {})
        anc = anc_env.get("data", {}).get("anchor_id") or anc_env.get("anchor")

        # 1. SYS-GAS-1 (C000118) RegHazard interval + owner §4 intervention marker + screen-only inherited
        rc1, env1, ms1 = call(
            ["tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y", "--as-of", anc, "--as-effective", "2024-06-01"],
            "tariff.hazard.run",
            {"company_id": "C000118", "horizon": "5y", "as_of": anc, "as_effective": "2024-06-01"},
        )
        d1 = env1.get("data", {})
        markers1 = d1.get("owner_intervention_markers", [])
        ok1 = (
            rc1 == 0
            and str(d1.get("claim_id", "")).startswith("rhz_")
            and d1.get("evidence_class") == "Elicited"
            and d1.get("screen_only") is True
            and d1.get("inv_trf_04_verified") is True
            and float(d1.get("lambda_total_high", "0")) > float(d1.get("lambda_total_low", "0"))
            and len(markers1) == 1
            and markers1[0].get("counted_as_hazard_event") is False
            and markers1[0].get("censors_hazard_window") is True
        )
        emit_step(
            "tariff_hazard_run_sys_gas_1",
            ok1,
            "accepted" if ok1 else "refused",
            ms1,
            argv=["tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y"],
            anchor_before=anc,
            anchor_after=anc,
            reason=None if ok1 else f"rc1={rc1} d1={d1}",
            exec_exit=rc1,
            envelope=env1,
        )

        # 2. SYS-GAS-2 (C000581) scoped moratorium inside interval + NBPL post-comeback unmasked
        rc2, env2, ms2 = call(
            [
                "tariff", "hazard", "run", "--cid", "C000581", "--horizon", "5y",
                "--as-of", anc, "--as-effective", "2025-06-01", "--party", "party_settling_shipper_a",
            ],
            "tariff.hazard.run",
            {
                "company_id": "C000581",
                "horizon": "5y",
                "as_of": anc,
                "as_effective": "2025-06-01",
                "party": "party_settling_shipper_a",
            },
        )
        d2 = env2.get("data", {})
        bc2 = d2.get("by_cause", {})
        rc_nbpl, env_nbpl, _ = call(
            ["tariff", "hazard", "run", "--cid", "C000626", "--horizon", "5y", "--as-of", anc, "--as-effective", "2024-07-01"],
            "tariff.hazard.run",
            {"company_id": "C000626", "horizon": "5y", "as_of": anc, "as_effective": "2024-07-01"},
        )
        bc_nbpl = env_nbpl.get("data", {}).get("by_cause", {})
        ok2 = (
            rc2 == 0
            and bc2.get("shipper_complaint", {}).get("moratorium_mask_m") == 1
            and bc2.get("commission_action", {}).get("moratorium_mask_m") == 0
            and bc2.get("exogenous_regime_change", {}).get("moratorium_mask_m") == 0
            and rc_nbpl == 0
            and bc_nbpl.get("shipper_complaint", {}).get("moratorium_mask_m") == 0
        )
        emit_step(
            "tariff_hazard_run_sys_gas_2_and_nbpl_moratorium",
            ok2,
            "accepted" if ok2 else "refused",
            ms2,
            argv=["tariff", "hazard", "run", "--cid", "C000581", "--horizon", "5y"],
            anchor_before=anc,
            anchor_after=anc,
            reason=None if ok2 else f"rc2={rc2} bc2={bc2} bc_nbpl={bc_nbpl}",
            exec_exit=rc2,
            envelope=env2,
        )

        # 3. Synthetic gym company v0 actor-visible estimate + consolidated competing lineage
        rc3, env3, ms3 = call(
            [
                "tariff", "hazard", "run", "--cid", "C900001", "--horizon", "5y",
                "--as-of", anc, "--as-effective", "2027-06-01", "--gym", "--party", "party_alpha_shipper",
            ],
            "tariff.hazard.run",
            {
                "company_id": "C900001",
                "horizon": "5y",
                "as_of": anc,
                "as_effective": "2027-06-01",
                "gym": True,
                "party": "party_alpha_shipper",
            },
        )
        d3 = env3.get("data", {})
        comp3 = d3.get("competing_event_lineages", [])
        ok3 = (
            rc3 == 0
            and d3.get("synthetic_params") is True
            and d3.get("evidence_class") == "ModelledUncalibrated"
            and len(comp3) == 1
            and comp3[0].get("consolidated_reset_count") == 1
            and len(comp3[0].get("reported_orders", [])) == 2
            and d3.get("by_cause", {}).get("shipper_complaint", {}).get("moratorium_mask_m") == 1
            and d3.get("by_cause", {}).get("commission_action", {}).get("moratorium_mask_m") == 0
        )
        emit_step(
            "tariff_hazard_run_gym_actor_visible",
            ok3,
            "accepted" if ok3 else "refused",
            ms3,
            argv=["tariff", "hazard", "run", "--cid", "C900001", "--horizon", "5y", "--gym"],
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc,
            anchor_after=anc,
            reason=None if ok3 else f"rc3={rc3} d3={d3}",
            exec_exit=rc3,
            envelope=env3,
        )

        # 4. legal exposure show for §4 SubjectToRefundRange and §5 ProspectiveOnly
        rc4a, env4a, ms4 = call(
            ["legal", "exposure", "show", "lf_sys_gas_1_rp23_0001", "--as-of", anc],
            "legal.exposure.show",
            {"legal_fact_id": "lf_sys_gas_1_rp23_0001", "as_of": anc},
        )
        rc4b, env4b, _ = call(
            ["legal", "exposure", "show", "lf_rp16_299_sec5", "--as-of", anc],
            "legal.exposure.show",
            {"legal_fact_id": "lf_rp16_299_sec5", "as_of": anc},
        )
        d4a = env4a.get("data", {})
        d4b = env4b.get("data", {})
        ok4 = (
            rc4a == 0
            and d4a.get("retroactivity") == "subject_to_refund_with_interest"
            and d4a.get("exposure_low_cents") == "300000000"
            and d4a.get("exposure_high_cents") == "700000000"
            and rc4b == 0
            and d4b.get("retroactivity") == "prospective_only"
            and d4b.get("max_retroactive_refund_cents") == "0"
        )
        emit_step(
            "legal_exposure_show_sec4_and_sec5",
            ok4,
            "accepted" if ok4 else "refused",
            ms4,
            argv=["legal", "exposure", "show", "lf_sys_gas_1_rp23_0001"],
            anchor_before=anc,
            anchor_after=anc,
            reason=None if ok4 else f"rc4a={rc4a} d4a={d4a} rc4b={rc4b} d4b={d4b}",
            exec_exit=rc4a if rc4a != 0 else rc4b,
            envelope=env4a,
        )

        # 5. Negative: settlement without comeback pev_ refuses 151 OrphanRight at load (INV-TRF-04)
        bad_cal = json.loads(cal_path.read_text(encoding="utf-8"))
        for c in bad_cal["cases"]:
            if c["case_id"] == "RC-NBPL-RP18-0287":
                c["comeback_pev"] = None
        bad_cal_path = tmp_dir / "missing_comeback.json"
        bad_cal_raw = json.dumps(bad_cal, separators=(",", ":"))
        bad_cal_path.write_text(bad_cal_raw, encoding="utf-8")
        rc151, env151, ms151 = call(
            ["tariff", "hazard", "run", "--cid", "C000626", "--horizon", "5y", "--calendar-file", str(bad_cal_path)],
            "tariff.hazard.run",
            {"company_id": "C000626", "horizon": "5y", "calendar_json": bad_cal_raw},
        )
        ref151 = env151.get("refusal") or {}
        ok151 = rc151 == 3 and ref151.get("code") == "FPLINE-REF-151"
        emit_step(
            "neg_missing_comeback_refuses_151",
            ok151,
            "refused",
            ms151,
            argv=["tariff", "hazard", "run", "--cid", "C000626", "--horizon", "5y"],
            anchor_before=anc,
            anchor_after=anc,
            refusal={"code": str(ref151.get("code", "FPLINE-REF-151")), "title": str(ref151.get("title", "OrphanRight"))},
            fault={
                "class": "missing_settlement_comeback",
                "library": FAULT_LIB_DIGEST,
                "trial": 1,
                "control": "RateEventCalendar::insert_case" if ok151 else "missed",
            },
            reason=None if ok151 else f"rc151={rc151} ref151={ref151}",
            exec_exit=rc151,
            envelope=env151,
        )

        # 6. Negative: multi-vintage without policy -> 221 VintageUnspecified; replay with explicit policy succeeds!
        rc221, env221, ms221 = call(
            [
                "tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y",
                "--as-of", anc, "--vintages", "FY2025-v1,FY2025-v2",
            ],
            "tariff.hazard.run",
            {
                "company_id": "C000118",
                "horizon": "5y",
                "as_of": anc,
                "vintages": "FY2025-v1,FY2025-v2",
            },
        )
        ref221 = env221.get("refusal") or {}
        ok221 = rc221 == 3 and ref221.get("code") == "FPLINE-REF-221" and not env221.get("data", {}).get("claim_id")
        emit_step(
            "neg_multi_vintage_unspecified_221",
            ok221,
            "refused",
            ms221,
            argv=["tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y", "--vintages", "FY2025-v1,FY2025-v2"],
            anchor_before=anc,
            anchor_after=anc,
            refusal={"code": str(ref221.get("code", "FPLINE-REF-221")), "title": str(ref221.get("title", "VintageUnspecified"))},
            fault={
                "class": "multi_vintage_unspecified",
                "library": FAULT_LIB_DIGEST,
                "trial": 2,
                "control": "evaluate_reg_hazard" if ok221 else "missed",
            },
            reason=None if ok221 else f"rc221={rc221} ref221={ref221}",
            exec_exit=rc221,
            envelope=env221,
        )

        # Replay at same anchor with explicit policy -> succeeds and matches on second replay!
        rc_exp1, env_exp1, ms_exp = call(
            [
                "tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y",
                "--as-of", anc, "--vintages", "FY2025-v1,FY2025-v2", "--vintage-policy", "explicit:FY2025-v2",
            ],
            "tariff.hazard.run",
            {
                "company_id": "C000118",
                "horizon": "5y",
                "as_of": anc,
                "vintages": "FY2025-v1,FY2025-v2",
                "vintage_policy": "explicit:FY2025-v2",
            },
        )
        rc_exp2, env_exp2, _ = call(
            [
                "tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y",
                "--as-of", anc, "--vintages", "FY2025-v1,FY2025-v2", "--vintage-policy", "explicit:FY2025-v2",
            ],
            "tariff.hazard.run",
            {
                "company_id": "C000118",
                "horizon": "5y",
                "as_of": anc,
                "vintages": "FY2025-v1,FY2025-v2",
                "vintage_policy": "explicit:FY2025-v2",
            },
        )
        de1 = env_exp1.get("data", {})
        de2 = env_exp2.get("data", {})
        ok_exp = (
            rc_exp1 == 0
            and rc_exp2 == 0
            and de1.get("selected_filing_vintage") == "FY2025-v2"
            and de1.get("digest") == de2.get("digest")
            and de1.get("claim_id") == de2.get("claim_id")
        )
        emit_step(
            "replay_explicit_vintage_policy_deterministic",
            ok_exp,
            "accepted" if ok_exp else "refused",
            ms_exp,
            argv=["tariff", "hazard", "run", "--cid", "C000118", "--horizon", "5y", "--vintage-policy", "explicit:FY2025-v2"],
            anchor_before=anc,
            anchor_after=anc,
            reason=None if ok_exp else f"rc={rc_exp1}/{rc_exp2} de1={de1}",
            exec_exit=rc_exp1,
            envelope=env_exp1,
        )

        # 7. Negative: direct Gym sealed-law read refuses 601 SealedTruthAccess (exit 7) with zero sealed values!
        rc601, env601, ms601 = call(
            ["tariff", "hazard", "run", "--cid", "C900001", "--horizon", "5y", "--gym", "--sealed-law"],
            "tariff.hazard.run",
            {"company_id": "C900001", "horizon": "5y", "gym": True, "sealed_law": True},
        )
        ref601 = env601.get("refusal") or {}
        ok601 = rc601 == 7 and ref601.get("code") == "FPLINE-REF-601" and not env601.get("data", {}).get("lambda_total_low")
        emit_step(
            "neg_gym_sealed_law_refuses_601",
            ok601,
            "refused",
            ms601,
            argv=["tariff", "hazard", "run", "--cid", "C900001", "--horizon", "5y", "--gym", "--sealed-law"],
            seed={"kind": "commitment", "value": seed_commitment},
            anchor_before=anc,
            anchor_after=anc,
            refusal={"code": str(ref601.get("code", "FPLINE-REF-601")), "title": str(ref601.get("title", "SealedTruthAccess"))},
            fault={
                "class": "sealed_law_direct_read",
                "library": FAULT_LIB_DIGEST,
                "trial": 3,
                "control": "evaluate_reg_hazard" if ok601 else "missed",
            },
            reason=None if ok601 else f"rc601={rc601} ref601={ref601}",
            exec_exit=rc601,
            envelope=env601,
        )

        finished = True
        summary = writer.finish_and_write(out_log)
        print(json.dumps(summary, sort_keys=True))
        return 0 if summary["steps_fail"] == 0 else 1
    except Exception as exc:
        if not finished:
            emit_step("unexpected_harness_error", False, "refused", 0.0, argv=[], reason=str(exc), exec_exit=1)
            summary = writer.finish_and_write(out_log)
            print(json.dumps(summary, sort_keys=True))
            return 1
        raise
    finally:
        _stop_daemon(proc)
        shutil.rmtree(tmp_dir, ignore_errors=True)


def main() -> int:
    if len(sys.argv) != 5:
        sys.stderr.write("usage: bd127_reghazard_calendar.py <repo_root> <fplined_bin> <fpline_bin_or_empty> <out_log>\n")
        return 2
    return run_suite(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4])


if __name__ == "__main__":
    raise SystemExit(main())
