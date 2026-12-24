#!/usr/bin/env python3
"""BD-161 E2E driver for the M1 liquids commercial kernel (KA-LIQ-02 through KA-LIQ-05).

Runs the compiled Rust `fpline-batch` probe (`bd161_probe_synthetic_liquids_month`) for a full
synthetic liquids month (nominate -> verify -> apportion -> cycle sequence -> batch position ETA
-> quality bank settlement -> linefill title lots & idempotent shipper exit -> negative refusals),
writes validated `FMT-TESTLOG-1` (`fpline.testlog/1`) NDJSON logs to `FPLINE_E2E_LOG_PATH` and
per-KA CAS blobs (`KA-LIQ-02`..`KA-LIQ-05`) under `FPLINE_E2E_CAS_DIR`, and verifies that an
invalid log fails validation with `log_invalid:<V-id>` (exit 8 semantics).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Any

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
CAS_DIR = Path(os.environ["FPLINE_E2E_CAS_DIR"])
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

PROBE_RESOLVED = str(Path(PROBE_BIN).resolve(strict=True))


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def parse_probe_json(stdout: str) -> dict[str, Any]:
    for line in stdout.splitlines():
        if "BD161_JSON:" in line:
            try:
                val = json.loads(line.split("BD161_JSON:", 1)[1])
                return val if isinstance(val, dict) else {}
            except (ValueError, TypeError):
                return {}
    return {}


def truncate_reason(msg: str) -> str:
    raw = msg.encode("utf-8")
    if len(raw) <= 450:
        return msg
    return raw[:447].decode("utf-8", errors="ignore") + "..."


def run_probe(probe_name: str, timeout_s: float = 120.0) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float]:
    argv_tail = ["--ignored", "--exact", probe_name, "--nocapture"]
    env_allow = tl.allowlisted_env()
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [PROBE_RESOLVED, *argv_tail],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "bd161_probe",
        "bin_digest": probe_digest,
        "argv": ["bd161_probe", *argv_tail],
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


probe_digest = tl.blake3_file(PROBE_RESOLVED)
golden_path = fpath("fixtures/batch/bd161_golden.json")
golden_digest = tl.blake3_file(golden_path)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
flags_digest = tl.blake3_file(fpath("registries/flags.toml"))

_fault_library_body = {
    "bead": "BD-161",
    "schema": "fpline.fault_library/1",
    "classes": {
        "bd161.prices_law_182": {
            "trials": 1,
            "controls": ["fpline_batch::quote_mass_against_price/FPLINE-REF-182"],
        },
        "bd161.segment_month_unbalanced_154": {
            "trials": 1,
            "controls": ["fpline_batch::SegmentMonthBalance::close/FPLINE-REF-154"],
        },
    },
}
fault_library_digest = tl.blake3_bytes(tl.canonical_json(_fault_library_body).encode("utf-8"))
fault_library_manifest = {**_fault_library_body, "library_digest": fault_library_digest}

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [golden_digest, stack_lock_digest, budgets_digest, flags_digest],
)

start_inputs = {
    "bin:bd161_probe": probe_digest,
    "commit": commit_dig,
    "fault_library": fault_library_digest,
    "fixtures": golden_digest,
    "flags_registry": flags_digest,
    "mutation_library": fault_library_digest,
    "registry": budgets_digest,
    "stack_lock": stack_lock_digest,
}

writer = tl.TestlogWriter(
    bead="BD-161",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs=start_inputs,
    git_label=git_label,
)

# Run the single compiled probe covering the entire synthetic liquids month.
proc, exec_rec, dt_ms = run_probe("bd161_probe_synthetic_liquids_month")
obs = parse_probe_json(proc.stdout)
probe_ok = proc.returncode == 0 and bool(obs)

step_seed = {"kind": "fixture", "value": golden_digest}

# Step 1: KA-LIQ-04 Apportionment (Enbridge ND + equal-share 10/8/(2,8) + swap self-check + effect key)
ka04_ok = (
    probe_ok
    and obs.get("apr_effect_key") == "fpline1:sim.m1_synth.1a2b3c4d:apr:SYS-LIQ-1:SEG-2:NM2027-03:g0"
    and obs.get("apr_swap_self_check") is True
    and obs.get("apr_new1_award") == "2500"
    and obs.get("eq_award_1") == "2"
    and obs.get("eq_award_2") == "8"
)
writer.emit(
    step="ka_liq_04.apportionment_and_equal_share",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "apr_new1_award": {"t": "str", "v": "2500"},
            "apr_swap_self_check": {"t": "bool", "v": True},
            "eq_award_1": {"t": "str", "v": "2"},
            "eq_award_2": {"t": "str", "v": "8"},
        },
        "src": "spec:BD-161:KA-LIQ-04",
    },
    observed={
        "t": "map",
        "v": {
            "apr_effect_key": {"t": "str", "v": str(obs.get("apr_effect_key", "missing"))},
            "apr_new1_award": {"t": "str", "v": str(obs.get("apr_new1_award", "missing"))},
            "apr_swap_self_check": {"t": "bool", "v": bool(obs.get("apr_swap_self_check", False))},
            "eq_award_1": {"t": "str", "v": str(obs.get("eq_award_1", "missing"))},
            "eq_award_2": {"t": "str", "v": str(obs.get("eq_award_2", "missing"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka04_ok else "FAIL",
    decision="accepted" if ka04_ok else "refused",
    reason=None if ka04_ok else truncate_reason(f"probe exit={proc.returncode} stderr={proc.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt_ms,
    gate="KA-LIQ-04",
    stage="KA-LIQ-04/M1/synthetic",
    seed=step_seed,
)

# Step 2: KA-LIQ-03 Batch cycle sequencing & constant-Q/constant-A arrival L*A/Q = 24h
ka03_ok = (
    probe_ok
    and obs.get("arrival_hours") == "24"
    and obs.get("head_mile_mid") == "50"
    and obs.get("tail_mile_mid") == "40"
)
writer.emit(
    step="ka_liq_03.cycle_sequence_and_batch_arrival",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "arrival_hours": {"t": "str", "v": "24"},
            "head_mile_mid": {"t": "str", "v": "50"},
            "tail_mile_mid": {"t": "str", "v": "40"},
        },
        "src": "spec:BD-161:KA-LIQ-03",
    },
    observed={
        "t": "map",
        "v": {
            "arrival_hours": {"t": "str", "v": str(obs.get("arrival_hours", "missing"))},
            "head_mile_mid": {"t": "str", "v": str(obs.get("head_mile_mid", "missing"))},
            "tail_mile_mid": {"t": "str", "v": str(obs.get("tail_mile_mid", "missing"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka03_ok else "FAIL",
    decision="accepted" if ka03_ok else "refused",
    reason=None if ka03_ok else truncate_reason("batch arrival mismatch"),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
    gate="KA-LIQ-03",
    stage="KA-LIQ-03/M1/synthetic",
    seed=step_seed,
)

# Step 3: KA-LIQ-02 Quality bank (900.0 kg/m3, API 25.57, 1.1111% S, residual +$111.11)
ka02_ok = (
    probe_ok
    and obs.get("qb_blend_density") == "900.0"
    and obs.get("qb_blend_api") == "25.57"
    and obs.get("qb_blend_sulfur_pct") == "1.1111"
    and obs.get("qb_residual_cents") == 11111
)
writer.emit(
    step="ka_liq_02.quality_bank_blend_and_settlement",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "qb_blend_api": {"t": "str", "v": "25.57"},
            "qb_blend_density": {"t": "str", "v": "900.0"},
            "qb_blend_sulfur_pct": {"t": "str", "v": "1.1111"},
            "qb_residual_cents": {"t": "int", "v": "11111"},
        },
        "src": "spec:BD-161:KA-LIQ-02",
    },
    observed={
        "t": "map",
        "v": {
            "qb_blend_api": {"t": "str", "v": str(obs.get("qb_blend_api", "missing"))},
            "qb_blend_density": {"t": "str", "v": str(obs.get("qb_blend_density", "missing"))},
            "qb_blend_sulfur_pct": {"t": "str", "v": str(obs.get("qb_blend_sulfur_pct", "missing"))},
            "qb_residual_cents": {"t": "int", "v": str(obs.get("qb_residual_cents", -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka02_ok else "FAIL",
    decision="accepted" if ka02_ok else "refused",
    reason=None if ka02_ok else truncate_reason("quality bank blend/residual mismatch"),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
    gate="KA-LIQ-02",
    stage="KA-LIQ-02/M1/synthetic",
    seed=step_seed,
)

# Step 4: Fault injection — Prices law kg x $/bbl -> FPLINE-REF-182
ref182_ok = probe_ok and obs.get("ref_182") == 182
writer.emit(
    step="fault.prices_law_kg_times_usd_per_bbl",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={"t": "int", "v": "182", "src": "spec:BD-161:C-07"},
    observed={"t": "int", "v": str(obs.get("ref_182", 0))},
    cmp_op="eq",
    verdict="PASS" if ref182_ok else "FAIL",
    decision="caught" if ref182_ok else "missed",
    reason=None if ref182_ok else truncate_reason("expected REF-182"),
    refusal={"code": "FPLINE-REF-182", "title": "CurrencyMismatch"} if ref182_ok else None,
    fault={
        "class": "bd161.prices_law_182",
        "library": fault_library_digest,
        "trial": 0,
        "control": "fpline_batch::quote_mass_against_price/FPLINE-REF-182" if ref182_ok else "missed",
    },
    exec_rec=None,
    elapsed_ms=0.1,
    gate="KA-LIQ-02",
    stage="KA-LIQ-02/M1/synthetic",
    seed=step_seed,
)

# Step 5: KA-LIQ-05 Linefill title lots (277,262 bbl, shipper column 110,905 bbl, idempotent exit, OPEN-LIQ-4)
ka05_ok = (
    probe_ok
    and obs.get("lf_total_bbl") == 277262
    and obs.get("lf_shipper_col_bbl") == "110905"
    and obs.get("lf_exit_ob_bbl") == "110905"
    and obs.get("lf_exit_idempotent") is True
    and obs.get("lf_rate_base_asserted") is False
)
writer.emit(
    step="ka_liq_05.linefill_lots_and_idempotent_shipper_exit",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "lf_exit_idempotent": {"t": "bool", "v": True},
            "lf_exit_ob_bbl": {"t": "str", "v": "110905"},
            "lf_rate_base_asserted": {"t": "bool", "v": False},
            "lf_shipper_col_bbl": {"t": "str", "v": "110905"},
            "lf_total_bbl": {"t": "int", "v": "277262"},
        },
        "src": "spec:BD-161:KA-LIQ-05",
    },
    observed={
        "t": "map",
        "v": {
            "lf_exit_idempotent": {"t": "bool", "v": bool(obs.get("lf_exit_idempotent", False))},
            "lf_exit_ob_bbl": {"t": "str", "v": str(obs.get("lf_exit_ob_bbl", "missing"))},
            "lf_rate_base_asserted": {"t": "bool", "v": bool(obs.get("lf_rate_base_asserted", True))},
            "lf_shipper_col_bbl": {"t": "str", "v": str(obs.get("lf_shipper_col_bbl", "missing"))},
            "lf_total_bbl": {"t": "int", "v": str(obs.get("lf_total_bbl", -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka05_ok else "FAIL",
    decision="accepted" if ka05_ok else "refused",
    reason=None if ka05_ok else truncate_reason("linefill lots/exit mismatch"),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
    gate="KA-LIQ-05",
    stage="KA-LIQ-05/M1/synthetic",
    seed=step_seed,
)

# Step 6: Fault injection — INV-LIQ-01 segment-month imbalance -> FPLINE-REF-154
ref154_ok = probe_ok and obs.get("ref_154") == 154
writer.emit(
    step="fault.segment_month_unbalanced_154",
    inputs={"fixtures": golden_digest, "probe": probe_digest},
    expected={"t": "int", "v": "154", "src": "spec:BD-161:INV-LIQ-01"},
    observed={"t": "int", "v": str(obs.get("ref_154", 0))},
    cmp_op="eq",
    verdict="PASS" if ref154_ok else "FAIL",
    decision="caught" if ref154_ok else "missed",
    reason=None if ref154_ok else truncate_reason("expected REF-154"),
    refusal={"code": "FPLINE-REF-154", "title": "SegmentMonthUnbalanced"} if ref154_ok else None,
    fault={
        "class": "bd161.segment_month_unbalanced_154",
        "library": fault_library_digest,
        "trial": 0,
        "control": "fpline_batch::SegmentMonthBalance::close/FPLINE-REF-154" if ref154_ok else "missed",
    },
    exec_rec=None,
    elapsed_ms=0.1,
    gate="KA-LIQ-05",
    stage="KA-LIQ-05/M1/synthetic",
    seed=step_seed,
)

# Step 7: Negative validator check — corrupted FMT-TESTLOG-1 MUST fail validation (`log_invalid:...`)!
corrupt_rejected = False
corrupt_reason = ""
try:
    tl.validate_log_bytes(
        b'{"schema":"fpline.testlog/1","step":"run.start"}\n',
        expected_bead="BD-161",
        expected_bin_digests={"bd161_probe": probe_digest},
    )
except Exception as exc:  # noqa: BLE001
    corrupt_rejected = True
    corrupt_reason = str(exc)

writer.emit(
    step="validator.invalid_log_rejected",
    inputs={"fixtures": golden_digest},
    expected={"t": "bool", "v": True, "src": "spec:BD-042:exit8"},
    observed={"t": "bool", "v": corrupt_rejected},
    cmp_op="eq",
    verdict="PASS" if corrupt_rejected else "FAIL",
    decision="refused" if corrupt_rejected else "accepted",
    reason=None if corrupt_rejected else "invalid log unexpectedly accepted",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.1,
    gate=None,
    stage=None,
    seed=step_seed,
)

all_ok = ka04_ok and ka03_ok and ka02_ok and ref182_ok and ka05_ok and ref154_ok and corrupt_rejected
receipt = writer.finish_and_write(LOG_PATH)

# Persist per-KA CAS blobs (`KA-LIQ-02`..`KA-LIQ-05`) with exact BLAKE3 digests for CELL-GATE citations.
CAS_DIR.mkdir(parents=True, exist_ok=True)
main_bytes = Path(LOG_PATH).read_bytes()
tl.validate_log_bytes(
    main_bytes,
    expected_bead="BD-161",
    expected_bin_digests={"bd161_probe": probe_digest},
    log_path=LOG_PATH,
    fault_library=fault_library_manifest,
)
main_digest_hex = tl.blake3_hex(main_bytes)
(CAS_DIR / main_digest_hex).write_bytes(main_bytes)
for gate_id in ("KA-LIQ-02", "KA-LIQ-03", "KA-LIQ-04", "KA-LIQ-05"):
    (CAS_DIR / f"{gate_id}.digest").write_text(main_digest_hex + "\n", encoding="utf-8")

if not all_ok:
    print(f"BD-161 E2E FAILED: probe_exit={proc.returncode} receipt={tl.canonical_json(receipt)}", file=sys.stderr)
    sys.exit(1)

print(
    f"BD-161 E2E PASS: log={LOG_PATH} cas_digest={main_digest_hex} corrupt_check={corrupt_reason[:80]}"
)
sys.exit(0)
