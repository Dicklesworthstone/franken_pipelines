"""BD-040 (GATE-CORE-01) PO-CORE-01..04 fpline.testlog/1 E2E driver."""

import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import testlog_v1 as tl

REPO_ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
PROBE_BIN = Path(os.environ["FPLINE_E2E_PROBE_BIN"]).resolve()
LOG_PATH = Path(os.environ["FPLINE_E2E_LOG_PATH"])
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

GATE_ID = "GATE-CORE-01"
STAGE_ID = "GATE-CORE-01/M0"
EXPECTED_SRC = "gate_row:GATE-CORE-01"
BUILD_PROFILE = "library-contract"
PIT_TOL_ID = "TOL-CAL-PIT-1E14"
os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "none")


def counts_val(total: int, passed: int, failed: int, not_run: int = 0) -> dict:
    return {
        "t": "counts",
        "n": str(int(total)),
        "pass": str(int(passed)),
        "fail": str(int(failed)),
        "not_run": str(int(not_run)),
    }


def refusal_rec(code_num: int, title: str) -> dict:
    return {
        "code": f"FPLINE-REF-{code_num}",
        "title": title,
    }


def f64_val(val: float) -> dict:
    num = 0.0 if float(val) == 0.0 else float(val)
    return {
        "t": "f64",
        "v": f"{num:.17g}",
        "bits": struct.pack(">d", num).hex(),
    }


def main() -> int:
    probe_digest = tl.blake3_file(str(PROBE_BIN))
    stack_lock_digest = tl.blake3_file(str(REPO_ROOT / "franken-stack.lock"))
    transforms_digest = tl.blake3_file(str(REPO_ROOT / "registries/transforms.toml"))
    e02_bytes = (REPO_ROOT / "planning/review/R5-sims/P2/e02_support_coverage.out").read_bytes()
    e03_bytes = (REPO_ROOT / "planning/review/R5-sims/P2/e03_calibration_transport.out").read_bytes()
    fixtures_digest = tl.blake3_bytes(e02_bytes + b"\0" + e03_bytes)
    default_gen_digest = tl.blake3_bytes(b"fpline.bd040.splitmix64.v1")

    probe_args = ["--exact", "bd040_gate_core_01_compiled_probe", "--ignored", "--nocapture"]
    t0 = time.monotonic_ns()
    proc = subprocess.run(
        [str(PROBE_BIN), *probe_args],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        timeout=180,
    )
    elapsed_ms = (time.monotonic_ns() - t0) / 1e6

    probe_data = None
    for line in proc.stdout.splitlines():
        if line.startswith("BD040_PROBE_JSON:"):
            try:
                probe_data = json.loads(line.split("BD040_PROBE_JSON:", 1)[1])
            except Exception:
                probe_data = None
            break

    probe_ok = proc.returncode == 0 and isinstance(probe_data, dict)
    gen_digest = (
        probe_data["generator_digest"]
        if probe_ok and isinstance(probe_data.get("generator_digest"), str)
        else default_gen_digest
    )

    input_pins = {
        "bin:gate_core_01": probe_digest,
        "fixtures": fixtures_digest,
        "generator": gen_digest,
        "registry": transforms_digest,
        "stack_lock": stack_lock_digest,
    }
    git_label, commit_dig = tl.commit_digest(str(REPO_ROOT), list(input_pins.values()))
    input_pins["commit"] = commit_dig

    sig = -proc.returncode if proc.returncode < 0 else None
    probe_exec = {
        "bin": "gate_core_01",
        "bin_digest": probe_digest,
        "argv": ["gate_core_01", *probe_args],
        "env": tl.allowlisted_env(),
        "exit": proc.returncode if sig is None else None,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }

    writer = tl.TestlogWriter(
        bead="BD-040",
        repo_root=str(REPO_ROOT),
        script_path=SCRIPT_PATH,
        build_profile=BUILD_PROFILE,
        start_inputs=input_pins,
        git_label=git_label,
    )

    def emit_step(
        step: str,
        ok: bool,
        expected: dict,
        observed: dict,
        *,
        cmp_op: str = "eq",
        tolerance_id: str | None = None,
        decision: str = "measured",
        reason: str | None = None,
        seed=None,
        refusal=None,
        exec_rec=None,
        dt: float = 0.05,
    ) -> None:
        writer.emit(
            step=step,
            gate=GATE_ID,
            stage=STAGE_ID,
            seed=seed,
            inputs=input_pins,
            expected=expected | {"src": EXPECTED_SRC},
            observed=observed,
            cmp_op=cmp_op,
            tolerance_id=tolerance_id,
            verdict="PASS" if ok else "FAIL",
            decision=decision,
            reason=None if ok else (reason or f"{step} failed"),
            refusal=refusal,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=dt,
        )

    # PO-CORE-01: 23 batch steps po1.nl.1 .. po1.nl.23 (PR1: 0 applicable DAGs MUST FAIL).
    dags_generated = int(probe_data.get("dags_generated", 0)) if probe_ok else 0
    nl_app = probe_data.get("nl_applicable", [0] * 23) if probe_ok else [0] * 23
    nl_vio = probe_data.get("nl_violations", [0] * 23) if probe_ok else [0] * 23
    range_hi = str(max(0, dags_generated - 1)) if dags_generated > 0 else "99999"

    for rule_idx in range(23):
        app = int(nl_app[rule_idx]) if rule_idx < len(nl_app) else 0
        vio = int(nl_vio[rule_idx]) if rule_idx < len(nl_vio) else 0
        ok = probe_ok and dags_generated >= 100_000 and app > 0 and vio == 0
        emit_step(
            f"po1.nl.{rule_idx + 1}",
            ok,
            {"t": "int", "v": "0"},
            counts_val(app, max(0, app - vio), vio),
            decision="accepted" if ok else "refused",
            reason=f"NL-{rule_idx + 1} applicable={app} violations={vio} dags={dags_generated}",
            seed={"kind": "generator", "value": "0", "range": {"lo": "0", "hi": range_hi}},
            exec_rec=probe_exec if rule_idx == 0 else None,
            dt=elapsed_ms if rule_idx == 0 else 0.01,
        )

    # Emit one individual record per violating DAG seed if any occurred.
    for pair in (probe_data.get("first_violating_seeds", []) if probe_ok else []):
        if isinstance(pair, list) and len(pair) == 2:
            r_num, v_seed = int(pair[0]), int(pair[1])
            emit_step(
                f"po1.nl.{r_num}.violation",
                False,
                {"t": "bool", "v": True},
                {"t": "bool", "v": False},
                decision="refused",
                reason=f"NL-{r_num} violation on seed {v_seed}",
                seed={"kind": "generator", "value": str(v_seed)},
            )

    # Mandatory planted chains.
    planted_ok = (
        probe_ok
        and bool(probe_data.get("planted_reported_ok"))
        and bool(probe_data.get("planted_assumed_ok"))
        and bool(probe_data.get("planted_failed_cal_ok"))
    )
    emit_step(
        "po1.planted_chains",
        planted_ok,
        {"t": "bool", "v": True},
        {"t": "bool", "v": planted_ok},
        decision="accepted" if planted_ok else "refused",
        reason="mandatory planted laundering chains failed",
    )

    # PO-CORE-02: canary export fuzz + real-pipeline naming refusal 346.
    po2_n = int(probe_data.get("po2_lineages", 0)) if probe_ok else 0
    po2_leaks = int(probe_data.get("po2_canary_leaks", 0)) if probe_ok else 0
    po2_fuzz_ok = (
        probe_ok
        and po2_n >= 5_000
        and po2_leaks == 0
        and bool(probe_data.get("po2_taint_monotone_ok"))
        and bool(probe_data.get("po2_ceii_382_ok"))
        and bool(probe_data.get("po2_declassify_384_ok"))
        and bool(probe_data.get("po2_detector_ok"))
    )
    emit_step(
        "po2.export.canary_fuzz",
        po2_fuzz_ok,
        {"t": "int", "v": "0"},
        counts_val(po2_n, max(0, po2_n - po2_leaks), po2_leaks),
        decision="accepted" if po2_fuzz_ok else "refused",
        reason=f"canary export fuzz leaks={po2_leaks} lineages={po2_n}",
        seed={"kind": "generator", "value": "0", "range": {"lo": "0", "hi": "4999"}},
    )

    po2_name_ok = probe_ok and bool(probe_data.get("po2_naming_346_ok"))
    emit_step(
        "po2.export.real_pipeline_naming",
        po2_name_ok,
        {"t": "str", "v": "FPLINE-REF-346"},
        {"t": "str", "v": "FPLINE-REF-346" if po2_name_ok else "missing"},
        decision="refused",
        reason="public real-pipeline naming did not return FPLINE-REF-346 RealPipelineNamed",
        refusal=refusal_rec(346, "RealPipelineNamed") if po2_name_ok else None,
    )

    # PO-CORE-03: E-02 support goldens, E-03 psi->kPa PIT (cmp=tol), 223 & 103 refusals.
    e02_ok = (
        probe_ok
        and bool(probe_data.get("po3_six_ops"))
        and bool(probe_data.get("po3_e02_a"))
        and bool(probe_data.get("po3_e02_b"))
        and bool(probe_data.get("po3_e02_c"))
        and bool(probe_data.get("po3_e02_d"))
    )
    emit_step(
        "po3.transform.e02_support_goldens",
        e02_ok,
        {"t": "bool", "v": True},
        {"t": "bool", "v": e02_ok},
        decision="accepted" if e02_ok else "refused",
        reason="e02_support_coverage golden check failed",
    )

    dpit_str = str(probe_data.get("po3_max_dpit", "1.0")) if probe_ok else "1.0"
    rt_dpit_str = str(probe_data.get("po3_rt_max_dpit", "1.0")) if probe_ok else "1.0"
    try:
        dpit_val = float(dpit_str)
        rt_dpit_val = float(rt_dpit_str)
    except ValueError:
        dpit_val = 1.0
        rt_dpit_val = 1.0
    pit_ok = (
        probe_ok
        and bool(probe_data.get("po3_exact_rat"))
        and bool(probe_data.get("po3_hits_identical"))
        and dpit_val <= 1e-14
        and rt_dpit_val <= 1e-14
    )
    emit_step(
        "po3.transform.psi_to_kpa_pit",
        pit_ok,
        f64_val(0.0),
        f64_val(max(dpit_val, rt_dpit_val)),
        cmp_op="tol",
        tolerance_id=PIT_TOL_ID,
        decision="accepted" if pit_ok else "refused",
        reason=f"psi->kPa max |dPIT|={dpit_str} rt={rt_dpit_str} exceeds 1e-14",
    )

    unreg_ok = (
        probe_ok
        and bool(probe_data.get("po3_unreg_223"))
        and bool(probe_data.get("po3_uncertain_223"))
    )
    emit_step(
        "po3.transform.unregistered_laundering",
        unreg_ok,
        {"t": "str", "v": "FPLINE-REF-223"},
        {"t": "str", "v": "FPLINE-REF-223" if unreg_ok else "missing"},
        decision="refused",
        reason="unregistered/uncertain transform did not refuse FPLINE-REF-223 Laundering",
        refusal=refusal_rec(223, "Laundering") if unreg_ok else None,
    )

    cov_inv_ok = probe_ok and bool(probe_data.get("po3_cov_invent_103"))
    emit_step(
        "po3.transform.coverage_inventing",
        cov_inv_ok,
        {"t": "str", "v": "FPLINE-REF-103"},
        {"t": "str", "v": "FPLINE-REF-103" if cov_inv_ok else "missing"},
        decision="refused",
        reason="coverage-inventing transform did not refuse FPLINE-REF-103 SupportMismatch",
        refusal=refusal_rec(103, "SupportMismatch") if cov_inv_ok else None,
    )

    # PO-CORE-04: ClaimState §7.3 table, superseded earlier anchor, blocking order, 206 Stale.
    po4_rows = int(probe_data.get("po4_table_passed", 0)) if probe_ok else 0
    po4_tbl_ok = (
        probe_ok
        and po4_rows == 8
        and bool(probe_data.get("po4_superseded_early_ok"))
        and bool(probe_data.get("po4_blocking_order_ok"))
    )
    emit_step(
        "po4.state.table_and_blocking_order",
        po4_tbl_ok,
        {"t": "int", "v": "8"},
        counts_val(8, po4_rows, max(0, 8 - po4_rows)),
        decision="accepted" if po4_tbl_ok else "refused",
        reason=f"ClaimState table passed {po4_rows}/8",
    )

    po4_stale_ok = probe_ok and bool(probe_data.get("po4_expired_206_ok"))
    emit_step(
        "po4.state.expired_use",
        po4_stale_ok,
        {"t": "str", "v": "FPLINE-REF-206"},
        {"t": "str", "v": "FPLINE-REF-206" if po4_stale_ok else "missing"},
        decision="refused",
        reason="expired verification did not refuse FPLINE-REF-206 Stale",
        refusal=refusal_rec(206, "Stale") if po4_stale_ok else None,
    )

    summary = writer.finish_and_write(str(LOG_PATH))
    tl.validate_log_bytes(
        LOG_PATH.read_bytes(),
        expected_bead="BD-040",
        expected_bin_digests={"gate_core_01": probe_digest},
        log_path=str(LOG_PATH),
    )
    summary["dags_generated"] = dags_generated
    summary["po2_lineages"] = po2_n
    summary["po3_max_dpit"] = dpit_str
    summary["po4_table_passed"] = po4_rows
    print(tl.canonical_json(summary))
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
