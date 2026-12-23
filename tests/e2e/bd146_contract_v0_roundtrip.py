import json
import os
import subprocess
import sys
import tomllib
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
        if "BD146_JSON:" in line:
            try:
                val = json.loads(line.split("BD146_JSON:", 1)[1])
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
        "bin": "bd146_probe",
        "bin_digest": probe_digest,
        "argv": ["bd146_probe", *argv_tail],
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
manifest_path = fpath("fixtures/gym/manifest.json")
manifest_digest = tl.blake3_file(manifest_path)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
flags_digest = tl.blake3_file(fpath("registries/flags.toml"))
contract_cargo_digest = tl.blake3_file(fpath("crates/fpline-gym-contract/Cargo.toml"))

fault_library_manifest = {
    "bead": "BD-146",
    "schema": "fpline.fault_library/1",
    "classes": {
        "bd146.unknown_schema_id": "fpline_gym_contract::decode_schema_header/UnknownSchema",
        "bd146.unsupported_schema_version": "fpline_gym_contract::decode_schema_header/UnsupportedVersion",
        "bd146.hard_false_d02_flag_true": "fpline_gym_contract::GymFlags::from_json/HardFalseViolation",
        "bd146.observation_non_actor_602": "fpline_gym_contract::Observation::decode_actor/FPLINE-REF-602",
        "bd146.actor_forbidden_seed_key": "fpline_gym_contract::lint_actor_json/INV-GYM-02",
    },
}
fault_library_digest = tl.blake3_bytes(tl.canonical_json(fault_library_manifest).encode("utf-8"))

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [manifest_digest, stack_lock_digest, budgets_digest, flags_digest, contract_cargo_digest],
)

writer = tl.TestlogWriter(
    bead="BD-146",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:bd146_probe": probe_digest,
        "commit": commit_dig,
        "contract_cargo": contract_cargo_digest,
        "fault_library": fault_library_digest,
        "mutation_library": fault_library_digest,
        "fixtures": manifest_digest,
        "flags_registry": flags_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# ----------------------------------------------------------------------------
# Step 1: Verify pinned fixtures/gym/manifest.json (17 goldens across 9 schemas).
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
mf_errs: list[str] = []
try:
    with open(manifest_path, "r", encoding="utf-8") as mf_f:
        mf = json.load(mf_f)
except (OSError, ValueError, TypeError) as exc:
    mf = {}
    mf_errs.append(f"manifest parse error: {exc}")

files_map = mf.get("files", {}) if isinstance(mf, dict) else {}
checked = 0
schemas = set()
for rel_bin, meta in sorted(files_map.items()):
    bp = fpath(os.path.join("fixtures/gym", rel_bin))
    jp = fpath(os.path.join("fixtures/gym", meta.get("json", "")))
    if not os.path.isfile(bp) or not os.path.isfile(jp):
        mf_errs.append(f"missing {rel_bin} or json")
        continue
    if os.path.getsize(bp) != meta.get("bytes"):
        mf_errs.append(f"size mismatch {rel_bin}")
    if tl.blake3_file(bp) != meta.get("blake3"):
        mf_errs.append(f"blake3 mismatch {rel_bin}")
    schemas.add(meta.get("schema", ""))
    checked += 1
if checked != 17 or len(schemas) != 9:
    mf_errs.append(f"expected 17 goldens across 9 schemas, got {checked} / {len(schemas)}")

dt_mf = (tl.time.monotonic_ns() - t0) / 1_000_000.0
mf_ok = not mf_errs
writer.emit(
    step="fixtures.gym_manifest_pins",
    inputs={"manifest": manifest_digest},
    expected={"t": "map", "v": {"count": {"t": "int", "v": "17"}, "schemas": {"t": "int", "v": "9"}}, "src": "spec:BD-146"},
    observed={"t": "map", "v": {"count": {"t": "int", "v": str(checked)}, "schemas": {"t": "int", "v": str(len(schemas))}}},
    cmp_op="eq",
    verdict="PASS" if mf_ok else "FAIL",
    decision="accepted" if mf_ok else "refused",
    reason=None if mf_ok else truncate_reason("; ".join(mf_errs)),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_mf,
    gate=None,
    stage=None,
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Step 2: Check crate dependency boundary (GATE-CORE-14: zero fpline-authz edge).
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
dep_errs: list[str] = []
deps_found: list[str] = []
try:
    with open(fpath("crates/fpline-gym-contract/Cargo.toml"), "rb") as cf:
        cdoc = tomllib.load(cf)
    deps_found = sorted(cdoc.get("dependencies", {}).keys())
    for forbidden in ("fpline-authz", "fpline-runtime", "fpline-envelope", "serde", "frankensim"):
        if forbidden in deps_found:
            dep_errs.append(f"forbidden dependency `{forbidden}` present in fpline-gym-contract")
except (OSError, tomllib.TOMLDecodeError) as exc:
    dep_errs.append(f"Cargo.toml parse error: {exc}")
dt_dep = (tl.time.monotonic_ns() - t0) / 1_000_000.0
dep_ok = not dep_errs
writer.emit(
    step="deps.no_authz_or_runtime_edge",
    inputs={"contract_cargo": contract_cargo_digest},
    expected={"t": "map", "v": {"errors": {"t": "int", "v": "0"}}, "src": "spec:BD-146"},
    observed={"t": "map", "v": {"deps": {"t": "str", "v": ",".join(deps_found)}, "errors": {"t": "int", "v": str(len(dep_errs))}}},
    cmp_op="eq",
    verdict="PASS" if dep_ok else "FAIL",
    decision="accepted" if dep_ok else "refused",
    reason=None if dep_ok else truncate_reason("; ".join(dep_errs)),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_dep,
    gate="GATE-CORE-14",
    stage="BD-146/M1/deps",
)

# ----------------------------------------------------------------------------
# Step 3: Live verifier probe across all 17 goldens / 9 schemas + actor lint.
# ----------------------------------------------------------------------------
proc_g, exec_g, dt_g = run_probe("bd146_probe_all_goldens")
obs_g = parse_probe_json(proc_g.stdout)
g_ok = (
    proc_g.returncode == 0
    and obs_g.get("verdict") == "PASS"
    and obs_g.get("fixtures_verified") == 17
    and obs_g.get("schemas_verified") == 9
)
writer.emit(
    step="codec.all_9_schemas_roundtrip_and_lint",
    inputs={"manifest": manifest_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {"fixtures_verified": {"t": "int", "v": "17"}, "schemas_verified": {"t": "int", "v": "9"}, "verdict": {"t": "str", "v": "PASS"}},
        "src": "spec:BD-146",
    },
    observed={
        "t": "map",
        "v": {
            "actor_lint_checked": {"t": "int", "v": str(obs_g.get("actor_lint_checked", -1))},
            "corpus_digest": {"t": "str", "v": str(obs_g.get("corpus_digest", "missing"))},
            "fixtures_verified": {"t": "int", "v": str(obs_g.get("fixtures_verified", -1))},
            "schemas_verified": {"t": "int", "v": str(obs_g.get("schemas_verified", -1))},
            "verdict": {"t": "str", "v": str(obs_g.get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if g_ok else "FAIL",
    decision="accepted" if g_ok else "refused",
    reason=None if g_ok else truncate_reason(f"rc={proc_g.returncode} stderr={proc_g.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_g,
    elapsed_ms=dt_g,
    gate=None,
    stage=None,
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Step 4: Golden access-pair boundary (actor vs custody vs retired bundle).
# ----------------------------------------------------------------------------
proc_a, exec_a, dt_a = run_probe("bd146_probe_access_pair_boundary")
obs_a = parse_probe_json(proc_a.stdout)
a_ok = (
    proc_a.returncode == 0
    and obs_a.get("verdict") == "PASS"
    and obs_a.get("actor_redaction_exact") is True
    and obs_a.get("open_sibling_refused") is True
    and obs_a.get("retired_bundle_exact") is True
)
writer.emit(
    step="boundary.golden_access_pair_redaction",
    inputs={"manifest": manifest_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "actor_redaction_exact": {"t": "bool", "v": True},
            "open_sibling_refused": {"t": "bool", "v": True},
            "retired_bundle_exact": {"t": "bool", "v": True},
        },
        "src": "spec:BD-146",
    },
    observed={
        "t": "map",
        "v": {
            "actor_redaction_exact": {"t": "bool", "v": bool(obs_a.get("actor_redaction_exact", False))},
            "open_sibling_refused": {"t": "bool", "v": bool(obs_a.get("open_sibling_refused", False))},
            "retired_bundle_exact": {"t": "bool", "v": bool(obs_a.get("retired_bundle_exact", False))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if a_ok else "FAIL",
    decision="accepted" if a_ok else "refused",
    reason=None if a_ok else truncate_reason(f"rc={proc_a.returncode} stderr={proc_a.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_a,
    elapsed_ms=dt_a,
    gate=None,
    stage=None,
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Steps 5..9: Registered BD-043 fault matrix (5 contract-v0 faults).
# ----------------------------------------------------------------------------
proc_f, exec_f, dt_f = run_probe("bd146_probe_fault_matrix")
obs_f = parse_probe_json(proc_f.stdout)
fault_rows = obs_f.get("faults", {}) if isinstance(obs_f.get("faults"), dict) else {}

fault_specs = [
    (0, "unknown_schema_id", "bd146.unknown_schema_id", None),
    (1, "unsupported_schema_version", "bd146.unsupported_schema_version", None),
    (2, "hard_false_d02_flag_true", "bd146.hard_false_d02_flag_true", None),
    (
        3,
        "observation_non_actor_602",
        "bd146.observation_non_actor_602",
        {"code": "FPLINE-REF-602", "title": "ActorAccessDenied"},
    ),
    (4, "actor_forbidden_seed_key", "bd146.actor_forbidden_seed_key", None),
]

for trial_idx, key, fault_class, refusal_obj in fault_specs:
    row = fault_rows.get(key, {}) if isinstance(fault_rows.get(key), dict) else {}
    caught = proc_f.returncode == 0 and row.get("caught") is True
    control = str(row.get("control", "missed")) if caught else "missed"
    writer.emit(
        step=f"fault.{key}",
        inputs={"fault_library": fault_library_digest, "probe": probe_digest},
        expected={"t": "map", "v": {"caught": {"t": "bool", "v": True}}, "src": "spec:BD-146"},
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
        gate=None,
        stage=None,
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
