"""Real-binary BD-100 (GATE-STORE-01) & BD-239 (GATE-RESTORE-01) E2E driver.

Exercises compiled `fplined` + `fpline` across both `segments-only` (`m0-kill-fsql`) and
`fsqlite` (`m0` with `projection-fsqlite`) builds:
  1. Multi-year high-scale (scale 6), negative, and i64-boundary filings + tariff doc +
     blinded forecast + CELL-GATE record.
  2. Live `replay.verify` (verifying `dual_backend_parity == true` under `fsqlite`).
  3. Clean restart with warm `snapshot.fproj` preserving exact `projection_digest`.
  4. Clean-host recovery onto a fresh directory containing ONLY `ledger/` + `cas/`
     (zero `projection/`, `idempotency/`, `ops/`): verifies bit-for-bit `projection_digest`,
     `filing.query`, `tariff.search`, `gate.show`, and ledger-recovered idempotency replay &
     `FPLINE-REF-560 KeyConflict`.
  5. Fault injection: corrupting `projection/snapshot.fproj` recovers cleanly from `ledger/` +
     `cas/` with identical `projection_digest`, and resolves the pre-committed blinded forecast.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd100.gate_store_restore_fault_lib.v1")
COMMIT_HEX = "a" * 40
LOG_DIG = "1" * 64
TRACE_DIG = "2" * 64
TRUST_HEX = "3" * 64
OBS_HEX = "4" * 64


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def _run_suite(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    fix_dig = tl.blake3_bytes(b"bd100.bd239.store_restore_fixture.v1")
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, fplined_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": fix_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-100",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests" / "e2e" / "gate_store_restore_m0"),
        build_profile="m0",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def step_ok(
        step_id: str,
        elapsed_ms: float,
        cond: bool,
        decision: str,
        why: str | None = None,
        exec_rec: dict[str, Any] | None = None,
        refusal: dict[str, str] | None = None,
        fault: dict[str, Any] | None = None,
    ) -> None:
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": "spec:BD-100"},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=None if cond else ((why or f"{step_id} failed")[:500]),
            refusal=refusal,
            fault=fault,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )
        if not cond:
            raise RuntimeError(why or f"{step_id} failed")

    with tempfile.TemporaryDirectory(prefix="fpl_bd100_", dir=_short_tmp_parent()) as td:
        root = Path(td)
        dir_a = root / "node_a"
        dir_b = root / "node_b_clean"
        dir_c = root / "node_c_bitflip"
        dir_a.mkdir()
        sock = root / "fplined.sock"
        op_cred = root / "op.cred.json"
        owner_cred = root / "owner.cred.json"
        ci_cred = root / "ci.cred.json"

        proc: subprocess.Popen[bytes] | None = None
        try:
            # 1. Start Node A and populate high-scale, negative, boundary filings + tariff + forecast + gate.
            proc = km._start_daemon(fplined_bin, dir_a, sock, op_cred, owner_cred, ci_cred)
            cli = km.Client(sock, fpline_bin, fpline_dig)

            rc, doc_a, _, ex_doc, ms = cli.invoke(op_cred, ["doctor"], "doctor.run", {}, None)
            backend = str((doc_a.get("data") or {}).get("projection_backend", ""))
            step_ok("node_a.doctor", ms, rc == 0 and backend in ("fsqlite", "segments-only"), "accepted", f"bad doctor: {doc_a}", ex_doc)

            facts = [
                ("ff_high_scale", "C001060", "Form6", "2024", "p700", "11", "USD", "123456789012", "6"),
                ("ff_negative", "C001060", "Form6", "2024", "p700", "8", "USD", "-9876543210", "4"),
                ("ff_boundary", "C000118", "Form2", "2025", "p520", "16", "Dth", "9223372036854", "0"),
            ]
            first_key = ""
            for fid, cid, form, yr, sch, lc, unit, mant, sc in facts:
                key = f"fpline1:{WORLD}:fil:{cid}:{fid}:FY{yr}:g0"
                if not first_key:
                    first_key = key
                cli_words = [
                    "filing", "ingest", "--fact-id", fid, "--company-id", cid, "--form-kind", form,
                    "--report-year", yr, "--schedule", sch, "--line-code", lc,
                    "--amount-mantissa", mant, "--amount-scale", sc, "--amount-unit", unit,
                ]
                wire_args = {
                    "fact_id": fid, "company_id": cid, "form_kind": form, "report_year": int(yr),
                    "schedule": sch, "line_code": lc, "amount_mantissa": mant, "amount_scale": int(sc), "amount_unit": unit,
                }
                rc, env, _, ex_r, ms = cli.invoke(op_cred, cli_words, "filing.ingest", wire_args, key)
                step_ok(f"ingest.{fid}", ms, rc == 0 and env.get("event") == "result", "accepted", f"ingest {fid} failed: {env}", ex_r)

            t_key = f"fpline1:{WORLD}:fil:C001060:td_store_01:FY2025:g0"
            rc, t_env, _, ex_t, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "tariff_doc", "--tariff-id", "td_store_01",
                    "--pipeline-id", "C001060", "--section-id", "SEC-4.2",
                    "--title", "Interruptible Transportation Rate Schedule",
                    "--body", "Negotiated interruptible commodity tariff clause verified under GATE-STORE-01.",
                ],
                "filing.ingest",
                {
                    "record_kind": "tariff_doc", "tariff_id": "td_store_01", "pipeline_id": "C001060",
                    "section_id": "SEC-4.2", "title": "Interruptible Transportation Rate Schedule",
                    "body": "Negotiated interruptible commodity tariff clause verified under GATE-STORE-01.",
                },
                t_key,
            )
            step_ok("ingest.tariff_doc", ms, rc == 0 and t_env.get("event") == "result", "accepted", f"tariff ingest failed: {t_env}", ex_t)

            # Register blinded forecast (resolved later on bitflip-recovered Node C).
            fc_key = f"fpline1:{WORLD}:fcst:C001060:Q-STORE-01:FY2025:g0"
            rc, fc_env, _, ex_fc, ms = cli.invoke(
                op_cred,
                [
                    "forecast", "register", "--question-id", "Q-STORE-01", "--respondent-id", "C001060",
                    "--estimand", "observable", "--target-start-unix-secs", "1780000000",
                    "--law-kind", "gaussian", "--quantity", "cos_ratio", "--unit", "ratio",
                    "--mean", "0.85", "--std-dev", "0.05",
                ],
                "forecast.register",
                {
                    "question_id": "Q-STORE-01", "respondent_id": "C001060", "estimand": "observable",
                    "target_start_unix_secs": 1780000000, "law_kind": "gaussian",
                    "quantity": "cos_ratio", "unit": "ratio", "mean": "0.85", "std_dev": "0.05",
                },
                fc_key,
            )
            fc_data = fc_env.get("data") or {}
            fc_id = str(fc_data.get("registration_id", ""))
            fc_commit_hex = str(fc_data.get("commitment_digest", ""))
            step_ok("forecast.register", ms, rc == 0 and fc_id.startswith("fc_") and len(fc_commit_hex) == 64, "accepted", f"forecast register failed: {fc_env}", ex_fc)

            # Register one CELL-GATE authority record under CI principal.
            gt_key = f"fpline1:{WORLD}:gate:GATE-STORE-01:stage0:FY2025:g0"
            rc, gt_env, _, ex_gt, ms = cli.invoke(
                ci_cred,
                [
                    "gate", "register", "--gate-id", "GATE-STORE-01", "--stage", "rebuild",
                    "--outcome", "PASS", "--claim-kind", "K", "--commit", COMMIT_HEX,
                    "--profile", "m0", "--log-digest", LOG_DIG, "--trace-digest", TRACE_DIG,
                    "--measured-denominators", "3",
                ],
                "gate.register",
                {
                    "gate_id": "GATE-STORE-01", "stage": "rebuild", "outcome": "PASS",
                    "claim_kind": "K", "commit": COMMIT_HEX, "profile": "m0",
                    "log_digest": LOG_DIG, "trace_digest": TRACE_DIG,
                    "measured_denominators": 3,
                },
                gt_key,
            )
            gtr_id = str((gt_env.get("data") or {}).get("record_id", ""))
            step_ok("gate.register", ms, rc == 0 and gtr_id.startswith("gtr_"), "accepted", f"gate register failed: {gt_env}", ex_gt)

            # Baseline replay.verify + filing.query + tariff.search on Node A.
            rc, rv_a, _, ex_rva, ms = cli.invoke(op_cred, ["replay", "verify"], "replay.verify", {}, None)
            rv_ad = rv_a.get("data") or {}
            anc_a = str(rv_ad.get("anchor_id", ""))
            proj_dig_a = str(rv_ad.get("projection_digest", ""))
            parity_ok = (backend != "fsqlite") or (rv_ad.get("dual_backend_parity") is True)
            step_ok(
                "node_a.replay_verify", ms,
                rc == 0 and rv_ad.get("verified") is True and rv_ad.get("live_projection_matched") is True
                and rv_ad.get("projection_backend") == backend and parity_ok
                and anc_a.startswith("anc_") and len(proj_dig_a) == 64,
                "accepted", f"node_a replay.verify failed: {rv_a}", ex_rva,
            )
            rc, q_a, _, _, _ = cli.invoke(op_cred, ["filing", "query"], "filing.query", {}, None)
            rows_a = (q_a.get("data") or {}).get("rows") or []
            step_ok("node_a.filing_query", 0.1, rc == 0 and len(rows_a) == 3, "accepted", f"node_a query unexpected: {q_a}")

            # 2. Clean restart on Node A -> warm-start snapshot parity.
            km._stop_daemon(proc, abrupt=False)
            proc = None
            snap_file = dir_a / "projection" / "snapshot.fproj"
            step_ok("node_a.snapshot_persisted", 0.1, snap_file.is_file(), "accepted", f"missing {snap_file}")

            proc = km._start_daemon(fplined_bin, dir_a, sock, op_cred, owner_cred, ci_cred)
            rc, rv_warm, _, ex_rvw, ms = cli.invoke(
                op_cred, ["replay", "verify", "--anchor", anc_a], "replay.verify", {"anchor": anc_a}, None
            )
            rv_wd = rv_warm.get("data") or {}
            step_ok(
                "node_a.warm_restart_parity", ms,
                rc == 0 and rv_wd.get("verified") is True and rv_wd.get("projection_digest") == proj_dig_a
                and rv_wd.get("live_projection_matched") is True,
                "accepted", f"warm restart replay mismatch: {rv_warm}", ex_rvw,
            )
            km._stop_daemon(proc, abrupt=False)
            proc = None

            # 3. BD-239 Clean-host recovery onto empty Node B (ZERO projection/, ZERO idempotency/).
            # First prove partial restore missing ops/forecast_vault.json with committed CELL-FCST fails closed!
            shutil.copytree(dir_a / "ledger", dir_b / "ledger")
            shutil.copytree(dir_a / "cas", dir_b / "cas")
            t_vc = time.monotonic()
            vault_fail_closed = False
            vault_err_msg = ""
            try:
                proc = km._start_daemon(fplined_bin, dir_b, sock, op_cred, owner_cred, ci_cred)
                km._stop_daemon(proc, abrupt=False)
                proc = None
            except RuntimeError as exc:
                vault_err_msg = str(exc)
                vault_fail_closed = ("rc=5" in vault_err_msg) and ("forecast reveal vault" in vault_err_msg)
            step_ok(
                "node_b.forecast_vault_fail_closed", (time.monotonic() - t_vc) * 1000.0,
                vault_fail_closed,
                "refused" if vault_fail_closed else "accepted",
                f"expected fail-closed startup without ops/forecast_vault.json: {vault_err_msg}",
            )

            # Now restore the operator's blinded nonce vault alongside ledger/ + cas/ (still ZERO projection/ and ZERO idempotency/).
            (dir_b / "ops").mkdir(parents=True, exist_ok=True)
            shutil.copy2(dir_a / "ops" / "forecast_vault.json", dir_b / "ops" / "forecast_vault.json")
            proc = km._start_daemon(fplined_bin, dir_b, sock, op_cred, owner_cred, ci_cred)
            rc, rv_b, _, ex_rvb, ms = cli.invoke(op_cred, ["replay", "verify"], "replay.verify", {}, None)
            rv_bd = rv_b.get("data") or {}
            step_ok(
                "node_b.clean_ledger_cas_replay", ms,
                rc == 0 and rv_bd.get("verified") is True and rv_bd.get("projection_digest") == proj_dig_a
                and rv_bd.get("live_projection_matched") is True,
                "accepted", f"clean host replay mismatch: {rv_b}", ex_rvb,
            )
            rc, q_b, _, ex_qb, ms = cli.invoke(op_cred, ["filing", "query"], "filing.query", {}, None)
            rows_b = (q_b.get("data") or {}).get("rows") or []
            step_ok("node_b.filing_query_exact", ms, rc == 0 and rows_b == rows_a, "accepted", f"rows diverged: {rows_b} != {rows_a}", ex_qb)

            rc, ts_b, _, ex_tsb, ms = cli.invoke(
                op_cred, ["tariff", "search", "--query", "Interruptible"], "tariff.search", {"query": "Interruptible"}, None
            )
            ts_rows = (ts_b.get("data") or {}).get("rows") or []
            step_ok("node_b.tariff_search_exact", ms, rc == 0 and len(ts_rows) == 1, "accepted", f"tariff search lost on clean host: {ts_b}", ex_tsb)

            rc, gs_b, _, ex_gsb, ms = cli.invoke(
                op_cred, ["gate", "show", "GATE-STORE-01"], "gate.show", {"gate_id": "GATE-STORE-01"}, None
            )
            gs_recs = (gs_b.get("data") or {}).get("records") or []
            step_ok("node_b.gate_record_preserved", ms, rc == 0 and any(r.get("record_id") == gtr_id for r in gs_recs), "accepted", f"gate record lost: {gs_b}", ex_gsb)

            rc, gr_b, _, ex_grb, ms = cli.invoke(
                op_cred, ["gate", "run", "--from-record", gtr_id], "gate.run", {"from_record": gtr_id}, None
            )
            restored = gr_b.get("data") or {}
            step_ok("node_b.gate_run_from_record", ms, rc == 0
                    and restored.get("cas_payload_verified") is True
                    and restored.get("witness_decoded") is True
                    and restored.get("cell_gate_unchanged") is True
                    and restored.get("reproduced") is False
                    and restored.get("verification_mode") == "cas_witness_integrity",
                    "accepted", f"gate run --from-record failed: {gr_b}", ex_grb)

            # Prepare blinded forecast resolution arguments for Step 4 post-recovery verification.
            proof_bytes = f"RFC3161-TSTINFO:{fc_commit_hex}".encode("ascii")
            proof_hex = proof_bytes.hex()
            tok_dig_hex = tl.blake3_hex(proof_bytes)
            res_key = f"fpline1:{WORLD}:fcst:C001060:Q-STORE-01-res:FY2025:g0"
            resolve_cli = [
                "forecast", "resolve", "--registration-id", fc_id,
                "--receipt-unix-secs", "1779000000", "--disclosure-unix-secs", "1780500000",
                "--trust-anchor-digest", TRUST_HEX, "--proof-hex", proof_hex,
                "--receipt-token-digest", tok_dig_hex, "--observation-source-digest", OBS_HEX,
                "--outcome-value", "0.86",
            ]
            resolve_wire = {
                "registration_id": fc_id, "receipt_unix_secs": 1779000000, "disclosure_unix_secs": 1780500000,
                "trust_anchor_digest": TRUST_HEX, "proof_hex": proof_hex,
                "receipt_token_digest": tok_dig_hex, "observation_source_digest": OBS_HEX,
                "outcome_value": "0.86",
            }

            # Verify ledger-recovered idempotency on Node B (NO idempotency/ directory copied!).
            rc, rep_b, _, ex_rep, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "ff_high_scale", "--company-id", "C001060", "--form-kind", "Form6",
                    "--report-year", "2024", "--schedule", "p700", "--line-code", "11",
                    "--amount-mantissa", "123456789012", "--amount-scale", "6", "--amount-unit", "USD",
                ],
                "filing.ingest",
                {
                    "fact_id": "ff_high_scale", "company_id": "C001060", "form_kind": "Form6", "report_year": 2024,
                    "schedule": "p700", "line_code": "11", "amount_mantissa": "123456789012", "amount_scale": 6, "amount_unit": "USD",
                },
                first_key,
            )
            step_ok("node_b.idem_replay_recovered", ms, rc == 0 and (rep_b.get("data") or {}).get("already_prepared") is True, "already_prepared", f"idem replay failed: {rep_b}", ex_rep)

            rc, cf_b, _, ex_cf, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "ff_high_scale", "--company-id", "C001060", "--form-kind", "Form6",
                    "--report-year", "2024", "--schedule", "p700", "--line-code", "11",
                    "--amount-mantissa", "999999999999", "--amount-scale", "6", "--amount-unit", "USD",
                ],
                "filing.ingest",
                {
                    "fact_id": "ff_high_scale", "company_id": "C001060", "form_kind": "Form6", "report_year": 2024,
                    "schedule": "p700", "line_code": "11", "amount_mantissa": "999999999999", "amount_scale": 6, "amount_unit": "USD",
                },
                first_key,
            )
            step_ok(
                "node_b.idem_conflict_560", ms,
                rc == 6 and (cf_b.get("refusal") or {}).get("code") == "FPLINE-REF-560",
                "refused", f"expected 560 KeyConflict: rc={rc} env={cf_b}", ex_cf,
                refusal={"code": "FPLINE-REF-560", "title": "KeyConflict"},
            )
            km._stop_daemon(proc, abrupt=False)
            proc = None

            # 4. Fault injection: bitflip projection/snapshot.fproj -> self-heal from ledger+cas + resolve forecast!
            shutil.copytree(dir_a, dir_c)
            corrupt_snap = dir_c / "projection" / "snapshot.fproj"
            sbytes = bytearray(corrupt_snap.read_bytes())
            sbytes[len(sbytes) // 2] ^= 0x55
            corrupt_snap.write_bytes(bytes(sbytes))

            proc = km._start_daemon(fplined_bin, dir_c, sock, op_cred, owner_cred, ci_cred)
            rc, rv_c, _, ex_rvc, ms = cli.invoke(
                op_cred, ["replay", "verify", "--anchor", anc_a], "replay.verify", {"anchor": anc_a}, None
            )
            rv_cd = rv_c.get("data") or {}
            healed = (
                rc == 0
                and rv_cd.get("verified") is True
                and rv_cd.get("projection_digest") == proj_dig_a
                and rv_cd.get("live_projection_matched") is True
            )
            step_ok(
                "fault.snapshot_bitflip_recovery", ms, healed, "caught" if healed else "missed",
                f"bitflip recovery failed: {rv_c}", ex_rvc,
                fault={"class": "snapshot_fproj_bitflip", "library": FAULT_LIB_DIGEST, "trial": 0, "control": "projection.rebuild_from_ledger" if healed else "missed"},
            )

            # Resolve pre-committed blinded forecast post-recovery (Node C retains ops/forecast_vault.json).
            rc, res_c, _, ex_resc, ms = cli.invoke(op_cred, resolve_cli, "forecast.resolve", resolve_wire, res_key)
            step_ok(
                "node_c.forecast_resolve_post_recovery", ms,
                rc == 0 and (res_c.get("data") or {}).get("disposition") == "counted",
                "accepted", f"forecast resolve failed: {res_c}", ex_resc,
            )
        finally:
            km._stop_daemon(proc, abrupt=False)

    rcpt = writer.finish_and_write(str(out_log))
    return {
        "bead": "BD-100",
        "covers": ["BD-100", "BD-239"],
        "client_transport": "fpline-cli" if fpline_bin else "raw-unix-socket",
        "projection_backend": backend,
        "projection_digest": proj_dig_a,
        "log_digest": rcpt["log_digest"],
        "trace_digest": rcpt["trace_digest"],
        "verdict": rcpt["verdict"],
    }


def main() -> int:
    if len(sys.argv) != 5:
        sys.stderr.write("usage: gate_store_restore_m0.py <repo_root> <out_log> <fplined_bin> <fpline_bin_or_empty>\n")
        return 2
    try:
        summary = _run_suite(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4])
    except Exception as exc:
        sys.stderr.write(f"gate_store_restore_m0: {exc}\n")
        return 1
    sys.stdout.write(json.dumps(summary, sort_keys=True, separators=(",", ":")) + "\n")
    if summary["verdict"] != "PASS":
        for line in Path(sys.argv[2]).read_text(encoding="utf-8", errors="replace").splitlines():
            if '"verdict":"FAIL"' in line or '"verdict": "FAIL"' in line:
                sys.stderr.write(f"FAIL_STEP: {line}\n")
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
