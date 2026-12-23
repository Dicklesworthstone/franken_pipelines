import json
import os
import subprocess
import sys
from pathlib import Path

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

PROBE_RESOLVED = str(Path(PROBE_BIN).resolve(strict=True))


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def parse_probe_json(stdout: str) -> dict:
    for line in stdout.splitlines():
        if "BD320_JSON:" in line:
            try:
                val = json.loads(line.split("BD320_JSON:", 1)[1])
                return val if isinstance(val, dict) else {}
            except (ValueError, TypeError):
                return {}
    return {}


def truncate_reason(msg: str) -> str:
    raw = msg.encode("utf-8")
    if len(raw) <= 450:
        return msg
    return raw[:447].decode("utf-8", errors="ignore") + "..."


def run_probe(probe_name: str, timeout_s: float = 120.0) -> tuple[subprocess.CompletedProcess[str], dict, float]:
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
        "bin": "bd320_probe",
        "bin_digest": probe_digest,
        "argv": ["bd320_probe", *argv_tail],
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
dockets_path = fpath("fixtures/tariff/chargeability/dockets.json")
dockets_digest = tl.blake3_file(dockets_path)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
flags_digest = tl.blake3_file(fpath("registries/flags.toml"))

fault_library_manifest = {
    "bead": "BD-320",
    "schema": "fpline.fault_library/1",
    "classes": {
        "bd320.charge_not_on_file_700": "fpline_tariff::select_chargeability/FPLINE-REF-700",
        "bd320.change_before_notice_705": "fpline_tariff::select_chargeability/FPLINE-REF-705",
        "bd320.edit_not_supersede_108": "fpline_tariff::ChargeabilityChronology::append/FPLINE-REF-108",
        "bd320.vintage_unspecified_221": "fpline_tariff::select_chargeability/FPLINE-REF-221",
        "bd320.legal_status_insufficient_222": "fpline_tariff::select_chargeability/FPLINE-REF-222",
        "bd320.flag_assertion_307": "fpline_tariff::TariffFlags::refuse_flag_assertion/FPLINE-REF-307",
    },
}
fault_library_digest = tl.blake3_bytes(tl.canonical_json(fault_library_manifest).encode("utf-8"))

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [dockets_digest, stack_lock_digest, budgets_digest, flags_digest],
)

writer = tl.TestlogWriter(
    bead="BD-320",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:bd320_probe": probe_digest,
        "commit": commit_dig,
        "fault_library": fault_library_digest,
        "mutation_library": fault_library_digest,
        "fixtures": dockets_digest,
        "flags_registry": flags_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# Step 1: Verify golden docket fixtures on disk.
t0 = tl.time.monotonic_ns()
case_count = 0
errs: list[str] = []
try:
    with open(dockets_path, "r", encoding="utf-8") as df:
        doc = json.load(df)
    cases = doc.get("cases", []) if isinstance(doc, dict) else []
    case_count = len(cases)
    if case_count != 5:
        errs.append(f"expected 5 chargeability golden cases, got {case_count}")
except (OSError, ValueError, TypeError) as exc:
    errs.append(f"dockets.json error: {exc}")
dt_d = (tl.time.monotonic_ns() - t0) / 1_000_000.0
d_ok = not errs
writer.emit(
    step="fixtures.chargeability_dockets",
    inputs={"fixtures": dockets_digest},
    expected={"t": "map", "v": {"cases": {"t": "int", "v": "5"}}, "src": "spec:BD-320"},
    observed={"t": "map", "v": {"cases": {"t": "int", "v": str(case_count)}}},
    cmp_op="eq",
    verdict="PASS" if d_ok else "FAIL",
    decision="accepted" if d_ok else "refused",
    reason=None if d_ok else truncate_reason("; ".join(errs)),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_d,
    gate="GATE-CORE-07",
    stage="GATE-CORE-07/M1/fixtures",
    seed={"kind": "fixture", "value": dockets_digest},
)

# Step 2: Replay all 5 chronologies + operative remand + bitemporal earlier anchor.
proc_c, exec_c, dt_c = run_probe("bd320_probe_chronologies_and_remand")
obs_c = parse_probe_json(proc_c.stdout)
c_ok = (
    proc_c.returncode == 0
    and obs_c.get("verdict") == "PASS"
    and obs_c.get("proposed_not_auto_operative") is True
)
writer.emit(
    step="selector.chronologies_and_remand_replay",
    inputs={"fixtures": dockets_digest, "probe": probe_digest},
    expected={"t": "map", "v": {"proposed_not_auto_operative": {"t": "bool", "v": True}, "verdict": {"t": "str", "v": "PASS"}}, "src": "spec:BD-320"},
    observed={
        "t": "map",
        "v": {
            "ica_digest": {"t": "str", "v": str(obs_c.get("ica_digest", "missing"))},
            "nga4_notice_digest": {"t": "str", "v": str(obs_c.get("nga4_notice_digest", "missing"))},
            "nga4_susp_digest": {"t": "str", "v": str(obs_c.get("nga4_susp_digest", "missing"))},
            "proposed_not_auto_operative": {"t": "bool", "v": bool(obs_c.get("proposed_not_auto_operative", False))},
            "remand_digest": {"t": "str", "v": str(obs_c.get("remand_digest", "missing"))},
            "superseding_amd_digest": {"t": "str", "v": str(obs_c.get("superseding_amd_digest", "missing"))},
            "verdict": {"t": "str", "v": str(obs_c.get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if c_ok else "FAIL",
    decision="accepted" if c_ok else "refused",
    reason=None if c_ok else truncate_reason(f"rc={proc_c.returncode} stderr={proc_c.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_c,
    elapsed_ms=dt_c,
    gate="GATE-CORE-07",
    stage="GATE-CORE-07/M1/chargeability-replay",
    seed={"kind": "fixture", "value": dockets_digest},
)

# Steps 3..8: Negative refusal matrix (700, 705, 108, 221, 222, 307).
proc_f, exec_f, dt_f = run_probe("bd320_probe_refusal_matrix")
obs_f = parse_probe_json(proc_f.stdout)
fault_rows = obs_f.get("faults", {}) if isinstance(obs_f.get("faults"), dict) else {}

fault_specs = [
    (0, "charge_not_on_file_700", "bd320.charge_not_on_file_700", {"code": "FPLINE-REF-700", "title": "ChargeNotOnFile"}),
    (1, "change_before_notice_705", "bd320.change_before_notice_705", {"code": "FPLINE-REF-705", "title": "ChangeBeforeNotice"}),
    (2, "edit_not_supersede_108", "bd320.edit_not_supersede_108", {"code": "FPLINE-REF-108", "title": "EditNotSupersede"}),
    (3, "vintage_unspecified_221", "bd320.vintage_unspecified_221", {"code": "FPLINE-REF-221", "title": "VintageUnspecified"}),
    (4, "legal_status_insufficient_222", "bd320.legal_status_insufficient_222", {"code": "FPLINE-REF-222", "title": "LegalStatusInsufficient"}),
    (5, "flag_assertion_307", "bd320.flag_assertion_307", {"code": "FPLINE-REF-307", "title": "FlagAssertion"}),
]

for trial_idx, key, fault_class, refusal_obj in fault_specs:
    row = fault_rows.get(key, {}) if isinstance(fault_rows.get(key), dict) else {}
    caught = proc_f.returncode == 0 and row.get("caught") is True
    control = str(row.get("control", "missed")) if caught else "missed"
    writer.emit(
        step=f"fault.{key}",
        inputs={"fault_library": fault_library_digest, "probe": probe_digest},
        expected={"t": "map", "v": {"caught": {"t": "bool", "v": True}}, "src": "spec:BD-320"},
        observed={"t": "map", "v": {"caught": {"t": "bool", "v": caught}, "control": {"t": "str", "v": control}}},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else truncate_reason(f"{fault_class} missed; rc={proc_f.returncode} stderr={proc_f.stderr.strip()}"),
        refusal=refusal_obj if caught else None,
        fault={
            "class": fault_class,
            "library": fault_library_digest,
            "trial": trial_idx,
            "control": control,
        },
        exec_rec=exec_f if trial_idx == 0 else None,
        elapsed_ms=dt_f if trial_idx == 0 else 0.0,
        gate="GATE-CORE-07",
        stage=f"GATE-CORE-07/M1/fault/{key}",
        seed={"kind": "fixture", "value": fault_library_digest},
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))

if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    for rec in writer.records:
        if rec.get("verdict") != "PASS" and rec.get("step") not in ("run.start", "run.end"):
            print(
                f"FAIL seq={rec.get('seq')} step={rec.get('step')} "
                f"verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
