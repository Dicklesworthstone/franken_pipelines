#!/usr/bin/env bash
# BD-009 end-to-end verification script (`planning/tools/plan_lint.py` & GATE-PLAN-LINT-01).
# Reuses the shared FMT-TESTLOG-1 emitter & self-validator (`tests/e2e/testlog_v1.py`).
# Pure Python stdlib + bash + coreutils: never invokes cargo build.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
FIXTURE_DIR="${REPO_ROOT}/data/fixtures/bd-009"
PLAN_LINT_SCRIPT="${PLAN_LINT_SCRIPT:-${REPO_ROOT}/planning/tools/plan_lint.py}"
PLAN_RENDER_SCRIPT="${PLAN_RENDER_SCRIPT:-${REPO_ROOT}/planning/tools/plan_render.py}"
PLAN_LINT_BIN="${PLAN_LINT_BIN:-}"
PYTHON_BIN="${PYTHON_BIN:-python3}"
LOG_OUT="${FPLINE_TESTLOG_OUT:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log-out)
            LOG_OUT="$2"
            shift 2
            ;;
        --plan-lint-bin)
            PLAN_LINT_BIN="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--log-out <path>] [--plan-lint-bin <path>] [<log_out>]"
            exit 0
            ;;
        *)
            if [[ -z "${LOG_OUT}" ]]; then
                LOG_OUT="$1"
                shift
            else
                echo "bd-009-plan-lint.sh: unknown argument: $1" >&2
                exit 2
            fi
            ;;
    esac
done

WORK_BASE="$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/bd-009-e2e.XXXXXX")"
cleanup() {
    rm -rf "${WORK_BASE}"
}
trap cleanup EXIT

if [[ -z "${LOG_OUT}" ]]; then
    LOG_OUT="${WORK_BASE}/bd-009.testlog.ndjson"
else
    mkdir -p "$(dirname "${LOG_OUT}")"
fi

if [[ -n "${PLAN_LINT_BIN}" ]]; then
    if [[ ! -x "${PLAN_LINT_BIN}" ]]; then
        echo "bd-009-plan-lint.sh: PLAN_LINT_BIN not executable at ${PLAN_LINT_BIN}" >&2
        exit 1
    fi
elif [[ ! -f "${PLAN_LINT_SCRIPT}" ]]; then
    echo "bd-009-plan-lint.sh: linter script not found at ${PLAN_LINT_SCRIPT}" >&2
    exit 1
fi

exec "${PYTHON_BIN}" - \
    "${SCRIPT_DIR}" \
    "${REPO_ROOT}" \
    "${FIXTURE_DIR}" \
    "${PLAN_LINT_SCRIPT}" \
    "${PLAN_RENDER_SCRIPT}" \
    "${PLAN_LINT_BIN}" \
    "${PYTHON_BIN}" \
    "${WORK_BASE}" \
    "${LOG_OUT}" \
    "${BASH_SOURCE[0]}" <<'PY'
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time
from typing import Any

(
    script_dir_s,
    repo_root_s,
    fixture_dir_s,
    lint_script_s,
    render_script_s,
    lint_bin_s,
    python_bin_s,
    work_base_s,
    log_out_s,
    script_path_s,
) = sys.argv[1:11]

sys.path.insert(0, script_dir_s)
import testlog_v1 as tl  # noqa: E402

repo_root = pathlib.Path(repo_root_s).resolve()
fixture_dir = pathlib.Path(fixture_dir_s).resolve()
lint_script = pathlib.Path(lint_script_s).resolve()
render_script = pathlib.Path(render_script_s).resolve()
work_base = pathlib.Path(work_base_s).resolve()
script_path = str(pathlib.Path(script_path_s).resolve())

plan_path = repo_root / "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"
reg_path = repo_root / "planning/draft/REGISTRIES.md"
manifest_path = repo_root / "planning/tools/plan_render_manifest.json"
index_path = fixture_dir / "index.json"
stack_lock_path = repo_root / "franken-stack.lock"
ci_wf_path = repo_root / ".github/workflows/ci.yml"

use_override_bin = bool(lint_bin_s)
lint_bin_path = str(pathlib.Path(lint_bin_s).resolve()) if use_override_bin else str(lint_script)
lint_bin_digest = tl.blake3_file(lint_bin_path)
render_bin_digest = tl.blake3_file(str(render_script))
reg_digest = tl.blake3_file(str(reg_path))
index_digest = tl.blake3_file(str(index_path))
stack_lock_digest = tl.blake3_file(str(stack_lock_path))
plan_digest = tl.blake3_file(str(plan_path))
manifest_digest = tl.blake3_file(str(manifest_path))

git_label, commit_digest = tl.commit_digest(str(repo_root), [lint_bin_digest, reg_digest, index_digest])

writer = tl.TestlogWriter(
    bead="BD-009",
    repo_root=str(repo_root),
    script_path=script_path,
    build_profile="m0",
    start_inputs={
        "bin:plan_lint": lint_bin_digest,
        "bin:plan_render": render_bin_digest,
        "commit": commit_digest,
        "fixtures": index_digest,
        "registry": reg_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

GATE = "GATE-PLAN-LINT-01"
STAGE = "M0"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def invoke_linter(argv_tail: list[str]) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float, list[dict[str, Any]], dict[str, Any] | None]:
    if use_override_bin:
        cmd = [str(pathlib.Path(lint_bin_s).resolve())] + argv_tail
    else:
        cmd = [python_bin_s, str(lint_script)] + argv_tail

    t0 = time.monotonic_ns()
    proc = subprocess.run(
        cmd,
        cwd=str(repo_root),
        text=True,
        capture_output=True,
        check=False,
    )
    elapsed_ms = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = None if sig is not None else proc.returncode
    env_allow = {k: os.environ[k] for k in sorted(os.environ) if k in ("FPLINE_TESTLOG_OUT", "LANG")}
    exec_rec: dict[str, Any] = {
        "bin": "plan_lint",
        "bin_digest": lint_bin_digest,
        "argv": ["plan_lint"] + argv_tail,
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
    findings: list[dict[str, Any]] = []
    summary: dict[str, Any] | None = None
    for raw_ln in proc.stdout.splitlines():
        s = raw_ln.strip()
        if not s:
            continue
        try:
            obj = json.loads(s)
        except json.JSONDecodeError:
            continue
        if isinstance(obj, dict):
            if "summary" in obj and isinstance(obj["summary"], dict):
                summary = obj["summary"]
            elif "check" in obj:
                findings.append(obj)
    return proc, exec_rec, elapsed_ms, findings, summary


def invoke_renderer(argv_tail: list[str]) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float]:
    if use_override_bin:
        cmd = [str(pathlib.Path(lint_bin_s).resolve())] + argv_tail
        bname = "plan_lint"
        bdig = lint_bin_digest
    else:
        cmd = [python_bin_s, str(render_script)] + argv_tail
        bname = "plan_render"
        bdig = render_bin_digest
    t0 = time.monotonic_ns()
    proc = subprocess.run(
        cmd,
        cwd=str(repo_root),
        text=True,
        capture_output=True,
        check=False,
    )
    elapsed_ms = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = None if sig is not None else proc.returncode
    env_allow = {k: os.environ[k] for k in sorted(os.environ) if k in ("FPLINE_TESTLOG_OUT", "LANG")}
    exec_rec: dict[str, Any] = {
        "bin": bname,
        "bin_digest": bdig,
        "argv": [bname] + argv_tail,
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
    return proc, exec_rec, elapsed_ms


# ----------------------------------------------------------------------------
# 1. Verify golden pins & all BD-009 fixture BLAKE3 digests
# ----------------------------------------------------------------------------
t0 = time.monotonic_ns()
idx_doc = json.loads(index_path.read_text(encoding="utf-8"))
pin_errors: list[str] = []
for rel, exp_b3 in sorted(idx_doc.get("pinned_files", {}).items()):
    fp = repo_root / rel
    if not fp.is_file():
        pin_errors.append(f"missing:{rel}")
    else:
        got_b3 = tl.blake3_file(str(fp))
        if got_b3 != exp_b3:
            pin_errors.append(f"mismatch:{rel}")

plan_sha = sha256_file(plan_path)
reg_sha = sha256_file(reg_path)
exp_plan_sha = idx_doc["golden_pins"]["COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"]["sha256"]
exp_reg_sha = idx_doc["golden_pins"]["planning/draft/REGISTRIES.md"]["sha256"]
if plan_sha != exp_plan_sha:
    pin_errors.append(f"plan_sha256_mismatch:{plan_sha}")
if reg_sha != exp_reg_sha:
    pin_errors.append(f"reg_sha256_mismatch:{reg_sha}")

elapsed_ms = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
ok_pins = len(pin_errors) == 0
writer.emit(
    step="fixtures.verify_golden_pins",
    gate=GATE,
    stage=STAGE,
    inputs={"fixtures": index_digest, "plan": plan_digest, "registry": reg_digest},
    expected={"t": "int", "v": 0, "src": "data/fixtures/bd-009/index.json"},
    observed={
        "t": "map",
        "v": {
            "mismatch_count": {"t": "int", "v": len(pin_errors)},
            "pinned_fixture_count": {"t": "int", "v": len(idx_doc.get("pinned_files", {}))},
            "plan_sha256": {"t": "str", "v": plan_sha},
            "reg_sha256": {"t": "str", "v": reg_sha},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_pins else "FAIL",
    decision="accepted" if ok_pins else "refused",
    reason=None if ok_pins else "; ".join(pin_errors[:5]),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=elapsed_ms,
)

# ----------------------------------------------------------------------------
# 2. Lint live assembled plan in bootstrap mode (AC1, AC4, warning baseline)
# ----------------------------------------------------------------------------
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "auto",
    "--render-manifest", "planning/tools/plan_render_manifest.json",
    "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
])
errs = [f for f in finds if f.get("severity") == "error"]
lm = (summ or {}).get("lmeaning_pairs", {})
wb = (summ or {}).get("warning_baseline_comparison", {})
ok_plan = (
    proc.returncode == 0
    and summ is not None
    and len(errs) == 0
    and summ.get("source_mode") == "bootstrap"
    and summ.get("canonical_codes") == 272
    and summ.get("sec76_codes") == 272
    and lm.get("total") == 6
    and lm.get("decided") == 6
    and lm.get("undecided") == 0
    and wb.get("matches_baseline") is True
)
writer.emit(
    step="lint.assembled_plan_bootstrap",
    gate=GATE,
    stage=STAGE,
    inputs={
        "bin:plan_lint": lint_bin_digest,
        "manifest": manifest_digest,
        "plan": plan_digest,
        "registry": reg_digest,
    },
    expected={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": 272},
            "errors": {"t": "int", "v": 0},
            "lmeaning_decided": {"t": "int", "v": 6},
            "sec76_codes": {"t": "int", "v": 272},
            "source_mode": {"t": "str", "v": "bootstrap"},
        },
        "src": "BD-009:AC1,AC4",
    },
    observed={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": int((summ or {}).get("canonical_codes") or -1)},
            "errors": {"t": "int", "v": len(errs)},
            "exit": {"t": "int", "v": proc.returncode},
            "fpipe_warnings": {"t": "int", "v": int((wb.get("observed") or {}).get("FPIPE", -1))},
            "lmeaning_decided": {"t": "int", "v": int(lm.get("decided") or -1)},
            "sec76_codes": {"t": "int", "v": int((summ or {}).get("sec76_codes") or -1)},
            "source_mode": {"t": "str", "v": str((summ or {}).get("source_mode") or "none")},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_plan else "FAIL",
    decision="accepted" if ok_plan else "refused",
    reason=None if ok_plan else f"rc={proc.returncode} errs={len(errs)} summ_mode={(summ or {}).get('source_mode')}",
    refusal=None,
    fault=None,
    exec_rec=ex,
    elapsed_ms=el_ms,
)

# ----------------------------------------------------------------------------
# 3. Lint all live docs/**/*.md together with assembled plan (AC3)
# ----------------------------------------------------------------------------
doc_rel_paths = sorted(str(p.relative_to(repo_root)) for p in (repo_root / "docs").rglob("*.md") if p.is_file())
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "auto",
    "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
    *doc_rel_paths,
])
errs = [f for f in finds if f.get("severity") == "error"]
ok_docs = proc.returncode == 0 and summ is not None and len(errs) == 0
writer.emit(
    step="lint.live_docs_clean",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "plan": plan_digest, "registry": reg_digest},
    expected={"t": "int", "v": 0, "src": "BD-009:AC3"},
    observed={
        "t": "map",
        "v": {
            "doc_count": {"t": "int", "v": len(doc_rel_paths)},
            "errors": {"t": "int", "v": len(errs)},
            "exit": {"t": "int", "v": proc.returncode},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_docs else "FAIL",
    decision="accepted" if ok_docs else "refused",
    reason=None if ok_docs else f"rc={proc.returncode} errs={errs[:3]}",
    refusal=None,
    fault=None,
    exec_rec=ex,
    elapsed_ms=el_ms,
)

# ----------------------------------------------------------------------------
# 4. Run every pinned positive & isolated negative case from index.json
# ----------------------------------------------------------------------------
trial_num = 0
for case in idx_doc.get("cases", []):
    cid = case["id"]
    kind = case.get("kind", "seed")
    c_files = list(case["files"])
    c_src = case.get("source", "bootstrap")
    argv = ["--source", c_src]
    step_inputs: dict[str, str] = {"bin:plan_lint": lint_bin_digest, "fixtures": index_digest}

    if case.get("registry"):
        argv += ["--registry", case["registry"]]
        step_inputs["registry"] = tl.blake3_file(str(repo_root / case["registry"]))
    else:
        step_inputs["registry"] = reg_digest
    if case.get("toml_dir"):
        argv += ["--toml-dir", case["toml_dir"]]
        step_inputs["toml_verbs"] = tl.blake3_file(str(repo_root / case["toml_dir"] / "verbs.toml"))
    if case.get("render_manifest"):
        argv += ["--render-manifest", case["render_manifest"]]
        step_inputs["manifest"] = tl.blake3_file(str(repo_root / case["render_manifest"]))
    if case.get("require_lmeaning"):
        argv.append("--require-lmeaning")
    argv.extend(c_files)
    step_inputs["target"] = tl.blake3_file(str(repo_root / c_files[0]))

    proc, ex, el_ms, finds, summ = invoke_linter(argv)
    cerrs = [f for f in finds if f.get("severity") == "error"]
    exp_exit = case["expected_exit"]
    exp_check = case.get("expected_check")
    exp_checks = case.get("expected_checks")
    exp_err_count = case.get("expected_error_count")
    exp_substr = case.get("expected_msg_contains")
    exp_codes = case.get("expected_codes")
    exp_mode = case.get("expected_source_mode")

    if kind == "malformed_registry":
        ok = proc.returncode == 2 and any(f.get("check") == "INPUT" for f in finds)
        fault_cls = "MALFORMED_REGISTRY"
        control_id = "plan_lint:INPUT" if ok else "missed"
    else:
        ok = proc.returncode == exp_exit and summ is not None
        if exp_err_count is not None:
            ok = ok and len(cerrs) == exp_err_count
        if exp_check is not None:
            ok = ok and len(cerrs) >= 1 and all(e.get("check") == exp_check for e in cerrs)
        if exp_checks is not None:
            ok = ok and sorted(e.get("check", "") for e in cerrs) == sorted(exp_checks)
        if exp_substr is not None:
            ok = ok and any(exp_substr in str(e.get("msg", "")) for e in cerrs)
        if exp_codes is not None:
            got_codes = sorted(str(e.get("code")) for e in cerrs if e.get("code"))
            ok = ok and got_codes == sorted(exp_codes)
        if exp_mode is not None:
            ok = ok and (summ or {}).get("source_mode") == exp_mode
        fault_cls = exp_check or ("SUPPRESSION_BYPASS" if exp_checks else "NONE")
        control_id = f"plan_lint:{fault_cls}" if ok else "missed"

    is_negative = exp_exit != 0
    step_name = f"mutation.{cid}" if is_negative else f"lint.{cid}"
    fault_obj = None
    if is_negative:
        trial_num += 1
        fault_obj = {
            "class": fault_cls,
            "library": index_digest,
            "trial": trial_num,
            "control": control_id,
        }

    writer.emit(
        step=step_name,
        gate=GATE,
        stage=STAGE,
        inputs=step_inputs,
        expected={
            "t": "map",
            "v": {
                "check": {"t": "str", "v": str(exp_check or ",".join(exp_checks or []) or "none")},
                "error_count": {"t": "int", "v": int(exp_err_count if exp_err_count is not None else -1)},
                "exit": {"t": "int", "v": int(exp_exit)},
            },
            "src": f"data/fixtures/bd-009/index.json#{cid}",
        },
        observed={
            "t": "map",
            "v": {
                "checks": {"t": "str", "v": ",".join(sorted({str(e.get("check")) for e in cerrs})) or "none"},
                "error_count": {"t": "int", "v": len(cerrs)},
                "exit": {"t": "int", "v": proc.returncode},
                "source_mode": {"t": "str", "v": str((summ or {}).get("source_mode") or "none")},
            },
        },
        cmp_op="eq",
        verdict="PASS" if ok else "FAIL",
        decision=("caught" if ok else "missed") if is_negative else ("accepted" if ok else "refused"),
        reason=None if ok else f"case={cid} rc={proc.returncode} (exp {exp_exit}) errs={cerrs[:3]}",
        refusal=None,
        fault=fault_obj,
        exec_rec=ex,
        elapsed_ms=el_ms,
    )

# ----------------------------------------------------------------------------
# 5. Auto-switch to TOML when --toml-dir holds all 5 canonical TOML registries
# ----------------------------------------------------------------------------
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "auto",
    "--toml-dir", "data/fixtures/bd-009/toml_source",
    "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
])
errs = [f for f in finds if f.get("severity") == "error"]
in_digs = (summ or {}).get("input_digests", {})
ok_auto_toml = (
    proc.returncode == 0
    and summ is not None
    and len(errs) == 0
    and summ.get("source_mode") == "toml"
    and summ.get("canonical_codes") == 272
    and summ.get("sec76_codes") == 272
    and len(in_digs) == 5
)
writer.emit(
    step="lint.auto_switch_toml_source",
    gate=GATE,
    stage=STAGE,
    inputs={
        "bin:plan_lint": lint_bin_digest,
        "plan": plan_digest,
        "toml_refusals": tl.blake3_file(str(fixture_dir / "toml_source/refusals.toml")),
        "toml_verbs": tl.blake3_file(str(fixture_dir / "toml_source/verbs.toml")),
    },
    expected={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": 272},
            "input_digest_count": {"t": "int", "v": 5},
            "source_mode": {"t": "str", "v": "toml"},
        },
        "src": "BD-009:AC3",
    },
    observed={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": int((summ or {}).get("canonical_codes") or -1)},
            "errors": {"t": "int", "v": len(errs)},
            "exit": {"t": "int", "v": proc.returncode},
            "input_digest_count": {"t": "int", "v": len(in_digs)},
            "source_mode": {"t": "str", "v": str((summ or {}).get("source_mode") or "none")},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_auto_toml else "FAIL",
    decision="accepted" if ok_auto_toml else "refused",
    reason=None if ok_auto_toml else f"rc={proc.returncode} mode={(summ or {}).get('source_mode')} digs={len(in_digs)}",
    refusal=None,
    fault=None,
    exec_rec=ex,
    elapsed_ms=el_ms,
)

# ----------------------------------------------------------------------------
# 6. Renderer integration: two deterministic renders + lint gives 0 GEN-HAND-EDIT
# ----------------------------------------------------------------------------
dest1 = work_base / "render_run_1"
dest2 = work_base / "render_run_2"
for dst in (dest1, dest2):
    shutil.copytree(repo_root / "data/fixtures/bd-385/docs", dst / "data/fixtures/bd-385/docs")

p1, _, el1 = invoke_renderer(["render", "--manifest", "planning/tools/plan_render_manifest.json", "--root", str(repo_root), "--dest-root", str(dest1), "--json"])
p2, _, el2 = invoke_renderer(["render", "--manifest", "planning/tools/plan_render_manifest.json", "--root", str(repo_root), "--dest-root", str(dest2), "--json"])
bytes_equal = False
if p1.returncode == 0 and p2.returncode == 0:
    f1 = sorted((dest1 / "data/fixtures/bd-385/docs").rglob("*.md"))
    f2 = sorted((dest2 / "data/fixtures/bd-385/docs").rglob("*.md"))
    bytes_equal = (
        [p.name for p in f1] == [p.name for p in f2]
        and all(a.read_bytes() == b.read_bytes() for a, b in zip(f1, f2))
    )

pl_proc, pl_ex, el3, pl_finds, pl_summ = invoke_linter([
    "--source", "bootstrap",
    "--render-manifest", "planning/tools/plan_render_manifest.json",
    "--render-root", str(repo_root),
    "--render-dest-root", str(dest1),
    "data/fixtures/bd-009/seeds/clean_doc.md",
])
pl_errs = [f for f in pl_finds if f.get("severity") == "error"]
ok_rend = p1.returncode == 0 and p2.returncode == 0 and bytes_equal and pl_proc.returncode == 0 and len(pl_errs) == 0
writer.emit(
    step="renderer.double_render_and_lint_clean",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "bin:plan_render": render_bin_digest, "manifest": manifest_digest},
    expected={"t": "bool", "v": True, "src": "BD-009:RendererIntegration"},
    observed={
        "t": "map",
        "v": {
            "bytes_equal": {"t": "bool", "v": bytes_equal},
            "lint_errors": {"t": "int", "v": len(pl_errs)},
            "lint_exit": {"t": "int", "v": pl_proc.returncode},
            "render1_exit": {"t": "int", "v": p1.returncode},
            "render2_exit": {"t": "int", "v": p2.returncode},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_rend else "FAIL",
    decision="accepted" if ok_rend else "refused",
    reason=None if ok_rend else f"r1={p1.returncode} r2={p2.returncode} eq={bytes_equal} lint={pl_proc.returncode}",
    refusal=None,
    fault=None,
    exec_rec=pl_ex,
    elapsed_ms=round(el1 + el2 + el3, 3),
)

# ----------------------------------------------------------------------------
# 7. Verify CI workflow wiring (.github/workflows/ci.yml)
# ----------------------------------------------------------------------------
t0 = time.monotonic_ns()
wf_text = ci_wf_path.read_text(encoding="utf-8")
m_job = re.search(r"^  plan_lint:\n(.*?)(?=^  [a-zA-Z0-9_-]+:|\Z)", wf_text, re.M | re.S)
job_body = m_job.group(1) if m_job else ""
wf_problems: list[str] = []
if not m_job:
    wf_problems.append("missing plan_lint job")
if "contents: read" not in job_body:
    wf_problems.append("missing contents: read in plan_lint job")
if "planning/tools/plan_lint.py" not in job_body:
    wf_problems.append("plan_lint job does not invoke planning/tools/plan_lint.py")
if "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md" not in job_body or "docs" not in job_body:
    wf_problems.append("plan_lint job must lint plan and docs/")
if "bd-009-plan-lint.sh" not in job_body:
    wf_problems.append("plan_lint job does not invoke bd-009-plan-lint.sh")
if re.search(r"\b(curl|wget|pip install)\b", job_body):
    wf_problems.append("plan_lint job must not make unpinned downloads")
if "pull_request:" not in wf_text or "push:" not in wf_text:
    wf_problems.append("workflow missing push/pull_request triggers")
ok_wf = len(wf_problems) == 0
el_wf = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
writer.emit(
    step="ci.workflow_plan_lint_wiring",
    gate=GATE,
    stage=STAGE,
    inputs={"workflow": tl.blake3_file(str(ci_wf_path))},
    expected={"t": "int", "v": 0, "src": "BD-009:AC3"},
    observed={"t": "int", "v": len(wf_problems)},
    cmp_op="eq",
    verdict="PASS" if ok_wf else "FAIL",
    decision="accepted" if ok_wf else "refused",
    reason=None if ok_wf else "; ".join(wf_problems),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=el_wf,
)

# ----------------------------------------------------------------------------
# 8. Finalize & self-validate FMT-TESTLOG-1 output
# ----------------------------------------------------------------------------
summary = writer.finish_and_write(log_out_s)
print(
    f"BD-009 e2e: verdict={summary['verdict']} "
    f"pass={summary['steps_pass']} fail={summary['steps_fail']} "
    f"not_run={summary['steps_not_run']} log={log_out_s} "
    f"log_digest={summary['log_digest']} trace_digest={summary['trace_digest']}"
)
sys.exit(0 if summary["verdict"] == "PASS" else 1)
PY
