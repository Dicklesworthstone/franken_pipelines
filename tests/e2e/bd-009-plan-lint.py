import hashlib
import json
import os
import pathlib
import re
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
sys.path.insert(0, str(repo_root / "planning/tools"))
import plan_lint as pl_mod  # noqa: E402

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
        "mutation_library": index_digest,
        "registry": reg_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

GATE = "GATE-PLAN-LINT-01"
STAGE = "M0"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def lint_failure(status: int, errors: list[dict[str, Any]], context: str) -> str:
    """Keep a failing run valid under the 512-byte FMT-TESTLOG-1 reason limit."""
    first = errors[0] if errors else {}
    message = (f"rc={status} errors={len(errors)} first={first.get('check')} "
               f"{first.get('file')}:{first.get('line')} {context} {first.get('msg', '')}")
    return message.encode("utf-8")[:512].decode("utf-8", errors="ignore")


def invoke_linter(argv_tail: list[str]) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float, list[dict[str, Any]], dict[str, Any] | None]:
    if use_override_bin:
        cmd = [str(pathlib.Path(lint_bin_s).resolve())] + argv_tail
    else:
        cmd = [python_bin_s, str(lint_script)] + argv_tail

    t0 = time.monotonic_ns()
    proc = writer.run_plan_tool(cmd, "plan_lint", log_out_s)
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
    proc = writer.run_plan_tool(cmd, bname, log_out_s)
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
for rel, expected_sha in idx_doc["historical_sha256"].items():
    fp = repo_root / rel
    if not fp.is_file() or sha256_file(fp) != expected_sha:
        pin_errors.append(f"historical_sha256_mismatch:{rel}")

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
    expected={"t": "int", "v": "0", "src": "data/fixtures/bd-009/index.json"},
    observed={
        "t": "map",
        "v": {
            "mismatch_count": {"t": "int", "v": str(len(pin_errors))},
            "pinned_fixture_count": {"t": "int", "v": str(len(idx_doc.get("pinned_files", {})))},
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
# 2. Lint live assembled plan in bootstrap mode (AC1, AC4, warning baseline, 9.2/9.3)
# ----------------------------------------------------------------------------
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "bootstrap",
    "--require-lmeaning",
    "--require-reg-parity",
    "--render-manifest", "planning/tools/plan_render_manifest.json",
    "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
])
errs = [f for f in finds if f.get("severity") == "error"]
lm = (summ or {}).get("lmeaning_pairs", {})
wb = (summ or {}).get("warning_baseline_comparison", {})
ocm = (summ or {}).get("owner_copy_markers", {})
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
    and ocm.get("owners") == 0
    and ocm.get("copies") == 0
    and ocm.get("status") == "none_present_in_linted_files"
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
            "canonical_codes": {"t": "int", "v": "272"},
            "errors": {"t": "int", "v": "0"},
            "lmeaning_decided": {"t": "int", "v": "6"},
            "sec76_codes": {"t": "int", "v": "272"},
            "source_mode": {"t": "str", "v": "bootstrap"},
        },
        "src": "BD-009:AC1,AC4",
    },
    observed={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": str(int((summ or {}).get("canonical_codes") or -1))},
            "errors": {"t": "int", "v": str(len(errs))},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "fpipe_warnings": {"t": "int", "v": str(int((wb.get("observed") or {}).get("FPIPE", -1)))},
            "lmeaning_decided": {"t": "int", "v": str(int(lm.get("decided") or -1))},
            "sec76_codes": {"t": "int", "v": str(int((summ or {}).get("sec76_codes") or -1))},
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
# 3. Pass 1 (plan + docs/**/*.md + crates/*/CONTRACT.md) and Pass 2 (draft/P*.md + PLAN_SPINE.md)
# ----------------------------------------------------------------------------
doc_rel_paths = sorted(str(p.relative_to(repo_root)) for p in (repo_root / "docs").rglob("*.md") if p.is_file())
contract_rel_paths = sorted(str(p.relative_to(repo_root)) for p in (repo_root / "crates").glob("*/CONTRACT.md") if p.is_file())
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "auto",
    "--require-lmeaning",
    "--require-reg-parity",
    "--require-owner-inventory",
    "--render-manifest", "planning/tools/plan_render_manifest.json",
    "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
    *doc_rel_paths,
    *contract_rel_paths,
])
errs = [f for f in finds if f.get("severity") == "error"]
live_markers = (summ or {}).get("owner_copy_markers", {})
ok_docs = (
    proc.returncode == 0 and summ is not None and len(errs) == 0
    and live_markers == {"owners": 1, "copies": 1, "inventory_checked": True, "status": "active"}
)
writer.emit(
    step="lint.live_docs_clean",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "plan": plan_digest, "registry": reg_digest},
    expected={"t": "int", "v": "0", "src": "BD-009:AC3,9.4"},
    observed={
        "t": "map",
        "v": {
            "contract_count": {"t": "int", "v": str(len(contract_rel_paths))},
            "doc_count": {"t": "int", "v": str(len(doc_rel_paths))},
            "errors": {"t": "int", "v": str(len(errs))},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "owner_markers": {"t": "int", "v": str(live_markers.get("owners", -1))},
            "copy_markers": {"t": "int", "v": str(live_markers.get("copies", -1))},
            "owner_inventory_checked": {"t": "bool", "v": live_markers.get("inventory_checked") is True},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_docs else "FAIL",
    decision="accepted" if ok_docs else "refused",
    reason=None if ok_docs else lint_failure(proc.returncode, errs, f"markers={live_markers}"),
    refusal=None,
    fault=None,
    exec_rec=ex,
    elapsed_ms=el_ms,
)

draft_rel_paths = sorted(str(p.relative_to(repo_root)) for p in (repo_root / "planning/draft").glob("P*.md") if p.is_file())
proc, ex, el_ms, finds, summ = invoke_linter([
    "--source", "auto",
    "--require-lmeaning",
    "--require-reg-parity",
    *draft_rel_paths,
    "planning/PLAN_SPINE.md",
])
errs = [f for f in finds if f.get("severity") == "error"]
lm2 = (summ or {}).get("lmeaning_pairs", {})
ok_drafts = (
    proc.returncode == 0
    and summ is not None
    and len(errs) == 0
    and summ.get("sec76_codes") == 272
    and lm2.get("decided") == 6
)
writer.emit(
    step="lint.live_draft_parts_and_spine_clean",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "registry": reg_digest},
    expected={"t": "int", "v": "0", "src": "BD-009:9.4"},
    observed={
        "t": "map",
        "v": {
            "draft_part_count": {"t": "int", "v": str(len(draft_rel_paths))},
            "errors": {"t": "int", "v": str(len(errs))},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "lmeaning_decided": {"t": "int", "v": str(int(lm2.get("decided") or -1))},
            "sec76_codes": {"t": "int", "v": str(int((summ or {}).get("sec76_codes") or -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_drafts else "FAIL",
    decision="accepted" if ok_drafts else "refused",
    reason=None if ok_drafts else f"rc={proc.returncode} errs={errs[:3]}",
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
        tdir_p = repo_root / case["toml_dir"]
        if (tdir_p / "verbs.toml").is_file():
            step_inputs["toml_verbs"] = tl.blake3_file(str(tdir_p / "verbs.toml"))
        elif (tdir_p / "refusals.toml").is_file():
            step_inputs["toml_refusals"] = tl.blake3_file(str(tdir_p / "refusals.toml"))
    if case.get("render_manifest"):
        argv += ["--render-manifest", case["render_manifest"]]
        step_inputs["manifest"] = tl.blake3_file(str(repo_root / case["render_manifest"]))
    if case.get("require_lmeaning"):
        argv.append("--require-lmeaning")
    if case.get("require_reg_parity"):
        argv.append("--require-reg-parity")
    if kind == "historical_parity":
        argv.append("--refusal-table-only")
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
        if exp_substr is not None:
            ok = ok and any(exp_substr in str(f.get("msg", "")) for f in finds)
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
        for count in ("canonical_codes", "sec76_codes"):
            if f"expected_{count}" in case:
                ok = ok and (summ or {}).get(count) == case[f"expected_{count}"]
        if kind == "historical_parity":
            ok = ok and pl_mod.historical_parity_pins_match(case, summ or {}, idx_doc["historical_sha256"])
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
                "error_count": {"t": "int", "v": str(int(exp_err_count if exp_err_count is not None else -1))},
                "exit": {"t": "int", "v": str(int(exp_exit))},
            },
            "src": f"data/fixtures/bd-009/index.json#{cid}",
        },
        observed={
            "t": "map",
            "v": {
                "checks": {"t": "str", "v": ",".join(sorted({str(e.get("check")) for e in cerrs})) or "none"},
                "codes": {"t": "str", "v": ",".join(sorted(str(e["code"]) for e in cerrs if e.get("code"))) or "none"},
                "error_count": {"t": "int", "v": str(len(cerrs))},
                "exit": {"t": "int", "v": str(proc.returncode)},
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
            "canonical_codes": {"t": "int", "v": "272"},
            "input_digest_count": {"t": "int", "v": "5"},
            "source_mode": {"t": "str", "v": "toml"},
        },
        "src": "BD-009:AC3",
    },
    observed={
        "t": "map",
        "v": {
            "canonical_codes": {"t": "int", "v": str(int((summ or {}).get("canonical_codes") or -1))},
            "errors": {"t": "int", "v": str(len(errs))},
            "exit": {"t": "int", "v": str(proc.returncode)},
            "input_digest_count": {"t": "int", "v": str(len(in_digs))},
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
# 6. Renderer integration: empty destinations, pinned bytes and digests, and lint
# ----------------------------------------------------------------------------
render_manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
renderer_pins = json.loads((repo_root / "data/fixtures/bd-385/golden_pins.json").read_text(encoding="utf-8"))["pinned_files"]
render_sources = {name: source["blake3"] for name, source in render_manifest["sources"].items()}
render_views = {view["id"]: view for view in render_manifest["views"]}
render_destinations = {view["destination"]: renderer_pins[view["destination"]] for view in render_views.values()}


def verify_render_output(proc: subprocess.CompletedProcess[str], destination: pathlib.Path) -> tuple[dict | None, str | None]:
    try:
        report = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return None, f"exit={proc.returncode}, no JSON render report"
    if (
        proc.returncode != 0 or not isinstance(report, dict)
        or report.get("schema") != "fpline.plan_render_report/1"
        or report.get("mode") != "render" or report.get("source_mode") != "fixture"
        or report.get("verdict") != "PASS" or report.get("diagnostics") != []
        or report.get("manifest_digest") != manifest_digest
        or report.get("sources") != render_sources or report.get("destinations") != render_destinations
    ):
        return None, f"exit={proc.returncode}, render report identity or digest mismatch"

    views = report.get("views")
    if (
        not isinstance(views, list) or len(views) != len(render_views)
        or not all(isinstance(view, dict) and isinstance(view.get("id"), str) for view in views)
        or {view["id"] for view in views} != render_views.keys()
    ):
        return None, "view roster differs"
    for view in views:
        pin = render_views[view["id"]]
        if (
            any(view.get(key) != pin[key] for key in ("registry", "filter", "destination", "section", "order_key"))
            or view.get("input_digest") != render_sources[pin["registry"]]
            or view.get("rendered_digest") != pin["expected_digest"]
        ):
            return None, f"view {pin['id']} identity or digest mismatch"

    files = {path.relative_to(destination).as_posix() for path in destination.rglob("*") if path.is_file()}
    if files != render_destinations.keys():
        return None, "output file roster differs"
    for rel, digest in render_destinations.items():
        path = destination / rel
        if path.read_bytes() != (repo_root / rel).read_bytes() or tl.blake3_file(str(path)) != digest:
            return None, f"output bytes differ from pinned destination {rel}"
    return report, None


dest1 = work_base / "render_run_1"
dest2 = work_base / "render_run_2"
dest1.mkdir()
dest2.mkdir()
render_args = ["render", "--manifest", str(manifest_path), "--root", str(repo_root), "--json", "--out-dir"]
p1, _, el1 = invoke_renderer([*render_args, str(dest1)])
p2, _, el2 = invoke_renderer([*render_args, str(dest2)])
report1, error1 = verify_render_output(p1, dest1)
report2, error2 = verify_render_output(p2, dest2)
bytes_equal = error1 is None and error2 is None and report1 == report2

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
            "lint_errors": {"t": "int", "v": str(len(pl_errs))},
            "lint_exit": {"t": "int", "v": str(pl_proc.returncode)},
            "render1_exit": {"t": "int", "v": str(p1.returncode)},
            "render2_exit": {"t": "int", "v": str(p2.returncode)},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_rend else "FAIL",
    decision="accepted" if ok_rend else "refused",
    reason=None if ok_rend else f"r1={error1} r2={error2} eq={bytes_equal} lint={pl_proc.returncode}",
    refusal=None,
    fault=None,
    exec_rec=pl_ex,
    elapsed_ms=round(el1 + el2 + el3, 3),
)

# Reuse the genuine successful report against an empty directory to model a
# renderer reporting success without writing any output to the requested path.
no_write_root = work_base / "render_no_write"
no_write_root.mkdir()
t0 = time.monotonic_ns()
_, no_write_error = verify_render_output(p1, no_write_root)
no_write_caught = error1 is None and no_write_error == "output file roster differs"
trial_num += 1
writer.emit(
    step="mutation.renderer_reports_success_without_writing", gate=GATE, stage=STAGE,
    inputs={"manifest": manifest_digest, "render_report": tl.blake3_bytes(p1.stdout.encode("utf-8"))},
    expected={"t": "str", "v": "output file roster differs", "src": "spec:BD-009"},
    observed={"t": "str", "v": no_write_error or "accepted empty render output"},
    cmp_op="eq", verdict="PASS" if no_write_caught else "FAIL", decision="caught" if no_write_caught else "missed",
    reason=None if no_write_caught else f"positive={error1} empty_destination={no_write_error}",
    refusal=None, fault={"class": "bd009.render.no_write", "library": index_digest, "trial": trial_num,
                         "control": "verify_render_output" if no_write_caught else "missed"},
    exec_rec=None, elapsed_ms=(time.monotonic_ns() - t0) / 1_000_000.0,
)

# ----------------------------------------------------------------------------
# 7. Exhaustive CI scope classification + unclassified-file negative (9.4)
# ----------------------------------------------------------------------------
scope_path = repo_root / "planning/tools/plan_lint_scope.toml"
scope_digest = tl.blake3_file(str(scope_path))
proc_sc, ex_sc, el_sc, finds_sc, summ_sc = invoke_linter([
    "--check-scope", "planning/tools/plan_lint_scope.toml",
    "--root", str(repo_root),
])
ok_sc = (
    proc_sc.returncode == 0
    and summ_sc is not None
    and summ_sc.get("unclassified_count") == 0
    and summ_sc.get("overlapping_count") == 0
)
writer.emit(
    step="lint.scope_classification_clean",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "scope": scope_digest},
    expected={"t": "int", "v": "0", "src": "BD-009:9.4"},
    observed=tl.capture_typed_value({
        "covered_files_total": (summ_sc or {}).get("covered_files_total", -1),
        "exit": proc_sc.returncode,
        "overlapping_count": (summ_sc or {}).get("overlapping_count", -1),
        "unclassified_count": (summ_sc or {}).get("unclassified_count", -1),
    }),
    cmp_op="eq",
    verdict="PASS" if ok_sc else "FAIL",
    decision="accepted" if ok_sc else "refused",
    reason=None if ok_sc else lint_failure(proc_sc.returncode, finds_sc, "scope"),
    refusal=None,
    fault=None,
    exec_rec=ex_sc,
    elapsed_ms=el_sc,
)

fake_scope_root = work_base / "scope_unclassified_repo"
(fake_scope_root / "planning").mkdir(parents=True)
(fake_scope_root / "docs").mkdir(parents=True)
(fake_scope_root / "crates/fpline-core").mkdir(parents=True)
(fake_scope_root / "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md").write_text("# Plan\n", encoding="utf-8")
(fake_scope_root / "planning/unclassified_normative_spec.md").write_text("# Unclassified\n", encoding="utf-8")
proc_un, ex_un, el_un, finds_un, summ_un = invoke_linter([
    "--check-scope", str(scope_path),
    "--root", str(fake_scope_root),
])
ok_un = (
    proc_un.returncode == 1
    and len(finds_un) == 1
    and finds_un[0].get("check") == "SCOPE-UNCLASSIFIED"
    and finds_un[0].get("file") == "planning/unclassified_normative_spec.md"
)
trial_num += 1
writer.emit(
    step="mutation.scope_unclassified_file",
    gate=GATE,
    stage=STAGE,
    inputs={"bin:plan_lint": lint_bin_digest, "scope": scope_digest},
    expected={"t": "str", "v": "SCOPE-UNCLASSIFIED", "src": "BD-009:9.4"},
    observed={
        "t": "map",
        "v": {
            "checks": {"t": "str", "v": ",".join(sorted({str(f.get("check")) for f in finds_un})) or "none"},
            "error_count": {"t": "int", "v": str(len(finds_un))},
            "exit": {"t": "int", "v": str(proc_un.returncode)},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_un else "FAIL",
    decision="caught" if ok_un else "missed",
    reason=None if ok_un else f"rc={proc_un.returncode} finds={finds_un[:3]}",
    refusal=None,
    fault={
        "class": "SCOPE-UNCLASSIFIED",
        "library": index_digest,
        "trial": trial_num,
        "control": "plan_lint:SCOPE-UNCLASSIFIED" if ok_un else "missed",
    },
    exec_rec=ex_un,
    elapsed_ms=el_un,
)

# ----------------------------------------------------------------------------
# 8. Verify the DSR aggregate's live lint invocation and bypass controls
# ----------------------------------------------------------------------------
t0 = time.monotonic_ns()
dsr_path = repo_root / pl_mod.DSR_AGGREGATE_PATH
dsr_script = dsr_path.read_text(encoding="utf-8")
dsr_digest = tl.blake3_file(str(dsr_path))
dsr_problems = pl_mod.validate_dsr_plan_lint(dsr_script)
ok_dsr = not dsr_problems
el_dsr = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
writer.emit(
    step="ci.dsr_plan_lint_wiring",
    gate=GATE,
    stage=STAGE,
    inputs={"dsr_aggregate": dsr_digest},
    expected={"t": "int", "v": "0", "src": "BD-009:AC3,9.4"},
    observed={"t": "int", "v": str(len(dsr_problems))},
    cmp_op="eq",
    verdict="PASS" if ok_dsr else "FAIL",
    decision="accepted" if ok_dsr else "refused",
    reason=None if ok_dsr else "; ".join(dsr_problems),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=el_dsr,
)

t0 = time.monotonic_ns()
# Pin the expected inventory independently of the linter and its mutation generator.
expected_dsr_ids = {
    "absent_call",
    "absent_pipefail",
    "dead_branch",
    "faked_aggregate_outcome",
    "ignored_failure",
    "later_disable_errexit",
    "later_disable_pipefail",
    "missing_candidate",
    "missing_e2e",
    "missing_lmeaning",
    "missing_nonempty_check",
    "missing_owner_inventory",
    "missing_pass2_spine",
    "missing_receipt",
}
caught_dsr, inventory_error = pl_mod.check_dsr_plan_lint_mutations(
    dsr_script, pl_mod.dsr_plan_lint_mutations(dsr_script), expected_dsr_ids,
)
missed_dsr = expected_dsr_ids - caught_dsr
ok_dsr_neg = ok_dsr and inventory_error is None and not missed_dsr
el_dsr_neg = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
trial_num += 1
writer.emit(
    step="mutation.dsr_bypass_guards",
    gate=GATE,
    stage=STAGE,
    inputs={"dsr_aggregate": dsr_digest},
    expected={"t": "int", "v": str(len(expected_dsr_ids)), "src": "BD-009:9.4"},
    observed={"t": "int", "v": str(len(caught_dsr))},
    cmp_op="eq",
    verdict="PASS" if ok_dsr_neg else "FAIL",
    decision="caught" if ok_dsr_neg else "missed",
    reason=None if ok_dsr_neg else inventory_error or f"invalid baseline={dsr_problems}, missed DSR bypasses={sorted(missed_dsr)}",
    refusal=None,
    fault={
        "class": "CI_DSR_BYPASS",
        "library": index_digest,
        "trial": trial_num,
        "control": "plan_lint:validate_dsr_plan_lint" if ok_dsr_neg else "missed",
    },
    exec_rec=None,
    elapsed_ms=el_dsr_neg,
)

t0 = time.monotonic_ns()
empty_caught, empty_error = pl_mod.check_dsr_plan_lint_mutations(dsr_script, {}, expected_dsr_ids)
empty_rejected = not empty_caught and empty_error == (
    f"DSR mutation inventory mismatch: missing={sorted(expected_dsr_ids)}, unexpected=[]"
)
trial_num += 1
writer.emit(
    step="mutation.dsr_empty_inventory",
    gate=GATE,
    stage=STAGE,
    inputs={"dsr_aggregate": dsr_digest},
    expected={"t": "int", "v": "1", "src": "BD-009:9.4"},
    observed={"t": "int", "v": str(int(empty_rejected))},
    cmp_op="eq",
    verdict="PASS" if empty_rejected else "FAIL",
    decision="caught" if empty_rejected else "missed",
    reason=None if empty_rejected else f"empty inventory was not refused: caught={sorted(empty_caught)}, error={empty_error}",
    refusal=None,
    fault={
        "class": "CI_DSR_EMPTY_MUTATION_INVENTORY",
        "library": index_digest,
        "trial": trial_num,
        "control": "plan_lint:check_dsr_plan_lint_mutations" if empty_rejected else "missed",
    },
    exec_rec=None,
    elapsed_ms=round((time.monotonic_ns() - t0) / 1_000_000.0, 3),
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
