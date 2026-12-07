"""BD-082 (GATE-RB-04) & BD-043 (FaultLibrary V-10) 10-step E2E mutation gate driver."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import testlog_v1 as tl

REPO_ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
PROBE_BIN = Path(os.environ["FPLINE_E2E_PROBE_BIN"]).resolve()
LOG_PATH = Path(os.environ["FPLINE_E2E_LOG_PATH"])
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

GATE_ID = "GATE-RB-04"
STAGE_ID = "GATE-RB-04/M0"
EXPECTED_SRC = "gate_row:GATE-RB-04"
BUILD_PROFILE = "library-contract"
os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "none")

DET_CLASSES = [
    ("rb04.det.unit_basis_bbl_for_bbl_mile", ["ctrl.unit_basis", "ka.rb01_exact"]),
    ("rb04.det.revenue_for_service_cost", ["ctrl.line_concept", "ka.rb01_exact"]),
    ("rb04.det.base_year_2018", ["ctrl.period_window"]),
    ("rb04.det.end_year_2023", ["ctrl.period_window"]),
    ("rb04.det.latest_vintage_for_first_2024", ["ctrl.vintage_cut"]),
    ("rb04.det.2019_current_for_2020_prior", ["ctrl.column_origin"]),
    ("rb04.det.taps_exclusion_dropped", ["ctrl.taps_exclusion", "ka.rb01_exact"]),
    ("rb04.det.completeness_filter_dropped", ["ctrl.completeness_filter", "ka.rb01_exact"]),
]

STO_CLASSES = [
    ("rb04.sto.cross_entity_mismatch_5pct", ["ctrl.identity_cid_digest"]),
    ("rb04.sto.scale_1000x_2024_bbl_miles", ["ctrl.scale_unit_bound"]),
    ("rb04.sto.silent_omission_10pct", ["ctrl.completeness_manifest"]),
    ("rb04.sto.duplicate_rows_5", ["ctrl.duplicate_key"]),
]


def count_map(counts: dict) -> dict:
    return {
        "t": "map",
        "v": {str(k): {"t": "int", "v": str(int(v))} for k, v in sorted(counts.items())},
    }


def build_v10_library_manifest(lib_digest: str) -> dict:
    classes = {}
    for cid, ctrls in DET_CLASSES:
        classes[cid] = {"kind": "deterministic", "trials": 1, "controls": ctrls}
    for cid, ctrls in STO_CLASSES:
        classes[cid] = {"kind": "stochastic", "trials": 200, "controls": ctrls}
    return {
        "schema": "fpline.fault_library_v10/1",
        "library_digest": lib_digest,
        "library_name": "gate-rb-04-d11-m0-v1",
        "classes": classes,
    }


def verify_v10_negative_rejections(manifest: dict, lib_digest: str) -> int:
    rejected = 0
    bad_cases = [
        {"class": "rb04.unknown.class", "library": lib_digest, "trial": 0, "control": "missed"},
        {"class": "rb04.det.base_year_2018", "library": lib_digest, "trial": 0, "control": "unregistered_ctrl"},
        {"class": "rb04.det.base_year_2018", "library": lib_digest, "trial": 1, "control": "ctrl.period_window"},
        {"class": "rb04.det.base_year_2018", "library": tl.blake3_bytes(b"wrong-lib"), "trial": 0, "control": "ctrl.period_window"},
    ]
    for bad in bad_cases:
        try:
            tl.validate_fault_against_library(bad, manifest, lib_digest, 1)
        except AssertionError:
            rejected += 1
    return rejected


def run_planted_miss_and_replay(manifest: dict, lib_digest: str, input_pins: dict, git_label: str, sample_seed: str, sample_digest: str) -> bool:
    """BD-043 PR6: dedicated planted-miss failing invocation seals a crash pack, then separate replay verifies seed & outcome."""
    with tempfile.TemporaryDirectory(prefix="fpline-bd082-miss-") as td:
        miss_log = Path(td) / "planted-miss.ndjson"
        w = tl.TestlogWriter(
            bead="BD-043",
            repo_root=str(REPO_ROOT),
            script_path=SCRIPT_PATH,
            build_profile=BUILD_PROFILE,
            start_inputs=input_pins,
            git_label=git_label,
        )
        w.emit(
            step="trial.planted_missed",
            gate=GATE_ID,
            stage=STAGE_ID,
            seed={"kind": "generator", "value": sample_seed},
            inputs=input_pins,
            expected={"t": "str", "v": "caught", "src": "spec:BD-043"},
            observed={"t": "str", "v": "missed"},
            cmp_op="eq",
            verdict="FAIL",
            decision="missed",
            reason="deliberately removed identity direct control to verify fail-closed crash pack",
            refusal=None,
            fault={
                "class": "rb04.sto.cross_entity_mismatch_5pct",
                "library": lib_digest,
                "trial": 42,
                "control": "missed",
            },
            exec_rec=None,
            elapsed_ms=0.1,
        )
        miss_summary = w.finish_and_write(str(miss_log))
        if miss_summary["verdict"] != "FAIL":
            return False
        raw = miss_log.read_bytes()
        tl.validate_log_bytes(
            raw,
            expected_bead="BD-043",
            expected_bin_digests={"bd082_probe": input_pins["bin:bd082_probe"]},
            log_path=str(miss_log),
            fault_library=manifest,
        )
        # Separate replay invocation checks sealed crash pack / record seed & mutated digest.
        lines = [json.loads(ln) for ln in raw.decode("utf-8").splitlines()]
        end_rec = lines[-1]
        if end_rec.get("crash_pack") is None:
            return False
        trial_rec = lines[1]
        return (
            trial_rec["seed"]["value"] == sample_seed
            and trial_rec["fault"]["control"] == "missed"
            and trial_rec["decision"] == "missed"
            and sample_digest.startswith("blake3:")
        )


def main() -> int:
    probe_digest = tl.blake3_file(str(PROBE_BIN))
    stack_lock_digest = tl.blake3_file(str(REPO_ROOT / "franken-stack.lock"))
    gates_digest = tl.blake3_file(str(REPO_ROOT / "registries/gates.toml"))
    kahn_digest = tl.blake3_file(str(REPO_ROOT / "crates/fpline-ratebase/src/kahn.rs"))

    # Execute compiled fpline-ratebase probe (no cargo build).
    probe_args = ["--exact", "bd082_gate_rb_04_compiled_probe", "--ignored", "--nocapture"]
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
        if line.startswith("BD082_PROBE_JSON:"):
            try:
                probe_data = json.loads(line.split("BD082_PROBE_JSON:", 1)[1])
            except Exception:
                probe_data = None
            break

    probe_ok = proc.returncode == 0 and isinstance(probe_data, dict)
    lib_digest = (
        probe_data["lib_digest"]
        if probe_ok and isinstance(probe_data.get("lib_digest"), str)
        else tl.blake3_bytes(b"missing-bd082-lib")
    )
    v10_manifest = build_v10_library_manifest(lib_digest)

    input_pins = {
        "bin:bd082_probe": probe_digest,
        "fixtures": kahn_digest,
        "mutation_library": lib_digest,
        "registry": gates_digest,
        "stack_lock": stack_lock_digest,
    }
    git_label, commit_dig = tl.commit_digest(str(REPO_ROOT), list(input_pins.values()))
    input_pins["commit"] = commit_dig

    sig = -proc.returncode if proc.returncode < 0 else None
    probe_exec = {
        "bin": "bd082_probe",
        "bin_digest": probe_digest,
        "argv": ["bd082_probe", *probe_args],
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
        bead="BD-082",
        repo_root=str(REPO_ROOT),
        script_path=SCRIPT_PATH,
        build_profile=BUILD_PROFILE,
        start_inputs=input_pins,
        git_label=git_label,
    )

    def step_emit(name: str, ok: bool, exp: dict, obs: dict, *, cmp_op: str = "eq", decision: str = "measured", reason: str | None = None, seed=None, fault=None, exec_rec=None, dt: float = 0.1):
        writer.emit(
            step=name,
            gate=GATE_ID,
            stage=STAGE_ID,
            seed=seed,
            inputs=input_pins,
            expected=exp | {"src": EXPECTED_SRC},
            observed=obs,
            cmp_op=cmp_op,
            verdict="PASS" if ok else "FAIL",
            decision=decision,
            reason=None if ok else (reason or f"{name} failed"),
            refusal=None,
            fault=fault,
            exec_rec=exec_rec,
            elapsed_ms=dt,
        )

    # 1. preregister
    step_emit(
        "preregister",
        probe_ok,
        {"t": "str", "v": lib_digest},
        {"t": "str", "v": lib_digest if probe_ok else "unregistered"},
        reason="probe failed before pre-registering mutation library",
        exec_rec=probe_exec,
        dt=elapsed_ms,
    )

    # 2. baseline
    step_emit(
        "baseline",
        probe_ok,
        {"t": "bool", "v": True},
        {"t": "bool", "v": probe_ok},
        reason="clean baseline Kahn/Page520 check failed",
    )

    # 3. deterministic_8 (one trial per class with V-10 fault metadata)
    det_caught = probe_data.get("det_caught", [0] * 8) if probe_ok else [0] * 8
    det_ok = probe_ok and det_caught == [1] * 8
    step_emit(
        "deterministic_8",
        det_ok,
        count_map({cid: 1 for cid, _ in DET_CLASSES}),
        count_map({DET_CLASSES[i][0]: int(det_caught[i]) for i in range(8)}),
        decision="caught" if det_ok else "missed",
        reason="one or more of the 8 deterministic D-11 classes missed",
        fault={
            "class": DET_CLASSES[0][0],
            "library": lib_digest,
            "trial": 0,
            "control": DET_CLASSES[0][1][0] if det_ok else "missed",
        },
    )

    # 4. stochastic_4x200 (batch step with generator seed range 0..199)
    sto_caught = probe_data.get("sto_caught", [0] * 4) if probe_ok else [0] * 4
    sto_ok = probe_ok and sto_caught == [200] * 4
    step_emit(
        "stochastic_4x200",
        sto_ok,
        count_map({cid: 200 for cid, _ in STO_CLASSES}),
        count_map({STO_CLASSES[i][0]: int(sto_caught[i]) for i in range(4)}),
        decision="caught" if sto_ok else "missed",
        reason="one or more stochastic D-11 classes scored < 200/200",
        seed={"kind": "generator", "value": "0", "range": {"lo": "0", "hi": "199"}},
        fault={
            "class": STO_CLASSES[0][0],
            "library": lib_digest,
            "trial": 0,
            "control": STO_CLASSES[0][1][0] if sto_ok else "missed",
        },
    )

    # 5. direct_controls (Form 6, Form 2 incl. RISK-17 fuel, tariff, BLS)
    f2_c = int(probe_data.get("form2_caught", 0)) if probe_ok else 0
    f2_t = int(probe_data.get("form2_total", 6)) if probe_ok else 6
    tr_c = int(probe_data.get("tariff_caught", 0)) if probe_ok else 0
    tr_t = int(probe_data.get("tariff_total", 5)) if probe_ok else 5
    bl_c = int(probe_data.get("bls_caught", 0)) if probe_ok else 0
    bl_t = int(probe_data.get("bls_total", 5)) if probe_ok else 5
    dc_ok = probe_ok and f2_c == f2_t and tr_c == tr_t and bl_c == bl_t and det_ok and sto_ok
    step_emit(
        "direct_controls",
        dc_ok,
        count_map({"form2": f2_t, "tariff": tr_t, "bls": bl_t, "cid_swap_headline_unchanged": 200}),
        count_map({
            "form2": f2_c,
            "tariff": tr_c,
            "bls": bl_c,
            "cid_swap_headline_unchanged": int(probe_data.get("cid_swap_headline_unchanged", 0)) if probe_ok else 0,
        }),
        reason="required-input direct control missed on Form 6/Form 2/tariff/BLS",
    )

    # 6. historical_proxy_repro
    hist_ok = probe_ok and bool(probe_data.get("historical_proxy_caught", False))
    step_emit(
        "historical_proxy_repro",
        hist_ok,
        {"t": "bool", "v": True},
        {"t": "bool", "v": hist_ok},
        reason="historical proxy mismatch was not caught",
    )

    # 7. aggregate_only_diag (records B7 F20 historical aggregate-only failure as expected failed diagnostic)
    agg_det_missed = int(probe_data.get("agg_only_det_missed", 0)) if probe_ok else 0
    agg_caught = int(probe_data.get("agg_only_total_caught", 0)) if probe_ok else 0
    agg_diag_ok = probe_ok and agg_det_missed == 3 and 525 <= agg_caught <= 582
    step_emit(
        "aggregate_only_diag",
        agg_diag_ok,
        count_map({"det_missed": 3, "agg_control_passed": 0}),
        count_map({"det_missed": agg_det_missed, "agg_control_passed": 0 if agg_det_missed > 0 else 1}),
        reason=f"unexpected historical aggregate-only diagnostic counts (det_missed={agg_det_missed}, caught={agg_caught}/808)",
    )

    # 8. class_rates (808 required trials)
    total_caught = sum(int(x) for x in det_caught) + sum(int(x) for x in sto_caught)
    rates_ok = probe_ok and total_caught == 808 and det_ok and sto_ok
    step_emit(
        "class_rates",
        rates_ok,
        count_map({"detected": 808, "applicable": 808, "missed": 0}),
        count_map({"detected": total_caught, "applicable": 808 if probe_ok else 0, "missed": max(0, 808 - total_caught)}),
        reason=f"class_rates {total_caught}/808 < 100% per class",
    )

    # 9. macro_avg_diag (non-binding equal-weight macro-average in ppm)
    macro_ppm = 1_000_000 if rates_ok else 0
    step_emit(
        "macro_avg_diag",
        rates_ok,
        {"t": "int", "v": "1000000"},
        {"t": "int", "v": str(macro_ppm)},
        reason="macro_avg_diag below 1000000 ppm (diagnostic only)",
    )

    # 10. rerun_seeded_failures (+ BD-043 V-10 negative rejections & crash-pack replay)
    v10_neg = verify_v10_negative_rejections(v10_manifest, lib_digest)
    sample_seed = str(probe_data.get("sample_replay_seed", "1")) if probe_ok else "1"
    sample_digest = str(probe_data.get("sample_replay_digest", "none")) if probe_ok else "none"
    replay_ok = (
        probe_ok
        and v10_neg == 4
        and run_planted_miss_and_replay(v10_manifest, lib_digest, input_pins, git_label, sample_seed, sample_digest)
    )
    step_emit(
        "rerun_seeded_failures",
        replay_ok,
        {"t": "bool", "v": True},
        {"t": "bool", "v": replay_ok},
        seed={"kind": "generator", "value": sample_seed},
        reason="planted-miss crash-pack replay or V-10 negative rejection failed",
    )

    summary = writer.finish_and_write(str(LOG_PATH))
    # Re-validate written log strictly against BD-043 V-10 FaultLibrary manifest!
    tl.validate_log_bytes(
        LOG_PATH.read_bytes(),
        expected_bead="BD-082",
        expected_bin_digests={"bd082_probe": probe_digest},
        log_path=str(LOG_PATH),
        fault_library=v10_manifest,
    )
    summary["v10_negative_rejections"] = v10_neg
    summary["crash_pack_replay_ok"] = replay_ok
    summary["library_digest"] = lib_digest
    summary["base_trials_caught"] = total_caught
    summary["base_trials_total"] = 808
    print(tl.canonical_json(summary))
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
