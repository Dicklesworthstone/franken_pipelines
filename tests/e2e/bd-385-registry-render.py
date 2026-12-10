import copy
import json
import os
import pathlib
import random
import shutil
import subprocess
import sys
import time
import tomllib
from typing import Any

(
    script_dir_s,
    repo_root_s,
    fixture_dir_s,
    render_script_s,
    render_bin_s,
    python_bin_s,
    work_base_s,
    log_out_s,
    script_path_s,
) = sys.argv[1:10]

sys.path.insert(0, script_dir_s)
import testlog_v1 as tl  # noqa: E402

repo_root = pathlib.Path(repo_root_s).resolve()
fixture_dir = pathlib.Path(fixture_dir_s).resolve()
render_script = pathlib.Path(render_script_s).resolve()
work_base = pathlib.Path(work_base_s).resolve()
script_path = str(pathlib.Path(script_path_s).resolve())

manifest_path = repo_root / "planning/tools/plan_render_manifest.json"
pins_path = fixture_dir / "golden_pins.json"
neg_index_path = fixture_dir / "negatives/index.json"
stack_lock_path = repo_root / "franken-stack.lock"

use_override_bin = bool(render_bin_s)
bin_path_for_digest = str(pathlib.Path(render_bin_s).resolve()) if use_override_bin else str(render_script)
bin_digest = tl.blake3_file(bin_path_for_digest)
manifest_digest = tl.blake3_file(str(manifest_path))
pins_digest = tl.blake3_file(str(pins_path))
stack_lock_digest = tl.blake3_file(str(stack_lock_path))

git_label, commit_digest = tl.commit_digest(str(repo_root), [bin_digest, manifest_digest])

writer = tl.TestlogWriter(
    bead="BD-385",
    repo_root=str(repo_root),
    script_path=script_path,
    build_profile="m0",
    start_inputs={
        "bin:plan_render": bin_digest,
        "commit": commit_digest,
        "fixtures": pins_digest,
        "mutation_library": pins_digest,
        "registry": manifest_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)


def invoke_renderer(argv_tail: list[str]) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float, dict[str, Any] | None]:
    if use_override_bin:
        cmd = [str(pathlib.Path(render_bin_s).resolve())] + argv_tail
    else:
        cmd = [python_bin_s, str(render_script)] + argv_tail

    t0 = time.monotonic_ns()
    proc = writer.run_plan_tool(cmd, "plan_render", log_out_s)
    elapsed_ms = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = None if sig is not None else proc.returncode
    env_allow = {k: os.environ[k] for k in sorted(os.environ) if k in ("FPLINE_TESTLOG_OUT", "LANG")}
    exec_rec: dict[str, Any] = {
        "bin": "plan_render",
        "bin_digest": bin_digest,
        "argv": ["plan_render"] + argv_tail,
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
    parsed: dict[str, Any] | None = None
    out = proc.stdout.strip()
    if out:
        try:
            obj = json.loads(out)
            if isinstance(obj, dict):
                parsed = obj
        except json.JSONDecodeError:
            parsed = None
    return proc, exec_rec, elapsed_ms, parsed


def serialize_toml(header_fields: dict[str, Any], array_name: str, rows: list[dict[str, Any]], extra: list[tuple[str, list[dict[str, Any]]]] | None = None) -> str:
    def fmt(v: Any) -> str:
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, int):
            return str(v)
        if isinstance(v, str):
            return json.dumps(v, ensure_ascii=False)
        if isinstance(v, list):
            return "[" + ", ".join(fmt(x) for x in v) + "]"
        raise TypeError(type(v))

    out: list[str] = [f"{k} = {fmt(v)}" for k, v in header_fields.items()]
    out.append("")
    for r in rows:
        out.append(f"[[{array_name}]]")
        for k, v in r.items():
            out.append(f"{k} = {fmt(v)}")
        out.append("")
    if extra:
        for name, erows in extra:
            for r in erows:
                out.append(f"[[{name}]]")
                for k, v in r.items():
                    out.append(f"{k} = {fmt(v)}")
                out.append("")
    return "\n".join(out)


# ----------------------------------------------------------------------------
# 1. Verify all 38 independently pinned golden files via BLAKE3
# ----------------------------------------------------------------------------
t0 = time.monotonic_ns()
pins_doc = json.loads(pins_path.read_text(encoding="utf-8"))
pinned_map: dict[str, str] = pins_doc["pinned_files"]
pin_failures: list[str] = []
for rel, exp_dig in sorted(pinned_map.items()):
    fp = repo_root / rel
    if not fp.is_file():
        pin_failures.append(f"missing:{rel}")
    else:
        got = tl.blake3_file(str(fp))
        if got != exp_dig:
            pin_failures.append(f"mismatch:{rel}:{got}!={exp_dig}")
pin_ms = round((time.monotonic_ns() - t0) / 1_000_000.0, 3)
pin_ok = (len(pin_failures) == 0) and (len(pinned_map) >= 38)
writer.emit(
    step="fixtures.verify_golden_pins",
    inputs={"fixtures": pins_digest, "registry": manifest_digest},
    expected={"src": "spec:BD-385", "t": "int", "v": str(len(pinned_map))},
    observed={"t": "int", "v": str(len(pinned_map) - len(pin_failures))},
    cmp_op="eq",
    verdict="PASS" if pin_ok else "FAIL",
    decision="accepted" if pin_ok else "refused",
    reason=None if pin_ok else f"pin_failures={pin_failures[:5]}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=pin_ms,
    seed={"kind": "fixture", "value": "golden_pins"},
)

# ----------------------------------------------------------------------------
# 2. Render fixture tree twice into two clean output directories and compare
# ----------------------------------------------------------------------------
out_run1 = work_base / "out_run1"
out_run2 = work_base / "out_run2"

p1, ex1, ms1, rep1 = invoke_renderer(
    ["render", "--manifest", str(manifest_path), "--root", str(repo_root), "--out-dir", str(out_run1), "--json"]
)
ok1 = (
    p1.returncode == 0
    and isinstance(rep1, dict)
    and rep1.get("verdict") == "PASS"
    and rep1.get("source_mode") == "fixture"
    and len(rep1.get("views", [])) == 9
    and len(rep1.get("destinations", {})) == 5
)
writer.emit(
    step="render.clean_output_run_1",
    inputs={"registry": manifest_digest, "fixtures": pins_digest},
    expected={"src": "spec:BD-385", "t": "enum", "of": "render_outcome", "v": "pass"},
    observed={
        "t": "map",
        "v": {
            "exit": {"t": "int", "v": str(p1.returncode)},
            "source_mode": {"t": "str", "v": str((rep1 or {}).get("source_mode", "missing"))},
            "views": {"t": "int", "v": str(len((rep1 or {}).get("views", [])))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok1 else "FAIL",
    decision="accepted" if ok1 else "refused",
    reason=None if ok1 else f"exit={p1.returncode} stderr={p1.stderr.strip()[:240]}",
    refusal=None,
    fault=None,
    exec_rec=ex1,
    elapsed_ms=ms1,
    seed={"kind": "fixture", "value": "render_run_1"},
)

p2, ex2, ms2, rep2 = invoke_renderer(
    ["render", "--manifest", str(manifest_path), "--root", str(repo_root), "--out-dir", str(out_run2), "--json"]
)
same_bytes = False
if ok1 and p2.returncode == 0 and isinstance(rep2, dict) and rep2.get("verdict") == "PASS":
    same_bytes = (
        rep1["destinations"] == rep2["destinations"]
        and rep1["views"] == rep2["views"]
        and all(
            (out_run1 / rel).read_bytes() == (out_run2 / rel).read_bytes()
            for rel in rep1["destinations"]
        )
    )
writer.emit(
    step="render.clean_output_run_2_reproducible",
    inputs={"registry": manifest_digest, "fixtures": pins_digest},
    expected={"src": "spec:BD-385", "t": "enum", "of": "render_reproducibility", "v": "byte_identical"},
    observed={
        "t": "map",
        "v": {
            "byte_identical": {"t": "bool", "v": same_bytes},
            "exit": {"t": "int", "v": str(p2.returncode)},
        },
    },
    cmp_op="eq",
    verdict="PASS" if same_bytes else "FAIL",
    decision="accepted" if same_bytes else "refused",
    reason=None if same_bytes else f"exit={p2.returncode} same_bytes={same_bytes} stderr={p2.stderr.strip()[:240]}",
    refusal=None,
    fault=None,
    exec_rec=ex2,
    elapsed_ms=ms2,
    seed={"kind": "fixture", "value": "render_run_2"},
)

# ----------------------------------------------------------------------------
# 3. Run check mode on both clean rendered outputs
# ----------------------------------------------------------------------------
for idx_lbl, out_dir in [("run_1", out_run1), ("run_2", out_run2)]:
    pc, exc, msc, repc = invoke_renderer(
        ["check", "--manifest", str(manifest_path), "--root", str(repo_root), "--dest-root", str(out_dir), "--json"]
    )
    okc = (
        pc.returncode == 0
        and isinstance(repc, dict)
        and repc.get("verdict") == "PASS"
        and repc.get("source_mode") == "fixture"
        and len(repc.get("views", [])) == 9
        and len(repc.get("diagnostics", [])) == 0
    )
    writer.emit(
        step=f"check.clean_output_{idx_lbl}",
        inputs={"registry": manifest_digest, "fixtures": pins_digest},
        expected={"src": "spec:BD-385", "t": "enum", "of": "check_outcome", "v": "pass"},
        observed={
            "t": "map",
            "v": {
                "diagnostics": {"t": "int", "v": str(len((repc or {}).get("diagnostics", [])))},
                "exit": {"t": "int", "v": str(pc.returncode)},
                "views": {"t": "int", "v": str(len((repc or {}).get("views", [])))},
            },
        },
        cmp_op="eq",
        verdict="PASS" if okc else "FAIL",
        decision="accepted" if okc else "refused",
        reason=None if okc else f"exit={pc.returncode} diags={(repc or {}).get('diagnostics')} stderr={pc.stderr.strip()[:200]}",
        refusal=None,
        fault=None,
        exec_rec=exc,
        elapsed_ms=msc,
        seed={"kind": "fixture", "value": f"check_{idx_lbl}"},
    )

# ----------------------------------------------------------------------------
# 4. Metamorphic: permute input rows across all 4 registries -> identical bytes
# ----------------------------------------------------------------------------
perm_root = work_base / "perm_root"
perm_reg_dir = perm_root / "data/fixtures/bd-385/registries"
perm_reg_dir.mkdir(parents=True, exist_ok=True)
shutil.copytree(fixture_dir / "golden_blocks", perm_root / "data/fixtures/bd-385/golden_blocks")
base_mf_doc = json.loads(manifest_path.read_text(encoding="utf-8"))
perm_mf_doc = copy.deepcopy(base_mf_doc)
rng = random.Random(20261130)
for rname, akey, ekey in [
    ("flags", "flag", None),
    ("refusals", "refusal", "tombstone"),
    ("gates", "gate", None),
    ("open", "open", None),
]:
    sdoc = tomllib.loads((fixture_dir / "registries" / f"{rname}.toml").read_text(encoding="utf-8"))
    orig_rows = list(sdoc[akey])
    rows = list(orig_rows)
    rng.shuffle(rows)
    if len(rows) > 1 and rows == orig_rows:
        rows.reverse()
    ext = None
    if ekey:
        orig_erows = list(sdoc[ekey])
        erows = list(orig_erows)
        rng.shuffle(erows)
        if len(erows) > 1 and erows == orig_erows:
            erows.reverse()
        ext = [(ekey, erows)]
    txt = serialize_toml({"schema": sdoc["schema"], "registry": sdoc["registry"], "version": sdoc["version"]}, akey, rows, ext)
    rp = perm_reg_dir / f"{rname}.toml"
    rp.write_text(txt, encoding="utf-8")
    perm_mf_doc["sources"][rname]["blake3"] = tl.blake3_file(str(rp))

perm_mf_path = perm_root / "manifest.json"
perm_mf_path.write_text(json.dumps(perm_mf_doc, indent=2) + "\n", encoding="utf-8")
perm_out = work_base / "perm_out"
pp, exp, msp, repp = invoke_renderer(
    ["render", "--manifest", str(perm_mf_path), "--root", str(perm_root), "--dest-root", str(repo_root), "--out-dir", str(perm_out), "--json"]
)
perm_ok = (
    ok1
    and pp.returncode == 0
    and isinstance(repp, dict)
    and repp.get("verdict") == "PASS"
    and repp.get("destinations") == rep1["destinations"]
    and all(
        (perm_out / rel).read_bytes() == (out_run1 / rel).read_bytes()
        for rel in rep1["destinations"]
    )
)
writer.emit(
    step="metamorphic.permuted_input_order",
    inputs={"perm_manifest": tl.blake3_file(str(perm_mf_path)), "registry": manifest_digest},
    expected={"src": "spec:BD-385", "t": "enum", "of": "order_key_invariance", "v": "byte_identical"},
    observed={
        "t": "map",
        "v": {
            "byte_identical": {"t": "bool", "v": perm_ok},
            "exit": {"t": "int", "v": str(pp.returncode)},
        },
    },
    cmp_op="eq",
    verdict="PASS" if perm_ok else "FAIL",
    decision="accepted" if perm_ok else "refused",
    reason=None if perm_ok else f"exit={pp.returncode} stderr={pp.stderr.strip()[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exp,
    elapsed_ms=msp,
    seed={"kind": "generator", "value": "20261130"},
)

# ----------------------------------------------------------------------------
# 5. Metamorphic: outside-span prose edits survive check AND regeneration
# ----------------------------------------------------------------------------
prose_root = work_base / "prose_root"
shutil.copytree(fixture_dir / "docs", prose_root / "data/fixtures/bd-385/docs")
comb_rel = "data/fixtures/bd-385/docs/sec_06_combined_views.md"
comb_path = prose_root / comb_rel
edited_comb = (
    comb_path.read_text(encoding="utf-8")
    .replace("Introductory prose before", "Introductory prose EDITED before")
    .replace("Bridge prose between", "Bridge prose EDITED between")
    .replace("Closing prose after", "Closing prose EDITED after")
)
comb_path.write_text(edited_comb, encoding="utf-8")
prose_regen = work_base / "prose_regen"

p_pc, ex_pc, ms_pc, rep_pc = invoke_renderer(
    ["check", "--manifest", str(manifest_path), "--root", str(repo_root), "--dest-root", str(prose_root), "--json"]
)
p_pr, ex_pr, ms_pr, rep_pr = invoke_renderer(
    ["render", "--manifest", str(manifest_path), "--root", str(repo_root), "--dest-root", str(prose_root), "--out-dir", str(prose_regen), "--json"]
)
prose_ok = (
    p_pc.returncode == 0
    and isinstance(rep_pc, dict)
    and rep_pc.get("verdict") == "PASS"
    and p_pr.returncode == 0
    and isinstance(rep_pr, dict)
    and rep_pr.get("verdict") == "PASS"
    and (prose_regen / comb_rel).is_file()
    and (prose_regen / comb_rel).read_text(encoding="utf-8") == edited_comb
)
writer.emit(
    step="metamorphic.outside_span_prose_invariance",
    inputs={"edited_doc": tl.blake3_file(str(comb_path)), "registry": manifest_digest},
    expected={"src": "spec:BD-385", "t": "enum", "of": "prose_invariance", "v": "preserved_byte_for_byte"},
    observed={
        "t": "map",
        "v": {
            "check_exit": {"t": "int", "v": str(p_pc.returncode)},
            "preserved": {"t": "bool", "v": prose_ok},
            "render_exit": {"t": "int", "v": str(p_pr.returncode)},
        },
    },
    cmp_op="eq",
    verdict="PASS" if prose_ok else "FAIL",
    decision="accepted" if prose_ok else "refused",
    reason=None if prose_ok else f"check_exit={p_pc.returncode} render_exit={p_pr.returncode}",
    refusal=None,
    fault=None,
    exec_rec=ex_pr,
    elapsed_ms=round(ms_pc + ms_pr, 3),
    seed={"kind": "fixture", "value": "outside_span_prose"},
)

# ----------------------------------------------------------------------------
# 6. All 10 isolated negative mutation fixtures (refusal=null; typed diagnostic + fault)
# ----------------------------------------------------------------------------
neg_index = json.loads(neg_index_path.read_text(encoding="utf-8"))
for trial_idx, case in enumerate(neg_index["cases"]):
    cid = case["id"]
    neg_mf = repo_root / case["manifest"]
    exp_diag = case["expected_diagnostic"]
    exp_dest = case.get("expected_destination")
    exp_sec = case.get("expected_section")
    exp_reg = case.get("expected_registry")
    exp_flt = case.get("expected_filter")
    exp_row_id = case.get("expected_row_id")

    pm, exm, msm, repm = invoke_renderer(
        ["check", "--manifest", str(neg_mf), "--root", str(repo_root), "--json"]
    )
    diags = (repm or {}).get("diagnostics", []) if isinstance(repm, dict) else []
    first = diags[0] if len(diags) == 1 and isinstance(diags[0], dict) else {}
    caught = (
        pm.returncode == 1
        and isinstance(repm, dict)
        and repm.get("verdict") == "FAIL"
        and len(diags) == 1
        and first.get("id") == exp_diag
        and (exp_dest is None or first.get("destination") == exp_dest)
        and (exp_sec is None or first.get("section") == exp_sec)
        and (exp_reg is None or first.get("registry") == exp_reg)
        and (exp_flt is None or first.get("filter") == exp_flt)
        and (exp_row_id is None or first.get("row_id") == exp_row_id)
    )
    writer.emit(
        step=f"mutation.{cid}",
        inputs={"negative_manifest": tl.blake3_file(str(neg_mf)), "fixtures": pins_digest},
        expected={"src": "spec:BD-385", "t": "str", "v": exp_diag},
        observed={
            "t": "map",
            "v": {
                "destination": {"t": "str", "v": str(first.get("destination") or "none")},
                "diagnostic_count": {"t": "int", "v": str(len(diags))},
                "diagnostic_id": {"t": "str", "v": str(first.get("id") or "none")},
                "exit": {"t": "int", "v": str(pm.returncode)},
                "row_id": {"t": "str", "v": str(first.get("row_id") or "none")},
                "section": {"t": "str", "v": str(first.get("section") or "none")},
            },
        },
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else f"exit={pm.returncode} expected={exp_diag} got={diags} stderr={pm.stderr.strip()[:200]}",
        refusal=None,
        fault={
            "class": case["fault_class"],
            "library": pins_digest,
            "trial": trial_idx,
            "control": case["fault_control"] if caught else "missed",
        },
        exec_rec=exm,
        elapsed_ms=msm,
        seed={"kind": "fixture", "value": cid},
    )

# Drop both §6 generated views and their required entries while retaining the file.
combined = "data/fixtures/bd-385/docs/sec_06_combined_views.md"
omitted = json.loads(manifest_path.read_text(encoding="utf-8"))
omitted["views"] = [view for view in omitted["views"] if view["destination"] != combined]
omitted["required_views"] = [view for view in omitted["required_views"] if view["section"] not in {"§6.13", "§6.14"}]
omitted_manifest = work_base / "omitted_pinned_views.json"
omitted_manifest.write_text(tl.canonical_json(omitted), encoding="utf-8")
proc, exec_rec, elapsed, report = invoke_renderer(
    ["check", "--manifest", str(omitted_manifest), "--root", str(repo_root), "--json"]
)
expected = {("gates", "§6.13"), ("open", "§6.14")}
diagnostics = (report or {}).get("diagnostics", [])
observed = [
    (str(d.get("registry")), str(d.get("section"))) for d in diagnostics
    if d.get("id") == "MISSING_REQUIRED_VIEW" and d.get("destination") == combined
    and d.get("filter") == "section:§6"
]
combined_digest = tl.blake3_file(str(repo_root / combined))
scanned = (report or {}).get("destinations", {}).get(combined) == combined_digest
caught = (proc.returncode == 1 and (report or {}).get("verdict") == "FAIL"
          and len(diagnostics) == len(observed) == 2 and set(observed) == expected and scanned)
writer.emit(
    step="mutation.omitted_pinned_views_and_destination",
    inputs={"negative_manifest": tl.blake3_file(str(omitted_manifest)), "destination": combined_digest},
    expected={**tl.capture_typed_value({"required_views": sorted(map(list, expected)), "scanned": True}),
              "src": "spec:BD-385"},
    observed=tl.capture_typed_value({"required_views": sorted(map(list, observed)), "scanned": scanned}),
    cmp_op="eq", verdict="PASS" if caught else "FAIL", decision="caught" if caught else "missed",
    reason=None if caught else f"exit={proc.returncode} diagnostics={diagnostics!r} scanned={scanned}",
    refusal=None, fault={"class": "bd385.manifest.omitted_pinned_destination", "library": pins_digest,
                         "trial": len(neg_index["cases"]), "control": "plan_render.check_manifest" if caught else "missed"},
    exec_rec=exec_rec, elapsed_ms=elapsed,
)

# ----------------------------------------------------------------------------
# 7. Run built-in --self-test suite end-to-end
# ----------------------------------------------------------------------------
ps, exs, mss, reps = invoke_renderer(["--self-test", "--root", str(repo_root), "--json"])
ok_s = (
    ps.returncode == 0
    and isinstance(reps, dict)
    and reps.get("verdict") == "PASS"
    and reps.get("cases_failed") == 0
    and int(reps.get("cases_passed", 0)) >= 39
)
writer.emit(
    step="selftest.plan_render_full_suite",
    inputs={"registry": manifest_digest, "fixtures": pins_digest},
    expected={"src": "spec:BD-385", "t": "enum", "of": "self_test_verdict", "v": "PASS"},
    observed={
        "t": "map",
        "v": {
            "cases_failed": {"t": "int", "v": str((reps or {}).get("cases_failed", -1))},
            "cases_passed": {"t": "int", "v": str((reps or {}).get("cases_passed", 0))},
            "exit": {"t": "int", "v": str(ps.returncode)},
            "verdict": {"t": "str", "v": str((reps or {}).get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ok_s else "FAIL",
    decision="accepted" if ok_s else "refused",
    reason=None if ok_s else f"exit={ps.returncode} failures={(reps or {}).get('failures')} stderr={ps.stderr.strip()[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exs,
    elapsed_ms=mss,
    seed={"kind": "fixture", "value": "self_test"},
)

# ----------------------------------------------------------------------------
# 8. Finalize and self-validate FMT-TESTLOG-1 NDJSON
# ----------------------------------------------------------------------------
summary = writer.finish_and_write(log_out_s)
verdict = summary["verdict"]
print(
    f"bd-385-registry-render.sh: {verdict} "
    f"(steps={summary['steps_total']}, "
    f"pass={summary['steps_pass']}, fail={summary['steps_fail']}, not_run={summary['steps_not_run']}, "
    f"log={log_out_s}, log_digest={summary['log_digest']}, trace_digest={summary['trace_digest']})"
)
sys.exit(0 if verdict == "PASS" else 1)
